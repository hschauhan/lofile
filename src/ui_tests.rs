// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Clicks through the window, with made-up devices.

use crate::art::Mood;
use crate::engine::{Ask, Cmd, Engine, Move, Peer, Stage, View};
use crate::store::Settings;
use crate::theme;
use crate::ui::{look, Choose, Gui, Pick};
use eframe::egui::Vec2;
use egui_kittest::{kittest::Queryable, Harness};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

struct Try {
    h: Harness<'static, Gui>,
    cmds: UnboundedReceiver<Cmd>,
    /// What the chooser was opened for.
    asked: Rc<RefCell<Vec<Choose>>>,
}

fn peers() -> View {
    let peer = |id: &str, name: &str, phone| Peer {
        id: id.into(),
        name: name.into(),
        phone,
    };
    View {
        peers: vec![peer("1", "Foo's phone", true)],
        ..Default::default()
    }
}

fn item(stage: Stage, incoming: bool) -> Move {
    Move {
        id: 7,
        incoming,
        who: "Foo's phone".into(),
        title: "a.txt".into(),
        done: 624,
        total: 1000,
        stage,
        paths: vec!["/tmp/a.txt".into()],
    }
}

/// `brings`: the files that the chooser finds.
fn window(v: View, brings: Vec<PathBuf>) -> Try {
    let (engine, cmds) = Engine::pretend(v);
    let asked = Rc::new(RefCell::new(vec![]));
    let log = asked.clone();
    let settings = Settings {
        name: "John".into(),
        folder: "/home/john/Downloads".into(),
    };
    let chooser = Box::new(move |c: Choose, back| {
        log.borrow_mut().push(c.clone());
        let back: std::sync::mpsc::Sender<Pick> = back;
        let _ = back.send(match c {
            _ if brings.is_empty() => Pick::Nothing,
            Choose::Files(to) => Pick::Files(to, brings.clone()),
            Choose::Folder(_) => Pick::Folder("/tmp/new".into()),
        });
    });
    let gui = Gui::new(engine, settings, None, channel().1, chooser);
    let mut ready = false;
    let mut h = Harness::builder()
        .with_size(Vec2::new(440.0, 800.0))
        .build_ui_state(
            move |ui, gui: &mut Gui| {
                if !ready {
                    theme::setup(ui.ctx());
                    ready = true;
                    return;
                }
                gui.draw(ui)
            },
            gui,
        );
    h.run_steps(3);
    Try { h, cmds, asked }
}

impl Try {
    fn click(&mut self, name: &str) {
        self.h.get_by_label(name).click();
        self.h.run_steps(4);
    }

    fn sees(&self, text: &str) -> bool {
        self.h.query_all_by_label(text).next().is_some()
    }

    fn cmd(&mut self) -> Option<Cmd> {
        self.cmds.try_recv().ok()
    }
}

#[test]
fn choose_files_then_send() {
    let file = std::env::temp_dir()
        .join(format!("lofile-ui-{}.txt", std::process::id()));
    std::fs::write(&file, "12345").unwrap();
    let mut t = window(peers(), vec![file.clone()]);
    assert!(t.sees("Drop files here"));
    t.click("Choose files");
    for _ in 0..500 {
        t.h.run_steps(1);
        if t.sees("5 bytes") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(t.sees("5 bytes"));
    t.click("Send");
    assert_eq!(t.cmd(), Some(Cmd::Send("1".into(), vec![file.clone()])));
    assert!(t.sees("Drop files here"));
    std::fs::remove_file(file).unwrap();
}

#[test]
fn send_without_files_asks_for_them() {
    let mut t = window(peers(), vec!["/tmp/x".into()]);
    t.click("Send");
    assert_eq!(*t.asked.borrow(), [Choose::Files(Some("1".into()))]);
    assert_eq!(t.cmd(), Some(Cmd::Send("1".into(), vec!["/tmp/x".into()])));
}

#[test]
fn a_closed_chooser_changes_nothing() {
    let mut t = window(peers(), vec![]);
    t.click("Send");
    t.click("Choose files");
    assert_eq!(t.asked.borrow().len(), 2);
    assert_eq!(t.cmd(), None);
    assert!(t.sees("Drop files here"));
}

#[test]
fn the_question_hides_everything_else() {
    for (button, yes) in [("Accept", true), ("Decline", false)] {
        let mut v = peers();
        v.asks.push(Ask {
            id: 3,
            from: "Foo's phone".into(),
            title: "3 files".into(),
            bytes: 24_000_000,
        });
        let mut t = window(v, vec![]);
        assert!(t.sees("Foo's phone wants to send"));
        assert!(t.sees("24 MB, to Downloads"));
        assert!(!t.sees("Send"));
        // A click in the first moment was meant for something else.
        t.click(button);
        assert_eq!(t.cmd(), None);
        std::thread::sleep(Duration::from_millis(850));
        t.h.run_steps(2);
        t.click(button);
        assert_eq!(t.cmd(), Some(Cmd::Answer(3, yes)));
        assert_eq!(t.cmd(), None);
        assert!(t.sees("Send"));
    }
}

#[test]
fn transfers() {
    let with = |stage, incoming| View {
        moves: vec![item(stage, incoming)],
        ..peers()
    };
    let mut t = window(with(Stage::Moving, false), vec![]);
    assert!(t.sees("to Foo's phone, 62 %"));
    t.click("Cancel");
    assert_eq!(t.cmd(), Some(Cmd::Drop(7)));

    let t = window(with(Stage::Done, true), vec![]);
    assert!(t.sees("Received from Foo's phone") && t.sees("Open folder"));

    let no = Stage::Stopped("Declined".into());
    let mut t = window(with(no, false), vec![]);
    assert!(t.sees("Foo's phone: Declined"));
    t.click("Try again");
    assert_eq!(t.cmd(), Some(Cmd::Drop(7)));
    // The files wait for a device, as if they had been chosen again.
    assert!(t.sees("Clear"));
    t.click("Send");
    let again = Cmd::Send("1".into(), vec!["/tmp/a.txt".into()]);
    assert_eq!(t.cmd(), Some(again));
}

#[test]
fn settings() {
    let mut t = window(peers(), vec!["x".into()]);
    t.click("Settings");
    assert!(!t.sees("Send"));
    t.click("Change");
    let mut now = Settings {
        name: "John".into(),
        folder: "/tmp/new".into(),
    };
    assert_eq!(t.cmd(), Some(Cmd::Change(now.clone())));
    let field = t.h.get_by_label("Name that others see");
    field.focus();
    t.h.run_steps(2);
    t.h.get_by_label("Name that others see").type_text(" Doe");
    t.h.run_steps(2);
    t.click("Done");
    now.name = "John Doe".into();
    assert_eq!(t.cmd(), Some(Cmd::Change(now)));
    assert!(t.sees("You are John Doe"));
}

#[test]
fn an_empty_place_says_what_to_do() {
    let mut t = window(View::default(), vec![]);
    let text = "Nobody yet. Open LocalSend on the other device, in the same \
                network.";
    assert!(t.sees(text));
    t.click("Search again");
    assert_eq!(t.cmd(), Some(Cmd::Search));
}

#[test]
fn the_tray_tells() {
    assert_eq!(look(&peers()).mood, Mood::Ready);
    let mut v = peers();
    v.moves.push(item(Stage::Moving, true));
    assert_eq!(look(&v).text, "a.txt, 62 %");
    v.problem = Some("Foo".into());
    assert_eq!(look(&v).mood, Mood::Trouble);
}
