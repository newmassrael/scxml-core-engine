// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The trace module every run of a model a person wrote is judged in
//! (docs/adr/0211, D7): a door's run, a link table's and an event run. A kind
//! of run reads its file into rows, maps a row to a step of its model and
//! makes its configuration; what is written of them here is one module, with
//! the judge's cursor, and one question to TLC.
//!
//! The cursor is the judge's and never the model's or its map's. It starts at
//! the first row, a step explained moves it on by one, and a step the run
//! does not record leaves it where it is; no step is taken once it has passed
//! the last row. So the furthest it reaches in the graph TLC writes is the
//! place of the first row no behaviour explains, and the invariant that it
//! has not passed the last row is violated by a behaviour that is the whole
//! run ([`super::judged`]). This is the validation of a trace by a model
//! checker over a constrained specification (Pressler 2018; Cirstea, Kuppe,
//! Loillier and Merz, SEFM 2024), the trace variable theirs, here owned by
//! the judge so that no map can move it.
//!
//! The trace module of a document's run ([`super::trace_module_to`]) has the
//! same cursor and is not written here: it carries the types Apalache reads
//! on every definition and the invariant of the search Apalache makes alone,
//! and its steps from outside are the environment's and not a row's.

use super::{Checkers, Judged, UNFINISHED};
use crate::formal::{tlc, FormalError};

/// The model's next-state relation and the tuple of its variables, by name,
/// where every step the checker takes is held to them (docs/adr/0211, D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Within<'a> {
    pub next: &'a str,
    pub vars: &'a str,
}

/// A trace module, as [`module`] writes it.
#[derive(Debug, Clone, Copy)]
pub struct TraceModule<'a> {
    /// The module's name.
    pub name: &'a str,
    /// Its head comment, a line a line, none opened by its `\*`.
    pub about: &'a str,
    /// The modules it extends, as EXTENDS lists them.
    pub extends: &'a str,
    /// What is defined before the rows, each a definition whole: the values
    /// a run gives the constants of its model.
    pub given: &'a [String],
    /// The rows of the run, each a value of TLA+.
    pub rows: &'a [String],
    /// The definition of `TraceStep`, whole: the step of the model a row is.
    pub step: &'a str,
    /// The predicate the run starts in, the model's or the map's.
    pub init: &'a str,
    /// The operator, of a row, of the steps the run does not record that may
    /// be taken before that row is explained.
    pub hidden: Option<&'a str>,
    /// What every step is held to beside its row, where the map is not the
    /// judge's ([`Within`]).
    pub within: Option<Within<'a>>,
}

/// The text of the trace module `written` describes.
///
/// With no step unrecorded and nothing to be held within, `TraceNext` is the
/// row's step and the cursor moved on. With either, it is
///
/// ```text
/// TraceNext ==
///     /\ traceCursor <= Len(TraceSteps)
///     /\ \/ /\ TraceStep(TraceSteps[traceCursor])
///           /\ traceCursor' = traceCursor + 1
///        \/ /\ Hidden(TraceSteps[traceCursor])
///           /\ UNCHANGED traceCursor
///     /\ (Next \/ UNCHANGED vars)
/// ```
///
/// where the last conjunct is evaluated when the first two have given every
/// variable its next value: a step a map names that is neither a step of the
/// model nor one that leaves the model's variables as they were has no
/// successor, so no map makes the judge accept a run the model does not have.
pub fn module(written: &TraceModule<'_>) -> String {
    let mut text = format!("---- MODULE {} ----\n", written.name);
    for line in written.about.lines() {
        text.push_str("\\* ");
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(&format!(
        "EXTENDS {}\n\nVARIABLE traceCursor\n\n",
        written.extends
    ));
    for given in written.given {
        text.push_str(given);
        text.push_str("\n\n");
    }
    text.push_str(&format!(
        "TraceSteps == <<\n    {}\n>>\n\n{}\n\nTraceInit == {} /\\ traceCursor = 1\n\n\
         TraceNext ==\n    /\\ traceCursor <= Len(TraceSteps)\n",
        written.rows.join(",\n    "),
        written.step,
        written.init
    ));
    match written.hidden {
        None => text.push_str(
            "    /\\ TraceStep(TraceSteps[traceCursor])\n    /\\ traceCursor' = traceCursor + 1\n",
        ),
        Some(hidden) => text.push_str(&format!(
            "    /\\ \\/ /\\ TraceStep(TraceSteps[traceCursor])\n          \
             /\\ traceCursor' = traceCursor + 1\n       \
             \\/ /\\ {hidden}(TraceSteps[traceCursor])\n          \
             /\\ UNCHANGED traceCursor\n"
        )),
    }
    if let Some(Within { next, vars }) = written.within {
        text.push_str(&format!("    /\\ ({next} \\/ UNCHANGED {vars})\n"));
    }
    text.push_str(&format!(
        "\n\\* Violated by a behaviour that is the whole run: the run accepted.\n\
         {UNFINISHED} == traceCursor <= Len(TraceSteps)\n====\n"
    ));
    text
}

/// The configuration a trace module is checked under: the CONSTANTS section
/// `constants` (its head and its lines), the trace module's initial predicate
/// and next-state relation, the `invariants` the run is held to, and after
/// them the invariant whose violation is the run accepted, so a state that
/// breaks one of them is found as that.
pub fn config(constants: &str, invariants: &[String]) -> String {
    let held: Vec<String> = invariants
        .iter()
        .map(String::as_str)
        .chain([UNFINISHED])
        .map(|name| format!("    {name}"))
        .collect();
    format!(
        "{constants}\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n{}\nCHECK_DEADLOCK FALSE\n",
        held.join("\n")
    )
}

/// The verdict of TLC on the trace module `carried`, whose text is
/// `module_text`, under the configuration whose text is `config`, and what
/// it printed: the last part of the judgement of a run of a model a person
/// wrote. `library` is what the module reads beside the modules of the
/// manifest's directory, each its file's name and its text.
pub(super) fn judge(
    checkers: Checkers<'_>,
    carried: &str,
    module_text: &str,
    config: &str,
    library: &[(String, String)],
) -> Result<(Judged, String, bool), FormalError> {
    let mut extra = library.to_vec();
    extra.push((format!("{carried}.tla"), module_text.to_string()));
    let config_name = format!("{carried}.cfg");
    let run = tlc::Run {
        tools: checkers.tools,
        sources: checkers.dir,
        module: carried,
        config_name: &config_name,
        config_text: config,
        extra: &extra,
        resources: checkers.resources,
        graph: tlc::Graph::Whole,
    };
    let (verdict, output) = checkers.answers.tlc(&run)?;
    Ok((verdict, output, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The module of a run whose map is the judge's: the row's step and the
    /// cursor moved on, and nothing more. Turns red if the text of a door's
    /// or a link table's trace module moves by a byte, a row is lost, or the
    /// run's end is no longer the invariant the judge reads.
    #[test]
    fn a_module_of_the_judges_map_is_the_rows_step_and_the_cursor() {
        let rows = ["[op |-> \"a\"]".to_string(), "[op |-> \"b\"]".to_string()];
        let written = TraceModule {
            name: "MRun",
            about: "A run of M,\nwritten and not kept.",
            extends: "M",
            given: &[],
            rows: &rows,
            step: "TraceStep(r) ==\n    \\/ /\\ r.op = \"a\"\n       /\\ A\n    \\/ /\\ r.op = \"b\"\n       /\\ B",
            init: "Init",
            hidden: None,
            within: None,
        };
        assert_eq!(
            module(&written),
            "---- MODULE MRun ----\n\
             \\* A run of M,\n\
             \\* written and not kept.\n\
             EXTENDS M\n\
             \n\
             VARIABLE traceCursor\n\
             \n\
             TraceSteps == <<\n    [op |-> \"a\"],\n    [op |-> \"b\"]\n>>\n\
             \n\
             TraceStep(r) ==\n    \\/ /\\ r.op = \"a\"\n       /\\ A\n    \\/ /\\ r.op = \"b\"\n       /\\ B\n\
             \n\
             TraceInit == Init /\\ traceCursor = 1\n\
             \n\
             TraceNext ==\n    /\\ traceCursor <= Len(TraceSteps)\n    \
             /\\ TraceStep(TraceSteps[traceCursor])\n    /\\ traceCursor' = traceCursor + 1\n\
             \n\
             \\* Violated by a behaviour that is the whole run: the run accepted.\n\
             TraceUnfinished == traceCursor <= Len(TraceSteps)\n\
             ====\n"
        );
    }

    /// The module of a run whose map a repository wrote: what the run gives
    /// defined before its rows, a step it does not record beside the row's,
    /// which leaves the cursor, and every step held to the model's next-state
    /// relation or to leaving its variables. Turns red if a hidden step moves
    /// the cursor, a recorded one does not, the conjunct that holds a step
    /// within the model is lost or written before the steps it judges, or a
    /// given definition is.
    #[test]
    fn a_module_of_a_repositorys_map_holds_every_step_within_the_model() {
        let rows = ["[event |-> \"open\"]".to_string()];
        let given = ["TraceGiven_Quota == 2".to_string()];
        let written = TraceModule {
            name: "DeskTraceRun",
            about: "A run of DeskTrace.",
            extends: "DeskTrace, Integers, Sequences",
            given: &given,
            rows: &rows,
            step: "TraceStep(e) == Recorded(e)",
            init: "TraceStart",
            hidden: Some("Hidden"),
            within: Some(Within {
                next: "Next",
                vars: "vars",
            }),
        };
        assert_eq!(
            module(&written),
            "---- MODULE DeskTraceRun ----\n\
             \\* A run of DeskTrace.\n\
             EXTENDS DeskTrace, Integers, Sequences\n\
             \n\
             VARIABLE traceCursor\n\
             \n\
             TraceGiven_Quota == 2\n\
             \n\
             TraceSteps == <<\n    [event |-> \"open\"]\n>>\n\
             \n\
             TraceStep(e) == Recorded(e)\n\
             \n\
             TraceInit == TraceStart /\\ traceCursor = 1\n\
             \n\
             TraceNext ==\n    /\\ traceCursor <= Len(TraceSteps)\n    \
             /\\ \\/ /\\ TraceStep(TraceSteps[traceCursor])\n          \
             /\\ traceCursor' = traceCursor + 1\n       \
             \\/ /\\ Hidden(TraceSteps[traceCursor])\n          \
             /\\ UNCHANGED traceCursor\n    \
             /\\ (Next \\/ UNCHANGED vars)\n\
             \n\
             \\* Violated by a behaviour that is the whole run: the run accepted.\n\
             TraceUnfinished == traceCursor <= Len(TraceSteps)\n\
             ====\n"
        );
        let unrecorded = TraceModule {
            within: None,
            ..written
        };
        assert!(
            !module(&unrecorded).contains("UNCHANGED vars"),
            "a step is held within the model only where the kind asks it"
        );
    }

    /// Turns red if a trace module's configuration loses the constants it is
    /// given, checks the end of the run before an invariant the run is held
    /// to, so a state that breaks one is read as the run accepted, or checks
    /// for deadlock, which a run that is refused ends in.
    #[test]
    fn a_configuration_holds_the_run_to_its_invariants_before_its_end() {
        assert_eq!(
            config("CONSTANTS\n    N = 1", &["Safe".to_string()]),
            "CONSTANTS\n    N = 1\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n    Safe\n    \
             TraceUnfinished\nCHECK_DEADLOCK FALSE\n"
        );
        assert_eq!(
            config("CONSTANTS\n    N = 1", &[]),
            "CONSTANTS\n    N = 1\nINIT TraceInit\nNEXT TraceNext\nINVARIANTS\n    \
             TraceUnfinished\nCHECK_DEADLOCK FALSE\n"
        );
    }
}
