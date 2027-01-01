// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The configuration a generated server reads once at its start: one JSON file, whose path is the
//! program's one argument.
//!
//! What the file holds is what belongs to the one place a process runs in, and so has no key in
//! deploy.yaml: the store's file, the name the process holds its leases under, the addresses it
//! takes and the files of their certificates, where each secret is kept, and what each seam's world
//! is reached by. The generator writes the JSON Schema of it beside the program
//! (`<server>.config.schema.json`), closed to what the declaration asks for, and this module reads
//! by the same declaration ([`Declaration`]): a member the declaration asks for and the file leaves
//! out is refused, and so is one it asks nothing of, each by its JSON pointer.
//!
//! A path that is not absolute is taken from the directory the configuration file is in. A secret
//! is never in the file: a member that needs one names the file or the environment variable that
//! holds it ([`SecretSource`]).

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sce_rust_crypto::bytes_of_hex;
use sce_rust_mesh::http_api::DoorSettings;
use sce_rust_mesh::https::server::ServerSettings;
use sce_rust_mesh::peers::HttpsAuthenticator;
use sce_rust_runtime::json::{self, Value};

use crate::declaration::{Accepts, Declaration, KeyPinning, Listener, OpenMembers, Presented};

/// The bytes of a key, of a certificate's thumbprint and of a public key alike.
pub const KEY_BYTES: usize = 32;

/// What a configuration states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Configuration {
    /// `owner`: the name this process holds its leases under, one no other process of the store
    /// uses.
    pub owner: String,
    /// `store`: the store's file.
    pub store: PathBuf,
    /// `key_encryption_key`: where the key the store's keys are wrapped under is kept; given
    /// exactly when the declaration holds a key ring.
    pub key_encryption_key: Option<SecretSource>,
    /// `listeners`: each address of the declaration, by its `listen`.
    pub listeners: BTreeMap<String, ListenerConfiguration>,
    /// `members`: what the configuration states of the members of an open machine, by its name.
    pub members: BTreeMap<String, MembersConfiguration>,
    /// `identity`: the identity provider the server is proved its persons by; given exactly when the
    /// declaration has the server proved some.
    pub identity: Option<IdentityConfiguration>,
    /// `settled`: of each value the store holds the server to that an operator changes on purpose, by
    /// its name, the old one it `replaces`.
    pub settled: BTreeMap<String, String>,
    /// `metrics.address`: where the metrics and the health checks are read; none are served
    /// without it.
    pub metrics: Option<String>,
    /// `keys`: the keys the machines' documents name.
    pub keys: KeysConfiguration,
    /// `credentials`: where the secrets of each credential of the declaration are kept.
    pub credentials: BTreeMap<String, CredentialConfiguration>,
    /// `seams`: what each seam's world is opened from.
    pub seams: BTreeMap<String, Value>,
}

/// What a configuration states of the identity provider (docs/adr/0116, the amendment of
/// 2026-12-27): the application as the provider knows it, and what a proof of a person is held to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityConfiguration {
    /// `issuer`: the provider, as its tokens name it.
    pub issuer: String,
    pub client_id: String,
    pub client_secret: SecretSource,
    /// `redirect`: the address the provider sends the person back to, as it is registered there.
    pub redirect: String,
    /// `signed_out`: the address it sends a person to who signed out there, as it is registered.
    pub signed_out: Option<String>,
    /// `max_age_s`: the oldest authentication taken, in seconds. With 0 everyone authenticates anew
    /// at every sign-in (docs/adr/0117, point 9 of the amendment of 2026-12-27).
    pub max_age_s: u64,
    /// `person_ttl_ms`: how long an incarnation acts for the person it proved.
    pub person_ttl_ms: u64,
    /// `subject`: the claim that names the person.
    pub subject: String,
    /// `authorities`: a PEM file of the authorities believed beside the operating system's.
    pub authorities: Option<PathBuf>,
    /// `reaching`: the networks beside the public internet the provider may stand in, each a CIDR
    /// block.
    pub reaching: Vec<String>,
}

/// What a configuration states of the members of an open machine, each at most what deploy.yaml
/// does (docs/adr/0117, point 10 of the amendment of 2026-12-27); one left out is deploy.yaml's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MembersConfiguration {
    /// `lease_ms`: how long a member stays one past its last exchange.
    pub lease_ms: Option<u64>,
    /// `max_instances`: the most members that stand at once.
    pub max_instances: Option<u32>,
}

/// What a configuration states of one address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListenerConfiguration {
    /// `address`: the address taken in place of the declared one, behind a proxy or in a
    /// container that takes another.
    pub address: Option<String>,
    /// `certificate`: the certificate the server presents. Left out, the address is served without
    /// TLS, which is refused for one that is not a loopback address.
    pub certificate: Option<CertificateFiles>,
    /// `client_authorities`: a PEM file of the authorities a client's certificate is issued by,
    /// under `mtls`.
    pub client_authorities: Option<PathBuf>,
    /// `certificates`: under `mtls`, the SHA-256 thumbprint of the certificate each client is
    /// taken with.
    pub certificates: BTreeMap<String, [u8; KEY_BYTES]>,
    /// `registered_keys`: under `key` with `key_pins: registered`, the Ed25519 public key each
    /// client is taken with.
    pub registered_keys: BTreeMap<String, [u8; KEY_BYTES]>,
    /// `tokens`: under the `http_api` binding, where each token its client may prove itself by is
    /// kept, at least one; empty under any other.
    pub tokens: Vec<SecretSource>,
    /// The bounds that size the process, over the server's defaults.
    pub bounds: ListenerBounds,
}

/// A certificate and its private key, each a PEM file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateFiles {
    /// `chain`: the server's own certificate first.
    pub chain: PathBuf,
    /// `key`: a file its owner alone may read.
    pub key: PathBuf,
}

/// The bounds of one listener that size the process it runs in and that no client is told, so no
/// key of deploy.yaml holds them (docs/SCE_SERVER_DEPLOY.md, section 2.1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListenerBounds {
    /// Of an `https` binding alone, as the two after it.
    pub base_path: Option<String>,
    pub max_exchanges: Option<usize>,
    pub max_exchanges_per_client: Option<usize>,
    /// Of an `http_api` binding alone.
    pub max_requests: Option<usize>,
    pub max_connections: Option<usize>,
    pub max_connections_per_address: Option<usize>,
    pub retry_after: Option<Duration>,
    pub handshake_timeout: Option<Duration>,
    pub header_timeout: Option<Duration>,
    pub body_timeout: Option<Duration>,
}

impl ListenerBounds {
    /// `settings`, a door's of the `http_api` binding, with each bound the configuration states in
    /// place of its own.
    pub fn over_door(&self, settings: DoorSettings) -> DoorSettings {
        DoorSettings {
            max_requests: self.max_requests.unwrap_or(settings.max_requests),
            max_connections: self.max_connections.unwrap_or(settings.max_connections),
            max_connections_per_address: self
                .max_connections_per_address
                .unwrap_or(settings.max_connections_per_address),
            retry_after: self.retry_after.unwrap_or(settings.retry_after),
            handshake_timeout: self.handshake_timeout.unwrap_or(settings.handshake_timeout),
            header_timeout: self.header_timeout.unwrap_or(settings.header_timeout),
            body_timeout: self.body_timeout.unwrap_or(settings.body_timeout),
            ..settings
        }
    }

    /// `settings` with each bound the configuration states in place of its own.
    pub fn over(&self, settings: ServerSettings) -> ServerSettings {
        ServerSettings {
            base_path: self.base_path.clone().unwrap_or(settings.base_path),
            max_exchanges: self.max_exchanges.unwrap_or(settings.max_exchanges),
            max_exchanges_per_client: self
                .max_exchanges_per_client
                .unwrap_or(settings.max_exchanges_per_client),
            max_connections: self.max_connections.unwrap_or(settings.max_connections),
            max_connections_per_address: self
                .max_connections_per_address
                .unwrap_or(settings.max_connections_per_address),
            retry_after: self.retry_after.unwrap_or(settings.retry_after),
            handshake_timeout: self.handshake_timeout.unwrap_or(settings.handshake_timeout),
            header_timeout: self.header_timeout.unwrap_or(settings.header_timeout),
            body_timeout: self.body_timeout.unwrap_or(settings.body_timeout),
            ..settings
        }
    }
}

/// Where a secret is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretSource {
    /// `{"file": <path>}`: a file its owner alone may read.
    File(PathBuf),
    /// `{"variable": <name>}`: an environment variable of the process.
    Variable(String),
}

/// Where the secrets of a credential the server presents to others are kept (docs/adr/0150, D5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialConfiguration {
    /// `secret`: the token, the password, the field's value or the client's secret, by the
    /// credential's kind.
    pub secret: SecretSource,
    /// `refresh_token`: the refresh token an `oauth2-refresh` credential is first redeemed with,
    /// given for that kind alone.
    pub refresh_token: Option<SecretSource>,
}

/// The keys the machines' documents name, each by its id, beside those the key ring makes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeysConfiguration {
    /// `trust`: the signers of each trust set, in the order they are tried.
    pub trust: BTreeMap<String, Vec<(String, [u8; KEY_BYTES])>>,
    /// `signing`: Ed25519 seeds.
    pub signing: BTreeMap<String, SecretSource>,
    /// `symmetric`: ChaCha20/Poly1305 keys.
    pub symmetric: BTreeMap<String, SecretSource>,
    /// `mac`: HMAC-SHA-256 keys of any length.
    pub mac: BTreeMap<String, SecretSource>,
}

/// Why a configuration was not taken: where in the file, as a JSON pointer, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigurationError {
    pub pointer: String,
    pub reason: String,
}

impl fmt::Display for ConfigurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pointer.is_empty() {
            f.write_str(&self.reason)
        } else {
            write!(f, "`{}`: {}", self.pointer, self.reason)
        }
    }
}

impl std::error::Error for ConfigurationError {}

/// A value of the file and where it is.
struct At<'a> {
    pointer: String,
    value: &'a Value,
}

/// An object of the file, its members read by name until none is left.
struct Members<'a> {
    pointer: String,
    left: Vec<(&'a str, &'a Value)>,
}

/// `pointer` one member down (RFC 6901: `~` and `/` of a name are escaped).
fn under(pointer: &str, name: &str) -> String {
    format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"))
}

impl<'a> At<'a> {
    fn refuse<T>(&self, reason: impl Into<String>) -> Result<T, ConfigurationError> {
        Err(ConfigurationError {
            pointer: self.pointer.clone(),
            reason: reason.into(),
        })
    }

    /// The members of an object. No two have one name: [`json::parse`] refuses an object that
    /// repeats one.
    fn members(&self) -> Result<Members<'a>, ConfigurationError> {
        let Value::Object(members) = self.value else {
            return self.refuse("is not an object");
        };
        Ok(Members {
            pointer: self.pointer.clone(),
            left: members
                .iter()
                .map(|(name, value)| (name.as_str(), value))
                .collect(),
        })
    }

    /// Every member of an object whose names are the file's own.
    fn entries(&self) -> Result<Vec<(String, At<'a>)>, ConfigurationError> {
        let members = self.members()?;
        Ok(members
            .left
            .into_iter()
            .map(|(name, value)| {
                (
                    name.to_string(),
                    At {
                        pointer: under(&members.pointer, name),
                        value,
                    },
                )
            })
            .collect())
    }

    fn text(&self) -> Result<String, ConfigurationError> {
        match self.value {
            Value::Text(text) if !text.is_empty() => Ok(text.clone()),
            Value::Text(_) => self.refuse("is empty"),
            _ => self.refuse("is not a text"),
        }
    }

    /// A whole number, 0 among them.
    fn whole(&self) -> Result<u64, ConfigurationError> {
        let Value::Number(spelling) = self.value else {
            return self.refuse("is not a number");
        };
        spelling
            .parse::<u64>()
            .or_else(|_| self.refuse("is not a whole number"))
    }

    /// A count of at least 1.
    fn count(&self) -> Result<u64, ConfigurationError> {
        let Value::Number(spelling) = self.value else {
            return self.refuse("is not a number");
        };
        match spelling.parse::<u64>() {
            Ok(count) if count > 0 => Ok(count),
            _ => self.refuse("is not a whole number of at least 1"),
        }
    }

    fn size(&self) -> Result<usize, ConfigurationError> {
        usize::try_from(self.count()?)
            .or_else(|_| self.refuse("is larger than this machine counts"))
    }

    fn duration(&self) -> Result<Duration, ConfigurationError> {
        self.count().map(Duration::from_millis)
    }

    /// 32 bytes, as 64 hexadecimal digits.
    fn key(&self) -> Result<[u8; KEY_BYTES], ConfigurationError> {
        bytes_of_hex(&self.text()?)
            .and_then(|bytes| <[u8; KEY_BYTES]>::try_from(bytes).ok())
            .map_or_else(|| self.refuse("is not 64 hexadecimal digits"), Ok)
    }

    fn path(&self, directory: &Path) -> Result<PathBuf, ConfigurationError> {
        // An absolute path replaces the directory it is joined to.
        self.text().map(|text| directory.join(text))
    }

    /// The items of a list that is not empty.
    fn items(&self) -> Result<Vec<At<'a>>, ConfigurationError> {
        let Value::Array(items) = self.value else {
            return self.refuse("is not a list");
        };
        if items.is_empty() {
            return self.refuse("is empty");
        }
        Ok(items
            .iter()
            .enumerate()
            .map(|(place, value)| At {
                pointer: format!("{}/{place}", self.pointer),
                value,
            })
            .collect())
    }

    fn secret(&self, directory: &Path) -> Result<SecretSource, ConfigurationError> {
        let mut members = self.members()?;
        let source = match (members.take("file"), members.take("variable")) {
            (Some(file), None) => SecretSource::File(file.path(directory)?),
            (None, Some(variable)) => SecretSource::Variable(variable.text()?),
            _ => return self.refuse("names a secret by one of `file` and `variable`"),
        };
        members.end()?;
        Ok(source)
    }
}

impl<'a> Members<'a> {
    fn take(&mut self, name: &str) -> Option<At<'a>> {
        let at = self.left.iter().position(|(held, _)| *held == name)?;
        let (_, value) = self.left.remove(at);
        Some(At {
            pointer: under(&self.pointer, name),
            value,
        })
    }

    fn require(&mut self, name: &str) -> Result<At<'a>, ConfigurationError> {
        self.take(name).ok_or_else(|| ConfigurationError {
            pointer: self.pointer.clone(),
            reason: format!("the member `{name}` is missing"),
        })
    }

    /// Refuse what no one read: a member the declaration asks nothing of.
    fn end(self) -> Result<(), ConfigurationError> {
        match self.left.first() {
            None => Ok(()),
            Some((name, _)) => Err(ConfigurationError {
                pointer: under(&self.pointer, name),
                reason: "is no member this server reads".to_string(),
            }),
        }
    }
}

impl Configuration {
    /// The configuration `text` states for the server `declared`, its relative paths taken from
    /// `directory`, the one its file is in.
    pub fn read(
        text: &str,
        directory: &Path,
        declared: &Declaration,
    ) -> Result<Self, ConfigurationError> {
        let value = json::parse(text).map_err(|error| ConfigurationError {
            pointer: String::new(),
            reason: error.to_string(),
        })?;
        let mut root = At {
            pointer: String::new(),
            value: &value,
        }
        .members()?;
        let owner = root.require("owner")?.text()?;
        let store = root.require("store")?.path(directory)?;
        let key_encryption_key = declared
            .keyring
            .then(|| root.require("key_encryption_key")?.secret(directory))
            .transpose()?;
        let mut listeners = BTreeMap::new();
        if !declared.listeners.is_empty() {
            let mut stated = root.require("listeners")?.members()?;
            for listener in declared.listeners {
                let at = stated.require(listener.listen)?;
                listeners.insert(
                    listener.listen.to_string(),
                    listener_of(&at, listener, directory)?,
                );
            }
            stated.end()?;
        }
        let mut members = BTreeMap::new();
        if !declared.members.is_empty() {
            if let Some(at) = root.take("members") {
                let mut stated = at.members()?;
                for open in declared.members {
                    if let Some(at) = stated.take(open.machine) {
                        members.insert(open.machine.to_string(), members_of(&at, open)?);
                    }
                }
                stated.end()?;
            }
        }
        let identity = (!declared.people.is_empty())
            .then(|| identity_of(&root.require("identity")?, directory))
            .transpose()?;
        let mut settled = BTreeMap::new();
        let settles = declared.settles();
        if !settles.is_empty() {
            if let Some(at) = root.take("settled") {
                let mut stated = at.members()?;
                for name in settles {
                    if let Some(at) = stated.take(name) {
                        let mut change = at.members()?;
                        settled.insert(name.to_string(), change.require("replaces")?.text()?);
                        change.end()?;
                    }
                }
                stated.end()?;
            }
        }
        let metrics = root
            .take("metrics")
            .map(|at| -> Result<String, ConfigurationError> {
                let mut members = at.members()?;
                let address = members.require("address")?.text()?;
                members.end()?;
                Ok(address)
            })
            .transpose()?;
        let keys = match declared.keys.then(|| root.take("keys")).flatten() {
            Some(at) => keys_of(&at, directory)?,
            None => KeysConfiguration::default(),
        };
        let mut credentials = BTreeMap::new();
        if !declared.credentials.is_empty() {
            let mut stated = root.require("credentials")?.members()?;
            for credential in declared.credentials {
                let mut members = stated.require(credential.name)?.members()?;
                let refreshes = match credential.kind {
                    Presented::Refresh { .. } => true,
                    Presented::Bearer
                    | Presented::Basic { .. }
                    | Presented::Header { .. }
                    | Presented::ClientCredentials { .. } => false,
                };
                let kept = CredentialConfiguration {
                    secret: members.require("secret")?.secret(directory)?,
                    refresh_token: refreshes
                        .then(|| members.require("refresh_token")?.secret(directory))
                        .transpose()?,
                };
                members.end()?;
                credentials.insert(credential.name.to_string(), kept);
            }
            stated.end()?;
        }
        let mut seams = BTreeMap::new();
        if !declared.seams.is_empty() {
            if let Some(at) = root.take("seams") {
                let mut stated = at.members()?;
                for seam in declared.seams {
                    if let Some(at) = stated.take(seam) {
                        seams.insert((*seam).to_string(), at.value.clone());
                    }
                }
                stated.end()?;
            }
        }
        root.end()?;
        Ok(Self {
            owner,
            store,
            key_encryption_key,
            listeners,
            members,
            identity,
            settled,
            metrics,
            keys,
            credentials,
            seams,
        })
    }
}

fn members_of(
    at: &At<'_>,
    declared: &OpenMembers,
) -> Result<MembersConfiguration, ConfigurationError> {
    // A greater number is more than the program was built for, and than its deployment promises.
    let under = |at: &At<'_>, most: u64| {
        let stated = at.count()?;
        if stated > most {
            return at.refuse(format!(
                "is {stated}, and deploy.yaml states {most} for the instances of {}, which is the \
                 most",
                declared.machine
            ));
        }
        Ok(stated)
    };
    let mut members = at.members()?;
    let lease_ms = members
        .take("lease_ms")
        .map(|at| {
            let lease_ms = under(&at, declared.lease_ms)?;
            if lease_ms < declared.provisional_ms {
                return at.refuse(format!(
                    "is {lease_ms}, and a member no session kept yet is held for {} \
                     (`provisional_ms` of deploy.yaml), no longer than one a session kept",
                    declared.provisional_ms
                ));
            }
            Ok(lease_ms)
        })
        .transpose()?;
    let max_instances = members
        .take("max_instances")
        .map(|at| {
            let stated = under(&at, u64::from(declared.max_instances))?;
            u32::try_from(stated).or_else(|_| at.refuse("is larger than this machine counts"))
        })
        .transpose()?;
    members.end()?;
    Ok(MembersConfiguration {
        lease_ms,
        max_instances,
    })
}

fn identity_of(at: &At<'_>, directory: &Path) -> Result<IdentityConfiguration, ConfigurationError> {
    let mut members = at.members()?;
    let identity = IdentityConfiguration {
        issuer: members.require("issuer")?.text()?,
        client_id: members.require("client_id")?.text()?,
        client_secret: members.require("client_secret")?.secret(directory)?,
        redirect: members.require("redirect")?.text()?,
        signed_out: members.take("signed_out").map(|at| at.text()).transpose()?,
        max_age_s: members.require("max_age_s")?.whole()?,
        person_ttl_ms: members.require("person_ttl_ms")?.count()?,
        subject: members.require("subject")?.text()?,
        authorities: members
            .take("authorities")
            .map(|at| at.path(directory))
            .transpose()?,
        reaching: match members.take("reaching") {
            Some(at) => at.items()?.iter().map(At::text).collect::<Result<_, _>>()?,
            None => Vec::new(),
        },
    };
    members.end()?;
    Ok(identity)
}

fn listener_of(
    at: &At<'_>,
    declared: &Listener,
    directory: &Path,
) -> Result<ListenerConfiguration, ConfigurationError> {
    let mut members = at.members()?;
    let address = members.take("address").map(|at| at.text()).transpose()?;
    let certificate = members
        .take("certificate")
        .map(|at| -> Result<CertificateFiles, ConfigurationError> {
            let mut files = at.members()?;
            let found = CertificateFiles {
                chain: files.require("chain")?.path(directory)?,
                key: files.require("key")?.path(directory)?,
            };
            files.end()?;
            Ok(found)
        })
        .transpose()?;
    let (authenticator, key_pins) = match declared.accepts {
        Accepts::Https {
            authenticator,
            key_pins,
        } => (Some(authenticator), key_pins),
        Accepts::HttpApi => (None, None),
    };
    let https = authenticator.is_some();
    let mut keyed = |name: &str| -> Result<BTreeMap<String, [u8; KEY_BYTES]>, ConfigurationError> {
        members
            .require(name)?
            .entries()?
            .into_iter()
            .map(|(client, at)| Ok((client, at.key()?)))
            .collect()
    };
    let mutual = authenticator == Some(HttpsAuthenticator::Mtls);
    let certificates = if mutual {
        keyed("certificates")?
    } else {
        BTreeMap::new()
    };
    let registered_keys = if key_pins == Some(KeyPinning::Registered) {
        keyed("registered_keys")?
    } else {
        BTreeMap::new()
    };
    let client_authorities = mutual
        .then(|| members.require("client_authorities")?.path(directory))
        .transpose()?;
    if mutual && certificate.is_none() {
        return at.refuse(
            "states no `certificate`, without which no client presents one and `mtls` takes no one",
        );
    }
    let tokens = if https {
        Vec::new()
    } else {
        members
            .require("tokens")?
            .items()?
            .iter()
            .map(|at| at.secret(directory))
            .collect::<Result<_, _>>()?
    };
    // A bound of the other transport is taken by nobody, and so refused as any member is that this
    // server does not read.
    let mut size = |asked: bool, name: &str| {
        asked
            .then(|| members.take(name))
            .flatten()
            .map(|at| at.size())
            .transpose()
    };
    let (max_exchanges, max_exchanges_per_client, max_requests) = (
        size(https, "max_exchanges")?,
        size(https, "max_exchanges_per_client")?,
        size(!https, "max_requests")?,
    );
    let (max_connections, max_connections_per_address) = (
        size(true, "max_connections")?,
        size(true, "max_connections_per_address")?,
    );
    let mut lasting = |name: &str| members.take(name).map(|at| at.duration()).transpose();
    let (retry_after, handshake_timeout, header_timeout, body_timeout) = (
        lasting("retry_after_ms")?,
        lasting("handshake_timeout_ms")?,
        lasting("header_timeout_ms")?,
        lasting("body_timeout_ms")?,
    );
    let base_path = https
        .then(|| members.take("base_path"))
        .flatten()
        .map(|at| at.text())
        .transpose()?;
    members.end()?;
    Ok(ListenerConfiguration {
        address,
        certificate,
        client_authorities,
        certificates,
        registered_keys,
        tokens,
        bounds: ListenerBounds {
            base_path,
            max_exchanges,
            max_exchanges_per_client,
            max_requests,
            max_connections,
            max_connections_per_address,
            retry_after,
            handshake_timeout,
            header_timeout,
            body_timeout,
        },
    })
}

fn keys_of(at: &At<'_>, directory: &Path) -> Result<KeysConfiguration, ConfigurationError> {
    let mut members = at.members()?;
    let mut trust = BTreeMap::new();
    if let Some(sets) = members.take("trust") {
        for (set, at) in sets.entries()? {
            let Value::Array(signers) = at.value else {
                return at.refuse("is not a list of signers");
            };
            let mut trusted = Vec::with_capacity(signers.len());
            for (place, value) in signers.iter().enumerate() {
                let mut signer = At {
                    pointer: format!("{}/{place}", at.pointer),
                    value,
                }
                .members()?;
                trusted.push((
                    signer.require("id")?.text()?,
                    signer.require("public_key")?.key()?,
                ));
                signer.end()?;
            }
            trust.insert(set, trusted);
        }
    }
    let mut secrets = |name: &str| -> Result<BTreeMap<String, SecretSource>, ConfigurationError> {
        let Some(at) = members.take(name) else {
            return Ok(BTreeMap::new());
        };
        at.entries()?
            .into_iter()
            .map(|(id, at)| Ok((id, at.secret(directory)?)))
            .collect()
    };
    let (signing, symmetric, mac) = (secrets("signing")?, secrets("symmetric")?, secrets("mac")?);
    members.end()?;
    Ok(KeysConfiguration {
        trust,
        signing,
        symmetric,
        mac,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declaration::{Credential, TokenEndpoint};

    const PLAIN: Declaration = Declaration {
        name: "desk",
        lease_ttl_ms: 1_500,
        renew_every_ms: 500,
        sealed: false,
        keyring: false,
        stop_within_ms: 5_000,
        read_every_ms: None,
        listeners: &[Listener {
            listen: "127.0.0.1:8443",
            accepts: Accepts::Https {
                authenticator: HttpsAuthenticator::Install,
                key_pins: None,
            },
        }],
        people: &[],
        members: &[],
        settled: &[],
        destinations: None,
        exchanges: None,
        credentials: &[],
        audit: &[],
        blob_bytes: None,
        keys: false,
        seams: &[],
        seam_threads: None,
    };

    const DIGITS: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    fn read(text: &str, declared: &Declaration) -> Result<Configuration, ConfigurationError> {
        Configuration::read(text, Path::new("/etc/desk"), declared)
    }

    fn refused(text: &str, declared: &Declaration) -> (String, String) {
        let error = read(text, declared).expect_err(text);
        (error.pointer, error.reason)
    }

    /// A path of the file is taken from the directory the file is in, and an absolute one as it
    /// is; what is left out keeps the server's own bound.
    #[test]
    fn what_the_file_states_is_read_and_the_rest_is_the_servers() {
        let configuration = read(
            r#"{"owner": "a", "store": "sessions.db", "metrics": {"address": "127.0.0.1:9100"},
                "listeners": {"127.0.0.1:8443": {"address": "127.0.0.1:0",
                    "certificate": {"chain": "chain.pem", "key": "/run/key.pem"},
                    "max_connections": 7, "retry_after_ms": 1500}}}"#,
            &PLAIN,
        )
        .expect("a whole configuration");
        assert_eq!(configuration.store, Path::new("/etc/desk/sessions.db"));
        assert_eq!(configuration.metrics.as_deref(), Some("127.0.0.1:9100"));
        let listener = &configuration.listeners["127.0.0.1:8443"];
        assert_eq!(
            listener.certificate,
            Some(CertificateFiles {
                chain: PathBuf::from("/etc/desk/chain.pem"),
                key: PathBuf::from("/run/key.pem"),
            })
        );
        let settings = listener.bounds.over(ServerSettings::default());
        assert_eq!(settings.max_connections, 7);
        assert_eq!(settings.retry_after, Duration::from_millis(1_500));
        assert_eq!(
            settings.max_exchanges,
            ServerSettings::default().max_exchanges
        );
    }

    /// Red if a member nobody reads is passed over: an operator who misspells a bound would run on
    /// the default and be told nothing.
    #[test]
    fn a_member_the_server_does_not_read_is_refused_by_its_place() {
        let whole = |extra: &str| {
            format!(
                r#"{{"owner": "a", "store": "s", "listeners": {{"127.0.0.1:8443": {{{extra}}}}}}}"#
            )
        };
        assert_eq!(
            refused(&whole(r#""max_conections": 7"#), &PLAIN).0,
            "/listeners/127.0.0.1:8443/max_conections"
        );
        // Each is a member of a server whose declaration asks for it, and of no other.
        for (member, pointer) in [
            (
                r#""key_encryption_key": {"file": "k"}"#,
                "/key_encryption_key",
            ),
            (r#""keys": {}"#, "/keys"),
            (r#""credentials": {}"#, "/credentials"),
            (r#""identity": {}"#, "/identity"),
            (r#""settled": {}"#, "/settled"),
            (r#""seams": {}"#, "/seams"),
        ] {
            let text = format!(
                r#"{{"owner": "a", "store": "s", "listeners": {{"127.0.0.1:8443": {{}}}}, {member}}}"#
            );
            assert_eq!(refused(&text, &PLAIN).0, pointer);
        }
        assert_eq!(
            refused(&whole(r#""registered_keys": {}"#), &PLAIN).0,
            "/listeners/127.0.0.1:8443/registered_keys"
        );
    }

    #[test]
    fn a_member_the_declaration_asks_for_is_required() {
        let (pointer, reason) = refused(r#"{"store": "s"}"#, &PLAIN);
        assert_eq!(pointer, "");
        assert!(reason.contains("`owner`"), "{reason}");
        let (pointer, reason) = refused(r#"{"owner": "a", "store": "s", "listeners": {}}"#, &PLAIN);
        assert_eq!(pointer, "/listeners");
        assert!(reason.contains("127.0.0.1:8443"), "{reason}");
        let sealed = Declaration {
            keyring: true,
            sealed: true,
            ..PLAIN
        };
        let (_, reason) = refused(r#"{"owner": "a", "store": "s"}"#, &sealed);
        assert!(reason.contains("`key_encryption_key`"), "{reason}");
    }

    /// A key is 64 hexadecimal digits, a secret is named and never written, a count is above zero,
    /// and one name states one value.
    #[test]
    fn a_value_of_the_wrong_kind_is_refused_where_it_stands() {
        let registered = Declaration {
            keyring: true,
            keys: true,
            listeners: &[Listener {
                listen: "l",
                accepts: Accepts::Https {
                    authenticator: HttpsAuthenticator::Key,
                    key_pins: Some(KeyPinning::Registered),
                },
            }],
            ..PLAIN
        };
        let text = |key: &str, secret: &str, bound: &str| {
            format!(
                r#"{{"owner": "a", "store": "s", "key_encryption_key": {secret},
                    "listeners": {{"l": {{"registered_keys": {{"phone": "{key}"}}, "max_exchanges": {bound}}}}}}}"#
            )
        };
        let whole = text(DIGITS, r#"{"variable": "KEK"}"#, "3");
        let configuration = read(&whole, &registered).expect("a whole configuration");
        assert_eq!(
            configuration.key_encryption_key,
            Some(SecretSource::Variable("KEK".to_string()))
        );
        assert_eq!(
            configuration.listeners["l"].registered_keys["phone"][31],
            0x1f
        );
        for (refusing, pointer) in [
            (
                text("00ff", r#"{"variable": "KEK"}"#, "3"),
                "/listeners/l/registered_keys/phone",
            ),
            (text(DIGITS, r#""0123""#, "3"), "/key_encryption_key"),
            (
                text(DIGITS, r#"{"variable": "K", "file": "k"}"#, "3"),
                "/key_encryption_key",
            ),
            (
                text(DIGITS, r#"{"variable": "KEK"}"#, "0"),
                "/listeners/l/max_exchanges",
            ),
        ] {
            assert_eq!(refused(&refusing, &registered).0, pointer, "{refusing}");
        }
        let (_, reason) = refused(r#"{"owner": "a", "owner": "b"}"#, &PLAIN);
        assert!(reason.contains("\"owner\" appears twice"), "{reason}");
    }

    /// Under `mtls` a client is taken with the certificate the file states for it, issued by an
    /// authority the file names, and only a server that presents a certificate asks for one.
    #[test]
    fn a_client_known_by_its_certificate_needs_all_three_files() {
        let mutual = Declaration {
            listeners: &[Listener {
                listen: "l",
                accepts: Accepts::Https {
                    authenticator: HttpsAuthenticator::Mtls,
                    key_pins: None,
                },
            }],
            ..PLAIN
        };
        let text = |listener: &str| {
            format!(r#"{{"owner": "a", "store": "s", "listeners": {{"l": {{{listener}}}}}}}"#)
        };
        let presented = r#""certificate": {"chain": "c", "key": "k"}"#;
        let known = format!(r#""certificates": {{"phone": "{DIGITS}"}}"#);
        let whole = text(&format!(
            r#"{presented}, {known}, "client_authorities": "ca.pem""#
        ));
        let configuration = read(&whole, &mutual).expect("a whole configuration");
        assert_eq!(
            configuration.listeners["l"].client_authorities.as_deref(),
            Some(Path::new("/etc/desk/ca.pem"))
        );
        for part in [
            format!(r#"{presented}, {known}"#),
            format!(r#"{presented}, "client_authorities": "ca.pem""#),
            format!(r#"{known}, "client_authorities": "ca.pem""#),
        ] {
            assert_eq!(refused(&text(&part), &mutual).0, "/listeners/l", "{part}");
        }
    }

    /// The client of an `http_api` address proves itself by a token kept where the file says, one
    /// of several while the client is changed over from one to the next. Red if an address may be
    /// opened to nobody's token, or if a bound of the other transport is passed over.
    #[test]
    fn an_api_is_opened_to_the_tokens_the_file_places() {
        let api = Declaration {
            listeners: &[Listener {
                listen: "l",
                accepts: Accepts::HttpApi,
            }],
            ..PLAIN
        };
        let text = |listener: &str| {
            format!(r#"{{"owner": "a", "store": "s", "listeners": {{"l": {{{listener}}}}}}}"#)
        };
        let configuration = read(
            &text(
                r#""tokens": [{"file": "old.token"}, {"variable": "NEW_TOKEN"}],
                   "max_requests": 7, "body_timeout_ms": 900"#,
            ),
            &api,
        )
        .expect("a whole configuration");
        let listener = &configuration.listeners["l"];
        assert_eq!(
            listener.tokens,
            [
                SecretSource::File(PathBuf::from("/etc/desk/old.token")),
                SecretSource::Variable("NEW_TOKEN".to_string()),
            ]
        );
        let room = sce_rust_mesh::peers::HttpRequestBounds {
            method: 7,
            segments: 3,
            segment: 12,
            parameters: 2,
            parameter_name: 10,
            parameter: 24,
            tags: 2,
            tag: 8,
            media_type: 24,
            body_nodes: 8,
            body_name: 8,
            body_text: 16,
        };
        let own = DoorSettings::new("requester", "/v2", room);
        let settings = listener.bounds.over_door(own.clone());
        assert_eq!(
            settings,
            DoorSettings {
                max_requests: 7,
                body_timeout: Duration::from_millis(900),
                ..own
            }
        );
        let one = r#""tokens": [{"variable": "T"}]"#;
        for (listener, pointer) in [
            ("".to_string(), "/listeners/l"),
            (r#""tokens": []"#.to_string(), "/listeners/l/tokens"),
            (r#""tokens": ["abc"]"#.to_string(), "/listeners/l/tokens/0"),
            (
                format!(r#"{one}, "max_exchanges": 7"#),
                "/listeners/l/max_exchanges",
            ),
            (
                format!(r#"{one}, "base_path": "/x""#),
                "/listeners/l/base_path",
            ),
        ] {
            assert_eq!(refused(&text(&listener), &api).0, pointer, "{listener}");
        }
        let https = r#"{"owner": "a", "store": "s", "listeners": {"127.0.0.1:8443": {MEMBER}}}"#;
        for (member, pointer) in [
            (one, "/listeners/127.0.0.1:8443/tokens"),
            (
                r#""max_requests": 7"#,
                "/listeners/127.0.0.1:8443/max_requests",
            ),
        ] {
            assert_eq!(refused(&https.replace("MEMBER", member), &PLAIN).0, pointer);
        }
    }

    /// The secrets of a credential are named by where they are kept, a refresh token for the kind
    /// that redeems one and no other. Red if one may be written as its value, or if the refusal of
    /// such a file repeats it: what a start refuses is written where the process logs.
    #[test]
    fn a_credential_names_where_its_secrets_are_and_never_holds_one() {
        const CREDENTIALS: &[Credential] = &[
            Credential {
                name: "board",
                kind: Presented::Bearer,
                origins: &["https://board.example"],
            },
            Credential {
                name: "tracker",
                kind: Presented::Refresh {
                    endpoint: TokenEndpoint {
                        url: "https://auth.example/token",
                        client_id: "desk",
                        refresh_before_s: 60,
                    },
                },
                origins: &["https://tracker.example"],
            },
        ];
        let presenting = Declaration {
            listeners: &[],
            credentials: CREDENTIALS,
            ..PLAIN
        };
        let text = |board: &str, tracker: &str| {
            format!(
                r#"{{"owner": "a", "store": "s",
                     "credentials": {{"board": {board}, "tracker": {tracker}}}}}"#
            )
        };
        let bearer = r#"{"secret": {"file": "board.token"}}"#;
        let refresh = r#"{"secret": {"variable": "CLIENT"}, "refresh_token": {"file": "grant"}}"#;
        let configuration = read(&text(bearer, refresh), &presenting).expect("a configuration");
        assert_eq!(
            configuration.credentials["board"],
            CredentialConfiguration {
                secret: SecretSource::File(PathBuf::from("/etc/desk/board.token")),
                refresh_token: None,
            }
        );
        assert_eq!(
            configuration.credentials["tracker"],
            CredentialConfiguration {
                secret: SecretSource::Variable("CLIENT".to_string()),
                refresh_token: Some(SecretSource::File(PathBuf::from("/etc/desk/grant"))),
            }
        );

        let (board, tracker) = ("/credentials/board", "/credentials/tracker");
        for (board_given, tracker_given, pointer) in [
            (r#""hunter2""#, refresh, board.to_string()),
            (
                r#"{"secret": "hunter2"}"#,
                refresh,
                format!("{board}/secret"),
            ),
            (
                r#"{"secret": {"value": "hunter2"}}"#,
                refresh,
                format!("{board}/secret"),
            ),
            (
                r#"{"secret": {"file": "f"}, "token": "hunter2"}"#,
                refresh,
                format!("{board}/token"),
            ),
            (
                r#"{"secret": {"file": "f"}, "refresh_token": {"file": "g"}}"#,
                refresh,
                format!("{board}/refresh_token"),
            ),
            (bearer, bearer, tracker.to_string()),
            (
                bearer,
                r#"{"secret": {"file": "f"}, "refresh_token": "hunter2"}"#,
                format!("{tracker}/refresh_token"),
            ),
        ] {
            let given = text(board_given, tracker_given);
            let (at, reason) = refused(&given, &presenting);
            assert_eq!(at, pointer, "{given}");
            assert!(!reason.contains("hunter2"), "{reason}");
        }
        assert_eq!(
            refused(r#"{"owner": "a", "store": "s"}"#, &presenting).0,
            ""
        );
    }

    /// docs/adr/0117, point 10 of the amendment of 2026-12-27: the operator of one server states a
    /// shorter lease or fewer members than deploy.yaml, and no more than it. Red if a greater number
    /// is taken, if a refusal leaves out the number it is measured by, or if what is left out is
    /// anything but the deployment's.
    #[test]
    fn a_server_states_less_of_its_members_than_its_deployment_and_never_more() {
        const OPEN: Declaration = Declaration {
            members: &[OpenMembers {
                machine: "phone",
                lease_ms: 60_000,
                provisional_ms: 1_000,
                max_instances: 100,
            }],
            listeners: &[],
            ..PLAIN
        };
        let text =
            |members: &str| format!(r#"{{"owner": "a", "store": "s", "members": {members}}}"#);
        let stated = |members: &str| read(&text(members), &OPEN).expect(members).members;
        assert_eq!(stated("{}"), BTreeMap::new());
        for (member, lease_ms, max_instances) in [
            ("{}", None, None),
            (r#"{"lease_ms": 1000}"#, Some(1_000), None),
            (
                r#"{"lease_ms": 60000, "max_instances": 100}"#,
                Some(60_000),
                Some(100),
            ),
            (r#"{"max_instances": 1}"#, None, Some(1)),
        ] {
            assert_eq!(
                stated(&format!(r#"{{"phone": {member}}}"#)),
                BTreeMap::from([(
                    "phone".to_string(),
                    MembersConfiguration {
                        lease_ms,
                        max_instances,
                    }
                )]),
                "{member}"
            );
        }
        for (member, pointer, says) in [
            (
                r#"{"lease_ms": 60001}"#,
                "/lease_ms",
                &["60001", "60000"][..],
            ),
            (r#"{"lease_ms": 999}"#, "/lease_ms", &["999", "1000"]),
            (
                r#"{"max_instances": 101}"#,
                "/max_instances",
                &["101", "100"],
            ),
            (r#"{"max_instances": 0}"#, "/max_instances", &[]),
            (r#"{"provisional_ms": 1}"#, "/provisional_ms", &[]),
        ] {
            let (at, reason) = refused(&text(&format!(r#"{{"phone": {member}}}"#)), &OPEN);
            assert_eq!(at, format!("/members/phone{pointer}"), "{member}");
            for says in says {
                assert!(reason.contains(says), "{member}: {reason}");
            }
        }
        assert_eq!(refused(&text(r#"{"desk": {}}"#), &OPEN).0, "/members/desk");
        assert_eq!(
            refused(
                &text("{}"),
                &Declaration {
                    listeners: &[],
                    ..PLAIN
                }
            )
            .0,
            "/members",
            "a server bound to no open machine reads none"
        );
    }

    /// docs/adr/0116, the amendment of 2026-12-27: a server proved the persons of an open machine is
    /// told of its identity provider whole, none of it by a default, and of the two things a
    /// provider of the operator's own network needs where they are wished. Red if a member that is
    /// left out is answered by a value of the server's.
    #[test]
    fn a_server_that_is_proved_persons_names_their_provider() {
        const PROVED: Declaration = Declaration {
            people: &[crate::declaration::People {
                machine: "phone",
                login_ms: 300_000,
                proof: crate::declaration::PersonProof::Required,
            }],
            listeners: &[],
            ..PLAIN
        };
        let stated = [
            ("issuer", r#""https://id.example/a""#),
            ("client_id", r#""desk""#),
            ("client_secret", r#"{"file": "client.secret"}"#),
            ("redirect", r#""https://desk.example/in""#),
            ("max_age_s", "3600"),
            ("person_ttl_ms", "28800000"),
            ("subject", r#""oid""#),
        ];
        let text = |members: &[(&str, &str)]| {
            let members: Vec<String> = members
                .iter()
                .map(|(name, value)| format!(r#""{name}": {value}"#))
                .collect();
            format!(
                r#"{{"owner": "a", "store": "s", "identity": {{{}}}}}"#,
                members.join(", ")
            )
        };
        let least = IdentityConfiguration {
            issuer: "https://id.example/a".to_string(),
            client_id: "desk".to_string(),
            client_secret: SecretSource::File(PathBuf::from("/etc/desk/client.secret")),
            redirect: "https://desk.example/in".to_string(),
            signed_out: None,
            max_age_s: 3_600,
            person_ttl_ms: 28_800_000,
            subject: "oid".to_string(),
            authorities: None,
            reaching: Vec::new(),
        };
        let configuration = read(&text(&stated), &PROVED).expect("a whole configuration");
        assert_eq!(configuration.identity, Some(least.clone()));
        // The age alone may be none at all: everyone is asked anew.
        for (member, taken) in [("max_age_s", true), ("person_ttl_ms", false)] {
            let nought: Vec<(&str, &str)> = stated
                .iter()
                .map(|(name, value)| (*name, if *name == member { "0" } else { value }))
                .collect();
            let read = read(&text(&nought), &PROVED);
            assert_eq!(read.is_ok(), taken, "{member}");
            if let Ok(configuration) = read {
                let identity = configuration.identity.expect("a provider");
                assert_eq!(identity.max_age_s, 0);
            }
        }
        let mut own = stated.to_vec();
        own.push(("authorities", r#""ca.pem""#));
        own.push(("signed_out", r#""https://desk.example/out""#));
        own.push(("reaching", r#"["10.0.0.0/8"]"#));
        let configuration = read(&text(&own), &PROVED).expect("a whole configuration");
        assert_eq!(
            configuration.identity,
            Some(IdentityConfiguration {
                authorities: Some(PathBuf::from("/etc/desk/ca.pem")),
                signed_out: Some("https://desk.example/out".to_string()),
                reaching: vec!["10.0.0.0/8".to_string()],
                ..least
            })
        );
        for (place, (name, _)) in stated.iter().enumerate() {
            let mut left = stated.to_vec();
            left.remove(place);
            let (pointer, reason) = refused(&text(&left), &PROVED);
            assert_eq!(pointer, "/identity");
            assert!(reason.contains(&format!("`{name}`")), "{reason}");
        }
        let (_, reason) = refused(r#"{"owner": "a", "store": "s"}"#, &PROVED);
        assert!(reason.contains("`identity`"), "{reason}");
    }

    /// docs/adr/0116, the amendment of 2026-12-27: an operator changes a value the store holds by the
    /// one it replaces, under a name the server settles and no other. Red if a change of a value no
    /// one settles is passed over, whose operator would believe it made.
    #[test]
    fn a_settled_value_is_changed_by_the_one_it_replaces() {
        const SETTLED: Declaration = Declaration {
            settled: &[crate::declaration::SettledValue {
                name: "scim.subject",
                machine: "provider",
                value: "subject",
            }],
            listeners: &[],
            ..PLAIN
        };
        let text =
            |settled: &str| format!(r#"{{"owner": "a", "store": "s", "settled": {settled}}}"#);
        let configuration = read(
            &text(r#"{"scim.subject": {"replaces": "user_name"}}"#),
            &SETTLED,
        )
        .expect("a whole configuration");
        assert_eq!(
            configuration.settled,
            BTreeMap::from([("scim.subject".to_string(), "user_name".to_string())])
        );
        let configuration = read(r#"{"owner": "a", "store": "s"}"#, &SETTLED).expect("no change");
        assert!(configuration.settled.is_empty());
        for (settled, pointer) in [
            (
                r#"{"identity.issuer": {"replaces": "a"}}"#,
                "/settled/identity.issuer",
            ),
            (r#"{"scim.subject": {}}"#, "/settled/scim.subject"),
            (
                r#"{"scim.subject": {"replaces": "a", "with": "b"}}"#,
                "/settled/scim.subject/with",
            ),
            (
                r#"{"scim.subject": {"replaces": 1}}"#,
                "/settled/scim.subject/replaces",
            ),
        ] {
            assert_eq!(refused(&text(settled), &SETTLED).0, pointer, "{settled}");
        }
        let proved = Declaration {
            settled: &[],
            people: &[crate::declaration::People {
                machine: "phone",
                login_ms: 1,
                proof: crate::declaration::PersonProof::Accepted,
            }],
            ..SETTLED
        };
        assert_eq!(
            proved.settles().into_iter().collect::<Vec<_>>(),
            ["identity.issuer", "identity.subject"]
        );
    }

    /// The keys a document names: a trust set's signers in their order, and each secret key by
    /// where it is kept.
    #[test]
    fn the_keys_of_the_documents_are_read_by_their_ids() {
        let keyed = Declaration {
            keys: true,
            listeners: &[],
            ..PLAIN
        };
        let configuration = read(
            &format!(
                r#"{{"owner": "a", "store": "s", "keys": {{
                    "trust": {{"devices": [{{"id": "k1", "public_key": "{DIGITS}"}}]}},
                    "symmetric": {{"vault": {{"file": "vault.key"}}}}}}}}"#
            ),
            &keyed,
        )
        .expect("a whole configuration");
        assert_eq!(configuration.keys.trust["devices"][0].0, "k1");
        assert_eq!(
            configuration.keys.symmetric["vault"],
            SecretSource::File(PathBuf::from("/etc/desk/vault.key"))
        );
        assert!(configuration.keys.signing.is_empty());
    }
}
