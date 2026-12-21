// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The shape a generated machine has to the pool, as the suite's machines written by hand take it
//! ([`crate::ledger`], [`crate::journal`], [`crate::saga`]): a `<send>` made through the
//! session's endpoint, the saved state a generated `save_at` writes, and its variables read back.

use std::sync::PoisonError;

use sce_rust_mesh::endpoint::{Environment, Transport, MESH_PROCESSOR_TYPE};
use sce_rust_mesh::pool::SessionEndpoint;
use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::{SavedInvokes, SavedSend, SavedState};
use sce_rust_runtime::HostSendRequest;

/// Send `event` with `data` to `peer` through `endpoint`, as `<send target="#peer">` does:
/// a reply to the request `invoke_id` when it names one and the deployment pairs `event` with
/// it, a send of its own otherwise.
pub fn send<T: Transport, E: Environment>(
    endpoint: &SessionEndpoint<T, E>,
    peer: &str,
    event: &str,
    data: &str,
    invoke_id: &str,
) {
    let request = HostSendRequest {
        processor_type: MESH_PROCESSOR_TYPE.to_string(),
        event_name: event.to_string(),
        target: format!("#{peer}"),
        event_data: data.to_string(),
        invoke_id: invoke_id.to_string(),
        ..HostSendRequest::default()
    };
    endpoint
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .send(&request);
}

/// The saved state of a machine of `shape` standing in its one state `current`, as a generated
/// `save_at` writes one: its `variables`, and its delayed sends `pending`, earliest first. These
/// machines are made by hand under a given id and draw no incarnation, so the state holds none, as
/// a root given only its id does (ADR 0150, step 3).
pub fn saved(
    shape: &str,
    current: &str,
    session_id: String,
    variables: Vec<(String, Value)>,
    pending: Vec<SavedSend>,
) -> SavedState {
    SavedState {
        shape: shape.to_string(),
        configuration: vec![current.to_string()],
        current: current.to_string(),
        variables,
        history: Vec::new(),
        pending,
        invokes: SavedInvokes::Resumed(Vec::new()),
        session_id,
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

/// A list of texts as a variable holds it.
pub fn texts_value(texts: &[String]) -> Value {
    Value::Array(texts.iter().cloned().map(Value::Text).collect())
}

/// The variable `name` of `state`, a count.
pub fn number(state: &SavedState, name: &str) -> Result<u64, String> {
    match state.variable(name) {
        Ok(Value::Number(digits)) => digits.parse().map_err(|_| format!("{name} is {digits}")),
        other => Err(format!("{name} is {other:?}")),
    }
}

/// The variable `name` of `state`, a text.
pub fn text(state: &SavedState, name: &str) -> Result<String, String> {
    match state.variable(name) {
        Ok(Value::Text(text)) => Ok(text.clone()),
        other => Err(format!("{name} is {other:?}")),
    }
}

/// The variable `name` of `state`, a flag.
pub fn flag(state: &SavedState, name: &str) -> Result<bool, String> {
    match state.variable(name) {
        Ok(Value::Bool(flag)) => Ok(*flag),
        other => Err(format!("{name} is {other:?}")),
    }
}

/// The variable `name` of `state`, a list of texts.
pub fn texts(state: &SavedState, name: &str) -> Result<Vec<String>, String> {
    match state.variable(name) {
        Ok(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Text(text) => Ok(text.clone()),
                other => Err(format!("an item of {name} that is {other:?}")),
            })
            .collect(),
        other => Err(format!("{name} is {other:?}")),
    }
}

/// The text the member `name` of `data` holds, or the empty text when it holds none.
pub fn member_text(data: &Value, name: &str) -> String {
    match data.member(name) {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a state is saved with is read back from it, by name and kind; a variable of another
    /// kind is refused by name.
    #[test]
    fn a_saved_states_variables_are_read_back_by_their_kind() {
        let items = vec!["a".to_string(), "b".to_string()];
        let state = saved(
            "shape",
            "open",
            "shape-k".to_string(),
            vec![
                ("items".to_string(), texts_value(&items)),
                ("count".to_string(), Value::Number("7".to_string())),
                ("name".to_string(), Value::Text("n".to_string())),
                ("open".to_string(), Value::Bool(true)),
            ],
            Vec::new(),
        );
        assert_eq!(state.configuration, ["open"]);
        assert_eq!(texts(&state, "items"), Ok(items));
        assert_eq!(number(&state, "count"), Ok(7));
        assert_eq!(text(&state, "name"), Ok("n".to_string()));
        assert_eq!(flag(&state, "open"), Ok(true));
        assert!(number(&state, "name").is_err());
        assert!(texts(&state, "count").is_err());
        assert!(flag(&state, "missing").is_err());
    }
}
