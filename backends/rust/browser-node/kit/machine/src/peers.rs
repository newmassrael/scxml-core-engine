// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The peer tables of the kit's deployment, one for each side, written as the build writes one
//! from a deploy.yaml: [`VIEWER`], the open machine whose instance a page's node hosts, which
//! dials [`KIT`] over `https` and subscribes to its value `board`; and [`KIT`], a keyed pool of
//! one session bound to the instances of [`VIEWER`], which answers each request of one at its
//! origin and publishes `board` to them all (docs/adr/0113, docs/adr/0152).

use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{
    EdgeRates, Follows, HttpsAuthenticator, Instances, KeyFrom, Machine, Members, OpenPeer, Peer,
    PeerLink, PersonProof, Receipt, Sessions, Subscribable, Subscribed,
};
use sce_rust_mesh::router::{PeerConfig, Responders};

/// The server's machine, as the instances name it: `#kit`.
pub const SERVER: &str = "kit";

/// The open machine whose instances the pages' nodes are.
pub const OPEN: &str = "viewer";

/// The value the server's sessions publish, and the variable of `kit_server.scxml` it is.
pub const BOARD: &str = "board";

/// The record of `board` (`kit_board.scxml`), as `sce_build::forge::payload_record::describe`
/// writes it: one unsigned field `looked`. The node presents the value by it and the machine reads
/// it by it, so a node's settings list it as the binding does (`sce_rust_mesh::page`).
pub const BOARD_RECORD: &str = r#"{"record":[["looked",false,{"uint":32},null]]}"#;

/// The requests a page's machine asks the server, and the answer each is.
const REPLIES: &[&str] = &["service.response.look"];

/// How each side treats the envelopes of the other: deduplicated, not ordered, over `https`.
const CONFIG: PeerConfig = PeerConfig {
    transport: "https",
    buffer: None,
    retry: None,
    stamp_sequence: false,
    delivery: Delivery {
        dedup: true,
        ordered: false,
    },
    responders: Responders::Named(&[SERVER]),
    deadline_ms: None,
    reply_events: &[],
    causal: None,
};

/// `viewer`: each instance dials `kit` under `receipt: transport`, since a page's node keeps no
/// checkpoint of its machine (`sce_rust_mesh::page`), and may subscribe to `board`, of the
/// pool's one session.
pub static VIEWER: Machine = Machine {
    name: OPEN,
    dedup_window: 64,
    gap_timeout_ms: 50,
    peers: &[Peer {
        name: SERVER,
        config: CONFIG,
        link: PeerLink::HttpsDial {
            // The node dials the origin that served its page (docs/adr/0117, D9), which its
            // settings name; the table's URL is not read by a page.
            url: "https://127.0.0.1/",
            authenticator: HttpsAuthenticator::Key,
            hold_ms: 1_000,
            verify: None,
            receipt: Receipt::Transport,
            // A page's settings may ask for a person all the same, or for none
            // (`sce_rust_mesh::page`), which is how the kit has pages of each kind.
            person: Some(PersonProof::Accepted),
            subscribed: &[Subscribed {
                value: BOARD,
                key_from: KeyFrom::One,
                record: BOARD_RECORD,
            }],
        },
    }],
    open_peers: &[],
    instances: Instances::Open,
    sessions: None,
};

/// `kit`: a keyed pool of one session (`key_from: one`), bound to the instances of [`VIEWER`]
/// proving their names under the `key` authenticator, each answered at its own origin
/// (`responders: instance`), and publishing `board` to every one of them.
pub static KIT: Machine = Machine {
    name: SERVER,
    dedup_window: 64,
    gap_timeout_ms: 50,
    peers: &[],
    open_peers: &[OpenPeer {
        peer: Peer {
            name: OPEN,
            config: PeerConfig {
                responders: Responders::Instance,
                reply_events: REPLIES,
                ..CONFIG
            },
            link: PeerLink::HttpsAccept {
                listen: "127.0.0.1:0",
                authenticator: HttpsAuthenticator::Key,
                max_hold_ms: 2_000,
                max_body_bytes: 1_048_576,
                absence_ms: 120_000,
                mailbox: 64,
                max_clients: 64,
                max_response_bytes: 1_048_576,
                rate: EdgeRates::NONE,
                trusted_proxies: &[],
                sign: None,
                max_skew_ms: 300_000,
                fresh_ms: None,
                receipt: Receipt::Transport,
                retain_ms: 60_000,
                blobs: None,
            },
        },
        members: Members {
            lease_ms: 600_000,
            provisional_ms: 600_000,
            max_instances: 64,
            max_subscriptions: 4,
            person: Some(PersonProof::Accepted),
        },
    }],
    instances: Instances::One,
    sessions: Some(Sessions {
        key_from: KeyFrom::One,
        max_key_bytes: 0,
        idle_ms: 600_000,
        max_live: 8,
        max_inbox: 64,
        commit_delay_us: 0,
        follows: Follows::NONE,
        position_from: None,
        observes: None,
        subscribable: &[Subscribable {
            value: BOARD,
            audience: &[OPEN],
            tombstones: 8,
            tombstone_retention_ms: 60_000,
            record: BOARD_RECORD,
        }],
        readable: &[],
    }),
};
