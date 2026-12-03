// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A `sce-static` statechart that calls an imported algorithm returning a
//! text (`string[N]`) or a byte string (`bytes[N]`), or taking a byte string,
//! on every lane (docs/adr/0184).
//!
//! The checker judges such a call alike on every lane: the text returned is
//! taken whole by an `<assign>` to a variable of its kind that holds its bound,
//! and is no value anywhere else; the byte string handed over is a variable of
//! the statechart's. Rust lowers the call
//! (`codegen_matrix::ALGORITHM_TEXT_CALL_BACKENDS`): it hands the algorithm an
//! empty destination of the return's bound and lends a byte string as `&[u8]`.
//! Every other lane refuses the document by one refusal naming the callee and
//! the slot (`static_lowering::text_call_unlowered`,
//! `generate/unsupported-feature`), asked where its lowering of the document
//! begins. Before it, Rust generated a machine whose call of a `bytes[N]`
//! return handed the algorithm no destination and whose byte string argument was
//! no view, and the lanes that hold a text on the heap generated a call no test
//! had run.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::ALGORITHM_TEXT_CALL_BACKENDS;
use sce_build::generator::Language;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// An algorithm that returns a text of at most 16 bytes, by its one number.
const LABEL_OF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="label_of" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="string[16]"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="n &gt; 0"><sce:return expr="'some'"/></sce:if>
    <sce:return expr="'none'"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that returns a byte string of at most 16 bytes, built in its
/// output buffer: the one byte it is handed.
const BYTES_OF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="bytes_of" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="bytes[16]"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[16]"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that takes a byte string and returns its length.
const SIZE_OF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="size_of" version="1.0">
  <sce:signature>
    <sce:param name="data" type="bytes"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="n" type="uint32" init="len(data)"/>
    <sce:return expr="n"/>
  </sce:body>
</scxml>
"#;

/// One call of an imported algorithm: the algorithm written beside the
/// statechart, the statechart that calls it, and what a refusal names.
struct Case {
    /// The algorithm's file name beside the statechart.
    file: &'static str,
    algorithm: &'static str,
    /// The alias the statechart imports it under.
    alias: &'static str,
    /// The variable the call is assigned to, as `<data>` declares it.
    location: &'static str,
    /// The call.
    expr: &'static str,
    /// The slot the refusal names: "returns a text", "returns a byte string"
    /// or "takes a byte string (its parameter N)".
    what: &'static str,
}

const CASES: [Case; 3] = [
    Case {
        file: "algorithm_label_of.scxml",
        algorithm: LABEL_OF,
        alias: "LabelOf",
        location: r#"<data id="out" sce:type="string[16]" expr="''"/>"#,
        expr: "LabelOf(n)",
        what: "returns a text",
    },
    Case {
        file: "algorithm_bytes_of.scxml",
        algorithm: BYTES_OF,
        alias: "BytesOf",
        location: r#"<data id="out" sce:type="bytes[16]" expr="''"/>"#,
        expr: "BytesOf(n)",
        what: "returns a byte string",
    },
    Case {
        file: "algorithm_size_of.scxml",
        algorithm: SIZE_OF,
        alias: "SizeOf",
        location: r#"<data id="out" sce:type="uint32" expr="0"/>"#,
        expr: "SizeOf(frame)",
        what: "takes a byte string (its parameter 1)",
    },
];

impl Case {
    /// The statechart that imports the algorithm and assigns `out` its call
    /// on `go`, beside `n`, a number, and `frame`, a byte string.
    fn statechart(&self) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe" initial="idle">
  <sce:import kind="algorithm" src="{file}" as="{alias}"/>
  <datamodel>
    <data id="n" sce:type="uint8" expr="3"/>
    <data id="frame" sce:type="bytes[16]" expr="'ab'"/>
    {location}
  </datamodel>
  <state id="idle">
    <transition event="go"><assign location="out" expr="{expr}"/></transition>
  </state>
</scxml>
"#,
            file = self.file,
            alias = self.alias,
            location = self.location,
            expr = self.expr,
        )
    }

    /// The words every lane that lowers no such call refuses it with.
    fn refusal(&self, lane: &str) -> String {
        format!(
            "`{}(…)`: an imported algorithm that {} has no {lane} lowering of the call yet",
            self.alias, self.what
        )
    }

    /// `sce-codegen --error-format=json <args…> <statechart>` in a directory
    /// holding the statechart and the algorithm, with `-o` a directory of its
    /// own after `args`. Returns `(exit_ok, stderr + stdout)`.
    fn run(&self, args: &[&str]) -> (bool, String) {
        let out_dir = tempfile::tempdir().expect("an output directory");
        self.run_document(&self.statechart(), args, Some(out_dir.path()))
    }

    /// [`Self::run`] of `statechart` in place of the case's own, writing into
    /// `out_dir` when one is given (`check` writes nothing and takes none).
    fn run_document(
        &self,
        statechart: &str,
        args: &[&str],
        out_dir: Option<&Path>,
    ) -> (bool, String) {
        let dir = tempfile::tempdir().expect("a scratch directory");
        std::fs::write(dir.path().join(self.file), self.algorithm).expect("write the algorithm");
        let path = dir.path().join("probe.scxml");
        std::fs::write(&path, statechart).expect("write the statechart");
        let mut command = Command::new(sce_codegen_bin());
        command
            .arg("--workspace-root")
            .arg(repo_root())
            .arg("--error-format=json")
            .args(args)
            .arg(&path);
        if let Some(out_dir) = out_dir {
            command.arg("-o").arg(out_dir);
        }
        let out = command.output().expect("invoke sce-codegen");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).into_owned()
                + &String::from_utf8_lossy(&out.stdout),
        )
    }

    /// The Rust of the case's statechart, which Rust must generate: every
    /// `.rs` file written, joined, with every space removed so a spelling is
    /// asked about and not the formatter's choice of spaces.
    fn generated_rust(&self) -> String {
        let out_dir = tempfile::tempdir().expect("an output directory");
        let (ok, out) = self.run_document(
            &self.statechart(),
            &["generate", "-l", "rust"],
            Some(out_dir.path()),
        );
        assert!(ok, "Rust lowers the call of {}:\n{out}", self.alias);
        let mut code = String::new();
        rust_files(out_dir.path(), &mut code);
        code.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// `check -l rust` of the case's statechart with `from` replaced by
    /// `to`, which the checker must refuse as an unsupported construct: what
    /// it said.
    fn refused(&self, from: &str, to: &str) -> String {
        let statechart = self.statechart();
        assert!(statechart.contains(from), "the probe holds {from}");
        let (ok, out) = self.run_document(
            &statechart.replace(from, to),
            &["check", "-l", "rust"],
            None,
        );
        assert!(!ok, "the checker refuses {to}:\n{out}");
        assert!(
            out.contains("\"code\":\"expression/unsupported-construct\""),
            "{to} is an unsupported construct:\n{out}"
        );
        out
    }
}

/// Every `.rs` file under `dir`, appended to `into`.
fn rust_files(dir: &Path, into: &mut String) {
    for entry in std::fs::read_dir(dir).expect("read the output directory") {
        let path = entry.expect("an entry of the output directory").path();
        if path.is_dir() {
            rust_files(&path, into);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            into.push_str(&std::fs::read_to_string(&path).expect("read a generated file"));
        }
    }
}

/// Each lane that lowers no call of an algorithm that returns a text or a
/// byte string, or takes a byte string, refuses the statechart by name, the
/// callee and the slot, and not by whatever its lowering met first.
#[test]
fn every_lane_that_lowers_no_text_call_refuses_it_by_name() {
    let unlowered = Language::ALL
        .iter()
        .filter(|language| !ALGORITHM_TEXT_CALL_BACKENDS.contains(language));
    for &language in unlowered {
        let lane = language.canonical_name();
        for case in &CASES {
            let mut args = vec!["generate", "-l", lane];
            if language == Language::Go {
                args.extend(["--go-module-prefix", "example.test/generated"]);
            }
            let (ok, out) = case.run(&args);
            assert!(!ok, "{lane} lowers no call of {}:\n{out}", case.alias);
            assert!(
                out.contains("\"code\":\"generate/unsupported-feature\""),
                "{lane} refuses {} as a feature it lacks:\n{out}",
                case.alias
            );
            assert!(
                out.contains(&case.refusal(lane)),
                "{lane} refuses {} by name:\n{out}",
                case.alias
            );
        }
    }
}

/// The Interpreter lowers no such call either, and refuses it by the same
/// words before it reads the algorithm the statechart calls.
#[test]
fn the_interpreter_refuses_a_text_call_by_name() {
    for case in &CASES {
        let (ok, out) = case.run(&["lower"]);
        assert!(
            !ok,
            "the Interpreter lowers no call of {}:\n{out}",
            case.alias
        );
        assert!(
            out.contains(&case.refusal("ecmascript")),
            "the Interpreter refuses {} by name:\n{out}",
            case.alias
        );
    }
}

/// What Rust spells for each call of [`CASES`], in order, every space removed:
/// a text is written into an empty `SceString` of the return's bound in the
/// machine's storage, which the call hands the algorithm last, and the
/// variable takes it by the store a text proved to fit takes (the bound is 16
/// on both sides); a byte string is written into an empty `SceBytes` and held
/// to the variable's bound; a byte string handed over is lent by `&`, which
/// Rust reads as the `&[u8]` the parameter takes.
const RUST_SPELLINGS: [&[&str]; 3] = [
    &[
        "letmutsce_out=<SceStorageas::sce_portable_bytes::ListStorage>::empty_text();",
        ",&mutsce_out)?;sce_out}",
        "SceString::<16,SceStorage>::within::<16>(",
    ],
    &[
        "letmutsce_out=<SceStorageas::sce_portable_bytes::ListStorage>::empty_list();",
        ",&mutsce_out)?;sce_out}",
        "SceBytes::<16,SceStorage>::from_slice(",
    ],
    &["&(self.frame)"],
];

/// Rust lowers each call: the destination of a text or a byte string returned,
/// and the view of a byte string handed over.
#[test]
fn rust_hands_each_call_a_destination_and_lends_each_byte_string() {
    assert!(
        ALGORITHM_TEXT_CALL_BACKENDS.contains(&Language::Rust),
        "Rust lowers the call"
    );
    for (case, spellings) in CASES.iter().zip(RUST_SPELLINGS) {
        let code = case.generated_rust();
        for held in spellings {
            assert!(
                code.contains(held),
                "no `{held}` in the Rust of {}:\n{code}",
                case.alias
            );
        }
    }
}

/// A text the call may return is held whole by the variable it is assigned
/// to, or the document is refused where it is built: a machine holds the same
/// text wherever it runs.
#[test]
fn a_variable_that_holds_less_than_the_return_is_refused_by_name() {
    let out = CASES[0].refused(
        r#"<data id="out" sce:type="string[16]" expr="''"/>"#,
        r#"<data id="out" sce:type="string[8]" expr="''"/>"#,
    );
    assert!(
        out.contains(
            "`LabelOf` may return a text of 16 bytes, and `out` holds at most 8: declare it \
             at least 16"
        ),
        "the refusal names both bounds:\n{out}"
    );
}

/// What the call returns is taken into a variable of its own kind: a byte
/// string is no text.
#[test]
fn a_byte_string_returned_is_no_text() {
    let out = CASES[1].refused(
        r#"<data id="out" sce:type="bytes[16]" expr="''"/>"#,
        r#"<data id="out" sce:type="string[16]" expr="''"/>"#,
    );
    assert!(
        out.contains(
            "the byte string `BytesOf` returns, assigned to `out`, which is no byte string \
             variable"
        ),
        "the refusal names the kind:\n{out}"
    );
}

/// A text a call returns is the right side of the `<assign>` that holds it and
/// no value anywhere else: not an operand of a guard, and not the whole of a
/// `<log>`'s value either.
#[test]
fn a_text_returned_is_no_value_anywhere_else() {
    let used = "the text `LabelOf` returns, used as a value (it is taken whole by an <assign> \
                to a variable of its type)";
    let in_a_guard = CASES[0].refused(
        r#"<transition event="go">"#,
        r#"<transition event="go" cond="LabelOf(n) === 'some'">"#,
    );
    assert!(
        in_a_guard.contains(used),
        "an operand is refused:\n{in_a_guard}"
    );
    let logged = CASES[0].refused(
        r#"<assign location="out" expr="LabelOf(n)"/>"#,
        r#"<log label="label" expr="LabelOf(n)"/>"#,
    );
    assert!(
        logged.contains(used),
        "a whole call elsewhere is refused:\n{logged}"
    );
}
