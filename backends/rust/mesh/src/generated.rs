// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The standard Mesh documents (`sce:std/mesh`), generated.
//!
//! GENERATED -- DO NOT EDIT (backends/rust/mesh/generate.sh).
//! Each module is one document; they name one another as siblings
//! (`super::envelope_id`), which is why they share this parent.

pub mod causal_admission;
pub mod causal_admit;
pub mod causal_cut;
pub mod causal_entry;
pub mod causal_known;
pub mod causal_lacks;
pub mod causal_partner;
pub mod causal_raise;
pub mod dedup_admit;
pub mod dedup_holds;
pub mod envelope;
pub mod envelope_id;
pub mod link_frame;
pub mod link_version;
pub mod ordering_drain;
pub mod ordering_gap_end;
pub mod ordering_hold;
pub mod ordering_prune;
pub mod ordering_slot;
pub mod outbound_overflows;
pub mod outbound_sends_now;
pub mod outbound_stale;
pub mod pattern_kind;
pub mod payload_codec;
pub mod retry_exhausted;
pub mod retry_jittered;
pub mod retry_next_backoff;
pub mod rpc_status;
pub mod value_change;
pub mod value_end;
pub mod value_end_reason;
pub mod value_page;
pub mod value_reset;
pub mod value_subscribe;
