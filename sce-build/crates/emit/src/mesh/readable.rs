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
//! ```
//!
//! The host answers the request from the view, between two macrosteps of the
//! session, and no event of its name reaches the machine. What the deployment
//! alone decides is judged where it is read ([`validate`]):
//!
//! * the machine is a keyed pool (`sessions:`), whose host has a session to read;
//! * the list names a value, each value once and each request once, by the whole
//!   name of a request (`service.request.<name>`);
//! * an audience is a list of open machines, each once, each joined to the
//!   machine by a binding of each side;
//! * how many reads of one instance wait for a position is written exactly where
//!   one may, and the reads that may wait at once leave room in the machine's
//!   inbox for what else it is sent.
//!
//! What the document must be for it is judged where the machine is generated
//! ([`resolve`]), and one refusal tells either, `view/readable-mismatch`.
//!
//! Only the Rust machine holds a view, so a machine that lists one is refused for
//! any other backend where the view is (`view/backend-unsupported`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::forge::view::readable::{Listed, ReadableView};
use crate::mesh::deploy::{DeployConfig, MachineConfig, SessionKeySource, SessionsConfig};
use crate::mesh::error::{DeployError, ReadableAt};
use crate::mesh::pattern::CommunicationPattern;
use crate::mesh::subscribable::{by_name, joined, Audience};
use crate::model::SCXMLModel;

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
    /// How many reads of one instance wait at once for a position the session
    /// has not followed to (the amendment of 2026-12-27, A7): written, at least
    /// 1, exactly where the machine's `sessions:` names a `position_from`.
    #[serde(default)]
    pub waiting_reads: Option<u32>,
}

/// A request a machine's host answers with a page, as the peer table of the
/// machine carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnsweredRead {
    /// The request.
    pub event: String,
    /// The machines whose instances may ask, in the order listed.
    pub audience: Vec<String>,
    /// How many reads of one instance wait at once; `None` where the machine
    /// reads no position, and no read waits.
    pub waiting_reads: Option<u32>,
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

/// What the peer table of `machine` says of the requests its host answers with a
/// page, in the order its `readable:` lists them.
pub fn reads(cfg: &DeployConfig, machine: &str) -> Vec<AnsweredRead> {
    entries(cfg, machine)
        .map(|entry| AnsweredRead {
            event: entry.event.clone(),
            audience: match &entry.audience {
                Audience::Machines(listed) => listed.clone(),
                Audience::Viewer => Vec::new(),
            },
            waiting_reads: entry.waiting_reads,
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
        // The reads that may wait at once, of every entry and every instance.
        let mut waiting: u64 = 0;
        for entry in entries {
            let twice = !values.insert(&entry.value);
            entry_named(entry, twice, !events.insert(&entry.event)).map_err(refuse)?;
            let readers = readers(&machines, name, machine, entry).map_err(refuse)?;
            let each = waits(sessions, entry).map_err(refuse)?;
            waiting = waiting.saturating_add(readers.saturating_mul(u64::from(each)));
        }
        if waiting >= u64::from(sessions.max_inbox) {
            return Err(refuse((
                ReadableAt::List,
                format!(
                    "{waiting} reads of its entries may wait at once, `waiting_reads` of each \
                     instance their audiences admit (`max_instances`), and an inbox of the \
                     machine holds {} inputs (`sessions.max_inbox`), so reads alone would fill \
                     it: raise `max_inbox` past them, or lower `waiting_reads`",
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

/// How many instances the audience of `entry`, listed by `machine` under `name`,
/// admits at most, or the refusal of an audience that cannot be kept.
fn readers(
    machines: &BTreeMap<&str, &MachineConfig>,
    name: &str,
    machine: &MachineConfig,
    entry: &ReadableConfig,
) -> Result<u64, (ReadableAt, String)> {
    let value = entry.value.as_str();
    let listed =
        match &entry.audience {
            Audience::Machines(listed) => listed,
            Audience::Viewer => return Err((
                at_field(value, "audience", Some("viewer")),
                "the audience is `viewer`, each reader given the rows it may see, and the host \
                 holds no viewer for a read: list the open machines whose instances may read a \
                 view with no viewer"
                    .to_string(),
            )),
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

/// How many reads of one instance wait at once for `entry` of a machine whose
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
             one instance wait at once",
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
                },
            )
            .and_then(|view| held_for_everyone(model, entry).map(|()| view))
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

/// Refuse an audience of machines for a view with a viewer, whose rows are one
/// reader's.
fn held_for_everyone(model: &SCXMLModel, entry: &ReadableConfig) -> Result<(), String> {
    let of_a_viewer = model
        .views
        .iter()
        .filter(|held| held.id == entry.value)
        .find(|held| held.resolved.as_ref().is_some_and(|view| view.viewer));
    match (of_a_viewer, &entry.audience) {
        (Some(held), Audience::Machines(_)) => Err(format!(
            "'{}' holds the view '{}', which shows each viewer the rows it may see, and the \
             audience is a list of machines, every instance of which would be shown the same",
            entry.value, held.view
        )),
        (Some(_) | None, Audience::Viewer) | (None, Audience::Machines(_)) => Ok(()),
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
    use crate::mesh::deploy::parse_deploy_str;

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
        };
        assert_eq!(
            reads(&cfg, "inventory"),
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
        assert!(reads(&cfg, "console").is_empty());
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
                vec![audience("viewer")],
                at_field("assets", "audience", Some("viewer")),
                "holds no viewer",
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
        assert_eq!(reads(&cfg, "inventory")[0].waiting_reads, Some(3));
    }
}
