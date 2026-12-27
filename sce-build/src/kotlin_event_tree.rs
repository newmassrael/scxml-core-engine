// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tree of objects a Kotlin machine declares its events in, one level for each
//! token of an event's name.

use std::collections::BTreeSet;

/// §scxml-3.12.1: Build hierarchical event tree from flat dot-separated event names.
///
/// Each node is a JSON object where keys are event name parts and `_leaf` is a boolean
/// indicating whether this node represents a concrete event (not just a prefix).
///
/// Example:
///   {"play", "error.execution"} =>
///   { "play": {"_leaf": true}, "error": {"_leaf": false, "execution": {"_leaf": true}} }
pub fn build_event_tree(events: &BTreeSet<String>) -> serde_json::Value {
    let mut tree = serde_json::Map::new();

    for event_name in events {
        let parts: Vec<&str> = event_name.split('.').collect();
        let mut node = &mut tree;

        for (i, part) in parts.iter().enumerate() {
            if !node.contains_key(*part) {
                let mut new_node = serde_json::Map::new();
                new_node.insert("_leaf".to_string(), serde_json::Value::Bool(false));
                node.insert(part.to_string(), serde_json::Value::Object(new_node));
            }
            if i == parts.len() - 1 {
                if let Some(serde_json::Value::Object(ref mut child)) = node.get_mut(*part) {
                    child.insert("_leaf".to_string(), serde_json::Value::Bool(true));
                }
            }
            // Navigate into the child node for next iteration
            let child = node.get_mut(*part).unwrap();
            node = child.as_object_mut().unwrap();
        }
    }

    serde_json::Value::Object(tree)
}

/// The class one event-tree node declares: its token, spelled by
/// [`crate::member_spelling::to_kotlin_event_segment`].
pub fn event_tree_class_name(key: &str) -> String {
    if key.is_empty() {
        "Empty".to_string()
    } else {
        crate::member_spelling::to_kotlin_event_segment(key)
    }
}

/// The member a node declares inside its own interface when it is both an
/// event and the prefix of others (`foo` beside `foo.zoo`, §scxml-3.12.1).
pub const EVENT_TREE_SELF_MEMBER: &str = "Self";
