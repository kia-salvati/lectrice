//! Link-drop tests through `FaultyLink`: cuts, stalls, cuts mid-chunk, a slow and jittery link. The
//! phone side here is a small filler loop like `HelperFill`: keep a few items in flight, reconnect after a drop, ask
//! again for what didn't arrive. The player and virtual-clock assertions (1 000 runs) are in `lectrice-app`'s
//! `speech/helper_sim.rs`; the real `HelperFill` over this link is `lectrice-infra/tests/helper_link.rs`.

mod support;

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use lectrice_link::client::{ClientEvent, ClosedReason, Session};
use lectrice_link::server::ServerEvent;
use lectrice_link::testing::{Direction, Faults, FaultyLink};
use lectrice_link::{ByeReason, Make, pcm16_from_f32};
use support::*;

const IN_FLIGHT: usize = 6;

/// What the phone's cache would hold: the first clip per item wins; a second must be identical.
#[derive(Default)]
struct Cache {
    clips: HashMap<u32, Vec<i16>>,
    duplicates: usize,
}

impl Cache {
    fn put(&mut self, item_id: u32, samples: Vec<i16>) {
        let expected: Vec<i16> = fake_samples(&sentence(item_id)).into_iter().map(pcm16_from_f32).collect();
        assert_eq!(samples, expected, "item {item_id}: never a partial or wrong clip");
        if let Some(existing) = self.clips.get(&item_id) {
            assert_eq!(existing, &samples);
            self.duplicates += 1;
        } else {
            self.clips.insert(item_id, samples);
        }
    }
}

/// Fills items `1..=count` through `address`, reconnecting after drops, until all are cached or `budget` runs out.
fn fill(phone: &Phone, address: std::net::SocketAddr, count: u32, budget: Duration, mut on_tick: impl FnMut(&Cache)) -> (Cache, usize) {
    let deadline = Instant::now() + budget;
    let mut cache = Cache::default();
    let mut reconnects = 0;
    let mut batch = 0;
    while cache.clips.len() < count as usize && Instant::now() < deadline {
        on_tick(&cache);
        let Ok(session) = phone.connect(address) else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        if session.open(open_request(), Duration::from_secs(2)).is_err() {
            continue;
        }
        reconnects += 1;
        run_session(&session, &mut cache, count, deadline, &mut batch, &mut on_tick);
    }
    (cache, reconnects)
}

fn run_session(session: &Session, cache: &mut Cache, count: u32, deadline: Instant, batch: &mut u32, on_tick: &mut impl FnMut(&Cache)) {
    let mut asked: Vec<u32> = Vec::new();
    loop {
        on_tick(cache);
        if cache.clips.len() == count as usize || Instant::now() >= deadline {
            return;
        }
        asked.retain(|id| !cache.clips.contains_key(id));
        if asked.len() < IN_FLIGHT / 2 {
            let wanted: Vec<u32> = (1..=count).filter(|id| !cache.clips.contains_key(id) && !asked.contains(id)).take(IN_FLIGHT - asked.len()).collect();
            if !wanted.is_empty() {
                *batch += 1;
                if session.make(Make { batch_id: *batch, items: wanted.iter().map(|id| item(*id, false)).collect() }).is_err() {
                    return;
                }
                asked.extend(wanted);
            }
        }
        match session.next_event(Duration::from_millis(100)) {
            Some(ClientEvent::Clip { item_id, samples, .. }) => cache.put(item_id, samples),
            Some(ClientEvent::Closed(_)) => return,
            Some(ClientEvent::ItemFailed { item_id, .. }) => asked.retain(|id| *id != item_id),
            Some(ClientEvent::Load(_)) | None => {}
        }
    }
}

fn paired_through_proxy(delay: Duration) -> (Computer, Phone, FaultyLink) {
    let computer = Computer::start(delay);
    let link = FaultyLink::start(computer.address).unwrap();
    let mut phone = Phone::new("Test phone");
    phone.pair_with(&computer, link.address());
    (computer, phone, link)
}

#[test]
fn random_cuts_never_lose_corrupt_or_split_a_clip() {
    let mut seed = 0x1234_5678_u64;
    for run in 0..12 {
        let (_computer, phone, link) = paired_through_proxy(Duration::from_millis(2));
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        // Cut once the phone has 1–30 clips, for 100–400 ms.
        let cut_after_clips = 1 + (seed % 30) as usize;
        let cut_for = Duration::from_millis(100 + (seed >> 8) % 300);
        let mut cut_since: Option<Instant> = None;
        let mut done = false;
        let (cache, reconnects) = fill(&phone, link.address(), 40, Duration::from_secs(20), |cache| {
            if !done && cut_since.is_none() && cache.clips.len() >= cut_after_clips {
                link.cut();
                cut_since = Some(Instant::now());
            } else if !done && cut_since.is_some_and(|since| since.elapsed() >= cut_for) {
                link.heal();
                done = true;
            }
        });
        assert_eq!(cache.clips.len(), 40, "run {run}: everything arrived after the cut");
        assert!(reconnects >= 2, "run {run}: the cut ended a session");
    }
}

/// A voice change cancels every item, also one whose long clip is already on its way. Its chunks are read and dropped within
/// the bound of any clip: the link stays up.
#[test]
fn a_long_clip_that_arrives_after_its_item_was_cancelled_keeps_the_link() {
    let (_computer, phone, link) = paired_through_proxy(Duration::from_millis(40));
    let session = phone.open_session(link.address());
    let long = lectrice_link::Item { item_id: 7, voice_id: VOICE.into(), text: "word ".repeat(200), urgent: true };
    session.make(Make { batch_id: 1, items: vec![long] }).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    link.set(Faults { stall: true, ..Faults::default() });
    std::thread::sleep(Duration::from_millis(200));
    session.cancel(lectrice_link::CancelScope::Batch(1)).unwrap();
    link.set(Faults::default());
    session.make(Make { batch_id: 2, items: vec![item(8, true)] }).unwrap();
    loop {
        match session.next_event(Duration::from_secs(5)).expect("a clip or the end") {
            ClientEvent::Clip { item_id: 8, .. } => break,
            ClientEvent::Clip { item_id, .. } => panic!("cancelled item {item_id} was handed over"),
            ClientEvent::Closed(reason) => panic!("the link closed: {reason:?}"),
            _ => {}
        }
    }
}

#[test]
fn a_cut_in_the_middle_of_a_clip_yields_no_partial_clip() {
    let (_computer, phone, link) = paired_through_proxy(Duration::ZERO);
    let session = phone.open_session(link.address());
    link.set(Faults { cut_after_bytes_to_phone: Some(3_000), ..Faults::default() });
    let long = lectrice_link::Item { item_id: 7, voice_id: VOICE.into(), text: "word ".repeat(200), urgent: false };
    session.make(Make { batch_id: 1, items: vec![long] }).unwrap();
    loop {
        match session.next_event(Duration::from_secs(5)).expect("the session ends") {
            ClientEvent::Clip { .. } => panic!("a clip cut mid-way must never be handed over"),
            ClientEvent::Closed(_) => break,
            _ => {}
        }
    }
    link.heal();
    let (cache, _) = fill(&phone, link.address(), 5, Duration::from_secs(10), |_| {});
    assert_eq!(cache.clips.len(), 5, "after the cut the link works again");
}

#[test]
fn a_stalled_link_is_noticed_within_the_dead_time() {
    let (_computer, phone, link) = paired_through_proxy(Duration::ZERO);
    let session = phone.open_session(link.address());
    link.set(Faults { stall: true, ..Faults::default() });
    let stalled_at = Instant::now();
    let reason = loop {
        if let ClientEvent::Closed(reason) = session.next_event(Duration::from_secs(5)).expect("the session ends") {
            break reason;
        }
    };
    assert_eq!(reason, ClosedReason::Silent);
    let noticed = stalled_at.elapsed();
    assert!(noticed <= timing().dead_after + Duration::from_millis(600), "noticed after {noticed:?}");
}

/// The computer hears of the old session's end only when the phone is back already.
#[test]
fn a_phone_that_comes_back_from_a_dead_line_is_known_as_connected_until_it_leaves() {
    let (computer, phone, link) = paired_through_proxy(Duration::ZERO);
    let _old = phone.open_session(link.address());
    link.set(Faults { stall: true, ..Faults::default() });

    let session = phone.open_session(computer.address);
    assert!(wait_until(Duration::from_secs(5), || computer.server().sessions().len() == 1));
    let is_gone = || computer.events.connected().is_empty();
    assert!(!wait_until(Duration::from_millis(500), is_gone), "it is connected and shown as gone");

    session.close(ByeReason::Idle);
    assert!(wait_until(Duration::from_secs(5), is_gone));
}

/// The computer's app writes down when it saw the phone, so it needs a moment for each event.
#[test]
fn a_phone_that_says_goodbye_and_comes_right_back_is_known_as_connected() {
    let (computer, phone, _link) = paired_through_proxy(Duration::ZERO);
    let old = phone.open_session(computer.address);
    computer.events.ending_ms.store(300, Ordering::SeqCst);

    old.close(ByeReason::Idle);
    assert!(wait_until(Duration::from_secs(5), || computer.server().sessions().is_empty()));
    let _session = phone.open_session(computer.address);

    assert!(wait_until(Duration::from_secs(5), || computer.events.any(|event| matches!(event, ServerEvent::SessionEnded { .. }))));
    assert!(wait_until(Duration::from_secs(1), || !computer.events.connected().is_empty()), "it is connected and shown as gone");
}

#[test]
fn a_one_way_cut_towards_the_phone_ends_the_session() {
    let (_computer, phone, link) = paired_through_proxy(Duration::ZERO);
    let session = phone.open_session(link.address());
    link.set(Faults { cut: Some(Direction::ToPhone), ..Faults::default() });
    session.make(Make { batch_id: 1, items: vec![item(1, false)] }).ok();
    let ended = (0..60).any(|_| matches!(session.next_event(Duration::from_millis(100)), Some(ClientEvent::Closed(_))));
    assert!(ended);
}

#[test]
fn a_slow_jittery_link_still_delivers_every_clip_intact() {
    let (_computer, phone, link) = paired_through_proxy(Duration::ZERO);
    // 128 kbit/s with 300 ± 200 ms per chunk: slower than the dead time allows, so pings must keep it alive.
    link.set(Faults { throttle: Some(16_000), latency: Duration::from_millis(30), jitter: Duration::from_millis(20), ..Faults::default() });
    let (cache, _) = fill(&phone, link.address(), 6, Duration::from_secs(30), |_| {});
    assert_eq!(cache.clips.len(), 6);
    assert_eq!(cache.duplicates, 0);
}
