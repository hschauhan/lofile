// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The program, the changelog and the README name the same version.

use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[test]
fn the_changelog_begins_with_this_version() {
    let log = include_str!("../CHANGELOG.md");
    let first = log.lines().find_map(|l| l.strip_prefix("## ")).unwrap();
    let (version, rest) = first.split_once(' ').unwrap();
    assert_eq!(version, VERSION);
    assert!(rest.starts_with('(') && rest.ends_with(')'), "{rest}");
}

#[test]
fn the_readme_names_this_version() {
    let readme = include_str!("../README.md");
    assert!(readme.contains(&format!("**{VERSION}**")));
}

#[test]
fn the_program_tells_its_version() {
    let run = Command::new(env!("CARGO_BIN_EXE_lofile"))
        .arg("--version")
        .output()
        .unwrap();
    let said = String::from_utf8(run.stdout).unwrap();
    assert_eq!(said, format!("LoFile {VERSION}\n"));
}
