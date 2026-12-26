// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The C surface and the header that declares it are held to each other.
//!
//! `sce-build/crates/facade/ffi.rs` exports the entry points; C++ reaches them
//! through `sce/include/scripting/SceLowering.h`, which is hand written.
//! Two hand-written halves of one contract drift, and this drift is the
//! expensive kind: a header promising a function the library no longer
//! exports compiles cleanly and fails at link, and one whose SIGNATURE
//! has quietly changed compiles cleanly, links cleanly, and is undefined
//! behaviour at run time.
//!
//! So the gate is name-for-name in both directions. Not "the header
//! mentions each name" — this repository has already paid for a check
//! that read prose rather than structure, on 2026-08-29, in the ledger
//! gate two files over. An entry point added to Rust and not declared
//! is as red as a declaration with nothing behind it.
//!
//! ## What this does NOT check
//!
//! Argument types. Reading C declarations well enough to compare them
//! against `extern "C" fn` signatures means parsing C, and a half-parser
//! that silently skipped what it could not read would be worse than
//! this: it would report agreement it never established. What actually
//! compares the signatures is the C++ compiler, on every build that
//! includes the header — `LuaEngine.cpp` does, and calls three of them.

use std::path::{Path, PathBuf};

use sce_build::ecmascript::{
    to_lua_condition, to_lua_location, to_lua_script, to_lua_value, DocumentScope,
};
use sce_build::nesting::DEEPEST;
use sce_rust_runtime::stack_meter::on_a_measured_stack;

const SURFACE: &str = "sce-build/crates/facade/ffi.rs";
const HEADER: &str = "sce/include/scripting/SceLowering.h";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

fn read(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {rel}: {e}"))
}

/// The names Rust exports with C linkage, in declaration order.
fn exported_names(src: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in src.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("pub unsafe extern \"C\" fn ") else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        assert!(
            !name.is_empty(),
            "an `extern \"C\" fn` in {SURFACE} has no readable name: {line}"
        );
        names.push(name);
    }
    names
}

/// The names the header declares, in declaration order.
///
/// A declaration is a line ending in `);` that names an identifier
/// followed by `(`. Comments are cut first — this file's own prose says
/// `sce_lower_free` several times, and a scanner that counted those
/// would agree with anything.
fn declared_names(src: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut in_block_comment = false;
    for raw in src.lines() {
        let mut line = raw.trim();
        if in_block_comment {
            match line.find("*/") {
                Some(end) => {
                    line = line[end + 2..].trim();
                    in_block_comment = false;
                }
                None => continue,
            }
        }
        if let Some(start) = line.find("/*") {
            in_block_comment = !line[start..].contains("*/");
            line = line[..start].trim();
        }
        if let Some(start) = line.find("//") {
            line = line[..start].trim();
        }
        if !line.ends_with(");") {
            continue;
        }
        let Some(open) = line.find('(') else { continue };
        let name: String = line[..open]
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if name.starts_with("sce_") {
            names.push(name);
        }
    }
    names
}

#[test]
fn ffi_header_matches_surface() {
    let exported = exported_names(&read(SURFACE));
    let declared = declared_names(&read(HEADER));

    assert!(
        exported.len() >= 4,
        "{SURFACE} exports {} entry point(s). The decision this surface \
         carries names FOUR lowering functions plus a scope handle; a \
         surface this small means the module has been gutted, and an \
         empty-against-empty comparison below would still pass.",
        exported.len()
    );

    let mut missing: Vec<&String> = exported.iter().filter(|n| !declared.contains(n)).collect();
    missing.sort();
    assert!(
        missing.is_empty(),
        "{SURFACE} exports {missing:?}, which {HEADER} does not declare. \
         C++ cannot call what the header does not name, so the surface \
         grew a function nothing can reach."
    );

    let mut orphaned: Vec<&String> = declared.iter().filter(|n| !exported.contains(n)).collect();
    orphaned.sort();
    assert!(
        orphaned.is_empty(),
        "{HEADER} declares {orphaned:?}, which {SURFACE} does not export. \
         That is a clean compile and a link error — or, if some other \
         library happens to define the symbol, something far worse."
    );
}

/// The stack the header states a caller owes a lowering, in bytes.
fn stated_stack() -> usize {
    let header = read(HEADER);
    let stated = header
        .lines()
        .find_map(|line| line.strip_prefix("#define SCE_LOWERING_STACK_KIB "))
        .unwrap_or_else(|| panic!("{HEADER} states the stack a lowering takes"));
    stated
        .trim()
        .parse::<usize>()
        .unwrap_or_else(|e| panic!("SCE_LOWERING_STACK_KIB of {HEADER}: {e}"))
        * 1024
}

/// The most stack a lowering may take here: half of what the header states. It
/// states nothing for a library built without optimisation, so there this is
/// what is given to read what one takes.
fn allowed() -> usize {
    match env!("SCE_BUILD_OPT_LEVEL") {
        "0" => 64 << 20,
        _ => stated_stack() / 2,
    }
}

/// A text that nests as many levels as it is asked for.
type Nested = fn(usize) -> String;

/// `held` within `levels` of `open` and `close`.
fn within(open: &str, held: &str, close: &str, levels: usize) -> String {
    format!("{}{held}{}", open.repeat(levels), close.repeat(levels))
}

/// What an expression nests, each in a way of its own.
const EXPRESSIONS: &[(&str, Nested)] = &[
    ("parentheses", |levels| within("(", "x", ")", levels)),
    ("negations", |levels| within("!", "x", "", levels)),
    ("a sum", |levels| within("", "x", " + x", levels)),
    ("a path", |levels| within("", "x", ".y", levels)),
    ("comparisons", |levels| within("", "x", " == x", levels)),
    ("choices", |levels| within("", "x", " && x", levels)),
    ("conditionals", |levels| within("x ? x : ", "x", "", levels)),
    ("indices", |levels| within("x[", "x", "]", levels)),
    ("arrays", |levels| within("[", "x", "]", levels)),
    ("objects", |levels| within("{ y: ", "x", " }", levels)),
    ("calls", |levels| within("x(", "x", ")", levels)),
    ("functions", |levels| {
        within("function () { return ", "x", "; }", levels)
    }),
];

/// What a script nests that no expression does.
const STATEMENTS: &[(&str, Nested)] = &[
    ("blocks", |levels| {
        within("if (x) { ", "x = 1;", " }", levels)
    }),
    ("loops", |levels| {
        within("for (var i = 0; i < 2; i++) { ", "x = 1;", " }", levels)
    }),
];

/// A lowering works on the stack of whoever calls it, which it cannot know, so
/// the header says how much that has to be. What is as deep as the frontend
/// reads takes half of it at most, in the build this runs in, which is an
/// optimised one: the other half is for the frames of another compiler and
/// another target.
///
/// What each takes is printed, which a failed run shows and `--nocapture`.
///
/// Turns red if the frontend reads deeper than the header knows of, or if a
/// frame every level goes through has grown past what is stated for it.
#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn a_lowering_takes_half_of_the_stack_the_header_states_at_most() {
    let allowed = allowed();
    let mut deepest = (0, String::new());
    let mut held = |what: String, lower: &(dyn Fn(usize, &mut DocumentScope) -> bool + Sync)| {
        // Of a script the statement is a level, and what it assigns another, so
        // how many levels of a text are read is asked of the frontend.
        let (levels, used) = (1..=DEEPEST)
            .rev()
            .find_map(|levels| {
                let (lowered, used) = on_a_measured_stack(allowed, |meter| {
                    let mut scope = DocumentScope::installed();
                    scope.declare("x");
                    meter.measure(|| lower(levels, &mut scope))
                });
                assert!(
                    !used.past_the_paint,
                    "{what}, {levels} levels, takes more than {} KiB of stack, half of what \
                     {HEADER} states of an optimised build. Find the frame that has grown, or \
                     state more",
                    allowed / 1024
                );
                lowered.then_some((levels, used))
            })
            .unwrap_or_else(|| panic!("{what} is lowered at no depth"));
        // A function is an expression and its body a statement: two levels.
        assert!(
            levels >= DEEPEST / 2 - 2,
            "{what} is lowered to {levels} levels and no deeper"
        );
        println!("{what}, {levels} levels: {} bytes", used.bytes);
        if used.bytes > deepest.0 {
            deepest = (used.bytes, what);
        }
    };
    for &(what, nested) in EXPRESSIONS {
        held(format!("{what} as a value"), &|levels, scope| {
            to_lua_value(&nested(levels), scope).is_ok()
        });
        held(format!("{what} as a condition"), &|levels, scope| {
            to_lua_condition(&nested(levels), scope).is_ok()
        });
        held(format!("{what} in a script"), &|levels, scope| {
            to_lua_script(&format!("x = {};", nested(levels)), scope).is_ok()
        });
    }
    for &(what, nested) in STATEMENTS {
        held(format!("{what} in a script"), &|levels, scope| {
            to_lua_script(&nested(levels), scope).is_ok()
        });
        held(format!("{what} declared"), &|levels, scope| {
            scope.declare_chunk(&nested(levels));
            true
        });
    }
    held("indices of a location".to_string(), &|levels, _| {
        to_lua_location(&within("x[", "x", "]", levels)).is_ok()
    });
    println!("{} takes the most: {} bytes", deepest.1, deepest.0);
}
