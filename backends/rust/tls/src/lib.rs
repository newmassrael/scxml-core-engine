// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The cryptography every TLS connection of SCE's Rust crates runs on, decided once
//! (docs/adr/0079, the amendment of 2026-12-18): rustls on `aws-lc-rs`.
//!
//! What was decided is [`provider`], which the Mesh's bindings and the relay's take through
//! `sce_rust_mesh::tls` and a server's HTTP transport (`sce-rust-host-http`) takes from here. It is
//! handed to rustls in each configuration and never installed as the process's default: rustls infers
//! a default only when exactly one of its providers is compiled in, so a host that links another
//! library asking for the other one would turn a dial into a panic.
//!
//! `aws-lc-rs` offers X25519MLKEM768 (a hybrid of X25519 and ML-KEM-768, FIPS 203), so that a
//! connection recorded today is not opened by whoever later has a quantum computer; `ring`, the
//! other provider of rustls, has no post-quantum key exchange, and rustls deprecates it for that. A
//! peer that does not know the hybrid group is reached on X25519 or a NIST curve, as before.

#![forbid(unsafe_code)]

use std::sync::Arc;

use rustls::crypto::{aws_lc_rs, CryptoProvider};

/// The cryptography a TLS configuration is built on, for `ClientConfig::builder_with_provider`, the
/// same for `ServerConfig`, and a certificate verifier that takes one.
pub fn provider() -> Arc<CryptoProvider> {
    Arc::new(aws_lc_rs::default_provider())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::NamedGroup;

    /// The hybrid group is first, which is the one two ends that know it settle on, and the classical
    /// groups stay for a peer that does not. Red if the provider is one without a post-quantum group
    /// (`ring`), or if the hybrid group is not offered first. The order of the classical groups among
    /// themselves is rustls's, which has changed it between releases, and is not held here.
    #[test]
    fn the_hybrid_post_quantum_group_is_offered_first_and_the_classical_ones_after_it() {
        let offered: Vec<NamedGroup> = provider()
            .kx_groups
            .iter()
            .map(|group| group.name())
            .collect();
        assert_eq!(offered.first(), Some(&NamedGroup::X25519MLKEM768));
        for classical in [
            NamedGroup::X25519,
            NamedGroup::secp256r1,
            NamedGroup::secp384r1,
        ] {
            assert!(offered.contains(&classical), "{classical:?}: {offered:?}");
        }
    }
}
