// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Sends files to one device.

use crate::files::{self, Item};
use crate::net::Me;
use futures_util::StreamExt;
use localsend::discovery::{DeviceChannel, DiscoveryHandle, StatefulDevice};
use localsend::http::client::ClientError;
use localsend::http::dto_v2::PrepareUploadRequestDtoV2;
use localsend::model::discovery::ProtocolType;
use localsend::model::transfer::{FileContent, FileDto, FileMetadata};
use localsend::reqwest::Body;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use tokio::sync::mpsc::{Receiver, Sender};
use tokio_util::sync::CancellationToken;

/// What happens on the way.
#[derive(Debug)]
pub enum Step {
    /// These files are about to go.
    Offered { title: String, total: u64 },
    /// The other side asks for a PIN. True: the last one was wrong.
    Pin(bool),
    /// The other side said yes, to this many bytes.
    Accepted { session: String, total: u64 },
    /// All files have arrived, or this is why not.
    Ended(Result<(), String>),
}

/// One transfer to another device.
pub struct Job {
    /// The number of this transfer in the window.
    pub id: u64,
    pub me: Me,
    pub to: StatefulDevice,
    pub paths: Vec<PathBuf>,
    /// How many bytes have gone.
    pub done: Arc<AtomicU64>,
    pub cancel: CancellationToken,
    pub discovery: Arc<DiscoveryHandle>,
    pub steps: Sender<(u64, Step)>,
    /// The PINs that the user enters.
    pub pins: Receiver<String>,
}

fn offer(i: &Item) -> FileDto {
    let meta = i.path.metadata().ok();
    FileDto {
        id: uuid::Uuid::new_v4().to_string(),
        file_name: i.name.clone(),
        size: i.size,
        file_type: mime_guess::from_path(&i.path)
            .first_or_octet_stream()
            .to_string(),
        sha256: None,
        preview: None,
        metadata: meta.and_then(|m| FileMetadata::from_fs_metadata(&m)),
    }
}

/// Why the other side did not take the files.
fn refusal(status: u16) -> String {
    match status {
        403 => "Declined".into(),
        409 => "It is busy with another transfer".into(),
        429 => "Blocked after too many wrong PINs".into(),
        n => format!("It answered with error {n}"),
    }
}

fn explain(e: &ClientError) -> String {
    match e {
        ClientError::Cancelled => "Cancelled".into(),
        ClientError::StatusCode(e) => refusal(e.status),
        e if e.is_unreachable() => "The connection was lost".into(),
        e => files::line(&e.to_string()),
    }
}

/// The content of a file, counted on its way out.
fn body(path: PathBuf, before: u64, done: Arc<AtomicU64>) -> Body {
    let mut sent = before;
    let parts = FileContent::Path(path).into_stream().map(move |part| {
        if let Ok(p) = &part {
            sent += p.len() as u64;
            done.store(sent, Relaxed);
        }
        part
    });
    Body::wrap_stream(parts)
}

impl Job {
    pub async fn run(mut self) {
        let end = self.send().await;
        self.tell(Step::Ended(end)).await
    }

    async fn tell(&self, s: Step) {
        let _ = self.steps.send((self.id, s)).await;
    }

    async fn send(&mut self) -> Result<(), String> {
        let paths = self.paths.clone();
        let look = tokio::task::spawn_blocking(move || files::collect(&paths));
        let (items, bad) = look.await.map_err(|e| e.to_string())?;
        if bad > 0 {
            // Half a folder that looks like a whole one would be worse.
            return Err(match bad {
                1 => "One file cannot be read".into(),
                n => format!("{n} files cannot be read"),
            });
        }
        if items.is_empty() {
            return Err("There is no file in it".into());
        }
        let total = items.iter().map(|i| i.size).sum();
        let title = files::title(items.iter().map(|i| i.name.as_str()));
        self.tell(Step::Offered { title, total }).await;

        // Without encryption, a device cannot show its certificate: anybody
        // could say that it is this one, and get the files.
        let encrypted = self.to.get_ranked_channels().into_iter().find(|c| {
            c.http().is_some_and(|h| h.protocol == ProtocolType::Https)
        });
        let channel = encrypted.ok_or(
            "Encryption is off there. Switch it on in LocalSend's settings.",
        )?;
        let DeviceChannel::Http(http) = channel;
        let finger = &self.to.device.fingerprint;
        let only = Some(finger.clone());
        let client = self.me.client(only, None).map_err(|e| e.to_string())?;

        let offers: Vec<(FileDto, Item)> =
            items.into_iter().map(|i| (offer(&i), i)).collect();
        let request = PrepareUploadRequestDtoV2 {
            info: self.me.card(),
            files: offers
                .iter()
                .map(|(o, _)| (o.id.clone(), o.clone()))
                .collect::<HashMap<_, _>>(),
        };
        let mut pin: Option<String> = None;
        let answer = loop {
            let answer = client
                .prepare_upload(
                    http.protocol,
                    &http.host,
                    http.port,
                    None,
                    request.clone(),
                    pin.as_deref(),
                    self.cancel.clone(),
                )
                .await;
            let asks = matches!(
                &answer,
                Err(ClientError::StatusCode(e)) if e.status == 401
            );
            if !asks {
                break answer;
            }
            self.tell(Step::Pin(pin.is_some())).await;
            tokio::select! {
                entered = self.pins.recv() => pin = entered,
                _ = self.cancel.cancelled() => return Err("Cancelled".into()),
            }
            if pin.is_none() {
                return Err("Cancelled".into());
            }
        };
        // Whether this address works, for the list of devices.
        let lost = matches!(&answer, Err(e) if e.is_unreachable());
        if lost {
            self.discovery.report_outbound(
                finger,
                channel.clone(),
                Err("no answer".into()),
            );
            return Err("Not reached. Is LocalSend open there?".into());
        }
        let answer = answer.map_err(|e| explain(&e))?;
        let Some(yes) = answer.response else {
            return Err("It took none of the files".into());
        };
        let mut chosen = vec![];
        for (o, i) in offers {
            if let Some(token) = yes.files.get(&o.id) {
                chosen.push((o.id, token.clone(), i))
            }
        }
        if chosen.is_empty() {
            return Err("It took none of the files".into());
        }
        let session = yes.session_id;
        let total = chosen.iter().map(|(_, _, i)| i.size).sum();
        let s = session.clone();
        self.tell(Step::Accepted { session: s, total }).await;

        let mut before = 0;
        for (id, token, item) in chosen {
            let sent = client
                .upload(
                    http.protocol,
                    &http.host,
                    http.port,
                    None,
                    &session,
                    &id,
                    &token,
                    body(item.path, before, self.done.clone()),
                    self.cancel.clone(),
                )
                .await;
            if let Err(e) = sent {
                // So that the other side does not wait for the rest.
                let gone = client.cancel(
                    http.protocol,
                    &http.host,
                    http.port,
                    &session,
                );
                let limit = std::time::Duration::from_secs(3);
                let _ = tokio::time::timeout(limit, gone).await;
                return Err(explain(&e));
            }
            before += item.size;
            self.done.store(before, Relaxed);
        }
        Ok(())
    }
}
