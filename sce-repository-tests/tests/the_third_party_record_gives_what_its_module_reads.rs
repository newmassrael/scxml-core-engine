// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The record of upstream sources gives what its module reads (docs/adr/0176,
//! D2 and D3).
//!
//! `cmake/SCEThirdParty.cmake` reads each entry of
//! `third_party/dependencies.json` with `string(JSON)`: a key it reads as text
//! that an entry lacks stops every configure that names the entry, and a key
//! the record misspells is read by nothing. This holds every entry to the keys
//! the module reads, as the module spells them, and to what each form means: a
//! fetched entry lives in the store and names no directory of the tree, a
//! committed one names the directory that holds its copy.

use sce_repository_tests as common;

use std::collections::BTreeSet;
use std::path::Path;

use regex::Regex;
use serde_json::Value;

/// The keys `_sce_tp_entry` reads of an entry: those it reads as text, which
/// every entry gives, and those it reads as lists, which an entry may leave out.
struct ModuleKeys {
    text: Vec<String>,
    lists: Vec<String>,
}

fn module_keys() -> ModuleKeys {
    let module = std::fs::read_to_string(common::third_party::module())
        .unwrap_or_else(|e| panic!("read cmake/SCEThirdParty.cmake: {e}"));
    let start = module
        .find("function(_sce_tp_entry")
        .expect("cmake/SCEThirdParty.cmake defines _sce_tp_entry, the one reader of an entry");
    let body = &module[start..];
    let body = &body[..body
        .find("endfunction()")
        .expect("_sce_tp_entry ends with endfunction()")];
    let foreach = Regex::new(r"foreach\(key ([a-z0-9_ ]+)\)").expect("the pattern compiles");
    let mut read: Vec<Vec<String>> = foreach
        .captures_iter(body)
        .map(|c| c[1].split_whitespace().map(str::to_string).collect())
        .collect();
    assert_eq!(
        read.len(),
        2,
        "_sce_tp_entry no longer reads an entry as one loop of text keys and one of list keys, \
         which is what this test reads it as: {read:?}"
    );
    assert!(
        body.contains(r#"GET "${entry}" path"#),
        "_sce_tp_entry no longer reads `path`, which a committed entry gives"
    );
    let lists = read.pop().expect("two loops");
    let text = read.pop().expect("two loops");
    ModuleKeys { text, lists }
}

/// Every entry of the record, as the module reads it: schema 1.
fn entries() -> Vec<Value> {
    let text = std::fs::read_to_string(common::third_party::record())
        .unwrap_or_else(|e| panic!("read third_party/dependencies.json: {e}"));
    let record: Value = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("third_party/dependencies.json is not JSON: {e}"));
    assert_eq!(
        record["schema"], 1,
        "third_party/dependencies.json is not schema 1, the one cmake/SCEThirdParty.cmake reads"
    );
    let entries = record["dependencies"]
        .as_array()
        .expect("third_party/dependencies.json holds a list of dependencies")
        .clone();
    assert!(
        !entries.is_empty(),
        "third_party/dependencies.json names no dependency"
    );
    entries
}

fn name_of(entry: &Value) -> &str {
    entry["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| panic!("an entry of third_party/dependencies.json has no name: {entry}"))
}

/// The strings of a list an entry may leave out.
fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

#[test]
fn every_entry_gives_each_key_the_module_reads() {
    let keys = module_keys();
    let mut names = BTreeSet::new();
    for entry in entries() {
        let name = name_of(&entry);
        assert!(
            names.insert(name.to_string()),
            "two entries of third_party/dependencies.json are named {name}"
        );
        for key in &keys.text {
            assert!(
                entry[key.as_str()].as_str().is_some_and(|v| !v.is_empty()),
                "{name}: cmake/SCEThirdParty.cmake reads `{key}` as text, and the entry gives {}",
                entry[key.as_str()]
            );
        }
        for key in &keys.lists {
            if let Some(list) = entry.get(key.as_str()) {
                let items = list.as_array().unwrap_or_else(|| {
                    panic!("{name}: cmake/SCEThirdParty.cmake reads `{key}` as a list, and the entry gives {list}")
                });
                assert!(
                    items
                        .iter()
                        .all(|i| i.as_str().is_some_and(|s| !s.is_empty())),
                    "{name}: `{key}` holds an item that is not a name: {list}"
                );
            }
        }
        let urls = strings(&entry["urls"]);
        assert!(
            !urls.is_empty(),
            "{name}: the entry names no URL of its archive"
        );
        for url in urls {
            assert!(
                url.starts_with("https://"),
                "{name}: {url} is not fetched over TLS, which the module verifies"
            );
        }
    }
}

#[test]
fn every_archive_is_named_by_its_sha256() {
    for entry in entries() {
        let name = name_of(&entry);
        let sha256 = entry["sha256"].as_str().unwrap_or_default();
        // Lower case: the module compares the record's hash with what
        // file(SHA256) answers, as text.
        assert!(
            sha256.len() == 64
                && sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "{name}: sha256 {sha256:?} is not 64 lower-case hex digits"
        );
    }
}

#[test]
fn a_fetched_entry_names_no_directory_and_a_committed_one_names_its_copy() {
    let root = common::repository::root();
    for entry in entries() {
        let name = name_of(&entry);
        match entry["form"].as_str() {
            Some("fetched") => {
                for key in ["path", "sce_files"] {
                    assert!(
                        entry.get(key).is_none(),
                        "{name} is fetched into the store, and names `{key}` of the tree"
                    );
                }
            }
            Some("committed") => {
                let path = entry["path"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{name} is committed and names no `path`"));
                assert!(
                    Path::new(path).is_relative(),
                    "{name}: path {path} is not under the repository's root"
                );
                let copy = root.join(path);
                assert!(
                    copy.is_dir(),
                    "{name}: the committed copy {path} is not a directory"
                );
                for file in strings(&entry["sce_files"])
                    .into_iter()
                    .chain(strings(&entry["licenses"]))
                {
                    assert!(
                        copy.join(file).is_file(),
                        "{name}: the entry names {file}, which {path} does not hold"
                    );
                }
            }
            other => panic!(
                "{name}: form {other:?}; a form is \"fetched\" or \"committed\" \
                 (cmake/SCEThirdParty.cmake)"
            ),
        }
    }
}
