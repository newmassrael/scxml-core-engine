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

use super::{HeldStep, PersistentPolicy, SavedAct, SavedInvokes, SavedSend, SavedState};
use crate::json::{self, Value};

/// Where the saved state of a machine holds a reference to a blob.
#[derive(Debug)]
pub struct BlobPlaces {
    /// Each place below one of its variables.
    pub variables: &'static [BlobPlace],
    /// Each place below the data of an event its document has a schema for: one it
    /// is sent, which a state saved before it was taken keeps queued, and one it
    /// sends, which the state keeps waiting where the send is delayed.
    pub events: &'static [BlobPlace],
    /// The places of each child its state holds the state of.
    pub children: &'static [ChildBlobPlaces],
}

impl BlobPlaces {
    /// Those of a machine that keeps no blob.
    pub const NONE: BlobPlaces = BlobPlaces {
        variables: &[],
        events: &[],
        children: &[],
    };

    /// Whether a state of the machine may reach a blob: whether the write that
    /// keeps one names any.
    pub fn any(&self) -> bool {
        !self.variables.is_empty() || !self.events.is_empty() || !self.children.is_empty()
    }
}

/// A place a reference stands in, or stands in none where the value on the way to
/// it is absent or another case of its union.
#[derive(Debug)]
pub struct BlobPlace {
    /// The document id of the variable, or the name of the event.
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
    /// The session of this id: a variable of it, or an event it has not taken yet.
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

/// Call `each` with the handle of every reference to a blob `saved`, a state of a
/// machine of `P`, reaches, with what holds it: in the state's own order, the
/// session before each child it runs, and a handle as often as it stands there. A
/// reference that names nothing, whose handle is empty, is passed over.
pub fn blobs_reached<P: PersistentPolicy>(
    saved: &SavedState,
    each: &mut dyn FnMut(BlobHolder<'_>, &str),
) {
    of_session(saved, P::BLOBS, each);
}

/// [`blobs_reached`] of the data of one event of a machine of `P`: of a reply the
/// machine made, which a host keeps for a request that is repeated
/// (docs/adr/0107, D4).
pub fn blobs_of_event<P: PersistentPolicy>(event: &str, data: &str, each: &mut dyn FnMut(&str)) {
    of_event(event, data, P::BLOBS, each);
}

fn of_session(saved: &SavedState, places: &BlobPlaces, each: &mut dyn FnMut(BlobHolder<'_>, &str)) {
    let session = saved.session_id.as_str();
    for place in places.variables {
        if let Some((_, value)) = saved.variables.iter().find(|(id, _)| id == place.of) {
            handles(value, place.path, &mut |handle| {
                each(BlobHolder::Session(session), handle)
            });
        }
    }
    for event in &saved.external {
        of_event(&event.name, &event.data, places, &mut |handle| {
            each(BlobHolder::Session(session), handle)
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
        of_event(event, data, places, &mut |handle| {
            each(BlobHolder::Waiting { session, at, send }, handle)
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

fn of_event(event: &str, data: &str, places: &BlobPlaces, each: &mut dyn FnMut(&str)) {
    let mut of_it = places
        .events
        .iter()
        .filter(|place| place.of == event)
        .peekable();
    if of_it.peek().is_none() {
        return;
    }
    // Data that is no JSON is refused whole where the event is taken, so it hands
    // the machine no reference.
    let Ok(data) = json::parse(data) else {
        return;
    };
    for place in of_it {
        handles(&data, place.path, each);
    }
}

/// Call `each` with the handle of every reference `steps` lead to from `value`. An
/// absent value holds none, and neither does one of another kind than a step
/// expects, which the read of it refuses.
fn handles(value: &Value, steps: &[HeldStep], each: &mut dyn FnMut(&str)) {
    let Some((step, rest)) = steps.split_first() else {
        if let Some(Value::Text(handle)) = value.member("handle") {
            if !handle.is_empty() {
                each(handle);
            }
        }
        return;
    };
    match (*step, value) {
        (HeldStep::Field(id), value) => {
            if let Some(member) = value.member(id) {
                handles(member, rest, each);
            }
        }
        (HeldStep::Items, Value::Array(items)) => {
            for item in items {
                handles(item, rest, each);
            }
        }
        (HeldStep::Part(part), Value::Array(entry)) => {
            if let Some(held) = entry.get(part) {
                handles(held, rest, each);
            }
        }
        (HeldStep::Case { tag, variant }, value) => {
            if matches!(value.member(tag), Some(Value::Text(name)) if name == variant) {
                handles(value, rest, each);
            }
        }
        (HeldStep::Items | HeldStep::Part(_), _) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved_state::{SavedChild, SavedEvent};

    const PHOTO: BlobPlaces = BlobPlaces {
        variables: &[BlobPlace {
            of: "photo",
            path: &[],
        }],
        events: &[BlobPlace {
            of: "photo.added",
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
        of_session(saved, &PHOTO, &mut |holder, handle| {
            found.push(match holder {
                BlobHolder::Session(session) => format!("{session}: {handle}"),
                BlobHolder::Waiting { session, at, .. } => {
                    format!("{session}, send {at}: {handle}")
                }
            });
        });
        found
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
        let data = r#"{"photo":{"handle":"blob:b"}}"#.to_string();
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
            ["s: blob:a", "s: blob:b", "s, send 1: blob:b"]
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
