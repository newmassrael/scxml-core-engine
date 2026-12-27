// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A check of this repository refuses a build that warned, and no flag of the
// compiler says so (scripts/lib/rust_warnings.sh, docs/adr/0053, the amendment
// of 2026-12-27).
//
// Until that day the checks built with `-D warnings` in cargo's rustflags. A
// flag is part of what cargo and a compile cache know a build by, so a build
// with it and one without it shared nothing. What refuses now is cargo itself,
// after it built: it reads the warnings the compiler printed, or those it kept
// with a build it did not make again. That last half is what these tests are
// for. Under the flag a warning was an error, and nothing was kept of the
// compile; now the compile is kept, and a build answered from what was kept
// must be refused all the same.
//
// Each case is a crate of its own workspace, built by the cargo that built this
// test, in a shell that sourced the script the gate library sources.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_repository_tests::repository::root;
use tempfile::{tempdir, TempDir};

/// What cargo ends a build with that it refuses for its warnings. The reader of
/// a red gate looks for these words (scripts/lib/repro.py).
const REFUSED: &str = "warnings are denied by `build.warnings` configuration";

/// What cargo says of the probe's library when it warned once and is refused for
/// it, which the same reader takes the crate from, and what it says where nothing
/// is refused.
const WARNED: &str = "error: `probe` (lib) generated 1 warning";
const SHOWN: &str = "warning: `probe` (lib) generated 1 warning";

/// A library with one warning, and one with none.
const WARNS: &str = "pub fn value() -> u32 {\n    1\n}\n\nfn unused() {}\n";
const CLEAN: &str = "pub fn value() -> u32 {\n    1\n}\n";

/// A crate named `probe` with `lib` and what `dependencies` adds to its manifest.
fn probe(lib: &str, dependencies: &str) -> TempDir {
    let dir = tempdir().expect("a directory");
    put(
        dir.path(),
        "Cargo.toml",
        &format!(
            "[package]\nname = \"probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [workspace]\n\n[dependencies]\n{dependencies}"
        ),
    );
    put(dir.path(), "src/lib.rs", lib);
    dir
}

fn put(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().expect("a file is in a directory")).expect("made");
    fs::write(path, text).expect("written");
}

/// Who builds: a check of this repository, in a shell that sourced what the gate
/// library sources, or anybody else.
#[derive(Clone, Copy, PartialEq)]
enum By {
    ACheck,
    AnybodyElse,
}

struct Ran {
    ok: bool,
    said: String,
}

/// `cargo <words>` in `probe`, building into `target` beside it, with nothing of
/// this run's own rustflags, wrapper or setting, and `given` besides.
fn cargo(by: By, probe: &Path, target: &str, words: &[&str], given: &[(&str, &OsStr)]) -> Ran {
    let cargo = Path::new(env!("CARGO"));
    let mut command = match by {
        By::ACheck => {
            let mut shell = Command::new("bash");
            shell
                .args(["-c", "source \"$1\" && shift && exec \"$@\"", "bash"])
                .arg(root().join("scripts/lib/rust_warnings.sh"))
                .arg(cargo);
            shell
        }
        By::AnybodyElse => Command::new(cargo),
    };
    command
        .args(words)
        .arg("--target-dir")
        .arg(probe.join(target))
        .current_dir(probe)
        .env(
            "RUSTC",
            cargo.with_file_name(format!("rustc{}", std::env::consts::EXE_SUFFIX)),
        )
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_INCREMENTAL", "0")
        .env("RUSTC_WRAPPER", "")
        .env("RUSTC_WORKSPACE_WRAPPER", "");
    for name in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_BUILD_RUSTFLAGS",
        "CARGO_BUILD_WARNINGS",
        "CARGO_BUILD_TARGET",
        // A compile cache hashes it, so no two directories would share a compile.
        "CARGO_TARGET_DIR",
    ] {
        command.env_remove(name);
    }
    without_the_runs_sccache(&mut command);
    for (name, value) in given {
        command.env(name, value);
    }
    let out = command.output().expect("cargo runs");
    Ran {
        ok: out.status.success(),
        said: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

/// `command` with nothing that names the server, store or mode of a compile cache
/// this run has.
fn without_the_runs_sccache(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("SCCACHE_") {
            command.env_remove(name);
        }
    }
}

#[test]
fn a_warning_of_a_member_is_refused_by_a_check_and_shown_to_anybody_else() {
    let probe = probe(WARNS, "");
    let dir = probe.path();

    let check = cargo(By::ACheck, dir, "target", &["check"], &[]);
    assert!(
        !check.ok,
        "a check took a crate that warns:\n{}",
        check.said
    );
    assert!(check.said.contains(REFUSED), "{}", check.said);
    assert!(check.said.contains(WARNED), "{}", check.said);

    let other = cargo(By::AnybodyElse, dir, "other", &["check"], &[]);
    assert!(
        other.ok && other.said.contains(SHOWN),
        "a build that is no check of this repository is shown the warning and goes on:\n{}",
        other.said
    );

    // The one setting cargo reads before the environment, by which a caller
    // under a check has its warnings shown and nothing refused.
    let said = "build.warnings=\"warn\"";
    let shown = cargo(By::ACheck, dir, "target", &["--config", said, "check"], &[]);
    assert!(
        shown.ok && shown.said.contains(SHOWN),
        "cargo's command line did not win over the script's variable:\n{}",
        shown.said
    );
}

#[test]
fn a_warning_of_a_test_target_is_refused_before_a_test_runs() {
    let probe = probe(CLEAN, "");
    let dir = probe.path();
    put(
        dir,
        "tests/oracle.rs",
        "#[test]\nfn the_value_is_one() {\n    let unused = 0;\n    \
         assert_eq!(probe::value(), 1);\n}\n",
    );
    let words = ["test", "--test", "oracle"];

    let check = cargo(By::ACheck, dir, "target", &words, &[]);
    assert!(
        !check.ok && check.said.contains(REFUSED),
        "a check took a test target that warns:\n{}",
        check.said
    );
    assert!(
        !check.said.contains("running 1 test"),
        "the suite ran though its build was refused:\n{}",
        check.said
    );

    let other = cargo(By::AnybodyElse, dir, "other", &words, &[]);
    assert!(
        other.ok && other.said.contains("1 passed"),
        "the suite is sound, and only its warning is refused:\n{}",
        other.said
    );
}

/// A dependency the crate takes of a registry is another author's: its warnings
/// refuse nothing. One it takes by path is this checkout's, or stands in for it,
/// wherever its workspace is, and is refused like a member.
#[test]
fn a_warning_of_a_registry_dependency_refuses_nothing_and_one_taken_by_path_does() {
    let manifest = "[package]\nname = \"depended\"\nversion = \"1.0.0\"\nedition = \"2021\"\n";
    let calls = "pub fn value() -> u32 {\n    depended::value()\n}\n";

    let of_a_registry = probe(calls, "depended = \"1.0.0\"\n");
    let dir = of_a_registry.path();
    put(
        dir,
        ".cargo/config.toml",
        "[source.crates-io]\nreplace-with = \"kept\"\n\n[source.kept]\ndirectory = \"kept\"\n",
    );
    put(dir, "kept/depended/Cargo.toml", manifest);
    put(dir, "kept/depended/src/lib.rs", WARNS);
    put(dir, "kept/depended/.cargo-checksum.json", "{\"files\":{}}");
    let check = cargo(By::ACheck, dir, "target", &["check"], &[]);
    assert!(
        check.ok,
        "a warning of a registry's crate refused a build:\n{}",
        check.said
    );

    let elsewhere = tempdir().expect("a directory");
    put(elsewhere.path(), "Cargo.toml", manifest);
    put(elsewhere.path(), "src/lib.rs", WARNS);
    let by_path = probe(
        calls,
        &format!("depended = {{ path = {:?} }}\n", elsewhere.path()),
    );
    let check = cargo(By::ACheck, by_path.path(), "target", &["check"], &[]);
    assert!(
        !check.ok && check.said.contains(REFUSED),
        "a crate taken by path warned and the build was taken:\n{}",
        check.said
    );
}

/// The compile of a crate that warned is kept, by cargo in its target directory
/// and by a compile cache beside it. A build either of them answers prints the
/// warning that was kept with it, and is refused as the one that compiled.
#[test]
fn a_build_that_is_kept_is_refused_as_the_one_that_made_it() {
    let probe = probe(WARNS, "");
    let dir = probe.path();
    let refused = |ran: &Ran, what: &str| {
        assert!(
            !ran.ok && ran.said.contains(REFUSED) && ran.said.contains(WARNED),
            "{what}:\n{}",
            ran.said
        );
    };

    let first = cargo(By::ACheck, dir, "target", &["check"], &[]);
    refused(&first, "the build that compiled was taken");
    let kept = cargo(By::ACheck, dir, "target", &["check"], &[]);
    refused(&kept, "the build cargo had kept was taken");
    assert!(
        first.said.contains("Checking probe") && !kept.said.contains("Checking probe"),
        "the second build was to be answered by the first:\n{}",
        kept.said
    );
    // The same of a build anybody else made there: no flag tells the two apart.
    let other = cargo(By::AnybodyElse, dir, "other", &["check"], &[]);
    assert!(other.ok, "{}", other.said);
    let after = cargo(By::ACheck, dir, "other", &["check"], &[]);
    refused(&after, "a check took what another build had kept");
    assert!(
        !after.said.contains("Checking probe"),
        "a check compiled again what a build without its setting had compiled:\n{}",
        after.said
    );

    // A compile cache, answering a build in a target directory of its own.
    let cache = StandInCache::new(dir);
    for (target, compiled) in [("cached-a", 1), ("cached-b", 1)] {
        let ran = cargo(
            By::ACheck,
            dir,
            target,
            &["check"],
            &[("RUSTC_WRAPPER", cache.program.as_os_str())],
        );
        refused(&ran, "a build through a compile cache was taken");
        assert_eq!(cache.compiled(), compiled, "{target}: {}", ran.said);
    }
    if let Some(sccache) = Sccache::of_this_run(dir) {
        for target in ["sccache-a", "sccache-b"] {
            let ran = cargo(By::ACheck, dir, target, &["check"], &sccache.given());
            refused(&ran, "a build through sccache was taken");
        }
        assert!(
            sccache.hits() >= 1,
            "sccache answered no compile of the second build, so the case above says nothing \
             of a kept one: {}",
            sccache.stats()
        );
    }
}

/// A compile cache of one crate: it compiles the probe once, keeps what the
/// compiler wrote and printed, and hands both to every later call, as sccache
/// does. Any other call goes to the compiler.
struct StandInCache {
    program: PathBuf,
    kept: PathBuf,
}

impl StandInCache {
    fn new(dir: &Path) -> StandInCache {
        let (program, kept) = (dir.join("cache.sh"), dir.join("cache"));
        put(
            dir,
            "cache.sh",
            &format!(
                r#"#!/bin/sh
case " $* " in *" --crate-name probe "*) ;; *) exec "$@" ;; esac
kept='{}'
out='' before=''
for word in "$@"; do
    [ "$before" = --out-dir ] && out="$word"
    before="$word"
done
if [ ! -d "$kept/out" ]; then
    mkdir -p "$kept"
    "$@" 2>"$kept/stderr" || exit $?
    cp -R "$out" "$kept/out"
    echo compiled >>"$kept/compiles"
fi
cp "$kept/out"/* "$out/"
cat "$kept/stderr" >&2
"#,
                kept.display()
            ),
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
        }
        StandInCache { program, kept }
    }

    fn compiled(&self) -> usize {
        fs::read_to_string(self.kept.join("compiles")).map_or(0, |text| text.lines().count())
    }
}

/// The compile cache this run itself compiles through, where it is sccache, with
/// a server and a store of its own: the run's are not asked and not filled.
struct Sccache {
    program: PathBuf,
    store: PathBuf,
    settings: PathBuf,
    port: String,
}

impl Sccache {
    fn of_this_run(dir: &Path) -> Option<Sccache> {
        let program = PathBuf::from(std::env::var_os("RUSTC_WRAPPER")?);
        if program.file_stem() != Some(OsStr::new("sccache")) {
            return None;
        }
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .and_then(|listener| listener.local_addr())
            .expect("a port of this machine")
            .port()
            .to_string();
        put(dir, "sccache.toml", "");
        Some(Sccache {
            program,
            store: dir.join("sccache"),
            settings: dir.join("sccache.toml"),
            port,
        })
    }

    /// What a cargo that compiles through it is given.
    fn given(&self) -> Vec<(&str, &OsStr)> {
        vec![
            ("RUSTC_WRAPPER", self.program.as_os_str()),
            ("SCCACHE_DIR", self.store.as_os_str()),
            ("SCCACHE_CONF", self.settings.as_os_str()),
            ("SCCACHE_SERVER_PORT", OsStr::new(&self.port)),
            ("SCCACHE_IDLE_TIMEOUT", OsStr::new("60")),
        ]
    }

    fn asked(&self, word: &str) -> String {
        let mut command = Command::new(&self.program);
        command.arg(word).arg("--stats-format=json");
        without_the_runs_sccache(&mut command);
        for (name, value) in self.given() {
            command.env(name, value);
        }
        let out = command.output().expect("sccache runs");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn stats(&self) -> String {
        self.asked("--show-stats")
    }

    fn hits(&self) -> u64 {
        let stats: serde_json::Value = serde_json::from_str(&self.stats()).expect("JSON");
        stats["stats"]["cache_hits"]["counts"]
            .as_object()
            .map_or(0, |counts| {
                counts.values().filter_map(serde_json::Value::as_u64).sum()
            })
    }
}

impl Drop for Sccache {
    fn drop(&mut self) {
        self.asked("--stop-server");
    }
}
