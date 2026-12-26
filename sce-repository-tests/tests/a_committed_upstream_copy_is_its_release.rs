// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A committed upstream copy is its release (docs/adr/0176, D6).
//!
//! `third_party/lua` is committed because a Swift package builds its C sources
//! from the tree and runs no fetch. Its entry in `third_party/dependencies.json`
//! names the release archive and its hash as a fetched entry does, and the
//! module's script mode (`cmake -DSCE_THIRD_PARTY_VERIFY=<name> -P
//! cmake/SCEThirdParty.cmake`) holds every committed file, less those the
//! entry's `sce_files` names as SCE's own, equal to the file at the same place
//! in the release. A copy edited in place, or a release moved in the record
//! without the copy, fails here naming each file.

use sce_repository_tests as common;

use serde_json::Value;

#[test]
fn every_committed_copy_is_the_release_its_entry_names() {
    let text = std::fs::read_to_string(common::third_party::record())
        .unwrap_or_else(|e| panic!("read third_party/dependencies.json: {e}"));
    let record: Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("third_party/dependencies.json is not JSON: {e}"));
    let committed: Vec<&str> = record["dependencies"]
        .as_array()
        .expect("third_party/dependencies.json holds a list of dependencies")
        .iter()
        .filter(|entry| entry["form"] == "committed")
        .filter_map(|entry| entry["name"].as_str())
        .collect();
    assert!(
        !committed.is_empty(),
        "third_party/dependencies.json names no committed copy, so this test holds nothing; \
         remove it with the last committed copy"
    );
    for name in committed {
        let out = common::third_party::run_module(&format!("SCE_THIRD_PARTY_VERIFY={name}"));
        assert!(
            out.status.success(),
            "the committed copy of {name} is not the release its entry names (exit {:?}):\n{}{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
