// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0178, D6: a seam's simulated world, generated from the seam's
// contracts (sce_build::seam_sim_world_file, written by build.rs beside the
// seam's own unit), answers each world call within its postcondition from the
// world state the calls before it left.
//
// The standard library's link_tx counts the frames its world has sent
// (`frames`, a history variable): each `transmit` the world answers `sent`
// moves the count one up. Its world must try the count one above the last,
// which the contract module's integers no longer hold after the first call, so
// a world that tried only those and the count before the call would have no
// answer `sent` to offer from the second call on.

include!(concat!(env!("OUT_DIR"), "/machines.rs"));

use link_tx::{LinkTxBytesFrameMax, LinkTxWorld};
use link_tx_sim_world::LinkTxSimWorld;
use tx_result::TxResult;

/// The answer `sent` among `answers`, which the simulated world of
/// link_tx offers at every `transmit`.
fn sent_where_offered(module: &'static str, action: &'static str, answers: &[String]) -> usize {
    assert_eq!((module, action), ("LinkTx", "transmit"));
    answers
        .iter()
        .position(|answer| answer.starts_with("{\"result\": \"sent\""))
        .unwrap_or_else(|| panic!("no answer `sent` among {answers:?}"))
}

/// Red if a world call's simulated world is not tried at the terms its
/// postcondition equates a chosen field to (`frames === old(frames) + 1`):
/// the second transmit would have no answer `sent` to offer.
#[test]
fn a_world_that_counts_answers_its_success_call_after_call() {
    let mut world = LinkTxSimWorld::new(sent_where_offered);
    let frame = LinkTxBytesFrameMax::from_slice(&[1, 0]).expect("a frame within the bound");
    for call in 1..=3u64 {
        assert_eq!(world.transmit(&frame), TxResult::Sent, "transmit {call}");
        assert_eq!(
            world.state.frames, call,
            "the frames sent after transmit {call}"
        );
        assert_eq!(world.state.sent, frame, "the bytes sent by transmit {call}");
    }
}
