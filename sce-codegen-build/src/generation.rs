// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! One run of the generator: its arguments, and the run planned, made,
//! checked, or made in a build script.

use std::collections::hash_map::DefaultHasher;
use std::ffi::OsString;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::cargo::rerun_if_changed_instructions;
use crate::{
    build_variable, modules_in, write_module_declarations, Error, Generator, ModuleDeclaration,
    Plan, Reads, PROGRAM_VARIABLE,
};

/// The directory of `OUT_DIR` a build writes into when its generation names
/// none.
pub const DEFAULT_DIRECTORY: &str = "sce-codegen";

/// The form a run writes Rust in (`--emit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emit {
    /// The files of a module tree: each unit's file, its tests beside it, and
    /// the `mod.rs` that declares them, for a tree a crate holds in its
    /// sources.
    Module,
    /// Each unit's file and, beside it, `<stem>.include.rs`, which declares
    /// it by its absolute path for a crate to `include!`; no `mod.rs`, and no
    /// tests unless [`Generation::test_vectors`] asks for them, for a tree a
    /// build writes into `OUT_DIR`.
    Include,
}

impl Emit {
    fn argument(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Include => "include",
        }
    }
}

/// One run of `sce-codegen generate`, built up a setting at a time.
///
/// The language is Rust unless one is named, and a Rust run is written in
/// the include form ([`Emit::Include`]) unless another is named.
#[derive(Clone, Debug)]
pub struct Generation {
    documents: Vec<PathBuf>,
    language: String,
    output_dir: Option<PathBuf>,
    with_imports: bool,
    emit: Option<Emit>,
    include_dirs: Vec<PathBuf>,
    input_root: Option<PathBuf>,
    deploy: Option<PathBuf>,
    limits_file: Option<PathBuf>,
    limits: Vec<(String, u64)>,
    switches: Vec<&'static str>,
    arguments: Vec<OsString>,
}

impl Default for Generation {
    fn default() -> Self {
        Self {
            documents: Vec::new(),
            language: "rust".to_string(),
            output_dir: None,
            with_imports: false,
            emit: None,
            include_dirs: Vec::new(),
            input_root: None,
            deploy: None,
            limits_file: None,
            limits: Vec::new(),
            switches: Vec::new(),
            arguments: Vec::new(),
        }
    }
}

/// What [`Generation::check`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    /// The files on disk are the ones the run would leave.
    Unchanged,
    /// A file the run would write differs or is absent, or one it would
    /// remove is there: what the program said of each, its diagnostics.
    Changed(String),
}

/// What [`Generation::build`] made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The directory the run wrote into, absolute.
    pub output_dir: PathBuf,
    /// Each file the run wrote, as the plan named it.
    pub files: Vec<PathBuf>,
    /// Each `cargo:` instruction the build printed, in order: what it watches
    /// of the program and of the generator's sources it was judged against
    /// ([`Generator::watched`]), then what the run read.
    pub instructions: Vec<String>,
}

impl Built {
    /// The modules the run placed directly in its output directory
    /// ([`modules_in`]).
    pub fn modules(&self) -> Vec<ModuleDeclaration> {
        let relative: Vec<String> = self
            .files
            .iter()
            .filter_map(|file| file.strip_prefix(&self.output_dir).ok())
            .filter_map(|file| {
                let parts: Option<Vec<&str>> = file
                    .components()
                    .map(|part| part.as_os_str().to_str())
                    .collect();
                parts.map(|parts| parts.join("/"))
            })
            .collect();
        modules_in(&self.output_dir, relative.iter().map(String::as_str), "")
    }

    /// Write the declarations of [`Built::modules`] into `OUT_DIR/<file>`
    /// ([`write_module_declarations`]).
    pub fn write_module_declarations(&self, file: &str) -> Result<PathBuf, Error> {
        write_module_declarations(file, &self.modules())
    }
}

impl Generation {
    /// A run of no document yet, in Rust.
    pub fn new() -> Self {
        Self::default()
    }

    /// Generate `document`, a path or the `sce:std/...` name of a standard
    /// document. Given more than once, the documents are one run, which
    /// [`Generation::with_imports`] allows.
    pub fn document(mut self, document: impl Into<PathBuf>) -> Self {
        self.documents.push(document.into());
        self
    }

    /// Generate each of `documents`.
    pub fn documents<I, P>(mut self, documents: I) -> Self
    where
        I: IntoIterator<Item = P>,
        P: Into<PathBuf>,
    {
        self.documents.extend(documents.into_iter().map(Into::into));
        self
    }

    /// The language to generate (`--language`), `rust` unless named.
    pub fn language(mut self, language: &str) -> Self {
        self.language = language.to_string();
        self
    }

    /// The directory a build writes into: under `OUT_DIR` when relative,
    /// [`DEFAULT_DIRECTORY`] of it when not named.
    pub fn output_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.output_dir = Some(dir.into());
        self
    }

    /// Generate every document the documents reach as well (`--with-imports`).
    pub fn with_imports(mut self) -> Self {
        self.with_imports = true;
        self
    }

    /// The form the run writes Rust in (`--emit`).
    pub fn emit(mut self, emit: Emit) -> Self {
        self.emit = Some(emit);
        self
    }

    /// A directory fragments are found in (`--include-dir`).
    pub fn include_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.include_dirs.push(dir.into());
        self
    }

    /// The root the source hash of the documents is taken under
    /// (`--input-root`).
    pub fn input_root(mut self, dir: impl Into<PathBuf>) -> Self {
        self.input_root = Some(dir.into());
        self
    }

    /// The deployment the machines are generated for (`--deploy`).
    pub fn deploy(mut self, file: impl Into<PathBuf>) -> Self {
        self.deploy = Some(file.into());
        self
    }

    /// The file the limits of the build are read from (`--limits <file>`):
    /// the one place a build of several commands writes the number of each
    /// bound it moves. A [`Generation::limit`] is laid over the file's number
    /// for its name. The file is among the files the run reads, so a build
    /// script runs again when it changes.
    pub fn limits_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.limits_file = Some(file.into());
        self
    }

    /// A limit the run is held to (`--limit <name>=<value>`).
    pub fn limit(mut self, name: &str, value: u64) -> Self {
        self.limits.push((name.to_string(), value));
        self
    }

    /// Generate each codec's view as well (`--views`).
    pub fn views(self) -> Self {
        self.switch("--views")
    }

    /// Generate each codec's origin-aware owned projection as well
    /// (`--owned-origin`).
    pub fn owned_origin(self) -> Self {
        self.switch("--owned-origin")
    }

    /// Generate for a target without the standard library (`--no-std`).
    pub fn no_std(self) -> Self {
        self.switch("--no-std")
    }

    /// Write each unit's test vectors as well (`--test-vectors`): the module
    /// a document's `<sce:test-vector>` rows are generated into,
    /// `<unit>_test.rs`, beside the unit, which [`Built::modules`] declares
    /// `#[cfg(test)] mod <unit>_test;` beside the unit's own declaration, so
    /// `cargo test` of the crate runs the rows the document states. A Rust run
    /// in the include form, the one a build makes; the module form writes a
    /// unit's tests always, and the program refuses the switch there.
    pub fn test_vectors(self) -> Self {
        self.switch("--test-vectors")
    }

    /// An argument of `generate` this builder has no setting for, passed
    /// after the others as it is.
    pub fn argument(mut self, argument: impl Into<OsString>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    fn switch(mut self, switch: &'static str) -> Self {
        if !self.switches.contains(&switch) {
            self.switches.push(switch);
        }
        self
    }

    /// The form the run is asked for: the one named, else the include form
    /// for Rust, else none, the program's own.
    fn emitted(&self) -> Option<Emit> {
        self.emit.or(if self.language == "rust" {
            Some(Emit::Include)
        } else {
            None
        })
    }

    /// The directory a build with `out_dir` as its `OUT_DIR` writes into.
    pub fn output_dir_in(&self, out_dir: &Path) -> PathBuf {
        out_dir.join(
            self.output_dir
                .as_deref()
                .unwrap_or(Path::new(DEFAULT_DIRECTORY)),
        )
    }

    /// The arguments of the run into `output_dir`, the program's `mode`
    /// flags (`--plan`, `--reads <file>`, `--check`) first.
    pub fn command_line(&self, output_dir: &Path, mode: &[OsString]) -> Vec<OsString> {
        let mut line: Vec<OsString> = mode.to_vec();
        if let Some(file) = &self.limits_file {
            line.push("--limits".into());
            line.push(file.into());
        }
        for (name, value) in &self.limits {
            line.push("--limit".into());
            line.push(format!("{name}={value}").into());
        }
        line.push("generate".into());
        line.extend(self.documents.iter().map(OsString::from));
        if self.with_imports {
            line.push("--with-imports".into());
        }
        line.push("--language".into());
        line.push(self.language.as_str().into());
        line.push("--output-dir".into());
        line.push(output_dir.into());
        if let Some(emit) = self.emitted() {
            line.push("--emit".into());
            line.push(emit.argument().into());
        }
        for dir in &self.include_dirs {
            line.push("--include-dir".into());
            line.push(dir.into());
        }
        if let Some(root) = &self.input_root {
            line.push("--input-root".into());
            line.push(root.into());
        }
        if let Some(deploy) = &self.deploy {
            line.push("--deploy".into());
            line.push(deploy.into());
        }
        line.extend(self.switches.iter().map(OsString::from));
        line.extend(self.arguments.iter().cloned());
        line
    }

    /// The files the run into `output_dir` would write (`--plan`), which
    /// writes nothing.
    pub fn plan(&self, generator: &Generator, output_dir: &Path) -> Result<Plan, Error> {
        let arguments = self.command_line(output_dir, &["--plan".into()]);
        let output = generator.output(&arguments)?;
        if !output.status.success() {
            return Err(generator.refused(&arguments, &output));
        }
        Ok(Plan::parse(&String::from_utf8_lossy(&output.stdout)))
    }

    /// Make the run into `output_dir`, the list of what it read written to
    /// `reads` (`--reads`).
    pub fn run(&self, generator: &Generator, output_dir: &Path, reads: &Path) -> Result<(), Error> {
        let arguments = self.command_line(output_dir, &["--reads".into(), reads.into()]);
        let output = generator.output(&arguments)?;
        if !output.status.success() {
            return Err(generator.refused(&arguments, &output));
        }
        Ok(())
    }

    /// Whether the files in `output_dir` are the ones the run would leave
    /// there (`--check`), which writes nothing: the program answers 0 for
    /// yes and 1 for no, and any other answer is a refusal.
    pub fn check(&self, generator: &Generator, output_dir: &Path) -> Result<Checked, Error> {
        let arguments = self.command_line(
            output_dir,
            &["--check".into(), "--error-format".into(), "json".into()],
        );
        let output = generator.output(&arguments)?;
        match output.status.code() {
            Some(0) => Ok(Checked::Unchanged),
            Some(1) => Ok(Checked::Changed(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            )),
            _ => Err(generator.refused(&arguments, &output)),
        }
    }

    /// Make the run from a build script: find the program
    /// ([`Generator::locate`]) and make the run as [`Generation::build_with`]
    /// does into `OUT_DIR`. Cargo is told to run the script again when the
    /// variable that names the program changes before the program is looked
    /// for, so a program refused is looked for again once another is named.
    pub fn build(&self) -> Result<Built, Error> {
        let out_dir = build_variable("OUT_DIR")?;
        println!("cargo:rerun-if-env-changed={PROGRAM_VARIABLE}");
        let generator = Generator::locate()?;
        self.build_with(&generator, &out_dir)
    }

    /// [`Generation::build`] with `generator`, `out_dir` taken as
    /// `OUT_DIR`: plan the run, make it, and tell Cargo to run the script
    /// again when the program, a source of the generator it was judged against
    /// ([`Generator::watched`]), or anything the run read changes; a checkout
    /// that moves under a build is so judged again, and a program built from
    /// the sources before the move refused. What it told Cargo is
    /// [`Built::instructions`]. The files built are the ones planned, so a
    /// file an earlier build wrote and this one does not is none of them. When
    /// the program could not record every file the run read, it writes no
    /// list, and the build watches each document's directory and each include
    /// directory instead.
    pub fn build_with(&self, generator: &Generator, out_dir: &Path) -> Result<Built, Error> {
        let mut instructions = rerun_if_changed_instructions(generator.watched());
        let output_dir = self.output_dir_in(out_dir);
        let plan = self.plan(generator, &output_dir)?;
        let reads_file = out_dir.join(format!(
            "sce-codegen-build-{:016x}.reads",
            self.key(&output_dir)
        ));
        // A list an earlier build left is no answer of this run.
        if let Err(source) = std::fs::remove_file(&reads_file) {
            if source.kind() != std::io::ErrorKind::NotFound {
                return Err(Error::Write {
                    path: reads_file,
                    source,
                });
            }
        }
        self.run(generator, &output_dir, &reads_file)?;
        instructions.extend(match Reads::read(&reads_file)? {
            Some(reads) => rerun_if_changed_instructions(reads.watched(None)),
            None => rerun_if_changed_instructions(self.unlisted_watch()),
        });
        for instruction in &instructions {
            println!("{instruction}");
        }
        Ok(Built {
            output_dir,
            files: plan.files,
            instructions,
        })
    }

    /// What a build watches when the run listed nothing it read: the
    /// directory of each document named by its path, and each include
    /// directory.
    fn unlisted_watch(&self) -> Vec<PathBuf> {
        let mut watched: Vec<PathBuf> = Vec::new();
        let directories = self
            .documents
            .iter()
            .filter(|document| document.exists())
            .map(|document| match document.parent() {
                Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
                _ => PathBuf::from("."),
            })
            .chain(self.include_dirs.iter().cloned());
        for dir in directories {
            if !watched.contains(&dir) {
                watched.push(dir);
            }
        }
        watched
    }

    /// A key of the run into `output_dir`, which names the list of its reads
    /// apart from another run's of the same build.
    fn key(&self, output_dir: &Path) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.command_line(output_dir, &[]).hash(&mut hasher);
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;
    use crate::{source_checkout, INTERFACE_VERSION, LIST_SOURCES_FLAG, PROGRAM, VERIFY_COMMAND};

    fn strings(line: &[OsString]) -> Vec<String> {
        line.iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect()
    }

    /// A run's mode and limits come before the subcommand, its settings after
    /// the documents, and an argument passed as it is last.
    #[test]
    fn a_run_is_spelled_as_the_command_line_takes_it() {
        let generation = Generation::new()
            .document("machines/door.scxml")
            .document("sce:std/codec/ack")
            .with_imports()
            .include_dir("fragments")
            .input_root(".")
            .limits_file("build/limits.json")
            .limit("documents", 64)
            .views()
            .views()
            .no_std()
            .test_vectors()
            .argument("--inline-encode");
        assert_eq!(
            strings(&generation.command_line(Path::new("/out/sce"), &["--plan".into()])),
            [
                "--plan",
                "--limits",
                "build/limits.json",
                "--limit",
                "documents=64",
                "generate",
                "machines/door.scxml",
                "sce:std/codec/ack",
                "--with-imports",
                "--language",
                "rust",
                "--output-dir",
                "/out/sce",
                "--emit",
                "include",
                "--include-dir",
                "fragments",
                "--input-root",
                ".",
                "--views",
                "--no-std",
                "--test-vectors",
                "--inline-encode",
            ]
        );
    }

    /// Rust is written in the include form unless another is named; another
    /// language is asked for no form, the program's own.
    #[test]
    fn the_form_asked_for_is_the_include_form_for_rust_alone() {
        let emitted = |generation: Generation| {
            strings(&generation.command_line(Path::new("/out"), &[]))
                .windows(2)
                .find(|pair| pair[0] == "--emit")
                .map(|pair| pair[1].clone())
        };
        assert_eq!(emitted(Generation::new()), Some("include".to_string()));
        assert_eq!(
            emitted(Generation::new().emit(Emit::Module)),
            Some("module".to_string())
        );
        assert_eq!(emitted(Generation::new().language("c11")), None);
        assert_eq!(
            emitted(Generation::new().language("cpp").deploy("deploy.yaml")),
            None
        );
    }

    /// A build writes under `OUT_DIR`: into the directory named, or the
    /// default one; an absolute directory is taken as it is.
    #[test]
    fn a_build_writes_under_its_out_dir() {
        let out = Path::new("/target/out");
        assert_eq!(
            Generation::new().output_dir_in(out),
            out.join(DEFAULT_DIRECTORY)
        );
        assert_eq!(
            Generation::new().output_dir("machines").output_dir_in(out),
            out.join("machines")
        );
        let elsewhere = std::env::temp_dir().join("machines");
        assert_eq!(
            Generation::new().output_dir(&elsewhere).output_dir_in(out),
            elsewhere
        );
    }

    /// The modules built are the identifiers of the files planned directly
    /// in the output directory; an include file, a file elsewhere and one
    /// deeper down are none. A unit's tests planned beside it are its test
    /// module.
    #[test]
    fn the_modules_built_are_the_units_planned_in_the_output_directory() {
        let output_dir = PathBuf::from("/out/sce");
        let built = Built {
            files: vec![
                output_dir.join("door_sm.rs"),
                output_dir.join("door_sm.include.rs"),
                output_dir.join("ack.rs"),
                output_dir.join("ack_test.rs"),
                output_dir.join("ack_test.include.rs"),
                output_dir.join("deeper/x.rs"),
                PathBuf::from("/elsewhere/y.rs"),
            ],
            output_dir: output_dir.clone(),
            instructions: Vec::new(),
        };
        let modules: Vec<(String, PathBuf, bool)> = built
            .modules()
            .into_iter()
            .map(|module| (module.name, module.path, module.test))
            .collect();
        assert_eq!(
            modules,
            [
                ("ack".to_string(), output_dir.join("ack.rs"), false),
                ("ack_test".to_string(), output_dir.join("ack_test.rs"), true),
                ("door_sm".to_string(), output_dir.join("door_sm.rs"), false),
            ]
        );
    }

    /// A program that answers as `sce-codegen` does, by the arguments a run
    /// gives it, and records each call beside itself: `--version` states
    /// `interface`, `verify-generator` answers by running `verify`, a plan
    /// names two files and a statement, a run writes the two and the list of
    /// what it read, and a check finds a difference.
    #[cfg(unix)]
    fn fake_program(scratch: &Scratch, directory: &str, interface: &str, verify: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let script = format!(
            r#"#!/bin/sh
printf '%s\n' "$*" >> "$0.calls"
if [ "$1" = --version ]; then
  printf 'sce-codegen 0.0.0 (fake)\n{interface}\n'
  exit 0
fi
if [ "$1" = {VERIFY_COMMAND} ]; then
  {verify}
fi
mode=write
reads=
out=
while [ $# -gt 0 ]; do
  case "$1" in
    --plan) mode=plan ;;
    --check) mode=check ;;
    --reads) reads=$2; shift ;;
    --output-dir) out=$2; shift ;;
  esac
  shift
done
case $mode in
  plan)
    printf '%s\n' "$out/door_sm.rs" "$out/door_sm.include.rs"
    printf 'child\t%s\n' "$out/c.scxml"
    ;;
  check)
    echo drift >&2
    exit 1
    ;;
  write)
    mkdir -p "$out"
    : > "$out/door_sm.rs"
    : > "$out/door_sm.include.rs"
    printf '%s\n' "$out/door.scxml" "?$out/absent/deploy.yaml" '!clang-format' > "$reads"
    ;;
esac
"#
        );
        let path = scratch.file(&format!("{directory}/{PROGRAM}"), &script);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("the program is made executable");
        path
    }

    /// The digest of the sources the stale program below says it was built
    /// from.
    #[cfg(unix)]
    const STALE_BINARY: &str = "1111111111111111111111111111111111111111111111111111111111111111";

    /// The digest of the checkout's sources the stale program below says it
    /// recomputed.
    #[cfg(unix)]
    const CHECKOUT_TREE: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    /// A program is run only when its interface is known and, this crate
    /// being built from a checkout of the generator's sources, when it
    /// answers that it was built from them; a build plans the run, makes it
    /// with its reads listed, and is the files planned; a check reads a
    /// difference from the program's answer. A program `SCE_CODEGEN` names
    /// that answers it was built from other sources is refused, naming both
    /// digests and the checkout, and nothing is run with it. Every process of
    /// this crate's tests is started here, so no other test forks while a
    /// program written here is still open for writing.
    #[cfg(unix)]
    #[test]
    fn a_build_runs_the_program_it_knows_and_reads_its_answers() {
        let checkout = source_checkout()
            .expect("this crate's tests are built from the checkout it is a member of");
        let scratch = Scratch::new("fake-program");
        let current = "exit 0";
        // The program of this checkout lists the sources of its digest, as
        // the generator does when it is asked with `--list-sources`.
        let listing = "printf '%s\\n' \"$3/sce-build/src/lib.rs\" \"$3/Cargo.lock\"\n  exit 0";
        let known = fake_program(&scratch, "known", crate::interface_line!(), listing);
        let newer = fake_program(&scratch, "newer", "interface 999", current);
        let older = fake_program(&scratch, "older", "", current);
        let stale = fake_program(
            &scratch,
            "stale",
            crate::interface_line!(),
            &format!(
                "printf 'this sce-codegen was built from different sources than %s holds \
                 (binary=%s, tree=%s)\\n' \"$3\" {STALE_BINARY} {CHECKOUT_TREE} >&2\n  exit 20"
            ),
        );

        assert!(matches!(
            Generator::at(&newer),
            Err(Error::UnknownInterface { interface: 999, .. })
        ));
        assert!(matches!(
            Generator::at(&older),
            Err(Error::NoInterface { .. })
        ));
        let generator = Generator::at(&known).expect("a program of a known interface");
        assert_eq!(generator.interface(), INTERFACE_VERSION);
        assert_eq!(generator.version().revision, "0.0.0 (fake)");
        assert_eq!(generator.checkout(), Some(checkout.as_path()));
        let sources = [
            checkout.join("sce-build/src/lib.rs"),
            checkout.join("Cargo.lock"),
        ];
        assert_eq!(generator.sources(), sources);
        // A build watches the program and the sources it was judged against,
        // so it runs again, and judges again, when either moves.
        assert_eq!(
            generator.watched(),
            [known.clone(), sources[0].clone(), sources[1].clone()]
        );

        let out_dir = scratch.path().join("out");
        std::fs::create_dir_all(&out_dir).expect("an OUT_DIR");
        let generation = Generation::new().document("door.scxml");
        let built = generation
            .build_with(&generator, &out_dir)
            .expect("the run is built");
        let output_dir = out_dir.join(DEFAULT_DIRECTORY);
        assert_eq!(
            built.files,
            [
                output_dir.join("door_sm.rs"),
                output_dir.join("door_sm.include.rs")
            ]
        );
        assert!(output_dir.join("door_sm.rs").is_file());
        // What the build told Cargo starts with the program and each source it
        // was judged against, so a source that changes runs the build again.
        let watching = |path: &Path| format!("cargo:rerun-if-changed={}", path.display());
        assert_eq!(
            built.instructions[..3],
            [
                watching(known.as_path()),
                watching(sources[0].as_path()),
                watching(sources[1].as_path())
            ]
        );
        assert!(
            built.instructions.len() > 3,
            "the build watches what the run read too: {:?}",
            built.instructions
        );
        assert_eq!(
            built.modules(),
            [ModuleDeclaration {
                name: "door_sm".to_string(),
                path: output_dir.join("door_sm.rs"),
                test: false,
            }]
        );

        let calls = std::fs::read_to_string(known.with_file_name(format!("{PROGRAM}.calls")))
            .expect("the program recorded its calls");
        let calls: Vec<&str> = calls.lines().collect();
        let run = format!(
            "generate door.scxml --language rust --output-dir {} --emit include",
            output_dir.display()
        );
        let verify = format!(
            "{VERIFY_COMMAND} --root {} {LIST_SOURCES_FLAG}",
            checkout.display()
        );
        assert_eq!(calls.len(), 4, "{calls:?}");
        assert_eq!(calls[0], "--version");
        assert_eq!(calls[1], verify);
        assert_eq!(calls[2], format!("--plan {run}"));
        assert!(
            calls[3].starts_with("--reads ") && calls[3].ends_with(&format!(" {run}")),
            "{calls:?}"
        );

        assert_eq!(
            generation.check(&generator, &output_dir).ok(),
            Some(Checked::Changed("drift\n".to_string()))
        );

        // Named by the variable a build reads, as a build script names it.
        std::env::set_var(PROGRAM_VARIABLE, &stale);
        let refused = Generator::locate();
        std::env::set_var(PROGRAM_VARIABLE, &known);
        let located = Generator::locate();
        std::env::remove_var(PROGRAM_VARIABLE);

        let refused = refused.expect_err("a program built from other sources is refused");
        match &refused {
            Error::NotFromCheckout {
                program,
                checkout: judged,
                said,
                ..
            } => {
                assert_eq!(program, &stale);
                assert_eq!(judged, &checkout);
                assert!(said.contains(CHECKOUT_TREE), "{said}");
            }
            other => panic!("refused for another reason: {other}"),
        }
        let message = refused.to_string();
        for named in [
            stale.display().to_string(),
            checkout.display().to_string(),
            STALE_BINARY.to_string(),
            CHECKOUT_TREE.to_string(),
            format!("cargo build --bin {PROGRAM} --features cli -p sce-build"),
            PROGRAM_VARIABLE.to_string(),
        ] {
            assert!(
                message.contains(&named),
                "{named} is not named in: {message}"
            );
        }
        let stale_calls = std::fs::read_to_string(stale.with_file_name(format!("{PROGRAM}.calls")))
            .expect("the stale program recorded its calls");
        assert_eq!(
            stale_calls.lines().collect::<Vec<_>>(),
            ["--version", verify.as_str()],
            "a refused program is asked who it is and nothing else"
        );

        let located = located.expect("the program of this checkout is taken");
        assert_eq!(located.program(), known.as_path());
        assert_eq!(located.checkout(), Some(checkout.as_path()));
    }
}
