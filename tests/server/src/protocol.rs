// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a scenario is told of a server it runs, as one sequence of [`Report`]s: the lines the
//! watched program writes of its work ([`sce_rust_server::failpoints`]), and what the binding
//! handed the server's client ([`crate::client`]).
//!
//! The points a server stops at ([`Halt`], [`Stage`]) are the server library's own; which of them a
//! campaign draws its halts from is said here, by what the server's client is owed.

use std::net::SocketAddr;

use sce_rust_server::failpoints;
pub use sce_rust_server::failpoints::{Halt, Refused, Stage};

/// Every stage of a session's work on a binding whose receipt is the transport's, in its order.
pub const TRANSPORT: [Stage; 5] = [
    Stage::Load,
    Stage::CheckpointBefore,
    Stage::CheckpointAfter,
    Stage::SendBefore,
    Stage::SendAfter,
];

/// Every stage of a server whose client's binding is durable (docs/adr/0109, D10): the load, the
/// commit that appends to the outbox with the checkpoint, the acknowledgement that deletes from
/// it, and the expiry.
pub const DURABLE: [Stage; 7] = [
    Stage::Load,
    Stage::CheckpointBefore,
    Stage::CheckpointAfter,
    Stage::AckBefore,
    Stage::AckAfter,
    Stage::ExpireBefore,
    Stage::ExpireAfter,
];

/// The stages of a durable binding a session's work reaches: [`DURABLE`] without the expiry, which
/// the clock alone reaches, and which has nothing to expire in a scenario that asks nothing of it.
pub const DURABLE_WORK: [Stage; 5] = [
    Stage::Load,
    Stage::CheckpointBefore,
    Stage::CheckpointAfter,
    Stage::AckBefore,
    Stage::AckAfter,
];

/// Every stage of the work of a server whose machines are bound to each other over its store
/// (docs/adr/0182) and whose client's binding is durable: the load, the commit that appends to a
/// queue and to the client's outbox with the checkpoint, the client's acknowledgement, and the
/// reader's mark.
pub const QUEUED: [Stage; 7] = [
    Stage::Load,
    Stage::CheckpointBefore,
    Stage::CheckpointAfter,
    Stage::AckBefore,
    Stage::AckAfter,
    Stage::MarkBefore,
    Stage::MarkAfter,
];

/// One thing a scenario is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// The server serves: each address it took, by the `listen` its bindings declare.
    Ready { taken: Vec<(String, SocketAddr)> },
    /// The binding handed the client this envelope of the server's.
    Sent(Vec<u8>),
    /// An exchange that carried this envelope of the client's failed, so the client does not know
    /// whether the server took it in.
    Unsent(Vec<u8>),
    /// The store took a checkpoint of `key` under the lease of fence `fence`, at `version`.
    Wrote {
        key: String,
        version: u64,
        fence: u64,
    },
    /// The store refused a checkpoint of `key` made under the fence `fence`.
    Refused {
        key: String,
        fence: u64,
        refusal: Refused,
    },
    /// A write of the session `key` waits for the stall of its server to end.
    Waiting { key: String },
    /// The server reached its halt and waits to be killed.
    Halted(Halt),
    /// Something a pool told its host, or something the harness was told that no server says.
    Error(String),
    /// The server stopped in order (docs/adr/0109, D10): how many sessions it saved as clean
    /// checkpoints, and how many it could not.
    Stopped { saved: u64, not_saved: u64 },
}

impl From<failpoints::Report> for Report {
    fn from(line: failpoints::Report) -> Self {
        match line {
            failpoints::Report::Ready { taken } => Report::Ready { taken },
            failpoints::Report::Wrote {
                key,
                version,
                fence,
            } => Report::Wrote {
                key,
                version,
                fence,
            },
            failpoints::Report::Refused {
                key,
                fence,
                refusal,
            } => Report::Refused {
                key,
                fence,
                refusal,
            },
            failpoints::Report::Waiting { key } => Report::Waiting { key },
            failpoints::Report::Halted(halt) => Report::Halted(halt),
            failpoints::Report::Error(text) => Report::Error(text),
            failpoints::Report::Stopped { saved, not_saved } => {
                Report::Stopped { saved, not_saved }
            }
        }
    }
}

impl Report {
    /// What a line of a watched server's standard output says; a line that is no report is told as
    /// an [`Report::Error`] and not dropped.
    pub fn of_line(line: &str) -> Report {
        failpoints::Report::parse(line).map_or_else(
            || Report::Error(format!("a line that is no report: {line}")),
            Report::from,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each report the library writes reaches a scenario as the report of that name, whole.
    #[test]
    fn a_line_of_a_server_is_read_as_the_report_it_writes() {
        let taken = vec![(
            "127.0.0.1:9441".to_string(),
            "127.0.0.1:40123".parse().expect("an address"),
        )];
        for (line, report) in [
            (
                "ready 127.0.0.1:9441=127.0.0.1:40123",
                Report::Ready { taken },
            ),
            (
                "wrote s12 40 7",
                Report::Wrote {
                    key: "s12".to_string(),
                    version: 40,
                    fence: 7,
                },
            ),
            (
                "refused v0 3 fence",
                Report::Refused {
                    key: "v0".to_string(),
                    fence: 3,
                    refusal: Refused::Fence,
                },
            ),
            (
                "waiting v0",
                Report::Waiting {
                    key: "v0".to_string(),
                },
            ),
            (
                "halt mark-before:4",
                Report::Halted(Halt {
                    stage: Stage::MarkBefore,
                    at: 4,
                }),
            ),
            (
                "error LeaseHeld { key: \"k\" }",
                Report::Error("LeaseHeld { key: \"k\" }".to_string()),
            ),
            (
                "stopped 12 0",
                Report::Stopped {
                    saved: 12,
                    not_saved: 0,
                },
            ),
        ] {
            assert_eq!(Report::of_line(line), report, "{line}");
        }
        assert_eq!(
            Report::of_line("send 00"),
            Report::Error("a line that is no report: send 00".to_string())
        );
    }
}
