// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a deployment says clients may subscribe to (docs/adr/0152, D1 and D9):
//! a machine entry's `subscribable:`, the values of its document that the
//! instances of open machines may subscribe to, each with its audience.
//!
//! ```yaml
//! machines:
//!   rooms:
//!     sessions: { key_from: data.room, idle_ms: 60000 }
//!     subscribable:
//!       - value: board          # a published variable, or a variable that holds a view
//!         audience: [phone]     # the open machines whose instances may subscribe
//!       - value: my_tasks
//!         audience: viewer      # a view with a viewer: each member is given its own value
//! ```
//!
//! A value no entry names is subscribed by no one. The deployment names
//! machines and never a client: a subscriber is an instance of an open machine
//! (docs/adr/0113), which the server knows only as it arrives. What the
//! deployment alone decides is judged where it is read ([`validate`]):
//!
//! * the list names a value, and each value once, by a name;
//! * an audience is `viewer`, on a machine bound to an open machine whose
//!   members would view it, or a list of open machines, each once, each joined
//!   to the machine by a binding of each side
//!   (`mesh/deploy-subscribable-audience-not-open` for one that is not open);
//! * the machine is a keyed pool (`sessions:`), whose sessions a durable session
//!   store keeps, and with them a value's changelog
//!   (`mesh/deploy-subscribable-not-durable`).
//!
//! No backend's Mesh core serves a subscription: a machine that publishes values,
//! and one whose instances may subscribe to them ([`role`]), are refused by name
//! when they are generated (`mesh/codegen-subscriptions-unsupported`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::mesh::deploy::{DeployConfig, MachineConfig};
use crate::mesh::error::{DeployError, SubscribableAt, SubscriptionRole};

/// The audience word for a view with a viewer.
const VIEWER: &str = "viewer";

/// One entry of a machine's `subscribable:` (docs/adr/0152, D1): a value of its
/// document, and who may subscribe to it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscribableConfig {
    /// The id of the variable of the machine's document the value is: a
    /// published variable (`sce:direction="out"`), or one that holds a view
    /// (docs/adr/0151, D9).
    pub value: String,
    /// Who may subscribe to it.
    pub audience: Audience,
}

/// Who may subscribe to a value (docs/adr/0152, D1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience {
    /// `audience: viewer`: any member of a binding of the machine, each given
    /// the value of a view with a viewer for itself. The view's filter is the
    /// authorization.
    Viewer,
    /// `audience: [<machine>, ...]`: the instances of the open machines listed,
    /// each given the same value.
    Machines(Vec<String>),
}

impl<'de> Deserialize<'de> for Audience {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reading;
        impl<'de> serde::de::Visitor<'de> for Reading {
            type Value = Audience;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(
                    "`viewer`, or a list of the open machines whose instances may subscribe",
                )
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Audience, E> {
                if text == VIEWER {
                    Ok(Audience::Viewer)
                } else {
                    Err(E::invalid_value(serde::de::Unexpected::Str(text), &self))
                }
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Audience, A::Error> {
                let mut machines = Vec::new();
                while let Some(machine) = seq.next_element::<String>()? {
                    machines.push(machine);
                }
                Ok(Audience::Machines(machines))
            }
        }
        deserializer.deserialize_any(Reading)
    }
}

/// Every machine of `cfg`, by its name, in name order.
fn by_name(cfg: &DeployConfig) -> BTreeMap<&str, &MachineConfig> {
    cfg.topology
        .values()
        .flat_map(|device| device.machines.iter())
        .map(|(name, machine)| (name.as_str(), machine))
        .collect()
}

/// Whether `a` and `b` are joined by a binding of each side: `a`, named
/// `a_name`, binds `b_name`, and `b` binds `a_name`. An instance subscribes on
/// the binding it dials, and the server answers on its own.
fn joined(a_name: &str, a: &MachineConfig, b_name: &str, b: &MachineConfig) -> bool {
    a.bindings.keys().any(|target| target.name() == b_name)
        && b.bindings.keys().any(|target| target.name() == a_name)
}

/// The machines whose instances may subscribe to `entry`, a value of
/// `publisher`, in name order: those its audience lists, or for `viewer`
/// every open machine joined to `publisher` ([`joined`]), whose members view it.
fn audience_of<'a>(
    machines: &BTreeMap<&'a str, &'a MachineConfig>,
    publisher: &str,
    entry: &'a SubscribableConfig,
) -> Vec<&'a str> {
    match &entry.audience {
        Audience::Machines(listed) => {
            let named: BTreeSet<&str> = listed.iter().map(String::as_str).collect();
            named.into_iter().collect()
        }
        Audience::Viewer => {
            let Some(&own) = machines.get(publisher) else {
                return Vec::new();
            };
            machines
                .iter()
                .filter(|&(&name, &other)| other.is_open() && joined(publisher, own, name, other))
                .map(|(&name, _)| name)
                .collect()
        }
    }
}

/// What `machine` is to the subscriptions of `cfg` (docs/adr/0152, D1): it
/// publishes values (`subscribable:`), or its instances may subscribe to a value
/// of the first machine, in name order, whose audience admits it; `None` for a
/// machine that is neither. What a backend that serves no subscription refuses
/// it for ([`crate::mesh::codegen::refuse_subscriptions`]).
pub fn role(cfg: &DeployConfig, machine: &str) -> Option<SubscriptionRole> {
    let machines = by_name(cfg);
    let own = machines.get(machine)?;
    if own
        .subscribable
        .as_ref()
        .is_some_and(|entries| !entries.is_empty())
    {
        return Some(SubscriptionRole::Publishes);
    }
    machines
        .iter()
        .find(|&(&publisher, &candidate)| {
            candidate
                .subscribable
                .iter()
                .flatten()
                .any(|entry| audience_of(&machines, publisher, entry).contains(&machine))
        })
        .map(|(&publisher, _)| SubscriptionRole::Subscribes {
            publisher: publisher.to_string(),
        })
}

/// Refuse what a deployment's `subscribable:` says that cannot be kept
/// (docs/adr/0152, D1 and D9), as the module's documentation lists it. Walks
/// machines in name order, and a machine's entries in the order written, so
/// the refusal reported first is the same on every run.
pub fn validate(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines = by_name(cfg);
    for (&name, &machine) in &machines {
        let Some(entries) = &machine.subscribable else {
            continue;
        };
        let invalid = |at: SubscribableAt, reason: &str| DeployError::InvalidSubscribable {
            machine: name.to_string(),
            at,
            reason: reason.to_string(),
        };
        if entries.is_empty() {
            return Err(invalid(
                SubscribableAt::List,
                "it lists no value, and a value no entry names is subscribed by no one: list \
                 one, or remove the key",
            ));
        }
        // D9: a value's changelog is written by the write that keeps its
        // session's checkpoint, which only a keyed pool's store makes.
        if machine.sessions.is_none() {
            return Err(DeployError::SubscribableNotDurable {
                machine: name.to_string(),
            });
        }
        let mut values: BTreeSet<&str> = BTreeSet::new();
        for entry in entries {
            let value = entry.value.as_str();
            if value.is_empty() {
                return Err(invalid(
                    SubscribableAt::Entry {
                        value: String::new(),
                    },
                    "the entry names no value: `value` is the id of a variable of the \
                     machine's document",
                ));
            }
            if !values.insert(value) {
                return Err(invalid(
                    SubscribableAt::Entry {
                        value: value.to_string(),
                    },
                    "the value is listed twice, and a value has one audience",
                ));
            }
            let field = || SubscribableAt::Field {
                value: value.to_string(),
                field: "audience",
            };
            let listed = match &entry.audience {
                Audience::Viewer => {
                    if audience_of(&machines, name, entry).is_empty() {
                        return Err(invalid(
                            field(),
                            "the audience is `viewer`, any member of a binding of the machine, \
                             and the machine is bound to no open machine (`instances: open`) \
                             whose instances would be its members",
                        ));
                    }
                    continue;
                }
                Audience::Machines(listed) => listed,
            };
            if listed.is_empty() {
                return Err(invalid(
                    field(),
                    "the audience names no machine, so no instance may subscribe: name the open \
                     machines whose instances may, or remove the entry",
                ));
            }
            let mut named: BTreeSet<&str> = BTreeSet::new();
            for member in listed {
                let at = || SubscribableAt::Audience {
                    value: value.to_string(),
                    machine: member.clone(),
                };
                if !named.insert(member.as_str()) {
                    return Err(invalid(at(), "the audience names the machine twice"));
                }
                let Some(&other) = machines.get(member.as_str()) else {
                    return Err(invalid(
                        at(),
                        "the deployment declares no machine of that name",
                    ));
                };
                if !other.is_open() {
                    return Err(DeployError::SubscribableAudienceNotOpen {
                        machine: name.to_string(),
                        value: value.to_string(),
                        audience: member.clone(),
                    });
                }
                if !joined(name, machine, member, other) {
                    return Err(invalid(
                        at(),
                        "no binding of each side joins the two machines: an instance \
                         subscribes on the binding it dials, and the server answers on its own",
                    ));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::Language;
    use crate::mesh::deploy::parse_deploy_str;

    /// The keyed pool `rooms`, the open machine `phone` bound to it both ways
    /// under the `key` authenticator, the machine `clock` that runs once and is
    /// bound to `rooms` both ways, and the open machine `tablet`, bound to
    /// nothing. `rooms_lines` follow `rooms`' `sessions:`.
    fn deployment(rooms_lines: &str) -> String {
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.room, idle_ms: 60000 }}
{rooms_lines}        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", authenticator: key, fresh_ms: 60000, sign: rooms-key }}
          "#clock": {{ transport: https, listen: "127.0.0.1:9444" }}
      clock:
        source: clock.scxml
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example" }}
  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }}
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example", authenticator: key, verify: rooms-trust }}
      tablet:
        source: tablet.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }}
"##
        )
    }

    /// `deployment` whose `rooms` lists `entries`, each a flow mapping.
    fn subscribing(entries: &[&str]) -> String {
        let mut lines = String::from("        subscribable:\n");
        for entry in entries {
            lines.push_str(&format!("          - {entry}\n"));
        }
        deployment(&lines)
    }

    /// docs/adr/0152, D1: each entry is read as written, an audience of
    /// machines as their list and `viewer` as the one word, and what each
    /// machine is to the subscriptions is answered by name: `rooms` publishes,
    /// `phone` may subscribe, `clock` and `tablet` are neither. Red if the key
    /// is not read, or a role is given to a machine no audience admits.
    #[test]
    fn a_machines_subscribable_values_are_read_with_their_audiences() {
        let cfg = parse_deploy_str(&subscribing(&[
            "{ value: board, audience: [phone] }",
            "{ value: my_tasks, audience: viewer }",
        ]))
        .expect("a deployment that lists two values");
        let entries = cfg.topology["cloud"].machines["rooms"]
            .subscribable
            .clone()
            .expect("the key is written");
        assert_eq!(
            entries,
            vec![
                SubscribableConfig {
                    value: "board".to_string(),
                    audience: Audience::Machines(vec!["phone".to_string()]),
                },
                SubscribableConfig {
                    value: "my_tasks".to_string(),
                    audience: Audience::Viewer,
                },
            ]
        );
        assert_eq!(role(&cfg, "rooms"), Some(SubscriptionRole::Publishes));
        assert_eq!(
            role(&cfg, "phone"),
            Some(SubscriptionRole::Subscribes {
                publisher: "rooms".to_string()
            })
        );
        assert_eq!(role(&cfg, "clock"), None, "a machine that runs once");
        assert_eq!(
            role(&cfg, "tablet"),
            None,
            "an open machine bound to nothing"
        );
        assert_eq!(
            role(&cfg, "elsewhere"),
            None,
            "no machine of the deployment"
        );

        // `viewer` alone admits `phone`, the one open machine joined to `rooms`.
        let viewer = parse_deploy_str(&subscribing(&["{ value: my_tasks, audience: viewer }"]))
            .expect("a view with a viewer");
        assert_eq!(
            role(&viewer, "phone"),
            Some(SubscriptionRole::Subscribes {
                publisher: "rooms".to_string()
            })
        );
        assert_eq!(role(&viewer, "tablet"), None);

        let none = parse_deploy_str(&deployment("")).expect("no key");
        assert_eq!(none.topology["cloud"].machines["rooms"].subscribable, None);
        assert_eq!(role(&none, "rooms"), None);
        assert_eq!(role(&none, "phone"), None);
    }

    /// docs/adr/0152, D1: an audience is `viewer` or a list, and any other word
    /// is a value the reader does not take. Red if a word other than `viewer`
    /// is read as one.
    #[test]
    fn an_audience_is_viewer_or_a_list_of_machines() {
        for audience in ["viewers", "phone", "1", "{ machine: phone }"] {
            let yaml = subscribing(&[&format!("{{ value: board, audience: {audience} }}")]);
            assert!(
                matches!(parse_deploy_str(&yaml), Err(DeployError::Yaml { .. })),
                "`audience: {audience}`"
            );
        }
        let unknown_key = subscribing(&["{ value: board, audience: [phone], to: [phone] }"]);
        assert!(matches!(
            parse_deploy_str(&unknown_key),
            Err(DeployError::Yaml { .. })
        ));
    }

    /// docs/adr/0152, D1: what cannot be kept is refused as
    /// `mesh/deploy-invalid-subscribable`, where it stands. Red if any of them
    /// is taken.
    #[test]
    fn subscribable_values_that_cannot_be_kept_are_refused() {
        let refusal = |yaml: &str| match parse_deploy_str(yaml) {
            Err(DeployError::InvalidSubscribable {
                machine,
                at,
                reason,
            }) => {
                assert_eq!(machine, "rooms");
                (at, reason)
            }
            other => panic!("{yaml}: expected InvalidSubscribable, got {other:?}"),
        };
        let audience = |machine: &str| SubscribableAt::Audience {
            value: "board".to_string(),
            machine: machine.to_string(),
        };
        let field = SubscribableAt::Field {
            value: "board".to_string(),
            field: "audience",
        };
        for (entries, at, said) in [
            (
                vec![
                    "{ value: board, audience: [phone] }",
                    "{ value: board, audience: viewer }",
                ],
                SubscribableAt::Entry {
                    value: "board".to_string(),
                },
                "listed twice",
            ),
            (
                vec!["{ value: \"\", audience: [phone] }"],
                SubscribableAt::Entry {
                    value: String::new(),
                },
                "names no value",
            ),
            (
                vec!["{ value: board, audience: [] }"],
                field.clone(),
                "names no machine",
            ),
            (
                vec!["{ value: board, audience: [phone, phone] }"],
                audience("phone"),
                "names the machine twice",
            ),
            (
                vec!["{ value: board, audience: [watch] }"],
                audience("watch"),
                "declares no machine",
            ),
            (
                vec!["{ value: board, audience: [tablet] }"],
                audience("tablet"),
                "no binding of each side",
            ),
        ] {
            let (refused_at, reason) = refusal(&subscribing(&entries));
            assert_eq!(refused_at, at, "{entries:?}");
            assert!(reason.contains(said), "{entries:?}: {reason}");
        }
        let (at, reason) = refusal(&deployment("        subscribable: []\n"));
        assert_eq!(at, SubscribableAt::List);
        assert!(reason.contains("lists no value"), "{reason}");

        // `viewer` on a machine no open machine is joined to: `phone` dials
        // `rooms` and `rooms` names no binding of it.
        let unjoined = subscribing(&["{ value: board, audience: viewer }"]).replace(
            "          \"#phone\": { transport: https, listen: \"127.0.0.1:9443\", authenticator: key, fresh_ms: 60000, sign: rooms-key }\n",
            "",
        );
        let (at, reason) = refusal(&unjoined);
        assert_eq!(at, field);
        assert!(reason.contains("bound to no open machine"), "{reason}");

        // The refusal stands on the machine its audience names.
        let yaml = subscribing(&["{ value: board, audience: [tablet] }"]);
        let refused = parse_deploy_str(&yaml).expect_err("refused");
        let mark = refused.mark_in(&yaml).expect("a key of the deployment");
        let line = yaml
            .lines()
            .position(|line| line.contains("audience: [tablet]"))
            .expect("written");
        assert_eq!(usize::try_from(mark.line).expect("a line"), line + 1);
    }

    /// docs/adr/0152, D1: an audience names open machines, whose instances the
    /// server knows only as they arrive; a machine that runs once, the
    /// publisher itself among them, is refused by name. Red if one is taken.
    #[test]
    fn an_audience_names_open_machines_alone() {
        for machine in ["clock", "rooms"] {
            let yaml = subscribing(&[&format!("{{ value: board, audience: [{machine}] }}")]);
            match parse_deploy_str(&yaml) {
                Err(DeployError::SubscribableAudienceNotOpen {
                    machine: publisher,
                    value,
                    audience,
                }) => {
                    assert_eq!(publisher, "rooms");
                    assert_eq!(value, "board");
                    assert_eq!(audience, machine);
                }
                other => panic!("{machine}: expected SubscribableAudienceNotOpen, got {other:?}"),
            }
        }
    }

    /// docs/adr/0152, D9: a value is subscribable on a keyed pool alone, whose
    /// sessions a durable session store keeps with their changelogs. Red if a
    /// machine that is no keyed pool is taken.
    #[test]
    fn a_value_is_subscribable_on_a_keyed_pool_alone() {
        let yaml = subscribing(&["{ value: board, audience: [phone] }"]).replace(
            "        sessions: { key_from: data.room, idle_ms: 60000 }\n",
            "",
        );
        match parse_deploy_str(&yaml) {
            Err(DeployError::SubscribableNotDurable { machine }) => assert_eq!(machine, "rooms"),
            other => panic!("expected SubscribableNotDurable, got {other:?}"),
        }
    }

    /// docs/adr/0152, D9: no backend serves a subscription, so every backend
    /// refuses a machine that takes a role in one, by its name, and generates a
    /// machine that takes none. Red if a backend's arm admits one.
    #[test]
    fn every_backend_refuses_a_machine_that_takes_part_in_a_subscription() {
        for &language in Language::ALL {
            for role in [
                SubscriptionRole::Publishes,
                SubscriptionRole::Subscribes {
                    publisher: "rooms".to_string(),
                },
            ] {
                match crate::mesh::codegen::refuse_subscriptions(
                    "phone",
                    Some(role.clone()),
                    language,
                ) {
                    Err(crate::mesh::error::CodegenError::SubscriptionsUnsupported {
                        machine,
                        backend,
                        role: refused,
                    }) => {
                        assert_eq!(machine, "phone");
                        assert_eq!(backend, language.canonical_name());
                        assert_eq!(refused, role);
                    }
                    other => {
                        panic!("{language:?}: expected SubscriptionsUnsupported, got {other:?}")
                    }
                }
            }
            assert!(crate::mesh::codegen::refuse_subscriptions("phone", None, language).is_ok());
        }
    }
}
