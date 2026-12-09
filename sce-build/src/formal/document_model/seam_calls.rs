// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The calls of seams in a document's model (docs/adr/0170, the amendment in
//! order step 8): the tables `Invokers` and `ServicesStart` and the operator
//! `Invoke` a document gives Appendix D beside `Guard` and `Execute`, and
//! `Services`, every state the seams it calls may be in, which its type
//! invariant holds `services` to (docs/adr/0156, D4).
//!
//! Each `<invoke type="sce:seam">` is a call of the operation it names, read
//! as the action of the seam's contract module ([`CallReader`]): its
//! arguments are computed as every `sce-static` expression is, each held to
//! its parameter's type, and a call takes any outcome the operation's
//! contract allows from the state the seam is in. The seam is the chart's
//! environment (Abadi and Lamport, "Conjoining specifications", TOPLAS 1995):
//! its preconditions are the chart's obligation (`kept`), and its
//! postconditions hold of an outcome under the part `SeamsKeepContracts`,
//! the seam's guarantee and a constant of the document's assumptions module,
//! which a run takes out to show what the chart's properties rest on. A
//! postcondition the call checks at run time holds of every outcome it
//! answers, and its breach is answered as the runtime answers it
//! (`error.seam.contract`).

use std::collections::BTreeMap;

use crate::filters::to_pascal_case;
use crate::forge::error::ForgeError;
use crate::forge::seam::Enumeration;
use crate::forge::seam_call::{SeamCallInvoke, CONTRACT_EVENT, RESULT_FIELD, TIMEOUT_EVENT};
use crate::model::{Invoke, Param};

use super::super::seam_model::{CallClause, CallContract, CallPlaces, CallReader};
use super::super::static_terms::{self, Computation, Printed, Printer};
use super::{
    case_text, event_tag, expression_refusal, fitted, is_tla_identifier, record_type, tla_string,
    Construct, Held, Role, Writer, NO_ORIGIN,
};

/// The part that the seams a document calls keep their contracts: each
/// outcome of a call keeps the operation's postconditions where the chart
/// kept its preconditions (docs/adr/0170, the amendment in order step 8,
/// item 3). A constant of the document's model where it calls a seam.
pub const SEAMS_KEEP_CONTRACTS: &str = "SeamsKeepContracts";

/// The type of `services` where no seam the document calls holds a state:
/// the function of no field (docs/adr/0170, the amendment in order step 8,
/// item 5).
pub(super) const NO_SERVICES: &str = "Str -> Int";

/// The tag of each outcome of a call: its result answered, a breach of a
/// postcondition it checks, and a result later than it is due.
const DONE: &str = "done";
const BREACH: &str = "contract";
const LATE: &str = "timeout";

/// A call of a seam the document makes: the state that makes it, its id, the
/// `<param>`s it writes and what it calls.
struct Site<'m> {
    state: &'m str,
    id: &'m str,
    params: &'m [Param],
    call: &'m SeamCallInvoke,
}

/// A seam the document calls, as its calls read it: its reader, the prefix
/// of the operators the reader defines, the type of its record in
/// `services` where it holds a state or the graph of a function of its
/// world, the parts of that record an outcome of a call leaves (`state`,
/// `world`) with the type of the record of them, and whether it holds the
/// graph of a function.
struct Called<'r> {
    reader: CallReader<'r>,
    prefix: String,
    record: Option<String>,
    parts: Vec<&'static str>,
    moves: Option<String>,
    memo: bool,
}

/// One call as its operators are written ([`call_text`]).
struct CallText<'a> {
    /// What each operator of the call is named after (`DocInvoke1`).
    base: &'a str,
    /// The comment that heads the call's operators.
    head: String,
    /// The alias of the seam's import, where it holds a state or the graph
    /// of a function.
    stateful: Option<&'a str>,
    /// The type of the record of the arguments, where the operation has a
    /// parameter, and the arguments: a value, or an answer of `Checked.tla`.
    args: Option<(String, Printed)>,
    /// The parts of the seam's record an outcome leaves (`state`, `world`),
    /// and the type and the set of the record of them, where it has one.
    parts: &'a [&'static str],
    after: Option<(String, String)>,
    /// Whether the seam holds the graph of a function of its world, which an
    /// outcome's applications of it extend.
    memo: bool,
    /// The type of the result.
    result_type: String,
    contract: CallContract,
    /// Each tag of an outcome of the call, with the event it answers on the
    /// external queue, none where the machine declares no such event.
    tags: Vec<(&'static str, Option<String>)>,
    /// The event a breach of a precondition the call checks answers.
    breach: Option<String>,
    /// What a computation of an argument that fails raises.
    errors: String,
}

impl<'m> Writer<'m> {
    /// The calls of seams the document makes, in document order: each
    /// `<invoke type="sce:seam">` of each state of the tables' order.
    fn seam_sites(&self) -> Vec<Site<'m>> {
        let model = self.model;
        let mut sites = Vec::new();
        for id in &self.values.order {
            let Some((state, held)) = model.states.get_key_value(id) else {
                continue;
            };
            for invoke in &held.invokes {
                if let Invoke::Unsupported(info) = invoke {
                    if let Some(call) = info.seam_call.as_deref() {
                        sites.push(Site {
                            state: state.as_str(),
                            id: info.base.invoke_id.as_str(),
                            params: &info.base.params,
                            call,
                        });
                    }
                }
            }
        }
        sites
    }

    /// The tables `Invokers`, `ServicesStart` and `Services` and the
    /// operator `Invoke`, each named after `prefix`, typed where the
    /// module's role writes types, with what they read: the definitions the
    /// translations of the seams' contracts read, and each call's operators.
    /// The constants they read are the assumptions module's: the tables note
    /// whether the calls explore integers (`seam_integers`).
    /// The type of `services` is kept for the module's aliases. A document
    /// that calls no seam, and an observer, which invokes nothing
    /// ([`Self::whole_document`]), give the forms of no call.
    pub(super) fn seam_calls(&mut self, prefix: &str) -> String {
        let typed = self.role == Role::Machine;
        let sites = if typed { self.seam_sites() } else { Vec::new() };
        if sites.is_empty() {
            let mut text = String::from("\\* The document calls no seam.\n");
            text.push_str(&definition(
                typed,
                "Set(Str)",
                &format!("{prefix}Invokers"),
                &self.invokers_set(&[]),
            ));
            text.push_str(&definition(
                typed,
                "Set($services)",
                &format!("{prefix}ServicesStart"),
                "{[v \\in {} |-> 0]}",
            ));
            text.push_str(&definition(
                typed,
                "Set($services)",
                &format!("{prefix}Services"),
                "{[v \\in {} |-> 0]}",
            ));
            // docs/adr/0214, the amendment of 2026-12-09, S20: a state that
            // starts a child the model composes answers nothing of its own;
            // the composition starts the child.
            let answers = if self.children.is_empty() {
                "{}"
            } else {
                "{NoAnswer(sv)}"
            };
            text.push_str(&definition(
                typed,
                "(Str, $data, $event, $fconf, $services) => Set($fanswer)",
                &format!("{prefix}Invoke(state, data, event, conf, sv)"),
                answers,
            ));
            return text;
        }
        let model = self.model;
        // The enumerations of each seam called, by the aliases the seam reads
        // them by, which its reader borrows.
        let mut vocabularies: BTreeMap<&'m str, BTreeMap<String, Enumeration>> = BTreeMap::new();
        for site in &sites {
            if let Some(imported) = model.imported_seams.get(&site.call.alias) {
                vocabularies
                    .entry(imported.alias.as_str())
                    .or_insert_with(|| {
                        imported
                            .enums
                            .iter()
                            .map(|(alias, held)| {
                                (alias.clone(), Enumeration::of(held.model.clone()))
                            })
                            .collect()
                    });
            }
        }
        let mut called: BTreeMap<&str, Called<'_>> = BTreeMap::new();
        for (alias, enums) in &vocabularies {
            let Some(imported) = model.imported_seams.get(*alias) else {
                continue;
            };
            let seam_prefix = format!("{prefix}Seam{}", to_pascal_case(alias.to_string()));
            match CallReader::new(&imported.seam, enums, &imported.records, &seam_prefix) {
                Ok(reader) => {
                    let memo = reader.has_functions();
                    let typed = if reader.has_state() || reader.has_world() || memo {
                        reader.record_type().and_then(|record| {
                            reader.move_type().map(|moves| (Some(record), moves))
                        })
                    } else {
                        Ok((None, None))
                    };
                    let (record, moves) = match typed {
                        Ok(typed) => typed,
                        Err(why) => {
                            self.refuse(
                                format!("the seam `{alias}`"),
                                Construct::SeamCall(why.to_string()),
                            );
                            continue;
                        }
                    };
                    let parts = [("state", reader.has_state()), ("world", reader.has_world())]
                        .into_iter()
                        .filter_map(|(part, held)| held.then_some(part))
                        .collect();
                    called.insert(
                        *alias,
                        Called {
                            reader,
                            prefix: seam_prefix,
                            record,
                            parts,
                            moves,
                            memo,
                        },
                    );
                }
                Err(why) => self.refuse(
                    format!("the seam `{alias}`"),
                    Construct::SeamCall(why.to_string()),
                ),
            }
        }
        let mut operators = String::new();
        let mut after_arms: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut invokers: Vec<String> = Vec::new();
        for (k, site) in sites.iter().enumerate() {
            let base = format!("{prefix}Invoke{}", k + 1);
            if let Some(text) = self.site_text(site, &base, &mut called) {
                operators.push_str(&text);
            }
            after_arms.entry(site.state).or_default().push(base);
            if !invokers.iter().any(|state| state == site.state) {
                invokers.push(site.state.to_string());
            }
        }

        let mut seams = String::new();
        let mut services = Vec::new();
        let mut starts = Vec::new();
        let mut every = Vec::new();
        for (alias, seam) in &mut called {
            seams.push_str(&format!(
                "\\* The seam `{}`, imported as `{alias}`: what its contract reads.\n",
                seam.reader.name()
            ));
            // Its states and the states it starts in are read first: what
            // they define is among the definitions written before them.
            let held = match &seam.record {
                Some(record) => match held_sets(&mut seam.reader, seam.memo) {
                    Ok((states, start, moves)) => Some((record.clone(), states, start, moves)),
                    Err(why) => {
                        self.refuse(
                            format!("the seam `{alias}`"),
                            Construct::SeamCall(why.to_string()),
                        );
                        continue;
                    }
                },
                None => None,
            };
            for (ty, written) in seam.reader.definitions() {
                seams.push_str(&format!("\\* @type: {ty};\n{written}\n\n"));
            }
            let Some((record, states, start, moves)) = held else {
                continue;
            };
            seams.push_str(&format!(
                "\\* Its states, and the states it starts in.\n\
                 \\* @type: Set({record});\n{prefix}States == {states}\n\n\
                 \\* @type: Set({record});\n{prefix}Starts == {start}\n\n",
                prefix = seam.prefix
            ));
            if let (Some(set), Some(ty)) = (moves, &seam.moves) {
                seams.push_str(&format!(
                    "\\* The records of its abstract state and its world state an outcome of a\n\
                     \\* call leaves, beside the graphs of its functions.\n\
                     \\* @type: Set({ty});\n{prefix}Moves == {set}\n\n",
                    prefix = seam.prefix
                ));
            }
            services.push(format!("{alias}: {record}"));
            starts.push(format!("{alias}: {}Starts", seam.prefix));
            every.push(format!("{alias}: {}States", seam.prefix));
        }
        // The constants the calls read, SeamsKeepContracts and the integers
        // they explore, are the assumptions module's (docs/adr/0156, D4).
        self.values.seam_integers = called.values().any(|seam| seam.reader.explores_integers());
        self.values.seam_bytes = called.values().any(|seam| seam.reader.explores_bytes());
        let mut text = seams;
        text.push_str(&operators);
        self.services = if services.is_empty() {
            NO_SERVICES.to_string()
        } else {
            format!("{{{}}}", services.join(", "))
        };
        let answers = "Set($fanswer)";
        let mut arms: Vec<(String, String)> = Vec::new();
        for state in &invokers {
            let mut chained = "acc".to_string();
            for base in after_arms.get(state.as_str()).into_iter().flatten() {
                chained = format!("{base}After({chained}, data, event, conf)");
            }
            arms.push((format!("state = {}", tla_string(state)), chained));
        }
        arms.push(("OTHER".to_string(), "acc".to_string()));
        text.push_str(
            "\\* The calls of the state `state`, in document order, each from the answers\n\
             \\* of the calls before it (AppendixD.tla's Invoked).\n",
        );
        text.push_str(&definition(
            typed,
            &format!("(Str, {answers}, $data, $event, $fconf) => {answers}"),
            &format!("{prefix}InvokeAfter(state, acc, data, event, conf)"),
            &case_text(&arms),
        ));
        text.push_str(&definition(
            typed,
            "Set(Str)",
            &format!("{prefix}Invokers"),
            &self.invokers_set(&invokers),
        ));
        let start = if starts.is_empty() {
            "{[v \\in {} |-> 0]}".to_string()
        } else {
            format!("[{}]", starts.join(", "))
        };
        text.push_str(&definition(
            typed,
            "Set($services)",
            &format!("{prefix}ServicesStart"),
            &start,
        ));
        let every = if every.is_empty() {
            "{[v \\in {} |-> 0]}".to_string()
        } else {
            format!("[{}]", every.join(", "))
        };
        text.push_str(
            "\\* Every state the seams the document calls may be in, which the type\n\
             \\* invariant holds services to.\n",
        );
        text.push_str(&definition(
            typed,
            "Set($services)",
            &format!("{prefix}Services"),
            &every,
        ));
        text.push_str(&definition(
            typed,
            &format!("(Str, $data, $event, $fconf, $services) => {answers}"),
            &format!("{prefix}Invoke(state, data, event, conf, sv)"),
            &format!("{prefix}InvokeAfter(state, {{NoAnswer(sv)}}, data, event, conf)"),
        ));
        self.values.invokers = invokers;
        text
    }

    /// The set `Invokers` holds: each state of `seams`, which call a seam,
    /// and each state that starts a child the model composes (docs/adr/0214,
    /// the amendment of 2026-12-09, S20), in the tables' order.
    fn invokers_set(&self, seams: &[String]) -> String {
        let quoted: Vec<String> = self
            .values
            .order
            .iter()
            .filter(|state| {
                seams.contains(state) || self.children.iter().any(|child| child.state == **state)
            })
            .map(|state| tla_string(state))
            .collect();
        format!("{{{}}}", quoted.join(", "))
    }

    /// The operators of the call `site`, each named after `base`, or none
    /// where a part of it is refused.
    fn site_text(
        &mut self,
        site: &Site<'m>,
        base: &str,
        called: &mut BTreeMap<&str, Called<'_>>,
    ) -> Option<String> {
        let model = self.model;
        let place = format!("the <invoke> `{}` of state `{}`", site.id, site.state);
        let call = site.call;
        let Some(seam) = called.get_mut(call.alias.as_str()) else {
            // The seam's own refusal names it.
            return None;
        };
        let scope = &model.imported_type_scope;
        let mut values: Vec<(String, Computation)> = Vec::with_capacity(call.params.len());
        let mut types: Vec<String> = Vec::with_capacity(call.params.len());
        let mut whole = true;
        for (name, ty) in &call.params {
            let Some(param) = site.params.iter().find(|param| param.name == *name) else {
                self.refuse(
                    place.as_str(),
                    Construct::SeamCall(format!("the parameter `{name}` is given no value")),
                );
                whole = false;
                continue;
            };
            let Some(held) = modelled(static_terms::held(ty, scope)) else {
                self.refuse(
                    place.as_str(),
                    Construct::SeamCall(format!(
                        "the parameter `{name}` is of a type the model holds no value of"
                    )),
                );
                whole = false;
                continue;
            };
            let text = if param.expr.trim().is_empty() {
                param.location.as_str()
            } else {
                param.expr.as_str()
            };
            let Some(got) = self.computed(&place, text, None, held.inferred()) else {
                whole = false;
                continue;
            };
            match fitted(&held, &got) {
                Some(value) => {
                    types.push(format!("{name}: {}", held.snowcat()));
                    values.push((name.clone(), value));
                }
                None => {
                    self.refuse(
                        place.as_str(),
                        expression_refusal(
                            text,
                            format!(
                                "gives the parameter `{name}` a value that is no {}",
                                held.word()
                            ),
                        ),
                    );
                    whole = false;
                }
            }
        }
        // A result is a value the model holds, or the record of the fields of
        // the record the operation answers, which the completion carries one
        // by one (docs/adr/0170, the amendment of 2026-12-07).
        let result_type = match &call.result_type {
            Some(ty) => modelled(static_terms::held(ty, scope)).map(|held| held.snowcat()),
            None if !call.result_fields.is_empty() => call
                .result_fields
                .iter()
                .map(|(name, ty)| {
                    modelled(static_terms::held(ty, scope))
                        .filter(|_| is_tla_identifier(name))
                        .map(|held| (name.clone(), held))
                })
                .collect::<Option<Vec<_>>>()
                .map(|fields| record_type(&fields)),
            None => None,
        };
        let Some(result_type) = result_type else {
            self.refuse(
                place.as_str(),
                Construct::SeamCall("its result is of a type the model holds no value of".into()),
            );
            return None;
        };
        let done_event = format!("done.invoke.{}", site.id);
        // The fields the completion carries: `result`, or each field of the
        // record the operation answers, which is then the completion's data.
        let mut carries: Vec<&str> = match call.result_type {
            Some(_) => vec![RESULT_FIELD],
            None => call
                .result_fields
                .iter()
                .map(|(name, _)| name.as_str())
                .collect(),
        };
        carries.sort_unstable();
        let done = if model.events.contains(&done_event) {
            let carried = self
                .statics
                .as_ref()
                .and_then(|statics| statics.payloads.get(&done_event))
                .and_then(Option::as_ref)
                .is_some_and(|fields| {
                    let mut named: Vec<&str> =
                        fields.iter().map(|(field, _)| field.as_str()).collect();
                    named.sort_unstable();
                    named == carries
                });
            if !carried {
                self.refuse(
                    place.as_str(),
                    Construct::SeamCall(format!(
                        "its completion `{done_event}` carries no record of its result the \
                         model holds"
                    )),
                );
                return None;
            }
            self.named_event(&place, &done_event);
            let data = match call.result_type {
                Some(_) => format!("[{RESULT_FIELD} |-> o.result]"),
                None => "o.result".to_string(),
            };
            // docs/adr/0214, the amendment of 2026-12-09, S14: an answer of
            // the platform's carries no origin.
            Some(format!(
                "Variant({}, {})",
                tla_string(&event_tag(&done_event)),
                self.carriage.value(&data, NO_ORIGIN)
            ))
        } else {
            None
        };
        let contract_event = self.declared_event(&place, CONTRACT_EVENT);
        if !whole {
            return None;
        }
        let args = if values.is_empty() {
            None
        } else {
            let printed: Vec<Printed> = values
                .iter()
                .map(|(_, value)| self.print(value, "data"))
                .collect();
            let names: Vec<&String> = values.iter().map(|(name, _)| name).collect();
            let record = Printer::new(&self.prefix, &mut self.fresh).sequence(printed, |written| {
                let fields: Vec<String> = names
                    .iter()
                    .zip(written)
                    .map(|(name, value)| format!("{name} |-> {value}"))
                    .collect();
                Printed::value(format!("[{}]", fields.join(", ")))
            });
            Some((format!("{{{}}}", types.join(", ")), record))
        };
        let before = format!("sv.{}", call.alias);
        let places = CallPlaces {
            args: "p",
            before: &before,
            after: "o.after",
            result: "o.result",
            applied: "o.applied",
        };
        let contract = match seam.reader.call(&call.operation, places) {
            Ok(contract) => contract,
            Err(why) => {
                self.refuse(place.as_str(), Construct::SeamCall(why.to_string()));
                return None;
            }
        };
        let mut tags = vec![(DONE, done)];
        if contract.ensures.iter().any(|clause| clause.checked) {
            tags.push((BREACH, contract_event.clone()));
        }
        if call.within_us.is_some() {
            tags.push((LATE, self.declared_event(&place, TIMEOUT_EVENT)));
        }
        let errors = self.errors();
        let stateful = seam.record.as_ref().map(|_| call.alias.as_str());
        // An outcome leaves the abstract state and the world state: the
        // seam's states where it holds no graph of a function, and otherwise
        // the records of those parts alone, the graphs extended apart.
        let after = seam.moves.as_ref().map(|ty| {
            let set = if seam.memo { "Moves" } else { "States" };
            (ty.clone(), format!("{}{set}", seam.prefix))
        });
        Some(call_text(&CallText {
            base,
            head: format!(
                "\\* The call `{}` of `{}.{}` in the state `{}` (docs/adr/0170, the\n\
                 \\* amendment in order step 8, items 2 and 3): every outcome of the operation.\n",
                site.id, call.alias, call.operation, site.state
            ),
            stateful,
            parts: &seam.parts,
            after,
            memo: seam.memo,
            args,
            result_type,
            contract,
            tags,
            breach: contract_event,
            errors,
        }))
    }

    /// The event `name` as the external queue holds it where the machine
    /// declares it, its name put among the names of the table; none where it
    /// does not, as the runtime drops an event the machine does not declare.
    fn declared_event(&mut self, place: &str, name: &str) -> Option<String> {
        if self.model.events.contains(name) {
            self.named_event(place, name);
            Some(self.carriage.event(name))
        } else {
            None
        }
    }
}

/// The kind a parameter or a result of a seam's call is of, where a call's
/// model holds a value of it: none for a type the model holds no form of, and
/// for a list, a map or a set, which no call of a seam explores a value of.
fn modelled(held: Result<Held, static_terms::Unheld>) -> Option<Held> {
    held.ok().filter(|held| held.collection().is_none())
}

/// The sets of the states of the seam `reader` reads and of the states it
/// starts in, and, where it holds the graph of a function of its world
/// (`memo`), of the records of its abstract state and world state an outcome
/// of a call leaves, none where it has neither.
fn held_sets(
    reader: &mut CallReader<'_>,
    memo: bool,
) -> Result<(String, String, Option<String>), ForgeError> {
    let states = reader.states()?;
    let start = reader.starts()?;
    let moves = if memo { reader.moves()? } else { None };
    Ok((states, start, moves))
}

/// `name` defined as `value` after its type where `typed` says so.
fn definition(typed: bool, ty: &str, name: &str, value: &str) -> String {
    let annotation = if typed {
        format!("\\* @type: {ty};\n")
    } else {
        String::new()
    };
    let space = if value.starts_with('\n') { "" } else { " " };
    format!("{annotation}{name} =={space}{value}\n\n")
}

/// `clauses`, each in parentheses, as one conjunction, `TRUE` of none.
fn conjunction<'c>(clauses: impl IntoIterator<Item = &'c str>) -> String {
    let parts: Vec<String> = clauses
        .into_iter()
        .map(|text| format!("({text})"))
        .collect();
    if parts.is_empty() {
        "TRUE".to_string()
    } else {
        parts.join(" /\\ ")
    }
}

/// The texts of `clauses` the call checks, where `checked` says so, or does
/// not.
fn checked_texts(clauses: &[CallClause], checked: bool) -> Vec<&str> {
    clauses
        .iter()
        .filter(|clause| clause.checked == checked)
        .map(|clause| clause.text.as_str())
        .collect()
}

/// An operator's body of the conjuncts `lines`: one on the definition's own
/// line, several each on a line of its own, `TRUE` of none.
fn conjuncts(lines: &[String]) -> String {
    match lines {
        [] => "TRUE".to_string(),
        [one] => one.clone(),
        many => many
            .iter()
            .map(|line| format!("\n    /\\ {line}"))
            .collect(),
    }
}

/// The operators of one call: its outcomes, the preconditions it does not
/// check and those it does, what an outcome keeps, the answer of an outcome,
/// the answers of the call from the answers of the calls before it, and the
/// call with its arguments computed.
fn call_text(call: &CallText<'_>) -> String {
    let base = call.base;
    let (p, p_type) = match &call.args {
        Some((ty, _)) => (", p", format!(", {ty}")),
        None => ("", String::new()),
    };
    let tags: Vec<String> = call.tags.iter().map(|(tag, _)| tla_string(tag)).collect();
    let mut outcome_fields = vec![
        "tag: Str".to_string(),
        format!("result: {}", call.result_type),
    ];
    let mut outcome_sets = vec![
        format!("tag: {{{}}}", tags.join(", ")),
        format!("result: {}", call.contract.results),
    ];
    if let Some((ty, set)) = &call.after {
        outcome_fields.push(format!("after: {ty}"));
        outcome_sets.push(format!("after: {set}"));
    }
    // The answer of each application of a function of the world the
    // postconditions make, chosen with the outcome.
    let applications = &call.contract.applications;
    if !applications.is_empty() {
        let typed: Vec<String> = applications
            .iter()
            .enumerate()
            .map(|(k, applied)| format!("a{}: {}", k + 1, applied.ty))
            .collect();
        let sets: Vec<String> = applications
            .iter()
            .enumerate()
            .map(|(k, applied)| format!("a{}: {}", k + 1, applied.domain))
            .collect();
        outcome_fields.push(format!("applied: {{{}}}", typed.join(", ")));
        outcome_sets.push(format!("applied: [{}]", sets.join(", ")));
    }
    let outcome = format!("{{{}}}", outcome_fields.join(", "));
    let mut text = call.head.clone();
    text.push_str(&definition(
        true,
        &format!("Set({outcome})"),
        &format!("{base}Outcomes"),
        &format!("[{}]", outcome_sets.join(", ")),
    ));

    let requires = &call.contract.requires;
    text.push_str("\\* Its preconditions the call does not check: the chart's obligation.\n");
    text.push_str(&definition(
        true,
        &format!("($services{p_type}) => Bool"),
        &format!("{base}Kept(sv{p})"),
        &conjunction(checked_texts(requires, false)),
    ));
    let checks = !checked_texts(requires, true).is_empty();
    if checks {
        text.push_str(
            "\\* Its preconditions the call checks, and refuses where one does not hold.\n",
        );
        text.push_str(&definition(
            true,
            &format!("($services{p_type}) => Bool"),
            &format!("{base}Checked(sv{p})"),
            &conjunction(checked_texts(requires, true)),
        ));
    }

    let ensures = &call.contract.ensures;
    let mut guaranteed: Vec<&str> = call.contract.frame.iter().map(String::as_str).collect();
    guaranteed.extend(ensures.iter().map(|clause| clause.text.as_str()));
    let mut ran = Vec::new();
    // A function of the world answers alike for equal arguments: an
    // application agrees with each answer the graph holds and with each other
    // application of the same function in the call, whether or not the seam
    // keeps its contracts.
    if let Some(alias) = call.stateful {
        for (k, applied) in applications.iter().enumerate() {
            ran.push(format!(
                "\\A q \\in sv.{alias}.functions.{} : q[1] = {} => q[2] = o.applied.a{}",
                applied.function,
                applied.args,
                k + 1
            ));
            for (j, other) in applications
                .iter()
                .enumerate()
                .skip(k + 1)
                .filter(|(_, other)| other.function == applied.function)
            {
                ran.push(format!(
                    "{} = {} => o.applied.a{} = o.applied.a{}",
                    applied.args,
                    other.args,
                    k + 1,
                    j + 1
                ));
            }
        }
    }
    if !guaranteed.is_empty() {
        ran.push(format!(
            "({SEAMS_KEEP_CONTRACTS} /\\ {base}Kept(sv{p})) => {}",
            conjunction(guaranteed)
        ));
    }
    let answered_checks = checked_texts(ensures, true);
    if !answered_checks.is_empty() {
        let held = conjunction(answered_checks);
        for (tag, _) in &call.tags {
            match *tag {
                DONE => ran.push(format!("o.tag = {} => {held}", tla_string(DONE))),
                BREACH => ran.push(format!("o.tag = {} => ~({held})", tla_string(BREACH))),
                _ => {}
            }
        }
    }
    text.push_str(
        "\\* An outcome the seam may give: within the frame each operation declares and\n\
         \\* keeping them under the seam's guarantee where the chart kept the\n\
         \\* preconditions; keeping those the call checks where it answers the result,\n\
         \\* and breaking one where it answers their breach.\n",
    );
    text.push_str(&definition(
        true,
        &format!("($services{p_type}, {outcome}) => Bool"),
        &format!("{base}Ran(sv{p}, o)"),
        &conjuncts(&ran),
    ));

    let event_of = |event: &Option<String>| match event {
        Some(event) => format!("<<{event}>>"),
        None => "<<>>".to_string(),
    };
    let extq = match call.tags.as_slice() {
        [(_, event)] => event_of(event),
        many => {
            let mut arms: Vec<String> = Vec::with_capacity(many.len());
            let last = many.len() - 1;
            for (at, (tag, event)) in many.iter().enumerate() {
                let test = if at == last {
                    "OTHER".to_string()
                } else {
                    format!("o.tag = {}", tla_string(tag))
                };
                arms.push(format!("{test} -> {}", event_of(event)));
            }
            format!("(CASE {})", arms.join("\n                  [] "))
        }
    };
    let services = match call.stateful {
        Some(alias) if !call.memo => format!("[sv EXCEPT !.{alias} = o.after]"),
        // The parts the outcome leaves, and each graph extended by the
        // answers of the applications of its function.
        Some(alias) => {
            let mut updates: Vec<String> = call
                .parts
                .iter()
                .map(|part| format!("!.{alias}.{part} = o.after.{part}"))
                .collect();
            let mut extended: Vec<&str> = Vec::new();
            for applied in applications {
                if extended.contains(&applied.function.as_str()) {
                    continue;
                }
                extended.push(&applied.function);
                let pairs: Vec<String> = applications
                    .iter()
                    .enumerate()
                    .filter(|(_, other)| other.function == applied.function)
                    .map(|(k, other)| format!("<<{}, o.applied.a{}>>", other.args, k + 1))
                    .collect();
                updates.push(format!(
                    "!.{alias}.functions.{} = @ \\cup {{{}}}",
                    applied.function,
                    pairs.join(", ")
                ));
            }
            if updates.is_empty() {
                "sv".to_string()
            } else {
                format!("[sv EXCEPT {}]", updates.join(", "))
            }
        }
        None => "sv".to_string(),
    };
    text.push_str(
        "\\* The answer of an outcome: its event on the external queue, as the runtime\n\
         \\* delivers it, and the seam in the state the outcome leaves it in.\n",
    );
    text.push_str(&definition(
        true,
        &format!("($services{p_type}, {outcome}) => $fanswer"),
        &format!("{base}Answer(sv{p}, o)"),
        &format!(
            "\n    [intq |-> <<>>,\n     extq |-> {extq},\n     services |-> {services},\n     \
             kept |-> {base}Kept(sv{p}),\n     cut |-> FALSE]"
        ),
    ));

    let checked = |of: &str| {
        if checks {
            format!("{base}Checked({of}.services{p}) /\\ ")
        } else {
            String::new()
        }
    };
    let mut called = format!(
        "\n    {{AnswerAfter(q[1], {base}Answer(q[1].services{p}, q[2])) :\n        \
         q \\in {{r \\in acc \\X {base}Outcomes : {}{base}Ran(r[1].services{p}, r[2])}}}}",
        checked("r[1]")
    );
    if checks {
        called.push_str(&format!(
            "\n    \\cup {{AnswerAfter(a, [intq |-> <<>>, extq |-> {}, services |-> a.services,\n                         \
             kept |-> FALSE, cut |-> FALSE]) :\n        \
             a \\in {{b \\in acc : ~{base}Checked(b.services{p})}}}}",
            event_of(&call.breach)
        ));
    }
    text.push_str(
        "\\* The answers of the call from the answers acc of the calls before it: an\n\
         \\* outcome of each, or the refusal of a precondition the call checks.\n",
    );
    text.push_str(&definition(
        true,
        &format!("(Set($fanswer){p_type}) => Set($fanswer)"),
        &format!("{base}Called(acc{p})"),
        &called,
    ));

    let body = match &call.args {
        None => format!("{base}Called(acc)"),
        Some((_, args)) if !args.answer => format!("{base}Called(acc, {})", args.text),
        Some((_, args)) => {
            let name = format!("{base}Args");
            format!(
                "\n    LET {name} == {}\n    \
                 IN  IF IsOk({name}) THEN {base}Called(acc, ValueOf({name}))\n        \
                 ELSE {{AnswerAfter(a, [intq |-> IF IsFail({name}) THEN {} ELSE <<>>,\n                                \
                 extq |-> <<>>, services |-> a.services, kept |-> TRUE,\n                                \
                 cut |-> IsBeyond({name})]) : a \\in acc}}",
                args.text, call.errors
            )
        }
    };
    text.push_str(
        "\\* The call with its arguments computed: one that fails raises its error\n\
         \\* and calls nothing.\n",
    );
    text.push_str(&definition(
        true,
        "(Set($fanswer), $data, $event, $fconf) => Set($fanswer)",
        &format!("{base}After(acc, data, event, conf)"),
        &body,
    ));
    text
}
