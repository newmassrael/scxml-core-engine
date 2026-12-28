// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! No statement of a C++ machine nests a lambda past one level.
//!
//! The reader and the writer of a composed value were once one expression, a
//! lambda per constructor inside the one of the value that holds it, printed
//! again at each place the value is read or written. A formatter's search over
//! such a statement grows with each level, so the depth is held here as a count
//! and not as a time: a record, a union and an enum are read and written by one
//! named function each, and a list and a value that may be absent by the
//! runtime's function objects (`sce/include/common/EventPayloadLift.h`,
//! `sce/include/common/ParamValue.h`).
//!
//! One lambda may stand in another where the outer is a statement a machine
//! runs in place or on a later step, as a checked value or the start of a
//! deferred invoke, and never where it is one of the constructors of a type.

use std::path::{Path, PathBuf};

use sce_build::{compile_scxml_lang_typed, find_template_dir_for};

/// Every `sce-static` machine of the fixtures, by its path.
fn machines() -> Vec<PathBuf> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    let mut found: Vec<PathBuf> = std::fs::read_dir(&fixtures)
        .expect("the fixtures")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("static_") && name.ends_with(".scxml"))
        })
        .collect();
    found.sort();
    found
}

/// The index after the literal or the comment `code` holds at `at`, or `None`
/// where neither begins there.
fn past_text(code: &[u8], at: usize) -> Option<usize> {
    let rest = &code[at..];
    let quote = rest[0];
    if rest.starts_with(b"//") {
        return Some(at + rest.iter().position(|c| *c == b'\n').unwrap_or(rest.len()));
    }
    if rest.starts_with(b"/*") {
        let end = rest.windows(2).skip(2).position(|two| two == b"*/");
        return Some(at + end.map_or(rest.len(), |end| end + 4));
    }
    // A digit separator is no character.
    let separator = quote == b'\'' && at > 0 && code[at - 1].is_ascii_alphanumeric();
    if (quote != b'"' && quote != b'\'') || separator {
        return None;
    }
    let mut end = 1;
    while end < rest.len() && rest[end] != quote {
        end += if rest[end] == b'\\' { 2 } else { 1 };
    }
    Some((at + end + 1).min(code.len()))
}

/// Whether the bracket at `at` opens a lambda's captures: no index and no array's
/// extent, which stand after a name or a closing bracket, and no attribute.
fn opens_a_lambda(code: &[u8], at: usize) -> bool {
    if code[at] != b'[' || code.get(at + 1) == Some(&b'[') {
        return false;
    }
    match code[..at].iter().rev().find(|c| !c.is_ascii_whitespace()) {
        Some(b'[' | b']' | b')' | b'_') => false,
        Some(before) => {
            // `return [&]` is a lambda where `name[at]` is an index.
            !before.is_ascii_alphanumeric() || code[..at].ends_with(b"return ")
        }
        None => true,
    }
}

/// Whether `head`, a lambda up to the brace of its body, takes a part of a typed
/// value: a parameter by one of the names a walk over a type binds (`sceValue`,
/// `sceElement`, `sceFields`).
fn takes_a_part(head: &str) -> bool {
    let after = head.split_once(']').map_or("", |(_, after)| after);
    after.contains("&sce")
}

/// Where each lambda of `code` begins that stands inside one that takes a part of
/// a typed value, or inside two, with how many hold it and itself.
fn nested(code: &str) -> Vec<(usize, usize)> {
    let bytes = code.as_bytes();
    // Each brace open, as whether it is the body of a lambda and of one that
    // takes a part of a value.
    let (mut open, mut found): (Vec<Option<bool>>, Vec<(usize, usize)>) = (Vec::new(), Vec::new());
    let (mut at, mut pending) = (0, None);
    while at < bytes.len() {
        if let Some(after) = past_text(bytes, at) {
            at = after;
            continue;
        }
        match bytes[at] {
            _ if opens_a_lambda(bytes, at) => pending = Some(at),
            b'{' => {
                let lambda = pending.take();
                let held_by_a_walk = open.contains(&Some(true));
                open.push(lambda.map(|begins| takes_a_part(&code[begins..at])));
                let depth = open.iter().flatten().count();
                if let Some(begins) = lambda.filter(|_| held_by_a_walk || depth > 2) {
                    found.push((begins, depth));
                }
            }
            b'}' => {
                open.pop();
            }
            _ => {}
        }
        at += 1;
    }
    found
}

/// The scan itself: an index, an attribute, a brace in a text and a comment are
/// no lambda, two side by side are none in the other, one inside a statement's
/// is let stand, and one inside a lambda that takes a part of a typed value or
/// inside two is told with its depth.
#[test]
fn the_scan_tells_a_lambda_inside_another() {
    let beside = "[[nodiscard]] int f() { int a[2] = {1, 2}; // [&]() { [&]() {} }\n\
                  auto x = [&]() { return a[0]; }; auto y = [](int v) { return \"{[\"; }; }";
    assert_eq!(nested(beside), []);
    let inside = "f([&](auto &sceV) { return [=]() -> int { return sceV[0]; }(); });";
    assert_eq!(nested(inside), [(inside.find("[=]").expect("it is"), 2)]);
    let run =
        "g([this](const auto &pending) { h([&](int v) { return v; }); k([this] { l(); }); });";
    assert_eq!(nested(run), []);
    let third = "g([this]() { k([&]() -> bool { return h([=] { return 1; }); }); });";
    assert_eq!(nested(third), [(third.find("[=]").expect("it is"), 3)]);
}

/// Each file a machine of the fixtures is generated as in C++, by its name.
fn written() -> Vec<(String, String)> {
    let language = sce_build::generator::Language::Cpp;
    let templates = find_template_dir_for(language);
    let (mut machines_written, mut files) = (0, Vec::new());
    for document in machines() {
        let path = document.to_str().expect("a utf-8 path");
        // A machine another lane holds and C++ refuses by name writes none.
        let Ok(output) = compile_scxml_lang_typed(path, &templates, language) else {
            continue;
        };
        machines_written += 1;
        files.extend(output.files);
    }
    assert!(
        machines_written > 100,
        "{machines_written} machines were written"
    );
    files
}

/// Pinned by `CppComposed` (`sce-build/src/forge/composed_lowering/cpp.rs`), and by
/// the statements the C++ static lowering and the machine's template write.
#[test]
fn no_lambda_of_a_machine_is_nested_past_one_level() {
    let mut told = Vec::new();
    for (file, code) in written() {
        for (at, depth) in nested(&code) {
            let from = code[..at].rfind('\n').map_or(0, |end| end + 1);
            let line: String = code[at..].chars().take(160).collect();
            let head: String = code[from..at].trim().chars().take(100).collect();
            told.push(format!("{file}: {depth} deep: {head} ... {line}"));
        }
    }
    assert!(
        told.is_empty(),
        "{} lambdas are nested past one level:\n{}",
        told.len(),
        told.join("\n")
    );
}

/// The names `code` holds that end as a function that reads or writes a record
/// or a union of a machine does, each with where it begins, in its order.
fn codecs(code: &str) -> Vec<(usize, &str)> {
    let named = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = Vec::new();
    for ending in ["FromPayload", "ToPayload", "ToParam"] {
        for (at, _) in code.match_indices(ending) {
            let end = at + ending.len();
            let begins = code[..at]
                .rfind(|c| !named(c))
                .map_or(0, |before| before + 1);
            if begins < at && !code[end..].starts_with(named) {
                found.push((begins, &code[begins..end]));
            }
        }
    }
    found.sort_unstable();
    found
}

/// Pinned by `CppComposed::declare_reader` and `CppComposed::declare_writer`
/// (`sce-build/src/forge/composed_lowering/cpp.rs`), by each statement that hands on
/// the functions its walk named (`Rewrites::declare_functions`,
/// `sce-build/src/forge/static_lowering.rs`; `cpp_composed_payload`,
/// `sce-build/crates/emit/src/forge/generator.rs`), and by the slot the template
/// declares them in: a machine declares each once for a type, before it names it.
#[test]
fn a_machine_declares_each_reader_and_writer_once_before_it_names_it() {
    let mut declared = 0;
    for (file, code) in written() {
        let mut seen: Vec<(&str, &str)> = Vec::new();
        for (at, name) in codecs(&code) {
            let from = code[..at].rfind('\n').map_or(0, |end| end + 1);
            let head = &code[from..at];
            if head.starts_with("inline ") {
                let line = code[from..].lines().next().unwrap_or_default();
                assert!(
                    !seen.contains(&(name, line)),
                    "{file} declares `{line}` twice"
                );
                seen.push((name, line));
                declared += 1;
            } else {
                assert!(
                    seen.iter().any(|(known, _)| *known == name),
                    "{file} names `{name}` where it has declared none: {}",
                    code[from..].lines().next().unwrap_or_default()
                );
            }
        }
    }
    assert!(
        declared > 50,
        "{declared} readers and writers were declared"
    );
}
