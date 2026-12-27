// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a run leaves behind and how it is judged: the histories of the queue, the broadcast log and
//! the inbox, the scheduler, what is retained.

#[path = "../common/mod.rs"]
mod common;

#[path = "../broadcast_history_differential.rs"]
mod broadcast_history_differential;
#[path = "../broadcast_history_format.rs"]
mod broadcast_history_format;
#[path = "../c11_session_identity.rs"]
mod c11_session_identity;
#[path = "../cli_manifest_event_scheduler.rs"]
mod cli_manifest_event_scheduler;
#[path = "../history_overlaps_differential.rs"]
mod history_overlaps_differential;
#[path = "../inbox_history_format.rs"]
mod inbox_history_format;
#[path = "../native_action_backend_parity.rs"]
mod native_action_backend_parity;
#[path = "../queue_history_format.rs"]
mod queue_history_format;
#[path = "../retained_state.rs"]
mod retained_state;
#[path = "../scheduler_session_runtime.rs"]
mod scheduler_session_runtime;
#[path = "../w3c_name_system_variable.rs"]
mod w3c_name_system_variable;
