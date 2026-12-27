// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The Rust crates of the Bazel trial of docs/adr/0237 (step b) are written
// twice: the Cargo.toml of a package says what cargo builds, the BUILD.bazel
// beside it says what Bazel builds, and D6 holds the two equal by a test. This
// is that test. For every member of the Cargo workspace whose package declares
// a `rust_library`, `rust_binary` or `cargo_build_script`:
//
// - each target depends on what the manifest names under the features the
//   BUILD file states: a local crate by the label of its library, an external
//   one by crate_universe's name of it (`@crates//:<package>`), the library
//   on the package's build script when it has one, and a binary on its
//   library and on nothing the package does not depend on
//   (`each_bazel_target_depends_on_what_its_cargo_manifest_names`);
// - the features each target states are the ones cargo resolves for the
//   generator's build, `cargo build --bin sce-codegen --features cli -p sce-build`,
//   which every such BUILD file says it states
//   (`each_bazel_crate_states_the_features_cargo_resolves_for_the_generator`);
// - each `glob` of these BUILD files and of the root's gives a file, or says that
//   it may give none, as Bazel asks before it builds anything
//   (`each_glob_gives_a_file_or_says_that_it_may_give_none`).
//
// The external crates are written a second time as well, in cargo-bazel-lock.json:
// what crate_universe resolves of Cargo.lock, which the module commits so that a
// module that takes it resolves nothing. No hand writes it: the action
// `regen-bazel-crates` runs crate_universe's own program over the settings
// tools/bazel/crate_universe_inputs.py writes out of MODULE.bazel. Held here:
//
// - each external crate it names is one of Cargo.lock, by its version and the
//   digest of its archive (`each_crate_of_the_resolution_is_one_cargo_lock_holds`);
// - each member of the workspace is in it, with every external crate its manifest
//   names and does not make optional, at the version Cargo.lock gives that member
//   (`the_resolution_holds_what_each_member_depends_on`);
// - what the program is given is what MODULE.bazel says
//   (`the_program_is_given_the_manifests_of_the_module`), and a module that says
//   what the writer does not read is refused
//   (`a_module_whose_settings_are_not_read_is_refused`);
// - the program of the rules' release has a digest to be installed by
//   (`the_program_that_resolves_is_the_one_of_the_rules_release`).
//
// crate_universe holds the whole of it to its inputs by a digest, which the gate
// `bazel-trees` has it do.
//
// A dependency of a `[target.<cfg>]` table counts where its cfg holds on every
// platform MODULE.bazel has crate_universe resolve for, and one that holds on
// some of them only is refused, since a BUILD file states it only with
// `select()`. The manifests are read with the toml crate; the BUILD files with
// the reader of Starlark below, which takes literals, lists, `+`, the names a
// file assigns and `crate_deps`, and refuses any other form rather than guess
// what it evaluates to.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The package of the generator, and the features its build is asked for
/// (`--features cli`), whose resolution every BUILD file of the trial states.
const GENERATOR_DIR: &str = "sce-build";
const GENERATOR_FEATURES: &[&str] = &["cli"];

/// The rules that build a crate.
const LIBRARY: &str = "rust_library";
const BINARY: &str = "rust_binary";
const BUILD_SCRIPT: &str = "cargo_build_script";
const RULES: &[&str] = &[LIBRARY, BINARY, BUILD_SCRIPT];

/// The repository crate_universe makes of Cargo.lock, and the macro of it that
/// names its crates (`crate_deps` of `@crates//:defs.bzl`).
const EXTERNAL: &str = "@crates//:";
const CRATE_DEPS: &str = "crate_deps";

/// The feature cargo turns on for a dependency that does not say
/// `default-features = false`, when its package declares one.
const DEFAULT: &str = "default";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

// ── The manifests ────────────────────────────────────────────────────

/// A dependency as a manifest declares it.
#[derive(Debug, Clone)]
struct Dependency {
    /// The name the manifest gives it, which its features name it by.
    key: String,
    /// The package it is: the key, or the `package` the key renames.
    package: String,
    /// The directory of a local crate, from the root.
    path: Option<String>,
    optional: bool,
    default_features: bool,
    features: Vec<String>,
    /// The key of the `[target.<key>]` table it is declared in.
    target: Option<String>,
}

/// What this test reads of a package's Cargo.toml.
#[derive(Debug, Clone)]
struct Manifest {
    /// The package's directory from the root, and its file.
    dir: String,
    file: String,
    package: String,
    /// The name of its library, the crate a dependent links.
    library: String,
    features: BTreeMap<String, Vec<String>>,
    normal: Vec<Dependency>,
    build: Vec<Dependency>,
    has_build_script: bool,
}

impl Manifest {
    /// Whether `key` is the name of an optional dependency.
    fn is_optional(&self, key: &str) -> bool {
        self.normal
            .iter()
            .chain(&self.build)
            .any(|dependency| dependency.optional && dependency.key == key)
    }

    /// Whether `name` is the feature cargo makes of an optional dependency
    /// of that name: one no feature of the manifest names as `dep:<name>`, and
    /// that the manifest does not declare as a feature of its own.
    fn is_implicit(&self, name: &str) -> bool {
        let prefixed = format!("dep:{name}");
        self.is_optional(name)
            && !self.features.contains_key(name)
            && !self
                .features
                .values()
                .flatten()
                .any(|value| *value == prefixed)
    }

    /// Whether `name` is a feature of the package, declared or implicit.
    fn has_feature(&self, name: &str) -> bool {
        self.features.contains_key(name) || self.is_implicit(name)
    }

    /// The label a dependent links the package's library by.
    fn label(&self) -> String {
        format!("//{}:{}", self.dir, self.library)
    }
}

/// `path` from the directory `dir`, as a path from the root.
fn joined(dir: &str, path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in dir.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts
                    .pop()
                    .unwrap_or_else(|| panic!("{path} from {dir} leaves the checkout"));
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Sets on `dependency` what `spec`, a table of a manifest in `dir`, says.
fn apply(dependency: &mut Dependency, dir: &str, spec: &toml::value::Table, file: &str) {
    for (field, value) in spec {
        match field.as_str() {
            "package" => {
                dependency.package = value
                    .as_str()
                    .unwrap_or_else(|| panic!("{file}: {} names no package", dependency.key))
                    .to_string();
            }
            "path" => {
                let path = value
                    .as_str()
                    .unwrap_or_else(|| panic!("{file}: {} names no path", dependency.key));
                dependency.path = Some(joined(dir, path));
            }
            "optional" => dependency.optional = value.as_bool() == Some(true),
            "default-features" | "default_features" => {
                dependency.default_features = value.as_bool() != Some(false);
            }
            "features" => dependency.features.extend(
                value
                    .as_array()
                    .unwrap_or_else(|| {
                        panic!("{file}: the features of {} are no list", dependency.key)
                    })
                    .iter()
                    .map(|feature| {
                        feature
                            .as_str()
                            .unwrap_or_else(|| {
                                panic!("{file}: a feature of {} is no text", dependency.key)
                            })
                            .to_string()
                    }),
            ),
            _ => {}
        }
    }
}

/// The dependencies a table of a manifest declares, each with the table of the
/// workspace's `[workspace.dependencies]` it inherits applied first.
fn dependencies(
    dir: &str,
    file: &str,
    table: Option<&toml::Value>,
    target: Option<&str>,
    inherited: &toml::value::Table,
) -> Vec<Dependency> {
    let Some(table) = table else {
        return Vec::new();
    };
    let table = table
        .as_table()
        .unwrap_or_else(|| panic!("{file}: a table of dependencies is no table"));
    table
        .iter()
        .map(|(key, spec)| {
            let mut dependency = Dependency {
                key: key.clone(),
                package: key.clone(),
                path: None,
                optional: false,
                default_features: true,
                features: Vec::new(),
                target: target.map(str::to_string),
            };
            if let Some(spec) = spec.as_table() {
                if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                    let base = inherited.get(key).unwrap_or_else(|| {
                        panic!("{file}: {key} is inherited, and the workspace declares no {key}")
                    });
                    if let Some(base) = base.as_table() {
                        apply(&mut dependency, "", base, "Cargo.toml");
                    }
                }
                apply(&mut dependency, dir, spec, file);
            }
            dependency
        })
        .collect()
}

/// The manifest of the package in `dir`.
fn read_manifest(dir: &str, inherited: &toml::value::Table) -> Manifest {
    let file = format!("{dir}/Cargo.toml");
    let value: toml::Value =
        toml::from_str(&read(&file)).unwrap_or_else(|e| panic!("{file} is no TOML: {e}"));
    let package = value
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("{file} names no package"))
        .to_string();
    let library = value
        .get("lib")
        .and_then(|lib| lib.get("name"))
        .and_then(toml::Value::as_str)
        .map_or_else(|| package.replace('-', "_"), str::to_string);
    let features = value
        .get("features")
        .and_then(toml::Value::as_table)
        .map(|table| {
            table
                .iter()
                .map(|(name, values)| {
                    let values = values
                        .as_array()
                        .unwrap_or_else(|| panic!("{file}: the feature {name} is no list"))
                        .iter()
                        .map(|value| {
                            value
                                .as_str()
                                .unwrap_or_else(|| panic!("{file}: a value of {name} is no text"))
                                .to_string()
                        })
                        .collect();
                    (name.clone(), values)
                })
                .collect()
        })
        .unwrap_or_default();

    let mut normal = dependencies(dir, &file, value.get("dependencies"), None, inherited);
    let mut build = dependencies(dir, &file, value.get("build-dependencies"), None, inherited);
    if let Some(targets) = value.get("target").and_then(toml::Value::as_table) {
        for (target, tables) in targets {
            normal.extend(dependencies(
                dir,
                &file,
                tables.get("dependencies"),
                Some(target),
                inherited,
            ));
            build.extend(dependencies(
                dir,
                &file,
                tables.get("build-dependencies"),
                Some(target),
                inherited,
            ));
        }
    }

    let has_build_script = match value
        .get("package")
        .and_then(|package| package.get("build"))
    {
        Some(toml::Value::Boolean(false)) => false,
        Some(toml::Value::String(_)) => true,
        _ => repo_root().join(dir).join("build.rs").is_file(),
    };
    Manifest {
        dir: dir.to_string(),
        file,
        package,
        library,
        features,
        normal,
        build,
        has_build_script,
    }
}

/// The root manifest, and the dependencies it declares for its members to
/// inherit.
fn workspace() -> (toml::Value, toml::value::Table) {
    let workspace: toml::Value = toml::from_str(&read("Cargo.toml")).expect("Cargo.toml is TOML");
    let inherited = workspace
        .get("workspace")
        .and_then(|table| table.get("dependencies"))
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    (workspace, inherited)
}

// ── The platforms ────────────────────────────────────────────────────

/// A platform crate_universe resolves the crates for, as a `cfg` reads it.
struct Platform {
    triple: String,
    arch: String,
    vendor: String,
    env: String,
}

impl Platform {
    /// The value of `key = "..."` on this platform.
    fn value(&self, key: &str, cfg: &str) -> String {
        match key {
            "target_os" => "linux".to_string(),
            "target_family" => "unix".to_string(),
            "target_arch" => self.arch.clone(),
            "target_vendor" => self.vendor.clone(),
            "target_env" => self.env.clone(),
            "target_endian" => "little".to_string(),
            "target_pointer_width" => "64".to_string(),
            _ => panic!("{cfg}: {key} is no key this test reads"),
        }
    }

    /// Whether the name `key` is set on this platform. rustc sets `unix` for a
    /// Linux target and no other name a manifest reads, but `debug_assertions`,
    /// which a profile sets and not a platform; a name only a flag sets (the
    /// workspace's `loom`, `kani` and `verus_only`, which their tools give) is
    /// unset in a build.
    fn is_set(&self, key: &str, cfg: &str) -> bool {
        assert_ne!(
            key, "debug_assertions",
            "{cfg}: a profile sets {key}, so no platform decides it"
        );
        key == "unix"
    }
}

/// The platforms MODULE.bazel has crate_universe resolve for
/// (`supported_platform_triples`).
fn platforms() -> Vec<Platform> {
    let module = read("MODULE.bazel");
    let start = module
        .find("supported_platform_triples = [")
        .expect("MODULE.bazel names the platforms crate_universe resolves for");
    let list = &module[start..];
    let list = &list[..list.find(']').expect("the platforms are closed")];
    let quoted = regex::Regex::new(r#""([^"]+)""#).expect("a pattern");
    let platforms: Vec<Platform> = quoted
        .captures_iter(list)
        .map(|found| {
            let triple = found[1].to_string();
            let parts: Vec<&str> = triple.split('-').collect();
            let (arch, vendor, env) = match parts.as_slice() {
                [arch, vendor, "linux", env] => (arch.to_string(), vendor.to_string(), env.to_string()),
                _ => panic!(
                    "MODULE.bazel names {triple}, which this test reads only as <arch>-<vendor>-linux-<env>"
                ),
            };
            assert!(
                matches!(arch.as_str(), "x86_64" | "aarch64"),
                "MODULE.bazel names {triple}, whose pointer width this test does not know"
            );
            Platform {
                triple,
                arch,
                vendor,
                env,
            }
        })
        .collect();
    assert!(!platforms.is_empty(), "MODULE.bazel names no platform");
    platforms
}

/// The tokens of a `cfg(...)` predicate: names, quoted values (kept with
/// their opening quote) and the marks `(`, `)`, `,` and `=`.
fn cfg_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if "(),=".contains(c) {
            tokens.push(c.to_string());
            chars.next();
        } else if c == '"' {
            chars.next();
            let mut value = String::from('"');
            for c in chars.by_ref() {
                if c == '"' {
                    break;
                }
                value.push(c);
            }
            tokens.push(value);
        } else {
            let mut name = String::new();
            while let Some(&c) = chars.peek() {
                if !(c.is_alphanumeric() || c == '_') {
                    break;
                }
                name.push(c);
                chars.next();
            }
            assert!(
                !name.is_empty(),
                "cfg({text}): {c} is no part of a predicate"
            );
            tokens.push(name);
        }
    }
    tokens
}

/// The value of the predicate that starts at `at` on `on`.
fn cfg_value(tokens: &[String], at: &mut usize, on: &Platform, cfg: &str) -> bool {
    let token = |at: usize| tokens.get(at).map(String::as_str);
    let name = token(*at).unwrap_or_else(|| panic!("{cfg} ends inside a predicate"));
    *at += 1;
    match name {
        "all" | "any" | "not" => {
            assert_eq!(token(*at), Some("("), "{cfg}: {name} is not followed by (");
            *at += 1;
            let mut values = Vec::new();
            while token(*at) != Some(")") {
                values.push(cfg_value(tokens, at, on, cfg));
                if token(*at) == Some(",") {
                    *at += 1;
                }
            }
            *at += 1;
            match name {
                "all" => values.iter().all(|value| *value),
                "any" => values.iter().any(|value| *value),
                _ => {
                    assert_eq!(values.len(), 1, "{cfg}: not() takes one predicate");
                    !values[0]
                }
            }
        }
        key if token(*at) == Some("=") => {
            *at += 1;
            let value = token(*at)
                .and_then(|value| value.strip_prefix('"'))
                .unwrap_or_else(|| panic!("{cfg}: {key} = is not followed by a value"));
            *at += 1;
            on.value(key, cfg) == value
        }
        key => on.is_set(key, cfg),
    }
}

/// Whether a `[target.<target>]` table applies on `on`.
fn applies(target: &str, on: &Platform) -> bool {
    match target
        .strip_prefix("cfg(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        Some(predicate) => {
            let tokens = cfg_tokens(predicate);
            let mut at = 0;
            let value = cfg_value(&tokens, &mut at, on, target);
            assert_eq!(at, tokens.len(), "{target}: more follows the predicate");
            value
        }
        None => target == on.triple,
    }
}

/// Whether `dependency` is one on every platform (`Some(true)`), on none
/// (`Some(false)`), or on some of them only (`None`).
fn on_every_platform(dependency: &Dependency, platforms: &[Platform]) -> Option<bool> {
    let Some(target) = &dependency.target else {
        return Some(true);
    };
    let holds: BTreeSet<bool> = platforms.iter().map(|on| applies(target, on)).collect();
    match holds.len() {
        1 => holds.first().copied(),
        _ => None,
    }
}

// ── The BUILD files ──────────────────────────────────────────────────

/// A token of Starlark: a string, a name or number, or any other character.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Text(String),
    Word(String),
    Mark(char),
}

fn starlark_tokens(text: &str, file: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        if c.is_whitespace() {
            at += 1;
        } else if c == '#' {
            while chars.get(at).is_some_and(|&c| c != '\n') {
                at += 1;
            }
        } else if c == '"' || c == '\'' {
            let tripled = |at: usize| chars.get(at) == Some(&c) && chars.get(at + 1) == Some(&c);
            let triple = tripled(at + 1);
            let quotes = if triple { 3 } else { 1 };
            at += quotes;
            let mut value = String::new();
            loop {
                let next = *chars
                    .get(at)
                    .unwrap_or_else(|| panic!("{file}: a string is not closed"));
                if next == '\\' {
                    value.extend(chars.get(at + 1));
                    at += 2;
                } else if next == c && (!triple || tripled(at + 1)) {
                    at += quotes;
                    break;
                } else {
                    assert!(
                        triple || next != '\n',
                        "{file}: a string runs past its line"
                    );
                    value.push(next);
                    at += 1;
                }
            }
            tokens.push(Token::Text(value));
        } else if c.is_alphanumeric() || c == '_' {
            let start = at;
            while chars
                .get(at)
                .is_some_and(|&c| c.is_alphanumeric() || c == '_')
            {
                at += 1;
            }
            tokens.push(Token::Word(chars[start..at].iter().collect()));
        } else {
            tokens.push(Token::Mark(c));
            at += 1;
        }
    }
    tokens
}

/// An expression of a BUILD file, of the forms this test reads.
#[derive(Debug, Clone)]
enum Expr {
    Text(String),
    Name(String),
    List(Vec<Expr>),
    /// A dict, whose entries no attribute this test reads may hold.
    Dict,
    Call(Call),
    Sum(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone)]
struct Call {
    function: String,
    arguments: Vec<Expr>,
    keywords: Vec<(String, Expr)>,
}

/// What a finding says an expression is.
fn describe(expr: &Expr) -> String {
    match expr {
        Expr::Text(text) => format!("\"{text}\""),
        Expr::Name(name) => name.clone(),
        Expr::List(_) => "a list".to_string(),
        Expr::Dict => "a dict".to_string(),
        Expr::Call(call) => format!("{}(...)", call.function),
        Expr::Sum(left, right) => format!("{} + {}", describe(left), describe(right)),
    }
}

struct Reader<'a> {
    tokens: Vec<Token>,
    at: usize,
    file: &'a str,
}

impl Reader<'_> {
    fn peek(&self, ahead: usize) -> Option<&Token> {
        self.tokens.get(self.at + ahead)
    }

    fn next(&mut self) -> Token {
        let token = self
            .tokens
            .get(self.at)
            .cloned()
            .unwrap_or_else(|| panic!("{}: ends inside an expression", self.file));
        self.at += 1;
        token
    }

    fn eat(&mut self, mark: char) -> bool {
        let found = self.peek(0) == Some(&Token::Mark(mark));
        if found {
            self.at += 1;
        }
        found
    }

    fn expect(&mut self, mark: char) {
        assert!(
            self.eat(mark),
            "{}: expected {mark}, found {:?}",
            self.file,
            self.peek(0)
        );
    }

    /// The keyword `name =` that starts here, if one does.
    fn keyword(&self) -> Option<String> {
        match (self.peek(0), self.peek(1)) {
            (Some(Token::Word(name)), Some(Token::Mark('='))) => Some(name.clone()),
            _ => None,
        }
    }

    fn expression(&mut self) -> Expr {
        let mut expr = self.primary();
        while self.eat('+') {
            expr = Expr::Sum(Box::new(expr), Box::new(self.primary()));
        }
        expr
    }

    fn primary(&mut self) -> Expr {
        match self.next() {
            Token::Text(text) => Expr::Text(text),
            Token::Word(word) => {
                if self.eat('(') {
                    Expr::Call(self.call(word))
                } else {
                    Expr::Name(word)
                }
            }
            Token::Mark('[') => {
                let mut items = Vec::new();
                while !self.eat(']') {
                    items.push(self.expression());
                    if !self.eat(',') {
                        self.expect(']');
                        break;
                    }
                }
                Expr::List(items)
            }
            Token::Mark('{') => {
                while !self.eat('}') {
                    self.expression();
                    self.expect(':');
                    self.expression();
                    if !self.eat(',') {
                        self.expect('}');
                        break;
                    }
                }
                Expr::Dict
            }
            Token::Mark('(') => {
                let inner = self.expression();
                self.expect(')');
                inner
            }
            other => panic!(
                "{}: {other:?} begins no expression this test reads",
                self.file
            ),
        }
    }

    fn call(&mut self, function: String) -> Call {
        let mut call = Call {
            function,
            arguments: Vec::new(),
            keywords: Vec::new(),
        };
        while !self.eat(')') {
            match self.keyword() {
                Some(name) => {
                    self.at += 2;
                    let value = self.expression();
                    call.keywords.push((name, value));
                }
                None => {
                    let value = self.expression();
                    call.arguments.push(value);
                }
            }
            if !self.eat(',') {
                self.expect(')');
                break;
            }
        }
        call
    }
}

/// The names a BUILD file assigns at its top, and the calls it makes there.
fn statements(text: &str, file: &str) -> (BTreeMap<String, Expr>, Vec<Call>) {
    let mut reader = Reader {
        tokens: starlark_tokens(text, file),
        at: 0,
        file,
    };
    let mut names = BTreeMap::new();
    let mut calls = Vec::new();
    while reader.peek(0).is_some() {
        if let Some(name) = reader.keyword() {
            reader.at += 2;
            let value = reader.expression();
            names.insert(name, value);
        } else {
            match reader.expression() {
                Expr::Call(call) => calls.push(call),
                other => panic!(
                    "{file}: {} is a statement that is no call",
                    describe(&other)
                ),
            }
        }
    }
    (names, calls)
}

/// The expression `name` is assigned in a file.
fn named<'a>(names: &'a BTreeMap<String, Expr>, name: &str, file: &str) -> &'a Expr {
    names
        .get(name)
        .unwrap_or_else(|| panic!("{file} assigns no {name}"))
}

/// The strings a list expression evaluates to.
fn texts(expr: &Expr, names: &BTreeMap<String, Expr>, file: &str) -> Vec<String> {
    match expr {
        Expr::Text(text) => vec![text.clone()],
        Expr::List(items) => items
            .iter()
            .flat_map(|item| texts(item, names, file))
            .collect(),
        Expr::Sum(left, right) => {
            let mut all = texts(left, names, file);
            all.extend(texts(right, names, file));
            all
        }
        Expr::Name(name) => texts(named(names, name, file), names, file),
        other => panic!(
            "{file}: {} is no list of strings this test reads",
            describe(other)
        ),
    }
}

/// A label written in the package `package` as it reads from anywhere.
fn label(text: &str, package: &str, file: &str) -> String {
    if let Some(name) = text.strip_prefix(':') {
        format!("//{package}:{name}")
    } else if text.starts_with('@') || text.contains(':') {
        text.to_string()
    } else if let Some(path) = text.strip_prefix("//") {
        let last = path.rsplit('/').next().unwrap_or(path);
        format!("{text}:{last}")
    } else {
        panic!("{file}: {text} is no label this test reads")
    }
}

/// The labels a `deps` expression evaluates to, an external crate's as
/// `@crates//:<package>`.
fn labels(expr: &Expr, names: &BTreeMap<String, Expr>, package: &str, file: &str) -> Vec<String> {
    match expr {
        Expr::Text(text) => vec![label(text, package, file)],
        Expr::List(items) => items
            .iter()
            .flat_map(|item| labels(item, names, package, file))
            .collect(),
        Expr::Sum(left, right) => {
            let mut all = labels(left, names, package, file);
            all.extend(labels(right, names, package, file));
            all
        }
        Expr::Name(name) => labels(named(names, name, file), names, package, file),
        Expr::Call(call)
            if call.function == CRATE_DEPS
                && call.keywords.is_empty()
                && call.arguments.len() == 1 =>
        {
            texts(&call.arguments[0], names, file)
                .into_iter()
                .map(|name| format!("{EXTERNAL}{name}"))
                .collect()
        }
        other => panic!(
            "{file}: the deps {} are of a form this test does not read",
            describe(other)
        ),
    }
}

/// A target of a rule that builds a crate.
#[derive(Debug)]
struct Target {
    rule: String,
    name: String,
    deps: BTreeSet<String>,
    features: BTreeSet<String>,
}

impl Target {
    fn label(&self, package: &str) -> String {
        format!("//{package}:{}", self.name)
    }
}

/// The value a call gives the keyword `key`.
fn keyword<'a>(call: &'a Call, key: &str) -> Option<&'a Expr> {
    call.keywords
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

/// The targets of `package`'s BUILD file that build a crate.
fn targets(package: &str) -> Vec<Target> {
    let file = format!("{package}/BUILD.bazel");
    let (names, calls) = statements(&read(&file), &file);
    calls
        .into_iter()
        .filter(|call| RULES.contains(&call.function.as_str()))
        .map(|call| {
            let name = match keyword(&call, "name") {
                Some(Expr::Text(name)) => name.clone(),
                _ => panic!("{file}: a {} names itself by no string", call.function),
            };
            let deps: Vec<String> = keyword(&call, "deps")
                .map(|deps| labels(deps, &names, package, &file))
                .unwrap_or_default();
            let unique: BTreeSet<String> = deps.iter().cloned().collect();
            assert_eq!(
                unique.len(),
                deps.len(),
                "{file}: {name} names a dependency twice"
            );
            Target {
                rule: call.function.clone(),
                name,
                deps: unique,
                features: keyword(&call, "crate_features")
                    .map(|features| texts(features, &names, &file))
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
            }
        })
        .collect()
}

// ── The files a `glob` gives ─────────────────────────────────────────

/// Every `glob` the BUILD file `file` calls, wherever in it the call stands.
fn globs(text: &str, file: &str) -> Vec<Call> {
    let tokens = starlark_tokens(text, file);
    let called = [Token::Word("glob".to_string()), Token::Mark('(')];
    tokens
        .windows(called.len())
        .enumerate()
        .filter(|(_, found)| **found == called)
        .map(|(at, _)| {
            let mut reader = Reader {
                tokens: tokens[at + called.len()..].to_vec(),
                at: 0,
                file,
            };
            reader.call("glob".to_string())
        })
        .collect()
}

/// The strings a `glob` is given at the place `at` or by the keyword `key`.
fn patterns(
    call: &Call,
    at: usize,
    key: &str,
    names: &BTreeMap<String, Expr>,
    file: &str,
) -> Vec<String> {
    call.arguments
        .get(at)
        .or_else(|| keyword(call, key))
        .map(|value| texts(value, names, file))
        .unwrap_or_default()
}

/// Whether the one component `name` of a path matches `pattern`, in which `*`
/// stands for any run of characters.
fn component_matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, rest)) => name.strip_prefix(head).is_some_and(|tail| {
            (0..=tail.len())
                .filter(|&at| tail.is_char_boundary(at))
                .any(|at| component_matches(rest, &tail[at..]))
        }),
    }
}

/// Whether a path matches a pattern component by component, where `**` stands
/// for any number of components, none among them.
fn path_matches(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skipped| path_matches(rest, &path[skipped..])),
        Some((first, rest)) => path.split_first().is_some_and(|(name, below)| {
            component_matches(first, name) && path_matches(rest, below)
        }),
    }
}

fn components(path: &str) -> Vec<&str> {
    path.split('/').collect()
}

/// The files below `dir`, by their paths from the package that begins with
/// `above`: those of a package below it are that package's and no `glob`'s of this.
fn files_below(dir: &Path, above: &str, files: &mut Vec<String>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_else(|| panic!("{} has a name of text", path.display()));
        let relative = format!("{above}{name}");
        if !path.is_dir() {
            files.push(relative);
        } else if !path.join("BUILD.bazel").is_file() {
            files_below(&path, &format!("{relative}/"), files);
        }
    }
}

/// The files of the package in `package` that `pattern` matches, looked for below
/// the directories the pattern names outright.
fn files_matching(package: &Path, pattern: &str) -> Vec<String> {
    let parts = components(pattern);
    let mut dir = package.to_path_buf();
    let mut above = String::new();
    for part in parts[..parts.len() - 1]
        .iter()
        .take_while(|part| !part.contains('*'))
    {
        dir.push(part);
        if !dir.is_dir() || dir.join("BUILD.bazel").is_file() {
            return Vec::new();
        }
        above.push_str(part);
        above.push('/');
    }
    let mut files = Vec::new();
    files_below(&dir, &above, &mut files);
    files.retain(|file| path_matches(&parts, &components(file)));
    files
}

/// What Bazel refuses of the `glob`s of the BUILD file `file`, whose text is `text`
/// and whose package is in `package`: a pattern that matches no file, and a `glob`
/// that excludes each file it matches, unless the call allows that.
fn empty_globs(package: &Path, text: &str, file: &str) -> Vec<String> {
    let (names, _) = statements(text, file);
    let mut findings = Vec::new();
    for call in globs(text, file) {
        if matches!(keyword(&call, "allow_empty"), Some(Expr::Name(value)) if value == "True") {
            continue;
        }
        let included = patterns(&call, 0, "include", &names, file);
        let excluded = patterns(&call, 1, "exclude", &names, file);
        let mut given = 0usize;
        let mut matched = 0usize;
        for pattern in &included {
            let files = files_matching(package, pattern);
            if files.is_empty() {
                findings.push(format!("{file}: the pattern {pattern} matches no file"));
            }
            matched += files.len();
            given += files
                .iter()
                .filter(|path| {
                    !excluded
                        .iter()
                        .any(|pattern| path_matches(&components(pattern), &components(path)))
                })
                .count();
        }
        if given == 0 && matched > 0 {
            findings.push(format!(
                "{file}: the glob of {included:?} excludes every file it matches"
            ));
        }
    }
    findings
}

/// Every member of the Cargo workspace whose package declares a target that
/// builds a crate: its manifest and those targets.
fn bazel_crates(
    workspace: &toml::Value,
    inherited: &toml::value::Table,
) -> Vec<(Manifest, Vec<Target>)> {
    let root = repo_root();
    let members = workspace
        .get("workspace")
        .and_then(|table| table.get("members"))
        .and_then(toml::Value::as_array)
        .expect("the workspace lists its members");
    let crates: Vec<(Manifest, Vec<Target>)> = members
        .iter()
        .map(|member| member.as_str().expect("a member is a path"))
        .filter(|dir| root.join(dir).join("BUILD.bazel").is_file())
        .map(|dir| (read_manifest(dir, inherited), targets(dir)))
        .filter(|(_, targets)| !targets.is_empty())
        .collect();
    assert!(
        crates
            .iter()
            .any(|(manifest, _)| manifest.dir == GENERATOR_DIR),
        "no BUILD.bazel of a workspace member builds {GENERATOR_DIR}, which the trial builds"
    );
    crates
}

/// Whether the package in `dir` has a BUILD file that declares a library
/// named `name`.
fn declares_library(dir: &str, name: &str) -> bool {
    repo_root().join(dir).join("BUILD.bazel").is_file()
        && targets(dir)
            .iter()
            .any(|target| target.rule == LIBRARY && target.name == name)
}

// ── The features cargo resolves ──────────────────────────────────────

/// The optional dependencies `features` turn on in `manifest`: one whose
/// implicit feature is among them, or one a feature among them names as
/// `dep:<key>` or `<key>/<feature>` (not `<key>?/<feature>`, which turns on
/// nothing).
fn optional_on(manifest: &Manifest, features: &BTreeSet<String>) -> BTreeSet<String> {
    let mut on = BTreeSet::new();
    for feature in features {
        if manifest.is_implicit(feature) {
            on.insert(feature.clone());
        }
        for value in manifest.features.get(feature).into_iter().flatten() {
            if let Some(key) = value.strip_prefix("dep:") {
                on.insert(key.to_string());
            } else if let Some((key, _)) = value.split_once('/') {
                if !key.ends_with('?') && manifest.is_optional(key) {
                    on.insert(key.to_string());
                }
            }
        }
    }
    on
}

/// The dependencies of `declared` a build of `manifest` with `features` takes
/// on every platform, and a finding for each one it takes on some only.
fn taken<'a>(
    manifest: &Manifest,
    declared: &'a [Dependency],
    features: &BTreeSet<String>,
    platforms: &[Platform],
    findings: &mut Vec<String>,
) -> Vec<&'a Dependency> {
    let on = optional_on(manifest, features);
    declared
        .iter()
        .filter(|dependency| !dependency.optional || on.contains(&dependency.key))
        .filter(
            |dependency| match on_every_platform(dependency, platforms) {
                Some(taken) => taken,
                None => {
                    findings.push(format!(
                        "{}: {} is a dependency on some of crate_universe's platforms only ({}), \
                     which a BUILD file states only with select()",
                        manifest.file,
                        dependency.key,
                        dependency.target.as_deref().unwrap_or_default()
                    ));
                    false
                }
            },
        )
        .collect()
}

/// Adds `wanted` to the features of `manifest`'s package, which has to declare
/// it; whether it was not there before.
fn ask(manifest: &Manifest, features: &mut BTreeSet<String>, wanted: &str) -> bool {
    assert!(
        manifest.has_feature(wanted),
        "{} is asked for the feature {wanted}, which it does not declare",
        manifest.file
    );
    features.insert(wanted.to_string())
}

/// The features cargo resolves for each local crate of the generator's build:
/// the crates its normal dependencies reach from `GENERATOR_DIR` asked for
/// `GENERATOR_FEATURES`, each with every feature one of them asks of it, the
/// features those name, and `default` where a dependency on it keeps the
/// defaults. Resolver 2 unifies these for a build's normal dependencies, and
/// build and dev dependencies ask nothing of a local crate the generator links.
fn resolve_features(
    inherited: &toml::value::Table,
    platforms: &[Platform],
) -> BTreeMap<String, BTreeSet<String>> {
    let mut manifests: BTreeMap<String, Manifest> = BTreeMap::new();
    let mut pending = vec![GENERATOR_DIR.to_string()];
    while let Some(dir) = pending.pop() {
        if manifests.contains_key(&dir) {
            continue;
        }
        let loaded = read_manifest(&dir, inherited);
        pending.extend(
            loaded
                .normal
                .iter()
                .filter_map(|dependency| dependency.path.clone()),
        );
        manifests.insert(dir, loaded);
    }

    let generator = &manifests[GENERATOR_DIR];
    let mut features: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let root = features.entry(GENERATOR_DIR.to_string()).or_default();
    for wanted in GENERATOR_FEATURES {
        ask(generator, root, wanted);
    }
    if generator.features.contains_key(DEFAULT) {
        root.insert(DEFAULT.to_string());
    }

    // A dependency on some platforms only is taken on none here; the test of
    // the dependencies reports it.
    let mut split = Vec::new();
    loop {
        let before = features.clone();
        for dir in before.keys() {
            let manifest = &manifests[dir];
            let mut own = features[dir].clone();
            let mut of_dependency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            let mut grown = true;
            while grown {
                grown = false;
                for feature in own.clone() {
                    for value in manifest.features.get(&feature).into_iter().flatten() {
                        if value.starts_with("dep:") {
                            continue;
                        }
                        match value.split_once('/') {
                            Some((key, wanted)) => {
                                let key = key.strip_suffix('?').unwrap_or(key);
                                if !value.contains("?/") && manifest.is_implicit(key) {
                                    grown |= own.insert(key.to_string());
                                }
                                of_dependency
                                    .entry(key.to_string())
                                    .or_default()
                                    .insert(wanted.to_string());
                            }
                            None => grown |= ask(manifest, &mut own, value),
                        }
                    }
                }
            }
            let dependencies = taken(manifest, &manifest.normal, &own, platforms, &mut split);
            for dependency in dependencies {
                let Some(path) = &dependency.path else {
                    continue;
                };
                let target = &manifests[path];
                let entry = features.entry(path.clone()).or_default();
                for wanted in dependency
                    .features
                    .iter()
                    .chain(of_dependency.get(&dependency.key).into_iter().flatten())
                {
                    ask(target, entry, wanted);
                }
                if dependency.default_features && target.features.contains_key(DEFAULT) {
                    entry.insert(DEFAULT.to_string());
                }
            }
            features.insert(dir.clone(), own);
        }
        if features == before {
            break;
        }
    }
    features
}

// ── The tests ────────────────────────────────────────────────────────

/// What `given` lacks of `expected` and holds beyond it, as findings about
/// `shown`.
fn compare(
    shown: &str,
    what: &str,
    expected: &BTreeSet<String>,
    given: &BTreeSet<String>,
    findings: &mut Vec<String>,
) {
    for missing in expected.difference(given) {
        findings.push(format!("{shown}: lacks the {what} {missing}"));
    }
    for extra in given.difference(expected) {
        findings.push(format!(
            "{shown}: has the {what} {extra}, which cargo does not"
        ));
    }
}

#[test]
fn each_bazel_target_depends_on_what_its_cargo_manifest_names() {
    let (workspace, inherited) = workspace();
    let platforms = platforms();
    let crates = bazel_crates(&workspace, &inherited);
    let mut findings = Vec::new();
    for (manifest, targets) in &crates {
        let package = manifest.dir.as_str();
        let scripts: BTreeSet<String> = targets
            .iter()
            .filter(|target| target.rule == BUILD_SCRIPT)
            .map(|target| target.label(package))
            .collect();
        if manifest.has_build_script == scripts.is_empty() {
            findings.push(format!(
                "{package}/BUILD.bazel: declares {} cargo_build_script for a package {} build script",
                scripts.len(),
                if manifest.has_build_script { "with a" } else { "with no" }
            ));
        }
        let libraries: Vec<&Target> = targets
            .iter()
            .filter(|target| target.rule == LIBRARY)
            .collect();
        if libraries
            .iter()
            .any(|library| library.name != manifest.library)
        {
            findings.push(format!(
                "{package}/BUILD.bazel: a rust_library is not named {}, the crate {} names its library",
                manifest.library, manifest.file
            ));
        }

        for target in targets {
            let shown = format!(
                "{} ({}, the package {})",
                target.label(package),
                target.rule,
                manifest.package
            );
            let declared = if target.rule == BUILD_SCRIPT {
                &manifest.build
            } else {
                &manifest.normal
            };
            let mut expected = BTreeSet::new();
            for dependency in taken(
                manifest,
                declared,
                &target.features,
                &platforms,
                &mut findings,
            ) {
                match &dependency.path {
                    Some(dir) => {
                        let local = read_manifest(dir, &inherited);
                        if !declares_library(dir, &local.library) {
                            findings.push(format!(
                                "{shown}: depends on {}, and {dir}/BUILD.bazel declares no rust_library {}",
                                local.package, local.library
                            ));
                        }
                        expected.insert(local.label());
                    }
                    None => {
                        expected.insert(format!("{EXTERNAL}{}", dependency.package));
                    }
                }
            }
            match target.rule.as_str() {
                LIBRARY => {
                    expected.extend(scripts.iter().cloned());
                    compare(&shown, "dependency", &expected, &target.deps, &mut findings);
                }
                BINARY => {
                    // A binary of a package may use what the package depends
                    // on, and needs no more than its library.
                    let library = manifest.label();
                    if !target.deps.contains(&library) {
                        findings.push(format!("{shown}: lacks its library {library}"));
                    }
                    expected.insert(library);
                    for extra in target.deps.difference(&expected) {
                        findings.push(format!(
                            "{shown}: has the dependency {extra}, which the package does not"
                        ));
                    }
                }
                _ => compare(&shown, "dependency", &expected, &target.deps, &mut findings),
            }
        }
    }
    findings.sort();
    findings.dedup();
    assert!(
        findings.is_empty(),
        "the Bazel targets of the Cargo packages do not depend on what the manifests name \
         ({} finding(s)):\n{}",
        findings.len(),
        findings.join("\n")
    );
}

#[test]
fn each_bazel_crate_states_the_features_cargo_resolves_for_the_generator() {
    let (workspace, inherited) = workspace();
    let platforms = platforms();
    let resolved = resolve_features(&inherited, &platforms);
    let crates = bazel_crates(&workspace, &inherited);
    let mut findings = Vec::new();
    for (manifest, targets) in &crates {
        let Some(expected) = resolved.get(&manifest.dir) else {
            findings.push(format!(
                "{}/BUILD.bazel: builds {}, which the generator's build does not",
                manifest.dir, manifest.package
            ));
            continue;
        };
        for target in targets {
            let shown = format!(
                "{} ({}, the package {})",
                target.label(&manifest.dir),
                target.rule,
                manifest.package
            );
            compare(&shown, "feature", expected, &target.features, &mut findings);
        }
    }
    for dir in resolved.keys() {
        if !crates.iter().any(|(manifest, _)| manifest.dir == *dir) {
            findings.push(format!(
                "{dir}: the generator's build compiles it, and no BUILD.bazel beside its manifest builds it"
            ));
        }
    }
    assert!(
        findings.is_empty(),
        "the Bazel targets do not state the features cargo resolves for \
         `cargo build --bin sce-codegen --features cli -p sce-build` ({} finding(s)):\n{}",
        findings.len(),
        findings.join("\n")
    );
}

/// Bazel refuses a package one of whose `glob`s gives no file, and with it every
/// target that rests on it. The last file such a `glob` gave can leave the package
/// in a change that touches no BUILD file.
#[test]
fn each_glob_gives_a_file_or_says_that_it_may_give_none() {
    let root = repo_root();
    let (workspace, inherited) = workspace();
    let packages: Vec<String> = std::iter::once(String::new())
        .chain(
            bazel_crates(&workspace, &inherited)
                .into_iter()
                .map(|(manifest, _)| format!("{}/", manifest.dir)),
        )
        .collect();
    let mut read_calls = 0usize;
    let mut findings = Vec::new();
    for package in &packages {
        let file = format!("{package}BUILD.bazel");
        let text = read(&file);
        read_calls += globs(&text, &file).len();
        findings.extend(empty_globs(&root.join(package), &text, &file));
    }
    assert!(
        read_calls > packages.len(),
        "read {read_calls} glob(s) in {} BUILD files: the reader finds no call",
        packages.len()
    );
    assert!(
        findings.is_empty(),
        "Bazel builds nothing of a package with such a glob ({} finding(s)):\n{}",
        findings.len(),
        findings.join("\n")
    );
}

// ── The resolution of the external crates ────────────────────────────

/// What crate_universe resolves of Cargo.lock, by the path the module commits it
/// at, and how it is written.
const RESOLUTION: &str = "cargo-bazel-lock.json";
const WRITES_THE_RESOLUTION: &str = "bx --action regen-bazel-crates";

/// What writes the settings the program that resolves is given, and what installs
/// that program.
const SETTINGS_WRITER: &str = "tools/bazel/crate_universe_inputs.py";
const PROGRAM_INSTALLER: &str = "scripts/install_cargo_bazel.sh";

/// A package by its name and version.
type Id = (String, String);

/// What the resolution says of the crates.
struct Resolution {
    /// The packages of the workspace.
    members: BTreeSet<Id>,
    /// The packages of the registry, each with the digest of its archive.
    external: BTreeMap<Id, String>,
}

/// Reads the resolution `text`.
fn read_resolution(text: &str) -> Resolution {
    let value: serde_json::Value =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{RESOLUTION} is no JSON: {e}"));
    let crates = value["crates"]
        .as_object()
        .unwrap_or_else(|| panic!("{RESOLUTION} lists no crates"));
    let mut resolution = Resolution {
        members: BTreeSet::new(),
        external: BTreeMap::new(),
    };
    for (shown, entry) in crates {
        let said = |key: &str| {
            entry[key]
                .as_str()
                .unwrap_or_else(|| panic!("{RESOLUTION}: {shown} says no {key}"))
                .to_string()
        };
        let id = (said("name"), said("version"));
        if entry["repository"].is_null() {
            resolution.members.insert(id);
        } else {
            let digest = entry["repository"]["Http"]["sha256"]
                .as_str()
                .unwrap_or_else(|| {
                    panic!("{RESOLUTION}: {shown} is no archive of a registry with a digest")
                });
            resolution.external.insert(id, digest.to_string());
        }
    }
    resolution
}

/// A package of Cargo.lock.
struct Locked {
    id: Id,
    /// The digest of its archive, none for a package of the workspace.
    checksum: Option<String>,
    /// The packages it links, as Cargo.lock writes them: a name, with a version
    /// where the lock holds several of that name.
    links: Vec<String>,
}

fn cargo_lock() -> Vec<Locked> {
    let lock: toml::Value = toml::from_str(&read("Cargo.lock")).expect("Cargo.lock is TOML");
    let packages = lock["package"].as_array().expect("Cargo.lock has packages");
    packages
        .iter()
        .map(|package| {
            let text = |key: &str| {
                package
                    .get(key)
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
            };
            let name = text("name").expect("a package of Cargo.lock has a name");
            let version = text("version").expect("a package of Cargo.lock has a version");
            Locked {
                id: (name, version),
                checksum: text("checksum"),
                links: package
                    .get("dependencies")
                    .and_then(toml::Value::as_array)
                    .map(|links| {
                        links
                            .iter()
                            .map(|link| link.as_str().expect("a dependency is text").to_string())
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        })
        .collect()
}

/// The external crates of `resolution` that Cargo.lock does not hold as it says.
fn not_in_the_lock(resolution: &Resolution, lock: &[Locked]) -> Vec<String> {
    let held: BTreeMap<&Id, Option<&String>> = lock
        .iter()
        .map(|package| (&package.id, package.checksum.as_ref()))
        .collect();
    resolution
        .external
        .iter()
        .filter_map(|(id, digest)| {
            let (name, version) = id;
            match held.get(id) {
                None => Some(format!("{name} {version} is no package of Cargo.lock")),
                Some(checksum) if *checksum != Some(digest) => Some(format!(
                    "{name} {version} is the archive {digest}, and Cargo.lock's is {checksum:?}"
                )),
                Some(_) => None,
            }
        })
        .collect()
}

/// The packages of the registry the manifest in `dir` names, in any of its
/// tables and for any target, and does not make optional.
fn named_outright(dir: &str, inherited: &toml::value::Table) -> BTreeSet<String> {
    let file = format!("{dir}/Cargo.toml");
    let value: toml::Value =
        toml::from_str(&read(&file)).unwrap_or_else(|e| panic!("{file} is no TOML: {e}"));
    let mut tables = vec![&value];
    tables.extend(
        value
            .get("target")
            .and_then(toml::Value::as_table)
            .into_iter()
            .flat_map(|targets| targets.values()),
    );
    tables
        .into_iter()
        .flat_map(|table| {
            ["dependencies", "build-dependencies", "dev-dependencies"]
                .map(|key| dependencies(dir, &file, table.get(key), None, inherited))
        })
        .flatten()
        .filter(|dependency| dependency.path.is_none() && !dependency.optional)
        .map(|dependency| dependency.package)
        .collect()
}

#[test]
fn each_crate_of_the_resolution_is_one_cargo_lock_holds() {
    let resolution = read_resolution(&read(RESOLUTION));
    assert!(
        !resolution.external.is_empty(),
        "{RESOLUTION} names no external crate"
    );
    let findings = not_in_the_lock(&resolution, &cargo_lock());
    assert!(
        findings.is_empty(),
        "{RESOLUTION} is stale: it is not what crate_universe resolves of Cargo.lock. The \
         landing queue writes it, and `{WRITES_THE_RESOLUTION}` does on a build machine \
         ({} finding(s)):\n{}",
        findings.len(),
        findings.join("\n")
    );
}

#[test]
fn the_resolution_holds_what_each_member_depends_on() {
    let resolution = read_resolution(&read(RESOLUTION));
    let (workspace, inherited) = workspace();
    let lock = cargo_lock();
    let mut findings = Vec::new();
    let mut held = 0;
    for member in workspace["workspace"]["members"]
        .as_array()
        .expect("the workspace lists its members")
    {
        let dir = member.as_str().expect("a member is a path");
        let package = read_manifest(dir, &inherited).package;
        let locked = lock
            .iter()
            .find(|locked| locked.id.0 == package && locked.checksum.is_none())
            .unwrap_or_else(|| panic!("Cargo.lock holds no {package}, a member of the workspace"));
        if !resolution.members.contains(&locked.id) {
            findings.push(format!("it lacks the member {package}"));
        }
        for name in named_outright(dir, &inherited) {
            let mut linked = lock.iter().filter(|dependency| {
                let (found, version) = &dependency.id;
                *found == name
                    && locked
                        .links
                        .iter()
                        .any(|link| *link == name || *link == format!("{name} {version}"))
            });
            if !linked.any(|dependency| resolution.external.contains_key(&dependency.id)) {
                findings.push(format!("it lacks {name}, which {dir}/Cargo.toml names"));
            }
            held += 1;
        }
    }
    assert!(
        held > 0,
        "no member of the workspace names an external crate"
    );
    assert!(
        findings.is_empty(),
        "{RESOLUTION} is stale: it is not what crate_universe resolves of the workspace's \
         manifests. The landing queue writes it, and `{WRITES_THE_RESOLUTION}` does on a build \
         machine ({} finding(s)):\n{}",
        findings.len(),
        findings.join("\n")
    );
}

/// Runs the writer of the settings over the MODULE.bazel at `module`, into
/// `directory`: whether it wrote them, and what it said.
fn write_settings(module: &Path, directory: &Path) -> (bool, String) {
    let out = Command::new("python3")
        .arg("-I")
        .arg(repo_root().join(SETTINGS_WRITER))
        .args([module, directory])
        .output()
        .expect("python3 runs the writer of the settings");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_program_is_given_the_manifests_of_the_module() {
    let written = tempfile::tempdir().expect("a directory for the settings");
    let (wrote, said) = write_settings(&repo_root().join("MODULE.bazel"), written.path());
    assert!(wrote, "{said}");
    let read_back = |name: &str| -> serde_json::Value {
        let text = fs::read_to_string(written.path().join(name)).expect("the file is written");
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name} is no JSON: {e}"))
    };

    let given = read_back("splicing_manifest.json");
    let mut files = BTreeSet::new();
    for (path, label) in given["manifests"].as_object().expect("the manifests") {
        let label = label.as_str().expect("a manifest has a label");
        let named = label
            .strip_prefix("@@//")
            .unwrap_or_else(|| panic!("{label} is no label of the root module"))
            .replace(':', "/");
        let named = named.trim_start_matches('/');
        assert_eq!(Path::new(path), repo_root().join(named), "{label}");
        files.insert(named.to_string());
    }
    let (workspace, _) = workspace();
    let members: BTreeSet<String> = workspace["workspace"]["members"]
        .as_array()
        .expect("the workspace lists its members")
        .iter()
        .map(|member| {
            format!(
                "{}/Cargo.toml",
                member.as_str().expect("a member is a path")
            )
        })
        .chain(["Cargo.toml".to_string()])
        .collect();
    assert_eq!(files, members, "the manifests are the workspace's");

    let config = read_back("config.json");
    let rendering = &config["rendering"];
    assert_eq!(rendering["repository_name"], "sce_crates");
    assert_eq!(rendering["regen_command"], "bazel mod show_repo 'sce'");
    assert_eq!(
        rendering["build_file_template"],
        "@sce_crates//sce_crates:BUILD.{name}-{version}.bazel"
    );
    assert_eq!(
        config["supported_platform_triples"],
        serde_json::json!(["aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu"])
    );
}

/// Each thing MODULE.bazel may say of crate_universe that the writer does not
/// read is part of what Bazel's digest is taken of, so a module that says it is
/// refused, and not written without it.
#[test]
fn a_module_whose_settings_are_not_read_is_refused() {
    let module = read("MODULE.bazel");
    let changed = |from: &str, to: &str| {
        assert_eq!(module.matches(from).count(), 1, "MODULE.bazel says {from}");
        module.replace(from, to)
    };
    let hub = "    name = \"sce_crates\",\n";
    let hub_is_used = "use_repo(crate, crates = \"sce_crates\")\n";
    let refused = [
        (
            changed(
                hub_is_used,
                &format!(
                    "crate.annotation(crate = \"libc\", gen_build_script = \"off\")\n{hub_is_used}"
                ),
            ),
            "its tags of crate_universe are",
        ),
        (
            changed(hub, &format!("{hub}    generate_binaries = True,\n")),
            "gives ['generate_binaries'] besides",
        ),
        (changed(hub, ""), "leaves out ['name']"),
        (
            changed(hub, "    name = HUB,\n"),
            "is given a `name` that is no literal",
        ),
        (
            changed(
                "    skip_cargo_lockfile_overwrite = True,\n",
                "    skip_cargo_lockfile_overwrite = False,\n",
            ),
            "has Cargo.lock written back",
        ),
        (
            changed("module(name = \"sce\")", ""),
            "does not say its module's name",
        ),
    ];
    for (text, why) in refused {
        let directory = tempfile::tempdir().expect("a directory for the module");
        let path = directory.path().join("MODULE.bazel");
        fs::write(&path, text).expect("the module is written");
        let (wrote, said) = write_settings(&path, directory.path());
        assert!(
            !wrote && said.contains(why),
            "not refused by {why:?}: {said}"
        );
        assert!(!directory.path().join("config.json").exists(), "{why}");
    }
}

/// The installer of the program has the digests of the release of rules_rust the
/// module depends on, for each host a build machine is, so a move of the one that
/// leaves the other is found here and not on a machine that has to install it.
#[test]
fn the_program_that_resolves_is_the_one_of_the_rules_release() {
    let module = read("MODULE.bazel");
    let release = module
        .lines()
        .find_map(|line| {
            line.strip_prefix("bazel_dep(name = \"rules_rust\", version = \"")?
                .strip_suffix("\")")
        })
        .expect("MODULE.bazel depends on rules_rust on a line of its own");
    let installer = read(PROGRAM_INSTALLER);
    for host in ["x86_64", "aarch64"] {
        let named = format!("    \"{release} cargo-bazel-{host}-unknown-linux-gnu ");
        let digest = installer
            .lines()
            .find_map(|line| line.strip_prefix(&named)?.strip_suffix('"'))
            .unwrap_or_else(|| {
                panic!("{PROGRAM_INSTALLER} has no digest for {host} of rules_rust {release}")
            });
        assert!(
            digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
            "{digest} is no SHA-256"
        );
    }
}

/// The reader of the resolution over one of its own, since the committed one is
/// right: a crate of another version, and one of another archive, are found.
#[test]
fn a_crate_of_another_version_or_archive_is_found() {
    let locked = |name: &str, version: &str, checksum: Option<&str>| Locked {
        id: (name.to_string(), version.to_string()),
        checksum: checksum.map(str::to_string),
        links: Vec::new(),
    };
    let lock = [
        locked("kept", "1.0.0", Some("aa")),
        locked("moved", "1.1.0", Some("bb")),
        locked("other", "1.0.0", Some("cc")),
        locked("member", "0.1.0", None),
    ];
    let archive = |name: &str, version: &str, sha256: &str| {
        serde_json::json!({
            "name": name,
            "version": version,
            "repository": {"Http": {"url": "https://example.com/", "sha256": sha256}},
        })
    };
    let resolution = read_resolution(
        &serde_json::json!({
            "crates": {
                "kept 1.0.0": archive("kept", "1.0.0", "aa"),
                "moved 1.0.0": archive("moved", "1.0.0", "bb"),
                "other 1.0.0": archive("other", "1.0.0", "dd"),
                "member 0.1.0": {"name": "member", "version": "0.1.0", "repository": null},
            },
        })
        .to_string(),
    );
    assert_eq!(
        resolution.members,
        BTreeSet::from([("member".to_string(), "0.1.0".to_string())])
    );
    let findings = not_in_the_lock(&resolution, &lock);
    assert_eq!(
        findings,
        [
            "moved 1.0.0 is no package of Cargo.lock".to_string(),
            "other 1.0.0 is the archive dd, and Cargo.lock's is Some(\"cc\")".to_string(),
        ]
    );
}

#[test]
fn a_glob_that_gives_no_file_is_found_and_one_that_may_is_not() {
    let package = tempfile::tempdir().expect("a directory for the package");
    let write = |path: &str| {
        let path = package.path().join(path);
        fs::create_dir_all(path.parent().expect("a directory")).expect("the directory is made");
        fs::write(path, "").expect("the file is written");
    };
    write("lib.rs");
    write("deep/er/module.rs");
    write("below/BUILD.bazel");
    write("below/data.txt");
    let found = |text: &str| empty_globs(package.path(), text, "BUILD.bazel");

    for given in [
        "x(srcs = glob([\"**/*.rs\"]))",
        "x(srcs = glob([\"deep/**\"], exclude = [\"*.rs\"]))",
        "x(srcs = [\"a\"] + glob(include = [\"l*.rs\"]))",
        "x(srcs = glob([\"**\"], allow_empty = True, exclude = [\"**/*.rs\"]))",
    ] {
        assert_eq!(found(given), Vec::<String>::new(), "{given}");
    }
    assert_eq!(
        found("x(srcs = glob([\"**\"], exclude = [\"**/*.rs\"]))"),
        ["BUILD.bazel: the glob of [\"**\"] excludes every file it matches"]
    );
    assert_eq!(
        found("NONE = [\"**/*.txt\"]\n\nx(srcs = select({\"c\": glob(NONE)}))"),
        ["BUILD.bazel: the pattern **/*.txt matches no file"],
        "the one text file is of the package below"
    );
    assert_eq!(
        found("x(srcs = glob([\"below/**\", \"gone/*.rs\", \"*.rs\"]))"),
        [
            "BUILD.bazel: the pattern below/** matches no file",
            "BUILD.bazel: the pattern gone/*.rs matches no file"
        ]
    );
}
