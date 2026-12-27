// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The HTTP API binding, `transport: http_api` (docs/adr/0238, "Decided while building step 8",
//! items 2, 3 and 17; SCE_MESH.md §mesh-23): the machine's own protocol over HTTP, spoken by a
//! client that is not SCE's.
//!
//! The binding's peer is the client, which is no machine of the deployment. What a request holds is
//! one record of the standard library, [`REQUEST_RECORD`], and what answers it another,
//! [`ANSWER_RECORD`], so the build reads three things here: the binding's keys
//! ([`check_fields`], [`state`]), what the deployment says around it ([`validate_bindings`]), and
//! that the machine's document takes the one record and answers by the other ([`check_document`]).
//! The last also reads how much a request's record holds in this build, which the server refuses a
//! request past by itself, since a machine is told no value its document has no room for.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Serialize;
use serde_yaml_ng::Value;

use super::deploy::{BindingConfig, DeployConfig, MachineConfig};
use super::error::DeployError;
use super::target::TargetId;
use super::topology::{
    addressed_target, check_listen_endpoint, check_positive_u32, collect_transition_events,
    event_matches_any, https_rates, render_yaml_value, trusted_proxies, HttpsRates, TransportState,
    HTTPS_DEFAULT_MAX_BODY_BYTES,
};
use crate::forge::value_type::{ScopedRecord, TypeOf, ValueType};
use crate::model::{Action, SCXMLModel};

/// The binding's name in deploy.yaml (`transport:`).
pub const TRANSPORT: &str = "http_api";

/// The event one request of a client is.
pub const REQUEST_EVENT: &str = "service.request.http";

/// The event that answers it.
pub const ANSWER_EVENT: &str = "service.response.http";

/// The record a request is, of the standard library.
pub const REQUEST_RECORD: &str = "sce:std/http/http_request.scxml";

/// The record an answer is, of the standard library.
pub const ANSWER_RECORD: &str = "sce:std/http/http_answer.scxml";

/// The one authenticator the binding has: a token the deployment's configuration holds and the
/// client sends as `Authorization: Bearer <token>` (item 13).
const BEARER: &str = "bearer";

/// How long the server waits for the machine's answer when the binding sets no `answer_ms`.
pub const DEFAULT_ANSWER_MS: u32 = 10_000;

/// The limiters of the edge that mean something here, where a client proves no name: one for every
/// request of an address, one for those that failed to prove a token.
const LIMITERS: [&str; 2] = ["address", "failed_auth"];

/// The largest of each part of a request the machine's record holds, as this build bounds the
/// named bounds of [`REQUEST_RECORD`] (`limits:`). A request past one of the first nine is refused
/// by the server, and a body past one of the last three is told to the machine as too large.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HttpRequestBounds {
    /// The bytes of the method.
    pub method: u32,
    /// The segments of the path below the binding's own.
    pub segments: u32,
    /// The bytes of one of them, percent-decoded.
    pub segment: u32,
    /// The parameters of the query.
    pub parameters: u32,
    /// The bytes of a parameter's name, percent-decoded.
    pub parameter_name: u32,
    /// The bytes of its value.
    pub parameter: u32,
    /// The entity tags of `If-Match`, and of `If-None-Match`.
    pub tags: u32,
    /// The bytes of one of them.
    pub tag: u32,
    /// The bytes of the body's media type.
    pub media_type: u32,
    /// The values of the body.
    pub body_nodes: u32,
    /// The bytes of a member's name in it.
    pub body_name: u32,
    /// The bytes of a scalar's text in it.
    pub body_text: u32,
}

impl HttpRequestBounds {
    /// The bounds `record` states, the scope [`REQUEST_RECORD`] was read in; `None` when it is not
    /// that document, which has every field read here.
    fn of(record: &ScopedRecord) -> Option<Self> {
        let field = |record: &ScopedRecord, id: &str| -> Option<ValueType> {
            let (_, held) = record.fields.iter().find(|(name, _)| name == id)?;
            Some(held.clone())
        };
        let (method, path, query) = (
            field(record, "method")?,
            field(record, "path")?,
            field(record, "query")?,
        );
        let (tags, media_type, body) = (
            field(record, "if_match")?,
            field(record, "media_type")?,
            field(record, "body")?,
        );
        let (segment, segments) = list(&path)?;
        let (parameter, parameters) = held_record(record, &query)?;
        let (tag, tags) = list(&tags)?;
        let TypeOf::Optional { elem: media_type } = &media_type else {
            return None;
        };
        let (node, body_nodes) = held_record(record, &body)?;
        let place = field(node, "path")?;
        let (name, _) = list(&place)?;
        Some(Self {
            method: text(&method)?,
            segments,
            segment: text(segment)?,
            parameters,
            parameter_name: text(&field(parameter, "name")?)?,
            parameter: text(&field(parameter, "value")?)?,
            tags,
            tag: text(tag)?,
            media_type: text(media_type)?,
            body_nodes,
            body_name: text(name)?,
            body_text: text(&field(node, "text")?)?,
        })
    }
}

/// The bound of a text, in bytes.
fn text(held: &ValueType) -> Option<u32> {
    let TypeOf::Text { max } = held else {
        return None;
    };
    Some(max.max)
}

/// What a list holds, and at most how many of it.
fn list(held: &ValueType) -> Option<(&ValueType, u32)> {
    let TypeOf::List { elem, max } = held else {
        return None;
    };
    Some((elem, max.max))
}

/// The record a list of records holds, read in the scope of `record`, whose field it is, and at
/// most how many of it.
fn held_record<'r>(record: &'r ScopedRecord, held: &ValueType) -> Option<(&'r ScopedRecord, u32)> {
    let (elem, max) = list(held)?;
    let TypeOf::Record { alias } = elem else {
        return None;
    };
    Some((record.scope.records.get(alias)?, max))
}

/// Check the keys of a binding of this transport: the field at fault and why. Which keys there
/// are, and that `listen`, `path` and `authenticator` are written, is the registry's
/// ([`crate::mesh::transport::lookup`]).
///
///   - `listen`: `host:port`, the port a number from 1 to 65535;
///   - `path`: where the machine's API begins, an absolute path as it stands in a request target:
///     `/`, or segments of letters, digits and `-`, `.`, `_`, `~`, none of them empty, `.` or `..`;
///   - `authenticator`: `bearer`, the only one: the others prove a name in a mailbox's path, and
///     this path has none;
///   - `max_body_bytes`: a positive integer;
///   - `answer_ms`: a positive integer that fits a u32;
///   - `rate` and `trusted_proxies`: as on an `https` binding, of the limiters [`LIMITERS`] names.
///
/// The keys and their defaults are SCE_MESH.md §mesh-23.2's.
pub(super) fn check_fields(extra: &HashMap<String, Value>) -> Result<(), (&'static str, String)> {
    type Check = fn(&Value) -> Result<(), String>;
    let checks: [(&'static str, Check); 7] = [
        ("listen", check_listen_endpoint),
        ("path", check_path),
        ("authenticator", |v| match v.as_str() {
            Some(BEARER) => Ok(()),
            _ => Err(format!(
                "must be `bearer`: the client proves a token the server's configuration holds, \
                 and has no name another authenticator would prove (got {})",
                render_yaml_value(v)
            )),
        }),
        ("max_body_bytes", |v| match v.as_u64() {
            Some(n) if n > 0 => Ok(()),
            _ => Err(format!(
                "must be a positive integer (got {})",
                render_yaml_value(v)
            )),
        }),
        ("answer_ms", check_positive_u32),
        ("rate", |v| rates(v).map(|_| ())),
        ("trusted_proxies", |v| trusted_proxies(v).map(|_| ())),
    ];
    for (field, check) in checks {
        if let Some(written) = extra.get(field) {
            check(written).map_err(|reason| (field, reason))?;
        }
    }
    Ok(())
}

/// Check `path` is an absolute path a request target carries as it stands: `/`, or `/` and segments
/// of unreserved characters (RFC 3986 section 2.3), none empty and none `.` or `..`, which a client
/// removes before it asks (section 5.2.4).
fn check_path(value: &Value) -> Result<(), String> {
    let path = value.as_str().ok_or_else(|| {
        format!(
            "must be an absolute path as a text (got {})",
            render_yaml_value(value)
        )
    })?;
    let Some(below) = path.strip_prefix('/') else {
        return Err(format!("must begin with `/` (got '{path}')"));
    };
    if below.is_empty() {
        return Ok(());
    }
    for segment in below.split('/') {
        let plain = segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'));
        if segment.is_empty() || matches!(segment, "." | "..") || !plain {
            return Err(format!(
                "must be `/`, or segments of A-Z a-z 0-9 - . _ ~ each after a `/`, none empty, \
                 `.` or `..` (got '{path}')"
            ));
        }
    }
    Ok(())
}

/// The limiters the binding's `rate:` declares: those of an `https` binding, of which a client's
/// name and a name taken for the first time limit nothing here and are refused.
fn rates(value: &Value) -> Result<HttpsRates, String> {
    let limiters = LIMITERS.map(|l| format!("`{l}`")).join(" and ");
    match value.as_mapping() {
        None if value.as_str() != Some("none") => {
            return Err(format!(
                "must be `none` or a map of {limiters} and `max_tracked` (got {})",
                render_yaml_value(value)
            ));
        }
        None => {}
        Some(map) => {
            let unread = map.keys().find(|key| {
                !key.as_str()
                    .is_some_and(|k| k == "max_tracked" || LIMITERS.contains(&k))
            });
            if let Some(key) = unread {
                return Err(format!(
                    "names `{}`, which limits nothing here, where a client has no name; the \
                     limiters are {limiters} and the bound is `max_tracked`",
                    render_yaml_value(key)
                ));
            }
        }
    }
    https_rates(value).map(of_no_name)
}

/// `rates` without the limiters of a client's name.
fn of_no_name(rates: HttpsRates) -> HttpsRates {
    HttpsRates {
        client: None,
        new_names: None,
        ..rates
    }
}

/// The resolved state of a binding whose keys [`check_fields`] took, each default applied here.
pub(super) fn state(extra: &HashMap<String, Value>) -> TransportState {
    let text = |key: &str| {
        extra
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .expect("the registry requires `listen` and `path`, and check_fields took them")
    };
    TransportState::HttpApi {
        listen: text("listen"),
        path: text("path"),
        max_body_bytes: extra
            .get("max_body_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(HTTPS_DEFAULT_MAX_BODY_BYTES),
        answer_ms: extra
            .get("answer_ms")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(DEFAULT_ANSWER_MS),
        rate: Box::new(
            extra
                .get("rate")
                .map(|v| rates(v).expect("check_fields took the limiters"))
                .unwrap_or_else(|| of_no_name(HttpsRates::DEFAULT)),
        ),
        trusted_proxies: extra
            .get("trusted_proxies")
            .map(|v| trusted_proxies(v).expect("check_fields took the proxies"))
            .unwrap_or_default(),
    }
}

/// Whether `machine` serves an HTTP API: one of its bindings is of this transport.
pub(super) fn serves(machine: &MachineConfig) -> bool {
    machine.bindings.values().any(is_door)
}

/// Whether `binding` is of this transport.
fn is_door(binding: &BindingConfig) -> bool {
    binding.transport == TRANSPORT
}

/// Refuse, as [`DeployError::InvalidHttpApiBinding`], a binding of this transport the deployment
/// around it leaves nothing to serve (SCE_MESH.md §mesh-23.3):
///
/// * on a machine that is no keyed pool, whose store keeps what a client was told;
/// * whose peer is a machine of the deployment, which speaks a binding of SCE's own;
/// * with a key it does not read (`receipt:`, `retry:`, `auth:`);
/// * at an address another binding of the device accepts on, of this transport or `https`: what
///   comes to one address is one machine's, by one protocol.
///
/// Walks devices and machines in name order, and a machine's bindings in target order, so the
/// refusal reported first is the same on every run.
pub(super) fn validate_bindings(cfg: &DeployConfig) -> Result<(), DeployError> {
    let devices: BTreeMap<&str, BTreeMap<&str, &MachineConfig>> = cfg
        .topology
        .iter()
        .map(|(name, device)| {
            let machines = device.machines.iter().map(|(n, m)| (n.as_str(), m));
            (name.as_str(), machines.collect())
        })
        .collect();
    let machines: BTreeSet<&str> = devices.values().flat_map(|d| d.keys().copied()).collect();
    for on_device in devices.values() {
        let accepting = accepting(on_device);
        for (&name, machine) in on_device {
            for (target, binding) in in_order(machine) {
                if !is_door(binding) {
                    continue;
                }
                let refuse = |key: Option<&'static str>, reason: String| {
                    Err(DeployError::InvalidHttpApiBinding {
                        machine: name.to_string(),
                        target: target.as_str().to_string(),
                        key,
                        reason,
                    })
                };
                if machine.sessions.is_none() {
                    return refuse(
                        None,
                        format!(
                            "machine '{name}' is no keyed pool (`sessions:`), and a client is \
                             answered once the write that keeps its session's checkpoint is \
                             durable, so a machine that is one session declares \
                             `sessions: {{ key_from: none }}`"
                        ),
                    );
                }
                let peer = target.name();
                if machines.contains(peer) {
                    return refuse(
                        None,
                        format!(
                            "it names '{peer}', a machine of the deployment, and its peer is a \
                             client that is not SCE's; join two machines by `https`, `wss` or \
                             `store`"
                        ),
                    );
                }
                for (key, written, why) in [
                    (
                        "receipt",
                        binding.receipt.is_some(),
                        "an answer is sent once what it says is durable, and is no envelope a \
                         client acknowledges",
                    ),
                    (
                        "retry",
                        binding.retry.is_some(),
                        "the machine sends the client nothing but the answer to a request, on the \
                         request's own exchange",
                    ),
                    (
                        "auth",
                        binding.auth.is_some(),
                        "the machine presents the client nothing; who may ask is `authenticator:`",
                    ),
                ] {
                    if written {
                        return refuse(
                            Some(key),
                            format!("`{key}:` is not read on it, since {why}"),
                        );
                    }
                }
                let listen = binding.extra.get("listen").and_then(Value::as_str);
                let taken = listen.and_then(|address| {
                    accepting
                        .iter()
                        .find(|a| a.address == address && (a.machine, a.target) != (name, target))
                });
                if let Some(other) = taken {
                    return refuse(
                        Some("listen"),
                        format!(
                            "'{}' is the address binding '{}' of machine '{}' accepts on (transport \
                             `{}`), and what comes to one address is one machine's, by one protocol",
                            other.address,
                            other.target.as_str(),
                            other.machine,
                            other.transport
                        ),
                    );
                }
            }
        }
    }
    Ok(())
}

/// A binding that accepts connections at an address.
struct Accepting<'d> {
    address: &'d str,
    machine: &'d str,
    target: &'d TargetId,
    transport: &'d str,
}

/// Every binding of the device's machines that accepts at an address, by machine and target.
fn accepting<'d>(machines: &BTreeMap<&'d str, &'d MachineConfig>) -> Vec<Accepting<'d>> {
    let mut accepting = Vec::new();
    for (&machine, config) in machines {
        for (target, binding) in in_order(config) {
            if !is_door(binding) && binding.transport != "https" {
                continue;
            }
            if let Some(address) = binding.extra.get("listen").and_then(Value::as_str) {
                accepting.push(Accepting {
                    address,
                    machine,
                    target,
                    transport: &binding.transport,
                });
            }
        }
    }
    accepting
}

/// The bindings of `machine`, in target order.
fn in_order(machine: &MachineConfig) -> Vec<(&TargetId, &BindingConfig)> {
    let mut bindings: Vec<_> = machine.bindings.iter().collect();
    bindings.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
    bindings
}

/// How much a request's record holds in this build, for a machine whose document serves the
/// `http_api` bindings the deployment gives it; `None` for a machine that has none. Refused, as
/// [`DeployError::InvalidHttpApiBinding`], where the document does not speak them: it takes no
/// [`REQUEST_EVENT`] of [`REQUEST_RECORD`], answers by no [`ANSWER_EVENT`] of [`ANSWER_RECORD`],
/// leaves a field of that record out of an answer, which the server would refuse each time, or sends
/// the client another event, which no exchange of HTTP would carry (SCE_MESH.md §mesh-23.3).
pub fn check_document(
    machine: &str,
    entry: Option<&MachineConfig>,
    model: &SCXMLModel,
) -> Result<Option<HttpRequestBounds>, DeployError> {
    let doors: Vec<&TargetId> = entry
        .map(in_order)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, binding)| is_door(binding))
        .map(|(target, _)| target)
        .collect();
    let Some(first) = doors.first() else {
        return Ok(None);
    };
    let refuse = |target: &TargetId, reason: String| DeployError::InvalidHttpApiBinding {
        machine: machine.to_string(),
        target: target.as_str().to_string(),
        key: None,
        reason,
    };
    // The record of `event` is `document`'s, whatever alias the machine's document imports it by.
    let record = |event: &str, document: &str| -> Result<&ScopedRecord, String> {
        model
            .imported_records
            .iter()
            .filter(|(_, schema)| schema.event_name == event)
            .find_map(|(alias, _)| model.imported_type_scope.records.get(alias))
            .filter(|record| record.identity == document)
            .ok_or_else(|| {
                format!(
                    "its document imports no `{document}`, the one record of `{event}` the server \
                     and the machine both read"
                )
            })
    };
    if !event_matches_any(REQUEST_EVENT, &collect_transition_events(model)) {
        return Err(refuse(
            first,
            format!(
                "its document has no transition for `{REQUEST_EVENT}`, so no request of the client \
                 would be answered"
            ),
        ));
    }
    let request = record(REQUEST_EVENT, REQUEST_RECORD).map_err(|reason| refuse(first, reason))?;
    let answer = record(ANSWER_EVENT, ANSWER_RECORD).map_err(|reason| refuse(first, reason))?;
    let sends = model.sends();
    // Only a written target reaches a client: a pool keeps machines that are saved, whose data
    // model declares every route a computed target may take and takes no peer among them.
    for target in &doors {
        let mut answers = false;
        for (state, send) in &sends {
            if addressed_target(&send.target).as_ref() != Some(*target) {
                continue;
            }
            if send.event != ANSWER_EVENT {
                return Err(refuse(
                    target,
                    format!(
                        "its document sends '{}' the event `{}`, and a client is sent nothing \
                         but the answer to its request, `{ANSWER_EVENT}`",
                        target.as_str(),
                        send.event
                    ),
                ));
            }
            if let Some(field) = left_out(send, answer) {
                return Err(refuse(
                    target,
                    format!(
                        "its document answers '{}' in the state `{state}` without the field \
                         `{field}`, and an answer gives every field of `{ANSWER_RECORD}`: one that \
                         has no value is `null`, as a variable of its type holds it",
                        target.as_str()
                    ),
                ));
            }
            answers = true;
        }
        if !answers {
            return Err(refuse(
                target,
                format!(
                    "its document sends '{}' no `{ANSWER_EVENT}`, so no request of the client would \
                     be answered",
                    target.as_str()
                ),
            ));
        }
    }
    Ok(Some(HttpRequestBounds::of(request).unwrap_or_else(|| {
        unreachable!("{REQUEST_RECORD} states each bound the server reads")
    })))
}

/// The first field of `answer` that `send` leaves out: a record's data holds each of its fields,
/// one without a value as `null` (docs/adr/0055, section 4), and what reads it takes no other. A
/// `<content expr>` leaves none out, since the static data model holds the record it names to the
/// schema of the event whole.
fn left_out<'a>(send: &Action, answer: &'a ScopedRecord) -> Option<&'a str> {
    if !send.contentexpr.is_empty() {
        return None;
    }
    let given = send.payload_pairs(None);
    answer
        .fields
        .iter()
        .map(|(name, _)| name.as_str())
        .find(|name| !given.iter().any(|pair| pair.name == *name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::deploy::parse_deploy_str;
    use crate::mesh::topology::HttpsRate;

    /// The binding's keys of its own, as deploy.yaml writes them after `transport:`.
    fn written(keys: &str) -> HashMap<String, Value> {
        serde_yaml_ng::from_str(keys).expect("a mapping of keys")
    }

    /// The three keys every binding of the transport writes.
    const REQUIRED: &str = "listen: 127.0.0.1:9080\npath: /api/v1\nauthenticator: bearer\n";

    /// Each key is read into the state, and one that is absent by its default; the limiters of a
    /// client's name are off whatever `rate:` says. Red if a key is dropped, or a default is
    /// another.
    #[test]
    fn each_key_is_resolved_and_a_client_has_no_limiter_of_its_name() {
        check_fields(&written(REQUIRED)).expect("the keys a binding must write");
        let TransportState::HttpApi {
            listen,
            path,
            max_body_bytes,
            answer_ms,
            rate,
            trusted_proxies,
        } = state(&written(REQUIRED))
        else {
            panic!("the state of an HTTP API");
        };
        assert_eq!(
            (listen.as_str(), path.as_str()),
            ("127.0.0.1:9080", "/api/v1")
        );
        assert_eq!((max_body_bytes, answer_ms), (1_048_576, 10_000));
        assert_eq!(rate.address, HttpsRates::DEFAULT.address);
        assert_eq!(rate.failed_auth, HttpsRates::DEFAULT.failed_auth);
        assert_eq!((rate.client, rate.new_names), (None, None));
        assert!(trusted_proxies.is_empty());

        let all = written(&format!(
            "{REQUIRED}max_body_bytes: 2048\nanswer_ms: 500\nrate: {{ address: {{ interval_ms: 5, \
             burst: 3 }}, failed_auth: none }}\ntrusted_proxies: [\"10.0.0.0/8\"]\n"
        ));
        check_fields(&all).expect("every key of the binding");
        let TransportState::HttpApi {
            max_body_bytes,
            answer_ms,
            rate,
            trusted_proxies,
            ..
        } = state(&all)
        else {
            panic!("the state of an HTTP API");
        };
        assert_eq!((max_body_bytes, answer_ms), (2048, 500));
        assert_eq!(
            rate.address,
            Some(HttpsRate {
                interval_ms: 5,
                burst: 3
            })
        );
        assert_eq!(
            (rate.failed_auth, rate.client, rate.new_names),
            (None, None, None)
        );
        assert_eq!(trusted_proxies, ["10.0.0.0/8"]);
    }

    /// A key that cannot be served by is refused at that key. Red if one of the checks is dropped:
    /// the server would listen nowhere, answer below a path no client can write, or limit by a
    /// name no client has.
    #[test]
    fn a_key_that_cannot_be_served_by_is_refused_at_the_key() {
        for (keys, at, said) in [
            ("listen: nowhere\n", "listen", "nowhere"),
            ("path: api\n", "path", "must begin with `/`"),
            ("path: /api/\n", "path", "none empty"),
            ("path: /api//v1\n", "path", "none empty"),
            ("path: /api/../v1\n", "path", "none empty, `.` or `..`"),
            ("path: \"/api?x=1\"\n", "path", "A-Z a-z 0-9"),
            ("path: /a%2Fb\n", "path", "A-Z a-z 0-9"),
            ("path: 7\n", "path", "an absolute path as a text"),
            ("authenticator: key\n", "authenticator", "must be `bearer`"),
            (
                "max_body_bytes: 0\n",
                "max_body_bytes",
                "a positive integer",
            ),
            ("answer_ms: 0\n", "answer_ms", "between 1 and 4294967295"),
            (
                "rate: { client: { interval_ms: 1, burst: 1 } }\n",
                "rate",
                "names `client`, which limits nothing here",
            ),
            ("rate: { new_names: none }\n", "rate", "names `new_names`"),
            ("rate: { other: none }\n", "rate", "names `other`"),
            ("rate: fast\n", "rate", "must be `none` or a map"),
            (
                "rate: { address: { interval_ms: 0, burst: 1 } }\n",
                "rate",
                "`address.interval_ms`",
            ),
            ("trusted_proxies: [nowhere]\n", "trusted_proxies", "nowhere"),
        ] {
            let (field, reason) = check_fields(&written(keys)).expect_err(keys);
            assert_eq!(field, at, "{keys}");
            assert!(reason.contains(said), "{keys}: {reason}");
        }
        check_fields(&written("path: /\n")).expect("the API may begin at the root");
    }

    /// A deployment of the pool `steward`, whose lines `steward` are added to its entry, beside
    /// the machine `phone`, whose are `phone`.
    fn deployment(steward: &str, phone: &str) -> String {
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      steward:
        source: steward.scxml
{steward}
      phone:
        source: phone.scxml
{phone}"##
        )
    }

    const POOL: &str = "        sessions: { key_from: none, idle_ms: 1000 }\n        bindings:\n";

    /// A binding of the transport to `target` at `listen`, with the entries `more`.
    fn door(target: &str, listen: &str, more: &str) -> String {
        format!(
            "          \"{target}\": {{ transport: http_api, listen: \"{listen}\", path: /api, \
             authenticator: bearer{more} }}\n"
        )
    }

    /// A pool bound to a client that is no machine is served, and so are two bindings of one at
    /// two addresses. Red if a deployment the transport exists for is refused.
    #[test]
    fn a_keyed_pool_is_served_to_a_client_that_is_no_machine() {
        let served = format!(
            "{POOL}{}{}",
            door("#requester", "127.0.0.1:9080", ""),
            door("#other", "127.0.0.1:9081", "")
        );
        let cfg = parse_deploy_str(&deployment(&served, "")).expect("two doors of one pool");
        assert!(serves(&cfg.topology["cloud"].machines["steward"]));
        assert!(!serves(&cfg.topology["cloud"].machines["phone"]));
    }

    /// What the deployment around a binding leaves nothing to serve is refused on the binding, or
    /// on its key at fault. Red if one of the checks of `validate_bindings` is dropped.
    #[test]
    fn a_binding_the_deployment_leaves_nothing_to_serve_is_refused() {
        let client = door("#requester", "127.0.0.1:9080", "");
        let accepts = "        bindings:\n          \"#steward\": { transport: https, listen: \
                       \"127.0.0.1:9080\", authenticator: bearer }\n";
        for (yaml, at, key, said) in [
            (
                deployment(&format!("        bindings:\n{client}"), ""),
                "#requester",
                None,
                "machine 'steward' is no keyed pool",
            ),
            (
                deployment(
                    &format!("{POOL}{}", door("#phone", "127.0.0.1:9080", "")),
                    "",
                ),
                "#phone",
                None,
                "it names 'phone', a machine of the deployment",
            ),
            (
                deployment(
                    &format!(
                        "{POOL}{}",
                        door("#requester", "127.0.0.1:9080", ", receipt: durable")
                    ),
                    "",
                ),
                "#requester",
                Some("receipt"),
                "`receipt:` is not read on it",
            ),
            (
                deployment(
                    &format!(
                        "{POOL}{}",
                        door(
                            "#requester",
                            "127.0.0.1:9080",
                            ", retry: { max_retries: 2 }"
                        )
                    ),
                    "",
                ),
                "#requester",
                Some("retry"),
                "`retry:` is not read on it",
            ),
            (
                deployment(
                    &format!("{POOL}{}{client}", door("#other", "127.0.0.1:9080", "")),
                    "",
                ),
                "#other",
                Some("listen"),
                "the address binding '#requester' of machine 'steward' accepts on",
            ),
            (
                deployment(&format!("{POOL}{client}"), accepts),
                "#requester",
                Some("listen"),
                "machine 'phone' accepts on (transport `https`)",
            ),
        ] {
            match parse_deploy_str(&yaml) {
                Err(DeployError::InvalidHttpApiBinding {
                    machine,
                    target,
                    key: found,
                    reason,
                }) => {
                    assert_eq!(
                        (machine.as_str(), target.as_str(), found),
                        ("steward", at, key),
                        "{said}"
                    );
                    assert!(reason.contains(said), "{said}: {reason}");
                }
                other => panic!("{said}: expected InvalidHttpApiBinding, got {other:?}"),
            }
        }
    }

    /// A `receipt: durable` of a keyed pool is refused by one rule: on this binding by its own,
    /// which reads no such key, and on a binding that reads it by the pool's, which says what no
    /// session could keep, whether the pool has a door beside it or not. Red if the pool's rule
    /// speaks of the door, whose client numbers nothing, or if a door keeps it from speaking.
    #[test]
    fn a_durable_receipt_is_refused_by_the_rule_of_its_binding() {
        let durable = ", receipt: durable";
        let door_of = |more: &str| door("#requester", "127.0.0.1:9080", more);
        let phone = "          \"#phone\": { transport: wss, receipt: durable }\n";
        match parse_deploy_str(&deployment(&format!("{POOL}{}", door_of(durable)), "")) {
            Err(DeployError::InvalidHttpApiBinding { target, key, .. }) => {
                assert_eq!((target.as_str(), key), ("#requester", Some("receipt")));
            }
            other => panic!("the door's own: {other:?}"),
        }
        for beside in [String::new(), door_of("")] {
            match parse_deploy_str(&deployment(&format!("{POOL}{beside}{phone}"), "")) {
                Err(DeployError::InvalidSessions { machine, reason }) => {
                    assert_eq!(machine, "steward");
                    assert!(
                        reason.contains("binding '#phone' of machine 'steward'")
                            && reason.contains("a keyed pool keeps only on an `https` binding"),
                        "{reason}"
                    );
                }
                other => panic!("the pool's, beside '{beside}': {other:?}"),
            }
        }
    }

    /// The machine asks its client nothing: `deadline_ms:`, which bounds a request that waits, is
    /// refused at the key. Red if `BindingConfig::one_way` leaves the transport out.
    #[test]
    fn a_deadline_on_the_binding_is_refused() {
        let yaml = deployment(
            &format!(
                "{POOL}{}",
                door("#requester", "127.0.0.1:9080", ", deadline_ms: 100")
            ),
            "",
        );
        match parse_deploy_str(&yaml) {
            Err(DeployError::DeadlineOnOneWayBinding { binding, .. }) => {
                assert_eq!(binding, crate::mesh::error::OneWayBinding::HttpApi);
            }
            other => panic!("expected DeadlineOnOneWayBinding, got {other:?}"),
        }
    }
}
