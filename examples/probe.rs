// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! LoFile without its window, for tests between several systems:
//!
//!   probe NAME FOLDER            prints who is there and what happens
//!   probe NAME FOLDER FILE TO    the same, and sends FILE to TO
//!
//! With these variables:
//!
//!   ACCEPT=no      answers no question
//!   PIN=1234       others must enter this
//!   ENTER=1,2      the PINs to try, one after the other
//!   FAVORITE=NAME  makes the device a favorite when it is there
//!   GO=FILE        sends only when this file exists
//!   AGAIN=yes      sends again after a failure, like the button

use localsend::multicast::DEFAULT_PORT;
use lofile::engine::{Cmd, Engine, Move, Setup, Stage};
use lofile::store::{Favorite, Identity, Settings};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = PathBuf::from(&args[1]);
    std::fs::create_dir_all(at.join("in"))?;
    let mut settings = Settings {
        name: args[0].clone(),
        folder: at.join("in"),
        pin: var("PIN"),
        ..Settings::load(&at)
    };
    let setup = Setup {
        settings: settings.clone(),
        identity: Identity::load(&at)?,
        port: DEFAULT_PORT,
        quiet: false,
    };
    let engine = Engine::start(setup, Arc::new(|| {}));
    let start = Instant::now();
    let accept = var("ACCEPT").is_none_or(|a| a != "no");
    let again = var("AGAIN").is_some();
    let go = var("GO");
    let mut liked = var("FAVORITE");
    let pins = var("ENTER").unwrap_or_default();
    let mut pins = pins.split(',').filter(|p| !p.is_empty());
    let mut said = String::new();
    let mut sent = false;
    let mut checked = Instant::now();
    loop {
        let v = engine.view();
        for a in v.asks.iter().filter(|_| accept) {
            engine.send(Cmd::Answer(a.id, true))
        }
        let names: Vec<_> = v.peers.iter().map(|p| &p.name).collect();
        let asks: Vec<_> = v.asks.iter().map(|a| (&a.from, &a.title)).collect();
        let tell = |m: &Move| {
            let how = if m.unasked { ", unasked" } else { "" };
            format!("{} {}: {:?}{how}", m.who, m.title, m.stage)
        };
        let moves: Vec<_> = v.moves.iter().map(tell).collect();
        let now =
            format!("{:?} there {names:?} asks {asks:?} {moves:?}", v.problem);
        if now != said {
            println!("{:6.1} {now}", start.elapsed().as_secs_f32());
            said = now
        }
        // As the window does it.
        if checked.elapsed() > Duration::from_secs(5) {
            checked = Instant::now();
            engine.send(Cmd::Check)
        }
        let liked_one = v
            .peers
            .iter()
            .find(|p| p.proven && Some(&p.name) == liked.as_ref());
        if let Some(p) = liked_one {
            settings.favorites.push(Favorite {
                id: p.id.clone(),
                name: p.name.clone(),
            });
            settings.save(&at)?;
            engine.send(Cmd::Change(settings.clone()));
            println!("       {} is a favorite now", p.name);
            liked = None
        }
        for m in v.moves.iter().filter(|m| !m.incoming) {
            match m.stage {
                Stage::Pin(_) => {
                    if let Some(p) = pins.next() {
                        println!("       enters {p}");
                        engine.send(Cmd::Pin(m.id, p.into()));
                        std::thread::sleep(Duration::from_millis(500))
                    }
                }
                Stage::Stopped(_) if again => {
                    std::thread::sleep(Duration::from_secs(1));
                    engine.send(Cmd::Drop(m.id));
                    engine.send(Cmd::Send(m.to.clone(), m.paths.clone()));
                    std::thread::sleep(Duration::from_millis(200))
                }
                _ => {}
            }
        }
        let may = go.as_ref().is_none_or(|g| Path::new(g).exists());
        if let ([_, _, file, to], false, true) = (&args[..], sent, may) {
            if let Some(p) = v.peers.iter().find(|p| &p.name == to) {
                engine.send(Cmd::Send(p.id.clone(), vec![file.into()]));
                sent = true
            }
        }
        std::thread::sleep(Duration::from_millis(100))
    }
}
