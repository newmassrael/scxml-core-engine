// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The completeness condition of a seam's C11 body (docs/adr/0170, D5, and the
//! amendment of order step 4), read of the goto program the pinned CBMC's
//! `goto-cc` compiles the body and its harness into, as `goto-instrument
//! --show-goto-functions --json-ui` prints it: the program CBMC checks, so the
//! rule reads what is proved and no second reading of C.
//!
//! The functions of the body are those whose instructions come from the body's
//! files. Of each, the rule holds:
//!
//! - clause 1: every name it reads is a local it declares, a parameter of its
//!   own or a function it calls; a global or a static is refused;
//! - clause 2: no loop runs longer than the longest byte string or fixed array
//!   the seam holds, which the rule does not read: the harness unwinds every
//!   loop one step further and asserts that none goes on, so a longer loop
//!   fails its unwinding assertion;
//! - clause 3: each branch reads only what world calls answered and constants,
//!   through the locals that hold them, a loop's counter of constant steps
//!   among them; a branch an assertion fails through is no decision;
//! - clause 4: each call is a world call, a function of the body's files, a
//!   function of the seam's header, or `memcpy`, `memmove` or `memset`; a call
//!   through a pointer, and a function taken as a value, are refused;
//! - clause 5: nothing in C11 holds a body to one context, so each body is
//!   admitted with that premise, which the judge lists as unjudged.
//!
//! The rule reads each instruction's parts from its code as CBMC prints it,
//! and refuses an instruction printed without the code it carries: one read
//! as doing nothing would be admitted unread.
//!
//! An assumption of the body's, a name of the checker's and an instruction of
//! threads are refused beside them: each would make the harness's proof one of
//! another program (D3). The body defines each function the header asks of it
//! and no world call. Each refusal is one line: the body's file, the function
//! and the clause.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::forge::generator::SeamCNames;

/// The version of this rule, a part of every key a discharge of a C11 body is
/// kept under: a rule that admits otherwise is another key.
pub const RULE_VERSION: u32 = 2;

/// The functions of the C library a body may call: each copies or fills the
/// bytes it is given and decides nothing.
const LIBRARY: &[&str] = &["memcpy", "memmove", "memset"];

/// The function an assertion of the C library fails through, which CBMC reads
/// as an assertion.
const ASSERT_FAIL: &str = "__assert_fail";

/// The kinds of instruction of a goto program.
const KINDS: &[&str] = &[
    "GOTO",
    "ASSUME",
    "ASSERT",
    "OTHER",
    "SKIP",
    "START_THREAD",
    "END_THREAD",
    "LOCATION",
    "END_FUNCTION",
    "ATOMIC_BEGIN",
    "ATOMIC_END",
    "SET_RETURN_VALUE",
    "ASSIGN",
    "DECL",
    "DEAD",
    "FUNCTION_CALL",
    "THROW",
    "CATCH",
    "INCOMPLETE_GOTO",
    "NO_INSTRUCTION_TYPE",
];

/// The first word of the first line of `text` that is no comment.
fn first_word(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("//"))
        .and_then(|line| line.split_whitespace().next())
}

/// The kind of `instruction`: its `instructionId` where that is a kind, or the
/// first word of its printed form, as CBMC prints each kind.
fn kind_of(instruction: &Value) -> Option<&'static str> {
    let known = |word: &str| KINDS.iter().copied().find(|kind| *kind == word);
    if let Some(kind) = instruction
        .get("instructionId")
        .and_then(Value::as_str)
        .and_then(first_word)
        .and_then(known)
    {
        return Some(kind);
    }
    let word = instruction
        .get("instruction")
        .and_then(Value::as_str)
        .and_then(first_word)?;
    match word {
        "CALL" => Some("FUNCTION_CALL"),
        "IF" => Some("GOTO"),
        "SET" | "RETURN" => Some("SET_RETURN_VALUE"),
        other => known(other),
    }
}

/// The printed form of `instruction` on one line, which a refusal quotes.
fn printed(instruction: &Value) -> String {
    instruction
        .get("instruction")
        .and_then(Value::as_str)
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The line of the body `instruction` comes from, where CBMC says.
fn line_of(instruction: &Value) -> String {
    instruction
        .get("sourceLocation")
        .and_then(|at| at.get("line"))
        .map(|line| match line {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .unwrap_or_else(|| "?".to_string())
}

/// The file a source location names, joined to its working directory where it
/// is relative.
fn file_of(location: &Value) -> Option<PathBuf> {
    let file = location.get("file").and_then(Value::as_str)?;
    let path = Path::new(file);
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    let dir = location.get("workingDirectory").and_then(Value::as_str)?;
    Some(Path::new(dir).join(path))
}

/// `path` as the file system resolves it, or as it is written where it does
/// not.
fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// The `functions` of what `goto-instrument` printed, wherever the printed
/// document holds them.
fn functions_in(document: &Value) -> Option<&Vec<Value>> {
    match document {
        Value::Object(map) => {
            if let Some(Value::Array(functions)) = map.get("functions") {
                return Some(functions);
            }
            map.values().find_map(functions_in)
        }
        Value::Array(items) => items.iter().find_map(functions_in),
        _ => None,
    }
}

/// The value of the attribute `name` of an expression.
fn named<'v>(expr: &'v Value, name: &str) -> Option<&'v str> {
    expr.get("namedSub")?.get(name)?.get("id")?.as_str()
}

/// The operands of an expression.
fn operands(expr: &Value) -> &[Value] {
    expr.get("sub")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

/// The kind of an expression: `symbol`, `constant`, `member` and so on.
fn id_of(expr: &Value) -> &str {
    expr.get("id").and_then(Value::as_str).unwrap_or("")
}

/// Whether `expr` names a function: a symbol of code type.
fn is_function(expr: &Value) -> bool {
    id_of(expr) == "symbol" && named(expr, "type") == Some("code")
}

/// Whether `expr` is the truth value `value`; an absent guard is true.
fn is_truth(expr: Option<&Value>, value: &str) -> bool {
    match expr {
        None => value == "true",
        Some(expr) => id_of(expr) == "constant" && named(expr, "value") == Some(value),
    }
}

/// The symbol whose storage `expr` is a part of, through members and
/// indexes; None for a part reached through a pointer.
fn base_symbol(expr: &Value) -> Option<&str> {
    match id_of(expr) {
        "symbol" => named(expr, "identifier"),
        "member" | "index" | "typecast" => operands(expr).first().and_then(base_symbol),
        _ => None,
    }
}

/// What a value is read from, as clause 3 asks.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Atom {
    /// A constant, or what a world call answered.
    Clean,
    /// Anything else: a parameter, the body's state, a global, what another
    /// function answered.
    Other,
    /// A local of the function, as its definitions make it.
    Local(String),
}

/// One function of the body, as the rule reads it.
struct Function<'a> {
    name: &'a str,
    file: String,
    instructions: &'a [Value],
    /// The locals it declares.
    locals: BTreeSet<String>,
}

impl Function<'_> {
    /// Whether `id` is a parameter of the function: `<function>::<name>`.
    fn is_parameter(&self, id: &str) -> bool {
        id.strip_prefix(self.name)
            .and_then(|rest| rest.strip_prefix("::"))
            .is_some_and(|name| !name.is_empty() && !name.contains("::"))
    }

    /// The atoms `expr` is read from, into `into`.
    fn atoms(&self, expr: &Value, into: &mut Vec<Atom>) {
        match id_of(expr) {
            "symbol" => {
                let id = named(expr, "identifier").unwrap_or("");
                if self.locals.contains(id) {
                    into.push(Atom::Local(id.to_string()));
                } else {
                    into.push(Atom::Other);
                }
            }
            "constant" | "string_constant" => into.push(Atom::Clean),
            "dereference" | "side_effect" | "address_of" | "nondet_symbol" => {
                into.push(Atom::Other)
            }
            _ => {
                for operand in operands(expr) {
                    self.atoms(operand, into);
                }
            }
        }
    }
}

/// Whether one of `atoms` is read from what no world call answered, `other`
/// the locals that hold such a value.
fn reads_other(atoms: &[Atom], other: &BTreeSet<&str>) -> bool {
    atoms.iter().any(|atom| match atom {
        Atom::Clean => false,
        Atom::Other => true,
        Atom::Local(read) => other.contains(read.as_str()),
    })
}

/// Every symbol `expr` names, and whether each is a function's name, outside
/// the types it carries.
fn symbols<'v>(expr: &'v Value, into: &mut Vec<(&'v str, bool)>) {
    if id_of(expr) == "symbol" {
        if let Some(id) = named(expr, "identifier") {
            into.push((id, is_function(expr)));
        }
    }
    for operand in operands(expr) {
        symbols(operand, into);
    }
}

/// The symbols whose address `expr` takes.
fn addressed<'v>(expr: &'v Value, into: &mut Vec<&'v str>) {
    if id_of(expr) == "address_of" {
        if let Some(base) = operands(expr).first().and_then(base_symbol) {
            into.push(base);
        }
    }
    for operand in operands(expr) {
        addressed(operand, into);
    }
}

/// The kinds of instruction that carry their code, the parts the rule reads
/// of them; every other kind carries none, and a branch, an assumption and an
/// assertion their condition.
const CODED: &[&str] = &[
    "ASSIGN",
    "DECL",
    "DEAD",
    "FUNCTION_CALL",
    "SET_RETURN_VALUE",
    "OTHER",
];

/// The operands of an instruction, and its guard, as the pinned CBMC prints
/// them: the instruction's code under `code`, whose operands are its `sub`
/// (a call's the place its result goes to, the function it calls and its
/// arguments), and the condition of a branch, an assumption or an assertion
/// under `guard`.
fn parts(instruction: &Value) -> (&[Value], Option<&Value>) {
    (
        instruction.get("code").map_or(&[][..], operands),
        instruction.get("guard"),
    )
}

/// Whether the rule can read the parts of `instruction`, of kind `kind`: a
/// kind that carries its code has it printed, and a call has its three parts.
/// An instruction the rule cannot read is refused rather than read as one of
/// nothing, which would admit what it does unread.
fn readable(instruction: &Value, kind: &str) -> bool {
    if !CODED.contains(&kind) {
        return true;
    }
    let Some(code) = instruction.get("code") else {
        return false;
    };
    kind != "FUNCTION_CALL" || operands(code).len() == 3
}

/// The name of the function `callee` names, where it names one by its symbol.
fn callee_name(callee: Option<&Value>) -> Option<&str> {
    callee
        .filter(|callee| id_of(callee) == "symbol")
        .and_then(|callee| named(callee, "identifier"))
}

/// Judge the body whose files are `files` (each an absolute path, with the
/// name a refusal calls it by) in the goto program `goto-instrument` printed as
/// `printed_program`, against the names of the seam's header `names`. Every
/// refusal, one line each; none where the body is admitted.
pub fn judge(
    printed_program: &str,
    files: &[(PathBuf, String)],
    names: &SeamCNames,
) -> Vec<String> {
    let document: Value = match serde_json::from_str(printed_program) {
        Ok(document) => document,
        Err(e) => {
            return vec![format!(
                "the rule cannot read the goto program goto-instrument printed: {e}"
            )]
        }
    };
    let Some(all) = functions_in(&document) else {
        return vec![
            "the rule cannot read the goto program goto-instrument printed: it holds no functions"
                .to_string(),
        ];
    };
    let shown: BTreeMap<PathBuf, &str> = files
        .iter()
        .map(|(path, name)| (resolved(path), name.as_str()))
        .collect();
    let first_shown = files.first().map_or("the body", |(_, name)| name.as_str());

    // The functions of the body: those whose instructions come from its files.
    let mut body: Vec<Function<'_>> = Vec::new();
    for function in all {
        let Some(name) = function.get("name").and_then(Value::as_str) else {
            continue;
        };
        let instructions = function
            .get("instructions")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        let file = function
            .get("sourceLocation")
            .and_then(file_of)
            .or_else(|| {
                instructions
                    .iter()
                    .find_map(|i| i.get("sourceLocation").and_then(file_of))
            });
        let Some(file) = file.and_then(|file| shown.get(&resolved(&file)).copied()) else {
            continue;
        };
        let locals = instructions
            .iter()
            .filter(|i| kind_of(i) == Some("DECL"))
            .filter_map(|i| {
                parts(i)
                    .0
                    .first()
                    .and_then(|symbol| named(symbol, "identifier"))
            })
            .map(str::to_string)
            .collect();
        body.push(Function {
            name,
            file: file.to_string(),
            instructions,
            locals,
        });
    }

    let mut refusals = Vec::new();
    let defined: BTreeSet<&str> = body.iter().map(|f| f.name).collect();
    for wanted in &names.defined {
        if !defined.contains(wanted.as_str()) {
            refusals.push(format!(
                "{first_shown}: `{wanted}`: the header asks the body to define it, and no file of the body does"
            ));
        }
    }
    for call in &names.world_calls {
        if let Some(function) = body.iter().find(|f| f.name == call.as_str()) {
            refusals.push(format!(
                "{}: `{call}`: a world call is the world's, and the body defines it (D1)",
                function.file
            ));
        }
    }
    let callable: BTreeSet<&str> = names
        .world_calls
        .iter()
        .chain(&names.defined)
        .chain(&names.header)
        .map(String::as_str)
        .chain(defined.iter().copied())
        .chain(LIBRARY.iter().copied())
        .chain(std::iter::once(ASSERT_FAIL))
        .collect();
    let world: BTreeSet<&str> = names.world_calls.iter().map(String::as_str).collect();
    for function in &body {
        refusals.extend(judge_function(function, &callable, &world));
    }
    refusals
}

/// The refusals of one function of the body.
fn judge_function(
    function: &Function<'_>,
    callable: &BTreeSet<&str>,
    world: &BTreeSet<&str>,
) -> Vec<String> {
    let mut refusals = BTreeSet::new();
    let at = |instruction: &Value, clause: &str, what: String| {
        format!(
            "{}: {}: {clause}: at line {}, {what}",
            function.file,
            function.name,
            line_of(instruction)
        )
    };
    // Each local's definitions, each the atoms it is read from.
    let mut definitions: BTreeMap<String, Vec<Vec<Atom>>> = BTreeMap::new();
    // The kind of the instruction before, past the ones that do nothing, and
    // whether it was an assertion that fails.
    let mut after_failure = false;
    for instruction in function.instructions {
        let Some(kind) = kind_of(instruction) else {
            refusals.insert(at(
                instruction,
                "D5",
                format!(
                    "the rule cannot read the instruction `{}`",
                    printed(instruction)
                ),
            ));
            continue;
        };
        if !readable(instruction, kind) {
            refusals.insert(at(
                instruction,
                "D5",
                format!(
                    "the rule cannot read the instruction `{}`: CBMC did not print its code whole",
                    printed(instruction)
                ),
            ));
            continue;
        }
        let (ops, guard) = parts(instruction);
        let callee = if kind == "FUNCTION_CALL" {
            ops.get(1)
        } else {
            None
        };

        // Clause 1, and the checker's names (D3): what every operand and the
        // guard read. A function's name is read only as what a call calls
        // (clause 4).
        let mut read = Vec::new();
        for (n, operand) in ops.iter().enumerate() {
            if callee.is_some() && n == 1 {
                continue;
            }
            symbols(operand, &mut read);
        }
        if let Some(guard) = guard {
            symbols(guard, &mut read);
        }
        for (id, is_code) in read {
            let own = function.locals.contains(id)
                || function.is_parameter(id)
                || id.contains("#return_value");
            if is_code {
                refusals.insert(at(
                    instruction,
                    "clause 4",
                    format!("it takes the function `{id}` as a value"),
                ));
            } else if own {
                continue;
            } else if id.starts_with("__CPROVER") {
                refusals.insert(at(
                    instruction,
                    "D3",
                    format!("it reads `{id}`, a name of the checker's"),
                ));
            } else {
                refusals.insert(at(
                    instruction,
                    "clause 1",
                    format!("it reads `{id}`, a global or a static"),
                ));
            }
        }

        // A local whose address is taken is written where the rule does not
        // read: by the world call it is given to, which answers it, or by
        // anything else, which does not.
        let world_call = callee_name(callee).is_some_and(|name| world.contains(name));
        let mut taken = Vec::new();
        for operand in ops {
            addressed(operand, &mut taken);
        }
        for local in taken {
            if function.locals.contains(local) {
                let by = if world_call { Atom::Clean } else { Atom::Other };
                definitions
                    .entry(local.to_string())
                    .or_default()
                    .push(vec![by, Atom::Local(local.to_string())]);
            }
        }

        match kind {
            "START_THREAD" | "END_THREAD" | "ATOMIC_BEGIN" | "ATOMIC_END" => {
                refusals.insert(at(
                    instruction,
                    "clause 5",
                    "it starts or ends a thread, or an atomic section".to_string(),
                ));
            }
            "THROW" | "CATCH" | "INCOMPLETE_GOTO" | "NO_INSTRUCTION_TYPE" => {
                refusals.insert(at(
                    instruction,
                    "D5",
                    format!(
                        "the rule cannot read the instruction `{}`",
                        printed(instruction)
                    ),
                ));
            }
            // The end of a path an assertion failed on is no assumption.
            "ASSUME" if after_failure && is_truth(guard, "false") => {}
            "ASSUME" => {
                refusals.insert(at(
                    instruction,
                    "D3",
                    format!(
                        "it assumes `{}`, which the harness's proof would take on trust",
                        printed(instruction)
                    ),
                ));
            }
            "ASSIGN" => {
                if let (Some(lhs), Some(rhs)) = (ops.first(), ops.get(1)) {
                    if let Some(local) = base_symbol(lhs).filter(|id| function.locals.contains(*id))
                    {
                        let mut atoms = Vec::new();
                        function.atoms(rhs, &mut atoms);
                        if id_of(lhs) != "symbol" {
                            // A part of the local: the rest of it is kept, and
                            // an index chooses the part.
                            atoms.push(Atom::Local(local.to_string()));
                            function.atoms(lhs, &mut atoms);
                        }
                        definitions
                            .entry(local.to_string())
                            .or_default()
                            .push(atoms);
                    }
                }
            }
            "FUNCTION_CALL" => {
                match callee_name(callee) {
                    Some(name) if callable.contains(name) => {}
                    Some(name) => {
                        refusals.insert(at(
                            instruction,
                            "clause 4",
                            format!(
                                "it calls `{name}`, which is no world call, no function of the \
                                 body or of the seam's header, and no copy of bytes"
                            ),
                        ));
                    }
                    None => {
                        refusals.insert(at(
                            instruction,
                            "clause 4",
                            "it calls through a pointer".to_string(),
                        ));
                    }
                }
                if let Some(local) = ops
                    .first()
                    .and_then(base_symbol)
                    .filter(|id| function.locals.contains(*id))
                {
                    let mut atoms = vec![if world_call { Atom::Clean } else { Atom::Other }];
                    if ops.first().map(id_of) != Some("symbol") {
                        atoms.push(Atom::Local(local.to_string()));
                    }
                    definitions
                        .entry(local.to_string())
                        .or_default()
                        .push(atoms);
                }
            }
            _ => {}
        }
        after_failure = match kind {
            "ASSERT" => is_truth(guard, "false"),
            "SKIP" | "LOCATION" => after_failure,
            _ => false,
        };
    }

    // Clause 3: the locals that hold only what world calls answered and
    // constants are the greatest set closed under their definitions; a local
    // never defined holds no such value.
    let mut other: BTreeSet<&str> = function
        .locals
        .iter()
        .map(String::as_str)
        .filter(|local| !definitions.contains_key(*local))
        .collect();
    loop {
        let more: Vec<&str> = definitions
            .iter()
            .filter(|(local, _)| !other.contains(local.as_str()))
            .filter(|(_, defs)| defs.iter().any(|atoms| reads_other(atoms, &other)))
            .map(|(local, _)| local.as_str())
            .collect();
        if more.is_empty() {
            break;
        }
        other.extend(more);
    }
    for (n, instruction) in function.instructions.iter().enumerate() {
        if kind_of(instruction) != Some("GOTO") {
            continue;
        }
        let guard = instruction.get("guard");
        if is_truth(guard, "true") || is_truth(guard, "false") {
            continue;
        }
        if guards_an_assertion(&function.instructions[n + 1..]) {
            continue;
        }
        let mut atoms = Vec::new();
        if let Some(guard) = guard {
            function.atoms(guard, &mut atoms);
        }
        if reads_other(&atoms, &other) {
            refusals.insert(at(
                instruction,
                "clause 3",
                format!(
                    "it branches on what no world call answered: `{}`",
                    printed(instruction)
                ),
            ));
        }
    }
    refusals.into_iter().collect()
}

/// Whether the instructions after a branch, past the ones that do nothing,
/// begin with an assertion that fails: the branch is then the assertion's own
/// guard, and no decision of the body's.
fn guards_an_assertion(after: &[Value]) -> bool {
    for instruction in after {
        match kind_of(instruction) {
            Some("SKIP" | "LOCATION") => continue,
            Some("ASSERT") => return is_truth(instruction.get("guard"), "false"),
            Some("FUNCTION_CALL") => {
                return callee_name(parts(instruction).0.get(1)) == Some(ASSERT_FAIL)
            }
            _ => return false,
        }
    }
    false
}

/// The premise every admitted C11 body is judged under, which the judge lists
/// (docs/adr/0170, D5, clause 5, and the amendment of order step 4).
pub fn premise(file: &str) -> String {
    format!(
        "{file}: clause 5: the body is admitted as called from one context at a time, which \
         nothing in C11 holds it to"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FILE: &str = "/work/seams/p_body.c";
    const SHOWN: &str = "seams/p_body.c";

    fn sym(id: &str) -> Value {
        json!({"id": "symbol", "namedSub": {"identifier": {"id": id}, "type": {"id": "unsignedbv"}}})
    }

    fn function_sym(id: &str) -> Value {
        json!({"id": "symbol", "namedSub": {"identifier": {"id": id}, "type": {"id": "code"}}})
    }

    fn constant(value: &str) -> Value {
        json!({"id": "constant", "namedSub": {"value": {"id": value}, "type": {"id": "unsignedbv"}}})
    }

    fn located(kind: &str, line: u32, extra: Value) -> Value {
        let mut instruction = json!({
            "instructionId": kind,
            "instruction": kind,
            "sourceLocation": {"file": FILE, "line": line.to_string(), "workingDirectory": "/work"}
        });
        if let (Some(object), Value::Object(more)) = (instruction.as_object_mut(), extra) {
            object.extend(more);
        }
        instruction
    }

    /// The code of an instruction as CBMC prints it: the statement it is and
    /// its operands.
    fn code(statement: &str, sub: Vec<Value>) -> Value {
        json!({"code": {
            "id": "code",
            "namedSub": {"statement": {"id": statement}, "type": {"id": "empty"}},
            "sub": sub
        }})
    }

    fn call_of(lhs: Value, callee: Value, args: Vec<Value>, line: u32) -> Value {
        located(
            "FUNCTION_CALL",
            line,
            code(
                "function_call",
                vec![lhs, callee, json!({"id": "arguments", "sub": args})],
            ),
        )
    }

    fn call(lhs: Value, callee: &str, args: Vec<Value>, line: u32) -> Value {
        call_of(lhs, function_sym(callee), args, line)
    }

    fn assign(lhs: Value, rhs: Value, line: u32) -> Value {
        located("ASSIGN", line, code("assign", vec![lhs, rhs]))
    }

    fn branch(guard: Value, line: u32) -> Value {
        located("GOTO", line, json!({"guard": guard}))
    }

    fn compare(a: Value, b: Value) -> Value {
        json!({"id": "<", "sub": [a, b]})
    }

    fn decl(id: &str, line: u32) -> Value {
        located("DECL", line, code("decl", vec![sym(id)]))
    }

    fn names() -> SeamCNames {
        SeamCNames {
            prefix: "p".to_string(),
            world_calls: vec!["p_world_read".to_string()],
            defined: vec!["p_op".to_string(), "p_invariant".to_string()],
            header: Vec::new(),
        }
    }

    fn files() -> Vec<(PathBuf, String)> {
        vec![(PathBuf::from(FILE), SHOWN.to_string())]
    }

    /// A program of the body's two functions, `p_op` of `op`, and the world
    /// call the harness defines.
    fn program(op: Vec<Value>) -> String {
        json!([{"functions": [
            {"name": "p_op", "isBodyAvailable": true, "instructions": op},
            {"name": "p_invariant", "isBodyAvailable": true, "instructions": [
                located("SET_RETURN_VALUE", 20, code("return", vec![constant("true")])),
                located("END_FUNCTION", 21, json!({}))
            ]},
            {"name": "p_world_read", "isBodyAvailable": true, "instructions": [
                {"instructionId": "END_FUNCTION", "instruction": "END_FUNCTION",
                 "sourceLocation": {"file": "/tmp/harness.c", "line": "3"}}
            ]}
        ]}])
        .to_string()
    }

    fn judged(op: Vec<Value>) -> Vec<String> {
        judge(&program(op), &files(), &names())
    }

    /// Turns red if the rule refuses a body that branches only on what a world
    /// call answered and on a counter of constant steps (the `Atom::Clean` of
    /// a world call's result in `judge_function` read as `Atom::Other`).
    #[test]
    fn a_branch_on_a_world_result_and_a_constant_counter_is_admitted() {
        let refusals = judged(vec![
            decl("p_op::1::seen", 1),
            call(
                sym("p_op::1::seen"),
                "p_world_read",
                vec![sym("p_op::world")],
                2,
            ),
            branch(compare(sym("p_op::1::seen"), constant("3")), 3),
            decl("p_op::1::i", 4),
            assign(sym("p_op::1::i"), constant("0"), 4),
            branch(compare(sym("p_op::1::i"), constant("4")), 5),
            assign(
                sym("p_op::1::i"),
                json!({"id": "+", "sub": [sym("p_op::1::i"), constant("1")]}),
                6,
            ),
            located("END_FUNCTION", 7, json!({})),
        ]);
        assert_eq!(refusals, Vec::<String>::new());
    }

    /// Turns red if a branch on a local made of a parameter is admitted
    /// (clause 3; the `reads_other` check of a branch's guard dropped).
    #[test]
    fn a_branch_on_what_no_world_call_answered_is_refused() {
        let refusals = judged(vec![
            decl("p_op::1::copy", 1),
            assign(sym("p_op::1::copy"), sym("p_op::count"), 2),
            branch(compare(sym("p_op::1::copy"), constant("3")), 3),
            located("END_FUNCTION", 4, json!({})),
        ]);
        assert_eq!(refusals.len(), 1, "{refusals:?}");
        assert!(
            refusals[0].starts_with("seams/p_body.c: p_op: clause 3: at line 3, "),
            "{refusals:?}"
        );
    }

    /// Turns red if a static is admitted (clause 1), a call of a function
    /// outside the body, the header and the copies of bytes is admitted
    /// (clause 4), or an assumption is admitted (D3).
    #[test]
    fn a_static_a_foreign_call_and_an_assumption_are_refused() {
        let refusals = judged(vec![
            assign(sym("p_op::1::kept"), constant("1"), 1),
            call(json!({"id": "nil"}), "printf", vec![], 2),
            located(
                "ASSUME",
                3,
                json!({"guard": compare(sym("p_op::count"), constant("2"))}),
            ),
            located("END_FUNCTION", 4, json!({})),
        ]);
        let clauses: BTreeSet<&str> = refusals
            .iter()
            .map(|refusal| refusal.split(": ").nth(2).unwrap_or(""))
            .collect();
        assert_eq!(
            clauses,
            BTreeSet::from(["clause 1", "clause 4", "D3"]),
            "{refusals:?}"
        );
        assert_eq!(refusals.len(), 3, "{refusals:?}");
    }

    /// Turns red if a body that leaves a function of the header undefined, or
    /// defines a world call, is admitted.
    #[test]
    fn the_body_defines_what_the_header_asks_and_no_world_call() {
        let mut asked = names();
        asked.defined.push("p_init".to_string());
        assert_eq!(
            judge(
                &program(vec![located("END_FUNCTION", 1, json!({}))]),
                &files(),
                &asked
            ),
            ["seams/p_body.c: `p_init`: the header asks the body to define it, and no file of the body does"]
        );
        let world_in_body = json!([{"functions": [
            {"name": "p_op", "instructions": [located("END_FUNCTION", 1, json!({}))]},
            {"name": "p_invariant", "instructions": [located("END_FUNCTION", 2, json!({}))]},
            {"name": "p_world_read", "instructions": [located("END_FUNCTION", 3, json!({}))]}
        ]}])
        .to_string();
        assert_eq!(
            judge(&world_in_body, &files(), &names()),
            ["seams/p_body.c: `p_world_read`: a world call is the world's, and the body defines it (D1)"]
        );
    }

    /// The guard of an assertion is no decision of the body's. Turns red if
    /// the branch an assertion fails through is refused under clause 3
    /// (`guards_an_assertion` answering false).
    #[test]
    fn the_guard_of_an_assertion_is_no_branch() {
        let refusals = judged(vec![
            branch(compare(sym("p_op::count"), constant("2")), 1),
            located("ASSERT", 1, json!({"guard": constant("false")})),
            located("END_FUNCTION", 2, json!({})),
        ]);
        assert_eq!(refusals, Vec::<String>::new());
    }

    /// Turns red if the kind of an instruction is read from neither its id nor
    /// the first word CBMC prints of it.
    #[test]
    fn the_kind_of_an_instruction_is_read_from_its_id_or_its_print() {
        assert_eq!(kind_of(&json!({"instructionId": "ASSIGN"})), Some("ASSIGN"));
        assert_eq!(
            kind_of(
                &json!({"instructionId": "x", "instruction": "// 3 file a.c\n        CALL f()"})
            ),
            Some("FUNCTION_CALL")
        );
        assert_eq!(
            kind_of(&json!({"instruction": "IF !(x < 3) THEN GOTO 1"})),
            Some("GOTO")
        );
        assert_eq!(kind_of(&json!({"instruction": "FROB x"})), None);
    }

    /// A call by name, as the pinned CBMC prints it (its parts the `sub` of
    /// its `code`, under no other key), is admitted, and a call through a
    /// pointer is refused (clause 4). Turns red if `parts` reads an
    /// instruction's parts from any key but `code`: every call is then read
    /// as one through a pointer.
    #[test]
    fn a_call_is_read_from_the_code_cbmc_prints() {
        let result = "p_op::$tmp::return_value_p_world_read";
        let printed_call = json!({
            "instructionId": "FUNCTION_CALL",
            "locationNumber": 3,
            "sourceLocation": {
                "file": FILE,
                "line": "2",
                "function": "p_op",
                "workingDirectory": "/work"
            },
            "instruction": "// 3 file seams/p_body.c line 2 function p_op\n        CALL p_op::$tmp::return_value_p_world_read := p_world_read(p_op::world)\n",
            "code": {
                "id": "code",
                "namedSub": {"statement": {"id": "function_call"}, "type": {"id": "empty"}},
                "sub": [
                    sym(result),
                    function_sym("p_world_read"),
                    {"id": "arguments", "sub": [sym("p_op::world")]}
                ]
            }
        });
        let refusals = judged(vec![
            decl(result, 2),
            printed_call,
            located("SET_RETURN_VALUE", 2, code("return", vec![sym(result)])),
            located("END_FUNCTION", 3, json!({})),
        ]);
        assert_eq!(refusals, Vec::<String>::new());

        let through = judged(vec![
            call_of(
                json!({"id": "nil"}),
                json!({"id": "dereference", "sub": [sym("p_op::hook")]}),
                vec![],
                1,
            ),
            located("END_FUNCTION", 2, json!({})),
        ]);
        assert_eq!(
            through,
            ["seams/p_body.c: p_op: clause 4: at line 1, it calls through a pointer"]
        );
    }

    /// An instruction that carries its code, printed without it or a call
    /// printed without its three parts, is refused rather than read as one
    /// that does nothing. Turns red if `readable` answers true of it.
    #[test]
    fn an_instruction_printed_without_its_code_is_refused() {
        let refusals = judged(vec![
            located(
                "FUNCTION_CALL",
                1,
                json!({"operands": [{"id": "nil"}, function_sym("p_world_read")]}),
            ),
            located("ASSIGN", 2, json!({})),
            located(
                "FUNCTION_CALL",
                3,
                code("function_call", vec![json!({"id": "nil"})]),
            ),
            located("END_FUNCTION", 4, json!({})),
        ]);
        assert_eq!(refusals.len(), 3, "{refusals:?}");
        assert!(
            refusals.iter().all(|refusal| refusal.contains(": D5: ")
                && refusal.ends_with("CBMC did not print its code whole")),
            "{refusals:?}"
        );
    }
}
