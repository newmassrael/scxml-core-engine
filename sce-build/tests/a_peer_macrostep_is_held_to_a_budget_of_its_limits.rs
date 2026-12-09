// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A macrostep of a peer of a shared document has a length, and so a cost the
//! build judges (docs/adr/0169, D2 item 5): the handler of `error.execution`
//! counts a refusal by a sum that cannot fail, so the event it takes never
//! raises itself again, and the bound of the internal queue bounds the
//! macrostep.

use std::path::{Path, PathBuf};

use sce_build::macrostep_cost::MacrostepCost;

/// The peers whose macrostep is judged.
const PEERS: &[&str] = &["todo_peer", "sheet_peer"];

/// The document `name`, under `sce-build/tests/fixtures/static_datamodel`.
fn document(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/static_datamodel")
        .join(format!("{name}.scxml"))
}

/// What a macrostep of the document `name` costs.
fn cost_of(name: &str) -> MacrostepCost {
    let path = document(name);
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|e| panic!("{name} is read: {e:?}"));
    MacrostepCost::of(&model, path.parent().expect("the fixtures' directory"))
}

/// Each peer's macrostep has a length: no internal event it takes leads back
/// to itself.
#[test]
fn a_peer_that_counts_its_refusals_without_failing_has_a_macrostep_of_a_length() {
    for name in PEERS {
        let cost = cost_of(name);
        let length = cost
            .length
            .unwrap_or_else(|why| panic!("{name}: a macrostep has a length: {why}"));
        assert!(
            length.microsteps() > 1,
            "{name}: a change queues its operations, so a macrostep takes more than one \
             microstep: {length:?}"
        );
    }
}
