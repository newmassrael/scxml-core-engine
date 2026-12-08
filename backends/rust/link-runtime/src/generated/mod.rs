// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The seams `sce:std/link/link_tx` and `link_lend` and what they import, generated.
//!
//! GENERATED -- DO NOT EDIT (tools/codegen/trees/link-runtime.toml).
//! Each module is one document; they name one another as siblings
//! (`super::tx_result`), which is why they share this parent.

pub mod backpressure;
pub mod close_cause;
pub mod close_reason;
pub mod closed;
pub mod dial_cause;
pub mod dial_failed;
pub mod init_outcome;
pub mod lend_completion;
pub mod lend_outcome;
pub mod link_lend;
pub mod link_refusal;
pub mod link_tx;
pub mod opened;
pub mod refusal_reason;
pub mod slot_index;
pub mod tx_outcome;
pub mod tx_result;
