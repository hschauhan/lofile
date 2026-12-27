// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What LoFile remembers: its name, the folder for received files, and the
//! certificate by which other devices know this computer again.

use anyhow::{Context, Result};
use localsend::crypto::cert;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// A device whose files are saved without asking.
#[derive(Clone, Debug, PartialEq)]
pub struct Favorite {
    /// The fingerprint of its certificate.
    pub id: String,
    /// Its name when it became a favorite.
    pub name: String,
}

/// The settings of the user.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// The name that other devices show.
    pub name: String,
    /// Where received files go.
    pub folder: PathBuf,
    /// What others have to enter before they can send.
    pub pin: Option<String>,
    pub favorites: Vec<Favorite>,
}

/// The certificate and its key, both as PEM.
#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub cert: String,
    pub key: String,
    pub fingerprint: String,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
}

/// The folder with everything that is remembered.
pub fn place() -> PathBuf {
    config().join("lofile")
}

/// The name of this computer, without its domain.
fn hostname() -> String {
    let mut b = [0u8; 256];
    // SAFETY: the buffer is as long as it says, and one byte stays zero.
    unsafe { libc::gethostname(b.as_mut_ptr().cast(), b.len() - 1) };
    let end = b.iter().position(|c| *c == 0).unwrap_or(0);
    let all = String::from_utf8_lossy(&b[..end]).into_owned();
    match all.split('.').next() {
        Some(name) if !name.is_empty() => name.into(),
        _ => "FreeBSD".into(),
    }
}

/// The folder for downloads as the desktop has it, in `user-dirs.dirs`.
fn downloads(dirs: &str, home: &Path) -> PathBuf {
    dirs.lines()
        .find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))
        .map(|v| v.trim().trim_matches('"'))
        .and_then(|v| match v.strip_prefix("$HOME/") {
            Some(rest) if !rest.is_empty() => Some(home.join(rest)),
            Some(_) => None,
            None => Some(PathBuf::from(v)).filter(|p| p.is_absolute()),
        })
        .unwrap_or_else(|| home.join("Downloads"))
}

impl Settings {
    /// What was saved, or what fits this computer.
    pub fn load(at: &Path) -> Settings {
        let text = std::fs::read_to_string(at.join("settings"));
        let text = text.unwrap_or_default();
        let get = |key: &str| {
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, v)| *k == key && !v.is_empty())
                .map(|(_, v)| v.to_string())
        };
        let favorites = text
            .lines()
            .filter_map(|l| l.strip_prefix("favorite=")?.split_once(' '))
            .map(|(id, name)| Favorite {
                id: id.into(),
                name: name.into(),
            })
            .collect();
        Settings {
            pin: get("pin"),
            favorites,
            name: get("name").unwrap_or_else(hostname),
            folder: get("folder").map(PathBuf::from).unwrap_or_else(|| {
                let dirs = config().join("user-dirs.dirs");
                let dirs = std::fs::read_to_string(dirs);
                downloads(&dirs.unwrap_or_default(), &home())
            }),
        }
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.favorites.iter().any(|f| f.id.eq_ignore_ascii_case(id))
    }

    pub fn save(&self, at: &Path) -> Result<()> {
        std::fs::create_dir_all(at)?;
        let mut text =
            format!("name={}\nfolder={}\n", self.name, self.folder.display());
        if let Some(pin) = &self.pin {
            text += &format!("pin={pin}\n")
        }
        for f in &self.favorites {
            text += &format!("favorite={} {}\n", f.id, f.name)
        }
        // First beside it: a full disk must not cost the old settings.
        let new = at.join("settings.new");
        let _ = std::fs::remove_file(&new);
        // The PIN is nobody else's business.
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?
            .write_all(text.as_bytes())?;
        std::fs::rename(&new, at.join("settings"))?;
        Ok(())
    }
}

impl Identity {
    /// The one from the last time; the first time, a new one.
    pub fn load(at: &Path) -> Result<Identity> {
        let file = at.join("identity.pem");
        match std::fs::read_to_string(&file) {
            Ok(text) => Identity::parse(&text)
                .with_context(|| format!("{} is damaged", file.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let new = cert::generate_self_signed()?;
                std::fs::create_dir_all(at)?;
                // It has the private key: only for the user.
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&file)?;
                write!(f, "{}{}", new.certificate_pem, new.private_key_pem)?;
                Ok(Identity {
                    cert: new.certificate_pem,
                    key: new.private_key_pem,
                    fingerprint: new.fingerprint,
                })
            }
            Err(e) => Err(e).with_context(|| file.display().to_string()),
        }
    }

    fn parse(text: &str) -> Result<Identity> {
        let all = pem::parse_many(text)?;
        let find = |end: &str| {
            all.iter()
                .find(|p| p.tag().ends_with(end))
                .with_context(|| format!("no {end}"))
        };
        let c = find("CERTIFICATE")?;
        Ok(Identity {
            cert: pem::encode(c),
            key: pem::encode(find("PRIVATE KEY")?),
            fingerprint: cert::fingerprint_from_cert_der(c.contents()),
        })
    }
}

/// Starts LoFile in the tray at each login.
pub mod login {
    use std::path::PathBuf;

    const ENTRY: &str = "\
[Desktop Entry]
Type=Application
Name=LoFile
Comment=Send files to nearby phones and computers
Exec=lofile --hidden
Icon=lofile
Terminal=false
";

    fn file() -> PathBuf {
        super::config().join("autostart/lofile.desktop")
    }

    pub fn is_on() -> bool {
        file().exists()
    }

    pub fn set(on: bool) -> std::io::Result<()> {
        let f = file();
        if !on {
            return std::fs::remove_file(f);
        }
        std::fs::create_dir_all(f.parent().unwrap())?;
        std::fs::write(f, ENTRY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let id = std::process::id();
        std::env::temp_dir().join(format!("lofile-{name}-{id}"))
    }

    #[test]
    fn settings_come_back() {
        let at = folder("settings");
        assert!(!Settings::load(&at).name.is_empty());
        let s = Settings {
            name: "Foo = Bar".into(),
            folder: "/tmp/foo bar".into(),
            pin: Some("48 21".into()),
            favorites: vec![Favorite {
                id: "AB12".into(),
                name: "Foo's phone = 1".into(),
            }],
        };
        assert!(s.is_favorite("ab12") && !s.is_favorite("AB1"));
        s.save(&at).unwrap();
        s.save(&at).unwrap();
        assert_eq!(Settings::load(&at), s);
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn the_identity_stays_the_same_and_private() {
        use std::os::unix::fs::PermissionsExt;
        let at = folder("identity");
        let first = Identity::load(&at).unwrap();
        let again = Identity::load(&at).unwrap();
        assert_eq!(first.fingerprint, again.fingerprint);
        let file = at.join("identity.pem");
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        // A damaged one is never replaced silently.
        std::fs::write(&file, "nonsense").unwrap();
        assert!(Identity::load(&at).is_err());
        std::fs::remove_dir_all(at).unwrap();
    }

    #[test]
    fn finds_the_download_folder() {
        let home = Path::new("/home/foo");
        let of = |text: &str| downloads(text, home);
        assert_eq!(of(""), home.join("Downloads"));
        assert_eq!(
            of("# x\nXDG_DOWNLOAD_DIR=\"$HOME/Foo\"\n"),
            home.join("Foo")
        );
        assert_eq!(of("XDG_DOWNLOAD_DIR=\"/data\""), Path::new("/data"));
        // The desktop's way to say that there is none.
        assert_eq!(of("XDG_DOWNLOAD_DIR=\"$HOME/\""), home.join("Downloads"));
    }
}
