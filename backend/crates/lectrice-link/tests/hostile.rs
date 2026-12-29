//! Malicious peers: a paired phone, a stranger on the network, and a paired computer that
//! misbehave must not crash the other side, grow its memory, hold its slots or get more than the protocol gives.

mod support;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use lectrice_link::client::{ClientEvent, ClosedReason, Session};
use lectrice_link::limits::{
    CLIP_CHUNK_BYTES, MAX_CLIP_SECONDS, MAX_ENDING_SESSIONS, MAX_HALF_OPEN_PER_ADDRESS, MAX_ITEMS_PER_BATCH, MAX_QUEUED_ITEMS_PER_PHONE, MAX_SPOKEN_LENGTH,
    PHONE_ITEMS_PER_MINUTE, SESSION_PROLOGUE, Timing,
};
use lectrice_link::server::{GatePriority, PairingStatus, ServerEvent};
use lectrice_link::testing::{Faults, FaultyLink, RawComputer, RawPhone};
use lectrice_link::{
    ByeReason, ClientMessage, ClipChunk, EngineOffer, Item, Load, Make, Open, Ready, ServerMessage, StaticKeys, Welcome, decode_client_message, encode_clip,
};
use support::*;

const WAIT: Duration = Duration::from_secs(20);
/// Floods need time in a debug build.
const FLOOD_WAIT: Duration = Duration::from_secs(60);

/// Nothing here gives up on its own within a test: what ends a session must be the rule under test, not a
/// one-second silence on a busy machine or a write that stalled.
fn patient() -> Timing {
    Timing { handshake: Duration::from_secs(10), dead_after: Duration::from_secs(30), write_stall: Duration::from_secs(120), ..timing() }
}

fn patient_computer() -> Computer {
    Computer::start_with(Duration::ZERO, patient())
}

fn patient_phone(name: &str) -> Phone {
    let mut phone = Phone::new(name);
    phone.config.timing = patient();
    phone
}

fn paired() -> (Computer, Phone) {
    let computer = patient_computer();
    let mut phone = patient_phone("Test phone");
    phone.pair_with(&computer, computer.address);
    (computer, phone)
}

fn raw_session(computer: &Computer, phone: &Phone) -> RawPhone {
    let (raw, answer) = RawPhone::connect(computer.address, &phone.keys, phone.computer_key.as_ref().unwrap(), "Test phone").unwrap();
    assert!(matches!(answer, ServerMessage::Welcome(_)), "{answer:?}");
    raw
}

fn long_item(item_id: u32) -> Item {
    Item { item_id, voice_id: VOICE.into(), text: format!("{item_id} {}", "word ".repeat(MAX_SPOKEN_LENGTH / 5 - 4)), urgent: false }
}

/// Someone on the path between the phone and the computer: passes bytes on and can send the phone's last chunk again.
struct Recorder {
    address: SocketAddr,
    last_to_computer: Arc<Mutex<Vec<u8>>>,
    to_computer: Arc<Mutex<Option<TcpStream>>>,
}

impl Recorder {
    fn between(computer: SocketAddr) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let last_to_computer = Arc::new(Mutex::new(Vec::new()));
        let to_computer = Arc::new(Mutex::new(None));
        let (last, upstream_slot) = (last_to_computer.clone(), to_computer.clone());
        thread::spawn(move || {
            let (mut phone_side, _) = listener.accept().unwrap();
            let mut computer_side = TcpStream::connect(computer).unwrap();
            *upstream_slot.lock().unwrap() = Some(computer_side.try_clone().unwrap());
            let (mut back_from, mut back_to) = (computer_side.try_clone().unwrap(), phone_side.try_clone().unwrap());
            thread::spawn(move || {
                let _ = std::io::copy(&mut back_from, &mut back_to);
                let _ = back_to.shutdown(std::net::Shutdown::Both);
            });
            let mut chunk = [0u8; 4096];
            while let Ok(read @ 1..) = phone_side.read(&mut chunk) {
                *last.lock().unwrap() = chunk[..read].to_vec();
                if computer_side.write_all(&chunk[..read]).is_err() {
                    break;
                }
            }
        });
        Self { address, last_to_computer, to_computer }
    }

    fn replay_last_frame_to_computer(&mut self) {
        let frame = self.last_to_computer.lock().unwrap().clone();
        assert!(!frame.is_empty());
        self.to_computer.lock().unwrap().as_mut().unwrap().write_all(&frame).unwrap();
    }
}

// ---- A paired phone that misbehaves ----

/// Asks for long sentences and reads none of the clips, until the computer makes no more of them. Each clip is about a megabyte.
fn leave_unread(computer: &Computer, raw: &mut RawPhone) -> u32 {
    let made = || computer.engine.made.load(Ordering::SeqCst) as u32;
    let before = made();
    let clips = MAX_ITEMS_PER_BATCH as u32;
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    raw.send(&ClientMessage::Make(Make { batch_id: 1, items: (0..clips).map(long_item).collect() })).unwrap();
    let is_done = || {
        // It has to show that it is alive.
        raw.send(&ClientMessage::Ping { t_ms: 0 }).unwrap();
        made() > before && computer.server().sessions().iter().all(|session| session.queued == 0 && !session.making)
    };
    assert!(wait_until(FLOOD_WAIT, is_done));
    assert!(made() - before < clips, "more than the sockets hold is waiting");
    made() - before
}

/// The connections of a phone that comes back and never reads would pile up, each with all that waits for it.
#[test]
fn a_phone_that_comes_back_again_and_again_leaves_no_old_sessions_behind() {
    let (computer, phone) = paired();
    let mut left = Vec::new();
    for _ in 0..3 {
        let mut raw = raw_session(&computer, &phone);
        leave_unread(&computer, &mut raw);
        left.push(raw);
        assert!(wait_until(Duration::from_secs(2), || computer.server().sessions().len() == 1), "{} sessions", computer.server().sessions().len());
    }
}

/// An old session can't end while the computer loads a model for it. A phone that comes back much too fast doesn't make them pile up.
#[test]
fn a_phone_has_only_a_few_old_sessions_that_are_still_busy_and_is_let_in_when_they_are_gone() {
    let (computer, phone) = paired();
    computer.engine.opening_ms.store(6_000, Ordering::SeqCst);
    let mut left = Vec::new();
    for _ in 0..10 {
        let mut raw = raw_session(&computer, &phone);
        let _ = raw.send(&ClientMessage::Open(open_request()));
        left.push(raw);
        assert!(computer.server().sessions().len() <= MAX_ENDING_SESSIONS + 1, "{} sessions", computer.server().sessions().len());
    }

    computer.engine.opening_ms.store(0, Ordering::SeqCst);
    assert!(wait_until(WAIT, || computer.server().sessions().len() <= 1));
    let session = phone.connect(computer.address).unwrap();
    session.open(open_request(), WAIT).unwrap();
    session.make(Make { batch_id: 1, items: vec![item(1, true)] }).unwrap();
    assert!(matches!(next_result(&session, WAIT), Some(ClientEvent::Clip { item_id: 1, .. })));
}

/// "Forget" and a change of the model reach a phone also when much is waiting for it, and end the session when it doesn't listen.
#[test]
fn a_session_that_the_computer_ends_says_goodbye_before_all_that_waits_and_is_gone_soon() {
    for reads in [true, false] {
        let (computer, phone) = paired();
        let mut raw = raw_session(&computer, &phone);
        let made = leave_unread(&computer, &mut raw);
        assert!(computer.server().forget(&phone.keys.peer_id()).unwrap());
        if reads {
            let mut clips = 0;
            loop {
                match raw.receive(WAIT).unwrap() {
                    ServerMessage::Bye(reason) => break assert_eq!(reason, ByeReason::Unpaired),
                    message => clips += u32::from(matches!(message, ServerMessage::Clip(ClipChunk { last: true, .. }))),
                }
            }
            assert!(clips < made, "{clips} of {made} clips came before the goodbye");
        }
        assert!(wait_until(WAIT, || computer.server().sessions().is_empty()), "reads: {reads}");
    }
}

/// On a weak network a connection stops without a word, and the phone comes back while the computer still thinks it is there. It gets what it
/// asks for each time, also while the computer makes an audiobook of its own.
#[test]
fn a_phone_on_a_weak_network_is_let_in_and_helped_each_time_it_comes_back() {
    let (computer, phone) = paired();
    let (exporting, export) = own_export(&computer);
    let mut lines = Vec::new();
    for round in 0..12 {
        let line = FaultyLink::start(computer.address).unwrap();
        let session = phone.connect(line.address()).unwrap_or_else(|error| panic!("round {round}: {error}"));
        session.open(open_request(), WAIT).unwrap();
        let first = round * 4;
        session.make(Make { batch_id: 1, items: (first..first + 4).map(|id| item(id, id == first)).collect() }).unwrap();
        for id in first..first + 4 {
            assert!(matches!(next_result(&session, WAIT), Some(ClientEvent::Clip { item_id, .. }) if item_id == id), "round {round}, sentence {id}");
        }
        line.set(Faults { stall: true, ..Faults::default() });
        lines.push((line, session));
        thread::sleep(Duration::from_millis(250));
    }
    exporting.store(false, Ordering::SeqCst);
    export.join().unwrap();
}

#[test]
fn a_new_connection_is_no_new_budget() {
    let (computer, phone) = paired();
    let (exporting, export) = own_export(&computer);
    let mut first = raw_session(&computer, &phone);
    first.send(&ClientMessage::Open(open_request())).unwrap();
    ask_all(&mut first, 0..BUDGET, false);
    assert_eq!(answers(&mut first, BUDGET), (BUDGET, 0));
    drop(first);

    let mut second = raw_session(&computer, &phone);
    second.send(&ClientMessage::Open(open_request())).unwrap();
    ask_all(&mut second, BUDGET..BUDGET + 4, false);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(computer.engine.made.load(Ordering::SeqCst), BUDGET as usize, "the export goes first");

    exporting.store(false, Ordering::SeqCst);
    export.join().unwrap();
    // Ten seconds after the last own speech; the phone shows meanwhile that it is there.
    let started = Instant::now();
    while computer.engine.made.load(Ordering::SeqCst) < BUDGET as usize + 4 && started.elapsed() < WAIT {
        second.send(&ClientMessage::Ping { t_ms: 0 }).unwrap();
        thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(answers(&mut second, 4), (4, 0), "and then the phone's");
}

#[test]
fn a_phone_that_never_reads_its_clips_stops_getting_them_made() {
    let (computer, phone) = paired();
    let mut raw = raw_session(&computer, &phone);
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    let items = (MAX_ITEMS_PER_BATCH * 3) as u32;
    for batch in 0..3u32 {
        let first = batch * MAX_ITEMS_PER_BATCH as u32;
        raw.send(&ClientMessage::Make(Make { batch_id: batch, items: (first..first + MAX_ITEMS_PER_BATCH as u32).map(long_item).collect() })).unwrap();
    }
    // Each clip is 1-2 MB of FLAC. Unread, they fill the sockets and then the 8 MB backlog; the rest are refused
    // (`HelperBusy`) without being made. The phone keeps saying it is alive, so the session stays.
    let made = || computer.engine.made.load(Ordering::SeqCst);
    let drained = || computer.server().sessions().first().is_some_and(|session| session.queued == 0 && !session.making);
    let started = Instant::now();
    while !drained() && started.elapsed() < FLOOD_WAIT {
        raw.send(&ClientMessage::Ping { t_ms: 0 }).unwrap();
        thread::sleep(Duration::from_millis(50));
    }
    assert!(drained(), "the queue was worked off while the session stayed");
    assert!(made() < items as usize / 2, "{} of {items} clips were made for a phone that reads nothing", made());
}

/// Asks for the items from `first` on, all at once, as no Lectrice phone does.
fn ask_all(raw: &mut RawPhone, items: std::ops::Range<u32>, urgent: bool) {
    let items: Vec<_> = items.map(|id| item(id, urgent)).collect();
    for (batch, items) in items.chunks(MAX_ITEMS_PER_BATCH).enumerate() {
        raw.send(&ClientMessage::Make(Make { batch_id: batch as u32, items: items.to_vec() })).unwrap();
    }
}

/// Reads until so many items have their answer: how many clips came, and how many were refused as `HelperBusy`.
fn answers(raw: &mut RawPhone, count: u32) -> (u32, u32) {
    let (mut clips, mut busy) = (0, 0);
    while clips + busy < count {
        match raw.receive(WAIT).unwrap() {
            ServerMessage::Clip(ClipChunk { last: true, .. }) => clips += 1,
            ServerMessage::ItemFailed { error, .. } => {
                assert_eq!((error.name.as_str(), error.code), ("HelperBusy", 5006));
                busy += 1;
            }
            // The answer to the last ping: another one now would only go round in circles.
            ServerMessage::Pong { .. } => continue,
            _ => {}
        }
        // A hand-driven phone has to show it is alive itself, or the computer takes it for gone.
        raw.send(&ClientMessage::Ping { t_ms: 0 }).unwrap();
    }
    (clips, busy)
}

const BUDGET: u32 = PHONE_ITEMS_PER_MINUTE as u32;

/// A phone asks for its next sentences as the first ones arrive. On a fast computer that is more than the budget in a minute.
#[test]
fn a_fast_computer_with_nothing_else_to_do_makes_the_whole_plan() {
    let (computer, phone) = paired();
    let mut raw = raw_session(&computer, &phone);
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    for first in (0..2 * BUDGET).step_by(12) {
        ask_all(&mut raw, first..first + 12, false);
        assert_eq!(answers(&mut raw, 12), (12, 0), "from item {first} on");
    }
}

/// The budget keeps one phone from taking the computer's own exports and read-ahead away: what is over it waits for them.
#[test]
fn past_its_budget_a_phone_waits_for_the_computers_own_work_and_loses_nothing() {
    let (computer, phone) = paired();
    let mut raw = raw_session(&computer, &phone);
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    let (exporting, export) = own_export(&computer);

    ask_all(&mut raw, 0..BUDGET, false);
    assert_eq!(answers(&mut raw, BUDGET), (BUDGET, 0));
    ask_all(&mut raw, BUDGET..BUDGET + 12, false);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(computer.engine.made.load(Ordering::SeqCst), BUDGET as usize, "the export goes first");

    // The player stands before such a sentence: it hears at once that the phone has to make it itself.
    ask_all(&mut raw, BUDGET..BUDGET + 1, true);
    assert_eq!(answers(&mut raw, 1), (0, 1));

    exporting.store(false, Ordering::SeqCst);
    export.join().unwrap();
    let started = Instant::now();
    let mut clips = 0;
    while clips < 11 && started.elapsed() < Duration::from_secs(20) {
        raw.send(&ClientMessage::Ping { t_ms: 0 }).unwrap();
        clips += u32::from(matches!(raw.receive(WAIT).unwrap(), ServerMessage::Clip(ClipChunk { last: true, .. })));
    }
    assert_eq!((clips, computer.engine.made.load(Ordering::SeqCst)), (11, BUDGET as usize + 11), "all but the refused one come after the export");
}

/// The computer's own export, until it is told to stop.
fn own_export(computer: &Computer) -> (Arc<AtomicBool>, thread::JoinHandle<()>) {
    let exporting = Arc::new(AtomicBool::new(true));
    let export = thread::spawn({
        let (gate, exporting) = (computer.gate.clone(), exporting.clone());
        move || {
            while exporting.load(Ordering::SeqCst) {
                drop(gate.acquire(GatePriority::OwnExport));
                thread::sleep(Duration::from_millis(1));
            }
        }
    });
    assert!(wait_until(WAIT, || computer.gate.own_active_within(Duration::from_secs(1))));
    (exporting, export)
}

/// Not only the number of the sentences counts, also how long the voice worked for them.
#[test]
fn after_much_work_for_a_phone_its_plan_waits_for_the_computers_own_and_what_its_player_needs_does_not() {
    let (computer, phone) = paired();
    let mut raw = raw_session(&computer, &phone);
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    let (exporting, export) = own_export(&computer);
    let made = || computer.engine.made.load(Ordering::SeqCst);

    raw.send(&ClientMessage::Make(Make { batch_id: 0, items: vec![Item { text: "SLOW".into(), ..item(0, false) }] })).unwrap();
    ask_all(&mut raw, 1..3, false);
    let started = Instant::now();
    while made() == 0 && started.elapsed() < SLOW * 2 {
        raw.send(&ClientMessage::Ping { t_ms: 0 }).unwrap();
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(Duration::from_millis(300));
    assert_eq!(made(), 1, "its plan waits");
    ask_all(&mut raw, 3..4, true);
    assert!(wait_until(WAIT, || made() == 2), "its player doesn't");

    exporting.store(false, Ordering::SeqCst);
    export.join().unwrap();
    assert_eq!(answers(&mut raw, 4), (4, 0), "and nothing was refused");
}

/// Nothing goes before a sentence that has begun, so a very long one isn't begun at all.
#[test]
fn a_text_that_is_too_long_is_refused_before_the_voice_works_on_it() {
    let (computer, phone) = paired();
    let mut raw = raw_session(&computer, &phone);
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    let texts = ["a".repeat(MAX_SPOKEN_LENGTH), "a".repeat(MAX_SPOKEN_LENGTH + 1), "9 ".repeat(MAX_SPOKEN_LENGTH / 6), "A lamp.".to_string()];
    let items = (0..).zip(&texts).map(|(id, text)| Item { text: text.clone(), ..item(id, id % 2 == 0) }).collect();
    raw.send(&ClientMessage::Make(Make { batch_id: 1, items })).unwrap();

    let (mut clips, mut refused) = (Vec::new(), Vec::new());
    while clips.len() + refused.len() < texts.len() {
        match raw.receive(WAIT).unwrap() {
            ServerMessage::Clip(ClipChunk { last: true, item_id, .. }) => clips.push(item_id),
            // The phones that are out there know this answer.
            ServerMessage::ItemFailed { item_id, error } if (error.name.as_str(), error.code) == ("SpeechSynthesisFailed", 2003) => refused.push(item_id),
            _ => {}
        }
    }
    clips.sort_unstable();
    assert_eq!((clips, refused, computer.engine.made.load(Ordering::SeqCst)), (vec![0, 3], vec![1, 2], 2));
}

/// Whatever a phone has waiting, the computer's own listener goes next.
#[test]
fn a_long_queue_of_a_phone_keeps_the_computers_listener_waiting_for_one_sentence_at_most() {
    const MAKING: Duration = Duration::from_millis(300);
    let computer = Computer::start_with(MAKING, patient());
    let mut phone = patient_phone("Test phone");
    phone.pair_with(&computer, computer.address);
    let mut raw = raw_session(&computer, &phone);
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    ask_all(&mut raw, 0..MAX_QUEUED_ITEMS_PER_PHONE as u32, true);
    assert!(wait_until(WAIT, || computer.server().sessions().iter().any(|session| session.making)));
    for _ in 0..4 {
        let before = computer.engine.made.load(Ordering::SeqCst);
        drop(computer.gate.acquire(GatePriority::OwnNow));
        assert!(computer.engine.made.load(Ordering::SeqCst) <= before + 1);
        thread::sleep(MAKING / 2);
    }
}

#[test]
fn items_past_the_ones_that_may_wait_are_refused_as_helper_busy() {
    let (computer, phone) = paired();
    let mut raw = raw_session(&computer, &phone);
    raw.send(&ClientMessage::Open(open_request())).unwrap();
    let own = computer.gate.acquire(GatePriority::OwnNow);
    ask_all(&mut raw, 0..1, false);
    assert!(wait_until(WAIT, || computer.server().sessions().iter().any(|session| session.making)));

    let (waiting, refused) = (MAX_QUEUED_ITEMS_PER_PHONE as u32, 40);
    ask_all(&mut raw, 1..1 + waiting + refused, false);

    assert_eq!(answers(&mut raw, refused), (0, refused));
    assert_eq!(computer.server().sessions()[0].queued, waiting as usize);
    drop(own);
}

#[test]
fn garbage_inside_the_channel_ends_only_that_session() {
    let (computer, phone) = paired();
    let mut other = patient_phone("Other phone");
    other.pair_with(&computer, computer.address);
    let healthy = other.open_session(computer.address);

    let oversized_name = ClientMessage::Hello(lectrice_link::Hello { proto_minor: 0, app_version: "1".into(), device_name: "x".repeat(500) });
    let second_hello = ClientMessage::Hello(lectrice_link::Hello { proto_minor: 0, app_version: "1".into(), device_name: "Phone".into() });
    let empty_make = ClientMessage::Make(Make { batch_id: 1, items: Vec::new() });
    let control_name = ClientMessage::Hello(lectrice_link::Hello { proto_minor: 0, app_version: "1".into(), device_name: "Pho\u{202e}ne\n".into() });
    assert!(decode_client_message(&[0xff; 64]).is_err());
    for attack in 0..6 {
        let mut raw = raw_session(&computer, &phone);
        match attack {
            0 => raw.send_plaintext(&[0xff; 64]).unwrap(),
            1 => raw.send(&oversized_name).unwrap(),
            2 => raw.send(&second_hello).unwrap(),
            3 => raw.send(&empty_make).unwrap(),
            4 => raw.send(&control_name).unwrap(),
            // A forged frame: not encrypted with the session keys.
            _ => raw.send_raw_frame(&[7u8; 48]).unwrap(),
        }
        assert!(raw.is_closed_within(WAIT), "attack {attack} ends the session");
    }
    healthy.make(Make { batch_id: 1, items: vec![item(1, true)] }).unwrap();
    assert!(matches!(next_result(&healthy, WAIT), Some(ClientEvent::Clip { item_id: 1, .. })), "the other phone is still served");
}

#[test]
fn a_replayed_or_reordered_frame_ends_the_session() {
    let (computer, phone) = paired();
    let mut recorder = Recorder::between(computer.address);
    let (mut raw, _) = RawPhone::connect(recorder.address, &phone.keys, phone.computer_key.as_ref().unwrap(), "Test phone").unwrap();
    raw.send(&ClientMessage::Ping { t_ms: 1 }).unwrap();
    assert!(matches!(raw.receive(WAIT).unwrap(), ServerMessage::Pong { t_ms: 1 }));
    // The attacker on the path sends the phone's last frame (the ping) once more.
    recorder.replay_last_frame_to_computer();
    assert!(raw.is_closed_within(WAIT), "a replayed frame fails to decrypt and the session ends");
    assert!(wait_until(WAIT, || computer.server().sessions().is_empty()));
}

// ---- A stranger on the network ----

#[test]
fn a_replayed_handshake_gets_no_session_and_frees_its_slot() {
    let (computer, phone) = paired();
    let original = RawPhone::handshake(computer.address, &phone.keys, phone.computer_key.as_ref().unwrap()).unwrap();
    let mut replay = TcpStream::connect(computer.address).unwrap();
    replay.write_all(SESSION_PROLOGUE).unwrap();
    replay.write_all(original.first_handshake_frame()).unwrap();
    // The computer answers the handshake (it can't tell yet), but without the phone's key no `Hello` can follow.
    replay.write_all(&[0, 20]).unwrap();
    replay.write_all(&[9u8; 20]).unwrap();
    replay.set_read_timeout(Some(WAIT)).unwrap();
    let mut rest = Vec::new();
    let _ = replay.read_to_end(&mut rest);
    assert!(computer.server().sessions().is_empty());
    assert!(!computer.events.any(|event| matches!(event, ServerEvent::SessionStarted { .. })));
    drop(original);
    // The slots are free again: the real phone connects.
    assert!(wait_until(WAIT, || phone.connect(computer.address).is_ok()));
}

#[test]
fn one_address_cannot_hold_every_half_open_slot() {
    let (computer, _phone) = paired();
    let stallers: Vec<TcpStream> = (0..MAX_HALF_OPEN_PER_ADDRESS + 3).map(|_| TcpStream::connect(computer.address).unwrap()).collect();
    thread::sleep(Duration::from_millis(300));
    let refused = stallers
        .iter()
        .filter(|stream| {
            stream.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
            let mut byte = [0u8; 1];
            // Closed by the computer at once: end of stream (or a reset).
            !matches!((&**stream).read(&mut byte), Err(ref error) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
        })
        .count();
    assert_eq!(refused, 3, "connections past the per-address limit are closed at once");
}

#[test]
fn stalled_and_garbage_pairing_attempts_are_not_wrong_codes_and_leave_no_phone() {
    let computer = patient_computer();
    let code = computer.open_pairing();
    for garbage in [&b""[..], &[0, 3, 1, 2, 3][..], &[0xff; 40][..]] {
        let mut stream = TcpStream::connect(computer.address).unwrap();
        stream.write_all(lectrice_link::limits::PAIR_PROLOGUE).unwrap();
        stream.write_all(garbage).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        let mut rest = Vec::new();
        let _ = stream.read_to_end(&mut rest);
    }
    assert!(wait_until(WAIT, || matches!(computer.server().pairing_status(), PairingStatus::Showing { wrong_codes: 0, ref trying, .. } if trying.is_empty())));
    assert!(computer.peers.peers.lock().unwrap().is_empty());
    // The real phone still pairs with the same code.
    let phone = patient_phone("Test phone");
    assert!(lectrice_link::client::pair(computer.address, &code, &phone.keys, &phone.config).is_ok());
}

#[test]
fn an_unpaired_key_is_told_so_and_then_backed_off() {
    let (computer, phone) = paired();
    let stranger = StaticKeys::generate().unwrap();
    for _ in 0..3 {
        let (_, answer) = RawPhone::connect(computer.address, &stranger, phone.computer_key.as_ref().unwrap(), "Stranger").unwrap();
        assert!(matches!(answer, ServerMessage::Bye(ByeReason::Unpaired)), "{answer:?}");
    }
    // The fourth try from this address is closed before the handshake.
    assert!(RawPhone::connect(computer.address, &stranger, phone.computer_key.as_ref().unwrap(), "Stranger").is_err());
    assert!(computer.server().sessions().is_empty());
}

// ---- A paired computer that misbehaves ----

fn welcome() -> Welcome {
    let offer = EngineOffer { engine_id: ENGINE_ID.into(), revision: REVISION.into(), installed: true, sample_rate: SAMPLE_RATE };
    Welcome { proto_minor: 0, app_version: "0.2.0".into(), computer_name: "Test laptop".into(), engines: vec![offer] }
}

fn ready(sample_rate: u32) -> ServerMessage {
    ServerMessage::Ready(Ready { engine_id: ENGINE_ID.into(), revision: REVISION.into(), sample_rate, voices: vec![VOICE.into()] })
}

/// A phone session against a hand-driven computer; `drive` runs on the computer's side.
fn against_raw_computer(drive: impl FnOnce(lectrice_link::testing::RawComputerSession) + Send + 'static) -> (Session, thread::JoinHandle<()>) {
    let keys = StaticKeys::generate().unwrap();
    let computer = RawComputer::bind(keys.clone()).unwrap();
    let address = computer.address().unwrap();
    let driver = thread::spawn(move || drive(computer.accept(welcome()).unwrap()));
    let phone = patient_phone("Test phone");
    let session = Session::connect(address, &phone.keys, keys.public(), &phone.config).unwrap();
    (session, driver)
}

fn closed_reason(session: &Session) -> ClosedReason {
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        if let Some(ClientEvent::Closed(reason)) = session.next_event(Duration::from_millis(100)) {
            return reason;
        }
    }
    panic!("the session didn't close");
}

#[test]
fn a_made_up_sample_rate_is_refused_before_any_clip_is_sized_by_it() {
    for rate in [0, 7_999, 48_001, u32::MAX] {
        let (session, driver) = against_raw_computer(move |mut computer| {
            let _ = computer.receive(WAIT);
            let _ = computer.send(&ready(rate));
            let _ = computer.receive(WAIT);
        });
        assert!(session.open(open_request(), Duration::from_secs(2)).is_err(), "{rate} Hz");
        assert!(matches!(closed_reason(&session), ClosedReason::Broken(_)));
        drop(session);
        driver.join().unwrap();
    }
}

#[test]
fn a_clip_longer_than_its_text_allows_is_refused() {
    let (session, driver) = against_raw_computer(|mut computer| {
        let _ = computer.receive(WAIT);
        computer.send(&ready(SAMPLE_RATE)).unwrap();
        let _ = computer.receive(WAIT);
        // A short sentence may be 10 s long; this clip claims 11 s.
        let samples = SAMPLE_RATE * 11;
        let flac = encode_clip(&vec![0i16; samples as usize], SAMPLE_RATE).unwrap();
        let _ = computer.send(&ServerMessage::Clip(ClipChunk { item_id: 1, sample_rate: SAMPLE_RATE, samples, make_ms: 1, seq: 0, last: true, flac }));
        let _ = computer.receive(WAIT);
    });
    session.open(open_request(), WAIT).unwrap();
    session.make(Make { batch_id: 1, items: vec![item(1, true)] }).unwrap();
    assert!(matches!(closed_reason(&session), ClosedReason::Broken(_)));
    drop(session);
    driver.join().unwrap();
}

/// A clip of an item the phone never asked for (or has cancelled) is read and dropped, but only up to the longest clip
/// there is: a longer one, or more bytes than that clip can need, ends the session.
#[test]
fn a_clip_nobody_asked_for_is_held_to_the_longest_clip() {
    for attack in 0..2 {
        let (session, driver) = against_raw_computer(move |mut computer| {
            let _ = computer.receive(WAIT);
            computer.send(&ready(SAMPLE_RATE)).unwrap();
            let chunk = |seq: u16, samples: u32, flac: Vec<u8>| {
                ServerMessage::Clip(ClipChunk { item_id: 99, sample_rate: SAMPLE_RATE, samples, make_ms: 1, seq, last: false, flac })
            };
            let longest = MAX_CLIP_SECONDS * SAMPLE_RATE;
            match attack {
                0 => drop(computer.send(&chunk(0, longest + 1, vec![0u8; 16]))),
                _ => {
                    let most_bytes = longest as usize * 2 + 8 * 1024;
                    for seq in 0..=(most_bytes / CLIP_CHUNK_BYTES) as u16 {
                        if computer.send(&chunk(seq, longest, vec![0u8; CLIP_CHUNK_BYTES])).is_err() {
                            break;
                        }
                    }
                }
            }
            while computer.receive(WAIT).is_ok() {}
        });
        session.open(open_request(), WAIT).unwrap();
        assert!(matches!(closed_reason(&session), ClosedReason::Broken(_)), "attack {attack}");
        drop(session);
        driver.join().unwrap();
    }
}

#[test]
fn a_clip_that_lies_about_its_length_or_never_ends_is_refused() {
    for attack in 0..3 {
        let (session, driver) = against_raw_computer(move |mut computer| {
            let _ = computer.receive(WAIT);
            computer.send(&ready(SAMPLE_RATE)).unwrap();
            let _ = computer.receive(WAIT);
            let flac = encode_clip(&vec![100i16; 24_000], SAMPLE_RATE).unwrap();
            let chunk = |seq: u16, samples: u32, last: bool, flac: Vec<u8>| {
                ServerMessage::Clip(ClipChunk { item_id: 1, sample_rate: SAMPLE_RATE, samples, make_ms: 1, seq, last, flac })
            };
            match attack {
                // The header says 1 000 samples, the FLAC holds 24 000.
                0 => drop(computer.send(&chunk(0, 1_000, true, flac))),
                // Chunks out of order.
                1 => drop(computer.send(&chunk(1, 24_000, true, flac))),
                // Never-ending chunks: more bytes than a 10 s clip can need.
                _ => {
                    for seq in 0..40u16 {
                        if computer.send(&chunk(seq, 24_000, false, vec![0u8; 60_000])).is_err() {
                            break;
                        }
                    }
                }
            }
            let _ = computer.receive(WAIT);
        });
        session.open(open_request(), WAIT).unwrap();
        session.make(Make { batch_id: 1, items: vec![item(1, true)] }).unwrap();
        assert!(matches!(closed_reason(&session), ClosedReason::Broken(_)), "attack {attack}");
        drop(session);
        driver.join().unwrap();
    }
}

#[test]
fn unasked_clips_and_failures_never_reach_the_app() {
    let (session, driver) = against_raw_computer(|mut computer| {
        let _ = computer.receive(WAIT);
        computer.send(&ready(SAMPLE_RATE)).unwrap();
        let flac = encode_clip(&vec![100i16; 2_400], SAMPLE_RATE).unwrap();
        for item_id in 100..120 {
            let clip = ClipChunk { item_id, sample_rate: SAMPLE_RATE, samples: 2_400, make_ms: 1, seq: 0, last: true, flac: flac.clone() };
            computer.send(&ServerMessage::Clip(clip)).unwrap();
            computer.send(&ServerMessage::ItemFailed { item_id, error: lectrice_link::ItemError { name: "Internal".into(), code: 9999 } }).unwrap();
        }
        computer.send(&ServerMessage::Bye(ByeReason::Quit)).unwrap();
        // Until the phone has hung up: closing with one of its pings unread would reset the connection and could
        // cost it the messages above.
        while computer.receive(WAIT).is_ok() {}
    });
    session.open(open_request(), WAIT).unwrap();
    let mut events = Vec::new();
    while let Some(event) = session.next_event(WAIT) {
        let closed = matches!(event, ClientEvent::Closed(_));
        events.push(event);
        if closed {
            break;
        }
    }
    assert_eq!(events, vec![ClientEvent::Closed(ClosedReason::Bye(ByeReason::Quit))]);
    driver.join().unwrap();
}

#[test]
fn floods_of_open_replies_and_load_messages_are_not_queued() {
    let (session, driver) = against_raw_computer(|mut computer| {
        for _ in 0..2_000 {
            if computer.send(&ServerMessage::Load(Load { queue_items: 1, own_listener: true })).is_err() {
                return;
            }
        }
        for _ in 0..50 {
            if computer.send(&ready(SAMPLE_RATE)).is_err() {
                return;
            }
        }
        let _ = computer.receive(WAIT);
    });
    // The app is slow to look: meanwhile only a few `Load`s are kept, and the unasked `Open` answers end the session
    // instead of piling up.
    thread::sleep(Duration::from_secs(1));
    let mut loads = 0;
    let reason = loop {
        match session.next_event(WAIT) {
            Some(ClientEvent::Load(_)) => loads += 1,
            Some(ClientEvent::Closed(reason)) => break reason,
            Some(other) => panic!("{other:?}"),
            None => panic!("the session didn't close"),
        }
    };
    assert!(matches!(reason, ClosedReason::Broken(_)), "{reason:?}");
    assert!((1..=8).contains(&loads), "{loads} of 2000 Load messages were queued");
    drop(session);
    driver.join().unwrap();
}

#[test]
fn an_open_answer_for_another_engine_is_the_callers_to_refuse() {
    // The link hands the answer over; `LinkSpeechHelper` (lectrice-infra) compares it with the phone's engine.
    let (session, driver) = against_raw_computer(|mut computer| {
        let _ = computer.receive(WAIT);
        let other = Ready { engine_id: "another-engine".into(), revision: "r9".into(), sample_rate: 22_050, voices: Vec::new() };
        let _ = computer.send(&ServerMessage::Ready(other));
        let _ = computer.receive(WAIT);
    });
    let answer = session.open(Open { engine_id: ENGINE_ID.into(), revision: REVISION.into(), voice_ids: Vec::new() }, WAIT).unwrap();
    assert_eq!(answer.engine_id, "another-engine");
    drop(session);
    driver.join().unwrap();
}
