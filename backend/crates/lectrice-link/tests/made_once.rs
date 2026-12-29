//! A sentence that is asked for again while the computer makes it: it comes once, and nothing is made twice.

mod support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use lectrice_link::client::{ClientEvent, Session};
use lectrice_link::{CancelScope, Item, Make};
use support::*;

const WAIT: Duration = Duration::from_secs(5);
/// Long enough to ask again meanwhile.
const MAKING: Duration = Duration::from_millis(250);

fn paired(computer: &Computer, name: &str) -> Session {
    let mut phone = Phone::new(name);
    phone.pair_with(computer, computer.address);
    phone.open_session(computer.address)
}

fn ask(session: &Session, batch_id: u32, items: Vec<Item>) {
    session.make(Make { batch_id, items }).unwrap();
}

fn wait_until_it_makes(computer: &Computer) {
    assert!(wait_until(WAIT, || computer.server().sessions().iter().any(|session| session.making)));
}

fn made(computer: &Computer) -> usize {
    computer.engine.made.load(Ordering::SeqCst)
}

fn assert_clip(session: &Session, id: u32) {
    assert!(matches!(next_result(session, WAIT), Some(ClientEvent::Clip { item_id, .. }) if item_id == id));
}

/// Nothing comes any more, and the computer has nothing left to do.
fn assert_quiet(computer: &Computer, session: &Session) {
    assert!(next_result(session, MAKING * 2).is_none());
    assert!(computer.server().sessions().iter().all(|session| session.queued == 0 && !session.making));
}

#[test]
fn a_sentence_that_becomes_urgent_while_it_is_made_is_made_once() {
    let computer = Computer::start(MAKING);
    let session = paired(&computer, "Phone");
    ask(&session, 1, vec![item(1, false), item(2, false)]);
    wait_until_it_makes(&computer);

    ask(&session, 2, vec![item(1, true)]);

    assert_clip(&session, 1);
    assert_clip(&session, 2);
    assert_quiet(&computer, &session);
    assert_eq!(made(&computer), 2);
}

#[test]
fn both_requests_hear_of_a_failure_at_once_by_one_answer() {
    let computer = Computer::start(MAKING);
    let session = paired(&computer, "Phone");
    let failing = |urgent| Item { text: "FAIL".into(), ..item(1, urgent) };
    ask(&session, 1, vec![failing(false)]);
    wait_until_it_makes(&computer);

    ask(&session, 2, vec![failing(true)]);

    assert!(matches!(next_result(&session, WAIT), Some(ClientEvent::ItemFailed { item_id: 1, error }) if error.name == "SpeechSynthesisFailed"));
    assert_quiet(&computer, &session);
    assert_eq!(made(&computer), 1);
}

/// The phone plans anew after a jump: it cancels everything and asks again for what it still wants.
#[test]
fn a_sentence_that_is_cancelled_and_asked_for_again_while_it_is_made_is_made_once() {
    let computer = Computer::start(MAKING);
    let session = paired(&computer, "Phone");
    ask(&session, 1, vec![item(1, true), item(2, false)]);
    wait_until_it_makes(&computer);

    session.cancel(CancelScope::All).unwrap();
    ask(&session, 2, vec![item(1, true)]);
    // It belongs to the second batch now.
    session.cancel(CancelScope::Batch(1)).unwrap();

    assert_clip(&session, 1);
    assert_quiet(&computer, &session);
    assert_eq!(made(&computer), 1);
}

#[test]
fn a_cancelled_sentence_that_nobody_asks_for_again_never_comes() {
    let computer = Computer::start(MAKING);
    let session = paired(&computer, "Phone");
    ask(&session, 1, vec![item(1, false)]);
    wait_until_it_makes(&computer);

    ask(&session, 2, vec![item(1, true)]);
    session.cancel(CancelScope::Batch(2)).unwrap();

    assert_quiet(&computer, &session);
}

#[test]
fn the_same_number_with_another_voice_or_other_words_is_another_clip() {
    let others = [Item { voice_id: "bf_emma".into(), ..item(1, true) }, Item { text: "Other words.".into(), ..item(1, true) }];
    for other in others {
        let computer = Computer::start(MAKING);
        let session = paired(&computer, "Phone");
        ask(&session, 1, vec![item(1, false)]);
        wait_until_it_makes(&computer);
        session.cancel(CancelScope::All).unwrap();

        ask(&session, 2, vec![other.clone()]);

        assert_clip(&session, 1);
        assert_quiet(&computer, &session);
        assert_eq!((made(&computer), computer.engine.log.lock().unwrap().last()), (2, Some(&other.text)));
    }
}

/// What the engine before was making isn't what the new one is asked for.
#[test]
fn a_sentence_asked_for_again_after_the_engine_was_opened_again_is_made_anew() {
    let computer = Computer::start(MAKING);
    let session = paired(&computer, "Phone");
    ask(&session, 1, vec![item(1, false)]);
    wait_until_it_makes(&computer);

    session.cancel(CancelScope::All).unwrap();
    session.open(open_request(), WAIT).unwrap();
    ask(&session, 2, vec![item(1, false)]);

    assert_clip(&session, 1);
    assert_quiet(&computer, &session);
    assert_eq!(made(&computer), 2);
}

/// Every phone counts its items itself.
#[test]
fn two_phones_with_the_same_number_get_a_clip_each() {
    let computer = Computer::start(MAKING);
    let (first, second) = (paired(&computer, "First"), paired(&computer, "Second"));
    ask(&first, 1, vec![item(1, false)]);
    wait_until_it_makes(&computer);

    ask(&second, 1, vec![item(1, true)]);
    first.cancel(CancelScope::All).unwrap();

    assert_clip(&second, 1);
    assert_quiet(&computer, &first);
    assert_eq!(made(&computer), 2);
}
