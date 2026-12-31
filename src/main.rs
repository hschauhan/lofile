// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The window with its tray icon.

use eframe::egui;
use localsend::multicast::DEFAULT_PORT;
use lofile::art::{pixels, Mood};
use lofile::engine::{Engine, Setup, Wake};
use lofile::store::{self, Favorite, Identity, Settings};
use lofile::{licences, once, theme, tray, ui};
use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::sync::Arc;

const HELP: &str = "\
LoFile sends files to nearby phones and computers. Works with LocalSend.

  lofile            opens the window
  lofile --hidden   starts in the tray
  lofile --version  shows the version
  lofile --licenses shows the copyright and licence of everything in it";

/// Made-up devices, for pictures. LOFILE_SHOW: "ask", or nothing.
#[cfg(debug_assertions)]
fn pretend() -> Engine {
    use lofile::engine::{Ask, Move, Peer, Stage, View};
    let peer = |id: &str, name: &str, phone| Peer {
        id: id.into(),
        name: name.into(),
        phone,
        proven: true,
    };
    let item = |id, incoming, title: &str, stage| Move {
        id,
        incoming,
        who: "Foo's phone".into(),
        to: "1".into(),
        title: title.into(),
        done: 62,
        total: 100,
        stage,
        paths: vec![],
        unasked: false,
    };
    let mut v = View {
        peers: vec![
            peer("1", "Foo's phone", true),
            peer("2", "John's laptop", false),
        ],
        moves: vec![
            item(4, false, "holiday.mp4", Stage::Moving),
            item(3, true, "3 files", Stage::Done),
            item(2, false, "notes.pdf", Stage::Stopped("Declined".into())),
        ],
        ..Default::default()
    };
    let show = std::env::var("LOFILE_SHOW").unwrap_or_default();
    if show == "ask" {
        v.asks.push(Ask {
            id: 1,
            from: "Foo's phone".into(),
            title: "3 files".into(),
            bytes: 24_000_000,
        })
    }
    if show == "pin" {
        v.moves.insert(0, item(5, false, "a.txt", Stage::Pin(true)))
    }
    if show == "empty" {
        v = View::default()
    }
    Engine::pretend(v).0
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|b| a == b);
    let demo = cfg!(debug_assertions) && has("--demo");
    let known = |a: &String| a == "--hidden" || demo && a == "--demo";
    if has("--version") {
        println!("LoFile {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if has("--licenses") || has("--licences") {
        use std::io::Write;
        // Not println: whoever reads it may stop early, as in "| head".
        let _ = std::io::stdout().write_all(licences::TEXT.as_bytes());
        return ExitCode::SUCCESS;
    }
    if !args.iter().all(known) {
        let asked = has("--help") || has("-h");
        println!("{HELP}");
        return if asked { ExitCode::SUCCESS } else { 2.into() };
    }
    match window(demo, has("--hidden")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lofile: {e}");
            ExitCode::FAILURE
        }
    }
}

fn window(demo: bool, hidden: bool) -> Result<(), String> {
    // Started again: show the window that is there already.
    let door = match demo {
        true => None,
        false => match once::enter(&once::place()) {
            once::Door::Mine(d) => d,
            once::Door::Taken => return Ok(()),
        },
    };
    let place = store::place();
    let settings = match demo {
        true => Settings {
            name: "John's computer".into(),
            folder: "/home/john/Downloads".into(),
            pin: Some("4821".into()),
            favorites: vec![Favorite {
                id: "1".into(),
                name: "Foo's phone".into(),
            }],
        },
        false => Settings::load(&place),
    };
    let identity = match demo {
        true => None,
        false => Some(Identity::load(&place).map_err(|e| format!("{e:#}"))?),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LoFile")
            .with_app_id("lofile")
            .with_visible(!hidden)
            .with_inner_size([440.0, 620.0])
            .with_min_inner_size([340.0, 320.0])
            .with_icon(egui::IconData {
                rgba: pixels(128, Mood::Ready),
                width: 128,
                height: 128,
            }),
        ..Default::default()
    };
    let run = eframe::run_native(
        "LoFile",
        options,
        Box::new(move |cc| {
            theme::setup(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let wake: Wake = Arc::new(move || ctx.request_repaint());
            let (send, events) = channel();
            let poke = wake.clone();
            let on: tray::OnEvent = Arc::new(move |e| {
                let _ = send.send(e);
                poke()
            });
            if let Some(d) = door {
                once::listen(d, on.clone())
            }
            let icon = match demo {
                true => None,
                false => tray::Tray::new(on, hidden),
            };
            let engine = match identity {
                Some(identity) => Engine::start(
                    Setup {
                        settings: settings.clone(),
                        identity,
                        port: DEFAULT_PORT,
                        quiet: false,
                    },
                    wake.clone(),
                ),
                #[cfg(debug_assertions)]
                None => pretend(),
                #[cfg(not(debug_assertions))]
                None => unreachable!(),
            };
            let chooser = ui::gtk(wake);
            let mut gui = ui::Gui::new(engine, settings, icon, events, chooser);
            gui.place = (!demo).then_some(place);
            // Without a tray there would be no way in.
            if hidden && gui.has_tray() {
                gui.hide_frames = 3;
                gui.shown = false
            } else if hidden {
                cc.egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Visible(true))
            }
            #[cfg(debug_assertions)]
            {
                gui.open(&std::env::var("LOFILE_SHOW").unwrap_or_default());
                gui.shot =
                    std::env::var_os("LOFILE_SHOT").map(|p| (p.into(), 60));
                if std::env::var_os("LOFILE_DARK").is_some() {
                    cc.egui_ctx.set_theme(egui::Theme::Dark)
                }
            }
            Ok(Box::new(gui))
        }),
    );
    run.map_err(|e| e.to_string())
}
