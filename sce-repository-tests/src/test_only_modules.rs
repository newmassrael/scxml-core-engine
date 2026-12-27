// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The sources of the generator without those its tests alone compile.
//!
//! A module of tests has files of its own to open and texts of its own to
//! expect, so a check of what the generator does passes over it. One written in
//! the file of what it tests is seen there, by its `cfg`. One in a file of its
//! own is not: nothing in that file says who compiles it, and the declaration
//! that does stands in another. So the declarations are read here, of every
//! source, and a check that needs the difference asks for the sources that are
//! left.

#![allow(dead_code)]

use std::path::{Component, Path, PathBuf};

use crate::generator_sources;

/// A source of the generator and what it says.
pub struct Source {
    pub path: PathBuf,
    pub text: String,
    pub syntax: syn::File,
}

/// Every Rust source of the generator (`generator_sources::files`) but the
/// files of the modules its crates compile only into their tests
/// ([`modules_compiled_only_into_tests`]).
pub fn compiled_outside_tests(checkout: &Path) -> Vec<Source> {
    let mut sources: Vec<Source> = generator_sources::files(checkout)
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            let syntax = syn::parse_file(&text)
                .unwrap_or_else(|e| panic!("{} does not parse as Rust: {e}", path.display()));
            Source { path, text, syntax }
        })
        .collect();
    let of_tests: Vec<PathBuf> = sources
        .iter()
        .flat_map(|source| modules_compiled_only_into_tests(&source.path, &source.syntax))
        .collect();
    sources.retain(|source| {
        !of_tests
            .iter()
            .any(|module| source.path.starts_with(module))
    });
    sources
}

/// Whether `attribute` is a `cfg` that compiles its item only into the
/// crate's tests: `test` itself, or an `all(..)` one of whose terms does.
/// An `any(test, ..)` compiles the item outside the tests too, where another
/// term holds, and a `not(test)` only there.
pub fn compiled_only_into_tests(attribute: &syn::Attribute) -> bool {
    fn requires_test(meta: &syn::Meta) -> bool {
        match meta {
            syn::Meta::Path(path) => path.is_ident("test"),
            syn::Meta::List(list) if list.path.is_ident("all") => list
                .parse_args_with(
                    syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
                )
                .is_ok_and(|terms| terms.iter().any(requires_test)),
            _ => false,
        }
    }
    attribute.path().is_ident("cfg")
        && attribute
            .parse_args::<syn::Meta>()
            .is_ok_and(|meta| requires_test(&meta))
}

/// The files and directories of the modules the source at `path`, whose
/// syntax is `syntax`, declares out of line and the crate compiles only into
/// its tests: a `mod name;` a `cfg` compiles only into them, or any `mod
/// name;` inside an inline module that is. Each is the file the module is
/// read from and the directory its own modules are read from, or the file
/// its `#[path]` names, which is read beside the declaring file at its top
/// and inside an inline module's directory below it.
pub fn modules_compiled_only_into_tests(path: &Path, syntax: &syn::File) -> Vec<PathBuf> {
    fn walk(
        items: &[syn::Item],
        dir: &Path,
        beside: &Path,
        inside_tests: bool,
        found: &mut Vec<PathBuf>,
    ) {
        for item in items {
            let syn::Item::Mod(module) = item else {
                continue;
            };
            let tests = inside_tests || module.attrs.iter().any(compiled_only_into_tests);
            let name = module.ident.to_string();
            match &module.content {
                Some((_, inner)) => {
                    let dir = dir.join(&name);
                    walk(inner, &dir, &dir, tests, found);
                }
                None if tests => {
                    let named = module
                        .attrs
                        .iter()
                        .filter(|attribute| attribute.path().is_ident("path"))
                        .find_map(|attribute| match &attribute.meta {
                            syn::Meta::NameValue(syn::MetaNameValue {
                                value:
                                    syn::Expr::Lit(syn::ExprLit {
                                        lit: syn::Lit::Str(named),
                                        ..
                                    }),
                                ..
                            }) => Some(named.value()),
                            _ => None,
                        });
                    match named {
                        Some(named) => found.push(lexical(&beside.join(named))),
                        None => {
                            found.push(dir.join(format!("{name}.rs")));
                            found.push(dir.join(&name));
                        }
                    }
                }
                None => {}
            }
        }
    }
    /// `path` with each `.` dropped and each `..` taking off the part before
    /// it, so a `#[path]` that climbs names the file as a directory walk does.
    fn lexical(path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        for part in path.components() {
            match part {
                Component::CurDir => {}
                Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other),
            }
        }
        out
    }
    let beside = path.parent().expect("a source lies in a directory");
    // A crate root and a `mod.rs` read their modules beside them; any other
    // file from the directory named as it is.
    let root = matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some("lib.rs" | "main.rs" | "mod.rs")
    ) || beside.ends_with("src/bin");
    let dir = if root {
        beside.to_path_buf()
    } else {
        path.with_extension("")
    };
    let mut found = Vec::new();
    walk(&syntax.items, &dir, beside, false, &mut found);
    found
}
