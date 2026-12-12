// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0213, step 8d: no two documents of one C unit write one
//! identifier.
//!
//! C has one namespace for the file-scope names of a program, and the C11
//! backend keeps a document's names apart from another's by the module
//! prefix convention: a machine's names begin with its stem, a forge
//! document's with its own. A convention is not a guarantee. The machine
//! `sm` writes the enumeration constant `SM_STATE_X_0J_MIN_BYTES` for its
//! state `x_0j.min_bytes`, and an enum named `sm_state_x_0j` writes the
//! same identifier for its variant `min_bytes`; an algorithm named
//! `sm_invoke_kid_result_t` writes its function as `sm_invoke_kid_result_t`,
//! which is the result record of the machine's typed `<invoke id="kid">`.
//! Each document is accepted on its own, and a program that includes both
//! does not compile.
//!
//! **Read off what is generated, not predicted.** Every name a template or
//! the generator writes at file scope is found in the text it wrote, so
//! there is no second list of names to fall behind the templates, and a
//! name is held only where it is a name: two documents whose stems are a
//! prefix of one another (`sm` and `sm_reading`) and whose names never
//! meet are not refused.
//!
//! **What one unit is.** The documents one run generates together (`generate
//! --with-imports`, and the set `orchestrate` and `check` compile). The
//! names a unit's files claim are held where C holds them:
//!
//! - every header of the unit against every other, since a program may
//!   include any of them beside any other;
//! - each source file against the headers it includes, directly or through
//!   another header of the unit;
//! - every definition the link joins (a function or an object without
//!   `static`) against every other.
//!
//! A name two documents claim in one of those is refused unless C takes the
//! second claim as the first: a macro defined again with the same
//! replacement, or a type defined again as the same type. A structure, union
//! or enumeration written with no tag is a type of its own each time it is
//! written, so a type defined as one is never defined again as the same type.
//! A definition written under `#ifndef G` beside `#define G` is shared by
//! every document that writes it under the same `G` (a structural type, a
//! build feature's macro), and is held against every other claim of its name
//! as any definition is.
//!
//! **What a declaring macro defines.** A generated file declares an optional
//! value, a map, a set or a bounded list by invoking a macro of the C runtime
//! at file scope (`SCE_OPTIONAL_DECLARE_NAMED(x_optional, x_t)`). The text it
//! expands to is the runtime's and not in the unit's files, so what it defines
//! is read from a table of those macros (`DECLARING`), each name spelled
//! from the invocation's arguments. The table is held to the macros'
//! definitions by a test that expands each one from the runtime's headers and
//! reads what the expansion defines.
//!
//! A declaration that defines nothing (a prototype, an `extern` object, a
//! tag declared ahead) claims nothing: it names what something else
//! defines.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::error::{
    CIdentifierCollision, ForgeError, Located, ManifestError, RelatedRole, RelatedSite,
    SourceLocation,
};
use crate::generator::Language;

/// One file a unit writes: the document it was generated from, the path the
/// unit writes it at (which an `#include "..."` of another file of the unit
/// is resolved against), and its text.
#[derive(Debug, Clone, Copy)]
pub struct UnitFile<'a> {
    pub document: &'a str,
    pub path: &'a str,
    pub text: &'a str,
}

/// One side of a collision: the document, the file and what the file
/// declares the identifier as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claimant {
    pub document: String,
    pub file: String,
    pub what: &'static str,
}

/// Two documents of one unit that write one identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collision {
    pub identifier: String,
    /// The claim in the file the unit wrote first.
    pub first: Claimant,
    /// The claim in the file the unit wrote later, where a refusal is placed.
    pub second: Claimant,
}

/// Refuse a C11 unit two of whose documents write one identifier, naming
/// both ([`first_collision`]); a unit of any other language is not asked.
/// The record is placed on the later document, the earlier one riding as a
/// `related` site, as `manifest/artifact-path-collision` places its record.
pub fn refuse_collisions(
    language: Language,
    files: &[UnitFile<'_>],
) -> Result<(), Located<ForgeError>> {
    if language != Language::C11 {
        return Ok(());
    }
    let Some(collision) = first_collision(files) else {
        return Ok(());
    };
    let Collision {
        identifier,
        first,
        second,
    } = collision;
    let related = RelatedSite {
        role: RelatedRole::ConflictingUse,
        location: SourceLocation {
            file: first.document.clone(),
            line: None,
            col: None,
        },
        actual: None,
    };
    Err(Located::new(
        ForgeError::from(ManifestError::CIdentifierCollision(Box::new(
            CIdentifierCollision {
                identifier,
                document: second.document.clone(),
                file: second.file,
                what: second.what,
                first: first.document,
                first_file: first.file,
                first_what: first.what,
            },
        ))),
        second.document,
        None,
        None,
    )
    .related_to(related))
}

/// A collision found in one translation unit or at the link: the identifier,
/// then the file and claim of the earlier side and of the later one.
type Found = (String, usize, usize, usize, usize);

/// The collision of `files` whose identifier sorts first, if any; between
/// two pairs of one identifier, the one whose files the unit wrote first.
/// A file whose path ends in neither `.h` nor `.c` holds no C name.
pub fn first_collision(files: &[UnitFile<'_>]) -> Option<Collision> {
    let scanned: Vec<Option<Scanned>> = files
        .iter()
        .map(|file| {
            let header = file.path.ends_with(".h");
            (header || file.path.ends_with(".c")).then(|| scan(file.text, header))
        })
        .collect();
    let mut found: Vec<Found> = Vec::new();
    // Every header against every other.
    let header_claims: Vec<(usize, usize)> = files
        .iter()
        .enumerate()
        .filter(|(_, file)| file.path.ends_with(".h"))
        .flat_map(|(index, _)| claims_of(&scanned, index))
        .collect();
    collide(files, &scanned, &header_claims, conflict, &mut found);
    // Each source file against the headers it includes.
    for (index, file) in files.iter().enumerate() {
        if !file.path.ends_with(".c") {
            continue;
        }
        let mut view = claims_of(&scanned, index);
        for header in included(files, &scanned, index) {
            view.extend(claims_of(&scanned, header));
        }
        collide(files, &scanned, &view, conflict, &mut found);
    }
    // Every definition the link joins against every other.
    let linked: Vec<(usize, usize)> = (0..files.len())
        .flat_map(|file| claims_of(&scanned, file))
        .filter(|&(file, claim)| claim_at(&scanned, file, claim).external)
        .collect();
    collide(files, &scanned, &linked, |_, _| true, &mut found);
    found.sort();
    let (identifier, first_file, first_claim, second_file, second_claim) =
        found.into_iter().next()?;
    let claimant = |file: usize, claim: usize| Claimant {
        document: files[file].document.to_string(),
        file: files[file].path.to_string(),
        what: claim_at(&scanned, file, claim).what.noun(),
    };
    Some(Collision {
        identifier,
        first: claimant(first_file, first_claim),
        second: claimant(second_file, second_claim),
    })
}

/// Every claim of the file at `file`, as `(file, claim)`.
fn claims_of(scanned: &[Option<Scanned>], file: usize) -> Vec<(usize, usize)> {
    scanned[file]
        .as_ref()
        .map(|scanned| {
            (0..scanned.claims.len())
                .map(|claim| (file, claim))
                .collect()
        })
        .unwrap_or_default()
}

fn claim_at(scanned: &[Option<Scanned>], file: usize, claim: usize) -> &Claim {
    &scanned[file]
        .as_ref()
        .expect("a claim is of a scanned file")
        .claims[claim]
}

/// Add to `found` every pair of `view`'s claims of one identifier, from two
/// documents, that `conflicts` holds apart, the file the unit wrote first
/// first.
fn collide(
    files: &[UnitFile<'_>],
    scanned: &[Option<Scanned>],
    view: &[(usize, usize)],
    conflicts: fn(&Claim, &Claim) -> bool,
    found: &mut Vec<Found>,
) {
    let mut by_name: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    for &(file, claim) in view {
        by_name
            .entry(claim_at(scanned, file, claim).identifier.as_str())
            .or_default()
            .push((file, claim));
    }
    for (identifier, claims) in by_name {
        for (at, &(a_file, a_claim)) in claims.iter().enumerate() {
            for &(b_file, b_claim) in &claims[at + 1..] {
                if files[a_file].document == files[b_file].document {
                    continue;
                }
                let (a, b) = (
                    claim_at(scanned, a_file, a_claim),
                    claim_at(scanned, b_file, b_claim),
                );
                if !conflicts(a, b) {
                    continue;
                }
                let (first, second) = if (a_file, a_claim) <= (b_file, b_claim) {
                    ((a_file, a_claim), (b_file, b_claim))
                } else {
                    ((b_file, b_claim), (a_file, a_claim))
                };
                found.push((identifier.to_string(), first.0, first.1, second.0, second.1));
            }
        }
    }
}

/// Whether C refuses `a` and `b`, two claims of one identifier in one
/// translation unit.
fn conflict(a: &Claim, b: &Claim) -> bool {
    if a.once.is_some() && a.once == b.once {
        return false;
    }
    match (a.what.space(), b.what.space()) {
        // A macro may be defined again with the same replacement; an include
        // guard is never another header's, whatever it expands to.
        (Space::Macro, Space::Macro) => {
            a.what == What::Guard || b.what == What::Guard || a.text != b.text
        }
        // A macro rewrites every later use of its name, whatever that is.
        (Space::Macro, _) | (_, Space::Macro) => true,
        (one, other) if one != other => false,
        // A type may be defined again as the same type, which a type written
        // with no tag never is: each such structure, union or enumeration is
        // a type of its own.
        _ => {
            !(a.what == What::Typedef
                && b.what == What::Typedef
                && !a.fresh
                && !b.fresh
                && a.text == b.text)
        }
    }
}

/// The headers of the unit the source file at `source` includes, directly or
/// through another header of the unit.
fn included(files: &[UnitFile<'_>], scanned: &[Option<Scanned>], source: usize) -> BTreeSet<usize> {
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    let mut pending = vec![source];
    while let Some(file) = pending.pop() {
        let Some(scanned_file) = &scanned[file] else {
            continue;
        };
        for include in &scanned_file.includes {
            for (index, candidate) in files.iter().enumerate() {
                if index != source
                    && candidate.path.ends_with(".h")
                    && resolves(candidate.path, include)
                    && reached.insert(index)
                {
                    pending.push(index);
                }
            }
        }
    }
    reached
}

/// Whether `#include "<include>"` names the file written at `path`: the
/// include's components are the last components of the path.
fn resolves(path: &str, include: &str) -> bool {
    let components = |text: &str| -> Vec<String> {
        text.split(['/', '\\'])
            .filter(|part| !part.is_empty() && *part != ".")
            .map(str::to_string)
            .collect()
    };
    let (path, include) = (components(path), components(include));
    !include.is_empty() && path.ends_with(&include)
}

/// Which names a claim is held against: C keeps macros, the ordinary
/// identifiers and the tags of structures, unions and enumerations apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Space {
    Macro,
    Ordinary,
    Tag,
}

/// What a file declares a name as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    /// The macro a header is guarded by.
    Guard,
    Macro,
    Typedef,
    Function,
    Object,
    Constant,
    Tag,
}

impl What {
    fn space(self) -> Space {
        match self {
            What::Guard | What::Macro => Space::Macro,
            What::Typedef | What::Function | What::Object | What::Constant => Space::Ordinary,
            What::Tag => Space::Tag,
        }
    }

    /// The words a refusal names the declaration by.
    fn noun(self) -> &'static str {
        match self {
            What::Guard => "the include guard",
            What::Macro => "a macro",
            What::Typedef => "a type",
            What::Function => "a function",
            What::Object => "an object",
            What::Constant => "an enumeration constant",
            What::Tag => "a structure, union or enumeration tag",
        }
    }
}

/// One name a file defines at file scope.
#[derive(Debug)]
struct Claim {
    identifier: String,
    what: What,
    /// The definition's tokens, by which two definitions C lets be written
    /// twice are told apart.
    text: String,
    /// The guard of the innermost `#ifndef G` block around the definition
    /// that defines `G`: a definition every writer of `G` shares.
    once: Option<String>,
    /// A function or an object the link joins with every other.
    external: bool,
    /// A type the definition writes itself, a structure, union or
    /// enumeration with no tag: no other definition names the same type,
    /// however alike the two are spelled.
    fresh: bool,
}

/// What a file defines and which files it includes by `#include "..."`.
#[derive(Debug, Default)]
struct Scanned {
    claims: Vec<Claim>,
    includes: Vec<String>,
}

/// One branch of a conditional: the text between `#if...` (or `#else`,
/// `#elif`) and the directive that ends it; the first is the file itself.
#[derive(Debug, Default)]
struct Frame {
    parent: Option<usize>,
    /// `G` of an `#ifndef G` (or `#if !defined(G)`) branch.
    unless: Option<String>,
    /// Whether the branch defines its `G`.
    defines_own: bool,
    /// Whether the branch is the header's include guard.
    guard: bool,
}

/// A token of the text outside directives, with the branch it stands in.
#[derive(Debug)]
struct Token {
    text: String,
    frame: usize,
}

/// A claim before every branch it stands in has been read whole.
struct Pending {
    identifier: String,
    what: What,
    text: String,
    frame: usize,
    external: bool,
    fresh: bool,
}

/// What the C text `text` defines at file scope and includes.
fn scan(text: &str, header: bool) -> Scanned {
    let source = without_comments(text);
    let mut frames = vec![Frame::default()];
    let mut current = 0usize;
    let mut tokens: Vec<Token> = Vec::new();
    let mut pending: Vec<Pending> = Vec::new();
    let mut includes: Vec<String> = Vec::new();
    let mut directives = 0usize;
    for line in source.lines() {
        let Some(directive) = line.trim_start().strip_prefix('#') else {
            tokenize(line, current, &mut tokens);
            continue;
        };
        directives += 1;
        let directive = directive.trim_start();
        let word_end = directive
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(directive.len());
        let (word, rest) = directive.split_at(word_end);
        let rest = rest.trim();
        match word {
            "ifndef" | "if" | "ifdef" => {
                let unless = match word {
                    "ifndef" => leading_identifier(rest).map(str::to_string),
                    "if" => not_defined(rest),
                    _ => None,
                };
                frames.push(Frame {
                    parent: Some(current),
                    unless,
                    ..Frame::default()
                });
                current = frames.len() - 1;
            }
            "elif" | "else" | "elifdef" | "elifndef" => {
                let parent = frames[current].parent;
                frames.push(Frame {
                    parent,
                    ..Frame::default()
                });
                current = frames.len() - 1;
            }
            "endif" => current = frames[current].parent.unwrap_or(0),
            "define" => {
                let Some(name) = leading_identifier(rest) else {
                    continue;
                };
                let after = &rest[name.len()..];
                let mut replacement = Vec::new();
                tokenize(after, current, &mut replacement);
                let words: Vec<&str> = replacement.iter().map(|t| t.text.as_str()).collect();
                // The header's guard: its first directive `#ifndef G` and its
                // second `#define G`.
                let guard = header
                    && directives == 2
                    && frames.len() == 2
                    && current == 1
                    && frames[1].unless.as_deref() == Some(name);
                if guard {
                    frames[1].guard = true;
                }
                let mut at = Some(current);
                while let Some(frame) = at {
                    if frames[frame].unless.as_deref() == Some(name) {
                        frames[frame].defines_own = true;
                        break;
                    }
                    at = frames[frame].parent;
                }
                // A function-like macro's parameters follow its name with no
                // space between, which is what tells the two kinds apart.
                let kind = if after.starts_with('(') { "(" } else { " " };
                pending.push(Pending {
                    identifier: name.to_string(),
                    what: if guard { What::Guard } else { What::Macro },
                    text: format!("{kind}{}", words.join(" ")),
                    frame: current,
                    external: false,
                    fresh: false,
                });
            }
            "include" => {
                if let Some(quoted) = rest.strip_prefix('"') {
                    if let Some(end) = quoted.find('"') {
                        includes.push(quoted[..end].to_string());
                    }
                }
            }
            _ => {}
        }
    }
    declarations(&tokens, &mut pending);
    let once_of = |frame: usize| -> Option<String> {
        let mut at = Some(frame);
        while let Some(index) = at {
            let branch = &frames[index];
            if branch.defines_own && !branch.guard {
                return branch.unless.clone();
            }
            at = branch.parent;
        }
        None
    };
    let claims = pending
        .into_iter()
        .map(|claim| Claim {
            once: once_of(claim.frame),
            identifier: claim.identifier,
            what: claim.what,
            text: claim.text,
            external: claim.external,
            fresh: claim.fresh,
        })
        .collect();
    Scanned { claims, includes }
}

/// The identifier `text` begins with.
fn leading_identifier(text: &str) -> Option<&str> {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    let word = &text[..end];
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        .then_some(word)
}

/// `G` of an `#if` whose condition is `!defined(G)` or `!defined G` alone.
fn not_defined(condition: &str) -> Option<String> {
    let mut tokens = Vec::new();
    tokenize(condition, 0, &mut tokens);
    let words: Vec<&str> = tokens.iter().map(|t| t.text.as_str()).collect();
    match words.as_slice() {
        ["!", "defined", "(", name, ")"] | ["!", "defined", name] => Some((*name).to_string()),
        _ => None,
    }
}

/// `text` with every comment written as one space and every line splice
/// joined, string and character literals kept whole.
fn without_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '\\' && next == Some('\n') {
            i += 2;
        } else if c == '\\' && next == Some('\r') && chars.get(i + 2) == Some(&'\n') {
            i += 3;
        } else if c == '/' && next == Some('*') {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            out.push(' ');
        } else if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '"' || c == '\'' {
            out.push(c);
            i += 1;
            while i < chars.len() && chars[i] != c && chars[i] != '\n' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                }
                out.push(chars[i]);
                i += 1;
            }
            if i < chars.len() && chars[i] == c {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Add the tokens of `line` to `out`, each in the branch `frame`.
fn tokenize(line: &str, frame: usize, out: &mut Vec<Token>) {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
        } else if c.is_ascii_digit()
            || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            i += 1;
            while i < chars.len() {
                let d = chars[i];
                let signed =
                    (d == '+' || d == '-') && matches!(chars[i - 1], 'e' | 'E' | 'p' | 'P');
                if d.is_ascii_alphanumeric() || d == '_' || d == '.' || signed {
                    i += 1;
                } else {
                    break;
                }
            }
        } else if c == '"' || c == '\'' {
            i += 1;
            while i < chars.len() && chars[i] != c {
                if chars[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(chars.len());
        } else {
            i += 1;
        }
        out.push(Token {
            text: chars[start..i].iter().collect(),
            frame,
        });
    }
}

/// The words of C11 a declarator is never named by, and `bool`, which
/// `<stdbool.h>` makes one.
const KEYWORDS: &[&str] = &[
    "auto",
    "break",
    "case",
    "char",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "float",
    "for",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "register",
    "restrict",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "typedef",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_Bool",
    "_Complex",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "bool",
];

/// The words that group what follows them in parentheses as no declarator
/// does.
const ATTRIBUTE_WORDS: &[&str] = &[
    "__attribute__",
    "__attribute",
    "__declspec",
    "alignas",
    "__asm__",
    "__asm",
    "asm",
    "_Pragma",
];

/// An identifier a declarator may be named by.
fn is_name(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !KEYWORDS.contains(&word)
        && !ATTRIBUTE_WORDS.contains(&word)
}

/// One name a declaring macro defines: its spelling, `{N}` standing for the
/// macro's `N`-th argument as written, and what it is.
type Defined = (&'static str, What);

/// A macro of the C runtime a generated file invokes at file scope to declare
/// a type and its functions, and the names its expansion defines.
type Declaring = (&'static str, &'static [Defined]);

/// An optional value named by its first argument, with its constructors.
const OPTIONAL_NAMED: &[Defined] = &[
    ("{0}_t", What::Typedef),
    ("{0}_none", What::Function),
    ("{0}_some", What::Function),
];

/// An optional value of an element, with its constructors and its `_eq`.
const OPTIONAL_ELEMENT: &[Defined] = &[
    ("sce_optional_{0}_t", What::Typedef),
    ("sce_optional_{0}_none", What::Function),
    ("sce_optional_{0}_some", What::Function),
    ("sce_optional_{0}_eq", What::Function),
];

/// An optional record, with its constructors and no `_eq`.
const OPTIONAL_RECORD: &[Defined] = &[
    ("sce_optional_{0}_t", What::Typedef),
    ("sce_optional_{0}_none", What::Function),
    ("sce_optional_{0}_some", What::Function),
];

/// An optional text of a bound.
const OPTIONAL_STRING: &[Defined] = &[
    ("sce_optional_string_{0}_t", What::Typedef),
    ("sce_optional_string_{0}_none", What::Function),
    ("sce_optional_string_{0}_some", What::Function),
    ("sce_optional_string_{0}_eq", What::Function),
];

/// An optional byte string of a bound.
const OPTIONAL_BYTES: &[Defined] = &[
    ("sce_optional_bytes_{0}_t", What::Typedef),
    ("sce_optional_bytes_{0}_none", What::Function),
    ("sce_optional_bytes_{0}_some", What::Function),
    ("sce_optional_bytes_{0}_eq", What::Function),
];

/// A list of at most a bound of values.
const BOUNDED_LIST: &[Defined] = &[
    ("{0}_t", What::Typedef),
    ("{0}_within", What::Function),
    ("{0}_holds_at_least", What::Function),
    ("{0}_push", What::Function),
];

/// A map, its slots, its view and its lent map, put by value.
const MAP: &[Defined] = &[
    ("{0}_slot_t", What::Typedef),
    ("{0}_t", What::Typedef),
    ("{0}_lent_slot_t", What::Typedef),
    ("{0}_lent_t", What::Typedef),
    ("{0}_view_t", What::Typedef),
    ("{0}_layout", What::Function),
    ("{0}_lent_layout", What::Function),
    ("{0}_lent_indexed_layout", What::Function),
    ("{0}_init_over", What::Function),
    ("{0}_init_over_indexed", What::Function),
    ("{0}_start", What::Function),
    ("{0}_assign", What::Function),
    ("{0}_view", What::Function),
    ("{0}_value_mut", What::Function),
    ("{0}_remove", What::Function),
    ("{0}_lent_remove", What::Function),
    ("{0}_put", What::Function),
    ("{0}_put_entry", What::Function),
    ("{0}_lent_put", What::Function),
    ("{0}_lent_put_slot", What::Function),
    ("{0}_lent_put_entry", What::Function),
];

/// A map whose values are started where they stand, never put by value.
const MAP_OF_STARTED: &[Defined] = &[
    ("{0}_slot_t", What::Typedef),
    ("{0}_t", What::Typedef),
    ("{0}_lent_slot_t", What::Typedef),
    ("{0}_lent_t", What::Typedef),
    ("{0}_view_t", What::Typedef),
    ("{0}_layout", What::Function),
    ("{0}_lent_layout", What::Function),
    ("{0}_lent_indexed_layout", What::Function),
    ("{0}_init_over", What::Function),
    ("{0}_init_over_indexed", What::Function),
    ("{0}_start", What::Function),
    ("{0}_assign", What::Function),
    ("{0}_view", What::Function),
    ("{0}_value_mut", What::Function),
    ("{0}_remove", What::Function),
    ("{0}_lent_remove", What::Function),
    ("{0}_put_entry", What::Function),
    ("{0}_lent_put_entry", What::Function),
];

/// A set, its slots, its view and its lent set.
const SET: &[Defined] = &[
    ("{0}_slot_t", What::Typedef),
    ("{0}_t", What::Typedef),
    ("{0}_lent_slot_t", What::Typedef),
    ("{0}_lent_t", What::Typedef),
    ("{0}_view_t", What::Typedef),
    ("{0}_layout", What::Function),
    ("{0}_lent_layout", What::Function),
    ("{0}_lent_indexed_layout", What::Function),
    ("{0}_init_over", What::Function),
    ("{0}_init_over_indexed", What::Function),
    ("{0}_start", What::Function),
    ("{0}_assign", What::Function),
    ("{0}_view", What::Function),
    ("{0}_put", What::Function),
    ("{0}_remove", What::Function),
    ("{0}_lent_put", What::Function),
    ("{0}_lent_put_slot", What::Function),
    ("{0}_lent_remove", What::Function),
];

/// The declaring macros of the C runtime, those of `optional.h`, `map.h`
/// and `bounded_list.h` in backends/c/forge-runtime/include/sce/forge, and
/// what each defines of its arguments. Every type one defines is a structure written
/// with no tag, a type of its own at each invocation, and every function is
/// `static inline`. Read off the macros' definitions:
/// `the_declaring_macros_define_what_their_definitions_expand_to` expands each
/// one from its header and holds this table to what the expansion defines,
/// and holds every macro of those headers that defines a name to a row here.
const DECLARING: &[Declaring] = &[
    ("SCE_OPTIONAL_DECLARE_NAMED", OPTIONAL_NAMED),
    ("SCE_OPTIONAL_DECLARE", OPTIONAL_ELEMENT),
    ("SCE_OPTIONAL_DECLARE_RECORD", OPTIONAL_RECORD),
    ("SCE_OPTIONAL_DECLARE_STRING", OPTIONAL_STRING),
    ("SCE_OPTIONAL_DECLARE_BYTES", OPTIONAL_BYTES),
    ("SCE_FORGE_BOUNDED_LIST_DECLARE", BOUNDED_LIST),
    ("SCE_MAP_DECLARE", MAP),
    ("SCE_MAP_ORDERED_DECLARE", MAP),
    ("SCE_MAP_WIDE_KEY_DECLARE", MAP),
    ("SCE_MAP_NESTED_DECLARE", MAP_OF_STARTED),
    ("SCE_MAP_NESTED_ORDERED_DECLARE", MAP_OF_STARTED),
    ("SCE_MAP_NESTED_WIDE_KEY_DECLARE", MAP_OF_STARTED),
    ("SCE_MAP_HOLDING_DECLARE", MAP_OF_STARTED),
    ("SCE_MAP_HOLDING_ORDERED_DECLARE", MAP_OF_STARTED),
    ("SCE_MAP_HOLDING_WIDE_KEY_DECLARE", MAP_OF_STARTED),
    ("SCE_SET_DECLARE", SET),
    ("SCE_SET_ORDERED_DECLARE", SET),
    ("SCE_SET_WIDE_KEY_DECLARE", SET),
];

fn is_tag_keyword(word: &str) -> bool {
    matches!(word, "struct" | "union" | "enum")
}

/// The index of the token that closes the group `tokens[open]` opens, or the
/// last token's where the text ends first.
fn closing(tokens: &[Token], open: usize) -> usize {
    let (opens, closes) = match tokens[open].text.as_str() {
        "(" => ("(", ")"),
        "[" => ("[", "]"),
        _ => ("{", "}"),
    };
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token.text == opens {
            depth += 1;
        } else if token.text == closes {
            depth -= 1;
            if depth == 0 {
                return index;
            }
        }
    }
    tokens.len() - 1
}

/// The index of the `(` the `)` at `close` closes.
fn opening(tokens: &[Token], close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens[..=close].iter().enumerate().rev() {
        match token.text.as_str() {
            ")" => depth += 1,
            "(" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// The end of `tokens[from..end]` once every attribute group it ends with
/// (`__attribute__((...))`) is set aside.
fn before_attributes(tokens: &[Token], from: usize, end: usize) -> usize {
    let mut end = end;
    while end > from && tokens[end - 1].text == ")" {
        match opening(tokens, end - 1) {
            Some(open)
                if open > from && ATTRIBUTE_WORDS.contains(&tokens[open - 1].text.as_str()) =>
            {
                end = open - 1;
            }
            _ => break,
        }
    }
    end
}

/// The name of the function whose definition's head is `tokens[from..end]`:
/// the identifier before the parameter list the head ends with.
fn function_name(tokens: &[Token], from: usize, end: usize) -> Option<usize> {
    let end = before_attributes(tokens, from, end);
    if end <= from || tokens[end - 1].text != ")" {
        return None;
    }
    let open = opening(tokens, end - 1)?;
    if open > from && is_name(&tokens[open - 1].text) {
        Some(open - 1)
    } else {
        None
    }
}

/// Add to `pending` every name the declarations of `tokens`, the text of a
/// file outside its directives, define at file scope.
fn declarations(tokens: &[Token], pending: &mut Vec<Pending>) {
    let mut i = 0usize;
    let mut linkage_blocks = 0usize;
    while i < tokens.len() {
        let word = tokens[i].text.as_str();
        // `extern "C" {` opens a block of declarations at file scope.
        if word == "extern"
            && tokens.get(i + 1).is_some_and(|t| t.text.starts_with('"'))
            && tokens.get(i + 2).is_some_and(|t| t.text == "{")
        {
            linkage_blocks += 1;
            i += 3;
            continue;
        }
        if word == "}" && linkage_blocks > 0 {
            linkage_blocks -= 1;
            i += 1;
            continue;
        }
        if word == ";" || word == "}" {
            i += 1;
            continue;
        }
        // A declaring macro of the C runtime defines what its table spells
        // of its arguments.
        if let Some((next, defined)) = declared(tokens, i) {
            pending.extend(defined);
            i = next;
            continue;
        }
        // Any other macro invoked as a declaration of its own, which the
        // generator writes with no `;` after it, ends at its `)`: what it
        // defines is in the text it expands to, which is not read, and the
        // declaration after it begins after it.
        if let Some(next) = invocation(tokens, i) {
            i = next;
            continue;
        }
        i = declaration(tokens, i, pending);
    }
}

/// The names the declaring macro invoked at `tokens[at]` defines
/// ([`DECLARING`]), each in the branch the invocation stands in and spelled
/// from its arguments as written, and the index past its `)`; None where
/// `tokens[at]` invokes no macro of the table. A name spelled from an
/// argument of more than one token, or of none, is no identifier and is not
/// claimed.
fn declared(tokens: &[Token], at: usize) -> Option<(usize, Vec<Pending>)> {
    let (_, defines) = DECLARING
        .iter()
        .find(|(macro_name, _)| *macro_name == tokens[at].text)?;
    if tokens.get(at + 1)?.text != "(" {
        return None;
    }
    let close = closing(tokens, at + 1);
    let given = arguments(tokens, at + 1, close);
    let text = tokens[at..=close]
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let frame = tokens[at].frame;
    let defined = defines
        .iter()
        .filter_map(|&(spelling, what)| {
            Some(Pending {
                identifier: spelled(spelling, &given)?,
                what,
                text: text.clone(),
                frame,
                external: false,
                fresh: what == What::Typedef,
            })
        })
        .collect();
    Some((close + 1, defined))
}

/// The arguments of the invocation whose parentheses are `tokens[open]` and
/// `tokens[close]`, split at the commas of their own level, each its tokens.
fn arguments(tokens: &[Token], open: usize, close: usize) -> Vec<Vec<&str>> {
    let mut given: Vec<Vec<&str>> = vec![Vec::new()];
    let mut depth = 0usize;
    for token in tokens.get(open + 1..close).unwrap_or_default() {
        let word = token.text.as_str();
        match word {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                given.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if let Some(argument) = given.last_mut() {
            argument.push(word);
        }
    }
    given
}

/// `spelling` with each `{N}` written as the `N`-th of `given`, which must
/// be one token; None where one is not, or where what is spelled is no
/// identifier.
fn spelled(spelling: &str, given: &[Vec<&str>]) -> Option<String> {
    let mut name = String::new();
    let mut rest = spelling;
    while let Some(open) = rest.find('{') {
        let close = open + rest[open..].find('}')?;
        let at: usize = rest[open + 1..close].parse().ok()?;
        let [word] = given.get(at)?.as_slice() else {
            return None;
        };
        name.push_str(&rest[..open]);
        name.push_str(word);
        rest = &rest[close + 1..];
    }
    name.push_str(rest);
    is_name(&name).then_some(name)
}

/// The index past the `)` of the macro invocation that stands at
/// `tokens[at]` as a declaration of its own
/// (`SCE_OPTIONAL_DECLARE_NAMED(a_optional, a_t)`): a name and its
/// parenthesized arguments, then a token no declarator goes on with. A
/// declarator that begins the same way goes on with `;`, `,`, `=`, `[`,
/// `(` or an attribute (`T (x);`, `T (*f)(int);`), and the head of a
/// function definition with `{`.
fn invocation(tokens: &[Token], at: usize) -> Option<usize> {
    if !is_name(&tokens[at].text) || tokens.get(at + 1)?.text != "(" {
        return None;
    }
    let close = closing(tokens, at + 1);
    let next = tokens.get(close + 1)?.text.as_str();
    let goes_on =
        matches!(next, ";" | "," | "=" | "[" | "(" | "{") || ATTRIBUTE_WORDS.contains(&next);
    (!goes_on).then_some(close + 1)
}

/// Add to `pending` what the declaration that begins at `tokens[start]`
/// defines, and answer where the next one begins.
fn declaration(tokens: &[Token], start: usize, pending: &mut Vec<Pending>) -> usize {
    let mut depth = 0usize;
    let mut assigned = false;
    let mut bodies: Vec<(usize, usize)> = Vec::new();
    let mut j = start;
    while j < tokens.len() {
        match tokens[j].text.as_str() {
            "(" | "[" => depth += 1,
            ")" | "]" => depth = depth.saturating_sub(1),
            "=" if depth == 0 => assigned = true,
            ";" if depth == 0 => break,
            "{" if depth == 0 => {
                let close = closing(tokens, j);
                let function = if assigned {
                    None
                } else {
                    function_name(tokens, start, j)
                };
                if let Some(name) = function {
                    let head = &tokens[start..j];
                    let has = |word: &str| head.iter().any(|t| t.text == word);
                    pending.push(Pending {
                        identifier: tokens[name].text.clone(),
                        what: What::Function,
                        text: String::new(),
                        frame: tokens[name].frame,
                        external: !has("static") && !has("inline"),
                        fresh: false,
                    });
                    return close + 1;
                }
                bodies.push((j, close));
                j = close;
            }
            _ => {}
        }
        j += 1;
    }
    let end = j.min(tokens.len());
    statement(tokens, start, end, &bodies, pending);
    end + 1
}

/// Add to `pending` the tags and enumeration constants the braced groups
/// `bodies` of the declaration that begins at `tokens[start]` define, and
/// answer whether one of them is a structure, union or enumeration written
/// with no tag.
fn tags_and_constants(
    tokens: &[Token],
    start: usize,
    bodies: &[(usize, usize)],
    pending: &mut Vec<Pending>,
) -> bool {
    let mut untagged = false;
    for &(open, close) in bodies {
        let before = before_attributes(tokens, start, open);
        if before <= start {
            continue;
        }
        let (keyword, tag) = if is_tag_keyword(&tokens[before - 1].text) {
            (tokens[before - 1].text.as_str(), None)
        } else if is_name(&tokens[before - 1].text) {
            let ahead = before_attributes(tokens, start, before - 1);
            if ahead <= start || !is_tag_keyword(&tokens[ahead - 1].text) {
                continue;
            }
            (tokens[ahead - 1].text.as_str(), Some(before - 1))
        } else {
            continue;
        };
        match tag {
            Some(tag) => pending.push(Pending {
                identifier: tokens[tag].text.clone(),
                what: What::Tag,
                text: String::new(),
                frame: tokens[tag].frame,
                external: false,
                fresh: false,
            }),
            None => untagged = true,
        }
        if keyword != "enum" {
            continue;
        }
        let mut depth = 0usize;
        let mut expecting = true;
        for token in &tokens[open + 1..close] {
            match token.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "," if depth == 0 => {
                    expecting = true;
                    continue;
                }
                _ => {}
            }
            if expecting && depth == 0 && is_name(&token.text) {
                pending.push(Pending {
                    identifier: token.text.clone(),
                    what: What::Constant,
                    text: String::new(),
                    frame: token.frame,
                    external: false,
                    fresh: false,
                });
            }
            expecting = false;
        }
    }
    untagged
}

/// What the declaration `tokens[start..end]`, ended by `;`, defines;
/// `bodies` are the braced groups it holds at its own level.
fn statement(
    tokens: &[Token],
    start: usize,
    end: usize,
    bodies: &[(usize, usize)],
    pending: &mut Vec<Pending>,
) {
    let untagged = tags_and_constants(tokens, start, bodies, pending);
    let text = tokens[start..end]
        .iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    // The tokens at the declaration's own level, each braced group set aside
    // and every initializer dropped.
    let inside = |index: usize| {
        bodies
            .iter()
            .any(|&(open, close)| index > open && index <= close)
    };
    let mut level: Vec<usize> = Vec::new();
    let mut depth = 0usize;
    let mut initializer = false;
    for (index, token) in tokens.iter().enumerate().take(end).skip(start) {
        if inside(index) {
            continue;
        }
        let word = token.text.as_str();
        match word {
            "(" | "[" => depth += 1,
            ")" | "]" => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && word == "=" {
            initializer = true;
            continue;
        }
        if depth == 0 && word == "," {
            initializer = false;
        }
        if !initializer {
            level.push(index);
        }
    }
    let words: BTreeSet<&str> = level
        .iter()
        .map(|&index| tokens[index].text.as_str())
        .collect();
    let typedef = words.contains("typedef");
    if words.contains("extern") && !typedef {
        return;
    }
    let external = !words.contains("static");
    // Its declarators, split at the commas of its own level.
    let mut parts: Vec<Vec<usize>> = vec![Vec::new()];
    let mut depth = 0usize;
    for &index in &level {
        match tokens[index].text.as_str() {
            "(" | "[" => depth += 1,
            ")" | "]" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                parts.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if let Some(part) = parts.last_mut() {
            part.push(index);
        }
    }
    for part in parts {
        let Some((name, function)) = declarator(tokens, &part) else {
            continue;
        };
        let what = if typedef {
            What::Typedef
        } else if function {
            continue;
        } else {
            What::Object
        };
        pending.push(Pending {
            identifier: tokens[name].text.clone(),
            what,
            text: text.clone(),
            frame: tokens[name].frame,
            external: what == What::Object && external,
            fresh: typedef && untagged,
        });
    }
}

/// The name of the declarator `part` (indices into `tokens`, at the
/// declaration's own level), and whether it declares a function: the name
/// before the first parenthesis of the level, or inside it where it opens
/// `(*name)`, and otherwise the last name of the level before any bound.
fn declarator(tokens: &[Token], part: &[usize]) -> Option<(usize, bool)> {
    let words: Vec<&str> = part
        .iter()
        .map(|&index| tokens[index].text.as_str())
        .collect();
    let mut depth = 0usize;
    let mut last: Option<usize> = None;
    for (at, word) in words.iter().enumerate() {
        let tagged = at > 0 && is_tag_keyword(words[at - 1]);
        match *word {
            "(" => {
                if depth == 0 {
                    if words.get(at + 1) == Some(&"*") {
                        return pointed(&words, part, at);
                    }
                    let named_tag = at > 1 && is_tag_keyword(words[at - 2]);
                    if at > 0 && is_name(words[at - 1]) && !named_tag {
                        return Some((part[at - 1], true));
                    }
                }
                depth += 1;
            }
            ")" => depth = depth.saturating_sub(1),
            "[" if depth == 0 => break,
            name if depth == 0 && !tagged && is_name(name) => last = Some(part[at]),
            _ => {}
        }
    }
    last.map(|name| (name, false))
}

/// `(*name)`, a pointer to a function or to an array: the name before the
/// `)` that closes the group `words[open]` opens.
fn pointed(words: &[&str], part: &[usize], open: usize) -> Option<(usize, bool)> {
    let mut depth = 0usize;
    for (at, word) in words.iter().enumerate().skip(open) {
        match *word {
            "(" => depth += 1,
            ")" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return if is_name(words[at - 1]) {
                        Some((part[at - 1], false))
                    } else {
                        None
                    };
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file<'a>(document: &'a str, path: &'a str, text: &'a str) -> UnitFile<'a> {
        UnitFile {
            document,
            path,
            text,
        }
    }

    /// Each name `text` claims: the identifier, what it is, the guard it is
    /// shared under and whether the link joins it.
    fn names(text: &str, header: bool) -> Vec<(String, &'static str, Option<String>, bool)> {
        scan(text, header)
            .claims
            .into_iter()
            .map(|claim| {
                (
                    claim.identifier,
                    claim.what.noun(),
                    claim.once,
                    claim.external,
                )
            })
            .collect()
    }

    #[test]
    fn a_header_claims_what_it_defines_and_nothing_it_declares() {
        let text = "#ifndef SM_SM_H\n#define SM_SM_H\n\
            #include \"sce/types.h\"\n\
            #ifdef __cplusplus\nextern \"C\" {\n#endif\n\
            /* a comment naming not_a_name */\n\
            #define SM_COUNT 3u\n\
            typedef enum { SM_STATE_IDLE = 0, SM_STATE_BUSY } sm_state_t;\n\
            typedef struct sm_s { int a; struct { int b; } inner; } sm_t;\n\
            struct sm_ahead;\n\
            void sm_init(sm_t *sm);\n\
            extern const int sm_table_len;\n\
            static inline bool sm_idle(const sm_t *sm) { return sm->a == 0; }\n\
            static const uint8_t sm_rows[2] = { 1, 2 };\n\
            typedef void (*sm_hook_t)(int);\n\
            SCE_STATIC_ASSERT(sizeof(sm_t) > 0, \"held\");\n\
            #ifdef __cplusplus\n}\n#endif\n\
            #endif\n";
        let found = names(text, true);
        let spelled: Vec<(&str, &str)> = found
            .iter()
            .map(|(name, what, _, _)| (name.as_str(), *what))
            .collect();
        assert_eq!(
            spelled,
            vec![
                ("SM_SM_H", "the include guard"),
                ("SM_COUNT", "a macro"),
                ("SM_STATE_IDLE", "an enumeration constant"),
                ("SM_STATE_BUSY", "an enumeration constant"),
                ("sm_state_t", "a type"),
                ("sm_s", "a structure, union or enumeration tag"),
                ("sm_t", "a type"),
                ("sm_idle", "a function"),
                ("sm_rows", "an object"),
                ("sm_hook_t", "a type"),
            ],
            "{found:?}"
        );
        assert!(
            found.iter().all(|(_, _, once, _)| once.is_none()),
            "{found:?}"
        );
        assert!(
            found.iter().all(|(_, _, _, external)| !external),
            "{found:?}"
        );
    }

    #[test]
    fn a_definition_under_its_own_guard_is_shared_by_that_guard() {
        let text = "#ifndef UNIT_H\n#define UNIT_H\n\
            #ifndef SCE_STATIC_STRING_8\n#define SCE_STATIC_STRING_8\n\
            typedef struct { char data[8]; } sce_static_string_8_t;\n#endif\n\
            #ifndef SCE_POOL_NO_CAS\nstatic inline int unit_cas(void) { return 1; }\n#endif\n\
            #endif\n";
        let found = names(text, true);
        let shared: Vec<(&str, Option<&str>)> = found
            .iter()
            .map(|(name, _, once, _)| (name.as_str(), once.as_deref()))
            .collect();
        assert_eq!(
            shared,
            vec![
                ("UNIT_H", None),
                ("SCE_STATIC_STRING_8", Some("SCE_STATIC_STRING_8")),
                ("sce_static_string_8_t", Some("SCE_STATIC_STRING_8")),
                ("unit_cas", None),
            ]
        );
    }

    #[test]
    fn a_source_files_function_without_static_is_joined_by_the_link() {
        let found = names(
            "#include \"sm_sm.h\"\nstatic void step(void) {}\nvoid sm_run(void) { step(); }\n",
            false,
        );
        let linked: Vec<(&str, bool)> = found
            .iter()
            .map(|(name, _, _, external)| (name.as_str(), *external))
            .collect();
        assert_eq!(linked, vec![("step", false), ("sm_run", true)]);
    }

    #[test]
    fn a_macro_of_one_document_and_a_constant_of_another_collide() {
        let machine = "#ifndef SM_H\n#define SM_H\n\
            typedef enum { SM_STATE_X_0J_MIN_BYTES = 0 } sm_state_t;\n#endif\n";
        let other =
            "#ifndef OTHER_H\n#define OTHER_H\n#define SM_STATE_X_0J_MIN_BYTES 1u\n#endif\n";
        let collision = first_collision(&[
            file("sm.scxml", "sm_sm.h", machine),
            file("sm_state_x_0j.scxml", "sm_state_x_0j.h", other),
        ])
        .expect("the two documents write one identifier");
        assert_eq!(collision.identifier, "SM_STATE_X_0J_MIN_BYTES");
        assert_eq!(collision.first.document, "sm.scxml");
        assert_eq!(collision.first.what, "an enumeration constant");
        assert_eq!(collision.second.document, "sm_state_x_0j.scxml");
        assert_eq!(collision.second.what, "a macro");
    }

    #[test]
    fn what_c_lets_be_written_twice_is_no_collision() {
        let shared = "#define SCE_DOCUMENT_REJECTED 1\n\
            typedef struct sce_pair_s sce_pair_t;\n\
            #ifndef SCE_LIST_8\n#define SCE_LIST_8\ntypedef struct { int n; } sce_list_8_t;\n#endif\n";
        let one = format!("#ifndef ONE_H\n#define ONE_H\n{shared}#endif\n");
        let two = format!("#ifndef TWO_H\n#define TWO_H\n{shared}#endif\n");
        assert_eq!(
            first_collision(&[
                file("one.scxml", "one.h", &one),
                file("two.scxml", "two.h", &two)
            ]),
            None
        );
    }

    /// Turns red if a type written with no tag is taken as the same type
    /// each time its text is the same: C makes each such structure a type of
    /// its own, so a typedef of one written by two documents is refused
    /// unless one guard of its own shares it, while a typedef of a tagged
    /// type names that one type however many times it is written.
    #[test]
    fn two_documents_that_write_one_untagged_type_collide() {
        let header = |stem: &str| {
            format!(
                "#ifndef {stem}_H\n#define {stem}_H\n\
                 typedef struct {{ int n; }} sce_pair_t;\n\
                 typedef struct sce_named_s sce_named_t;\n#endif\n"
            )
        };
        let (one, two) = (header("ONE"), header("TWO"));
        let collision = first_collision(&[
            file("one.scxml", "one.h", &one),
            file("two.scxml", "two.h", &two),
        ])
        .expect("each typedef names a structure of its own");
        assert_eq!(collision.identifier, "sce_pair_t");
        assert_eq!(collision.first.what, "a type");
        assert_eq!(collision.second.what, "a type");

        let shared = |stem: &str| {
            format!(
                "#ifndef {stem}_H\n#define {stem}_H\n\
                 #ifndef SCE_PAIR\n#define SCE_PAIR\n\
                 typedef struct {{ int n; }} sce_pair_t;\n#endif\n\
                 typedef struct sce_named_s sce_named_t;\n#endif\n"
            )
        };
        let (one, two) = (shared("ONE"), shared("TWO"));
        assert_eq!(
            first_collision(&[
                file("one.scxml", "one.h", &one),
                file("two.scxml", "two.h", &two),
            ]),
            None
        );
    }

    #[test]
    fn a_name_shared_under_a_guard_meets_the_same_name_written_outside_it() {
        let enum_doc = "#ifndef KIND_H\n#define KIND_H\n\
            #ifndef SCE_ENUM_KIND\n#define SCE_ENUM_KIND\n\
            typedef enum { SM_STATE_X_0J_MIN_BYTES = 1 } kind_t;\n#endif\n#endif\n";
        let machine = "#ifndef SM_H\n#define SM_H\n\
            typedef enum { SM_STATE_X_0J_MIN_BYTES = 0 } sm_state_t;\n#endif\n";
        let collision = first_collision(&[
            file("kind.scxml", "kind.h", enum_doc),
            file("sm.scxml", "sm_sm.h", machine),
        ])
        .expect("a guard shares a name only with what is written under it");
        assert_eq!(collision.identifier, "SM_STATE_X_0J_MIN_BYTES");
    }

    #[test]
    fn two_include_guards_of_one_name_collide() {
        let one = "#ifndef UNIT_H\n#define UNIT_H\nint one_value(void);\n#endif\n";
        let two = "#ifndef UNIT_H\n#define UNIT_H\nint two_value(void);\n#endif\n";
        let collision = first_collision(&[
            file("one.scxml", "one.h", one),
            file("two.scxml", "two.h", two),
        ])
        .expect("the second header would be read as nothing");
        assert_eq!(collision.identifier, "UNIT_H");
        assert_eq!(collision.second.what, "the include guard");
    }

    #[test]
    fn a_static_function_is_held_only_where_its_source_file_reaches() {
        let step = "static void step(void) {}\n";
        assert_eq!(
            first_collision(&[
                file("one.scxml", "one_sm.c", step),
                file("two.scxml", "two_sm.c", step),
            ]),
            None
        );
        let header = "#ifndef KIT_H\n#define KIT_H\nstatic inline void step(void) {}\n#endif\n";
        let source = "#include \"kit.h\"\nstatic void step(void) {}\n";
        let collision = first_collision(&[
            file("kit.scxml", "out/kit.h", header),
            file("sm.scxml", "out/sm_sm.c", source),
        ])
        .expect("the source file includes the header");
        assert_eq!(collision.identifier, "step");
        let unreached = "#include \"other.h\"\nstatic void step(void) {}\n";
        assert_eq!(
            first_collision(&[
                file("kit.scxml", "out/kit.h", header),
                file("sm.scxml", "out/sm_sm.c", unreached),
            ]),
            None
        );
    }

    #[test]
    fn two_definitions_the_link_joins_collide() {
        let one = "void run(void) {}\n";
        let two = "void run(void) { return; }\n";
        let collision = first_collision(&[
            file("one.scxml", "one_sm.c", one),
            file("two.scxml", "two_sm.c", two),
        ])
        .expect("the link holds one definition of a name");
        assert_eq!(collision.identifier, "run");
        assert_eq!(collision.first.what, "a function");
    }

    #[test]
    fn a_macro_invoked_as_a_declaration_ends_at_its_parenthesis() {
        let text = "#ifndef A_H\n#define A_H\n\
            SCE_OPTIONAL_DECLARE_NAMED(a_list_optional, a_list_t)\n\
            SCE_HOST_DECLARE(a_host)\n\
            typedef struct { a_list_optional_t (*entries)(const void *ctx); } a_source_t;\n\
            #ifndef SCE_OPTIONAL_BYTES_64\n#define SCE_OPTIONAL_BYTES_64\n\
            SCE_OPTIONAL_DECLARE_BYTES(64)\n#endif\n\
            static inline int a_head(void) { return 0; }\n\
            SCE_STATIC_ASSERT(sizeof(a_source_t) > 0, \"held\");\n\
            #endif\n";
        let found = names(text, true);
        let spelled: Vec<(&str, &str)> = found
            .iter()
            .map(|(name, what, _, _)| (name.as_str(), *what))
            .collect();
        assert_eq!(
            spelled,
            vec![
                ("A_H", "the include guard"),
                ("SCE_OPTIONAL_BYTES_64", "a macro"),
                ("a_list_optional_t", "a type"),
                ("a_list_optional_none", "a function"),
                ("a_list_optional_some", "a function"),
                ("a_source_t", "a type"),
                ("sce_optional_bytes_64_t", "a type"),
                ("sce_optional_bytes_64_none", "a function"),
                ("sce_optional_bytes_64_some", "a function"),
                ("sce_optional_bytes_64_eq", "a function"),
                ("a_head", "a function"),
            ],
            "{found:?}"
        );
    }

    #[test]
    fn two_documents_that_invoke_one_declaring_macro_do_not_collide() {
        let header = |stem: &str| {
            format!(
                "#ifndef {stem}_H\n#define {stem}_H\n\
                 SCE_OPTIONAL_DECLARE_NAMED({stem}_list_optional, {stem}_list_t)\n\
                 typedef struct {{ int n; }} {stem}_source_t;\n#endif\n"
            )
        };
        let (one, two) = (header("one"), header("two"));
        assert_eq!(
            first_collision(&[
                file("one.scxml", "one.h", &one),
                file("two.scxml", "two.h", &two),
            ]),
            None
        );
    }

    /// Turns red if a declaring macro's invocation is read as defining
    /// nothing: the names its table spells of its arguments are held as if
    /// written where it stands, shared by every writer of a guard of their
    /// own and refused against any other claim of them.
    #[test]
    fn what_a_declaring_macro_defines_is_held_as_if_written() {
        let guarded = |stem: &str| {
            format!(
                "#ifndef {stem}_H\n#define {stem}_H\n\
                 #ifndef SCE_OPTIONAL_BYTES_64\n#define SCE_OPTIONAL_BYTES_64\n\
                 SCE_OPTIONAL_DECLARE_BYTES(64)\n#endif\n#endif\n"
            )
        };
        let bare = |stem: &str| {
            format!(
                "#ifndef {stem}_H\n#define {stem}_H\n\
                 SCE_OPTIONAL_DECLARE_BYTES(64)\n#endif\n"
            )
        };
        let (one, two) = (guarded("ONE"), guarded("TWO"));
        assert_eq!(
            first_collision(&[
                file("one.scxml", "one.h", &one),
                file("two.scxml", "two.h", &two),
            ]),
            None
        );
        let two = bare("TWO");
        let collision = first_collision(&[
            file("one.scxml", "one.h", &one),
            file("two.scxml", "two.h", &two),
        ])
        .expect("the second writes the optional bytes under no guard");
        assert_eq!(collision.identifier, "sce_optional_bytes_64_eq");
        assert_eq!(collision.first.what, "a function");
        assert_eq!(collision.second.what, "a function");

        let machine = "#ifndef SM_H\n#define SM_H\n\
            SCE_OPTIONAL_DECLARE_NAMED(sm_reading_optional, int32_t)\n#endif\n";
        let other = "#ifndef READING_H\n#define READING_H\n\
            typedef struct { int n; } sm_reading_optional_t;\n#endif\n";
        let collision = first_collision(&[
            file("sm.scxml", "sm_sm.h", machine),
            file("sm_reading.scxml", "sm_reading.h", other),
        ])
        .expect("the macro defines the type the other document writes");
        assert_eq!(collision.identifier, "sm_reading_optional_t");
        assert_eq!(collision.first.what, "a type");
    }

    /// Turns red if a map or a set that takes its key by a pointer
    /// (`SCE_MAP_WIDE_KEY_DECLARE` and its nested, holding and set forms,
    /// docs/adr/0175, D11) is read as defining nothing: each defines the
    /// names its key-by-value form defines, so another document's type of
    /// one of those names collides with it.
    #[test]
    fn a_map_that_takes_its_key_by_a_pointer_defines_what_its_value_form_does() {
        let other = "#ifndef VIEW_H\n#define VIEW_H\n\
            typedef struct { int n; } sm_index_view_t;\n#endif\n";
        for invocation in [
            "SCE_MAP_WIDE_KEY_DECLARE(sm_index, sm_key_t, int32_t, 4u, sm_key_feed, NULL)",
            "SCE_MAP_NESTED_WIDE_KEY_DECLARE(sm_index, sm_key_t, sm_inner, 4u, sm_key_feed, NULL)",
            "SCE_MAP_HOLDING_WIDE_KEY_DECLARE(sm_index, sm_key_t, sm_row_t, 4u, sm_key_feed, \
             sm_row_start, NULL)",
            "SCE_SET_WIDE_KEY_DECLARE(sm_index, sm_key_t, 4u, sm_key_feed, NULL)",
        ] {
            let machine = format!("#ifndef SM_H\n#define SM_H\n{invocation}\n#endif\n");
            let collision = first_collision(&[
                file("sm.scxml", "sm_sm.h", &machine),
                file("sm_view.scxml", "sm_view.h", other),
            ])
            .unwrap_or_else(|| panic!("{invocation} defines the view type"));
            assert_eq!(collision.identifier, "sm_index_view_t", "{invocation}");
            assert_eq!(collision.first.what, "a type", "{invocation}");
        }
    }

    /// The runtime headers that define the macros of `DECLARING`.
    const DECLARING_HEADERS: [&str; 3] = [
        include_str!("../../backends/c/forge-runtime/include/sce/c/forge/optional.h"),
        include_str!("../../backends/c/forge-runtime/include/sce/c/forge/map.h"),
        include_str!("../../backends/c/forge-runtime/include/sce/c/forge/bounded_list.h"),
    ];

    /// Each function-like macro a text defines, by its name: its parameters
    /// and the tokens of its replacement.
    type Macros = BTreeMap<String, (Vec<String>, Vec<String>)>;

    /// The function-like macros `texts` define.
    fn macros_of(texts: &[&str]) -> Macros {
        let mut macros = Macros::new();
        for text in texts {
            for line in without_comments(text).lines() {
                let Some(directive) = line.trim_start().strip_prefix('#') else {
                    continue;
                };
                let Some(rest) = directive.trim_start().strip_prefix("define") else {
                    continue;
                };
                let rest = rest.trim_start();
                let Some(name) = leading_identifier(rest) else {
                    continue;
                };
                let Some(after) = rest[name.len()..].strip_prefix('(') else {
                    continue;
                };
                let Some(close) = after.find(')') else {
                    continue;
                };
                let parameters = after[..close]
                    .split(',')
                    .map(str::trim)
                    .filter(|parameter| !parameter.is_empty())
                    .map(str::to_string)
                    .collect();
                let mut body = Vec::new();
                tokenize(&after[close + 1..], 0, &mut body);
                let body = body.into_iter().map(|token| token.text).collect();
                macros.insert(name.to_string(), (parameters, body));
            }
        }
        macros
    }

    /// The tokens `name` invoked with `given` expands to: each parameter
    /// replaced by its argument, each `##` joining the tokens beside it, and
    /// each macro of `macros` the result invokes expanded in turn, but one
    /// already being expanded (`expanding`).
    fn expanded(
        macros: &Macros,
        name: &str,
        given: &[Vec<String>],
        expanding: &mut Vec<String>,
    ) -> Vec<String> {
        let (parameters, body) = &macros[name];
        let mut replaced: Vec<String> = Vec::new();
        for token in body {
            match parameters.iter().position(|parameter| parameter == token) {
                Some(at) => replaced.extend(given.get(at).cloned().unwrap_or_default()),
                None => replaced.push(token.clone()),
            }
        }
        let mut joined: Vec<String> = Vec::new();
        let mut at = 0usize;
        while at < replaced.len() {
            if replaced[at] == "#" && replaced.get(at + 1).is_some_and(|next| next == "#") {
                let left = joined.pop().unwrap_or_default();
                joined.push(left + replaced.get(at + 2).map_or("", String::as_str));
                at += 3;
            } else {
                joined.push(replaced[at].clone());
                at += 1;
            }
        }
        expanding.push(name.to_string());
        let tokens: Vec<Token> = joined
            .into_iter()
            .map(|text| Token { text, frame: 0 })
            .collect();
        let mut out = Vec::new();
        let mut at = 0usize;
        while at < tokens.len() {
            let word = tokens[at].text.as_str();
            let invoked = macros.contains_key(word)
                && !expanding.iter().any(|open| open == word)
                && tokens.get(at + 1).is_some_and(|next| next.text == "(");
            if invoked {
                let close = closing(&tokens, at + 1);
                let inner: Vec<Vec<String>> = arguments(&tokens, at + 1, close)
                    .into_iter()
                    .map(|argument| argument.into_iter().map(str::to_string).collect())
                    .collect();
                out.extend(expanded(macros, word, &inner, expanding));
                at = close + 1;
            } else {
                out.push(word.to_string());
                at += 1;
            }
        }
        expanding.pop();
        out
    }

    /// What the macro `name` of `macros` defines where it is invoked, each
    /// name spelled back with `{N}` for its `N`-th argument: the spelling,
    /// what the name is, and whether it is a type no other definition names.
    fn defined_by(macros: &Macros, name: &str) -> BTreeSet<(String, &'static str, bool)> {
        let placeholders: Vec<String> = (0..macros[name].0.len())
            .map(|at| format!("__argument{at}__"))
            .collect();
        let given: Vec<Vec<String>> = placeholders.iter().map(|p| vec![p.clone()]).collect();
        let tokens: Vec<Token> = expanded(macros, name, &given, &mut Vec::new())
            .into_iter()
            .map(|text| Token { text, frame: 0 })
            .collect();
        let mut pending = Vec::new();
        declarations(&tokens, &mut pending);
        pending
            .into_iter()
            .map(|claim| {
                let mut spelling = claim.identifier;
                for (at, placeholder) in placeholders.iter().enumerate() {
                    spelling = spelling.replace(placeholder.as_str(), &format!("{{{at}}}"));
                }
                (spelling, claim.what.noun(), claim.fresh)
            })
            .collect()
    }

    /// Turns red if `DECLARING` says other than the runtime's definitions of
    /// its macros: each macro it names, expanded from its definition in the
    /// runtime's headers with a placeholder for each argument and read as a
    /// file's declarations are, must define the names its row spells, each
    /// what the row says, every type a structure written with no tag; and
    /// every macro of those headers whose expansion defines a name must have
    /// a row, but the helpers named with a trailing `_`, which only another
    /// of them invokes.
    #[test]
    fn the_declaring_macros_define_what_their_definitions_expand_to() {
        let macros = macros_of(&DECLARING_HEADERS);
        for &(name, defines) in DECLARING {
            assert!(
                macros.contains_key(name),
                "{name} is defined by no runtime header"
            );
            let tabled: BTreeSet<(String, &'static str, bool)> = defines
                .iter()
                .map(|&(spelling, what)| {
                    let fresh = what == What::Typedef;
                    (spelling.to_string(), what.noun(), fresh)
                })
                .collect();
            assert_eq!(defined_by(&macros, name), tabled, "{name}");
        }
        for name in macros.keys() {
            if name.ends_with('_') || defined_by(&macros, name).is_empty() {
                continue;
            }
            assert!(
                DECLARING.iter().any(|&(tabled, _)| tabled == name),
                "{name} declares names and has no row in DECLARING"
            );
        }
    }

    #[test]
    fn a_unit_of_another_language_is_not_asked() {
        let files = [
            file("one.scxml", "one.h", "#define SAME 1\n"),
            file("two.scxml", "two.h", "#define SAME 2\n"),
        ];
        assert!(refuse_collisions(Language::Cpp, &files).is_ok());
        let refused = refuse_collisions(Language::C11, &files).expect_err("two macros of one name");
        assert_eq!(refused.location.file, "two.scxml");
        assert!(
            refused.error.to_string().contains("'SAME'"),
            "{}",
            refused.error
        );
    }
}
