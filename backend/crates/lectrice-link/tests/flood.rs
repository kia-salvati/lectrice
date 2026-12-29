//! A phone that sends as much as it can. On its own because it looks at all that is logged in the process.

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use lectrice_link::client::ClientEvent;
use lectrice_link::limits::{MESSAGES_AT_ONCE, MESSAGES_PER_SECOND, PHONE_LOG_LINES_PER_MINUTE};
use lectrice_link::server::ServerEvent;
use lectrice_link::testing::RawPhone;
use lectrice_link::{ClientMessage, Make, Open};
use support::*;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

/// Counts the lines at the level the apps write.
struct Lines(Arc<AtomicU32>);

impl Subscriber for Lines {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        *metadata.level() <= Level::INFO
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, _: &Event<'_>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// It is slowed down, not thrown out: its connection stays, and the other phone notices nothing.
#[test]
fn a_flood_of_messages_is_read_slowly_doesnt_fill_the_log_and_costs_the_others_nothing() {
    const FLOOD: Duration = Duration::from_secs(8);
    let lines = Arc::new(AtomicU32::new(0));
    tracing::subscriber::set_global_default(Lines(lines.clone())).unwrap();
    let computer = Computer::start(Duration::from_millis(5));
    let (mut flooding, mut other) = (Phone::new("Flooding"), Phone::new("Other"));
    flooding.pair_with(&computer, computer.address);
    other.pair_with(&computer, computer.address);
    let (mut raw, _) = RawPhone::connect(computer.address, &flooding.keys, flooding.computer_key.as_ref().unwrap(), "Flooding").unwrap();
    let started = Instant::now();
    let flood = thread::spawn(move || {
        raw.stream().set_write_timeout(Some(Duration::from_millis(500))).unwrap();
        // Once a write has stalled, half a message is on its way: from there on it can only wait.
        while started.elapsed() < FLOOD && raw.send(&ClientMessage::Open(Open { revision: "another".into(), ..open_request() })).is_ok() {}
        thread::sleep(FLOOD.saturating_sub(started.elapsed()));
        raw
    });

    let session = other.open_session(computer.address);
    let mut id = 0;
    while started.elapsed() < FLOOD {
        let asked = Instant::now();
        session.make(Make { batch_id: id, items: vec![item(id, true)] }).unwrap();
        assert!(
            matches!(next_result(&session, Duration::from_secs(3)), Some(ClientEvent::Clip { item_id, .. }) if item_id == id),
            "after {:?}",
            asked.elapsed()
        );
        id += 1;
        thread::sleep(Duration::from_millis(100));
    }
    let answered = computer.events.events.lock().unwrap().iter().filter(|event| matches!(event, ServerEvent::Refused { .. })).count() as u32;
    let connected = computer.server().sessions().len();
    let _raw = flood.join().unwrap();

    let allowed = MESSAGES_AT_ONCE + (started.elapsed().as_secs() as u32 + 1) * MESSAGES_PER_SECOND;
    assert!((MESSAGES_AT_ONCE / 2..=allowed).contains(&answered), "{answered} messages answered, {allowed} allowed");
    assert_eq!(connected, 2, "both are still there");
    // Beside the phones' lines there are those of the computer itself: started, and twice pairing.
    assert!(lines.load(Ordering::SeqCst) <= PHONE_LOG_LINES_PER_MINUTE + 10, "{} lines", lines.load(Ordering::SeqCst));
}
