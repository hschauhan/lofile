// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Nothing may be in the program without its copyright notice and licence.

use lofile::licences::TEXT;
use std::process::Command;

fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().unwrap();
    assert!(out.status.success(), "{program} {args:?} failed");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn every_library_is_listed_with_its_version() {
    let args = "tree --locked -e normal --target x86_64-unknown-freebsd \
                --prefix none -f {p}";
    let args: Vec<&str> = args.split_whitespace().collect();
    let tree = run(env!("CARGO"), &args);
    let mut seen = 0;
    for l in tree.lines().filter(|l| !l.starts_with("lofile ")) {
        let mut w = l.split(' ');
        let (name, version) = (w.next().unwrap(), w.next().unwrap());
        let entry = format!("\n{name} {}\n    ", &version[1..]);
        assert!(
            TEXT.contains(&entry),
            "{name} {version} is missing: run \
             cargo run --example licences > assets/LICENCES.txt"
        );
        seen += 1
    }
    assert!(seen > 100);
}

#[test]
fn the_libraries_of_the_system_are_listed() {
    if !cfg!(target_os = "freebsd") {
        return;
    }
    let all = run("readelf", &["-d", env!("CARGO_BIN_EXE_lofile")]);
    let mut seen = 0;
    for l in all.lines().filter(|l| l.contains("NEEDED")) {
        let name = l.split(['[', ']']).nth(1).unwrap();
        let name = name.split(".so").next().unwrap();
        assert!(TEXT.contains(name), "{name} is not in system.txt");
        seen += 1
    }
    assert!(seen > 0);
}

#[test]
fn the_program_shows_the_notice_of_localsend() {
    let out = run(env!("CARGO_BIN_EXE_lofile"), &["--licenses"]);
    assert_eq!(out, TEXT);
    for part in [
        "Copyright 2022-2026 Tien Nam Do",
        "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
        "END OF TERMS AND CONDITIONS",
    ] {
        assert!(out.contains(part), "{part}")
    }
}
