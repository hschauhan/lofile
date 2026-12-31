// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The thread behind the window: it owns the network and all transfers. The
//! window sends it a [`Cmd`] and draws what is in the [`View`].

use crate::files;
use crate::net::{Me, Net};
use crate::send::{Job, Step};
use crate::store::{Identity, Settings};
use localsend::discovery::{
    DeviceChannel, DiscoveredDevice, DiscoveryEvent, HttpChannel, Outbound,
    StatefulDevice,
};
use localsend::http::dto_v2::RegisterDtoV2;
use localsend::http::server::common::save::FileUploadTarget;
use localsend::http::server::v2::{
    PrepareUploadDecisionV2 as Decision, ServerEventV2,
    SessionEndReasonV2 as Reason,
};
use localsend::model::discovery::{DeviceType, ProtocolType};
use localsend::model::transfer::FileDto;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

/// How many transfers the window remembers.
const REMEMBERED: usize = 20;

/// Wakes the window, from any thread.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What the window asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Look for devices everywhere.
    Search,
    /// Look whether the listed devices are still there.
    Check,
    /// Look at one address.
    Knock(String, u16),
    Send(String, Vec<PathBuf>),
    /// The PIN for a transfer that waits for it.
    Pin(u64, String),
    /// The answer to a question, by its number.
    Answer(u64, bool),
    /// Cancels a transfer, or takes an ended one off the list.
    Drop(u64),
    Change(Settings),
    Quit,
}

/// A device nearby.
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub phone: bool,
    /// It has shown its certificate, so it can be known again.
    pub proven: bool,
}

/// Somebody wants to send something.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub from: String,
    pub title: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// Waits for the other side to accept.
    Waiting,
    /// The other side asks for a PIN. True: the last one was wrong.
    Pin(bool),
    Moving,
    Done,
    Stopped(String),
}

/// A transfer, in either direction.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub id: u64,
    pub incoming: bool,
    /// The name of the other device.
    pub who: String,
    /// The device that files are sent to.
    pub to: String,
    pub title: String,
    pub done: u64,
    pub total: u64,
    pub stage: Stage,
    /// What was sent, to try it again.
    pub paths: Vec<PathBuf>,
    /// It came from a favorite, so nobody was asked.
    pub unasked: bool,
}

impl Move {
    pub fn running(&self) -> bool {
        !matches!(self.stage, Stage::Done | Stage::Stopped(_))
    }
}

/// All that the window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub problem: Option<String>,
    pub searching: bool,
    pub peers: Vec<Peer>,
    pub asks: Vec<Ask>,
    /// The latest one first.
    pub moves: Vec<Move>,
}

/// How to start.
pub struct Setup {
    pub settings: Settings,
    pub identity: Identity,
    pub port: u16,
    /// Finds nobody by itself, for tests.
    pub quiet: bool,
}

/// The handle to the thread. When it goes, the thread ends.
pub struct Engine {
    pub view: Arc<Mutex<View>>,
    send: mpsc::UnboundedSender<Cmd>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn start(setup: Setup, wake: Wake) -> Engine {
        let view = Arc::new(Mutex::new(View::default()));
        let (send, recv) = mpsc::unbounded_channel();
        let shared = view.clone();
        let thread = std::thread::spawn(move || {
            let made = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_all()
                .build();
            match made {
                Ok(rt) => {
                    rt.block_on(Loop::new(setup, shared, wake).run(recv));
                    rt.shutdown_timeout(Duration::from_millis(200));
                }
                Err(e) => {
                    shared.lock().unwrap().problem = Some(e.to_string());
                    wake()
                }
            }
        });
        Engine {
            view,
            send,
            thread: Some(thread),
        }
    }

    /// Without a thread. The commands come out of the other end.
    pub fn pretend(view: View) -> (Engine, mpsc::UnboundedReceiver<Cmd>) {
        let (send, recv) = mpsc::unbounded_channel();
        let e = Engine {
            view: Arc::new(Mutex::new(view)),
            send,
            thread: None,
        };
        (e, recv)
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.send.send(c);
    }

    pub fn view(&self) -> View {
        self.view.lock().unwrap().clone()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.send(Cmd::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Where a sender can be reached.
struct Sender {
    http: HttpChannel,
    fingerprint: Option<String>,
}

/// A question that waits for the user.
struct Question {
    session: String,
    /// The name of the sender.
    who: String,
    sender: Sender,
    files: HashMap<String, FileDto>,
    answer: oneshot::Sender<Decision>,
}

/// Files that are coming in.
struct Incoming {
    session: String,
    sender: Sender,
    files: HashMap<String, FileDto>,
    /// The bytes of the files that are complete.
    complete: u64,
    failed: Option<String>,
    failures: usize,
    now: HashMap<String, Arc<AtomicU64>>,
    /// The server has reported the end. Results may still follow.
    ended: Option<Reason>,
}

/// Files that are going out.
struct Outgoing {
    session: Option<String>,
    host: String,
    done: Arc<AtomicU64>,
    pins: mpsc::Sender<String>,
    cancel: CancellationToken,
    /// The other side has cancelled, not the user.
    by_peer: bool,
}

/// What the tasks report back.
enum Note {
    Searched,
    /// A file of this transfer has been received, or not.
    File(u64, String, Result<(), String>),
}

/// The steps of all transfers, with their numbers.
type Steps = (mpsc::Sender<(u64, Step)>, mpsc::Receiver<(u64, Step)>);

/// Everything the thread works with.
struct Loop {
    settings: Settings,
    me: Me,
    quiet: bool,
    shared: Arc<Mutex<View>>,
    wake: Wake,
    view: View,
    net: Option<Net>,
    /// The network was started with these addresses.
    addresses: Vec<Address>,
    /// When to look at the network again.
    look: Instant,
    /// The name or the PIN has changed: start again when nothing is going on.
    stale: bool,
    next: u64,
    searches: usize,
    questions: HashMap<u64, Question>,
    incoming: HashMap<u64, Incoming>,
    outgoing: HashMap<u64, Outgoing>,
    server: (mpsc::Sender<ServerEventV2>, mpsc::Receiver<ServerEventV2>),
    found: (mpsc::Sender<DiscoveryEvent>, mpsc::Receiver<DiscoveryEvent>),
    steps: Steps,
    notes: (mpsc::Sender<Note>, mpsc::Receiver<Note>),
}

/// What the network depends on: a change means that it has to start again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Address {
    V4(Ipv4Addr),
    /// The connection, and the network it is in. Not the whole address: many
    /// computers take a new one every day, and that changes nothing here.
    V6(Option<u32>, u64),
}

fn address(ip: IpAddr, connection: Option<u32>) -> Option<Address> {
    let network = |ip: Ipv6Addr| (u128::from(ip) >> 64) as u64;
    match ip {
        ip if ip.is_loopback() => None,
        IpAddr::V4(ip) => Some(Address::V4(ip)),
        IpAddr::V6(ip) => Some(Address::V6(connection, network(ip))),
    }
}

fn addresses() -> Vec<Address> {
    let all = if_addrs::get_if_addrs().unwrap_or_default();
    let mut all: Vec<_> = all
        .iter()
        .filter_map(|i| address(i.ip(), i.index))
        .collect();
    all.sort();
    all.dedup();
    all
}

/// Whether it is worth showing: the last try to reach it has not failed.
fn reachable(d: &StatefulDevice) -> bool {
    d.get_best_channel()
        .and_then(|c| d.channels.get(c))
        .is_some_and(|s| !matches!(s.outbound, Outbound::Failed(_)))
}

/// Lets the server write into this file. It goes away again if it does not
/// arrive completely.
async fn receive(
    path: PathBuf,
    done: Arc<AtomicU64>,
    target: oneshot::Sender<FileUploadTarget>,
) -> Result<(), String> {
    let (progress_tx, mut progress) = mpsc::channel(16);
    let (result_tx, result) = oneshot::channel();
    let _ = target.send(FileUploadTarget::Path {
        path: path.clone(),
        result_tx,
        progress_tx: Some(progress_tx),
    });
    // The progress ends when the writer has let go of the file. Before that,
    // it could make the file again after it was removed.
    while let Some(n) = progress.recv().await {
        done.store(n, Relaxed)
    }
    let result = result
        .await
        .unwrap_or(Err("The connection was lost".into()));
    if result.is_err() {
        let _ = tokio::fs::remove_file(&path).await;
    }
    result
}

impl Loop {
    fn new(setup: Setup, shared: Arc<Mutex<View>>, wake: Wake) -> Loop {
        Loop {
            me: Me {
                name: setup.settings.name.clone(),
                port: setup.port,
                identity: setup.identity,
            },
            settings: setup.settings,
            quiet: setup.quiet,
            shared,
            wake,
            view: View::default(),
            net: None,
            addresses: vec![],
            look: Instant::now(),
            stale: false,
            next: 1,
            searches: 0,
            questions: HashMap::new(),
            incoming: HashMap::new(),
            outgoing: HashMap::new(),
            server: mpsc::channel(16),
            found: mpsc::channel(64),
            steps: mpsc::channel(16),
            notes: mpsc::channel(16),
        }
    }

    async fn run(mut self, mut cmds: mpsc::UnboundedReceiver<Cmd>) {
        self.watch().await;
        self.publish();
        let mut tick = tokio::time::interval(Duration::from_millis(200));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            // Without a transfer, a look every few seconds is enough.
            let busy = !self.incoming.is_empty() || !self.outgoing.is_empty();
            let wait = self.look.into();
            tokio::select! {
                c = cmds.recv() => match c {
                    None | Some(Cmd::Quit) => break,
                    Some(c) => self.obey(c),
                },
                Some(e) = self.server.1.recv() => self.served(e),
                Some(_) = self.found.1.recv() => {}
                Some((id, s)) = self.steps.1.recv() => self.step(id, s),
                Some(n) = self.notes.1.recv() => self.note(n),
                _ = tick.tick(), if busy => {}
                _ = tokio::time::sleep_until(wait) => self.watch().await,
            }
            self.publish();
        }
        for o in self.outgoing.values() {
            o.cancel.cancel()
        }
        let all: Vec<u64> = self.incoming.keys().copied().collect();
        let farewell: Vec<_> =
            all.into_iter().filter_map(|id| self.refuse(id)).collect();
        // A moment to tell the other side, if there is one.
        for f in farewell {
            let _ = tokio::time::timeout(Duration::from_secs(2), f).await;
        }
        let limit = Instant::now() + Duration::from_secs(2);
        while !self.outgoing.is_empty() {
            let next = self.steps.1.recv();
            match tokio::time::timeout_at(limit.into(), next).await {
                Ok(Some((id, s))) => self.step(id, s),
                _ => break,
            }
        }
        if let Some(n) = self.net.take() {
            n.stop().await
        }
    }

    /// Starts the network, and starts it again after a change: the engine
    /// listens only on the connections that were there at its start.
    async fn watch(&mut self) {
        self.look = Instant::now() + Duration::from_secs(5);
        let now = if self.quiet { vec![] } else { addresses() };
        let idle = self.incoming.is_empty()
            && self.outgoing.is_empty()
            && self.questions.is_empty();
        let changed = self.stale || now != self.addresses;
        if self.net.is_some() && !(changed && idle) {
            return;
        }
        if let Some(n) = self.net.take() {
            n.stop().await
        }
        self.me.name = self.settings.name.clone();
        let (server, found) = (self.server.0.clone(), self.found.0.clone());
        let pin = self.settings.pin.clone();
        match Net::start(&self.me, pin, self.quiet, server, found).await {
            Ok(n) => {
                self.net = Some(n);
                self.view.problem = None;
                self.stale = false;
                self.addresses = now;
                self.search();
            }
            Err(e) => {
                let e = format!("{e:#}");
                let taken = e.contains("in use");
                self.view.problem = Some(match taken {
                    true => "Another LocalSend program is running. Close it, \
                             then LoFile can start."
                        .into(),
                    false => format!("No network: {e}"),
                })
            }
        }
    }

    fn search(&mut self) {
        let Some(n) = &self.net else {
            self.look = Instant::now();
            return;
        };
        self.searches += 1;
        let (d, notes) = (n.discovery.clone(), self.notes.0.clone());
        let known: Vec<HttpChannel> = d
            .devices()
            .iter()
            .flat_map(|d| d.channels.keys())
            .filter_map(|c| c.http().cloned())
            .collect();
        // Trying every address is possible only with IPv4. With IPv6, devices
        // are found by multicast alone.
        let v4 = |a: &Address| match a {
            Address::V4(ip) => Some(*ip),
            Address::V6(..) => None,
        };
        let ips = self.addresses.iter().filter_map(v4).collect();
        let port = self.me.port;
        tokio::spawn(async move {
            let _ = d
                .discover_staged(
                    known,
                    ips,
                    port,
                    ProtocolType::Https,
                    Duration::from_secs(1),
                )
                .await;
            let _ = notes.send(Note::Searched).await;
        });
    }

    /// The engine never forgets a device, so look which ones answer: some have
    /// left, and some are back.
    fn check(&self) {
        let Some(n) = &self.net else {
            return;
        };
        for p in n.discovery.devices() {
            let shown = reachable(&p);
            let d = n.discovery.clone();
            tokio::spawn(async move {
                let Some(c) = p.get_best_channel().cloned() else {
                    return;
                };
                let DeviceChannel::Http(h) = &c;
                // A phone that saves power may miss the first one.
                for _ in 0..if shown { 2 } else { 1 } {
                    let there = d.discover(&h.host, h.port, h.protocol).await;
                    if !there.is_err_and(|e| e.is_unreachable()) {
                        return;
                    }
                }
                if shown {
                    let id = &p.device.fingerprint;
                    d.report_outbound(id, c, Err("no answer".into()));
                }
            });
        }
    }

    fn obey(&mut self, c: Cmd) {
        match c {
            Cmd::Search => self.search(),
            Cmd::Check => self.check(),
            Cmd::Knock(host, port) => {
                if let Some(n) = &self.net {
                    let d = n.discovery.clone();
                    tokio::spawn(async move {
                        let _ =
                            d.discover(&host, port, ProtocolType::Https).await;
                    });
                }
            }
            Cmd::Send(to, paths) => self.send(&to, paths),
            Cmd::Pin(id, pin) => {
                if let Some(o) = self.outgoing.get(&id) {
                    let _ = o.pins.try_send(pin);
                    self.stage(id, Stage::Waiting)
                }
            }
            Cmd::Answer(id, yes) => self.answer(id, yes, false),
            Cmd::Drop(id) => self.drop_move(id),
            Cmd::Change(s) => {
                let old = &self.settings;
                if s.name != old.name || s.pin != old.pin {
                    self.stale = true;
                    self.look = Instant::now();
                }
                self.settings = s
            }
            Cmd::Quit => {}
        }
    }

    fn add(&mut self, m: Move) {
        self.view.moves.insert(0, m);
        let mut left = REMEMBERED;
        self.view.moves.retain(|m| {
            left = left.saturating_sub(1);
            left > 0 || m.running()
        });
    }

    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn stage(&mut self, id: u64, s: Stage) {
        if let Some(m) = self.view.moves.iter_mut().find(|m| m.id == id) {
            m.stage = s
        }
    }

    // ---- Sending ----

    fn send(&mut self, to: &str, paths: Vec<PathBuf>) {
        let Some(n) = &self.net else {
            return;
        };
        let Some(device) = n.discovery.device_by_fingerprint(to) else {
            return;
        };
        let discovery = n.discovery.clone();
        let id = self.number();
        let (done, cancel) = (Arc::default(), CancellationToken::new());
        let (pin, pins) = mpsc::channel(1);
        let host = device.get_best_channel().and_then(|c| c.http());
        self.outgoing.insert(
            id,
            Outgoing {
                session: None,
                host: host.map(|h| h.host.clone()).unwrap_or_default(),
                done: Arc::clone(&done),
                pins: pin,
                cancel: cancel.clone(),
                by_peer: false,
            },
        );
        let names: Vec<String> = paths
            .iter()
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        self.add(Move {
            id,
            incoming: false,
            who: files::line(&device.device.alias),
            to: to.into(),
            title: files::title(names.iter().map(|n| n.as_str())),
            done: 0,
            total: 0,
            stage: Stage::Waiting,
            paths: paths.clone(),
            unasked: false,
        });
        let job = Job {
            id,
            me: self.me.clone(),
            to: device,
            paths,
            done,
            cancel,
            discovery,
            steps: self.steps.0.clone(),
            pins,
        };
        tokio::spawn(job.run());
    }

    fn step(&mut self, id: u64, s: Step) {
        let m = self.view.moves.iter_mut().find(|m| m.id == id);
        match s {
            Step::Offered { title, total } => {
                if let Some(m) = m {
                    (m.title, m.total) = (title, total)
                }
            }
            Step::Pin(wrong) => {
                if let Some(m) = m {
                    m.stage = Stage::Pin(wrong)
                }
            }
            Step::Accepted { session, total } => {
                if let Some(o) = self.outgoing.get_mut(&id) {
                    o.session = Some(session)
                }
                if let Some(m) = m {
                    (m.stage, m.total) = (Stage::Moving, total)
                }
            }
            Step::Ended(end) => {
                let by_peer =
                    self.outgoing.remove(&id).is_some_and(|o| o.by_peer);
                if let Some(m) = m {
                    m.stage = match end {
                        Ok(()) => {
                            m.done = m.total;
                            Stage::Done
                        }
                        Err(_) if by_peer => {
                            Stage::Stopped("Cancelled there".into())
                        }
                        Err(e) => Stage::Stopped(e),
                    }
                }
            }
        }
    }

    // ---- Receiving ----

    /// A device has shown itself to our server.
    fn seen(&self, host: String, i: &RegisterDtoV2) {
        let Some(n) = &self.net else {
            return;
        };
        if i.fingerprint == self.me.identity.fingerprint {
            return;
        }
        let device = DiscoveredDevice {
            alias: i.alias.clone(),
            version: i.version.clone(),
            device_model: i.device_model.clone(),
            device_type: i.device_type.clone(),
            fingerprint: i.fingerprint.clone(),
            channel: DeviceChannel::Http(HttpChannel {
                host,
                port: i.port,
                protocol: i.protocol,
            }),
            download: i.download,
        };
        let d = n.discovery.clone();
        tokio::spawn(async move {
            let c = device.channel.clone();
            let id = device.fingerprint.clone();
            d.observe_inbound(device).await;
            // The engine does not try an address again that has failed. But
            // this device has just been opened again.
            let failed = d.device_by_fingerprint(&id).is_some_and(|s| {
                s.channels
                    .get(&c)
                    .is_some_and(|s| matches!(s.outbound, Outbound::Failed(_)))
            });
            if failed {
                let DeviceChannel::Http(h) = &c;
                let _ = d.discover(&h.host, h.port, h.protocol).await;
            }
        });
    }

    fn served(&mut self, e: ServerEventV2) {
        match e {
            ServerEventV2::Register { ip, info } => {
                self.seen(ip.to_string(), &info)
            }
            ServerEventV2::PrepareUpload {
                session_id,
                ip,
                info,
                sender_fingerprint,
                files,
                decision_tx,
            } => {
                if decision_tx.is_closed() {
                    return;
                }
                let host = ip.to_string();
                // Only with a certificate has it shown who it is.
                if sender_fingerprint.is_some() {
                    self.seen(host.clone(), &info)
                }
                // The name can be anybody's, the certificate cannot.
                let favorite = sender_fingerprint
                    .as_ref()
                    .is_some_and(|f| self.settings.is_favorite(f));
                let id = self.number();
                let names = files.values().map(|f| f.file_name.as_str());
                self.view.asks.push(Ask {
                    id,
                    from: files::line(&info.alias),
                    title: files::title(names),
                    bytes: sum(&files),
                });
                let q = Question {
                    session: session_id,
                    who: files::line(&info.alias),
                    sender: Sender {
                        http: HttpChannel {
                            host,
                            port: info.port,
                            protocol: info.protocol,
                        },
                        fingerprint: sender_fingerprint,
                    },
                    files,
                    answer: decision_tx,
                };
                self.questions.insert(id, q);
                if favorite {
                    self.answer(id, true, true)
                }
            }
            ServerEventV2::PrepareUploadAborted { session_id } => {
                let gone = |q: &Question| q.session == session_id;
                self.questions.retain(|_, q| !gone(q));
                let left = &self.questions;
                self.view.asks.retain(|a| left.contains_key(&a.id));
            }
            ServerEventV2::FileUpload {
                session_id,
                file_id,
                file,
                target_tx,
            } => self.upload(session_id, file_id, file, target_tx),
            ServerEventV2::SessionEnd { session_id, reason } => {
                let id = self.incoming_id(&session_id);
                if let Some(id) = id {
                    self.incoming.get_mut(&id).unwrap().ended = Some(reason);
                    self.finish(id)
                }
            }
            ServerEventV2::CancelReceived { ip, session_id } => {
                let host = ip.to_string();
                for o in self.outgoing.values_mut() {
                    let same = o.session.as_ref() == Some(&session_id);
                    if same && o.host == host {
                        o.by_peer = true;
                        o.cancel.cancel()
                    }
                }
            }
            ServerEventV2::ListenerFailed { .. } => {
                // Start it again at once.
                self.stale = true;
                self.look = Instant::now()
            }
        }
    }

    fn incoming_id(&self, session: &str) -> Option<u64> {
        let mut all = self.incoming.iter();
        all.find(|(_, i)| i.session == session).map(|(id, _)| *id)
    }

    fn answer(&mut self, id: u64, yes: bool, unasked: bool) {
        self.view.asks.retain(|a| a.id != id);
        let Some(q) = self.questions.remove(&id) else {
            return;
        };
        if !yes {
            let _ = q.answer.send(Decision::Decline);
            return;
        }
        let all = q.files.keys().cloned().collect();
        if q.answer.send(Decision::Accept(all)).is_err() {
            // The sender has given up at the same moment.
            return;
        }
        self.add(Move {
            id,
            incoming: true,
            who: q.who,
            to: String::new(),
            title: files::title(q.files.values().map(|f| f.file_name.as_str())),
            done: 0,
            total: sum(&q.files),
            stage: Stage::Moving,
            paths: vec![],
            unasked,
        });
        self.incoming.insert(
            id,
            Incoming {
                session: q.session,
                sender: q.sender,
                files: q.files,
                complete: 0,
                failed: None,
                failures: 0,
                now: HashMap::new(),
                ended: None,
            },
        );
    }

    fn upload(
        &mut self,
        session: String,
        file_id: String,
        file: FileDto,
        target: oneshot::Sender<FileUploadTarget>,
    ) {
        // Without an answer to `target`, the server refuses the file.
        let Some(id) = self.incoming_id(&session) else {
            return;
        };
        let i = self.incoming.get_mut(&id).unwrap();
        let done = Arc::<AtomicU64>::default();
        i.now.insert(file_id.clone(), done.clone());
        let (notes, folder) =
            (self.notes.0.clone(), self.settings.folder.clone());
        tokio::spawn(async move {
            let made = tokio::task::spawn_blocking(move || {
                files::create(&folder, &file.file_name)
            });
            let end = match made.await {
                Ok(Ok(path)) => receive(path, done, target).await,
                Ok(Err(e)) => Err(format!("Cannot save it: {e}")),
                Err(e) => Err(e.to_string()),
            };
            let _ = notes.send(Note::File(id, file_id, end)).await;
        });
    }

    fn note(&mut self, n: Note) {
        match n {
            Note::Searched => self.searches -= 1,
            Note::File(id, file, end) => {
                let Some(i) = self.incoming.get_mut(&id) else {
                    return;
                };
                i.now.remove(&file);
                match end {
                    Ok(()) => {
                        i.complete += i.files.get(&file).map_or(0, |f| f.size)
                    }
                    Err(e) => {
                        i.failures += 1;
                        i.failed.get_or_insert(e);
                    }
                }
                self.finish(id)
            }
        }
    }

    /// Ends a transfer when the server and all files are through.
    fn finish(&mut self, id: u64) {
        let i = &self.incoming[&id];
        let (Some(reason), true) = (i.ended, i.now.is_empty()) else {
            return;
        };
        self.progress();
        let i = self.incoming.remove(&id).unwrap();
        let s = match (reason, i.failed) {
            (Reason::Cancelled, _) => Stage::Stopped("Cancelled there".into()),
            (_, Some(e)) if i.files.len() == 1 => {
                Stage::Stopped(files::line(&e))
            }
            (_, Some(e)) => Stage::Stopped(format!(
                "{} of {} files failed. {}",
                i.failures,
                i.files.len(),
                files::line(&e)
            )),
            _ => Stage::Done,
        };
        self.stage(id, s)
    }

    /// Stops files that are coming in, and tells the sender.
    fn refuse(&mut self, id: u64) -> Option<tokio::task::JoinHandle<()>> {
        let i = self.incoming.remove(&id)?;
        self.stage(id, Stage::Stopped("Cancelled".into()));
        let server = self.net.as_ref()?.server.clone();
        let me = self.me.clone();
        Some(tokio::spawn(async move {
            server.cancel_v2_session(&i.session).await;
            let h = &i.sender.http;
            let limit = Some(Duration::from_secs(3));
            if let Ok(c) = me.client(i.sender.fingerprint, limit) {
                let _ = c.cancel(h.protocol, &h.host, h.port, &i.session).await;
            }
        }))
    }

    fn drop_move(&mut self, id: u64) {
        if let Some(o) = self.outgoing.get(&id) {
            o.cancel.cancel()
        } else if self.incoming.contains_key(&id) {
            self.refuse(id);
        } else {
            self.view.moves.retain(|m| m.id != id)
        }
    }

    // ---- For the window ----

    fn progress(&mut self) {
        for m in &mut self.view.moves {
            if let Some(i) = self.incoming.get(&m.id) {
                let now: u64 = i.now.values().map(|n| n.load(Relaxed)).sum();
                m.done = i.complete + now
            }
            if let Some(o) = self.outgoing.get(&m.id) {
                m.done = o.done.load(Relaxed)
            }
        }
    }

    fn publish(&mut self) {
        self.progress();
        self.view.searching = self.searches > 0;
        let all = self.net.as_ref().map(|n| n.discovery.devices());
        self.view.peers = all
            .unwrap_or_default()
            .iter()
            .filter(|d| reachable(d))
            .map(|d| Peer {
                id: d.device.fingerprint.clone(),
                name: files::line(&d.device.alias),
                phone: d.device.device_type == Some(DeviceType::Mobile),
                proven: d.verified,
            })
            .collect();
        let mut shown = self.shared.lock().unwrap();
        if *shown != self.view {
            *shown = self.view.clone();
            drop(shown);
            (self.wake)()
        }
    }
}

fn sum(files: &HashMap<String, FileDto>) -> u64 {
    // The sizes come from another device: they may not even fit.
    files.values().fold(0, |n, f| n.saturating_add(f.size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ip: &str, connection: u32) -> Option<Address> {
        address(ip.parse().unwrap(), Some(connection))
    }

    #[test]
    fn a_new_ipv6_network_is_a_change() {
        assert_ne!(at("2001:db8:1::5", 1), at("2001:db8:2::5", 1));
        assert_ne!(at("fe80::5", 1), at("fe80::5", 2));
        assert!(at("fe80::5", 1).is_some());
    }

    #[test]
    fn another_ipv6_address_in_the_same_network_is_no_change() {
        assert_eq!(at("2001:db8:1::5", 1), at("2001:db8:1:0:9::7", 1));
    }

    #[test]
    fn ipv4_addresses_count_and_this_computer_itself_does_not() {
        assert_ne!(at("192.0.2.1", 1), at("192.0.2.2", 1));
        assert_eq!(at("127.0.0.1", 1), None);
        assert_eq!(at("::1", 1), None);
    }
}
