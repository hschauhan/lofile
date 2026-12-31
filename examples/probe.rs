// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! LoFile without its window, for tests between two systems:
//!
//!   probe NAME FOLDER            accepts everything, prints who is there
//!   probe NAME FOLDER FILE TO    the same, and sends FILE to TO once

use localsend::multicast::DEFAULT_PORT;
use lofile::engine::{Cmd, Engine, Setup};
use lofile::store::{Identity, Settings};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at = PathBuf::from(&args[1]);
    std::fs::create_dir_all(at.join("in"))?;
    let setup = Setup {
        settings: Settings {
            name: args[0].clone(),
            folder: at.join("in"),
            ..Default::default()
        },
        identity: Identity::load(&at)?,
        port: DEFAULT_PORT,
        quiet: false,
    };
    let engine = Engine::start(setup, Arc::new(|| {}));
    let start = Instant::now();
    let mut said = String::new();
    let mut sent = false;
    loop {
        let v = engine.view();
        for a in &v.asks {
            engine.send(Cmd::Answer(a.id, true))
        }
        let names: Vec<_> = v.peers.iter().map(|p| &p.name).collect();
        let moves: Vec<_> = v
            .moves
            .iter()
            .map(|m| (&m.who, &m.title, &m.stage))
            .collect();
        let now = format!("{:?} {names:?} {moves:?}", v.problem);
        if now != said {
            println!("{:6.1} {now}", start.elapsed().as_secs_f32());
            said = now
        }
        if let ([_, _, file, to], false) = (&args[..], sent) {
            if let Some(p) = v.peers.iter().find(|p| &p.name == to) {
                engine.send(Cmd::Send(p.id.clone(), vec![file.into()]));
                sent = true
            }
        }
        std::thread::sleep(Duration::from_millis(100))
    }
}
