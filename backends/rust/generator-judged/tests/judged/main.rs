// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the Rust runtimes do, judged by what the generator knows, one module a question. They are
//! one program because each program links the generator (Cargo.toml).

/// The emitter by the name of the generator's program, which a helper shared with the
/// generator's own tests (`sce-build/tests/common/message_codec.rs`) says.
extern crate sce_gen_emit as sce_build;

mod a_codec_message_is_the_value_the_reference_decodes;
mod a_largest_value_is_signed_in_the_bytes_the_build_counts;
mod a_printed_value_is_read_back_by_the_lift;
mod a_scenario_hands_a_child_what_a_peer_sent_it;
mod a_scenario_of_the_turnstile_is_its_run;
mod an_inbox_history_of_every_run_is_linearizable_to_its_promise;
mod forge_broadcast_log;
mod forge_queue;
mod forge_view;
mod forge_view_decimals;
mod forge_view_everyone;
mod forge_view_json_object;
mod forge_view_members;
mod forge_view_named_viewer;
mod forge_view_pages;
mod the_trust_layer_signs_what_the_record_list_declares;

/// The views, the records they read and write and the machine that holds one, each a sibling of
/// the ones it is generated with: once for the seven modules that ask for them.
mod view_modules {
    include!(concat!(env!("OUT_DIR"), "/views.rs"));
}
