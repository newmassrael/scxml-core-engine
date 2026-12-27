// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A run of a model checker is made once for what it reads (docs/adr/0250). What is held here, over
//! the gate script and the keeper as they are and a checker that only says it was started:
//!   * a run is named by the text it reads: a header moves the runs that read it and no other, and
//!     a comment, a line that moved and the directory the gate works in move none;
//!   * what the store answers is judged by the gate of the day, with no run of the checker;
//!   * a run that ended in no answer is not kept, and a record that is not whole is not read;
//!   * a run made again that answers otherwise is red and drops the store;
//!   * what a pull request's run left is not read, and what the parts of a run of main left that
//!     never joined them is;
//!   * the lane's one writer of the store runs on main and for no pull request.
#![cfg(unix)]

use sce_repository_tests as common;

use common::executable::install_executable;
use common::probe_gate;
use sce_gen_toolchain::toolchain;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::{Command, Output};

/// What the gate reads of the repository beside the sources it judges.
const SCRIPTS: [&str; 7] = [
    "scripts/gates/genmc-queue.sh",
    "scripts/gates/lib.sh",
    "scripts/lib/cachedir_tag.sh",
    "scripts/lib/kept_runs.py",
    "scripts/lib/reproducible_paths.sh",
    "scripts/lib/rust_warnings.sh",
    "scripts/lib/sce_build_jobs.sh",
];

/// Every ordering the C mutants weaken, each once.
const HOST_ATOMICS: &str = "\
__atomic_load_n(p0, __ATOMIC_ACQUIRE)
__atomic_load_n(p0, __ATOMIC_SEQ_CST)
__atomic_store_n(p0, p1, __ATOMIC_SEQ_CST)
__atomic_store_n(p0, p1, __ATOMIC_RELEASE)
(p0, p1, p2, 0, __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)
__atomic_fetch_add(p0, p1, __ATOMIC_ACQ_REL)
__atomic_fetch_or(p0, p1, __ATOMIC_ACQ_REL)
__atomic_thread_fence(__ATOMIC_SEQ_CST)
__atomic_thread_fence(__ATOMIC_ACQUIRE)
__atomic_thread_fence(__ATOMIC_RELEASE)
";

/// The same of the C++ mutants, in one of the headers they rewrite.
const QUEUE_HEADER: &str = "\
compare_exchange_weak(std::memory_order_acq_rel, std::memory_order_acquire)
store(std::memory_order_release)
load(std::memory_order_seq_cst)
atomic_thread_fence(std::memory_order_acquire)
atomic_thread_fence(std::memory_order_release)
";

const QUEUE_HEADER_AT: &str = "backends/cpp/forge-runtime/include/sce/forge/queue.h";

/// GenMC's place taken: it says it was started, finds an error in the mutant the C harness
/// requires, and says it explored $EXPLORED executions. With $BROKEN set it ends as GenMC does on
/// an internal failure, which is no answer.
const CHECKER: &str = r#"#!/usr/bin/env bash
echo "$*" >>"$STARTED"
echo "Transformation complete"
if [ -n "${BROKEN:-}" ]; then
    echo "Internal check failed: it != result.end()"
    exit 3
fi
echo "Number of complete executions explored: ${EXPLORED:-3}"
case "$*" in
    *_load_acquire*) echo "Error: Non-atomic race!"; exit 42 ;;
esac
echo "(1, 1): THREAD_CREATE [thread 2]"
echo "No errors were detected."
"#;

/// GitHub's command line's place taken: the runs of the workflow, what each left, and a download
/// that says what it was asked for.
const PLATFORM: &str = r#"#!/usr/bin/env bash
set -eu
case "$1 $2" in
    "api "*/workflows/lane.yml/runs*) cat "$PLATFORM/runs.json" ;;
    "api "*/artifacts*) id="${2#*/runs/}"; cat "$PLATFORM/${id%%/*}.json" ;;
    "run download") mkdir -p "$9"; echo "$3 $7" >"$9/from" ;;
    *) echo "asked for $*" >&2; exit 1 ;;
esac
"#;

/// The status a program ended with, and what it said.
type Ended = (Option<i32>, String);

fn ended(out: &Output) -> Ended {
    let said = [&out.stdout, &out.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned());
    (out.status.code(), said.concat())
}

/// A checkout that holds the gate, its libraries and one harness of each language.
struct Checkout {
    dir: tempfile::TempDir,
    cc: PathBuf,
}

impl Checkout {
    /// Nothing where this machine has no preprocessor to name a run by.
    fn new() -> Option<Self> {
        let checkout = Self {
            dir: tempfile::tempdir().expect("tempdir"),
            cc: toolchain::require_or_skip("cc", "read the text a run of the checker is named by")?,
        };
        for script in SCRIPTS {
            let text = std::fs::read_to_string(common::repository::root().join(script))
                .unwrap_or_else(|e| panic!("read {script}: {e}"));
            checkout.write(script, &text);
        }
        for (path, text) in [
            ("scripts/install_genmc.sh", "GENMC_REV=\"v1\"\n"),
            (
                "backends/c/forge-runtime/tests/genmc/ring.c",
                "/* THREADS: 1 */\n/* REQUIRED: load_acquire */\n\
                 #include \"../conformance/sce_atomic_host.c\"\n#include \"sce/ring.h\"\n\
                 fail(__FILE__, __LINE__)\n",
            ),
            (
                "backends/c/forge-runtime/tests/conformance/sce_atomic_host.c",
                HOST_ATOMICS,
            ),
            ("backends/c/forge-runtime/include/sce/ring.h", "ring\n"),
            ("backends/c/runtime/include/sce/text.h", "text\n"),
            (
                "backends/cpp/forge-runtime/tests/genmc/ring.cpp",
                "/* THREADS: 1 */\n#include \"sce/forge/queue.h\"\nfail(__FILE__, __LINE__)\n",
            ),
            (
                "backends/cpp/forge-runtime/tests/genmc/genmc_cxx_shim.h",
                "shim\n",
            ),
            (QUEUE_HEADER_AT, QUEUE_HEADER),
            (
                "backends/cpp/forge-runtime/include/sce/forge/queue_segmented.h",
                "segmented\n",
            ),
            (
                "backends/cpp/forge-runtime/include/sce/forge/broadcast_log.h",
                "broadcast\n",
            ),
        ] {
            checkout.write(path, text);
        }
        install_executable(&checkout.place("genmc/bin/genmc"), CHECKER).expect("the checker");
        let init = Command::new("git")
            .args(["init", "-q"])
            .current_dir(checkout.dir.path())
            .status()
            .expect("run git");
        assert!(init.success(), "git init");
        Some(checkout)
    }

    /// Where a file of this checkout is, its directory made.
    fn place(&self, relative: &str) -> PathBuf {
        let path = self.dir.path().join(relative);
        std::fs::create_dir_all(path.parent().expect("a file stands in a directory"))
            .expect("make the directory");
        path
    }

    fn write(&self, relative: &str, text: &str) {
        std::fs::write(self.place(relative), text).unwrap_or_else(|e| panic!("{relative}: {e}"));
    }

    fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(relative))
            .unwrap_or_else(|e| panic!("{relative}: {e}"))
    }

    fn remove(&self, relative: &str) {
        match std::fs::remove_dir_all(self.dir.path().join(relative)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!("{relative}: {e}"),
            _ => {}
        }
    }

    /// Replaces what a file says at one place.
    fn change(&self, relative: &str, from: &str, to: &str) {
        let text = self.read(relative);
        assert_eq!(text.matches(from).count(), 1, "{relative} says {from:?}");
        self.write(relative, &text.replace(from, to));
    }

    /// The gate over this checkout, at the lane's run `run`: it plans, or it makes `part`.
    fn gate(&self, run: &str, part: Option<u32>, env: &[(&str, &str)]) -> Ended {
        let mut gate = probe_gate::bash();
        gate.arg("scripts/gates/genmc-queue.sh")
            .current_dir(self.dir.path())
            .env("GENMC_ROOT", self.dir.path().join("genmc"))
            .env("GENMC_CLANG", &self.cc)
            .env("STARTED", self.dir.path().join("started"))
            .env("SCE_GENMC_QUEUE_KEPT", "tmp/kept")
            .env("SCE_KEPT_RUNS_AT", format!("{run},0123456789abcdef"))
            .envs(env.iter().copied());
        match part {
            Some(part) => gate.env("SCE_GENMC_QUEUE_PART", part.to_string()),
            None => gate.env_remove("SCE_GENMC_QUEUE_PART"),
        };
        ended(&gate.output().expect("run the gate"))
    }

    /// The keeper, as the lane's steps start it.
    fn keeper(&self, run: &str, arguments: &str) -> Ended {
        let out = Command::new("python3")
            .arg("scripts/lib/kept_runs.py")
            .args(arguments.split_whitespace())
            .current_dir(self.dir.path())
            .env("SCE_KEPT_RUNS_AT", format!("{run},0123456789abcdef"))
            .output()
            .expect("run the keeper");
        ended(&out)
    }

    /// How many times the checker was started.
    fn started(&self) -> usize {
        match std::fs::read_to_string(self.dir.path().join("started")) {
            Ok(text) => text.lines().count(),
            Err(_) => 0,
        }
    }

    /// The names of the runs a list of the plan holds.
    fn planned(&self, list: &str) -> BTreeSet<String> {
        self.read(&format!("tmp/kept/plan/{list}"))
            .lines()
            .map(|line| line[65..].to_owned())
            .collect()
    }

    /// The parts a plan shares its missing runs out into.
    fn parts(&self, plan: &str) -> Vec<u32> {
        serde_json::from_str(&self.read(&format!("{plan}/parts.json"))).expect("the parts are JSON")
    }

    /// One run of the lane: the gate plans, every part is made, and what they made is joined to the
    /// store, which the next run of the lane reads.
    fn lane(&self, run: &str, env: &[(&str, &str)]) -> Lane {
        for of_a_run in ["tmp/kept/plan", "tmp/kept/made"] {
            self.remove(of_a_run);
        }
        let plan = self.gate(run, None, env);
        let parts = self
            .parts("tmp/kept/plan")
            .into_iter()
            .map(|part| self.gate(run, Some(part), env))
            .collect();
        let join = self.keeper(
            run,
            "join --named tmp/kept/plan/named --into tmp/joined tmp/kept/store tmp/kept/made",
        );
        let says = self.keeper(run, "says --named tmp/kept/plan/named --store tmp/joined");
        self.remove("tmp/kept/store");
        std::fs::rename(
            self.dir.path().join("tmp/joined"),
            self.dir.path().join("tmp/kept/store"),
        )
        .expect("keep the store it joined");
        Lane {
            plan,
            parts,
            join,
            says,
        }
    }

    /// The records of the store.
    fn records(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(self.dir.path().join("tmp/kept/store"))
            .expect("the store")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.file_stem().is_some_and(|stem| stem.len() == 64))
            .collect();
        found.sort();
        found
    }
}

/// What each step of a run of the lane ended with.
struct Lane {
    plan: Ended,
    parts: Vec<Ended>,
    join: Ended,
    says: Ended,
}

impl Lane {
    fn is_green(&self) {
        for (code, said) in [&self.plan, &self.join, &self.says]
            .into_iter()
            .chain(&self.parts)
        {
            assert_eq!(*code, Some(0), "{said}");
        }
    }
}

/// The first run of a lane makes everything and the next one nothing, and a change makes the runs
/// that read it.
#[test]
fn a_run_is_made_once_for_the_text_it_reads() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    checkout.lane("1", &[]).is_green();
    let runs = checkout.planned("named");
    let of_cpp: BTreeSet<String> = runs
        .iter()
        .filter(|name| name.starts_with("ring.cpp"))
        .cloned()
        .collect();
    assert!(
        runs.contains("ring") && runs.contains("ring_load_acquire") && of_cpp.len() > 1,
        "{runs:?}"
    );
    assert_eq!(checkout.planned("missing"), runs);
    assert_eq!(checkout.started(), runs.len());
    // One record a run: a mutant that shared its harness's key would be answered by the harness.
    assert_eq!(
        checkout.records().len(),
        runs.len(),
        "{}",
        checkout.read("tmp/kept/plan/named")
    );

    // Nothing moved: nothing is made, and the lane says where each answer is from.
    let second = checkout.lane("2", &[]);
    second.is_green();
    assert!(second.parts.is_empty(), "{}", second.plan.1);
    let from = "ring_load_acquire: read, it was made at run 1, 0123456789, ";
    assert!(second.plan.1.contains(from), "{}", second.plan.1);
    let counted = format!("0 made, {} read, the oldest made on ", runs.len());
    assert!(second.says.1.contains(&counted), "{}", second.says.1);

    // A comment and a line that moved change nothing a run reads.
    checkout.change(QUEUE_HEADER_AT, "store(", "/* why */\n\nstore(");
    checkout.change(
        "backends/c/forge-runtime/tests/genmc/ring.c",
        "fail(",
        "/* why */\nfail(",
    );
    let third = checkout.lane("3", &[]);
    third.is_green();
    assert_eq!(checkout.planned("missing"), BTreeSet::new());
    assert_eq!(checkout.started(), runs.len(), "the checker was started");

    // A header moves the runs that read it, and one kept run is made again beside them.
    checkout.change(QUEUE_HEADER_AT, "store(", "publish(");
    let fourth = checkout.lane("4", &[]);
    fourth.is_green();
    assert_eq!(checkout.planned("missing"), of_cpp);
    assert_eq!(
        checkout.started(),
        runs.len() + of_cpp.len() + 1,
        "{}",
        fourth.plan.1
    );
    assert_eq!(
        checkout.records().len(),
        runs.len(),
        "the records of the text before the change are still kept"
    );
}

/// What is kept is the checker's output and not a verdict: a gate that asks more of it is red over
/// runs it did not make.
#[test]
fn a_kept_output_is_judged_by_the_gate_of_the_day() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    checkout.lane("1", &[]).is_green();
    let started = checkout.started();
    checkout.change(
        "scripts/gates/genmc-queue.sh",
        "(( got >= want ))",
        "(( got > want ))",
    );
    let next = checkout.lane("2", &[]);
    assert_eq!(next.plan.0, Some(1), "{}", next.plan.1);
    assert!(
        next.plan.1.contains("GenMC run(s) failed: ring ring.cpp"),
        "{}",
        next.plan.1
    );
    assert_eq!(checkout.started(), started, "the checker was started");
    assert_eq!(checkout.planned("missing"), BTreeSet::new());
}

/// GenMC ended by a failure of its own answered nothing: the part is red and leaves no record.
#[test]
fn a_run_with_no_answer_is_not_kept() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    let lane = checkout.lane("1", &[("BROKEN", "1")]);
    assert!(!lane.parts.is_empty(), "{}", lane.plan.1);
    for (code, said) in &lane.parts {
        assert_eq!(*code, Some(1), "{said}");
    }
    assert_eq!(checkout.records(), Vec::<PathBuf>::new());
    assert_eq!(lane.says.0, Some(1), "{}", lane.says.1);
    assert!(
        lane.says.1.contains("have no answer yet"),
        "{}",
        lane.says.1
    );
}

/// A record cut short is no record, and its run is made again.
#[test]
fn a_record_that_is_not_whole_is_not_read() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    checkout.lane("1", &[]).is_green();
    let started = checkout.started();
    let cut = &checkout.records()[0];
    let text = std::fs::read_to_string(cut).expect("the record");
    std::fs::write(cut, &text[..text.len() / 2]).expect("cut it");
    let next = checkout.lane("2", &[]);
    next.is_green();
    assert!(next.plan.1.contains("it is not whole"), "{}", next.plan.1);
    assert_eq!(checkout.planned("missing").len(), 1, "{}", next.plan.1);
    // That one, and the kept run made again beside it.
    assert_eq!(checkout.started(), started + 2);
}

/// A run made again that answers another thing than its record is a red that names both, and the
/// store starts from nothing: its key does not hold everything an answer is a function of.
#[test]
fn a_run_that_answers_otherwise_drops_the_store() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    checkout.lane("1", &[]).is_green();
    checkout.change(QUEUE_HEADER_AT, "store(", "publish(");
    let next = checkout.lane("2", &[("EXPLORED", "4")]);
    assert!(
        next.parts.iter().any(|(code, said)| *code == Some(1)
            && said.contains("the run did not answer what its record says")),
        "no part is red for it"
    );
    assert_eq!(next.join.0, Some(1), "{}", next.join.1);
    assert!(
        next.join.1.contains("explored: 3") && next.join.1.contains("explored: 4"),
        "{}",
        next.join.1
    );
    assert_eq!(checkout.records(), Vec::<PathBuf>::new());
    // The empty store says that it is the lane's: with nothing left under its name the reader
    // would take the one before it.
    assert!(checkout
        .read("tmp/kept/store/store.json")
        .contains("\"records\": 0"));

    checkout.lane("3", &[("EXPLORED", "4")]).is_green();
    assert_eq!(checkout.planned("missing"), checkout.planned("named"));
}

/// The missing runs are spread by the seconds they took last, the longest first, over the fewest
/// parts that hold them, and one never timed counts as the longest there is.
#[test]
fn the_missing_runs_are_shared_out_by_the_time_they_took() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    checkout.write("tmp/output", "output\n");
    for (name, seconds) in [("a", 1500), ("b", 1200), ("c", 600), ("d", 300)] {
        // Under another key than the plan asks for below: what the run reads has moved since.
        let (code, said) = checkout.keeper(
            "1",
            &format!(
                "keep --into tmp/store --key {:0>64} --name {name} --status 0 --seconds {seconds} \
                 --workers 1 --answer tmp/output --output tmp/output",
                format!("5{name}")
            ),
        );
        assert_eq!(code, Some(0), "{said}");
    }
    let shared = |names: &[&str]| -> Vec<String> {
        let missing: String = names
            .iter()
            .map(|name| format!("{name:0>64} {name}\n"))
            .collect();
        checkout.write("tmp/missing", &missing);
        checkout.remove("tmp/plan");
        let (code, said) = checkout.keeper(
            "2",
            "plan --missing tmp/missing --store tmp/store --into tmp/plan --part-seconds 1800 \
             --most-parts 3",
        );
        assert_eq!(code, Some(0), "{said}");
        checkout
            .parts("tmp/plan")
            .iter()
            .map(|part| {
                let runs = checkout.read(&format!("tmp/plan/part-{part}"));
                runs.lines().map(|line| &line[65..]).collect()
            })
            .collect()
    };
    assert_eq!(shared(&[]), Vec::<String>::new());
    assert_eq!(shared(&["d", "c"]), ["cd"]);
    assert_eq!(shared(&["a", "b", "c", "d"]), ["ad", "bc"]);
    // "n" was never made: 1500 seconds, and no more than the three parts there may be.
    assert_eq!(shared(&["d", "n", "a", "b", "c"]), ["ad", "n", "bc"]);
}

/// A lane that is judged by units, whose runs are not known before they are made, shares out units
/// by the seconds of all their runs, makes again the unit of a kept run beside them, and says which
/// unit no part judged to its end.
#[test]
fn the_units_that_lack_a_run_are_shared_out_and_each_is_judged_or_named() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    checkout.write("tmp/output", "output\n");
    for (key, unit, what, seconds) in [
        ("a", "A/A.cfg", "from Init", 1000),
        ("b", "A/A.cfg", "from Next", 800),
        ("c", "B/B.cfg", "from Init", 300),
    ] {
        let key = key.repeat(64);
        let (code, said) = checkout.keeper(
            "1",
            &format!(
                "keep --into tmp/store --key {key} --name NAME --status 0 --seconds {seconds} \
                 --workers 1 --answer tmp/output --output tmp/output"
            ),
        );
        assert_eq!(code, Some(0), "{said}");
        // The judge names a run by its unit and says the unit beside it.
        checkout.change(
            &format!("tmp/store/{key}.json"),
            "\"NAME\"",
            &format!("\"{unit}: {what}\", \"unit\": \"{unit}\""),
        );
    }
    checkout.write("tmp/missing", "- A/A.cfg\n- C/C.cfg\n");
    checkout.write(
        "tmp/named",
        &format!("{} B/B.cfg: from Init\n", "c".repeat(64)),
    );
    let (code, said) = checkout.keeper(
        "2",
        "plan --missing tmp/missing --read tmp/named --store tmp/store --into tmp/plan \
         --part-seconds 2400 --most-parts 3",
    );
    assert_eq!(code, Some(0), "{said}");
    // "C/C.cfg" was never made, and counts as long as "A/A.cfg", whose two runs are 1800 seconds.
    let parts: Vec<String> = ["1", "2"]
        .map(|part| checkout.read(&format!("tmp/plan/part-{part}")))
        .into();
    assert_eq!(parts, ["- A/A.cfg\n- B/B.cfg\n", "- C/C.cfg\n"], "{said}");
    let again = format!("tmp/plan/again/{}.json", "c".repeat(64));
    assert!(checkout.read(&again).contains("\"B/B.cfg\""), "{said}");

    // The part that held the third unit was cut before it had judged it.
    checkout.write("tmp/judged", "- A/A.cfg\n- B/B.cfg\n");
    let last = "says --named tmp/named --missing tmp/missing --store tmp/store --judged tmp/judged";
    let (code, said) = checkout.keeper("2", last);
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("0 made, 1 read"), "{said}");
    assert!(said.contains("1 have no answer yet: C/C.cfg\n"), "{said}");
    checkout.write("tmp/judged-by-another", "- C/C.cfg\n");
    let (code, said) = checkout.keeper("2", &format!("{last} --judged tmp/judged-by-another"));
    assert_eq!(code, Some(0), "{said}");
}

/// The store read is that of the last run of main that joined one, and beside it what the parts of
/// each later run of main left. A pull request's run is passed over, though its branch is called
/// main and its artifact is named as the store is.
#[test]
fn only_what_a_run_of_main_left_is_read() {
    let Some(checkout) = Checkout::new() else {
        return;
    };
    let mut runs = Vec::new();
    for (id, event, repository, left) in [
        (
            9,
            "push",
            "owner/repository",
            &["lane-part-2", "lane-part-1", "lane-plan"][..],
        ),
        (8, "pull_request", "stranger/repository", &["lane-kept"][..]),
        (
            7,
            "workflow_dispatch",
            "owner/repository",
            &["lane-kept", "lane-part-1"][..],
        ),
        (6, "push", "owner/repository", &["lane-kept"][..]),
    ] {
        runs.push(serde_json::json!({
            "id": id, "event": event, "head_branch": "main",
            "head_repository": {"full_name": repository},
        }));
        let artifacts: Vec<_> = left
            .iter()
            .map(|name| serde_json::json!({"name": name, "expired": false}))
            .collect();
        checkout.write(
            &format!("platform/{id}.json"),
            &serde_json::json!({ "artifacts": artifacts }).to_string(),
        );
    }
    checkout.write(
        "platform/runs.json",
        &serde_json::json!({ "workflow_runs": runs }).to_string(),
    );
    install_executable(&checkout.place("bin/gh"), PLATFORM).expect("the command line");
    let path = std::env::var_os("PATH").expect("a PATH");
    let places =
        std::iter::once(checkout.dir.path().join("bin")).chain(std::env::split_paths(&path));
    let out = Command::new("python3")
        .args([
            "scripts/lib/kept_runs.py",
            "fetch",
            "--workflow",
            "lane.yml",
        ])
        .args(["--lane", "lane", "--into", "tmp/from"])
        .current_dir(checkout.dir.path())
        .env("PATH", std::env::join_paths(places).expect("a PATH"))
        .env("PLATFORM", checkout.dir.path().join("platform"))
        .env("GITHUB_REPOSITORY", "owner/repository")
        .output()
        .expect("run the keeper");
    let (code, said) = ended(&out);
    assert_eq!(code, Some(0), "{said}");
    // The places are numbered, the oldest first, which is the order a join reads them in.
    let read = ["000", "001", "002"].map(|place| checkout.read(&format!("tmp/from/{place}/from")));
    assert_eq!(
        read,
        ["7 lane-kept\n", "9 lane-part-1\n", "9 lane-part-2\n"],
        "{said}"
    );
    assert!(!checkout.dir.path().join("tmp/from/003").exists(), "{said}");
}

/// The one job of each lane that leaves an artifact under the store's name runs on main, for no pull
/// request, and whatever the parts ended with.
#[test]
fn only_a_run_of_main_writes_the_store() {
    for lane in ["genmc-queue", "formal-models"] {
        only_a_run_of_main_writes_the_store_of(lane);
    }
}

fn only_a_run_of_main_writes_the_store_of(lane: &str) {
    let workflow = common::repository::root().join(format!(".github/workflows/{lane}.yml"));
    let text = std::fs::read_to_string(workflow).expect("the lane");
    let (_, jobs) = common::workflow::split_workflow(&text);
    let writers: Vec<&common::workflow::Job> = jobs
        .iter()
        .filter(|job| {
            job.steps.iter().any(|step| {
                let says = |what: &str| step.body.iter().any(|(_, line)| line.contains(what));
                says("actions/upload-artifact@") && says(&format!("name: {lane}-kept"))
            })
        })
        .collect();
    assert_eq!(writers.len(), 1, "the store of {lane} has one writer");
    let when = writers[0]
        .prelude
        .lines()
        .find_map(|line| line.trim().strip_prefix("if: "));
    assert_eq!(
        when,
        Some("${{ always() && github.ref == 'refs/heads/main' && github.event_name != 'pull_request' }}")
    );
}
