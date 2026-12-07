// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The words of a TLA+ module, as far as the judge of theorems reads them
//! (docs/adr/0179, D3 and D4): the names a module defines, the variables and
//! constants it declares, the modules it extends or instantiates, and what in
//! it takes a formula on trust.
//!
//! This is a reading of words and not of formulas. The judge never reads the
//! shape of `Next` or of an invariant from a module (ADR 0179, "Alternatives
//! rejected": a second parser of TLA+ would be a second reading of the
//! language); the manifest declares them, and tlapm proves the declaration in
//! the case split it checks. What is read here is what a word alone decides:
//! that a name the manifest uses is defined, with the number of arguments the
//! manifest gives it, that no `OMITTED`, `AXIOM` or `ASSUME` outside the
//! assumptions module stands in a module of a theorem, and the words of each
//! definition, which the judge compares with the words of the conjunction a
//! theorem declares its invariant to be (docs/adr/0221, D1): words compared,
//! never a formula parsed, so the layout of the conjunction stays tlapm's to
//! read. Comments and strings are no words, so a comment that says
//! `OMITTED` is no omission.
//!
//! The words follow the lexical grammar of TLA+ (Lamport, Specifying Systems,
//! 2002, chapter 15.1, and the proof language of TLA+2): nested block comments
//! `(* .. *)`, line comments `\*`, strings, a module opened by a line of four
//! or more dashes and `MODULE` and closed by four or more `=`, and the step
//! labels of a proof, `<1>`, `<1>2.`, `<*>`.

use std::collections::{BTreeMap, BTreeSet};

/// One word of a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// A name, a keyword or a number.
    Word(String),
    /// An operator spelled with a backslash: `\in`, `\A`, `\cup`.
    Backslash(String),
    /// The label of a step of a proof: `<1>`, `<1>2.`, `<2>a`, `<*>`.
    Label(String),
    /// A string, as it is written: its quotes and what they hold.
    Text(String),
    /// A line of four or more dashes: a module's header or a separator.
    Dashes,
    /// A line of four or more `=`: the end of a module.
    Closes,
    /// Any other symbol; `==` is one.
    Symbol(String),
}

/// A word and the line it starts on, counted from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexeme {
    pub token: Token,
    pub line: usize,
}

/// Every word of `text`, comments and space left out.
pub fn lex(text: &str) -> Vec<Lexeme> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    let mut line = 1;
    let run_of = |at: usize, of: char| chars[at..].iter().take_while(|c| **c == of).count();
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        let start = line;
        let mut push = |token: Token| out.push(Lexeme { token, line: start });
        if c == '\n' {
            line += 1;
            at += 1;
        } else if c.is_whitespace() {
            at += 1;
        } else if c == '(' && next == Some('*') {
            let mut depth = 0usize;
            while at < chars.len() {
                if chars[at] == '(' && chars.get(at + 1) == Some(&'*') {
                    depth += 1;
                    at += 2;
                } else if chars[at] == '*' && chars.get(at + 1) == Some(&')') {
                    depth -= 1;
                    at += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if chars[at] == '\n' {
                        line += 1;
                    }
                    at += 1;
                }
            }
        } else if c == '\\' && next == Some('*') {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
        } else if c == '"' {
            let begins = at;
            at += 1;
            while at < chars.len() && chars[at] != '"' {
                if chars[at] == '\\' {
                    at += 1;
                }
                if chars.get(at) == Some(&'\n') {
                    line += 1;
                }
                at += 1;
            }
            at += 1;
            push(Token::Text(
                chars[begins..at.min(chars.len())].iter().collect(),
            ));
        } else if c == '-' && run_of(at, '-') >= 4 {
            at += run_of(at, '-');
            push(Token::Dashes);
        } else if c == '=' && run_of(at, '=') >= 4 {
            at += run_of(at, '=');
            push(Token::Closes);
        } else if let Some((label, end)) = step_label(&chars, at) {
            at = end;
            push(Token::Label(label));
        } else if c.is_alphanumeric() || c == '_' {
            let end = at
                + chars[at..]
                    .iter()
                    .take_while(|c| c.is_alphanumeric() || **c == '_')
                    .count();
            push(Token::Word(chars[at..end].iter().collect()));
            at = end;
        } else if c == '\\' && next.is_some_and(|n| n.is_ascii_alphabetic()) {
            let end = at
                + 1
                + chars[at + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .count();
            push(Token::Backslash(chars[at..end].iter().collect()));
            at = end;
        } else if c == '=' && next == Some('=') {
            at += 2;
            push(Token::Symbol("==".to_string()));
        } else {
            at += 1;
            push(Token::Symbol(c.to_string()));
        }
    }
    out
}

/// The step label at `at`, and where it ends: `<`, a level (digits, `*` or
/// `+`), `>`, a name of letters and digits, and dots.
fn step_label(chars: &[char], at: usize) -> Option<(String, usize)> {
    if chars.get(at) != Some(&'<') {
        return None;
    }
    let mut end = at + 1;
    match chars.get(end) {
        Some('*') | Some('+') => end += 1,
        Some(c) if c.is_ascii_digit() => {
            end += chars[end..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .count();
        }
        _ => return None,
    }
    if chars.get(end) != Some(&'>') {
        return None;
    }
    end += 1;
    end += chars[end..]
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || **c == '_')
        .count();
    end += chars[end..].iter().take_while(|c| **c == '.').count();
    Some((chars[at..end].iter().collect(), end))
}

/// A definition of a module: how many arguments it takes, and the line it is
/// on. A function defined `f[x \in S] == ..` takes none: it is applied with
/// brackets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub arity: usize,
    pub line: usize,
}

/// Something a module takes on trust (ADR 0179, D4): the word and its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trusted {
    pub word: String,
    pub line: usize,
}

/// What the judge reads of one module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Module {
    /// The name its header gives it, when it has one.
    pub name: Option<String>,
    /// The modules it extends, in order.
    pub extends: Vec<String>,
    /// The modules it instantiates.
    pub instances: Vec<String>,
    /// The module each definition `P == INSTANCE M ..` instantiates, by the
    /// name it defines, so `P!Init` is read as `M`'s `Init`.
    pub instantiated: BTreeMap<String, String>,
    /// The operators it defines, by name.
    pub definitions: BTreeMap<String, Definition>,
    /// The words of each operator's definition after its `==`, by name, up
    /// to the unit of the module that follows it.
    pub bodies: BTreeMap<String, Vec<Token>>,
    /// The names it gives its theorems and assumptions (`THEOREM T == ..`,
    /// `ASSUME A == ..`), which a proof cites as facts.
    pub facts: BTreeSet<String>,
    /// The variables it declares, in order.
    pub variables: Vec<String>,
    /// The constants it declares, in order.
    pub constants: Vec<String>,
    /// Every `OMITTED` and `AXIOM`, wherever it stands.
    pub omissions: Vec<Trusted>,
    /// Every `ASSUME` and `ASSUMPTION` that stands as a unit of the module,
    /// and not as the hypotheses of a theorem or a step.
    pub assumptions: Vec<Trusted>,
}

/// The words a theorem or a step stands before when its `ASSUME` opens
/// hypotheses and not a unit of the module.
const BEFORE_HYPOTHESES: &[&str] = &[
    "THEOREM",
    "LEMMA",
    "PROPOSITION",
    "COROLLARY",
    "SUFFICES",
    "ASSUME",
    "PROVE",
];

/// The words that name the fact a theorem or an assumption states.
const NAMING_A_FACT: &[&str] = &[
    "THEOREM",
    "LEMMA",
    "PROPOSITION",
    "COROLLARY",
    "ASSUME",
    "ASSUMPTION",
    "AXIOM",
];

fn word(lexeme: Option<&Lexeme>) -> Option<&str> {
    match lexeme.map(|l| &l.token) {
        Some(Token::Word(w)) => Some(w.as_str()),
        _ => None,
    }
}

fn symbol(lexeme: Option<&Lexeme>) -> Option<&str> {
    match lexeme.map(|l| &l.token) {
        Some(Token::Symbol(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// Read one module's text: the first module it holds, from its header to the
/// `====` that closes it. A module nested inside it is scanned for what it
/// takes on trust, and none of its names are the outer module's.
pub fn read(text: &str) -> Module {
    let words = lex(text);
    let mut module = Module::default();
    let opens = (0..words.len())
        .find(|&at| words[at].token == Token::Dashes && word(words.get(at + 1)) == Some("MODULE"));
    let Some(opens) = opens else {
        return module;
    };
    module.name = word(words.get(opens + 2)).map(str::to_string);
    let mut depth = 1usize;
    let mut at = opens + 3;
    if words.get(at).map(|l| &l.token) == Some(&Token::Dashes) {
        at += 1;
    }
    let mut body: Vec<(usize, &Lexeme)> = Vec::new();
    while at < words.len() {
        let lexeme = &words[at];
        if lexeme.token == Token::Dashes && word(words.get(at + 1)) == Some("MODULE") {
            depth += 1;
            at += 3;
            continue;
        }
        if lexeme.token == Token::Closes {
            depth -= 1;
            if depth == 0 {
                break;
            }
            at += 1;
            continue;
        }
        body.push((depth, lexeme));
        at += 1;
    }
    let outer: Vec<&Lexeme> = body
        .iter()
        .filter(|(depth, _)| *depth == 1)
        .map(|(_, l)| *l)
        .collect();
    for (_, lexeme) in &body {
        if let Token::Word(w) = &lexeme.token {
            if w == "OMITTED" || w == "AXIOM" {
                module.omissions.push(Trusted {
                    word: w.clone(),
                    line: lexeme.line,
                });
            }
        }
    }
    let mut let_depth = 0usize;
    let mut heads: Vec<Head> = Vec::new();
    for (at, here) in outer.iter().copied().enumerate() {
        let before = at.checked_sub(1).map(|b| outer[b]);
        match &here.token {
            Token::Word(w) if w == "ASSUME" || w == "ASSUMPTION" => {
                let hypotheses = matches!(before.map(|l| &l.token), Some(Token::Label(_)))
                    || word(before).is_some_and(|b| BEFORE_HYPOTHESES.contains(&b))
                    || symbol(before).is_some_and(|b| ["==", ",", "("].contains(&b));
                if !hypotheses || w == "ASSUMPTION" {
                    module.assumptions.push(Trusted {
                        word: w.clone(),
                        line: here.line,
                    });
                }
            }
            Token::Word(w) if w == "LET" => let_depth += 1,
            Token::Word(w) if w == "IN" => let_depth = let_depth.saturating_sub(1),
            Token::Word(w) if w == "EXTENDS" => {
                module.extends.extend(listed_names(&outer[at + 1..]));
            }
            Token::Word(w) if w == "INSTANCE" => {
                if let Some(name) = word(outer.get(at + 1).copied()) {
                    module.instances.push(name.to_string());
                }
            }
            Token::Word(w) if w == "VARIABLE" || w == "VARIABLES" => {
                module.variables.extend(listed_names(&outer[at + 1..]));
            }
            Token::Word(w) if w == "CONSTANT" || w == "CONSTANTS" => {
                module.constants.extend(listed_names(&outer[at + 1..]));
            }
            Token::Symbol(s) if s == "==" && let_depth == 0 => {
                if let Some((name, arity, named_at)) = defined_before(&outer, at) {
                    let introduced = named_at
                        .checked_sub(1)
                        .and_then(|b| word(outer.get(b).copied()));
                    let fact = introduced.is_some_and(|w| NAMING_A_FACT.contains(&w));
                    let previous = heads.last().map(|head| head.equals);
                    heads.push(Head {
                        start: head_start(&outer, named_at, previous),
                        equals: at,
                        name: (!fact).then(|| name.clone()),
                    });
                    if fact {
                        module.facts.insert(name);
                    } else {
                        if let (Some("INSTANCE"), Some(instantiated)) = (
                            word(outer.get(at + 1).copied()),
                            word(outer.get(at + 2).copied()),
                        ) {
                            module
                                .instantiated
                                .insert(name.clone(), instantiated.to_string());
                        }
                        module.definitions.entry(name).or_insert(Definition {
                            arity,
                            line: outer[named_at].line,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    for (at, head) in heads.iter().enumerate() {
        let Some(name) = &head.name else {
            continue;
        };
        let next = heads
            .get(at + 1)
            .map_or(outer.len(), |next| next.start)
            .max(head.equals + 1);
        let end = body_end(&outer, head.equals + 1, next);
        module.bodies.entry(name.clone()).or_insert_with(|| {
            outer[head.equals + 1..end]
                .iter()
                .map(|lexeme| lexeme.token.clone())
                .collect()
        });
    }
    module
}

/// Where a definition or a named fact of a module begins, where its `==`
/// stands, and the name it defines where it is a definition.
struct Head {
    start: usize,
    equals: usize,
    name: Option<String>,
}

/// The words that begin a unit of a module, which ends the definition before
/// it.
const UNIT_WORDS: &[&str] = &[
    "THEOREM",
    "LEMMA",
    "PROPOSITION",
    "COROLLARY",
    "ASSUME",
    "ASSUMPTION",
    "AXIOM",
    "VARIABLE",
    "VARIABLES",
    "CONSTANT",
    "CONSTANTS",
    "RECURSIVE",
    "LOCAL",
    "USE",
    "HIDE",
    "EXTENDS",
    "INSTANCE",
];

/// Where the unit whose name stands at `named_at` begins: the first word of
/// the name's line past the `==` of the unit before it (`previous`), so what
/// stands before the name on its line (`LOCAL`, `THEOREM`, the left operand
/// of an infix definition) is no word of the definition before.
fn head_start(words: &[&Lexeme], named_at: usize, previous: Option<usize>) -> usize {
    let line = words[named_at].line;
    let mut start = named_at;
    while start > 0
        && previous.is_none_or(|equals| start - 1 > equals)
        && words[start - 1].line == line
    {
        start -= 1;
    }
    start
}

/// Where the definition whose words begin at `from` ends, at `next` at the
/// latest: at a line of dashes, or at a word that begins a unit of the module
/// outside a `LET`.
fn body_end(words: &[&Lexeme], from: usize, next: usize) -> usize {
    let mut let_depth = 0usize;
    for (at, lexeme) in words.iter().copied().enumerate().take(next).skip(from) {
        if lexeme.token == Token::Dashes {
            return at;
        }
        match word(Some(lexeme)) {
            Some("LET") => let_depth += 1,
            Some("IN") => let_depth = let_depth.saturating_sub(1),
            Some(unit) if let_depth == 0 && at > from && UNIT_WORDS.contains(&unit) => {
                return at;
            }
            _ => {}
        }
    }
    next
}

/// The names of a list `A, B(_), C` at the start of `words`: each name, its
/// arguments when it declares some, and a comma before the next.
fn listed_names(words: &[&Lexeme]) -> Vec<String> {
    let mut names = Vec::new();
    let mut at = 0;
    while let Some(name) = word(words.get(at).copied()) {
        names.push(name.to_string());
        at += 1;
        if symbol(words.get(at).copied()) == Some("(") {
            at = matching_forward(words, at) + 1;
        }
        if symbol(words.get(at).copied()) != Some(",") {
            break;
        }
        at += 1;
    }
    names
}

/// Where the bracket that `words[open]` opens closes, or the end.
fn matching_forward(words: &[&Lexeme], open: usize) -> usize {
    let mut depth = 0usize;
    for (at, lexeme) in words.iter().enumerate().skip(open) {
        match symbol(Some(lexeme)) {
            Some("(") | Some("[") => depth += 1,
            Some(")") | Some("]") => {
                depth -= 1;
                if depth == 0 {
                    return at;
                }
            }
            _ => {}
        }
    }
    words.len()
}

/// The name a definition whose `==` is at `at` defines, the arguments it
/// takes and where its name stands: `Name ==`, `Name(a, b) ==` or
/// `Name[x \in S] ==`.
fn defined_before(words: &[&Lexeme], at: usize) -> Option<(String, usize, usize)> {
    let before = at.checked_sub(1)?;
    match symbol(Some(words[before])) {
        Some(close @ (")" | "]")) => {
            let open = if close == ")" { "(" } else { "[" };
            let mut depth = 0usize;
            let mut commas = 0usize;
            let mut cursor = before;
            loop {
                match symbol(Some(words[cursor])) {
                    Some(")") | Some("]") => depth += 1,
                    Some(s @ ("(" | "[")) => {
                        depth -= 1;
                        if depth == 0 {
                            if s != open {
                                return None;
                            }
                            break;
                        }
                    }
                    Some(",") if depth == 1 => commas += 1,
                    _ => {}
                }
                cursor = cursor.checked_sub(1)?;
            }
            let named_at = cursor.checked_sub(1)?;
            let name = word(Some(words[named_at]))?;
            let empty = cursor + 1 == before;
            let arity = if close == "]" || empty { 0 } else { commas + 1 };
            Some((name.to_string(), arity, named_at))
        }
        _ => word(Some(words[before])).map(|name| (name.to_string(), 0, before)),
    }
}

/// The words that open a theorem.
const THEOREM_WORDS: &[&str] = &["THEOREM", "LEMMA", "PROPOSITION", "COROLLARY"];

/// The words a step label stands after when it is cited and does not begin a
/// step: `BY <1>1,\n  <1>2`.
const CITING: &[&str] = &["BY", "USE", "HIDE", "DEF", "DEFS"];

/// Where a line of a module stands in its proofs: the theorem it is part of,
/// by its name (or the line it opens on, where it has none), and the last step
/// begun at or before the line, by its label.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub theorem: Option<String>,
    pub step: Option<String>,
}

/// The place of `line` in the proofs of `text`, which names an obligation a
/// prover reports by its line: a label begins a step where it is the first
/// word of its line and is not cited by the word before it.
pub fn place_of(text: &str, line: usize) -> Place {
    let words = lex(text);
    let mut place = Place::default();
    for (at, lexeme) in words.iter().enumerate() {
        if lexeme.line > line {
            break;
        }
        match &lexeme.token {
            Token::Word(w) if THEOREM_WORDS.contains(&w.as_str()) => {
                place.theorem = match (word(words.get(at + 1)), symbol(words.get(at + 2))) {
                    (Some(name), Some("==")) => Some(name.to_string()),
                    _ => Some(format!("at line {}", lexeme.line)),
                };
                place.step = None;
            }
            Token::Label(label) => {
                let before = at.checked_sub(1).map(|b| &words[b]);
                let begins = before.is_none_or(|before| {
                    before.line < lexeme.line
                        && symbol(Some(before)) != Some(",")
                        && !word(Some(before)).is_some_and(|w| CITING.contains(&w))
                });
                if begins {
                    place.step = Some(label.clone());
                }
            }
            _ => {}
        }
    }
    place
}

/// The modules `start` reads, itself first, by `EXTENDS` and `INSTANCE`,
/// among `modules` (those the judge holds the text of); a module it names
/// that is not among them is a standard module of the tool, and is left out.
pub fn closure(start: &str, modules: &BTreeMap<String, Module>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut waiting = vec![start.to_string()];
    while let Some(name) = waiting.pop() {
        if seen.contains(&name) {
            continue;
        }
        let Some(module) = modules.get(&name) else {
            continue;
        };
        seen.push(name);
        for named in module.extends.iter().chain(&module.instances).rev() {
            if !seen.contains(named) {
                waiting.push(named.clone());
            }
        }
    }
    seen
}

/// The modules whose names `start` reads with no prefix, itself first, among
/// `modules`: those it extends and those it instantiates under no name
/// (`INSTANCE M`), and theirs. A module instantiated under a name alone
/// (`P == INSTANCE M`) is read as `P!..` and is left out; so is a standard
/// module of the tool, as [`closure`] leaves it out. A module instantiated in
/// a `LET` is taken to be read with no prefix: the words do not say under
/// what name it is.
pub fn in_scope(start: &str, modules: &BTreeMap<String, Module>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut waiting = vec![start.to_string()];
    while let Some(name) = waiting.pop() {
        if seen.contains(&name) {
            continue;
        }
        let Some(module) = modules.get(&name) else {
            continue;
        };
        seen.push(name);
        let unnamed = module.instances.iter().filter(|instantiated| {
            let written = module
                .instances
                .iter()
                .filter(|m| m == instantiated)
                .count();
            let named = module
                .instantiated
                .values()
                .filter(|m| m == instantiated)
                .count();
            written > named
        });
        for named in module.extends.iter().chain(unnamed).rev() {
            if !seen.contains(named) {
                waiting.push(named.clone());
            }
        }
    }
    seen
}

/// The brackets that close what a definition opened: a line that starts with
/// one is the definition's, as `>>` is where a table's rows end.
const CLOSERS: [char; 4] = ['>', ']', '}', ')'];

/// One operator a module defines at the start of a line, as a proof states
/// its definition: its name, its parameters, and the text after its `==`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    pub name: String,
    pub params: Vec<String>,
    pub text: String,
}

/// Each operator the module of `text` defines with a head that starts a
/// line, `Name == ..` or `Name(a, b) == ..`, in the order it defines them,
/// each with the text of its definition: from after its `==` to the last
/// line before one that starts in the first column (a line that starts with
/// a closing bracket, `>>`, `]`, `}` or `)`, starts no definition and is the
/// definition's), each line at the column it stands at (its first one too),
/// so that a list of bullets in it is read as it is in the module. The definitions are those [`read`] finds; a
/// function `f[x \in S] == ..`, an operator of operators `F(G(_)) == ..`,
/// an instance and a head that does not start its line are none of these.
pub fn bodies(text: &str) -> Vec<Body> {
    let module = read(text);
    let lines: Vec<&str> = text.lines().collect();
    let mut found: Vec<(usize, Body)> = Vec::new();
    for (name, definition) in &module.definitions {
        if module.instantiated.contains_key(name) {
            continue;
        }
        let Some(line) = definition.line.checked_sub(1).and_then(|at| lines.get(at)) else {
            continue;
        };
        let Some(head_end) = line.find("==") else {
            continue;
        };
        let head = line[..head_end].trim_end();
        let params: Vec<String> = if head == name {
            Vec::new()
        } else {
            let Some(inner) = head
                .strip_prefix(name.as_str())
                .and_then(|rest| rest.strip_prefix('('))
                .and_then(|rest| rest.strip_suffix(')'))
            else {
                continue;
            };
            let params: Vec<String> = inner.split(',').map(|p| p.trim().to_string()).collect();
            let named = |p: &String| {
                p != "_" && !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_')
            };
            if !params.iter().all(named) {
                continue;
            }
            params
        };
        let rest = &line[head_end + 2..];
        let lead = rest.len() - rest.trim_start().len();
        let column = line[..head_end + 2 + lead].chars().count();
        let mut kept: Vec<String> = Vec::new();
        if !rest.trim().is_empty() {
            kept.push(format!("{}{}", " ".repeat(column), rest.trim()));
        }
        for next in &lines[definition.line..] {
            if next.starts_with(|c: char| !c.is_whitespace() && !CLOSERS.contains(&c)) {
                break;
            }
            kept.push(next.trim_end().to_string());
        }
        while kept.last().is_some_and(|line| line.trim().is_empty()) {
            kept.pop();
        }
        found.push((
            definition.line,
            Body {
                name: name.clone(),
                params,
                text: kept.join("\n"),
            },
        ));
    }
    found.sort_by_key(|(line, _)| *line);
    found.into_iter().map(|(_, body)| body).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "Text before the module is no part of it: AXIOM\n\
        ---- MODULE M ----\n\
        EXTENDS Naturals, FiniteSets, Lib\n\
        CONSTANTS Procs, Free, Op(_, _)\n\
        VARIABLES pc,\n    lock\n\
        (* AXIOM in a comment (* nested OMITTED *) still a comment *)\n\
        \\* OMITTED in a line comment\n\
        Note == \"OMITTED in a string\"\n\
        vars == <<pc, lock>>\n\
        Acquire(p) == /\\ pc[p] = \"idle\"\n    /\\ LET q == p IN q = p\n\
        Both(p, q) == p = q\n\
        f[x \\in Procs] == x\n\
        Inst == INSTANCE Other WITH lock <- lock\n\
        ASSUME Assumptions == Free \\notin Procs\n\
        ASSUME Free # 0\n\
        THEOREM Safe == ASSUME NEW p \\in Procs PROVE p = p\n\
        <1>1. ASSUME NEW q PROVE q = q\n  OBVIOUS\n\
        <1>2. SUFFICES ASSUME TRUE PROVE TRUE\n  PROOF OMITTED\n\
        <1>. QED OBVIOUS\n\
        AXIOM Taken == TRUE\n\
        ====\n\
        After the module: ASSUME OMITTED\n";

    #[test]
    fn the_words_of_a_module_are_read_without_its_comments_and_strings() {
        let module = read(MODEL);
        assert_eq!(module.name.as_deref(), Some("M"));
        assert_eq!(module.extends, ["Naturals", "FiniteSets", "Lib"]);
        assert_eq!(module.instances, ["Other"]);
        assert_eq!(module.variables, ["pc", "lock"]);
        assert_eq!(module.constants, ["Procs", "Free", "Op"]);
        let arity = |name: &str| module.definitions.get(name).map(|d| d.arity);
        assert_eq!(arity("Acquire"), Some(1));
        assert_eq!(arity("Both"), Some(2));
        assert_eq!(
            arity("f"),
            Some(0),
            "a function takes its argument in brackets"
        );
        assert_eq!(arity("vars"), Some(0));
        assert_eq!(arity("Inst"), Some(0));
        assert_eq!(
            arity("q"),
            None,
            "a name a LET defines is no definition of the module"
        );
        assert!(module.facts.contains("Assumptions") && module.facts.contains("Safe"));
        assert!(module.facts.contains("Taken"));
        assert!(!module.definitions.contains_key("Safe"));
    }

    /// Turns red if an omission in a comment, a string or outside the module
    /// is counted, or one in the proof is missed, or the hypotheses of a
    /// theorem or a step are taken for an assumption of the module.
    #[test]
    fn what_a_module_takes_on_trust_is_found_where_it_stands() {
        let module = read(MODEL);
        let omissions: Vec<(&str, usize)> = module
            .omissions
            .iter()
            .map(|t| (t.word.as_str(), t.line))
            .collect();
        assert_eq!(omissions, [("OMITTED", 22), ("AXIOM", 24)]);
        let assumptions: Vec<usize> = module.assumptions.iter().map(|t| t.line).collect();
        assert_eq!(assumptions, [16, 17]);
    }

    /// Turns red if a definition by `INSTANCE` is not read as the module it
    /// instantiates, or one by another expression is.
    #[test]
    fn a_definition_by_instance_names_the_module_it_instantiates() {
        let module = read(MODEL);
        assert_eq!(
            module.instantiated,
            BTreeMap::from([("Inst".to_string(), "Other".to_string())])
        );
    }

    /// Turns red if the words of a definition run past the unit that follows
    /// it, end inside a `LET`, take in the name of the next definition, or if
    /// a name a `LET` defines or a theorem is given words of its own.
    #[test]
    fn the_words_of_a_definition_end_where_the_next_unit_begins() {
        let module = read(MODEL);
        let words = |name: &str| module.bodies.get(name).cloned().unwrap_or_default();
        let named = |text: &str| Token::Word(text.to_string());
        assert_eq!(
            words("Both"),
            [named("p"), Token::Symbol("=".to_string()), named("q")]
        );
        let acquire = words("Acquire");
        assert_eq!(acquire.last(), Some(&named("p")), "{acquire:?}");
        assert!(acquire.contains(&named("LET")), "{acquire:?}");
        assert!(!acquire.contains(&named("Both")), "{acquire:?}");
        let instance = words("Inst");
        assert_eq!(instance.first(), Some(&named("INSTANCE")), "{instance:?}");
        assert_eq!(instance.last(), Some(&named("lock")), "{instance:?}");
        assert!(!module.bodies.contains_key("q"));
        assert!(!module.bodies.contains_key("Safe"));
    }

    /// Turns red if a line is placed in another theorem than the one it is
    /// part of, or in a step that a citation names and that does not begin
    /// there.
    #[test]
    fn a_line_is_placed_in_its_theorem_and_its_step() {
        let text = "---- MODULE P ----\n\
            THEOREM First == TRUE\n\
            <1>1. TRUE\n  OBVIOUS\n\
            <1>2. QED\n  BY <1>1,\n     <1>1\n\
            LEMMA TRUE\n\
            <1>1. QED OBVIOUS\n\
            ====\n";
        let at = |line: usize| {
            let place = place_of(text, line);
            (place.theorem, place.step)
        };
        let some = |s: &str| Some(s.to_string());
        assert_eq!(at(1), (None, None));
        assert_eq!(at(2), (some("First"), None));
        assert_eq!(at(4), (some("First"), some("<1>1.")));
        assert_eq!(
            at(7),
            (some("First"), some("<1>2.")),
            "a cited label begins no step"
        );
        assert_eq!(at(9), (some("at line 8"), some("<1>1.")));
    }

    #[test]
    fn a_step_label_is_one_word_and_a_tuple_is_none() {
        let labels: Vec<Token> = lex("<1> <1>2. <2>a <*> <+> << x >> a<b")
            .into_iter()
            .map(|l| l.token)
            .filter(|t| matches!(t, Token::Label(_)))
            .collect();
        assert_eq!(
            labels,
            ["<1>", "<1>2.", "<2>a", "<*>", "<+>"].map(|l| Token::Label(l.to_string()))
        );
    }

    #[test]
    fn a_module_reads_the_modules_it_extends_and_instantiates_and_no_standard_one() {
        let modules: BTreeMap<String, Module> = [
            ("Top", "---- MODULE Top ----\nEXTENDS Step, Naturals\n===="),
            ("Step", "---- MODULE Step ----\nEXTENDS Base\n===="),
            (
                "Base",
                "---- MODULE Base ----\nEXTENDS M, TLAPS\nI == INSTANCE P\n====",
            ),
            ("M", "---- MODULE M ----\n===="),
            ("P", "---- MODULE P ----\nEXTENDS M\n===="),
            ("Unread", "---- MODULE Unread ----\n===="),
        ]
        .into_iter()
        .map(|(name, text)| (name.to_string(), read(text)))
        .collect();
        assert_eq!(closure("Top", &modules), ["Top", "Step", "Base", "M", "P"]);
        assert_eq!(closure("Absent", &modules), Vec::<String>::new());
    }

    /// Turns red if a module instantiated under a name is read as in scope,
    /// one instantiated under no name or extended is not, or one instantiated
    /// both ways is left out.
    #[test]
    fn a_module_reads_with_no_prefix_what_it_extends_and_instantiates_under_no_name() {
        let modules: BTreeMap<String, Module> = [
            (
                "Top",
                "---- MODULE Top ----\nEXTENDS Step, Naturals\nL == INSTANCE Named\n\
                 INSTANCE Bare\nB == INSTANCE Both\nINSTANCE Both\n====",
            ),
            ("Step", "---- MODULE Step ----\nEXTENDS Base\n===="),
            ("Base", "---- MODULE Base ----\n===="),
            ("Named", "---- MODULE Named ----\nEXTENDS Hidden\n===="),
            ("Hidden", "---- MODULE Hidden ----\n===="),
            ("Bare", "---- MODULE Bare ----\nEXTENDS Deep\n===="),
            ("Deep", "---- MODULE Deep ----\n===="),
            ("Both", "---- MODULE Both ----\n===="),
        ]
        .into_iter()
        .map(|(name, text)| (name.to_string(), read(text)))
        .collect();
        assert_eq!(
            in_scope("Top", &modules),
            ["Top", "Step", "Base", "Bare", "Deep", "Both"]
        );
        let read_at_all = closure("Top", &modules);
        assert!(
            read_at_all.contains(&"Named".to_string()),
            "{read_at_all:?}"
        );
        assert!(
            read_at_all.contains(&"Hidden".to_string()),
            "{read_at_all:?}"
        );
        assert_eq!(in_scope("Absent", &modules), Vec::<String>::new());
    }

    /// Turns red if a definition is read with other parameters, a line of it
    /// moves from its column, a line after it is taken for it, or a function,
    /// an instance or a name a `LET` defines is read as an operator.
    #[test]
    fn a_definition_is_read_with_its_parameters_and_its_lines_where_they_stand() {
        let found = bodies(MODEL);
        let names: Vec<&str> = found.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Note", "vars", "Acquire", "Both"]);
        assert_eq!(found[2].params, ["p"]);
        assert_eq!(
            found[2].text,
            format!(
                "{}/\\ pc[p] = \"idle\"\n    /\\ LET q == p IN q = p",
                " ".repeat(14)
            )
        );
        assert_eq!(found[3].params, ["p", "q"]);
        assert_eq!(found[3].text, format!("{}p = q", " ".repeat(14)));
        let stage = bodies(
            "---- MODULE S ----\nOp(m, ms_x) ==\n    LET y == m\n    IN  y\n\n\\* after\nNext == TRUE\n====\n",
        );
        assert_eq!(stage.len(), 2);
        assert_eq!(stage[0].params, ["m", "ms_x"]);
        assert_eq!(stage[0].text, "    LET y == m\n    IN  y");
        assert_eq!(stage[1].text, "        TRUE");
        let table =
            bodies("---- MODULE T ----\nRows == <<\n    1,\n    2\n>>\n\nNext == TRUE\n====\n");
        let names: Vec<&str> = table.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Rows", "Next"]);
        assert_eq!(table[0].text, "        <<\n    1,\n    2\n>>");
    }

    /// Turns red if a string is read as a word without what it holds, which
    /// the keys of a table's rows are read by.
    #[test]
    fn a_string_is_one_word_as_it_is_written() {
        let words: Vec<Token> = lex("x = \"a b\" \\* \"no\"\n")
            .into_iter()
            .map(|l| l.token)
            .collect();
        assert_eq!(
            words,
            [
                Token::Word("x".to_string()),
                Token::Symbol("=".to_string()),
                Token::Text("\"a b\"".to_string()),
            ]
        );
    }
}
