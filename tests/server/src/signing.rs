// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An instance of an open machine as a scenario plays it to a server whose address is under the
//! `key` authenticator (SCE_MESH.md section 22.9): each exchange signed by the instance's key under
//! the freshness value the server last gave, and what the server sent acknowledged once it was read.

use std::net::SocketAddr;
use std::time::Duration;

use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_mesh::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use sce_rust_mesh::https::freshness::FRESH_HEADER;
use sce_rust_mesh::https::signature::{
    content_digest, normalize_target_uri, RequestSigner, CONTENT_DIGEST_HEADER, NONCE_HEADER,
};
use sce_rust_mesh::https::{
    entity_tag, incarnation_of, split_sequence, HttpsRequest, HttpsResponse, HttpsTransport,
    RequestMethod, ACK_HEADER, CONTENT_TYPE, EPOCH_HEADER, ETAG_HEADER, FIRST_HEADER, HOLD_HEADER,
    IF_MATCH_HEADER, MARK_HEADER,
};

use crate::clock::wall_ms;
use crate::wire::{self, Seen, Speaker};

/// The fields that name the incarnation an exchange is made under and its low-water mark.
pub type Under = [(&'static str, String); 2];

/// The instance: its key, the freshness value it was last given, how many exchanges it made, and
/// what it has read of its mailbox.
pub struct SignedInstance {
    port: HyperTransport,
    signer: RequestSigner,
    url: String,
    fresh: Option<String>,
    exchanges: u64,
    /// The mailbox's incarnation and the highest number read in it.
    read: Option<(String, u64)>,
}

impl SignedInstance {
    /// `speaker`, an instance, at the server `server`, whose key is the one of the seed `key`.
    pub fn new(server: SocketAddr, speaker: Speaker, key: &[u8; 32]) -> SignedInstance {
        let instance = speaker.instance.expect("an instance of an open machine");
        SignedInstance {
            port: HyperTransport::new(
                AdapterSettings {
                    proxy: ProxyPolicy::Direct,
                    ..AdapterSettings::default()
                },
                sce_rust_tls::default_provider(),
            )
            .expect("the reference adapter"),
            signer: RequestSigner::new(KeyPair::from_seed(key)),
            url: format!("http://{server}/sce-mesh/1/{}/{instance}", speaker.machine),
            fresh: None,
            exchanges: 0,
            read: None,
        }
    }

    /// The thumbprint its key is known by.
    pub fn key_id(&self) -> &str {
        self.signer.key_id()
    }

    /// One exchange, under the freshness value the server gives.
    pub fn send(&mut self, body: &[u8], extra: &[(&str, String)]) -> HttpsResponse {
        self.ask(RequestMethod::Post, body, extra)
    }

    /// [`Self::send`], a request of `method`.
    pub fn ask(
        &mut self,
        method: RequestMethod,
        body: &[u8],
        extra: &[(&str, String)],
    ) -> HttpsResponse {
        self.altered(method, body, body, extra)
    }

    /// [`Self::ask`], signed for `body` and carrying `carried` in its place: another than `body`
    /// is what someone between the instance and the server may write.
    pub fn altered(
        &mut self,
        method: RequestMethod,
        body: &[u8],
        carried: &[u8],
        extra: &[(&str, String)],
    ) -> HttpsResponse {
        let before = self.fresh.clone();
        let response = self.exchange(method, body, carried, extra);
        self.fresh = response
            .header(FRESH_HEADER)
            .map(str::to_string)
            .or(self.fresh.take());
        // A server that was not told its value answers with it, and has judged nothing else.
        if response.status == 401 && before.is_none() && self.fresh.is_some() {
            return self.exchange(method, body, carried, extra);
        }
        response
    }

    fn exchange(
        &mut self,
        method: RequestMethod,
        body: &[u8],
        carried: &[u8],
        extra: &[(&str, String)],
    ) -> HttpsResponse {
        self.exchanges += 1;
        let acknowledged = self.read.as_ref().map_or(0, |(_, number)| *number);
        let mut headers = vec![
            ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
            (ACK_HEADER.to_string(), acknowledged.to_string()),
            (HOLD_HEADER.to_string(), "200".to_string()),
            (NONCE_HEADER.to_string(), format!("n{}", self.exchanges)),
            (CONTENT_DIGEST_HEADER.to_string(), content_digest(body)),
        ];
        headers.extend(
            self.read
                .iter()
                .map(|(epoch, _)| (EPOCH_HEADER.to_string(), epoch.clone())),
        );
        headers.extend(
            self.fresh
                .iter()
                .map(|value| (FRESH_HEADER.to_string(), value.clone())),
        );
        headers.extend(
            extra
                .iter()
                .map(|(name, value)| ((*name).to_string(), value.clone())),
        );
        let target = normalize_target_uri(&self.url).expect("a URL");
        let seconds = i64::try_from(wall_ms() / 1_000).unwrap_or(i64::MAX);
        let signed = self
            .signer
            .sign(method, &target, &headers, seconds)
            .expect("every covered field");
        headers.extend(signed);
        self.port
            .exchange(HttpsRequest {
                method,
                url: self.url.clone(),
                headers,
                body: carried.to_vec(),
                timeout: Duration::from_secs(30),
            })
            .expect("a response")
    }

    /// The incarnation `offered`, the answer to a join, offers, as an exchange made under it names
    /// it. An instance that joins again reads a mailbox of its own from the start.
    pub fn offered(&mut self, offered: &HttpsResponse) -> (u64, Under) {
        assert_eq!(offered.status, 200, "a join is answered with an offer");
        self.read = None;
        let offer = offered
            .header(ETAG_HEADER)
            .and_then(incarnation_of)
            .expect("an offer");
        let under = [
            (IF_MATCH_HEADER, entity_tag(offer)),
            (MARK_HEADER, "1".to_string()),
        ];
        (offer, under)
    }

    /// The envelopes `response` carries, which the next exchange acknowledges.
    pub fn read(&mut self, response: &HttpsResponse) -> Vec<Seen> {
        let envelopes: Vec<Seen> = split_sequence(&response.body)
            .into_iter()
            .filter_map(wire::read)
            .collect();
        let first = response.header(FIRST_HEADER).map(str::parse::<u64>);
        if let (Some(Ok(first)), Some(epoch)) = (first, response.header(EPOCH_HEADER)) {
            let count = u64::try_from(envelopes.len()).unwrap_or(u64::MAX);
            self.read = Some((epoch.to_string(), (first + count).saturating_sub(1)));
        }
        envelopes
    }
}
