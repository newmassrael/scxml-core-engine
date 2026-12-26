// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An obligation manifest read back (docs/adr/0169, D5 and D7): what a
//! judge needs of the manifest another generator wrote, the base's, to hold
//! the candidate's derivation to it. The obligations by their names, their
//! kinds and their keys; the rest of the manifest is the generator's to
//! read.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::obligations::{MANIFEST, VERSION};
use super::FormalError;

/// One obligation of a manifest read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub name: String,
    pub kind: String,
    /// The digest of everything its discharge is a function of.
    pub key: String,
}

/// An obligation manifest read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// The digest of the sources of the generator that wrote it.
    pub generator: String,
    pub obligations: Vec<Written>,
}

impl Read {
    /// The kinds of its obligations.
    pub fn kinds(&self) -> BTreeSet<&str> {
        self.obligations
            .iter()
            .map(|obligation| obligation.kind.as_str())
            .collect()
    }
}

/// The manifest `text` holds, or every problem with it: no JSON, no
/// obligation manifest of this version, an obligation without a name, a kind
/// or a key, or a name twice.
pub fn parse(text: &str) -> Result<Read, Vec<String>> {
    let manifest: Value =
        serde_json::from_str(text).map_err(|e| vec![format!("is no JSON: {e}")])?;
    let mut problems = Vec::new();
    if manifest.get("manifest").and_then(Value::as_str) != Some(MANIFEST) {
        problems.push(format!(
            "is no obligation manifest (\"manifest\": \"{MANIFEST}\")"
        ));
    }
    if manifest.get("v").and_then(Value::as_u64) != Some(u64::from(VERSION)) {
        problems.push(format!(
            "is no obligation manifest of version {VERSION}, which this judge reads"
        ));
    }
    let generator = manifest
        .get("generator")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if generator.is_empty() {
        problems.push("names no generator that wrote it".to_string());
    }
    let mut obligations = Vec::new();
    let mut seen = BTreeSet::new();
    match manifest.get("obligations").and_then(Value::as_array) {
        None => problems.push("has no list of obligations".to_string()),
        Some(listed) => {
            for (at, obligation) in listed.iter().enumerate() {
                let part = |key: &str| {
                    obligation
                        .get(key)
                        .and_then(Value::as_str)
                        .filter(|value| !value.is_empty())
                        .map(str::to_string)
                };
                match (part("name"), part("kind"), part("key")) {
                    (Some(name), Some(kind), Some(key)) => {
                        if !seen.insert(name.clone()) {
                            problems.push(format!("{name}: named twice"));
                        }
                        obligations.push(Written { name, kind, key });
                    }
                    _ => problems.push(format!(
                        "obligation {at}: an obligation has a name, a kind and a key"
                    )),
                }
            }
        }
    }
    if problems.is_empty() {
        Ok(Read {
            generator,
            obligations,
        })
    } else {
        Err(problems)
    }
}

/// The manifest at `path`, or why it is none (`formal/declaration`).
pub fn read(path: &Path) -> Result<Read, FormalError> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    parse(&text).map_err(|problems| FormalError::Declaration {
        manifest: shown,
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f";

    /// Turns red if a manifest the generator writes is not read back for its
    /// obligations' names, kinds and keys, or one that is no manifest is.
    #[test]
    fn a_manifest_is_read_back_for_its_names_kinds_and_keys() {
        let written = serde_json::json!({
            "manifest": MANIFEST, "v": VERSION, "generator": "unavailable",
            "limits": {}, "documents": [], "underived": [], "exemptions": [],
            "obligations": [
                {"name": "inductive:a.scxml:/scxml:Safe:On", "kind": "inductive", "key": KEY},
                {"name": "inductive:a.scxml:/scxml:Safe:Off", "kind": "inductive", "key": KEY}
            ]
        });
        let read = parse(&written.to_string()).expect("read");
        assert_eq!(read.generator, "unavailable");
        assert_eq!(read.obligations.len(), 2);
        assert_eq!(
            read.obligations[1].name,
            "inductive:a.scxml:/scxml:Safe:Off"
        );
        assert_eq!(
            read.kinds().into_iter().collect::<Vec<_>>(),
            vec!["inductive"]
        );

        let mut twice = written.clone();
        twice["obligations"][1]["name"] = serde_json::json!("inductive:a.scxml:/scxml:Safe:On");
        let mut keyless = written.clone();
        keyless["obligations"][0]
            .as_object_mut()
            .expect("an obligation is an object")
            .remove("key");
        let mut other = written.clone();
        other["v"] = serde_json::json!(2);
        for (case, text, why) in [
            ("a name twice", twice.to_string(), "named twice"),
            ("no key", keyless.to_string(), "a name, a kind and a key"),
            ("another version", other.to_string(), "of version 1"),
            ("no manifest", "{}".to_string(), "is no obligation manifest"),
        ] {
            match parse(&text) {
                Err(problems) => assert!(
                    problems.iter().any(|problem| problem.contains(why)),
                    "{case}: {problems:?}"
                ),
                Ok(read) => panic!("{case} is read: {read:?}"),
            }
        }
    }
}
