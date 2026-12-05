// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of the schedules a simulation host writes (docs/adr/0178, D7 and
//! A12): `sce-codegen formal schedules`.
//!
//! A run of a host is a behaviour of the model, or the host is wrong. Until a
//! deployment's model is composed, each projection of a run is read alone, and
//! this is the projection of its door: the `door` entries of a schedule and
//! what its `machine` entries were `told`, in order, read through
//! `docs/formal/sim_schedule_inbox_service.json` as the inbox history
//! (`tests/forge/conformance/inbox_history.schema.json`) that the checker
//! of `crate::inbox_history` holds to the promise `docs/formal/InboxService.tla`.
//! A schedule that history is not linearizable for is not a behaviour of the
//! promise, and is refused as `formal/schedule-not-a-behaviour`: a defect of
//! the host, the generated world or the runtime, never a verdict about the
//! documents.
//!
//! The mapping is data, compiled into the judge ([`MAPPING_JSON`]), and read
//! into the rules each of its rows is ([`Mapping`]): which member of an entry
//! is the poster, the session, the input, the door and the outcome of a post,
//! and which is the session and the item of a call of the owner. A row of a
//! shape this judge does not read refuses the mapping rather than being read
//! as something else. The run's end decides whether the history is of a whole
//! run, every input a post took entered, or of a run cut short, which may end
//! holding inputs it took (the mapping's `history.whole`).
//!
//! What a schedule does not say, the deployment it ran does: which actors are
//! machines and which posters, the capacity of the machines' inboxes and how
//! many inputs the posters post. The judge reads it from a deployments file
//! (`deployments`, each with its `id`, its `capacity` and its `actors` in the
//! order the host numbers them), the form of the hosts' conformance kit
//! (`tests/forge/conformance/sim_host/kit.json`).

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::models::Report;
use super::FormalError;
use crate::inbox_history::{
    check_ending, Delivery, Door, Ending, History, OwnerCall, OwnerOperation, Post, Refusal,
    Source, Verdict, HISTORY_FORMAT_VERSION,
};

/// Where the mapping a schedule is read through is kept.
pub const MAPPING_PATH: &str = "docs/formal/sim_schedule_inbox_service.json";

/// The mapping a schedule is read through, compiled into the judge.
pub const MAPPING_JSON: &str = include_str!("../../../docs/formal/sim_schedule_inbox_service.json");

/// The version of the mapping this judge reads.
pub const MAPPING_VERSION: u64 = 1;

/// The version of the schedule this judge reads
/// (`schemas/sce-sim-schedule.v1.schema.json`).
pub const SCHEDULE_VERSION: u64 = 1;

// ───────────────────────────── The mapping ─────────────────────────────

#[derive(Deserialize)]
struct MappingDocument {
    version: u64,
    schedule: String,
    promise: String,
    history: HistoryForm,
    rows: Vec<Row>,
}

/// What the mapping says of the history a schedule is read as.
#[derive(Deserialize)]
struct HistoryForm {
    version: u64,
    closes: bool,
    whole: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    entry: RowEntry,
    promise: Option<RowPromise>,
    history: Option<RowHistory>,
}

/// The entries a row reads: those of a `kind` and an `action`, every entry of
/// a `kind` whatever its action, or what an entry of a `kind` was `told`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowEntry {
    kind: String,
    #[serde(default)]
    action: Option<String>,
    #[serde(default)]
    told: Option<String>,
}

#[derive(Deserialize)]
struct RowPromise {
    action: String,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Side {
    Posters,
    Owner,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Call {
    Post,
    Enqueue,
    End,
}

/// A reading of the history's clock.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
enum Clock {
    Invoked,
    Returned,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum SourceName {
    Posted,
    Own,
}

/// The operation of the history a row's entries are, each member named by
/// where in the entry it is read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RowHistory {
    side: Side,
    call: Call,
    #[serde(default)]
    poster: Option<String>,
    #[serde(default)]
    reading: Option<Clock>,
    #[serde(default)]
    readings: Option<Vec<Clock>>,
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    input: Option<String>,
    #[serde(default)]
    door: Option<String>,
    #[serde(default)]
    outcome: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    item: Option<String>,
    #[serde(default)]
    source: Option<SourceName>,
}

/// Where in an entry a member of an operation is read: the entry's actor, a
/// member of its `args`, or a member of what it was told.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Field {
    Actor,
    Args(String),
    Told(String),
}

impl Field {
    fn parse(text: &str) -> Result<Field, String> {
        if text == "actor" {
            return Ok(Field::Actor);
        }
        if let Some(member) = text.strip_prefix("args.") {
            return Ok(Field::Args(member.to_string()));
        }
        if let Some(member) = text.strip_prefix("told.") {
            return Ok(Field::Told(member.to_string()));
        }
        Err(format!(
            "`{text}` is no member of an entry this judge reads (`actor`, `args.<member>` \
             or `told.<member>`)"
        ))
    }

    fn of<'v>(&self, entry: &'v Value, told: Option<&'v Value>) -> Option<&'v Value> {
        match self {
            Field::Actor => entry.get("actor"),
            Field::Args(member) => entry.get("args")?.get(member),
            Field::Told(member) => told?.get(member),
        }
    }
}

impl std::fmt::Display for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Field::Actor => f.write_str("actor"),
            Field::Args(member) => write!(f, "args.{member}"),
            Field::Told(member) => write!(f, "told.{member}"),
        }
    }
}

/// The item of an enqueue: a member of the entry, or an event of the
/// machine's own, numbered past every input of the deployment.
#[derive(Debug)]
enum Item {
    Field(Field),
    Own,
}

/// What a row makes of an entry it reads.
#[derive(Debug)]
enum Rule {
    /// Nothing: no action of the promise, and no reading of the clock.
    Nothing,
    /// A post invoked: one reading of the clock.
    Begin { poster: Field, input: Field },
    /// The post the same poster began returned: one reading of the clock.
    Decide {
        poster: Field,
        session: Field,
        input: Field,
        door: Field,
        outcome: Field,
        reason: Option<Field>,
    },
    /// A call of the owner that put an item on a session's queue, invoked and
    /// returned within the machine's step: two readings of the clock.
    Enqueue {
        session: Field,
        item: Item,
        source: Source,
    },
    /// A call of the owner that ended a session's run, the same.
    End { session: Field },
}

/// The entries a rule reads.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Reads {
    /// The entries of a kind and an action.
    Entry { kind: String, action: String },
    /// Every entry of a kind that no row of its kind and action reads: a
    /// world call's action is the name its seam gives the call.
    Kind { kind: String },
    /// What an entry of a kind was told, by the told action.
    Told { kind: String, told: String },
}

impl std::fmt::Display for Reads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Reads::Entry { kind, action } => write!(f, "a `{kind}` entry of action `{action}`"),
            Reads::Kind { kind } => write!(f, "every `{kind}` entry"),
            Reads::Told { kind, told } => write!(f, "what a `{kind}` entry was told as `{told}`"),
        }
    }
}

#[derive(Debug)]
struct ReadRule {
    reads: Reads,
    rule: Rule,
}

/// The mapping a schedule is read through, as this judge reads it.
#[derive(Debug)]
pub struct Mapping {
    /// The `format` of the schedules it reads.
    schedule: String,
    /// The promise a schedule's door is held to.
    promise: String,
    /// Whether the history's runtime refuses a post to a session whose run has
    /// ended.
    closes: bool,
    /// The ends of a run after which every input a post took has entered.
    whole: Vec<String>,
    rules: Vec<ReadRule>,
}

fn needed(member: Option<String>, name: &str) -> Result<Field, String> {
    Field::parse(&member.ok_or_else(|| format!("its operation names no `{name}`"))?)
}

impl RowHistory {
    fn rule(self) -> Result<Rule, String> {
        match (self.side, self.call) {
            (Side::Posters, Call::Post) => {
                let poster = needed(self.poster, "poster")?;
                match self.reading {
                    Some(Clock::Invoked) => Ok(Rule::Begin {
                        poster,
                        input: needed(self.input, "input")?,
                    }),
                    Some(Clock::Returned) => Ok(Rule::Decide {
                        poster,
                        session: needed(self.session, "session")?,
                        input: needed(self.input, "input")?,
                        door: needed(self.door, "door")?,
                        outcome: needed(self.outcome, "outcome")?,
                        reason: self.reason.as_deref().map(Field::parse).transpose()?,
                    }),
                    None => {
                        Err("a post's row names the `reading` of the clock its entry is"
                            .to_string())
                    }
                }
            }
            (Side::Posters, _) => Err("a poster's one call is `post`".to_string()),
            (Side::Owner, call) => {
                if self.readings.as_deref() != Some(&[Clock::Invoked, Clock::Returned][..]) {
                    return Err(
                        "a call of the owner is invoked and returned within its machine's \
                                step (`readings`: `invoked`, `returned`)"
                            .to_string(),
                    );
                }
                let session = needed(self.session, "session")?;
                match call {
                    Call::Enqueue => {
                        let source = match self.source {
                            Some(SourceName::Posted) => Source::Posted,
                            Some(SourceName::Own) => Source::Own,
                            None => return Err("an enqueue names its `source`".to_string()),
                        };
                        let item = match self.item.as_deref() {
                            Some("own") => Item::Own,
                            Some(member) => Item::Field(Field::parse(member)?),
                            None => return Err("an enqueue names its `item`".to_string()),
                        };
                        Ok(Rule::Enqueue {
                            session,
                            item,
                            source,
                        })
                    }
                    Call::End => Ok(Rule::End { session }),
                    Call::Post => Err("a post is a poster's call, not the owner's".to_string()),
                }
            }
        }
    }
}

impl Mapping {
    /// The mapping compiled into this judge, [`MAPPING_JSON`].
    pub fn compiled_in() -> Result<Mapping, Vec<String>> {
        Self::parse(MAPPING_JSON)
    }

    /// Read a mapping, or say each thing in it this judge does not read.
    pub fn parse(text: &str) -> Result<Mapping, Vec<String>> {
        let document: MappingDocument = serde_json::from_str(text)
            .map_err(|e| vec![format!("not a mapping of a schedule: {e}")])?;
        let mut problems = Vec::new();
        if document.version != MAPPING_VERSION {
            problems.push(format!(
                "version {} is not the version this judge reads ({MAPPING_VERSION})",
                document.version
            ));
        }
        if document.history.version != HISTORY_FORMAT_VERSION {
            problems.push(format!(
                "it reads a schedule as an inbox history of version {}, and the checker reads \
                 version {HISTORY_FORMAT_VERSION}",
                document.history.version
            ));
        }
        let mut rules: Vec<ReadRule> = Vec::new();
        for (at, row) in document.rows.into_iter().enumerate() {
            let reads = match (row.entry.action, row.entry.told) {
                (Some(action), None) => Reads::Entry {
                    kind: row.entry.kind,
                    action,
                },
                (None, Some(told)) => Reads::Told {
                    kind: row.entry.kind,
                    told,
                },
                (None, None) => Reads::Kind {
                    kind: row.entry.kind,
                },
                (Some(_), Some(_)) => {
                    problems.push(format!(
                        "rows[{at}]: a row reads the entries of an `action` or what an entry \
                         was `told`, not both"
                    ));
                    continue;
                }
            };
            let rule = match (row.promise, row.history) {
                (None, None) => Ok(Rule::Nothing),
                (Some(promise), Some(history)) => history
                    .rule()
                    .map_err(|why| format!("the `{}` of the promise: {why}", promise.action)),
                (Some(_), None) => {
                    Err("an action of the promise is an operation of the history".to_string())
                }
                (None, Some(_)) => {
                    Err("an operation of the history is an action of the promise".to_string())
                }
            };
            match rule {
                Ok(rule) => {
                    if rules.iter().any(|other| other.reads == reads) {
                        problems.push(format!("rows[{at}]: another row reads {reads}"));
                    }
                    rules.push(ReadRule { reads, rule });
                }
                Err(why) => problems.push(format!("rows[{at}] ({reads}): {why}")),
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        Ok(Mapping {
            schedule: document.schedule,
            promise: document.promise,
            closes: document.history.closes,
            whole: document.history.whole,
            rules,
        })
    }

    /// The rule that reads the entries of `kind` and `action`: the row of
    /// both, or else the row of the kind alone.
    fn entry_rule(&self, kind: &str, action: &str) -> Option<&Rule> {
        self.rules
            .iter()
            .find(|read| matches!(&read.reads, Reads::Entry { kind: k, action: a } if k == kind && a == action))
            .or_else(|| {
                self.rules
                    .iter()
                    .find(|read| matches!(&read.reads, Reads::Kind { kind: k } if k == kind))
            })
            .map(|read| &read.rule)
    }

    /// The rule that reads a `told` action an entry of `kind` was told.
    fn told_rule(&self, kind: &str, told: &str) -> Option<&Rule> {
        self.rules
            .iter()
            .find(|read| matches!(&read.reads, Reads::Told { kind: k, told: t } if k == kind && t == told))
            .map(|read| &read.rule)
    }

    /// Whether the entries of `kind` are read by what they were told.
    fn reads_told_of(&self, kind: &str) -> bool {
        self.rules
            .iter()
            .any(|read| matches!(&read.reads, Reads::Told { kind: k, .. } if k == kind))
    }
}

// ───────────────────────────── The deployments ─────────────────────────────

#[derive(Deserialize)]
struct DeploymentsDocument {
    deployments: Vec<DeploymentWire>,
}

#[derive(Deserialize)]
struct DeploymentWire {
    id: String,
    capacity: u64,
    actors: Vec<ActorWire>,
}

/// An actor of a deployment. An invocation actor (docs/SCE_SIM_HOST.md
/// section 2.5) is neither an owner nor a poster of the history: what its
/// step tells is its machine's, named by the entry's `args.session`.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum ActorKind {
    Machine,
    Poster,
    Invocation,
}

#[derive(Deserialize)]
struct ActorWire {
    kind: ActorKind,
    #[serde(default)]
    inputs: Vec<InputWire>,
}

#[derive(Deserialize)]
struct InputWire {
    input: u64,
}

/// What the judge needs of one deployment.
#[derive(Debug)]
struct Deployment {
    id: String,
    /// The capacity of each machine's inbox.
    capacity: u64,
    /// The actor numbers of its machines, which are their sessions.
    machines: Vec<u64>,
    /// The actor numbers of its posters, in actor order: a poster's place here
    /// is its place among the history's posters.
    posters: Vec<u64>,
    /// How many inputs its posters post, which an own event's item is past.
    inputs: u64,
}

/// The deployments a set of schedules ran.
#[derive(Debug)]
pub struct Deployments {
    list: Vec<Deployment>,
}

impl Deployments {
    /// Read a deployments file, or say each thing in it a schedule cannot be
    /// read against.
    pub fn parse(text: &str) -> Result<Deployments, Vec<String>> {
        let document: DeploymentsDocument = serde_json::from_str(text)
            .map_err(|e| vec![format!("not a list of deployments: {e}")])?;
        let mut problems = Vec::new();
        let mut list: Vec<Deployment> = Vec::new();
        for wire in document.deployments {
            if list.iter().any(|known| known.id == wire.id) {
                problems.push(format!("deployment `{}` is listed twice", wire.id));
            }
            if wire.capacity == 0 {
                problems.push(format!(
                    "deployment `{}` gives its machines' inboxes a capacity of 0, and an inbox \
                     holds one input at least",
                    wire.id
                ));
            }
            let mut machines = Vec::new();
            let mut posters = Vec::new();
            let mut numbered: Vec<u64> = Vec::new();
            for (actor, wired) in (0u64..).zip(&wire.actors) {
                match wired.kind {
                    ActorKind::Machine => machines.push(actor),
                    ActorKind::Poster => posters.push(actor),
                    ActorKind::Invocation => {}
                }
                numbered.extend(wired.inputs.iter().map(|input| input.input));
            }
            let inputs = numbered.len() as u64;
            for (at, &input) in numbered.iter().enumerate() {
                if input >= inputs || numbered[..at].contains(&input) {
                    problems.push(format!(
                        "deployment `{}` numbers an input {input}, and its inputs are numbered \
                         once each, from 0 to their count less one, so that an own event's item, \
                         past them, is none of theirs",
                        wire.id
                    ));
                }
            }
            list.push(Deployment {
                id: wire.id,
                capacity: wire.capacity,
                machines,
                posters,
                inputs,
            });
        }
        if problems.is_empty() {
            Ok(Deployments { list })
        } else {
            Err(problems)
        }
    }

    fn named(&self, id: &str) -> Option<&Deployment> {
        self.list.iter().find(|deployment| deployment.id == id)
    }
}

// ───────────────────────────── A schedule ─────────────────────────────

/// Why a schedule is not judged a behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The file is not a schedule as the mapping reads one, or names a
    /// deployment the deployments given do not list: no verdict about the run.
    Unread(String),
    /// Read through the mapping, its door is not a behaviour of the promise.
    NotABehaviour(String),
}

/// A post begun and not yet decided.
struct Begun {
    input: u64,
    invoked: u64,
}

/// The inbox history a schedule's door is, as it is read entry by entry.
struct Reader<'d> {
    deployment: &'d Deployment,
    /// The last reading of the clock: a count of readings.
    clock: u64,
    owner: Vec<OwnerOperation>,
    /// The entry each of the owner's operations was read from.
    owner_entries: Vec<usize>,
    posters: Vec<Vec<Post>>,
    /// The entry that decided each poster's post.
    poster_entries: Vec<Vec<usize>>,
    begun: Vec<Option<Begun>>,
    /// The own events told so far.
    own: u64,
}

fn member<'v>(
    field: &Field,
    at: usize,
    entry: &'v Value,
    told: Option<&'v Value>,
) -> Result<&'v Value, Refused> {
    field
        .of(entry, told)
        .ok_or_else(|| Refused::Unread(format!("entry {at} has no `{field}`")))
}

fn count(field: &Field, at: usize, entry: &Value, told: Option<&Value>) -> Result<u64, Refused> {
    member(field, at, entry, told)?
        .as_u64()
        .ok_or_else(|| Refused::Unread(format!("entry {at}: `{field}` is not a count")))
}

fn word<'v>(
    field: &Field,
    at: usize,
    entry: &'v Value,
    told: Option<&'v Value>,
) -> Result<&'v str, Refused> {
    member(field, at, entry, told)?
        .as_str()
        .ok_or_else(|| Refused::Unread(format!("entry {at}: `{field}` is not a word")))
}

impl<'d> Reader<'d> {
    fn new(deployment: &'d Deployment) -> Self {
        let posters = deployment.posters.len();
        Reader {
            deployment,
            clock: 0,
            owner: Vec::new(),
            owner_entries: Vec::new(),
            posters: vec![Vec::new(); posters],
            poster_entries: vec![Vec::new(); posters],
            begun: (0..posters).map(|_| None).collect(),
            own: 0,
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The place among the posters of the poster `actor`.
    fn poster(&self, at: usize, actor: u64) -> Result<usize, Refused> {
        self.deployment
            .posters
            .iter()
            .position(|&poster| poster == actor)
            .ok_or_else(|| {
                Refused::NotABehaviour(format!(
                    "entry {at} is a post of actor {actor}, which is no poster of deployment `{}`",
                    self.deployment.id
                ))
            })
    }

    /// A call of the owner, invoked and returned within the step of entry `at`.
    fn call(&mut self, at: usize, call: OwnerCall) {
        let invoked = self.tick();
        let returned = self.tick();
        self.owner.push(OwnerOperation {
            call,
            invoked,
            returned,
        });
        self.owner_entries.push(at);
    }

    /// Read entry `at`, or what it was `told`, by `rule`.
    fn read(
        &mut self,
        at: usize,
        entry: &Value,
        told: Option<&Value>,
        rule: &Rule,
    ) -> Result<(), Refused> {
        match rule {
            Rule::Nothing => Ok(()),
            Rule::Begin { poster, input } => {
                let actor = count(poster, at, entry, told)?;
                let input = count(input, at, entry, told)?;
                let place = self.poster(at, actor)?;
                if let Some(begun) = &self.begun[place] {
                    return Err(Refused::NotABehaviour(format!(
                        "entry {at}: actor {actor} begins the post of input {input} while its post \
                         of input {} is not decided, and a poster makes one post at a time",
                        begun.input
                    )));
                }
                let invoked = self.tick();
                self.begun[place] = Some(Begun { input, invoked });
                Ok(())
            }
            Rule::Decide {
                poster,
                session,
                input,
                door,
                outcome,
                reason,
            } => {
                let actor = count(poster, at, entry, told)?;
                let session = count(session, at, entry, told)?;
                let input = count(input, at, entry, told)?;
                let door = match word(door, at, entry, told)? {
                    "handle" => Door::Handle,
                    "addressed" => Door::Addressed,
                    other => {
                        return Err(Refused::Unread(format!(
                            "entry {at}: `{other}` is no door of the promise"
                        )))
                    }
                };
                let reason = match reason {
                    Some(field) if field.of(entry, told).is_some() => {
                        Some(word(field, at, entry, told)?)
                    }
                    _ => None,
                };
                let outcome = match (word(outcome, at, entry, told)?, reason) {
                    ("taken", None) => Delivery::Taken,
                    ("refused", Some("full")) => Delivery::Refused(Refusal::Full),
                    ("refused", Some("ended")) => Delivery::Refused(Refusal::Ended),
                    ("refused", Some("unknown")) => Delivery::Refused(Refusal::Unknown),
                    (outcome, reason) => {
                        return Err(Refused::Unread(format!(
                        "entry {at}: the outcome `{outcome}` with {} is no answer of the promise",
                        match reason {
                            Some(reason) => format!("the reason `{reason}`"),
                            None => "no reason".to_string(),
                        }
                    )))
                    }
                };
                let place = self.poster(at, actor)?;
                let Some(begun) = self.begun[place].take() else {
                    return Err(Refused::NotABehaviour(format!(
                        "entry {at}: actor {actor} decides the post of input {input}, which it has \
                         not begun"
                    )));
                };
                if begun.input != input {
                    return Err(Refused::NotABehaviour(format!(
                        "entry {at}: actor {actor} decides the post of input {input} where it began \
                         the post of input {}",
                        begun.input
                    )));
                }
                let returned = self.tick();
                self.posters[place].push(Post {
                    session,
                    input,
                    door,
                    outcome,
                    invoked: begun.invoked,
                    returned,
                });
                self.poster_entries[place].push(at);
                Ok(())
            }
            Rule::Enqueue {
                session,
                item,
                source,
            } => {
                let session = count(session, at, entry, told)?;
                let item = match item {
                    Item::Own => {
                        let item = self.deployment.inputs + self.own;
                        self.own += 1;
                        item
                    }
                    Item::Field(field) => count(field, at, entry, told)?,
                };
                self.call(
                    at,
                    OwnerCall::Enqueue {
                        session,
                        item,
                        source: *source,
                    },
                );
                Ok(())
            }
            Rule::End { session } => {
                let session = count(session, at, entry, told)?;
                self.call(at, OwnerCall::End { session });
                Ok(())
            }
        }
    }

    /// What the furthest the search got left to place next: the entry of
    /// each participant's first operation it did not place.
    fn unplaced(&self, deepest: &[usize]) -> Vec<String> {
        let mut left = Vec::new();
        if let Some(&entry) = deepest
            .first()
            .and_then(|&placed| self.owner_entries.get(placed))
        {
            left.push(format!("what entry {entry} was told"));
        }
        for (place, entries) in self.poster_entries.iter().enumerate() {
            if let Some(&entry) = deepest
                .get(place + 1)
                .and_then(|&placed| entries.get(placed))
            {
                left.push(format!(
                    "the post of actor {} decided at entry {entry}",
                    self.deployment.posters[place]
                ));
            }
        }
        left
    }
}

/// Judge one schedule's text: the number of operations of the door read, when
/// it is a behaviour of the promise.
pub fn judge(mapping: &Mapping, deployments: &Deployments, text: &str) -> Result<usize, Refused> {
    let unread = |why: &str| Refused::Unread(why.to_string());
    let schedule: Value =
        serde_json::from_str(text).map_err(|e| Refused::Unread(format!("not JSON: {e}")))?;
    if schedule.get("format").and_then(Value::as_str) != Some(mapping.schedule.as_str()) {
        return Err(Refused::Unread(format!(
            "its `format` is not `{}`",
            mapping.schedule
        )));
    }
    if schedule.get("version").and_then(Value::as_u64) != Some(SCHEDULE_VERSION) {
        return Err(Refused::Unread(format!(
            "its `version` is not the version this judge reads ({SCHEDULE_VERSION})"
        )));
    }
    let id = schedule
        .get("deployment")
        .and_then(Value::as_str)
        .ok_or_else(|| unread("it names no `deployment`"))?;
    let deployment = deployments.named(id).ok_or_else(|| {
        Refused::Unread(format!(
            "it ran deployment `{id}`, which the deployments given do not list"
        ))
    })?;
    let end = schedule
        .get("end")
        .and_then(|end| end.get("reason"))
        .and_then(Value::as_str)
        .ok_or_else(|| unread("its `end` names no `reason`"))?;
    let entries = schedule
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| unread("it lists no `entries`"))?;

    let mut reader = Reader::new(deployment);
    for (at, entry) in entries.iter().enumerate() {
        let kind = entry
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| Refused::Unread(format!("entry {at} names no `kind`")))?;
        let action = entry
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| Refused::Unread(format!("entry {at} names no `action`")))?;
        if let Some(rule) = mapping.entry_rule(kind, action) {
            reader.read(at, entry, None, rule)?;
        } else if mapping.reads_told_of(kind) {
            let told = entry.get("told").and_then(Value::as_array).ok_or_else(|| {
                Refused::Unread(format!(
                    "entry {at} is a `{kind}` entry and lists no `told`"
                ))
            })?;
            for said in told {
                let what = said.get("action").and_then(Value::as_str).ok_or_else(|| {
                    Refused::Unread(format!(
                        "entry {at} was told something that names no `action`"
                    ))
                })?;
                let rule = mapping.told_rule(kind, what).ok_or_else(|| {
                    Refused::Unread(format!(
                        "entry {at} was told `{what}`, which no row of {MAPPING_PATH} reads"
                    ))
                })?;
                reader.read(at, entry, Some(said), rule)?;
            }
        } else {
            return Err(Refused::Unread(format!(
                "entry {at} is a `{kind}` entry of action `{action}`, which no row of \
                 {MAPPING_PATH} reads"
            )));
        }
    }

    let operations = reader.owner.len() + reader.posters.iter().map(Vec::len).sum::<usize>();
    let whole = mapping.whole.iter().any(|whole| whole == end);
    let history = History {
        sessions: deployment.machines.clone(),
        closes: mapping.closes,
        capacity: Some(deployment.capacity),
        owner: reader.owner.clone(),
        posters: reader.posters.clone(),
    };
    let ending = if whole {
        Ending::Whole
    } else {
        Ending::CutShort
    };
    match check_ending(&history, ending) {
        Verdict::Linearizable => Ok(operations),
        Verdict::NotLinearizable { explored, deepest } => {
            let left = reader.unplaced(&deepest);
            let why = if left.is_empty() {
                format!(
                    "every one of its {operations} operations of the door is placed, and an input \
                     a post took never entered, where a run that ends `{end}` has entered every \
                     input it took"
                )
            } else {
                format!(
                    "no order of its {operations} operations of the door is a run of {}: the \
                     furthest of {explored} orders tried leaves {} with no place",
                    mapping.promise,
                    left.join(" and ")
                )
            };
            Err(Refused::NotABehaviour(why))
        }
        Verdict::Malformed(why) => Err(Refused::NotABehaviour(format!(
            "its door, read as an inbox history, cannot be a run's: {why}"
        ))),
    }
}

/// Judge every schedule in `schedules` against the deployments in
/// `deployments`, printing a line for each: `formal/declaration` when the
/// mapping, the deployments or a schedule cannot be read, and
/// `formal/schedule-not-a-behaviour` when a schedule's door is not a
/// behaviour of the promise. Every schedule is judged before the judge leaves.
pub fn check(
    deployments: &Path,
    schedules: &[PathBuf],
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let mapping = Mapping::compiled_in().map_err(|problems| FormalError::Declaration {
        manifest: MAPPING_PATH.to_string(),
        problems,
    })?;
    let shown = deployments.display().to_string();
    let text = std::fs::read_to_string(deployments).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    let deployments = match Deployments::parse(&text) {
        Ok(deployments) => deployments,
        Err(problems) => {
            for problem in &problems {
                (report.out)(&format!("FAIL {problem}"));
            }
            return Err(FormalError::Declaration {
                manifest: shown,
                problems,
            });
        }
    };
    let mut unread_paths = Vec::new();
    let mut unread = Vec::new();
    let mut refused_paths = Vec::new();
    let mut refusals = Vec::new();
    for path in schedules {
        let shown = path.display().to_string();
        let name = path
            .file_name()
            .map_or_else(|| shown.clone(), |name| name.to_string_lossy().into_owned());
        let judged = std::fs::read_to_string(path)
            .map_err(|e| Refused::Unread(format!("cannot be read: {e}")))
            .and_then(|text| judge(&mapping, &deployments, &text));
        match judged {
            Ok(operations) => (report.out)(&format!(
                "ok   {shown}: a behaviour of {} ({operations} operations of the door)",
                mapping.promise
            )),
            Err(Refused::Unread(why)) => {
                (report.out)(&format!("FAIL {shown}: {why}"));
                unread.push(format!("{name}: {why}"));
                unread_paths.push(shown);
            }
            Err(Refused::NotABehaviour(why)) => {
                (report.out)(&format!(
                    "FAIL {shown}: not a behaviour of {}: {why}",
                    mapping.promise
                ));
                refusals.push(format!("{name}: {why}"));
                refused_paths.push(shown);
            }
        }
    }
    if !unread.is_empty() {
        return Err(FormalError::Declaration {
            manifest: unread_paths.join(", "),
            problems: unread,
        });
    }
    if !refusals.is_empty() {
        return Err(FormalError::ScheduleNotABehaviour {
            schedules: refused_paths,
            refusals,
        });
    }
    (report.out)(&format!(
        "every schedule is a behaviour of {}",
        mapping.promise
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One machine, actor 0, whose inbox holds one input, and one poster,
    /// actor 1, posting inputs 0 and 1.
    const DEPLOYMENTS: &str = r#"{"deployments": [{"id": "one_and_one", "capacity": 1, "actors": [
        {"kind": "machine"},
        {"kind": "poster", "inputs": [{"input": 0}, {"input": 1}]}
    ]}]}"#;

    const QUIESCENT: &str = r#"{"reason": "quiescent"}"#;
    const SCRIPT_END: &str = r#"{"reason": "script_end"}"#;

    fn schedule(entries: &[String], end: &str) -> String {
        format!(
            r#"{{"format": "sce-sim-schedule", "version": 1, "deployment": "one_and_one", "strategy": {{"kind": "script"}}, "entries": [{}], "end": {end}}}"#,
            entries.join(", ")
        )
    }

    fn begin(actor: u64, input: u64) -> String {
        format!(
            r#"{{"kind": "door", "actor": {actor}, "module": "InboxService", "action": "Begin", "args": {{"session": 0, "input": {input}, "door": "handle"}}, "offered": {{"actors": 1, "alternatives": 1}}}}"#
        )
    }

    /// The post of `input` decided: `outcome` is the members after the door.
    fn decide(input: u64, outcome: &str) -> String {
        format!(
            r#"{{"kind": "door", "actor": 1, "module": "InboxService", "action": "Post", "args": {{"session": 0, "input": {input}, "door": "handle", {outcome}}}, "offered": {{"actors": 1, "alternatives": 1}}}}"#
        )
    }

    const TAKEN: &str = r#""outcome": "taken""#;
    const FULL: &str = r#""outcome": "refused", "reason": "full""#;

    /// A step of machine 0 that was told `told`, a JSON list's members.
    fn step(told: &str) -> String {
        format!(
            r#"{{"kind": "machine", "actor": 0, "module": "AppendixD", "action": "Macrostep", "args": {{}}, "offered": {{"actors": 1, "alternatives": 1}}, "told": [{told}]}}"#
        )
    }

    fn judged(entries: &[String], end: &str) -> Result<usize, Refused> {
        let mapping = Mapping::compiled_in().expect("the mapping compiled in is read");
        let deployments = Deployments::parse(DEPLOYMENTS).expect("the deployments are read");
        judge(&mapping, &deployments, &schedule(entries, end))
    }

    fn not_a_behaviour(result: Result<usize, Refused>) -> String {
        match result {
            Err(Refused::NotABehaviour(why)) => why,
            other => panic!("expected a schedule that is not a behaviour, got {other:?}"),
        }
    }

    #[test]
    fn the_mapping_compiled_in_reads_every_row() {
        let mapping = Mapping::compiled_in().expect("the mapping compiled in is read");
        assert_eq!(mapping.rules.len(), 9, "{mapping:?}");
        assert_eq!(mapping.promise, "InboxService");
        assert!(!mapping.closes);
        assert_eq!(mapping.whole, vec!["quiescent".to_string()]);
        assert!(mapping.reads_told_of("machine"));
        assert!(mapping.reads_told_of("host_invocation"));
        assert!(matches!(
            mapping.entry_rule("world_call", "attempt"),
            Some(Rule::Nothing)
        ));
        assert!(matches!(
            mapping.told_rule("host_invocation", "Enter"),
            Some(Rule::Enqueue {
                item: Item::Field(Field::Told(_)),
                source: Source::Posted,
                ..
            })
        ));
        assert!(matches!(
            mapping.entry_rule("time", "Advance"),
            Some(Rule::Nothing)
        ));
        assert!(matches!(
            mapping.told_rule("machine", "Own"),
            Some(Rule::Enqueue {
                item: Item::Own,
                source: Source::Own,
                ..
            })
        ));
    }

    #[test]
    fn a_mapping_of_a_shape_this_judge_does_not_read_is_refused() {
        let mut mapping: Value = serde_json::from_str(MAPPING_JSON).expect("the mapping is JSON");
        mapping["rows"][0]["history"]["input"] = Value::from("offered.actors");
        let problems = Mapping::parse(&mapping.to_string()).expect_err("an unread member");
        assert!(
            problems
                .iter()
                .any(|problem| problem.contains("`offered.actors`")),
            "{problems:?}"
        );
        let mut mapping: Value = serde_json::from_str(MAPPING_JSON).expect("the mapping is JSON");
        mapping["history"]["version"] = Value::from(HISTORY_FORMAT_VERSION + 1);
        assert!(Mapping::parse(&mapping.to_string()).is_err());
    }

    /// A row that reads an `action` and what an entry was `told` at once is
    /// refused; one that names neither reads every entry of its kind. Red if
    /// the reader takes the first, or reads the second as no row.
    #[test]
    fn a_row_reads_an_action_or_what_was_told_or_its_kind_alone() {
        let mut mapping: Value = serde_json::from_str(MAPPING_JSON).expect("the mapping is JSON");
        mapping["rows"][0]["entry"]["told"] = Value::from("Enter");
        let problems = Mapping::parse(&mapping.to_string()).expect_err("a row of both");
        assert!(
            problems.iter().any(|problem| problem.contains("not both")),
            "{problems:?}"
        );
        let mapping = Mapping::compiled_in().expect("the mapping compiled in is read");
        assert!(matches!(
            mapping.entry_rule("world_call", "any_call_a_seam_names"),
            Some(Rule::Nothing)
        ));
        assert!(mapping.entry_rule("link", "Deliver").is_none());
    }

    /// A world call's answer, written after its machine's step, is no action
    /// of the promise and reads no clock. Red if the judge refuses the entry,
    /// or counts it as an operation of the door.
    #[test]
    fn a_world_call_is_no_operation_of_the_door() {
        let world_call = r#"{"kind": "world_call", "actor": 0, "module": "Latch", "action": "attempt", "args": {"result": "set", "held": true}, "offered": {"actors": 1, "alternatives": 2}}"#;
        let entries = [
            begin(1, 0),
            decide(0, TAKEN),
            step(r#"{"action": "Enter", "input": 0}"#),
            world_call.to_string(),
        ];
        assert_eq!(judged(&entries, QUIESCENT), Ok(2));
    }

    /// The ending of a host invocation `told`, of the machine its `args` name.
    fn ending(told: &str) -> String {
        format!(
            r#"{{"kind": "host_invocation", "actor": 2, "module": "HostInvocation", "action": "Complete", "args": {{"session": 0, "type": "x-job", "invoke": "job", "data": "{{}}"}}, "offered": {{"actors": 1, "alternatives": 1}}, "told": [{told}]}}"#
        )
    }

    /// What the ending of a host invocation tells is its machine's, the
    /// session its `args` name: the input that entered before the ending, and
    /// the ending as an event of the machine's own. Red if the judge reads the
    /// actor as the session, or does not read what the ending told.
    #[test]
    fn what_an_invocation_s_ending_tells_is_its_machine_s() {
        let entries = [
            begin(1, 0),
            decide(0, TAKEN),
            ending(r#"{"action": "Enter", "input": 0}, {"action": "Own"}"#),
        ];
        assert_eq!(judged(&entries, QUIESCENT), Ok(3));
        not_a_behaviour(judged(
            &[ending(r#"{"action": "Enter", "input": 1}"#)],
            SCRIPT_END,
        ));
    }

    /// An invocation actor is listed in its deployment's order and is neither
    /// a machine nor a poster of the history. Red if the reader refuses the
    /// kind, or counts it among the posters.
    #[test]
    fn an_invocation_actor_is_neither_a_machine_nor_a_poster() {
        let with = DEPLOYMENTS.replace(
            r#"{"kind": "poster", "inputs": [{"input": 0}, {"input": 1}]}"#,
            r#"{"kind": "poster", "inputs": [{"input": 0}, {"input": 1}]}, {"kind": "invocation"}"#,
        );
        let deployments = Deployments::parse(&with).expect("the deployments are read");
        let deployment = deployments.named("one_and_one").expect("listed");
        assert_eq!(deployment.machines, vec![0]);
        assert_eq!(deployment.posters, vec![1]);
    }

    #[test]
    fn a_whole_run_whose_input_entered_is_a_behaviour() {
        let entries = [
            begin(1, 0),
            decide(0, TAKEN),
            step(r#"{"action": "Enter", "input": 0}"#),
        ];
        assert_eq!(judged(&entries, QUIESCENT), Ok(2));
    }

    #[test]
    fn a_run_cut_short_may_hold_what_it_took_and_a_quiescent_one_may_not() {
        let entries = [begin(1, 0), decide(0, TAKEN)];
        assert_eq!(judged(&entries, SCRIPT_END), Ok(1));
        let why = not_a_behaviour(judged(&entries, QUIESCENT));
        assert!(why.contains("never entered"), "{why}");
    }

    #[test]
    fn a_refusal_as_full_is_a_behaviour_only_where_the_inbox_is_full() {
        let full = [begin(1, 0), decide(0, TAKEN), begin(1, 1), decide(1, FULL)];
        assert_eq!(judged(&full, SCRIPT_END), Ok(2));
        let empty = [begin(1, 0), decide(0, FULL)];
        let why = not_a_behaviour(judged(&empty, SCRIPT_END));
        assert!(
            why.contains("the post of actor 1 decided at entry 1"),
            "{why}"
        );
    }

    #[test]
    fn a_post_is_decided_by_the_poster_that_began_it() {
        let why = not_a_behaviour(judged(&[decide(0, TAKEN)], SCRIPT_END));
        assert!(why.contains("which it has not begun"), "{why}");
        let why = not_a_behaviour(judged(&[begin(1, 1), decide(0, TAKEN)], SCRIPT_END));
        assert!(why.contains("where it began the post of input 1"), "{why}");
        let why = not_a_behaviour(judged(&[begin(1, 0), begin(1, 1)], SCRIPT_END));
        assert!(why.contains("one post at a time"), "{why}");
        let why = not_a_behaviour(judged(&[begin(0, 0)], SCRIPT_END));
        assert!(why.contains("no poster"), "{why}");
    }

    #[test]
    fn an_input_that_was_never_taken_does_not_enter() {
        let entries = [step(r#"{"action": "Enter", "input": 1}"#)];
        not_a_behaviour(judged(&entries, SCRIPT_END));
    }

    #[test]
    fn two_own_events_of_a_run_are_two() {
        let entries = [step(r#"{"action": "Own"}"#), step(r#"{"action": "Own"}"#)];
        assert_eq!(judged(&entries, QUIESCENT), Ok(2));
    }

    #[test]
    fn an_entry_no_row_reads_is_not_judged() {
        let link = r#"{"kind": "link", "actor": 0, "module": "LinkChannel", "action": "Deliver", "args": {}, "offered": {"actors": 1, "alternatives": 1}}"#;
        match judged(&[link.to_string()], SCRIPT_END) {
            Err(Refused::Unread(why)) => assert!(why.contains("no row of"), "{why}"),
            other => panic!("expected an entry no row reads, got {other:?}"),
        }
    }

    #[test]
    fn a_schedule_of_a_deployment_not_given_is_not_judged() {
        let mapping = Mapping::compiled_in().expect("the mapping compiled in is read");
        let deployments = Deployments::parse(DEPLOYMENTS).expect("the deployments are read");
        let text = schedule(&[], QUIESCENT).replace("one_and_one", "another");
        assert!(matches!(
            judge(&mapping, &deployments, &text),
            Err(Refused::Unread(_))
        ));
    }

    #[test]
    fn a_deployment_numbers_its_inputs_once_each_from_0() {
        let twice = DEPLOYMENTS.replace(r#"{"input": 1}"#, r#"{"input": 0}"#);
        assert!(Deployments::parse(&twice).is_err());
        let past = DEPLOYMENTS.replace(r#"{"input": 1}"#, r#"{"input": 2}"#);
        assert!(Deployments::parse(&past).is_err());
        let none = DEPLOYMENTS.replace(r#""capacity": 1"#, r#""capacity": 0"#);
        assert!(Deployments::parse(&none).is_err());
    }
}
