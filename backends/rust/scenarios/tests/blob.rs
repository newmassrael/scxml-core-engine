// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0153: machines that hold references to
// blobs, those of `sce-build/tests/fixtures/blob_machine/`. The checks are the library's (`sce_rust_scenarios::blob`, which says what each
// holds), so that the wasm32 module runs the same ones under Node and in Chrome
// (`wasm/run.mjs`, `wasm/page.html`); here each is a test of its name.

#[macro_use]
mod checks;

use sce_rust_scenarios::blob;

checks! {
    blob::CHECKS;
    a_reference_past_the_bound_of_its_place_is_not_taken,
    an_absent_reference_is_taken,
    a_delivery_that_names_a_blob_past_its_field_is_refused_whole,
    a_state_lists_every_blob_its_variables_reach,
    a_waiting_send_lists_the_blob_it_carries,
    a_child_lists_the_blob_it_holds_under_its_own_session,
    the_data_of_an_event_lists_the_blobs_it_names,
    a_reference_crosses_to_a_child_under_the_childs_own_handle,
    a_waiting_send_names_the_blob_and_no_handle,
    a_reference_of_no_grant_is_not_sent,
    a_delivery_names_no_blob_its_session_was_not_given,
    a_host_is_asked_with_a_blob_in_transit_and_answers_with_one,
    a_host_is_not_asked_with_a_blob_the_session_does_not_hold,
    a_form_names_its_blobs_in_transit,
    a_form_is_not_sent_with_a_blob_the_session_does_not_hold,
}
