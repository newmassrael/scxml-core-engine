// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `#[path]` declarations of the modules a run placed.
//!
//! `#[path]` cannot take `env!("OUT_DIR")`, so a build script writes the
//! declarations of the modules it placed (`#[path = "<absolute path>"] pub
//! mod <name>;`) into `OUT_DIR` ([`write_module_declarations`]), and the
//! crate `include!`s them where it would declare the modules by hand. The
//! modules are what was placed ([`modules_in`]), not what a directory holds,
//! so a file the run no longer writes is no module of the crate. A unit's
//! tests, `<unit>_test.rs` beside `<unit>.rs`, are declared `#[cfg(test)]
//! mod <unit>_test;` beside the unit, whose items they read through `super`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{build_variable, Error};

/// A module a crate declares over a file a build placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleDeclaration {
    /// The module's name.
    pub name: String,
    /// The file the module is read from, absolute.
    pub path: PathBuf,
    /// Whether the module is the tests of a unit placed beside it,
    /// `<unit>_test` beside `<unit>`: a private module only a test build
    /// compiles (`#[cfg(test)]`), as a crate's tests are.
    pub test: bool,
}

/// The modules of the files of `files` placed directly in `dir`, in the
/// order of their names. Each file is named relative to `into`, its parts
/// separated by `/`, and `dir` is named the same way, the empty name being
/// `into` itself. A file `<name>.rs` is the module `name`, and a directory
/// that holds a placed `mod.rs` is the module of its name, read from that
/// file. The `mod.rs` of `dir` itself is no module of it, and neither is a
/// file of any other kind, a directory without a placed `mod.rs`, nor a file
/// whose name is no identifier (an include file, `<name>.include.rs`). A
/// module `<unit>_test` placed beside the module `<unit>` is that unit's
/// tests ([`ModuleDeclaration::test`]).
pub fn modules_in<'a, I>(into: &Path, files: I, dir: &str) -> Vec<ModuleDeclaration>
where
    I: IntoIterator<Item = &'a str>,
{
    let dir = dir.trim_end_matches('/');
    let prefix = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    let mut modules = BTreeMap::new();
    for file in files {
        let Some(rest) = file.strip_prefix(prefix.as_str()) else {
            continue;
        };
        let name = match rest.split_once('/') {
            Some((directory, "mod.rs")) => directory,
            Some(_) => continue,
            None => match rest.strip_suffix(".rs") {
                Some("mod") | None => continue,
                Some(stem) => stem,
            },
        };
        if is_identifier(name) {
            modules.insert(name.to_string(), into.join(file));
        }
    }
    modules
        .iter()
        .map(|(name, path)| ModuleDeclaration {
            name: name.clone(),
            path: path.clone(),
            test: name
                .strip_suffix("_test")
                .is_some_and(|unit| modules.contains_key(unit)),
        })
        .collect()
}

/// Whether `name` can name a module: a letter or `_` and then letters,
/// digits and `_`, and not `_` alone.
fn is_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && name != "_"
        && characters.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The text of the declarations of `modules`, one module each, in the order
/// given: `pub mod <name>;`, or `#[cfg(test)] mod <name>;` for a unit's
/// tests. A path is written as a Rust string literal, its escapes those of
/// `Debug`, which spells every character a literal can hold.
pub fn module_declarations(modules: &[ModuleDeclaration]) -> Result<String, Error> {
    let mut text = String::from("// GENERATED -- DO NOT EDIT (sce-codegen-build)\n");
    for module in modules {
        let path = module
            .path
            .to_str()
            .ok_or_else(|| Error::NotText(module.path.clone()))?;
        let (attribute, visibility) = if module.test {
            ("#[cfg(test)]\n", "")
        } else {
            ("", "pub ")
        };
        text.push_str(&format!(
            "{attribute}#[path = {path:?}]\n{visibility}mod {};\n",
            module.name
        ));
    }
    Ok(text)
}

/// Write the declarations of `modules` into `OUT_DIR/<file>`, for the crate
/// to `include!` where it would declare the modules by hand, and return the
/// file written.
pub fn write_module_declarations(
    file: &str,
    modules: &[ModuleDeclaration],
) -> Result<PathBuf, Error> {
    let path = build_variable("OUT_DIR")?.join(file);
    let text = module_declarations(modules)?;
    std::fs::write(&path, text).map_err(|source| Error::Write {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The modules of a directory are its placed `.rs` files and its
    /// directories with a placed `mod.rs`, by name; its own `mod.rs`, a file
    /// of another kind, a file deeper down, a directory without one, a file
    /// whose name is no identifier and a file beside it whose name it begins
    /// are none of them.
    #[test]
    fn the_modules_of_a_directory_are_what_was_placed_in_it() {
        let files = [
            "crate/src/generated/mod.rs",
            "crate/src/generated/test144/mod.rs",
            "crate/src/generated/test144/test144_sm.rs",
            "crate/src/generated/test144/sce_sourcemap.json",
            "crate/src/integration/b_stem/mod.rs",
            "crate/src/integration/a_stem/mod.rs",
            "crate/src/integration/a_stem/a_stem_sm.rs",
            "crate/src/integration/no_index/x_sm.rs",
            "crate/tests_more.rs",
            "crate/tests/test_150.rs",
            "crate/tests/test_144.rs",
            "crate/tests/test_144.include.rs",
            "crate/tests/notes.txt",
            "door_sm.rs",
            "door_sm.include.rs",
            "mod.rs",
        ];
        let into = Path::new("/out/sce-trees");
        let named = |dir: &str| -> Vec<(String, PathBuf)> {
            modules_in(into, files.iter().copied(), dir)
                .into_iter()
                .map(|m| (m.name, m.path))
                .collect()
        };
        let at = |file: &str| into.join(file);
        assert_eq!(
            named("crate/src"),
            [("generated".to_string(), at("crate/src/generated/mod.rs"))]
        );
        assert_eq!(
            named("crate/src/generated"),
            [(
                "test144".to_string(),
                at("crate/src/generated/test144/mod.rs")
            )]
        );
        assert_eq!(
            named("crate/src/integration/"),
            [
                (
                    "a_stem".to_string(),
                    at("crate/src/integration/a_stem/mod.rs")
                ),
                (
                    "b_stem".to_string(),
                    at("crate/src/integration/b_stem/mod.rs")
                ),
            ]
        );
        assert_eq!(
            named("crate/tests"),
            [
                ("test_144".to_string(), at("crate/tests/test_144.rs")),
                ("test_150".to_string(), at("crate/tests/test_150.rs")),
            ]
        );
        assert_eq!(named(""), [("door_sm".to_string(), at("door_sm.rs"))]);
        assert!(named("crate/missing").is_empty());
    }

    /// A name is an identifier when it could name a module.
    #[test]
    fn a_module_name_is_an_identifier() {
        for name in ["door_sm", "_private", "x1", "T"] {
            assert!(is_identifier(name), "{name}");
        }
        for name in ["", "_", "1x", "door_sm.include", "a-b"] {
            assert!(!is_identifier(name), "{name}");
        }
    }

    /// A declaration names its module and the file it is read from, the path
    /// written as a literal that holds it whatever characters it has.
    #[test]
    fn a_declaration_names_its_module_at_the_file_it_was_placed_at() {
        let text = module_declarations(&[
            ModuleDeclaration {
                name: "test144".to_string(),
                path: PathBuf::from("/out/sce-trees/generated/mod.rs"),
                test: false,
            },
            ModuleDeclaration {
                name: "odd".to_string(),
                path: PathBuf::from("/out/a \"quoted\" dir\\x/mod.rs"),
                test: false,
            },
        ])
        .expect("the declarations are written");
        assert_eq!(
            text,
            "// GENERATED -- DO NOT EDIT (sce-codegen-build)\n\
             #[path = \"/out/sce-trees/generated/mod.rs\"]\npub mod test144;\n\
             #[path = \"/out/a \\\"quoted\\\" dir\\\\x/mod.rs\"]\npub mod odd;\n"
        );
    }

    /// A unit's tests, `<unit>_test.rs` placed beside `<unit>.rs`, are a
    /// module of the unit's directory that only a test build compiles,
    /// declared private and `#[cfg(test)]`; a module whose name ends so with
    /// no unit beside it is a module as any other.
    #[test]
    fn a_units_tests_are_declared_for_a_test_build_beside_it() {
        let files = [
            "frame.rs",
            "frame.include.rs",
            "frame_test.rs",
            "frame_test.include.rs",
            "lone_test.rs",
            "deeper/frame_test.rs",
        ];
        let into = Path::new("/out/codecs");
        let modules = modules_in(into, files.iter().copied(), "");
        let named: Vec<(&str, bool)> = modules.iter().map(|m| (m.name.as_str(), m.test)).collect();
        assert_eq!(
            named,
            [("frame", false), ("frame_test", true), ("lone_test", false)]
        );
        let text = module_declarations(&modules).expect("the declarations are written");
        assert_eq!(
            text,
            "// GENERATED -- DO NOT EDIT (sce-codegen-build)\n\
             #[path = \"/out/codecs/frame.rs\"]\npub mod frame;\n\
             #[cfg(test)]\n#[path = \"/out/codecs/frame_test.rs\"]\nmod frame_test;\n\
             #[path = \"/out/codecs/lone_test.rs\"]\npub mod lone_test;\n"
        );
    }
}
