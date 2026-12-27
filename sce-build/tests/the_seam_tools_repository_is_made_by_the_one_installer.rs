// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The repositories tools/bazel/seam_tools.bzl makes of what the judge of seams runs
// and reads beside the tree (docs/adr/0238, order step 3), held to the judge
// without running Bazel. What is installed, where and by what arguments is the JSON
// that file decodes; what is judged here is that it says what the judge and the
// installer say:
//
// - it installs each tool the judge of seams runs and each Rust release one runs on,
//   and no other, by the scripts that install them anywhere else
//   (`the_repository_holds_each_tool_the_judge_of_seams_runs`);
// - the installer, run as the rule runs it, puts a tool where the judge given that
//   directory looks (`the_judge_finds_a_tool_the_rule_installs`);
// - the packages of a lock are read as a reader of TOML reads them
//   (`the_packages_of_the_lock_are_the_ones_the_rule_fetches`);
// - the module makes both repositories
//   (`the_module_makes_both_repositories`).
//
// That Bazel makes them so, and that the tools of the repository reach a verdict, is
// the gate `formal-seams`'s to judge. The tools are pinned for Linux.
#![cfg(target_os = "linux")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::formal::seams::{checkers, Lane};
use sce_build::formal::toolchain::{self, KaniPin};
use sce_build::formal::tools::Tools;
use serde::Deserialize;

/// The file of the rules, the reader of a lock beside it, and the lock.
const RULES: &str = "tools/bazel/seam_tools.bzl";
const READER: &str = "tools/bazel/locked_packages.sh";
const LOCK: &str = "Cargo.lock";

/// What opens and closes the JSON text the rules decode.
const JSON_OPENS: &str = "SEAM_TOOLS = json.decode(\"\"\"";
const JSON_CLOSES: &str = "\"\"\"";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// One kind of what the repository holds: whose pins, by what script, which files that
/// script runs for one, where, and what the script is given.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Installed {
    of: Vec<String>,
    script: String,
    runs: Vec<String>,
    place: String,
    arguments: Vec<String>,
    environment: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    pins: String,
    kept: String,
    releases: Installed,
    tools: Installed,
    /// The tools a proof in each lane runs.
    lanes: BTreeMap<String, BTreeSet<String>>,
}

fn declaration() -> Declaration {
    let text = read(RULES);
    let start = text
        .find(JSON_OPENS)
        .unwrap_or_else(|| panic!("{RULES} decodes no JSON text"))
        + JSON_OPENS.len();
    let end = start
        + text[start..]
            .find(JSON_CLOSES)
            .unwrap_or_else(|| panic!("{RULES} does not close its JSON text"));
    serde_json::from_str(&text[start..end])
        .unwrap_or_else(|e| panic!("{RULES} holds no declaration of the tools: {e}"))
}

/// `text` with each `{name}` of `values` given its value, as the rules give it.
fn filled(text: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(text.to_string(), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

/// The file a label of this module names, which is of the package that holds it.
fn labelled(label: &str) -> PathBuf {
    let (package, name) = label
        .strip_prefix("//")
        .and_then(|label| label.split_once(':'))
        .unwrap_or_else(|| panic!("{label} is no label of a file of this module"));
    let package = repo_root().join(package);
    assert!(
        package.join("BUILD.bazel").is_file(),
        "{label}: its package has no build file"
    );
    package.join(name)
}

/// The pins, as the file a rule reads spells them.
fn pins() -> serde_json::Value {
    serde_json::from_str(toolchain::TOOLCHAIN_JSON).expect("the pins are JSON")
}

/// The text of the procedure the judge carries under `name`, a path beside the
/// installer.
fn procedure(name: &str) -> &'static str {
    toolchain::PROCEDURES
        .iter()
        .find(|(kept, _)| *kept == name)
        .unwrap_or_else(|| panic!("the judge carries no {name}"))
        .1
}

/// Turns red if the judge of seams runs a tool the repository does not hold, if it
/// holds a tool no judgement of a seam runs, if a lane's target holds other tools than
/// a proof in it runs, if a tool's Rust release is left out, or if anything is installed
/// by another script than the one that installs it on a machine, or if the procedure
/// that script runs for a tool is one the rule does not name, so that a change of it
/// leaves the repository as it was.
#[test]
fn the_repository_holds_each_tool_the_judge_of_seams_runs() {
    let declared = declaration();
    let of_rust = Lane::Rust {
        krate: String::new(),
        ty: String::new(),
    };
    let of_c = Lane::C11 {
        prefix: String::new(),
        sources: Vec::new(),
        include: Vec::new(),
    };
    let run: BTreeSet<&str> = [&of_rust, &of_c]
        .iter()
        .flat_map(|lane| checkers(lane, true).split(','))
        .collect();
    let held: BTreeSet<&str> = declared.tools.of.iter().map(String::as_str).collect();
    assert_eq!(held, run);
    let of_each_lane: BTreeMap<String, BTreeSet<String>> = [&of_rust, &of_c]
        .iter()
        .map(|lane| {
            let tools = checkers(lane, true).split(',').map(str::to_string);
            (lane.name().to_string(), tools.collect())
        })
        .collect();
    assert_eq!(
        declared.lanes, of_each_lane,
        "a proof is given the tools of its lane"
    );

    let pins = pins();
    let on_a_release: BTreeSet<&str> = run
        .iter()
        .copied()
        .filter(|tool| pins[*tool].get("toolchain").is_some())
        .collect();
    let released: BTreeSet<&str> = declared.releases.of.iter().map(String::as_str).collect();
    assert_eq!(released, on_a_release);

    let same = |label: &str, text: &str| {
        let path = labelled(label);
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            text,
            "{label} is not what the judge carries"
        );
    };
    same(&declared.tools.script, toolchain::INSTALLER);
    same(&declared.pins, toolchain::TOOLCHAIN_JSON);
    assert_eq!(
        labelled(&declared.pins).parent(),
        labelled(&declared.tools.script).parent(),
        "the installer reads the pins beside it"
    );
    for tool in &declared.tools.of {
        let runs: Vec<String> = declared
            .tools
            .runs
            .iter()
            .map(|label| filled(label, &[("tool", tool.as_str())]))
            .collect();
        assert_eq!(
            runs,
            [format!("//:tools/formal/install/{tool}.sh")],
            "the installer runs the procedure of the tool, and that one runs no other file"
        );
        same(&runs[0], procedure(&format!("install/{tool}.sh")));
    }
    assert!(labelled(&declared.releases.script).is_file());
    assert_eq!(declared.releases.runs, Vec::<String>::new());
}

/// The rule's run of the installer over a stand-in for the bundle of Kani, admitted by
/// a pin of its own, with the release it runs on where the rule puts one. Turns red if
/// the place the rule gives a tool or a release is not where the judge looks for it, if
/// Kani is linked to another release than the repository's, or if the installer is
/// given arguments it does not take.
#[test]
fn the_judge_finds_a_tool_the_rule_installs() {
    let declared = declaration();
    let dir = tempfile::tempdir().expect("a directory");
    let dir = dir.path();
    let put = |path: PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().expect("a directory")).expect("made");
        std::fs::write(path, text).expect("written");
    };

    let (version, release) = ("0.0.0", "nightly-2000-01-01");
    let bundle = dir.join("released").join(format!("kani-{version}"));
    for program in ["kani-driver", "kani-compiler", "cbmc"] {
        put(bundle.join("bin").join(program), "#!/bin/sh\n");
    }
    put(
        bundle.join("rust-toolchain-version"),
        &format!("{release}-x86_64-unknown-linux-gnu"),
    );
    let archive = dir.join("kani.tar.gz");
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(dir.join("released"))
        .arg(format!("kani-{version}"))
        .status()
        .expect("tar runs");
    assert!(packed.success(), "the bundle is made");
    let pin = KaniPin {
        version: version.to_string(),
        toolchain: release.to_string(),
        url: format!("file://{}", archive.display()),
        sha256: toolchain::sha256_of(&archive).expect("read"),
    };

    // The installer and the procedures it runs beside pins of their own, as the rule
    // finds them beside the tree's.
    let script = dir.join("installer/install_tool.sh");
    put(script.clone(), toolchain::INSTALLER);
    for (name, text) in toolchain::PROCEDURES {
        put(dir.join("installer").join(name), text);
    }
    put(
        dir.join("installer/toolchain.json"),
        &format!(
            "{{\n  \"kani\": {}\n}}\n",
            serde_json::to_string(&pin).expect("JSON")
        ),
    );

    let repository = dir.join("repository");
    let kept = repository.join(&declared.kept);
    let place = |installed: &Installed| {
        kept.join(filled(
            &installed.place,
            &[
                ("tool", "kani"),
                ("version", version),
                ("toolchain", release),
            ],
        ))
    };
    std::fs::create_dir_all(place(&declared.releases).join("lib")).expect("made");
    let at = place(&declared.tools);
    std::fs::create_dir_all(&at).expect("made");
    let scratch = repository.join("scratch");
    let (home, shown, aside) = (
        repository.display().to_string(),
        at.display().to_string(),
        scratch.display().to_string(),
    );
    let values = [
        ("home", home.as_str()),
        ("place", shown.as_str()),
        ("scratch", aside.as_str()),
        ("tool", "kani"),
        ("version", version),
        ("toolchain", release),
    ];
    let ran = Command::new("bash")
        .arg(&script)
        .args(
            declared
                .tools
                .arguments
                .iter()
                .map(|argument| filled(argument, &values)),
        )
        .envs(
            declared
                .tools
                .environment
                .iter()
                .map(|(name, value)| (name, filled(value, &values))),
        )
        .output()
        .expect("bash runs");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );

    let tools = Tools::declared(&kept).expect("the tools");
    let found = toolchain::admitted_kani(&tools, &pin).expect("the judge finds it");
    assert_eq!(found, at.join("bin/kani"));
    assert_eq!(tools.rust(release), place(&declared.releases));

    // The other two are laid out as this one is.
    let pinned = toolchain::pinned();
    for (tool, version, expected) in [
        (
            "verus",
            pinned.verus.version.as_str(),
            tools.verus(&pinned.verus),
        ),
        (
            "cbmc",
            pinned.cbmc.version.as_str(),
            tools.cbmc(&pinned.cbmc),
        ),
    ] {
        let place = filled(
            &declared.tools.place,
            &[("tool", tool), ("version", version)],
        );
        assert_eq!(kept.join(place), expected);
    }
}

/// Turns red if the reader the rule runs leaves a package of crates.io out, reads one
/// of the tree as one, or gives one another version or checksum than the lock's.
#[test]
fn the_packages_of_the_lock_are_the_ones_the_rule_fetches() {
    let ran = Command::new("bash")
        .arg(repo_root().join(READER))
        .arg(repo_root().join(LOCK))
        .output()
        .expect("bash runs");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let fetched: Vec<String> = String::from_utf8(ran.stdout)
        .expect("text")
        .lines()
        .map(str::to_string)
        .collect();

    let lock: toml::Table = read(LOCK).parse().expect("the lock is TOML");
    let held: Vec<String> = lock["package"]
        .as_array()
        .expect("the lock holds packages")
        .iter()
        .filter(|package| {
            package.get("source").and_then(toml::Value::as_str)
                == Some("registry+https://github.com/rust-lang/crates.io-index")
        })
        .map(|package| {
            ["name", "version", "checksum"]
                .map(|field| package[field].as_str().expect("a text"))
                .join(" ")
        })
        .collect();
    assert!(
        !held.is_empty(),
        "the workspace takes packages of crates.io"
    );
    assert_eq!(fetched, held);
}

/// Turns red if the module no longer makes the repositories, or makes the one of the
/// packages from another lock than the workspace's.
#[test]
fn the_module_makes_both_repositories() {
    let module = read("MODULE.bazel");
    for expected in [
        "sce_seam_tools(name = \"sce_seam_tools\")",
        "sce_seam_packages(\n    name = \"sce_seam_packages\",\n    lock = \"//:Cargo.lock\",\n)",
    ] {
        assert!(
            module.contains(expected),
            "MODULE.bazel holds no {expected}"
        );
    }
}
