// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! One window per user: starting LoFile again shows the one that runs.

use crate::tray::{OnEvent, TrayEvent};
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

/// `Mine(None)`: this cannot be found out here, so just start.
pub enum Door {
    Mine(Option<UnixDatagram>),
    Taken,
}

/// Where the door is: a socket in the user's own folder.
pub fn place() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join(".local/state/lofile/window")
}

/// Knocks, and takes the place if nobody answers.
pub fn enter(at: &Path) -> Door {
    if let Ok(s) = UnixDatagram::unbound() {
        if s.send_to(b"open", at).is_ok() {
            return Door::Taken;
        }
    }
    // Nobody listens: left over from a program that was killed.
    if let Some(d) = at.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::remove_file(at);
    Door::Mine(UnixDatagram::bind(at).ok())
}

/// Opens the window whenever somebody knocks.
pub fn listen(door: UnixDatagram, on: OnEvent) {
    std::thread::spawn(move || {
        let mut b = [0; 16];
        while let Ok(n) = door.recv(&mut b) {
            if &b[..n] == b"open" {
                on(TrayEvent::Open)
            }
        }
    });
}

#[test]
fn the_second_start_opens_the_first() {
    let at = std::env::temp_dir()
        .join(format!("lofile-once-{}/window", std::process::id()));
    let Door::Mine(Some(d)) = enter(&at) else {
        panic!("the first one")
    };
    let (send, recv) = std::sync::mpsc::channel();
    let send = std::sync::Mutex::new(send);
    listen(
        d,
        std::sync::Arc::new(move |e| {
            let _ = send.lock().unwrap().send(e);
        }),
    );
    assert!(matches!(enter(&at), Door::Taken));
    assert_eq!(
        recv.recv_timeout(std::time::Duration::from_secs(5)),
        Ok(TrayEvent::Open)
    );
    // One that was killed leaves its file behind.
    let old = at.with_file_name("old");
    drop(UnixDatagram::bind(&old).unwrap());
    assert!(matches!(enter(&old), Door::Mine(Some(_))));
    let _ = std::fs::remove_dir_all(at.parent().unwrap());
}
