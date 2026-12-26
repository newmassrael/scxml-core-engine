// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How deep the compilers of a language read.
//!
//! What a document nests is written as blocks and brackets of the language it
//! is generated in, and a compiler reads those to a depth of its own: CPython
//! ninety-nine levels of indentation, clang two hundred and fifty-six
//! parentheses. A document the generator reads (docs/adr/0245) may go past one,
//! and its code would then compile nowhere, or nowhere but with the compiler
//! its author has. So a document whose code goes deeper than a compiler of its
//! language reads is refused in that language, by the name of the compiler and
//! its number, and is generated in the others.
//!
//! What is judged is the code and not the document ([`past`]): how many blocks
//! and brackets a level of a document takes is the templates' and the
//! emitters' to say, and it differs by what the level is.

use crate::language::Language;
use crate::template_lexing::{classify, Class, Syntax};

/// Something a compiler counts within others of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nest {
    /// `(`, `[` and `{`, all kinds together.
    Brackets,
    /// `(`, `[` and `{`, all kinds together, and each `else if`, which stands
    /// within the `if` before it.
    BracketsAndBranches,
    /// `(`, `[` and `{`, each kind on its own.
    BracketsOfOneKind,
    /// The braces of C and C++, and each `else if`, which stands within the
    /// `if` before it.
    Blocks,
    /// What a frame of CPython keeps a block for: a loop, a `with`, a `try` and
    /// the clauses that handle it.
    Frames,
    /// The levels of indentation of Python, a class's and a function's among
    /// them.
    Indentation,
}

impl Nest {
    /// What a refusal calls several of it.
    fn told(self) -> &'static str {
        match self {
            Nest::Brackets => "brackets",
            Nest::BracketsAndBranches => {
                "brackets and branches (an `else if` stands in the `if` before it)"
            }
            Nest::BracketsOfOneKind => "brackets of one kind",
            Nest::Blocks => "blocks (an `else if` stands in the `if` before it)",
            Nest::Frames => "loops and `try` blocks",
            Nest::Indentation => "levels of indentation",
        }
    }
}

/// The most of something that a compiler reads within one another.
#[derive(Debug)]
struct Limit {
    nest: Nest,
    /// As many are read, and one more is not.
    most: usize,
    /// Which compiler reads no more, and where that is said.
    because: &'static str,
}

/// What the compilers of `language` read: of each thing, the least over the
/// compilers a generated unit is given to.
fn limits(language: Language) -> &'static [Limit] {
    match language {
        // Read on 2026-12-27 in the sources of CPython 3.9 to 3.14, every
        // version the runtime supports, and tried with 3.12.
        Language::Python => &[
            Limit {
                nest: Nest::Frames,
                most: 20,
                because: "CPython compiles no more (`CO_MAXBLOCKS`, 20 up to 3.12 and 21 after)",
            },
            Limit {
                nest: Nest::Indentation,
                most: 99,
                because:
                    "CPython reads no more (its tokenizer's `MAXINDENT` of 100 is one too many)",
            },
            Limit {
                nest: Nest::Brackets,
                most: 200,
                because: "CPython reads no more (its tokenizer's `MAXLEVEL`)",
            },
        ],
        // Read on 2026-12-27: Microsoft's list of compiler limits says of
        // nested blocks "generally between 100 and 110", and its page of C1061
        // that 128 is a hard limit, counting what this counts. The least of
        // the three holds. clang 18 was tried; gcc 13 read 1,024 of either.
        Language::Cpp | Language::C11 => &[
            Limit {
                nest: Nest::Blocks,
                most: 100,
                because:
                    "MSVC states no more than that for certain (its compiler limits, and C1061)",
            },
            Limit {
                nest: Nest::BracketsOfOneKind,
                most: 256,
                because: "clang reads no more (its default `-fbracket-depth`)",
            },
        ],
        // Read on 2026-12-27 in the parser of the Swift compiler
        // (`StructureMarkerRAII`), which counts every kind together, and in
        // swift-syntax (`defaultMaximumNestingLevel`).
        Language::Swift => &[Limit {
            nest: Nest::Brackets,
            most: 256,
            because: "the Swift compiler's parser reads no more",
        }],
        // Tried on 2026-12-27: Go 1.22 compiles 1,024 blocks, loops and brackets
        // within one another, and its parser takes 100,000.
        Language::Go => &[],
        // Tried on 2026-12-27 with kotlinc 2.3.20, which has no number of its
        // own: it descends with the code, on the stack the JVM gives a thread
        // where nobody asks for more, 1 MiB on x86-64 Linux. What it read last
        // and what ended it, counted as here: loops of a statechart 171 and 172,
        // loops of an algorithm 179 and 180, branches of an algorithm 192 and
        // 193, loops over the values of a script engine 200 and 204, chains of
        // `else if` 243 and 249. A sixteenth is kept off the least, since how
        // deep a stack goes moves with the version of either.
        Language::Kotlin => &[Limit {
            nest: Nest::BracketsAndBranches,
            most: 160,
            because: "kotlinc has no number of its own, and its stack ends not far past that",
        }],
        // Tried on 2026-12-27 with rustc 1.100: a statechart whose content nests
        // as deep as a document holds it, 1,266 brackets within one another where
        // the content is loops over the values of a script engine, a chain of
        // 1,500 `else if`, and an algorithm of 250 blocks.
        Language::Rust => &[],
    }
}

/// The brackets a statement may write around an expression, which is judged
/// before the statement is written ([`expression_past`]).
const AROUND_AN_EXPRESSION: usize = 8;

/// Where code goes past what a compiler of its language reads.
#[derive(Debug, Clone, Copy)]
pub struct Past {
    /// The first character that does, or that opens what does, counted from the
    /// start of the code.
    pub at: usize,
    language: Language,
    limit: &'static Limit,
}

impl Past {
    /// What a refusal says of it.
    pub fn told(&self) -> String {
        format!(
            "content whose {} is written within more than {} {}: {}",
            self.language.display_name(),
            self.limit.most,
            self.limit.nest.told(),
            self.limit.because
        )
    }
}

/// The first place where `code` goes past what a compiler of `language`
/// reads; none where every one of them reads it.
pub fn past(language: Language, code: &str) -> Option<Past> {
    past_with(language, code, 0)
}

/// What a refusal says of an expression whose `code` is deeper than the statement
/// it stands in leaves a compiler of `language` to read; none where it is not.
pub fn expression_past(language: Language, code: &str) -> Option<String> {
    let Past { limit, .. } = past_with(language, code, AROUND_AN_EXPRESSION)?;
    Some(format!(
        "an expression whose {} is written within more than {} {}: {}, and the statement it stands \
         in is written within some of them",
        language.display_name(),
        limit.most - AROUND_AN_EXPRESSION,
        limit.nest.told(),
        limit.because
    ))
}

fn past_with(language: Language, code: &str, around: usize) -> Option<Past> {
    let limits = limits(language);
    // Code of fewer characters holds no more of anything.
    let least = limits.iter().map(|limit| limit.most).min();
    if least.is_none_or(|least| code.len() + around <= least) {
        return None;
    }
    let mut first: Option<Past> = None;
    let mut see = |nest: Nest, depth: usize, at: usize| {
        let limit = limits
            .iter()
            .find(|limit| limit.nest == nest && depth + around > limit.most);
        if let Some(limit) = limit {
            if first.is_none_or(|first| at < first.at) {
                first = Some(Past {
                    at,
                    language,
                    limit,
                });
            }
        }
    };
    let chars: Vec<char> = code.chars().collect();
    let classes = classify(code, Syntax::of_language(language));
    let code = Code {
        chars: &chars,
        classes: &classes,
    };
    match language {
        Language::Cpp | Language::C11 => read_branches(code, false, &mut see),
        Language::Kotlin => read_branches(code, true, &mut see),
        Language::Python => read_python(code, &mut see),
        Language::Rust | Language::Go | Language::Swift => read_brackets(code, &mut see),
    }
    first
}

/// Code, and what each character of it is.
#[derive(Clone, Copy)]
struct Code<'a> {
    chars: &'a [char],
    classes: &'a [Class],
}

impl Code<'_> {
    /// The word that begins at `at`, empty where none does.
    fn word(&self, at: usize) -> String {
        self.chars[at..]
            .iter()
            .take_while(|c| c.is_alphanumeric() || **c == '_')
            .collect()
    }
}

/// How many brackets of each kind are open.
#[derive(Debug, Clone, Copy, Default)]
struct Open([usize; 3]);

impl Open {
    /// Reads `c`, which may open or close a bracket, and says to `see` how many
    /// one that opens stands within.
    fn read(&mut self, c: char, at: usize, see: &mut dyn FnMut(Nest, usize, usize)) {
        let (kind, opens) = match c {
            '(' => (0, true),
            '[' => (1, true),
            '{' => (2, true),
            ')' => (0, false),
            ']' => (1, false),
            '}' => (2, false),
            _ => return,
        };
        if !opens {
            self.0[kind] = self.0[kind].saturating_sub(1);
            return;
        }
        self.0[kind] += 1;
        see(Nest::BracketsOfOneKind, self.0[kind], at);
        see(Nest::Brackets, self.all(), at);
    }

    fn all(&self) -> usize {
        self.0.iter().sum()
    }

    fn braces(&self) -> usize {
        self.0[2]
    }
}

fn read_brackets(code: Code<'_>, see: &mut dyn FnMut(Nest, usize, usize)) {
    let mut open = Open::default();
    for (at, (c, class)) in code.chars.iter().zip(code.classes).enumerate() {
        if *class == Class::Code {
            open.read(*c, at, see);
        }
    }
}

/// What is open at a place of a source whose compiler counts an `else if` within
/// the `if` before it.
#[derive(Debug, Clone, Default)]
struct Within {
    open: Open,
    /// The `else if`s of the chain that is being read in each open bracket, the
    /// file itself first, and all of them.
    chains: Vec<usize>,
    chained: usize,
}

impl Within {
    /// Says to `see` how much the bracket or the `if` at `at` stands within.
    fn told_to(&self, see: &mut dyn FnMut(Nest, usize, usize), at: usize) {
        see(Nest::Blocks, self.open.braces() + self.chained, at);
        see(
            Nest::BracketsAndBranches,
            self.open.all() + self.chained,
            at,
        );
    }

    fn end_chain(&mut self) {
        if let Some(links) = self.chains.last_mut() {
            self.chained -= std::mem::take(links);
        }
    }
}

/// Reads C, C++ and Kotlin, and its lines as the ends of statements where
/// `lines_end`: Kotlin writes no `;` after one.
fn read_branches(code: Code<'_>, lines_end: bool, see: &mut dyn FnMut(Nest, usize, usize)) {
    let mut within = Within {
        chains: vec![0],
        ..Within::default()
    };
    // What was open at each `#if` that is not closed: its other branches begin
    // there again.
    let mut conditions: Vec<Within> = Vec::new();
    // Whether a statement has ended, so that whatever is no `else` ends the
    // chain it was in; and whether the word before was `else`.
    let (mut ended, mut after_else) = (false, false);
    let mut at = 0;
    while at < code.chars.len() {
        let c = code.chars[at];
        if code.classes[at] != Class::Code || c.is_whitespace() {
            ended |= lines_end && c == '\n' && !after_else;
            at += 1;
            continue;
        }
        if c == '#' {
            let hash = at;
            while at < code.chars.len() && (code.chars[at] != '\n' || code.chars[at - 1] == '\\') {
                at += 1;
            }
            let line: String = code.chars[hash + 1..at].iter().collect();
            match line.split_whitespace().next().unwrap_or_default() {
                "if" | "ifdef" | "ifndef" => conditions.push(within.clone()),
                "else" | "elif" => {
                    if let Some(before) = conditions.last() {
                        within = before.clone();
                    }
                }
                "endif" => {
                    conditions.pop();
                }
                _ => {}
            }
            continue;
        }
        let word = code.word(at);
        if std::mem::take(&mut ended) && word != "else" {
            within.end_chain();
        }
        if std::mem::take(&mut after_else) && word == "if" {
            within.chained += 1;
            if let Some(links) = within.chains.last_mut() {
                *links += 1;
            }
            within.told_to(see, at);
        }
        if !word.is_empty() {
            after_else = word == "else";
            at += word.chars().count();
            continue;
        }
        within.open.read(c, at, see);
        match c {
            '(' | '[' | '{' => {
                within.chains.push(0);
                within.told_to(see, at);
            }
            ')' | ']' | '}' => {
                within.end_chain();
                if within.chains.len() > 1 {
                    within.chains.pop();
                }
                ended = c == '}';
            }
            ';' => ended = true,
            _ => {}
        }
        at += 1;
    }
}

/// A line of Python that begins a statement or a clause of one.
#[derive(Debug)]
struct Line {
    at: usize,
    indent: usize,
    /// Its first word, or the one after `async`.
    word: String,
}

/// What a Python suite stands in, by the lines of it.
#[derive(Debug, Clone, Copy)]
struct Suite {
    indent: usize,
    frames: usize,
}

fn read_python(code: Code<'_>, see: &mut dyn FnMut(Nest, usize, usize)) {
    let lines = python_lines(code, see);
    let frames = python_frames(&lines);
    let mut suites = vec![Suite {
        indent: 0,
        frames: 0,
    }];
    // What the suite of the statement before stands in, where it has one.
    let mut opened = 0;
    // Where the statement before begins: a line that is deeper is of its suite.
    let mut before = 0;
    for (line, held) in lines.iter().zip(frames) {
        while suites.len() > 1 && suites[suites.len() - 1].indent > line.indent {
            suites.pop();
        }
        if suites[suites.len() - 1].indent < line.indent {
            suites.push(Suite {
                indent: line.indent,
                frames: opened,
            });
            see(Nest::Indentation, suites.len() - 1, before);
        }
        let own = suites[suites.len() - 1].frames + held;
        if held > 0 {
            see(Nest::Frames, own, line.at);
        }
        // A function and a class are compiled as a frame of their own.
        opened = match line.word.as_str() {
            "def" | "class" => 0,
            _ => own,
        };
        before = line.at;
    }
}

/// The lines of `code` that begin a statement or a clause: those that no open
/// bracket, no string and no `\` before them continues. Its brackets are said to
/// `see` on the way.
fn python_lines(code: Code<'_>, see: &mut dyn FnMut(Nest, usize, usize)) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut open = Open::default();
    let (mut begins, mut start) = (true, 0);
    for (at, (c, class)) in code.chars.iter().zip(code.classes).enumerate() {
        if *c == '\n' {
            let within_text = matches!(
                class,
                Class::Literal | Class::RawLiteral | Class::DocLiteral
            );
            let continued = at > 0 && code.chars[at - 1] == '\\';
            begins = open.0 == [0; 3] && !within_text && !continued;
            start = at + 1;
            continue;
        }
        if begins && !c.is_whitespace() {
            begins = false;
            if *class != Class::Comment {
                let mut word = code.word(at);
                if word == "async" {
                    word = code.word(at + "async ".len());
                }
                lines.push(Line {
                    at,
                    indent: at - start,
                    word,
                });
            }
        }
        if *class == Class::Code {
            open.read(*c, at, see);
        }
    }
    lines
}

/// The blocks CPython keeps for the statement or the clause of each line, while
/// it compiles its suite. A `try` with an `except` and a `finally` keeps one for
/// each, the clause of a handler two, and what stands beside a `finally` the one
/// of it.
fn python_frames(lines: &[Line]) -> Vec<usize> {
    let mut frames = vec![0; lines.len()];
    for (at, line) in lines.iter().enumerate() {
        match line.word.as_str() {
            "for" | "while" | "with" => frames[at] = 1,
            "try" => {
                let clauses: Vec<usize> = (at + 1..lines.len())
                    .take_while(|next| lines[*next].indent >= line.indent)
                    .filter(|next| lines[*next].indent == line.indent)
                    .take_while(|next| {
                        matches!(lines[*next].word.as_str(), "except" | "else" | "finally")
                    })
                    .collect();
                let holds = |word: &str| clauses.iter().any(|at| lines[*at].word == word);
                let at_last = usize::from(holds("finally"));
                frames[at] = usize::from(holds("except")) + at_last;
                for clause in &clauses {
                    frames[*clause] = match lines[*clause].word.as_str() {
                        "except" => 2 + at_last,
                        "finally" => 1,
                        _ => at_last,
                    };
                }
            }
            _ => {}
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count` of `open`, then `held`, then as many of `close`.
    fn nest(open: &str, held: &str, close: &str, count: usize) -> String {
        format!("{}{held}{}", open.repeat(count), close.repeat(count))
    }

    /// A Python function whose lines stand within `lines`, one a level.
    fn python(lines: &[&str]) -> String {
        let mut code = "def f(x):\n".to_string();
        for (level, line) in lines.iter().chain(&["pass"]).enumerate() {
            code.push_str(&"    ".repeat(level + 1));
            code.push_str(line);
            code.push('\n');
        }
        code
    }

    fn told(language: Language, code: &str) -> Option<String> {
        past(language, code).map(|past| past.told())
    }

    #[test]
    fn brackets_are_counted_to_what_the_compilers_of_each_language_read() {
        for (language, most) in [
            (Language::Python, 200),
            (Language::Swift, 256),
            (Language::Cpp, 256),
            (Language::C11, 256),
            (Language::Kotlin, 160),
        ] {
            assert_eq!(told(language, &nest("(", "x", ")", most)), None);
            let refused = past(language, &nest("(", "x", ")", most + 1)).expect("one too many");
            assert_eq!(refused.at, most, "{language:?}");
            assert!(
                refused
                    .told()
                    .contains(&format!("more than {most} brackets")),
                "{}",
                refused.told()
            );
        }
        let none = nest("(", "x", ")", 2_000);
        assert_eq!(told(Language::Go, &none), None);
    }

    /// clang counts each kind on its own and Swift all of them. What is in a
    /// text or a comment is no bracket.
    #[test]
    fn a_bracket_is_counted_with_its_kind_where_the_compiler_does() {
        let mixed = nest("(", &nest("[", "x", "]", 200), ")", 200);
        assert_eq!(told(Language::C11, &mixed), None);
        assert!(told(Language::Swift, &mixed).is_some());
        for text in ["\"", "/*"] {
            let close = if text == "/*" { "*/" } else { text };
            let quiet = format!("{text}{}{close}", "(".repeat(300));
            assert_eq!(told(Language::C11, &quiet), None, "{text}");
        }
    }

    #[test]
    fn a_chain_of_else_if_is_as_deep_as_it_is_long_in_c() {
        let chain = |links: usize| format!("if (a) {{ }}{}", " else if (b) { }".repeat(links));
        // The block of the last `if` is one level more.
        assert_eq!(told(Language::Cpp, &chain(99)), None);
        let refused = told(Language::Cpp, &chain(100)).expect("one too many");
        assert!(refused.contains("more than 100 blocks"), "{refused}");
        assert!(refused.contains("MSVC"), "{refused}");
        // A chain ends with its statement, and the next begins from nothing.
        let two = format!("{0} {0}", chain(60));
        assert_eq!(told(Language::Cpp, &two), None);
        assert_eq!(told(Language::Swift, &chain(1_000)), None);
        // A level of either kind is a level.
        let mixed = nest("{", &chain(50), "}", 50);
        assert!(told(Language::C11, &mixed).is_some());
        let mixed = nest("{", &chain(49), "}", 50);
        assert_eq!(told(Language::C11, &mixed), None);
    }

    /// Kotlin ends a statement at the end of its line, and a chain with it.
    #[test]
    fn a_chain_of_else_if_is_as_deep_as_it_is_long_in_kotlin() {
        let chain = |links: usize| format!("if (a) {{\n}}{}\n", " else if (b) {\n}".repeat(links));
        // The bracket after the last `if` is one more.
        assert_eq!(told(Language::Kotlin, &chain(159)), None);
        let refused = told(Language::Kotlin, &chain(160)).expect("one too many");
        assert!(
            refused.contains("more than 160 brackets and branches"),
            "{refused}"
        );
        assert!(refused.contains("kotlinc"), "{refused}");
        // Two chains, with braces and without.
        assert_eq!(told(Language::Kotlin, &chain(100).repeat(2)), None);
        let values = "val x = if (a) b else if (c) d else e\n".repeat(400);
        assert_eq!(told(Language::Kotlin, &values), None);
        let within = format!("{}{}{}", "{ ".repeat(80), chain(80), "}".repeat(80));
        assert!(told(Language::Kotlin, &within).is_some());
    }

    /// The branches of a conditional are read one at a time, and what a macro
    /// is defined as stands nowhere.
    #[test]
    fn a_c_source_is_read_through_its_directives() {
        let branches = "#ifdef A\nif (a) {\n#else\nif (b) {\n#endif\n}\n".repeat(200);
        assert_eq!(told(Language::C11, &branches), None);
        let macros = "#define OPEN { \\\n {\n".repeat(200);
        assert_eq!(told(Language::C11, &macros), None);
        let last = format!("{}\n#endif \\", nest("{", "", "}", 100));
        assert_eq!(told(Language::C11, &last), None);
    }

    #[test]
    fn python_is_counted_by_what_its_frame_and_its_tokenizer_hold() {
        let refused = |lines: &[&str]| told(Language::Python, &python(lines));
        assert_eq!(refused(&["for a in x:"; 20]), None);
        let loops = refused(&["for a in x:"; 21]).expect("one too many");
        assert!(loops.contains("more than 20 loops"), "{loops}");
        assert!(loops.contains("CPython"), "{loops}");
        // The function's own level is one.
        assert_eq!(refused(&["if x:"; 98]), None);
        let levels = refused(&["if x:"; 99]).expect("one too many");
        assert!(levels.contains("more than 99 levels"), "{levels}");
        // What goes past is what the last `if` holds, and the `if` is meant.
        let code = python(&["if x:"; 99]);
        let past = past(Language::Python, &code).expect("one too many");
        assert_eq!(Some(past.at), code.rfind("if x:"));
    }

    /// A `try` keeps a block for its handlers and one for its `finally`, and a
    /// handler two. A function begins from nothing. CPython 3.12 was asked each.
    #[test]
    fn the_clauses_of_a_try_are_counted_as_cpython_keeps_them() {
        let within = |head: &str, clauses: &str, loops: usize| {
            let mut code = format!("def f(x):\n    {head}\n");
            for level in 0..loops {
                code.push_str(&format!("{}for a in x:\n", " ".repeat(8 + level)));
            }
            code.push_str(&format!("{}pass\n{clauses}", " ".repeat(8 + loops)));
            told(Language::Python, &code).is_none()
        };
        let handled = "    except E:\n        pass\n";
        let ended = "    finally:\n        pass\n";
        assert!(within("try:", handled, 19) && !within("try:", handled, 20));
        assert!(within("try:", ended, 19) && !within("try:", ended, 20));
        let both = format!("{handled}{ended}");
        assert!(within("try:", &both, 18) && !within("try:", &both, 19));
        let handler = "try:\n        pass\n    except E:";
        assert!(within(handler, "", 18) && !within(handler, "", 19));
        assert!(within("if x:", "    else:\n        pass\n", 20));
        assert!(within("def g(x):", "", 20));
        assert!(within("async with x:", "", 19) && !within("async with x:", "", 20));
    }

    /// A line that a bracket, a text or a `\` continues begins no statement.
    #[test]
    fn a_continued_line_of_python_is_no_level() {
        let code = "x = (\n        1,\n)\ny = 1 + \\\n        2\nz = '''\n    a\n'''\n";
        let nested = format!("{code}{}", python(&["if x:"; 98]));
        assert_eq!(told(Language::Python, &nested), None);
    }

    /// An expression leaves some of what a compiler reads to its statement.
    #[test]
    fn an_expression_is_held_to_less_than_the_whole() {
        let calls = |count| nest("f(", "x", ")", count);
        assert_eq!(expression_past(Language::Python, &calls(192)), None);
        let refused = expression_past(Language::Python, &calls(193)).expect("one too many");
        assert!(
            refused.starts_with(
                "an expression whose Python is written within more than 192 brackets: CPython"
            ),
            "{refused}"
        );
        assert_eq!(told(Language::Python, &calls(200)), None);
    }
}
