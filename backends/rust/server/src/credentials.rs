// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The credentials the machines' requests present to other servers (docs/adr/0150, D5;
//! docs/SCE_HOST_FEATURES.md, section 5).
//!
//! - **Three places, each with its part.** The deployment names a credential, its kind and the
//!   servers it is presented to ([`crate::declaration::Credential`]). The configuration says where
//!   its secrets are kept ([`crate::configuration::CredentialConfiguration`]), and neither file
//!   holds one. The store holds the secrets, and the tokens obtained by them, from the server's
//!   start on.
//! - **A start brings what the configuration gives, and takes nothing back.** Each start holds the
//!   store to the secrets it reads (`keep_credential_provisioned`): one the operator changed
//!   replaces the one it held, and a refresh token the endpoint rotated since it was given stays
//!   rotated.
//! - **No refusal repeats a secret.** What a start refuses names the credential and what is wrong
//!   with it.

use sce_rust_host_features::{
    keep_credential_provisioned, ClockSource, CredentialKind, OutboundCredential, Secret,
};
use sce_rust_session_store::OutboundCredentialStore;

use crate::configuration::{Configuration, SecretSource};
use crate::declaration::{Declaration, Presented, TokenEndpoint};
use crate::exit::{self, Refusal};
use crate::secrets;

/// The credentials `declared` states, their secrets read from where `configuration` says they are
/// kept and held by `store`: what every host of the server presents.
pub(crate) fn provisioned(
    declared: &Declaration,
    configuration: &Configuration,
    store: &dyn OutboundCredentialStore,
    clock: &mut dyn ClockSource,
) -> Result<Vec<OutboundCredential>, Refusal> {
    let mut credentials = Vec::with_capacity(declared.credentials.len());
    for credential in declared.credentials {
        let name = credential.name;
        // The configuration was read by this declaration, so it places each.
        let placed = &configuration.credentials[name];
        let secret = held(
            &placed.secret,
            &format!("the secret of the credential {name}"),
            credential.kind,
        )?;
        let refresh_token = placed
            .refresh_token
            .as_ref()
            .map(|source| {
                held(
                    source,
                    &format!("the refresh token of the credential {name}"),
                    credential.kind,
                )
            })
            .transpose()?;
        let made = OutboundCredential::new(name, kind(credential.kind), credential.origins)
            .ok_or_else(|| {
                Refusal::new(
                    exit::SOFTWARE,
                    format!("no credential is what the declaration states of {name}"),
                )
            })?;
        keep_credential_provisioned(store, clock, name, &secret, refresh_token.as_ref()).map_err(
            |failure| {
                Refusal::new(
                    exit::IO_ERROR,
                    format!("the credential {name} was not provisioned: {failure}"),
                )
            },
        )?;
        credentials.push(made);
    }
    Ok(credentials)
}

/// The secret `what` as `source` keeps it, the white space around it left out, for a credential of
/// `kind`.
fn held(source: &SecretSource, what: &str, kind: Presented) -> Result<Secret, Refusal> {
    let text = secrets::token(source, what)?;
    if carries(kind, &text) {
        return Ok(Secret::new(text.as_bytes()));
    }
    Err(Refusal::new(
        exit::CONFIG,
        format!("{what} is empty, or holds a character no request carries in one"),
    ))
}

/// Whether a request carries `text` as a secret of a credential of `kind`.
fn carries(kind: Presented, text: &str) -> bool {
    !text.is_empty()
        && match kind {
            // RFC 6750, section 2.1.
            Presented::Bearer => text.bytes().all(|byte| byte.is_ascii_graphic()),
            // The value of a header field (RFC 9110, section 5.5), and what the secret of a client
            // and a refresh token are made of (RFC 6749, appendix A).
            Presented::Header { .. }
            | Presented::ClientCredentials { .. }
            | Presented::Refresh { .. } => text
                .bytes()
                .all(|byte| byte.is_ascii_graphic() || byte == b' '),
            // RFC 7617, section 2.
            Presented::Basic { .. } => !text.chars().any(char::is_control),
        }
}

/// The kind as the reference host takes it.
fn kind(declared: Presented) -> CredentialKind {
    let endpoint = |declared: TokenEndpoint| sce_rust_host_features::TokenEndpoint {
        url: declared.url.to_string(),
        client_id: declared.client_id.to_string(),
        refresh_before_s: declared.refresh_before_s,
    };
    match declared {
        Presented::Bearer => CredentialKind::Bearer,
        Presented::Basic { user } => CredentialKind::Basic {
            user: user.to_string(),
        },
        Presented::Header { field } => CredentialKind::Header {
            field: field.to_string(),
        },
        Presented::ClientCredentials {
            endpoint: declared,
            scope,
            resource,
        } => CredentialKind::ClientCredentials {
            endpoint: endpoint(declared),
            scope: scope.map(str::to_string),
            resource: resource.map(str::to_string),
        },
        Presented::Refresh { endpoint: declared } => CredentialKind::Refresh {
            endpoint: endpoint(declared),
        },
    }
}

#[cfg(test)]
mod tests {
    use sce_rust_crypto::secret_file;
    use sce_rust_host_features::SystemClock;
    use sce_rust_session_store::MemoryStore;

    use super::*;
    use crate::declaration::Credential;
    use crate::testing::Scratch;

    const ENDPOINT: TokenEndpoint = TokenEndpoint {
        url: "https://auth.example/token",
        client_id: "desk",
        refresh_before_s: 60,
    };

    const ORIGINS: &[&str] = &["https://tracker.example"];

    /// A credential of each kind, by its name.
    static CREDENTIALS: [Credential; 5] = [
        Credential {
            name: "bearer",
            kind: Presented::Bearer,
            origins: ORIGINS,
        },
        Credential {
            name: "basic",
            kind: Presented::Basic { user: "desk" },
            origins: ORIGINS,
        },
        Credential {
            name: "header",
            kind: Presented::Header { field: "X-Api-Key" },
            origins: ORIGINS,
        },
        Credential {
            name: "client",
            kind: Presented::ClientCredentials {
                endpoint: ENDPOINT,
                scope: Some("items"),
                resource: None,
            },
            origins: ORIGINS,
        },
        Credential {
            name: "refresh",
            kind: Presented::Refresh { endpoint: ENDPOINT },
            origins: ORIGINS,
        },
    ];

    /// A server of `credentials` whose secret `secret` and refresh token `refresh` are files of
    /// `scratch`, started over `store`.
    fn started(
        store: &MemoryStore,
        scratch: &Scratch,
        credentials: &'static [Credential],
        [secret, refresh]: [&[u8]; 2],
    ) -> Result<Vec<OutboundCredential>, Refusal> {
        let written = |name: &str, contents: &[u8]| {
            let path = scratch.path(name);
            let _ = std::fs::remove_file(&path);
            secret_file::create(&path, "a secret", contents).expect("a file of its owner's");
        };
        written("secret", secret);
        written("grant", refresh);
        let declared = Declaration {
            name: "desk",
            lease_ttl_ms: 1_500,
            renew_every_ms: 500,
            sealed: false,
            keyring: false,
            stop_within_ms: 5_000,
            read_every_ms: None,
            listeners: &[],
            members: &[],
            people: &[],
            settled: &[],
            destinations: None,
            exchanges: None,
            credentials,
            audit: &[],
            blob_bytes: None,
            keys: false,
            seams: &[],
            seam_threads: None,
        };
        let each: Vec<String> = credentials
            .iter()
            .map(|credential| {
                let refresh = match credential.kind {
                    Presented::Refresh { .. } => r#", "refresh_token": {"file": "grant"}"#,
                    _ => "",
                };
                format!(
                    r#""{}": {{"secret": {{"file": "secret"}}{refresh}}}"#,
                    credential.name
                )
            })
            .collect();
        let text = format!(
            r#"{{"owner": "a", "store": "s", "credentials": {{{}}}}}"#,
            each.join(", ")
        );
        let configuration = Configuration::read(&text, scratch.directory(), &declared)
            .expect("the configuration of the declaration");
        provisioned(&declared, &configuration, store, &mut SystemClock::new())
    }

    /// Each start gives the store what the files hold, the line's end left out: the first writes
    /// every credential, one on the same files writes none, and one on another secret writes each
    /// again. Red if a start wrote whatever it finds, which takes back a refresh token the endpoint
    /// rotated, or if it left a secret the operator replaced.
    #[test]
    fn a_start_gives_the_store_what_the_files_hold() {
        let scratch = Scratch::new("credentials");
        let store = MemoryStore::new();
        let generations = || -> Vec<u64> {
            CREDENTIALS
                .iter()
                .map(|credential| {
                    store
                        .outbound_credential(credential.name)
                        .expect("a read of the store")
                        .expect("a credential provisioned")
                        .generation
                })
                .collect()
        };
        let start = |secret: &[u8]| {
            started(&store, &scratch, &CREDENTIALS, [secret, b"grant-1\n"]).expect("a start")
        };
        let made = start(b"secret-1\n");
        let names: Vec<&str> = made.iter().map(OutboundCredential::name).collect();
        assert_eq!(names, ["bearer", "basic", "header", "client", "refresh"]);
        assert_eq!(
            made[3].kind(),
            &CredentialKind::ClientCredentials {
                endpoint: sce_rust_host_features::TokenEndpoint {
                    url: "https://auth.example/token".to_string(),
                    client_id: "desk".to_string(),
                    refresh_before_s: 60,
                },
                scope: Some("items".to_string()),
                resource: None,
            }
        );
        let kept = store
            .outbound_credential("bearer")
            .expect("a read of the store")
            .expect("a credential provisioned")
            .secrets;
        assert!(kept.windows(8).any(|bytes| bytes == b"secret-1"));
        assert!(
            !kept.contains(&b'\n'),
            "the end of the line is no part of it"
        );

        let first = generations();
        start(b"secret-1\n");
        assert_eq!(generations(), first, "the same files write nothing");
        start(b"secret-2\n");
        assert!(generations()
            .iter()
            .zip(&first)
            .all(|(now, before)| now > before));
    }

    /// A secret no request could carry refuses the start, by the credential's name and never by
    /// what it is. Red if one is taken, and each request that presents it then fails, or if the
    /// refusal, which is logged, repeats it.
    #[test]
    fn a_secret_no_request_carries_is_refused_and_not_repeated() {
        let scratch = Scratch::new("credentials-refused");
        let store = MemoryStore::new();
        for (place, secret, refresh) in [
            (0, "", "grant"),
            (0, "hunter2 hunter2", "grant"),
            (1, "hunter2\u{7}", "grant"),
            (2, "hunter2\nX-Other: 1", "grant"),
            (3, "hunter2\u{e9}", "grant"),
            (4, "hunter2\t2", "grant"),
            (4, "secret", "hunter2\n2"),
            (4, "secret", " \n"),
        ] {
            let credential = std::slice::from_ref(&CREDENTIALS[place]);
            let name = credential[0].name;
            let refused = started(
                &store,
                &scratch,
                credential,
                [secret.as_bytes(), refresh.as_bytes()],
            )
            .expect_err("a secret no request carries");
            assert_eq!(refused.status(), exit::CONFIG);
            assert!(refused.text().contains(name), "{refused}");
            assert!(!refused.text().contains("hunter2"), "{refused}");
            assert!(store
                .outbound_credential(name)
                .expect("a read of the store")
                .is_none());
        }
    }
}
