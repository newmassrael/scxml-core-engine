// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Takes the digest of the runtime's sources (`src/lib.rs` says what it is of)
//! and hands it to the crate as `SCE_RUST_RUNTIME_SOURCE_DIGEST`.
//!
//! It reads the files of the crates beside this one and nothing else: no commit,
//! no clock, no name of a machine and no variable of the environment. Two builds of
//! the same sources thus state the same digest, wherever their checkouts stand.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The manifest and the sources of the runtime, of each crate of this repository it
/// links and of this one, from this package. A directory is every file under it.
///
/// `tests/the_digest_is_of_every_crate_the_runtime_links.rs` holds the list to the
/// path dependencies the manifests name. Each path is written whole, which is how
/// the gates read what this script reads.
const SOURCES: &[&str] = &[
    "../contract-observer/Cargo.toml",
    "../contract-observer/src",
    "../decimal/Cargo.toml",
    "../decimal/src",
    "../forge-runtime/Cargo.toml",
    "../forge-runtime/src",
    "../json-text/Cargo.toml",
    "../json-text/src",
    "../portable-bytes/Cargo.toml",
    "../portable-bytes/src",
    "../regexp/Cargo.toml",
    "../regexp/src",
    "../runtime/Cargo.toml",
    "../runtime/generated",
    "../runtime/src",
    "../runtime-digest/Cargo.toml",
    "../runtime-digest/build.rs",
    "../runtime-digest/src",
];

/// What the digest is where the sources cannot be read whole: a crate taken from
/// this repository without the ones beside it.
const UNAVAILABLE: &str = "unavailable";

fn main() {
    let digest = match sources() {
        Ok(files) => {
            // One watch a file: the script runs again when one of them changes,
            // and not when another file of a crate does.
            for path in files.values() {
                println!("cargo:rerun-if-changed={}", path.display());
            }
            digest_of(&files)
        }
        // Nothing is watched, so cargo runs the script again when a file of this
        // package changes, as it does for a script that says nothing.
        Err(_) => None,
    };
    let digest = digest.as_deref().unwrap_or(UNAVAILABLE);
    println!("cargo:rustc-env=SCE_RUST_RUNTIME_SOURCE_DIGEST={digest}");
}

/// Every file of [`SOURCES`], by its name from the directory the crates stand in.
fn sources() -> io::Result<BTreeMap<String, PathBuf>> {
    let mut files = BTreeMap::new();
    for source in SOURCES {
        let name = source.split_once('/').map_or(*source, |(_, name)| name);
        collect(name.to_string(), Path::new(source), &mut files)?;
    }
    Ok(files)
}

/// Adds the file `path`, named `name`, or every file under it, to `files`.
fn collect(name: String, path: &Path, files: &mut BTreeMap<String, PathBuf>) -> io::Result<()> {
    if !fs::metadata(path)?.is_dir() {
        files.insert(name, path.to_path_buf());
        return Ok(());
    }
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let within = entry.file_name();
        let within = within
            .to_str()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "a name of no text"))?;
        collect(format!("{name}/{within}"), &entry.path(), files)?;
    }
    Ok(())
}

/// The digest of `files`, or none where one cannot be read.
fn digest_of(files: &BTreeMap<String, PathBuf>) -> Option<String> {
    let mut manifest = String::new();
    for (name, path) in files {
        let bytes = fs::read(path).ok()?;
        writeln!(manifest, "{}  {name}", hex(&bytes)).ok()?;
    }
    Some(hex(manifest.as_bytes()))
}

/// The SHA-256 of `bytes`, in lower-case hex.
fn hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
