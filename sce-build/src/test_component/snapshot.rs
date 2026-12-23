// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A test component lowered for generation: the doors of
//! docs/SCE_TEST_PROFILE.md §12.3, written once for every backend that
//! generates a component.
//!
//! A component's machine is the statechart the backend's generator already
//! writes. What the profile changes is which transitions an event enables
//! (§7), and the lowering says it in the statechart's own terms:
//!
//! - every branch — receive, receive any, timeout and done — becomes a
//!   transition on the one event of the round's snapshot
//!   ([`super::SNAPSHOT_EVENT`]), in its place in the document, so the
//!   engine's `selectTransitions` tries the branches in the order of P3
//!   unchanged. What it matches on the snapshot and what taking
//!   it removes ride on the transition ([`SnapshotBranch`]); a backend writes
//!   the match into the guard after the branch's `cond`, and the removal as
//!   the statement before its content;
//! - a send names the event of its template's record and carries the
//!   template's value ([`TemplateRef`]) to the test-port processor, which the
//!   runtime serves through the host processor door (docs/adr/0084);
//! - a PTC's `<invoke>` is run by the host invoker door: its start is P9's
//!   create, its cancel P9's kill;
//! - a `<sce:start-timer>` with neither a duration nor an expression of one
//!   takes its timer's.
//!
//! Eventless transitions stay as they are. Nothing here is a backend's
//! spelling: that is the target's ([`crate::forge::static_lowering`]).

use std::collections::{BTreeMap, BTreeSet};

use super::{
    TemplateUse, TestBranch, TestStatement, SNAPSHOT_EVENT, TEST_COMPONENT_INVOKE_TYPE,
    TEST_PORT_PROCESSOR,
};
use crate::forge::error::GenerateError;
use crate::generator::Language;
use crate::model::{Action, SCXMLModel};

/// The prefix of the event a done branch names: `done.invoke.<id>`, `<id>`
/// the PTC its state invokes (docs/SCE_TEST_PROFILE.md §4.2).
const DONE_INVOKE_PREFIX: &str = "done.invoke.";

/// A template as a generated machine names it: where its unit is, the event
/// its record's messages travel under, and the component variables bound to
/// its formal parameters, in order (docs/SCE_TEST_PROFILE.md §11.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateRef {
    /// The alias the component imports the template under.
    pub alias: String,
    /// The name the template's generated unit is named by
    /// ([`super::TestTemplateUnit::unit`]).
    pub unit: String,
    /// The event name of the template's record.
    pub event: String,
    /// `sce:template-args`: the variables, in order.
    pub args: Vec<String>,
    /// The bound of the octets message type the template's value is a message
    /// of ([`super::TestTemplateUnit::octets`]); `None` for a template over a
    /// record.
    pub octets: Option<u32>,
}

/// What a branch of a test component matches on the round's snapshot, and so
/// what taking it removes (docs/SCE_TEST_PROFILE.md §4.2, §4.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotBranch {
    /// `sce:receive`: the snapshot saw a message at the head of `port`, of
    /// the template's record and matching it; with no template, any message.
    /// Taking it removes the head of the port's queue.
    Receive {
        port: String,
        template: Option<TemplateRef>,
    },
    /// `sce:timeout`: the snapshot saw `timer` timed out. Taking it sets the
    /// timer idle.
    Timeout { timer: String },
    /// `event="done.invoke.<ptc>"`: the snapshot's `DONE` holds `ptc`. Taking
    /// it removes nothing (-4 §9.16).
    Done { ptc: String },
}

impl SnapshotBranch {
    /// The template a receive branch matches with, if it names one.
    pub fn template(&self) -> Option<&TemplateRef> {
        match self {
            Self::Receive { template, .. } => template.as_ref(),
            Self::Timeout { .. } | Self::Done { .. } => None,
        }
    }
}

/// `model`, a test component, lowered for generation on `language` through the
/// doors of docs/SCE_TEST_PROFILE.md §12.3 (see the module's text). A model of
/// any other statechart is returned as it is.
///
/// Refused by name where the component names a template whose unit or record
/// was not read, which happens only for a document read without the
/// directory its imports are written relative to; where it uses a template
/// whose type reaches a union on a backend that lowers none, which generates
/// no unit of that template (docs/adr/0092, section 7;
/// docs/SCE_TEST_PROFILE.md §11.9).
///
/// A module parameter needs nothing here: its variable is the statechart's,
/// declared with no initial value ([`crate::forge::static_lowering::StaticField::module_parameter`]),
/// and the component reads the suite's value into it before the machine
/// starts (§11.5, §12.3). That value is the suite's, so a backend that does not
/// generate the suite's tables yet ([`crate::forge::codegen_matrix::TEST_SUITE_BACKENDS`])
/// refuses a component that declares one by name: its component has no read
/// of the value, and none is made up in its place.
pub fn lower(model: &SCXMLModel, language: Language) -> Result<SCXMLModel, GenerateError> {
    let Some(profile) = &model.test_component else {
        return Ok(model.clone());
    };
    if let Some(parameter) = profile
        .module_parameters
        .first()
        .filter(|_| !crate::forge::codegen_matrix::TEST_SUITE_BACKENDS.contains(&language))
    {
        return Err(GenerateError::unsupported(format!(
            "test-component '{}': the module parameter '{parameter}' takes the value the suite \
             declares, which {language:?} reads into a component once it generates the tables \
             of a suite (docs/SCE_TEST_PROFILE.md §11.8, §12.6)",
            model.name
        )));
    }
    let mut lowered = model.clone();

    // §12.3: a send leaves through the test-port processor, and a PTC is run
    // by the test-component invoker, each served by the runtime as a host
    // serves the types it declares (docs/adr/0084). Declared only where the
    // component uses them, beside what the build declared already.
    let mut sends_a_message = false;
    crate::host_processor_analyzer::walk_model_actions(model, &mut |_, action| {
        sends_a_message |= action.action_type == "send" && action.test_template.is_some();
    });
    let mut send_types = model.host_processor_types.clone();
    if sends_a_message && !send_types.iter().any(|t| t == TEST_PORT_PROCESSOR) {
        send_types.push(TEST_PORT_PROCESSOR.to_string());
    }
    let mut invoke_types = model.host_invoker_types.clone();
    if !profile.invocations.is_empty()
        && !invoke_types.iter().any(|t| t == TEST_COMPONENT_INVOKE_TYPE)
    {
        invoke_types.push(TEST_COMPONENT_INVOKE_TYPE.to_string());
    }
    crate::host_processor_analyzer::declare_host_surfaces(&mut lowered, &send_types, &invoke_types)
        .map_err(|reserved| GenerateError::unsupported(reserved.to_string()))?;

    let lowers_union =
        crate::forge::codegen_matrix::TEST_PROFILE_UNION_BACKENDS.contains(&language);
    let lowers_codec_messages =
        crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS.contains(&language);
    let template_ref = |used: &TemplateUse, site: &str| -> Result<TemplateRef, GenerateError> {
        let Some(alias) = used.template.as_deref() else {
            return Err(GenerateError::unsupported(format!(
                "{site} of the test component '{}' names no template",
                model.name
            )));
        };
        let unread = |what: &str| {
            GenerateError::unsupported(format!(
                "{site} of the test component '{}' names the template '{alias}', whose {what} \
                 was not read: a test component is generated from its file, beside the \
                 documents it imports (docs/SCE_TEST_PROFILE.md §11.5)",
                model.name
            ))
        };
        let unit = model
            .test_templates
            .get(alias)
            .ok_or_else(|| unread("document"))?;
        if let Some(codec) = unit.codec.as_deref().filter(|_| !lowers_codec_messages) {
            return Err(GenerateError::unsupported(format!(
                "{site} of the test component '{}' names the template '{alias}', whose type is \
                 the record view of the codec '{codec}': a codec message type is not generated \
                 on {} yet (docs/adr/0102, section 1.1)",
                model.name,
                language.canonical_name()
            )));
        }
        if let Some(max) = unit.octets.filter(|_| !lowers_codec_messages) {
            return Err(GenerateError::unsupported(format!(
                "{site} of the test component '{}' names the template '{alias}', a message of \
                 the octets message type '{}': it is not generated on {} yet (docs/adr/0102, \
                 amendment of 2026-12-23)",
                model.name,
                crate::forge::model::octets_type_name(max),
                language.canonical_name()
            )));
        }
        if let Some(union) = unit.union.as_deref().filter(|_| !lowers_union) {
            return Err(GenerateError::unsupported(format!(
                "{site} of the test component '{}' names the template '{alias}', whose type \
                 reaches {}",
                model.name,
                crate::forge::value_type::union_unlowered(union)
            )));
        }
        let event = unit
            .event
            .clone()
            .ok_or_else(|| unread("record's event schema"))?;
        Ok(TemplateRef {
            alias: alias.to_string(),
            unit: unit.unit.clone(),
            event,
            args: used.args.clone(),
            octets: unit.octets,
        })
    };

    // A message of the octets message type is sent and not yet received: the
    // receive reads the octets the system adapter hands the run with no codec
    // (docs/adr/0102, amendment of 2026-12-23), which no backend generates.
    let receivable = |template: TemplateRef| match template.octets {
        Some(max) => Err(GenerateError::unsupported(format!(
            "a receive branch of the test component '{}' matches the template '{}', a message \
             of the octets message type '{}', whose receive is not generated on {} yet \
             (docs/adr/0102, amendment of 2026-12-23)",
            model.name,
            template.alias,
            crate::forge::model::octets_type_name(max),
            language.canonical_name()
        ))),
        None => Ok(template),
    };

    // P2, P3: each branch a transition on the snapshot event, in its place.
    let mut received: BTreeSet<String> = BTreeSet::new();
    for state in lowered.states.values_mut() {
        for transition in &mut state.transitions {
            let branch = match &transition.test_branch {
                Some(TestBranch {
                    receive: Some(port),
                    template,
                    ..
                }) => SnapshotBranch::Receive {
                    port: port.clone(),
                    template: if template.template.is_some() {
                        Some(receivable(template_ref(template, "a receive branch")?)?)
                    } else {
                        None
                    },
                },
                Some(TestBranch {
                    timeout: Some(timer),
                    ..
                }) => SnapshotBranch::Timeout {
                    timer: timer.clone(),
                },
                // A template with no port is refused where the document is
                // read (`test-profile/branch`), so none reaches here.
                Some(_) => {
                    return Err(GenerateError::unsupported(format!(
                        "a branch of the test component '{}' in the state '{}' names neither a \
                         port nor a timer (docs/SCE_TEST_PROFILE.md §4.2)",
                        model.name, state.id
                    )))
                }
                None => match transition.event.trim().strip_prefix(DONE_INVOKE_PREFIX) {
                    Some(ptc) => SnapshotBranch::Done {
                        ptc: ptc.to_string(),
                    },
                    // Eventless: taken as SCXML takes it.
                    None => continue,
                },
            };
            if let Some(template) = branch.template() {
                received.insert(template.event.clone());
            }
            transition.event = SNAPSHOT_EVENT.to_string();
            transition.matching_enum_values = vec![SNAPSHOT_EVENT.to_string()];
            transition.prefix_matching_events = vec![SNAPSHOT_EVENT.to_string()];
            transition.needs_string_matching = false;
            transition.matches_any_event = false;
            transition.snapshot_branch = Some(branch);
        }
    }

    // P6: a send carries its template's value under its record's event; P7: a
    // timer started with no duration runs for its own.
    let mut refused: Option<GenerateError> = None;
    crate::host_processor_analyzer::visit_actions_mut(&mut lowered, &mut |action| {
        if refused.is_some() {
            return;
        }
        if action.action_type == "send" {
            if let Some(used) = &action.test_template {
                match template_ref(used, "a <send>") {
                    Ok(message) => {
                        action.event = message.event.clone();
                        action.test_message = Some(message);
                    }
                    Err(why) => refused = Some(why),
                }
            }
        }
        if let Some(TestStatement::StartTimer {
            timer,
            duration,
            durationexpr,
        }) = &mut action.test_statement
        {
            if duration.is_none() && durationexpr.is_none() {
                *duration = profile
                    .timers
                    .iter()
                    .find(|declared| declared.id == *timer)
                    .and_then(|declared| declared.duration.clone());
            }
        }
    });
    if let Some(why) = refused {
        return Err(why);
    }

    // P13: a send whose template replaces octets of an argument runs where
    // the argument holds them, and is a dynamic error where it does not, as
    // TTCN-3's `replace` past the end of its value is (ES 201 873-1 Annex C).
    let mut next_ordinal = largest_if_ordinal(&lowered) + 1;
    for mut block in lowered.content_blocks_mut() {
        guard_replacements(block.actions(), &model.test_templates, &mut next_ordinal);
    }

    // The event the snapshot is delivered as, and the event of each message a
    // branch takes, which the payload channel of a machine that reads one is
    // keyed by.
    lowered.events.insert(SNAPSHOT_EVENT.to_string());
    lowered.events.extend(received);
    // P4 step 1: the statement taking a branch is the policy's take, which
    // runs before the microstep's exits and is no part of the branch's
    // content, so the machine's transition content is what the document wrote.
    Ok(lowered)
}

/// The largest [`crate::model::Action::if_ordinal`] of `model`, nested
/// blocks included: a check the lowering adds is numbered past it, as every
/// `<if>` of one machine is numbered apart.
fn largest_if_ordinal(model: &SCXMLModel) -> u32 {
    let mut largest = 0;
    crate::host_processor_analyzer::walk_model_actions(model, &mut |_, action| {
        if action.action_type == "if" {
            largest = largest.max(action.if_ordinal);
        }
    });
    largest
}

/// Each send of `actions`, nested ones included, whose template replaces
/// octets of an argument ([`super::TestTemplateUnit::least_octets`]), made
/// the `<if>` that sends it where every such argument holds the octets its
/// template replaces, and whose `<else>` is the dynamic error that ends the
/// run with `error` (P13). The send is checked when it runs, so the check
/// reads the arguments' values of that moment, as the template's value does.
fn guard_replacements(
    actions: &mut [Action],
    templates: &BTreeMap<String, super::TestTemplateUnit>,
    next_ordinal: &mut u32,
) {
    for action in actions {
        let check = action
            .test_template
            .as_ref()
            .filter(|_| action.action_type == "send")
            .and_then(|used| octets_check(used, templates));
        let Some((cond, why)) = check else {
            for block in action.nested_blocks_mut() {
                guard_replacements(block, templates, next_ordinal);
            }
            continue;
        };
        let send = std::mem::take(action);
        let location = send.source_location.clone();
        let mut guarded = Action::if_then(cond.clone(), vec![send]);
        guarded.if_ordinal = *next_ordinal;
        *next_ordinal += 1;
        guarded.source_location = location.clone();
        let statement = TestStatement::DynamicError { why };
        guarded.set_else(vec![Action {
            action_type: statement.action_type().to_string(),
            test_statement: Some(statement),
            source_location: location,
            ..Default::default()
        }]);
        *action = guarded;
    }
}

/// The condition under which a send of the template `used` names holds every
/// argument to the octets the template replaces of it, `len(<arg>) >= <n>`
/// for each, with the prose of the dynamic error where it does not; `None`
/// for a template that replaces nothing.
fn octets_check(
    used: &TemplateUse,
    templates: &BTreeMap<String, super::TestTemplateUnit>,
) -> Option<(String, String)> {
    let alias = used.template.as_deref()?;
    let unit = templates.get(alias)?;
    let checks: Vec<(String, String)> = unit
        .least_octets
        .iter()
        .filter_map(|(place, least)| {
            let arg = used.args.get(*place)?;
            Some((
                format!("len({arg}) >= {least}"),
                format!("'{arg}' holds fewer than the {least} octets"),
            ))
        })
        .collect();
    if checks.is_empty() {
        return None;
    }
    let cond = checks
        .iter()
        .map(|(cond, _)| cond.as_str())
        .collect::<Vec<_>>()
        .join(" && ");
    let short = checks
        .iter()
        .map(|(_, why)| why.as_str())
        .collect::<Vec<_>>()
        .join(", or ");
    Some((
        cond,
        format!(
            "the template '{alias}' replaces octets past the end of its value: {short} it replaces"
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BlockRole, State, Transition};
    use crate::test_component::{TestComponentProfile, TestInvocation, TestTimer};

    fn branch(receive: Option<&str>, timeout: Option<&str>, template: Option<&str>) -> Transition {
        Transition {
            target: "next".to_string(),
            test_branch: Some(TestBranch {
                receive: receive.map(str::to_string),
                timeout: timeout.map(str::to_string),
                template: TemplateUse {
                    template: template.map(str::to_string),
                    args: vec!["limit".to_string()],
                },
                value_redirect: None,
            }),
            ..Default::default()
        }
    }

    /// A component in one state with a receive, a receive any, a timeout, a
    /// done and an eventless transition, in that order, a send of a template
    /// and a timer started with no duration.
    fn component() -> SCXMLModel {
        let mut model = SCXMLModel {
            name: "tester".to_string(),
            initial: "waiting".to_string(),
            test_component: Some(TestComponentProfile {
                timers: vec![TestTimer {
                    id: "reply".to_string(),
                    duration: Some("2s".to_string()),
                    source_location: None,
                }],
                invocations: vec![TestInvocation {
                    state: "waiting".to_string(),
                    id: Some("helper".to_string()),
                    src: Some("helper.scxml".to_string()),
                    source_location: None,
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        model.test_templates.insert(
            "Done".to_string(),
            crate::test_component::TestTemplateUnit {
                unit: "job_done".to_string(),
                event: Some("job.done".to_string()),
                union: None,
                codec: None,
                ..Default::default()
            },
        );
        let done = Transition {
            event: "done.invoke.helper".to_string(),
            target: "next".to_string(),
            ..Default::default()
        };
        let eventless = Transition {
            target: "next".to_string(),
            ..Default::default()
        };
        // As the parser leaves it: a type no build serves until it is declared.
        let send = Action {
            action_type: "send".to_string(),
            send_type: TEST_PORT_PROCESSOR.to_string(),
            send_type_unsupported: true,
            target: "sut".to_string(),
            test_template: Some(TemplateUse {
                template: Some("Done".to_string()),
                args: vec!["limit".to_string()],
            }),
            ..Default::default()
        };
        let start = Action {
            action_type: "sce_start_timer".to_string(),
            test_statement: Some(TestStatement::StartTimer {
                timer: "reply".to_string(),
                duration: None,
                durationexpr: None,
            }),
            ..Default::default()
        };
        let waiting = State {
            id: "waiting".to_string(),
            transitions: vec![
                branch(Some("sut"), None, Some("Done")),
                branch(Some("sut"), None, None),
                branch(None, Some("reply"), None),
                done,
                eventless,
            ],
            on_entry_blocks: vec![vec![send, start]],
            ..Default::default()
        };
        model.states.insert("waiting".to_string(), waiting);
        model
    }

    /// docs/SCE_TEST_PROFILE.md §12.3: every branch is a transition on the
    /// snapshot event, in its place, carrying what it matches; an eventless
    /// transition stays eventless.
    #[test]
    fn every_branch_is_a_transition_on_the_snapshot_event_in_its_place() {
        let lowered = lower(&component(), Language::Cpp).expect("the component lowers");
        let transitions = &lowered.states["waiting"].transitions;
        for transition in &transitions[..4] {
            assert_eq!(transition.event, SNAPSHOT_EVENT);
            assert_eq!(transition.matching_enum_values, [SNAPSHOT_EVENT]);
        }
        assert_eq!(
            transitions[0].snapshot_branch,
            Some(SnapshotBranch::Receive {
                port: "sut".to_string(),
                template: Some(TemplateRef {
                    alias: "Done".to_string(),
                    unit: "job_done".to_string(),
                    event: "job.done".to_string(),
                    args: vec!["limit".to_string()],
                    octets: None,
                }),
            })
        );
        assert_eq!(
            transitions[1].snapshot_branch,
            Some(SnapshotBranch::Receive {
                port: "sut".to_string(),
                template: None,
            })
        );
        assert_eq!(
            transitions[2].snapshot_branch,
            Some(SnapshotBranch::Timeout {
                timer: "reply".to_string()
            })
        );
        assert_eq!(
            transitions[3].snapshot_branch,
            Some(SnapshotBranch::Done {
                ptc: "helper".to_string()
            })
        );
        assert_eq!(transitions[4].event, "");
        assert_eq!(transitions[4].snapshot_branch, None);
        assert!(lowered.events.contains(SNAPSHOT_EVENT));
        assert!(lowered.events.contains("job.done"));
        // P4 step 1: taking a branch is no part of its content, so a component
        // whose branches write none has no transition content.
        assert!(!lowered.has_transition_actions);
    }

    /// §12.3: a send names its template's record's event and carries the
    /// template; the doors it and the PTC go through are declared; a timer
    /// started with no duration runs for its own.
    #[test]
    fn a_send_carries_its_template_and_the_doors_are_declared() {
        let lowered = lower(&component(), Language::Cpp).expect("the component lowers");
        let entry = &lowered.states["waiting"].on_entry_blocks[0];
        assert_eq!(entry[0].event, "job.done");
        assert_eq!(
            entry[0].test_message.as_ref().map(|m| m.unit.as_str()),
            Some("job_done")
        );
        assert!(entry[0].send_type_host_served);
        assert_eq!(
            entry[1].test_statement,
            Some(TestStatement::StartTimer {
                timer: "reply".to_string(),
                duration: Some("2s".to_string()),
                durationexpr: None,
            })
        );
        assert_eq!(lowered.host_processor_types, [TEST_PORT_PROCESSOR]);
        assert!(lowered
            .host_invoker_types
            .iter()
            .any(|t| t == TEST_COMPONENT_INVOKE_TYPE));
    }

    /// The actions of the block of `action` that plays `role`.
    fn block(action: &Action, role: BlockRole) -> &[Action] {
        action
            .nested_blocks()
            .into_iter()
            .find(|block| block.role == role)
            .expect("an action lists every block it can nest")
            .actions
    }

    /// docs/SCE_TEST_PROFILE.md §11.4, §5.2 (P13): a send of a template that
    /// replaces octets of an argument becomes an `<if>` on that argument's
    /// length, its `<else>` the dynamic error, a send nested in a block
    /// included; a send of a template that replaces nothing stays as it is.
    /// Turns red if `guard_replacements` leaves the nested send bare, or
    /// `octets_check` measures an argument other than the replaced one.
    #[test]
    fn a_send_that_replaces_octets_is_guarded_by_its_arguments_length() {
        let send = |template: &str| Action {
            action_type: "send".to_string(),
            test_template: Some(TemplateUse {
                template: Some(template.to_string()),
                args: vec!["n".to_string(), "cookie".to_string()],
            }),
            ..Default::default()
        };
        let templates = BTreeMap::from([
            (
                "Echo".to_string(),
                crate::test_component::TestTemplateUnit {
                    least_octets: BTreeMap::from([(1, 2)]),
                    ..Default::default()
                },
            ),
            (
                "Plain".to_string(),
                crate::test_component::TestTemplateUnit::default(),
            ),
        ]);
        let mut nested = Action::if_then("ready", vec![send("Echo")]);
        nested.if_ordinal = 1;
        let mut actions = vec![send("Plain"), nested];
        let mut next_ordinal = 2;
        guard_replacements(&mut actions, &templates, &mut next_ordinal);
        assert_eq!(actions[0].action_type, "send");
        let guarded = &block(&actions[1], BlockRole::Then)[0];
        assert_eq!(guarded.action_type, "if");
        assert_eq!(guarded.cond, "len(cookie) >= 2");
        assert_eq!(guarded.if_ordinal, 2);
        assert_eq!(next_ordinal, 3);
        assert_eq!(block(guarded, BlockRole::Then)[0].action_type, "send");
        assert_eq!(
            block(guarded, BlockRole::Else)[0].test_statement,
            Some(TestStatement::DynamicError {
                why: "the template 'Echo' replaces octets past the end of its value: 'cookie' \
                      holds fewer than the 2 octets it replaces"
                    .to_string(),
            })
        );
    }

    /// A template whose unit was not read is refused by name, not sent as an
    /// event no record names.
    #[test]
    fn a_template_that_was_not_read_is_refused() {
        let mut model = component();
        model.test_templates.clear();
        let refused = lower(&model, Language::Cpp).expect_err("the template was not read");
        assert!(
            format!("{refused:?}").contains("names the template 'Done'"),
            "{refused:?}"
        );
    }

    /// docs/adr/0102, section 1.1: a template whose type is the record view of
    /// a codec is used where a backend generates a codec message type
    /// (`codegen_matrix::CODEC_MESSAGE_BACKENDS`), and refused by the codec's
    /// name on any other.
    #[test]
    fn a_template_of_a_codec_message_type_is_refused_where_none_is_generated() {
        let mut model = component();
        if let Some(unit) = model.test_templates.get_mut("Done") {
            unit.codec = Some("Frame".to_string());
        }
        for &language in Language::ALL {
            let lowered = lower(&model, language);
            if crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS.contains(&language) {
                let lowered = lowered
                    .unwrap_or_else(|why| panic!("{language:?} lowers a codec message: {why:?}"));
                let entry = &lowered.states["waiting"].on_entry_blocks[0];
                assert_eq!(
                    entry[0].test_message.as_ref().map(|m| m.unit.as_str()),
                    Some("job_done"),
                    "{language:?}"
                );
            } else {
                let refused = lowered.expect_err("a codec message type is refused");
                assert!(
                    format!("{refused:?}").contains("the record view of the codec 'Frame'"),
                    "{language:?}: {refused:?}"
                );
            }
        }
    }

    /// docs/adr/0102, amendment of 2026-12-23: a template of the octets message
    /// type is sent where a backend generates a codec message type, carrying
    /// its bound, and refused by its type's name on any other; its receive is
    /// refused on every backend.
    #[test]
    fn a_template_of_the_octets_message_type_is_sent_where_codec_messages_are_generated() {
        let mut model = component();
        if let Some(unit) = model.test_templates.get_mut("Done") {
            unit.octets = Some(8);
        }
        for &language in Language::ALL {
            let refused = lower(&model, language).expect_err("its receive is refused");
            assert!(
                format!("{refused:?}").contains("the octets message type 'octets_8'"),
                "{language:?}: {refused:?}"
            );
        }
        model
            .states
            .get_mut("waiting")
            .expect("the component has the state")
            .transitions
            .remove(0);
        for &language in Language::ALL {
            let lowered = lower(&model, language);
            if crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS.contains(&language) {
                let lowered =
                    lowered.unwrap_or_else(|why| panic!("{language:?} sends octets: {why:?}"));
                let entry = &lowered.states["waiting"].on_entry_blocks[0];
                assert_eq!(
                    entry[0].test_message.as_ref().and_then(|m| m.octets),
                    Some(8),
                    "{language:?}"
                );
            } else {
                let refused = lowered.expect_err("an octets message is refused");
                assert!(
                    format!("{refused:?}").contains("is not generated on"),
                    "{language:?}: {refused:?}"
                );
            }
        }
    }

    /// docs/adr/0092, section 7: a template whose type reaches a union is used
    /// only where a backend's test profile matches a union
    /// (`codegen_matrix::TEST_PROFILE_UNION_BACKENDS`), which generates its
    /// unit, and refused by the union's name on any other. Every backend
    /// matches one, so the send carries the template on each.
    #[test]
    fn a_template_that_reaches_a_union_is_refused_where_no_union_is_lowered() {
        let mut model = component();
        if let Some(unit) = model.test_templates.get_mut("Done") {
            unit.union = Some("Payment".to_string());
        }
        for &language in Language::ALL {
            let lowered = lower(&model, language);
            if crate::forge::codegen_matrix::TEST_PROFILE_UNION_BACKENDS.contains(&language) {
                let lowered =
                    lowered.unwrap_or_else(|why| panic!("{language:?} lowers a union: {why:?}"));
                let entry = &lowered.states["waiting"].on_entry_blocks[0];
                assert_eq!(
                    entry[0].test_message.as_ref().map(|m| m.unit.as_str()),
                    Some("job_done"),
                    "{language:?}"
                );
            } else {
                let refused = lowered.expect_err("a backend that lowers no union refuses it");
                assert!(
                    format!("{refused:?}").contains("union:Payment"),
                    "{language:?}: {refused:?}"
                );
            }
        }
    }

    /// §11.5, §12.3: a module parameter is a variable of the statechart, which
    /// the component reads the suite's value into; the lowering leaves the
    /// declaration as it is.
    #[test]
    fn a_component_that_declares_a_module_parameter_lowers_with_it() {
        let mut model = component();
        if let Some(profile) = model.test_component.as_mut() {
            profile.module_parameters.push("limit".to_string());
        }
        let lowered = lower(&model, Language::Cpp).expect("a module parameter lowers");
        assert_eq!(
            lowered
                .test_component
                .as_ref()
                .map(|profile| profile.module_parameters.clone()),
            Some(vec!["limit".to_string()])
        );
    }

    /// §11.8, §12.6: a backend that does not generate the suite's tables has no
    /// value for a module parameter, so it refuses a component that declares
    /// one by name, and lowers one that declares none; a backend that generates
    /// them, every backend now among them, lowers it.
    #[test]
    fn a_module_parameter_is_refused_where_the_suites_tables_are_not_generated() {
        let suites = crate::forge::codegen_matrix::TEST_SUITE_BACKENDS;
        for language in Language::ALL {
            assert!(suites.contains(language), "{language:?}");
        }
        let mut model = component();
        if let Some(profile) = model.test_component.as_mut() {
            profile.module_parameters.push("limit".to_string());
        }
        for &language in Language::ALL {
            assert!(lower(&component(), language).is_ok(), "{language:?}");
            let lowered = lower(&model, language);
            if suites.contains(&language) {
                assert!(lowered.is_ok(), "{language:?}: {lowered:?}");
                continue;
            }
            let refused = lowered.expect_err("no suite of this backend gives the value");
            assert!(
                format!("{refused:?}").contains("the module parameter 'limit' takes the value"),
                "{language:?}: {refused:?}"
            );
        }
    }
}
