// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A push that changes what a downstream consumer compiles against, or what a
//! decode refuses, says how to follow it (docs/adr/0078 §2).
//!
//! `tools/git-hooks/consumer-guide-gate.sh` is sourced by `pre-push` and judges
//! the range a push publishes. A range that removes or rewrites a public
//! declaration of an existing generated golden, of a codec runtime's source or
//! of a mesh library's source, or the expected error of an oracle reject, must
//! also add an entry, a file of its own in `docs/migration/`, or carry a bullet
//! `- No consumer-visible change: <why>` in one of its messages.
//!
//! `commit-msg` asks the same of the staged change (`consumer_guide_gate_commit`),
//! so an author meets the judgement where the change is made: the staged change
//! passes where it stages an entry, where its message carries the bullet, or
//! where a commit of its branch since `origin/main` already did either.
//!
//! Both hold the record itself to its shape first, whatever else the change
//! holds (`tools/git-hooks/migration_entry.py`): an entry is of its form and named
//! by its title, one that landed stays, and
//! `docs/SCE_CODEC_CONSUMER_MIGRATION.md`, the file every entry was once a section
//! of, gains and loses none. `tools/git-hooks/move_migration_sections.py` takes a
//! branch from before that, and `docs/migration/README.md` states the command that
//! lists the entries between two commits; both are run here.
//!
//! Each case builds the range in a sandbox repository and runs the gate there
//! in a strict shell, as `pre-push` does. The first group holds what refuses,
//! the second what passes, so a gate that refused everything, or nothing,
//! fails one group or the other.

#![cfg(unix)]

use sce_repository_tests as common;

use std::path::PathBuf;
use std::process::{Command, Output};

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    fn new(label: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sce-consumer-guide-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create sandbox repository");
        let sandbox = Sandbox { dir };
        sandbox.git(&["init", "-q"]);
        sandbox
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args([
                "-c",
                "user.name=sandbox",
                "-c",
                "user.email=sandbox@example.invalid",
            ])
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).expect("create parent directory");
        std::fs::write(&path, text).expect("write sandbox file");
    }

    /// Commit `files` with `message` and answer the new commit.
    fn commit(&self, files: &[(&str, &str)], message: &str) -> String {
        for (rel, text) in files {
            self.write(rel, text);
            self.git(&["add", "--", rel]);
        }
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Stage `files` without committing them.
    fn stage(&self, files: &[(&str, &str)]) {
        for (rel, text) in files {
            self.write(rel, text);
            self.git(&["add", "--", rel]);
        }
    }

    /// The commit-time gate over the staged change and `message`, sourced in a
    /// strict shell as `commit-msg` does.
    fn gate_commit(&self, message: &str) -> Output {
        let msg = self.dir.join(".git/COMMIT_EDITMSG");
        std::fs::write(&msg, message).expect("write the message file");
        let gate = common::repository::root().join("tools/git-hooks/consumer-guide-gate.sh");
        let script = format!(
            "set -euo pipefail\nsource '{}'\nconsumer_guide_gate_commit '{}'\n",
            gate.display(),
            msg.display()
        );
        Command::new("bash")
            .arg("-c")
            .arg(script)
            .current_dir(&self.dir)
            .output()
            .expect("bash runs the gate")
    }

    /// Check `rev` out, as a branch of the name where one is given.
    fn switch(&self, rev: &str, branch: Option<&str>) {
        match branch {
            Some(name) => self.git(&["checkout", "-q", "-b", name, rev]),
            None => self.git(&["checkout", "-q", "--detach", rev]),
        };
    }

    /// The script that writes a branch again with its sections as entries, run
    /// over `origin/main..<branch>`.
    fn moved(&self, branch: &str) -> Output {
        Command::new("python3")
            .arg(common::repository::root().join("tools/git-hooks/move_migration_sections.py"))
            .arg(format!("origin/main..{branch}"))
            .current_dir(&self.dir)
            .output()
            .expect("python3 runs the script")
    }

    /// The gate over `base..head`, sourced in a strict shell as `pre-push` does.
    fn gate(&self, base: &str, head: &str) -> Output {
        let gate = common::repository::root().join("tools/git-hooks/consumer-guide-gate.sh");
        let script = format!(
            "set -euo pipefail\nsource '{}'\nconsumer_guide_gate_range '{base}..{head}'\n",
            gate.display()
        );
        Command::new("bash")
            .arg("-c")
            .arg(script)
            .current_dir(&self.dir)
            .output()
            .expect("bash runs the gate")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const GOLDEN: &str = "tests/forge/expected/codec_probe.rs";
const RUNTIME: &str = "backends/rust/forge-runtime/src/codec.rs";
const ORACLE: &str = "tests/forge/conformance/numerical_reference.json";
const GUIDE: &str = "docs/SCE_CODEC_CONSUMER_MIGRATION.md";

/// The entry a landing that renames the probe's field adds, and where it goes.
const ENTRY: &str = "docs/migration/a-probe-field-is-renamed.md";
const ENTRY_TEXT: &str = "# A probe field is renamed\n\n## Who it concerns\n\nA consumer that \
reads the length of a probe.\n\n## What to do\n\nWrite `length` for `len`.\n";

/// The closed record: two sections, and the part that ends it.
const GUIDE_BEFORE: &str = "# Codec API changes\n\n## An older landing\n\nLanding: `0123456789`.\n\n\
- What it said.\n\n## A landing\n\n- What that said.\n\n# The next entries are files of `docs/migration/`\n\nIt ends here.\n";

const GOLDEN_BEFORE: &str = "/// A probe codec.\npub struct Probe {\n    pub len: u8,\n}\n";
const ORACLE_BEFORE: &str =
    "{\n  \"rejects\": [\n    {\n      \"why\": \"too long\",\n      \"error\": \"need-more-bytes\"\n    }\n  ]\n}\n";

/// A sandbox holding a golden, a runtime file, an oracle and the guide, and the
/// commit they make.
fn base(label: &str) -> (Sandbox, String) {
    let sb = Sandbox::new(label);
    let head = sb.commit(
        &[
            (GOLDEN, GOLDEN_BEFORE),
            (RUNTIME, "pub enum CodecError {\n    NeedMoreBytes,\n}\n"),
            (ORACLE, ORACLE_BEFORE),
            (GUIDE, GUIDE_BEFORE),
        ],
        "base",
    );
    (sb, head)
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn a_public_field_removed_from_a_golden_without_its_entry_is_refused() {
    let (sb, start) = base("golden-removed");
    let head = sb.commit(
        &[(
            GOLDEN,
            "/// A probe codec.\npub struct Probe {\n    pub length: u8,\n}\n",
        )],
        "feat: Rename a probe field",
    );
    let out = sb.gate(&start, &head);
    assert!(
        !out.status.success(),
        "the rename must be refused:\n{}",
        stderr(&out)
    );
    assert!(
        stderr(&out).contains(GOLDEN),
        "the refusal names the golden:\n{}",
        stderr(&out)
    );
}

#[test]
fn a_runtime_item_removed_without_its_entry_is_refused() {
    let (sb, start) = base("runtime-removed");
    let head = sb.commit(
        &[(RUNTIME, "pub enum CodecError {}\n")],
        "feat: Drop an error",
    );
    let out = sb.gate(&start, &head);
    assert!(
        !out.status.success(),
        "the removal must be refused:\n{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains(RUNTIME), "{}", stderr(&out));
}

/// A consumer implements the mesh client trait and runs the mesh conformance kit,
/// so a public item of the mesh library is as much its API as the codec runtime.
#[test]
fn a_mesh_library_item_removed_without_its_entry_is_refused() {
    let (sb, _) = base("mesh-removed");
    let mesh = "backends/rust/mesh/src/inbox.rs";
    sb.commit(
        &[(mesh, "pub trait ZenohClient {\n    fn publish(&self);\n}\n")],
        "feat: Add a client trait",
    );
    let before = sb.git(&["rev-parse", "HEAD"]);
    let head = sb.commit(
        &[(mesh, "pub trait MeshClient {\n    fn publish(&self);\n}\n")],
        "feat: Rename the client trait",
    );
    let out = sb.gate(&before, &head);
    assert!(
        !out.status.success(),
        "the rename must be refused:\n{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains(mesh), "{}", stderr(&out));
}

#[test]
fn a_reject_refused_differently_without_its_entry_is_refused() {
    let (sb, start) = base("oracle-changed");
    let head = sb.commit(
        &[(
            ORACLE,
            &ORACLE_BEFORE.replace("need-more-bytes", "length-out-of-range"),
        )],
        "feat: Refuse a long frame for its length",
    );
    let out = sb.gate(&start, &head);
    assert!(
        !out.status.success(),
        "the new refusal must be refused:\n{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains(ORACLE), "{}", stderr(&out));
}

#[test]
fn the_entry_in_the_landings_feat_commit_covers_its_regenerated_goldens() {
    let (sb, start) = base("landing");
    sb.commit(&[(ENTRY, ENTRY_TEXT)], "feat: Rename a probe field");
    let head = sb.commit(
        &[(
            GOLDEN,
            "/// A probe codec.\npub struct Probe {\n    pub length: u8,\n}\n",
        )],
        "chore: Regenerate the goldens",
    );
    let out = sb.gate(&start, &head);
    assert!(
        out.status.success(),
        "the landing has its entry:\n{}",
        stderr(&out)
    );
}

#[test]
fn a_written_waiver_passes() {
    let (sb, start) = base("waiver");
    let head = sb.commit(
        &[(GOLDEN, "/// A probe codec.\npub struct Probe {\n    pub(crate) len: u8,\n}\n")],
        "refactor: Hide a probe field\n\n- No consumer-visible change: the probe is SCE's own fixture",
    );
    let out = sb.gate(&start, &head);
    assert!(
        out.status.success(),
        "the waiver is written:\n{}",
        stderr(&out)
    );
}

#[test]
fn a_comment_an_addition_or_a_new_golden_passes() {
    let (sb, start) = base("additions");
    let head = sb.commit(
        &[
            (
                GOLDEN,
                "/// A probe codec, documented.\npub struct Probe {\n    pub len: u8,\n    pub extra: u8,\n}\n",
            ),
            ("tests/forge/expected/codec_new.rs", "pub struct New;\n"),
            (RUNTIME, "pub enum CodecError {\n    NeedMoreBytes,\n    LengthOutOfRange,\n}\n"),
        ],
        "feat: Add what no consumer used before",
    );
    let out = sb.gate(&start, &head);
    assert!(
        out.status.success(),
        "nothing a consumer used changed:\n{}",
        stderr(&out)
    );
}

#[test]
fn a_fixtures_golden_removed_whole_passes() {
    let (sb, start) = base("golden-deleted");
    sb.git(&["rm", "-q", "--", GOLDEN]);
    sb.git(&["commit", "-q", "-m", "test: Retire the probe fixture"]);
    let head = sb.git(&["rev-parse", "HEAD"]);
    let out = sb.gate(&start, &head);
    assert!(
        out.status.success(),
        "a fixture leaving is no consumer API:\n{}",
        stderr(&out)
    );
}

#[test]
fn a_runtime_tests_change_passes() {
    let (sb, start) = base("runtime-tests");
    sb.commit(
        &[(
            "backends/rust/forge-runtime/tests/probe.rs",
            "pub fn probe() {}\n",
        )],
        "test: Add a probe",
    );
    let head = sb.commit(
        &[(
            "backends/rust/forge-runtime/tests/probe.rs",
            "fn probe() {}\n",
        )],
        "test: Narrow the probe",
    );
    let out = sb.gate(&start, &head);
    assert!(
        out.status.success(),
        "a test is no consumer API:\n{}",
        stderr(&out)
    );
}

const RUNTIME_REMOVED: &str = "pub enum CodecError {}\n";

#[test]
fn a_staged_runtime_item_removed_without_its_entry_is_refused_at_the_commit() {
    let (sb, _) = base("commit-removed");
    sb.stage(&[(RUNTIME, RUNTIME_REMOVED)]);
    let out = sb.gate_commit("feat: Drop an error\n\n- The error is gone\n");
    assert!(
        !out.status.success(),
        "the removal must be refused at the commit:\n{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains(RUNTIME), "{}", stderr(&out));
}

#[test]
fn a_staged_entry_or_a_waiver_in_the_message_passes_at_the_commit() {
    let (sb, _) = base("commit-entry");
    sb.stage(&[(RUNTIME, RUNTIME_REMOVED), (ENTRY, ENTRY_TEXT)]);
    let out = sb.gate_commit("feat: Drop an error\n");
    assert!(
        out.status.success(),
        "the entry is staged:\n{}",
        stderr(&out)
    );

    let (sb, _) = base("commit-waiver");
    sb.stage(&[(RUNTIME, RUNTIME_REMOVED)]);
    let out = sb.gate_commit(
        "refactor: Drop an error\n\n- No consumer-visible change: nothing raised it\n",
    );
    assert!(
        out.status.success(),
        "the waiver is written:\n{}",
        stderr(&out)
    );
}

#[test]
fn an_entry_or_a_waiver_earlier_on_the_branch_covers_a_later_commit() {
    let (sb, start) = base("commit-branch");
    sb.git(&["update-ref", "refs/remotes/origin/main", &start]);
    sb.commit(
        &[(ENTRY, ENTRY_TEXT)],
        "docs: Say how to follow a renamed field",
    );
    sb.stage(&[(RUNTIME, RUNTIME_REMOVED)]);
    let out = sb.gate_commit("feat: Drop an error\n");
    assert!(
        out.status.success(),
        "the branch already has its entry:\n{}",
        stderr(&out)
    );

    let (sb, start) = base("commit-branch-waiver");
    sb.git(&["update-ref", "refs/remotes/origin/main", &start]);
    sb.commit(
        &[],
        "refactor: Raise no error\n\n- No consumer-visible change: nothing raised it",
    );
    sb.stage(&[(RUNTIME, RUNTIME_REMOVED)]);
    passes(&sb.gate_commit("chore: Drop what nothing raises\n"));
}

#[test]
fn a_staged_change_no_consumer_meets_passes_at_the_commit() {
    let (sb, _) = base("commit-addition");
    sb.stage(&[(
        RUNTIME,
        "pub enum CodecError {\n    NeedMoreBytes,\n    LengthOutOfRange,\n}\n",
    )]);
    let out = sb.gate_commit("feat: Add an error\n");
    assert!(
        out.status.success(),
        "an addition breaks no one:\n{}",
        stderr(&out)
    );
}

// ── The record's own shape ─────────────────────────────────────────────────

/// Assert that `out` refuses and says each of `words`.
fn refuses(out: &Output, words: &[&str]) {
    let said = stderr(out);
    assert!(!out.status.success(), "it must be refused:\n{said}");
    for word in words {
        assert!(said.contains(word), "the refusal says {word:?}:\n{said}");
    }
}

fn passes(out: &Output) {
    assert!(out.status.success(), "it must pass:\n{}", stderr(out));
}

/// The closed record with a section more, where a branch from before the
/// directory puts one.
fn with_section(section: &str) -> String {
    GUIDE_BEFORE.replace("# The next", &format!("{section}\n# The next"))
}

/// The section names its file whether or not the change is one a consumer meets,
/// and a waiver covers what no consumer sees and not where an entry goes.
#[test]
fn a_section_added_to_the_closed_record_is_refused_and_told_its_file() {
    let (sb, start) = base("closed");
    let guide = with_section("## A probe field is renamed\n\nLanding: the commit that adds it.\n");
    sb.stage(&[(GUIDE, &guide)]);
    refuses(&sb.gate_commit("docs: Say how\n"), &[ENTRY]);
    let head = sb.commit(
        &[(RUNTIME, RUNTIME_REMOVED)],
        "feat: Drop an error\n\n- No consumer-visible change: nothing raised it",
    );
    refuses(&sb.gate(&start, &head), &[ENTRY]);
}

/// A landing queue commits what it derives in a clone whose `origin/main` nobody
/// moves: its commits come by another name. The sections main took in since that
/// ref was read are not the commit's, and one the commit adds is still refused.
#[test]
fn a_commit_adds_no_section_its_head_holds_whatever_origin_main_says() {
    let (sb, start) = base("stale");
    sb.git(&["update-ref", "refs/remotes/origin/main", &start]);
    let landed = with_section("## A key is longer\n\n- It landed before the directory.\n");
    sb.commit(&[(GUIDE, &landed)], "docs: Say how");
    sb.stage(&[("embed/MANIFEST.txt", "derived\n")]);
    passes(&sb.gate_commit("chore: Regenerate what the change derives\n"));

    let more = landed.replace(
        "# The next",
        "## A probe field is renamed\n\n- How.\n\n# The next",
    );
    sb.stage(&[(GUIDE, &more)]);
    let out = sb.gate_commit("docs: Say how\n");
    refuses(&out, &[ENTRY]);
    assert!(
        !stderr(&out).contains("A key is longer"),
        "what landed is not named:\n{}",
        stderr(&out)
    );
}

/// ADR 0078 §4: an entry or a section that did not describe what a consumer met
/// is corrected. That is no entry of the change that is being made.
#[test]
fn a_correction_of_what_landed_passes_and_is_no_entry_of_its_own() {
    let (sb, _) = base("correction");
    let landed = sb.commit(&[(ENTRY, ENTRY_TEXT)], "feat: Rename a probe field");
    let guide = GUIDE_BEFORE.replace("What it said.", "What it should have said.");
    let entry = ENTRY_TEXT.replace("Write", "Generate again, and write");
    let corrected = sb.commit(&[(GUIDE, &guide), (ENTRY, &entry)], "docs: Correct both");
    passes(&sb.gate(&landed, &corrected));
    let visible = sb.commit(&[(RUNTIME, RUNTIME_REMOVED)], "feat: Drop an error");
    refuses(&sb.gate(&landed, &visible), &[RUNTIME]);
}

#[test]
fn an_entry_that_is_not_of_its_form_is_refused() {
    let who = "\n## Who it concerns\n\nA consumer.\n";
    let what = "\n## What to do\n\nNothing.\n";
    let title = "# A probe field is renamed\n";
    for (label, path, text, said) in [
        ("untitled", ENTRY, format!("{who}{what}"), "its one title"),
        (
            "two-titles",
            ENTRY,
            format!("{title}{who}{what}# More\n"),
            "its one title",
        ),
        (
            "late-title",
            ENTRY,
            format!("A word.\n{title}{who}{what}"),
            "its one title",
        ),
        (
            "misnamed",
            "docs/migration/probe.md",
            format!("{title}{who}{what}"),
            ENTRY,
        ),
        (
            "nested",
            "docs/migration/new/a-probe-field-is-renamed.md",
            format!("{title}{who}{what}"),
            ENTRY,
        ),
        (
            "no-who",
            ENTRY,
            format!("{title}{what}"),
            "its parts are not",
        ),
        (
            "order",
            ENTRY,
            format!("{title}{what}{who}"),
            "its parts are not",
        ),
        (
            "one-more",
            ENTRY,
            format!("{title}{who}{what}\n## Why\n\nSo.\n"),
            "its parts are not",
        ),
        (
            "empty-who",
            ENTRY,
            format!("{title}\n## Who it concerns\n{what}"),
            "written under `## Who it concerns`",
        ),
        (
            "empty-what",
            ENTRY,
            format!("{title}{who}\n## What to do\n"),
            "written under `## What to do`",
        ),
    ] {
        let (sb, start) = base(&format!("form-{label}"));
        sb.stage(&[(path, &text)]);
        refuses(
            &sb.gate_commit("feat: Rename a probe field\n"),
            &[path, said],
        );
        let head = sb.commit(&[], "feat: Rename a probe field");
        refuses(&sb.gate(&start, &head), &[path, said]);
    }
}

/// The two rules an ADR's file is named by that are not a hyphen for what is no
/// letter, and the lines of a code block, which are no headings.
#[test]
fn an_entry_is_named_by_its_title_and_shows_code_as_it_is() {
    let (sb, start) = base("name");
    let head = sb.commit(
        &[(
            "docs/migration/a-cpp-machines-timer-is-lent.md",
            "# A C++ machine's timer is lent\n\nIt was the machine's own.\n\n## Who it concerns\n\n\
             A C++ host.\n\n## What to do\n\nLend one:\n\n```sh\n# as before\n## and after\n```\n",
        )],
        "feat: Lend a machine its timer",
    );
    passes(&sb.gate(&start, &head));
}

#[test]
fn what_landed_is_not_removed_or_titled_anew() {
    let (sb, _) = base("gone");
    let landed = sb.commit(&[(ENTRY, ENTRY_TEXT)], "feat: Rename a probe field");
    sb.git(&["rm", "-q", "--", ENTRY]);
    let removed = sb.commit(&[], "docs: Drop an entry");
    refuses(
        &sb.gate(&landed, &removed),
        &[ENTRY, "not removed or renamed"],
    );

    sb.switch(&landed, None);
    let guide = GUIDE_BEFORE.replace("An older landing", "An old landing");
    let retitled = sb.commit(&[(GUIDE, &guide)], "docs: Retitle a section");
    refuses(
        &sb.gate(&landed, &retitled),
        &["\"An older landing\" is gone"],
    );
}

/// Until it lands an entry is the branch's own, so the change is judged from
/// where the branch left main: at the push, and at each commit of the branch.
#[test]
fn an_entry_of_the_branch_may_be_titled_anew_before_it_lands() {
    let (sb, start) = base("own");
    sb.git(&["update-ref", "refs/remotes/origin/main", &start]);
    sb.commit(&[(ENTRY, ENTRY_TEXT)], "feat: Rename a probe field");
    sb.git(&["rm", "-q", "--", ENTRY]);
    let text = ENTRY_TEXT.replace("is renamed", "is longer");
    let files = [
        ("docs/migration/a-probe-field-is-longer.md", text.as_str()),
        (RUNTIME, RUNTIME_REMOVED),
    ];
    sb.stage(&files);
    passes(&sb.gate_commit("feat: Lengthen a probe field\n"));
    let head = sb.commit(&[], "feat: Lengthen a probe field");
    passes(&sb.gate(&start, &head));

    // Main moves on without the branch: an entry that landed there since is not
    // one the branch takes away.
    sb.switch(&start, None);
    let main = sb.commit(
        &[(
            "docs/migration/a-key-is-longer.md",
            &ENTRY_TEXT.replace("probe field is renamed", "key is longer"),
        )],
        "feat: Lengthen a key",
    );
    passes(&sb.gate(&main, &head));
}

#[test]
fn a_repositorys_first_commit_is_judged_as_any() {
    let sb = Sandbox::new("first");
    sb.stage(&[(ENTRY, ENTRY_TEXT)]);
    passes(&sb.gate_commit("feat: Start\n"));
    sb.stage(&[(ENTRY, "# A probe field is renamed\n")]);
    refuses(&sb.gate_commit("feat: Start\n"), &[ENTRY]);
}

/// The command as `docs/migration/README.md` states it, with two commits put in:
/// what a consumer reads of a pin's move is what landed, in the order it landed.
#[test]
fn the_command_the_readme_states_lists_the_entries_in_landing_order() {
    let readme = common::repository::root().join("docs/migration/README.md");
    let readme = std::fs::read_to_string(readme).expect("read the README");
    let stated = readme
        .lines()
        .find(|line| line.starts_with("git log "))
        .expect("the README states the command");

    let (sb, _) = base("listing");
    let titled = |title: &str| ENTRY_TEXT.replace("A probe field is renamed", title);
    let (later, first) = (titled("A key is longer"), titled("Zero is refused"));
    let from = sb.commit(&[(ENTRY, ENTRY_TEXT)], "feat: Rename a probe field");
    sb.commit(
        &[
            ("docs/migration/README.md", "# How a consumer follows\n"),
            ("docs/migration/zero-is-refused.md", &first),
        ],
        "feat: Refuse zero",
    );
    sb.commit(
        &[("docs/migration/a-key-is-longer.md", &later)],
        "feat: Lengthen a key",
    );
    let corrected = |text: &str| text.replace("Write", "Generate again, and write");
    let to = sb.commit(
        &[
            ("docs/migration/zero-is-refused.md", &corrected(&first)),
            (ENTRY, &corrected(ENTRY_TEXT)),
        ],
        "docs: Correct two entries",
    );
    // The README beside the entries is none, to the gate as to the command.
    passes(&sb.gate(&from, &to));

    let out = Command::new("bash")
        .arg("-c")
        .arg(stated.replace("<from>", &from).replace("<to>", &to))
        .current_dir(&sb.dir)
        .output()
        .expect("bash runs the command");
    passes(&out);
    let listed = String::from_utf8_lossy(&out.stdout);
    let listed: Vec<&str> = listed
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| match line.split_once(" feat: ") {
            Some((_, subject)) => subject,
            None => line,
        })
        .collect();
    assert_eq!(
        listed,
        [
            "Refuse zero",
            "docs/migration/zero-is-refused.md",
            "Lengthen a key",
            "docs/migration/a-key-is-longer.md",
        ]
    );
}

// ── A branch from before the directory ─────────────────────────────────────

/// The record as it was before it was closed, with `sections` after its last one.
fn open_record(sections: &str) -> String {
    let (open, _) = GUIDE_BEFORE
        .split_once("\n# The next")
        .expect("the part that ends it");
    format!("{open}{sections}")
}

/// A section that landed after the branch of a sandbox left.
const LANDED_SINCE: &str =
    "## A key is longer\n\nLanding: the commit that adds this section.\n\n- Read it.\n";

/// A repository whose branch `work` left main before the record was closed. Its
/// commits are `commits`, each the record as it leaves it and a message. Main is
/// where another section landed and the record was closed.
fn before_the_directory(label: &str, commits: &[(&str, &str)]) -> Sandbox {
    let sb = Sandbox::new(label);
    let start = sb.commit(&[(GUIDE, &open_record(""))], "base");
    let main = sb.commit(
        &[(GUIDE, &with_section(LANDED_SINCE))],
        "docs: Close the record",
    );
    sb.git(&["update-ref", "refs/remotes/origin/main", &main]);
    sb.switch(&start, Some("work"));
    for (record, message) in commits {
        sb.commit(&[(GUIDE, record)], message);
    }
    sb
}

/// Picked onto main, each commit of the branch is there with its message, its
/// section is an entry of the form as that commit left it, and the closed record
/// takes the correction of a section that landed and nothing more.
#[test]
fn a_branch_from_before_the_directory_is_taken_with_its_sections_as_entries() {
    let section = "\n## A probe's field is renamed\n\n\
                   Landing: the commit that adds this section, Rust alone. A reader\n\
                   of the length is concerned.\n- Write `length`.\n";
    let first = open_record(section);
    let second =
        first.replace("What it said.", "What it should have said.") + "- Generate again.\n";
    let message = "feat: Rename a probe field\n\n- The length is spelt\n\n\
                   Change-Id: I0123456789abcdef0123456789abcdef01234567";
    let sb = before_the_directory(
        "moved",
        &[(&first, message), (&second, "docs: Say it whole")],
    );
    let work = sb.git(&["rev-parse", "work"]);
    let out = sb.moved("work");
    passes(&out);
    let entry = "docs/migration/a-probes-field-is-renamed.md";
    assert_eq!(stderr(&out), format!("{entry}: moved, read it\n"));
    assert_eq!(sb.git(&["rev-parse", "work"]), work, "the branch stays");
    assert_eq!(sb.git(&["status", "--porcelain"]), "", "the checkout stays");

    let main = sb.git(&["rev-parse", "origin/main"]);
    sb.switch(&main, None);
    sb.git(&["cherry-pick", String::from_utf8_lossy(&out.stdout).trim()]);
    passes(&sb.gate(&main, "HEAD"));
    assert_eq!(sb.git(&["log", "-1", "--format=%B", "HEAD^"]), message);
    let at_first = "# A probe's field is renamed\n\n\
                    ## Who it concerns\n\nRust alone. A reader\nof the length is concerned.\n\n\
                    ## What to do\n\n- Write `length`.";
    assert_eq!(sb.git(&["show", &format!("HEAD^:{entry}")]), at_first);
    assert_eq!(
        sb.git(&["show", &format!("HEAD:{entry}")]),
        format!("{at_first}\n- Generate again.")
    );
    assert_eq!(
        sb.git(&["show", &format!("HEAD:{GUIDE}")]),
        with_section(LANDED_SINCE)
            .replace("What it said.", "What it should have said.")
            .trim()
    );
}

/// What the script cannot decide it names: a part no text of the section says, a
/// section another branch landed with a text of its own, and one the branch no
/// longer has.
#[test]
fn a_moved_branch_names_what_is_left_to_a_person() {
    let record = open_record(
        "\n## A key is longer\n\nLanding: the commit that adds this section.\n\n- Read both.\n\n\
         ## Zero is refused\n\nLandings: the commits that add this section. Write one.\n",
    )
    .replace("An older landing", "An old landing");
    let sb = before_the_directory("left", &[(&record, "feat: Refuse zero")]);
    let out = sb.moved("work");
    passes(&out);
    let said = stderr(&out);
    for line in [
        "\"An older landing\" is gone in work, and kept here",
        "\"A key is longer\" landed with another text, and is left so",
        "docs/migration/an-old-landing.md: moved, read it",
        "docs/migration/zero-is-refused.md: moved, read it; nothing is written under `## What to do`",
    ] {
        assert!(said.contains(line), "{line:?} is said:\n{said}");
    }
    let range = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let changed = sb.git(&["diff", "--name-only", &range]);
    assert_eq!(
        changed,
        "docs/migration/an-old-landing.md\ndocs/migration/zero-is-refused.md"
    );
}

/// The commits are written again as one line, which a merge is not.
#[test]
fn a_branch_with_a_merge_is_not_written_again() {
    let sb = before_the_directory(
        "merge",
        &[(&open_record("\n## Zero is refused\n"), "feat: One")],
    );
    sb.git(&["checkout", "-q", "-b", "side", "work^"]);
    sb.commit(&[(RUNTIME, RUNTIME_REMOVED)], "feat: Another");
    sb.git(&["checkout", "-q", "work"]);
    sb.git(&["merge", "-q", "--no-ff", "-m", "Merge side", "side"]);
    let out = sb.moved("work");
    refuses(&out, &["work is no line of commits"]);
    assert!(out.stdout.is_empty(), "no range is printed");
}
