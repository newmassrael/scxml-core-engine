// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A gate that makes several judgements makes each as a part of it
// (`sce_gate_part`, `sce_gate_parts`, "A gate of several judgements says every
// one that is red" in scripts/gates/lib.sh). The self-test of
// tools/git-hooks/gate_registry.py holds the gate scripts to that by reading
// them, and `gate_registry_contract` the lanes that run them. What is held here
// is what the parts of a gate do when it runs:
//   * where its lane asks for every failure the gate goes on past a red part,
//     and at its end names each, and where none asks it ends at the first;
//   * a part that could not run is told from one that is red, and neither is a
//     pass, whatever the script around them ends with;
//   * a part ends by itself: a skip, an answer of the tree and a command that
//     fails end the part, and nothing it set or changed reaches the next;
//   * what stands on several parts is held back where one did not pass;
//   * a red gate ends with one list of reruns, over what each part found;
//   * a part is refused where bash would run it past its own failures.
#![cfg(unix)]

use sce_repository_tests::probe_gate;

/// How a hosted lane asks for every failure of a run.
const ASKED_FOR_ALL: &[(&str, &str)] = &[("SCE_GATE_NO_FAIL_FAST", "1")];

/// What a gate says at its end of the parts that are red.
const ARE_RED: &str = "part(s) of it are red, each for the reason it gave above:";

/// What it says of the ones that could not run.
const COULD_NOT_RUN: &str = "part(s) of it could not run, each for the reason it gave above:";

/// Run `body` as a probe gate in a directory of its own.
fn gate(body: &str, env: &[(&str, &str)]) -> probe_gate::Ended {
    let dir = tempfile::tempdir().expect("tempdir");
    probe_gate::run(dir.path(), body, env)
}

/// Two parts of four are red, one by a verdict and one by a command no check
/// reads. Asked for every failure, the gate runs all four, names the two and
/// ends 1. Asked for nothing, it ends at the first that is red, with that part's
/// own status, and names none, since the reason stands right above its end.
#[test]
fn a_gate_goes_on_past_a_red_part_where_every_failure_is_asked_for() {
    let body = "part_first() { echo 'first ran'; }\n\
                part_second() { echo 'second ran'; exit 7; }\n\
                part_third() { sce_gate_fail 'the third is wrong'; }\n\
                part_fourth() { echo 'fourth ran'; }\n\
                sce_gate_parts first second third fourth\n\
                echo 'the script ends'\n\
                sce_gate_judged 'all four hold'\n";

    let ended = gate(body, ASKED_FOR_ALL);
    assert_eq!(ended.code, Some(1), "{}", ended.stderr);
    assert_eq!(
        ended.stdout,
        "first ran\nsecond ran\nfourth ran\nthe script ends\n"
    );
    assert!(
        ended.stderr.contains("the third is wrong")
            && ended.stderr.contains(&format!(
                "ERROR gate[probe]: 2 {ARE_RED}\n    second\n    third\n"
            ))
            && !ended.stderr.contains(COULD_NOT_RUN),
        "the end does not name the two parts that are red, and them alone:\n{}",
        ended.stderr
    );
    assert!(
        !ended.stderr.contains("all four hold"),
        "a gate with a red part says that it judged:\n{}",
        ended.stderr
    );

    for env in [&[][..], &[("SCE_GATE_NO_FAIL_FAST", "0")][..]] {
        let ended = gate(body, env);
        assert_eq!(ended.code, Some(7), "with {env:?}: {}", ended.stderr);
        assert_eq!(ended.stdout, "first ran\nsecond ran\n", "with {env:?}");
        assert!(
            !ended.stderr.contains(ARE_RED) && !ended.stderr.contains("the third is wrong"),
            "with {env:?} it went on past the first red part:\n{}",
            ended.stderr
        );
    }
}

/// Every part passed: the gate ends as its script does, and says nothing of
/// parts.
#[test]
fn a_gate_whose_parts_all_passed_ends_as_its_script_does() {
    for env in [&[][..], ASKED_FOR_ALL] {
        let ended = gate(
            "look() { echo \"looked at $1\"; }\n\
             for each in a b; do sce_gate_part \"$each\" look \"$each\"; done\n\
             sce_gate_judged 'both hold'\n",
            env,
        );
        assert_eq!(ended.code, Some(0), "with {env:?}: {}", ended.stderr);
        assert_eq!(ended.stdout, "looked at a\nlooked at b\n", "with {env:?}");
        assert!(
            ended.stderr.contains("both hold") && !ended.stderr.contains("part(s)"),
            "with {env:?}: {}",
            ended.stderr
        );
    }
}

/// 3 is "could not run", which claims nothing about the tree, and 1 is the
/// tree's: a part that could not run makes a gate 3 only where nothing in it is
/// red, and a red part makes it 1 whatever its script ends with.
#[test]
fn a_part_that_could_not_run_is_told_from_a_red_one() {
    let parts = "part_unrun() { sce_gate_cannot_run 'no such tool'; }\n\
                 part_red() { sce_gate_fail 'it is wrong'; }\n\
                 part_green() { :; }\n";
    for (what, script, code, unrun, red) in [
        (
            "one that could not run",
            "sce_gate_parts unrun green",
            3,
            true,
            false,
        ),
        (
            "one of each",
            "sce_gate_parts unrun red green",
            1,
            true,
            true,
        ),
        (
            "one that could not run, under a red script",
            "sce_gate_parts unrun\nsce_gate_fail 'the script is wrong'",
            1,
            true,
            false,
        ),
        (
            "a red one, under a script that could not run",
            "sce_gate_parts red\nsce_gate_cannot_run 'no such tool'",
            1,
            false,
            true,
        ),
        (
            "one that could not run, under a script that says it judged",
            "sce_gate_parts unrun green\nsce_gate_judged 'it holds'",
            3,
            true,
            false,
        ),
    ] {
        let ended = gate(&format!("{parts}{script}\n"), ASKED_FOR_ALL);
        assert_eq!(ended.code, Some(code), "{what}: {}", ended.stderr);
        for (said, wanted) in [
            (format!("1 {COULD_NOT_RUN}\n    unrun\n"), unrun),
            (format!("1 {ARE_RED}\n    red\n"), red),
        ] {
            assert_eq!(
                ended.stderr.contains(&said),
                wanted,
                "{what}, and of {said:?}:\n{}",
                ended.stderr
            );
        }
        assert!(
            !ended.stderr.contains("it holds"),
            "{what}, and the gate says that it judged:\n{}",
            ended.stderr
        );
    }
}

/// A skip ends its part, with its reason left for the runner as any skip's is,
/// and what the tree answers ends its part as a pass. The parts after them run,
/// whether every failure is asked for or not.
#[test]
fn a_skip_and_an_answer_end_their_part_and_not_the_gate() {
    let dir = tempfile::tempdir().expect("tempdir");
    let note = dir.path().join("probe.skip");
    for asked in [&[][..], ASKED_FOR_ALL] {
        std::fs::write(&note, "").expect("empty the note");
        let named = note.display().to_string();
        let mut env = vec![("SCE_GATE_SKIP_NOTE", named.as_str())];
        env.extend(asked);
        let ended = probe_gate::run(
            dir.path(),
            "part_skips() { sce_gate_skip 'no such tool.'; echo 'past the skip'; }\n\
             part_answers() { sce_gate_judged 'it holds none'; echo 'past the answer'; }\n\
             part_last() { echo 'last ran'; }\n\
             sce_gate_parts skips answers last\n",
            &env,
        );
        assert_eq!(ended.code, Some(0), "with {asked:?}: {}", ended.stderr);
        assert_eq!(ended.stdout, "last ran\n", "with {asked:?}");
        assert_eq!(
            std::fs::read_to_string(&note).expect("read the note"),
            "no such tool.\n",
            "with {asked:?}"
        );
        assert!(
            ended.stderr.contains("it holds none"),
            "with {asked:?}: {}",
            ended.stderr
        );
    }
}

/// A part runs in a shell of its own: what it sets and the directory it goes
/// into are gone after it, what it registered for its end runs at its end, and a
/// command that fails ends it.
#[test]
fn a_part_leaves_nothing_to_the_next() {
    let ended = gate(
        "kept=outside\n\
         part_sets() {\n\
         \x20   kept=inside\n\
         \x20   cd /\n\
         \x20   sce_gate_on_exit \"echo 'the part cleaned up'\"\n\
         \x20   echo 'the part ends'\n\
         }\n\
         part_reads() { [[ \"$PWD\" == / ]] || echo \"kept is $kept\"; }\n\
         part_fails() { false; echo 'past a failure'; }\n\
         sce_gate_on_exit \"echo 'the gate cleaned up'\"\n\
         sce_gate_parts sets reads fails\n\
         echo 'the script ends'\n",
        ASKED_FOR_ALL,
    );
    assert_eq!(ended.code, Some(1), "{}", ended.stderr);
    assert_eq!(
        ended.stdout,
        "the part ends\nthe part cleaned up\nkept is outside\nthe script ends\n\
         the gate cleaned up\n"
    );
    assert!(
        ended.stderr.contains(&format!("1 {ARE_RED}\n    fails\n")),
        "{}",
        ended.stderr
    );
}

/// `sce_gate_parts_passed` answers for every part the shell that asks has run:
/// what stands on them all is judged after they passed, and held back where one
/// did not. A part with parts of its own is red where one of those is, and the
/// parts after it run.
#[test]
fn what_stands_on_several_parts_is_held_back_by_one_that_did_not_pass() {
    let body = |of_two: &str| {
        format!(
            "part_one() {{ :; }}\n\
             part_two() {{ {of_two}; }}\n\
             part_both() {{\n\
             \x20   sce_gate_parts one\n\
             \x20   sce_gate_parts_passed || echo 'one alone was held back'\n\
             \x20   sce_gate_parts two\n\
             \x20   sce_gate_parts_passed || return 0\n\
             \x20   echo 'judged on both'\n\
             }}\n\
             part_after() {{ echo 'after ran'; }}\n\
             sce_gate_parts both after\n\
             if sce_gate_parts_passed; then echo 'judged on all'; fi\n"
        )
    };
    let ended = gate(&body(":"), ASKED_FOR_ALL);
    assert_eq!(ended.code, Some(0), "{}", ended.stderr);
    assert_eq!(ended.stdout, "judged on both\nafter ran\njudged on all\n");

    for (of_two, code, said) in [
        ("sce_gate_fail 'two is wrong'", 1, ARE_RED),
        ("sce_gate_cannot_run 'no such tool'", 3, COULD_NOT_RUN),
    ] {
        let ended = gate(&body(of_two), ASKED_FOR_ALL);
        assert_eq!(ended.code, Some(code), "{of_two}: {}", ended.stderr);
        assert_eq!(ended.stdout, "after ran\n", "{of_two}");
        for named in ["two", "both"] {
            assert!(
                ended.stderr.contains(&format!("1 {said}\n    {named}\n")),
                "{of_two}, and the end does not name {named}:\n{}",
                ended.stderr
            );
        }
    }
}

/// What reproduces a red gate is said once, after the parts it names, and holds
/// the command of each that failed in a command it ran.
#[test]
fn a_red_gate_of_parts_ends_with_one_list_of_reruns() {
    let ended = gate(
        "part_one() { sce_gate_tested -- bash -c 'exit 4' || sce_gate_fail 'one is wrong'; }\n\
         part_two() { sce_gate_tested -- true; }\n\
         part_three() { sce_gate_run_suite 'the third suite' bash -c 'exit 5'; }\n\
         sce_gate_parts one two three\n",
        ASKED_FOR_ALL,
    );
    assert_eq!(ended.code, Some(1), "{}", ended.stderr);
    let headings: Vec<usize> = ended
        .stderr
        .match_indices("==> reproduce gate[probe]")
        .map(|(at, _)| at)
        .collect();
    let [heading] = headings[..] else {
        panic!(
            "the reruns are said {} times:\n{}",
            headings.len(),
            ended.stderr
        );
    };
    let (before, after) = ended.stderr.split_at(heading);
    assert!(
        before.contains(&format!("2 {ARE_RED}\n    one\n    three\n")),
        "the parts are not named above the reruns:\n{}",
        ended.stderr
    );
    assert!(
        after.contains("bash -c 'exit 4'")
            && after.contains("bash -c 'exit 5'")
            && !after.contains("  true\n"),
        "the reruns are not the two commands that failed:\n{after}"
    );
}

/// Bash heeds no `set -e` in what runs before a `||` or in a condition, so a
/// part called there, itself or by a function, would go on past a command that
/// failed and pass. It is refused before it runs.
#[test]
fn a_part_whose_failures_bash_would_run_past_is_refused() {
    for body in [
        "sce_gate_part it look || echo 'went on'\n",
        "if sce_gate_part it look; then echo 'went on'; fi\n",
        "part_it() { look; }\nsce_gate_parts it || echo 'went on'\n",
        "runs_it() { sce_gate_part it look; }\nruns_it || echo 'went on'\n",
    ] {
        for env in [&[][..], ASKED_FOR_ALL] {
            let ended = gate(
                &format!("look() {{ false; echo 'looked'; }}\n{body}echo 'past the end'\n"),
                env,
            );
            assert_eq!(ended.code, Some(1), "{body}with {env:?}: {}", ended.stderr);
            assert!(
                ended.stdout.is_empty()
                    && ended
                        .stderr
                        .contains("its part it is run before a || or in a condition"),
                "{body}with {env:?} it was run, or the refusal does not say why:\n{}\n{}",
                ended.stdout,
                ended.stderr
            );
        }
    }
}
