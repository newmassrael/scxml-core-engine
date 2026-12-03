// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A `sce-static` statechart that calls an imported algorithm returning a
//! text (`string[N]`) or a byte string (`bytes[N]`), or taking a byte string,
//! on every lane.
//!
//! The checker judges such a call alike on every lane: the text returned is
//! assigned to a variable of its type, the byte string handed over is a
//! variable of the statechart's. No lane lowers the call yet
//! (`codegen_matrix::ALGORITHM_TEXT_CALL_BACKENDS`), and each refuses the
//! document by one refusal naming the callee and the slot
//! (`static_lowering::text_call_unlowered`, `generate/unsupported-feature`),
//! asked where its lowering of the document begins. Before it, Rust generated a
//! machine whose call of a `bytes[N]` return handed the algorithm no
//! destination and whose byte string argument was no view, and the lanes that
//! hold a text on the heap generated a call no test had run.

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
        let dir = tempfile::tempdir().expect("a scratch directory");
        std::fs::write(dir.path().join(self.file), self.algorithm).expect("write the algorithm");
        let path = dir.path().join("probe.scxml");
        std::fs::write(&path, self.statechart()).expect("write the statechart");
        let out_dir = tempfile::tempdir().expect("an output directory");
        let out = Command::new(sce_codegen_bin())
            .arg("--workspace-root")
            .arg(repo_root())
            .arg("--error-format=json")
            .args(args)
            .arg(&path)
            .arg("-o")
            .arg(out_dir.path())
            .output()
            .expect("invoke sce-codegen");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).into_owned()
                + &String::from_utf8_lossy(&out.stdout),
        )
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
