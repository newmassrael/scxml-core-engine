// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The references to blobs a saved state reaches (docs/adr/0153, D4): what the
//! write that keeps the state names beside it, so that the store ends every grant
//! of the session, and of what its state keeps waiting, that the state names no
//! more.
//!
//! The generator prints where a state of the machine's document holds one
//! ([`BlobPlaces`]), read off the types the state is written from, and the walk is
//! the same for every machine.

use super::{HeldStep, SavedAct, SavedInvokes, SavedSend, SavedState};
use crate::blob_door::{BlobDoor, BlobInTransit, NO_GRANT};
use crate::host_processor::HostInvokeRequest;
use crate::json::{self, Value};

/// Where the saved state of a machine holds a reference to a blob.
#[derive(Debug)]
pub struct BlobPlaces {
    /// Each place below one of its variables.
    pub variables: &'static [BlobPlace],
    /// Each place below the data of an event its document has a schema for: one it
    /// is sent, which a state saved before it was taken keeps queued, and one it
    /// sends, which the state keeps waiting where the send is delayed. What a host
    /// completes an invocation with is the event `done.invoke.<id>`'s.
    pub events: &'static [BlobPlace],
    /// Each place below the request of an invocation it has a host run, by the
    /// `type` of the `<invoke>`: the first step is the `<param>`'s name. The state
    /// keeps the request while the invocation runs, in transit.
    pub requests: &'static [BlobPlace],
    /// The places of each child its state holds the state of.
    pub children: &'static [ChildBlobPlaces],
}

impl BlobPlaces {
    /// Those of a machine that keeps no blob.
    pub const NONE: BlobPlaces = BlobPlaces {
        variables: &[],
        events: &[],
        requests: &[],
        children: &[],
    };

    /// Whether a state of the machine may reach a blob: whether the write that
    /// keeps one names any.
    pub fn any(&self) -> bool {
        !self.variables.is_empty()
            || !self.events.is_empty()
            || !self.requests.is_empty()
            || !self.children.is_empty()
    }
}

/// A place a reference stands in, or stands in none where the value on the way to
/// it is absent or another case of its union.
#[derive(Debug)]
pub struct BlobPlace {
    /// The document id of the variable, the name of the event, or the type of the
    /// invocation.
    pub of: &'static str,
    /// The steps from its value to the reference.
    pub path: &'static [HeldStep],
}

/// The places of a child session a state holds.
#[derive(Debug)]
pub struct ChildBlobPlaces {
    /// The id of the `<invoke>` that starts it.
    pub invoke: &'static str,
    /// The document it runs.
    pub document: &'static str,
    /// Its own places.
    pub places: fn() -> &'static BlobPlaces,
}

/// What holds a reference a saved state reaches: the holder of its grant
/// (docs/adr/0153, D3).
#[derive(Clone, Copy, Debug)]
pub enum BlobHolder<'s> {
    /// The session of this id: a variable of it, an event it has not taken yet, or
    /// what it asked a host that has not answered.
    Session(&'s str),
    /// A delayed `<send>` the session keeps waiting.
    Waiting {
        /// The id of the session that sent it.
        session: &'s str,
        /// Its place among the sends the session keeps waiting, earliest first.
        at: usize,
        /// The send.
        send: &'s SavedSend,
    },
}

/// How a reference names its blob.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlobName<'s> {
    /// By the handle its holder has it by: a reference a variable holds, or one of
    /// an event a host hands its client.
    Handle {
        /// The handle.
        handle: &'s str,
        /// The blob the fields beside the handle say, where they say one. Whoever
        /// wrote the reference wrote them too.
        said: Option<BlobInTransit>,
    },
    /// In transit (docs/adr/0153, D3): one of an event its session has not taken
    /// in yet, or of a send that waits.
    InTransit(BlobInTransit),
}

/// Call `each` with every reference to a blob `saved`, a state of the machine whose
/// places `places` are ([`StatePolicy::BLOBS`](crate::StatePolicy::BLOBS)), reaches,
/// with what holds it: in the state's own order, the session before each child it
/// runs, and a blob as often as it stands there. A reference that names nothing is
/// passed over.
pub fn blobs_reached(
    places: &BlobPlaces,
    saved: &SavedState,
    each: &mut dyn FnMut(BlobHolder<'_>, BlobName<'_>),
) {
    of_session(saved, places, each);
}

/// The places below the values of one kind a machine makes or takes, by which a host
/// reads and writes the references of a text it keeps or passes on: an envelope's
/// event, a reply kept for a request that is repeated (docs/adr/0107, D4), a value
/// published to a client.
#[derive(Debug)]
pub struct BlobPaths(Vec<&'static BlobPlace>);

impl BlobPaths {
    /// Those of the events of every document of the tree `places` is the root of: a
    /// host that reads an event is not told which of its sessions says it.
    pub fn of_events(places: &'static BlobPlaces) -> Self {
        let (mut seen, mut left) = (Vec::new(), vec![places]);
        let mut of_tree: Vec<&'static BlobPlace> = Vec::new();
        while let Some(document) = left.pop() {
            // A document may start itself, at any depth.
            if seen.iter().any(|known| core::ptr::eq(*known, document)) {
                continue;
            }
            seen.push(document);
            for place in document.events {
                let known = |held: &&BlobPlace| held.of == place.of && held.path == place.path;
                if !of_tree.iter().any(known) {
                    of_tree.push(place);
                }
            }
            left.extend(document.children.iter().map(|child| (child.places)()));
        }
        Self(of_tree)
    }

    /// Those of the variables of the document of `places`, and of none it starts.
    pub fn of_variables(places: &'static BlobPlaces) -> Self {
        Self(places.variables.iter().collect())
    }

    /// Whether there is any.
    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }

    /// Whether there is any below `of`, an event's name or a variable's id.
    pub fn any_below(&self, of: &str) -> bool {
        self.below(of).next().is_some()
    }

    fn below<'p>(&'p self, of: &'p str) -> impl Iterator<Item = &'static BlobPlace> + 'p {
        self.0.iter().copied().filter(move |place| place.of == of)
    }

    /// Call `each` with every reference the JSON text `data` of `of`, an event's name or
    /// a variable's id, holds: those [`blobs_reached`] lists of it in a state.
    pub fn each(&self, of: &str, data: &str, each: &mut dyn FnMut(BlobName<'_>)) {
        below(self.below(of), data, each);
    }

    /// `data` of `of` with each reference it holds as `rename` says it, and as it is where
    /// `rename` says nothing; `None` where nothing of it was renamed.
    pub fn renamed(
        &self,
        of: &str,
        data: &str,
        rename: &mut dyn FnMut(BlobName<'_>) -> Option<NamedBlob>,
    ) -> Option<String> {
        let mut any = false;
        let renamed = crossing(self.below(of), data, &mut |reference| {
            if let Some(named) = name(reference).and_then(&mut *rename) {
                any = true;
                put(reference, "handle", Value::Text(named.handle));
                say(reference, named.blob);
            }
            Ok(())
        });
        renamed.ok().flatten().filter(|_| any)
    }
}

/// A reference as it is to be written: the handle its holder asks by, empty in
/// transit, and the blob.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedBlob {
    /// The handle its holder has it by, or nothing in transit.
    pub handle: String,
    /// The blob the fields beside the handle say.
    pub blob: BlobInTransit,
}

impl NamedBlob {
    /// A reference in transit to `blob`.
    pub fn in_transit(blob: BlobInTransit) -> Self {
        Self {
            handle: String::new(),
            blob,
        }
    }

    /// A reference that names nothing.
    pub fn nothing() -> Self {
        Self::in_transit(BlobInTransit {
            size: 0,
            sha256: String::new(),
        })
    }
}

/// `data`, of an event `event` the session `session` sends, with every reference
/// `places` lists of it in transit; `None` where it holds none. `Err` where one
/// names a blob `door` knows no grant of `session` for.
pub(crate) fn sent(
    door: &dyn BlobDoor,
    places: &[BlobPlace],
    session: &str,
    event: &str,
    data: &str,
) -> Result<Option<String>, &'static str> {
    crossing(of(places, event), data, &mut |reference| {
        leave(door, session, reference)
    })
}

/// `data`, of an event `event` the session `session` took off its queue, with every
/// reference in transit that `places` lists of it under the session's own handle;
/// `None` where it holds none. `Err` where `door` can give none, or where one is
/// under a handle that is not the session's.
pub(crate) fn taken(
    door: &dyn BlobDoor,
    places: &[BlobPlace],
    session: &str,
    event: &str,
    data: &str,
) -> Result<Option<String>, &'static str> {
    crossing(of(places, event), data, &mut |reference| {
        enter(door, session, reference)
    })
}

/// Write every reference `places` lists of `request`, which `session` asks a host, in
/// transit, in the texts of its params and in its data. `Err`, as [`sent`] answers it,
/// where one names a blob `door` knows no grant of `session` for.
pub(crate) fn requested(
    door: &dyn BlobDoor,
    places: &'static [BlobPlace],
    session: &str,
    request: &mut HostInvokeRequest,
) -> Result<(), &'static str> {
    let asked = || {
        places
            .iter()
            .filter(|place| place.of == request.processor_type)
    };
    let mut pass = |reference: &mut Value| leave(door, session, reference);
    if let Some(data) = crossing(asked(), &request.event_data, &mut pass)? {
        request.event_data = data;
    }
    for (name, values) in &mut request.params {
        let of_param: Vec<BlobPlace> = places
            .iter()
            .filter(|place| place.of == request.processor_type)
            .filter_map(|place| match place.path.split_first() {
                Some((HeldStep::Field(param), path)) if param == name => {
                    Some(BlobPlace { of: place.of, path })
                }
                _ => None,
            })
            .collect();
        for value in values {
            if let Some(text) = crossing(of_param.iter(), value, &mut pass)? {
                *value = text;
            }
        }
    }
    Ok(())
}

/// The blobs `data` of an event `event` names in transit, each where `places` lists
/// it.
pub(crate) fn in_transit(places: &[BlobPlace], event: &str, data: &str) -> Vec<BlobInTransit> {
    let mut named = Vec::new();
    below(of(places, event), data, &mut |name| {
        if let BlobName::InTransit(blob) = name {
            named.push(blob);
        }
    });
    named
}

/// Those of `places` below the event or the variable `name`.
fn of<'p>(places: &'p [BlobPlace], name: &'p str) -> impl Iterator<Item = &'p BlobPlace> {
    places.iter().filter(move |place| place.of == name)
}

/// `data` with `pass` made once of every reference that stands at one of `places`;
/// `None` where it holds none, and for data that is no JSON, which the reader of an
/// event refuses whole.
fn crossing<'p>(
    places: impl Iterator<Item = &'p BlobPlace>,
    data: &str,
    pass: &mut dyn FnMut(&mut Value) -> Result<(), &'static str>,
) -> Result<Option<String>, &'static str> {
    let mut of_it = places.peekable();
    if of_it.peek().is_none() {
        return Ok(None);
    }
    let Ok(mut value) = json::parse(data) else {
        return Ok(None);
    };
    // Two documents may have a schema of one event, whose places may lead to one
    // reference by two ways; writing it moves it nowhere.
    let (mut met, mut passed) = (Vec::new(), Ok(()));
    for place in of_it {
        references_mut(&mut value, place.path, &mut |reference| {
            let at: *const Value = reference;
            if passed.is_ok() && !met.contains(&at) {
                met.push(at);
                passed = pass(reference);
            }
        });
    }
    passed.map(|()| (!met.is_empty()).then(|| json::write(&value)))
}

fn leave(door: &dyn BlobDoor, session: &str, reference: &mut Value) -> Result<(), &'static str> {
    let blob = match text(reference, "handle") {
        // What names nothing says nothing of a blob, whatever wrote it.
        None | Some("") => BlobInTransit {
            size: 0,
            sha256: String::new(),
        },
        Some(handle) => door.held(session, handle).ok_or(NO_GRANT)?,
    };
    put(reference, "handle", Value::Text(String::new()));
    say(reference, blob);
    Ok(())
}

/// Write `blob` beside the handle of `reference`, the size as it was written there: a
/// number, or the text of one.
fn say(reference: &mut Value, blob: BlobInTransit) {
    let size = blob.size.to_string();
    let size = match reference.member("size") {
        Some(Value::Number(_)) => Value::Number(size),
        _ => Value::Text(size),
    };
    put(reference, "size", size);
    put(reference, "sha256", Value::Text(blob.sha256));
}

fn enter(door: &dyn BlobDoor, session: &str, reference: &mut Value) -> Result<(), &'static str> {
    let handle = match name(reference) {
        None => return Ok(()),
        Some(BlobName::Handle { handle, .. }) => {
            return door.held(session, handle).map(drop).ok_or(NO_GRANT);
        }
        Some(BlobName::InTransit(blob)) => door.take(session, &blob).ok_or(NO_GRANT)?,
    };
    put(reference, "handle", Value::Text(handle));
    Ok(())
}

/// How `reference` names its blob; `None` where it names nothing.
fn name(reference: &Value) -> Option<BlobName<'_>> {
    match text(reference, "handle").filter(|handle| !handle.is_empty()) {
        Some(handle) => Some(BlobName::Handle {
            handle,
            said: said(reference),
        }),
        None => said(reference).map(BlobName::InTransit),
    }
}

/// The blob `reference` says beside its handle; `None` where it says none.
fn said(reference: &Value) -> Option<BlobInTransit> {
    let sha256 = text(reference, "sha256").filter(|digest| !digest.is_empty())?;
    let size = match reference.member("size") {
        Some(Value::Number(size) | Value::Text(size)) => size.parse().ok()?,
        _ => return None,
    };
    Some(BlobInTransit {
        size,
        sha256: sha256.to_string(),
    })
}

fn text<'v>(record: &'v Value, field: &str) -> Option<&'v str> {
    match record.member(field) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    }
}

/// Write `value` as the field `field` of `record`.
fn put(record: &mut Value, field: &str, value: Value) {
    if let Value::Object(members) = record {
        match members.iter_mut().find(|(name, _)| name == field) {
            Some((_, held)) => *held = value,
            None => members.push((field.to_string(), value)),
        }
    }
}

fn of_session(
    saved: &SavedState,
    places: &BlobPlaces,
    each: &mut dyn FnMut(BlobHolder<'_>, BlobName<'_>),
) {
    let session = saved.session_id.as_str();
    for place in places.variables {
        if let Some((_, value)) = saved.variables.iter().find(|(id, _)| id == place.of) {
            names(value, place.path, &mut |name| {
                each(BlobHolder::Session(session), name)
            });
        }
    }
    for event in &saved.external {
        below(of(places.events, &event.name), &event.data, &mut |name| {
            each(BlobHolder::Session(session), name)
        });
    }
    for (at, send) in saved.pending.iter().enumerate() {
        let (event, data) = match &send.act {
            SavedAct::Parent { event, data, .. }
            | SavedAct::Child { event, data, .. }
            | SavedAct::Raise { event, data, .. }
            | SavedAct::Internal { event, data, .. } => (event, data),
            SavedAct::Host(host) => (&host.event, &host.data),
        };
        below(of(places.events, event), data, &mut |name| {
            each(BlobHolder::Waiting { session, at, send }, name)
        });
    }
    for running in &saved.host_invokes {
        let asked = of(places.requests, &running.processor_type);
        below(asked, &running.data, &mut |name| {
            each(BlobHolder::Session(session), name)
        });
    }
    match &saved.invokes {
        // A state of the first format holds nothing of a child but its id.
        SavedInvokes::Restarted(_) => {}
        SavedInvokes::Resumed(children) => {
            for child in children {
                let of_child = places
                    .children
                    .iter()
                    .find(|known| known.invoke == child.id && known.document == child.document);
                if let Some(of_child) = of_child {
                    of_session(&child.session, (of_child.places)(), each);
                }
            }
        }
    }
}

/// Call `each` with every reference the JSON text `data` holds at one of `places`.
fn below<'p>(
    places: impl Iterator<Item = &'p BlobPlace>,
    data: &str,
    each: &mut dyn FnMut(BlobName<'_>),
) {
    let mut of_it = places.peekable();
    if of_it.peek().is_none() {
        return;
    }
    // Data that is no JSON is refused whole where the event is taken, so it hands
    // the machine no reference.
    let Ok(data) = json::parse(data) else {
        return;
    };
    for place in of_it {
        names(&data, place.path, each);
    }
}

/// Call `each` with every reference `steps` lead to from `value` that names a blob.
/// An absent value holds none, and neither does one of another kind than a step
/// expects, which the read of it refuses.
fn names(value: &Value, steps: &[HeldStep], each: &mut dyn FnMut(BlobName<'_>)) {
    let Some((step, rest)) = steps.split_first() else {
        if let Some(name) = name(value) {
            each(name);
        }
        return;
    };
    match (*step, value) {
        (HeldStep::Field(id), value) => {
            if let Some(member) = value.member(id) {
                names(member, rest, each);
            }
        }
        (HeldStep::Items, Value::Array(items)) => {
            for item in items {
                names(item, rest, each);
            }
        }
        (HeldStep::Part(part), Value::Array(entry)) => {
            if let Some(held) = entry.get(part) {
                names(held, rest, each);
            }
        }
        (HeldStep::Case { tag, variant }, value) => {
            if matches!(value.member(tag), Some(Value::Text(name)) if name == variant) {
                names(value, rest, each);
            }
        }
        (HeldStep::Items | HeldStep::Part(_), _) => {}
    }
}

/// Call `each` with every record of a reference `steps` lead to from `value`, to be
/// written where it stands: the places [`names`] reads.
fn references_mut(value: &mut Value, steps: &[HeldStep], each: &mut dyn FnMut(&mut Value)) {
    let Some((step, rest)) = steps.split_first() else {
        if matches!(value, Value::Object(_)) {
            each(value);
        }
        return;
    };
    match (*step, value) {
        (HeldStep::Field(id), Value::Object(members)) => {
            if let Some((_, member)) = members.iter_mut().find(|(name, _)| name == id) {
                references_mut(member, rest, each);
            }
        }
        (HeldStep::Items, Value::Array(items)) => {
            for item in items {
                references_mut(item, rest, each);
            }
        }
        (HeldStep::Part(part), Value::Array(entry)) => {
            if let Some(held) = entry.get_mut(part) {
                references_mut(held, rest, each);
            }
        }
        (HeldStep::Case { tag, variant }, value) => {
            if matches!(value.member(tag), Some(Value::Text(name)) if name == variant) {
                references_mut(value, rest, each);
            }
        }
        (HeldStep::Field(_) | HeldStep::Items | HeldStep::Part(_), _) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved_state::{SavedChild, SavedEvent, SavedHostInvoke};

    const PHOTO: BlobPlaces = BlobPlaces {
        variables: &[BlobPlace {
            of: "photo",
            path: &[],
        }],
        events: &[BlobPlace {
            of: "photo.added",
            path: &[HeldStep::Field("photo")],
        }],
        requests: &[BlobPlace {
            of: "x-print",
            path: &[HeldStep::Field("photo")],
        }],
        children: &[ChildBlobPlaces {
            invoke: "loan",
            document: "borrower",
            places: || &PHOTO,
        }],
    };

    /// A state of the session `id` that holds a reference of the handle `handle`.
    fn session(id: &str, handle: &str, invokes: SavedInvokes) -> SavedState {
        let photo = json::parse(&format!(r#"{{"handle":"{handle}"}}"#)).expect("JSON");
        SavedState {
            shape: String::new(),
            configuration: Vec::new(),
            current: String::new(),
            variables: vec![("photo".to_string(), photo)],
            history: Vec::new(),
            pending: Vec::new(),
            invokes,
            session_id: id.to_string(),
            incarnation: None,
            invoke_starts: Vec::new(),
            host_invokes: Vec::new(),
            host_invoke_starts: Vec::new(),
            host_invoke_token: 0,
            auto_send_seq: 0,
            external: Vec::new(),
            links: Vec::new(),
            revisions: Vec::new(),
            features: None,
        }
    }

    fn reached(saved: &SavedState) -> Vec<String> {
        let mut found = Vec::new();
        of_session(saved, &PHOTO, &mut |holder, name| {
            let name = match name {
                BlobName::Handle { handle, .. } => handle.to_string(),
                BlobName::InTransit(blob) => format!("{} bytes of {}", blob.size, blob.sha256),
            };
            found.push(match holder {
                BlobHolder::Session(session) => format!("{session}: {name}"),
                BlobHolder::Waiting { session, at, .. } => {
                    format!("{session}, send {at}: {name}")
                }
            });
        });
        found
    }

    /// A door of two sessions: each holds the blob `ab` of 7 bytes, `s` by `blob:s` and
    /// every other by `blob:` and its id.
    struct Two;

    impl BlobDoor for Two {
        fn held(&self, session: &str, handle: &str) -> Option<BlobInTransit> {
            (handle == format!("blob:{session}")).then(|| BlobInTransit {
                size: 7,
                sha256: "ab".to_string(),
            })
        }

        fn take(&self, session: &str, blob: &BlobInTransit) -> Option<String> {
            (blob.sha256 == "ab").then(|| format!("blob:{session}"))
        }

        fn brought(&self, _: &str, _: &BlobInTransit) {}

        fn usage(&self, _: &str, more: Option<&BlobInTransit>) -> u64 {
            more.map_or(7, |more| 7 + more.size)
        }

        fn release(&self, _: &str, _: &BlobInTransit) -> bool {
            false
        }
    }

    /// docs/adr/0153, D3 and D4: what a session asks a host names a blob in transit,
    /// in the text of its param and in its data, and the state keeps it while the
    /// invocation runs. Red if either is left under the handle, or the walk passes the
    /// request over.
    #[test]
    fn a_request_names_its_blobs_in_transit_and_holds_them_while_it_runs() {
        let photo = |handle: &str| {
            format!(r#"{{"handle":"{handle}","size":"7","sha256":"ab","name":"sea"}}"#)
        };
        let asked = |handle: &str| HostInvokeRequest {
            processor_type: "x-print".to_string(),
            params: [
                ("photo".to_string(), vec![photo(handle)]),
                ("title".to_string(), vec![photo(handle)]),
            ]
            .into(),
            event_data: format!(r#"{{"photo":{0},"title":{0}}}"#, photo(handle)),
            ..HostInvokeRequest::default()
        };
        let mut request = asked("blob:s");
        assert_eq!(requested(&Two, PHOTO.requests, "s", &mut request), Ok(()));
        assert_eq!(request.params["photo"], [photo("")]);
        assert_eq!(request.params["title"], [photo("blob:s")], "no reference");
        assert_eq!(
            request.event_data,
            format!(r#"{{"photo":{},"title":{}}}"#, photo(""), photo("blob:s"))
        );
        let refused = requested(&Two, PHOTO.requests, "t", &mut asked("blob:s"));
        assert_eq!(refused, Err(NO_GRANT));

        let mut saved = session("s", "", SavedInvokes::Resumed(Vec::new()));
        for processor_type in ["x-print", "x-other"] {
            saved.host_invokes.push(SavedHostInvoke {
                processor_type: processor_type.to_string(),
                data: request.event_data.clone(),
                ..SavedHostInvoke::default()
            });
        }
        assert_eq!(reached(&saved), ["s: 7 bytes of ab"]);
    }

    /// docs/adr/0153, D3: what leaves a session names the blob as its store does, whatever
    /// the document wrote beside the handle, and what enters another names it by that
    /// one's own handle. What the document writes of its own, the name, crosses as it is.
    #[test]
    fn a_reference_crosses_under_no_handle_and_enters_under_its_takers() {
        let (door, places) = (&Two, PHOTO.events);
        let of = |photo: &str| format!(r#"{{"photo":{photo},"note":"n"}}"#);
        let held = of(r#"{"handle":"blob:s","size":"1","sha256":"no","name":"sea"}"#);
        let crossed = of(r#"{"handle":"","size":"7","sha256":"ab","name":"sea"}"#);
        let entered = of(r#"{"handle":"blob:t","size":"7","sha256":"ab","name":"sea"}"#);
        let event = "photo.added";
        assert_eq!(
            sent(door, places, "s", event, &held),
            Ok(Some(crossed.clone()))
        );
        assert_eq!(
            taken(door, places, "t", event, &crossed),
            Ok(Some(entered.clone()))
        );
        assert_eq!(
            taken(door, places, "t", event, &entered),
            Ok(Some(entered.clone()))
        );
        // Another's handle is no grant, on the way out and on the way in.
        assert_eq!(sent(door, places, "t", event, &held), Err(NO_GRANT));
        assert_eq!(taken(door, places, "s", event, &entered), Err(NO_GRANT));
        let unkept = of(r#"{"handle":"","size":7,"sha256":"cd"}"#);
        assert_eq!(taken(door, places, "t", event, &unkept), Err(NO_GRANT));
        // What holds no reference, and what is no JSON, crosses as it is.
        for data in [of("null"), "no JSON".to_string()] {
            assert_eq!(sent(door, places, "s", event, &data), Ok(None));
            assert_eq!(taken(door, places, "s", event, &data), Ok(None));
        }
        assert_eq!(sent(door, places, "s", "photo.other", &held), Ok(None));
    }

    /// A reference whose handle is empty names nothing: one a document wrote a digest into
    /// by hand crosses as one that says nothing, and so gives its taker no blob.
    #[test]
    fn a_digest_written_by_hand_does_not_leave_its_session() {
        let by_hand = r#"{"photo":{"handle":"","size":7,"sha256":"ab"}}"#;
        let crossed = r#"{"photo":{"handle":"","size":0,"sha256":""}}"#.to_string();
        let places = PHOTO.events;
        assert_eq!(
            sent(&Two, places, "s", "photo.added", by_hand),
            Ok(Some(crossed.clone()))
        );
        assert_eq!(
            taken(&Two, places, "t", "photo.added", &crossed),
            Ok(Some(crossed.clone()))
        );
    }

    fn child(id: &str, document: &str, session: SavedState) -> SavedChild {
        SavedChild {
            id: id.to_string(),
            start: 1,
            invoke_id: id.to_string(),
            document: document.to_string(),
            session,
        }
    }

    /// docs/adr/0153, D4: an event the session has not taken yet is its own, and a
    /// send it keeps waiting holds what it carries itself.
    #[test]
    fn a_queued_event_and_a_waiting_send_list_what_their_data_names() {
        let data = r#"{"photo":{"handle":"","size":"7","sha256":"ab"}}"#.to_string();
        let mut saved = session("s", "blob:a", SavedInvokes::Resumed(Vec::new()));
        for (name, data) in [
            ("photo.added", data.as_str()),
            ("photo.added", r#"{"photo":null}"#),
            ("photo.added", "no JSON"),
            ("photo.other", data.as_str()),
        ] {
            saved.external.push(SavedEvent {
                name: name.to_string(),
                data: data.to_string(),
                event_type: "external".to_string(),
                send_id: String::new(),
                origin: None,
                sender: String::new(),
                invoke_id: String::new(),
                host_invoke_token: None,
            });
        }
        let event = "photo.added".to_string();
        let (send_id, sender) = (String::new(), "s".to_string());
        saved.pending = vec![
            SavedSend {
                due: 1,
                act: SavedAct::Internal {
                    event: "photo.other".to_string(),
                    data: data.clone(),
                    send_id: String::new(),
                },
            },
            SavedSend {
                due: 2,
                act: SavedAct::Parent {
                    event,
                    data,
                    send_id,
                    sender,
                },
            },
        ];
        assert_eq!(
            reached(&saved),
            ["s: blob:a", "s: 7 bytes of ab", "s, send 1: 7 bytes of ab"]
        );
    }

    /// docs/adr/0153, D4: a child's references are its own session's, by the
    /// places of the document it runs, to any depth; a child of no place the
    /// machine names has none, and neither has a child a state holds by its id.
    #[test]
    fn a_child_lists_its_own_references_by_its_own_places() {
        let leaf = || SavedInvokes::Resumed(Vec::new());
        let grandchild = child("loan", "borrower", session("s.1.1", "blob:c", leaf()));
        let saved = session(
            "s",
            "",
            SavedInvokes::Resumed(vec![
                child(
                    "loan",
                    "borrower",
                    session("s.1", "blob:b", SavedInvokes::Resumed(vec![grandchild])),
                ),
                child("loan", "another", session("s.2", "blob:d", leaf())),
            ]),
        );
        assert_eq!(reached(&saved), ["s.1: blob:b", "s.1.1: blob:c"]);
        let restarted = SavedInvokes::Restarted(vec!["loan".to_string()]);
        assert_eq!(reached(&session("s", "blob:a", restarted)), ["s: blob:a"]);
    }

    /// A host reads an event without knowing which session of the tree says it: a place of
    /// any document's event is asked, each once, and each reference is written once however
    /// many lead to it.
    #[test]
    fn a_host_reads_the_events_of_every_document_of_a_tree() {
        const LENDER: BlobPlaces = BlobPlaces {
            variables: &[],
            events: &[
                BlobPlace {
                    of: "photo.added",
                    path: &[
                        HeldStep::Case {
                            tag: "kind",
                            variant: "picture",
                        },
                        HeldStep::Field("photo"),
                    ],
                },
                BlobPlace {
                    of: "photo.lent",
                    path: &[HeldStep::Items],
                },
            ],
            requests: &[],
            children: PHOTO.children,
        };
        let events = BlobPaths::of_events(&LENDER);
        let data = r#"{"kind":"picture","photo":{"handle":"blob:a","size":7,"sha256":"ab"}}"#;
        let ab = BlobInTransit {
            size: 7,
            sha256: "ab".to_string(),
        };
        let mut asked = Vec::new();
        let passed = events.renamed("photo.added", data, &mut |name| {
            if let BlobName::Handle { handle, said } = name {
                asked.push((handle.to_string(), said));
            }
            Some(NamedBlob {
                handle: "blob:b".to_string(),
                blob: BlobInTransit {
                    size: 8,
                    sha256: "cd".to_string(),
                },
            })
        });
        assert_eq!(asked, [("blob:a".to_string(), Some(ab.clone()))]);
        assert_eq!(
            passed.as_deref(),
            Some(r#"{"kind":"picture","photo":{"handle":"blob:b","size":8,"sha256":"cd"}}"#)
        );
        let mut listed = Vec::new();
        events.each(
            "photo.lent",
            r#"[{"handle":"","size":"7","sha256":"ab"}]"#,
            &mut |name| {
                listed.push(name == BlobName::InTransit(ab.clone()));
            },
        );
        assert_eq!(listed, [true]);
        // A variable is its own document's alone.
        assert!(!BlobPaths::of_variables(&LENDER).any());
        assert!(BlobPaths::of_variables(&PHOTO).any());
    }

    /// A machine that reaches no blob names none, and one a child of which does
    /// names some.
    #[test]
    fn a_machine_names_blobs_where_any_place_is_listed() {
        assert!(!BlobPlaces::NONE.any());
        let of_child = BlobPlaces {
            children: PHOTO.children,
            ..BlobPlaces::NONE
        };
        assert!(of_child.any());
    }
}
