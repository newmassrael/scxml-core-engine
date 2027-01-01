// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a deployment decides, in the form the review surface prints.
//!
//! [`crate::forge::pseudo`] renders a document; a deployment changes
//! what that document's `<send>` elements actually do without changing
//! a byte of it. This module is the bridge: it runs the mesh pipeline
//! and hands back a [`Deployment`] of plain facts, so the renderer
//! stays free of every mesh type and a caller can render a review
//! surface without one.
//!
//! # ⚠ The resolution comes from the pipeline, not from a second read
//!
//! [`deployment_for`] calls [`crate::compile_mesh_transport`] and takes
//! `MeshResult::resolved_targets` — the same values the templates were
//! handed. Reading `deploy.yaml` again here and working out the
//! bindings would be quicker and would be a second stage sequence: it
//! could disagree with codegen about precisely the thing a reviewer is
//! being asked to approve, and nothing would catch the disagreement
//! because both would look reasonable. The cost of running codegen and
//! discarding its output is the price of there being one answer.
//!
//! # ⚠ The model the pipeline sees is not the model that is rendered
//!
//! `compile_mesh_transport` takes `&mut SCXMLModel` and injects into
//! it: SCE_MESH.md §13 auto-symmetry adds `<onexit>` unsubscribes, and
//! Session E server detection adds the response leg of each detected
//! RPC pair. Those sends are the deployment's, not the author's. So
//! this module runs the pipeline on a CLONE and leaves the caller's
//! model untouched — the rendering must be of what the author wrote,
//! with everything derived carried as facts beside it.
//!
//! The injected sends are then reported as
//! [`Deployment::injected`](crate::forge::pseudo::Deployment::injected)
//! and drawn on the page by the same renderer that draws an authored
//! one, each line carrying the derived sigil. [`injected_sends`] works
//! them out by differencing the two models, because no stage reports
//! the Session E legs it adds.
//!
//! # The facts are derived from the types, not listed here
//!
//! [`crate::mesh::topology::ResolvedTarget`] is what the deployment
//! settled for one target, and a field of it that reaches no reviewer
//! is a binding approved unseen. So every type reachable from it that
//! carries a `skip_serializing_if` — `ResolvedTarget` itself,
//! [`crate::mesh::topology::TransportState`],
//! [`crate::mesh::topology::EventPatternInfo`] and
//! [`crate::mesh::deploy::AuthPolicyConfig`] — is taken apart by name
//! with no `..` and no `_` arm, and the compiler is the check: a field
//! or variant added to any of them stops the build here until somebody
//! decides what a reviewer should be told.
//!
//! ⚠ Serialising and flattening was the first shape of this, and it
//! was wrong in a way that does not show. Six fields of
//! `ResolvedTarget` alone skip when they are empty, so `retry: None`
//! printed nothing at all — and on a page, "there is no retry policy"
//! and "retry is not a thing here" read identically. The serialised
//! form is tuned for what the templates probe with `is defined`; it
//! does not owe a reviewer an answer for every field.
//!
//! Everything else still goes through serde, which is sound only while
//! nothing else reachable skips — and that is held by
//! `nothing_the_builder_leaves_to_serde_can_skip_a_field`, not by this
//! paragraph. ⚠ It has to be: `AuthPolicyConfig` is on the list above
//! because that gate found it, after three separate readings of the
//! sources by hand had each concluded there was nothing there.

use std::path::Path;

use crate::forge::pseudo::{Deployment, Fact, InjectedSend};
use crate::generator::Language;
use crate::mesh::error::MeshError;
use crate::mesh::pattern::CommunicationPattern;
use crate::mesh::topology::{
    EventPatternInfo, HttpsRate, ResolvedTarget, Responders, SendSite, TransportState,
};
use crate::model::SCXMLModel;

/// The facts a deployment settles about this machine.
///
/// `model` is read, never written: the pipeline runs against a clone.
/// `reading` is how the run reads the documents of the deployment's other
/// machines, which the pipeline reads ([`crate::DocumentReading`]).
/// The returned [`Deployment`] is keyed by the target exactly as the
/// document writes it, which is how the renderer finds the `to` clause
/// to put each fact under.
pub fn deployment_for(
    model: &SCXMLModel,
    deploy_path: &Path,
    language: Language,
    reading: &crate::DocumentReading<'_>,
) -> Result<Deployment, MeshError> {
    let mut scratch = model.clone();
    let result = crate::compile_mesh_transport(&mut scratch, deploy_path, language, reading)?;

    let mut deployment = Deployment::default();

    if let Some(device) = &result.device {
        deployment.machine.push(Fact::new("device", device));
    }

    // A `targetexpr` is resolved at run time, so the renderer has no one
    // `to` clause to hang a fact on. Said at machine level instead of left
    // as an absence: "no annotation" and "could not be annotated" look
    // identical on the page, and only one of them is a reason to look
    // closer. Which fact depends on what the build settled: a send that may
    // name a peer reaches every declared binding (SCE_MESH.md §mesh-9.5),
    // one naming its event by `eventexpr` does so as FireForget, and one the
    // router does not treat as a Mesh send is not routed at all.
    for send in &result.dynamic_target_sends {
        let where_ = format!("{} in state {}", send.targetexpr, send.state);
        let fact = match send.reach {
            super::topology::DynamicTargetReach::DeclaredBindings => {
                Fact::new("runtime-target", format!("{where_}, any declared binding"))
            }
            super::topology::DynamicTargetReach::PatternUnknown => Fact::new(
                "runtime-target",
                format!("{where_}, any declared binding, event unknown: sent as FireForget"),
            ),
            super::topology::DynamicTargetReach::NotRouted => {
                Fact::new("unresolved-target", where_)
            }
        };
        deployment.machine.push(fact);
    }

    deployment.injected = injected_sends(model, &scratch);

    for target in &result.resolved_targets {
        let key = target.target.as_str().to_string();
        deployment.targets.insert(key, facts_for(target));
    }

    Ok(deployment)
}

/// Which `<send>` actions the pipeline added to the model.
///
/// Derived by walking both models rather than by trusting a stage to
/// report what it injected: `MeshResult` carries `auto_subscriptions`
/// and nothing at all for the Session E response legs, so a
/// report-based answer would be short by exactly the sends nobody
/// remembered to announce. A difference between the two models is short
/// by nothing.
///
/// The walk is [`crate::mesh::topology::for_each_send_action`], the same
/// one the resolver uses, so "a send" means one thing here and there.
/// `SCXMLModel::states` is a `BTreeMap` and each action list is a `Vec`,
/// so the walk order is the document's and the result is the same on
/// every run — which the renderer's determinism contract needs.
///
/// ⚠ A MULTISET difference, not a set one. A machine that already sends
/// the same event to the same target twice from the same place is
/// legal, and treating the sends as a set would report the pipeline's
/// third copy as nothing at all.
pub fn injected_sends(authored: &SCXMLModel, deployed: &SCXMLModel) -> Vec<InjectedSend> {
    let mut before: std::collections::BTreeMap<String, usize> = Default::default();
    crate::mesh::topology::for_each_send_action(authored, |state, site, action| {
        *before.entry(send_key(state, site, action)).or_insert(0) += 1;
    });

    let mut out = Vec::new();
    crate::mesh::topology::for_each_send_action(deployed, |state, site, action| {
        let key = send_key(state, site, action);
        match before.get_mut(&key) {
            Some(n) if *n > 0 => *n -= 1,
            _ => out.push(InjectedSend {
                state: state.to_string(),
                site: site.label(),
                action: action.clone(),
            }),
        }
    });
    out
}

/// What makes two sends the same send.
///
/// The whole serialised action, not a few fields of it: a hand-picked
/// key is a claim about which fields matter, and an injected send that
/// differed only in an unlisted field would be invisible. `Action` is
/// `Serialize` over a declared field order, so this is stable across
/// runs without anybody maintaining it.
fn send_key(state: &str, site: SendSite<'_>, action: &crate::model::Action) -> String {
    let body = serde_json::to_string(action).unwrap_or_else(|e| format!("(unserialisable: {e})"));
    format!("{state}\u{1}{}\u{1}{body}", site.label())
}

/// One fact per thing the deployment settled for this target.
///
/// # ⚠ Destructured without `..`, and that is the totality check
///
/// Serialising the whole `ResolvedTarget` and flattening it was the
/// first shape of this function, and it was wrong in a way that does
/// not show: five of the eleven fields carry
/// `skip_serializing_if`, so `retry: None` and an empty
/// `subscription_events` produced no line at all. On a review surface
/// "there is no retry policy" and "retry is not a thing here" then read
/// identically, and only one of them is true. The serialised shape is
/// tuned for what the templates probe with `is defined`; it is not a
/// shape that owes a reviewer an answer for every field.
///
/// So the fields are taken apart by name with no `..` arm. A field
/// added to [`ResolvedTarget`] stops the build here until somebody
/// decides what a reviewer should be told about it — the same
/// discipline the renderer's per-kind `match` uses, and the only kind
/// of totality check that cannot quietly stop working.
fn facts_for(target: &ResolvedTarget) -> Vec<Fact> {
    // ⚠ No `..`. See above.
    let ResolvedTarget {
        // The key this annotation is printed under; repeating it says
        // nothing a reader cannot see one line up.
        target: _,
        events,
        event_patterns,
        subscription_events,
        state,
        invoke_sites,
        ordering,
        causal,
        responders,
        deadline_ms,
        retry,
        auth,
        pool_plan,
    } = target;

    let mut facts = Vec::new();
    // `transport` rather than the field's own name `state`: the field
    // name is Rust's and the reviewer is reading about a deployment.
    push_transport("transport", state, &mut facts);
    push_list("events", events, &mut facts);
    if event_patterns.is_empty() {
        facts.push(Fact::new("event-pattern", "(none)"));
    }
    for (i, p) in event_patterns.iter().enumerate() {
        push_event_pattern(&format!("event-pattern.{i}"), p, &mut facts);
    }
    push_list("subscribes", subscription_events, &mut facts);
    push_nested_list("invoke", invoke_sites, &mut facts);
    push_nested("ordering", ordering, &mut facts);
    // Absent is the per-source rules, not a causal group (docs/adr/0085, section 3.2).
    push_optional("causal", causal.as_ref(), &mut facts);
    match responders {
        Responders::Machines(names) => push_list("responders", names, &mut facts),
        // An open machine's: no list, and none is missing (docs/adr/0113, D3).
        Responders::Instance => facts.push(Fact::new("responders", "the instance itself")),
    }
    // Absent is not a default: a request with no deadline of its own
    // waits for its reply indefinitely (§mesh-9.5).
    match deadline_ms {
        Some(ms) => facts.push(Fact::new("deadline-ms", ms.to_string())),
        None => facts.push(Fact::new("deadline-ms", "(none)")),
    }
    push_optional("retry", retry.as_ref(), &mut facts);
    match auth {
        Some(a) => push_auth("auth", a, &mut facts),
        None => facts.push(Fact::new("auth", "(none)")),
    }
    push_optional("pool", pool_plan.as_ref(), &mut facts);
    facts
}

/// What the deployment settled about the transport, in full.
///
/// ⚠ A `match` with no `_` arm and no `..` in any pattern, for the
/// reason [`facts_for`] destructures: `TransportState::Shm` carries two
/// `skip_serializing_if` fields, so the serialised form of a shm
/// binding with default capacities says nothing about them, and "the
/// default arena" then reads exactly like "this transport has no
/// arena". A variant added to the enum stops the build here.
fn push_transport(name: &str, state: &TransportState, out: &mut Vec<Fact>) {
    // Which transport it is comes from the declared namer, once.
    out.push(Fact::new(name, state.transport_name()));
    let at = |suffix: &str| format!("{name}.{suffix}");
    match state {
        TransportState::Local => {}
        TransportState::Shm {
            arena_bytes,
            ring_capacity,
        } => {
            push_optional_scalar(&at("arena-bytes"), arena_bytes.as_ref(), out);
            push_optional_scalar(&at("ring-capacity"), ring_capacity.as_ref(), out);
        }
        TransportState::Someip {
            service,
            event_bindings,
            extra,
        } => {
            push_nested(&at("service"), service, out);
            push_nested(&at("event-binding"), event_bindings, out);
            push_nested(&at("extra"), extra, out);
        }
        TransportState::ZenohKeyexpr { key, extra } => {
            out.push(Fact::new(at("key"), key));
            push_nested(&at("extra"), extra, out);
        }
        TransportState::CustomTcp { connect, extra } => {
            out.push(Fact::new(at("connect"), connect));
            push_nested(&at("extra"), extra, out);
        }
        TransportState::Dds { topic, extra } => {
            out.push(Fact::new(at("topic"), topic));
            push_nested(&at("extra"), extra, out);
        }
        TransportState::Wss { url, keepalive_ms } => {
            // No `url` is not a default: it makes this side the one that
            // accepts (§mesh-18.1).
            match url {
                Some(url) => out.push(Fact::new(at("url"), url)),
                None => out.push(Fact::new(at("url"), "(accepts)")),
            }
            push_optional_scalar(&at("keepalive-ms"), keepalive_ms.as_ref(), out);
        }
        TransportState::Https {
            url,
            listen,
            authenticator,
            hold_ms,
            max_hold_ms,
            max_body_bytes,
            absence_ms,
            mailbox,
            max_clients,
            max_response_bytes,
            rate,
            trusted_proxies,
            sign,
            verify,
            max_skew_ms,
            fresh_ms,
            receipt,
            retain_ms,
            blobs,
        } => {
            // Which side this is: exactly one of `url` and `listen` is set
            // (ADR 0107, D2), and an absent one is not a default.
            match url {
                Some(url) => out.push(Fact::new(at("url"), url)),
                None => out.push(Fact::new(at("url"), "(accepts)")),
            }
            match listen {
                Some(listen) => out.push(Fact::new(at("listen"), listen)),
                None => out.push(Fact::new(at("listen"), "(dials)")),
            }
            out.push(Fact::new(at("authenticator"), authenticator.as_str()));
            // Every number is resolved, its default applied in topology, so
            // each is the value in force.
            out.push(Fact::new(at("hold-ms"), hold_ms.to_string()));
            out.push(Fact::new(at("max-hold-ms"), max_hold_ms.to_string()));
            out.push(Fact::new(at("max-body-bytes"), max_body_bytes.to_string()));
            out.push(Fact::new(at("absence-ms"), absence_ms.to_string()));
            out.push(Fact::new(at("mailbox"), mailbox.to_string()));
            // docs/adr/0109, D1 and D2: what a client may cost the server.
            out.push(Fact::new(at("max-clients"), max_clients.to_string()));
            out.push(Fact::new(
                at("max-response-bytes"),
                max_response_bytes.to_string(),
            ));
            push_edge(
                name,
                &[
                    ("address", rate.address),
                    ("client", rate.client),
                    ("failed-auth", rate.failed_auth),
                    ("new-names", rate.new_names),
                ],
                rate.max_tracked,
                trusted_proxies,
                out,
            );
            // docs/adr/0109, D9: what signs a response and what verifies it.
            // An absent one is not a default: it signs or verifies nothing.
            out.push(Fact::new(at("sign"), sign.as_deref().unwrap_or("(none)")));
            out.push(Fact::new(
                at("verify"),
                verify.as_deref().unwrap_or("(none)"),
            ));
            out.push(Fact::new(at("max-skew-ms"), max_skew_ms.to_string()));
            // docs/adr/0117, D4: the freshness step. An absent one is not a
            // default: no request is held to one.
            out.push(Fact::new(
                at("fresh-ms"),
                fresh_ms.map_or_else(|| "(none)".to_string(), |ms| ms.to_string()),
            ));
            // docs/adr/0109, D10: the receipt in force, and how long a durable
            // binding's outbox keeps an entry.
            out.push(Fact::new(
                at("receipt"),
                match receipt {
                    crate::mesh::deploy::ReceiptMode::Transport => "transport",
                    crate::mesh::deploy::ReceiptMode::Durable => "durable",
                },
            ));
            out.push(Fact::new(at("retain-ms"), retain_ms.to_string()));
            // docs/adr/0153, D4, D6 and D7: what a client holds of the machine's
            // blobs and how it carries them. An absent one is not a default: the
            // machine holds no blob, or takes none from a client.
            let uploads = blobs.and_then(|blobs| blobs.uploads);
            let said = |n: Option<String>| n.unwrap_or_else(|| "(none)".to_string());
            for (fact, value) in [
                ("blobs-grant-ms", blobs.map(|b| b.grant_ms.to_string())),
                (
                    "blobs-blob-timeout-ms",
                    blobs.map(|b| b.blob_timeout_ms.to_string()),
                ),
                (
                    "blobs-blob-streams",
                    blobs.map(|b| b.blob_streams.to_string()),
                ),
                (
                    "blobs-client-blobs",
                    uploads.map(|u| u.client_blobs.to_string()),
                ),
                (
                    "blobs-client-blob-bytes",
                    uploads.map(|u| u.client_blob_bytes.to_string()),
                ),
                ("blobs-new-blobs", uploads.map(|u| rate_text(u.new_blobs))),
            ] {
                out.push(Fact::new(at(fact), said(value)));
            }
        }
        // Nothing to settle: the binding names the peer and no more (the key
        // is derived from the two machine names, and the router endpoints
        // are the host's own client configuration), so the transport fact
        // above is the whole of it.
        TransportState::ZenohInbox => {}
        // docs/adr/0182, D6: the window in force, its default applied in
        // topology.
        TransportState::Store { window } => {
            out.push(Fact::new(at("window"), window.to_string()));
        }
        // docs/adr/0238, step 8: every key in force, its default applied in
        // `mesh::http_api`.
        TransportState::HttpApi {
            listen,
            path,
            max_body_bytes,
            answer_ms,
            rate,
            trusted_proxies,
        } => {
            out.push(Fact::new(at("listen"), listen));
            out.push(Fact::new(at("path"), path));
            out.push(Fact::new(at("max-body-bytes"), max_body_bytes.to_string()));
            out.push(Fact::new(at("answer-ms"), answer_ms.to_string()));
            // The two limiters of a client's name are no key of this binding,
            // whose client has none.
            push_edge(
                name,
                &[("address", rate.address), ("failed-auth", rate.failed_auth)],
                rate.max_tracked,
                trusted_proxies,
                out,
            );
        }
        TransportState::Unimplemented { transport_name } => {
            out.push(Fact::new(at("unimplemented"), transport_name));
        }
    }
}

/// A limiter as the deployment gives it: `none`, or what it lets through.
fn rate_text(rate: Option<HttpsRate>) -> String {
    rate.map_or_else(
        || "none".to_string(),
        |r| format!("{} ms, burst {}", r.interval_ms, r.burst),
    )
}

/// How fast a client may ask a server that accepts HTTP requests: each of its
/// `limiters`, how many keys each tracks, and the proxies that name a client's
/// address, under `name`.
fn push_edge(
    name: &str,
    limiters: &[(&str, Option<HttpsRate>)],
    max_tracked: u32,
    trusted_proxies: &[String],
    out: &mut Vec<Fact>,
) {
    for (limiter, rate) in limiters {
        out.push(Fact::new(
            format!("{name}.rate-{limiter}"),
            rate_text(*rate),
        ));
    }
    out.push(Fact::new(
        format!("{name}.rate-max-tracked"),
        max_tracked.to_string(),
    ));
    out.push(Fact::new(
        format!("{name}.trusted-proxies"),
        if trusted_proxies.is_empty() {
            "(none)".to_string()
        } else {
            trusted_proxies.join(", ")
        },
    ));
}

/// One resolved event pattern.
///
/// Destructured for `reply_event`, which carries
/// `skip_serializing_if`: an RPC request whose reply the resolver could
/// not infer would otherwise print nothing, and a reviewer cannot act
/// on an absence.
///
/// The wire value is also given its name.
/// [`EventPatternInfo::pattern_kind_value`] is what codegen needs and
/// is a number on the page;
/// [`crate::mesh::pattern::CommunicationPattern::from_wire`] is its
/// declared inverse, so the name is the type's own answer and not a
/// second opinion about what a 2 means.
fn push_event_pattern(name: &str, p: &EventPatternInfo, out: &mut Vec<Fact>) {
    // ⚠ No `..`.
    let EventPatternInfo {
        event,
        pattern_kind_value,
        reply_event,
    } = p;
    out.push(Fact::new(format!("{name}.event"), event));
    let named = CommunicationPattern::from_wire(*pattern_kind_value)
        .map(|p| p.prefix_str().to_string())
        .unwrap_or_else(|| format!("(unnamed wire value {pattern_kind_value})"));
    out.push(Fact::new(format!("{name}.pattern"), named));
    match reply_event {
        Some(e) => out.push(Fact::new(format!("{name}.reply"), e)),
        None => out.push(Fact::new(format!("{name}.reply"), "(none)")),
    }
}

/// The authentication the deployment requires of this peer.
///
/// ⚠ No `..`. Two of its three fields carry `skip_serializing_if`, and
/// this is the one place in the whole surface where a vanished field is
/// a security statement: a `zenoh_keyexpr` binding with `required: true` and no
/// pinned fingerprint on the page reads exactly like one whose
/// fingerprint the reviewer simply was not shown.
///
/// ⚠⚠ This type was NOT found by reading the sources by hand. Three
/// hand measurements said `deploy.rs` carried no skips at all, each
/// wrong for its own reason, and
/// `nothing_the_builder_leaves_to_serde_can_skip_a_field` found it in
/// one run. The gate is the instrument; the reading was not.
fn push_auth(name: &str, a: &crate::mesh::deploy::AuthPolicyConfig, out: &mut Vec<Fact>) {
    let crate::mesh::deploy::AuthPolicyConfig {
        required,
        peer_fingerprint,
        sd_denied_classifies_as_unauthorized,
    } = a;
    out.push(Fact::new(format!("{name}.required"), required.to_string()));
    push_optional_scalar(
        &format!("{name}.peer-fingerprint"),
        peer_fingerprint.as_ref(),
        out,
    );
    push_optional_scalar(
        &format!("{name}.sd-denied-is-unauthorized"),
        sd_denied_classifies_as_unauthorized.as_ref(),
        out,
    );
}

/// A scalar the deployment may or may not have settled.
fn push_optional_scalar<T: std::fmt::Display>(name: &str, value: Option<&T>, out: &mut Vec<Fact>) {
    match value {
        Some(v) => out.push(Fact::new(name, v.to_string())),
        None => out.push(Fact::new(name, "(default)")),
    }
}

/// Every scalar of one nested value, under `name`.
fn push_nested<T: serde::Serialize>(name: &str, value: &T, out: &mut Vec<Fact>) {
    match serde_json::to_value(value) {
        Ok(v) => flatten(name, &v, out),
        // Unreachable for these owned types; said rather than skipped,
        // because a review surface that drops a field silently is the
        // failure this whole module exists to prevent.
        Err(e) => out.push(Fact::new(name, format!("(unreadable: {e})"))),
    }
}

/// A list of strings, or the fact that it is empty.
fn push_list(name: &str, items: &[String], out: &mut Vec<Fact>) {
    if items.is_empty() {
        out.push(Fact::new(name, "(none)"));
        return;
    }
    for (i, item) in items.iter().enumerate() {
        out.push(Fact::new(format!("{name}.{i}"), item));
    }
}

/// A list of nested values, or the fact that it is empty.
fn push_nested_list<T: serde::Serialize>(name: &str, items: &[T], out: &mut Vec<Fact>) {
    if items.is_empty() {
        out.push(Fact::new(name, "(none)"));
        return;
    }
    for (i, item) in items.iter().enumerate() {
        push_nested(&format!("{name}.{i}"), item, out);
    }
}

/// A value the deployment may or may not have settled.
///
/// The absent case is a fact, not a silence: `(none)` is what tells a
/// reviewer that the deployment was asked and said no.
fn push_optional<T: serde::Serialize>(name: &str, value: Option<&T>, out: &mut Vec<Fact>) {
    match value {
        Some(v) => push_nested(name, v, out),
        None => out.push(Fact::new(name, "(none)")),
    }
}

/// Every scalar in `value`, named by its path.
///
/// `retry.max_attempts`, `responders.0`. A path rather than a leaf name
/// because two nested structures can carry the same leaf, and a
/// reviewer reading `max_attempts` twice cannot tell which is which.
fn flatten(path: &str, value: &serde_json::Value, out: &mut Vec<Fact>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                flatten(&join(path, k), v, out);
            }
        }
        serde_json::Value::Array(items) => {
            // An empty array is written as a fact rather than skipped:
            // "no responders" and "the field is gone" are different
            // answers, and only one of them means the deployment said
            // something.
            if items.is_empty() {
                out.push(Fact::new(path, "(none)"));
            }
            for (i, v) in items.iter().enumerate() {
                flatten(&join(path, &i.to_string()), v, out);
            }
        }
        serde_json::Value::Null => out.push(Fact::new(path, "(none)")),
        serde_json::Value::String(s) => out.push(Fact::new(path, s)),
        other => out.push(Fact::new(path, other.to_string())),
    }
}

fn join(path: &str, part: &str) -> String {
    if path.is_empty() {
        part.to_string()
    } else {
        format!("{path}.{part}")
    }
}
