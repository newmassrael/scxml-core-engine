// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The seams `documents/stock.scxml`, `documents/label.scxml`,
//! `documents/meter.scxml`, `documents/sender.scxml`,
//! `documents/measure.scxml`, `documents/badge.scxml` and
//! `documents/tx_slot.scxml`, and the seam
//! `sce:std/link/link_tx` below `documents/sender.scxml` with the
//! enumerations they import, generated.
//!
//! GENERATED -- DO NOT EDIT (tools/codegen/trees/seam-conformance.toml).
//! Each module is one document; they name one another as siblings
//! (`super::link_tx`), which is why they share this parent.

pub mod backpressure;
pub mod badge;
pub mod close_cause;
pub mod close_reason;
pub mod closed;
pub mod dial_cause;
pub mod dial_failed;
pub mod init_outcome;
pub mod label;
pub mod lend_completion;
pub mod lend_outcome;
pub mod link_lend;
pub mod link_refusal;
pub mod link_tx;
pub mod measure;
pub mod meter;
pub mod opened;
pub mod refusal_reason;
pub mod sender;
pub mod slot_index;
pub mod slot_outcome;
pub mod stock;
pub mod tx_outcome;
pub mod tx_result;
pub mod tx_slot;
