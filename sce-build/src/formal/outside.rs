// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The events a manifest states may come from outside a document's generated
//! model (`outside`): the one reader of the field and the one writer of what
//! a run of TLC is given for it, which the traces, models and quantities
//! judges share.
//!
//! A model holds an event as the variant of its name's tag
//! (`document_model::event_value`), which a TLC configuration cannot write, so
//! a manifest names each event as the document spells it (`session.open`) and
//! the judge writes, beside the staged sources, a module that extends the
//! model and defines the set as the model writes event values, and a
//! configuration that gives the model's `Outside` that set. `MaxOutside` stays
//! as the configuration gives it. Appendix D reads an event's name in the
//! model's table of names (`DocEventName`), which a module written beside the
//! model cannot extend, so an event from outside is one the model was written
//! to hold (`sce-codegen model --outside`).

use super::document_model::{self, DOCUMENT_PREFIX};

/// The definition of the set in the module the judge writes.
pub const EVENTS: &str = "OutsideEvents";

/// What a run of TLC reads for `outside`: the module it checks, which
/// extends the model and defines [`EVENTS`], the file of that module, and
/// the configuration that gives `Outside` the set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    pub module: String,
    pub file: (String, String),
    pub config: String,
}

/// What is wrong with `outside`, stated of `module` (whose text is
/// `module_text`, or none where it cannot be read) under the configuration
/// `config_name` whose text is `config_text`, each as one line: a name with
/// an empty token, a name no transition of the model is selected by, a name
/// the model's table of names does not hold, a module that is no document's
/// generated model, and a configuration that gives `Outside` too, so the
/// events would be stated in two places.
pub fn problems(
    outside: &[String],
    module: &str,
    module_text: Option<&str>,
    config_name: &str,
    config_text: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    if gives_outside(config_text) {
        problems.push(format!(
            "{config_name} gives Outside, and the manifest states `outside` too: state the events \
             in one place"
        ));
    }
    let descriptors = module_text.and_then(document_model::written_descriptors);
    if descriptors.is_none() && module_text.is_some() {
        problems.push(format!(
            "{module}.tla holds no {DOCUMENT_PREFIX}Transitions, so `outside` names events of no \
             document's generated model"
        ));
    }
    let names = module_text.and_then(document_model::written_event_names);
    if descriptors.is_some() && names.is_none() {
        problems.push(format!(
            "{module}.tla holds no {DOCUMENT_PREFIX}EventTags, the table of the names its events \
             have: write the model again with this generator"
        ));
    }
    for event in outside {
        if event.split('.').any(str::is_empty) {
            problems.push(format!(
                "the event {event:?} from outside has an empty token"
            ));
            continue;
        }
        if let Some(descriptors) = &descriptors {
            if !document_model::selects(descriptors, &document_model::event_tokens(event)) {
                problems.push(format!(
                    "the event {event:?} from outside is no event {module} knows: no transition \
                     of it is selected by it"
                ));
                continue;
            }
        }
        if names.as_ref().is_some_and(|names| !names.contains(event)) {
            problems.push(format!(
                "the event {event:?} from outside is not in the table of names of {module}: \
                 write the model with `sce-codegen model --outside {event}`"
            ));
        }
    }
    problems
}

/// Whether the CONSTANTS of `config_text` give `Outside` a value, by `=` or
/// by `<-`.
pub fn gives_outside(config_text: &str) -> bool {
    super::traces::constants_section(config_text)
        .lines()
        .map(|line| line.split("\\*").next().unwrap_or("").trim())
        .map(|line| {
            line.strip_prefix("CONSTANTS")
                .or_else(|| line.strip_prefix("CONSTANT"))
                .unwrap_or(line)
                .trim_start()
        })
        .any(|line| {
            line.strip_prefix("Outside").is_some_and(|rest| {
                rest.trim_start().starts_with('=') || rest.trim_start().starts_with("<-")
            })
        })
}

/// The module stating `outside` beside `module`, named from the
/// configuration `config_name` (`<configuration>_Outside`), and
/// `config_text` with `Outside` given its set: the first line of its
/// CONSTANTS followed by the substitution, or a section of the substitution
/// alone where it has none.
pub fn stage(module: &str, config_name: &str, config_text: &str, outside: &[String]) -> Staged {
    let stem = config_name.strip_suffix(".cfg").unwrap_or(config_name);
    let named: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let staged_module = format!("{named}_Outside");
    let events: Vec<String> = outside
        .iter()
        .map(|event| document_model::event_value(event))
        .collect();
    let text = format!(
        "---- MODULE {staged_module} ----\n\
         \\* The events that may come from outside {module} under {config_name}, as the\n\
         \\* manifest states them: written by the judge for one run and not kept.\n\
         EXTENDS {module}\n\
         \n\
         {EVENTS} == {{{}}}\n\
         ====\n",
        events.join(", ")
    );
    let substitution = format!("    Outside <- {EVENTS}");
    let mut config = Vec::new();
    let mut given = false;
    for line in config_text.lines() {
        config.push(line.to_string());
        if !given && line.starts_with("CONSTANT") {
            config.push(substitution.clone());
            given = true;
        }
    }
    if !given {
        config.push("CONSTANTS".to_string());
        config.push(substitution);
    }
    config.push(String::new());
    Staged {
        file: (format!("{staged_module}.tla"), text),
        module: staged_module,
        config: config.join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model as `sce-codegen model` writes its transitions.
    const MODEL: &str = "---- MODULE M ----\n\
        EXTENDS DocumentTables, Effects\n\
        \n\
        DocTransitions == <<\n\
        \x20   Transition(\"idle\", {<<\"session\", \"open\">>}, NoCond, <<\"busy\">>, NoContent),\n\
        \x20   InternalTransition(\"busy\", {<<\"go\">>, <<\"done\", \"state\", \"x\">>}, NoCond, <<>>, NoContent),\n\
        \x20   Initial(Root, <<\"idle\">>, NoContent)\n\
        >>\n\
        \n\
        \\* @type: Set(Str);\n\
        DocEventTags == {\"Ev_\", \"Ev_done_2estate_2ex\", \"Ev_go\", \"Ev_go_2eon\",\n\
        \x20                \"Ev_session_2eopen\"}\n\
        ====\n";

    const CONFIG: &str = "SPECIFICATION Spec\nCONSTANTS\n    Root = \"scxml\"\n    MaxOutside = 2\nCHECK_DEADLOCK FALSE\n";

    fn events(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    /// Turns red if the set is written otherwise than the model writes an
    /// event's value (the variant of its name's tag), or the module does not
    /// extend the model it is of.
    #[test]
    fn the_events_are_written_as_the_model_writes_them() {
        let staged = stage("M", "M_two.cfg", CONFIG, &events(&["session.open", "go"]));
        assert_eq!(staged.module, "M_two_Outside");
        assert_eq!(staged.file.0, "M_two_Outside.tla");
        assert!(
            staged.file.1.contains(
                "\nOutsideEvents == {Variant(\"Ev_session_2eopen\", UNIT), \
                     Variant(\"Ev_go\", UNIT)}\n"
            ),
            "{}",
            staged.file.1
        );
        assert!(staged
            .file
            .1
            .starts_with("---- MODULE M_two_Outside ----\n"));
        assert!(staged.file.1.contains("\nEXTENDS M\n"), "{}", staged.file.1);
        assert_eq!(
            document_model::event_value("session.open"),
            "Variant(\"Ev_session_2eopen\", UNIT)"
        );
    }

    /// Turns red if the staged configuration loses the substitution, puts it
    /// outside CONSTANTS, or moves `MaxOutside` or anything else it gives.
    #[test]
    fn the_staged_configuration_gives_outside_the_set() {
        let staged = stage("M", "M.cfg", CONFIG, &events(&["go"]));
        assert_eq!(
            staged.config,
            "SPECIFICATION Spec\nCONSTANTS\n    Outside <- OutsideEvents\n    Root = \"scxml\"\n    MaxOutside = 2\nCHECK_DEADLOCK FALSE\n"
        );
        assert!(gives_outside(&staged.config));
        let bare = stage("M", "M.cfg", "SPECIFICATION Spec\n", &events(&["go"]));
        assert_eq!(
            bare.config,
            "SPECIFICATION Spec\nCONSTANTS\n    Outside <- OutsideEvents\n"
        );
    }

    /// Turns red if a name the model does not know, a name its table of names
    /// does not hold, an empty token, a module that is no generated model or
    /// holds no table of names, or a configuration that gives Outside as well
    /// passes.
    #[test]
    fn the_events_are_ones_the_model_knows_and_stated_once() {
        let known = events(&["session.open", "go", "go.on", "done.state.x"]);
        assert_eq!(
            problems(&known, "M", Some(MODEL), "M.cfg", CONFIG),
            Vec::<String>::new()
        );
        assert_eq!(
            problems(&events(&["session.close", "a..b"]), "M", Some(MODEL), "M.cfg", CONFIG),
            [
                "the event \"session.close\" from outside is no event M knows: no transition of it \
                 is selected by it",
                "the event \"a..b\" from outside has an empty token",
            ]
        );
        assert_eq!(
            problems(&events(&["go.off"]), "M", Some(MODEL), "M.cfg", CONFIG),
            [
                "the event \"go.off\" from outside is not in the table of names of M: write the \
                 model with `sce-codegen model --outside go.off`"
            ]
        );
        let untabled = MODEL.replace("DocEventTags", "OtherTags");
        assert_eq!(
            problems(&events(&["go"]), "M", Some(&untabled), "M.cfg", CONFIG),
            [
                "M.tla holds no DocEventTags, the table of the names its events have: write the \
                 model again with this generator"
            ]
        );
        let giving = CONFIG.replace("    MaxOutside = 2", "    Outside = {}\n    MaxOutside = 2");
        assert_eq!(
            problems(&events(&["go"]), "M", Some(MODEL), "M.cfg", &giving),
            [
                "M.cfg gives Outside, and the manifest states `outside` too: state the events in \
              one place"
            ]
        );
        assert!(gives_outside("CONSTANTS\n    Outside <- Mine\n"));
        assert!(!gives_outside("CONSTANTS\n    MaxOutside = 1\n"));
        assert_eq!(
            problems(
                &events(&["go"]),
                "H",
                Some("---- MODULE H ----\n====\n"),
                "H.cfg",
                CONFIG
            ),
            [
                "H.tla holds no DocTransitions, so `outside` names events of no document's \
              generated model"
            ]
        );
    }
}
