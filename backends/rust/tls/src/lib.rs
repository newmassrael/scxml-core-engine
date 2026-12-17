// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The cryptography SCE's Rust crates run TLS on by default (docs/adr/0079, the amendments of
//! 2026-12-18): rustls on `aws-lc-rs`.
//!
//! The provider is the application's choice. Every constructor of a TLS configuration in the
//! Mesh's bindings, the relay's and a server's HTTP transport takes the [`CryptoProvider`] it runs
//! on from its caller, and hands it to rustls in that configuration; none installs it as the
//! process's default, and none reads that default. An application that has no reason to choose
//! passes `default_provider`; one that has a reason (`ring`, a FIPS build of AWS-LC, a provider of
//! its platform) passes its own, and turns the feature `default-provider` off in the crates it
//! uses, so that AWS-LC is not compiled into it at all.
//!
//! The default offers X25519MLKEM768 (a hybrid of X25519 and ML-KEM-768, FIPS 203), so that a
//! connection recorded today is not opened by whoever later has a quantum computer; `ring`, the
//! other provider of rustls, has no post-quantum key exchange, and rustls deprecates it for that. A
//! peer that does not know the hybrid group is reached on X25519 or a NIST curve, as before.

#![forbid(unsafe_code)]

/// The cryptography a TLS configuration is built on, for `ClientConfig::builder_with_provider`, the
/// same for `ServerConfig`, and a certificate verifier that takes one.
pub use rustls::crypto::CryptoProvider;

/// The default provider: rustls on `aws-lc-rs`, offering X25519MLKEM768 first. One value for the
/// process, so every configuration made with it shares it.
#[cfg(feature = "default-provider")]
pub fn default_provider() -> std::sync::Arc<CryptoProvider> {
    use std::sync::{Arc, OnceLock};

    static DEFAULT: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    DEFAULT
        .get_or_init(|| Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .clone()
}

#[cfg(all(test, feature = "default-provider"))]
mod tests {
    use super::*;
    use rustls::NamedGroup;

    /// The hybrid group is first, which is the one two ends that know it settle on, and the classical
    /// groups stay for a peer that does not. Red if the provider is one without a post-quantum group
    /// (`ring`), or if the hybrid group is not offered first. The order of the classical groups among
    /// themselves is rustls's, which has changed it between releases, and is not held here.
    #[test]
    fn the_hybrid_post_quantum_group_is_offered_first_and_the_classical_ones_after_it() {
        let offered: Vec<NamedGroup> = default_provider()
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

    /// The default is one value: every configuration made with it shares it, and a host that
    /// compares a configuration's provider with it finds the one it passed. Red if each call makes
    /// another.
    #[test]
    fn the_default_is_one_value_for_the_process() {
        assert!(std::sync::Arc::ptr_eq(
            &default_provider(),
            &default_provider()
        ));
    }
}
