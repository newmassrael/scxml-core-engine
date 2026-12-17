// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The TLS the WebSocket bindings run on: rustls, on the provider the host passes.
//!
//! Every TLS configuration the bindings make or accept is made here, the Mesh's ([`crate::wss`])
//! and the relay's (`sce_rust_relay::wss` and `serve`), so that which authorities a client believes
//! is decided once. Which cryptography runs is the application's choice (docs/adr/0079, the
//! amendments of 2026-12-18): [`client_config`] and [`server_config`] take the [`CryptoProvider`]
//! from their caller and hand it to rustls in the configuration, and nothing here installs it as
//! the process's default or reads that default. rustls picks a process-wide default only when
//! exactly one of its providers is compiled in, so a host that links another library asking for the
//! other one would otherwise turn every `wss://` dial into a panic. A host with no reason to choose
//! passes `default_provider` (the feature `default-provider`, on by default): `aws-lc-rs`, which
//! offers the hybrid post-quantum key exchange X25519MLKEM768 first. A host that brings its own
//! (`ring`, a FIPS build, a platform's) turns that feature off and compiles no AWS-LC.
//!
//! A client believes the public certificate authorities ([`Roots::Public`]: Mozilla's set, compiled
//! in from `webpki-roots`), only the authorities a deployment names ([`Roots::Only`]), for a server
//! under a private one, or both ([`Roots::PublicAnd`]), for a deployment that moves its servers
//! from a private authority to a public one, or keeps some under each, while the applications it
//! shipped keep reaching every one of them. A deployment hands its authority out as a file
//! ([`authorities`] reads one in PEM or DER). The operating system's own store is not read: on
//! Android reading it needs the application's JVM and context handed to the library and a Kotlin
//! component added to the application's build, and a dial made before the host handed them over
//! panics inside the library.

use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::sync::OnceLock;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::RootCertStore;

pub use rustls::{ClientConfig, Error, ServerConfig};
/// The default provider, for a host that has no reason to choose another.
#[cfg(feature = "default-provider")]
pub use sce_rust_tls::default_provider;
/// The cryptography a configuration runs on, which the host passes to each.
pub use sce_rust_tls::CryptoProvider;

/// The authorities a client believes a server's certificate from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Roots {
    /// The public certificate authorities: Mozilla's set, as `webpki-roots` compiled it in.
    #[default]
    Public,
    /// These authorities' certificates alone (each DER), for a server under a private authority.
    Only(Vec<Vec<u8>>),
    /// The public certificate authorities and these (each DER): for a deployment whose servers are
    /// under a private authority and a public one, or move from the one to the other, so that an
    /// application it shipped reaches every one of them.
    PublicAnd(Vec<Vec<u8>>),
}

/// The text a PEM file of certificates begins with, after any blank space.
const PEM_BEGIN: &[u8] = b"-----BEGIN";

/// The certificates of the authorities `bytes` holds, each DER: one or more in PEM
/// (`-----BEGIN CERTIFICATE-----`), as an authority is most often handed out and as a mobile
/// application most readily ships it (an Android raw resource, a file of an iOS bundle), or one in
/// DER. Sections of PEM that are not certificates are passed over; PEM that holds no certificate,
/// or that does not decode, is refused, and so is nothing at all. Bytes that are not PEM are taken as
/// one DER certificate, which [`client_config`] refuses when it is not one.
pub fn authorities(bytes: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    let start = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let text = &bytes[start..];
    if text.is_empty() {
        return Err(Error::General("no certificate was given".to_string()));
    }
    if !text.starts_with(PEM_BEGIN) {
        return Ok(alloc::vec![bytes.to_vec()]);
    }
    let certificates = CertificateDer::pem_slice_iter(text)
        .map(|certificate| {
            certificate
                .map(|der| der.as_ref().to_vec())
                .map_err(|why| Error::General(alloc::format!("the PEM does not decode: {why}")))
        })
        .collect::<Result<Vec<Vec<u8>>, Error>>()?;
    if certificates.is_empty() {
        return Err(Error::General("the PEM holds no certificate".to_string()));
    }
    Ok(certificates)
}

/// A client's configuration believing `roots`, on `provider`. An authority that is not a
/// certificate is refused. A host keeps the configuration and hands it to each dial it makes, so
/// that its connections share the sessions it resumes.
pub fn client_config(
    roots: &Roots,
    provider: Arc<CryptoProvider>,
) -> Result<Arc<ClientConfig>, Error> {
    let store = match roots {
        Roots::Public => public_store(),
        Roots::Only(authorities) => {
            Arc::new(with_authorities(RootCertStore::empty(), authorities)?)
        }
        Roots::PublicAnd(authorities) => Arc::new(with_authorities(
            RootCertStore::clone(&public_store()),
            authorities,
        )?),
    };
    Ok(Arc::new(
        ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_root_certificates(store)
            .with_no_client_auth(),
    ))
}

/// The public certificate authorities: Mozilla's set, as `webpki-roots` compiled it in, read once
/// and shared by every configuration that believes them.
fn public_store() -> Arc<RootCertStore> {
    static PUBLIC: OnceLock<Arc<RootCertStore>> = OnceLock::new();
    PUBLIC
        .get_or_init(|| {
            let mut store = RootCertStore::empty();
            store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            Arc::new(store)
        })
        .clone()
}

/// `store` with `authorities` (each DER) added; one that is not a certificate is refused.
fn with_authorities(
    mut store: RootCertStore,
    authorities: &[Vec<u8>],
) -> Result<RootCertStore, Error> {
    for authority in authorities {
        store.add(CertificateDer::from(authority.as_slice()))?;
    }
    Ok(store)
}

/// A server's configuration presenting `chain` (each certificate DER, the server's own first) with
/// the private key `key` (DER: PKCS#8, PKCS#1 or SEC1), on `provider`. A key that is none of them,
/// or that is not the first certificate's, is refused.
pub fn server_config(
    chain: Vec<Vec<u8>>,
    key: Vec<u8>,
    provider: Arc<CryptoProvider>,
) -> Result<Arc<ServerConfig>, Error> {
    let key = PrivateKeyDer::try_from(key).map_err(|why| Error::General(why.to_string()))?;
    let chain = chain.into_iter().map(CertificateDer::from).collect();
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?;
    Ok(Arc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::pki_types::ServerName;
    use rustls::{ClientConnection, Connection, NamedGroup, ServerConnection};
    use sce_rust_tls::default_provider;

    fn certified() -> rcgen::CertifiedKey {
        rcgen::generate_simple_self_signed(alloc::vec!["127.0.0.1".to_string()]).unwrap()
    }

    /// A client's configuration believing `roots`, on the default provider.
    fn client(roots: &Roots) -> Result<Arc<ClientConfig>, Error> {
        client_config(roots, default_provider())
    }

    /// A server's configuration presenting `chain` with `key`, on the default provider.
    fn server(chain: Vec<Vec<u8>>, key: Vec<u8>) -> Result<Arc<ServerConfig>, Error> {
        server_config(chain, key, default_provider())
    }

    #[test]
    fn the_public_roots_are_mozillas_and_read_once() {
        assert!(Arc::ptr_eq(&public_store(), &public_store()));
        assert_eq!(public_store().len(), webpki_roots::TLS_SERVER_ROOTS.len());
        assert!(!webpki_roots::TLS_SERVER_ROOTS.is_empty());
        assert!(client(&Roots::default()).is_ok());
    }

    #[test]
    fn an_authority_that_is_not_a_certificate_is_refused() {
        assert!(client(&Roots::Only(alloc::vec![b"not a certificate".to_vec()])).is_err());
        let issued = certified();
        assert!(client(&Roots::Only(alloc::vec![issued.cert.der().to_vec()])).is_ok());
    }

    /// `der` as a PEM certificate: standard base64 in lines of 64 between the markers, as a file an
    /// authority is handed out as.
    fn pem_of(der: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut body = String::new();
        for chunk in der.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, byte)| n | (u32::from(*byte) << (16 - 8 * i)));
            for i in 0..4 {
                if i <= chunk.len() {
                    body.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
                } else {
                    body.push('=');
                }
            }
        }
        let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
        for line in body.as_bytes().chunks(64) {
            pem.push_str(core::str::from_utf8(line).unwrap());
            pem.push('\n');
        }
        pem.push_str("-----END CERTIFICATE-----\n");
        pem
    }

    #[test]
    fn a_deployments_authority_is_read_from_pem_or_der() {
        let issued = certified();
        let der = issued.cert.der().to_vec();
        assert_eq!(authorities(&der).unwrap(), alloc::vec![der.clone()]);
        assert_eq!(
            authorities(pem_of(&der).as_bytes()).unwrap(),
            alloc::vec![der.clone()]
        );
        // Two in one file, after blank space, with a section that is no certificate between them.
        let other = certified().cert.der().to_vec();
        let bundle = alloc::format!(
            "\n  {}-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n{}",
            pem_of(&der),
            pem_of(&other)
        );
        assert_eq!(
            authorities(bundle.as_bytes()).unwrap(),
            alloc::vec![der.clone(), other]
        );
        assert!(authorities(b"").is_err(), "nothing");
        assert!(authorities(b" \n\t").is_err(), "blank space");
        assert!(
            authorities(b"-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n").is_err(),
            "PEM with no certificate"
        );
        assert!(
            authorities(b"-----BEGIN CERTIFICATE-----\n!!!!\n-----END CERTIFICATE-----\n").is_err(),
            "PEM that does not decode"
        );
        // Bytes that are not PEM are one certificate in DER, which a configuration judges.
        let not_one = authorities(b"not a certificate").unwrap();
        assert!(client(&Roots::Only(not_one)).is_err());
    }

    #[test]
    fn the_public_roots_and_a_deployments_authority_are_believed_together() {
        let issued = certified();
        let der = issued.cert.der().to_vec();
        let both = with_authorities(
            RootCertStore::clone(&public_store()),
            core::slice::from_ref(&der),
        )
        .unwrap();
        assert_eq!(both.len(), public_store().len() + 1);
        assert!(client(&Roots::PublicAnd(alloc::vec![der])).is_ok());
        // The public store a configuration adds to is a copy: the one every other reads is as it was.
        assert_eq!(public_store().len(), webpki_roots::TLS_SERVER_ROOTS.len());
        assert!(client(&Roots::PublicAnd(
            alloc::vec![b"not a certificate".to_vec()]
        ))
        .is_err());
    }

    #[test]
    fn a_server_presents_its_own_key_and_no_other() {
        let issued = certified();
        let chain = alloc::vec![issued.cert.der().to_vec()];
        assert!(server(chain.clone(), issued.key_pair.serialize_der()).is_ok());
        assert!(server(chain.clone(), certified().key_pair.serialize_der()).is_err());
        assert!(server(chain, b"not a key".to_vec()).is_err());
    }

    /// The process's default is not what a binding runs on: a host may install one of its own
    /// (here, the default provider narrowed to one cipher suite), and a configuration still runs
    /// on the provider its caller passed.
    #[test]
    fn a_configuration_runs_on_the_provider_it_is_given_whatever_the_process_installed() {
        let mut narrowed = CryptoProvider::clone(&default_provider());
        narrowed.cipher_suites.truncate(1);
        // Installed once per process: a second install is refused, and the first stays.
        let _ = narrowed.install_default();
        let ours = default_provider().cipher_suites.clone();
        assert!(ours.len() > 1);

        let made = client(&Roots::Only(Vec::new())).unwrap();
        assert_eq!(made.crypto_provider().cipher_suites, ours);
        let issued = certified();
        let made = server(
            alloc::vec![issued.cert.der().to_vec()],
            issued.key_pair.serialize_der(),
        )
        .unwrap();
        assert_eq!(made.crypto_provider().cipher_suites, ours);
    }

    /// The default provider narrowed to the one key exchange group `group`, as a host that brings
    /// a provider of its own would pass it.
    fn only(group: NamedGroup) -> Arc<CryptoProvider> {
        let mut narrowed = CryptoProvider::clone(&default_provider());
        narrowed.kx_groups.retain(|offered| offered.name() == group);
        assert_eq!(
            narrowed.kx_groups.len(),
            1,
            "{group:?} is a group of the default"
        );
        Arc::new(narrowed)
    }

    /// A configuration runs on the provider its caller passes, at either end: a client given one
    /// that knows P-384 alone settles on P-384 with a server on the default, and a server given one
    /// that knows P-256 alone settles on P-256 with a client on the default, after asking it for
    /// that group's share. Red if either constructor builds on a provider of its own choosing (both
    /// ends then settle on the hybrid group), or does not hand rustls the one it was given.
    #[test]
    fn a_configuration_runs_on_the_provider_its_caller_passes() {
        let issued = certified();
        let authority = issued.cert.der().to_vec();
        let roots = Roots::Only(alloc::vec![authority.clone()]);

        let p384 = only(NamedGroup::secp384r1);
        let narrowed_client = client_config(&roots, p384.clone()).unwrap();
        assert!(Arc::ptr_eq(narrowed_client.crypto_provider(), &p384));
        let default_server = server(
            alloc::vec![authority.clone()],
            issued.key_pair.serialize_der(),
        )
        .unwrap();
        assert_eq!(
            settled(narrowed_client, default_server),
            [NamedGroup::secp384r1; 2]
        );

        let p256 = only(NamedGroup::secp256r1);
        let narrowed_server = server_config(
            alloc::vec![authority],
            issued.key_pair.serialize_der(),
            p256.clone(),
        )
        .unwrap();
        assert!(Arc::ptr_eq(narrowed_server.crypto_provider(), &p256));
        assert_eq!(
            settled(client(&roots).unwrap(), narrowed_server),
            [NamedGroup::secp256r1; 2]
        );
    }

    /// What `from` has to send, given to `to`.
    fn carry(from: &mut Connection, to: &mut Connection) {
        let mut sent = Vec::new();
        while from.wants_write() {
            from.write_tls(&mut sent).unwrap();
        }
        let mut unread = sent.as_slice();
        while !unread.is_empty() {
            to.read_tls(&mut unread).unwrap();
            to.process_new_packets().unwrap();
        }
    }

    /// The key exchange a handshake between the two configurations settles on, as each end says.
    fn settled(client: Arc<ClientConfig>, server: Arc<ServerConfig>) -> [NamedGroup; 2] {
        let name = ServerName::try_from("127.0.0.1").unwrap();
        let mut client = Connection::Client(ClientConnection::new(client, name).unwrap());
        let mut server = Connection::Server(ServerConnection::new(server).unwrap());
        // A handshake of TLS 1.3 is two flights of the client and one of the server; a retry adds
        // one of each.
        for _ in 0..4 {
            carry(&mut client, &mut server);
            carry(&mut server, &mut client);
        }
        assert!(!client.is_handshaking() && !server.is_handshaking());
        [client, server].map(|end| end.negotiated_key_exchange_group().unwrap().name())
    }

    /// Two ends of the bindings exchange keys by the hybrid of X25519 and ML-KEM-768, and a client
    /// that knows no post-quantum group is still served, on X25519. Red if the provider has no such
    /// group (`ring`): the two ends then settle on a classical one.
    #[test]
    fn two_ends_settle_on_the_hybrid_key_exchange_and_a_classical_client_is_still_served() {
        let issued = certified();
        let authority = issued.cert.der().to_vec();
        let served = server(
            alloc::vec![authority.clone()],
            issued.key_pair.serialize_der(),
        )
        .unwrap();
        let roots = Roots::Only(alloc::vec![authority]);
        assert_eq!(
            settled(client(&roots).unwrap(), served.clone()),
            [NamedGroup::X25519MLKEM768; 2]
        );

        let classical = client_config(&roots, only(NamedGroup::X25519)).unwrap();
        assert_eq!(settled(classical, served), [NamedGroup::X25519; 2]);
    }
}
