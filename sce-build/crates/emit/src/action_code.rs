// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The code of an action, printed by a render of its own.
//!
//! What an `<if>` or a `<foreach>` holds is content like any other, so the
//! templates that print an action print the ones within it. The template engine
//! bounds how deep one render goes, whatever goes deeper in it: an `include`
//! costs ten of its five hundred, a macro four, a `for` or a `with` one. A
//! template that reached the action within by an `include`, or a macro that
//! called itself, spent that bound on the document's nesting, and a document
//! of twenty-five to fifty blocks within one another ended in the engine's
//! words, at a depth that differed by language.
//!
//! `action_code`, the function [`register`] gives the templates of a language,
//! begins a render for the action instead, which counts from nothing. How deep
//! a document may nest is then the generator's to say (docs/adr/0245), and it is
//! one number. The outermost actions of a block are printed by it as those
//! within them are, so there is one way to the code of an action.
//!
//! A render that begins sees nothing of the one it is called from, so what it
//! is given is listed here, by name ([`Given`]). A name that a template reads
//! and that no list holds is an error where it is read, `is defined` asked of
//! it included: the engine would answer it as undefined and print the code of
//! a machine without it.
//!
//! The call knows which action it prints, and no text it returns does. Where a
//! machine is refused for what its code is, the code is printed once more with
//! each action's marked as its own ([`marking`]). An `<elseif>` is no
//! action, and its place is said by the template that writes it, with
//! `elseif_begins(action, nth)`, which is no text either.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use minijinja::value::{Object, Rest, Value};
use minijinja::{Environment, Error, ErrorKind, State};

use crate::forge::error::SourceLocation;
use crate::language::Language;

/// The names an action's templates are given of the render that asks for its
/// code.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Given {
    /// Those a caller always holds: one it does not is an error.
    pub(crate) always: &'static [&'static str],
    /// Those a caller holds where they mean something, and which a template
    /// asks about before it reads them. One the caller does not hold is
    /// undefined in the action's template too.
    pub(crate) sometimes: &'static [&'static str],
}

/// What prints an action.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Printer {
    /// A template for each kind of action: `action_code(template)`, which reads the
    /// names where it is called.
    Templates,
    /// One macro for every kind: `action_code(given, ...)`, with the arguments the
    /// macro takes. A macro sees the names it reads itself and no others, so
    /// its template takes the names where it sees them all, at its head:
    /// `{% set given = action_names() %}`.
    Macro {
        template: &'static str,
        name: &'static str,
    },
}

/// What the templates of `language` print an action with, and the names they
/// read to do it.
pub(crate) fn of(language: Language) -> (Printer, Given) {
    match language {
        Language::Rust => (
            Printer::Templates,
            Given {
                always: &[
                    "action",
                    "block_flow",
                    "in_action_block",
                    "machine_name",
                    "model",
                    "no_std",
                ],
                sometimes: &["blob_places", "dues"],
            },
        ),
        Language::Cpp => (
            Printer::Templates,
            Given {
                always: &[
                    "action",
                    "block_exit",
                    "block_flow",
                    "model",
                    "static_saved_shape",
                ],
                sometimes: &["in_foreach"],
            },
        ),
        Language::Kotlin => (
            Printer::Templates,
            Given {
                always: &["action", "block_flow", "machine_name", "model"],
                sometimes: &["_in_foreach_body", "in_run_block"],
            },
        ),
        Language::Go => (
            Printer::Templates,
            Given {
                always: &[
                    "action",
                    "block_flow",
                    "in_action_block",
                    "machine_name",
                    "model",
                ],
                sometimes: &[],
            },
        ),
        Language::Python => (
            Printer::Macro {
                template: "_actions.py.jinja2",
                name: "emit",
            },
            Given {
                always: &[],
                sometimes: &[],
            },
        ),
        Language::C11 => (
            Printer::Macro {
                template: "c/action_macros.jinja2",
                name: "emit_action",
            },
            Given {
                always: &["csym_prefix", "data_slot", "model", "static_datamodel"],
                sometimes: &[],
            },
        ),
        Language::Swift => (
            Printer::Templates,
            Given {
                always: &[
                    "action",
                    "ecmascript_datamodel",
                    "in_action_block",
                    "machine_name",
                    "model",
                ],
                sometimes: &["foreach_depth"],
            },
        ),
    }
}

/// Gives the templates of `language` the call that prints an action. It is
/// registered where they are loaded, so an environment that has the templates
/// has the call.
pub(crate) fn register(env: &mut Environment<'_>, language: Language) {
    let (printer, given) = of(language);
    register_as(env, printer, given);
}

fn register_as(env: &mut Environment<'_>, printer: Printer, given: Given) {
    env.add_function("elseif_begins", |action: Value, nth: usize| {
        mark(
            || location_of(&action),
            nth,
            |number| format!("{MARK}{BEGINS}{number}{MARK_ENDS}"),
        )
        .unwrap_or_default()
    });
    let globals = Globals::new();
    match printer {
        Printer::Templates => env.add_function(
            "action_code",
            move |state: &State, template: &str| -> Result<String, Error> {
                let within = handed(state, given, &globals)?;
                let code = ended(state.env().get_template(template)?.render(within)?);
                let at = || location_of(&state.lookup("action")?);
                Ok(marked(at, code))
            },
        ),
        Printer::Macro { template, name } => {
            env.add_function("action_names", move |state: &State| {
                handed(state, given, &globals)
            });
            env.add_function(
                "action_code",
                move |state: &State, within: Value, arguments: Rest<Value>| {
                    let template = state.env().get_template(template)?;
                    let begun = template.render_captured(within)?;
                    let code = ended(begun.state().call_macro(name, &arguments)?);
                    // The action is the first a macro of actions takes.
                    let at = || location_of(arguments.first()?);
                    Ok::<_, Error>(marked(at, code))
                },
            );
        }
    }
}

/// An action's code, its last line ended where that line is an `#endif`.
///
/// A render ends without the newline its template ends with, and the template
/// that prints the code may write on after it: the newline after a
/// `{% endwith %}` is the tag's and is taken off, and a `<foreach>`'s body ends
/// each line with a backslash. Text that follows a statement on its line is read
/// as before; text that follows `#endif` is extra tokens of the directive.
fn ended(mut code: String) -> String {
    let last = code.rsplit('\n').next().unwrap_or_default();
    if last.trim_start().starts_with("#endif") {
        code.push('\n');
    }
    code
}

/// What a mark stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Printed {
    /// Where the action, or the statement of an algorithm, stands, where that is
    /// recorded.
    pub(crate) action: Option<SourceLocation>,
    /// Which `<elseif>` of it begins there, from one; none is 0.
    pub(crate) elseif: usize,
}

thread_local! {
    /// What this thread has marked in the code it prints, while it marks it
    /// ([`marking`]).
    static MARKED: RefCell<Option<Vec<Printed>>> = const { RefCell::new(None) };
}

/// The two characters a mark is written with. XML has neither, so no document
/// holds one.
const MARK: char = '\u{FFFF}';
const MARK_ENDS: char = '\u{FFFE}';
/// What the number in a mark follows that stands for a place and no code.
const BEGINS: char = '+';

/// What `write` answers, printed with the code of each action marked and
/// each place an `<elseif>` begins at, and what each mark stands for.
/// [`Marked::read`] reads the marks.
pub(crate) fn marking<T>(write: impl FnOnce() -> T) -> (T, Vec<Printed>) {
    MARKED.set(Some(Vec::new()));
    let written = write();
    (written, MARKED.take().unwrap_or_default())
}

/// The mark `written` of a number that stands for the action or the statement
/// `at`, or for the action's `<elseif>`, where this thread marks what it prints.
fn mark(
    at: impl FnOnce() -> Option<SourceLocation>,
    elseif: usize,
    written: impl FnOnce(usize) -> String,
) -> Option<String> {
    MARKED.with_borrow_mut(|marked| {
        let printed = marked.as_mut()?;
        printed.push(Printed {
            action: at(),
            elseif,
        });
        Some(written(printed.len() - 1))
    })
}

/// `code`, the code of the action or the statement that stands `at`, between
/// marks where this thread marks it.
pub(crate) fn marked(at: impl FnOnce() -> Option<SourceLocation>, code: String) -> String {
    let written = |number| format!("{MARK}{number}{MARK_ENDS}{code}{MARK}{MARK_ENDS}");
    mark(at, 0, written).unwrap_or(code)
}

/// Where an action a template holds is recorded to stand.
fn location_of(action: &Value) -> Option<SourceLocation> {
    let recorded = action.get_attr("source_location").ok()?;
    let number = |name: &str| u32::try_from(recorded.get_attr(name).ok()?).ok();
    Some(SourceLocation {
        file: recorded.get_attr("file").ok()?.as_str()?.to_string(),
        line: number("line"),
        col: number("col"),
    })
}

/// Where an `<elseif>` begins in the code of its `<if>`.
#[derive(Debug)]
struct Begins {
    number: usize,
    at: usize,
    /// The action whose code that is, by its place in [`Marked::actions`].
    of: Option<usize>,
}

/// Marked code, without its marks.
#[derive(Debug)]
pub(crate) struct Marked {
    pub(crate) code: String,
    /// The number of each action, the first character of its code and the one
    /// after its last, in the order they begin.
    actions: Vec<(usize, std::ops::Range<usize>)>,
    /// In the order they begin.
    elseifs: Vec<Begins>,
}

impl Marked {
    pub(crate) fn read(marked: &str) -> Self {
        let mut code = String::with_capacity(marked.len());
        let mut actions: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
        let mut elseifs = Vec::new();
        let mut open = Vec::new();
        let mut chars = marked.chars();
        let mut at = 0;
        while let Some(c) = chars.next() {
            if c != MARK {
                code.push(c);
                at += 1;
                continue;
            }
            let number: String = chars.by_ref().take_while(|c| *c != MARK_ENDS).collect();
            if let Some(Ok(number)) = number.strip_prefix(BEGINS).map(str::parse) {
                let of = open.last().copied();
                elseifs.push(Begins { number, at, of });
            } else if let Ok(number) = number.parse() {
                open.push(actions.len());
                actions.push((number, at..at));
            } else if let Some(ended) = open.pop() {
                actions[ended].1.end = at;
            }
        }
        Self {
            code,
            actions,
            elseifs,
        }
    }

    /// The number of the mark that says what the character `at` is of: the
    /// innermost action whose code holds it, or the last `<elseif>` of that
    /// action that has begun.
    pub(crate) fn element_at(&self, at: usize) -> Option<usize> {
        let holds = |(_, code): &(usize, std::ops::Range<usize>)| code.contains(&at);
        let action = self.actions.iter().rposition(holds)?;
        let begun = |elseif: &&Begins| elseif.of == Some(action) && elseif.at <= at;
        let elseif = self.elseifs.iter().rev().find(begun);
        Some(elseif.map_or(self.actions[action].0, |elseif| elseif.number))
    }
}

/// The names of the environment itself, its functions among them, which every
/// render sees and no list repeats. They are read at the first call: an
/// environment gains none once a render of it has begun.
type Globals = OnceLock<Arc<BTreeSet<String>>>;

/// The context an action is rendered in: the names of `given` as `state`
/// holds them, and no others.
fn handed(state: &State, given: Given, globals: &Globals) -> Result<Value, Error> {
    let globals = globals.get_or_init(|| {
        let names = state.env().globals().map(|(name, _)| name.to_string());
        Arc::new(names.collect())
    });
    let mut names = BTreeMap::new();
    for name in given.always {
        let Some(value) = state.lookup(name) else {
            return Err(Error::new(
                ErrorKind::UndefinedError,
                format!("`{name}`, which an action's code is written with, is not defined here"),
            ));
        };
        names.insert(*name, Some(value));
    }
    for name in given.sometimes {
        names.insert(*name, state.lookup(name));
    }
    Ok(Value::from_object(Handed {
        names,
        globals: globals.clone(),
    }))
}

/// What an action's template finds a name in ([`handed`]).
#[derive(Debug)]
struct Handed {
    names: BTreeMap<&'static str, Option<Value>>,
    globals: Arc<BTreeSet<String>>,
}

impl Object for Handed {
    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let name = key.as_str()?;
        if let Some(held) = self.names.get(name) {
            return held.clone();
        }
        if self.globals.contains(name) {
            return None;
        }
        // The engine raises the error that a value holds where a template reads
        // it. A macro takes the names of its body along when it is defined,
        // which reads none of them: one it is never called for raises nothing.
        Some(Value::from(Error::new(
            ErrorKind::UndefinedError,
            format!(
                "`{name}` is read in the code of an action, which is not given it \
                 (sce-build/src/action_code.rs lists what it is given)"
            ),
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template_lexing::Syntax;
    use minijinja::context;

    const GIVEN: Given = Given {
        always: &["action", "flow"],
        sometimes: &["slot"],
    };

    /// Give `env` a template, by the door every template goes through.
    fn give(env: &mut Environment<'_>, name: &str, text: &str) {
        crate::generator::register_template_in(env, name.to_string(), text, Syntax::Rust)
            .unwrap_or_else(|error| panic!("the template {name}: {error}"));
    }

    /// An environment whose templates nest by `action_code(template)`.
    fn templates(texts: &[(&'static str, &'static str)]) -> Environment<'static> {
        let mut env = Environment::new();
        for (name, text) in texts {
            give(&mut env, name, text);
        }
        register_as(&mut env, Printer::Templates, GIVEN);
        env
    }

    fn render(env: &Environment<'_>, context: Value) -> Result<String, Error> {
        env.get_template("outer")
            .expect("the outer")
            .render(context)
    }

    /// An action's render reads what it is given, and what it sets on an object it
    /// is given its caller reads.
    #[test]
    fn an_actions_render_reads_what_it_is_given_and_nothing_more() {
        let env = templates(&[
            (
                "outer",
                "{% set flow = namespace(ended=false) %}\
                 {% with action='inner', slot=7 %}{{ action_code('inner') }}{% endwith %}\
                 {% if flow.ended %}, ended{% endif %}",
            ),
            (
                "inner",
                "{{ action }} at {{ slot }}{% set flow.ended = true %}",
            ),
        ]);
        assert_eq!(render(&env, context!()).unwrap(), "inner at 7, ended");
    }

    /// The name of a context that no list holds is an error where the action's
    /// template reads it, whichever way it asks; the engine alone would answer
    /// that it is undefined.
    #[test]
    fn a_name_no_list_holds_is_an_error_where_it_is_read() {
        for inner in [
            "{{ forgotten }}",
            "{% if forgotten is defined %}there{% endif %}",
        ] {
            let env = templates(&[("outer", "{{ action_code('inner') }}"), ("inner", inner)]);
            let context = context!(action => 1, flow => 2, forgotten => 3);
            let refused = render(&env, context).unwrap_err().to_string();
            assert!(
                refused.contains("`forgotten` is read in the code of an action"),
                "{refused}"
            );
            assert!(refused.contains("inner:1"), "{refused}");
        }
    }

    /// A caller holds every name it always holds, and what it holds sometimes is
    /// undefined where it does not.
    #[test]
    fn a_caller_that_lacks_a_name_it_always_holds_is_refused() {
        let env = templates(&[
            ("outer", "{{ action_code('inner') }}"),
            (
                "inner",
                "{% if slot is defined %}a{% else %}no{% endif %} slot",
            ),
        ]);
        let printed = render(&env, context!(action => 1, flow => 2));
        assert_eq!(printed.unwrap(), "no slot");
        let refused = render(&env, context!(action => 1)).unwrap_err().to_string();
        assert!(
            refused.contains("`flow`, which an action's code is written with"),
            "{refused}"
        );
    }

    /// Both ways of nesting go deeper than one render of the engine does, whose
    /// bound is five hundred: a level here costs an `include`, or a macro, more.
    #[test]
    fn an_actions_render_counts_its_depth_from_nothing() {
        const LEVELS: usize = 300;
        crate::stack::run(|| {
            let env = templates(&[(
                "outer",
                "{% if action %}{% with action = action - 1 %}\
                 {{ action_code('outer') }}{% endwith %}.{% endif %}",
            )]);
            let printed = render(&env, context!(action => LEVELS, flow => 0));
            assert_eq!(printed.unwrap().trim(), ".".repeat(LEVELS));

            let mut env = Environment::new();
            give(
                &mut env,
                "macros",
                "{% set given = action_names() %}{% macro emit(left) %}\
                 {% if left %}{{ action_code(given, left - 1) }}{{ mark }}{% endif %}{% endmacro %}",
            );
            give(
                &mut env,
                "outer",
                "{% from 'macros' import emit %}{{ emit(action) }}",
            );
            let printer = Printer::Macro {
                template: "macros",
                name: "emit",
            };
            let given = Given {
                always: &["mark"],
                sometimes: &[],
            };
            register_as(&mut env, printer, given);
            let printed = render(&env, context!(action => LEVELS, mark => "."));
            assert_eq!(printed.unwrap().trim(), ".".repeat(LEVELS));
        });
    }

    /// An action, as a model holds one: what it holds, and its row.
    fn action(row: u32, within: Value) -> Value {
        context!(
            source_location => context!(file => "a.scxml", line => row, col => 3),
            within => within,
        )
    }

    /// Code that is marked is the code, and each part of it is the innermost
    /// action's that printed it. What is printed without marks has none.
    #[test]
    fn marked_code_says_which_action_printed_it() {
        let env = templates(&[(
            "outer",
            "{% if action %}{% with action = action.within %}\
             <{{ action_code('outer') }}>{% endwith %}{% endif %}",
        )]);
        let context = || {
            let nest = action(1, action(2, action(3, Value::from(()))));
            context!(action => nest, flow => 0)
        };
        let plain = render(&env, context()).unwrap();
        assert_eq!(plain, "<<<>>>");
        let (printed, elements) = marking(|| render(&env, context()));
        let marked = Marked::read(&printed.unwrap());
        assert_eq!(marked.code, plain);
        let row_at = |at: usize| {
            let printed = &elements[marked.element_at(at)?];
            assert_eq!(printed.elseif, 0);
            let action = printed.action.as_ref()?;
            assert_eq!((action.file.as_str(), action.col), ("a.scxml", Some(3)));
            action.line
        };
        // The outermost brackets are the outer template's.
        assert_eq!(row_at(0), None);
        assert_eq!(row_at(1), Some(2));
        assert_eq!(row_at(2), Some(3));
        assert_eq!(row_at(5), None);
        assert_eq!(render(&env, context()).unwrap(), plain);
    }

    /// Code that comes after an `<elseif>` has begun is of that one, until the
    /// next begins or the action ends; what an action within holds is of that
    /// action, and its own `<elseif>`s are.
    #[test]
    fn marked_code_says_which_elseif_it_is_of() {
        let env = templates(&[
            ("outer", "{{ action_code('if') }}."),
            (
                "if",
                "i{% for nth in [1, 2] %}{{ elseif_begins(action, nth) }}e\
                 {% if nth == 1 and action.within %}{% with action = action.within %}\
                 {{ action_code('if') }}{% endwith %}{% endif %}{% endfor %}",
            ),
        ]);
        let context = || {
            let held = action(2, Value::from(()));
            context!(action => action(1, held), flow => 0)
        };
        let plain = render(&env, context()).unwrap();
        assert_eq!(plain, "ieieee.");
        let (printed, elements) = marking(|| render(&env, context()));
        let marked = Marked::read(&printed.unwrap());
        assert_eq!(marked.code, plain);
        let of = |at: usize| {
            let printed = &elements[marked.element_at(at)?];
            Some((printed.action.as_ref()?.line?, printed.elseif))
        };
        let read: Vec<_> = (0..plain.len()).map(of).collect();
        assert_eq!(
            read,
            [
                Some((1, 0)),
                Some((1, 1)),
                Some((2, 0)),
                Some((2, 1)),
                Some((2, 2)),
                Some((1, 2)),
                None,
            ]
        );
    }
}
