// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The copyright notices and licences of everything that is part of the
//! program. They are inside it, so that nobody gets it without them.

use std::sync::OnceLock;

/// Written by `examples/licences.rs`.
pub const TEXT: &str = include_str!("../assets/LICENCES.txt");

/// A library or a font.
pub struct Part {
    pub name: &'static str,
    /// The short name of its licence, and who made it.
    pub licence: &'static str,
    /// It belongs to the system, and is not inside the program.
    pub system: bool,
    /// All its licence texts, for a narrow window.
    pub text: String,
}

/// Everything, in the order of [`TEXT`]: LoFile itself is the first.
pub fn parts() -> &'static [Part] {
    static PARTS: OnceLock<Vec<Part>> = OnceLock::new();
    PARTS.get_or_init(|| read(TEXT))
}

pub fn localsend() -> Option<&'static Part> {
    parts().iter().find(|p| p.name.starts_with("localsend "))
}

fn read(text: &'static str) -> Vec<Part> {
    let mut all: Vec<Part> = vec![];
    let line = "=".repeat(78) + "\n";
    for block in text.split(line.as_str()) {
        let system = block.starts_with("Libraries of the system");
        if system || block.starts_with("Libraries and fonts") {
            let mut lines = block.lines().skip(2).filter(|l| !l.is_empty());
            while let (Some(name), Some(licence)) = (lines.next(), lines.next())
            {
                let (licence, text) = (licence.trim(), String::new());
                all.push(Part {
                    name,
                    licence,
                    system,
                    text,
                })
            }
        }
        let Some((names, licence)) = block
            .strip_prefix("For:\n")
            .and_then(|b| b.split_once("\n\n"))
        else {
            continue;
        };
        for l in names.lines().map(str::trim) {
            let (name, holder) = l.split_once(": ").unwrap_or((l, ""));
            if let Some(p) = all.iter_mut().find(|p| p.name == name) {
                for t in [holder, &flow(licence.trim_end())] {
                    if !p.text.is_empty() && !t.is_empty() {
                        p.text.push_str("\n\n")
                    }
                    p.text.push_str(t)
                }
            }
        }
    }
    all
}

/// Lines that were broken for a wide page are one paragraph again.
fn flow(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    let mut last = "";
    for words in text.lines().map(str::trim) {
        // Only a long line was broken because the page ended.
        if last.len() > 50 && !words.is_empty() {
            all.push(' ')
        } else if !all.is_empty() {
            all.push('\n')
        }
        all.push_str(words);
        last = words
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_has_its_licence_text() {
        assert!(parts().len() > 300);
        for p in parts() {
            assert!(!p.licence.is_empty(), "{}", p.name);
            assert!(p.text.len() > 200, "{}", p.name)
        }
        assert!(parts()[0].name.starts_with("lofile "));
        assert!(parts().iter().any(|p| p.system));
    }

    #[test]
    fn localsend_has_its_copyright_and_the_apache_licence() {
        let t = &localsend().unwrap().text;
        assert!(t.starts_with("Copyright 2022-2026 Tien Nam Do"));
        assert!(t.contains("Version 2.0, January 2004"));
        assert!(t.ends_with("END OF TERMS AND CONDITIONS"));
    }

    #[test]
    fn no_word_is_lost() {
        let text = "a line that is long enough to have been broken here,\n   \
                    and goes on\n\n  1. next";
        let words =
            |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(words(text), words(&flow(text)));
        assert_eq!(flow(text).lines().count(), 3);
    }
}
