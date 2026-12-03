// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The rule of an instance id (docs/adr/0113, D1) against `tests/mesh/instance_ids.json`, the
//! corpus the C++ rule (`SCE::Mesh::Https::isInstanceId`, tests/mesh/HttpsClientTest.cpp) is read
//! against too (docs/adr/0181, D3), so that neither moves alone.

use std::path::PathBuf;

use sce_rust_mesh::peers::{is_instance_id, MAX_INSTANCE_ID_CHARS};

/// The corpus's cases, each an id and whether it is one.
fn cases() -> Vec<(String, bool)> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/mesh/instance_ids.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let corpus: serde_json::Value = serde_json::from_str(&text).expect("the corpus is JSON");
    corpus["cases"]
        .as_array()
        .expect("the corpus lists its cases")
        .iter()
        .map(|case| {
            let id = case["id"].as_str().expect("an id is text").to_string();
            let valid = case["valid"].as_bool().expect("an answer is true or false");
            (id, valid)
        })
        .collect()
}

/// Every id of the corpus is one exactly when the corpus says it is. Red if the rule's length or
/// its set of characters moves without the corpus.
#[test]
fn every_id_of_the_corpus_is_answered_as_it_says() {
    let cases = cases();
    assert!(!cases.is_empty(), "the corpus holds no case");
    for (id, valid) in &cases {
        assert_eq!(is_instance_id(id), *valid, "{id:?}");
    }
}

/// The corpus holds the edges of the length: the longest id, and one a character longer. Red if
/// the corpus loses either, so that a change of the bound would go unseen.
#[test]
fn the_corpus_holds_both_edges_of_the_length() {
    let cases = cases();
    let longest = "a".repeat(MAX_INSTANCE_ID_CHARS);
    let past = "a".repeat(MAX_INSTANCE_ID_CHARS + 1);
    assert!(cases.contains(&(longest, true)));
    assert!(cases.contains(&(past, false)));
}
