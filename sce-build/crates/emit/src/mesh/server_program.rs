// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server program a deployment declares (docs/adr/0238, D1): a device's `servers:`, each a
//! process that serves keyed pools of the device, and the composition root
//! `orchestrate --deploy <deploy.yaml> --server <name>` writes for one.
//!
//! ```yaml
//! topology:
//!   host:
//!     machines: { orders: { ... }, stock: { ... } }
//!     servers:
//!       desk:
//!         machines: [orders, stock]                   # each a keyed pool of the device
//!         lease: { ttl_ms: 15000, renew_every_ms: 5000 }
//!         store: sealed                               # or `clear`
//!         stop_within_ms: 20000
//!         read_every_ms: 250                          # a machine follows a journal, or is bound
//!                                                     # over the store
//!         key_pins: first_use                         # a binding is under the `key` authenticator
//!         destinations: [{ url: "https://api.example" }]        # or `public_internet`
//!         exchanges: { idempotency_window_ms: 86400000, jitter_pct: 20 }
//!         credentials: { api: { kind: bearer, origins: ["https://api.example"] } }
//!         audit: { access: { checkpoint_every: 100, retain_days: 365, personal: pseudonymised } }
//!         blob_bytes: 67108864                        # an operation of a machine makes blobs
//!         seams: { tracker: { body: "my_parts::Pull", world: "my_parts::Source" } }
//!         seam_threads: 4                             # a call of a seam waits
//! ```
//!
//! A value is a key of the declaration when every run of the deployment shares it, when the
//! processes of one store must agree on it, or when the build reads it. A value that belongs to
//! the one place a process runs in (the store's file, a certificate, where a secret is kept) is
//! none: the program reads it once at start from a configuration file, whose JSON Schema is
//! written beside the root ([`config_schema`]).
//!
//! Nothing here has a default. A key that is needed only beside another part of the deployment is
//! refused where that part is absent, so what is written is what the program does. What the
//! deployment alone decides is judged where it is read ([`validate`]); what a machine's document
//! asks of its server is judged where the root is generated ([`Declared::generate`]): a key the
//! declaration must write for it by `mesh/deploy-invalid-server`, and what no generated server does
//! by `mesh/codegen-server-unsupported`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::forge::seam_call::HostSeam;
use crate::forge::standard_host;
use crate::generator::{GeneratedOutput, Language};
use crate::mesh::deploy::{
    BindingConfig, DeployConfig, DeviceConfig, MachineConfig, MembersConfig, PersonConfig,
    PersonProof, PlatformClass, MAX_MESH_MILLIS,
};
use crate::mesh::error::{CodegenError, DeployError, InvalidServerPayload, MeshError};
use crate::mesh::http_api;
use crate::mesh::principal::{proof_of_person, DEFAULT_AUTHENTICATOR};
use crate::mesh::target::TargetId;
use crate::model::{Invoke, SCXMLModel};

/// The word of `destinations:` that admits every host of the public internet.
const PUBLIC_INTERNET: &str = "public_internet";

/// The authenticators that prove a name by the pin the server's credential store keeps of it
/// (SCE_MESH.md section 22.5): an installation digest, or a key.
const PINNING_AUTHENTICATORS: [&str; 2] = ["install", "key"];

/// One entry of a device's `servers:`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerProgramConfig {
    /// The machines the program serves, each a keyed pool (`sessions:`) of the device.
    pub machines: Vec<String>,
    /// How a process holds a session (docs/adr/0107, D4).
    pub lease: LeaseConfig,
    /// Whether the store seals what it keeps (docs/adr/0109, D6).
    pub store: StoreForm,
    /// How long an orderly stop may take.
    pub stop_within_ms: u64,
    /// How long a followed journal or a queue of the store may go unread: another process of the
    /// store that writes to one tells this one nothing. Written exactly when a machine follows a
    /// journal or is bound over the store.
    #[serde(default)]
    pub read_every_ms: Option<u64>,
    /// How the `key` authenticator learns a client's key. Written exactly when an address the
    /// machines accept is under it.
    #[serde(default)]
    pub key_pins: Option<KeyPins>,
    /// Where the HTTP requests of the machines may go (docs/adr/0109, D4). Written exactly when a
    /// machine makes one.
    #[serde(default)]
    pub destinations: Option<Destinations>,
    /// What the servers the machines' exchanges reach keep (docs/adr/0150, D6). Written exactly
    /// when a machine starts `sce-host-http-exchange`.
    #[serde(default)]
    pub exchanges: Option<ExchangesConfig>,
    /// What those exchanges present to the servers they reach, by the name a request names it by
    /// (docs/adr/0150, D5). A secret of one is no key of a deployment: the configuration says where
    /// it is kept.
    #[serde(default)]
    pub credentials: BTreeMap<String, CredentialConfig>,
    /// The streams of the audit log (docs/adr/0109, D14). Written exactly when a machine appends.
    #[serde(default)]
    pub audit: Option<BTreeMap<String, AuditStreamConfig>>,
    /// The most bytes the blobs of one session may have together (docs/adr/0150, D2), each counted
    /// once: an operation of the host that would pass it makes none. Written exactly when a machine
    /// starts one that makes blobs.
    #[serde(default)]
    pub blob_bytes: Option<u64>,
    /// The body and the world of each seam the machines import, by the name of the seam's
    /// document.
    #[serde(default)]
    pub seams: BTreeMap<String, SeamPartsConfig>,
    /// How many calls of seams that wait run at once. Written exactly when a machine makes one.
    #[serde(default)]
    pub seam_threads: Option<u32>,
}

/// `lease:` of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaseConfig {
    /// How long a lease lasts unless it is renewed: how long a session of a process that died
    /// waits for another.
    pub ttl_ms: u64,
    /// How long after its last renewal a lease is renewed, below `ttl_ms`.
    pub renew_every_ms: u64,
}

/// `store:` of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoreForm {
    /// What the sessions hold is written as it is.
    Clear,
    /// Every value is sealed under a key of the store's own ring.
    Sealed,
}

/// `key_pins:` of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPins {
    /// A name is pinned to the key that signed its first exchange.
    FirstUse,
    /// A name is taken only under the key the configuration registers for it.
    Registered,
}

/// `exchanges:` of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangesConfig {
    pub idempotency_window_ms: u64,
    pub jitter_pct: u8,
}

/// One credential of `credentials:`: its kind, the servers it is presented to, and what its kind
/// asks the deployment for beside its secret.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CredentialConfig {
    pub kind: CredentialKind,
    /// `https://<host>[:<port>]` of each server it is presented to: it is sent to no other.
    pub origins: Vec<String>,
    /// Of `basic`: the user, whose password is the secret.
    #[serde(default)]
    pub user: Option<String>,
    /// Of `header`: the field, whose value is the secret.
    #[serde(default)]
    pub field: Option<String>,
    /// Of the two kinds that obtain an access token.
    #[serde(default)]
    pub endpoint: Option<TokenEndpointConfig>,
    /// Of `oauth2-client-credentials`, where the endpoint asks for one.
    #[serde(default)]
    pub scope: Option<String>,
    /// Of `oauth2-client-credentials`: the resource the token is for (RFC 8707).
    #[serde(default)]
    pub resource: Option<String>,
}

/// The kinds of credential, a closed set (docs/adr/0150, D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum CredentialKind {
    #[serde(rename = "bearer")]
    Bearer,
    #[serde(rename = "basic")]
    Basic,
    #[serde(rename = "header")]
    Header,
    #[serde(rename = "oauth2-client-credentials")]
    ClientCredentials,
    #[serde(rename = "oauth2-refresh")]
    Refresh,
}

/// The token endpoint of a credential (RFC 6749, section 3.2).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TokenEndpointConfig {
    pub url: String,
    pub client_id: String,
    /// The access token is obtained again once less than this many seconds of it remain.
    pub refresh_before_s: u32,
}

/// One stream of `audit:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditStreamConfig {
    /// A signed checkpoint every this many rows; 0 signs only at a stop.
    pub checkpoint_every: u64,
    pub retain_days: u32,
    pub personal: PersonalForm,
}

/// How a stream of the audit log writes a value marked personal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonalForm {
    Pseudonymised,
    Clear,
}

/// What a server calls a seam with: two Rust types, each by its path from the generated root.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeamPartsConfig {
    /// The body, which starts at its `Default`: a body holds no value of the deployment.
    pub body: String,
    /// The world below it, opened from the configuration (`sce_rust_server::SeamWorld`, or
    /// `ExchangingWorld` with `exchanges`).
    pub world: String,
    /// Whether the world makes outbound exchanges for the calls that wait (docs/adr/0243, step 7):
    /// it is then given the reference host's for each session, and no other world has a way to one.
    #[serde(default)]
    pub exchanges: bool,
}

/// `destinations:` of a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destinations {
    PublicInternet,
    Only(Vec<DestinationConfig>),
}

/// One destination a machine's requests may go to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DestinationConfig {
    /// `https://<host>[:<port>]`, or `http://`; the host a name, `*.` before a name for every
    /// name below it, or an address.
    pub url: String,
    /// The special-purpose networks it may reach, each a CIDR block.
    #[serde(default)]
    pub reaching: Vec<String>,
}

impl<'de> Deserialize<'de> for Destinations {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reading;
        impl<'de> serde::de::Visitor<'de> for Reading {
            type Value = Destinations;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("`public_internet`, or a list of the destinations a request may go to")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Destinations, E> {
                if text == PUBLIC_INTERNET {
                    Ok(Destinations::PublicInternet)
                } else {
                    Err(E::invalid_value(serde::de::Unexpected::Str(text), &self))
                }
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Destinations, A::Error> {
                let mut listed = Vec::new();
                while let Some(destination) = seq.next_element()? {
                    listed.push(destination);
                }
                Ok(Destinations::Only(listed))
            }
        }
        deserializer.deserialize_any(Reading)
    }
}

/// A server a request goes to: its scheme, its host and its port (RFC 6454).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Origin<'a> {
    scheme: &'static str,
    host: &'a str,
    port: u16,
}

impl<'a> Origin<'a> {
    /// The origin `url` is, with no path, or why it is none. A user's part of one may hold a
    /// password, so a refusal of it does not repeat the text.
    fn of(url: &'a str) -> Result<Self, String> {
        if url.contains('@') {
            return Err(
                "a URL of it holds a user (`user@host`), and a server is named by a scheme, a host \
                 and a port"
                    .to_string(),
            );
        }
        let (scheme, rest, default_port) = if let Some(rest) = url.strip_prefix("https://") {
            ("https", rest, 443)
        } else if let Some(rest) = url.strip_prefix("http://") {
            ("http", rest, 80)
        } else {
            return Err(format!("'{url}' begins with neither https:// nor http://"));
        };
        // An address of IPv6 is written in brackets (RFC 3986, section 3.2.2), and a colon after
        // them, or the one colon of any other host, begins the port.
        let (host, port) = match rest.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
            Some((address, after)) => (address, after),
            None => rest.split_at(rest.find(':').unwrap_or(rest.len())),
        };
        let port = match port.strip_prefix(':') {
            Some(port) => port.parse().ok().filter(|port| *port > 0),
            None => port.is_empty().then_some(default_port),
        };
        match port {
            Some(port)
                if !host.is_empty()
                    && !host.contains(['/', '?', '#'])
                    && !host.contains(char::is_whitespace) =>
            {
                Ok(Self { scheme, host, port })
            }
            _ => Err(format!(
                "'{url}' is not a scheme, a host and a port: a path or a query is no part of a \
                 server's name"
            )),
        }
    }

    /// The host as two are compared: an address by its value, a name in lower case and without a
    /// final dot (`sce_rust_host_features::destination`).
    fn compared(host: &str) -> String {
        match host.parse::<std::net::IpAddr>() {
            Ok(address) => address.to_string(),
            Err(_) => host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase(),
        }
    }
}

impl DestinationConfig {
    /// Whether a request to `to` goes to this destination.
    fn admits(&self, to: Origin<'_>) -> bool {
        let Ok(own) = Origin::of(&self.url) else {
            return false;
        };
        let host = Origin::compared(to.host);
        let named = match own.host.strip_prefix("*.") {
            Some(parent) => host
                .strip_suffix(&Origin::compared(parent))
                .and_then(|label| label.strip_suffix('.'))
                .is_some_and(|label| !label.is_empty()),
            None => host == Origin::compared(own.host),
        };
        named && own.scheme == to.scheme && own.port == to.port
    }
}

impl Destinations {
    /// Whether a request to `to` may go out by them. Which addresses a name of the public internet
    /// resolves to is judged when the request is made.
    fn admit(&self, to: Origin<'_>) -> bool {
        match self {
            Destinations::PublicInternet => to.scheme == "https",
            Destinations::Only(listed) => listed.iter().any(|destination| destination.admits(to)),
        }
    }
}

/// The longest name of a credential: the bound of an exchange's `credential`
/// (docs/SCE_HOST_FEATURES.md, section 5).
const CREDENTIAL_NAME_MAX: usize = 64;

/// The header fields no credential writes by its own: the host writes the first for the kinds that
/// present one there (docs/adr/0150, D5).
const FIELDS_OF_THE_HOST: [&str; 3] = ["authorization", "proxy-authorization", "cookie"];

/// What a credential is, as the root states it: its kind with what the kind asks the deployment
/// for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "form")]
enum CredentialForm<'a> {
    Bearer,
    Basic {
        user: &'a str,
    },
    Header {
        field: &'a str,
    },
    ClientCredentials {
        endpoint: &'a TokenEndpointConfig,
        scope: Option<&'a str>,
        resource: Option<&'a str>,
    },
    Refresh {
        endpoint: &'a TokenEndpointConfig,
    },
}

impl CredentialConfig {
    /// What it is, or the key it leaves out or writes for nothing, or states what no request
    /// carries, and why.
    fn form(&self) -> Result<CredentialForm<'_>, (&'static str, String)> {
        let (word, reads): (&str, &[&str]) = match self.kind {
            CredentialKind::Bearer => ("bearer", &[]),
            CredentialKind::Basic => ("basic", &["user"]),
            CredentialKind::Header => ("header", &["field"]),
            CredentialKind::ClientCredentials => (
                "oauth2-client-credentials",
                &["endpoint", "scope", "resource"],
            ),
            CredentialKind::Refresh => ("oauth2-refresh", &["endpoint"]),
        };
        for (key, written) in [
            ("user", self.user.is_some()),
            ("field", self.field.is_some()),
            ("endpoint", self.endpoint.is_some()),
            ("scope", self.scope.is_some()),
            ("resource", self.resource.is_some()),
        ] {
            if written && !reads.contains(&key) {
                return Err((key, format!("a `{word}` credential reads none")));
            }
        }
        let left_out = |key: &'static str| {
            let reason = format!("a `{word}` credential states it, and it has no default");
            move || (key, reason)
        };
        let printed = |text: &str| !text.is_empty() && !text.contains(char::is_control);
        Ok(match self.kind {
            CredentialKind::Bearer => CredentialForm::Bearer,
            CredentialKind::Basic => {
                let user = self.user.as_deref().ok_or_else(left_out("user"))?;
                // RFC 7617, section 2.
                if !printed(user) || user.contains(':') {
                    return Err((
                        "user",
                        format!("'{user}' is no user: it is not empty, and holds no colon"),
                    ));
                }
                CredentialForm::Basic { user }
            }
            CredentialKind::Header => {
                let field = self.field.as_deref().ok_or_else(left_out("field"))?;
                if !is_field_name(field) {
                    return Err((
                        "field",
                        format!("'{field}' is no name of a header field (`X-Api-Key`)"),
                    ));
                }
                if FIELDS_OF_THE_HOST
                    .iter()
                    .any(|own| field.eq_ignore_ascii_case(own))
                {
                    return Err((
                        "field",
                        format!("the host writes `{field}` itself, by another kind of credential"),
                    ));
                }
                CredentialForm::Header { field }
            }
            CredentialKind::ClientCredentials => {
                for (key, text) in [("scope", &self.scope), ("resource", &self.resource)] {
                    if text.as_deref().is_some_and(|text| !printed(text)) {
                        return Err((key, "it is empty, and is left out for none".to_string()));
                    }
                }
                // RFC 8707, section 2.
                if self
                    .resource
                    .as_deref()
                    .is_some_and(|uri| uri.contains('#'))
                {
                    return Err((
                        "resource",
                        "a resource is a URI with no fragment (`#`)".to_string(),
                    ));
                }
                CredentialForm::ClientCredentials {
                    endpoint: self.endpoint.as_ref().ok_or_else(left_out("endpoint"))?,
                    scope: self.scope.as_deref(),
                    resource: self.resource.as_deref(),
                }
            }
            CredentialKind::Refresh => CredentialForm::Refresh {
                endpoint: self.endpoint.as_ref().ok_or_else(left_out("endpoint"))?,
            },
        })
    }
}

impl TokenEndpointConfig {
    /// The server it is on, or the key of it that is none of a token endpoint and why.
    fn origin(&self) -> Result<Origin<'_>, (&'static str, String)> {
        let url = |reason: String| ("url", reason);
        // RFC 6749, section 3.2: over TLS, and with no fragment.
        let Some(rest) = self.url.strip_prefix("https://") else {
            return Err(url(
                "it does not begin with https://, and a client's secret is sent to it".to_string(),
            ));
        };
        if rest.contains('#') {
            return Err(url("a token endpoint has no fragment (`#`)".to_string()));
        }
        let path = rest.find(['/', '?']).unwrap_or(rest.len());
        let origin = Origin::of(&self.url[..self.url.len() - rest.len() + path]).map_err(url)?;
        if self.client_id.is_empty() || self.client_id.contains(char::is_control) {
            return Err((
                "client_id",
                "it is empty, and the endpoint knows the client by it".to_string(),
            ));
        }
        Ok(origin)
    }
}

/// Whether `text` is the name of a header field, a token of RFC 9110, section 5.6.2.
fn is_field_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

/// Whether `block` is a CIDR block.
fn is_network(block: &str) -> bool {
    block.split_once('/').is_some_and(|(address, prefix)| {
        let widest = match address.parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V4(_)) => 32,
            Ok(std::net::IpAddr::V6(_)) => 128,
            Err(_) => return false,
        };
        prefix.parse::<u8>().is_ok_and(|prefix| prefix <= widest)
    })
}

/// Whether `path` is the path of a Rust type: identifiers joined by `::`.
fn is_rust_path(path: &str) -> bool {
    let path = path.strip_prefix("::").unwrap_or(path);
    path.split("::").all(|segment| {
        let mut chars = segment.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The `listen` of a binding the machine accepts its peer on, if it does.
fn accepted_on(binding: &BindingConfig) -> Option<&str> {
    ["https", http_api::TRANSPORT]
        .contains(&binding.transport.as_str())
        .then(|| binding.extra.get("listen")?.as_str())
        .flatten()
}

fn word<'a>(binding: &'a BindingConfig, key: &str) -> Option<&'a str> {
    binding.extra.get(key)?.as_str()
}

/// What an address a server takes is held to by every binding declared on it.
#[derive(Debug, Clone, PartialEq)]
struct Door<'a> {
    machine: &'a str,
    accepts: Accepts<'a>,
}

/// What a server accepts on an address, by the transport of the bindings declared on it.
#[derive(Debug, Clone, PartialEq)]
enum Accepts<'a> {
    Https {
        authenticator: &'a str,
        sign: Option<&'a str>,
        fresh: Option<&'a serde_yaml_ng::Value>,
    },
    /// `http_api`, whose client proves itself by a token the configuration places.
    HttpApi,
}

impl<'a> Door<'a> {
    /// How a client of the address proves its name; `None` for one that has no name.
    fn authenticator(&self) -> Option<&'a str> {
        match self.accepts {
            Accepts::Https { authenticator, .. } => Some(authenticator),
            Accepts::HttpApi => None,
        }
    }

    /// The key its answers are signed by.
    fn sign(&self) -> Option<&'a str> {
        match self.accepts {
            Accepts::Https { sign, .. } => sign,
            Accepts::HttpApi => None,
        }
    }
}

/// A machine's bindings in target order.
fn bindings(machine: &MachineConfig) -> BTreeMap<&str, &BindingConfig> {
    machine
        .bindings
        .iter()
        .map(|(target, binding)| (target.as_str(), binding))
        .collect()
}

/// The addresses `server` accepts its machines' peers on, by their `listen`.
fn doors<'a>(
    device: &'a DeviceConfig,
    server: &'a ServerProgramConfig,
) -> BTreeMap<&'a str, Door<'a>> {
    let mut doors = BTreeMap::new();
    for name in &server.machines {
        let Some(machine) = device.machines.get(name) else {
            continue;
        };
        for binding in bindings(machine).into_values() {
            if let Some(listen) = accepted_on(binding) {
                doors
                    .entry(listen)
                    .or_insert_with(|| door_of(name, binding));
            }
        }
    }
    doors
}

fn door_of<'a>(machine: &'a str, binding: &'a BindingConfig) -> Door<'a> {
    let accepts = if binding.transport == http_api::TRANSPORT {
        Accepts::HttpApi
    } else {
        Accepts::Https {
            authenticator: word(binding, "authenticator").unwrap_or(DEFAULT_AUTHENTICATOR),
            sign: word(binding, "sign"),
            fresh: binding.extra.get("fresh_ms"),
        }
    };
    Door { machine, accepts }
}

/// Refuse what a deployment's `servers:` says that cannot be generated, as the module's
/// documentation lists it. Walks devices, servers and machines in name order, so the refusal
/// reported first is the same on every run.
pub fn validate(cfg: &DeployConfig) -> Result<(), DeployError> {
    let devices: BTreeMap<&String, &DeviceConfig> = cfg.topology.iter().collect();
    // `--server` names a server of the deployment and no device, so a name is one server's.
    let mut named: BTreeMap<&str, &str> = BTreeMap::new();
    for (device_name, device) in devices {
        let mut served: BTreeMap<&str, &str> = BTreeMap::new();
        for (name, server) in &device.servers {
            let at = Place {
                device: device_name,
                server: name,
            };
            if !crate::limits::is_name(name) {
                return Err(at.refuse(
                    &[],
                    "a server's name is a lower-case letter, then lower-case letters, digits and \
                     underscores, since it names the files the program is generated as",
                ));
            }
            if let Some(other) = named.insert(name, device_name) {
                return Err(at.refuse(
                    &[],
                    format!(
                        "device '{other}' declares a server of the same name, and `--server` \
                         names one by its name alone"
                    ),
                ));
            }
            validate_numbers(&at, server)?;
            validate_machines(&at, device, server, &mut served)?;
            validate_parts(&at, server)?;
        }
    }
    validate_memberships(cfg)?;
    validate_people(cfg)
}

/// The names of the machines one store keeps.
type Kept<'a> = BTreeSet<&'a str>;

/// The machines whose sessions are kept in one store, as far as the deployment says it: those of
/// one server, one that follows another's journal with that one, and two bound to each other over
/// the store. Two servers whose configurations name one file for no such reason are not among them.
fn stores(cfg: &DeployConfig) -> Vec<Kept<'_>> {
    let of_servers = cfg
        .topology
        .values()
        .flat_map(|device| device.servers.values())
        .map(|server| -> Kept<'_> { server.machines.iter().map(String::as_str).collect() });
    let machines = || cfg.topology.values().flat_map(|device| &device.machines);
    let journaled: BTreeSet<&str> = machines()
        .filter(|(_, machine)| machine.journal)
        .map(|(name, _)| name.as_str())
        .collect();
    let met = machines().map(|(name, machine)| -> Kept<'_> {
        let followed = machine.follows.iter().map(String::as_str);
        let sent_to = machine
            .bindings
            .iter()
            .filter(|(_, binding)| binding.transport == "store")
            .map(|(to, _)| to.name());
        followed
            // The other names are of observed streams, which an adapter writes in any store.
            .filter(|name| journaled.contains(name))
            .chain(sent_to)
            .chain([name.as_str()])
            .collect()
    });
    let mut stores: Vec<Kept<'_>> = Vec::new();
    for mut one in of_servers.chain(met) {
        stores.retain(|held| {
            let apart = held.is_disjoint(&one);
            if !apart {
                one.extend(held);
            }
            apart
        });
        stores.push(one);
    }
    stores
}

/// Refuse an open machine whose instances join two served machines of one store. A store keeps an
/// instance as one member, by its name, so its join at the one ends the incarnation it holds at
/// the other (docs/adr/0113, D4): each would fence it from the other.
fn validate_memberships(cfg: &DeployConfig) -> Result<(), DeployError> {
    let stores = stores(cfg);
    // The machine the instances of an open machine join, by the store and the open machine.
    let mut joined: BTreeMap<(usize, &str), (&str, &str)> = BTreeMap::new();
    let devices: BTreeMap<&String, &DeviceConfig> = cfg.topology.iter().collect();
    for (device_name, device) in devices {
        for (server_name, server) in &device.servers {
            for name in &server.machines {
                let (Some(machine), Some(store)) = (
                    device.machines.get(name),
                    stores.iter().position(|one| one.contains(name.as_str())),
                ) else {
                    continue;
                };
                let opened: BTreeSet<&str> = machine
                    .bindings
                    .iter()
                    // A binding whose client has a name is one its instances join.
                    .filter(|(_, binding)| {
                        accepted_on(binding).is_some()
                            && door_of(name, binding).authenticator().is_some()
                    })
                    .map(|(to, _)| to.name())
                    .filter(|to| cfg.is_open_machine(to))
                    .collect();
                for open in opened {
                    let Some((other, by)) = joined.insert((store, open), (name, server_name))
                    else {
                        continue;
                    };
                    let shared = if by == server_name {
                        "one server keeps both".to_string()
                    } else {
                        format!(
                            "their servers '{server_name}' and '{by}' meet in one, over which a \
                             journal is followed or a send goes"
                        )
                    };
                    let at = Place {
                        device: device_name,
                        server: server_name,
                    };
                    return Err(at.refuse_value(
                        &["machines"],
                        Some(name),
                        format!(
                            "'{name}' and '{other}' both bind the open machine '{open}' and are \
                             kept in one store ({shared}), and a store keeps an instance as one \
                             member, whichever machine it joined: its join at the address of the \
                             one ends the incarnation it holds at the other's, so each would fence \
                             it from the other. Bind '{open}' to one of the two, and let that one \
                             send to the other over the store (`transport: store`)"
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The open machines a server is proved the persons of (docs/adr/0116, D10): those the machine
/// `machine` is bound to, where the deployment proves it a person.
fn people<'a>(cfg: &'a DeployConfig, machine: &str) -> Result<BTreeSet<&'a str>, String> {
    proof_of_person(machine, cfg)?;
    Ok(cfg
        .topology
        .values()
        .find_map(|device| device.machines.get(machine))
        .into_iter()
        .flat_map(|machine| machine.bindings.keys())
        .map(TargetId::name)
        .filter(|target| cfg.is_open_machine(target))
        .collect())
}

/// Refuse `members.person` left out of an open machine whose persons a server of the deployment is
/// proved, and written on one whose persons none is, as nothing reads it there.
fn validate_people(cfg: &DeployConfig) -> Result<(), DeployError> {
    let served: BTreeSet<&str> = cfg
        .topology
        .values()
        .flat_map(|device| device.servers.values())
        .flat_map(|server| server.machines.iter().map(String::as_str))
        .collect();
    // Each open machine whose persons are proved, by a machine they are proved to.
    let mut proved: BTreeMap<&str, &str> = BTreeMap::new();
    for machine in &served {
        for name in people(cfg, machine).into_iter().flatten() {
            proved.entry(name).or_insert(machine);
        }
    }
    // Why no server is proved the persons of `open`.
    let unproved = |open: &str| {
        served
            .iter()
            .find(|machine| {
                cfg.topology
                    .values()
                    .find_map(|device| device.machines.get(**machine))
                    .is_some_and(|machine| machine.bindings.keys().any(|to| to.name() == open))
            })
            .and_then(|machine| Some(format!("of '{machine}', {}", people(cfg, machine).err()?)))
            .unwrap_or_else(|| "no server (`servers:`) serves a machine bound to it".to_string())
    };
    for (name, members) in cfg.open_members() {
        let reason = match (proved.get(name.as_str()), members.person) {
            (Some(machine), None) => format!(
                "'{machine}', which a server serves, is proved the person an instance acts for, \
                 and no `person:` says how long an offer waits for its proof (`login_ms`) and \
                 whether one is `required` or `accepted` (`proof`), which have no default"
            ),
            (None, Some(_)) => format!(
                "`person` is written, and no server of the deployment is proved the person an \
                 instance acts for, so nothing reads it: {}",
                unproved(&name)
            ),
            (Some(_), Some(_)) | (None, None) => continue,
        };
        return Err(DeployError::InvalidMembers {
            machine: name,
            field: Some("person"),
            reason,
        });
    }
    Ok(())
}

/// The server a refusal is of.
#[derive(Clone, Copy)]
struct Place<'a> {
    device: &'a str,
    server: &'a str,
}

impl Place<'_> {
    fn refuse(&self, keys: &[&str], reason: impl Into<String>) -> DeployError {
        self.refuse_value(keys, None, reason)
    }

    /// A refusal of the item `value` of the list at `keys`.
    fn refuse_value(
        &self,
        keys: &[&str],
        value: Option<&str>,
        reason: impl Into<String>,
    ) -> DeployError {
        DeployError::InvalidServer(Box::new(InvalidServerPayload {
            device: self.device.to_string(),
            server: self.server.to_string(),
            keys: keys.iter().map(|key| (*key).to_string()).collect(),
            value: value.map(str::to_string),
            reason: reason.into(),
        }))
    }
}

fn validate_numbers(at: &Place<'_>, server: &ServerProgramConfig) -> Result<(), DeployError> {
    let lease = server.lease;
    let seams = server.seam_threads.map(u64::from);
    let window = server
        .exchanges
        .map(|exchanges| exchanges.idempotency_window_ms);
    let bounded: [(&[&str], Option<u64>, u64); 7] = [
        (&["lease", "ttl_ms"], Some(lease.ttl_ms), MAX_MESH_MILLIS),
        (
            &["lease", "renew_every_ms"],
            Some(lease.renew_every_ms),
            MAX_MESH_MILLIS,
        ),
        (
            &["stop_within_ms"],
            Some(server.stop_within_ms),
            MAX_MESH_MILLIS,
        ),
        (&["read_every_ms"], server.read_every_ms, MAX_MESH_MILLIS),
        (&["seam_threads"], seams, u64::from(u32::MAX)),
        (
            &["exchanges", "idempotency_window_ms"],
            window,
            MAX_MESH_MILLIS,
        ),
        (&["blob_bytes"], server.blob_bytes, i64::MAX as u64),
    ];
    for (keys, number, most) in bounded {
        if let Some(number) = number.filter(|number| !(1..=most).contains(number)) {
            return Err(at.refuse(keys, format!("it is {number}, and it holds 1 to {most}")));
        }
    }
    if lease.renew_every_ms >= lease.ttl_ms {
        return Err(at.refuse(
            &["lease", "renew_every_ms"],
            format!(
                "it is {}, and a lease that lasts {} ms is over before it is renewed",
                lease.renew_every_ms, lease.ttl_ms
            ),
        ));
    }
    if let Some(jitter) = server
        .exchanges
        .map(|exchanges| exchanges.jitter_pct)
        .filter(|jitter| *jitter > 100)
    {
        return Err(at.refuse(
            &["exchanges", "jitter_pct"],
            format!("it is {jitter}, and a wait is spread by at most the whole of itself, 100"),
        ));
    }
    Ok(())
}

fn validate_machines<'a>(
    at: &Place<'a>,
    device: &'a DeviceConfig,
    server: &'a ServerProgramConfig,
    served: &mut BTreeMap<&'a str, &'a str>,
) -> Result<(), DeployError> {
    if server.machines.is_empty() {
        return Err(at.refuse(
            &["machines"],
            "it names no machine, and a server serves one",
        ));
    }
    let mut doors: BTreeMap<&str, Door<'_>> = BTreeMap::new();
    // The peers whose names a pin proves, each with the authenticator it is of and the machine
    // that binds the peer under it.
    let mut pinned: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    let mut sources: BTreeMap<&str, &str> = BTreeMap::new();
    let mut reads = None;
    for name in &server.machines {
        let refuse = |reason: String| at.refuse_value(&["machines"], Some(name), reason);
        let Some(machine) = device.machines.get(name) else {
            return Err(refuse(format!(
                "'{name}' is no machine of the device, whose machines one program serves"
            )));
        };
        if let Some(other) = served.insert(name, at.server) {
            return Err(refuse(if other == at.server {
                format!("it names '{name}' twice")
            } else {
                format!(
                    "'{name}' is served by '{other}' as well: a machine's sessions are taken by the \
                     processes of one server"
                )
            }));
        }
        let Some(source) = machine.source_path() else {
            return Err(refuse(format!(
                "'{name}' names no `source:`, and the program is generated from the documents of its \
                 machines"
            )));
        };
        if let Some(other) = sources.insert(source, name) {
            return Err(refuse(format!(
                "'{name}' and '{other}' are the one document {source}, whose generated files are \
                 one machine's"
            )));
        }
        if machine.sessions.is_none() {
            return Err(refuse(format!(
                "'{name}' is no keyed pool (`sessions:`), which is what a server serves; a machine \
                 that is one session declares `sessions: {{ key_from: none }}`"
            )));
        }
        match machine.platform.as_ref().map(|platform| platform.class) {
            None | Some(PlatformClass::Ap) => {}
            Some(PlatformClass::Mcu) => {
                return Err(refuse(format!(
                    "'{name}' is placed on a platform of `class: mcu`, one without a general-purpose \
                     operating system, and a server is a program of one, whose machines keep their \
                     collections on the heap: write `platform: {{ class: ap, os: linux }}`, `os` the \
                     system the server runs on"
                )));
            }
        }
        // Only a collection document that asks the deployment for its size reads a limit, and a
        // statechart, which is all a server is generated from, holds no collection.
        if !machine.limits.is_empty() {
            let mut limits: Vec<&str> = machine.limits.keys().map(String::as_str).collect();
            limits.sort_unstable();
            return Err(refuse(format!(
                "'{name}' writes `{}` under its `limits:`, which nothing of a server reads: a \
                 machine's limit is the size of a collection whose document asks the deployment \
                 for it (`source=\"deploy\"`), and a statechart holds none. A named bound of the \
                 machine's documents is moved by the build (`sce-codegen --limits`)",
                limits.join("`, `")
            )));
        }
        let mut over_store = false;
        for (target, binding) in bindings(machine) {
            if binding.transport == "store" {
                over_store = true;
                continue;
            }
            let Some(listen) = accepted_on(binding) else {
                return Err(refuse(format!(
                    "'{name}' is bound to '{target}' over `{}`{}, and a generated server takes \
                     `https` and `http_api` bindings it accepts (`listen:`) and `store` bindings",
                    binding.transport,
                    if binding.transport == "https" {
                        " as the side that dials"
                    } else {
                        ""
                    }
                )));
            };
            let door = door_of(name, binding);
            if let Some(authenticator) = door
                .authenticator()
                .filter(|authenticator| PINNING_AUTHENTICATORS.contains(authenticator))
            {
                let (proof, other) = *pinned
                    .entry(target)
                    .or_insert((authenticator, name.as_str()));
                if proof != authenticator {
                    return Err(refuse(format!(
                        "'{name}' has '{target}' prove its name by `{}` and '{other}' by `{proof}`, \
                         and a server keeps one pin of a name, so the one it took first would refuse \
                         the other",
                        authenticator
                    )));
                }
            }
            match doors.get(listen) {
                None => {
                    doors.insert(listen, door);
                }
                Some(held) if held.machine != door.machine => {
                    return Err(refuse(format!(
                        "'{name}' and '{}' are both bound on `listen: {listen}`, and one address \
                         leads to one machine",
                        held.machine
                    )));
                }
                Some(held) if *held != door => {
                    return Err(refuse(format!(
                        "the bindings of '{name}' on `listen: {listen}` name different \
                         `authenticator:`, `sign:` or `fresh_ms:`, and one address keeps one of each"
                    )));
                }
                Some(_) => {}
            }
        }
        if reads.is_none() && over_store {
            reads = Some(format!("'{name}' is bound over the store"));
        }
        if reads.is_none() && !machine.follows.is_empty() {
            reads = Some(format!("'{name}' follows a journal"));
        }
    }
    let keyed = doors
        .iter()
        .find(|(_, door)| door.authenticator() == Some("key"))
        .map(|(listen, _)| format!("`listen: {listen}` is under the `key` authenticator"));
    written_exactly_when(
        at,
        "read_every_ms",
        server.read_every_ms.is_some(),
        reads.as_deref(),
        "no machine of the server follows a journal or is bound over the store",
    )?;
    written_exactly_when(
        at,
        "key_pins",
        server.key_pins.is_some(),
        keyed.as_deref(),
        "no address of the server is under the `key` authenticator",
    )
}

/// Refuse the key `key` left out though `needed` says why it is not, or written though nothing
/// needs it, as `idle` says.
fn written_exactly_when(
    at: &Place<'_>,
    key: &str,
    written: bool,
    needed: Option<&str>,
    idle: &str,
) -> Result<(), DeployError> {
    match (needed, written) {
        (Some(why), false) => Err(at.refuse(
            &[key],
            format!("{why}, so the server writes `{key}:`, which has no default"),
        )),
        (None, true) => Err(at.refuse(&[key], format!("{idle}, so nothing reads `{key}:`"))),
        _ => Ok(()),
    }
}

fn validate_parts(at: &Place<'_>, server: &ServerProgramConfig) -> Result<(), DeployError> {
    if let Some(Destinations::Only(listed)) = &server.destinations {
        if listed.is_empty() {
            return Err(at.refuse(
                &["destinations"],
                "it lists no destination, and a machine whose requests may go nowhere makes none",
            ));
        }
        for destination in listed {
            let refuse = |reason: String| at.refuse(&["destinations"], reason);
            Origin::of(&destination.url).map_err(refuse)?;
            if let Some(block) = destination.reaching.iter().find(|block| !is_network(block)) {
                return Err(refuse(format!(
                    "'{block}', which '{}' reaches, is no network of an address and a prefix \
                     (10.0.0.0/8)",
                    destination.url
                )));
            }
        }
    }
    for (name, credential) in &server.credentials {
        validate_credential(at, server, name, credential)?;
    }
    if let Some(streams) = &server.audit {
        if streams.is_empty() {
            return Err(at.refuse(&["audit"], "it names no stream, and an entry is of one"));
        }
        for (stream, kept) in streams {
            if kept.retain_days == 0 {
                return Err(at.refuse(
                    &["audit", stream, "retain_days"],
                    "it is 0, and an entry kept no day is written for no one",
                ));
            }
        }
    }
    for (seam, parts) in &server.seams {
        for (key, path) in [("body", &parts.body), ("world", &parts.world)] {
            if !is_rust_path(path) {
                return Err(at.refuse(
                    &["seams", seam, key],
                    format!("'{path}' is not the path of a Rust type (`my_parts::Pull`)"),
                ));
            }
        }
    }
    Ok(())
}

/// Refuse a credential no request could present: what its kind asks for and it leaves out, a server
/// it names that no destination lets a request reach.
fn validate_credential(
    at: &Place<'_>,
    server: &ServerProgramConfig,
    name: &str,
    credential: &CredentialConfig,
) -> Result<(), DeployError> {
    if name.is_empty() || name.len() > CREDENTIAL_NAME_MAX {
        return Err(at.refuse(
            &["credentials", name],
            format!("a request names a credential in 1 to {CREDENTIAL_NAME_MAX} bytes"),
        ));
    }
    let form = credential
        .form()
        .map_err(|(key, reason)| at.refuse(&["credentials", name, key], reason))?;
    // The destinations are judged beside the documents that ask for them where they are left out.
    let reached = |to: Origin<'_>| {
        server
            .destinations
            .as_ref()
            .is_none_or(|destinations| destinations.admit(to))
    };
    if credential.origins.is_empty() {
        return Err(at.refuse(
            &["credentials", name, "origins"],
            "it lists no server, and a credential is presented to the ones it names alone",
        ));
    }
    for url in &credential.origins {
        let refuse = |reason: String| at.refuse(&["credentials", name, "origins"], reason);
        let origin = Origin::of(url).map_err(refuse)?;
        if origin.host.contains('*') {
            return Err(refuse(format!(
                "'{url}' names many servers, and a credential is presented to each by its name"
            )));
        }
        if !reached(origin) {
            return Err(refuse(format!(
                "'{url}' is none of the server's `destinations:`, so no request reaches it"
            )));
        }
    }
    let endpoint = match form {
        CredentialForm::ClientCredentials { endpoint, .. }
        | CredentialForm::Refresh { endpoint } => endpoint,
        CredentialForm::Bearer | CredentialForm::Basic { .. } | CredentialForm::Header { .. } => {
            return Ok(())
        }
    };
    let origin = endpoint
        .origin()
        .map_err(|(key, reason)| at.refuse(&["credentials", name, "endpoint", key], reason))?;
    if !reached(origin) {
        return Err(at.refuse(
            &["credentials", name, "endpoint", "url"],
            "its server is none of the server's `destinations:`, so no access token is obtained",
        ));
    }
    Ok(())
}

/// What one machine of a server asks of it, read from the machine's document as the build reads
/// it.
#[derive(Debug, Clone)]
pub struct MachinePart {
    /// The machine, as deploy.yaml names it.
    pub machine: String,
    /// The name of its document, by which its types and its peer table are named.
    pub document: String,
    /// The generated module of its machine.
    pub module: String,
    /// The standard host operations it starts, or a machine it carries does.
    pub operations: BTreeSet<String>,
    pub seams: Vec<HostSeam>,
    /// Whether a call it makes of a seam waits.
    pub waits: bool,
    /// Whether its state, or that of a child it starts, may hold a reference to a blob
    /// (docs/adr/0153).
    pub blobs: bool,
    /// The type of an operation it starts, or a machine it carries does, that may make a blob for
    /// its session (docs/adr/0150, D2 and D3).
    pub makes_blobs: Option<&'static str>,
    /// Whether its deployment supplies it values.
    pub configured: bool,
    /// Those of the values its document settles, each by the name the store holds it under and the
    /// id of the variable.
    pub settled: Vec<(String, String)>,
}

impl MachinePart {
    /// What the machine `machine`, whose document is `model` in the file of stem `stem`, asks of
    /// the server `server`.
    ///
    /// # Errors
    ///
    /// [`CodegenError::ServerUnsupported`] for a document that asks for what no generated server
    /// gives.
    pub fn of(
        server: &str,
        machine: &str,
        stem: &str,
        model: &SCXMLModel,
    ) -> Result<Self, CodegenError> {
        let refuse = |reason: String| CodegenError::ServerUnsupported {
            server: server.to_string(),
            machine: machine.to_string(),
            reason,
        };
        let carried = model.with_carried_descendants();
        if model.needs_script_engine {
            return Err(refuse(
                "runs a script engine, whose state no checkpoint of a session holds".to_string(),
            ));
        }
        if let Some(input) = crate::forge::turn_sample::inputs(model).next() {
            return Err(refuse(format!(
                "samples '{}' from its host as each turn opens (`sce:direction=\"in\"`), and no key \
                 of a deployment says where a server reads it",
                input.id
            )));
        }
        if let Some(open) = model.variables.iter().find(|variable| variable.from_open) {
            return Err(refuse(format!(
                "is opened with a value of '{}' (`sce:from=\"open\"`), and a server opens a session \
                 for whoever names its key",
                open.id
            )));
        }
        if crate::forge::native_action::document_has_duties(model) {
            return Err(refuse(
                "states a duty (`<sce:action sce:effect=\"duty\">`), whose performance no key of a \
                 deployment names"
                    .to_string(),
            ));
        }
        for held in &carried {
            let acts = crate::forge::native_action::document_has_native_actions(held);
            // An act of a machine that imports a seam is a call of an operation of one; any other
            // is a function of the host's.
            if acts && held.imported_seams.is_empty() {
                return Err(refuse(format!(
                    "calls a function of its host (`<sce:action>` in '{}'), and a server is given \
                     functions only as the body of a seam",
                    held.name
                )));
            }
            if let Some(child) =
                held.states
                    .values()
                    .flat_map(|state| &state.invokes)
                    .find(|invoke| match invoke {
                        Invoke::Scxml(started) => started.inline_child.is_none(),
                        Invoke::Hybrid(_) => true,
                        Invoke::MeshRpc(_) | Invoke::Unsupported(_) => false,
                    })
            {
                return Err(refuse(format!(
                    "starts at `<invoke id=\"{}\">` a machine its document does not carry, which \
                     the root holds no module of",
                    child.base().invoke_id
                )));
            }
        }
        if let Some(child) = carried
            .iter()
            .skip(1)
            .find(|child| !child.imported_seams.is_empty())
        {
            return Err(refuse(format!(
                "carries '{}', which calls a seam through a host of its own, and a server gives \
                 the machines it serves theirs",
                child.name
            )));
        }
        let operations: BTreeSet<String> = carried
            .iter()
            .flat_map(|held| standard_host::types_used_by(held))
            .collect();
        if let Some(operation) = operations.iter().find(|operation| {
            operation.starts_with("sce-host-notify-")
                || operation.as_str() == crate::forge::model_answer::MODEL_GENERATE
        }) {
            return Err(refuse(format!(
                "starts `{operation}`, which the reference host of a server has no adapter for \
                 (docs/SCE_SERVER_DEPLOY.md, section 4)"
            )));
        }
        Ok(Self {
            machine: machine.to_string(),
            document: model.name.clone(),
            module: format!("{stem}_sm"),
            operations,
            seams: crate::forge::seam_call::rust_host_seams(model),
            waits: crate::forge::seam_call::makes_waiting_calls(model),
            blobs: crate::forge::static_lowering::blob_places::kept_in_tree(model),
            makes_blobs: carried
                .iter()
                .find_map(|held| crate::forge::static_lowering::blob_places::makes_one(held)),
            configured: model
                .variables
                .iter()
                .any(|variable| variable.from_deployment),
            settled: model
                .variables
                .iter()
                .filter_map(|variable| Some((variable.settled.clone()?, variable.id.clone())))
                .collect(),
        })
    }

    fn starts(&self, operation: &str) -> bool {
        self.operations.contains(operation)
    }
}

/// The operations that send a request to another server.
const REQUESTS: [&str; 2] = ["sce-host-http-fetch", "sce-host-http-exchange"];
/// The operations over a key the configuration may give (`keys`).
const KEYED: [&str; 7] = [
    "sce-host-cose-sign1",
    "sce-host-cose-verify1",
    "sce-host-cose-encrypt0",
    "sce-host-cose-decrypt0",
    "sce-host-key-derive",
    "sce-host-mac",
    "sce-host-mac-verify",
];

/// A server of a deployment, found by its name.
#[derive(Debug, Clone, Copy)]
pub struct Declared<'a> {
    cfg: &'a DeployConfig,
    device_name: &'a str,
    device: &'a DeviceConfig,
    name: &'a str,
    server: &'a ServerProgramConfig,
}

/// The names of the servers `cfg` declares, in order.
pub fn names(cfg: &DeployConfig) -> BTreeSet<&str> {
    cfg.topology
        .values()
        .flat_map(|device| device.servers.keys().map(String::as_str))
        .collect()
}

/// The server `cfg` declares under `name`, which is one device's ([`validate`]).
pub fn declared<'a>(cfg: &'a DeployConfig, name: &str) -> Option<Declared<'a>> {
    cfg.topology.iter().find_map(|(device_name, device)| {
        let (name, server) = device.servers.get_key_value(name)?;
        Some(Declared {
            cfg,
            device_name,
            device,
            name,
            server,
        })
    })
}

/// An address, as the root states it.
#[derive(Debug, Serialize)]
struct ListenerContext<'a> {
    listen: &'a str,
    /// Of an `https` address; none for one of `http_api`.
    authenticator: Option<&'a str>,
    key_pins: Option<&'static str>,
}

/// `members.person` of an open machine whose persons the server is proved.
#[derive(Debug, Serialize)]
struct PeopleContext<'a> {
    machine: &'a str,
    login_ms: u64,
    proof: &'static str,
}

/// The terms of an open machine a machine of the server is bound to.
#[derive(Debug, Serialize)]
struct MembersContext<'a> {
    machine: &'a str,
    lease_ms: u64,
    provisional_ms: u64,
    max_instances: u32,
}

/// The names the server crate has a store hold a server's identity provider and the claim that names
/// a person under (`sce_rust_server::declaration::{IDENTITY_ISSUER, IDENTITY_SUBJECT}`).
const IDENTITY_SETTLED: [&str; 2] = ["identity.issuer", "identity.subject"];

/// A value a machine's document settles (`sce:settled`).
#[derive(Debug, Serialize)]
struct SettledContext<'a> {
    name: &'a str,
    machine: &'a str,
    value: &'a str,
}

#[derive(Debug, Serialize)]
struct DestinationContext<'a> {
    scheme: &'static str,
    host: &'a str,
    port: u16,
    reaching: &'a [String],
}

#[derive(Debug, Serialize)]
struct CredentialContext<'a> {
    name: &'a str,
    #[serde(flatten)]
    form: CredentialForm<'a>,
    origins: &'a [String],
}

#[derive(Debug, Serialize)]
struct SeamContext<'a> {
    name: &'a str,
    /// The binding of the root its world is held in.
    world: String,
    world_type: &'a str,
    exchanges: bool,
}

/// One seam of a machine's host.
#[derive(Debug, Serialize)]
struct HostSeamContext<'a> {
    #[serde(flatten)]
    seam: &'a HostSeam,
    body_type: &'a str,
    world_type: &'a str,
    world: String,
    exchanges: bool,
}

#[derive(Debug, Serialize)]
struct MachineContext<'a> {
    machine: &'a str,
    /// Its generated module, of which `<module>` without the suffix names what the root writes for
    /// it.
    module: String,
    peers: String,
    pascal: String,
    seams: Vec<HostSeamContext<'a>>,
    /// The file of the checked `config:`, beside the root.
    embedded: Option<String>,
    /// The path `config_file:` names.
    read_from: Option<&'a str>,
    operations: bool,
    waits: bool,
    /// Whether the world of a seam it calls makes exchanges.
    exchanges: bool,
}

#[derive(Debug, Serialize)]
struct BoundContext {
    field: &'static str,
    given: Option<u32>,
}

/// A module of the root: a file the set wrote beside it.
#[derive(Debug, Serialize)]
struct ModuleContext {
    name: String,
    /// The file, where the module's name does not lead to it.
    path: Option<String>,
}

/// The named bounds a reference host serves its operations at, in the order of
/// `sce_rust_host_features::NamedBounds`, whose fields the root writes each of: a bound added there
/// and not here is a root that does not compile.
const BOUNDS: [&str; 19] = [
    "cose_payload",
    "cose_signed",
    "cose_plaintext",
    "cose_sealed",
    "mac_message",
    "random_bytes",
    "journal_page",
    "journal_page_bytes",
    "journal_origin",
    "http_url",
    "http_request_headers",
    "http_request_body",
    "http_response_headers",
    "http_response_body",
    "http_response_head",
    "http_stream_body",
    "http_form",
    "blob_put",
    "blob_read",
];

/// The template of the root.
const ROOT_TEMPLATE: &str = "mesh_router/rust/server_program.rs.jinja2";

/// The file the root is written to: a Rust program's own.
const ROOT_FILE: &str = "main.rs";

/// `text` as an identifier of Rust: every other character an underscore.
fn identifier(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// The file the JSON Schema of the configuration of the server `name` is written to.
pub fn schema_file_name(name: &str) -> String {
    format!("{name}.config.schema.json")
}

impl<'a> Declared<'a> {
    /// The documents of its machines, each as deploy.yaml spells its `source:`.
    pub fn sources(&self) -> Vec<&'a str> {
        self.server
            .machines
            .iter()
            .filter_map(|name| self.device.machines.get(name)?.source_path())
            .collect()
    }

    /// Whether `machine` is one it serves.
    pub fn serves(&self, machine: &str) -> bool {
        self.server.machines.iter().any(|served| served == machine)
    }

    pub fn name(&self) -> &'a str {
        self.name
    }

    /// The open machines whose persons it is proved, each with what the deployment says of them.
    fn people(&self) -> BTreeMap<&'a str, PersonConfig> {
        let members = self.cfg.open_members();
        self.server
            .machines
            .iter()
            .filter_map(|machine| people(self.cfg, machine).ok())
            .flatten()
            .filter_map(|name| Some((name, members.get(name)?.person?)))
            .collect()
    }

    /// The open machines its machines are bound to, each with the terms the deployment holds the
    /// instances of it to.
    fn members(&self) -> BTreeMap<&'a str, MembersConfig> {
        let members = self.cfg.open_members();
        self.server
            .machines
            .iter()
            .filter_map(|machine| self.device.machines.get(machine))
            .flat_map(|machine| machine.bindings.keys())
            .filter_map(|target| Some((target.name(), *members.get(target.name())?)))
            .collect()
    }

    /// What a build of the server says beside its files: of an open machine every instance of which
    /// is to prove a person, which clients can join (docs/adr/0117, point 11 of the amendment of
    /// 2026-12-27).
    pub fn notices(&self) -> Vec<String> {
        self.people()
            .into_iter()
            .filter(|(_, person)| person.proof == PersonProof::Required)
            .map(|(name, _)| {
                format!(
                    "Warning: server '{}' takes an instance of '{name}' only with a proof of a \
                     person (`members.person.proof: required`): a page brings one where its node's \
                     settings say `person: \"required\"` and it calls `signIn()`, and a Rust client \
                     where its host calls `HttpsClient::sign_in` and `prove`; any other joins as \
                     SCE_MESH.md section 22.4 has it, written by hand",
                    self.name
                )
            })
            .collect()
    }

    /// Refuse a program in a language no server is written in, before a machine of it is
    /// generated: a server's machines are keyed pools, which the Mesh core of any other language
    /// refuses by a code of its own, and that refusal says nothing of the server.
    ///
    /// # Errors
    ///
    /// [`CodegenError::ServerUnsupported`], of the first machine the server lists.
    pub fn refuse_language(&self, language: Language) -> Result<(), CodegenError> {
        if language == Language::Rust {
            return Ok(());
        }
        Err(CodegenError::ServerUnsupported {
            server: self.name.to_string(),
            machine: self.server.machines.first().cloned().unwrap_or_default(),
            reason: format!(
                "is generated for {}, and Rust alone has the host core a server is written over",
                crate::forge::codegen_matrix::language_wire_name(language)
            ),
        })
    }

    /// Refuse a declaration that writes not what its machines' documents ask of it, or writes what
    /// none asks.
    fn judge(&self, parts: &[&MachinePart]) -> Result<(), DeployError> {
        let at = Place {
            device: self.device_name,
            server: self.name,
        };
        // The first machine that starts one of `operations`, as the reason a key is needed.
        let started = |operations: &[&str]| {
            parts.iter().find_map(|part| {
                let operation = operations.iter().find(|operation| part.starts(operation))?;
                Some(format!("'{}' starts `{operation}`", part.machine))
            })
        };
        let waiting = parts
            .iter()
            .find(|part| part.waits)
            .map(|part| format!("'{}' makes a call of a seam that waits", part.machine));
        let exchanging = self
            .server
            .seams
            .iter()
            .find(|(_, given)| given.exchanges)
            .map(|(seam, _)| format!("`seams.{seam}` makes exchanges"));
        let making = parts.iter().find_map(|part| {
            let operation = part.makes_blobs?;
            Some(format!(
                "'{}' starts `{operation}`, which may make a blob its session keeps",
                part.machine
            ))
        });
        let audited = crate::forge::audit_entry::AUDIT_APPEND;
        for (key, written, needed, idle) in [
            (
                "destinations",
                self.server.destinations.is_some(),
                started(&REQUESTS).or_else(|| exchanging.clone()),
                "no machine of the server sends a request, and none of its `seams` writes \
                 `exchanges: true`",
            ),
            (
                "exchanges",
                self.server.exchanges.is_some(),
                started(&REQUESTS[1..]).or_else(|| exchanging.clone()),
                "no machine of the server starts `sce-host-http-exchange`, and none of its \
                 `seams` writes `exchanges: true`",
            ),
            (
                "audit",
                self.server.audit.is_some(),
                started(&[audited]),
                "no machine of the server appends to an audit log",
            ),
            (
                "blob_bytes",
                self.server.blob_bytes.is_some(),
                making,
                "no machine of the server starts an operation that makes a blob: a \
                 `sce-host-blob-put`, or a `sce-host-http-exchange` whose `response_to_blob` is \
                 not the word `false`",
            ),
            (
                "seam_threads",
                self.server.seam_threads.is_some(),
                waiting,
                "no machine of the server makes a call of a seam that waits",
            ),
        ] {
            written_exactly_when(&at, key, written, needed.as_deref(), idle)?;
        }
        // A server may make exchanges and present nothing; one that makes none presents nothing.
        let credential = self.server.credentials.keys().next();
        if let Some(name) = credential.filter(|_| self.server.exchanges.is_none()) {
            return Err(at.refuse(
                &["credentials", name],
                "no machine of the server starts `sce-host-http-exchange`, and none of its \
                 `seams` writes `exchanges: true`, so nothing presents it",
            ));
        }
        for part in parts {
            for seam in &part.seams {
                if !self.server.seams.contains_key(&seam.name) {
                    return Err(at.refuse(
                        &["seams", &seam.name],
                        format!(
                            "'{}' imports the seam '{}', and the server gives it no `body:` and no \
                             `world:`",
                            part.machine, seam.name
                        ),
                    ));
                }
            }
        }
        for (name, given) in &self.server.seams {
            let mut imported = parts
                .iter()
                .flat_map(|part| &part.seams)
                .filter(|seam| seam.name == *name)
                .peekable();
            if imported.peek().is_none() {
                return Err(at.refuse(
                    &["seams", name],
                    "no machine of the server imports a seam of this name",
                ));
            }
            if given.exchanges && !imported.any(|seam| seam.waits) {
                return Err(at.refuse(
                    &["seams", name, "exchanges"],
                    "no machine of the server calls an operation of the seam that waits \
                     (`waits=\"true\"`), and an exchange is made under the identity only such a \
                     call has",
                ));
            }
        }
        Ok(())
    }

    /// The root of the server and the JSON Schema of its configuration, `parts` what each of its
    /// machines asks of it and `files` every file the set wrote beside the root. `deployment` is
    /// the file deploy.yaml was read from, which the root's marker names.
    ///
    /// # Errors
    ///
    /// `mesh/deploy-invalid-server` for a declaration its machines' documents do not agree with,
    /// and the refusals of a template.
    pub fn generate(
        &self,
        parts: &[MachinePart],
        files: &[&str],
        deployment: &str,
        template_base: &Path,
    ) -> Result<GeneratedOutput, MeshError> {
        // In the order the server lists its machines, whatever order the set was generated in.
        let parts: Vec<&MachinePart> = self
            .server
            .machines
            .iter()
            .map(|machine| {
                parts
                    .iter()
                    .find(|part| part.machine == *machine)
                    .ok_or_else(|| CodegenError::ServerUnsupported {
                        server: self.name.to_string(),
                        machine: machine.clone(),
                        reason: "is no machine of the documents its root is generated with"
                            .to_string(),
                    })
            })
            .collect::<Result<_, _>>()?;
        self.judge(&parts)?;
        let doors = doors(self.device, self.server);
        let uses = |operations: &[&str]| {
            parts
                .iter()
                .any(|part| operations.iter().any(|operation| part.starts(operation)))
        };
        let signed = doors.values().any(|door| door.sign().is_some());
        let by_key_ring = parts
            .iter()
            .flat_map(|part| &part.operations)
            .any(|operation| {
                standard_host::lookup(operation).is_some_and(|standard| standard.by_key_ring)
            });
        // A world's exchange draws the key of its request by the ring, as a document's does.
        let exchanging = self.server.seams.values().any(|given| given.exchanges);
        // docs/adr/0153, D3: the handles of blobs are made under a key of the ring.
        let blobs = parts.iter().any(|part| part.blobs);
        let asked = Asked {
            keyring: self.server.store == StoreForm::Sealed
                || signed
                || by_key_ring
                || exchanging
                || blobs,
            keys: signed || uses(&KEYED),
            identity: !self.people().is_empty(),
        };
        let people: Vec<PeopleContext<'_>> = self
            .people()
            .into_iter()
            .map(|(machine, person)| PeopleContext {
                machine,
                login_ms: person.login_ms,
                proof: match person.proof {
                    PersonProof::Required => "Required",
                    PersonProof::Accepted => "Accepted",
                },
            })
            .collect();
        let declared_members = self.members();
        let members: Vec<MembersContext<'_>> = declared_members
            .iter()
            .map(|(machine, members)| MembersContext {
                machine,
                lease_ms: members.lease_ms,
                provisional_ms: members.provisional_ms,
                max_instances: members.max_instances,
            })
            .collect();
        let settled: Vec<SettledContext<'_>> = parts
            .iter()
            .flat_map(|part| {
                part.settled
                    .iter()
                    .map(move |(name, value)| SettledContext {
                        name,
                        machine: &part.machine,
                        value,
                    })
            })
            .collect();
        let listeners: Vec<ListenerContext<'_>> = doors
            .iter()
            .map(|(listen, door)| ListenerContext {
                listen,
                authenticator: door.authenticator(),
                key_pins: self
                    .server
                    .key_pins
                    .filter(|_| door.authenticator() == Some("key"))
                    .map(|pins| match pins {
                        KeyPins::FirstUse => "FirstUse",
                        KeyPins::Registered => "Registered",
                    }),
            })
            .collect();
        let destinations = match &self.server.destinations {
            Some(Destinations::Only(listed)) => Some(
                listed
                    .iter()
                    .map(|destination| {
                        let origin = Origin::of(&destination.url)
                            .expect("validated where the deployment was read");
                        DestinationContext {
                            scheme: if origin.scheme == "https" {
                                "Https"
                            } else {
                                "Http"
                            },
                            host: origin.host,
                            port: origin.port,
                            reaching: &destination.reaching,
                        }
                    })
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        };
        let credentials: Vec<CredentialContext<'_>> = self
            .server
            .credentials
            .iter()
            .map(|(name, credential)| CredentialContext {
                name,
                form: credential
                    .form()
                    .expect("validated where the deployment was read"),
                origins: &credential.origins,
            })
            .collect();
        let audit: Vec<_> = self
            .server
            .audit
            .iter()
            .flatten()
            .map(|(name, kept)| {
                serde_json::json!({
                    "name": name,
                    "checkpoint_every": kept.checkpoint_every,
                    "retain_days": kept.retain_days,
                    "personal": match kept.personal {
                        PersonalForm::Pseudonymised => "Pseudonymised",
                        PersonalForm::Clear => "Clear",
                    },
                })
            })
            .collect();
        let seams: Vec<SeamContext<'_>> = self
            .server
            .seams
            .iter()
            .map(|(name, given)| SeamContext {
                name,
                world: world_binding(name),
                world_type: &given.world,
                exchanges: given.exchanges,
            })
            .collect();
        let machines: Vec<MachineContext<'_>> = parts
            .iter()
            .map(|part| self.machine_context(part))
            .collect();
        let limits = crate::limits::current();
        let given: BTreeSet<&str> = limits.names().collect();
        let bounds: Vec<BoundContext> = BOUNDS
            .iter()
            .map(|field| BoundContext {
                field,
                // Read as the build's records read it, so a name only a server serves by counts as
                // read; what no element wrote stands for none, which a given name never takes.
                given: given
                    .contains(field)
                    .then(|| crate::limits::resolve(field, 0)),
            })
            .collect();
        let modules: Vec<ModuleContext> = files
            .iter()
            .filter_map(|file| file.strip_suffix(".rs"))
            .map(|stem| {
                let name = identifier(stem);
                ModuleContext {
                    path: (name != stem).then(|| format!("{stem}.rs")),
                    name,
                }
            })
            .collect();
        let place = Place {
            device: self.device_name,
            server: self.name,
        };
        let line = self
            .cfg
            .mark_of(&MeshError::from(place.refuse(&[], String::new())))
            .map_or(1, |mark| mark.line);

        let env =
            crate::mesh::codegen::host_template_env(template_base, ROOT_TEMPLATE, Language::Rust)?;
        let template = env
            .get_template(ROOT_TEMPLATE)
            .map_err(|e| CodegenError::TemplateRender(e.to_string()))?;
        let root = template
            .render(minijinja::context! {
                server => self.name,
                source_location => serde_json::json!({ "file": deployment, "line": line }),
                modules => modules,
                lease_ttl_ms => self.server.lease.ttl_ms,
                renew_every_ms => self.server.lease.renew_every_ms,
                sealed => self.server.store == StoreForm::Sealed,
                keyring => asked.keyring,
                keys => asked.keys,
                stop_within_ms => self.server.stop_within_ms,
                read_every_ms => self.server.read_every_ms,
                listeners => listeners,
                people => people,
                members => members,
                settled => settled,
                public_internet =>
                    self.server.destinations == Some(Destinations::PublicInternet),
                destinations => destinations,
                exchanges => self.server.exchanges.map(|exchanges| serde_json::json!({
                    "idempotency_window_ms": exchanges.idempotency_window_ms,
                    "jitter_pct": exchanges.jitter_pct,
                })),
                credentials => credentials,
                audit => audit,
                blob_bytes => self.server.blob_bytes,
                seams => seams,
                seam_threads => self.server.seam_threads,
                machines => machines,
                bounds => bounds,
            })
            .map_err(|e| CodegenError::TemplateRender(e.to_string()))?;
        // What the server is held to by its store (docs/adr/0116, the amendment of 2026-12-27): its
        // documents' values and, where it is proved persons, their provider's.
        let settles: BTreeSet<&str> = settled
            .iter()
            .map(|settled| settled.name)
            .chain(IDENTITY_SETTLED.into_iter().filter(|_| asked.identity))
            .collect();
        let schema = config_schema(
            self.name,
            self.server,
            &doors,
            asked,
            &declared_members,
            &settles,
        );
        let schema = serde_json::to_string_pretty(&schema)
            .map_err(|e| CodegenError::TemplateRender(e.to_string()))?;
        Ok(GeneratedOutput {
            files: vec![
                (ROOT_FILE.to_string(), root),
                (schema_file_name(self.name), format!("{schema}\n")),
            ],
            ..Default::default()
        })
    }

    fn machine_context<'p>(&'p self, part: &'p MachinePart) -> MachineContext<'p> {
        let declared = &self.device.machines[&part.machine];
        MachineContext {
            machine: &part.machine,
            module: identifier(&part.module),
            peers: identifier(&format!("{}_mesh_peers", part.document)),
            pascal: crate::filters::to_pascal_case(part.document.clone()),
            seams: part
                .seams
                .iter()
                .map(|seam| {
                    let given = &self.server.seams[&seam.name];
                    HostSeamContext {
                        seam,
                        body_type: &given.body,
                        world_type: &given.world,
                        world: world_binding(&seam.name),
                        exchanges: given.exchanges,
                    }
                })
                .collect(),
            embedded: (part.configured && declared.config.is_some())
                .then(|| crate::mesh::deploy_config::config_file_name(&part.machine)),
            read_from: declared.config_file.as_deref().filter(|_| part.configured),
            operations: !part.operations.is_empty(),
            waits: part.waits,
            exchanges: part
                .seams
                .iter()
                .any(|seam| self.server.seams[&seam.name].exchanges),
        }
    }
}

/// The binding the root holds the world of the seam `seam` in.
fn world_binding(seam: &str) -> String {
    format!("{}_world", crate::filters::to_snake_case(seam.to_string()))
}

/// What a server's declaration and its machines together ask of its configuration.
#[derive(Debug, Clone, Copy)]
struct Asked {
    /// Whether the program holds a key ring, wrapped under a key the configuration places.
    keyring: bool,
    /// Whether the configuration may give keys the machines' documents name.
    keys: bool,
    /// Whether the server is proved the persons its instances act for, by the identity provider the
    /// configuration names.
    identity: bool,
}

/// A JSON Schema of an object of `properties` and no other, of which `required` are given.
fn object(properties: serde_json::Value, required: &[&str]) -> serde_json::Value {
    let mut schema = serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
    });
    if !required.is_empty() {
        schema["required"] = serde_json::json!(required);
    }
    schema
}

/// The JSON Schema of the configuration the server `name` reads once at its start: closed to what
/// its declaration asks for. The reader is `sce_rust_server::configuration`, which reads by the
/// same declaration.
fn config_schema(
    name: &str,
    server: &ServerProgramConfig,
    doors: &BTreeMap<&str, Door<'_>>,
    asked: Asked,
    members: &BTreeMap<&str, MembersConfig>,
    settles: &BTreeSet<&str>,
) -> serde_json::Value {
    use serde_json::json;
    let reference = |definition: &str| json!({ "$ref": format!("#/$defs/{definition}") });
    let mut properties = json!({
        "owner": {
            "description": "The name this process holds its leases under: one no other process of \
                            the store uses.",
            "$ref": "#/$defs/text",
        },
        "store": {
            "description": "The store's file.",
            "$ref": "#/$defs/path",
        },
        "metrics": object(json!({ "address": reference("text") }), &["address"]),
    });
    let mut required = vec!["owner", "store"];
    if asked.keyring {
        properties["key_encryption_key"] = reference("secret");
        required.push("key_encryption_key");
    }
    if !doors.is_empty() {
        let listens: Vec<&str> = doors.keys().copied().collect();
        let each: serde_json::Map<String, serde_json::Value> = doors
            .iter()
            .map(|(listen, door)| {
                let pins = server
                    .key_pins
                    .filter(|_| door.authenticator() == Some("key"));
                ((*listen).to_string(), listener_schema(door, pins))
            })
            .collect();
        properties["listeners"] = object(each.into(), &listens);
        required.push("listeners");
    }
    if asked.keys {
        let named = |of: serde_json::Value| json!({ "type": "object", "additionalProperties": of });
        let signer = object(
            json!({ "id": reference("text"), "public_key": reference("key") }),
            &["id", "public_key"],
        );
        properties["keys"] = object(
            json!({
                "trust": named(json!({ "type": "array", "items": signer })),
                "signing": named(reference("secret")),
                "symmetric": named(reference("secret")),
                "mac": named(reference("secret")),
            }),
            &[],
        );
    }
    if !server.credentials.is_empty() {
        let names: Vec<&str> = server.credentials.keys().map(String::as_str).collect();
        let each: serde_json::Map<String, serde_json::Value> = server
            .credentials
            .iter()
            .map(|(name, credential)| {
                let secrets: &[&str] = match credential.kind {
                    CredentialKind::Refresh => &["secret", "refresh_token"],
                    CredentialKind::Bearer
                    | CredentialKind::Basic
                    | CredentialKind::Header
                    | CredentialKind::ClientCredentials => &["secret"],
                };
                let placed: serde_json::Map<String, serde_json::Value> = secrets
                    .iter()
                    .map(|secret| ((*secret).to_string(), reference("secret")))
                    .collect();
                (name.clone(), object(placed.into(), secrets))
            })
            .collect();
        properties["credentials"] = object(each.into(), &names);
        required.push("credentials");
    }
    if !members.is_empty() {
        let each: serde_json::Map<String, serde_json::Value> = members
            .iter()
            .map(|(machine, deployed)| {
                let terms = object(
                    json!({
                        "lease_ms": {
                            "description": "How long a member stays one past its last exchange, \
                                            in milliseconds.",
                            "type": "integer",
                            "minimum": deployed.provisional_ms,
                            "maximum": deployed.lease_ms,
                        },
                        "max_instances": {
                            "description": "The most members that stand at once.",
                            "type": "integer",
                            "minimum": 1,
                            "maximum": deployed.max_instances,
                        },
                    }),
                    &[],
                );
                ((*machine).to_string(), terms)
            })
            .collect();
        properties["members"] = object(each.into(), &[]);
        properties["members"]["description"] = json!(
            "What the instances of an open machine are held to, each number at most deploy.yaml's, \
             which is taken where one is left out."
        );
    }
    if asked.identity {
        properties["identity"] = object(
            json!({
                "issuer": {
                    "description": "The identity provider, as its tokens name it: an https \
                                    address, below which it publishes \
                                    /.well-known/openid-configuration.",
                    "$ref": "#/$defs/text",
                },
                "client_id": reference("text"),
                "client_secret": reference("secret"),
                "redirect": {
                    "description": "The address the provider sends the person back to, as it is \
                                    registered there.",
                    "$ref": "#/$defs/text",
                },
                "signed_out": {
                    "description": "The address the provider sends a person to who signed out \
                                    there, as it is registered.",
                    "$ref": "#/$defs/text",
                },
                "max_age_s": {
                    "description": "The oldest authentication taken, in seconds. With 0 everyone \
                                    authenticates anew at every sign-in, as is right for devices \
                                    several people share.",
                    "type": "integer",
                    "minimum": 0,
                },
                "person_ttl_ms": {
                    "description": "How long an instance acts for the person it proved, in \
                                    milliseconds.",
                    "$ref": "#/$defs/count",
                },
                "subject": {
                    "description": "The claim that names the person: sub, or another the provider \
                                    gives to no second person.",
                    "$ref": "#/$defs/text",
                },
                "authorities": {
                    "description": "A PEM file of the authorities believed beside the operating \
                                    system's.",
                    "$ref": "#/$defs/path",
                },
                "reaching": {
                    "description": "The networks beside the public internet the provider may stand \
                                    in, each a CIDR block.",
                    "type": "array",
                    "minItems": 1,
                    "items": reference("text"),
                },
            }),
            &[
                "issuer",
                "client_id",
                "client_secret",
                "redirect",
                "max_age_s",
                "person_ttl_ms",
                "subject",
            ],
        );
        required.push("identity");
    }
    if !settles.is_empty() {
        let change = object(
            json!({
                "replaces": {
                    "description": "The value the store holds.",
                    "$ref": "#/$defs/text",
                },
            }),
            &["replaces"],
        );
        let each: serde_json::Map<String, serde_json::Value> = settles
            .iter()
            .map(|name| ((*name).to_string(), change.clone()))
            .collect();
        properties["settled"] = object(each.into(), &[]);
        properties["settled"]["description"] = json!(
            "The values the store holds this server to that are changed for good, each by the one \
             it replaces: whoever acts for a person signs in again."
        );
    }
    if !server.seams.is_empty() {
        let each: serde_json::Map<String, serde_json::Value> = server
            .seams
            .keys()
            .map(|seam| (seam.clone(), json!(true)))
            .collect();
        properties["seams"] = object(each.into(), &[]);
    }
    let mut schema = object(properties, &required);
    schema["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
    schema["title"] = json!(format!("The configuration of the server {name}"));
    schema["$defs"] = json!({
        "text": { "type": "string", "minLength": 1 },
        "path": {
            "description": "A path; one that is not absolute is taken from the directory of the \
                            configuration file.",
            "type": "string",
            "minLength": 1,
        },
        "count": { "type": "integer", "minimum": 1 },
        "key": {
            "description": "32 bytes, as hexadecimal digits.",
            "type": "string",
            "pattern": "^[0-9A-Fa-f]{64}$",
        },
        "secret": {
            "description": "Where a secret is kept: a file its owner alone may read, or an \
                            environment variable.",
            "oneOf": [
                object(json!({ "file": reference("path") }), &["file"]),
                object(json!({ "variable": reference("text") }), &["variable"]),
            ],
        },
    });
    schema
}

/// The configuration of one address.
fn listener_schema(door: &Door<'_>, pins: Option<KeyPins>) -> serde_json::Value {
    use serde_json::json;
    let reference = |definition: &str| json!({ "$ref": format!("#/$defs/{definition}") });
    let keyed = || json!({ "type": "object", "additionalProperties": reference("key") });
    let mut properties = json!({
        "address": {
            "description": "The address taken in place of the declared one.",
            "$ref": "#/$defs/text",
        },
        "certificate": object(
            json!({ "chain": reference("path"), "key": reference("path") }),
            &["chain", "key"],
        ),
    });
    let mut required = Vec::new();
    let own: &[&str] = match door.accepts {
        Accepts::Https { .. } => {
            properties["base_path"] = reference("text");
            &["max_exchanges", "max_exchanges_per_client"]
        }
        Accepts::HttpApi => {
            properties["tokens"] = json!({
                "description": "The tokens a request is taken with: any one of them, so that an \
                                old one and a new one stand together while the client changes over.",
                "type": "array",
                "minItems": 1,
                "items": reference("secret"),
            });
            required.push("tokens");
            &["max_requests"]
        }
    };
    let shared = [
        "max_connections",
        "max_connections_per_address",
        "retry_after_ms",
        "handshake_timeout_ms",
        "header_timeout_ms",
        "body_timeout_ms",
    ];
    for bound in own.iter().chain(&shared) {
        properties[*bound] = reference("count");
    }
    if door.authenticator() == Some("mtls") {
        properties["client_authorities"] = reference("path");
        properties["certificates"] = keyed();
        required.extend(["certificate", "client_authorities", "certificates"]);
    }
    if pins == Some(KeyPins::Registered) {
        properties["registered_keys"] = keyed();
        required.push("registered_keys");
    }
    object(properties, &required)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::deploy::parse_deploy_str;

    /// A device of two keyed pools, `orders` behind an address and `stock`, a machine that is no
    /// pool, `clock`, and the server `desk` whose entry is `server`.
    fn deployment(server: &str) -> String {
        format!(
            r##"version: "1.0"
topology:
  host:
    machines:
      orders:
        source: orders.scxml
        sessions: {{ key_from: data.order, idle_ms: 60000 }}
        journal: true
        bindings:
          "#shop": {{ transport: https, listen: "127.0.0.1:9443", authenticator: install }}
      stock:
        source: stock.scxml
        sessions: {{ key_from: client, idle_ms: 60000 }}
      tally:
        source: tally.scxml
        sessions: {{ key_from: none, idle_ms: 60000 }}
        follows: [orders]
      clock:
        source: clock.scxml
    servers:
      desk:
{server}  shop:
    machines:
      shop:
        source: shop.scxml
        bindings:
          "#orders": {{ transport: https, url: "https://orders.example", authenticator: install }}
"##
        )
    }

    /// The entry of a server of `orders` and `stock`, a line for each key.
    const SERVER: &str = "        machines: [orders, stock]
        lease: { ttl_ms: 15000, renew_every_ms: 5000 }
        store: clear
        stop_within_ms: 20000
";

    fn refusal(yaml: &str) -> InvalidServerPayload {
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidServer(refusal)) => *refusal,
            other => panic!("{yaml}: expected InvalidServer, got {other:?}"),
        }
    }

    /// What the deployment alone decides of a server is refused on the key it breaks, and on the
    /// machine of the list it is of. Red if one of them is taken, or refused on another key.
    #[test]
    fn a_server_is_refused_on_the_key_it_breaks() {
        parse_deploy_str(&deployment(SERVER)).expect("a server as it is written");
        let with = |line: &str| format!("{SERVER}        {line}\n");
        let instead = |from: &str, to: &str| {
            assert!(SERVER.contains(from), "{from}");
            SERVER.replace(from, to)
        };
        for (server, keys, value, says) in [
            (
                instead("renew_every_ms: 5000", "renew_every_ms: 15000"),
                "lease.renew_every_ms",
                None,
                "over before it is renewed",
            ),
            (
                instead("ttl_ms: 15000", "ttl_ms: 0"),
                "lease.ttl_ms",
                None,
                "it holds 1 to",
            ),
            (
                instead("stop_within_ms: 20000", "stop_within_ms: 0"),
                "stop_within_ms",
                None,
                "it holds 1 to",
            ),
            (
                instead("[orders, stock]", "[]"),
                "machines",
                None,
                "names no machine",
            ),
            (
                instead("[orders, stock]", "[orders, shop]"),
                "machines",
                Some("shop"),
                "no machine of the device",
            ),
            (
                instead("[orders, stock]", "[orders, orders]"),
                "machines",
                Some("orders"),
                "twice",
            ),
            (
                instead("[orders, stock]", "[clock]"),
                "machines",
                Some("clock"),
                "no keyed pool",
            ),
            (
                instead("[orders, stock]", "[orders, tally]"),
                "read_every_ms",
                None,
                "'tally' follows a journal",
            ),
            (
                with("read_every_ms: 20"),
                "read_every_ms",
                None,
                "nothing reads",
            ),
            (
                with("key_pins: first_use"),
                "key_pins",
                None,
                "nothing reads",
            ),
            (
                with("destinations: []"),
                "destinations",
                None,
                "lists no destination",
            ),
            (
                with(r#"destinations: [{ url: "ftp://a.example" }]"#),
                "destinations",
                None,
                "neither https:// nor http://",
            ),
            (
                with(r#"destinations: [{ url: "https://a.example/path" }]"#),
                "destinations",
                None,
                "no part of a server's name",
            ),
            (
                with(r#"destinations: [{ url: "https://a.example", reaching: [10.0.0.0/33] }]"#),
                "destinations",
                None,
                "'10.0.0.0/33'",
            ),
            (
                with("exchanges: { idempotency_window_ms: 1000, jitter_pct: 101 }"),
                "exchanges.jitter_pct",
                None,
                "it is 101",
            ),
            (with("audit: {}"), "audit", None, "names no stream"),
            (
                with("audit: { access: { checkpoint_every: 1, retain_days: 0, personal: clear } }"),
                "audit.access.retain_days",
                None,
                "it is 0",
            ),
            (with("blob_bytes: 0"), "blob_bytes", None, "it holds 1 to"),
            (
                with(r#"seams: { tracker: { body: "a b", world: "parts::Source" } }"#),
                "seams.tracker.body",
                None,
                "'a b'",
            ),
            (
                with("seam_threads: 0"),
                "seam_threads",
                None,
                "it holds 1 to",
            ),
        ] {
            let refused = refusal(&deployment(&server));
            assert_eq!(
                (refused.keys.join("."), refused.value.as_deref()),
                (keys.to_string(), value),
                "{server}{refused:?}"
            );
            assert!(refused.reason.contains(says), "{says}: {}", refused.reason);
        }
    }

    /// A server's program runs on a general-purpose operating system, so its machine is placed on a
    /// platform of one, or on none said. Red if a machine placed on a microcontroller is taken: it
    /// would be generated to keep its collections in itself, on the stack of a server's thread.
    #[test]
    fn a_machine_of_a_server_is_placed_where_a_server_runs() {
        let placed = |platform: &str| {
            deployment(SERVER).replace(
                "        source: stock.scxml\n",
                &format!("        source: stock.scxml\n        platform: {platform}\n"),
            )
        };
        parse_deploy_str(&placed("{ class: ap, os: linux }")).expect("a hosted system");
        let refused = refusal(&placed("{ class: mcu, os: rtos }"));
        assert_eq!(
            (refused.keys.join("."), refused.value.as_deref()),
            ("machines".to_string(), Some("stock"))
        );
        assert!(
            refused.reason.contains("`class: mcu`") && refused.reason.contains("class: ap"),
            "{}",
            refused.reason
        );
    }

    /// ADR 0238, order step 8, item 12: a machine's `limits:` moves no named bound, and nothing a
    /// server is generated from reads one, so a server's machine that writes some is refused, each
    /// by its name. A machine no server serves is not: its collections are generated apart. Red if
    /// a limit nobody reads is taken, which its author believes is held.
    #[test]
    fn a_limit_nothing_of_a_server_reads_is_refused_by_name() {
        let limited = |machine: &str| {
            let source = format!("        source: {machine}.scxml\n");
            let yaml = deployment(SERVER);
            assert!(yaml.contains(&source), "{source}");
            yaml.replace(
                &source,
                &format!("{source}        limits: {{ scim_accounts: 16384, rows: 2 }}\n"),
            )
        };
        parse_deploy_str(&limited("clock")).expect("a machine no server serves");
        let refused = refusal(&limited("stock"));
        assert_eq!(
            (refused.keys.join("."), refused.value.as_deref()),
            ("machines".to_string(), Some("stock"))
        );
        assert!(
            refused.reason.contains("`rows`, `scim_accounts`")
                && refused.reason.contains("--limits"),
            "{}",
            refused.reason
        );
    }

    /// docs/adr/0116, the amendment of 2026-12-27: `members.person` stands on an open machine
    /// exactly where a server the deployment generates is proved the person its instances act for,
    /// so that nobody is let in for nobody unsaid, and nobody believes a proof is asked where none
    /// is. Red if either is taken, or if a server is told of the persons of another's.
    #[test]
    fn a_person_is_said_of_an_open_machine_exactly_where_a_server_is_proved_one() {
        let deployed = |person: &str, sign: &str, served: &str| {
            format!(
                r##"version: "1.0"
topology:
  host:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.key, idle_ms: 60000 }}
        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", authenticator: key, fresh_ms: 60000{sign}, receipt: durable }}
      stock:
        source: stock.scxml
        sessions: {{ key_from: data.key, idle_ms: 60000 }}
    servers:
      desk:
        machines: [{served}]
        lease: {{ ttl_ms: 15000, renew_every_ms: 5000 }}
        store: clear
        stop_within_ms: 20000
{pins}  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4{person} }}
        persistence: checkpoint
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example", authenticator: key, verify: rooms, receipt: durable }}
"##,
                pins = if served == "rooms" {
                    "        key_pins: first_use\n"
                } else {
                    ""
                }
            )
        };
        const SIGNED: &str = ", sign: rooms-key";
        const REQUIRED: &str = ", person: { login_ms: 1000, proof: required }";
        let cfg = parse_deploy_str(&deployed(REQUIRED, SIGNED, "rooms")).expect("a server proved");
        let desk = declared(&cfg, "desk").expect("the server");
        assert_eq!(
            desk.people(),
            BTreeMap::from([(
                "phone",
                PersonConfig {
                    login_ms: 1_000,
                    proof: PersonProof::Required,
                }
            )])
        );
        let [said] = &desk.notices()[..] else {
            panic!("{:?}", desk.notices());
        };
        assert!(
            said.contains("'phone'") && said.contains("`signIn()`") && said.contains("`prove`"),
            "{said}"
        );
        let accepted = REQUIRED.replace("required", "accepted");
        let cfg = parse_deploy_str(&deployed(&accepted, SIGNED, "rooms")).expect("a server proved");
        let desk = declared(&cfg, "desk").expect("the server");
        assert_eq!(desk.people().len(), 1);
        assert!(desk.notices().is_empty(), "{:?}", desk.notices());

        for (person, sign, served, says) in [
            ("", SIGNED, "rooms", "no `person:` says"),
            (REQUIRED, "", "rooms", "names no `sign:`"),
            (REQUIRED, SIGNED, "stock", "no server (`servers:`) serves"),
        ] {
            match parse_deploy_str(&deployed(person, sign, served)) {
                Err(DeployError::InvalidMembers {
                    machine,
                    field,
                    reason,
                }) => {
                    assert_eq!((machine.as_str(), field), ("phone", Some("person")));
                    assert!(reason.contains(says), "{says}: {reason}");
                }
                other => panic!("{says}: expected InvalidMembers, got {other:?}"),
            }
        }
        parse_deploy_str(&deployed("", "", "rooms")).expect("a server proved nobody");
        parse_deploy_str(&deployed("", SIGNED, "stock")).expect("a machine no server serves");
    }

    /// A refusal stands on the line of the key it is of. Red if its path leads elsewhere, or
    /// nowhere.
    #[test]
    fn a_refusal_stands_where_the_deployment_wrote_the_key() {
        let yaml = deployment(&SERVER.replace("[orders, stock]", "[orders, clock]"));
        let refused = DeployError::InvalidServer(Box::new(refusal(&yaml)));
        let mark = refused.mark_in(&yaml).expect("the key is written");
        let line = yaml
            .lines()
            .position(|line| line.contains("machines: [orders, clock]"))
            .expect("written");
        assert_eq!(usize::try_from(mark.line).expect("a line"), line + 1);
    }

    /// One machine's sessions are one server's, one address leads to one machine and keeps one
    /// authenticator, and a name is one server's. Red if one of the four is taken.
    #[test]
    fn a_machine_an_address_and_a_name_are_one_servers() {
        let second = |name: &str, machines: &str| {
            format!(
                "{SERVER}      {name}:\n{}",
                SERVER.replace("[orders, stock]", machines)
            )
        };
        parse_deploy_str(&deployment(&second("back", "[tally]").replace(
            "machines: [tally]\n",
            "machines: [tally]\n        read_every_ms: 20\n",
        )))
        .expect("two servers of three machines");
        let refused = refusal(&deployment(&second("back", "[stock]")));
        assert!(
            refused.reason.contains("is served by"),
            "{}",
            refused.reason
        );

        let bound = |machine: &str, terms: &str| {
            deployment(SERVER).replace(
                &format!("        source: {machine}.scxml\n        sessions: {{ key_from: client, idle_ms: 60000 }}\n"),
                &format!(
                    "        source: {machine}.scxml\n        sessions: {{ key_from: client, idle_ms: 60000 }}\n        bindings:\n          \"#clock\": {{ transport: https, listen: \"127.0.0.1:9443\", {terms} }}\n"
                ),
            )
        };
        let refused = refusal(&bound("stock", "authenticator: install"));
        assert_eq!(refused.value.as_deref(), Some("stock"));
        assert!(refused.reason.contains("one address"), "{}", refused.reason);

        let named = deployment(SERVER).replace(
            "  shop:\n    machines:\n      shop:\n",
            &format!("  shop:\n    servers:\n      desk:\n{SERVER}    machines:\n      shop:\n"),
        );
        let refused = refusal(&named);
        assert!(refused.keys.is_empty(), "{refused:?}");
        assert!(
            refused.reason.contains("the same name"),
            "{}",
            refused.reason
        );
    }

    /// One machine may be bound over the store, accept an open machine, publish values and keep a
    /// journal, and its server is one server of them all, over a store left clear or a sealed one.
    /// Red if two of the four are refused together, or one of them for the form of the store.
    #[test]
    fn a_machine_bound_over_the_store_accepts_an_open_machine_and_publishes() {
        let joined = |store: &str, values: &str| {
            format!(
                r##"version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.room, idle_ms: 60000 }}
        journal: true
{values}        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", authenticator: key, fresh_ms: 60000, sign: rooms-key }}
          "#stock": {{ transport: store }}
      stock:
        source: stock.scxml
        sessions: {{ key_from: data.item, idle_ms: 60000 }}
        bindings:
          "#rooms": {{ transport: store }}
    servers:
      desk:
        machines: [rooms, stock]
        lease: {{ ttl_ms: 15000, renew_every_ms: 5000 }}
        store: {store}
        stop_within_ms: 20000
        read_every_ms: 20
        key_pins: first_use
  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4, max_subscriptions: 4 }}
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example", authenticator: key, verify: rooms-trust }}
"##
            )
        };
        let values = "        subscribable:
          - { value: board, audience: [phone], tombstones: 64, tombstone_retention_ms: 600000 }
";
        for store in ["clear", "sealed"] {
            parse_deploy_str(&joined(store, values))
                .unwrap_or_else(|error| panic!("one machine of all four, {store}: {error}"));
            let unsubscribed = joined(store, "").replace(", max_subscriptions: 4", "");
            parse_deploy_str(&unsubscribed)
                .unwrap_or_else(|error| panic!("all but the values, {store}: {error}"));
        }
    }

    /// A server keeps one pin of a name, so a peer proves its name to all its machines by one of
    /// the two authenticators that pin. Red if a peer that proves it by both is taken, whose second
    /// exchange every run would answer `401`, or if one that proves it to two machines by one of
    /// them is refused.
    #[test]
    fn a_peer_is_pinned_by_one_authenticator() {
        let bound = |orders: &str, stock: &str, server: &str| {
            deployment(server)
                .replace("authenticator: install", &format!("authenticator: {orders}"))
                .replace(
                    "        sessions: { key_from: client, idle_ms: 60000 }\n",
                    &format!(
                        "        sessions: {{ key_from: client, idle_ms: 60000 }}\n        bindings:\n          \"#shop\": {{ transport: https, listen: \"127.0.0.1:9444\", authenticator: {stock} }}\n"
                    ),
                )
                + &format!(
                    "          \"#stock\": {{ transport: https, url: \"https://stock.example\", authenticator: {stock} }}\n"
                )
        };
        let keyed = format!("{SERVER}        key_pins: first_use\n");
        parse_deploy_str(&bound("install", "install", SERVER)).expect("one secret of the shop");
        parse_deploy_str(&bound("key", "key", &keyed)).expect("one key of the shop");
        parse_deploy_str(&bound("bearer", "key", &keyed)).expect("a token is no pin");
        let refused = refusal(&bound("install", "key", &keyed));
        assert_eq!(
            (refused.keys.join("."), refused.value.as_deref()),
            ("machines".to_string(), Some("stock"))
        );
        assert!(
            refused.reason.contains("'#shop'") && refused.reason.contains("one pin of a name"),
            "{}",
            refused.reason
        );
    }

    /// A store keeps an instance of an open machine as one member, so one of the machines a store
    /// keeps binds the open machine: an instance of two would be fenced by the one from the other
    /// (sce-rust-mesh, `a_join_at_another_server_of_the_store_ends_the_incarnation_of_the_first`).
    /// The machines of one server are kept in one store, and so are those of two whose machines
    /// follow each other's journals or send to each other over it. Red if two of one store bind one
    /// open machine, or if two that bind one each, or two servers nothing joins, are refused.
    #[test]
    fn an_open_machine_is_bound_by_one_machine_of_a_store() {
        const NOTHING: [&str; 3] = [""; 3];
        // One server of both machines, or one of each; the machine whose instances join `stock`;
        // and what `rooms`, `stock` and the server of `stock` say beside.
        let deployed = |apart: bool, stock: &str, [of_rooms, of_stock, of_server]: [&str; 3]| {
            let server = |name: &str, machines: &str, more: &str| {
                format!(
                    "      {name}: {{ machines: [{machines}], lease: {{ ttl_ms: 15000, \
                     renew_every_ms: 5000 }}, store: clear, stop_within_ms: 20000, \
                     key_pins: first_use{more} }}\n"
                )
            };
            let servers = if apart {
                let reads = if of_rooms.contains("transport: store") {
                    of_server
                } else {
                    ""
                };
                server("desk", "rooms", reads) + &server("shelf", "stock", of_server)
            } else {
                server("desk", "rooms, stock", of_server)
            };
            let open = |name: &str, dialled: &[&str]| {
                let dialled: String = dialled
                    .iter()
                    .map(|to| {
                        format!(
                            "          \"#{to}\": {{ transport: https, \
                             url: \"https://{to}.example\", authenticator: key }}\n"
                        )
                    })
                    .collect();
                format!(
                    "      {name}:\n        source: {name}.scxml\n        instances: open\n        \
                     members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }}\n        \
                     bindings:\n{dialled}"
                )
            };
            let handsets = if stock == "phone" {
                open("phone", &["rooms", "stock"])
            } else {
                open("phone", &["rooms"]) + &open(stock, &["stock"])
            };
            format!(
                r##"version: "1.0"
topology:
  host:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.key, idle_ms: 60000 }}
        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", authenticator: key, fresh_ms: 60000 }}
{of_rooms}      stock:
        source: stock.scxml
        sessions: {{ key_from: data.key, idle_ms: 60000 }}
        bindings:
          "#{stock}": {{ transport: https, listen: "127.0.0.1:9444", authenticator: key, fresh_ms: 60000 }}
{of_stock}    servers:
{servers}  handset:
    machines:
{handsets}"##
            )
        };
        const FOLLOWED: [&str; 3] = [
            "        journal: true\n",
            "        follows: [rooms]\n",
            ", read_every_ms: 250",
        ];
        const SENT_TO: [&str; 3] = [
            "          \"#stock\": { transport: store }\n",
            "          \"#rooms\": { transport: store }\n",
            ", read_every_ms: 250",
        ];
        for joined in [NOTHING, FOLLOWED, SENT_TO] {
            for apart in [false, true] {
                parse_deploy_str(&deployed(apart, "tablet", joined)).expect("an open machine each");
            }
        }
        parse_deploy_str(&deployed(true, "phone", NOTHING))
            .expect("two servers nothing joins, each with a store of its own");

        for (apart, joined, by, shared) in [
            (false, NOTHING, "desk", "one server keeps both"),
            (
                true,
                FOLLOWED,
                "shelf",
                "their servers 'shelf' and 'desk' meet in one",
            ),
            (
                true,
                SENT_TO,
                "shelf",
                "their servers 'shelf' and 'desk' meet in one",
            ),
        ] {
            let refused = refusal(&deployed(apart, "phone", joined));
            assert_eq!(
                (
                    refused.server.as_str(),
                    refused.keys.join("."),
                    refused.value.as_deref()
                ),
                (by, "machines".to_string(), Some("stock"))
            );
            assert!(
                refused
                    .reason
                    .contains("'stock' and 'rooms' both bind the open machine 'phone'")
                    && refused.reason.contains(shared),
                "{}",
                refused.reason
            );
        }
    }

    /// A destination is read as its origin, the port its scheme's where none is written and an
    /// address of IPv6 without its brackets. Red if a part of it is read otherwise.
    #[test]
    fn a_destination_is_an_origin() {
        for (url, (scheme, host, port)) in [
            ("https://api.example", ("https", "api.example", 443)),
            ("http://127.0.0.1:9090", ("http", "127.0.0.1", 9090)),
            ("https://*.example:8443", ("https", "*.example", 8443)),
            ("https://[2001:db8::1]:8443", ("https", "2001:db8::1", 8443)),
            ("http://[::1]", ("http", "::1", 80)),
        ] {
            assert_eq!(Origin::of(url), Ok(Origin { scheme, host, port }), "{url}");
        }
        for url in [
            "api.example",
            "https://",
            "https://api.example:0",
            "https://api.example:port",
            "https://api.example?q",
            "https://user@api.example",
        ] {
            assert!(Origin::of(url).is_err(), "{url}");
        }
    }

    fn part(machine: &str, operations: &[&str]) -> MachinePart {
        MachinePart {
            machine: machine.to_string(),
            document: machine.to_string(),
            module: format!("{machine}_sm"),
            operations: operations.iter().map(|name| (*name).to_string()).collect(),
            seams: Vec::new(),
            waits: false,
            blobs: false,
            makes_blobs: None,
            configured: false,
            settled: Vec::new(),
        }
    }

    fn generated(server: &str, parts: &[MachinePart]) -> Result<GeneratedOutput, MeshError> {
        generated_of(&deployment(server), parts)
    }

    fn generated_of(yaml: &str, parts: &[MachinePart]) -> Result<GeneratedOutput, MeshError> {
        let cfg = parse_deploy_str(yaml).expect("a deployment");
        let templates = crate::locate_template_base().expect("the templates");
        declared(&cfg, "desk").expect("declared").generate(
            parts,
            &["orders_sm.rs", "a-b.rs", "orders.json"],
            "deploy.yaml",
            &templates,
        )
    }

    /// The refusal of the declaration `server` for the machines `parts`.
    fn refused_of(server: &str, parts: &[MachinePart]) -> InvalidServerPayload {
        match generated(server, parts) {
            Err(MeshError::Deploy(refusal)) => match *refusal {
                DeployError::InvalidServer(refusal) => *refusal,
                other => panic!("{server}: expected InvalidServer, got {other:?}"),
            },
            other => panic!("{server}: expected InvalidServer, got {other:?}"),
        }
    }

    /// What a machine's document asks of its server is a key the server writes, and a key no
    /// machine asks for is refused, so what is written is what the program does. Red if a key is
    /// left out or written unread and the root is generated.
    #[test]
    fn a_key_is_written_exactly_when_a_machine_asks_for_it() {
        let refused = refused_of;
        let quiet = [part("orders", &[]), part("stock", &[])];
        generated(SERVER, &quiet).expect("a server whose machines start no operation");
        for (key, line, asking) in [
            (
                "destinations",
                "destinations: public_internet",
                part("stock", &["sce-host-http-fetch"]),
            ),
            (
                "audit",
                "audit: { access: { checkpoint_every: 0, retain_days: 1, personal: clear } }",
                part("stock", &[crate::forge::audit_entry::AUDIT_APPEND]),
            ),
            (
                "blob_bytes",
                "blob_bytes: 4096",
                MachinePart {
                    makes_blobs: Some(standard_host::BLOB_PUT),
                    ..part("stock", &[standard_host::BLOB_PUT])
                },
            ),
            (
                "seam_threads",
                "seam_threads: 2",
                MachinePart {
                    waits: true,
                    ..part("stock", &[])
                },
            ),
        ] {
            let asked = [part("orders", &[]), asking];
            let written = format!("{SERVER}        {line}\n");
            let refusal = refused(SERVER, &asked);
            assert_eq!(refusal.keys, [key]);
            assert!(refusal.reason.contains("'stock'"), "{}", refusal.reason);
            generated(&written, &asked).expect("the key a machine asks for");
            assert_eq!(refused(&written, &quiet).keys, [key]);
        }
        // An exchange is a request, so it needs where it may go as well as what it is held to.
        let exchange = [
            part("orders", &[]),
            part("stock", &["sce-host-http-exchange"]),
        ];
        let destined = format!("{SERVER}        destinations: public_internet\n");
        assert_eq!(refused(&destined, &exchange).keys, ["exchanges"]);

        let seam = MachinePart {
            seams: vec![HostSeam {
                name: "tracker".into(),
                accessor: "source".into(),
                unit: "tracker".into(),
                calls: "TrackerCalls".into(),
                caller: "TrackerCaller".into(),
                waits: false,
            }],
            ..part("stock", &[])
        };
        let given = format!(
            "{SERVER}        seams: {{ tracker: {{ body: \"parts::Pull\", world: \"parts::Source\" }} }}\n"
        );
        let calling = [part("orders", &[]), seam];
        assert_eq!(refused(SERVER, &calling).keys, ["seams", "tracker"]);
        assert_eq!(refused(&given, &quiet).keys, ["seams", "tracker"]);
        let output = generated(&given, &calling).expect("a seam with its parts");
        let root = &output.files[0].1;
        assert!(
            root.contains(
                "source: tracker::TrackerCaller<parts::Pull, parts::Source, fn() -> u64>"
            ),
            "{root}"
        );
        assert!(
            root.contains("site.world::<parts::Source>(\"tracker\")?"),
            "{root}"
        );
    }

    /// What the deployment states of a credential is refused on the key it breaks: a kind without
    /// what it reads or with what it does not, a server no destination lets a request reach, and a
    /// URL that holds a user, whose text, which may hold a password, is not repeated. Red if one is
    /// taken: each request that names the credential would fail once the server runs.
    #[test]
    fn a_credential_is_refused_on_the_key_it_breaks() {
        let credential = |stated: &str| {
            deployment(&format!(
                "{SERVER}        destinations: [{{ url: \"https://*.example.com\" }}, \
                 {{ url: \"https://auth.example:8443\" }}]
        exchanges: {{ idempotency_window_ms: 1000, jitter_pct: 0 }}
        credentials: {{ api: {{ {stated} }} }}
"
            ))
        };
        let origins = r#"origins: ["https://API.example.com."]"#;
        let endpoint = r#"endpoint: { url: "https://auth.example:8443/token?a=1", client_id: desk, refresh_before_s: 60 }"#;
        for taken in [
            format!("kind: bearer, {origins}"),
            format!("kind: basic, user: desk, {origins}"),
            format!("kind: header, field: X-Api-Key, {origins}"),
            format!("kind: oauth2-client-credentials, {endpoint}, scope: items, {origins}"),
            format!("kind: oauth2-refresh, {endpoint}, {origins}"),
        ] {
            parse_deploy_str(&credential(&taken)).expect(&taken);
        }
        let refresh_at = |url: &str| {
            format!(
                "kind: oauth2-refresh, {origins}, endpoint: {{ url: \"{url}\", client_id: desk, \
                 refresh_before_s: 60 }}"
            )
        };
        for (stated, keys, says) in [
            (
                format!("kind: bearer, user: desk, {origins}"),
                &["user"][..],
                "reads none",
            ),
            (
                format!("kind: basic, {origins}"),
                &["user"][..],
                "no default",
            ),
            (
                format!("kind: basic, user: \"a:b\", {origins}"),
                &["user"][..],
                "no colon",
            ),
            (
                format!("kind: header, {origins}"),
                &["field"][..],
                "no default",
            ),
            (
                format!("kind: header, field: X Api, {origins}"),
                &["field"][..],
                "no name",
            ),
            (
                format!("kind: header, field: Cookie, {origins}"),
                &["field"][..],
                "the host writes",
            ),
            (
                format!("kind: oauth2-refresh, {origins}"),
                &["endpoint"][..],
                "no default",
            ),
            (
                format!("kind: oauth2-refresh, scope: items, {endpoint}, {origins}"),
                &["scope"][..],
                "reads none",
            ),
            (
                format!(
                    "kind: oauth2-client-credentials, resource: \"https://a.example/#b\", \
                     {endpoint}, {origins}"
                ),
                &["resource"][..],
                "no fragment",
            ),
            (
                refresh_at("http://auth.example:8443/token"),
                &["endpoint", "url"][..],
                "https://",
            ),
            (
                refresh_at("https://auth.example/token"),
                &["endpoint", "url"][..],
                "`destinations:`",
            ),
            (
                refresh_at("https://desk:hunter2@auth.example:8443/token"),
                &["endpoint", "url"][..],
                "holds a user",
            ),
            (
                "kind: bearer, origins: []".to_string(),
                &["origins"][..],
                "no server",
            ),
            (
                r#"kind: bearer, origins: ["https://example.com"]"#.to_string(),
                &["origins"][..],
                "`destinations:`",
            ),
            (
                r#"kind: bearer, origins: ["https://api.example.com:444"]"#.to_string(),
                &["origins"][..],
                "`destinations:`",
            ),
            (
                r#"kind: bearer, origins: ["http://api.example.com"]"#.to_string(),
                &["origins"][..],
                "`destinations:`",
            ),
            (
                r#"kind: bearer, origins: ["https://api.example.com/items"]"#.to_string(),
                &["origins"][..],
                "a path",
            ),
            (
                r#"kind: bearer, origins: ["https://*.example.com"]"#.to_string(),
                &["origins"][..],
                "many servers",
            ),
            (
                r#"kind: bearer, origins: ["https://desk:hunter2@api.example.com"]"#.to_string(),
                &["origins"][..],
                "holds a user",
            ),
        ] {
            let refused = refusal(&credential(&stated));
            assert_eq!(refused.keys[..2], ["credentials", "api"], "{stated}");
            assert_eq!(refused.keys[2..], *keys, "{stated}");
            assert!(
                refused.reason.contains(says),
                "{stated}: {}",
                refused.reason
            );
            assert!(!refused.reason.contains("hunter2"), "{}", refused.reason);
        }
        // A secret is no key of a credential, and what is refused does not repeat it.
        for key in ["secret", "token", "password"] {
            let written = credential(&format!("kind: bearer, {key}: hunter2, {origins}"));
            let refused = parse_deploy_str(&written).expect_err("no key of a credential");
            assert!(!refused.to_string().contains("hunter2"), "{refused}");
        }
    }

    /// The root states each credential as the deployment does, and the configuration asks where its
    /// secrets are kept: one for each, and a refresh token for the kind that redeems one. Red if the
    /// configuration may leave one out, or states where the secret of a kind that has none is.
    #[test]
    fn a_servers_credentials_ask_where_their_secrets_are_kept() {
        let entry = format!(
            "{SERVER}        destinations: public_internet
        exchanges: {{ idempotency_window_ms: 1000, jitter_pct: 0 }}
        credentials:
          board: {{ kind: header, field: X-Api-Key, origins: [\"https://board.example\"] }}
          tracker:
            kind: oauth2-refresh
            origins: [\"https://tracker.example\", \"https://tracker.example:8443\"]
            endpoint: {{ url: \"https://auth.example/token\", client_id: desk, refresh_before_s: 60 }}
"
        );
        let exchanging = [
            part("orders", &["sce-host-http-exchange"]),
            part("stock", &[]),
        ];
        let output = generated(&entry, &exchanging).expect("a server that presents credentials");
        let root = &output.files[0].1;
        for line in [
            "name: \"board\",\n            kind: sce_rust_server::declaration::Presented::Header {\n",
            "field: \"X-Api-Key\",",
            "kind: sce_rust_server::declaration::Presented::Refresh {\n",
            "url: \"https://auth.example/token\",",
            "client_id: \"desk\",",
            "refresh_before_s: 60,",
            "origins: &[\"https://tracker.example\", \"https://tracker.example:8443\"],",
        ] {
            assert!(root.contains(line), "{line} in {root}");
        }
        let schema: serde_json::Value = serde_json::from_str(&output.files[1].1).expect("JSON");
        assert!(schema["required"]
            .as_array()
            .expect("a list")
            .contains(&serde_json::json!("credentials")));
        let asked = &schema["properties"]["credentials"];
        assert_eq!(asked["required"], serde_json::json!(["board", "tracker"]));
        assert_eq!(
            asked["properties"]["board"]["required"],
            serde_json::json!(["secret"])
        );
        assert_eq!(
            asked["properties"]["tracker"]["required"],
            serde_json::json!(["secret", "refresh_token"])
        );
        assert_eq!(
            asked["properties"]["tracker"]["properties"]["refresh_token"],
            serde_json::json!({ "$ref": "#/$defs/secret" })
        );

        // A server that makes no exchange presents nothing.
        let quiet = [part("orders", &[]), part("stock", &[])];
        let alone = format!(
            "{SERVER}        credentials: {{ board: {{ kind: bearer, origins: \
             [\"https://board.example\"] }} }}\n"
        );
        assert_eq!(refused_of(&alone, &quiet).keys, ["credentials", "board"]);
        let output = generated(SERVER, &quiet).expect("a server of no request");
        assert!(output.files[0].1.contains("credentials: &[\n    ],"));
        assert!(!output.files[1].1.contains("credentials"));
    }

    /// The world of a seam is given the exchange exactly where its entry writes `exchanges: true`
    /// (docs/adr/0243, step 7): the root then makes each session's world of it, and the server names
    /// where its requests go, what they are held to and, by its configuration, the key its key ring
    /// is wrapped under. Red if the root opens such a world as one that makes none, or if a server
    /// whose world sends requests may leave one of the three out: a request kept under a key drawn
    /// by a ring of the process alone goes out under another after a restart, and is applied twice.
    #[test]
    fn a_seams_world_is_given_the_exchange_where_its_entry_says_so() {
        let seam = |waits| {
            [
                part("orders", &[]),
                MachinePart {
                    seams: vec![HostSeam {
                        name: "tracker".into(),
                        accessor: "source".into(),
                        unit: "tracker".into(),
                        calls: "TrackerCalls".into(),
                        caller: "TrackerCaller".into(),
                        waits,
                    }],
                    waits,
                    ..part("stock", &[])
                },
            ]
        };
        let entry = "        seams: { tracker: { body: \"parts::Pull\", world: \"parts::Source\", \
                     exchanges: true } }\n";
        let destinations = "        destinations: public_internet\n";
        let exchanges = "        exchanges: { idempotency_window_ms: 1000, jitter_pct: 0 }\n";
        let threads = "        seam_threads: 2\n";
        let written = |lines: &[&str]| format!("{SERVER}{}", lines.concat());

        let output = generated(
            &written(&[entry, destinations, exchanges, threads]),
            &seam(true),
        )
        .expect("a seam whose world makes exchanges");
        let root = &output.files[0].1;
        for line in [
            "source: tracker::TrackerCaller<parts::Pull, <parts::Source as \
             sce_rust_server::ExchangingWorld>::OfSession, fn() -> u64>",
            "site.exchanging_world::<parts::Source>(\"tracker\")?",
            "site.serve_exchanging::<stock_sm::StockPolicy<StockHost>, _>(",
            "move |exchange, slot| {",
            "sce_rust_server::ExchangingWorld::of_session(&tracker_world, exchange.clone()),",
            "site.serve::<orders_sm::OrdersPolicy, _>(",
            "keyring: true,",
        ] {
            assert!(root.contains(line), "{line} in {root}");
        }
        assert!(!root.contains("site.world::<"), "{root}");
        let schema: serde_json::Value = serde_json::from_str(&output.files[1].1).expect("JSON");
        assert!(schema["required"]
            .as_array()
            .expect("a list")
            .contains(&serde_json::json!("key_encryption_key")));

        for (left_out, given) in [
            ("destinations", [entry, exchanges, threads]),
            ("exchanges", [entry, destinations, threads]),
        ] {
            let refusal = refused_of(&written(&given), &seam(true));
            assert_eq!(refusal.keys, [left_out]);
            assert!(
                refusal.reason.contains("`seams.tracker`"),
                "{}",
                refusal.reason
            );
        }
        // A call that does not wait has no identity an exchange is made under.
        let refusal = refused_of(&written(&[entry, destinations, exchanges]), &seam(false));
        assert_eq!(refusal.keys, ["seams", "tracker", "exchanges"]);
    }

    /// The root names every Rust file of the set as a module, by a path where the file's stem is
    /// no name of one, states what the deployment declares, and is written with the schema of its
    /// configuration. Red if a file is left out, or a number is stated otherwise.
    #[test]
    fn the_root_names_the_set_and_states_the_declaration() {
        let output = generated(SERVER, &[part("stock", &[]), part("orders", &[])])
            .expect("a server as it is written");
        let names: Vec<&str> = output.files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["main.rs", "desk.config.schema.json"]);
        let root = &output.files[0].1;
        for said in [
            "pub mod orders_sm;",
            "#[path = \"a-b.rs\"]\npub mod a_b;",
            "name: \"desk\"",
            "lease_ttl_ms: 15000",
            "renew_every_ms: 5000",
            "sealed: false",
            "keyring: false",
            "read_every_ms: None",
            "listen: \"127.0.0.1:9443\"",
            "HttpsAuthenticator::Install",
            "http_response_head: sce_rust_server::NamedBounds::LIBRARY.http_response_head",
            "sce_rust_server::run(&DECLARED, assemble)",
        ] {
            assert!(root.contains(said), "{said}:\n{root}");
        }
        assert!(!root.contains("orders.json"), "{root}");
        // The server's order, whatever order the set was generated in.
        let at = |machine: &str| root.find(&format!("{machine}_mesh_peers::MACHINE"));
        assert!(at("orders") < at("stock"), "{root}");
        // Its marker names the server's key.
        let line = deployment(SERVER)
            .lines()
            .position(|line| line.trim() == "desk:")
            .expect("written")
            + 1;
        assert!(
            root.contains(&format!("SCE-MAP: deploy.yaml:{line} ")),
            "{root}"
        );
    }

    /// A server over a store in the clear is given a key-encryption key by its configuration where a
    /// machine of it starts an operation its host answers by its key ring, and holds none where none
    /// does. Red if an exchange, which draws the idempotency key of a request by it, or a token's
    /// issue is left out: the host would keep the ring in memory, and the process started after it
    /// send a kept request again under another key, which the other server applies a second time.
    #[test]
    fn a_server_holds_a_key_ring_for_each_operation_its_host_answers_by_one() {
        let ringed = [
            crate::forge::audit_entry::AUDIT_APPEND,
            "sce-host-credential-issue",
            "sce-host-http-exchange",
            "sce-host-key-derive",
            "sce-host-key-generate",
            "sce-host-key-import",
            "sce-host-key-public",
            "sce-host-key-retire",
        ];
        for standard in standard_host::TYPES {
            let operation = standard.invoke_type;
            let mut server = SERVER.to_string();
            if REQUESTS.contains(&operation) {
                server += "        destinations: public_internet\n";
            }
            if REQUESTS[1..].contains(&operation) {
                server += "        exchanges: { idempotency_window_ms: 1000, jitter_pct: 0 }\n";
            }
            if operation == crate::forge::audit_entry::AUDIT_APPEND {
                server += "        audit: { access: { checkpoint_every: 0, retain_days: 1, personal: clear } }\n";
            }
            let parts = [part("orders", &[]), part("stock", &[operation])];
            let output = generated(&server, &parts).expect("a server as it is written");
            let holds = ringed.contains(&operation);
            assert!(
                output.files[0].1.contains(&format!("keyring: {holds},")),
                "{operation}: {}",
                output.files[0].1
            );
            let schema: serde_json::Value = serde_json::from_str(&output.files[1].1).expect("JSON");
            assert_eq!(
                schema["required"]
                    .as_array()
                    .expect("a list")
                    .contains(&serde_json::json!("key_encryption_key")),
                holds,
                "{operation}"
            );
        }
    }

    /// docs/adr/0153, D3: a server of a machine that holds references to blobs is given a key-encryption
    /// key, whatever else it serves, since the handles of its blobs are made under a key of its ring.
    /// Red if it is not: the server refuses to start, asking for what its configuration has no place
    /// for.
    #[test]
    fn a_server_of_a_machine_that_holds_blobs_holds_a_key_ring() {
        for blobs in [false, true] {
            let holder = MachinePart {
                blobs,
                ..part("stock", &[])
            };
            let output = generated(SERVER, &[part("orders", &[]), holder])
                .expect("a server as it is written");
            assert!(
                output.files[0].1.contains(&format!("keyring: {blobs},")),
                "{}",
                output.files[0].1
            );
        }
    }

    /// A limit the build gives moves the bound the root serves the operations at. Red if the root
    /// states the library's number for one the build gave.
    #[test]
    fn a_named_bound_is_the_builds() {
        let limits = crate::limits::Limits::none()
            .with("mac_message", 512)
            .expect("a limit");
        let _scope = crate::limits::scope(&limits);
        let output = generated(SERVER, &[part("orders", &[]), part("stock", &[])])
            .expect("a server as it is written");
        let root = &output.files[0].1;
        assert!(root.contains("mac_message: 512,"), "{root}");
    }

    /// An address of `http_api` is one of the server's, and the tokens its client is taken with are
    /// the configuration's to place. Red if the address is left out of the root, if a configuration
    /// may leave the tokens out, or if it is asked for a setting of the other transport.
    #[test]
    fn an_api_is_an_address_opened_by_tokens() {
        const CLIENTS: &str = "sessions: { key_from: client, idle_ms: 60000 }\n";
        const ASKED: &str = "sessions: { key_from: none, idle_ms: 60000 }
        bindings:
          \"#requester\": { transport: http_api, listen: \"127.0.0.1:9444\", path: /v2, \
            authenticator: bearer }\n";
        let plain = deployment(SERVER);
        let yaml = plain.replace(CLIENTS, ASKED);
        assert_ne!(yaml, plain);
        let output = generated_of(&yaml, &[part("orders", &[]), part("stock", &[])])
            .expect("a server of both transports");
        let root = &output.files[0].1;
        let at = root
            .find("listen: \"127.0.0.1:9444\"")
            .unwrap_or_else(|| panic!("{root}"));
        let stated = root[at..].lines().nth(1).unwrap_or_default().trim();
        assert_eq!(
            stated,
            "accepts: sce_rust_server::declaration::Accepts::HttpApi,"
        );
        let schema: serde_json::Value = serde_json::from_str(&output.files[1].1).expect("JSON");
        let listeners = &schema["properties"]["listeners"];
        let api = &listeners["properties"]["127.0.0.1:9444"];
        assert_eq!(api["required"], serde_json::json!(["tokens"]));
        assert_eq!(api["properties"]["tokens"]["minItems"], 1);
        assert_eq!(api["properties"]["max_exchanges"], serde_json::Value::Null);
        assert_eq!(api["properties"]["base_path"], serde_json::Value::Null);
        assert!(api["properties"]["max_requests"].is_object(), "{api}");
        let https = &listeners["properties"]["127.0.0.1:9443"];
        assert_eq!(https["properties"]["tokens"], serde_json::Value::Null);
        assert!(https["properties"]["max_exchanges"].is_object(), "{https}");
    }

    /// The schema asks for what the declaration asks for and is closed to the rest. Red if a
    /// member the program needs is optional, or one it reads nothing of is admitted.
    #[test]
    fn the_schema_is_closed_to_what_the_declaration_asks_for() {
        let schema = |server: &str| -> serde_json::Value {
            let output = generated(server, &[part("orders", &[]), part("stock", &[])])
                .expect("a server as it is written");
            serde_json::from_str(&output.files[1].1).expect("JSON")
        };
        let clear = schema(SERVER);
        assert_eq!(
            clear["required"],
            serde_json::json!(["owner", "store", "listeners"])
        );
        assert_eq!(clear["additionalProperties"], false);
        assert_eq!(clear["properties"]["keys"], serde_json::Value::Null);
        assert_eq!(
            clear["properties"]["listeners"]["required"],
            serde_json::json!(["127.0.0.1:9443"])
        );
        let sealed = schema(&SERVER.replace("store: clear", "store: sealed"));
        assert_eq!(
            sealed["required"],
            serde_json::json!(["owner", "store", "key_encryption_key", "listeners"])
        );
    }
}
