// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! How much stack the generator has is stated, wherever its code runs, and it
//! goes no deeper than half of it (`sce_build::stack`; docs/adr/0245, the
//! amendment of 2026-12-27).
//!
//! How deep the generator goes is decided by its frames, and a build that
//! optimises nothing makes them large, and by how deep the document it is given
//! nests. How much stack there is would be decided by the platform: the first
//! thread of a program has 1 MiB on Windows, where `sce-codegen` overflowed it
//! on its command line alone. So its work is done on threads whose size it
//! states, and three things hold that.
//!
//! - Every thread the generator starts is started with that size.
//! - Every build script that calls the library in its own process calls it on
//!   such a thread.
//! - The deepest the generator goes, measured here, is under half of it.
//!
//! What is measured is the build this runs in. The suite builds the generator
//! at level 1, where a frame is a fraction of what it is at level 0, which is
//! what every build script and a plain build have. So the suite judges level 1,
//! and holds it to the share that what level 0 took leaves of that half
//! ([`AT_LEVEL_0`]); level 0 itself is judged by the lanes that build and run a
//! generator at it, the hosted ones of Windows among them, and here by `cargo
//! test --profile dev`.
#![cfg(feature = "cli")]

mod common;

use common::generator_sources;
use sce_build::nesting::DEEPEST;
use sce_build::stack;
use sce_rust_runtime::stack_meter::on_a_measured_stack;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use syn::visit::{self, Visit};

/// The checkout, the directory the generator's own is in.
fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the generator is a directory of the checkout")
        .to_path_buf()
}

/// Set in the process the generator is measured in: its command line, as a JSON
/// array.
const PROBE: &str = "SCE_STACK_PROBE";

/// What the measured process writes before the figure.
const MARK: &str = "stack used: ";

/// The process a command of the generator is measured in: the command runs on a
/// thread whose stack is painted down to half of what the generator states. Its
/// own process, since a command sets what holds for a whole process.
#[test]
fn a_command_measured_in_a_process_of_its_own() {
    let Some(given) = std::env::var_os(PROBE) else {
        return;
    };
    let given: Vec<String> = serde_json::from_str(given.to_str().expect("the arguments are text"))
        .expect("the arguments are a JSON array");
    let arguments: Vec<OsString> = std::iter::once("sce-codegen".to_string())
        .chain(given)
        .map(OsString::from)
        .collect();
    let used = on_a_measured_stack(stack::BYTES / 2, |meter| {
        meter.measure(|| sce_build::cli::run(&arguments)).1
    });
    if used.past_the_paint {
        println!("\n{MARK}more");
    } else {
        println!("\n{MARK}{}", used.bytes);
    }
}

/// The stack `arguments` take, or `None` where they take more than half of what
/// the generator states.
fn measured(arguments: &[&str]) -> Option<usize> {
    let ran = Command::new(std::env::current_exe().expect("this test is a program"))
        .args([
            "--exact",
            "a_command_measured_in_a_process_of_its_own",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(
            PROBE,
            serde_json::to_string(arguments).expect("text is JSON"),
        )
        .output()
        .expect("this test runs itself");
    let said = String::from_utf8_lossy(&ran.stdout);
    let figure = said.lines().find_map(|line| line.strip_prefix(MARK));
    let figure = figure.unwrap_or_else(|| {
        panic!(
            "`sce-codegen {}` ended before its stack was read ({}):\n{said}\n{}",
            arguments.join(" "),
            ran.status,
            String::from_utf8_lossy(&ran.stderr)
        )
    });
    (figure != "more").then(|| figure.parse().expect("the figure is a number"))
}

/// An algorithm whose elements nest as deep as a document's may
/// ([`sce_build::nesting::DEEPEST`]), blocks within blocks, with an expression as
/// deep as one may nest in the innermost: of the forms measured at level 0, the
/// two that take the most of the stack a level, one within the other.
fn deepest_document() -> String {
    // What the blocks are within, the document and its body, and what the
    // innermost holds are levels too.
    let blocks = DEEPEST - 3;
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="deep">
  <sce:signature>
    <sce:param name="a" type="uint32"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="b" type="uint32" init="0"/>
    {open}<sce:assign target="b" expr="{parentheses}a{closed}"/>{close}
    <sce:return expr="b"/>
  </sce:body>
</scxml>"#,
        open = r#"<sce:if cond="a &gt; 1">"#.repeat(blocks),
        close = "</sce:if>".repeat(blocks),
        parentheses = "(".repeat(DEEPEST),
        closed = " % 7)".repeat(DEEPEST),
    )
}

/// The stack [`deepest_document`] takes in a generator built at level 0, from
/// what was measured of one on 2026-12-27: the command line, and each of the
/// blocks and of the parentheses within one another.
const AT_LEVEL_0: usize = 2_662_335 + (DEEPEST - 3) * 122_416 + DEEPEST * 45_600;

/// The stack it took at level 1, measured on the same day.
const AT_LEVEL_1: usize = 6_216_567;

/// The most of the stack a command may take here: half of what is stated, and
/// at another level than 0 the share of it that level 0 leaves.
fn allowed() -> usize {
    let half = stack::BYTES / 2;
    match env!("SCE_BUILD_OPT_LEVEL") {
        "0" => half,
        // Multiplied first, since the quotient of the two is no whole number.
        _ => half * AT_LEVEL_1 / AT_LEVEL_0,
    }
}

/// The command line, and the document that takes the most of the stack, take
/// less than half of what is stated, at the level this is built at and by what
/// is known of level 0. Red if `stack::BYTES` is 1 MiB, and where a frame every
/// level of a document goes through has grown past what is stated for it.
#[test]
fn the_generator_works_within_half_of_its_stack() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let document = scratch.path().join("deep.scxml");
    std::fs::write(&document, deepest_document()).expect("write the document");
    let document = document.to_str().expect("the path is text");
    for arguments in [
        ["kinds"].as_slice(),
        ["check", document, "-l", "rust"].as_slice(),
    ] {
        let used = measured(arguments);
        assert!(
            used.is_some_and(|used| used <= allowed()),
            "`sce-codegen {}` takes {used:?} bytes of stack, and at this level it may take {} of \
             the {} the generator states (sce-build/src/stack.rs). Find the frame that has \
             grown, or state more",
            arguments.join(" "),
            allowed(),
            stack::BYTES
        );
    }
}

/// The program works where its first thread has the 1 MiB that Windows gives
/// one, on a document that takes more than twice that at every level: at level 1
/// the command line alone takes a quarter of it, and says nothing. Red, by an
/// overflow of the first thread, if `cli::main` does its work where it stands.
#[test]
#[cfg(target_os = "linux")]
fn the_program_works_where_its_first_thread_has_what_windows_gives_one() {
    const GIVEN_KIB: usize = 1024;
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let document = scratch.path().join("deep.scxml");
    std::fs::write(&document, deepest_document()).expect("write the document");
    let document = document.to_str().expect("the path is text");
    let arguments = ["check", document, "-l", "rust"];
    let used = measured(&arguments).expect("the document is within what is stated");
    assert!(
        used > 2 * GIVEN_KIB * 1024,
        "the document takes {used} bytes, so a first thread of {GIVEN_KIB} KiB does not tell \
         where the work is done"
    );
    let ran = Command::new("sh")
        .args(["-c", "ulimit -s \"$1\" && shift && exec \"$@\"", "sh"])
        .arg(GIVEN_KIB.to_string())
        .arg(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(arguments)
        .output()
        .expect("sh runs");
    assert!(
        ran.status.success(),
        "sce-codegen check ends with {} where its first thread has {GIVEN_KIB} KiB:\n{}",
        ran.status,
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// Whether `attributes` say the item is there in a test build alone.
fn is_of_tests(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("test")
            || (attribute.path().is_ident("cfg")
                && attribute.meta.require_list().is_ok_and(|list| {
                    list.tokens
                        .to_string()
                        .split(|c: char| !c.is_alphanumeric() && c != '_')
                        .any(|word| word == "test")
                }))
    })
}

/// The path `expression` names, as its words.
fn words(path: &syn::Path) -> Vec<String> {
    path.segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect()
}

/// Whether the builder a thread is started with was told its size by the
/// constant that states it.
fn states_its_size(started: &syn::Expr) -> bool {
    let syn::Expr::MethodCall(call) = started else {
        return false;
    };
    let stated = call.method == "stack_size"
        && matches!(&call.args[0], syn::Expr::Path(size)
            if words(&size.path) == ["crate", "stack", "BYTES"]);
    stated || states_its_size(&call.receiver)
}

/// The lines of a source that start a thread and do not state its size.
#[derive(Default)]
struct Unstated {
    lines: Vec<usize>,
}

impl<'ast> Visit<'ast> for Unstated {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !is_of_tests(&item.attrs) {
            visit::visit_item_mod(self, item);
        }
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if !is_of_tests(&item.attrs) {
            visit::visit_item_fn(self, item);
        }
    }

    // `Command::spawn` starts a program and takes nothing; what starts a
    // thread takes what the thread does.
    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let starts = (call.method == "spawn" && !call.args.is_empty())
            || call.method == "spawn_scoped"
            || call.method == "spawn_unchecked";
        if starts && !states_its_size(&call.receiver) {
            self.lines.push(call.method.span().start().line);
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_path(&mut self, path: &'ast syn::ExprPath) {
        if words(&path.path).ends_with(&["thread".to_string(), "spawn".to_string()]) {
            self.lines
                .push(path.path.segments[0].ident.span().start().line);
        }
        visit::visit_expr_path(self, path);
    }
}

fn unstated(source: &syn::File) -> Vec<usize> {
    let mut found = Unstated::default();
    found.visit_file(source);
    found.lines
}

fn parsed(path: &Path) -> syn::File {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    syn::parse_file(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

/// Every thread the generator starts has the stack the generator states: a
/// thread started any other way has what std gives one, 2 MiB, and a document
/// is judged on it as on the first. Red if `houdini::judge` starts its workers
/// with `scope.spawn` again.
#[test]
fn every_thread_of_the_generator_is_started_with_its_stack_stated() {
    let checkout = checkout();
    let module = checkout.join("sce-build/src/stack.rs");
    let mut read = 0;
    let mut wrong = Vec::new();
    for path in generator_sources::files(&checkout) {
        // The module that states the size is where a thread is started.
        if path == module {
            read += 1;
            continue;
        }
        for line in unstated(&parsed(&path)) {
            wrong.push(format!(
                "{}:{line}",
                path.strip_prefix(&checkout).unwrap_or(&path).display()
            ));
        }
    }
    assert_eq!(read, 1, "{} is a source of the generator", module.display());
    assert!(
        wrong.is_empty(),
        "these start a thread that has the stack a platform gives it. Start it with \
         `crate::stack::spawn_scoped`, or state its size with \
         `.stack_size(crate::stack::BYTES)`:\n{}",
        wrong.join("\n")
    );
}

/// The reading above sees each form a thread is started in, and none in what is
/// not one.
#[test]
fn a_thread_whose_stack_is_not_stated_is_seen() {
    let found = |text: &str| unstated(&syn::parse_file(text).expect("the sample parses")).len();
    for (count, body) in [
        (1, "std::thread::spawn(|| work());"),
        (1, "thread::spawn(work);"),
        (1, "scope.spawn(|| work());"),
        (1, "Builder::new().name(n).spawn(work);"),
        (
            1,
            "Builder::new().stack_size(1 << 20).spawn_scoped(scope, work);",
        ),
        (
            0,
            "Builder::new().stack_size(crate::stack::BYTES).name(n).spawn(work);",
        ),
        (0, "crate::stack::spawn_scoped(scope, work);"),
        (0, "Command::new(program).spawn();"),
    ] {
        assert_eq!(found(&format!("fn f() {{ {body} }}")), count, "{body}");
    }
    assert_eq!(
        found("#[cfg(all(test, unix))] mod tests { fn f() { scope.spawn(|| work()); } }"),
        0
    );
}

/// What a build script calls of the generator, as the word after the name of one
/// of the `libraries` its package links in each path it names.
struct Calls<'names> {
    libraries: &'names BTreeSet<String>,
    words: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for Calls<'_> {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        if let [library, called, ..] = words(path).as_slice() {
            if self.libraries.contains(library) {
                self.words.insert(called.clone());
            }
        }
        visit::visit_path(self, path);
    }

    fn visit_use_path(&mut self, used: &'ast syn::UsePath) {
        fn named(tree: &syn::UseTree, into: &mut BTreeSet<String>) {
            match tree {
                syn::UseTree::Path(path) => {
                    into.insert(path.ident.to_string());
                }
                syn::UseTree::Name(name) => {
                    into.insert(name.ident.to_string());
                }
                syn::UseTree::Rename(name) => {
                    into.insert(name.ident.to_string());
                }
                syn::UseTree::Glob(_) => {
                    into.insert("*".to_string());
                }
                syn::UseTree::Group(group) => {
                    group.items.iter().for_each(|item| named(item, into));
                }
            }
        }
        if self.libraries.contains(&used.ident.to_string()) {
            named(&used.tree, &mut self.words);
        }
    }
}

/// Whether the `main` of a script does one thing: hand what it does to the
/// generator's own thread, by one of the `libraries`.
fn works_on_the_stated_stack(script: &syn::File, libraries: &BTreeSet<String>) -> bool {
    script.items.iter().any(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == "main" => {
            matches!(function.block.stmts.as_slice(),
                [syn::Stmt::Expr(syn::Expr::Call(call), _)]
                    if matches!(&*call.func, syn::Expr::Path(called)
                        if matches!(words(&called.path).as_slice(), [library, module, run]
                            if libraries.contains(library) && module == "stack" && run == "run")))
        }
        _ => false,
    })
}

fn manifest(directory: &Path) -> toml::Table {
    let path = directory.join("Cargo.toml");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
        .parse()
        .unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

/// The names a build script of the package at `member` calls the generator by:
/// each of its build dependencies that is a package under `sce-build`. Read of
/// the manifest and not listed here, since the generator is cut into packages
/// and a script links the one that has what it calls.
fn generator_libraries(checkout: &Path, member: &Path) -> BTreeSet<String> {
    let generator = checkout
        .join("sce-build")
        .canonicalize()
        .expect("the generator is a directory of the checkout");
    let manifest = manifest(member);
    let Some(dependencies) = manifest.get("build-dependencies") else {
        return BTreeSet::new();
    };
    dependencies
        .as_table()
        .expect("the build dependencies are a table")
        .iter()
        .filter(|(_, dependency)| {
            let path = dependency.get("path").and_then(toml::Value::as_str);
            path.is_some_and(|path| {
                let package = member.join(path);
                package
                    .canonicalize()
                    .unwrap_or_else(|e| panic!("find {}: {e}", package.display()))
                    .starts_with(&generator)
            })
        })
        .map(|(name, _)| name.replace('-', "_"))
        .collect()
}

/// The build script of each member of the workspace whose script links the
/// generator, with the names it calls it by.
fn linking_build_scripts(checkout: &Path) -> Vec<(PathBuf, BTreeSet<String>)> {
    manifest(checkout)["workspace"]["members"]
        .as_array()
        .expect("the workspace lists its members")
        .iter()
        .map(|member| checkout.join(member.as_str().expect("a member is a path")))
        .map(|member| {
            let libraries = generator_libraries(checkout, &member);
            (member.join("build.rs"), libraries)
        })
        .filter(|(_, libraries)| !libraries.is_empty())
        .collect()
}

/// Every build script of the tree that calls the generator in its own process
/// does so on the generator's own thread: its `main` hands over all it does, or
/// it calls `action::build_script` alone, which goes there by itself. Red if
/// the `main` of `backends/rust/world/build.rs` does its work where it stands,
/// and if a script links the generator and no call of it is seen here.
#[test]
fn every_build_script_calls_the_library_on_the_stated_stack() {
    let linking = linking_build_scripts(&checkout());
    assert!(
        !linking.is_empty(),
        "no build script of the tree links the generator"
    );
    for (path, libraries) in linking {
        let script = parsed(&path);
        let mut calls = Calls {
            libraries: &libraries,
            words: BTreeSet::new(),
        };
        calls.visit_file(&script);
        assert!(
            !calls.words.is_empty(),
            "the package of {} links {libraries:?} for its build script, and no path of the script \
             names one of them: drop the dependency, or have this test see the call",
            path.display()
        );
        assert!(
            works_on_the_stated_stack(&script, &libraries)
                || calls.words.iter().all(|word| word == "action"),
            "{} calls {:?} of {libraries:?} on the thread of its `main`, which has 1 MiB of stack \
             on Windows. Hand what it does to `stack::run` of the one it links, as the only \
             statement of `main`",
            path.display(),
            calls.words
        );
    }
}
