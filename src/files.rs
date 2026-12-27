// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Files on this computer: what is sent, and where received ones go.

use localsend::util::filename::{sanitize, Rules};
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// A file to send.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    /// Its name for the other device. In a folder: "Folder/name".
    pub name: String,
    pub size: u64,
}

/// All files among these paths, and how many could not be read. Folders bring
/// everything inside them, but links inside are not followed.
pub fn collect(paths: &[PathBuf]) -> (Vec<Item>, usize) {
    let (mut all, mut bad) = (vec![], 0);
    for p in paths {
        // "." and the like have no name of their own.
        let Ok(p) = std::path::absolute(p) else {
            bad += 1;
            continue;
        };
        let above = p.parent().unwrap_or(Path::new("/"));
        for e in WalkDir::new(&p).sort_by_file_name() {
            // The user has chosen this one itself, so a link counts here.
            let meta = e.map(|e| match e.depth() {
                0 => (e.path().metadata().ok(), e.into_path()),
                _ => (e.metadata().ok(), e.into_path()),
            });
            match meta {
                Ok((Some(m), path)) if m.is_file() => {
                    let name = path.strip_prefix(above).unwrap_or(&path);
                    all.push(Item {
                        name: name.to_string_lossy().into_owned(),
                        size: m.len(),
                        path,
                    })
                }
                Ok((Some(_), _)) => {}
                _ => bad += 1,
            }
        }
    }
    (all, bad)
}

/// Creates an empty file for a received one, and never touches an existing
/// one: "a.txt" becomes "a (1).txt".
///
/// The name comes from another device, so it is not to be trusted. Folders in
/// it are kept, but nothing in it can lead out of `folder`.
pub fn create(folder: &Path, name: &str) -> std::io::Result<PathBuf> {
    let mut parts: Vec<String> = name
        .split(['/', '\\'])
        .filter(|p| !matches!(p.trim(), "" | "." | ".."))
        .map(|p| sanitize(p, Rules::Posix))
        .collect();
    let last = parts.pop().unwrap_or_else(|| "file".into());
    let mut dir = folder.to_path_buf();
    dir.extend(parts);
    std::fs::create_dir_all(&dir)?;
    let (stem, end) = match last.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (last.as_str(), String::new()),
    };
    let mut path = dir.join(&last);
    for n in 1.. {
        match File::create_new(&path) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                path = dir.join(format!("{stem} ({n}){end}"))
            }
            done => return done.map(|_| path),
        }
    }
    unreachable!()
}

/// A size as people read it.
pub fn size(bytes: u64) -> String {
    let mut v = bytes as f64;
    for unit in ["bytes", "KB", "MB", "GB"] {
        if v < 999.5 {
            return match unit {
                "bytes" if bytes == 1 => "1 byte".into(),
                "bytes" => format!("{bytes} bytes"),
                _ if v < 9.95 => format!("{v:.1} {unit}"),
                _ => format!("{v:.0} {unit}"),
            };
        }
        v /= 1000.0
    }
    format!("{v:.1} TB")
}

/// "a.txt" or "3 files".
pub fn title<'a>(names: impl ExactSizeIterator<Item = &'a str>) -> String {
    let mut names = names;
    match names.len() {
        1 => {
            let name = names.next().unwrap();
            line(name.rsplit('/').next().unwrap_or(name))
        }
        n => format!("{n} files"),
    }
}

/// Text from another device, made fit for one line of the window.
pub fn line(text: &str) -> String {
    let odd = |c: &char| {
        // These turn the direction of the text around, to disguise a name.
        matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    text.chars()
        .filter(|c| !c.is_control() && !odd(c))
        .take(200)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let id = std::process::id();
        let at = std::env::temp_dir().join(format!("lofile-{name}-{id}"));
        std::fs::create_dir_all(&at).unwrap();
        at
    }

    #[test]
    fn a_folder_brings_its_files_with_their_places() {
        let at = folder("collect");
        std::fs::create_dir_all(at.join("Foo/deep")).unwrap();
        std::fs::write(at.join("Foo/a.txt"), "12345").unwrap();
        std::fs::write(at.join("Foo/deep/b.txt"), "1").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", at.join("Foo/link")).unwrap();
        std::fs::write(at.join("c.txt"), "").unwrap();
        let (all, bad) =
            collect(&[at.join("Foo"), at.join("c.txt"), at.join("gone")]);
        let names: Vec<_> = all.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Foo/a.txt", "Foo/deep/b.txt", "c.txt"]);
        assert_eq!((all[0].size, bad), (5, 1));
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn received_files_never_replace_others() {
        let at = folder("create");
        let of = |name: &str| {
            let p = create(&at, name).unwrap();
            p.strip_prefix(&at).unwrap().to_str().unwrap().to_string()
        };
        assert_eq!(of("a.txt"), "a.txt");
        assert_eq!(of("a.txt"), "a (1).txt");
        assert_eq!(of("a.txt"), "a (2).txt");
        assert_eq!(of(".foo"), ".foo");
        assert_eq!(of(".foo"), ".foo (1)");
        assert_eq!(of("Foo/b.txt"), "Foo/b.txt");
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn received_names_stay_in_the_folder() {
        let at = folder("escape");
        for name in [
            "../../x",
            "/etc/x",
            "..\\..\\x",
            "foo/../../../x",
            "..",
            "",
            "/",
            " .. /x",
            "a\0b",
            "./././x",
        ] {
            let p = create(&at, name).unwrap();
            assert!(p.starts_with(&at), "{name:?} went to {p:?}");
            assert!(!p.to_str().unwrap().contains(".."), "{p:?}");
            let real = p.canonicalize().unwrap();
            assert!(real.starts_with(at.canonicalize().unwrap()));
        }
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn texts() {
        assert_eq!(size(0), "0 bytes");
        assert_eq!(size(1), "1 byte");
        assert_eq!(size(999), "999 bytes");
        assert_eq!(size(1000), "1.0 KB");
        assert_eq!(size(24_000_000), "24 MB");
        assert_eq!(size(999_900), "1.0 MB");
        assert_eq!(size(4_200_000_000), "4.2 GB");
        assert_eq!(title(["Foo/a.txt"].into_iter()), "a.txt");
        assert_eq!(title(["a", "b"].into_iter()), "2 files");
        assert_eq!(line("a\nb\u{202e}c"), "abc");
    }
}
