// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a comment ends and code begins in the language a template emits.
//!
//! A value a template renders lands in one of three places in the generated
//! source — code, a string literal, or a comment — and each place needs its
//! own encoding for text the author controls. The generator cannot choose that
//! encoding without knowing the place, and the place is a lexical fact about
//! the template: `/* <log expr="{{ action.expr }}"> */` puts the value inside a
//! C block comment, whatever the value is. This module answers that question,
//! and [`crate::comment_text::encode_template_comments`] acts on the answer.
//!
//! It is in the library rather than beside the gates that also read it for two
//! reasons. The generator needs it at template registration, and a test-only
//! copy next to a production copy would be two answers to where a comment
//! ends — the arrangement this repository's Zero Duplication rule forbids.
//!
//! # Every character gets one of six classes
//!
//! [`Class`] rather than a blanked string, because readers want different
//! things from the same walk: the encoder needs to know which class a tag sits
//! in, a gate looking for names in running code blanks comments and keeps
//! literals, and a gate comparing two renderings blanks both.
//!
//! A comment is two of them. Whether the toolchain reads the comment decides
//! what a value written into it must be — encoded, for [`Class::Comment`];
//! kept exactly as written, for [`Class::Directive`], whose text Go's compiler
//! reads byte for byte.
//!
//! A string literal is three of them. Whether the literal processes escape
//! sequences decides what a value written into it must be — escaped, for
//! [`Class::Literal`]; left exactly as it is, for [`Class::RawLiteral`], where
//! escaping corrupts instead of protecting — so the walk answers it rather
//! than leaving each reader to guess from the delimiter.
//!
//! # Template tags are opaque
//!
//! In a template, `{{ … }}` and `{% … %}` are the template's own code, not the
//! emitted language's, so nothing inside one opens a comment or a string: the
//! `"//"` in `{{ x | default("//") }}` is an argument. A tag takes the class of
//! the place it sits in — a tag inside a comment renders its value inside that
//! comment. `{# … #}` is the template's prose and is classified before the
//! emitted language is.
//!
//! ⚠ What a tag RENDERS is invisible here. A macro that spells its comment
//! delimiter from a variable — `{{ open }}sce:req: …` — writes a comment only
//! once rendered, so no reading of its text can call it one. Such a macro
//! encodes its values itself.
//!
//! The build scripts of the core and of the emitter compile this file too, by its
//! path ([`crate::template_names`], [`crate::literal_text::template_routes`]), so
//! its code names nothing else of the crate but `language.rs`, which each
//! compiles beside it.

use std::borrow::Cow;

use super::language::Language;

/// The lexical rules of a language SCE emits. C++ and C11 share one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Syntax {
    CFamily,
    Go,
    Kotlin,
    Python,
    Rust,
    Swift,
    /// TTCN-3, which the export of a test suite writes
    /// (docs/SCE_TEST_PROFILE.md §9.5). No backend emits it, so no
    /// [`Language`] reads as it; a template is read as it by its name alone
    /// (`.ttcn.jinja2`).
    Ttcn3,
}

impl Syntax {
    /// The syntax of the source a backend emits.
    pub fn of_language(language: Language) -> Syntax {
        match language {
            Language::Rust => Syntax::Rust,
            Language::Cpp | Language::C11 => Syntax::CFamily,
            Language::Kotlin => Syntax::Kotlin,
            Language::Go => Syntax::Go,
            Language::Python => Syntax::Python,
            Language::Swift => Syntax::Swift,
        }
    }

    /// The syntax a template emits, from the name it is registered under and
    /// the backend that loaded it.
    ///
    /// The name's own extension wins: `state_machine.rs.jinja2` is Rust
    /// whichever environment registered it. A name without one —
    /// `actions/log.jinja2`, `_macros/sce_map_marker.jinja2` — is rendered by
    /// the backend that loaded it, so it takes that backend's syntax. That is
    /// also what reads a macro shared by every backend correctly in each: the
    /// branch a backend renders is written in that backend's language.
    ///
    /// Read from the NAME, never from a path on disk. A checkout's own prefix
    /// can contain a backend's directory name (`/home/go/…`), and matching
    /// that already made every template read as foreign once.
    pub fn of_template(name: &str, backend: Language) -> Syntax {
        let stem = name.strip_suffix(".jinja2").unwrap_or(name);
        let file = stem.rsplit('/').next().unwrap_or(stem);
        let extension = file.rsplit_once('.').map(|(_, ext)| ext);
        match extension {
            Some("rs") => Syntax::Rust,
            Some("go") => Syntax::Go,
            Some("kt" | "kts") => Syntax::Kotlin,
            Some("py") => Syntax::Python,
            Some("swift") => Syntax::Swift,
            Some("c" | "h" | "cc" | "cpp" | "hpp" | "inl" | "ld") => Syntax::CFamily,
            Some("ttcn") => Syntax::Ttcn3,
            _ => Syntax::of_language(backend),
        }
    }

    fn rules(self) -> Rules {
        match self {
            Syntax::CFamily => Rules::c_family(),
            Syntax::Go => Rules::go(),
            Syntax::Kotlin => Rules::kotlin(),
            Syntax::Python => Rules::python(),
            Syntax::Rust => Rules::rust(),
            Syntax::Swift => Rules::swift(),
            Syntax::Ttcn3 => Rules::ttcn3(),
        }
    }
}

/// What one character of source is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    /// Text the language executes or declares.
    Code,
    /// A comment, in the emitted language or in the template.
    Comment,
    /// A string literal that processes escape sequences, delimiters included.
    /// A value written into one is made safe by escaping it.
    Literal,
    /// A string literal that processes NO escape sequence: Go's `` ` ``, Rust's
    /// `r#"…"#`, C++'s `R"d(…)d"`, Kotlin's `"""`. Separate from [`Literal`]
    /// because escaping a value for one CORRUPTS it — a `\"` written into a Go
    /// raw string is a backslash followed by a quote, not a quote — so the
    /// encoding a value needs here is not the escaper but a different rule
    /// entirely, which [`crate::literal_text`] applies.
    ///
    /// [`Literal`]: Class::Literal
    RawLiteral,
    /// A literal the language reads as documentation because it opens a line:
    /// Python's docstring. Prose to a reader looking for citations, and still a
    /// literal to a reader deciding what a value written into it must be
    /// escaped for — which is why it is neither of its neighbours.
    DocLiteral,
    /// A comment the toolchain reads as an instruction: Go's `//line`. Prose
    /// to a reader looking for names in running code, and verbatim text to the
    /// compiler, which processes no escape inside it — so a value encoded for
    /// a comment is corrupted there rather than protected, and the directive
    /// names a file that does not exist. What a value written into one needs
    /// instead is [`crate::comment_text::directive_guard`].
    Directive,
}

/// The class of every character of a source file, one entry per `char`.
pub fn classify(source: &str, syntax: Syntax) -> Vec<Class> {
    let chars: Vec<char> = source.chars().collect();
    classify_chars(&chars, &syntax.rules())
}

/// The class of every character of a template, one entry per `char`: its own
/// prose is a comment, and the rest is read as the emitted language with the
/// template's tags skipped whole.
pub fn classify_template(template: &str, syntax: Syntax) -> Vec<Class> {
    read_template(template, syntax).1
}

/// A template's text with its own prose blanked, and the class of every
/// character of it as [`classify_template`] answers.
fn read_template(template: &str, syntax: Syntax) -> (Vec<char>, Vec<Class>) {
    let chars: Vec<char> = template.chars().collect();
    let prose = classify_chars(&chars, &Rules::template_prose());
    let without_prose = blank(&chars, &prose);
    let mut classes = classify_chars(&without_prose, &syntax.rules().with_template_tags());
    for (class, template_class) in classes.iter_mut().zip(prose) {
        if template_class == Class::Comment {
            *class = Class::Comment;
        }
    }
    (without_prose, classes)
}

/// A template with its own prose (`{# … #}`) blanked to spaces, and nothing
/// else. Length and line numbering are preserved.
pub fn without_template_prose(template: &str) -> String {
    let chars: Vec<char> = template.chars().collect();
    let prose = classify_chars(&chars, &Rules::template_prose());
    blank(&chars, &prose).into_iter().collect()
}

/// One `{{ … }}` in a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interpolation {
    /// Character offset of the opening `{{`, as `str::chars` counts.
    pub start: usize,
    /// Character offset one past the closing `}}`.
    pub end: usize,
    /// 1-based line of the opening `{{`.
    pub line: usize,
    /// The tag as written, delimiters included.
    pub tag: String,
    /// The class of the place the tag sits in.
    pub context: Class,
}

/// Every interpolation a template renders, with the class of its place.
///
/// Tags that render nothing are not found: those inside the template's prose,
/// and anything inside a `{% raw %}` block, whose content is text.
pub fn interpolations(template: &str, syntax: Syntax) -> Vec<Interpolation> {
    let (text, classes) = read_template(template, syntax);
    let mut found = Vec::new();
    let mut line = 1usize;
    let mut i = 0usize;
    while i < text.len() {
        if starts_with(&text, i, "{%") {
            let end = end_of_span(&text, i, "%}");
            let raw = is_raw_open(&text[i..end]);
            line += count_newlines(&text[i..end]);
            i = end;
            if raw {
                let close = end_of_raw_block(&text, i);
                line += count_newlines(&text[i..close]);
                i = close;
            }
            continue;
        }
        if starts_with(&text, i, "{{") {
            let end = end_of_span(&text, i, "}}");
            let tag: String = text[i..end].iter().collect();
            found.push(Interpolation {
                start: i,
                end,
                line,
                tag,
                context: classes[i],
            });
            line += count_newlines(&text[i..end]);
            i = end;
            continue;
        }
        if text[i] == '\n' {
            line += 1;
        }
        i += 1;
    }
    found
}

/// A tag's expression split at its top-level `|`, head first, delimiters and
/// whitespace-control markers removed.
pub fn tag_segments(tag: &str) -> Vec<String> {
    let body = tag.strip_prefix("{{").unwrap_or(tag);
    let body = body.strip_suffix("}}").unwrap_or(body);
    let body = body
        .trim_start_matches(['-', '+'])
        .trim_end_matches(['-', '+']);
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in body.chars() {
        if let Some(q) = quote {
            current.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                current.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                current.push(c);
            }
            '|' if depth == 0 => out.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    out.push(current);
    out
}

/// The filter names a tag applies, in order.
pub fn tag_filters(tag: &str) -> Vec<String> {
    tag_segments(tag)
        .into_iter()
        .skip(1)
        .map(|segment| {
            segment
                .trim()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect()
        })
        .collect()
}

/// Whether `filter` is the last thing a tag applies, and applies to the whole
/// value.
///
/// A filter binds tighter than every operator, so `{{ a ~ b | f }}` applies
/// `f` to `b` alone. Any segment holding an operator outside its brackets and
/// quotes therefore means the filter does not cover the value.
pub fn applies_last_to_the_whole_value(tag: &str, filter: &str) -> bool {
    tag_filters(tag).last().is_some_and(|f| f == filter)
        && !tag_segments(tag).iter().any(|s| has_top_level_operator(s))
}

/// One `{% set NAME = VALUE %}` occurrence.
///
/// Here rather than beside either of its readers: a binding is a lexical fact
/// about a template, and both the Lua-seam scan (which asks where a laundered
/// value is emitted) and the string-literal door (which asks whether a value
/// acquired its escaper at the binding) have to agree on what the template
/// bound. Two parsers would be two answers.
pub struct SetBinding<'a> {
    /// The name bound.
    pub name: String,
    /// Everything right of the `=`, as written.
    pub value: &'a str,
    /// The whole `{% … %}` span, delimiters included — the needle a line
    /// search finds, and what a refusal prints.
    pub span: &'a str,
    /// 0-based index into the lines the bindings were read from.
    pub line: usize,
}

/// Every `{% set … %}` in the template.
///
/// `set` and nothing else. `{% if %}` and `{% for %}` TEST a value; `set`
/// BINDS one, and only a bound value can be emitted somewhere the test was
/// not. Widening this to every statement would report each
/// `{% if action.expr %}` as a site and hold a refusal shut forever.
pub fn set_bindings<'a>(lines: &[&'a str]) -> Vec<SetBinding<'a>> {
    let mut bindings = Vec::new();
    for (index, line) in lines.iter().copied().enumerate() {
        let mut rest = line;
        let mut offset = 0usize;
        while let Some(open) = rest.find("{%") {
            let after = &rest[open + 2..];
            let Some(close) = after.find("%}") else { break };
            let inner = &after[..close];
            let span_start = offset + open;
            let span_end = span_start + 2 + close + 2;
            let span = &line[span_start..span_end];
            // `{%-` / `-%}` whitespace control is part of the delimiter, not
            // of the statement.
            let statement = inner
                .trim()
                .trim_start_matches('-')
                .trim_end_matches('-')
                .trim();
            if let Some(assignment) = statement.strip_prefix("set ") {
                // `==` is a comparison inside a larger expression, not the
                // binding's own `=`.
                if let Some((name, value)) = assignment.split_once('=') {
                    if !value.starts_with('=') {
                        bindings.push(SetBinding {
                            name: name.trim().to_string(),
                            value,
                            span,
                            line: index,
                        });
                    }
                }
            }
            offset = span_end;
            rest = &line[offset..];
        }
    }
    bindings
}

/// The single name a tag renders, when it renders exactly one and applies
/// nothing to it.
///
/// `{{ item_loc }}` answers `item_loc`; `{{ item_loc | length }}` and
/// `{{ a ~ item_loc }}` answer `None`, for the reason
/// [`applies_last_to_the_whole_value`] gives — a filter or an operator means
/// what reaches the output is no longer that name's value.
pub fn tag_renders_bare_name(tag: &str) -> Option<String> {
    let segments = tag_segments(tag);
    if segments.len() != 1 || has_top_level_operator(&segments[0]) {
        return None;
    }
    let name = segments[0].trim();
    let is_name = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    is_name.then(|| name.to_string())
}

/// `{{- value -}}` rewritten as `{{- (value) | filter -}}`.
///
/// Parenthesised because a filter binds tighter than every operator:
/// `{{ a ~ b | f }}` would route `b` and write `a` raw — the same reason
/// [`applies_last_to_the_whole_value`] refuses a tag carrying one.
/// Whitespace-control markers are preserved on both sides, because they are
/// part of what the author wrote about the surrounding text and not about the
/// value.
///
/// One definition rather than one per pass: both encoding doors — the comment
/// one and the string-literal one — wrap a value in a filter, and a second
/// copy is a second place for the parenthesising rule to be got wrong.
pub fn routed_through(tag: &str, filter: &str) -> String {
    let Some(inner) = tag.strip_prefix("{{").and_then(|t| t.strip_suffix("}}")) else {
        // Unterminated: the template engine reports it, and a rewrite would
        // only move the report away from what the author wrote.
        return tag.to_string();
    };
    let (open_control, inner) = match inner.strip_prefix(['-', '+']) {
        Some(rest) => (&inner[..1], rest),
        None => ("", inner),
    };
    let (inner, close_control) = match inner.strip_suffix(['-', '+']) {
        Some(rest) => (rest, &inner[inner.len() - 1..]),
        None => (inner, ""),
    };
    format!(
        "{{{{{open_control} ({}) | {filter} {close_control}}}}}",
        inner.trim()
    )
}

/// One value a template writes, and the filter it is to be written through: its
/// tag, by the byte the opening `{{` begins at and the byte after the closing
/// `}}`.
///
/// Bytes, where an [`Interpolation`] counts characters: a text is cut at a byte
/// without being read, and the build script writes the routes of every template
/// it compiles in, so that a run cuts each template and reads none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub start: usize,
    pub end: usize,
    pub filter: &'static str,
}

/// The routes of `sites`, places of `template` each with its filter.
pub fn routes_at(template: &str, sites: &[(Interpolation, &'static str)]) -> Vec<Route> {
    if sites.is_empty() {
        return Vec::new();
    }
    let bytes: Vec<usize> = template
        .char_indices()
        .map(|(byte, _)| byte)
        .chain([template.len()])
        .collect();
    sites
        .iter()
        .map(|(site, filter)| Route {
            start: bytes[site.start],
            end: bytes[site.end],
            filter,
        })
        .collect()
}

/// `template` with the tag of each of `routes` routed through its filter
/// ([`routed_through`]), the routes in the order of their places. Borrowed and
/// unchanged when there is none.
///
/// No newline is added and each tag keeps its whitespace control, so the
/// rendered layout is the template's and a template error still names the line
/// its author wrote.
pub fn with_routes<'a>(template: &'a str, routes: &[Route]) -> Cow<'a, str> {
    if routes.is_empty() {
        return Cow::Borrowed(template);
    }
    let mut out = String::with_capacity(template.len() + routes.len() * 24);
    let mut at = 0usize;
    for route in routes {
        out.push_str(&template[at..route.start]);
        out.push_str(&routed_through(
            &template[route.start..route.end],
            route.filter,
        ));
        at = route.end;
    }
    out.push_str(&template[at..]);
    Cow::Owned(out)
}

fn has_top_level_operator(segment: &str) -> bool {
    let mut flat = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in segment.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if depth == 0 => flat.push(c),
            _ => {}
        }
    }
    if flat.contains(['~', '+', '*', '/', '%', '<', '>', '=', '!']) || flat.contains(" - ") {
        return true;
    }
    flat.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|word| matches!(word, "if" | "else" | "and" | "or" | "not" | "in" | "is"))
}

/// Whether `needle` sits at `at`.
///
/// Written without collecting the needle: this runs once per character of
/// every template on every registration.
pub fn starts_with(s: &[char], at: usize, needle: &str) -> bool {
    for (i, nc) in (at..).zip(needle.chars()) {
        if i >= s.len() || s[i] != nc {
            return false;
        }
    }
    true
}

fn count_newlines(span: &[char]) -> usize {
    span.iter().filter(|c| **c == '\n').count()
}

/// One past the `close` that ends the tag opening at `at`, or the end of the
/// text when it never closes.
fn end_of_span(s: &[char], at: usize, close: &str) -> usize {
    end_of_tag(s, at + 2, close)
}

/// One past the `close` that ends a template tag whose expression starts at
/// `from`, or the end of the text when it never closes.
///
/// Read as Jinja reads it: a string the expression holds, `'…'` or `"…"`
/// with a backslash escaping the character after it, ends nothing, so
/// `{{ "{{0u}}" }}` is one tag that renders `{{0u}}`. Ending that tag at the
/// first `}}` left `" }}` behind it as text, whose quote opened a C string
/// that ran to the end of the template, and every value written after it was
/// escaped for a literal it did not stand in.
fn end_of_tag(s: &[char], from: usize, close: &str) -> usize {
    let mut i = from;
    let mut quote: Option<char> = None;
    while i < s.len() {
        let c = s[i];
        if let Some(q) = quote {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
        } else if starts_with(s, i, close) {
            return i + close.chars().count();
        }
        i += 1;
    }
    s.len()
}

/// Whether a `{% … %}` tag opens a raw block.
fn is_raw_open(tag: &[char]) -> bool {
    tag_keyword(tag) == "raw"
}

/// The first word of a statement tag, whitespace control removed.
fn tag_keyword(tag: &[char]) -> String {
    let body: String = tag.iter().collect();
    let body = body.strip_prefix("{%").unwrap_or(&body).to_string();
    let body = body.strip_suffix("%}").unwrap_or(&body).to_string();
    body.trim_matches(|c: char| c == '-' || c == '+' || c.is_whitespace())
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string()
}

/// One past the `{% endraw %}` that closes a raw block whose content starts
/// at `at`.
fn end_of_raw_block(s: &[char], at: usize) -> usize {
    let mut i = at;
    while i < s.len() {
        if starts_with(s, i, "{%") {
            let end = end_of_span(s, i, "%}");
            if tag_keyword(&s[i..end]) == "endraw" {
                return end;
            }
            i = end;
            continue;
        }
        i += 1;
    }
    s.len()
}

/// `chars` with every comment character blanked to a space; newlines survive.
fn blank(chars: &[char], classes: &[Class]) -> Vec<char> {
    chars
        .iter()
        .zip(classes)
        .map(|(ch, class)| {
            if *class == Class::Comment && *ch != '\n' {
                ' '
            } else {
                *ch
            }
        })
        .collect()
}

/// A language's comment and string delimiters.
struct Rules {
    line: &'static [&'static str],
    /// Line comments the toolchain reads as an instruction, spelled with their
    /// opener — Go's `//line ` — recognised where only whitespace precedes
    /// them on their line.
    ///
    /// ⚠ Go itself demands column 1. A template's indentation is not its
    /// output's: whitespace control and the call site decide the rendered
    /// column, so the stricter reading would answer a question about the
    /// template's layout rather than about what it emits. The looser one costs
    /// nothing, because what [`Class::Directive`] selects is also correct in a
    /// plain Go line comment, whose only hazard is the line break the
    /// directive's guard refuses.
    ///
    /// Go's block form, `/*line …*/`, is not modelled: a value in it would
    /// also have to keep out `*/`, and no template writes one —
    /// `a_value_written_into_a_comment_is_encoded` refuses the first that does.
    line_directives: &'static [&'static str],
    block: &'static [(&'static str, &'static str)],
    /// Whether a block comment may contain another.
    nests: bool,
    /// String delimiters, longest first.
    ///
    /// ⚠ The single quote is absent from every C-family arm, and that is a
    /// measured decision rather than an oversight. C++ writes digit separators
    /// with it — `0x0000'FFFF'FFFF'FFFFULL` in `sce/src/common/Uuid.cpp` — and a
    /// lexer that read the third of those as a character literal ran the
    /// literal to the end of the file, swallowing eighteen lines of comment
    /// into what it called code.
    ///
    /// A character literal is recognised by [`Rules::char_literals`] instead:
    /// it holds ONE character, so it can hide no comment — but that character
    /// may be a `"`, and `case '"':` read with the `'` ignored opens a string
    /// that runs to the next quote in the file, flipping every comment after
    /// it into code. Python keeps its `'` here because there it delimits a
    /// full string, and Python has no digit separator spelled that way.
    strings: &'static [StringDelim],
    /// Whether `'x'` and `'\…'` are character literals: C-family, Go runes,
    /// Kotlin and Rust chars. Read by shape — [`end_of_char_literal`] — so a
    /// digit separator or a Rust lifetime, which never closes one character
    /// later, is not taken for one.
    char_literals: bool,
    /// Delimiters whose content reads as prose when the literal begins a line
    /// — Python's docstring.
    prose_when_line_initial: &'static [&'static str],
    /// C++ raw strings: `R"delim( ... )delim"`.
    cpp_raw: bool,
    /// Rust raw strings: `r"…"`, `r#"…"#`, `r##"…"##`, with an optional `b`
    /// prefix. Their `#` count is part of the closing delimiter, which is why
    /// they cannot be read as an ordinary `"` literal: `r#"<a b="c">"#` ends
    /// at the `"#`, and a lexer without this arm ends it at the `"` before
    /// `c` — the reading that put an interpolation's context two classes
    /// away from the truth.
    rust_raw: bool,
    /// Swift raw strings: `#"…"#`, `##"…"##`, `#"""…"""#`. The `#` count is part
    /// of the closing delimiter, as it is for Rust's, but nothing precedes the
    /// first `#`: a `#` is also the start of a compiler directive
    /// (`#sourceLocation`), told apart by what follows the run of them.
    swift_raw: bool,
    /// Whether a backslash immediately before a line break joins the next line
    /// to this one, comments included. C and C++ splice lines before they look
    /// for comments at all, so `// note \` makes the NEXT line a comment too —
    /// the shape an author value ending in `\` produced in generated C++.
    line_splices: bool,
    /// Spans that belong to another language and are skipped whole: the
    /// template's own tags, when the text is a template.
    opaque: &'static [(&'static str, &'static str)],
}

/// The template tags whose content is the template's code.
const TEMPLATE_TAGS: &[(&str, &str)] = &[("{{", "}}"), ("{%", "%}")];

/// One string delimiter, and the two independent facts a reader needs about
/// what it opens.
///
/// ⚠ The two are NOT each other's negation, which is why they are two fields
/// rather than one. Python's `'''` ends at three quotes whatever precedes them
/// — so a backslash does not decide where it ends — and it still reads `\n` as
/// a newline, so a value escaped for it is correct. Reading one fact off the
/// other classified Python's docstrings as raw and would have left every value
/// written into one unescaped.
#[derive(Clone, Copy)]
struct StringDelim {
    /// The delimiter, which closes the literal as well as opening it.
    delim: &'static str,
    /// Whether a backslash escapes the next character. A LEXING fact: it says
    /// where the literal ENDS.
    escapes: bool,
    /// Whether the literal processes no escape sequence at all. An ENCODING
    /// fact: it says what a value written INSIDE must be, and a value escaped
    /// for a raw literal is corrupted rather than protected.
    raw: bool,
}

/// A literal whose escapes work: escaping a value for it is what makes it safe.
const fn escaped(delim: &'static str) -> StringDelim {
    StringDelim {
        delim,
        escapes: true,
        raw: false,
    }
}

/// A multi-character delimiter a backslash cannot end early, whose escapes
/// nevertheless work — Python's triple quotes.
const fn escaped_undelimitable(delim: &'static str) -> StringDelim {
    StringDelim {
        delim,
        escapes: false,
        raw: false,
    }
}

/// A literal that processes no escape at all.
const fn raw(delim: &'static str) -> StringDelim {
    StringDelim {
        delim,
        escapes: false,
        raw: true,
    }
}

// The per-syntax delimiter tables, longest delimiter first. Named `const`
// items rather than slice literals inside [`Rules`]: a call to a `const fn` is
// not promoted to `'static` where it is written, so a table built inline would
// be a temporary the borrow outlives.
const C_FAMILY_STRINGS: &[StringDelim] = &[escaped("\"")];
const GO_STRINGS: &[StringDelim] = &[raw("`"), escaped("\"")];
const KOTLIN_STRINGS: &[StringDelim] = &[raw("\"\"\""), escaped("\"")];
const PYTHON_STRINGS: &[StringDelim] = &[
    escaped_undelimitable("\"\"\""),
    escaped_undelimitable("'''"),
    escaped("\""),
    escaped("'"),
];
const RUST_STRINGS: &[StringDelim] = &[escaped("\"")];
const SWIFT_STRINGS: &[StringDelim] = &[escaped("\"\"\""), escaped("\"")];
// A TTCN-3 character string writes a `"` it holds twice and gives a backslash
// no meaning, so a backslash ends nothing early; `"a""b"` reads as two literals
// side by side, whose characters are the one literal's.
const TTCN3_STRINGS: &[StringDelim] = &[escaped_undelimitable("\"")];

impl Rules {
    fn c_family() -> Self {
        Rules {
            line: &["//"],
            line_directives: &[],
            block: &[("/*", "*/")],
            nests: false,
            strings: C_FAMILY_STRINGS,
            char_literals: true,
            prose_when_line_initial: &[],
            cpp_raw: true,
            rust_raw: false,
            swift_raw: false,
            line_splices: true,
            opaque: &[],
        }
    }
    fn go() -> Self {
        Rules {
            line: &["//"],
            line_directives: &["//line "],
            block: &[("/*", "*/")],
            nests: false,
            strings: GO_STRINGS,
            char_literals: true,
            prose_when_line_initial: &[],
            cpp_raw: false,
            rust_raw: false,
            swift_raw: false,
            line_splices: false,
            opaque: &[],
        }
    }
    fn kotlin() -> Self {
        // Kotlin's documentation comment is `/** */`, which the block arm
        // already covers. Its `"""` is a RAW string — `\n` inside one is a
        // backslash and an `n` — and a `$` opens a template expression there
        // as it does in every Kotlin literal.
        Rules {
            line: &["//"],
            line_directives: &[],
            block: &[("/*", "*/")],
            nests: true,
            strings: KOTLIN_STRINGS,
            char_literals: true,
            prose_when_line_initial: &[],
            cpp_raw: false,
            rust_raw: false,
            swift_raw: false,
            line_splices: false,
            opaque: &[],
        }
    }
    fn python() -> Self {
        Rules {
            line: &["#"],
            line_directives: &[],
            block: &[],
            nests: false,
            strings: PYTHON_STRINGS,
            char_literals: false,
            prose_when_line_initial: &["\"\"\"", "'''"],
            cpp_raw: false,
            rust_raw: false,
            swift_raw: false,
            line_splices: false,
            opaque: &[],
        }
    }
    /// Rust as a template emits it. A lifetime (`'a`) is not a character
    /// literal by shape — it never closes one character later — so only
    /// `'x'` and `'\…'` are read as one.
    fn rust() -> Self {
        Rules {
            line: &["//"],
            line_directives: &[],
            block: &[("/*", "*/")],
            nests: true,
            strings: RUST_STRINGS,
            char_literals: true,
            prose_when_line_initial: &[],
            cpp_raw: false,
            rust_raw: true,
            swift_raw: false,
            line_splices: false,
            opaque: &[],
        }
    }
    /// Swift as a template emits it. A `"""` string is multi-line and processes
    /// its escapes, so a value written into one is escaped as for `"`; the
    /// `#`-delimited forms process none and are read as raw. Swift has no
    /// character literal, and its block comments nest.
    fn swift() -> Self {
        Rules {
            line: &["//"],
            line_directives: &[],
            block: &[("/*", "*/")],
            nests: true,
            strings: SWIFT_STRINGS,
            char_literals: false,
            prose_when_line_initial: &[],
            cpp_raw: false,
            rust_raw: false,
            swift_raw: true,
            line_splices: false,
            opaque: &[],
        }
    }
    /// TTCN-3 as the export of a test suite writes it (ES 201 873-1 Annex A):
    /// `//` and `/* */` comments, which do not nest, and the character string
    /// of [`TTCN3_STRINGS`]. A bit, hex or octet string (`'0AFF'O`) holds
    /// digits alone, so it hides no comment and no string and is read as code;
    /// TTCN-3 has no raw string and no character literal.
    fn ttcn3() -> Self {
        Rules {
            line: &["//"],
            line_directives: &[],
            block: &[("/*", "*/")],
            nests: false,
            strings: TTCN3_STRINGS,
            char_literals: false,
            prose_when_line_initial: &[],
            cpp_raw: false,
            rust_raw: false,
            swift_raw: false,
            line_splices: false,
            opaque: &[],
        }
    }
    /// Jinja's own prose. `{{ }}` and `{% %}` are code and are left alone;
    /// only `{# #}` is a comment.
    fn template_prose() -> Self {
        Rules {
            line: &[],
            line_directives: &[],
            block: &[("{#", "#}")],
            nests: false,
            strings: &[],
            char_literals: false,
            prose_when_line_initial: &[],
            cpp_raw: false,
            rust_raw: false,
            swift_raw: false,
            line_splices: false,
            opaque: &[],
        }
    }
    /// The same language, read through a template.
    fn with_template_tags(self) -> Self {
        Rules {
            opaque: TEMPLATE_TAGS,
            ..self
        }
    }
}

/// The first characters of whatever a set of rules reads as something other
/// than plain code. Most of a source is none of them, and one look here passes
/// over such a character, where asking each rule in turn was most of what
/// reading a template cost.
struct Openers {
    ascii: [bool; 128],
    /// Whether any opener begins with a character outside ASCII.
    others: bool,
}

impl Openers {
    fn of(rules: &Rules) -> Openers {
        // Destructured whole, so that a rule added to [`Rules`] is judged here:
        // an opener left out would never be looked for.
        let Rules {
            line,
            line_directives: _, // line comments, told apart once one has opened
            block,
            nests: _,
            strings,
            char_literals,
            prose_when_line_initial: _, // strings, told apart once one has opened
            cpp_raw,
            rust_raw,
            swift_raw,
            line_splices: _,
            opaque,
        } = rules;
        let mut openers = Openers {
            ascii: [false; 128],
            others: false,
        };
        let spelled = line
            .iter()
            .copied()
            .chain(block.iter().map(|(open, _)| *open))
            .chain(strings.iter().map(|string| string.delim))
            .chain(opaque.iter().map(|(open, _)| *open))
            .filter_map(|opener| opener.chars().next());
        let by_shape = [
            (*char_literals, '\''),
            (*cpp_raw, 'R'),
            (*rust_raw, 'r'),
            (*swift_raw, '#'),
        ];
        let by_shape = by_shape
            .into_iter()
            .filter_map(|(reads, first)| reads.then_some(first));
        for first in spelled.chain(by_shape) {
            match openers.ascii.get_mut(first as usize) {
                Some(slot) => *slot = true,
                None => openers.others = true,
            }
        }
        openers
    }

    /// Whether something the rules read may open with `c`.
    fn hold(&self, c: char) -> bool {
        self.ascii.get(c as usize).copied().unwrap_or(self.others)
    }
}

fn classify_chars(s: &[char], rules: &Rules) -> Vec<Class> {
    classify_from(s, rules, &Openers::of(rules))
}

/// [`classify_chars`], asking the rules at the characters `openers` holds.
fn classify_from(s: &[char], rules: &Rules, openers: &Openers) -> Vec<Class> {
    let mut class = vec![Class::Code; s.len()];
    let mut i = 0usize;
    while i < s.len() {
        if !openers.hold(s[i]) {
            i += 1;
            continue;
        }
        if let Some(end) = end_of_opaque(s, i, rules) {
            i = end;
            continue;
        }
        // A prefixed raw string before a plain one: `r#"…"#` begins at the
        // `r`, and reading it from its `"` instead ends the literal at the
        // first quote the author's text contains.
        if rules.rust_raw {
            if let Some(end) = end_of_rust_raw_string(s, i) {
                mark(&mut class, i, end, Class::RawLiteral);
                i = end;
                continue;
            }
        }
        if rules.swift_raw {
            if let Some(end) = end_of_swift_raw_string(s, i) {
                mark(&mut class, i, end, Class::RawLiteral);
                i = end;
                continue;
            }
        }
        if rules.cpp_raw {
            if let Some(end) = end_of_cpp_raw_string(s, i) {
                mark(&mut class, i, end, Class::RawLiteral);
                i = end;
                continue;
            }
        }
        // A character literal before a string: `'"'` holds a quote that
        // opens nothing.
        if rules.char_literals {
            if let Some(end) = end_of_char_literal(s, i) {
                mark(&mut class, i, end, Class::Literal);
                i = end;
                continue;
            }
        }
        // A string literal before a comment: a `//` inside one is data, and
        // `http://` in a URL is the case that proves it.
        if let Some(delim) = opening_string(s, i, rules) {
            let end = end_of_string(s, i, delim, rules);
            let kind = if delim.raw {
                Class::RawLiteral
            } else if rules.prose_when_line_initial.contains(&delim.delim) && begins_a_line(s, i) {
                Class::DocLiteral
            } else {
                Class::Literal
            };
            mark(&mut class, i, end, kind);
            i = end;
            continue;
        }
        if rules.line.iter().any(|m| starts_with(s, i, m)) {
            let start = i;
            while i < s.len() && s[i] != '\n' {
                if rules.line_splices && s[i] == '\\' {
                    match (s.get(i + 1), s.get(i + 2)) {
                        (Some('\n'), _) => {
                            i += 2;
                            continue;
                        }
                        (Some('\r'), Some('\n')) => {
                            i += 3;
                            continue;
                        }
                        _ => {}
                    }
                }
                i = end_of_opaque(s, i, rules).unwrap_or(i + 1);
            }
            let directive = rules
                .line_directives
                .iter()
                .any(|d| starts_with(s, start, d))
                && begins_a_line(s, start);
            let kind = if directive {
                Class::Directive
            } else {
                Class::Comment
            };
            mark(&mut class, start, i, kind);
            continue;
        }
        if let Some((open, close)) = rules.block.iter().find(|(o, _)| starts_with(s, i, o)) {
            let start = i;
            let mut depth = 1usize;
            i += open.chars().count();
            while i < s.len() && depth > 0 {
                if let Some(end) = end_of_opaque(s, i, rules) {
                    i = end;
                } else if rules.nests && starts_with(s, i, open) {
                    depth += 1;
                    i += open.chars().count();
                } else if starts_with(s, i, close) {
                    depth -= 1;
                    i += close.chars().count();
                } else {
                    i += 1;
                }
            }
            mark(&mut class, start, i, Class::Comment);
            continue;
        }
        i += 1;
    }
    class
}

fn mark(class: &mut [Class], start: usize, end: usize, kind: Class) {
    let end = end.min(class.len());
    class[start..end].fill(kind);
}

/// Where an opaque span opening at `at` ends, one past its closing delimiter:
/// a template tag, whose end [`end_of_tag`] reads.
fn end_of_opaque(s: &[char], at: usize, rules: &Rules) -> Option<usize> {
    let (open, close) = rules.opaque.iter().find(|(o, _)| starts_with(s, at, o))?;
    Some(end_of_tag(s, at + open.chars().count(), close))
}

/// Whether only whitespace precedes `at` on its line.
fn begins_a_line(s: &[char], at: usize) -> bool {
    let mut i = at;
    while i > 0 {
        i -= 1;
        if s[i] == '\n' {
            return true;
        }
        if !s[i].is_whitespace() {
            return false;
        }
    }
    true
}

/// The string delimiter opening at `at`, if one does.
fn opening_string(s: &[char], at: usize, rules: &Rules) -> Option<StringDelim> {
    rules
        .strings
        .iter()
        .find(|d| starts_with(s, at, d.delim))
        .copied()
}

/// Where the string opening at `at` ends, one past its closing delimiter.
fn end_of_string(s: &[char], at: usize, delim: StringDelim, rules: &Rules) -> usize {
    let width = delim.delim.chars().count();
    let mut i = at + width;
    while i < s.len() {
        if let Some(end) = end_of_opaque(s, i, rules) {
            i = end;
            continue;
        }
        if delim.escapes && s[i] == '\\' {
            i += 2;
            continue;
        }
        if starts_with(s, i, delim.delim) {
            return i + width;
        }
        i += 1;
    }
    s.len()
}

/// Where a Rust raw string `r"`, `r#"`, `r##"` … opening at `at` ends, if one
/// does. An optional `b` prefix is part of the token and is accepted.
///
/// The closing delimiter carries the same number of `#` as the opening one,
/// which is the whole point of the form and the reason it needs its own arm:
/// nothing inside ends it early.
fn end_of_rust_raw_string(s: &[char], at: usize) -> Option<usize> {
    if s[at] != 'r' {
        return None;
    }
    // `r` may be preceded by `b` (a raw byte string) and by nothing else that
    // could make it the tail of an identifier — `for"` is not a raw string.
    let before = if at > 0 && s[at - 1] == 'b' {
        at - 1
    } else {
        at
    };
    if before > 0 && (s[before - 1].is_alphanumeric() || s[before - 1] == '_') {
        return None;
    }
    let mut j = at + 1;
    let mut hashes = 0usize;
    while j < s.len() && s[j] == '#' {
        hashes += 1;
        j += 1;
    }
    if j >= s.len() || s[j] != '"' {
        return None;
    }
    let closing: String = std::iter::once('"')
        .chain(std::iter::repeat_n('#', hashes))
        .collect();
    let mut k = j + 1;
    while k < s.len() {
        if starts_with(s, k, &closing) {
            return Some(k + closing.chars().count());
        }
        k += 1;
    }
    Some(s.len())
}

/// Where a Swift raw string `#"`, `##"`, `#"""` … opening at `at` ends, if one
/// does.
///
/// The closing delimiter is the opening quote — one or three — followed by the
/// same number of `#`, so nothing inside ends it early. A `#` that is not the
/// first of a run (`x##"`), or a run not followed by a quote (`#if`,
/// `#sourceLocation`), opens nothing here.
fn end_of_swift_raw_string(s: &[char], at: usize) -> Option<usize> {
    if s[at] != '#' || (at > 0 && s[at - 1] == '#') {
        return None;
    }
    let mut j = at;
    let mut hashes = 0usize;
    while j < s.len() && s[j] == '#' {
        hashes += 1;
        j += 1;
    }
    let quote = if starts_with(s, j, "\"\"\"") {
        "\"\"\""
    } else if starts_with(s, j, "\"") {
        "\""
    } else {
        return None;
    };
    let closing: String = quote
        .chars()
        .chain(std::iter::repeat_n('#', hashes))
        .collect();
    let mut k = j + quote.chars().count();
    while k < s.len() {
        if starts_with(s, k, &closing) {
            return Some(k + closing.chars().count());
        }
        k += 1;
    }
    Some(s.len())
}

/// One past a character literal opening at `at` — one character between
/// quotes (`'"'`), or an escape (`'\''`, `'\\'`, `'\x41'`, `'\u{1F600}'`) —
/// or `None` when no literal opens there.
///
/// Read by shape, which is what keeps out the two other uses of `'`: a
/// digit separator follows a digit (`0x0000'FFFF`), and a Rust lifetime
/// (`'a`) never closes one character later.
fn end_of_char_literal(s: &[char], at: usize) -> Option<usize> {
    /// The longest escape any of the languages writes, quotes included:
    /// `'\u{10FFFF}'`.
    const LONGEST: usize = 12;
    if s.get(at) != Some(&'\'') {
        return None;
    }
    if at > 0 && (s[at - 1].is_alphanumeric() || s[at - 1] == '_') {
        return None;
    }
    match *s.get(at + 1)? {
        '\\' => {
            // The escaped character may itself be a quote (`'\''`), so the
            // search for the closing one starts after it.
            let limit = (at + LONGEST).min(s.len());
            (at + 3..limit)
                .take_while(|&j| s[j] != '\n')
                .find(|&j| s[j] == '\'')
                .map(|j| j + 1)
        }
        '\'' | '\n' => None,
        _ => (s.get(at + 2) == Some(&'\'')).then_some(at + 3),
    }
}

/// Where a C++ raw string `R"delim(` opening at `at` ends, if one does.
fn end_of_cpp_raw_string(s: &[char], at: usize) -> Option<usize> {
    if s[at] != 'R' || at + 1 >= s.len() || s[at + 1] != '"' {
        return None;
    }
    if at > 0 && (s[at - 1].is_alphanumeric() || s[at - 1] == '_') {
        return None;
    }
    let mut j = at + 2;
    let mut delim = String::new();
    while j < s.len() && s[j] != '(' {
        delim.push(s[j]);
        j += 1;
    }
    if j >= s.len() {
        return None;
    }
    let closing = format!("){delim}\"");
    let mut k = j + 1;
    while k < s.len() {
        if starts_with(s, k, &closing) {
            return Some(k + closing.chars().count());
        }
        k += 1;
    }
    Some(s.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Passing over the characters nothing opens with changes the class of no
    /// character: every template reads the same where the rules are asked at
    /// each of its characters. Turns red if [`Openers`] leaves out what a rule
    /// opens with.
    #[test]
    fn a_character_nothing_opens_with_is_passed_over_and_no_other() {
        let every = Openers {
            ascii: [true; 128],
            others: true,
        };
        for (name, template) in crate::template_tree::templates() {
            let chars: Vec<char> = template.chars().collect();
            for syntax in [
                Syntax::CFamily,
                Syntax::Go,
                Syntax::Kotlin,
                Syntax::Python,
                Syntax::Rust,
                Syntax::Swift,
                Syntax::Ttcn3,
            ] {
                for rules in [syntax.rules(), syntax.rules().with_template_tags()] {
                    assert!(
                        classify_chars(&chars, &rules) == classify_from(&chars, &rules, &every),
                        "{name} read as {syntax:?}"
                    );
                }
            }
            let prose = Rules::template_prose();
            assert!(
                classify_chars(&chars, &prose) == classify_from(&chars, &prose, &every),
                "the prose of {name}"
            );
        }
    }

    fn contexts(template: &str, syntax: Syntax) -> Vec<(String, Class)> {
        interpolations(template, syntax)
            .into_iter()
            .map(|i| (i.tag, i.context))
            .collect()
    }

    /// A quote inside a character literal opens nothing, and the two other
    /// uses of `'` — a digit separator, a Rust lifetime — are not literals.
    /// The first shape is the one that turned a C comment after
    /// `case '"':` into code.
    #[test]
    fn a_character_literal_holding_a_quote_opens_no_string() {
        let c = "switch (c) { case '\"': x = '\\''; break; }\n/* {{ y }} */\n";
        assert_eq!(
            contexts(c, Syntax::CFamily)[0].1,
            Class::Comment,
            "C-family"
        );
        let go = "r := '\"'\n// {{ y }}\n";
        assert_eq!(contexts(go, Syntax::Go)[0].1, Class::Comment, "Go");
        let kt = "val q = '\"'\n// {{ y }}\n";
        assert_eq!(contexts(kt, Syntax::Kotlin)[0].1, Class::Comment, "Kotlin");
        let rs = "fn f<'a>(s: &'a str) -> char { '\"' }\n// {{ y }}\n";
        assert_eq!(contexts(rs, Syntax::Rust)[0].1, Class::Comment, "Rust");
        // A digit separator is not a literal: the comment after it stays one,
        // and the string after it stays a string.
        let sep = "auto m = 0x0000'FFFF'FFFF'FFFFULL; // {{ a }}\nconst char *s = \"{{ b }}\";\n";
        let sep = contexts(sep, Syntax::CFamily);
        assert_eq!(
            (sep[0].1, sep[1].1),
            (Class::Comment, Class::Literal),
            "{sep:?}"
        );
    }

    #[test]
    fn a_c_line_comment_continues_across_a_backslash_newline() {
        let t = "// a \\\nint b = {{ x }};\nint c = {{ y }};\n";
        let c = contexts(t, Syntax::CFamily);
        assert_eq!((c[0].1, c[1].1), (Class::Comment, Class::Code), "{c:?}");
        // Go does not splice, so the same text is code on its second line.
        let go = contexts(t, Syntax::Go);
        assert_eq!(go[0].1, Class::Code, "{go:?}");
    }

    #[test]
    fn a_tag_takes_the_class_of_the_place_it_sits_in() {
        let t = "int a = {{ x }}; /* {{ y }} */ const char *s = \"{{ z }}\";\n";
        assert_eq!(
            contexts(t, Syntax::CFamily),
            vec![
                ("{{ x }}".to_string(), Class::Code),
                ("{{ y }}".to_string(), Class::Comment),
                ("{{ z }}".to_string(), Class::Literal),
            ]
        );
    }

    /// A raw literal is its own class, in each syntax that has one.
    ///
    /// Told apart from [`Class::Literal`] because the two need OPPOSITE
    /// treatment from a value written into them: escaping is what makes one
    /// safe and what corrupts the other.
    #[test]
    fn a_raw_literal_is_not_an_escapable_one() {
        for (syntax, template) in [
            (Syntax::Go, "x := `{{ v }}`\n"),
            (Syntax::Rust, "let x = r#\"{{ v }}\"#;\n"),
            (Syntax::CFamily, "auto x = R\"xml({{ v }})xml\";\n"),
            (Syntax::Kotlin, "val x = \"\"\"{{ v }}\"\"\"\n"),
            (Syntax::Swift, "let x = #\"{{ v }}\"#\n"),
            (Syntax::Swift, "let x = ##\"{{ v }}\"##\n"),
            (Syntax::Swift, "let x = #\"\"\"\n{{ v }}\n\"\"\"#\n"),
        ] {
            let found = contexts(template, syntax);
            assert_eq!(
                found,
                vec![("{{ v }}".to_string(), Class::RawLiteral)],
                "{syntax:?}"
            );
        }
    }

    /// A Rust raw string ends at its own `"#`, not at the first quote its
    /// content carries.
    ///
    /// The reading this replaces ended the literal at the `"` before `c`, so
    /// everything after it read as CODE — and an interpolation two characters
    /// later was classified as sitting in running Rust.
    #[test]
    fn a_rust_raw_string_is_not_ended_by_a_quote_it_contains() {
        let t = "let x = r#\"<a b=\"c\">{{ v }}</a>\"#;\nlet y = {{ w }};\n";
        assert_eq!(
            contexts(t, Syntax::Rust),
            vec![
                ("{{ v }}".to_string(), Class::RawLiteral),
                ("{{ w }}".to_string(), Class::Code),
            ]
        );
    }

    /// A Swift raw string ends at its own closing quote and `#`s, not at a
    /// quote its content carries, and the same words in a plain string do not
    /// make it one.
    #[test]
    fn a_swift_raw_string_is_not_ended_by_a_quote_it_contains() {
        let t = "let x = #\"<a b=\"c\">{{ v }}</a>\"#\nlet y = {{ w }}\n";
        assert_eq!(
            contexts(t, Syntax::Swift),
            vec![
                ("{{ v }}".to_string(), Class::RawLiteral),
                ("{{ w }}".to_string(), Class::Code),
            ]
        );
        // One `#` closes nothing opened with two.
        let two = "let x = ##\"a\"#{{ v }}\"##\nlet y = {{ w }}\n";
        assert_eq!(
            contexts(two, Syntax::Swift),
            vec![
                ("{{ v }}".to_string(), Class::RawLiteral),
                ("{{ w }}".to_string(), Class::Code),
            ]
        );
    }

    /// A Swift `"""` string is multi-line and processes its escapes, so it is an
    /// escapable literal; a compiler directive is code, not a raw string; a block
    /// comment nests; and `'` opens nothing.
    #[test]
    fn swift_reads_its_strings_comments_and_directives() {
        let t = "let a = \"\"\"\n{{ a }}\n\"\"\"\n\
                 #sourceLocation(file: \"x\", line: 1)\n{{ b }}\n\
                 /* one /* two {{ c }} */ still {{ d }} */ {{ e }}\n\
                 let s = \"it's {{ f }}\"\n";
        assert_eq!(
            contexts(t, Syntax::Swift),
            vec![
                ("{{ a }}".to_string(), Class::Literal),
                ("{{ b }}".to_string(), Class::Code),
                ("{{ c }}".to_string(), Class::Comment),
                ("{{ d }}".to_string(), Class::Comment),
                ("{{ e }}".to_string(), Class::Code),
                ("{{ f }}".to_string(), Class::Literal),
            ]
        );
    }

    /// Python's triple quote is NOT raw: it ends at three quotes whatever
    /// precedes them, and it still reads `\n` as a newline.
    ///
    /// The two facts were one field once, and reading the second off the first
    /// called every docstring raw — which would have left every value written
    /// into one unescaped.
    #[test]
    fn pythons_triple_quote_is_escapable_rather_than_raw() {
        let doc = contexts("\"\"\"{{ v }}\"\"\"\n", Syntax::Python);
        assert_eq!(doc, vec![("{{ v }}".to_string(), Class::DocLiteral)]);
        let mid = contexts("x = \"\"\"{{ v }}\"\"\"\n", Syntax::Python);
        assert_eq!(mid, vec![("{{ v }}".to_string(), Class::Literal)]);
    }

    /// A Go `//line` that begins a line is a directive; the same words after
    /// code, spelled `// line`, or read in a language with no such directive
    /// are a comment.
    ///
    /// The two need opposite treatment from a value written into them: a
    /// comment's is encoded, and a directive's reaches the compiler byte for
    /// byte, where an encoded file name names a file that does not exist.
    #[test]
    fn a_go_line_directive_is_not_a_comment() {
        let t = "//line {{ f }}:{{ n }}\n\t//line {{ g }}:1\nx := 1 //line {{ h }}:1\n// line {{ i }}\n";
        assert_eq!(
            contexts(t, Syntax::Go),
            vec![
                ("{{ f }}".to_string(), Class::Directive),
                ("{{ n }}".to_string(), Class::Directive),
                ("{{ g }}".to_string(), Class::Directive),
                ("{{ h }}".to_string(), Class::Comment),
                ("{{ i }}".to_string(), Class::Comment),
            ]
        );
        assert!(contexts(t, Syntax::CFamily)
            .iter()
            .all(|(_, c)| *c == Class::Comment));
    }

    #[test]
    fn nothing_inside_a_tag_opens_a_comment_or_a_string() {
        let t = "int a = {{ x | default(\"//\") }}; int b = {{ y }};\n";
        assert!(contexts(t, Syntax::CFamily)
            .iter()
            .all(|(_, c)| *c == Class::Code));
    }

    /// A `}}` or `%}` inside a string a tag's expression holds ends no tag,
    /// as Jinja reads it, and a backslash in that string escapes the quote after
    /// it. Read the other way, the first tag here ended inside its string and
    /// the quote left behind opened a C string, which put `{{ a }}` and
    /// `{{ b }}` in a literal: the shape that wrote a test component's
    /// module parameter name as `\"job\"` (`_macros/c_saved_value.jinja2`).
    #[test]
    fn a_close_inside_a_tags_string_ends_no_tag() {
        let t = "f((t[{{ n }}]){{ \"{{0u, false}}\" }}, {{ a }});\n\
                 {% if x == \"%}\" %}g({{ b }});{% endif %}\n\
                 h({{ 'q\\'}}' }}, {{ c }});\n";
        assert_eq!(
            contexts(t, Syntax::CFamily),
            vec![
                ("{{ n }}".to_string(), Class::Code),
                ("{{ \"{{0u, false}}\" }}".to_string(), Class::Code),
                ("{{ a }}".to_string(), Class::Code),
                ("{{ b }}".to_string(), Class::Code),
                ("{{ 'q\\'}}' }}".to_string(), Class::Code),
                ("{{ c }}".to_string(), Class::Code),
            ]
        );
    }

    #[test]
    fn tags_that_render_nothing_are_not_found() {
        let t = "{# {{ a }} #}\n{% raw %}// {{ b }}{% endraw %}\n// {{ c }}\n";
        let found = interpolations(t, Syntax::CFamily);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].tag, "{{ c }}");
        assert_eq!(found[0].line, 3);
    }

    #[test]
    fn the_name_decides_the_syntax_before_the_backend_does() {
        assert_eq!(
            Syntax::of_template("state_machine.rs.jinja2", Language::Cpp),
            Syntax::Rust
        );
        assert_eq!(
            Syntax::of_template("actions/log.jinja2", Language::Cpp),
            Syntax::CFamily
        );
        assert_eq!(
            Syntax::of_template("_macros/sce_map_marker.jinja2", Language::Python),
            Syntax::Python
        );
        assert_eq!(
            Syntax::of_template("forge/c/buffer_pool.ld.jinja2", Language::C11),
            Syntax::CFamily
        );
        assert_eq!(
            Syntax::of_template("state_machine.swift.jinja2", Language::Cpp),
            Syntax::Swift
        );
        assert_eq!(
            Syntax::of_template("ttcn3/types_module.ttcn.jinja2", Language::Cpp),
            Syntax::Ttcn3
        );
    }

    /// TTCN-3 reads its comments as C does, and a `"` its string holds as two
    /// quotes: the value after `""` is still inside the string, a backslash
    /// ends nothing, and an octet string is code.
    #[test]
    fn ttcn3_reads_its_strings_and_comments() {
        let t = "var charstring s := \"a\"\"{{ a }}\\\" & {{ b }};\n\
                 // {{ c }}\n/* {{ d }} */ {{ e }}\n\
                 var octetstring o := '{{ f }}'O;\n";
        assert_eq!(
            contexts(t, Syntax::Ttcn3),
            vec![
                ("{{ a }}".to_string(), Class::Literal),
                ("{{ b }}".to_string(), Class::Code),
                ("{{ c }}".to_string(), Class::Comment),
                ("{{ d }}".to_string(), Class::Comment),
                ("{{ e }}".to_string(), Class::Code),
                ("{{ f }}".to_string(), Class::Code),
            ]
        );
    }

    #[test]
    fn a_filter_covers_the_value_only_without_a_top_level_operator() {
        assert!(applies_last_to_the_whole_value(
            "{{ x | comment_text }}",
            "comment_text"
        ));
        assert!(applies_last_to_the_whole_value(
            "{{- (a ~ b) | comment_text -}}",
            "comment_text"
        ));
        assert!(!applies_last_to_the_whole_value(
            "{{ a ~ b | comment_text }}",
            "comment_text"
        ));
        assert!(!applies_last_to_the_whole_value(
            "{{ a if c else b | comment_text }}",
            "comment_text"
        ));
        assert!(!applies_last_to_the_whole_value(
            "{{ x | comment_text | upper }}",
            "comment_text"
        ));
        assert!(applies_last_to_the_whole_value(
            "{{ x | default('a - b') | comment_text }}",
            "comment_text"
        ));
    }
}
