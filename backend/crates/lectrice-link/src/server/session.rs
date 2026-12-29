//! One phone's session on the computer: the IK handshake, then a reader (this connection's thread) and a writer
//! thread; plus the maker that serves every session's items through the gate.

use std::collections::HashSet;
use std::net::{IpAddr, Shutdown, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use snow::Builder;
use tracing::{debug, info, warn};

use super::queue::{Queued, SessionKey};
use super::{ClipEngine, GatePriority, HalfOpen, SERVICE, ServerEvent, SessionEnd, Shared, lock};
use crate::codec;
use crate::error::{LinkError, LinkErrorName, LinkResult};
use crate::flac::{MIN_CLIP_SAMPLES, encode_clip};
use crate::frame::FrameReader;
use crate::identity::{KEY_BYTES, PeerRecord};
use crate::limits::{
    CLIP_BACKLOG_BYTES, CLIP_CHUNK_BYTES, MAX_ENDING_SESSIONS, MAX_OUTBOX_BYTES, MAX_QUEUED_ITEMS_PER_PHONE, MAX_SESSIONS, MAX_SPOKEN_LENGTH, PROTOCOL_MINOR,
    SESSION_PROLOGUE, clip_text_length, max_clip_samples, spoken_length,
};
use crate::messages::{ByeReason, CancelScope, ClientMessage, ClipChunk, Item, ItemError, Load, Make, Open, Ready, ServerMessage, Welcome, speakable_text};
use crate::noise::{Channel, IK_PARAMS, Opener, params, receive_handshake, send_handshake};
use crate::pcm::pcm16_from_f32;
use crate::socket::{monotonic_ms, receive_by, send};

const VOICE_UNKNOWN: (&str, u32) = ("VoiceUnknown", 2001);
const ENGINE_UNAVAILABLE: (&str, u32) = ("SpeechEngineUnavailable", 2002);
const SYNTHESIS_FAILED: (&str, u32) = ("SpeechSynthesisFailed", 2003);
/// More than may wait for one phone, or urgent while the computer has its own work and the phone is over its budget.
const HELPER_BUSY: (&str, u32) = (LinkErrorName::HelperBusy.as_str(), LinkErrorName::HelperBusy.code());

/// A log line about what a phone does. Only so many a minute are written.
macro_rules! phone_log {
    ($level:ident, $shared:expr, $($line:tt)+) => {
        if let Some(left_out) = $shared.phone_log.next(Instant::now()) {
            $level!(service = SERVICE, left_out, $($line)+);
        }
    };
}

fn item_error((name, code): (&str, u32)) -> ItemError {
    ItemError { name: name.into(), code }
}

/// What a waiting message counts for besides its payload.
const MESSAGE_OVERHEAD_BYTES: usize = 128;

/// Roughly what `message` holds in memory while it waits in the outbox.
fn outbox_cost(message: &ServerMessage) -> usize {
    let payload = match message {
        ServerMessage::Clip(chunk) => chunk.flac.len(),
        ServerMessage::Ready(ready) => ready.voices.iter().map(String::len).sum(),
        _ => 0,
    };
    MESSAGE_OVERHEAD_BYTES + payload
}

enum Outgoing {
    /// The message and its [`outbox_cost`].
    Message(ServerMessage, usize),
    Close,
}

/// Whether the clip that is being made still goes to the phone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    Wanted,
    /// Cancelled: it is thrown away, unless the phone asks for the same item again before it is ready.
    Cancelled,
    /// Of an engine the phone has left: it is thrown away in any case.
    Stale,
}

struct Making {
    batch_id: u32,
    item: Item,
    fate: Fate,
}

pub(crate) struct SessionHandle {
    key: SessionKey,
    pub(crate) peer: PeerRecord,
    /// The protocol minor the phone said hello with: it decides how the phone bounds a clip.
    phone_minor: u16,
    outbox: Sender<Outgoing>,
    /// The cost of everything in `outbox` that isn't written yet.
    outbox_bytes: AtomicUsize,
    /// To cut the connection from any thread (the writer may be blocked in a write).
    socket: TcpStream,
    engine: Mutex<Option<Arc<dyn ClipEngine>>>,
    /// Being made now. Taken under the queue's lock when an item leaves the queue, so an item is always in one of the two.
    making: Mutex<Option<Making>>,
    closed: AtomicBool,
    /// Why, and since when.
    closed_by_us: Mutex<Option<(ByeReason, Instant)>>,
    own_listener_sent: AtomicBool,
    last_sent: Mutex<Instant>,
}

impl SessionHandle {
    fn new(key: SessionKey, peer: PeerRecord, phone_minor: u16, outbox: Sender<Outgoing>, socket: TcpStream) -> Self {
        Self {
            key,
            peer,
            phone_minor,
            outbox,
            outbox_bytes: AtomicUsize::new(0),
            socket,
            engine: Mutex::new(None),
            making: Mutex::new(None),
            closed: AtomicBool::new(false),
            closed_by_us: Mutex::new(None),
            own_listener_sent: AtomicBool::new(false),
            last_sent: Mutex::new(Instant::now()),
        }
    }

    pub(crate) fn engine_id(&self) -> Option<String> {
        lock(&self.engine).as_ref().map(|engine| engine.engine_id())
    }

    pub(crate) fn is_making(&self) -> bool {
        lock(&self.making).is_some()
    }

    fn begin(&self, batch_id: u32, item: Item) {
        *lock(&self.making) = Some(Making { batch_id, item, fate: Fate::Wanted });
    }

    /// True when just this clip is being made already (a sentence of the plan that the player needs now, or one that was
    /// cancelled and is wanted again): its one answer is the answer to this request, too.
    fn joins_the_one_in_the_making(&self, batch_id: u32, item: &Item) -> bool {
        let mut making = lock(&self.making);
        let same = making
            .as_mut()
            .filter(|making| making.fate != Fate::Stale)
            .filter(|making| (making.item.item_id, &making.item.voice_id, &making.item.text) == (item.item_id, &item.voice_id, &item.text));
        let Some(making) = same else { return false };
        making.batch_id = batch_id;
        making.fate = Fate::Wanted;
        true
    }

    fn cancel_the_one_in_the_making(&self, scope: CancelScope) {
        if let Some(making) = lock(&self.making).as_mut()
            && making.fate == Fate::Wanted
            && (scope == CancelScope::All || scope == CancelScope::Batch(making.batch_id))
        {
            making.fate = Fate::Cancelled;
        }
    }

    /// Ends the making with its answer; false when nobody wants it any more. Both in one step: a request that comes
    /// meanwhile either still joins and gets this answer, or finds nothing in the making.
    fn finish(&self, answer: Vec<ServerMessage>) -> bool {
        let mut making = lock(&self.making);
        let is_wanted = making.take().is_some_and(|making| making.fate == Fate::Wanted) && !self.closed.load(Ordering::SeqCst);
        if is_wanted {
            answer.into_iter().for_each(|message| self.send(message));
        }
        is_wanted
    }

    /// Queues `message` for the writer. A phone that sends without reading would grow the queue for as long as it
    /// likes (every ping gets a pong); past `MAX_OUTBOX_BYTES` the session ends instead.
    fn send(&self, message: ServerMessage) {
        let cost = outbox_cost(&message);
        if self.outbox_bytes.fetch_add(cost, Ordering::SeqCst) + cost > MAX_OUTBOX_BYTES {
            self.outbox_bytes.fetch_sub(cost, Ordering::SeqCst);
            if !self.closed.swap(true, Ordering::SeqCst) {
                warn!(service = SERVICE, peer = self.peer.peer_id.short(), "Phone isn't reading; session ended");
            }
            let _ = self.outbox.send(Outgoing::Close);
            let _ = self.socket.shutdown(Shutdown::Both);
            return;
        }
        if self.outbox.send(Outgoing::Message(message, cost)).is_err() {
            self.outbox_bytes.fetch_sub(cost, Ordering::SeqCst);
        }
    }

    /// True while clips already made for this phone wait to be read: making more would only pile them up.
    fn is_backlogged(&self) -> bool {
        self.outbox_bytes.load(Ordering::SeqCst) > CLIP_BACKLOG_BYTES
    }

    /// Says goodbye and ends the session (once).
    pub(crate) fn close(&self, reason: ByeReason) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        *lock(&self.closed_by_us) = Some((reason, Instant::now()));
        self.send(ServerMessage::Bye(reason));
        let _ = self.outbox.send(Outgoing::Close);
        // The engine goes with the session at once, so an engine reload never waits on it.
        lock(&self.engine).take();
    }

    pub(crate) fn has_said_goodbye_for(&self, duration: Duration) -> bool {
        lock(&self.closed_by_us).is_some_and(|(_, since)| since.elapsed() >= duration)
    }

    /// Ends the connection wherever its reader and writer are, with all that still waits to be written.
    pub(crate) fn cut(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let _ = self.socket.shutdown(Shutdown::Both);
    }

    /// True when `own` differs from what this phone was last told.
    pub(crate) fn own_listener_changed(&self, own: bool) -> bool {
        self.own_listener_sent.swap(own, Ordering::SeqCst) != own
    }

    pub(crate) fn send_load(&self, queued: usize, own_listener: bool) {
        self.send(ServerMessage::Load(Load { queue_items: u32::try_from(queued).unwrap_or(u32::MAX), own_listener }));
    }
}

/// After the session prologue: Noise `IK` (the phone's key must be paired), `Hello` → `Welcome`, then the session.
pub(super) fn serve_session(shared: &Arc<Shared>, stream: TcpStream, from: IpAddr, deadline: Instant, half_open: &mut HalfOpen<'_>) -> LinkResult<()> {
    let mut writer = stream.try_clone()?;
    let mut reader = FrameReader::new(stream.try_clone()?);
    let handshake = (|| -> LinkResult<(Channel, [u8; KEY_BYTES])> {
        let mut state = Builder::new(params(IK_PARAMS)).local_private_key(shared.deps.keys.private())?.prologue(SESSION_PROLOGUE)?.build_responder()?;
        receive_handshake(&mut state, &mut reader, deadline)?;
        let phone_key: [u8; KEY_BYTES] = state.get_remote_static().ok_or(LinkError::Crypto)?.try_into().map_err(|_| LinkError::Crypto)?;
        send_handshake(&mut state, &mut writer, &[])?;
        Ok((Channel::new(state.into_transport_mode()?), phone_key))
    })();
    // Only a failed authentication counts towards the address's back-off; a dropped connection doesn't.
    let (channel, phone_key) = handshake.inspect_err(|error| {
        if matches!(error, LinkError::Crypto) {
            shared.handshake_failed(from);
        }
    })?;
    let mut opener = channel.opener();

    let Some(peer) = shared.deps.peers.find(&phone_key)? else {
        // An encrypted "not paired" so the phone can show "Pair again"; nothing else is offered.
        shared.handshake_failed(from);
        send(&channel, &mut writer, &ServerMessage::Bye(ByeReason::Unpaired))?;
        let _ = writer.shutdown(Shutdown::Both);
        return Err(LinkError::NotPaired);
    };
    let hello = match receive_by::<ClientMessage, _>(&mut opener, &mut reader, deadline)? {
        ClientMessage::Hello(hello) => hello,
        _ => return Err(LinkError::Protocol("expected Hello")),
    };
    let welcome = Welcome {
        proto_minor: PROTOCOL_MINOR,
        app_version: shared.app_version.clone(),
        computer_name: lock(&shared.computer_name).clone(),
        engines: shared.deps.engines.offers(),
    };
    send(&channel, &mut writer, &ServerMessage::Welcome(welcome))?;
    shared.handshake_succeeded(from);
    half_open.finish();

    let (outbox, outgoing) = mpsc::channel();
    let key = shared.next_key.fetch_add(1, Ordering::SeqCst);
    let handle = Arc::new(SessionHandle::new(key, peer.clone(), hello.proto_minor, outbox, stream.try_clone()?));
    let telling = lock(&shared.telling);
    {
        let mut sessions = lock(&shared.sessions);
        // A phone that reconnects replaces its old session. Nobody is at the other end of that any more, so it needs no goodbye.
        let (old, others): (Vec<_>, Vec<_>) = sessions.values().cloned().partition(|session| session.peer.peer_id == peer.peer_id);
        for session in &old {
            session.close(ByeReason::Quit);
            session.cut();
        }
        let phones: HashSet<_> = others.iter().map(|session| &session.peer.peer_id).collect();
        if old.len() > MAX_ENDING_SESSIONS || phones.len() >= MAX_SESSIONS {
            drop(sessions);
            drop(telling);
            send(&channel, &mut writer, &ServerMessage::Bye(ByeReason::Quit))?;
            return Err(LinkError::LimitExceeded("sessions"));
        }
        sessions.insert(key, handle.clone());
    }
    phone_log!(info, shared, peer = peer.peer_id.short(), proto_minor = hello.proto_minor, "Phone session started");
    shared.notify(ServerEvent::SessionStarted { peer: peer.clone(), app_version: hello.app_version.clone() });
    drop(telling);

    let writer_thread = {
        let handle = handle.clone();
        let channel = channel.clone();
        thread::Builder::new().name("link-writer".into()).spawn(move || write_loop(&handle, &channel, writer, &outgoing))
    };
    let (end, spawn_error) = match writer_thread {
        Ok(writer_thread) => {
            let reader = SessionReader { shared, handle: &handle, opener, reader, phone_app_version: hello.app_version, last_received: Instant::now() };
            // Also after a panic the session has to leave the list below.
            let end = catch_unwind(AssertUnwindSafe(|| reader.run())).unwrap_or(SessionEnd::Broken);
            handle.closed.store(true, Ordering::SeqCst);
            let _ = handle.outbox.send(Outgoing::Close);
            let _ = writer_thread.join();
            (end, None)
        }
        // Without a writer the session can't run; it still has to leave the session list below.
        Err(error) => {
            handle.closed.store(true, Ordering::SeqCst);
            (SessionEnd::Broken, Some(error))
        }
    };
    let _ = stream.shutdown(Shutdown::Both);
    lock(&handle.engine).take();

    let end = lock(&handle.closed_by_us).map_or(end, |(reason, _)| SessionEnd::Closed(reason));
    let telling = lock(&shared.telling);
    let is_gone = {
        let mut sessions = lock(&shared.sessions);
        sessions.remove(&key);
        !sessions.values().any(|session| session.peer.peer_id == peer.peer_id)
    };
    lock(&shared.queue).remove_session(key);
    phone_log!(info, shared, peer = peer.peer_id.short(), end = ?end, "Phone session ended");
    if is_gone {
        shared.notify(ServerEvent::SessionEnded { peer_id: peer.peer_id, end });
    }
    drop(telling);
    spawn_error.map_or(Ok(()), |error| Err(error.into()))
}

fn write_loop(handle: &SessionHandle, channel: &Channel, mut writer: TcpStream, outgoing: &Receiver<Outgoing>) {
    while let Ok(next) = outgoing.recv() {
        match next {
            // Only the goodbye still goes out of a session that has ended.
            Outgoing::Message(message, cost) if handle.closed.load(Ordering::SeqCst) && !matches!(message, ServerMessage::Bye(_)) => {
                handle.outbox_bytes.fetch_sub(cost, Ordering::SeqCst);
            }
            Outgoing::Message(message, cost) => {
                let sent = send(channel, &mut writer, &message);
                handle.outbox_bytes.fetch_sub(cost, Ordering::SeqCst);
                if let Err(error) = sent {
                    debug!(service = SERVICE, error = %error, "Session write failed");
                    break;
                }
                *lock(&handle.last_sent) = Instant::now();
            }
            Outgoing::Close => break,
        }
    }
    handle.closed.store(true, Ordering::SeqCst);
    let _ = writer.shutdown(Shutdown::Both);
}

struct SessionReader<'a> {
    shared: &'a Arc<Shared>,
    handle: &'a Arc<SessionHandle>,
    opener: Opener,
    reader: FrameReader<TcpStream>,
    phone_app_version: String,
    last_received: Instant,
}

impl SessionReader<'_> {
    fn run(mut self) -> SessionEnd {
        loop {
            if self.handle.closed.load(Ordering::SeqCst) {
                return SessionEnd::Broken;
            }
            match self.reader.read_frame() {
                Ok(Some(frame)) => {
                    self.last_received = Instant::now();
                    let message = match self.opener.open(&frame) {
                        Ok(Some(bytes)) => codec::decode::<ClientMessage>(&bytes),
                        Ok(None) => continue,
                        Err(error) => Err(error),
                    };
                    match message {
                        Ok(ClientMessage::Bye(reason)) => return SessionEnd::Bye(reason),
                        Ok(message) => {
                            let wait = lock(&self.shared.queue).count_message(&self.handle.peer.peer_id, Instant::now());
                            thread::sleep(wait);
                            if let Err(error) = self.handle_message(message) {
                                debug!(service = SERVICE, error = %error, "Session message refused");
                                return SessionEnd::Broken;
                            }
                        }
                        Err(error) => {
                            debug!(service = SERVICE, error = %error, "Session frame refused");
                            return SessionEnd::Broken;
                        }
                    }
                }
                Ok(None) => {
                    if self.reader.take_progress() {
                        self.last_received = Instant::now();
                    }
                    if self.last_received.elapsed() >= self.shared.timing.dead_after {
                        return SessionEnd::Silent;
                    }
                    if lock(&self.handle.last_sent).elapsed() >= self.shared.timing.ping_every {
                        self.handle.send(ServerMessage::Ping { t_ms: monotonic_ms() });
                    }
                }
                Err(_) => return SessionEnd::Broken,
            }
        }
    }

    fn handle_message(&mut self, message: ClientMessage) -> LinkResult<()> {
        match message {
            ClientMessage::Hello(_) => return Err(LinkError::Protocol("a second Hello")),
            ClientMessage::Open(open) => self.open(open),
            ClientMessage::Make(make) => self.make(make),
            ClientMessage::Cancel(scope) => self.cancel(scope),
            ClientMessage::Ping { t_ms } => self.handle.send(ServerMessage::Pong { t_ms }),
            ClientMessage::Pong { .. } | ClientMessage::Bye(_) => {}
        }
        Ok(())
    }

    fn open(&self, open: Open) {
        // A new Open replaces the engine; whatever was queued for the old one is dropped.
        self.cancel(CancelScope::All);
        if let Some(making) = lock(&self.handle.making).as_mut() {
            making.fate = Fate::Stale;
        }
        lock(&self.handle.engine).take();
        match self.shared.deps.engines.open(&open.engine_id, &open.revision) {
            Ok(engine) => {
                let ready = Ready { engine_id: engine.engine_id(), revision: engine.revision(), sample_rate: engine.sample_rate(), voices: engine.voices() };
                phone_log!(info, self.shared, peer = self.handle.peer.peer_id.short(), engine_id = %ready.engine_id, "Engine opened for a phone");
                *lock(&self.handle.engine) = Some(engine);
                self.handle.send(ServerMessage::Ready(ready));
            }
            Err(refusal) => {
                phone_log!(info, self.shared, peer = self.handle.peer.peer_id.short(), engine_id = %open.engine_id, refusal = ?refusal, "Engine refused for a phone");
                self.handle.send(ServerMessage::Refused(refusal.clone()));
                self.shared.notify(ServerEvent::Refused {
                    peer_id: self.handle.peer.peer_id.clone(),
                    phone_app_version: self.phone_app_version.clone(),
                    refusal,
                });
            }
        }
    }

    fn make(&self, make: Make) {
        let Make { batch_id, items } = make;
        let voices = lock(&self.handle.engine).as_ref().map(|engine| engine.voices());
        let Some(voices) = voices else {
            items.iter().for_each(|item| self.fail(item.item_id, ENGINE_UNAVAILABLE));
            return;
        };
        let (known, unknown): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|item| voices.contains(&item.voice_id));
        unknown.iter().for_each(|item| self.fail(item.item_id, VOICE_UNKNOWN));
        let (known, too_long): (Vec<Item>, Vec<Item>) = known.into_iter().partition(|item| spoken_length(&item.text) <= MAX_SPOKEN_LENGTH);
        let mut queue = lock(&self.shared.queue);
        for item in &too_long {
            queue.withdraw(self.handle.key, item.item_id);
            // What a phone always heard of a sentence whose clip is too long to send: it speaks it itself.
            self.fail(item.item_id, SYNTHESIS_FAILED);
        }
        if !too_long.is_empty() {
            phone_log!(info, self.shared, peer = self.handle.peer.peer_id.short(), items = too_long.len(), "Too long to make for a phone");
        }
        let known: Vec<Item> = known.into_iter().filter(|item| !self.handle.joins_the_one_in_the_making(batch_id, item)).collect();
        let room = MAX_QUEUED_ITEMS_PER_PHONE.saturating_sub(queue.len_of(self.handle.key));
        // The rest of a phone's plan can wait, a sentence its player stands before can't: the phone makes that one itself.
        let has_to_wait = queue.is_over_budget(&self.handle.peer.peer_id, Instant::now(), true) && self.shared.has_own_work();
        let (mut accepted, mut refused): (Vec<Item>, Vec<Item>) = known.into_iter().partition(|item| !(item.urgent && has_to_wait));
        refused.extend(accepted.split_off(room.min(accepted.len())));
        if !refused.is_empty() {
            phone_log!(warn, self.shared, peer = self.handle.peer.peer_id.short(), refused = refused.len(), room, "Phone over its item budget");
        }
        for item in refused {
            queue.withdraw(self.handle.key, item.item_id);
            self.fail(item.item_id, HELPER_BUSY);
        }
        if accepted.is_empty() {
            return;
        }
        queue.push(self.handle.key, &self.handle.peer.peer_id, batch_id, accepted);
        let queued = queue.len_of(self.handle.key);
        drop(queue);
        self.shared.work.notify_all();
        self.shared.notify(ServerEvent::Activity { peer_id: self.handle.peer.peer_id.clone(), queued, making: self.handle.is_making() });
    }

    fn cancel(&self, scope: CancelScope) {
        let mut queue = lock(&self.shared.queue);
        let removed = queue.cancel(self.handle.key, scope);
        self.handle.cancel_the_one_in_the_making(scope);
        drop(queue);
        debug!(service = SERVICE, peer = self.handle.peer.peer_id.short(), removed, "Phone items cancelled");
    }

    fn fail(&self, item_id: u32, error: (&str, u32)) {
        self.handle.send(ServerMessage::ItemFailed { item_id, error: item_error(error) });
    }
}

/// One item at a time for all phones, through the gate.
pub(super) fn maker_loop(shared: &Arc<Shared>) {
    while let Some(next) = next_item(shared) {
        let Some((session, next)) = next else { continue };
        let item_id = next.item.item_id;
        let failed = |error| vec![ServerMessage::ItemFailed { item_id, error }];
        let Some(engine) = lock(&session.engine).clone() else {
            session.finish(failed(item_error(ENGINE_UNAVAILABLE)));
            continue;
        };
        if session.is_backlogged() {
            debug!(service = SERVICE, peer = session.peer.peer_id.short(), item_id, "Item refused: the phone is behind on reading clips");
            session.finish(failed(item_error(HELPER_BUSY)));
            continue;
        }
        notify_activity(shared, &session);

        let priority = if next.urgent { GatePriority::PhoneUrgent } else { GatePriority::PhoneFill };
        let text = speakable_text(&next.item.text);
        let started = Instant::now();
        let (result, worked) = {
            let _turn = shared.deps.gate.acquire(priority);
            let begun = Instant::now();
            // A voice that panics costs this item, not the one thread that makes them all.
            let made = catch_unwind(AssertUnwindSafe(|| engine.synthesize(&text, &next.item.voice_id)));
            (made.unwrap_or_else(|_| Err(item_error(SYNTHESIS_FAILED))), begun.elapsed())
        };
        if shared.has_own_work() {
            lock(&shared.queue).count_work(&session.peer.peer_id, worked, Instant::now());
        }
        let make_ms = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
        let sample_rate = engine.sample_rate();
        drop(engine);

        let text_length = clip_text_length(&next.item.text, session.phone_minor);
        let clip = result.and_then(|samples| clip_messages(item_id, text_length, &samples, sample_rate, make_ms));
        let error = clip.as_ref().err().map(|error| error.name.clone());
        if !session.finish(clip.unwrap_or_else(failed)) {
            debug!(service = SERVICE, item_id, "Made item discarded (cancelled)");
        } else if let Some(error) = error {
            phone_log!(warn, shared, item_id, error = %error, "Clip failed for a phone");
        } else {
            debug!(service = SERVICE, peer = session.peer.peer_id.short(), item_id, make_ms, urgent = next.urgent, "Clip made for a phone");
        }
        notify_activity(shared, &session);
    }
}

/// Waits for the next item; from here on it is the one its session is making. `None` when the server stops,
/// `Some(None)` for an item whose session is gone.
fn next_item(shared: &Shared) -> Option<Option<(Arc<SessionHandle>, Queued)>> {
    let mut queue = lock(&shared.queue);
    while !shared.stopping.load(Ordering::SeqCst) {
        if let Some(next) = queue.pop(Instant::now(), shared.has_own_work()) {
            let session = lock(&shared.sessions).get(&next.session).filter(|session| !session.closed.load(Ordering::SeqCst)).cloned();
            return Some(session.map(|session| {
                session.begin(next.batch_id, next.item.clone());
                (session, next)
            }));
        }
        queue = shared.work.wait_timeout(queue, crate::socket::POLL).unwrap_or_else(std::sync::PoisonError::into_inner).0;
    }
    None
}

fn notify_activity(shared: &Shared, session: &SessionHandle) {
    let queued = lock(&shared.queue).len_of(session.key);
    shared.notify(ServerEvent::Activity { peer_id: session.peer.peer_id.clone(), queued, making: session.is_making() });
}

/// PCM16 (the WAV encoder's rule), padded to one FLAC block, bounded like the phone bounds it (`text_length`:
/// [`clip_text_length`]), then FLAC in chunks.
fn clip_messages(item_id: u32, text_length: usize, samples: &[f32], sample_rate: u32, make_ms: u32) -> Result<Vec<ServerMessage>, ItemError> {
    let mut pcm: Vec<i16> = samples.iter().map(|&sample| pcm16_from_f32(sample)).collect();
    if pcm.len() < MIN_CLIP_SAMPLES {
        pcm.resize(MIN_CLIP_SAMPLES, 0);
    }
    if pcm.len() as u64 > max_clip_samples(text_length, sample_rate) {
        return Err(item_error(SYNTHESIS_FAILED));
    }
    let flac = encode_clip(&pcm, sample_rate).map_err(|_| item_error(SYNTHESIS_FAILED))?;
    let total = u32::try_from(pcm.len()).map_err(|_| item_error(SYNTHESIS_FAILED))?;
    let chunks: Vec<&[u8]> = flac.chunks(CLIP_CHUNK_BYTES).collect();
    let count = chunks.len();
    chunks
        .into_iter()
        .enumerate()
        .map(|(seq, bytes)| {
            Ok(ServerMessage::Clip(ClipChunk {
                item_id,
                sample_rate,
                samples: total,
                make_ms,
                seq: u16::try_from(seq).map_err(|_| item_error(SYNTHESIS_FAILED))?,
                last: seq + 1 == count,
                flac: bytes.to_vec(),
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;
    use crate::identity::StaticKeys;

    /// A phone that asks and never reads would make the computer keep every answer.
    #[test]
    fn a_session_ends_when_too_much_waits_for_its_phone() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let keys = StaticKeys::generate().unwrap();
        let peer = PeerRecord { peer_id: keys.peer_id(), name: "Phone".into(), static_public: *keys.public() };
        let (outbox, waiting) = mpsc::channel();
        let handle = SessionHandle::new(1, peer, PROTOCOL_MINOR, outbox, socket);

        let mut sent = 0;
        while !handle.closed.load(Ordering::SeqCst) && sent < MAX_OUTBOX_BYTES {
            handle.send(ServerMessage::Pong { t_ms: 0 });
            sent += 1;
        }

        assert_eq!(waiting.try_iter().filter(|waiting| matches!(waiting, Outgoing::Message(..))).count(), MAX_OUTBOX_BYTES / MESSAGE_OVERHEAD_BYTES);
        assert_eq!(sent, MAX_OUTBOX_BYTES / MESSAGE_OVERHEAD_BYTES + 1);
    }
}
