// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Real transfers between two engines on this computer. They are quiet: the
//! network does not hear of them.

use localsend::model::discovery::ProtocolType::{Http, Https};
use lofile::engine::{Cmd, Engine, Move, Setup, Stage, View};
use lofile::store::{Favorite, Identity, Settings};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Side {
    engine: Engine,
    at: PathBuf,
    port: u16,
}

impl Drop for Side {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.at);
    }
}

fn side(test: &str, name: &str) -> Side {
    let id = std::process::id();
    let at = std::env::temp_dir().join(format!("lofile-{test}-{name}-{id}"));
    std::fs::create_dir_all(at.join("in")).unwrap();
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let engine = start(&at, name, port);
    Side { engine, at, port }
}

fn start(at: &Path, name: &str, port: u16) -> Engine {
    let setup = Setup {
        settings: Settings {
            name: name.into(),
            folder: at.join("in"),
            ..Default::default()
        },
        identity: Identity::load(at).unwrap(),
        port,
        quiet: true,
    };
    Engine::start(setup, Arc::new(|| {}))
}

impl Side {
    fn until(&self, what: &str, ok: impl Fn(&View) -> bool) -> View {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let v = self.engine.view();
            if ok(&v) {
                return v;
            }
            assert!(Instant::now() < end, "never {what}: {v:#?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn meet(&self, other: &Side) -> String {
        let knock = Cmd::Knock("127.0.0.1".into(), other.port, Https);
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            self.engine.send(knock.clone());
            std::thread::sleep(Duration::from_millis(100));
            if let Some(p) = self.engine.view().peers.first() {
                return p.id.clone();
            }
            assert!(Instant::now() < end, "never met");
        }
    }

    fn answer(&self, yes: bool) {
        let v = self.until("asked", |v| !v.asks.is_empty());
        self.engine.send(Cmd::Answer(v.asks[0].id, yes))
    }

    fn ended(&self) -> Move {
        let done = |v: &View| v.moves.first().is_some_and(|m| !m.running());
        self.until("ended", done).moves.remove(0)
    }

    fn received(&self) -> Vec<PathBuf> {
        fn walk(at: &Path, all: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(at).unwrap() {
                let p = e.unwrap().path();
                match p.is_dir() {
                    true => walk(&p, all),
                    false => all.push(p),
                }
            }
        }
        let mut all = vec![];
        walk(&self.at.join("in"), &mut all);
        all.sort();
        all
    }
}

fn pair(test: &str) -> (Side, Side, String) {
    let (a, b) = (side(test, "Foo"), side(test, "Bar"));
    let to = a.meet(&b);
    (a, b, to)
}

/// A large file that needs no room on the disk.
fn large(s: &Side) -> PathBuf {
    let p = s.at.join("large.bin");
    let f = std::fs::File::create(&p).unwrap();
    f.set_len(20_000_000_000).unwrap();
    p
}

fn moving(v: &View) -> bool {
    v.moves.first().is_some_and(|m| m.done > 0)
}

#[test]
fn a_folder_arrives_unchanged() {
    let (a, b, to) = pair("folder");
    let dir = a.at.join("Foo Bar");
    std::fs::create_dir_all(dir.join("deep")).unwrap();
    let big: Vec<u8> =
        (0..5_000_000u32).flat_map(|n| n.to_le_bytes()).collect();
    std::fs::write(dir.join("big.bin"), &big).unwrap();
    std::fs::write(dir.join("empty"), "").unwrap();
    std::fs::write(dir.join("deep/नमस्ते.txt"), "hello").unwrap();
    a.engine.send(Cmd::Send(to, vec![dir]));

    let v = b.until("asked", |v| !v.asks.is_empty());
    let ask = &v.asks[0];
    assert_eq!((ask.from.as_str(), ask.title.as_str()), ("Foo", "3 files"));
    assert_eq!(ask.bytes, 20_000_005);
    // Nothing is written before the answer.
    assert!(b.received().is_empty());
    b.answer(true);

    let (sent, got) = (a.ended(), b.ended());
    assert_eq!((&sent.stage, &got.stage), (&Stage::Done, &Stage::Done));
    assert_eq!((sent.done, got.done), (20_000_005, 20_000_005));
    assert!(got.incoming && !sent.incoming);
    let at = b.at.join("in/Foo Bar");
    assert!(std::fs::read(at.join("big.bin")).unwrap() == big);
    assert_eq!(std::fs::read(at.join("empty")).unwrap(), b"");
    assert_eq!(std::fs::read(at.join("deep/नमस्ते.txt")).unwrap(), b"hello");
    assert_eq!(b.received().len(), 3);
}

#[test]
fn a_refused_file_does_not_arrive() {
    let (a, b, to) = pair("refused");
    let file = a.at.join("a.txt");
    std::fs::write(&file, "x").unwrap();
    a.engine.send(Cmd::Send(to.clone(), vec![file.clone()]));
    b.answer(false);
    assert_eq!(a.ended().stage, Stage::Stopped("Declined".into()));
    assert!(b.received().is_empty());

    // The next one works, and an existing file is not replaced.
    std::fs::write(b.at.join("in/a.txt"), "old").unwrap();
    a.engine.send(Cmd::Send(to, vec![file]));
    b.answer(true);
    assert_eq!(b.ended().stage, Stage::Done);
    let read = |n: &str| std::fs::read(b.at.join("in").join(n)).unwrap();
    assert_eq!(
        (read("a.txt"), read("a (1).txt")),
        ("old".into(), "x".into())
    );
}

#[test]
fn the_receiver_can_cancel() {
    let (a, b, to) = pair("receiver");
    a.engine.send(Cmd::Send(to, vec![large(&a)]));
    b.answer(true);
    let id = b.until("moving", moving).moves[0].id;
    b.engine.send(Cmd::Drop(id));
    assert_eq!(b.ended().stage, Stage::Stopped("Cancelled".into()));
    assert!(matches!(a.ended().stage, Stage::Stopped(_)));
    gone(&b);
}

#[test]
fn the_sender_can_cancel() {
    let (a, b, to) = pair("sender");
    a.engine.send(Cmd::Send(to, vec![large(&a)]));
    b.answer(true);
    b.until("moving", moving);
    let id = a.engine.view().moves[0].id;
    a.engine.send(Cmd::Drop(id));
    assert_eq!(a.ended().stage, Stage::Stopped("Cancelled".into()));
    assert!(matches!(b.ended().stage, Stage::Stopped(_)));
    gone(&b);
}

/// Half a file must not look like a whole one.
fn gone(s: &Side) {
    let end = Instant::now() + Duration::from_secs(10);
    while !s.received().is_empty() {
        assert!(Instant::now() < end, "left: {:?}", s.received());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_question_goes_when_the_sender_gives_up() {
    let (a, b, to) = pair("gives-up");
    let file = a.at.join("a.txt");
    std::fs::write(&file, "x").unwrap();
    a.engine.send(Cmd::Send(to, vec![file]));
    b.until("asked", |v| !v.asks.is_empty());
    let id = a.engine.view().moves[0].id;
    a.engine.send(Cmd::Drop(id));
    b.until("free of questions", |v| v.asks.is_empty());
    assert_eq!(a.ended().stage, Stage::Stopped("Cancelled".into()));
}

#[test]
fn a_device_that_left_disappears() {
    let (a, b, to) = pair("left");
    let file = a.at.join("a.txt");
    std::fs::write(&file, "x").unwrap();
    drop(b);
    a.engine.send(Cmd::Send(to, vec![file]));
    let Stage::Stopped(why) = a.ended().stage else {
        panic!("it cannot arrive")
    };
    assert!(why.starts_with("Not reached"), "{why}");
    a.until("alone", |v| v.peers.is_empty());
}

#[test]
fn the_check_finds_out_who_left() {
    let (a, b, _) = pair("check");
    a.engine.send(Cmd::Check);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(a.engine.view().peers.len(), 1);
    drop(b);
    a.engine.send(Cmd::Check);
    a.until("alone", |v| v.peers.is_empty());
}

#[test]
fn a_new_name_is_told_to_others() {
    let (a, b, _) = pair("name");
    b.engine.send(Cmd::Change(Settings {
        name: "New Foo".into(),
        folder: b.at.join("in"),
        ..Default::default()
    }));
    let end = Instant::now() + Duration::from_secs(20);
    while a.engine.view().peers.first().map(|p| p.name.as_str())
        != Some("New Foo")
    {
        assert!(Instant::now() < end);
        a.engine.send(Cmd::Knock("127.0.0.1".into(), b.port, Https));
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn says_when_another_program_has_the_port() {
    let a = side("port", "Foo");
    a.until("ready", |v| v.problem.is_none());
    let at = a.at.join("second");
    let b = Engine::start(
        Setup {
            settings: Settings {
                name: "Bar".into(),
                folder: at.clone(),
                ..Default::default()
            },
            identity: Identity::load(&at).unwrap(),
            port: a.port,
            quiet: true,
        },
        Arc::new(|| {}),
    );
    let end = Instant::now() + Duration::from_secs(10);
    // Whichever came first has it.
    while a.engine.view().problem.is_none() && b.view().problem.is_none() {
        assert!(Instant::now() < end, "nobody noticed");
        std::thread::sleep(Duration::from_millis(20));
    }
    let v = b.view().problem.or(a.engine.view().problem).unwrap();
    assert!(v.contains("Another LocalSend"), "{v}");
}

impl Side {
    fn change(&self, name: &str, pin: Option<&str>, favorite: Option<&str>) {
        let favorite = favorite.map(|id| Favorite {
            id: id.into(),
            name: "Foo".into(),
        });
        self.engine.send(Cmd::Change(Settings {
            name: name.into(),
            folder: self.at.join("in"),
            pin: pin.map(|p| p.into()),
            favorites: favorite.into_iter().collect(),
        }))
    }

    fn id(&self) -> String {
        Identity::load(&self.at).unwrap().fingerprint
    }

    fn file(&self) -> PathBuf {
        let p = self.at.join("a.txt");
        std::fs::write(&p, "x").unwrap();
        p
    }

    fn asks_pin(&self, wrong: bool) -> u64 {
        let v = self.until("asked for a PIN", |v| {
            v.moves
                .first()
                .is_some_and(|m| m.stage == Stage::Pin(wrong))
        });
        v.moves[0].id
    }
}

/// Waits until the server has started again with a PIN.
fn with_pin(b: &Side) {
    b.change("Bar", Some("48 21&?"), None);
    std::thread::sleep(Duration::from_millis(1500));
}

#[test]
fn a_favorite_is_not_asked_about() {
    let (a, b, to) = pair("favorite");
    b.change("Bar", None, Some(&a.id().to_lowercase()));
    a.engine.send(Cmd::Send(to, vec![a.file()]));
    let m = b.ended();
    assert_eq!((m.stage, m.unasked), (Stage::Done, true));
    assert_eq!(b.received().len(), 1);
    assert!(b.engine.view().asks.is_empty());
}

#[test]
fn a_stranger_with_the_name_of_a_favorite_is_asked_about() {
    let (a, b, to) = pair("stranger");
    // Same name, "Foo", but another certificate.
    b.change("Bar", None, Some(&b.id()));
    a.engine.send(Cmd::Send(to, vec![a.file()]));
    b.until("asked", |v| !v.asks.is_empty());
    std::thread::sleep(Duration::from_millis(300));
    assert!(b.received().is_empty());
}

#[test]
fn the_right_pin_leads_to_the_question() {
    let (a, b, to) = pair("pin");
    with_pin(&b);
    a.engine.send(Cmd::Send(to, vec![a.file()]));
    let id = a.asks_pin(false);
    assert!(b.engine.view().asks.is_empty());
    a.engine.send(Cmd::Pin(id, "1234".into()));
    a.asks_pin(true);
    assert!(b.engine.view().asks.is_empty());
    a.engine.send(Cmd::Pin(id, "48 21&?".into()));
    b.answer(true);
    assert_eq!(a.ended().stage, Stage::Done);
    assert_eq!(b.ended().stage, Stage::Done);
}

#[test]
fn three_wrong_pins_are_enough() {
    let (a, b, to) = pair("wrong-pins");
    with_pin(&b);
    a.engine.send(Cmd::Send(to, vec![a.file()]));
    let id = a.asks_pin(false);
    for _ in 0..3 {
        a.engine.send(Cmd::Pin(id, "0".into()));
        std::thread::sleep(Duration::from_millis(100));
        a.asks_pin(true);
    }
    a.engine.send(Cmd::Pin(id, "48 21&?".into()));
    let why = "Blocked after too many wrong PINs";
    assert_eq!(a.ended().stage, Stage::Stopped(why.into()));
    assert!(b.engine.view().asks.is_empty() && b.received().is_empty());
}

#[test]
fn the_pin_question_can_be_cancelled() {
    let (a, b, to) = pair("pin-cancel");
    with_pin(&b);
    a.engine.send(Cmd::Send(to, vec![a.file()]));
    let id = a.asks_pin(false);
    a.engine.send(Cmd::Drop(id));
    assert_eq!(a.ended().stage, Stage::Stopped("Cancelled".into()));
}

impl Side {
    fn close(&mut self) {
        self.engine = Engine::pretend(View::default()).0;
    }

    fn open(&mut self, name: &str) {
        self.engine = start(&self.at, name, self.port);
    }
}

/// Bar is closed, so a file does not arrive, and Bar leaves the list.
fn failed_and_gone(test: &str) -> (Side, Side, String) {
    let (a, mut b, to) = pair(test);
    b.close();
    a.engine.send(Cmd::Send(to.clone(), vec![a.file()]));
    assert!(matches!(a.ended().stage, Stage::Stopped(_)));
    a.until("alone", |v| v.peers.is_empty());
    (a, b, to)
}

#[test]
fn a_device_that_returns_is_listed_when_it_says_hello() {
    let (a, mut b, _) = failed_and_gone("hello");
    b.open("Bar");
    // Only Bar knocks. Foo does not look.
    b.meet(&a);
    a.until("listed again", |v| v.peers.len() == 1);
}

#[test]
fn a_device_that_returns_is_found_by_the_check() {
    let (a, mut b, _) = failed_and_gone("return");
    b.open("Bar");
    b.until("ready", |v| v.problem.is_none());
    let end = Instant::now() + Duration::from_secs(10);
    while a.engine.view().peers.is_empty() {
        assert!(Instant::now() < end, "never found again");
        a.engine.send(Cmd::Check);
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn trying_again_works_after_the_device_returned() {
    let (a, mut b, to) = failed_and_gone("again");
    b.open("Bar");
    b.until("ready", |v| v.problem.is_none());
    std::thread::sleep(Duration::from_millis(500));
    a.engine.send(Cmd::Send(to, vec![a.file()]));
    b.answer(true);
    assert_eq!(b.ended().stage, Stage::Done);
    assert_eq!(a.ended().stage, Stage::Done);
    // That it answered is noticed too.
    a.until("listed again", |v| v.peers.len() == 1);
}

/// Says that it is the device `id`, but without encryption, so that it cannot
/// prove it. Returns its port, and all that it was asked for.
fn impostor(id: &str) -> (u16, Arc<Mutex<Vec<String>>>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let body = format!(
        r#"{{"alias":"Bar","version":"2.1","deviceType":"mobile",
        "token":"{id}","fingerprint":"{id}","download":false,
        "sessionId":"1","files":{{}}}}"#
    );
    let heard = Arc::new(Mutex::new(vec![]));
    let all = heard.clone();
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut s = stream.unwrap();
            let mut first = [0; 4096];
            let n = s.read(&mut first).unwrap_or(0);
            let text = String::from_utf8_lossy(&first[..n]).into_owned();
            all.lock().unwrap().push(text);
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (port, heard)
}

#[test]
fn nothing_is_sent_without_encryption() {
    // Foo knows Bar, but Bar is not there. Somebody takes its place.
    let (mut a, b, bar) = pair("impostor");
    drop(b);
    a.close();
    a.open("Foo");
    let (port, heard) = impostor(&bar);
    let end = Instant::now() + Duration::from_secs(10);
    let peer = loop {
        let knock = Cmd::Knock("127.0.0.1".into(), port, Http);
        a.engine.send(knock);
        std::thread::sleep(Duration::from_millis(100));
        if let Some(p) = a.engine.view().peers.first() {
            break p.clone();
        }
        assert!(Instant::now() < end, "never met: {heard:?}");
    };
    assert_eq!(peer.id, bar);
    assert!(!peer.proven);
    a.engine.send(Cmd::Send(bar, vec![a.file()]));
    let end = a.ended();
    let heard = heard.lock().unwrap().join("\n");
    assert!(!heard.contains("prepare-upload"), "{heard}");
    let Stage::Stopped(why) = end.stage else {
        panic!("{:?}", end.stage)
    };
    assert!(why.contains("ncryption"), "{why}");
}
