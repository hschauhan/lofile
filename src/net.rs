// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! LocalSend's server and discovery: started together, stopped together.

use crate::store::Identity;
use anyhow::Result;
use localsend::discovery::{
    self, DeviceIdentity, DiscoveryConfig, DiscoveryEvent, DiscoveryHandle,
    DEFAULT_DISCOVERY_TIMEOUT,
};
use localsend::http::client::v2::LsHttpClientV2;
use localsend::http::dto_v2::RegisterDtoV2;
use localsend::http::server::v2::ServerEventV2;
use localsend::http::server::web::WebConfig;
use localsend::http::server::{
    start_with_port, ServerConfigV2, ServerHandle, TlsConfig,
};
use localsend::http::state::ClientInfo;
use localsend::model::discovery::{
    DeviceType, ProtocolType, PROTOCOL_VERSION_V2,
};
use localsend::multicast::{
    MulticastDevice, DEFAULT_MULTICAST_GROUP, DEFAULT_MULTICAST_GROUP_V6,
};
use localsend::util::interface::InterfaceFilter;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

const MODEL: &str = "FreeBSD";

/// How this computer presents itself.
#[derive(Clone)]
pub struct Me {
    pub name: String,
    pub port: u16,
    pub identity: Identity,
}

impl Me {
    pub fn card(&self) -> RegisterDtoV2 {
        RegisterDtoV2 {
            alias: self.name.clone(),
            version: PROTOCOL_VERSION_V2.into(),
            device_model: Some(MODEL.into()),
            device_type: Some(DeviceType::Desktop),
            fingerprint: self.identity.fingerprint.clone(),
            port: self.port,
            protocol: ProtocolType::Https,
            download: false,
        }
    }

    /// Talks to one device. With its fingerprint, nobody else can answer in
    /// its place.
    pub fn client(
        &self,
        fingerprint: Option<String>,
        limit: Option<Duration>,
    ) -> Result<LsHttpClientV2> {
        let id = &self.identity;
        LsHttpClientV2::try_new(&id.key, &id.cert, fingerprint, limit)
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
}

/// The running network side.
pub struct Net {
    pub server: Arc<ServerHandle>,
    pub discovery: Arc<DiscoveryHandle>,
    stop: [oneshot::Sender<()>; 2],
}

impl Net {
    /// `quiet`: finds nobody by itself, for tests.
    pub async fn start(
        me: &Me,
        pin: Option<String>,
        quiet: bool,
        server_events: mpsc::Sender<ServerEventV2>,
        found: mpsc::Sender<DiscoveryEvent>,
    ) -> Result<Net> {
        let (stop_server, server_stops) = oneshot::channel();
        let server = start_with_port(
            me.port,
            Some(TlsConfig {
                cert: me.identity.cert.clone(),
                private_key: me.identity.key.clone(),
            }),
            ClientInfo {
                alias: me.name.clone(),
                version: PROTOCOL_VERSION_V2.into(),
                device_model: Some(MODEL.into()),
                device_type: Some(DeviceType::Desktop),
                token: me.identity.fingerprint.clone(),
            },
            None,
            Some(ServerConfigV2 {
                pin,
                verify_checksums: true,
                event_tx: server_events,
            }),
            WebConfig::default(),
            server_stops,
        )
        .await?;
        let card = me.card();
        let (stop_search, search_stops) = oneshot::channel();
        let discovery = discovery::start(
            DiscoveryConfig {
                group: DEFAULT_MULTICAST_GROUP,
                group_v6: Some(DEFAULT_MULTICAST_GROUP_V6),
                port: me.port,
                interface_filter: InterfaceFilter {
                    whitelist: quiet.then(Vec::new),
                    blacklist: None,
                },
                device: MulticastDevice {
                    alias: card.alias,
                    version: card.version,
                    device_model: card.device_model,
                    device_type: card.device_type,
                    fingerprint: card.fingerprint,
                    port: card.port,
                    protocol: card.protocol,
                    download: false,
                },
                identity: DeviceIdentity {
                    cert_pem: me.identity.cert.clone(),
                    private_key_pem: me.identity.key.clone(),
                },
                timeout: DEFAULT_DISCOVERY_TIMEOUT,
                event_tx: Some(found),
            },
            search_stops,
        )
        .await;
        Ok(Net {
            server: Arc::new(server),
            discovery: Arc::new(discovery),
            stop: [stop_server, stop_search],
        })
    }

    /// Ends both, so that the port is free again.
    pub async fn stop(self) {
        for s in self.stop {
            let _ = s.send(());
        }
        let limit = Duration::from_secs(1);
        let _ = timeout(limit, self.server.wait_stopped()).await;
        let _ = timeout(limit, self.discovery.wait_stopped()).await;
    }
}
