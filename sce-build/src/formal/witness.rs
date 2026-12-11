// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The behaviour TLC printed of a run it accepts, written as the module in
//! which Apalache validates it (docs/adr/0156, D17 and its amendment of
//! 2026-12-06). This is the validation of a violation witness (Beyer, Dangl,
//! Dietsch, Heizmann and Stahlbauer, FSE 2015; Beyer et al., "Verification
//! witnesses", TOSEM 2022): one checker finds the behaviour, and another,
//! independent of it, decides that it is one.
//!
//! TLC's search finds a behaviour that is the whole run (a violation of
//! `TraceUnfinished`) and prints it, every variable at every state. Apalache
//! is not asked to find a behaviour of its own: a run states only what a
//! lane's trace port tells, so a search must construct every other part of
//! each state, and that search grows with the steps. It is asked whether
//! TLC's is one. The module holds every variable to the state TLC printed at
//! each place of the behaviour, the steps of the environment among them, and
//! takes the trace module's own `TraceInit` and `TraceNext` between them, and
//! the run leaves out at each step a transition that cannot be taken between
//! the two (`super::apalache::Disabled::Discarded`): every query is the step
//! relation evaluated at given states, under
//! Apalache's own semantics of the one text both checkers read (D12), and
//! the cost is linear in the length of the run.
//!
//! The states are the trace module's. TLC reads the module a run names, which
//! extends the flat module Apalache reads and declares no variable of its own
//! (D17), so each state TLC printed is a state of the module Apalache
//! reads, held to it as printed. A behaviour whose variables are not the
//! module's, or whose value is no value of a variable's type, is no witness,
//! and is refused, never written.

use std::collections::BTreeSet;

use super::behaviour::{Behaviour, State};
use super::snowcat::{self, Snowcat};
use super::tla_value;

/// The predicate a witness module starts from.
pub const INIT: &str = "WitnessInit";

/// The step a witness module takes.
pub const NEXT: &str = "WitnessNext";

/// The variable of a witness module that holds the place, from 1, of the
/// state of the behaviour the module is at.
const AT: &str = "witnessAt";

/// The definition of a witness module that holds the states of the behaviour.
const STATES: &str = "WitnessStates";

/// A variable of the module a behaviour is of: its name, its type as its
/// annotation writes it, and that type with each alias read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    pub written: String,
    pub ty: Snowcat,
}

/// Each variable `declaring` declares, the text of the trace module and of
/// the modules it extends, typed by its annotation, each alias read in
/// `aliases`, the text of every module the run reads; or why one cannot be:
/// a variable with no annotation, or a type that cannot be read.
pub fn variables(declaring: &str, aliases: &str) -> Result<Vec<Variable>, String> {
    snowcat::declared_variables(declaring)
        .into_iter()
        .map(|(name, written)| {
            let written = written.ok_or_else(|| {
                format!(
                    "the variable {name} has no type (`@type:`), so no value of it can be \
                     written for Apalache"
                )
            })?;
            let ty = snowcat::parse_type(&written)
                .and_then(|ty| snowcat::resolved(&ty, aliases))
                .map_err(|why| format!("the type of the variable {name} cannot be read: {why}"))?;
            Ok(Variable { name, written, ty })
        })
        .collect()
}

/// The names of `names`, for a refusal.
fn listed(names: &BTreeSet<&str>) -> String {
    names.iter().copied().collect::<Vec<&str>>().join(", ")
}

/// The state TLC printed at `place`, from 1, as a record of every variable
/// of `variables`, each value written as Apalache reads a value of its type;
/// or why it is none.
fn state_record(place: usize, state: &State, variables: &[Variable]) -> Result<String, String> {
    let printed: BTreeSet<&str> = state.variables.keys().map(String::as_str).collect();
    let declared: BTreeSet<&str> = variables.iter().map(|v| v.name.as_str()).collect();
    if printed != declared {
        return Err(format!(
            "TLC's state {place} holds the variables {}, and the module Apalache reads declares \
             {}: no state of the one is a state of the other",
            listed(&printed),
            listed(&declared)
        ));
    }
    let fields = variables
        .iter()
        .map(|variable| {
            let name = &variable.name;
            let text = &state.variables[name];
            let value = tla_value::parse_value(text).map_err(|why| {
                format!("TLC's state {place}: {name} = {text} is no value TLC prints: {why}")
            })?;
            let written = tla_value::apalache_text(&value, &variable.ty)
                .map_err(|why| format!("TLC's state {place}: {name}: {why}"))?;
            Ok(format!("{name} |-> {written}"))
        })
        .collect::<Result<Vec<String>, String>>()?;
    Ok(format!("[{}]", fields.join(", ")))
}

/// The witness module of `behaviour`, which TLC printed of the trace module
/// `trace_module`, whose variables are `variables`: its name and its text;
/// or why the behaviour is no witness the module can hold. It extends the
/// trace module, declares the place it is at (`witnessAt`), and holds every
/// variable to the state at that place: [`INIT`] is the first state and
/// `TraceInit`, and [`NEXT`] the state at the next place and `TraceNext`.
/// The trace module's predicates come first and the states after them: the
/// model's own equations are where Apalache finds each variable's assignment
/// (an `UNCHANGED` among them, which Apalache reads as one), so a state TLC
/// printed is checked against the values they assign, never assigned ahead of
/// them.
pub fn module(
    trace_module: &str,
    behaviour: &Behaviour,
    variables: &[Variable],
) -> Result<(String, String), String> {
    if behaviour.back_to.is_some() {
        return Err(
            "TLC's behaviour ends in a cycle, and a behaviour that is a run ends".to_string(),
        );
    }
    if behaviour.states.is_empty() {
        return Err("TLC's behaviour holds no state".to_string());
    }
    if variables.iter().any(|variable| variable.name == AT) {
        return Err(format!(
            "the module Apalache reads declares {AT}, the variable a witness module declares"
        ));
    }
    let states = behaviour
        .states
        .iter()
        .enumerate()
        .map(|(at, state)| state_record(at + 1, state, variables))
        .collect::<Result<Vec<String>, String>>()?;
    let row: Vec<String> = variables
        .iter()
        .map(|variable| format!("{}: {}", variable.name, variable.written))
        .collect();
    let first: Vec<String> = variables
        .iter()
        .map(|variable| format!("    /\\ {0} = {STATES}[1].{0}", variable.name))
        .collect();
    let next: Vec<String> = variables
        .iter()
        .map(|variable| format!("    /\\ {0}' = {STATES}[{AT} + 1].{0}", variable.name))
        .collect();
    let name = format!("{trace_module}Witness");
    let text = format!(
        r#"---- MODULE {name} ----
\* The behaviour TLC printed of a run, the whole run, as the states Apalache
\* holds the run to (docs/adr/0156, D17): written by sce-codegen formal traces
\* and not kept. Apalache decides that each step TLC took is a step of
\* TraceNext between the two states TLC printed, and chooses no state of its
\* own (the validation of a violation witness: Beyer, Dangl, Dietsch,
\* Heizmann and Stahlbauer, FSE 2015). A function is written by Apalache's
\* SetAsFun, so the module extends Apalache's module: the semantics reads no
\* module of Apalache's but Variants, and a witness is Apalache's to read.
EXTENDS {trace_module}, Apalache

VARIABLE
    \* the place, from 1, of the state of the behaviour the module is at
    \* @type: Int;
    {AT}

\* Each state TLC printed, in order, every variable of {trace_module}.
\* @type: Seq({{{row}}});
{STATES} == <<
    {states}
>>

\* The first state TLC printed, which TraceInit must allow.
{INIT} ==
    /\ {AT} = 1
    /\ TraceInit
{first}

\* The next state TLC printed, which TraceNext must reach from this one.
{NEXT} ==
    /\ {AT} < Len({STATES})
    /\ {AT}' = {AT} + 1
    /\ TraceNext
{next}
====
"#,
        row = row.join(", "),
        states = states.join(",\n    "),
        first = first.join("\n"),
        next = next.join("\n"),
    );
    Ok((name, text))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// The variables of a module: a number, and an event of the alias
    /// `$ev`, a tag of no data or one of a number.
    const MODULE: &str = "---- MODULE M ----\n\
                          (*\n  @typeAlias: ev = Go(UNIT) | Put(Int);\n*)\n\
                          VARIABLES\n    \\* @type: Int;\n    n,\n    \\* @type: $ev;\n    e\n====\n";

    /// A state of the module, each value as TLC prints it.
    fn state(n: &str, e: &str) -> State {
        State {
            action: None,
            variables: BTreeMap::from([
                ("n".to_string(), n.to_string()),
                ("e".to_string(), e.to_string()),
            ]),
        }
    }

    /// A behaviour that ends, of `states`.
    fn ending(states: Vec<State>) -> Behaviour {
        Behaviour {
            states,
            back_to: None,
        }
    }

    fn module_variables() -> Vec<Variable> {
        variables(MODULE, MODULE).expect("typed variables")
    }

    /// Turns red if a variable is read without its type, its type is read
    /// with an alias left in it, or the type is not kept as it is written.
    #[test]
    fn each_variable_is_read_with_its_type_and_its_aliases_read() {
        assert_eq!(
            module_variables(),
            vec![
                Variable {
                    name: "n".to_string(),
                    written: "Int".to_string(),
                    ty: Snowcat::Int,
                },
                Variable {
                    name: "e".to_string(),
                    written: "$ev".to_string(),
                    ty: Snowcat::Variants(vec![
                        ("Go".to_string(), Snowcat::Unit),
                        ("Put".to_string(), Snowcat::Int),
                    ]),
                },
            ]
        );
    }

    /// Turns red if a variable with no annotation, or one whose type names
    /// an alias no module declares, is taken as a variable of a type.
    #[test]
    fn a_variable_of_no_type_read_is_refused() {
        let untyped = variables("VARIABLE x\n", "").expect_err("no type");
        assert!(untyped.contains("the variable x has no type"), "{untyped}");
        let unread = variables("VARIABLE\n    \\* @type: $none;\n    x\n", "")
            .expect_err("an alias no module declares");
        assert!(
            unread.contains("the type of the variable x cannot be read")
                && unread.contains("`$none`"),
            "{unread}"
        );
    }

    /// The module holds each state TLC printed, typed as the module's
    /// variables are, and the place it is at; each variable is held to the
    /// state before the trace module's predicates are evaluated. Turns red if
    /// a state is left out or written otherwise than Apalache reads it, if a
    /// variable is not held to the state at the place or the next one, if
    /// the place does not start at 1 and advance by one, if the trace
    /// module's `TraceInit` or `TraceNext` is not taken, or is taken after
    /// the states are given, where a state would be Apalache's assignment of
    /// a variable the model assigns (an `UNCHANGED` among them), or if the
    /// module does not extend Apalache's, whose `SetAsFun` writes a function.
    #[test]
    fn a_witness_holds_the_run_to_each_state_tlc_printed() {
        let behaviour = ending(vec![
            state("0", "[Go |-> \"U_OF_UNIT\"]"),
            state("1", "[Put |-> 3]"),
        ]);
        let (name, text) = module("MTrace", &behaviour, &module_variables()).expect("a witness");
        assert_eq!(name, "MTraceWitness");
        for held in [
            "---- MODULE MTraceWitness ----\n",
            "\nEXTENDS MTrace, Apalache\n",
            "    \\* @type: Int;\n    witnessAt\n",
            "\\* @type: Seq({n: Int, e: $ev});\nWitnessStates == <<\n    \
             [n |-> 0, e |-> Variant(\"Go\", UNIT)],\n    \
             [n |-> 1, e |-> Variant(\"Put\", 3)]\n>>\n",
            "WitnessInit ==\n    /\\ witnessAt = 1\n    /\\ TraceInit\n    \
             /\\ n = WitnessStates[1].n\n    /\\ e = WitnessStates[1].e\n",
            "WitnessNext ==\n    /\\ witnessAt < Len(WitnessStates)\n    \
             /\\ witnessAt' = witnessAt + 1\n    /\\ TraceNext\n    \
             /\\ n' = WitnessStates[witnessAt + 1].n\n    \
             /\\ e' = WitnessStates[witnessAt + 1].e\n",
        ] {
            assert!(text.contains(held), "{held}\n{text}");
        }
        assert_eq!((INIT, NEXT), ("WitnessInit", "WitnessNext"));
    }

    /// Turns red if a behaviour is written as a witness where a state holds
    /// other variables than the module's, a value is of no type the variable
    /// has, the behaviour ends in a cycle or holds no state, or the module
    /// declares the variable the witness declares.
    #[test]
    fn a_behaviour_that_is_no_run_of_the_module_is_no_witness() {
        let variables = module_variables();
        let unit = "[Go |-> \"U_OF_UNIT\"]";
        let mut short = state("0", unit);
        short.variables.remove("e");
        let missing = module("MTrace", &ending(vec![short]), &variables).expect_err("e missing");
        assert!(
            missing.contains("TLC's state 1 holds the variables n, and the module")
                && missing.contains("declares e, n"),
            "{missing}"
        );
        let mistyped = module(
            "MTrace",
            &ending(vec![state("0", unit), state("\"one\"", "[Put |-> 3]")]),
            &variables,
        )
        .expect_err("n is no Int");
        assert!(mistyped.starts_with("TLC's state 2: n: "), "{mistyped}");
        let untagged = module(
            "MTrace",
            &ending(vec![state("0", "[Stop |-> \"U_OF_UNIT\"]")]),
            &variables,
        )
        .expect_err("Stop is no tag of $ev");
        assert!(untagged.starts_with("TLC's state 1: e: "), "{untagged}");
        let cycle = Behaviour {
            states: vec![state("0", unit)],
            back_to: Some(0),
        };
        let cyclic = module("MTrace", &cycle, &variables).expect_err("a cycle");
        assert!(cyclic.contains("ends in a cycle"), "{cyclic}");
        let empty = module("MTrace", &ending(Vec::new()), &variables).expect_err("no state");
        assert!(empty.contains("holds no state"), "{empty}");
        let taken = vec![Variable {
            name: AT.to_string(),
            written: "Int".to_string(),
            ty: Snowcat::Int,
        }];
        let clash = module("MTrace", &ending(vec![state("0", unit)]), &taken).expect_err("a clash");
        assert!(clash.contains("declares witnessAt"), "{clash}");
    }
}
