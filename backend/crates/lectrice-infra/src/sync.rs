//! The one poison-tolerant lock of this crate, and turns for what takes long.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lectrice_domain::{AppResult, Cancellation};

/// How often a caller that waits for its turn looks whether it was given up.
const TURN_POLL: Duration = Duration::from_millis(20);

/// Locks `mutex`, taking the data even if a holder panicked: nothing here panics halfway through changing shared state.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Something that one caller uses at a time, maybe for minutes. Turns come in the order of asking, so nobody who asks again and again keeps
/// another caller from ever having one.
pub(crate) struct Turns {
    queue: Mutex<Queue>,
    changed: Condvar,
}

struct Queue {
    /// Who has the turn is at the front.
    tickets: VecDeque<u64>,
    next_ticket: u64,
}

impl Turns {
    pub const fn new() -> Self {
        Self { queue: Mutex::new(Queue { tickets: VecDeque::new(), next_ticket: 0 }), changed: Condvar::new() }
    }

    /// Waits for the callers before this one; `RequestCancelled` once this one has given up.
    pub fn wait(&self, cancellation: &Cancellation) -> AppResult<Turn<'_>> {
        cancellation.check()?;
        let mut queue = lock(&self.queue);
        let ticket = queue.next_ticket;
        queue.next_ticket += 1;
        queue.tickets.push_back(ticket);
        // From here on the ticket leaves the queue with this, also when the caller gives up.
        let turn = Turn { turns: self, ticket };
        while queue.tickets.front() != Some(&ticket) {
            if let Err(cancelled) = cancellation.check() {
                drop(queue);
                return Err(cancelled);
            }
            queue = self.changed.wait_timeout(queue, TURN_POLL).unwrap_or_else(PoisonError::into_inner).0;
        }
        Ok(turn)
    }
}

pub(crate) struct Turn<'a> {
    turns: &'a Turns,
    ticket: u64,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        lock(&self.turns.queue).tickets.retain(|ticket| *ticket != self.ticket);
        self.turns.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn turns_come_in_the_order_of_asking() {
        const ASKERS: usize = 5;
        for _ in 0..10 {
            let turns = Turns::new();
            let (had_turn, order) = mpsc::channel();
            std::thread::scope(|scope| {
                let first = turns.wait(&Cancellation::default()).unwrap();
                for asker in 0..ASKERS {
                    let (turns, had_turn) = (&turns, had_turn.clone());
                    scope.spawn(move || {
                        let _turn = turns.wait(&Cancellation::default()).unwrap();
                        had_turn.send(asker).unwrap();
                    });
                    let in_the_queue = 1 + asker + 1;
                    while lock(&turns.queue).tickets.len() < in_the_queue {
                        std::thread::yield_now();
                    }
                }
                drop(first);
            });
            drop(had_turn);
            assert_eq!(order.iter().collect::<Vec<_>>(), (0..ASKERS).collect::<Vec<_>>());
        }
    }

    #[test]
    fn who_gives_up_leaves_the_queue_and_holds_up_nobody() {
        let turns = Turns::new();
        let given_up = Cancellation::default();
        std::thread::scope(|scope| {
            let first = turns.wait(&Cancellation::default()).unwrap();
            let leaves = scope.spawn(|| turns.wait(&given_up).map(drop));
            std::thread::sleep(TURN_POLL);
            let stays = scope.spawn(|| turns.wait(&Cancellation::default()).map(drop));
            std::thread::sleep(TURN_POLL);
            given_up.cancel();
            assert!(leaves.join().unwrap().is_err());
            assert!(!stays.is_finished());
            drop(first);
            assert!(stays.join().unwrap().is_ok());
        });
        assert!(lock(&turns.queue).tickets.is_empty());
    }

    #[test]
    fn a_panic_during_a_turn_ends_it() {
        let turns = Turns::new();
        let panics = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _turn = turns.wait(&Cancellation::default()).unwrap();
            panic!("in the middle of its work");
        }));
        assert!(panics.is_err() && turns.wait(&Cancellation::default()).is_ok());
    }

    /// What happens while a page that is never drawn is asked for again and again, and a PDF is added.
    #[test]
    fn callers_who_ask_again_and_again_keep_nobody_waiting() {
        const ASKERS: usize = 5;
        const ENOUGH: usize = 1_000;
        let turns = Turns::new();
        let taken = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..ASKERS {
                scope.spawn(|| {
                    while taken.load(Ordering::SeqCst) < ENOUGH {
                        let _turn = turns.wait(&Cancellation::default()).unwrap();
                        taken.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(1));
                    }
                });
            }
            while taken.load(Ordering::SeqCst) < ASKERS {
                std::thread::yield_now();
            }
            let before = taken.load(Ordering::SeqCst);
            let turn = turns.wait(&Cancellation::default()).unwrap();
            let waited = taken.swap(ENOUGH, Ordering::SeqCst) - before;
            drop(turn);
            assert!(waited <= 2 * ASKERS, "{waited} others went first");
        });
    }
}
