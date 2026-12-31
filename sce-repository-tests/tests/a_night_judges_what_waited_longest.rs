// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A night of the mutation rounds judges what was asked for longest ago, inside the minutes it is
//! given (docs/adr/0251, D3). What is held here, over `scripts/lib/mutation_page.py` as the lane
//! starts it:
//!   * over many nights of a corpus made up here, no night plans more than its minutes, and every
//!     casefile is asked for again within the nights its place in the line allows, whatever is
//!     red, whatever a push voids each day and whatever is added;
//!   * what has no green verdict takes half of a night and leaves the rest to what is green;
//!   * a casefile no night holds is named and makes the page red, and so is one that turned red
//!     where no push could have found it;
//!   * the page is what each run said, laid over in the order the runs were started, whichever
//!     ended first, and only runs of main say anything;
//!   * a run whose rounds could not judge is told from one that found every casefile red;
//!   * a casefile that left something of itself built is judged next, and with a build after each
//!     case until a push reaches it.
//!
//! What the lane's own step does with a night is `mutation_rounds_selection`'s.
#![cfg(unix)]

use sce_repository_tests as common;

use common::executable::install_executable;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;

/// GitHub's command line's place taken: the runs of the workflow, what each left, and the files of
/// each artifact.
const PLATFORM: &str = r#"#!/usr/bin/env bash
set -eu
case "$1 $2" in
    "api "*/workflows/lane.yml/runs*) cat "$PLATFORM/runs.json" ;;
    "api "*/artifacts*) id="${2#*/runs/}"; cat "$PLATFORM/${id%%/*}.json" ;;
    "run download") mkdir -p "$9"; cp "$PLATFORM/$3-$7/"* "$9/" ;;
    *) echo "asked for $*" >&2; exit 1 ;;
esac
"#;

/// The columns as rows were written before D2 added `left`, and as they are.
const HEADER: &str = "casefile\tverdict\tat\trun\tcommit\tminutes\tcases\topened\tshard\n";
const HEADER_NOW: &str =
    "casefile\tverdict\tat\trun\tcommit\tminutes\tcases\topened\tshard\tleft\n";

/// The time a day of the simulation starts: two digits of a month, one of a day.
fn day(number: u32) -> String {
    format!(
        "2026-{:02}-{:02}T00:00:00Z",
        number / 28 + 1,
        number % 28 + 1
    )
}

/// One casefile of the corpus made up here: its suite, its cases and the minutes a round of it
/// takes, with the build before its first case and without.
#[derive(Clone)]
struct Casefile {
    suite: u32,
    cases: u32,
    opening: u32,
    beside: u32,
    red: bool,
}

/// A runner no run was measured of, so its casefiles are priced by the model until some have run.
const RUNNER: &str = "gradle";
/// The cases a job of the corpus holds, and what the cost model says of a job and of a case.
const ROOM: u32 = 8;
const SETUP: u32 = 20;
const PER_CASE: u32 = 29;

impl Casefile {
    /// What the cost model says of the builds before its first cases.
    fn opened(&self) -> u32 {
        self.cases.div_ceil(ROOM) * SETUP
    }
}

/// A sequence that is the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, bound: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        u32::try_from((self.0 >> 33) % u64::from(bound)).expect("below a u32")
    }

    fn casefile(&mut self) -> Casefile {
        let cases = 1 + self.below(12);
        let beside = 1 + self.below(cases * PER_CASE);
        Casefile {
            suite: self.below(12),
            cases,
            opening: beside + self.below(40),
            beside,
            red: self.below(5) == 0,
        }
    }
}

/// One line of a page, as this test reads it.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    verdict: String,
    at: String,
    run: u32,
    minutes: u32,
}

/// A job of a matrix: the casefiles it holds and its slice.
type Job = (Vec<String>, String);

struct Lane {
    dir: tempfile::TempDir,
}

impl Lane {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("tempdir"),
        }
    }

    fn place(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.place(relative);
        std::fs::create_dir_all(path.parent().expect("a directory")).expect("make the directory");
        std::fs::write(path, text).unwrap_or_else(|e| panic!("{relative}: {e}"));
    }

    fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.place(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
    }

    /// The page tool, as the run `run` of the lane starts it in this place.
    fn tool(&self, run: u32, arguments: &str) -> (Option<i32>, String) {
        let path = std::env::var_os("PATH").expect("a PATH");
        let places = std::iter::once(self.place("bin")).chain(std::env::split_paths(&path));
        let out = Command::new("python3")
            .arg("-B")
            .arg(common::repository::root().join("scripts/lib/mutation_page.py"))
            .args(arguments.split_whitespace())
            .current_dir(self.dir.path())
            .env("SCE_KEPT_RUNS_AT", format!("{run},c{run}"))
            .env("PATH", std::env::join_paths(places).expect("a PATH"))
            .env("PLATFORM", self.place("platform"))
            .env("GITHUB_REPOSITORY", "owner/repository")
            .output()
            .expect("run the page tool");
        let said =
            [&out.stdout, &out.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned());
        (out.status.code(), said.concat())
    }

    /// The rows of a page or of a part, by casefile.
    fn rows(&self, relative: &str) -> BTreeMap<String, Row> {
        self.read(relative)
            .lines()
            .skip(1)
            .map(|line| {
                let columns: Vec<&str> = line.split('\t').collect();
                let row = Row {
                    verdict: columns[1].to_string(),
                    at: columns[2].to_string(),
                    run: columns[3].parse().expect("a run"),
                    minutes: columns[5].parse().expect("minutes"),
                };
                (columns[0].to_string(), row)
            })
            .collect()
    }

    /// The selection the gate would hand the lane for `corpus`.
    fn select(&self, corpus: &BTreeMap<String, Casefile>) {
        let lines: String = corpus
            .iter()
            .map(|(name, casefile)| {
                format!(
                    "{name}\t{RUNNER}\t{}\t{}\t{ROOM}\tsuite {}\t{SETUP}\t{PER_CASE}\n",
                    casefile.cases.div_ceil(ROOM),
                    casefile.cases,
                    casefile.suite
                )
            })
            .collect();
        self.write("selected", &lines);
    }

    /// The jobs the last `jobs` planned.
    fn jobs(&self) -> Vec<Job> {
        let matrix: serde_json::Value =
            serde_json::from_str(&self.read("round/matrix.json")).expect("a matrix");
        matrix["include"]
            .as_array()
            .expect("an array of jobs")
            .iter()
            .map(|job| {
                let text = |key: &str| job[key].as_str().expect("a text").to_string();
                let held = text("casefile").split(',').map(str::to_string).collect();
                (held, text("shard"))
            })
            .collect()
    }

    fn night(&self, run: u32, minutes: u32) -> (Vec<Job>, String) {
        let (code, said) = self.tool(
            run,
            &format!(
                "jobs --selected selected --into round --page page/page.tsv --minutes {minutes}"
            ),
        );
        assert_eq!(code, Some(0), "{said}");
        (self.jobs(), said)
    }

    /// Whether the page the tool leaves has every casefile on a night it fits.
    fn join(&self, run: u32, minutes: u32, sources: &str) -> (Option<i32>, String) {
        let ended = self.tool(
            run,
            &format!(
                "join --from page --corpus selected --minutes {minutes} --into joined \
                 --unasked unasked {sources}"
            ),
        );
        for file in ["page.tsv", "read"] {
            let text = self.read(&format!("joined/{file}"));
            self.write(&format!("page/{file}"), &text);
        }
        ended
    }

    /// Writes the page anew, a line a casefile, each asked for on its day and with its verdict.
    fn page(&self, rows: &[(&str, &str, u32, u32, u32)]) {
        let lines: String = rows
            .iter()
            .map(|(name, verdict, asked, minutes, cases)| {
                format!(
                    "{name}\t{verdict}\t{}\t1\tc1\t{minutes}\t{cases}\tyes\t-\n",
                    day(*asked)
                )
            })
            .collect();
        self.write("page/page.tsv", &format!("{HEADER}{lines}"));
        self.write("page/read", "1\n");
    }
}

/// A corpus of `names` of one case each and a suite of its own, every round 30 minutes.
fn plain(names: &[&str]) -> BTreeMap<String, Casefile> {
    (0..)
        .zip(names)
        .map(|(suite, name)| {
            let casefile = Casefile {
                suite,
                cases: 1,
                opening: 30,
                beside: 30,
                red: false,
            };
            (name.to_string(), casefile)
        })
        .collect()
}

/// Sixty nights of a corpus of casefiles of every size, a fifth of them red for ever, where a push
/// voids a tenth each day and a casefile is added every other. Every night is inside its minutes by
/// what each casefile took last, and by the cost model's where it never ran; and none waits more
/// nights than the whole corpus takes by that model, whichever kind it is.
#[test]
fn no_night_passes_its_minutes_and_no_casefile_waits_for_ever() {
    const MINUTES: u32 = 1500;
    let lane = Lane::new();
    let mut dice = Dice(20_261_228);
    let mut corpus: BTreeMap<String, Casefile> = (0..90)
        .map(|number| (format!("c{number:03}.cases"), dice.casefile()))
        .collect();
    let mut asked: BTreeMap<String, u32> = corpus.keys().map(|name| (name.clone(), 0)).collect();
    // Whether what a casefile took last is of a job from its start.
    let mut measured: BTreeMap<String, bool> = BTreeMap::new();
    let mut longest = 0;
    let mut greens = 0;
    lane.page(&[]);

    for night in 1..=60 {
        if night % 2 == 0 {
            let name = format!("a{night:03}.cases");
            corpus.insert(name.clone(), dice.casefile());
            asked.insert(name, night);
        }
        lane.select(&corpus);
        let before = lane.rows("page/page.tsv");
        let (jobs, said) = lane.night(night * 10, MINUTES);

        // What the rounds of the page took of what the model says of them, once eight say it.
        let (mut took, mut of, mut ran) = (0, 0, 0);
        for (name, row) in before.iter().filter(|(_, row)| row.minutes > 0) {
            took += row.minutes;
            of += corpus[name].cases * PER_CASE;
            of += if measured[name] {
                corpus[name].opened()
            } else {
                0
            };
            ran += 1;
        }
        if ran < 8 {
            (took, of) = (1, 1);
        }
        let share = |minutes: u32| (minutes * took).div_ceil(of);

        let mut planned = 0;
        let mut tonight: BTreeSet<&String> = BTreeSet::new();
        for (held, shard) in &jobs {
            let cases: u32 = held.iter().map(|name| corpus[name].cases).sum();
            assert!(
                held.len() == 1 || cases <= ROOM,
                "{held:?} is {cases} cases\n{said}"
            );
            for (place, name) in held.iter().enumerate() {
                let casefile = &corpus[name];
                if !tonight.insert(name) {
                    continue;
                }
                let model = casefile.cases * PER_CASE;
                let known = before.get(name).map_or(0, |row| row.minutes);
                planned += match (place, known, measured.get(name)) {
                    (0, 0, _) => share(casefile.opened() + model),
                    (0, known, Some(true)) => known,
                    (0, known, _) => known + SETUP,
                    (_, 0, _) => share(model),
                    (_, known, Some(true)) => known.min(share(model)),
                    (_, known, _) => known,
                };
                assert!(shard == "1/1" || held.len() == 1, "{held:?} {shard}");
            }
        }
        assert!(
            planned <= MINUTES,
            "night {night} plans {planned} minutes of {MINUTES}\n{said}"
        );
        assert!(!tonight.is_empty(), "night {night} judges nothing\n{said}");
        greens += tonight
            .iter()
            .filter(|name| before.get(**name).is_some_and(|row| row.verdict == "green"))
            .count();

        // Its rounds, one part a job, and then a push that ended the same day.
        let mut parts = String::new();
        for (number, (held, shard)) in jobs.iter().enumerate() {
            let of: u32 = shard
                .split_once('/')
                .expect("a slice")
                .1
                .parse()
                .expect("a count");
            let rows: String = held
                .iter()
                .enumerate()
                .map(|(place, name)| {
                    let casefile = &corpus[name];
                    let took = if place == 0 {
                        casefile.opening
                    } else {
                        casefile.beside
                    };
                    measured.insert(name.clone(), place == 0);
                    format!(
                        "{name}\t{}\t{}\t{}\tc\t{}\t{}\t{}\t{shard}\n",
                        if casefile.red { "red" } else { "green" },
                        day(night),
                        night * 10,
                        took.div_ceil(of),
                        casefile.cases,
                        if place == 0 { "yes" } else { "no" },
                    )
                })
                .collect();
            lane.write(
                &format!("part-{night}/{number}.tsv"),
                &format!("{HEADER}{rows}"),
            );
        }
        parts.push_str(&format!("part-{night} "));
        let voided: String = corpus
            .keys()
            .filter(|_| dice.below(10) == 0)
            .map(|name| {
                format!(
                    "{name}\tvoid\t{}\t{}\tc\t0\t1\tno\t-\n",
                    day(night),
                    night * 10 + 1
                )
            })
            .collect();
        lane.write(&format!("push-{night}/0.tsv"), &format!("{HEADER}{voided}"));
        parts.push_str(&format!("push-{night}"));
        let (code, said) = lane.join(night * 10, MINUTES, &parts);
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(lane.rows("page/page.tsv").len(), corpus.len(), "{said}");

        for name in tonight {
            longest = longest.max(night - asked[name]);
            asked.insert(name.clone(), night);
        }
        // The page of a casefile not yet asked for says the time of the join, which here is one of
        // no day of the simulation: the days are put in its place.
        let page: String = lane
            .read("page/page.tsv")
            .lines()
            .skip(1)
            .map(|line| {
                let columns: Vec<&str> = line.split('\t').collect();
                let at = day(asked[columns[0]]);
                [&columns[..2], &[at.as_str()], &columns[3..]]
                    .concat()
                    .join("\t")
                    + "\n"
            })
            .collect();
        lane.write("page/page.tsv", &format!("{HEADER}{page}"));
    }
    let waiting = asked
        .values()
        .map(|last| 60 - last)
        .max()
        .expect("a corpus");
    let whole: u32 = corpus
        .values()
        .map(|casefile| casefile.opened() + casefile.cases * PER_CASE)
        .sum();
    let nights = whole.div_ceil(MINUTES);
    assert!(
        longest.max(waiting) <= nights,
        "a casefile waited {longest} nights and one still waits {waiting}, where the whole corpus \
         is {nights}: {asked:?}"
    );
    assert!(
        greens > 100,
        "only {greens} green casefiles were judged again"
    );
}

/// What has no green verdict takes no more than half of a night while something green waits, but
/// for the one that waited longest of all, and what the green leave.
#[test]
fn the_red_and_the_unjudged_leave_half_of_a_night_to_the_green() {
    let lane = Lane::new();
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    lane.select(&plain(&names));
    let held = |jobs: Vec<Job>| -> Vec<String> { jobs.into_iter().flat_map(|job| job.0).collect() };

    // Two green ones that waited and six red ones: four of thirty minutes are a night.
    let red = |name: &'static str, asked| (name, "red", asked, 30, 1);
    let green = |name: &'static str, asked| (name, "green", asked, 30, 1);
    lane.page(&[
        red("a", 1),
        red("b", 2),
        green("g", 3),
        green("h", 4),
        red("c", 5),
        red("d", 6),
        red("e", 7),
        red("f", 8),
    ]);
    let (jobs, said) = lane.night(2, 120);
    assert_eq!(held(jobs), ["a", "b", "g", "h"], "{said}");
    assert!(
        said.contains(
            "4 of 8 casefile(s) in 4 job(s), 120 of 120 minutes: 0 had no verdict, 2 red"
        ),
        "{said}"
    );
    // What the green ones leave, the red ones take, in their turn.
    let (jobs, said) = lane.night(2, 180);
    assert_eq!(held(jobs), ["a", "b", "c", "g", "h", "d"], "{said}");
    // The one that waited longest is judged where half of a night would not hold it.
    let (jobs, said) = lane.night(2, 50);
    assert_eq!(held(jobs), ["a"], "{said}");
    // And a green one that waited longest is, before any that is red.
    lane.page(&[green("h", 1), red("a", 2), red("b", 3), red("c", 4)]);
    let (jobs, said) = lane.night(2, 30);
    assert_eq!(held(jobs), ["h"], "{said}");
    // A green one that was asked for lately is not judged again, whatever a night has left.
    let asked: Vec<_> = (1..)
        .zip(names)
        .map(|(day, name)| green(name, day))
        .collect();
    lane.page(&asked);
    let (jobs, said) = lane.night(2, 3000);
    assert_eq!(held(jobs), ["a", "b", "c", "d"], "{said}");
}

/// A job is filled with casefiles of its suite, at the cost of their cases alone, but with none
/// that was asked for lately.
#[test]
fn a_job_of_a_night_takes_those_of_its_suite_that_waited_too() {
    let lane = Lane::new();
    let mut corpus = plain(&["a", "b", "c", "d"]);
    for casefile in corpus.values_mut() {
        casefile.suite = 0;
    }
    lane.select(&corpus);
    // Forty minutes each with the build before them, and twenty-nine beside another.
    let asked = |name: &'static str, asked| (name, "green", asked, 40, 1);
    lane.page(&[asked("a", 1), asked("b", 2), asked("c", 3), asked("d", 4)]);
    let job = |names: &[&str]| -> Job {
        let names = names.iter().map(|name| name.to_string()).collect();
        (names, "1/1".to_string())
    };
    let (jobs, said) = lane.night(2, 70);
    assert_eq!(jobs, [job(&["a", "b"])], "{said}");
    assert!(said.contains("69 of 70 minutes"), "{said}");
    // The third would fit beside them, and was asked for lately.
    let (jobs, said) = lane.night(2, 100);
    assert_eq!(jobs, [job(&["a", "b"])], "{said}");
}

/// What never ran is priced by the share of the cost model that a real run of its runner took,
/// before eight of the page say another: the model is of the worst casefile, and by it alone a
/// night would take a third of its minutes.
#[test]
fn what_never_ran_is_priced_by_what_its_runner_took() {
    let lane = Lane::new();
    lane.page(&[]);
    for (runner, setup, per_case, asks) in [
        ("cargo", 20, 29, 17),
        ("ctest", 88, 62, 82),
        (RUNNER, 20, 29, 49),
    ] {
        let line = format!("a\t{runner}\t1\t1\t{ROOM}\ta suite\t{setup}\t{per_case}\n");
        lane.write("selected", &line);
        let (_, said) = lane.night(2, 1000);
        assert!(
            said.contains(&format!(" {asks} of 1000 minutes")),
            "{runner}: {said}"
        );
    }
}

/// A casefile whose rounds are longer than a night is in none, is named, and makes the page of
/// every night red: a wait nobody is told of would be one for ever.
#[test]
fn a_casefile_no_night_holds_is_named_and_makes_the_page_red() {
    let lane = Lane::new();
    lane.select(&plain(&["a", "b"]));
    lane.page(&[("a", "green", 1, 500, 1), ("b", "green", 2, 30, 1)]);
    let (jobs, said) = lane.night(2, 120);
    assert_eq!(jobs, [(vec!["b".to_string()], "1/1".to_string())], "{said}");
    let (code, said) = lane.join(2, 120, "round/rows");
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("cut each into casefiles that fit:\n\n- a\n"),
        "{said}"
    );
    let (code, said) = lane.join(2, 500, "round/rows");
    assert_eq!(code, Some(0), "{said}");
}

/// What a run says of a casefile is laid over the page in the order the runs were started.
#[test]
fn the_page_is_what_each_run_said_in_the_order_they_were_started() {
    let lane = Lane::new();
    let names = [
        "cut", "deferred", "green", "kept", "late", "new", "red", "sliced",
    ];
    lane.select(&plain(&names));
    let green = |name: &'static str| (name, "green", 1, 30, 1);
    lane.page(&[
        green("cut"),
        green("deferred"),
        green("gone"),
        green("green"),
        green("kept"),
        green("late"),
        green("red"),
        green("sliced"),
    ]);
    let row = |name: &str, verdict: &str, run: u32, minutes: u32, shard: &str| -> String {
        let at = day(run);
        format!("{name}\t{verdict}\t{at}\t{run}\tc{run}\t{minutes}\t1\tyes\t{shard}\n")
    };
    // A night asked for six, and one of its jobs was cut before it could say anything.
    let of_the_night: String = ["cut", "green", "late", "red", "sliced"]
        .map(|name| row(name, "none", 5, 0, "-"))
        .concat();
    lane.write("part/selected.tsv", &format!("{HEADER}{of_the_night}"));
    let judged = [
        row("green", "green", 5, 41, "1/1"),
        row("late", "green", 5, 42, "1/1"),
        row("red", "red", 5, 43, "1/1"),
        row("sliced", "green", 5, 20, "1/2"),
        row("sliced", "green", 5, 24, "2/2"),
    ];
    lane.write("part/0.tsv", &format!("{HEADER}{}", judged.concat()));
    // A push of a later commit reached two of them and judged one: it ended before the night did.
    let pushed = [
        row("late", "void", 6, 0, "-"),
        row("deferred", "void", 6, 0, "-"),
        row("late", "red", 6, 50, "1/1"),
    ];
    lane.write("push/0.tsv", &format!("{HEADER}{}", pushed.concat()));
    let (code, said) = lane.join(5, 3000, "push part");
    assert_eq!(code, Some(0), "{said}");

    let page = lane.rows("page/page.tsv");
    assert_eq!(page.keys().collect::<Vec<_>>(), names, "{said}");
    let told = |name: &str| {
        let row = &page[name];
        (row.verdict.as_str(), row.at.clone(), row.run, row.minutes)
    };
    // What it took is what its last whole round took, and a push's void keeps its place in the line.
    assert_eq!(told("cut"), ("none", day(5), 5, 30), "{said}");
    assert_eq!(told("deferred"), ("none", day(1), 6, 30), "{said}");
    assert_eq!(told("green"), ("green", day(5), 5, 41), "{said}");
    assert_eq!(told("kept"), ("green", day(1), 1, 30), "{said}");
    assert_eq!(told("late"), ("red", day(6), 6, 50), "{said}");
    assert_eq!(told("red"), ("red", day(5), 5, 43), "{said}");
    assert_eq!(told("sliced"), ("green", day(5), 5, 44), "{said}");
    assert_eq!((page["new"].verdict.as_str(), page["new"].run), ("none", 5));
    assert!(
        said.contains(&format!("- red, green at c1 on {}", &day(1)[..10])),
        "{said}"
    );
    assert!(said.contains("- cut, green at c1"), "{said}");
    assert_eq!(lane.read("page/read"), "1\n5\n");
    // Green to the last push and red at night. The other red one was voided by a push.
    assert_eq!(lane.read("unasked"), "c1\tred\n");

    // A slice that never ended leaves the casefile no verdict; one that is red makes it red.
    let slices = |verdict: &str, run: u32| row("sliced", verdict, run, 20, "1/2");
    lane.write("half/0.tsv", &format!("{HEADER}{}", slices("green", 7)));
    lane.join(7, 3000, "half");
    let page = lane.rows("page/page.tsv");
    let sliced = &page["sliced"];
    assert_eq!((sliced.verdict.as_str(), sliced.minutes), ("none", 44));
    lane.write("half/0.tsv", &format!("{HEADER}{}", slices("red", 8)));
    lane.join(8, 3000, "half");
    assert_eq!(lane.rows("page/page.tsv")["sliced"].verdict, "red");
}

/// A casefile the night found red, and no push had reached since it was green, is a defect of what
/// it declares where the selection does not name it for the paths since, and a round a push owed
/// where it does.
#[test]
fn a_red_no_push_could_have_found_is_a_defect_of_the_selection() {
    let lane = Lane::new();
    let selected = |names: &[&str]| -> String {
        lane.select(&plain(names));
        lane.read("selected")
    };
    let (some, none) = (selected(&["owed", "other"]), selected(&[]));
    lane.write("asked/c1", &some);
    lane.write("asked/c2", &none);
    let missed = "missed --unasked unasked --selected asked";
    lane.write("unasked", "c1\towed\nc1\tblind\nc2\tother\n");
    let (code, said) = lane.tool(9, missed);
    assert_eq!(code, Some(1), "{said}");
    let (of_push, of_selection) = said
        .split_once("no path that changed")
        .expect("a casefile the selection missed");
    assert!(of_push.contains("- owed (c1..c9)\n"), "{said}");
    assert!(!of_push.contains("blind"), "{said}");
    assert!(
        of_selection.contains("- blind (c1..c9)\n- other (c2..c9)\n"),
        "{said}"
    );

    lane.write("unasked", "c1\towed\n");
    let (code, said) = lane.tool(9, missed);
    assert_eq!(code, Some(0), "{said}");
}

/// A round that could not run is as red a job as one that found a mutant living, so what says that
/// the rounds judged is the count of verdicts, whatever they are: from 2026-12-28 to 30 five runs of
/// main had none, and were taken for bad days of the corpus.
#[test]
fn a_run_that_judged_nothing_is_told_from_one_that_found_every_casefile_red() {
    let lane = Lane::new();
    let row = |name: &str, verdict: &str, shard: &str| {
        format!("{name}\t{verdict}\t{}\t7\tc7\t9\t1\tyes\t{shard}\n", day(7))
    };
    let asked: String = ["a", "b", "c", "d"]
        .map(|name| row(name, "none", "-"))
        .concat();
    // A push says of what it reached that the verdict before is void, which is none.
    let asked = asked + &row("e", "void", "-");
    lane.write("parts/selected/selected.tsv", &format!("{HEADER}{asked}"));
    let ended = |judged: &[String]| {
        lane.write("parts/0/0.tsv", &format!("{HEADER}{}", judged.concat()));
        lane.tool(7, "answered --asked 4 parts/selected parts/0 parts/cut")
    };

    let red = |name: &str| row(name, "red", "1/1");
    let (code, said) = ended(&["a", "b", "c", "d"].map(red));
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("4 of the 4 casefile(s)"), "{said}");
    let (code, said) = ended(&[red("a"), row("b", "green", "1/1"), row("c", "none", "1/1")]);
    assert_eq!(code, Some(0), "half of them have a verdict: {said}");

    // Two slices are one casefile's.
    let (code, said) = ended(&[row("a", "green", "1/2"), row("a", "red", "2/2")]);
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("::error title=The mutation rounds judged almost nothing::1 of the 4 "),
        "{said}"
    );
    let (code, said) = ended(&["a", "b", "c", "d"].map(|name| row(name, "none", "1/1")));
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("::error title=The mutation rounds judged nothing::0 of the 4 "),
        "{said}"
    );
}

/// A casefile whose products were built otherwise after its last case has no verdict, keeps its
/// place in the line, is named with the product, and is handed to its job as one to build after
/// each case: by the night after, and by every one until a push reaches it.
#[test]
fn a_casefile_built_otherwise_is_judged_next_and_with_a_build_after_each_case() {
    let lane = Lane::new();
    lane.select(&plain(&["a", "b"]));
    lane.page(&[("a", "green", 1, 30, 1), ("b", "red", 2, 30, 1)]);
    let row = |verdict: &str, run: u32, shard: &str, left: &str| {
        format!(
            "{HEADER_NOW}a\t{verdict}\t{}\t{run}\tc{run}\t30\t1\tyes\t{shard}\t{left}\n",
            day(run)
        )
    };
    let after_each = |run: u32| -> Vec<(String, String)> {
        lane.night(run, 3000);
        let matrix: serde_json::Value =
            serde_json::from_str(&lane.read("round/matrix.json")).expect("a matrix");
        let jobs = matrix["include"].as_array().expect("an array of jobs");
        jobs.iter()
            .map(|job| {
                let text = |key: &str| job[key].as_str().expect("a text").to_string();
                (text("casefile"), text("after_each"))
            })
            .collect()
    };
    let jobs = |of_a: &str| -> Vec<(String, String)> {
        [("a", of_a), ("b", "")]
            .map(|(name, held)| (name.to_string(), held.to_string()))
            .to_vec()
    };
    assert_eq!(after_each(3), jobs(""));

    let left = "target/debug/liba.rlib build/b.o";
    lane.write("part/0.tsv", &row("none", 5, "1/1", left));
    let (_, said) = lane.join(5, 3000, "part");
    let page = lane.rows("page/page.tsv");
    assert_eq!(page["a"].verdict, "none", "{said}");
    assert_eq!(page["a"].at, day(1), "it lost its place in the line");
    assert!(
        said.contains("- a: target/debug/liba.rlib and 1 more\n"),
        "{said}"
    );
    assert_eq!(after_each(6), jobs("a"));

    // Judged so, it has its verdict and stays with what it was judged by.
    lane.write("part/0.tsv", &row("red", 6, "1/1", "-"));
    let (_, said) = lane.join(6, 3000, "part");
    let page = lane.rows("page/page.tsv");
    assert_eq!(
        (page["a"].verdict.as_str(), page["a"].at.as_str()),
        ("red", day(6).as_str()),
        "{said}"
    );
    assert!(said.contains("- a: target/debug/liba.rlib"), "{said}");
    assert!(after_each(7).contains(&("a".to_string(), "a".to_string())));

    // A push that reaches it is of other sources, and a round of that push says anew.
    lane.write("part/0.tsv", &row("void", 8, "-", "-"));
    let (_, said) = lane.join(8, 3000, "part");
    assert!(!said.contains("liba.rlib"), "{said}");
    assert!(after_each(9).contains(&("a".to_string(), String::new())));
}

/// The page read is the newest one a run of main left, with what every run it had not read said
/// since laid over it, one that was started before it among them. A pull request's run is passed
/// over, though its branch is called main and its artifact is named as the page is.
#[test]
fn only_what_runs_of_main_said_is_on_the_page() {
    let lane = Lane::new();
    let row = |name: &str, verdict: &str, run: u32| {
        format!(
            "{name}\t{verdict}\t{}\t{run}\tc\t30\t1\tyes\t1/1\n",
            day(run)
        )
    };
    let mut runs = Vec::new();
    for (id, event, repository, left) in [
        (
            9,
            "push",
            "owner/repository",
            &[("lane-part-0", "x", "red")][..],
        ),
        (
            8,
            "pull_request",
            "stranger/repository",
            &[("lane-kept", "x", "green"), ("lane-part-0", "y", "red")][..],
        ),
        (
            7,
            "schedule",
            "owner/repository",
            &[("lane-kept", "x", "green"), ("lane-part-0", "z", "red")][..],
        ),
        (
            6,
            "push",
            "owner/repository",
            &[("lane-part-0", "y", "green")][..],
        ),
        (
            5,
            "push",
            "owner/repository",
            &[("lane-part-0", "z", "red")][..],
        ),
        (
            4,
            "schedule",
            "owner/repository",
            &[("lane-kept", "z", "red")][..],
        ),
    ] {
        runs.push(serde_json::json!({
            "id": id, "event": event, "head_branch": "main",
            "head_repository": {"full_name": repository},
        }));
        let mut artifacts = Vec::new();
        for (artifact, name, verdict) in left {
            artifacts.push(serde_json::json!({"name": artifact, "expired": false}));
            let rows = format!("{HEADER}{}", row(name, verdict, id));
            lane.write(&format!("platform/{id}-{artifact}/page.tsv"), &rows);
            // The page of the seventh had read its own run and the two before it but the sixth.
            lane.write(&format!("platform/{id}-{artifact}/read"), "4\n5\n7\n");
        }
        let artifacts = serde_json::json!({ "artifacts": artifacts });
        lane.write(&format!("platform/{id}.json"), &artifacts.to_string());
    }
    let runs = serde_json::json!({ "workflow_runs": runs });
    lane.write("platform/runs.json", &runs.to_string());
    std::fs::create_dir_all(lane.place("bin")).expect("make the directory");
    install_executable(&lane.place("bin/gh"), PLATFORM).expect("the command line");

    let fetch = "fetch --workflow lane.yml --lane lane --into page";
    let (code, said) = lane.tool(10, fetch);
    assert_eq!(code, Some(0), "{said}");
    let page = lane.rows("page/page.tsv");
    let told: Vec<(&str, &str, u32)> = page
        .iter()
        .map(|(name, row)| (name.as_str(), row.verdict.as_str(), row.run))
        .collect();
    assert_eq!(told, [("x", "red", 9), ("y", "green", 6)], "{said}");
    assert_eq!(lane.read("page/read"), "4\n5\n6\n7\n9\n", "{said}");

    // Before the first page there is none, and every casefile waits.
    lane.write("platform/runs.json", "{\"workflow_runs\": []}");
    let (code, said) = lane.tool(10, &fetch.replace("page", "none"));
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("every casefile waits"), "{said}");
    assert_eq!(lane.read("none/page.tsv"), HEADER_NOW);
}
