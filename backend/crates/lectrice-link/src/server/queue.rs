//! The phones' items waiting for the gate: urgent before fill, phones served in turn, each phone's items in order.
//! A phone that keeps sending urgent items gets fill priority after `PHONE_URGENT_IN_A_ROW` of them, and one that had
//! `PHONE_ITEMS_PER_MINUTE` made, or more than its share of the work, waits while the computer has speech of its own to make, so it can't
//! starve that.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use super::pace::Pace;
use crate::identity::PeerId;
use crate::limits::{PHONE_ITEMS_PER_MINUTE, PHONE_SHARE_OF_WORK, PHONE_URGENT_IN_A_ROW, PHONE_URGENT_WORK_AHEAD, PHONE_WORK_AHEAD};
use crate::messages::{CancelScope, Item};

pub(crate) type SessionKey = u64;

const BUDGET_WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub(crate) struct Queued {
    pub session: SessionKey,
    pub batch_id: u32,
    pub item: Item,
    /// Urgent after the budget check.
    pub urgent: bool,
}

/// What waits in one session.
struct PhoneQueue {
    peer: PeerId,
    urgent: VecDeque<(u32, Item)>,
    fill: VecDeque<(u32, Item)>,
}

impl PhoneQueue {
    fn withdraw(&mut self, item_id: u32) {
        self.urgent.retain(|(_, queued)| queued.item_id != item_id);
        self.fill.retain(|(_, queued)| queued.item_id != item_id);
    }
}

/// What one phone had of the computer. It is the phone's, not its session's: a new connection is no new budget.
struct Budget {
    urgent_in_a_row: u32,
    /// When its last items left the queue, at most a budget of them.
    served: VecDeque<Instant>,
    /// How far it was ahead of its share of the work, and when.
    ahead: Option<(Duration, Instant)>,
    messages: Pace,
}

impl Budget {
    fn new(now: Instant) -> Self {
        Self { urgent_in_a_row: 0, served: VecDeque::new(), ahead: None, messages: Pace::new(now) }
    }

    fn is_over(&self, now: Instant, urgent: bool) -> bool {
        let had_its_items = self.served.len() >= PHONE_ITEMS_PER_MINUTE && self.served.front().is_some_and(|at| now.duration_since(*at) <= BUDGET_WINDOW);
        had_its_items || self.work_ahead(now) >= if urgent { PHONE_URGENT_WORK_AHEAD } else { PHONE_WORK_AHEAD }
    }

    fn work_ahead(&self, now: Instant) -> Duration {
        self.ahead.map_or(Duration::ZERO, |(ahead, at)| ahead.saturating_sub(now.duration_since(at) / PHONE_SHARE_OF_WORK))
    }

    /// Nothing in it counts any more.
    fn is_untouched(&self, now: Instant) -> bool {
        self.served.back().is_none_or(|at| now.duration_since(*at) > BUDGET_WINDOW) && self.work_ahead(now).is_zero() && self.messages.is_over(now)
    }

    fn count_served(&mut self, now: Instant) {
        if self.served.len() >= PHONE_ITEMS_PER_MINUTE {
            self.served.pop_front();
        }
        self.served.push_back(now);
    }
}

#[derive(Default)]
pub(crate) struct Queue {
    phones: HashMap<SessionKey, PhoneQueue>,
    budgets: HashMap<PeerId, Budget>,
    /// The last phone served; the next pick starts after it.
    last_served: Option<SessionKey>,
}

impl Queue {
    pub fn push(&mut self, session: SessionKey, peer: &PeerId, batch_id: u32, items: Vec<Item>) {
        let phone = self.phones.entry(session).or_insert_with(|| PhoneQueue { peer: peer.clone(), urgent: VecDeque::new(), fill: VecDeque::new() });
        for item in items {
            // A sentence asked for again (now urgent, or re-planned) replaces its queued copy.
            phone.withdraw(item.item_id);
            if item.urgent {
                phone.urgent.push_back((batch_id, item));
            } else {
                phone.fill.push_back((batch_id, item));
            }
        }
    }

    /// Drops the queued copy of an item, if there is one.
    pub fn withdraw(&mut self, session: SessionKey, item_id: u32) {
        if let Some(phone) = self.phones.get_mut(&session) {
            phone.withdraw(item_id);
        }
    }

    /// The phone had its items for this minute, or more than its share of the work.
    pub fn is_over_budget(&self, peer: &PeerId, now: Instant, urgent: bool) -> bool {
        self.budgets.get(peer).is_some_and(|budget| budget.is_over(now, urgent))
    }

    /// Budgets that say nothing any more go, so those of forgotten phones don't stay.
    fn budget(&mut self, peer: &PeerId, now: Instant) -> &mut Budget {
        if !self.budgets.contains_key(peer) {
            self.budgets.retain(|_, budget| !budget.is_untouched(now));
        }
        self.budgets.entry(peer.clone()).or_insert_with(|| Budget::new(now))
    }

    /// The voice worked so long for the phone, while the computer had speech of its own to make.
    pub fn count_work(&mut self, peer: &PeerId, worked: Duration, now: Instant) {
        let budget = self.budget(peer, now);
        budget.ahead = Some((budget.work_ahead(now) + worked, now));
    }

    /// Counts a message of the phone; so long to wait before the next one is read.
    pub fn count_message(&mut self, peer: &PeerId, now: Instant) -> Duration {
        self.budget(peer, now).messages.count(now)
    }

    /// Whether the phone has an item that may be made now: `is_busy` is the computer with speech of its own.
    fn has_next(&self, phone: &PhoneQueue, now: Instant, is_busy: bool) -> bool {
        let may = |urgent| !is_busy || !self.is_over_budget(&phone.peer, now, urgent);
        (!phone.urgent.is_empty() && may(true)) || (!phone.fill.is_empty() && may(false))
    }

    /// Removes what the scope names; returns how many were removed.
    pub fn cancel(&mut self, session: SessionKey, scope: CancelScope) -> usize {
        let Some(phone) = self.phones.get_mut(&session) else { return 0 };
        let before = phone.urgent.len() + phone.fill.len();
        match scope {
            CancelScope::All => {
                phone.urgent.clear();
                phone.fill.clear();
            }
            CancelScope::Batch(batch) => {
                phone.urgent.retain(|(queued_batch, _)| *queued_batch != batch);
                phone.fill.retain(|(queued_batch, _)| *queued_batch != batch);
            }
        }
        before - phone.urgent.len() - phone.fill.len()
    }

    pub fn remove_session(&mut self, session: SessionKey) {
        self.phones.remove(&session);
    }

    pub fn len_of(&self, session: SessionKey) -> usize {
        self.phones.get(&session).map_or(0, |phone| phone.urgent.len() + phone.fill.len())
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.phones.values().all(|phone| phone.urgent.is_empty() && phone.fill.is_empty())
    }

    /// The next item: an urgent one from a phone within its urgent budget if any, else the next fill (or
    /// over-budget urgent) item; phones in turn after the last one served. While the computer has speech of its own to
    /// make (`is_busy`), phones over their budget wait.
    pub fn pop(&mut self, now: Instant, is_busy: bool) -> Option<Queued> {
        let mut order = self.turn_order();
        order.retain(|key| self.has_next(&self.phones[key], now, is_busy));
        let urgent_phone = order.iter().copied().find(|key| {
            let phone = &self.phones[key];
            !phone.urgent.is_empty() && self.budgets.get(&phone.peer).is_none_or(|budget| budget.urgent_in_a_row < PHONE_URGENT_IN_A_ROW)
        });
        let (session, urgent) = match urgent_phone {
            Some(session) => (session, true),
            None => (order.into_iter().next()?, false),
        };
        let phone = self.phones.get_mut(&session)?;
        // Over budget, an urgent item still goes before this phone's own fill items.
        let (batch_id, item) = phone.urgent.pop_front().or_else(|| phone.fill.pop_front())?;
        let peer = phone.peer.clone();
        let budget = self.budget(&peer, now);
        budget.urgent_in_a_row = if urgent { budget.urgent_in_a_row + 1 } else { 0 };
        budget.count_served(now);
        self.last_served = Some(session);
        Some(Queued { session, batch_id, item, urgent })
    }

    fn turn_order(&self) -> Vec<SessionKey> {
        let mut keys: Vec<SessionKey> = self.phones.keys().copied().collect();
        keys.sort_unstable();
        if let Some(last) = self.last_served {
            let split = keys.iter().position(|key| *key > last).unwrap_or(keys.len());
            keys.rotate_left(split);
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::LONGEST_SENTENCE_WORK;

    fn item(item_id: u32, urgent: bool) -> Item {
        Item { item_id, voice_id: "af_heart".into(), text: "Invented.".into(), urgent }
    }

    fn peer(number: u8) -> PeerId {
        PeerId::of(&[number; 32])
    }

    fn drain(queue: &mut Queue) -> Vec<(SessionKey, u32, bool)> {
        std::iter::from_fn(|| queue.pop(Instant::now(), false)).map(|queued| (queued.session, queued.item.item_id, queued.urgent)).collect()
    }

    #[test]
    fn urgent_first_then_phones_take_turns() {
        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, vec![item(10, false), item(11, false)]);
        queue.push(2, &peer(2), 1, vec![item(20, false), item(21, false), item(22, true)]);
        assert_eq!(drain(&mut queue), vec![(2, 22, true), (1, 10, false), (2, 20, false), (1, 11, false), (2, 21, false)]);
    }

    #[test]
    fn an_item_asked_again_moves_and_cancel_drops() {
        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, vec![item(1, false), item(2, false), item(3, false)]);
        queue.push(1, &peer(1), 2, vec![item(3, true)]);
        assert_eq!(queue.cancel(1, CancelScope::Batch(1)), 2);
        assert_eq!(drain(&mut queue), vec![(1, 3, true)]);
        queue.push(1, &peer(1), 3, vec![item(4, false)]);
        assert_eq!(queue.cancel(1, CancelScope::All), 1);
        assert!(queue.is_empty());
    }

    #[test]
    fn a_phone_sending_only_urgent_items_is_demoted_after_its_budget() {
        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, (0..6).map(|id| item(id, true)).collect());
        let urgency: Vec<bool> = drain(&mut queue).into_iter().map(|(_, _, urgent)| urgent).collect();
        assert_eq!(urgency, vec![true, true, true, true, false, true]);
    }

    #[test]
    fn past_its_budget_a_phone_waits_only_while_the_computer_is_busy_and_only_for_the_minute() {
        let budget = PHONE_ITEMS_PER_MINUTE as u32;
        let start = Instant::now();
        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, (0..budget + 3).map(|id| item(id, id % 2 == 0)).collect());
        for _ in 0..budget {
            assert!(queue.pop(start, true).is_some());
        }

        assert!(queue.is_over_budget(&peer(1), start, true) && queue.pop(start, true).is_none());
        queue.push(2, &peer(2), 1, vec![item(1, false)]);
        assert_eq!(queue.pop(start, true).map(|queued| queued.session), Some(2), "another phone has a budget of its own");
        assert!(queue.pop(start, false).is_some(), "nobody else needs the computer");

        let later = start + BUDGET_WINDOW + Duration::from_millis(1);
        assert!(!queue.is_over_budget(&peer(1), later, false) && queue.pop(later, true).is_some());
        queue.withdraw(1, budget + 1);
        assert_eq!(queue.len_of(1), 0);
    }

    /// Two long sentences are as much work as a hundred short ones.
    #[test]
    fn a_phone_gets_half_of_the_work_while_the_computer_is_busy_and_what_its_player_needs_goes_on_longer() {
        let mut now = Instant::now();
        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, (0..200).map(|id| item(id, false)).collect());
        let (sentence, begun) = (Duration::from_secs(20), now);
        let mut worked = Duration::ZERO;
        while now < begun + Duration::from_secs(1_000) {
            let made = queue.pop(now, true).is_some();
            // The computer's own sentences take a second.
            now += if made { sentence } else { Duration::from_secs(1) };
            if made {
                worked += sentence;
                queue.count_work(&peer(1), sentence, now);
            }
        }
        assert!((450..=550).contains(&worked.as_secs()), "{worked:?} of 1000 s");

        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, vec![item(1, false), item(2, true)]);
        queue.count_work(&peer(1), sentence, now);
        assert!(queue.is_over_budget(&peer(1), now, false) && !queue.is_over_budget(&peer(1), now, true));
        assert_eq!(queue.pop(now, true).map(|queued| queued.item.item_id), Some(2), "its player waits for this one");
        assert!(queue.pop(now, true).is_none() && queue.pop(now, false).is_some(), "the plan waits only for the computer's own work");
        assert!(!queue.is_over_budget(&peer(1), now + Duration::from_secs(11), false), "and not for long");
    }

    /// The longest wait: the last sentence that its share still allowed was the longest there is.
    #[test]
    fn a_plan_never_takes_the_room_of_what_the_player_needs_and_waits_a_minute_and_a_half_at_most() {
        let mut now = Instant::now();
        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, vec![item(1, false), item(2, false)]);
        queue.count_work(&peer(1), PHONE_WORK_AHEAD - Duration::from_millis(1), now);
        assert_eq!(queue.pop(now, true).map(|queued| queued.item.item_id), Some(1));
        queue.count_work(&peer(1), LONGEST_SENTENCE_WORK, now);

        assert!(queue.pop(now, true).is_none(), "the plan waits");
        assert!(!queue.is_over_budget(&peer(1), now, true));
        queue.push(1, &peer(1), 2, vec![item(3, true)]);
        assert_eq!(queue.pop(now, true).map(|queued| queued.item.item_id), Some(3), "the player doesn't");
        now += Duration::from_secs(90);
        assert_eq!(queue.pop(now, true).map(|queued| queued.item.item_id), Some(2));
    }

    #[test]
    fn a_phone_that_comes_back_has_the_budget_it_had_and_one_that_is_done_leaves_none() {
        let now = Instant::now();
        let mut queue = Queue::default();
        queue.push(1, &peer(1), 1, (0..5).map(|id| item(id, true)).collect());
        for _ in 0..PHONE_URGENT_IN_A_ROW {
            assert!(queue.pop(now, true).unwrap().urgent);
        }
        queue.count_work(&peer(1), PHONE_URGENT_WORK_AHEAD, now);
        assert!(queue.count_message(&peer(1), now).is_zero());
        queue.remove_session(1);

        queue.push(2, &peer(1), 1, vec![item(1, true)]);
        assert!(queue.pop(now, true).is_none(), "still ahead of its share");
        assert!(!queue.pop(now, false).unwrap().urgent, "and it had its urgent ones");

        let later = now + PHONE_URGENT_WORK_AHEAD * PHONE_SHARE_OF_WORK;
        assert!(later > now + BUDGET_WINDOW);
        queue.count_message(&peer(2), later);
        assert_eq!(queue.budgets.keys().collect::<Vec<_>>(), [&peer(2)]);
    }
}
