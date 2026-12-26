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
//! C11 lowers a byte string returned or lent on the plain call path
//! (`codegen_matrix::ALGORITHM_BYTES_CALL_BACKENDS`, docs/adr/0187, D3): it
//! hands the algorithm the destination its machine holds for the call and
//! lends a byte string as `sce_forge_bytes_view_t`. C++ lowers the same calls
//! (docs/adr/0187, D3 as amended): it takes the `OwnedBytes` of the return's bound
//! the algorithm answers and holds it to the variable's bound, and lends a byte
//! string as the `SCE::Forge::Span<const std::uint8_t>` the parameter takes.
//! Every other lane, and C11 and C++ for a text and for a call through an
//! adapter,
//! refuses the document by one refusal naming the callee and the slot
//! (`static_lowering::text_call_unlowered`, `generate/unsupported-feature`),
//! asked where its lowering of the document begins. Before it, Rust generated a machine whose call of a `bytes[N]`
//! return handed the algorithm no destination and whose byte string argument was
//! no view, and the lanes that hold a text on the heap generated a call no test
//! had run.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::{
    ALGORITHM_BYTES_CALL_BACKENDS, ALGORITHM_TEXT_CALL_BACKENDS,
};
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

/// [`BYTES_OF`], declared `may-fail`: what C11 hands its failure record to.
const BYTES_OF_CHECKED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="bytes_of" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="bytes[16]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[16]"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// [`BYTES_OF_CHECKED`] built through a working list beside its output
/// (SCE_FORGE.md §4.12, v2): what a C11 machine hands the `<symbol>_work_t` it
/// holds for the call (docs/adr/0082, section 7).
const BYTES_OF_WORKING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="bytes_of" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="bytes[16]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;uint8&gt;[4]"/>
    <sce:append target="seen" expr="n"/>
    <sce:var name="out" type="bytes[16]"/>
    <sce:foreach item="s" in="seen">
      <sce:append target="out" expr="s"/>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that takes a byte string and returns its length.
const SIZE_OF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="size_of" version="1.0">
  <sce:signature>
    <sce:param name="data" type="bytes[256]"/>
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
    /// Whether the call returns a text, which a lane that lowers a byte string
    /// alone refuses.
    text: bool,
}

const CASES: [Case; 3] = [
    Case {
        file: "algorithm_label_of.scxml",
        algorithm: LABEL_OF,
        alias: "LabelOf",
        location: r#"<data id="out" sce:type="string[16]" expr="''"/>"#,
        expr: "LabelOf(n)",
        what: "returns a text",
        text: true,
    },
    Case {
        file: "algorithm_bytes_of.scxml",
        algorithm: BYTES_OF,
        alias: "BytesOf",
        location: r#"<data id="out" sce:type="bytes[16]" expr="''"/>"#,
        expr: "BytesOf(n)",
        what: "returns a byte string",
        text: false,
    },
    Case {
        file: "algorithm_size_of.scxml",
        algorithm: SIZE_OF,
        alias: "SizeOf",
        location: r#"<data id="out" sce:type="uint32" expr="0"/>"#,
        expr: "SizeOf(frame)",
        what: "takes a byte string (its parameter 1)",
        text: false,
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

    /// Whether `language` lowers the call: every one where it lowers a text,
    /// and a byte string's where it lowers that alone.
    fn lowered_on(&self, language: Language) -> bool {
        ALGORITHM_TEXT_CALL_BACKENDS.contains(&language)
            || (!self.text && ALGORITHM_BYTES_CALL_BACKENDS.contains(&language))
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
        self.generated(Language::Rust, &["rs"])
    }

    /// What `language` generates for the case's statechart, which it must
    /// generate: every file of one of `extensions` written, joined, with every
    /// space removed.
    fn generated(&self, language: Language, extensions: &[&str]) -> String {
        let out_dir = tempfile::tempdir().expect("an output directory");
        let lane = language.canonical_name();
        let (ok, out) = self.run_document(
            &self.statechart(),
            &["generate", "-l", lane],
            Some(out_dir.path()),
        );
        assert!(ok, "{lane} lowers the call of {}:\n{out}", self.alias);
        let mut code = String::new();
        files_of(out_dir.path(), extensions, &mut code);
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

/// Every file under `dir` of one of `extensions`, appended to `into`.
fn files_of(dir: &Path, extensions: &[&str], into: &mut String) {
    for entry in std::fs::read_dir(dir).expect("read the output directory") {
        let path = entry.expect("an entry of the output directory").path();
        if path.is_dir() {
            files_of(&path, extensions, into);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| extensions.contains(&ext))
        {
            into.push_str(&std::fs::read_to_string(&path).expect("read a generated file"));
        }
    }
}

/// Each lane that lowers no call of an algorithm that returns a text or a
/// byte string, or takes a byte string, refuses the statechart by name, the
/// callee and the slot, and not by whatever its lowering met first; a lane
/// that lowers a byte string's call alone refuses a text's so.
#[test]
fn every_lane_that_lowers_no_text_call_refuses_it_by_name() {
    for &language in Language::ALL {
        let lane = language.canonical_name();
        for case in CASES.iter().filter(|case| !case.lowered_on(language)) {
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
/// machine's storage, which the call hands the algorithm last, its failure
/// handed on by `?`, and the variable takes it where it stands by the store a
/// text proved to fit takes (the bound is 16 on both sides); a byte string is
/// written into an empty `SceBytes` by a call that answers nothing, since the
/// algorithm declares no `may-fail` and every append of it is proven within
/// its bound (SCE_FORGE.md §4.12), and held to the variable's bound where it
/// stands (docs/adr/0175, amendment of 2026-12-09); a byte string
/// handed over is lent by `&`, which Rust reads as the `&[u8]` the parameter
/// takes.
const RUST_SPELLINGS: [&[&str]; 3] = [
    &[
        "letmutsce_out=<SceStorageas::sce_forge_runtime::portable::ListStorage>::empty_text();",
        ",&mutsce_out)?;sce_out}",
        "self.v_out.assign_within::<16>(",
    ],
    &[
        "letmutsce_out=<SceStorageas::sce_forge_runtime::portable::ListStorage>::empty_list();",
        ",&mutsce_out);sce_out}",
        "self.v_out.assign_from_slice(",
    ],
    &["&(self.v_frame)"],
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

/// What C11 spells for the byte string calls of [`CASES`], every space
/// removed: the call of `BytesOf` is handed the destination its machine holds
/// for it in the one scratch, a `<symbol>_bytes_t` the machine's header
/// declares, and no failure record, since the algorithm declares no
/// `may-fail`; it answers nothing, every append of it proven within its bound
/// (SCE_FORGE.md §4.12), and the view of what it wrote is held to the
/// variable's bound before it is copied. The byte string `SizeOf` is handed is
/// lent as the view of its buffer and its length.
const C11_SPELLINGS: [&[&str]; 2] = [
    &[
        "_bytes_tinto_",
        ",&sm->scratch.call.into_",
        ")),(sce_forge_bytes_view_t){(constuint8_t*)(&sm->scratch.call.into_",
        ")->bytes,(&sm->scratch.call.into_",
        ")->len}",
        "sce_forge_bounded_bytes(&sce_failure_,((void)(",
    ],
    &[
        "(sce_forge_bytes_view_t){(constuint8_t*)",
        "frame.data,",
        "frame.len}",
    ],
];

/// C11 lowers each byte string call of the plain path (docs/adr/0187, D3): the
/// destination of a byte string returned, which the machine holds, and the view
/// of a byte string handed over.
#[test]
fn c11_hands_each_byte_string_call_a_destination_and_lends_each_byte_string() {
    assert!(
        ALGORITHM_BYTES_CALL_BACKENDS.contains(&Language::C11)
            && !ALGORITHM_TEXT_CALL_BACKENDS.contains(&Language::C11),
        "C11 lowers a byte string's call and no text's"
    );
    for (case, spellings) in CASES[1..].iter().zip(C11_SPELLINGS) {
        let code = case.generated(Language::C11, &["c", "h"]);
        for held in spellings {
            assert!(
                code.contains(held),
                "no `{held}` in the C11 of {}:\n{code}",
                case.alias
            );
        }
    }
    let code = CASES[1].generated(Language::C11, &["c", "h"]);
    assert!(
        !code.contains(",&sce_failure_)||("),
        "an algorithm that declares no `may-fail` takes no failure record:\n{code}"
    );
    assert!(
        !code.contains(
            "||(sce_forge_algorithm_fail(&sce_failure_,SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED)"
        ),
        "a call whose appends are proven within its bound records no capacity failure:\n{code}"
    );
}

/// An algorithm that declares `may-fail` takes the statement's failure record
/// after the destination, and records its own failure there first.
#[test]
fn c11_hands_a_may_fail_algorithm_its_failure_record_after_the_destination() {
    let case = Case {
        algorithm: BYTES_OF_CHECKED,
        ..CASES[1]
    };
    let code = case.generated(Language::C11, &["c", "h"]);
    assert!(
        code.contains(",&sce_failure_)||(sce_forge_algorithm_fail(&sce_failure_,"),
        "the failure record follows the destination:\n{code}"
    );
}

/// An algorithm that builds a working list beside the byte string it returns
/// takes the `<symbol>_work_t` its caller holds after the destination and
/// before the failure record (docs/adr/0082, section 7): the machine holds it
/// in a union of its scratch of its own, `call_work`, apart from the calls'
/// union that holds the destination, since the two are live during the call.
#[test]
fn c11_hands_an_algorithm_its_working_lists_after_the_destination() {
    let case = Case {
        algorithm: BYTES_OF_WORKING,
        ..CASES[1]
    };
    let code = case.generated(Language::C11, &["c", "h"]);
    let declared = code
        .find("_work_twork_")
        .unwrap_or_else(|| panic!("the machine holds the work of the call:\n{code}"));
    let rest = &code[declared + "_work_twork_".len()..];
    let symbol = &rest[..rest.find(';').expect("the member ends")];
    assert!(
        code.contains(&format!("{symbol}_work_twork_{symbol};}}call_work;")),
        "the work is a member of the union `call_work`:\n{code}"
    );
    assert!(
        code.contains(&format!(
            ",&sm->scratch.call.into_{symbol},&sm->scratch.call_work.work_{symbol},\
             &sce_failure_)||("
        )),
        "the work follows the destination, and the failure record follows it:\n{code}"
    );
    let plain = CASES[1].generated(Language::C11, &["c", "h"]);
    assert!(
        !plain.contains("call_work") && !plain.contains("_work_t"),
        "an algorithm that builds no working list is handed no work:\n{plain}"
    );
}

/// C11 and C++ lower no call made through an adapter that returns or takes a
/// byte string, and refuse it by name, the callee, the slot and the adapter's
/// reason, where their lowering of the document begins.
#[test]
fn a_byte_string_call_through_an_adapter_is_refused_by_name() {
    let algorithm = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="bytes_of" version="1.0">
  <sce:signature>
    <sce:param name="ids" type="list&lt;uint32&gt;[64]"/>
    <sce:return type="bytes[16]"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[16]"/>
    <sce:append target="out" expr="1"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;
    let case = Case {
        algorithm,
        ..CASES[1]
    };
    let statechart = case
        .statechart()
        .replace("BytesOf(n)", "BytesOf(ids)")
        .replace(
            r#"<data id="n" sce:type="uint8" expr="3"/>"#,
            r#"<data id="ids" sce:type="list&lt;uint32&gt;[4]"/>"#,
        );
    for lane in ["c11", "cpp"] {
        let out_dir = tempfile::tempdir().expect("an output directory");
        let (ok, out) =
            case.run_document(&statechart, &["generate", "-l", lane], Some(out_dir.path()));
        assert!(
            !ok,
            "{lane} lowers no byte string call through an adapter:\n{out}"
        );
        assert!(
            out.contains(&format!(
                "`BytesOf(…)`: an imported algorithm that returns a byte string and takes a \
                 record, a list or a value of an enum has no {lane} lowering of the call yet"
            )),
            "{lane} refuses the call by the slot and the adapter:\n{out}"
        );
    }
}

/// What C++ spells for the byte string calls of [`CASES`], every space
/// removed: the `OwnedBytes` of the return's bound `BytesOf` answers is held to the
/// variable's bound by the runtime's checked holding, which records a byte string
/// past the bound in the statement's failure record; the byte string `SizeOf` is
/// handed is lent as the span of the variable that holds it, `v_frame`, the
/// member a C++ machine keeps `frame` in. The calls are written where the
/// machine's transitions are, in the policy's methods in its header.
const CPP_SPELLINGS: [&[&str]; 2] = [
    &["::SCE::Forge::Checked::held<::SCE::Forge::OwnedBytes<16,::SCE::Forge::Inline>>(sce_failure_,"],
    &["SCE::Forge::Span<conststd::uint8_t>(v_frame)"],
];

/// C++ lowers each byte string call of the plain path (docs/adr/0187, D3 as
/// amended): the value of a byte string returned, held to the variable's bound,
/// and the view of a byte string handed over.
#[test]
fn cpp_takes_each_byte_string_returned_and_lends_each_byte_string() {
    assert!(
        ALGORITHM_BYTES_CALL_BACKENDS.contains(&Language::Cpp)
            && !ALGORITHM_TEXT_CALL_BACKENDS.contains(&Language::Cpp),
        "C++ lowers a byte string's call and no text's"
    );
    for (case, spellings) in CASES[1..].iter().zip(CPP_SPELLINGS) {
        let code = case.generated(Language::Cpp, &["h"]);
        for held in spellings {
            assert!(
                code.contains(held),
                "no `{held}` in the C++ of {}:\n{code}",
                case.alias
            );
        }
    }
    let code = CASES[1].generated(Language::Cpp, &["h"]);
    assert!(
        !code.contains("SCE::Forge::Checked::take(sce_failure_,"),
        "an algorithm that declares no `may-fail` answers no result to take:\n{code}"
    );
}

/// An algorithm that declares `may-fail` answers the runtime's result, whose
/// failure the statement's failure record takes before the bytes are held.
#[test]
fn cpp_takes_a_may_fail_algorithm_s_bytes_out_of_its_result() {
    let case = Case {
        algorithm: BYTES_OF_CHECKED,
        ..CASES[1]
    };
    let code = case.generated(Language::Cpp, &["h"]);
    assert!(
        code.contains("SCE::Forge::Checked::take(sce_failure_,"),
        "the result is taken by the failure record:\n{code}"
    );
}
