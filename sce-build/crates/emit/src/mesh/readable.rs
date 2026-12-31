// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a deployment says clients may read by pages (docs/adr/0194, D7): a
//! machine entry's `readable:`, the views of its document whose pages its host
//! answers requests for, each with the request a client asks by and the open
//! machines whose instances may ask.
//!
//! ```yaml
//! machines:
//!   inventory:
//!     sessions: { key_from: none, idle_ms: 60000, position_from: data.seen, max_inbox: 512 }
//!     readable:
//!       - value: assets                       # a variable that holds a view with a page
//!         event: service.request.list.assets  # the request; service.response.list.assets answers
//!         audience: [console]                 # the open machines whose instances may ask
//!         waiting_reads: 4                    # written exactly beside `sessions.position_from`
//!       - value: my_tasks                     # a view with a viewer
//!         event: service.request.list.tasks
//!         audience: viewer                    # each reader is shown the rows it may see
//!         viewer: principal                   # who that is, by the server's own word
//!         max_viewers: 500                    # the viewers kept at once
//!         read_hold_ms: 60000                 # how long one is kept past its last read
//!         waiting_reads: 4
//!       - value: releases                     # a view whose viewers are of several kinds
//!         event: service.request.list.releases
//!         audience: viewer
//!         viewer: principal
//!         kinds:                              # who vouches for a principal of each
//!           user: "https://id.example"
//!           license: "https://licenses.example"
//!         max_viewers: 500
//!         read_hold_ms: 60000
//!         waiting_reads: 4
//! ```
//!
//! The host answers the request from the view, between two macrosteps of the
//! session, and no event of its name reaches the machine. What the deployment
//! alone decides is judged where it is read ([`validate`]):
//!
//! * the machine is a keyed pool (`sessions:`), whose host has a session to read;
//! * the list names a value, each value once and each request once, by the whole
//!   name of a request (`service.request.<name>`);
//! * an audience is `viewer`, on a machine bound to an open machine whose
//!   instances would view it, or a list of open machines, each once, each joined
//!   to the machine by a binding of each side;
//! * whose word a viewer is taken from, how many are kept and for how long are
//!   written exactly beside `audience: viewer`, none with a default, and as many
//!   are kept for those who read a value as for those who subscribe to it;
//! * `kinds:` gives each kind of principal the one issuer that vouches for it, no
//!   two kinds one: a subject is unique within its issuer alone (OpenID Connect
//!   Core 1.0, section 2);
//! * how many reads of one viewer, or of one instance where the view has none,
//!   wait for a position is written exactly where one may, and the reads that may
//!   wait at once leave room in the machine's inbox for what else it is sent.
//!
//! What the document must be for it, and what the deployment must prove to the
//! machine of who its viewers are, is judged where the machine is generated
//! ([`resolve`]), and one refusal tells either, `view/readable-mismatch`.
//!
//! Only the Rust machine holds a view, so a machine that lists one is refused for
//! any other backend where the view is (`view/backend-unsupported`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::forge::model::ViewerOf;
use crate::forge::view::readable::{Listed, ListedViewers, ReadableView};
use crate::mesh::deploy::{
    DeployConfig, MachineConfig, SessionKeySource, SessionsConfig, MAX_MESH_MILLIS,
};
use crate::mesh::error::{DeployError, ReadableAt};
use crate::mesh::pattern::CommunicationPattern;
use crate::mesh::principal::proof_of_person;
use crate::mesh::subscribable::{by_name, joined, viewing, Audience};
use crate::model::{HeldView, SCXMLModel};

/// One entry of a machine's `readable:` (docs/adr/0194, D7).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadableConfig {
    /// The id of the variable of the machine's document that holds the view.
    pub value: String,
    /// The request a client asks for a page by, `service.request.<name>`.
    pub event: String,
    /// Who may ask.
    pub audience: Audience,
    /// How many reads of one viewer, or of one instance where the view has none,
    /// wait at once for a position the session has not followed to (the amendment
    /// of 2026-12-27, A7): written, at least 1, exactly where the machine's
    /// `sessions:` names a `position_from`.
    #[serde(default)]
    pub waiting_reads: Option<u32>,
    /// Whose word the viewer of a read is taken from (the amendment of
    /// 2026-12-27, A1): written exactly where the audience is `viewer`.
    #[serde(default)]
    pub viewer: Option<ViewerWord>,
    /// The issuer that vouches for a principal of each kind (the amendment of
    /// 2026-12-27, A2): written exactly for a view whose viewers are of the kinds
    /// it names, each of them and no other.
    #[serde(default)]
    pub kinds: Option<Issuers>,
    /// How many viewers are kept at once for those who read (docs/adr/0151, D8):
    /// written, at least 1, exactly where the audience is `viewer`.
    #[serde(default)]
    pub max_viewers: Option<u32>,
    /// How long a viewer is kept past its last read, in milliseconds: written, at
    /// least 1, exactly where the audience is `viewer`.
    #[serde(default)]
    pub read_hold_ms: Option<u64>,
}

/// What a kind of one principal alone is written with in place of an issuer
/// (docs/adr/0194, the amendment of 2026-12-27, A2): no one vouches for it, the
/// machine that quotes it states it.
const SINGLE: &str = "single";

/// The issuer that vouches for a principal of each kind, in the order the entry
/// writes them: a kind written twice is kept twice, for [`validate`] to refuse,
/// where a map would keep the last alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Issuers(pub Vec<(String, String)>);

impl<'de> Deserialize<'de> for Issuers {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Written;
        impl<'de> serde::de::Visitor<'de> for Written {
            type Value = Issuers;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a mapping of a kind of principal to the issuer that vouches for it")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Issuers, A::Error> {
                let mut written = Vec::new();
                while let Some(entry) = map.next_entry::<String, String>()? {
                    written.push(entry);
                }
                Ok(Issuers(written))
            }
        }
        deserializer.deserialize_map(Written)
    }
}

/// Whose word the viewer of a read is taken from (docs/adr/0194, the amendment of
/// 2026-12-27, A1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewerWord {
    /// `viewer: principal`: the server's own, of the instance that asks: the person
    /// it is proved to act for, or the instance itself, as `<sce:viewer of>` of the
    /// view says.
    Principal,
}

/// A request a machine's host answers with a page, as the peer table of the
/// machine carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnsweredRead {
    /// The request.
    pub event: String,
    /// The machines whose instances may ask, in the order listed, or in name
    /// order where the audience is `viewer`.
    pub audience: Vec<String>,
    /// How many reads of one viewer, or of one instance where the view has none,
    /// wait at once; `None` where the machine reads no position, and no read
    /// waits.
    pub waiting_reads: Option<u32>,
    /// The viewers kept for those who read, for a view with a viewer.
    pub viewers: Option<AnsweredViewers>,
}

/// The viewers of a view whose pages a machine's host answers requests with, as
/// its peer table carries them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnsweredViewers {
    /// Who a viewer is.
    pub of: ViewerOf,
    /// The kinds of principal one is of, each with the issuer that vouches for it,
    /// in the order the entry writes them; none for a view of one kind.
    pub kinds: Vec<IssuedKind>,
    /// How many are kept at once.
    pub max_viewers: u32,
}

/// A kind of principal and the issuer that vouches for one of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssuedKind {
    pub kind: String,
    pub issuer: String,
}

impl ReadableConfig {
    /// The kinds the entry gives an issuer; none where it writes none.
    fn issuers(&self) -> &[(String, String)] {
        self.kinds.as_ref().map_or(&[], |issuers| &issuers.0)
    }
}

/// The entries of the machine `machine` of `cfg`; none for a machine that lists
/// no view or that the deployment does not declare.
fn entries<'c>(cfg: &'c DeployConfig, machine: &str) -> impl Iterator<Item = &'c ReadableConfig> {
    cfg.topology
        .values()
        .find_map(|device| device.machines.get(machine))
        .and_then(|own| own.readable.as_ref())
        .into_iter()
        .flatten()
}

/// The requests the host of `machine` answers with a page of a view, which its
/// document takes no transition on.
pub fn answered(cfg: &DeployConfig, machine: &str) -> BTreeSet<String> {
    entries(cfg, machine)
        .map(|entry| entry.event.clone())
        .collect()
}

/// Who a viewer is of the view the variable `id` holds, among `views`, those a
/// document holds; `None` where it holds none with a viewer.
fn viewer_of(views: &[HeldView], id: &str) -> Option<ViewerOf> {
    views
        .iter()
        .find(|held| held.id == id)
        .and_then(|held| held.resolved.as_ref())
        .and_then(|view| view.viewer.clone())
}

/// What the peer table of `machine`, whose document holds `views`, says of the
/// requests its host answers with a page, in the order its `readable:` lists them.
pub fn reads(cfg: &DeployConfig, machine: &str, views: &[HeldView]) -> Vec<AnsweredRead> {
    let machines = by_name(cfg);
    entries(cfg, machine)
        .map(|entry| AnsweredRead {
            event: entry.event.clone(),
            audience: match &entry.audience {
                Audience::Machines(listed) => listed.clone(),
                Audience::Viewer => viewing(&machines, machine)
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            },
            waiting_reads: entry.waiting_reads,
            viewers: viewer_of(views, &entry.value).zip(entry.max_viewers).map(
                |(of, max_viewers)| AnsweredViewers {
                    of,
                    kinds: entry
                        .issuers()
                        .iter()
                        .map(|(kind, issuer)| IssuedKind {
                            kind: kind.clone(),
                            issuer: issuer.clone(),
                        })
                        .collect(),
                    max_viewers,
                },
            ),
        })
        .collect()
}

/// Whether `event` is the whole name of a request.
fn is_request(event: &str) -> bool {
    !event.contains('*')
        && CommunicationPattern::ServiceRequest
            .match_suffix(event)
            .is_some_and(|suffix| !suffix.is_empty())
}

/// The refusal of an entry of `machine` that names `value`, at its field
/// `field`, which says `said` where that is one word.
fn at_field(value: &str, field: &'static str, said: Option<&str>) -> ReadableAt {
    ReadableAt::Field {
        value: value.to_string(),
        field,
        said: said.map(str::to_string),
    }
}

/// Refuse what a deployment's `readable:` says that cannot be kept, as the
/// module's documentation lists it. Walks machines in name order, and a
/// machine's entries in the order written, so the refusal reported first is the
/// same on every run.
pub fn validate(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines = by_name(cfg);
    for (&name, &machine) in &machines {
        let Some(entries) = &machine.readable else {
            continue;
        };
        let refuse = |(at, reason): (ReadableAt, String)| DeployError::ReadableMismatch {
            machine: name.to_string(),
            at,
            reason,
        };
        if entries.is_empty() {
            return Err(refuse((
                ReadableAt::List,
                "it lists no view, and a view no entry names is read by no one: list one, or \
                 remove the key"
                    .to_string(),
            )));
        }
        let Some(sessions) = &machine.sessions else {
            return Err(refuse((
                ReadableAt::List,
                "the machine declares no `sessions:`, and a page is read in a session of a keyed \
                 pool, whose host answers it in the session's order"
                    .to_string(),
            )));
        };
        let mut values: BTreeSet<&str> = BTreeSet::new();
        let mut events: BTreeSet<&str> = BTreeSet::new();
        // The reads that may wait at once, of every entry and everyone who asks.
        let mut waiting: u64 = 0;
        for entry in entries {
            let twice = !values.insert(&entry.value);
            entry_named(entry, twice, !events.insert(&entry.event)).map_err(refuse)?;
            let readers = match viewers(machine, entry).map_err(refuse)? {
                Some(kept) => {
                    if viewing(&machines, name).is_empty() {
                        return Err(refuse((
                            at_field(&entry.value, "audience", Some("viewer")),
                            "the audience is `viewer`, whoever asks shown the rows it may see, \
                             and the machine is bound to no open machine (`instances: open`) \
                             whose instances would ask"
                                .to_string(),
                        )));
                    }
                    u64::from(kept.max_viewers)
                }
                None => readers(&machines, name, machine, entry).map_err(refuse)?,
            };
            let each = waits(sessions, entry).map_err(refuse)?;
            waiting = waiting.saturating_add(readers.saturating_mul(u64::from(each)));
        }
        if waiting >= u64::from(sessions.max_inbox) {
            return Err(refuse((
                ReadableAt::List,
                format!(
                    "{waiting} reads of its entries may wait at once, `waiting_reads` of each \
                     instance their audiences admit (`max_instances`) or of each viewer kept \
                     (`max_viewers`), and an inbox of the machine holds {} inputs \
                     (`sessions.max_inbox`), so reads alone would fill it: raise `max_inbox` \
                     past them, or lower `waiting_reads`",
                    sessions.max_inbox
                ),
            )));
        }
    }
    Ok(())
}

/// Refuse an entry that does not name one view and one request: `value_twice` and
/// `event_twice` where one listed before it names the same.
fn entry_named(
    entry: &ReadableConfig,
    value_twice: bool,
    event_twice: bool,
) -> Result<(), (ReadableAt, String)> {
    let (value, event) = (entry.value.as_str(), entry.event.as_str());
    let of_the_entry = || ReadableAt::Entry {
        value: value.to_string(),
    };
    if value.is_empty() {
        return Err((
            of_the_entry(),
            "the entry names no value: `value` is the id of a variable of the machine's document \
             that holds a view"
                .to_string(),
        ));
    }
    if value_twice {
        return Err((
            of_the_entry(),
            "the value is listed twice, and a view is asked for by one request".to_string(),
        ));
    }
    if !is_request(event) {
        return Err((
            at_field(value, "event", Some(event)),
            "it is not the whole name of a request, `service.request.<name>`, which is what a \
             client sends"
                .to_string(),
        ));
    }
    if event_twice {
        return Err((
            at_field(value, "event", Some(event)),
            "another entry lists the request, and a request is answered with a page of one view"
                .to_string(),
        ));
    }
    Ok(())
}

/// The viewers `entry` of `machine` keeps for those who read, or the refusal of what
/// it says of them; `None` for an entry whose audience is a list of machines.
fn viewers<'e>(
    machine: &MachineConfig,
    entry: &'e ReadableConfig,
) -> Result<Option<ListedViewers<'e>>, (ReadableAt, String)> {
    let refuse =
        |field: &'static str, reason: String| Err((at_field(&entry.value, field, None), reason));
    match (&entry.audience, entry.viewer) {
        (Audience::Machines(_), word) => {
            let of_viewers = [
                ("viewer", word.is_some()),
                ("kinds", entry.kinds.is_some()),
                ("max_viewers", entry.max_viewers.is_some()),
                ("read_hold_ms", entry.read_hold_ms.is_some()),
            ];
            match of_viewers.into_iter().find(|(_, written)| *written) {
                Some((field, _)) => refuse(
                    field,
                    "it is written, and the audience is a list of machines, every instance of \
                     which is shown the same page: a view with a viewer, whose reads keep one, \
                     is listed with `audience: viewer`"
                        .to_string(),
                ),
                None => Ok(None),
            }
        }
        (Audience::Viewer, None) => refuse(
            "viewer",
            "it is not written and has no default: the audience is `viewer`, and \
             `viewer: principal` says that a viewer is who the server itself knows the asking \
             instance as"
                .to_string(),
        ),
        (Audience::Viewer, Some(ViewerWord::Principal)) => {
            issued(entry).map_err(|reason| (at_field(&entry.value, "kinds", None), reason))?;
            let kept = ListedViewers {
                kinds: entry.issuers(),
                max_viewers: entry.max_viewers.unwrap_or(0),
                read_hold_ms: entry.read_hold_ms.unwrap_or(0),
            };
            for (field, written, bound, what) in [
                (
                    "max_viewers",
                    entry.max_viewers.is_some(),
                    u64::from(kept.max_viewers),
                    "how many viewers are kept at once",
                ),
                (
                    "read_hold_ms",
                    entry.read_hold_ms.is_some(),
                    kept.read_hold_ms,
                    "how many milliseconds a viewer is kept past its last read",
                ),
            ] {
                if !written {
                    return refuse(
                        field,
                        format!("it is not written and has no default: the bound is {what}"),
                    );
                }
                if bound == 0 {
                    return refuse(field, "it is 0, and the bound is 1 at least".to_string());
                }
            }
            if kept.read_hold_ms > MAX_MESH_MILLIS {
                return refuse(
                    "read_hold_ms",
                    format!("it is past {MAX_MESH_MILLIS}, which no Mesh core can count to"),
                );
            }
            // The machine keeps one table of viewers of a view, whoever they are kept for.
            let subscribed = machine
                .subscribable
                .iter()
                .flatten()
                .find(|value| value.value == entry.value)
                .and_then(|value| value.max_viewers)
                .filter(|other| *other != kept.max_viewers);
            if let Some(other) = subscribed {
                return refuse(
                    "max_viewers",
                    format!(
                        "it is {}, and `subscribable:` of the machine says {other} of the same \
                         value, whose viewers are one set, whether they read it or subscribe to \
                         it: write one number",
                        kept.max_viewers
                    ),
                );
            }
            Ok(Some(kept))
        }
    }
}

/// Refuse `kinds:` of `entry` where it does not say, of a principal the server was told
/// of, which one kind it is of: its issuer is all that tells (docs/adr/0194, the
/// amendment of 2026-12-27, A2). Whether the kinds are the view's is judged beside the
/// view ([`resolve`]).
fn issued(entry: &ReadableConfig) -> Result<(), String> {
    let Some(Issuers(written)) = &entry.kinds else {
        return Ok(());
    };
    if written.is_empty() {
        return Err(
            "it names no kind: give each kind the view names the issuer that vouches for it, or \
             remove the key"
                .to_string(),
        );
    }
    let mut kinds: BTreeSet<&str> = BTreeSet::new();
    let mut issuers: BTreeMap<&str, &str> = BTreeMap::new();
    for (kind, issuer) in written {
        if !kinds.insert(kind) {
            return Err(format!("it names the kind '{kind}' twice"));
        }
        if issuer.is_empty() {
            return Err(format!(
                "it gives the kind '{kind}' an empty issuer, and no proof is made by one"
            ));
        }
        if issuer == SINGLE {
            return Err(format!(
                "it says the kind '{kind}' is of one principal (`{SINGLE}`), which a machine \
                 states that judged the caller and quotes it; under `viewer: principal` a \
                 viewer is who a proof names, and a proof has an issuer"
            ));
        }
        if let Some(other) = issuers.insert(issuer, kind) {
            return Err(format!(
                "it gives '{issuer}' for both '{other}' and '{kind}', and a principal it vouches \
                 for would be of either: an issuer is of one kind"
            ));
        }
    }
    Ok(())
}

/// How many instances the audience of `entry`, listed by `machine` under `name`,
/// admits at most, or the refusal of an audience that cannot be kept: none for
/// `viewer`, whose readers are its viewers ([`viewers`]).
fn readers(
    machines: &BTreeMap<&str, &MachineConfig>,
    name: &str,
    machine: &MachineConfig,
    entry: &ReadableConfig,
) -> Result<u64, (ReadableAt, String)> {
    let value = entry.value.as_str();
    let listed = match &entry.audience {
        Audience::Machines(listed) => listed,
        Audience::Viewer => return Ok(0),
    };
    if listed.is_empty() {
        return Err((
            at_field(value, "audience", None),
            "the audience names no machine, so no instance may ask: name the open machines whose \
             instances may, or remove the entry"
                .to_string(),
        ));
    }
    let mut named: BTreeSet<&str> = BTreeSet::new();
    let mut readers: u64 = 0;
    for member in listed {
        let refuse = |reason: &str| {
            Err((
                ReadableAt::Audience {
                    value: value.to_string(),
                    machine: member.clone(),
                },
                reason.to_string(),
            ))
        };
        if !named.insert(member) {
            return refuse("the audience names the machine twice");
        }
        let Some(&other) = machines.get(member.as_str()) else {
            return refuse("the deployment declares no machine of that name");
        };
        // The terms of membership are an open machine's, and every open machine
        // writes them (`deploy::validate_instances`).
        let Some(members) = other.members.filter(|_| other.is_open()) else {
            return refuse(
                "it is not an open machine (`instances: open`), and a reader is an instance of \
                 one, which the server knows as it arrives",
            );
        };
        if !joined(name, machine, member, other) {
            return refuse(
                "no binding of each side joins the two machines: an instance asks on the binding \
                 it dials, and the server answers on its own",
            );
        }
        readers = readers.saturating_add(u64::from(members.max_instances));
    }
    Ok(readers)
}

/// How many reads of one viewer or one instance wait at once for `entry` of a machine whose
/// pool is `sessions`: none where it reads no position.
fn waits(sessions: &SessionsConfig, entry: &ReadableConfig) -> Result<u32, (ReadableAt, String)> {
    let refuse = |reason: &str| {
        Err((
            at_field(&entry.value, "waiting_reads", None),
            reason.to_string(),
        ))
    };
    match (&sessions.position_from, entry.waiting_reads) {
        (Some(_), None) => refuse(
            "it is not written and has no default: the machine's `sessions.position_from` lets a \
             read wait until its session has followed to a position, and the bound is how many of \
             one viewer, or of one instance where the view has none, wait at once",
        ),
        (Some(_), Some(0)) => refuse("it is 0, and the bound is 1 at least"),
        (Some(_), Some(each)) => Ok(each),
        (None, Some(_)) => refuse(
            "it is written, and the machine's `sessions:` names no `position_from`, so no read \
             waits",
        ),
        (None, None) => Ok(0),
    }
}

/// The views of the document `model` that `cfg` lets clients of `machine` read by
/// pages, each with the records its requests are read and answered by, or the
/// refusal of one the document does not fit
/// ([`crate::forge::view::readable::resolve`]).
pub fn resolve(
    machine: &str,
    model: &SCXMLModel,
    cfg: &DeployConfig,
) -> Result<Vec<ReadableView>, DeployError> {
    let host = host_reads(cfg, machine);
    let machines = by_name(cfg);
    entries(cfg, machine)
        .map(|entry| {
            let reply = CommunicationPattern::ServiceRequest
                .infer_reply_event(&entry.event)
                .unwrap_or_default();
            crate::forge::view::readable::resolve(
                model,
                &Listed {
                    value: &entry.value,
                    event: &entry.event,
                    reply: &reply,
                    read_by_the_host: &host,
                    viewers: match &entry.audience {
                        Audience::Machines(_) => None,
                        Audience::Viewer => entry.max_viewers.zip(entry.read_hold_ms).map(
                            |(max_viewers, read_hold_ms)| ListedViewers {
                                kinds: entry.issuers(),
                                max_viewers,
                                read_hold_ms,
                            },
                        ),
                    },
                },
            )
            .and_then(|view| told(cfg, &machines, machine, &view).map(|()| view))
            .map_err(|reason| DeployError::ReadableMismatch {
                machine: machine.to_string(),
                at: ReadableAt::Entry {
                    value: entry.value.clone(),
                },
                reason,
            })
        })
        .collect()
}

/// Refuse `view`, which `machine` lets clients read, where the deployment does not
/// tell its host who a viewer of it is: no person is proved to the machine, or the
/// instances of several machines ask, whose ids are each a machine's own.
fn told(
    cfg: &DeployConfig,
    machines: &BTreeMap<&str, &MachineConfig>,
    machine: &str,
    view: &ReadableView,
) -> Result<(), String> {
    match view.viewer.as_ref().map(|viewer| &viewer.of) {
        None => Ok(()),
        // Who the server itself knows an instance to act for is its person.
        Some(of @ (ViewerOf::Person | ViewerOf::Principal { .. })) => proof_of_person(machine, cfg)
            .map_err(|why| {
                format!(
                    "'{}' holds a view whose viewers are {}, and no person an instance acts for \
                     is proved to the machine: {why} (docs/adr/0116, D10)",
                    view.value,
                    match of {
                        ViewerOf::Principal { .. } => "principals",
                        ViewerOf::Person | ViewerOf::Instance => "persons",
                    }
                )
            }),
        Some(ViewerOf::Instance) => {
            let asking = viewing(machines, machine);
            if asking.len() > 1 {
                return Err(format!(
                    "'{}' holds a view whose viewers are instances, and the instances of {} \
                     would ask: an id is told apart among the instances of one machine alone \
                     (docs/adr/0113, D1)",
                    view.value,
                    asking.join(" and ")
                ));
            }
            Ok(())
        }
    }
}

/// The fields the host of `machine` reads out of every request: the key of its
/// session, and the position it waits for. A field neither names is none; what
/// names nothing is refused where the pool is resolved.
fn host_reads(cfg: &DeployConfig, machine: &str) -> Vec<String> {
    let Some(sessions) = cfg
        .topology
        .values()
        .find_map(|device| device.machines.get(machine))
        .and_then(|own| own.sessions.as_ref())
    else {
        return Vec::new();
    };
    let key = match sessions.key_source() {
        Ok(SessionKeySource::Field(field)) => Some(field),
        Ok(SessionKeySource::Client | SessionKeySource::One) | Err(_) => None,
    };
    key.into_iter()
        .chain(sessions.position_field().ok().flatten())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::view::held::ResolvedView;
    use crate::forge::view::readable::ReadViewer;
    use crate::mesh::deploy::parse_deploy_str;
    use crate::mesh::subscribable::SubscribableConfig;

    /// A pool that lists `entries`, each a flow mapping, bound to the open machine
    /// `console` over `https`, with `sessions` written into its own; and beside them
    /// `clock`, which runs once and is bound to it, and `tablet`, open and bound to
    /// nothing.
    fn deployment(sessions: &str, entries: &[&str]) -> String {
        let listed: String = entries
            .iter()
            .map(|entry| format!("          - {{ {entry} }}\n"))
            .collect();
        let readable = if entries.is_empty() {
            "        readable: []\n".to_string()
        } else {
            format!("        readable:\n{listed}")
        };
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      inventory:
        source: inventory.scxml
{sessions}{readable}        bindings:
          "#console": {{ transport: https, listen: "127.0.0.1:9443" }}
          "#clock": {{ transport: https, listen: "127.0.0.1:9444" }}
      clock:
        source: clock.scxml
        bindings:
          "#inventory": {{ transport: https, url: "https://inventory.example" }}
  desk:
    machines:
      console:
        source: console.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }}
        bindings:
          "#inventory": {{ transport: https, url: "https://inventory.example" }}
      tablet:
        source: tablet.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }}
"##
        )
    }

    const POOL: &str = "        sessions: { key_from: none, idle_ms: 60000 }\n";
    const ASSETS: &str = "value: assets, event: service.request.list.assets, audience: [console]";
    const PEOPLE: &str = "value: people, event: service.request.list.people, audience: [console]";

    /// docs/adr/0194, D7: each entry is read as written, and the peer table says of
    /// each request who may ask it and how many of one instance wait. Red if an
    /// entry is lost, or given to a machine that lists none.
    #[test]
    fn a_machines_readable_views_are_read_with_their_requests() {
        let cfg = parse_deploy_str(&deployment(POOL, &[ASSETS, PEOPLE])).expect("two views");
        let read = |event: &str| AnsweredRead {
            event: event.to_string(),
            audience: vec!["console".to_string()],
            waiting_reads: None,
            viewers: None,
        };
        assert_eq!(
            reads(&cfg, "inventory", &[]),
            vec![
                read("service.request.list.assets"),
                read("service.request.list.people"),
            ]
        );
        assert_eq!(
            answered(&cfg, "inventory"),
            BTreeSet::from([
                "service.request.list.assets".to_string(),
                "service.request.list.people".to_string(),
            ])
        );
        assert!(reads(&cfg, "console", &[]).is_empty());
        assert!(answered(&cfg, "elsewhere").is_empty());
    }

    /// The refusal of `yaml`: where it stands, and why.
    fn refusal(yaml: &str) -> (ReadableAt, String) {
        match parse_deploy_str(yaml) {
            Err(DeployError::ReadableMismatch {
                machine,
                at,
                reason,
            }) => {
                assert_eq!(machine, "inventory");
                (at, reason)
            }
            other => panic!("{yaml}: expected ReadableMismatch, got {other:?}"),
        }
    }

    /// docs/adr/0194, D7: what does not name one view, one request and its readers
    /// is refused where it stands. Red if any of them is taken.
    #[test]
    fn readable_views_that_cannot_be_kept_are_refused() {
        let of = |machine: &str| ReadableAt::Audience {
            value: "assets".to_string(),
            machine: machine.to_string(),
        };
        let entry = |value: &str| ReadableAt::Entry {
            value: value.to_string(),
        };
        let audience = |list: &str| ASSETS.replace("[console]", list);
        let event = |name: &str| ASSETS.replace("service.request.list.assets", name);
        for (entries, at, said) in [
            (vec![], ReadableAt::List, "it lists no view"),
            (
                vec![ASSETS.replace("assets, event", "'', event")],
                entry(""),
                "names no value",
            ),
            (
                vec![ASSETS.to_string(), ASSETS.to_string()],
                entry("assets"),
                "listed twice",
            ),
            (
                vec![event("list.assets")],
                at_field("assets", "event", Some("list.assets")),
                "not the whole name of a request",
            ),
            (
                vec![event("service.request.*")],
                at_field("assets", "event", Some("service.request.*")),
                "not the whole name of a request",
            ),
            (
                vec![
                    ASSETS.to_string(),
                    PEOPLE.replace("list.people", "list.assets"),
                ],
                at_field("people", "event", Some("service.request.list.assets")),
                "another entry lists the request",
            ),
            (
                vec![format!("{ASSETS}, viewer: principal")],
                at_field("assets", "viewer", None),
                "is listed with `audience: viewer`",
            ),
            (
                vec![format!("{ASSETS}, kinds: {{ user: u }}")],
                at_field("assets", "kinds", None),
                "is listed with `audience: viewer`",
            ),
            (
                vec![format!("{ASSETS}, max_viewers: 3")],
                at_field("assets", "max_viewers", None),
                "is listed with `audience: viewer`",
            ),
            (
                vec![format!("{ASSETS}, read_hold_ms: 3")],
                at_field("assets", "read_hold_ms", None),
                "is listed with `audience: viewer`",
            ),
            (
                vec![audience("[]")],
                at_field("assets", "audience", None),
                "names no machine",
            ),
            (
                vec![audience("[console, console]")],
                of("console"),
                "names the machine twice",
            ),
            (
                vec![audience("[nobody]")],
                of("nobody"),
                "declares no machine of that name",
            ),
            (
                vec![audience("[clock]")],
                of("clock"),
                "not an open machine",
            ),
            (
                vec![audience("[tablet]")],
                of("tablet"),
                "no binding of each side",
            ),
        ] {
            let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
            let (found, reason) = refusal(&deployment(POOL, &entries));
            assert_eq!(found, at, "{reason}");
            assert!(reason.contains(said), "{said}: {reason}");
        }
        let (at, reason) = refusal(&deployment("", &[ASSETS]));
        assert_eq!(at, ReadableAt::List);
        assert!(reason.contains("declares no `sessions:`"), "{reason}");
    }

    /// The amendment of 2026-12-27, A7: how many reads of one instance wait is
    /// written exactly where the pool reads a position, and the reads that may wait
    /// at once, of every instance the audience admits, leave a place in the inbox.
    /// Red if the bound is read one off, or is given a default.
    #[test]
    fn the_reads_that_wait_leave_room_in_the_inbox() {
        let following = |inbox: u32| {
            format!(
                "        sessions: {{ key_from: none, idle_ms: 60000, position_from: data.seen, \
                 max_inbox: {inbox} }}\n        follows: [stock]\n"
            )
        };
        let stock = |yaml: String| {
            yaml.replace(
                "      clock:\n",
                "      stock:\n        source: stock.scxml\n        sessions: { key_from: none, \
                 idle_ms: 60000 }\n        journal: true\n      clock:\n",
            )
        };
        let waits = |each: &str| format!("{ASSETS}{each}");
        let bound = || at_field("assets", "waiting_reads", None);
        for (sessions, each, at, said) in [
            (
                following(64),
                "",
                bound(),
                "is not written and has no default",
            ),
            (following(64), ", waiting_reads: 0", bound(), "it is 0"),
            (
                POOL.to_string(),
                ", waiting_reads: 3",
                bound(),
                "names no `position_from`",
            ),
            // Four instances of three reads each.
            (
                following(12),
                ", waiting_reads: 3",
                ReadableAt::List,
                "12 reads of its entries may wait at once",
            ),
        ] {
            let (found, reason) = refusal(&stock(deployment(&sessions, &[&waits(each)])));
            assert_eq!(found, at, "{reason}");
            assert!(reason.contains(said), "{said}: {reason}");
        }
        let yaml = stock(deployment(&following(13), &[&waits(", waiting_reads: 3")]));
        let cfg = parse_deploy_str(&yaml).expect("one place beside the reads that wait");
        assert_eq!(reads(&cfg, "inventory", &[])[0].waiting_reads, Some(3));
    }

    /// The view `people` holds, each viewer shown its own rows.
    fn people(of: ViewerOf) -> [HeldView; 1] {
        [HeldView {
            id: "people".to_string(),
            view: "People".to_string(),
            resolved: Some(ResolvedView {
                document: "people".to_string(),
                value: "PeopleValue".to_string(),
                row: "Person".to_string(),
                viewer: Some(of),
                key: vec!["id".to_string()],
                parameters: false,
                page: None,
                viewer_identity: None,
                tables: Vec::new(),
                reference: Err("the test resolves no plan of the view".to_string()),
            }),
            ..HeldView::default()
        }]
    }

    const VIEWED: &str = "value: people, event: service.request.list.people, audience: viewer";
    const KEPT: &str = ", viewer: principal, max_viewers: 3, read_hold_ms: 60000";

    /// docs/adr/0194, D7: the peer table says of a view with a viewer who one is, by
    /// the view's own word, and how many are kept; and who may ask is every open
    /// machine joined to the machine. Red if the audience `viewer` is said as none.
    #[test]
    fn a_view_with_a_viewer_is_read_by_the_instances_that_would_view_it() {
        let viewed = format!("{VIEWED}{KEPT}");
        let cfg = parse_deploy_str(&deployment(POOL, &[&viewed, ASSETS])).expect("two views");
        for of in [ViewerOf::Person, ViewerOf::Instance] {
            let read = reads(&cfg, "inventory", &people(of.clone()));
            assert_eq!(read[0].audience, ["console"]);
            assert_eq!(
                read[0].viewers,
                Some(AnsweredViewers {
                    of,
                    kinds: Vec::new(),
                    max_viewers: 3
                })
            );
            assert_eq!(read[1].viewers, None);
        }
    }

    /// docs/adr/0194, D7: whose word a viewer is taken from, how many are kept and
    /// how long are written beside `audience: viewer`, and as many are kept as for
    /// those who subscribe to the value. Red if one is given a default, or read one
    /// off.
    #[test]
    fn viewers_that_cannot_be_kept_are_refused() {
        let at = |field| at_field("people", field, None);
        for (kept, stands, said) in [
            ("", at("viewer"), "is not written and has no default"),
            (
                ", viewer: principal, read_hold_ms: 1",
                at("max_viewers"),
                "is not written and has no default",
            ),
            (
                ", viewer: principal, max_viewers: 0, read_hold_ms: 1",
                at("max_viewers"),
                "it is 0",
            ),
            (
                ", viewer: principal, max_viewers: 1",
                at("read_hold_ms"),
                "is not written and has no default",
            ),
            (
                ", viewer: principal, max_viewers: 1, read_hold_ms: 0",
                at("read_hold_ms"),
                "it is 0",
            ),
            (
                ", viewer: principal, max_viewers: 1, read_hold_ms: 18446744073709551615",
                at("read_hold_ms"),
                "which no Mesh core can count to",
            ),
        ] {
            let (found, reason) = refusal(&deployment(POOL, &[&format!("{VIEWED}{kept}")]));
            assert_eq!(found, stands, "{reason}");
            assert!(reason.contains(said), "{said}: {reason}");
        }

        // The open machine is bound to nothing, so no instance of it would ask.
        let unbound = deployment(POOL, &[&format!("{VIEWED}{KEPT}")]).replace(
            "        bindings:
          \"#inventory\": { transport: https, url: \"https://inventory.example\" }
      tablet:",
            "      tablet:",
        );
        let (found, reason) = refusal(&unbound);
        assert_eq!(found, at_field("people", "audience", Some("viewer")));
        assert!(reason.contains("bound to no open machine"), "{reason}");

        // Subscribed to as well, the value has one set of viewers.
        let cfg = parse_deploy_str(&deployment(POOL, &[&format!("{VIEWED}{KEPT}")]))
            .expect("a view with a viewer");
        let mut machine = cfg.topology["cloud"].machines["inventory"].clone();
        let entry = machine.readable.clone().expect("the key is written")[0].clone();
        let mut kept = |most: u32| {
            machine.subscribable = Some(vec![SubscribableConfig {
                value: "people".to_string(),
                audience: Audience::Viewer,
                tombstones: Some(8),
                tombstone_retention_ms: Some(1000),
                max_viewers: Some(most),
            }]);
            viewers(&machine, &entry)
        };
        let (found, reason) = kept(4).expect_err("two numbers of one set");
        assert_eq!(found, at("max_viewers"));
        assert!(reason.contains("says 4 of the same value"), "{reason}");
        assert!(kept(3).is_ok(), "one number of the two");
    }

    /// The amendment of 2026-12-27, A7: the reads that may wait of a view with a
    /// viewer are `waiting_reads` of each viewer kept, whichever of its instances
    /// ask. Red if they are counted by the instances.
    #[test]
    fn the_reads_of_viewers_that_wait_leave_room_in_the_inbox() {
        let yaml = |inbox: u32| {
            deployment(
                &format!(
                    "        sessions: {{ key_from: none, idle_ms: 60000, position_from: \
                     data.seen, max_inbox: {inbox} }}\n        follows: [stock]\n"
                ),
                &[&format!("{VIEWED}{KEPT}, waiting_reads: 2")],
            )
            .replace(
                "      clock:\n",
                "      stock:\n        source: stock.scxml\n        sessions: { key_from: none, \
                 idle_ms: 60000 }\n        journal: true\n      clock:\n",
            )
        };
        let (found, reason) = refusal(&yaml(6));
        assert_eq!(found, ReadableAt::List);
        assert!(
            reason.contains("6 reads of its entries may wait at once"),
            "{reason}"
        );
        parse_deploy_str(&yaml(7)).expect("one place beside the reads that wait");
    }

    /// docs/adr/0194, A2: each kind of principal is given the one issuer that vouches for
    /// it, which the peer table says as it is written. Red if a kind written twice is read
    /// as its last, if an issuer vouches for two kinds, or if a kind that no proof is made
    /// of is taken under `viewer: principal`.
    #[test]
    fn a_kind_of_principal_is_vouched_for_by_one_issuer() {
        let viewed = |kinds: &str| {
            let entry = format!("{VIEWED}{KEPT}, kinds: {{ {kinds} }}");
            deployment(POOL, &[&entry])
        };
        let yaml = viewed("user: https://id.example, license: https://licenses.example");
        let cfg = parse_deploy_str(&yaml).expect("an issuer of each");
        let of = ViewerOf::Principal {
            kinds: ["license", "user"].map(str::to_string).into(),
        };
        let vouched = |kind: &str, issuer: &str| IssuedKind {
            kind: kind.to_string(),
            issuer: issuer.to_string(),
        };
        assert_eq!(
            reads(&cfg, "inventory", &people(of.clone()))[0].viewers,
            Some(AnsweredViewers {
                of,
                kinds: vec![
                    vouched("user", "https://id.example"),
                    vouched("license", "https://licenses.example"),
                ],
                max_viewers: 3
            })
        );
        for (kinds, said) in [
            ("", "it names no kind"),
            ("user: a, user: b", "names the kind 'user' twice"),
            ("user: ''", "gives the kind 'user' an empty issuer"),
            (
                "user: a, anonymous: single",
                "says the kind 'anonymous' is of one principal",
            ),
            ("user: a, staff: a", "gives 'a' for both 'user' and 'staff'"),
        ] {
            let (found, reason) = refusal(&viewed(kinds));
            assert_eq!(found, at_field("people", "kinds", None), "{reason}");
            assert!(reason.contains(said), "{said}: {reason}");
        }
    }

    /// docs/adr/0194, D7: a host is told who a viewer is by what the deployment proves
    /// to the machine: the person an instance acts for, or an id among the instances
    /// of one machine. Red if a view is let read whose viewer nobody can be, or could
    /// be two.
    #[test]
    fn a_viewer_the_deployment_does_not_tell_is_refused() {
        let viewed = format!("{VIEWED}{KEPT}");
        let view = |of| ReadableView {
            value: "people".to_string(),
            event: "service.request.list.people".to_string(),
            request: "Ask".to_string(),
            page: "Page".to_string(),
            viewer: Some(ReadViewer {
                of,
                max_viewers: 3,
                read_hold_ms: 60_000,
            }),
        };
        let judge = |yaml: &str, of| {
            let cfg = parse_deploy_str(yaml).expect("a deployment");
            told(&cfg, &by_name(&cfg), "inventory", &view(of))
        };
        let yaml = deployment(POOL, &[&viewed]);
        let unproved = judge(&yaml, ViewerOf::Person).expect_err("no key is proved");
        assert!(unproved.contains("which proves no key"), "{unproved}");
        assert_eq!(judge(&yaml, ViewerOf::Instance), Ok(()));

        let two = yaml.replace(
            "          \"#clock\"",
            "          \"#tablet\": { transport: https, listen: \"127.0.0.1:9445\" }
          \"#clock\"",
        ) + "        bindings:
          \"#inventory\": { transport: https, url: \"https://inventory.example\" }
";
        let ambiguous = judge(&two, ViewerOf::Instance).expect_err("two ids may be one text");
        assert!(ambiguous.contains("console and tablet"), "{ambiguous}");
    }
}
