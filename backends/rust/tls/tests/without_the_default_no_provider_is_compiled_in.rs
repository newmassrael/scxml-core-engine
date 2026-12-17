// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The provider is the application's choice (docs/adr/0079, the amendments of 2026-12-18): with the
//! feature `default-provider` off, no crate of the workspace brings a provider of rustls into what
//! the TLS crates link, so an application that passes its own compiles no AWS-LC and no `ring`.
//!
//! Read from `cargo tree`, which resolves the features of the one package it is asked about as a
//! build of that package does, for every target at once (`--target all`): a dependency that only
//! Android or Windows takes is read too. Only what is linked counts (`-e normal`): a test's
//! certificates are made with `aws-lc-rs` (`rcgen`), and a build script runs on the host.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// The crates that are a provider of rustls, or the C library of one.
const PROVIDERS: &[&str] = &["aws-lc-rs", "aws-lc-sys", "aws-lc-fips-sys", "ring"];

/// Each crate that configures TLS, with the features that reach all of its TLS.
const TLS_CRATES: &[(&str, &str)] = &[
    ("sce-rust-tls", ""),
    ("sce-rust-mesh", "tls,wss,https"),
    ("sce-rust-relay", "serve"),
    ("sce-rust-host-http", ""),
];

/// The names of the packages a build of `package` with `features` links, on any target, with its
/// default features or without them.
fn linked(package: &str, features: &str, defaults: bool) -> BTreeSet<String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut args = vec![
        "tree",
        "--package",
        package,
        "--edges",
        "normal",
        "--target",
        "all",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ];
    if !defaults {
        args.push("--no-default-features");
    }
    if !features.is_empty() {
        args.extend(["--features", features]);
    }
    let out = Command::new(cargo)
        .args(&args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .output()
        .expect("cargo runs");
    assert!(
        out.status.success(),
        "cargo {args:?} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let packages: BTreeSet<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect();
    assert!(
        packages.contains(package) && packages.contains("rustls"),
        "cargo {args:?} named neither {package} nor rustls; the reading broke: {packages:?}"
    );
    packages
}

/// The providers among `packages`.
fn providers_in(packages: &BTreeSet<String>) -> Vec<&'static str> {
    PROVIDERS
        .iter()
        .copied()
        .filter(|provider| packages.contains(*provider))
        .collect()
}

/// Red if a crate of the workspace asks for the default provider, or for a provider feature of
/// rustls, where the crate that configures TLS has the default turned off: a dependency taken with
/// its default features, or a provider feature named in a manifest other than `sce-rust-tls`'s.
#[test]
fn without_the_default_the_tls_crates_link_no_provider() {
    let mut found = Vec::new();
    for (package, features) in TLS_CRATES {
        let providers = providers_in(&linked(package, features, false));
        if !providers.is_empty() {
            found.push(format!("{package} [{features}]: {providers:?}"));
        }
    }
    assert!(
        found.is_empty(),
        "with `default-provider` off, a TLS crate still links a provider:\n  {}",
        found.join("\n  ")
    );
}

/// The other half, so the first cannot pass by reading nothing: with the default on, each of them
/// links AWS-LC, and `ring` in none. Red if the feature stops giving the default, or gives another.
#[test]
fn with_the_default_the_tls_crates_link_aws_lc_and_no_other_provider() {
    for (package, features) in TLS_CRATES {
        let providers = providers_in(&linked(package, features, true));
        assert_eq!(
            providers,
            vec!["aws-lc-rs", "aws-lc-sys"],
            "{package} [{features}] with its default features"
        );
    }
}
