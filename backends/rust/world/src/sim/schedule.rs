// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The schedule, `sce-sim-schedule.v1` (docs/SCE_SIM_HOST.md sections 6 and 7;
//! `schemas/sce-sim-schedule.v1.schema.json`): the entries a script names, the
//! text every run writes, laid out to the byte as the C11 host lays it out, and
//! the reader of a script.

use serde_json::{Map, Value};

use super::{End, Strategy};

/// The format a schedule names.
pub const FORMAT: &str = "sce-sim-schedule";

/// The version of the schedule this host writes and reads.
pub const SCHEDULE_VERSION: u64 = 1;

/// The kinds of a step: the rows of docs/adr/0178, D2. This host takes a
/// machine's step, a door's, the clock's, a world call's answer and a host
/// invocation's ending; the others are the rows whose hosts come in that
/// record's later order steps, which a script may name and is refused for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A machine's macrostep.
    Machine,
    /// A poster's operation on a machine's door.
    Door,
    /// The clock moved.
    Time,
    /// A link's delivery, loss, duplicate or reordering.
    Link,
    /// A Mesh binding's network event.
    Mesh,
    /// A world call's answer.
    WorldCall,
    /// A world's upcall.
    Upcall,
    /// A host invocation's completion.
    HostInvocation,
}

impl Kind {
    /// Every kind, in the order the schedule's schema lists them.
    const ALL: [Kind; 8] = [
        Kind::Machine,
        Kind::Door,
        Kind::Time,
        Kind::Link,
        Kind::Mesh,
        Kind::WorldCall,
        Kind::Upcall,
        Kind::HostInvocation,
    ];

    /// The kind's name in the schedule.
    pub const fn name(self) -> &'static str {
        match self {
            Kind::Machine => "machine",
            Kind::Door => "door",
            Kind::Time => "time",
            Kind::Link => "link",
            Kind::Mesh => "mesh",
            Kind::WorldCall => "world_call",
            Kind::Upcall => "upcall",
            Kind::HostInvocation => "host_invocation",
        }
    }
}

/// The door a post goes through (docs/adr/0147, D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Via {
    /// The session's own handle.
    Handle,
    /// The tree's directory, by the session's id.
    Addressed,
}

/// Why the door refused a post: the reasons of `InboxService.tla`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The inbox held its capacity.
    Full,
    /// The session's run had ended and its inbox closed.
    Ended,
    /// The session is none the door knows.
    Unknown,
}

impl Reason {
    /// The reason's name in the schedule.
    pub const fn name(self) -> &'static str {
        match self {
            Reason::Full => "full",
            Reason::Ended => "ended",
            Reason::Unknown => "unknown",
        }
    }
}

/// What a `Post` decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// The inbox took the post.
    Taken,
    /// The door refused it.
    Refused(Reason),
}

/// A door step: `InboxService.tla`'s `Begin`, or its `Post` and what it
/// decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DoorAction {
    /// The post is invoked and under way.
    Begin,
    /// The post is decided.
    Post(Outcome),
}

/// One entry of a script, as a host replays it: what a schedule's entry names
/// of its step, without what the host wrote beside it (`offered`, `told`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Entry {
    /// A step of the machine `actor`.
    Machine {
        /// The machine, by its actor number.
        actor: usize,
    },
    /// A door step of the poster `actor`.
    Door {
        /// The poster, by its actor number.
        actor: usize,
        /// `Begin`, or `Post` and what it decided.
        action: DoorAction,
        /// The machine posted to, by its actor number.
        session: usize,
        /// The input posted, by the number the deployment gives it.
        input: u64,
        /// The door it goes through.
        via: Via,
    },
    /// The clock moved to `to_ms`.
    Time {
        /// The instant it moved to.
        to_ms: u64,
    },
    /// The answer of a world call a simulated world made within the step of
    /// the machine `actor` (section 2.4).
    WorldCall {
        /// The machine, by its actor number.
        actor: usize,
        /// The seam's contract module.
        module: String,
        /// The call, by the name its document gives it.
        action: String,
        /// The answer: the JSON text of the entry's `args`.
        answer: String,
    },
    /// The ending of a host invocation, a step of the invocation actor
    /// `actor` (section 2.5).
    HostInvocation {
        /// The invocation actor, by its actor number.
        actor: usize,
        /// The invocation, and how it ended.
        ending: InvocationEnding,
    },
    /// A step of a kind whose host comes in a later order step of
    /// docs/adr/0178 (a link, a Mesh binding, an upcall).
    Other {
        /// Its kind.
        kind: Kind,
        /// The actor it names.
        actor: usize,
    },
}

/// What a machine's step told, in the order it was told (section 2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Told {
    /// The input of this number, which the inbox held, entered the external
    /// queue.
    Enter(u64),
    /// An event of the machine's own entered it.
    Own,
    /// The step ended the machine's run.
    End,
}

/// `text` as a JSON string, escaped as the saved state's JSON writer escapes
/// one (ARCHITECTURE.md, "JSON Text (Single Source of Truth)").
fn push_text(out: &mut String, text: &str) {
    out.push('"');
    sce_rust_runtime::json::push_escaped(out, text);
    out.push('"');
}

/// The schedule's text up to its first entry: the header and the opening of
/// the list of entries.
pub(crate) fn header(deployment: &str, strategy: &Strategy) -> String {
    let mut out = String::from("{\n  \"format\": ");
    push_text(&mut out, FORMAT);
    out.push_str(",\n  \"version\": ");
    out.push_str(&SCHEDULE_VERSION.to_string());
    out.push_str(",\n  \"deployment\": ");
    push_text(&mut out, deployment);
    out.push_str(",\n  \"strategy\": ");
    match strategy {
        Strategy::Uniform { seed } => {
            out.push_str("{\"kind\": \"uniform\", \"seed\": ");
            push_text(&mut out, &format!("{seed:016x}"));
            out.push('}');
        }
        Strategy::Pct { seed, depth, steps } => {
            out.push_str("{\"kind\": \"pct\", \"seed\": ");
            push_text(&mut out, &format!("{seed:016x}"));
            out.push_str(", \"depth\": ");
            out.push_str(&depth.to_string());
            out.push_str(", \"steps\": ");
            out.push_str(&steps.to_string());
            out.push('}');
        }
        Strategy::Script(_) => out.push_str("{\"kind\": \"script\"}"),
    }
    out.push_str(",\n  \"entries\": [");
    out
}

/// What an entry was chosen among.
fn push_offered(out: &mut String, actors: u64, alternatives: u64) {
    out.push_str(", \"offered\": {\"actors\": ");
    out.push_str(&actors.to_string());
    out.push_str(", \"alternatives\": ");
    out.push_str(&alternatives.to_string());
    out.push('}');
}

/// What a step told, as the member `told` of its entry.
fn push_told(out: &mut String, told: &[Told]) {
    out.push_str(", \"told\": [");
    for (at, item) in told.iter().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        match item {
            Told::Enter(input) => {
                out.push_str("{\"action\": \"Enter\", \"input\": ");
                out.push_str(&input.to_string());
                out.push('}');
            }
            Told::Own => out.push_str("{\"action\": \"Own\"}"),
            Told::End => out.push_str("{\"action\": \"End\"}"),
        }
    }
    out.push(']');
}

/// The entry of a machine's step, chosen among `actors` runnable actors.
pub(crate) fn machine_entry(actor: usize, actors: u64, told: &[Told]) -> String {
    let mut out = String::from("{\"kind\": \"machine\", \"actor\": ");
    out.push_str(&actor.to_string());
    out.push_str(", \"module\": \"AppendixD\", \"action\": \"Macrostep\", \"args\": {}");
    push_offered(&mut out, actors, 1);
    push_told(&mut out, told);
    out.push('}');
    out
}

/// The entry of the answer `answer`, the text a simulated world wrote of it,
/// to the world call `action` of the contract module `module`, made within
/// the step of the machine `actor` and chosen among `alternatives` answers
/// the call's postcondition admits (section 2.4).
pub(crate) fn world_call_entry(
    actor: usize,
    module: &str,
    action: &str,
    answer: &str,
    alternatives: u64,
) -> String {
    let mut out = String::from("{\"kind\": \"world_call\", \"actor\": ");
    out.push_str(&actor.to_string());
    out.push_str(", \"module\": ");
    push_text(&mut out, module);
    out.push_str(", \"action\": ");
    push_text(&mut out, action);
    out.push_str(", \"args\": ");
    out.push_str(answer);
    push_offered(&mut out, 1, alternatives);
    out.push('}');
    out
}

/// A host invocation's ending, as its entry names it (section 2.5).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InvocationEnding {
    /// The machine that runs the invocation, by its actor number.
    pub session: usize,
    /// The type its `<invoke>` names.
    pub processor_type: String,
    /// The invocation's id.
    pub invoke: String,
    /// Whether it completed (`Complete`) or failed (`Fail`).
    pub done: bool,
    /// The `_event.data` of the event it ends with.
    pub data: String,
}

/// The entry of the invocation actor `actor`'s step, which ended an
/// invocation as `ending` says, chosen among `actors` runnable actors and
/// `alternatives` alternatives of the step, and what the machine's door told
/// during it.
pub(crate) fn host_invocation_entry(
    actor: usize,
    ending: &InvocationEnding,
    actors: u64,
    alternatives: u64,
    told: &[Told],
) -> String {
    let mut out = String::from("{\"kind\": \"host_invocation\", \"actor\": ");
    out.push_str(&actor.to_string());
    out.push_str(", \"module\": \"HostInvocation\", \"action\": ");
    out.push_str(if ending.done {
        "\"Complete\""
    } else {
        "\"Fail\""
    });
    out.push_str(", \"args\": {\"session\": ");
    out.push_str(&ending.session.to_string());
    out.push_str(", \"type\": ");
    push_text(&mut out, &ending.processor_type);
    out.push_str(", \"invoke\": ");
    push_text(&mut out, &ending.invoke);
    out.push_str(", \"data\": ");
    push_text(&mut out, &ending.data);
    out.push('}');
    push_offered(&mut out, actors, alternatives);
    push_told(&mut out, told);
    out.push('}');
    out
}

/// Whether the answer a script names, `scripted`, is the answer `offered`:
/// the same JSON value, whatever the order of its members.
pub(crate) fn same_answer(offered: &str, scripted: &str) -> bool {
    match (
        serde_json::from_str::<Value>(offered),
        serde_json::from_str::<Value>(scripted),
    ) {
        (Ok(offered), Ok(scripted)) => offered == scripted,
        _ => false,
    }
}

/// The entry of a poster's door step, of the input `input` to the machine
/// `session` through its handle, chosen among `actors` runnable actors and
/// `alternatives` alternatives of the step.
pub(crate) fn door_entry(
    actor: usize,
    action: DoorAction,
    session: usize,
    input: u64,
    actors: u64,
    alternatives: u64,
) -> String {
    let mut out = String::from("{\"kind\": \"door\", \"actor\": ");
    out.push_str(&actor.to_string());
    out.push_str(", \"module\": \"InboxService\", \"action\": ");
    out.push_str(match action {
        DoorAction::Begin => "\"Begin\"",
        DoorAction::Post(_) => "\"Post\"",
    });
    out.push_str(", \"args\": {\"session\": ");
    out.push_str(&session.to_string());
    out.push_str(", \"input\": ");
    out.push_str(&input.to_string());
    out.push_str(", \"door\": \"handle\"");
    match action {
        DoorAction::Begin => {}
        DoorAction::Post(Outcome::Taken) => out.push_str(", \"outcome\": \"taken\""),
        DoorAction::Post(Outcome::Refused(reason)) => {
            out.push_str(", \"outcome\": \"refused\", \"reason\": ");
            push_text(&mut out, reason.name());
        }
    }
    out.push('}');
    push_offered(&mut out, actors, alternatives);
    out.push('}');
    out
}

/// The entry of the clock's move to `to_ms`: the host's own, no actor's.
pub(crate) fn time_entry(to_ms: u64) -> String {
    let mut out =
        String::from("{\"kind\": \"time\", \"action\": \"Advance\", \"args\": {\"to_ms\": ");
    out.push_str(&to_ms.to_string());
    out.push('}');
    push_offered(&mut out, 0, 1);
    out.push('}');
    out
}

/// What stands before an entry: the opening of its line, after the line of the
/// one before when there is one.
pub(crate) fn entry_lead(entries: u64) -> &'static str {
    if entries == 0 {
        "\n    "
    } else {
        ",\n    "
    }
}

/// The schedule's text from the close of its list of entries, of which it
/// wrote `entries`, to its end.
pub(crate) fn ending(entries: u64, end: &End) -> String {
    let mut out = String::from(if entries == 0 { "],\n" } else { "\n  ],\n" });
    out.push_str("  \"end\": {\"reason\": ");
    match end {
        End::Quiescent => push_text(&mut out, "quiescent"),
        End::Bound { bound, limit } => {
            push_text(&mut out, "bound");
            out.push_str(", \"bound\": ");
            push_text(&mut out, bound.name());
            out.push_str(", \"limit\": ");
            out.push_str(&limit.to_string());
        }
        End::Loop { actor, steps } => {
            push_text(&mut out, "loop");
            out.push_str(", \"actor\": ");
            out.push_str(&actor.to_string());
            out.push_str(", \"steps\": ");
            out.push_str(&steps.to_string());
        }
        End::Refused { entry, why } => {
            push_text(&mut out, "refused");
            out.push_str(", \"entry\": ");
            out.push_str(&entry.to_string());
            out.push_str(", \"why\": ");
            push_text(&mut out, why.name());
        }
        End::ScriptEnd => push_text(&mut out, "script_end"),
    }
    out.push_str("}\n}\n");
    out
}

/// The entries of the schedule `text`, which a host replays as a script
/// (section 6): of its header only its format and version are read, and
/// neither its end nor what an entry says it was chosen among or told. Why,
/// when the text is no schedule of this version, or an entry is no entry of
/// one.
pub fn read_script(text: &str) -> Result<Vec<Entry>, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if root.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err("not a schedule: its format is not sce-sim-schedule".to_string());
    }
    if root.get("version").and_then(Value::as_u64) != Some(SCHEDULE_VERSION) {
        return Err("a schedule of a version this host does not read".to_string());
    }
    let entries = root
        .get("entries")
        .and_then(Value::as_array)
        .ok_or("a schedule with no list of entries")?;
    entries
        .iter()
        .enumerate()
        .map(|(at, entry)| {
            read_entry(entry).ok_or_else(|| format!("entry {at} is not an entry of a schedule"))
        })
        .collect()
}

/// A number of the schedule that is an actor's or a session's.
fn read_index(value: Option<&Value>) -> Option<usize> {
    usize::try_from(value?.as_u64()?).ok()
}

/// One entry of a schedule, as a script names its step.
fn read_entry(entry: &Value) -> Option<Entry> {
    let name = entry.get("kind")?.as_str()?;
    let kind = Kind::ALL.into_iter().find(|kind| kind.name() == name)?;
    let args = entry.get("args")?.as_object()?;
    let action = entry.get("action").and_then(Value::as_str);
    if kind == Kind::Time {
        if action != Some("Advance") {
            return None;
        }
        return Some(Entry::Time {
            to_ms: args.get("to_ms")?.as_u64()?,
        });
    }
    let actor = read_index(entry.get("actor"))?;
    match kind {
        Kind::Machine => Some(Entry::Machine { actor }),
        Kind::Door => read_door(actor, action?, args),
        Kind::WorldCall => Some(Entry::WorldCall {
            actor,
            module: entry.get("module")?.as_str()?.to_string(),
            action: action?.to_string(),
            answer: Value::Object(args.clone()).to_string(),
        }),
        Kind::HostInvocation => read_host_invocation(actor, action?, args),
        _ => Some(Entry::Other { kind, actor }),
    }
}

/// A host invocation's entry of the invocation actor `actor`, whose action
/// is `action`.
fn read_host_invocation(actor: usize, action: &str, args: &Map<String, Value>) -> Option<Entry> {
    let done = match action {
        "Complete" => true,
        "Fail" => false,
        _ => return None,
    };
    let text = |name: &str| args.get(name).and_then(Value::as_str).map(str::to_string);
    Some(Entry::HostInvocation {
        actor,
        ending: InvocationEnding {
            session: read_index(args.get("session"))?,
            processor_type: text("type")?,
            invoke: text("invoke")?,
            done,
            data: text("data")?,
        },
    })
}

/// A door entry of the poster `actor`, whose action is `action`.
fn read_door(actor: usize, action: &str, args: &Map<String, Value>) -> Option<Entry> {
    let begin = match action {
        "Begin" => true,
        "Post" => false,
        _ => return None,
    };
    let session = read_index(args.get("session"))?;
    let input = args.get("input")?.as_u64()?;
    let via = match args.get("door")?.as_str()? {
        "handle" => Via::Handle,
        "addressed" => Via::Addressed,
        _ => return None,
    };
    let action = if begin {
        DoorAction::Begin
    } else {
        DoorAction::Post(match args.get("outcome")?.as_str()? {
            "taken" => Outcome::Taken,
            "refused" => Outcome::Refused(match args.get("reason")?.as_str()? {
                "full" => Reason::Full,
                "ended" => Reason::Ended,
                "unknown" => Reason::Unknown,
                _ => return None,
            }),
            _ => return None,
        })
    };
    Some(Entry::Door {
        actor,
        action,
        session,
        input,
        via,
    })
}
