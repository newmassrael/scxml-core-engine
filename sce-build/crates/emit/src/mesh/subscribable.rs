// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a deployment says clients may subscribe to (docs/adr/0152, D1 and D9):
//! a machine entry's `subscribable:`, the values of its document that the
//! instances of open machines may subscribe to, each with its audience.
//!
//! ```yaml
//! machines:
//!   rooms:
//!     sessions: { key_from: data.room, idle_ms: 60000 }
//!     subscribable:
//!       - value: board          # a published variable, or a variable that holds a view
//!         audience: [phone]     # the open machines whose instances may subscribe
//!         tombstones: 1024      # the removal markers its changelog keeps
//!         tombstone_retention_ms: 600000
//!       - value: my_tasks
//!         audience: viewer      # a view with a viewer: each member is given its own value
//!         tombstones: 64
//!         tombstone_retention_ms: 600000
//!         max_viewers: 10000    # the viewers whose values are kept at once
//! ```
//!
//! An open machine an audience admits writes `max_subscriptions` in its
//! `members:`, the subscriptions one member holds at once.
//!
//! A value no entry names is subscribed by no one. The deployment names
//! machines and never a client: a subscriber is an instance of an open machine
//! (docs/adr/0113), which the server knows only as it arrives. What the
//! deployment alone decides is judged where it is read ([`validate`]):
//!
//! * the list names a value, and each value once, by a name;
//! * an audience is `viewer`, on a machine bound to an open machine whose
//!   members would view it, or a list of open machines, each once, each joined
//!   to the machine by a binding of each side
//!   (`mesh/deploy-subscribable-audience-not-open` for one that is not open);
//! * the machine is a keyed pool (`sessions:`), whose sessions a durable session
//!   store keeps, and with them a value's changelog
//!   (`mesh/deploy-subscribable-not-durable`);
//! * each bound of D8 is written, none has a default, and each is 1 at least:
//!   an entry's `tombstones` and `tombstone_retention_ms`, its `max_viewers`
//!   exactly when its audience is `viewer`, and the `max_subscriptions` of the
//!   `members:` of exactly the open machines an audience admits
//!   (`mesh/deploy-invalid-members` for the last).
//!
//! Only the Rust host core serves a subscription: a machine that publishes
//! values, and one whose instances may subscribe to them ([`role`]), are
//! refused by name when they are generated for any other backend
//! (`mesh/codegen-subscriptions-unsupported`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::forge::value_type::{cbor_head_len, codec_cbor_max_len, TypeEnv, ValueType};
use crate::mesh::deploy::{
    DeployConfig, MachineConfig, SessionKeySource, MAX_MESH_MILLIS, MAX_SESSION_KEY_BYTES,
};
use crate::mesh::error::{
    CodegenError, DeployError, SubscribableAt, SubscribableCursorsExceedBodyPayload,
    SubscribableUnsignedPayload, SubscriptionRole,
};
use crate::mesh::principal::DEFAULT_AUTHENTICATOR;
use crate::model::SCXMLModel;

/// The audience word for a view with a viewer.
const VIEWER: &str = "viewer";

/// One entry of a machine's `subscribable:` (docs/adr/0152, D1): a value of its
/// document, and who may subscribe to it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscribableConfig {
    /// The id of the variable of the machine's document the value is: a
    /// published variable (`sce:direction="out"`), or one that holds a view
    /// (docs/adr/0151, D9).
    pub value: String,
    /// Who may subscribe to it.
    pub audience: Audience,
    /// How many removal markers the value's changelog keeps (docs/adr/0152,
    /// D8). Written, at least 1; `None` where it is not, which is refused.
    #[serde(default)]
    pub tombstones: Option<u32>,
    /// How long a removal marker is kept unless `tombstones` drops it first, in
    /// milliseconds: how long a client has to finish a reset (D2 and D8).
    /// Written, at least 1; `None` where it is not, which is refused.
    #[serde(default)]
    pub tombstone_retention_ms: Option<u64>,
    /// How many viewers of the value are kept at once (D8): written exactly
    /// when the audience is `viewer`, at least 1.
    #[serde(default)]
    pub max_viewers: Option<u32>,
}

/// Who may subscribe to a value (docs/adr/0152, D1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience {
    /// `audience: viewer`: any member of a binding of the machine, each given
    /// the value of a view with a viewer for itself. The view's filter is the
    /// authorization.
    Viewer,
    /// `audience: [<machine>, ...]`: the instances of the open machines listed,
    /// each given the same value.
    Machines(Vec<String>),
}

impl<'de> Deserialize<'de> for Audience {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reading;
        impl<'de> serde::de::Visitor<'de> for Reading {
            type Value = Audience;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(
                    "`viewer`, or a list of the open machines whose instances may subscribe",
                )
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Audience, E> {
                if text == VIEWER {
                    Ok(Audience::Viewer)
                } else {
                    Err(E::invalid_value(serde::de::Unexpected::Str(text), &self))
                }
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Audience, A::Error> {
                let mut machines = Vec::new();
                while let Some(machine) = seq.next_element::<String>()? {
                    machines.push(machine);
                }
                Ok(Audience::Machines(machines))
            }
        }
        deserializer.deserialize_any(Reading)
    }
}

/// Every machine of `cfg`, by its name, in name order.
pub(super) fn by_name(cfg: &DeployConfig) -> BTreeMap<&str, &MachineConfig> {
    cfg.topology
        .values()
        .flat_map(|device| device.machines.iter())
        .map(|(name, machine)| (name.as_str(), machine))
        .collect()
}

/// Whether `a` and `b` are joined by a binding of each side: `a`, named
/// `a_name`, binds `b_name`, and `b` binds `a_name`. An instance subscribes on
/// the binding it dials, and the server answers on its own.
pub(super) fn joined(a_name: &str, a: &MachineConfig, b_name: &str, b: &MachineConfig) -> bool {
    a.bindings.keys().any(|target| target.name() == b_name)
        && b.bindings.keys().any(|target| target.name() == a_name)
}

/// The machines whose instances may subscribe to `entry`, a value of
/// `publisher`, in name order: those its audience lists, or for `viewer`
/// every open machine joined to `publisher` ([`joined`]), whose members view it.
fn audience_of<'a>(
    machines: &BTreeMap<&'a str, &'a MachineConfig>,
    publisher: &str,
    entry: &'a SubscribableConfig,
) -> Vec<&'a str> {
    match &entry.audience {
        Audience::Machines(listed) => {
            let named: BTreeSet<&str> = listed.iter().map(String::as_str).collect();
            named.into_iter().collect()
        }
        Audience::Viewer => viewing(machines, publisher),
    }
}

/// The machines whose instances are viewers of what the machine `own` holds, in
/// name order: every open machine joined to it ([`joined`]).
pub(super) fn viewing<'a>(
    machines: &BTreeMap<&'a str, &'a MachineConfig>,
    own: &str,
) -> Vec<&'a str> {
    let Some(&machine) = machines.get(own) else {
        return Vec::new();
    };
    machines
        .iter()
        .filter(|&(&name, &other)| other.is_open() && joined(own, machine, name, other))
        .map(|(&name, _)| name)
        .collect()
}

/// What `machine` is to the subscriptions of `cfg` (docs/adr/0152, D1): it
/// publishes values (`subscribable:`), or its instances may subscribe to a value
/// of the first machine, in name order, whose audience admits it; `None` for a
/// machine that is neither. What a backend that serves no subscription refuses
/// it for ([`crate::mesh::codegen::refuse_subscriptions`]).
pub fn role(cfg: &DeployConfig, machine: &str) -> Option<SubscriptionRole> {
    let machines = by_name(cfg);
    let own = machines.get(machine)?;
    if own
        .subscribable
        .as_ref()
        .is_some_and(|entries| !entries.is_empty())
    {
        return Some(SubscriptionRole::Publishes);
    }
    machines
        .iter()
        .find(|&(&publisher, &candidate)| {
            candidate
                .subscribable
                .iter()
                .flatten()
                .any(|entry| audience_of(&machines, publisher, entry).contains(&machine))
        })
        .map(|(&publisher, _)| SubscriptionRole::Subscribes {
            publisher: publisher.to_string(),
        })
}

/// Whether `<send event="event.subscribe.X">` or `event.unsubscribe.X` of
/// `sender` to `target` names a subscription the deployment lets it hold
/// (docs/adr/0152, D1 and D6): `target`'s `subscribable:` lists `X`, and
/// its audience admits `sender`. Such a send is carried over `https` as a
/// `ValueSubscribe` (D4), and any other subscription is one no `https`
/// binding carries.
pub fn admits(cfg: &DeployConfig, sender: &str, target: &str, event: &str) -> bool {
    use crate::mesh::pattern::CommunicationPattern;
    let named = [
        CommunicationPattern::Subscribe,
        CommunicationPattern::Unsubscribe,
    ]
    .into_iter()
    .find_map(|pattern| event.strip_prefix(pattern.prefix_str())?.strip_prefix('.'));
    let Some(value) = named else {
        return false;
    };
    let machines = by_name(cfg);
    let Some(&publisher) = machines.get(target) else {
        return false;
    };
    publisher.subscribable.iter().flatten().any(|entry| {
        entry.value == value && audience_of(&machines, target, entry).contains(&sender)
    })
}

/// Refuse what a deployment's `subscribable:` says that cannot be kept
/// (docs/adr/0152, D1 and D9), as the module's documentation lists it. Walks
/// machines in name order, and a machine's entries in the order written, so
/// the refusal reported first is the same on every run.
pub fn validate(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines = by_name(cfg);
    for (&name, &machine) in &machines {
        let Some(entries) = &machine.subscribable else {
            continue;
        };
        let invalid = |at: SubscribableAt, reason: &str| DeployError::InvalidSubscribable {
            machine: name.to_string(),
            at,
            reason: reason.to_string(),
        };
        if entries.is_empty() {
            return Err(invalid(
                SubscribableAt::List,
                "it lists no value, and a value no entry names is subscribed by no one: list \
                 one, or remove the key",
            ));
        }
        // D9: a value's changelog is written by the write that keeps its
        // session's checkpoint, which only a keyed pool's store makes.
        if machine.sessions.is_none() {
            return Err(DeployError::SubscribableNotDurable {
                machine: name.to_string(),
            });
        }
        let mut values: BTreeSet<&str> = BTreeSet::new();
        for entry in entries {
            let value = entry.value.as_str();
            if value.is_empty() {
                return Err(invalid(
                    SubscribableAt::Entry {
                        value: String::new(),
                    },
                    "the entry names no value: `value` is the id of a variable of the \
                     machine's document",
                ));
            }
            if !values.insert(value) {
                return Err(invalid(
                    SubscribableAt::Entry {
                        value: value.to_string(),
                    },
                    "the value is listed twice, and a value has one audience",
                ));
            }
            let field = || SubscribableAt::Field {
                value: value.to_string(),
                field: "audience",
            };
            bounds(entry).map_err(|(field, reason)| {
                invalid(
                    SubscribableAt::Field {
                        value: value.to_string(),
                        field,
                    },
                    reason.as_str(),
                )
            })?;
            let listed = match &entry.audience {
                Audience::Viewer => {
                    if audience_of(&machines, name, entry).is_empty() {
                        return Err(invalid(
                            field(),
                            "the audience is `viewer`, any member of a binding of the machine, \
                             and the machine is bound to no open machine (`instances: open`) \
                             whose instances would be its members",
                        ));
                    }
                    continue;
                }
                Audience::Machines(listed) => listed,
            };
            if listed.is_empty() {
                return Err(invalid(
                    field(),
                    "the audience names no machine, so no instance may subscribe: name the open \
                     machines whose instances may, or remove the entry",
                ));
            }
            let mut named: BTreeSet<&str> = BTreeSet::new();
            for member in listed {
                let at = || SubscribableAt::Audience {
                    value: value.to_string(),
                    machine: member.clone(),
                };
                if !named.insert(member.as_str()) {
                    return Err(invalid(at(), "the audience names the machine twice"));
                }
                let Some(&other) = machines.get(member.as_str()) else {
                    return Err(invalid(
                        at(),
                        "the deployment declares no machine of that name",
                    ));
                };
                if !other.is_open() {
                    return Err(DeployError::SubscribableAudienceNotOpen {
                        machine: name.to_string(),
                        value: value.to_string(),
                        audience: member.clone(),
                    });
                }
                if !joined(name, machine, member, other) {
                    return Err(invalid(
                        at(),
                        "no binding of each side joins the two machines: an instance \
                         subscribes on the binding it dials, and the server answers on its own",
                    ));
                }
            }
        }
    }
    // D3 and D9: the bindings that carry a subscription sign it, and D8: an
    // open machine's members hold subscriptions to a bound the deployment
    // writes, exactly when an audience admits the machine.
    let mut admitted: BTreeSet<&str> = BTreeSet::new();
    for (&publisher, &machine) in &machines {
        for entry in machine.subscribable.iter().flatten() {
            for member in audience_of(&machines, publisher, entry) {
                if let Some(&client) = machines.get(member) {
                    signed(publisher, machine, member, client, &entry.value)?;
                }
                admitted.insert(member);
            }
        }
    }
    for (&name, &machine) in &machines {
        let Some(members) = machine.members else {
            continue;
        };
        let reason = match (admitted.contains(name), members.max_subscriptions) {
            (true, None) => {
                "an audience of a `subscribable:` admits the machine, and it writes no \
                 `max_subscriptions`, the subscriptions one member holds at once, which has no \
                 default"
            }
            (false, Some(_)) => {
                "`max_subscriptions` is written, and no audience of a `subscribable:` admits the \
                 machine, so its members hold no subscription"
            }
            (true, Some(_)) | (false, None) => continue,
        };
        return Err(DeployError::InvalidMembers {
            machine: name.to_string(),
            field: Some("max_subscriptions"),
            reason: reason.to_string(),
        });
    }
    Ok(())
}

/// Refuse, as [`DeployError::SubscribableUnsigned`], the bindings that join
/// `publisher`, the machine `server`, to `member`, the machine `client`, when
/// they do not sign the subscriptions to `value` (docs/adr/0152, D3 and D9):
/// either under an authenticator other than `key`, under which an instance
/// signs its requests, the server's without `sign:`, the key its responses
/// are signed with, or the client's without `verify:`, the key it verifies
/// them by. The server's binding is judged first.
fn signed(
    publisher: &str,
    server: &MachineConfig,
    member: &str,
    client: &MachineConfig,
    value: &str,
) -> Result<(), DeployError> {
    let sides = [
        (
            publisher,
            server,
            member,
            "sign",
            "it names no `sign:`, the key the server signs its responses with",
        ),
        (
            member,
            client,
            publisher,
            "verify",
            "it names no `verify:`, the key the client verifies the server's responses by",
        ),
    ];
    for (owner, config, peer, key, unwritten) in sides {
        let Some((target, binding)) = config
            .bindings
            .iter()
            .find(|(target, _)| target.name() == peer)
        else {
            continue;
        };
        let refuse = |field: &'static str, reason: String| {
            DeployError::SubscribableUnsigned(Box::new(SubscribableUnsignedPayload {
                machine: owner.to_string(),
                binding: target.as_str().to_string(),
                field,
                publisher: publisher.to_string(),
                value: value.to_string(),
                reason,
            }))
        };
        let authenticator = binding
            .extra
            .get("authenticator")
            .and_then(|a| a.as_str())
            .unwrap_or(DEFAULT_AUTHENTICATOR);
        if authenticator != "key" {
            return Err(refuse(
                "authenticator",
                format!(
                    "it is under the `{authenticator}` authenticator, and only under `key` does \
                     an instance sign its requests"
                ),
            ));
        }
        if !binding.extra.contains_key(key) {
            return Err(refuse(key, unwritten.to_string()));
        }
    }
    Ok(())
}

/// Why the bounds of `entry` (docs/adr/0152, D8) cannot be kept, if they
/// cannot, with the field at fault: a bound not written, since none has a
/// default, a bound of 0, a retention no Mesh core counts to, and
/// `max_viewers` written beside an audience of machines, or not beside
/// `viewer`.
fn bounds(entry: &SubscribableConfig) -> Result<(), (&'static str, String)> {
    let written = |field: &'static str, bound: Option<u64>| match bound {
        None => Err((
            field,
            format!("the entry writes no `{field}`, which has no default"),
        )),
        Some(0) => Err((
            field,
            format!("`{field}` is 0, and the bound is 1 at least"),
        )),
        Some(_) => Ok(()),
    };
    written("tombstones", entry.tombstones.map(u64::from))?;
    written("tombstone_retention_ms", entry.tombstone_retention_ms)?;
    if let Some(ms) = entry
        .tombstone_retention_ms
        .filter(|ms| *ms > MAX_MESH_MILLIS)
    {
        return Err((
            "tombstone_retention_ms",
            format!(
                "`tombstone_retention_ms` ({ms}) exceeds {MAX_MESH_MILLIS}, which no Mesh core \
                 can count to"
            ),
        ));
    }
    match (&entry.audience, entry.max_viewers) {
        (Audience::Viewer, viewers) => written("max_viewers", viewers.map(u64::from)),
        (Audience::Machines(_), None) => Ok(()),
        (Audience::Machines(_), Some(_)) => Err((
            "max_viewers",
            "the audience is a list of machines, each given the same value, and only a view \
             with a viewer keeps a value for each of its viewers"
                .to_string(),
        )),
    }
}

/// The bytes of a generation (docs/adr/0152, D2): a UUID.
const GENERATION_BYTES: u64 = 16;

/// The entries of a `ValueSubscribe` record (docs/adr/0152, D4), each keyed by
/// a one-byte integer.
const VALUE_SUBSCRIBE_ENTRIES: u64 = 6;

/// The length of the largest deterministic CBOR of a `ValueSubscribe` record
/// (docs/adr/0152, D3 and D4) that names `value`, whose key `after` is at
/// most `after` bytes, or `None` past 2^64 - 1: a map of six entries, each
/// keyed by an integer below 24, of the subscription's number and the version
/// (each a `uint64`, nine bytes at most), the value's name (a text), the key of
/// its session (a byte string of at most [`MAX_SESSION_KEY_BYTES`] bytes), its
/// generation (one of [`GENERATION_BYTES`]) and the key the next page starts
/// after (a byte string that holds the CBOR array of its columns).
pub fn value_subscribe_max_len(value: &str, after: u64) -> Option<u64> {
    let string = |n: u64| cbor_head_len(n).checked_add(n);
    let uint64 = Some(9);
    [
        uint64,
        string(value.len() as u64),
        string(u64::from(MAX_SESSION_KEY_BYTES)),
        string(GENERATION_BYTES),
        uint64,
        string(after),
    ]
    .into_iter()
    .try_fold(cbor_head_len(VALUE_SUBSCRIBE_ENTRIES), |total, entry| {
        total.checked_add(1)?.checked_add(entry?)
    })
}

/// The length of the largest deterministic CBOR array of the columns of a
/// key, each a value of its type in `env` (docs/adr/0152, D3): the `k` a
/// cursor names, after which the next page of a reset starts. A value of one
/// row has no column, and its key is the empty array.
fn key_max_len(columns: &[ValueType], env: &dyn TypeEnv) -> Result<u64, String> {
    columns
        .iter()
        .try_fold(cbor_head_len(columns.len() as u64), |total, column| {
            let column = codec_cbor_max_len(column, env).map_err(|why| why.to_string())?;
            total
                .checked_add(column)
                .ok_or_else(|| "its size is past 2^64 - 1 bytes".to_string())
        })
}

/// The largest key of the value `entry` names in `model`, the document of a
/// machine that publishes it ([`key_max_len`]), or why it has none: `Err`
/// where the document does not hold the value as the entry says, the reason
/// of a [`CodegenError::SubscribableMismatch`]; `Ok(Err)` where its key has
/// no largest size.
fn subscribed_key(
    model: &SCXMLModel,
    entry: &SubscribableConfig,
) -> Result<Result<u64, String>, String> {
    let scope = crate::forge::value_path::statechart_scope(model);
    if let Some(held) = model.views.iter().find(|held| held.id == entry.value) {
        let Some(view) = &held.resolved else {
            return Err(format!(
                "names a variable that holds the view '{}', which the build has not read with \
                 the document's imports",
                held.view
            ));
        };
        match (&entry.audience, &view.viewer) {
            (Audience::Machines(_), Some(_)) => {
                return Err(format!(
                    "names a variable that holds the view '{}', whose value is one per viewer, \
                     and lists the machines whose instances are each given the same value: write \
                     `audience: viewer`",
                    held.view
                ))
            }
            (Audience::Viewer, None) => {
                return Err(format!(
                    "names a variable that holds the view '{}', which has no viewer, and its \
                     audience is `viewer`, each member given its own value: list the open \
                     machines whose instances may subscribe",
                    held.view
                ))
            }
            (Audience::Machines(_), None) | (Audience::Viewer, Some(_)) => {}
        }
        let Some(row) = scope.records.get(&view.row) else {
            return Ok(Err(format!(
                "a row of the view is a record of '{}', which the document's types do not hold",
                view.row
            )));
        };
        let columns = view
            .key
            .iter()
            .map(|column| {
                row.fields
                    .iter()
                    .find(|(id, _)| id == column)
                    .map(|(_, ty)| ty.clone())
                    .ok_or_else(|| format!("a row holds no column '{column}' of its key"))
            })
            .collect::<Result<Vec<_>, _>>();
        return Ok(columns.and_then(|columns| key_max_len(&columns, &row.scope)));
    }
    let Some(variable) = model.variables.iter().find(|var| var.id == entry.value) else {
        return Err("names no variable of the machine's document".to_string());
    };
    if !variable.is_published() {
        return Err(
            "names a variable the document neither publishes (`sce:direction=\"out\"`) nor \
             holds a view in"
                .to_string(),
        );
    }
    if matches!(entry.audience, Audience::Viewer) {
        return Err(
            "names a published variable, whose value is the same for every subscriber, and its \
             audience is `viewer`, each member given its own value of a view with a viewer: \
             list the open machines whose instances may subscribe"
                .to_string(),
        );
    }
    let Some(written) = variable.value_type.clone() else {
        return Err(
            "names a published variable of no `sce:type`, whose value has no wire form: a \
             subscriber is given it as the deterministic CBOR of its type"
                .to_string(),
        );
    };
    Ok(match written.bounded() {
        Ok(ty) => key_max_len(
            &ty.map_key().into_iter().cloned().collect::<Vec<_>>(),
            &scope,
        ),
        Err(_) => Err(
            "the variable's type states no bound, so no key of it has a largest size".to_string(),
        ),
    })
}

/// Refuse what the document of `machine`, `model`, and its deployment `cfg`
/// say together of the values the machine publishes to subscribers
/// (docs/adr/0152, D1, D4 and D9), in the order its `subscribable:` lists them:
///
/// * a value that names a variable holding a view with parameters, a value
///   per binding a client chooses (docs/adr/0194, D10;
///   [`CodegenError::ParameterizedViewSubscribed`]);
/// * a value the document does not hold as the entry says
///   ([`CodegenError::SubscribableMismatch`]);
/// * the cursors of the subscriptions an instance of an open machine the
///   audience admits holds, `max_subscriptions` `ValueSubscribe` records at
///   their largest, past the `max_body_bytes` of the machine's binding to it,
///   or of a key of no largest size
///   ([`CodegenError::SubscribableCursorsExceedBody`]). Only the records'
///   bytes are counted: what else a request carries is the binding's.
///
/// A machine that publishes nothing passes. Asked before
/// [`crate::mesh::codegen::refuse_subscriptions`], so that what the author
/// must change in the document or the deployment is said first.
pub fn check_document(
    machine: &str,
    model: &SCXMLModel,
    cfg: &DeployConfig,
) -> Result<(), CodegenError> {
    let machines = by_name(cfg);
    let Some(&own) = machines.get(machine) else {
        return Ok(());
    };
    for entry in own.subscribable.iter().flatten() {
        if let Some(held) = model.views.iter().find(|held| {
            held.id == entry.value && held.resolved.as_ref().is_some_and(|view| view.parameters)
        }) {
            return Err(CodegenError::ParameterizedViewSubscribed {
                machine: machine.to_string(),
                value: entry.value.clone(),
                view: held.view.clone(),
            });
        }
        let key =
            subscribed_key(model, entry).map_err(|reason| CodegenError::SubscribableMismatch {
                machine: machine.to_string(),
                value: entry.value.clone(),
                reason,
            })?;
        for member in audience_of(&machines, machine, entry) {
            let Some(&client) = machines.get(member) else {
                continue;
            };
            let Some(cursors) = client.members.and_then(|members| members.max_subscriptions) else {
                continue;
            };
            let Some((target, binding)) = own
                .bindings
                .iter()
                .find(|(target, _)| target.name() == member)
            else {
                continue;
            };
            let body = crate::mesh::topology::https_max_body_bytes(&binding.extra);
            let value = &entry.value;
            let reason = match &key {
                Err(why) => Some(format!(
                    "the cursor of `subscribable:` entry '{value}' names a key of no largest \
                     size: {why}"
                )),
                Ok(after) => {
                    let one = value_subscribe_max_len(value, *after);
                    match one.and_then(|one| one.checked_mul(u64::from(cursors))) {
                        Some(all) if all <= body => None,
                        Some(all) => Some(format!(
                            "its `max_subscriptions` ({cursors}) cursors of `subscribable:` \
                             entry '{value}', each of {} bytes at its largest, are {all} bytes, \
                             past the binding's `max_body_bytes` ({body}): raise \
                             `max_body_bytes`, or lower `max_subscriptions`",
                            one.unwrap_or_default()
                        )),
                        None => Some(format!(
                            "its `max_subscriptions` ({cursors}) cursors of `subscribable:` \
                             entry '{value}' are past 2^64 - 1 bytes at their largest"
                        )),
                    }
                }
            };
            if let Some(reason) = reason {
                return Err(CodegenError::SubscribableCursorsExceedBody(Box::new(
                    SubscribableCursorsExceedBodyPayload {
                        machine: machine.to_string(),
                        value: value.clone(),
                        audience: member.to_string(),
                        binding: target.as_str().to_string(),
                        reason,
                    },
                )));
            }
        }
    }
    Ok(())
}

/// What the peer table of a machine says of the subscriptions it takes part in
/// (docs/adr/0152, D1, D6 and D9), for the Rust host core, which serves them
/// ([`values`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Values {
    /// The values the machine's sessions publish, in the order its
    /// `subscribable:` lists them.
    pub published: Vec<PublishedValue>,
    /// The values of each machine that publishes one the machine's instances
    /// may subscribe to, by the publisher's name, each publisher's in the order
    /// its `subscribable:` lists them.
    pub subscribed: BTreeMap<String, Vec<SubscribedValue>>,
}

/// A value a machine's sessions publish to subscribers, as its peer table
/// carries it: a published variable of a record's type, kept in each
/// session's changelog as one row of the empty key (docs/adr/0152, D2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublishedValue {
    /// The id of the published variable.
    pub value: String,
    /// The open machines whose instances may subscribe to it, in name order.
    pub audience: Vec<String>,
    /// The removal markers its changelog keeps (D8).
    pub tombstones: u32,
    /// How long a removal marker is kept, in milliseconds (D8).
    pub tombstone_retention_ms: u64,
    /// The description of the variable's record the runtime's record codec
    /// writes the saved value by ([`crate::forge::payload_record::describe`]).
    pub record: String,
}

/// A value of another machine the instances of a machine may subscribe to, as
/// the peer table of the subscriber carries it (docs/adr/0152, D6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubscribedValue {
    /// The id of the publisher's variable, the name `event.subscribe.<value>`
    /// and `field.notify.<value>` carry.
    pub value: String,
    /// Where the publisher reads the key of the session whose value is meant:
    /// its `sessions.key_from`.
    pub key_from: SessionKeySource,
    /// The description of the record of the event schema of
    /// `field.notify.<value>` the subscriber's document imports, which the
    /// value's row is read by ([`crate::forge::journal::entry_record`]).
    pub record: String,
}

/// What the peer table of `machine`, whose document is `model`, says of the
/// subscriptions of `cfg` it takes part in (docs/adr/0152, D1, D6 and D9),
/// or the refusal of one the Rust host core does not serve. Asked after
/// [`check_document`], which refused a value the document does not hold as
/// the deployment says, so what is left to refuse is what the core does not
/// keep ([`CodegenError::SubscribedValueUnserved`]):
///
/// * of a value the machine publishes, a variable that holds a view, a
///   published variable whose type is not a record's, and a record the
///   record codec cannot write;
/// * of a value of another machine whose audience admits this one, an
///   audience of `viewer`, a view's; and the event that gives the value to
///   the machine, `field.notify.<value>`, whose event schema the document
///   must import ([`CodegenError::SubscribableMismatch`] where it does not)
///   and whose record the codec must read.
///
/// Each side reads the record from its own document, as a machine that follows
/// a journal reads an entry by the event schema it imports
/// ([`crate::forge::journal::entry_record`]): the schema the two documents
/// import is what binds them. A machine that takes part in no subscription
/// has no values.
pub fn values(
    machine: &str,
    model: &SCXMLModel,
    cfg: &DeployConfig,
) -> Result<Values, CodegenError> {
    let machines = by_name(cfg);
    let Some(&own) = machines.get(machine) else {
        return Ok(Values::default());
    };
    let unserved = |value: &str, reason: String| CodegenError::SubscribedValueUnserved {
        machine: machine.to_string(),
        value: value.to_string(),
        reason,
    };
    let mut values = Values::default();
    let scope = crate::forge::value_path::statechart_scope(model);
    for entry in own.subscribable.iter().flatten() {
        let value = entry.value.as_str();
        if let Some(held) = model.views.iter().find(|held| held.id == value) {
            return Err(unserved(
                value,
                format!("names a variable that holds the view '{}'", held.view),
            ));
        }
        // `check_document` found the variable published and of a type.
        let written = model
            .variables
            .iter()
            .find(|variable| variable.id == value)
            .and_then(|variable| variable.value_type.clone())
            .unwrap_or_else(|| {
                unreachable!("values: '{value}' passed check_document as no typed variable")
            });
        let shown = written.to_string();
        let Ok(ty @ ValueType::Record { .. }) = written.bounded() else {
            return Err(unserved(
                value,
                format!("names a published variable of the type `{shown}`"),
            ));
        };
        let record = crate::forge::payload_record::describe(&ty, &scope).map_err(|why| {
            unserved(
                value,
                format!(
                    "names a published variable whose record the record codec cannot write: {why}"
                ),
            )
        })?;
        let (Some(tombstones), Some(tombstone_retention_ms)) =
            (entry.tombstones, entry.tombstone_retention_ms)
        else {
            unreachable!("values: '{value}' passed validate without its bounds")
        };
        values.published.push(PublishedValue {
            value: value.to_string(),
            audience: audience_of(&machines, machine, entry)
                .into_iter()
                .map(str::to_string)
                .collect(),
            tombstones,
            tombstone_retention_ms,
            record,
        });
    }
    for (&publisher, &other) in &machines {
        for entry in other.subscribable.iter().flatten() {
            if !audience_of(&machines, publisher, entry).contains(&machine) {
                continue;
            }
            let value = entry.value.as_str();
            if matches!(entry.audience, Audience::Viewer) {
                return Err(unserved(
                    value,
                    format!(
                        "of machine '{publisher}' is a view with a viewer, whose value the \
                         machine's instances would each be given"
                    ),
                ));
            }
            let event = format!("field.notify.{value}");
            let record = match crate::forge::journal::entry_record(model, &event) {
                Some(Ok(record)) => record,
                Some(Err(why)) => {
                    return Err(unserved(
                        value,
                        format!(
                            "of machine '{publisher}' is given to the machine by `{event}`, \
                             whose record the record codec cannot read: {why}"
                        ),
                    ))
                }
                None => {
                    return Err(CodegenError::SubscribableMismatch {
                        machine: machine.to_string(),
                        value: value.to_string(),
                        reason: format!(
                            "of machine '{publisher}' admits the machine, and its document imports \
                             no event schema of `{event}`, the event its instances are given the \
                             value by"
                        ),
                    })
                }
            };
            // `validate` let only a keyed pool publish, and read its key.
            let key_from = other
                .sessions
                .as_ref()
                .and_then(|sessions| sessions.key_source().ok())
                .unwrap_or_else(|| {
                    unreachable!("values: '{publisher}' publishes and passed validate unpooled")
                });
            values
                .subscribed
                .entry(publisher.to_string())
                .or_default()
                .push(SubscribedValue {
                    value: value.to_string(),
                    key_from,
                    record,
                });
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::{ScopedRecord, WrittenType};
    use crate::forge::view::held::ResolvedView;
    use crate::generator::Language;
    use crate::mesh::deploy::parse_deploy_str;
    use crate::model::{HeldView, Variable};

    /// The `max_subscriptions` of the members of a machine an audience admits.
    const SUBSCRIBES: &str = ", max_subscriptions: 4";

    /// The keyed pool `rooms`, the open machine `phone` bound to it both ways
    /// under the `key` authenticator, the machine `clock` that runs once and is
    /// bound to `rooms` both ways, and the open machine `tablet`, bound to
    /// nothing. `rooms_lines` follow `rooms`' `sessions:`, and `phone_terms`
    /// close `phone`'s `members:`.
    fn deployment(rooms_lines: &str, phone_terms: &str) -> String {
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.room, idle_ms: 60000 }}
{rooms_lines}        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", authenticator: key, fresh_ms: 60000, sign: rooms-key }}
          "#clock": {{ transport: https, listen: "127.0.0.1:9444" }}
      clock:
        source: clock.scxml
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example" }}
  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4{phone_terms} }}
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example", authenticator: key, verify: rooms-trust }}
      tablet:
        source: tablet.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }}
"##
        )
    }

    /// An entry for `value` with `audience` as written, and the bounds of D8 it
    /// writes: `max_viewers` beside `viewer` alone.
    fn entry(value: &str, audience: &str) -> String {
        let viewers = if audience == VIEWER {
            ", max_viewers: 8"
        } else {
            ""
        };
        format!(
            "{{ value: {value}, audience: {audience}, tombstones: 64, \
             tombstone_retention_ms: 600000{viewers} }}"
        )
    }

    /// `rooms`' `subscribable:`, listing `entries`, each a flow mapping.
    fn listing(entries: &[String]) -> String {
        let mut lines = String::from("        subscribable:\n");
        for entry in entries {
            lines.push_str(&format!("          - {entry}\n"));
        }
        lines
    }

    /// `deployment` whose `rooms` lists `entries`, and whose `phone` holds
    /// subscriptions to a bound.
    fn subscribing(entries: &[String]) -> String {
        deployment(&listing(entries), SUBSCRIBES)
    }

    /// docs/adr/0152, D1: each entry is read as written, an audience of
    /// machines as their list and `viewer` as the one word, and what each
    /// machine is to the subscriptions is answered by name: `rooms` publishes,
    /// `phone` may subscribe, `clock` and `tablet` are neither. Red if the key
    /// is not read, or a role is given to a machine no audience admits.
    #[test]
    fn a_machines_subscribable_values_are_read_with_their_audiences() {
        let cfg = parse_deploy_str(&subscribing(&[
            entry("board", "[phone]"),
            entry("my_tasks", "viewer"),
        ]))
        .expect("a deployment that lists two values");
        let entries = cfg.topology["cloud"].machines["rooms"]
            .subscribable
            .clone()
            .expect("the key is written");
        assert_eq!(
            entries,
            vec![
                SubscribableConfig {
                    value: "board".to_string(),
                    audience: Audience::Machines(vec!["phone".to_string()]),
                    tombstones: Some(64),
                    tombstone_retention_ms: Some(600_000),
                    max_viewers: None,
                },
                SubscribableConfig {
                    value: "my_tasks".to_string(),
                    audience: Audience::Viewer,
                    tombstones: Some(64),
                    tombstone_retention_ms: Some(600_000),
                    max_viewers: Some(8),
                },
            ]
        );
        assert_eq!(role(&cfg, "rooms"), Some(SubscriptionRole::Publishes));
        assert_eq!(
            role(&cfg, "phone"),
            Some(SubscriptionRole::Subscribes {
                publisher: "rooms".to_string()
            })
        );
        assert_eq!(role(&cfg, "clock"), None, "a machine that runs once");
        assert_eq!(
            role(&cfg, "tablet"),
            None,
            "an open machine bound to nothing"
        );
        assert_eq!(
            role(&cfg, "elsewhere"),
            None,
            "no machine of the deployment"
        );

        // `viewer` alone admits `phone`, the one open machine joined to `rooms`.
        let viewer = parse_deploy_str(&subscribing(&[entry("my_tasks", "viewer")]))
            .expect("a view with a viewer");
        assert_eq!(
            role(&viewer, "phone"),
            Some(SubscriptionRole::Subscribes {
                publisher: "rooms".to_string()
            })
        );
        assert_eq!(role(&viewer, "tablet"), None);

        let none = parse_deploy_str(&deployment("", "")).expect("no key");
        assert_eq!(none.topology["cloud"].machines["rooms"].subscribable, None);
        assert_eq!(role(&none, "rooms"), None);
        assert_eq!(role(&none, "phone"), None);
    }

    /// docs/adr/0152, D1: an audience is `viewer` or a list, and any other word
    /// is a value the reader does not take. Red if a word other than `viewer`
    /// is read as one.
    #[test]
    fn an_audience_is_viewer_or_a_list_of_machines() {
        for audience in ["viewers", "phone", "1", "{ machine: phone }"] {
            let yaml = subscribing(&[entry("board", audience)]);
            assert!(
                matches!(parse_deploy_str(&yaml), Err(DeployError::Yaml { .. })),
                "`audience: {audience}`"
            );
        }
        let unknown_key =
            subscribing(&[entry("board", "[phone]").replace(" }", ", to: [phone] }")]);
        assert!(matches!(
            parse_deploy_str(&unknown_key),
            Err(DeployError::Yaml { .. })
        ));
    }

    /// docs/adr/0152, D1: what cannot be kept is refused as
    /// `mesh/deploy-invalid-subscribable`, where it stands. Red if any of them
    /// is taken.
    #[test]
    fn subscribable_values_that_cannot_be_kept_are_refused() {
        let refusal = |yaml: &str| match parse_deploy_str(yaml) {
            Err(DeployError::InvalidSubscribable {
                machine,
                at,
                reason,
            }) => {
                assert_eq!(machine, "rooms");
                (at, reason)
            }
            other => panic!("{yaml}: expected InvalidSubscribable, got {other:?}"),
        };
        let audience = |machine: &str| SubscribableAt::Audience {
            value: "board".to_string(),
            machine: machine.to_string(),
        };
        let field = SubscribableAt::Field {
            value: "board".to_string(),
            field: "audience",
        };
        for (entries, at, said) in [
            (
                vec![entry("board", "[phone]"), entry("board", "viewer")],
                SubscribableAt::Entry {
                    value: "board".to_string(),
                },
                "listed twice",
            ),
            (
                vec![entry("\"\"", "[phone]")],
                SubscribableAt::Entry {
                    value: String::new(),
                },
                "names no value",
            ),
            (
                vec![entry("board", "[]")],
                field.clone(),
                "names no machine",
            ),
            (
                vec![entry("board", "[phone, phone]")],
                audience("phone"),
                "names the machine twice",
            ),
            (
                vec![entry("board", "[watch]")],
                audience("watch"),
                "declares no machine",
            ),
            (
                vec![entry("board", "[tablet]")],
                audience("tablet"),
                "no binding of each side",
            ),
        ] {
            let (refused_at, reason) = refusal(&subscribing(&entries));
            assert_eq!(refused_at, at, "{entries:?}");
            assert!(reason.contains(said), "{entries:?}: {reason}");
        }
        let (at, reason) = refusal(&deployment("        subscribable: []\n", ""));
        assert_eq!(at, SubscribableAt::List);
        assert!(reason.contains("lists no value"), "{reason}");

        // `viewer` on a machine no open machine is joined to: `phone` dials
        // `rooms` and `rooms` names no binding of it.
        let unjoined = subscribing(&[entry("board", "viewer")]).replace(
            "          \"#phone\": { transport: https, listen: \"127.0.0.1:9443\", authenticator: key, fresh_ms: 60000, sign: rooms-key }\n",
            "",
        );
        let (at, reason) = refusal(&unjoined);
        assert_eq!(at, field);
        assert!(reason.contains("bound to no open machine"), "{reason}");

        // The refusal stands on the machine its audience names.
        let yaml = subscribing(&[entry("board", "[tablet]")]);
        let refused = parse_deploy_str(&yaml).expect_err("refused");
        let mark = refused.mark_in(&yaml).expect("a key of the deployment");
        let line = yaml
            .lines()
            .position(|line| line.contains("audience: [tablet]"))
            .expect("written");
        assert_eq!(usize::try_from(mark.line).expect("a line"), line + 1);
    }

    /// docs/adr/0152, D1: an audience names open machines, whose instances the
    /// server knows only as they arrive; a machine that runs once, the
    /// publisher itself among them, is refused by name. Red if one is taken.
    #[test]
    fn an_audience_names_open_machines_alone() {
        for machine in ["clock", "rooms"] {
            let yaml = subscribing(&[entry("board", &format!("[{machine}]"))]);
            match parse_deploy_str(&yaml) {
                Err(DeployError::SubscribableAudienceNotOpen {
                    machine: publisher,
                    value,
                    audience,
                }) => {
                    assert_eq!(publisher, "rooms");
                    assert_eq!(value, "board");
                    assert_eq!(audience, machine);
                }
                other => panic!("{machine}: expected SubscribableAudienceNotOpen, got {other:?}"),
            }
        }
    }

    /// docs/adr/0152, D9: a value is subscribable on a keyed pool alone, whose
    /// sessions a durable session store keeps with their changelogs. Red if a
    /// machine that is no keyed pool is taken.
    #[test]
    fn a_value_is_subscribable_on_a_keyed_pool_alone() {
        let yaml = subscribing(&[entry("board", "[phone]")]).replace(
            "        sessions: { key_from: data.room, idle_ms: 60000 }\n",
            "",
        );
        match parse_deploy_str(&yaml) {
            Err(DeployError::SubscribableNotDurable { machine }) => assert_eq!(machine, "rooms"),
            other => panic!("expected SubscribableNotDurable, got {other:?}"),
        }
    }

    /// docs/adr/0152, D8: the bounds are read as written, none defaulted: an
    /// entry's, and the `max_subscriptions` of the members of a machine an
    /// audience admits. Red if a bound is not read.
    #[test]
    fn the_bounds_of_a_subscription_are_read_as_written() {
        let cfg = parse_deploy_str(&subscribing(&[entry("my_tasks", "viewer")]))
            .expect("every bound written");
        let entries = cfg.topology["cloud"].machines["rooms"]
            .subscribable
            .clone()
            .expect("the key is written");
        assert_eq!(entries[0].tombstones, Some(64));
        assert_eq!(entries[0].tombstone_retention_ms, Some(600_000));
        assert_eq!(entries[0].max_viewers, Some(8));
        assert_eq!(
            cfg.topology["handset"].machines["phone"]
                .members
                .map(|members| members.max_subscriptions),
            Some(Some(4))
        );
    }

    /// docs/adr/0152, D8: an entry's bound not written, since none has a
    /// default, of 0, or past what a Mesh core counts to, and `max_viewers`
    /// beside an audience of machines, are refused at the field as
    /// `mesh/deploy-invalid-subscribable`. Red if any of them is taken.
    #[test]
    fn the_bounds_of_an_entry_that_cannot_be_kept_are_refused() {
        let past = MAX_MESH_MILLIS + 1;
        for (written, field, said) in [
            (
                "{ value: board, audience: [phone], tombstone_retention_ms: 600000 }".to_string(),
                "tombstones",
                "writes no `tombstones`",
            ),
            (
                "{ value: board, audience: [phone], tombstones: 0, tombstone_retention_ms: 600000 }"
                    .to_string(),
                "tombstones",
                "`tombstones` is 0",
            ),
            (
                "{ value: board, audience: [phone], tombstones: 64 }".to_string(),
                "tombstone_retention_ms",
                "writes no `tombstone_retention_ms`",
            ),
            (
                "{ value: board, audience: [phone], tombstones: 64, tombstone_retention_ms: 0 }"
                    .to_string(),
                "tombstone_retention_ms",
                "`tombstone_retention_ms` is 0",
            ),
            (
                format!(
                    "{{ value: board, audience: [phone], tombstones: 64, \
                     tombstone_retention_ms: {past} }}"
                ),
                "tombstone_retention_ms",
                "exceeds",
            ),
            (
                entry("board", "viewer").replace(", max_viewers: 8", ""),
                "max_viewers",
                "writes no `max_viewers`",
            ),
            (
                entry("board", "viewer").replace("max_viewers: 8", "max_viewers: 0"),
                "max_viewers",
                "`max_viewers` is 0",
            ),
            (
                entry("board", "[phone]").replace(" }", ", max_viewers: 8 }"),
                "max_viewers",
                "only a view with a viewer",
            ),
        ] {
            match parse_deploy_str(&subscribing(std::slice::from_ref(&written))) {
                Err(DeployError::InvalidSubscribable {
                    machine,
                    at,
                    reason,
                }) => {
                    assert_eq!(machine, "rooms");
                    assert_eq!(
                        at,
                        SubscribableAt::Field {
                            value: "board".to_string(),
                            field,
                        },
                        "{written}"
                    );
                    assert!(reason.contains(said), "{written}: {reason}");
                }
                other => panic!("{written}: expected InvalidSubscribable, got {other:?}"),
            }
        }
    }

    /// docs/adr/0152, D8: `max_subscriptions` is written on the members of
    /// exactly the open machines an audience admits, `viewer` admitting every
    /// open machine joined to the publisher, and refused as
    /// `mesh/deploy-invalid-members` where it is missing or stray. Red if
    /// either is taken.
    #[test]
    fn max_subscriptions_is_written_on_exactly_the_machines_an_audience_admits() {
        let refusal = |yaml: &str| match parse_deploy_str(yaml) {
            Err(DeployError::InvalidMembers {
                machine,
                field,
                reason,
            }) => {
                assert_eq!(field, Some("max_subscriptions"));
                (machine, reason)
            }
            other => panic!("{yaml}: expected InvalidMembers, got {other:?}"),
        };
        for audience in ["[phone]", "viewer"] {
            let (machine, reason) = refusal(&deployment(&listing(&[entry("board", audience)]), ""));
            assert_eq!(machine, "phone", "{audience}");
            assert!(reason.contains("writes no `max_subscriptions`"), "{reason}");
        }
        let (machine, reason) = refusal(&deployment("", SUBSCRIBES));
        assert_eq!(machine, "phone");
        assert!(reason.contains("no audience"), "{reason}");
    }

    /// `rooms`' bindings, with `old` written as `new`.
    fn rewritten(entries: &[String], old: &str, new: &str) -> String {
        let yaml = subscribing(entries);
        assert!(yaml.contains(old), "{old}");
        yaml.replace(old, new)
    }

    /// docs/adr/0152, D3 and D9: the bindings that join a machine to an open
    /// machine its audience admits sign the subscriptions, both under `key`,
    /// the machine's naming `sign:` and the open machine's `verify:`; one
    /// that does not is refused as `mesh/deploy-subscribable-unsigned`, on
    /// the key it does not write. Red if any is taken.
    #[test]
    fn the_bindings_that_carry_a_subscription_sign_it() {
        let entries = [entry("board", "[phone]")];
        for (old, new, machine, binding, field, said) in [
            (
                ", sign: rooms-key",
                "",
                "rooms",
                "#phone",
                "sign",
                "names no `sign:`",
            ),
            (
                ", verify: rooms-trust",
                "",
                "phone",
                "#rooms",
                "verify",
                "names no `verify:`",
            ),
            (
                "authenticator: key, fresh_ms: 60000, sign: rooms-key",
                "authenticator: bearer, sign: rooms-key",
                "rooms",
                "#phone",
                "authenticator",
                "`bearer` authenticator",
            ),
            (
                ", authenticator: key, verify: rooms-trust",
                ", verify: rooms-trust",
                "phone",
                "#rooms",
                "authenticator",
                "`bearer` authenticator",
            ),
        ] {
            match parse_deploy_str(&rewritten(&entries, old, new)) {
                Err(DeployError::SubscribableUnsigned(payload)) => {
                    let SubscribableUnsignedPayload {
                        machine: refused,
                        binding: target,
                        field: key,
                        publisher,
                        value,
                        reason,
                    } = *payload;
                    assert_eq!(refused, machine, "{old}");
                    assert_eq!(target, binding, "{old}");
                    assert_eq!(key, field, "{old}");
                    assert_eq!(publisher, "rooms");
                    assert_eq!(value, "board");
                    assert!(reason.contains(said), "{old}: {reason}");
                }
                other => panic!("{old}: expected SubscribableUnsigned, got {other:?}"),
            }
        }

        // The refusal stands on the binding that does not write the key.
        let yaml = rewritten(&entries, ", verify: rooms-trust", "");
        let refused = parse_deploy_str(&yaml).expect_err("refused");
        let mark = refused.mark_in(&yaml).expect("a key of the deployment");
        let line = yaml
            .lines()
            .position(|line| line.contains("\"#rooms\"") && line.contains("authenticator: key"))
            .expect("written");
        assert_eq!(usize::try_from(mark.line).expect("a line"), line + 1);
    }

    /// docs/adr/0152, D9: a subscription is carried on `https` alone, and a
    /// binding to an open machine is on `https` already: one on another
    /// transport is refused as `mesh/deploy-invalid-instances` before
    /// `subscribable:` is read. Red if a transport but `https` comes to serve
    /// an open machine, which must then be refused here by its name.
    #[test]
    fn a_subscription_is_carried_on_https_alone() {
        let yaml = rewritten(
            &[entry("board", "[phone]")],
            "transport: https, listen: \"127.0.0.1:9443\"",
            "transport: wss, listen: \"127.0.0.1:9443\"",
        );
        match parse_deploy_str(&yaml) {
            Err(DeployError::InvalidInstances { machine, reason }) => {
                assert_eq!(machine, "phone");
                assert!(reason.contains("transport 'wss'"), "{reason}");
            }
            other => panic!("expected InvalidInstances, got {other:?}"),
        }
    }

    /// A machine `name` whose one state sends each of `events` to `#rooms`.
    fn sender(name: &str, events: &[&str]) -> SCXMLModel {
        let sends: String = events
            .iter()
            .map(|event| format!("<send target=\"#rooms\" event=\"{event}\"/>"))
            .collect();
        let text = format!(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" name="{name}" initial="s">
    <state id="s"><onentry>{sends}</onentry></state>
</scxml>"##
        );
        crate::parser::SCXMLParser::new()
            .parse_string(&text, name)
            .expect("a document")
    }

    /// docs/adr/0152, D6: `event.subscribe.X` and `event.unsubscribe.X` name a
    /// subscription a deployment lets the sender hold where the target lists
    /// `X` and its audience holds the sender, and no other. Red if the value
    /// or the audience is not read, or a name that only begins with a
    /// subscription's prefix is taken for one.
    #[test]
    fn a_subscription_is_admitted_for_a_listed_value_and_its_audience() {
        let cfg = parse_deploy_str(&subscribing(&[entry("board", "[phone]")]))
            .expect("a deployment that lists one value");
        assert!(admits(&cfg, "phone", "rooms", "event.subscribe.board"));
        assert!(admits(&cfg, "phone", "rooms", "event.unsubscribe.board"));
        assert!(!admits(&cfg, "phone", "rooms", "event.subscribe.boards"));
        assert!(!admits(&cfg, "phone", "rooms", "event.subscribeboard"));
        assert!(!admits(&cfg, "phone", "rooms", "event.notification.board"));
        assert!(!admits(&cfg, "clock", "rooms", "event.subscribe.board"));
        assert!(!admits(&cfg, "phone", "clock", "event.subscribe.board"));
    }

    /// docs/adr/0152, D6: over `https`, which carries no subscription of an
    /// event, a machine's subscription to a value it may hold passes the
    /// capability check, and one to a value not listed, or of a machine the
    /// audience does not hold, is refused as every pattern `https` does not
    /// carry. Red if `validate_pattern_capability` stops asking [`admits`],
    /// or asks it on a transport but `https`.
    #[test]
    fn https_carries_the_subscriptions_a_deployment_admits_and_no_other() {
        use crate::mesh::pattern::CommunicationPattern;
        use crate::mesh::topology::{collect_send_summary, validate_pattern_capability};

        let cfg = parse_deploy_str(&subscribing(&[entry("board", "[phone]")]))
            .expect("a deployment that lists one value");
        let admitted = sender(
            "phone",
            &["event.subscribe.board", "event.unsubscribe.board"],
        );
        let passed = validate_pattern_capability(&collect_send_summary(&admitted), &cfg, "phone");
        assert!(passed.is_empty(), "{passed:?}");
        let unlisted = sender("phone", &["event.subscribe.calendar"]);
        let refused = validate_pattern_capability(&collect_send_summary(&unlisted), &cfg, "phone");
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert_eq!(refused[0].event, "event.subscribe.calendar");
        assert_eq!(refused[0].pattern, CommunicationPattern::Subscribe);
        assert_eq!(refused[0].transport, "https");
        let outside = sender("clock", &["event.subscribe.board"]);
        let refused = validate_pattern_capability(&collect_send_summary(&outside), &cfg, "clock");
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert_eq!(refused[0].event, "event.subscribe.board");
    }

    /// docs/adr/0152, D4: a `ValueSubscribe` record at its largest, counted by
    /// its six entries. Red if an entry is counted otherwise.
    #[test]
    fn a_value_subscribe_record_is_counted_at_its_largest() {
        // The map's head, then each one-byte key and its entry: the number
        // (9), "board" (1 + 5), a session key (3 + 256), a generation (1 + 16),
        // the version (9), and an empty key (1 + 1).
        assert_eq!(
            value_subscribe_max_len("board", 1),
            Some(1 + 10 + 7 + 260 + 18 + 10 + 3)
        );
        assert_eq!(value_subscribe_max_len("board", u64::MAX), None);
    }

    /// A variable of the document that publishes it, of the type `ty` as
    /// written, or of none.
    fn published(id: &str, ty: Option<&str>) -> Variable {
        Variable {
            id: id.to_string(),
            value_type: ty.map(|ty| WrittenType::read(ty).expect("a type")),
            direction: Some(crate::forge::model::Direction::Out),
            ..Variable::default()
        }
    }

    /// A document that holds `variables`, and the view `Tasks` in the
    /// variable `my_tasks`, its rows keyed by `id`, a `string[32]`, one per
    /// viewer where `viewer`.
    fn document(variables: Vec<Variable>, viewer: bool) -> SCXMLModel {
        let mut model = SCXMLModel {
            variables,
            views: vec![HeldView {
                id: "my_tasks".to_string(),
                view: "Tasks".to_string(),
                resolved: Some(ResolvedView {
                    document: "tasks".to_string(),
                    value: "TasksValue".to_string(),
                    row: "Task".to_string(),
                    viewer: viewer.then_some(crate::forge::model::ViewerOf::Person),
                    key: vec!["id".to_string()],
                    parameters: false,
                    page: None,
                    viewer_identity: None,
                    tables: Vec::new(),
                    reference: Err("the test resolves no plan of the view".to_string()),
                }),
                ..HeldView::default()
            }],
            ..SCXMLModel::default()
        };
        let field = |ty: &str| {
            WrittenType::read(ty)
                .expect("a type")
                .bounded()
                .expect("bounded")
        };
        model.imported_type_scope.records.insert(
            "Task".to_string(),
            ScopedRecord {
                fields: vec![
                    ("title".to_string(), field("string[64]")),
                    ("id".to_string(), field("string[32]")),
                ],
                ..ScopedRecord::default()
            },
        );
        model
    }

    /// docs/adr/0194, D10: a value that names a variable holding a view with
    /// parameters is refused as `view/parameterized-view-subscribed`, before
    /// what else the entry says is asked, and the same view without them
    /// passes. Red if the view's parameters are not read, or are read after
    /// the checks a view without them passes.
    #[test]
    fn a_view_with_parameters_is_not_subscribed() {
        let cfg =
            parse_deploy_str(&subscribing(&[entry("my_tasks", "viewer")])).expect("a deployment");
        let passed = check_document("rooms", &document(Vec::new(), true), &cfg);
        assert!(passed.is_ok(), "{passed:?}");
        let mut model = document(Vec::new(), true);
        if let Some(view) = model.views[0].resolved.as_mut() {
            view.parameters = true;
        }
        match check_document("rooms", &model, &cfg) {
            Err(CodegenError::ParameterizedViewSubscribed {
                machine,
                value,
                view,
            }) => {
                assert_eq!(machine, "rooms");
                assert_eq!(value, "my_tasks");
                assert_eq!(view, "Tasks");
            }
            other => panic!("expected ParameterizedViewSubscribed, got {other:?}"),
        }
        // A list of machines for a view with a viewer is a mismatch of its
        // own, and the parameters are said first.
        let listed =
            parse_deploy_str(&subscribing(&[entry("my_tasks", "[phone]")])).expect("a deployment");
        assert!(matches!(
            check_document("rooms", &model, &listed),
            Err(CodegenError::ParameterizedViewSubscribed { .. })
        ));
    }

    /// docs/adr/0152, D1: the value an entry names is a variable of the
    /// document, published and typed or holding a view, and its audience is
    /// `viewer` exactly for a view with a viewer; otherwise
    /// `mesh/codegen-subscribable-mismatch`. Red if any mismatch is taken, or
    /// a value held as written is refused.
    #[test]
    fn a_subscribable_value_is_held_by_the_document_as_written() {
        let board = |audience: &str| {
            parse_deploy_str(&subscribing(&[entry("board", audience)])).expect("a deployment")
        };
        let tasks = |audience: &str| {
            parse_deploy_str(&subscribing(&[entry("my_tasks", audience)])).expect("a deployment")
        };
        let typed = || vec![published("board", Some("map<string[16], uint32>[8]"))];
        let mut unpublished = published("board", Some("uint32"));
        unpublished.direction = None;
        for (cfg, model, said) in [
            (
                board("[phone]"),
                document(Vec::new(), false),
                "names no variable",
            ),
            (
                board("[phone]"),
                document(vec![unpublished], false),
                "neither publishes",
            ),
            (
                board("[phone]"),
                document(vec![published("board", None)], false),
                "of no `sce:type`",
            ),
            (
                board("viewer"),
                document(typed(), false),
                "names a published variable",
            ),
            (
                tasks("[phone]"),
                document(Vec::new(), true),
                "one per viewer",
            ),
            (
                tasks("viewer"),
                document(Vec::new(), false),
                "has no viewer",
            ),
        ] {
            match check_document("rooms", &model, &cfg) {
                Err(CodegenError::SubscribableMismatch {
                    machine,
                    value,
                    reason,
                }) => {
                    assert_eq!(machine, "rooms");
                    assert!(["board", "my_tasks"].contains(&value.as_str()));
                    assert!(reason.contains(said), "{said}: {reason}");
                }
                other => panic!("{said}: expected SubscribableMismatch, got {other:?}"),
            }
        }
        assert!(check_document("rooms", &document(typed(), false), &board("[phone]")).is_ok());
        assert!(check_document("rooms", &document(Vec::new(), true), &tasks("viewer")).is_ok());
        assert!(check_document("rooms", &document(Vec::new(), false), &tasks("[phone]")).is_ok());
        // A machine that publishes nothing has nothing to hold.
        assert!(check_document("phone", &document(Vec::new(), false), &board("[phone]")).is_ok());
    }

    /// docs/adr/0152, D4 and D9: `max_subscriptions` cursors at their largest
    /// fit the `max_body_bytes` of the publisher's binding to the subscriber,
    /// and a key of no largest size fits nothing; otherwise
    /// `mesh/codegen-subscribable-cursors-exceed-body`. Red if the bound is
    /// read one byte off, or a key of no size is taken.
    #[test]
    fn the_cursors_of_an_instance_fit_the_body_of_its_request() {
        // "board", keyed by a `string[16]`: its largest key the array of one
        // column, 1 + 17 bytes, and a record 1 + 10 + 7 + 260 + 18 + 10 + 20.
        let one = 326;
        assert_eq!(value_subscribe_max_len("board", 18), Some(one));
        let model = document(
            vec![published("board", Some("map<string[16], uint32>[8]"))],
            false,
        );
        let bounded = |body: u64| {
            parse_deploy_str(&rewritten(
                &[entry("board", "[phone]")],
                "sign: rooms-key }",
                &format!("sign: rooms-key, max_body_bytes: {body} }}"),
            ))
            .expect("a deployment")
        };
        assert!(check_document("rooms", &model, &bounded(4 * one)).is_ok());
        match check_document("rooms", &model, &bounded(4 * one - 1)) {
            Err(CodegenError::SubscribableCursorsExceedBody(payload)) => {
                let SubscribableCursorsExceedBodyPayload {
                    machine,
                    value,
                    audience,
                    binding,
                    reason,
                } = *payload;
                assert_eq!(machine, "rooms");
                assert_eq!(value, "board");
                assert_eq!(audience, "phone");
                assert_eq!(binding, "#phone");
                assert!(
                    reason.contains(&format!("each of {one} bytes"))
                        && reason.contains(&format!("are {} bytes", 4 * one)),
                    "{reason}"
                );
            }
            other => panic!("expected SubscribableCursorsExceedBody, got {other:?}"),
        }
        // The default body, 1 MiB, holds them.
        let cfg = parse_deploy_str(&subscribing(&[entry("board", "[phone]")])).expect("parse");
        assert!(check_document("rooms", &model, &cfg).is_ok());

        let unbounded = document(vec![published("board", Some("list<int64>"))], false);
        match check_document("rooms", &unbounded, &cfg) {
            Err(CodegenError::SubscribableCursorsExceedBody(payload)) => {
                let reason = &payload.reason;
                assert!(reason.contains("no largest size"), "{reason}");
            }
            other => panic!("expected SubscribableCursorsExceedBody, got {other:?}"),
        }
    }

    /// docs/adr/0152, D4: [`value_subscribe_max_len`] counts the record
    /// `sce:std/mesh/value_subscribe.scxml` declares: its six entries in key
    /// order, each at its largest, the value's name at the bound of its text
    /// and the key at the bound of its byte string. Red if the document or the
    /// count moves alone.
    #[test]
    fn the_cursor_counted_is_the_record_the_standard_document_declares() {
        let path = format!(
            "{}/../stdlib/mesh/value_subscribe.scxml",
            crate::PACKAGE_DIR
        );
        let text = std::fs::read_to_string(path).expect("the standard document");
        let label = crate::DocumentLabel {
            identifier: "value_subscribe",
            diagnostic_label: "value_subscribe",
        };
        let Ok(Some(crate::forge::model::ForgeDocument::Codec(codec))) =
            crate::forge::parser::parse_forge(&text, label)
        else {
            panic!("value_subscribe.scxml is no codec");
        };
        let entries: Vec<(&str, u8)> = codec
            .cbor_entries
            .iter()
            .map(|entry| (entry.id.as_str(), entry.key))
            .collect();
        assert_eq!(
            entries,
            vec![
                ("number", 0),
                ("value", 1),
                ("session_key", 2),
                ("generation", 3),
                ("version", 4),
                ("after", 5),
            ]
        );
        let env = crate::forge::value_type::TypeScope::default();
        let declared = codec.cbor_entries.iter().try_fold(
            cbor_head_len(codec.cbor_entries.len() as u64),
            |total, entry| {
                let entry = codec_cbor_max_len(&entry.sce_type, &env).expect("a size");
                Some(total + 1 + entry)
            },
        );
        let value = "v".repeat(262_144);
        assert_eq!(value_subscribe_max_len(&value, 16_777_216), declared);
    }

    /// `model` importing an event schema of `field.notify.<value>` whose
    /// record is `Task`, the event a subscriber is given the value by.
    fn notified(mut model: SCXMLModel, value: &str) -> SCXMLModel {
        model.imported_records.insert(
            "Task".to_string(),
            crate::forge::model::EventSchemaModel {
                name: "task".to_string(),
                event_name: format!("field.notify.{value}"),
                fields: Vec::new(),
                payload_none: false,
                datamodel_markers: Vec::new(),
                revision: None,
                source_location: None,
            },
        );
        model
    }

    /// docs/adr/0152, D1, D6 and D9: a published variable of a record's type
    /// is a value the Rust host core serves. The publisher's table carries it
    /// with its audience, the bounds of its entry and the description of its
    /// record; the table of a machine an audience admits carries it by its
    /// publisher, with where the publisher reads a session's key and the record
    /// of `field.notify.<value>` its own document imports; a machine that
    /// takes no part carries nothing. Red if `values` reads a part from
    /// another place, or gives a value to a machine no audience admits.
    #[test]
    fn the_values_a_machine_publishes_and_subscribes_to_are_read_for_its_table() {
        let cfg =
            parse_deploy_str(&subscribing(&[entry("board", "[phone]")])).expect("a deployment");
        let rooms = document(vec![published("board", Some("record:Task"))], false);
        let record = crate::forge::payload_record::describe(
            &ValueType::Record {
                alias: "Task".to_string(),
            },
            &crate::forge::value_path::statechart_scope(&rooms),
        )
        .expect("a record the codec writes");
        let read = values("rooms", &rooms, &cfg).expect("a value the core serves");
        assert_eq!(
            read.published,
            vec![PublishedValue {
                value: "board".to_string(),
                audience: vec!["phone".to_string()],
                tombstones: 64,
                tombstone_retention_ms: 600_000,
                record: record.clone(),
            }]
        );
        assert!(read.subscribed.is_empty(), "{read:?}");

        let phone = notified(document(Vec::new(), false), "board");
        let read = values("phone", &phone, &cfg).expect("a value the core serves");
        assert!(read.published.is_empty(), "{read:?}");
        assert_eq!(
            read.subscribed,
            BTreeMap::from([(
                "rooms".to_string(),
                vec![SubscribedValue {
                    value: "board".to_string(),
                    key_from: SessionKeySource::Field("room".to_string()),
                    record,
                }]
            )])
        );
        for machine in ["clock", "tablet", "elsewhere"] {
            let read = values(machine, &phone, &cfg).expect("no part");
            assert_eq!(read, Values::default(), "{machine}");
        }
    }

    /// docs/adr/0152, D9: what the Rust host core does not keep is refused by
    /// name as `mesh/codegen-subscriptions-unsupported`, on the machine that
    /// publishes it (a variable that holds a view, a published variable of a
    /// type other than a record's, a record the codec cannot write) and on one
    /// an audience admits (a view with a viewer); and a machine an audience
    /// admits whose document imports no event schema of
    /// `field.notify.<value>` is `mesh/codegen-subscribable-mismatch`. Red
    /// if any of them is taken into a table.
    #[test]
    fn a_value_the_core_does_not_keep_is_refused_by_name() {
        let board =
            parse_deploy_str(&subscribing(&[entry("board", "[phone]")])).expect("a deployment");
        let tasks =
            parse_deploy_str(&subscribing(&[entry("my_tasks", "[phone]")])).expect("a deployment");
        let mut tally = document(vec![published("board", Some("record:Tally"))], false);
        tally.imported_type_scope.records.insert(
            "Tally".to_string(),
            ScopedRecord {
                fields: vec![(
                    "counts".to_string(),
                    WrittenType::read("map<string[16], uint32>[8]")
                        .expect("a type")
                        .bounded()
                        .expect("bounded"),
                )],
                ..ScopedRecord::default()
            },
        );
        for (machine, cfg, model, said) in [
            (
                "rooms",
                &tasks,
                document(Vec::new(), false),
                "holds the view 'Tasks'",
            ),
            (
                "rooms",
                &board,
                document(vec![published("board", Some("uint32"))], false),
                "of the type `uint32`",
            ),
            ("rooms", &board, tally, "the record codec cannot write"),
        ] {
            match values(machine, &model, cfg) {
                Err(CodegenError::SubscribedValueUnserved {
                    machine: refused,
                    value,
                    reason,
                }) => {
                    assert_eq!(refused, machine);
                    assert!(["board", "my_tasks"].contains(&value.as_str()));
                    assert!(reason.contains(said), "{said}: {reason}");
                }
                other => panic!("{said}: expected SubscribedValueUnserved, got {other:?}"),
            }
        }
        let viewer =
            parse_deploy_str(&subscribing(&[entry("my_tasks", "viewer")])).expect("a deployment");
        match values(
            "phone",
            &notified(document(Vec::new(), false), "my_tasks"),
            &viewer,
        ) {
            Err(CodegenError::SubscribedValueUnserved {
                machine,
                value,
                reason,
            }) => {
                assert_eq!(machine, "phone");
                assert_eq!(value, "my_tasks");
                assert!(reason.contains("a view with a viewer"), "{reason}");
            }
            other => panic!("expected SubscribedValueUnserved, got {other:?}"),
        }
        match values("phone", &document(Vec::new(), false), &board) {
            Err(CodegenError::SubscribableMismatch {
                machine,
                value,
                reason,
            }) => {
                assert_eq!(machine, "phone");
                assert_eq!(value, "board");
                assert!(
                    reason.contains("no event schema of `field.notify.board`"),
                    "{reason}"
                );
            }
            other => panic!("expected SubscribableMismatch, got {other:?}"),
        }
    }

    /// docs/adr/0152, D9: the Rust host core serves a subscription, both
    /// sides of it; every other backend refuses a machine that takes a role in
    /// one, by its name; and every backend generates a machine that takes
    /// none. Red if `serves_subscriptions` turns the Rust arm off, or admits
    /// another backend's.
    #[test]
    fn only_the_rust_host_core_takes_part_in_a_subscription() {
        for &language in Language::ALL {
            assert!(crate::mesh::codegen::refuse_subscriptions("phone", None, language).is_ok());
            if language == Language::Rust {
                assert!(crate::mesh::codegen::refuse_subscriptions(
                    "phone",
                    Some(SubscriptionRole::Publishes),
                    language,
                )
                .is_ok());
                assert!(crate::mesh::codegen::refuse_subscriptions(
                    "phone",
                    Some(SubscriptionRole::Subscribes {
                        publisher: "rooms".to_string(),
                    }),
                    language,
                )
                .is_ok());
                continue;
            }
            for role in [
                SubscriptionRole::Publishes,
                SubscriptionRole::Subscribes {
                    publisher: "rooms".to_string(),
                },
            ] {
                match crate::mesh::codegen::refuse_subscriptions(
                    "phone",
                    Some(role.clone()),
                    language,
                ) {
                    Err(crate::mesh::error::CodegenError::SubscriptionsUnsupported {
                        machine,
                        backend,
                        role: refused,
                    }) => {
                        assert_eq!(machine, "phone");
                        assert_eq!(backend, language.canonical_name());
                        assert_eq!(refused, role);
                    }
                    other => {
                        panic!("{language:?}: expected SubscriptionsUnsupported, got {other:?}")
                    }
                }
            }
        }
    }
}
