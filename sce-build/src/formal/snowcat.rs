// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The types of Apalache's type system (Snowcat) as a module's annotations
//! write them (`@type:` and `@typeAlias:`), read so that the judge writes a
//! value as Apalache reads a value of its type: an observation as the model's
//! value (docs/adr/0190, D4), the data a step of a run says in the saved form
//! (docs/adr/0156, D17), and each state of a behaviour TLC printed, which
//! Apalache is given to validate (`super::witness`).
//!
//! A type is read whole, an alias by its name; [`resolved`] reads each alias
//! in the text of the modules that declare it, as Apalache does where it
//! types a module. The variables a module declares are read with the type the
//! annotation before each gives it ([`declared_variables`]).

use std::fmt;

/// A type of Apalache's type system (Snowcat), as an annotation writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Snowcat {
    Int,
    Bool,
    Str,
    Unit,
    Seq(Box<Snowcat>),
    Set(Box<Snowcat>),
    /// A function, from the type of its domain to the type of its values.
    Fun(Box<Snowcat>, Box<Snowcat>),
    /// A tuple, the type of each place in order.
    Tuple(Vec<Snowcat>),
    /// A record, each field by its name.
    Record(Vec<(String, Snowcat)>),
    /// A variant type, each alternative by its tag and the type it carries.
    Variants(Vec<(String, Snowcat)>),
    /// An alias a module declares (`$name`), by its name.
    Alias(String),
    /// A type variable, or another name that is no type of its own, as it is
    /// written.
    Name(String),
}

/// `items` written one after another, separated by `separator`.
fn joined<T: fmt::Display>(
    f: &mut fmt::Formatter<'_>,
    items: impl Iterator<Item = T>,
    separator: &str,
) -> fmt::Result {
    for (at, item) in items.enumerate() {
        if at > 0 {
            f.write_str(separator)?;
        }
        write!(f, "{item}")?;
    }
    Ok(())
}

impl fmt::Display for Snowcat {
    /// The type as an annotation writes it, which [`parse_type`] reads back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Snowcat::Int => f.write_str("Int"),
            Snowcat::Bool => f.write_str("Bool"),
            Snowcat::Str => f.write_str("Str"),
            Snowcat::Unit => f.write_str("UNIT"),
            Snowcat::Seq(item) => write!(f, "Seq({item})"),
            Snowcat::Set(item) => write!(f, "Set({item})"),
            Snowcat::Fun(domain, range) => match **domain {
                Snowcat::Fun(..) | Snowcat::Variants(_) => write!(f, "({domain}) -> {range}"),
                _ => write!(f, "{domain} -> {range}"),
            },
            Snowcat::Tuple(items) => {
                f.write_str("<<")?;
                joined(f, items.iter(), ", ")?;
                f.write_str(">>")
            }
            Snowcat::Record(fields) => {
                f.write_str("{")?;
                joined(
                    f,
                    fields.iter().map(|(name, ty)| format!("{name}: {ty}")),
                    ", ",
                )?;
                f.write_str("}")
            }
            Snowcat::Variants(alternatives) => joined(
                f,
                alternatives.iter().map(|(tag, ty)| format!("{tag}({ty})")),
                " | ",
            ),
            Snowcat::Alias(name) => write!(f, "${name}"),
            Snowcat::Name(name) => f.write_str(name),
        }
    }
}

/// A token of a type's text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(String),
    Mark(&'static str),
}

/// The tokens of a type's text: names (with an alias's `$`) and marks.
fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
            continue;
        }
        if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            let start = at;
            at += 1;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            found.push(Token::Word(chars[start..at].iter().collect()));
            continue;
        }
        let two: String = chars[at..chars.len().min(at + 2)].iter().collect();
        let mark = match (two.as_str(), c) {
            ("<<", _) => "<<",
            (">>", _) => ">>",
            ("->", _) => "->",
            ("=>", _) => "=>",
            (_, '(') => "(",
            (_, ')') => ")",
            (_, '{') => "{",
            (_, '}') => "}",
            (_, ':') => ":",
            (_, ',') => ",",
            (_, '|') => "|",
            _ => return Err(format!("`{c}` is no part of a type")),
        };
        at += mark.len();
        found.push(Token::Mark(mark));
    }
    Ok(found)
}

/// One alternative of a union: a type, or a variant of a tag.
enum Alternative {
    Plain(Snowcat),
    Variant(String, Snowcat),
}

/// A reader of a type's tokens, by recursive descent.
struct Reader {
    tokens: Vec<Token>,
    at: usize,
}

impl Reader {
    fn mark(&mut self, mark: &str) -> bool {
        if matches!(self.tokens.get(self.at), Some(Token::Mark(found)) if *found == mark) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, mark: &str) -> Result<(), String> {
        if self.mark(mark) {
            Ok(())
        } else {
            Err(format!("`{mark}` is missing"))
        }
    }

    fn word(&mut self) -> Result<String, String> {
        match self.tokens.get(self.at) {
            Some(Token::Word(word)) => {
                let word = word.clone();
                self.at += 1;
                Ok(word)
            }
            _ => Err("a name is missing".to_string()),
        }
    }

    /// A type: alternatives separated by `|`, perhaps the domain of a
    /// function whose values are the type after `->`.
    fn union(&mut self) -> Result<Snowcat, String> {
        let mut plain = Vec::new();
        let mut variants = Vec::new();
        loop {
            match self.alternative()? {
                Alternative::Plain(ty) => plain.push(ty),
                Alternative::Variant(tag, ty) => variants.push((tag, ty)),
            }
            if !self.mark("|") {
                break;
            }
        }
        let ty = match (plain.len(), variants.is_empty()) {
            (1, true) => plain.remove(0),
            (0, false) => Snowcat::Variants(variants),
            _ => return Err("a union of variants and a type that is none".to_string()),
        };
        if self.mark("->") {
            let range = self.union()?;
            return Ok(Snowcat::Fun(Box::new(ty), Box::new(range)));
        }
        Ok(ty)
    }

    fn alternative(&mut self) -> Result<Alternative, String> {
        if self.mark("{") {
            let mut fields = Vec::new();
            if !self.mark("}") {
                loop {
                    let name = self.word()?;
                    self.expect(":")?;
                    fields.push((name, self.union()?));
                    if self.mark("}") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            return Ok(Alternative::Plain(Snowcat::Record(fields)));
        }
        if self.mark("<<") {
            let mut items = Vec::new();
            loop {
                items.push(self.union()?);
                if self.mark(">>") {
                    break;
                }
                self.expect(",")?;
            }
            return Ok(Alternative::Plain(Snowcat::Tuple(items)));
        }
        if self.mark("(") {
            let inner = self.union()?;
            self.expect(")")?;
            return Ok(Alternative::Plain(inner));
        }
        let word = self.word()?;
        if self.mark("(") {
            let inner = self.union()?;
            self.expect(")")?;
            return Ok(match word.as_str() {
                "Seq" => Alternative::Plain(Snowcat::Seq(Box::new(inner))),
                "Set" => Alternative::Plain(Snowcat::Set(Box::new(inner))),
                _ => Alternative::Variant(word, inner),
            });
        }
        if let Some(alias) = word.strip_prefix('$') {
            return Ok(Alternative::Plain(Snowcat::Alias(alias.to_string())));
        }
        Ok(Alternative::Plain(match word.as_str() {
            "Int" => Snowcat::Int,
            "Bool" => Snowcat::Bool,
            "Str" => Snowcat::Str,
            "UNIT" => Snowcat::Unit,
            other => Snowcat::Name(other.to_string()),
        }))
    }
}

/// The type a type's text in Snowcat's notation is.
pub fn parse_type(text: &str) -> Result<Snowcat, String> {
    let mut reader = Reader {
        tokens: tokens(text)?,
        at: 0,
    };
    let ty = reader.union()?;
    if reader.at != reader.tokens.len() {
        return Err("more follows the type".to_string());
    }
    Ok(ty)
}

/// The text of the alias `name` a module's text declares
/// (`@typeAlias: name = ...;`), or none where it declares none.
pub fn alias_text<'t>(module_text: &'t str, name: &str) -> Option<&'t str> {
    let head = format!("@typeAlias: {name} =");
    let start = module_text.find(&head)? + head.len();
    let rest = &module_text[start..];
    Some(&rest[..rest.find(';')?])
}

/// `ty` with each alias it names read as the type `module_text` declares it
/// to be, the text of the modules that declare the aliases; or why one
/// cannot be read: an alias no module declares, one that cannot be read, or
/// one written by itself.
pub fn resolved(ty: &Snowcat, module_text: &str) -> Result<Snowcat, String> {
    resolved_within(ty, module_text, &mut Vec::new())
}

/// [`resolved`], within the aliases `open` being read, each of which is
/// written by itself where it is reached again.
fn resolved_within(
    ty: &Snowcat,
    module_text: &str,
    open: &mut Vec<String>,
) -> Result<Snowcat, String> {
    Ok(match ty {
        Snowcat::Int | Snowcat::Bool | Snowcat::Str | Snowcat::Unit | Snowcat::Name(_) => {
            ty.clone()
        }
        Snowcat::Seq(item) => Snowcat::Seq(Box::new(resolved_within(item, module_text, open)?)),
        Snowcat::Set(item) => Snowcat::Set(Box::new(resolved_within(item, module_text, open)?)),
        Snowcat::Fun(domain, range) => Snowcat::Fun(
            Box::new(resolved_within(domain, module_text, open)?),
            Box::new(resolved_within(range, module_text, open)?),
        ),
        Snowcat::Tuple(items) => Snowcat::Tuple(
            items
                .iter()
                .map(|item| resolved_within(item, module_text, open))
                .collect::<Result<_, _>>()?,
        ),
        Snowcat::Record(fields) => Snowcat::Record(named_within(fields, module_text, open)?),
        Snowcat::Variants(alternatives) => {
            Snowcat::Variants(named_within(alternatives, module_text, open)?)
        }
        Snowcat::Alias(name) => {
            if open.contains(name) {
                return Err(format!("the alias `${name}` is written by itself"));
            }
            let text = alias_text(module_text, name)
                .ok_or_else(|| format!("no module declares the alias `${name}`"))?;
            let read = parse_type(text)
                .map_err(|why| format!("the alias `${name}` cannot be read: {why}"))?;
            open.push(name.clone());
            let held = resolved_within(&read, module_text, open)?;
            open.pop();
            held
        }
    })
}

/// Each of `named` (a record's fields, a union's alternatives) with its type
/// [`resolved`], within the aliases `open` being read.
fn named_within(
    named: &[(String, Snowcat)],
    module_text: &str,
    open: &mut Vec<String>,
) -> Result<Vec<(String, Snowcat)>, String> {
    named
        .iter()
        .map(|(name, ty)| Ok((name.clone(), resolved_within(ty, module_text, open)?)))
        .collect()
}

/// The type an annotation in `comment`, a line comment's text, gives:
/// what follows `@type:` up to the `;` that ends it; none where it holds
/// none.
fn annotation(comment: &str) -> Option<String> {
    let start = comment.find("@type:")? + "@type:".len();
    let rest = &comment[start..];
    Some(rest[..rest.find(';')?].trim().to_string())
}

/// `text` with each block comment `(* .. *)` (nested ones within it) taken
/// out but for its line breaks, so every other line stays where it was; a
/// line comment is kept whole, since an annotation of a declaration stands
/// in one, and a `(*` in it opens nothing.
fn without_block_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut kept = String::with_capacity(text.len());
    let mut depth = 0usize;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        if depth == 0 && c == '\\' && next == Some('*') {
            while at < chars.len() && chars[at] != '\n' {
                kept.push(chars[at]);
                at += 1;
            }
            continue;
        }
        if c == '(' && next == Some('*') {
            depth += 1;
            at += 2;
            continue;
        }
        if depth > 0 && c == '*' && next == Some(')') {
            depth -= 1;
            at += 2;
            continue;
        }
        if depth == 0 || c == '\n' {
            kept.push(c);
        }
        at += 1;
    }
    kept
}

/// Each variable `module_text` declares, in order, with the type its
/// annotation gives it as it is written: the `@type:` of the line comments
/// between it and the name before it, or none where none stands there. A
/// declaration is a line whose code begins with `VARIABLE` or `VARIABLES`,
/// and the names after it, over as many lines as end in a comma; a block
/// comment is no code.
pub fn declared_variables(module_text: &str) -> Vec<(String, Option<String>)> {
    let mut found = Vec::new();
    let mut inside = false;
    let mut annotated: Option<String> = None;
    for line in without_block_comments(module_text).lines() {
        let (code, comment) = match line.find("\\*") {
            Some(at) => (&line[..at], Some(&line[at + 2..])),
            None => (line, None),
        };
        let mut code = code.trim();
        if !inside {
            let head = ["VARIABLES", "VARIABLE"]
                .iter()
                .find_map(|head| code.strip_prefix(head))
                .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
            let Some(rest) = head else {
                continue;
            };
            inside = true;
            annotated = None;
            code = rest.trim();
        }
        if let Some(ty) = comment.and_then(annotation) {
            annotated = Some(ty);
        }
        if code.is_empty() {
            continue;
        }
        for name in code
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            found.push((name.to_string(), annotated.take()));
        }
        inside = code.ends_with(',');
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red if a set, a function, a tuple, a type in parentheses, an
    /// alias or a type variable is read as another type, or a text that is no
    /// type is read as one.
    #[test]
    fn every_kind_of_type_is_read_as_snowcat_writes_it() {
        let int = || Box::new(Snowcat::Int);
        assert_eq!(parse_type("Set(Int)"), Ok(Snowcat::Set(int())));
        assert_eq!(parse_type("Int -> Int"), Ok(Snowcat::Fun(int(), int())));
        assert_eq!(
            parse_type("Str -> (Str -> Bool)"),
            Ok(Snowcat::Fun(
                Box::new(Snowcat::Str),
                Box::new(Snowcat::Fun(
                    Box::new(Snowcat::Str),
                    Box::new(Snowcat::Bool)
                ))
            ))
        );
        assert_eq!(
            parse_type("Seq(<<Str, Int>>)"),
            Ok(Snowcat::Seq(Box::new(Snowcat::Tuple(vec![
                Snowcat::Str,
                Snowcat::Int
            ]))))
        );
        assert_eq!(
            parse_type("$pending"),
            Ok(Snowcat::Alias("pending".to_string()))
        );
        assert_eq!(parse_type("a"), Ok(Snowcat::Name("a".to_string())));
        assert_eq!(
            parse_type("{len: Int, s1: Ev_(UNIT) | Ev_go({n: Int})}"),
            Ok(Snowcat::Record(vec![
                ("len".to_string(), Snowcat::Int),
                (
                    "s1".to_string(),
                    Snowcat::Variants(vec![
                        ("Ev_".to_string(), Snowcat::Unit),
                        (
                            "Ev_go".to_string(),
                            Snowcat::Record(vec![("n".to_string(), Snowcat::Int)])
                        ),
                    ])
                ),
            ]))
        );
        assert!(parse_type("(Int").is_err());
        assert!(parse_type("<<Int Str>>").is_err());
        assert!(parse_type("Int ->").is_err());
    }

    /// Turns red if a type is written back otherwise than an annotation
    /// writes it, so the text a refusal names is not the type read.
    #[test]
    fn a_type_is_written_as_it_is_read() {
        for text in [
            "Int",
            "Seq(Set(Str))",
            "Str -> Str -> Bool",
            "(Str -> Bool) -> Int",
            "<<Str, Int>>",
            "{a: Int, b: Absent(UNIT) | Present(Seq(Int))}",
            "Ev_(UNIT) | Ev_go({n: Int})",
            "$event",
        ] {
            let ty = parse_type(text).expect("a type");
            assert_eq!(ty.to_string(), text);
            assert_eq!(parse_type(&ty.to_string()), Ok(ty));
        }
    }

    /// Turns red if an alias is left in a type resolved, is read from
    /// another alias's text, or one that no module declares, or that is
    /// written by itself, passes as read.
    #[test]
    fn each_alias_is_read_in_the_modules_that_declare_it() {
        let text = "(*\n  @typeAlias: fqueue = {len: Int, s1: $event};\n  \
                    @typeAlias: event =\n          Ev_(UNIT)\n        | Ev_go(UNIT);\n*)\n\
                    \\* @typeAlias: loop = Seq($loop);\n";
        let queue = parse_type("Seq($fqueue)").expect("a type");
        assert_eq!(
            resolved(&queue, text),
            Ok(Snowcat::Seq(Box::new(Snowcat::Record(vec![
                ("len".to_string(), Snowcat::Int),
                (
                    "s1".to_string(),
                    Snowcat::Variants(vec![
                        ("Ev_".to_string(), Snowcat::Unit),
                        ("Ev_go".to_string(), Snowcat::Unit),
                    ])
                ),
            ]))))
        );
        let missing = resolved(&Snowcat::Alias("data".to_string()), text).expect_err("none");
        assert!(
            missing.contains("no module declares the alias `$data`"),
            "{missing}"
        );
        let looped = resolved(&Snowcat::Alias("loop".to_string()), text).expect_err("a loop");
        assert!(looped.contains("written by itself"), "{looped}");
    }

    /// Turns red if a variable is read without the type its annotation
    /// gives it, with the annotation of the variable before it, or from a
    /// block comment, or if a declaration's list is read past its end.
    #[test]
    fn each_variable_is_read_with_the_type_of_its_annotation() {
        let text = "---- MODULE M ----\n\
                    (* VARIABLES\n   hidden *)\n\
                    VARIABLES\n    \\* the active states\n    \\* @type: $fconf;\n    active,\n\
                    \n    \\* @type: Seq($event);\n    internalQueue,\n    untyped\n\n\
                    vars == <<active, internalQueue, untyped>>\n\
                    VARIABLE\n    \\* @type: Int;\n    traceCursor\n\
                    VARIABLE x, y\n====\n";
        assert_eq!(
            declared_variables(text),
            vec![
                ("active".to_string(), Some("$fconf".to_string())),
                ("internalQueue".to_string(), Some("Seq($event)".to_string())),
                ("untyped".to_string(), None),
                ("traceCursor".to_string(), Some("Int".to_string())),
                ("x".to_string(), None),
                ("y".to_string(), None),
            ]
        );
    }
}
