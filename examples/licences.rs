// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Writes the notices for everything that is part of the program. Run it after
//! each change of a library:
//!
//!   cargo run --example licences > assets/LICENCES.txt
//!
//! `assets/licences` has the texts of those who forgot them in their library.

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const HEAD: &str = "\
LoFile is made of its own code and of the work of many others. These are their
copyright notices and licences. Thank you all!";

const RULE: &str = "\
==============================================================================";

fn cargo(args: &[&str]) -> String {
    let cargo = std::env::var("CARGO").unwrap_or("cargo".into());
    let out = Command::new(cargo).args(args).output().unwrap();
    assert!(out.status.success(), "cargo {args:?} failed");
    String::from_utf8(out.stdout).unwrap()
}

/// All files of a library that have a licence in them.
fn texts(at: &Path, deep: usize, all: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let (p, name) = (e.path(), e.file_name());
        let name = name.to_string_lossy().to_lowercase();
        let named = ["licen", "copying", "notice", "unlicense", "copyright"]
            .iter()
            .any(|n| name.starts_with(n));
        let font = at.ends_with("fonts") && name.ends_with(".txt");
        // Where the GPL is offered, the other licence is taken.
        let code = [".rs", ".toml", ".html", "-gpl"]
            .iter()
            .any(|n| name.contains(n));
        if p.is_file() && (named || font) && !code {
            all.push(p)
        } else if p.is_dir() && deep > 0 && name != "tests" {
            texts(&p, deep - 1, all)
        }
    }
    all.sort();
}

/// Two texts are the same if only spaces and line ends differ.
fn same(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The Apache licence ends with advice how to use it. Many leave that out, and
/// some write their copyright into it: this is kept, for the list.
fn without_advice(text: &str) -> (String, Option<String>) {
    let end = "END OF TERMS AND CONDITIONS";
    let Some(at) = text.find(end).filter(|_| text.contains("Apache License"))
    else {
        return (text.into(), None);
    };
    let (terms, rest) = text.split_at(at + end.len());
    // More than the advice: another licence follows in the same file.
    if rest.len() > 1500 {
        return (text.into(), None);
    }
    let who = rest.lines().map(str::trim).find(|l| {
        l.starts_with("Copyright") && l.contains(|c: char| c.is_ascii_digit())
    });
    (terms.into(), who.map(Into::into))
}

fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    lines
        .join("\n")
        .replace('\u{c}', "")
        .trim_matches('\n')
        .into()
}

fn main() {
    let target = "x86_64-unknown-freebsd";
    let tree = cargo(&[
        "tree", "--locked", "-e", "normal", "--target", target, "--prefix",
        "none", "-f", "{p}",
    ]);
    let used: Vec<(&str, &str)> = tree
        .lines()
        .filter_map(|l| {
            let mut w = l.split(' ');
            Some((w.next()?, w.next()?.strip_prefix('v')?))
        })
        .collect();
    let all = cargo(&["metadata", "--locked", "--format-version", "1"]);
    let all: Value = serde_json::from_str(&all).unwrap();
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/licences");

    let mut list = vec![];
    // Each text once, with the names of all that it belongs to.
    let mut found: BTreeMap<String, (usize, String, Vec<String>)> =
        BTreeMap::new();
    let mut add = |file: &Path, who: &str| {
        let bytes = std::fs::read(file).unwrap();
        let text = tidy(&String::from_utf8_lossy(&bytes));
        let (text, holder) = without_advice(&text);
        let who = &match holder {
            Some(h) => format!("{who}: {h}"),
            None => who.to_string(),
        };
        let next = found.len();
        let entry = found.entry(same(&text)).or_insert((next, text, vec![]));
        if !entry.2.iter().any(|w| w == who) {
            entry.2.push(who.into())
        }
    };
    let title = concat!("lofile ", env!("CARGO_PKG_VERSION"));
    list.push(format!("{title}\n    MIT OR Apache-2.0, Himanshu Chauhan"));
    for f in ["LICENSE-MIT", "LICENSE-APACHE"] {
        add(&Path::new(env!("CARGO_MANIFEST_DIR")).join(f), title)
    }
    let mut engine = String::new();
    let mut missing = vec![];
    for p in all["packages"].as_array().unwrap() {
        let get = |k: &str| p[k].as_str().unwrap_or_default().to_string();
        let (name, version) = (get("name"), get("version"));
        if name == "lofile" || !used.contains(&(&name, &version)) {
            continue;
        }
        let title = format!("{name} {version}");
        let at = PathBuf::from(get("manifest_path"));
        let at = at.parent().unwrap();
        if name == "localsend" {
            let source = get("source");
            let source = source.trim_start_matches("git+");
            engine = format!(
                "LocalSend\n\n\
                 Copyright 2022-2026 Tien Nam Do\n\
                 Apache License 2.0, the text is below\n\n\
                 LoFile uses the LocalSend protocol and engine ({name} \
                 {version}), unchanged.\n\
                 https://localsend.org\n\
                 {}",
                source.split('?').next().unwrap(),
            );
            list.push(format!("{title}\n    Apache-2.0, Tien Nam Do"));
            add(&at.ancestors().nth(2).unwrap().join("LICENSE"), &title);
            continue;
        }
        let authors: Vec<&str> = p["authors"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a.as_str())
            // Nobody asked to have the mail address in here.
            .map(|a| a.split('<').next().unwrap().trim())
            .filter(|a| !a.is_empty())
            .collect();
        let mut line = format!("{title}\n    {}", get("license"));
        if !authors.is_empty() {
            line += &format!(", {}", authors.join(", "))
        }
        list.push(line);
        let mut files = vec![];
        texts(at, 3, &mut files);
        // Only the texts of fonts are inside this one, not that of its code.
        if files.is_empty() || name == "epaint_default_fonts" {
            let of_egui = get("repository").contains("emilk/egui");
            let from = if of_egui { "egui" } else { &name };
            let before = files.len();
            texts(&own.join(from), 0, &mut files);
            if files.len() == before {
                missing.push(title.clone())
            }
        }
        for f in files {
            add(&f, &title)
        }
    }
    for f in ["LICENSE-MIT", "LICENSE-APACHE"] {
        add(&own.join("rust").join(f), "Rust standard library")
    }
    let noto = own.with_file_name("fonts").join("OFL.txt");
    add(&noto, "Noto Sans (font)");
    let mut system = vec![];
    let known = std::fs::read_to_string(own.join("system.txt")).unwrap();
    for part in known.lines().collect::<Vec<_>>().chunks(3) {
        system.push(format!("{}\n{}", part[0], part[1]));
        for f in part[2].trim_start_matches([' ', '=']).split(' ') {
            add(&own.join("system").join(f), part[0])
        }
    }
    if !missing.is_empty() || engine.is_empty() {
        eprintln!("No licence text for: {missing:?}");
        exit(1)
    }
    list.push(
        "Rust standard library\n    MIT OR Apache-2.0, The Rust \
               Project contributors"
            .into(),
    );
    list.push("Noto Sans (font)\n    OFL-1.1, The Noto Project Authors".into());

    println!("{HEAD}\n\n{RULE}\n{engine}\n\n{RULE}");
    println!("Libraries and fonts in the program\n\n{}", list.join("\n"));
    println!(
        "\n{RULE}\nLibraries of the system that it uses\n\n{}",
        system.join("\n")
    );
    print!("\n{RULE}\nThe licence texts");
    let mut found: Vec<_> = found.into_values().collect();
    // That of LocalSend comes first.
    let own = |who: &[String]| who.iter().any(|w| w.starts_with("localsend "));
    found.sort_by_key(|f| (!own(&f.2), f.0));
    for (_, text, who) in found {
        println!("\n\n{RULE}\nFor:\n  {}\n\n{text}", who.join("\n  "))
    }
}
