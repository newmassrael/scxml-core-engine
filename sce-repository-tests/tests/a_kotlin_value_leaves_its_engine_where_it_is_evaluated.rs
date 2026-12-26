// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A value generated Kotlin takes out of a script engine is copied out, or written as
//! text, in the `try` of the expression that gave it (docs/adr/0246, D2).
//!
//! # What was wrong
//!
//! A `<param>` whose value is an object was kept as the engine handed it over and its
//! JSON was written later, when the event was built, outside every `try`. A value that
//! holds itself, which `<script>a.self = a</script>` makes, was then a `StackOverflowError`
//! on Rhino, which left the machine in the middle of a macrostep, and the text `null` on
//! QuickJS, sent as if the author had written it. The bound on what leaves an engine is
//! the runtime's, and it can only be `error.execution` where a `catch` stands around it.
//!
//! # What this holds
//!
//! Every line of a Kotlin template that asks an engine for a value either carries it out
//! there, inside a `try`, or is named below with where its value goes. A site nobody has
//! judged fails, and so does a line named below that no template has any more.

use std::path::{Path, PathBuf};

/// The calls that answer a value out of a session.
const READS: [&str; 2] = [".evaluateExpr(", ".getVariable("];

/// The runtime's ways out of an engine, each bounded: a copy, and the two texts.
const WAYS_OUT: [&str; 3] = ["carriedOut(", "carriedOutJson(", "valueToWireString("];

/// The sites whose value takes no way out on its own line: the template, a piece of the
/// line only it holds, and where the value goes instead.
const JUDGED: [(&str, &str, &str); 9] = [
    (
        "scriptengine_helpers.kt.jinja2",
        "engine.setVariable(sid, \"{{ var.id }}\", engine.evaluateExpr(",
        "back into the session that gave it",
    ),
    (
        "scriptengine_helpers.kt.jinja2",
        "engine.evaluateExpr(sid, \"undefined\")",
        "nowhere: the value is not read",
    ),
    (
        "scriptengine_helpers.kt.jinja2",
        "val initResult_{{ dm_var.id | to_camel_case }} = engine.evaluateExpr(",
        "back into the session that gave it, on the next line",
    ),
    (
        "entry_exit_actions.kt.jinja2",
        "val v = engine.evaluateExpr(sid, {{ dm_var.expr | to_script_source_expr }})",
        "back into the session that gave it, on the next line",
    ),
    (
        "entry_exit_actions.kt.jinja2",
        "eng.evaluateExpr(sid, {{ inv.srcexpr | to_script_source_expr }})?.toString()",
        "a path, read as its text where it is evaluated",
    ),
    (
        "entry_exit_actions.kt.jinja2",
        "eng.evaluateExpr(sid, {{ inv.contentexpr | to_script_source_expr }})?.toString()",
        "a document, read as its text where it is evaluated",
    ),
    (
        "entry_exit_actions.kt.jinja2",
        "val contentResult = engineDD.evaluateExpr(",
        "`valueToJson`, which holds the bound, in the same `try`",
    ),
    (
        "send.kt.jinja2",
        ".evaluateExpr(scriptSessionId ?: error(",
        "`valueToJson`, which holds the bound, in the same `try`",
    ),
    (
        "cancel.kt.jinja2",
        "val v = engineCancel.evaluateExpr(",
        "a send id, read as its text in the same `try`",
    ),
];

/// A `<log>` writes a value for a reader and carries it nowhere; its line spells the
/// label too, so it is told by the print it stands in.
const LOG: &str = "println(";

fn templates() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build sits directly under the repository root")
        .join("tools/codegen/templates/kotlin");
    let mut found = Vec::new();
    let mut open = vec![root];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(&dir).expect("a template directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                open.push(path);
            } else if path.extension().is_some_and(|e| e == "jinja2") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// `line` as the Kotlin it emits: without the indentation a macro is handed.
fn emitted(line: &str) -> String {
    line.replace("{{ indent }}", "").trim().to_string()
}

/// Whether `line` emits no statement: blank, a comment, or a template statement.
fn says_nothing(line: &str) -> bool {
    line.is_empty()
        || line.starts_with("//")
        || line.starts_with('*')
        || line.starts_with("{%")
        || line.starts_with("{#")
}

/// Whether the statement at `index` is the first of a `try`.
fn opens_a_try(lines: &[&str], index: usize) -> bool {
    lines[..index]
        .iter()
        .rev()
        .map(|line| emitted(line))
        .find(|line| !says_nothing(line))
        .is_some_and(|line| line.ends_with("try {"))
}

#[test]
fn a_value_read_from_an_engine_leaves_it_where_it_is_read() {
    let mut carried = 0;
    let mut met = [0usize; JUDGED.len()];
    let mut faults = Vec::new();
    for path in templates() {
        let name = path
            .file_name()
            .expect("a template has a name")
            .to_string_lossy()
            .into_owned();
        let text = std::fs::read_to_string(&path).expect("a template is text");
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let here = emitted(line);
            if says_nothing(&here) || !READS.iter().any(|read| here.contains(read)) {
                continue;
            }
            let at = format!("{name}:{}: {here}", index + 1);
            if WAYS_OUT.iter().any(|way| here.contains(way)) {
                carried += 1;
                if !opens_a_try(&lines, index) {
                    faults.push(format!(
                        "no `try` catches a value that does not leave: {at}"
                    ));
                }
                continue;
            }
            if here.contains(LOG) {
                continue;
            }
            match JUDGED
                .iter()
                .position(|(file, piece, _)| *file == name && here.contains(piece))
            {
                Some(judged) => met[judged] += 1,
                None => faults.push(format!(
                    "a value is read from an engine and nothing says how it leaves: {at}"
                )),
            }
        }
    }
    for ((file, piece, why), met) in JUDGED.iter().zip(met) {
        if met == 0 {
            faults.push(format!(
                "{file} has no line `{piece}` any more, whose value went {why}"
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    // The params and the names of a namelist, of a send, an invoke of each kind and a
    // donedata, and the attributes of a send. A floor: a template that stopped being
    // read must not pass.
    assert!(
        carried >= 14,
        "only {carried} values leave an engine, so this reads other templates than it says"
    );
}
