// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A unit of the one C11 engine an image links holds nothing the image's
//! machine never calls (docs/adr/0224, section 3, as its amendment of
//! 2026-12-14 states it). An archive's member is linked when a machine names
//! one of its symbols, and then the whole member is, unless the deployment's
//! linker collects sections; so a procedure only the general walk, a
//! `<history>` or a `<parallel>` reaches belongs in a unit only they name, and
//! the image of a machine the row walk serves links none of it. The `c11-mcu`
//! gate weighs a machine's share of its image as its objects and the whole of
//! each unit its image links, so a procedure left in the wrong unit is bytes
//! the share carries for nothing: until 2026-12-14 `microstep.c`, which every
//! image links, defined the sets read upward and the walk stack of the general
//! walk, and isInFinalState, which only a `<parallel>` asks.
//!
//! This reads C rather than compiling it, so it runs on a host with no C
//! toolchain. Each machine the gate weighs is generated as the gate generates
//! it, and what its doors reach is followed through its files, the runtime's
//! headers and the engine's by the names each definition uses: a call, a
//! reference and a table that names a procedure each count, and both branches
//! of a preprocessor conditional are read, so what is found reached is at
//! least what a compiler keeps. A unit is linked when a definition of it with external linkage is
//! reached, as an archive's member is. The units each image links are the
//! ones the budget names (`<MACHINE>_ENGINE_UNITS`, docs/adr/0224, section
//! 11), which the gate holds on the target by reading each image's map file.

use crate::common;

use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use common::c_engine::engine_sources;
use common::source_lexing::{structure_mask, Lang};

const GATE: &str = include_str!("../../scripts/gates/c11-mcu.sh");
const BUDGET: &str = include_str!("../../backends/c/mcu/footprint.budget");

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

/// A definition at file scope: a function, an object with an initializer, or
/// a macro, with the names its body uses.
#[derive(Debug)]
struct Definition {
    name: String,
    /// Whether only its own file can name it: `static`, or a macro.
    is_local: bool,
    uses: BTreeSet<String>,
}

/// Where a source was read from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// A translation unit of the engine, an archive's member.
    Unit,
    /// A header of the runtime or of the engine, whose inline procedures and
    /// macros every file that includes it holds.
    Header,
    /// A file the generator wrote for the machine.
    Machine,
}

struct Source {
    /// A unit by its file stem, as the gate names the members it links.
    name: String,
    place: Place,
    definitions: Vec<Definition>,
}

impl Source {
    fn read(name: &str, place: Place, text: &str) -> Source {
        Source {
            name: name.to_string(),
            place,
            definitions: definitions(text),
        }
    }
}

/// The definitions at file scope of a C source: what a compiler reads of it,
/// with comments and the contents of literals blanked (the library's lexer,
/// through [`structure_mask`]), the lines of a conditional on `__cplusplus`
/// kept only where a C compiler keeps them and both branches of any other
/// kept, and each `#define` read as a definition of its own.
fn definitions(source: &str) -> Vec<Definition> {
    let masked = structure_mask(source, Lang::CFamily)
        .replace("\\\r\n", " ")
        .replace("\\\n", " ");
    let mut code = String::with_capacity(masked.len());
    let mut found = Vec::new();
    // One entry per open conditional: for one on `__cplusplus`, whether a C
    // compiler keeps the branch the lines are in; `None` for any other.
    let mut open: Vec<Option<bool>> = Vec::new();
    for line in masked.lines() {
        let kept = open.iter().all(|branch| branch.unwrap_or(true));
        if let Some(directive) = line.trim_start().strip_prefix('#') {
            let words: Vec<&str> = directive.split_whitespace().collect();
            match words.first().copied() {
                Some(opening @ ("if" | "ifdef" | "ifndef")) => {
                    let condition = words.get(1).copied().unwrap_or_default();
                    let kept_in_c = opening == "ifndef" || condition.starts_with('!');
                    open.push(condition.contains("__cplusplus").then_some(kept_in_c));
                }
                Some("else" | "elif") => {
                    if let Some(Some(branch)) = open.last_mut() {
                        *branch = !*branch;
                    }
                }
                Some("endif") => {
                    open.pop();
                }
                Some("define") if kept => {
                    if let Some(definition) = macro_definition(directive) {
                        found.push(definition);
                    }
                }
                _ => {}
            }
        } else if kept {
            code.push_str(line);
        }
        code.push('\n');
    }
    found.extend(file_scope_definitions(&code));
    found
}

/// A `#define`, read from the text after its `#`: its name, and the names its
/// replacement uses.
fn macro_definition(directive: &str) -> Option<Definition> {
    let rest = directive.trim_start().strip_prefix("define")?.trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    let name = &rest[..end];
    if name.is_empty() {
        return None;
    }
    Some(Definition {
        name: name.to_string(),
        is_local: true,
        uses: names_used(&rest[end..]),
    })
}

/// What a file-scope declaration with a body or an initializer defines.
enum Shape {
    Function(String),
    /// An object, with the text of its initializer before any brace.
    Object(String, String),
    /// A `struct`, `union` or `enum`, or anything else that defines no name a
    /// body can use.
    Other,
}

/// The definitions of code with no comment, literal or directive left in it.
fn file_scope_definitions(code: &str) -> Vec<Definition> {
    let chars: Vec<char> = code.chars().collect();
    let mut found = Vec::new();
    let mut header = String::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '{' => {
                let end = closing_brace(&chars, at);
                let body: String = chars[at..end].iter().collect();
                at = end;
                match shape(&header) {
                    Shape::Function(name) => found.push(Definition {
                        name,
                        is_local: is_static(&header),
                        uses: names_used(&body),
                    }),
                    Shape::Object(name, initializer) => {
                        let end = statement_end(&chars, at);
                        let rest: String = chars[at..end].iter().collect();
                        at = end;
                        found.push(Definition {
                            name,
                            is_local: is_static(&header),
                            uses: names_used(&format!("{initializer} {body} {rest}")),
                        });
                    }
                    Shape::Other => at = statement_end(&chars, at),
                }
                header.clear();
            }
            ';' => {
                if let Shape::Object(name, initializer) = shape(&header) {
                    found.push(Definition {
                        name,
                        is_local: is_static(&header),
                        uses: names_used(&initializer),
                    });
                }
                header.clear();
                at += 1;
            }
            c => {
                header.push(c);
                at += 1;
            }
        }
    }
    found
}

/// Where the brace that `open` opens is closed, one past it.
fn closing_brace(chars: &[char], open: usize) -> usize {
    let mut depth = 0usize;
    for (at, c) in chars.iter().enumerate().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
    }
    chars.len()
}

/// One past the `;` that ends the declaration going on at `from`, outside any
/// brace.
fn statement_end(chars: &[char], from: usize) -> usize {
    let mut depth = 0usize;
    for (at, c) in chars.iter().enumerate().skip(from) {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => return at + 1,
            _ => {}
        }
    }
    chars.len()
}

/// What the text before a body or a `;` declares.
fn shape(header: &str) -> Shape {
    let header = header.trim();
    let chars: Vec<char> = header.chars().collect();
    let mut depth = 0i32;
    for (at, c) in chars.iter().enumerate() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '=' if depth == 0 => {
                let before = at.checked_sub(1).map(|b| chars[b]);
                let after = chars.get(at + 1).copied();
                if !matches!(before, Some('=' | '!' | '<' | '>')) && after != Some('=') {
                    let declarator: String = chars[..at].iter().collect();
                    let initializer: String = chars[at + 1..].iter().collect();
                    return match declared_name(&declarator) {
                        Some(name) => Shape::Object(name, initializer),
                        None => Shape::Other,
                    };
                }
            }
            _ => {}
        }
    }
    if header.ends_with(')') {
        if let Some(open) = opening_paren(&chars) {
            let before: String = chars[..open].iter().collect();
            if let Some(name) = last_identifier(&before) {
                return Shape::Function(name);
            }
        }
    }
    Shape::Other
}

/// Where the parameter list opens that the last `)` of `chars` closes.
fn opening_paren(chars: &[char]) -> Option<usize> {
    let mut depth = 0usize;
    for at in (0..chars.len()).rev() {
        match chars[at] {
            ')' => depth += 1,
            '(' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The name a declarator declares: its last identifier, past any array bound.
fn declared_name(declarator: &str) -> Option<String> {
    let mut rest = declarator.trim_end();
    while let Some(inner) = rest.strip_suffix(']') {
        rest = inner[..inner.rfind('[')?].trim_end();
    }
    last_identifier(rest)
}

/// The identifier `text` ends with.
fn last_identifier(text: &str) -> Option<String> {
    let text = text.trim_end();
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_alphanumeric() || *c == '_')
        .last()
        .map(|(at, _)| at)?;
    let name = &text[start..];
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        None
    } else {
        Some(name.to_string())
    }
}

fn is_static(header: &str) -> bool {
    header
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|word| word == "static")
}

/// The names `body` uses: every identifier but a member's, which follows `.`
/// or `->` (an initializer's designator is one), so a call, a reference and a
/// table that names a procedure each count.
fn names_used(body: &str) -> BTreeSet<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut names = BTreeSet::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_ascii_alphabetic() || c == '_' {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            if !is_member(&chars, start) {
                names.insert(chars[start..at].iter().collect());
            }
        } else if c.is_ascii_digit() {
            // A number, with its suffix (`1u`, `0x3FFFu`), names nothing.
            while at < chars.len()
                && (chars[at].is_ascii_alphanumeric() || chars[at] == '_' || chars[at] == '.')
            {
                at += 1;
            }
        } else {
            at += 1;
        }
    }
    names
}

/// Whether the identifier at `start` follows `.` or `->`.
fn is_member(chars: &[char], start: usize) -> bool {
    let mut before = start;
    while before > 0 && chars[before - 1].is_whitespace() {
        before -= 1;
    }
    before > 0
        && (chars[before - 1] == '.'
            || (chars[before - 1] == '>' && before > 1 && chars[before - 2] == '-'))
}

/// A machine's files and the engine's, read together as one image links them.
struct Image {
    sources: Vec<Source>,
}

/// A definition, by its source and its place there.
type At = (usize, usize);

impl Image {
    /// The definitions of source `source` named `name`.
    fn named(&self, source: usize, name: &str) -> Vec<At> {
        self.sources[source]
            .definitions
            .iter()
            .enumerate()
            .filter(|(_, definition)| definition.name == name)
            .map(|(at, _)| (source, at))
            .collect()
    }

    /// What `name`, used in source `from`, stands for: a definition of that
    /// source first, then an inline procedure or a macro of a header, then a
    /// definition with external linkage anywhere.
    fn resolve(&self, from: usize, name: &str) -> Vec<At> {
        let own = self.named(from, name);
        if !own.is_empty() {
            return own;
        }
        let headers: Vec<At> = (0..self.sources.len())
            .filter(|source| self.sources[*source].place == Place::Header)
            .flat_map(|source| self.named(source, name))
            .collect();
        if !headers.is_empty() {
            return headers;
        }
        (0..self.sources.len())
            .filter(|source| self.sources[*source].place != Place::Header)
            .flat_map(|source| self.named(source, name))
            .filter(|(source, at)| !self.sources[*source].definitions[*at].is_local)
            .collect()
    }

    /// What the machine's doors reach: every definition with external linkage
    /// of a file the generator wrote, and what each reached definition uses.
    fn reached(&self) -> BTreeSet<At> {
        let mut queue: VecDeque<At> = VecDeque::new();
        for (source, file) in self.sources.iter().enumerate() {
            if file.place == Place::Machine {
                for (at, definition) in file.definitions.iter().enumerate() {
                    if !definition.is_local {
                        queue.push_back((source, at));
                    }
                }
            }
        }
        let mut reached = BTreeSet::new();
        while let Some(next) = queue.pop_front() {
            if !reached.insert(next) {
                continue;
            }
            let (source, at) = next;
            for name in &self.sources[source].definitions[at].uses {
                queue.extend(self.resolve(source, name));
            }
        }
        reached
    }

    /// The engine's units the image links: each that defines, with external
    /// linkage, a definition the doors reach.
    fn linked_units(&self, reached: &BTreeSet<At>) -> BTreeSet<String> {
        reached
            .iter()
            .filter(|(source, at)| {
                self.sources[*source].place == Place::Unit
                    && !self.sources[*source].definitions[*at].is_local
            })
            .map(|(source, _)| self.sources[*source].name.clone())
            .collect()
    }

    /// What a linked unit defines with external linkage that the doors never
    /// reach, as `unit: name`.
    fn unreached_in_linked_units(&self, reached: &BTreeSet<At>) -> Vec<String> {
        let linked = self.linked_units(reached);
        let mut unreached = Vec::new();
        for (source, file) in self.sources.iter().enumerate() {
            if file.place != Place::Unit || !linked.contains(&file.name) {
                continue;
            }
            for (at, definition) in file.definitions.iter().enumerate() {
                if !definition.is_local && !reached.contains(&(source, at)) {
                    unreached.push(format!("{}: {}", file.name, definition.name));
                }
            }
        }
        unreached
    }
}

/// What a C compiler reads for each macro of the body's dialect that says a
/// procedure's linkage (the C branch of each header named in [`DIALECT`]): a
/// procedure of one part is local to the unit that compiles the part, and one
/// of the shared headers is inline in every unit.
const C_LINKAGE: [(&str, &str); 3] = [
    ("SCE_ENGINE_LOCAL", "static"),
    ("SCE_ENGINE_HELPER", "static inline"),
    ("SCE_ENGINE_CONSTEXPR", "static inline"),
];

/// The headers of the body that define the dialect.
const DIALECT: [&str; 2] = ["tables.h", SHARED_PART];

/// What the parts of the body share: a header every file that includes a part
/// holds, and no part itself.
const SHARED_PART: &str = "procedures_shared.h";

/// The directory of the engine's public headers, the parts of its body among
/// them.
fn public_headers() -> PathBuf {
    repo_root().join("backends/c/runtime/include/sce/engine")
}

/// The directory of the runtime's own headers, whose inline procedures are
/// compiled into the machine that includes them. One of them may ask the
/// engine for what it needs, as the reader of an event's data asks for the
/// depth of its text (docs/adr/0224, section 12), and then the image of a
/// machine that calls it links that unit.
fn runtime_headers() -> PathBuf {
    repo_root().join("backends/c/runtime/include/sce")
}

/// `text` with the dialect's linkage macros spelled as C spells them where
/// code uses them; a directive, the macros' own definitions among them, is
/// read as written.
fn in_c(text: &str) -> String {
    let mut read = String::with_capacity(text.len());
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            read.push_str(line);
        } else {
            read.push_str(
                &C_LINKAGE
                    .iter()
                    .fold(line.to_string(), |line, (name, spelling)| {
                        line.replace(name, spelling)
                    }),
            );
        }
        read.push('\n');
    }
    read
}

/// A unit as a C compiler reads it: each part of the engine's body it
/// includes (`sce/engine/procedures_<part>.h`) read in its place, since a part
/// is compiled in the one unit that includes it (docs/adr/0242, the amendment
/// of 2026-12-21), and the dialect read as C.
fn as_compiled(text: &str) -> String {
    let mut compiled = String::with_capacity(text.len());
    for line in text.lines() {
        let part = line
            .trim()
            .strip_prefix("#include <sce/engine/procedures_")
            .and_then(|rest| rest.strip_suffix(".h>"));
        match part {
            Some(part) => {
                let path = public_headers().join(format!("procedures_{part}.h"));
                compiled.push_str(
                    &std::fs::read_to_string(&path)
                        .unwrap_or_else(|error| panic!("read {}: {error}", path.display())),
                );
            }
            None => compiled.push_str(line),
        }
        compiled.push('\n');
    }
    in_c(&compiled)
}

/// The engine's units and headers and the runtime's headers, read. A part of
/// the body is read in the unit that includes it and not as a header, whose
/// inline procedures every file that includes it holds.
fn engine() -> Vec<Source> {
    let dialect: String = DIALECT
        .iter()
        .map(|header| {
            let path = public_headers().join(header);
            std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
        })
        .collect();
    for (name, spelling) in C_LINKAGE {
        assert!(
            dialect.contains(&format!("#define {name} {spelling}\n")),
            "{DIALECT:?} spell {name} in C as something other than `{spelling}`, which this \
             reader reads it as"
        );
    }
    let mut sources = Vec::new();
    for unit in engine_sources() {
        let text = std::fs::read_to_string(&unit)
            .unwrap_or_else(|error| panic!("read {}: {error}", unit.display()));
        let stem = unit
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a unit's name is UTF-8");
        sources.push(Source::read(stem, Place::Unit, &as_compiled(&text)));
    }
    let mut headers = vec![repo_root().join("backends/c/runtime/engine/engine_internal.h")];
    for directory in [public_headers(), runtime_headers()] {
        for entry in std::fs::read_dir(&directory)
            .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        {
            let path = entry.expect("an entry of a directory of headers").path();
            let is_part = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("procedures_") && name != SHARED_PART);
            if path.extension().is_some_and(|extension| extension == "h") && !is_part {
                headers.push(path);
            }
        }
    }
    headers.sort();
    for header in headers {
        let text = std::fs::read_to_string(&header)
            .unwrap_or_else(|error| panic!("read {}: {error}", header.display()));
        sources.push(Source::read(
            &header.display().to_string(),
            Place::Header,
            &in_c(&text),
        ));
    }
    sources
}

/// The machines of the gate's `C11_MCU_SET`, each its name and its document.
fn gate_machines() -> Vec<(String, String)> {
    let mut inside = false;
    let mut machines = Vec::new();
    for line in GATE.lines() {
        let line = line.trim();
        if line == "C11_MCU_SET=(" {
            inside = true;
            continue;
        }
        if inside && line == ")" {
            break;
        }
        if inside {
            let fields: Vec<&str> = line.trim_matches('"').split('|').collect();
            if fields.get(1) == Some(&"machine") {
                machines.push((fields[0].to_string(), fields[2].to_string()));
            }
        }
    }
    machines
}

/// The engine units the budget says the image of the machine `name` links
/// (docs/adr/0224, section 11), as the gate reads them off the image's map.
fn budgeted_units(name: &str) -> String {
    let key = format!("{}_ENGINE_UNITS=", name.to_uppercase());
    BUDGET
        .lines()
        .find_map(|line| line.strip_prefix(&key))
        .map(|value| value.trim().trim_matches('\'').to_string())
        .unwrap_or_else(|| panic!("backends/c/mcu/footprint.budget names no {key}"))
}

/// The C sources the generator writes for `document` as the gate generates it
/// (`--with-imports --no-format`), but the saved-state unit, which the gate
/// does not link (docs/adr/0110, D2): each file's name and text.
fn generated(document: &str) -> Vec<(String, String)> {
    let out = tempfile::tempdir().expect("a directory to generate into");
    let path = repo_root().join(document);
    let output = Command::new(sce_codegen_bin())
        .current_dir(repo_root())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("generate")
        .args(["-l", "c11", "--with-imports", "--no-format", "--input-root"])
        .arg(path.parent().expect("a document's directory"))
        .arg("--output-dir")
        .arg(out.path())
        .arg(&path)
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "{document} generates for C11:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(out.path()).expect("read what the generator wrote") {
        let path = entry.expect("an entry of what the generator wrote").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a generated file's name is UTF-8")
            .to_string();
        if name.ends_with(".c") && !name.ends_with("_saved.c") {
            let text = std::fs::read_to_string(&path).expect("read a generated source");
            sources.push((name, text));
        }
    }
    sources.sort();
    sources
}

/// The image of the machine `document`: its generated files and the engine.
fn image_of(document: &str) -> Image {
    let mut sources: Vec<Source> = generated(document)
        .iter()
        .map(|(name, text)| Source::read(name, Place::Machine, text))
        .collect();
    assert!(
        !sources.is_empty(),
        "the generator wrote no C source for {document}"
    );
    sources.extend(engine());
    Image { sources }
}

#[test]
fn every_engine_procedure_an_image_links_is_one_its_machine_reaches() {
    let machines = gate_machines();
    assert!(
        machines.len() >= 5,
        "scripts/gates/c11-mcu.sh weighs five machines; the reader found {machines:?}"
    );
    for (name, document) in &machines {
        let image = image_of(document);
        let reached = image.reached();
        let linked = image.linked_units(&reached);
        for every in ["microstep", "main_loop", "texts"] {
            assert!(
                linked.contains(every),
                "{name}'s image links engine/{every}.c, as every machine's does; it links {linked:?}"
            );
        }
        assert_eq!(
            linked.iter().map(String::as_str).collect::<Vec<_>>().join(" "),
            budgeted_units(name),
            "the engine units {name}'s image links are not the ones backends/c/mcu/footprint.budget names"
        );
        let unreached = image.unreached_in_linked_units(&reached);
        assert!(
            unreached.is_empty(),
            "{name}'s image links engine units that define what its machine never reaches, \
             which belongs in a unit only what reaches it names (docs/adr/0224, section 3): \
             {unreached:?}"
        );
    }
}

/// The reader this rests on follows what a compiler keeps: a call, a table that
/// names a procedure, a macro that calls one and an inline procedure of a
/// header that calls one are followed; a name in a
/// comment or a literal, a member's name and what only an unused `static`
/// procedure names are not; and a C++ `extern "C"` block's braces do not hide
/// the definitions inside it.
#[test]
fn the_reader_follows_what_a_compiler_keeps() {
    let machine = r#"
/* every_named_in_a_comment() */
#include "engine.h"
#ifdef __cplusplus
extern "C" {
#endif
#define CALL_THROUGH_A_MACRO() every_through_a_macro()
static void hook(void);
static void unused(void) { feature_only(); }
static const ops_t k_ops = { .step = hook, .take = NULL };
static void hook(void) {
    const char *text = "in_a_literal()";
    (void)text;
    CALL_THROUGH_A_MACRO();
}
void machine_door(machine_t *m) {
    m->every_as_a_member();
    every_called(&k_ops);
    inline_in_a_header();
}
#ifdef __cplusplus
}
#endif
"#;
    let header = r#"
static inline void inline_in_a_header(void) { every_through_a_header(); }
static inline void inline_and_unused(void) { feature_only(); }
"#;
    let every = r#"
static void helper(void) {}
void every_through_a_macro(void) { helper(); }
void every_through_a_header(void) {}
void every_called(const void *ops) { (void)ops; }
void every_as_a_member(void) {}
void every_named_in_a_comment(void) {}
const int every_table[] = {1, 2};
"#;
    let image = Image {
        sources: vec![
            Source::read("machine", Place::Machine, machine),
            Source::read("header", Place::Header, header),
            Source::read("every", Place::Unit, every),
            Source::read("feature", Place::Unit, "void feature_only(void) {}\n"),
            Source::read("literal", Place::Unit, "void in_a_literal(void) {}\n"),
        ],
    };
    let reached = image.reached();
    assert_eq!(
        image.linked_units(&reached),
        BTreeSet::from(["every".to_string()])
    );
    assert_eq!(
        image.unreached_in_linked_units(&reached),
        vec![
            "every: every_as_a_member".to_string(),
            "every: every_named_in_a_comment".to_string(),
            "every: every_table".to_string(),
        ]
    );
}
