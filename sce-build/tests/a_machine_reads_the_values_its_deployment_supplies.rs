// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A value the deployment supplies (docs/adr/0109, D12; docs/SCE_ACCEPTED_SUBSET.md
// §2.15, "A value the deployment supplies"): `<data sce:from="deployment">` declares a
// value of a type the deployment gives the machine before it starts. The machine
// reads it and never writes it, so every statement that would write it is refused on
// its own code and on the row of the element; its declaration takes no initial value
// of the document's; and Rust, C++ and C11 build the machine from it while every
// other backend, and the Interpreter's lowering, refuses it by name. A configuration the
// deployment writes under the machine (docs/SCE_ACCEPTED_SUBSET.md §2.8.4) is checked
// against the document when the machine is generated, each refusal on its own code, and
// written beside the machine as the JSON its reader reads. A table, a list of records
// under a bound a build may move (`sce-codegen --limit`), is held to the same rules: no
// statement writes a row or a field of one, and a table past the bound the build was
// given is refused where the machine is built.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Run `sce-codegen <args…> probe.scxml` with JSON diagnostics, `siblings` written
/// beside the document where its imports resolve, and return `(exit_ok, output)`.
fn run(args: &[&str], doc: &str, siblings: &[(&str, &str)]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The record the deployment's `limits` is a value of.
const LIMITS_SCHEMA: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="limits" sce:event-name="limits">
  <datamodel>
    <data id="max_rows" sce:type="uint32" sce:direction="in"/>
    <data id="label" sce:type="string[16]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A child whose own value the deployment would supply.
const DEPLOYED_CHILD: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="run" datamodel="sce-static" name="child">
  <datamodel>
    <data id="limit" sce:type="uint32" sce:from="deployment"/>
  </datamodel>
  <state id="run"/>
</scxml>
"#;

fn siblings() -> Vec<(&'static str, &'static str)> {
    vec![
        ("limits.scxml", LIMITS_SCHEMA),
        ("child.scxml", DEPLOYED_CHILD),
    ]
}

/// A statechart under `datamodel` whose deployment supplies a record and a list, whose
/// `limits` declaration ends with `extra`, and whose `go` transition holds `body`. A
/// statement of the body stands on line [`BODY_LINE`]; the `limits` declaration on
/// line [`LIMITS_LINE`].
fn statechart(datamodel: &str, extra: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}" name="probe">
  <sce:import kind="event-schema" src="limits.scxml" as="Limits"/>
  <datamodel>
    <data id="limits" sce:type="record:Limits" sce:from="deployment"{extra}/>
    <data id="hosts" sce:type="list&lt;string[32]&gt;[4]" sce:from="deployment"/>
    <data id="rows" sce:type="uint32" expr="limits.max_rows"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
{body}
    </transition>
  </state>
</scxml>
"#
    )
}

const LIMITS_LINE: u32 = 6;
const BODY_LINE: u32 = 13;

/// A body that reads both values and writes neither.
const READS: &str =
    r#"      <assign location="count" expr="count + limits.max_rows + len(hosts)"/>"#;

fn check(args: &[&str], doc: &str) -> (bool, String) {
    run(args, doc, &siblings())
}

/// Assert a refusal carries `code` and is placed on `line`.
fn assert_refused_at(out: &str, code: &str, line: u32) {
    let record = out
        .lines()
        .find(|l| l.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("expected {code}, got:\n{out}"));
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "{code} must be placed on line {line}:\n{record}"
    );
}

/// A machine that reads what its deployment supplies, an initial value among the
/// reads, keeps every rule and is lowered by Rust, C++ and C11.
#[test]
fn a_value_the_deployment_supplies_is_read_and_lowered_by_rust_cpp_and_c11() {
    let doc = statechart("sce-static", "", READS);
    let (ok, out) = check(&["check"], &doc);
    assert!(
        ok,
        "the judge takes a value the deployment supplies:\n{out}"
    );
    for language in ["rust", "cpp", "c11"] {
        let (ok, out) = check(&["check", "-l", language], &doc);
        assert!(
            ok,
            "{language} builds the machine from its deployment:\n{out}"
        );
    }
}

/// Every statement that writes a place, held to a place inside a deployment value:
/// each is refused as `validation/deployment-value-assigned`, on its own row, with the
/// place as written as the record's `actual`.
#[test]
fn every_statement_that_writes_a_deployment_value_is_refused() {
    let writes = [
        (
            r#"      <assign location="limits.max_rows" expr="1"/>"#,
            "limits.max_rows",
        ),
        (
            r#"      <assign location="limits" expr="limits"/>"#,
            "limits",
        ),
        (r#"      <sce:append target="hosts" expr="'h'"/>"#, "hosts"),
        (r#"      <sce:clear target="hosts"/>"#, "hosts"),
        (
            r#"      <sce:put target="hosts" key="1" expr="'h'"/>"#,
            "hosts",
        ),
        (r#"      <sce:remove target="hosts" key="1"/>"#, "hosts"),
        (
            r#"      <foreach array="hosts" item="limits"><assign location="count" expr="1"/></foreach>"#,
            "limits",
        ),
        (
            r##"      <send event="go" target="#_internal" idlocation="limits"/>"##,
            "limits",
        ),
    ];
    for (body, place) in writes {
        let (ok, out) = check(&["check"], &statechart("sce-static", "", body));
        assert!(!ok, "a write of `{place}` is refused:\n{out}");
        assert_refused_at(&out, "validation/deployment-value-assigned", BODY_LINE);
        assert!(
            out.contains(&format!("\"actual\":\"{place}\"")),
            "the place written is the record's `actual`:\n{out}"
        );
    }
}

/// The declaration names the deployment as its one source, and takes nothing the
/// document would start it at; it is the host's input, so it is not published.
#[test]
fn a_declaration_of_a_deployment_value_holds_its_rules() {
    // An initial value of the document's, and a publication to the host.
    for extra in [r#" expr="limits""#, r#" sce:direction="out""#] {
        let (ok, out) = check(&["check"], &statechart("sce-static", extra, READS));
        assert!(!ok, "`{extra}` beside sce:from is refused:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", LIMITS_LINE);
    }
    // A source other than the deployment.
    let doc = statechart("sce-static", "", READS).replace(
        r#"sce:type="record:Limits" sce:from="deployment""#,
        r#"sce:type="record:Limits" sce:from="environment""#,
    );
    let (ok, out) = check(&["check"], &doc);
    assert!(!ok, "a source other than the deployment is refused:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", LIMITS_LINE);
    assert!(out.contains("environment"), "{out}");
    // A field built by `<sce:set>`, as a record variable of the document is.
    let doc = statechart("sce-static", "", READS).replace(
        r#"sce:type="record:Limits" sce:from="deployment"/>"#,
        r#"sce:type="record:Limits" sce:from="deployment"><sce:set name="max_rows" expr="1"/><sce:set name="label" expr="''"/></data>"#,
    );
    let (ok, out) = check(&["check"], &doc);
    assert!(
        !ok,
        "a deployment value built by <sce:set> is refused:\n{out}"
    );
    assert_refused_at(&out, "scxml/static-datamodel-rule", LIMITS_LINE);
    // A map, which has no wire form a configuration could be read from
    // (docs/adr/0108, D7).
    let doc = statechart("sce-static", "", READS).replace(
        r#"sce:type="record:Limits" sce:from="deployment""#,
        r#"sce:type="map&lt;uint32, bool&gt;[4]" sce:from="deployment""#,
    );
    let (ok, out) = check(&["check"], &doc);
    assert!(!ok, "a map the deployment would supply is refused:\n{out}");
    assert!(
        out.contains("\"code\":\"scxml/static-datamodel-rule\"") && out.contains("payload schema"),
        "a map has no payload schema:\n{out}"
    );
}

/// `sce:settled` (docs/adr/0116, the amendment of 2026-12-27): the name a server's store holds a
/// value of the deployment under, whose value it compares and says. A text or an enum's variant is
/// both; a record is neither; the name is words parted by dots; and on a value the deployment does
/// not give, nothing reads it. Red if a value no store compares is taken, or a name on a value the
/// document gives itself is passed over.
#[test]
fn a_settled_value_is_a_text_or_an_enum_under_a_name() {
    let declared = |ty: &str, attributes: &str| {
        statechart("sce-static", "", READS).replace(
            r#"<data id="rows""#,
            &format!(r#"<data id="held" sce:type="{ty}" {attributes}/><data id="rows""#),
        )
    };
    let settled = |ty: &str, name: &str| {
        declared(
            ty,
            &format!(r#"sce:from="deployment" sce:settled="{name}""#),
        )
    };
    for name in ["identity.issuer", "tenant", "a.b_2.c"] {
        let (ok, out) = check(&["check"], &settled("string[64]", name));
        assert!(ok, "{name} is a name:\n{out}");
    }
    for (ty, name, says) in [
        ("string[64]", "", "parted by dots"),
        ("string[64]", "Identity", "parted by dots"),
        ("string[64]", "identity..issuer", "parted by dots"),
        ("string[64]", "2nd", "parted by dots"),
        ("string[64]", "an issuer", "parted by dots"),
        ("record:Limits", "limits", "a string or an enum"),
        ("uint32", "rows", "a string or an enum"),
        ("list&lt;string[32]&gt;[4]", "hosts", "a string or an enum"),
    ] {
        let (ok, out) = check(&["check"], &settled(ty, name));
        assert!(!ok, "{ty} settled as \"{name}\" is refused:\n{out}");
        assert!(
            out.contains("\"code\":\"scxml/static-datamodel-rule\"") && out.contains(says),
            "{ty} settled as \"{name}\":\n{out}"
        );
    }
    let own = declared("string[64]", r#"expr="'a'" sce:settled="tenant""#);
    let (ok, out) = check(&["check"], &own);
    assert!(
        !ok,
        "a value of the document's own is settled by nobody:\n{out}"
    );
    assert!(
        out.contains("\"code\":\"validation/sce-attribute-unread\"") && out.contains("settled"),
        "{out}"
    );
}

/// Under any other data model the attribute is read by nothing, and refused so.
#[test]
fn a_deployment_value_under_another_data_model_is_unread() {
    let doc = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="ecmascript" name="probe">
  <datamodel>
    <data id="limit" expr="1" sce:from="deployment"/>
  </datamodel>
  <state id="s"/>
</scxml>
"#;
    let (ok, out) = check(&["check"], doc);
    assert!(!ok, "sce:from outside sce-static is refused:\n{out}");
    assert!(
        out.contains("\"code\":\"validation/sce-attribute-unread\""),
        "the attribute is unread there:\n{out}"
    );
}

/// A child session is started by its parent, which has no deployment value to give
/// it: an `<invoke>` of a child that declares one is refused at the invoke.
#[test]
fn a_child_that_declares_a_deployment_value_is_refused_at_its_invoke() {
    let doc = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <invoke id="worker" type="scxml" src="child.scxml"/>
  </state>
</scxml>
"#;
    let (ok, out) = check(&["check"], doc);
    assert!(!ok, "a child with a deployment value is refused:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 8);
    assert!(out.contains("limit"), "the child's value is named:\n{out}");
}

/// Rust and C++ read a value the deployment supplies (docs/adr/0109, D0), and C11 (D12
/// as amended 2026-12-07); every other backend, and the Interpreter's lowering, refuses
/// it by name where the `<data>` is walked, rather than starting the machine on a value
/// no deployment gave.
#[test]
fn every_other_backend_refuses_a_deployment_value_by_name() {
    // A number alone, which every backend lowers as a variable, so the refusal is
    // the deployment value's and no other construct's.
    let doc = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="limit" sce:type="uint32" sce:from="deployment"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <assign location="count" expr="count + limit"/>
    </transition>
  </state>
</scxml>
"#;
    for language in Language::ALL {
        let name = language.canonical_name();
        let (ok, out) = check(&["check", "-l", name], doc);
        match language {
            Language::Rust | Language::Cpp | Language::C11 => {
                assert!(ok, "{name} reads a deployment value:\n{out}");
            }
            Language::Kotlin | Language::Go | Language::Python | Language::Swift => {
                assert!(!ok, "{name} reads no deployment value yet:\n{out}");
                assert!(
                    out.contains("\"code\":\"generate/unsupported-feature\""),
                    "{name} refuses it by name:\n{out}"
                );
                assert!(
                    out.contains("a value a deployment supplies has no"),
                    "the refusal says what {name} does not read:\n{out}"
                );
            }
        }
    }
    let (ok, out) = check(&["lower"], doc);
    assert!(!ok, "the Interpreter reads no deployment value:\n{out}");
    assert!(
        out.contains("generate/unsupported-feature")
            && out.contains("a value a deployment supplies has no ecmascript lowering"),
        "the Interpreter refuses it by name:\n{out}"
    );
}

/// A machine whose deployment supplies the number `limit`, which an initial value and
/// a statement read.
const LIMIT_DOC: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="limit" sce:type="uint32" sce:from="deployment"/>
    <data id="count" sce:type="uint32" expr="limit"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <assign location="count" expr="count + limit"/>
    </transition>
  </state>
</scxml>
"#;

/// What `generate -l c11` writes for `doc`: every `.h` and `.c` file, joined.
fn generated_c11(doc: &str) -> String {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings() {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .arg("generate")
        .arg("-l")
        .arg("c11")
        .arg("-o")
        .arg(&out_dir)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    let said =
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "c11 generates the machine:\n{said}");
    c_files(&out_dir)
}

/// Every `.h` and `.c` file of `dir`, joined: the C a generation wrote there.
fn c_files(dir: &Path) -> String {
    let mut code = String::new();
    for entry in std::fs::read_dir(dir).expect("read the output") {
        let path = entry.expect("an entry").path();
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext == "h" || ext == "c")
        {
            code.push_str(&std::fs::read_to_string(&path).expect("read a generated file"));
        }
    }
    code
}

/// C11 builds the machine from its deployment (docs/adr/0109, D12 as amended
/// 2026-12-07): the header declares the struct of the values and the reader of the
/// configuration, which reads the object by the lift's reader and each member by the
/// reader of its type; every start takes the deployment, and the construction copies
/// each value in before any variable takes its initial value. The reader hands the
/// code of a refusal out with its sentence, read in the machine's own unit: the
/// runtime spells each sentence once per translation unit and knows a sentence's
/// code by its storage, so a host that asked `sce_payload_refusal_code` in its own
/// unit found none. Red if the reader writes no `*code`.
#[test]
fn c11_builds_the_machine_from_its_deployment() {
    let code = generated_c11(LIMIT_DOC);
    for held in [
        "probe_deployment_t;",
        "_DEPLOYMENT_POINTER_CAP ",
        "probe_deployment_read(const char *text, ",
        "uint8_t *code)",
        "*code = sce_refusal != NULL ? sce_payload_refusal_code(sce_refusal) : 0u;",
        "sce_payload_lift(text, ",
        "sce_payload_field(&sce_fields, \"limit\", &sce_at);",
        "sce_refusal = sce_payload_value_u32(sce_at, sce_into);",
        "(void)sce_payload_pointer_of_path(pointer, pointer_cap, sce_path);",
        "probe_init(",
        "_deployment_t *deployment)",
        "sm->policy.v_limit = deployment->v_limit;",
    ] {
        assert!(
            code.contains(held),
            "no `{held}` in the C11 machine:\n{code}"
        );
    }
    // Between the copy and the end of the construction's initial values
    // (`_issue_session_identity`), the variable takes its initial value.
    let copied = code
        .find("sm->policy.v_limit = deployment->v_limit;")
        .expect("the value is copied in");
    let after = &code[copied..];
    let built = after
        .find("_issue_session_identity(sm, session_id);")
        .expect("the construction issues the session's identity after its variables");
    assert!(
        after[..built].contains("sm->policy.v_count = "),
        "the value is copied in before the initial value that reads it:\n{code}"
    );
}

/// A deployment of the machine `probe` whose entry ends with `lines`.
fn deployment(lines: &str) -> String {
    format!(
        "version: \"1.0\"\ntopology:\n  host:\n    machines:\n      probe:\n        source: \
         probe.scxml\n{lines}"
    )
}

/// The configuration of [`statechart`]'s machine, written in the deployment.
const CONFIG: &str =
    "        config:\n          limits: { label: main, max_rows: 200 }\n          \
                      hosts: [a.example, b.example]\n";

/// `generate -l <language> --deploy` of [`statechart`]'s machine, which reads its two
/// values, with `deploy` as its deployment: whether it succeeded, what it said, and
/// the configuration the build wrote beside the machine, if it wrote one.
fn generate_deployed(language: &str, deploy: &str) -> (bool, String, Option<String>) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings() {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, statechart("sce-static", "", READS)).expect("write probe");
    let deploy_path = dir.path().join("deploy.yaml");
    std::fs::write(&deploy_path, deploy).expect("write deploy");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .arg("generate")
        .arg("-l")
        .arg(language)
        .arg("-o")
        .arg(&out_dir)
        // The configuration is what is asked of the run, not the C++ formatting.
        .arg("--no-format")
        .arg("--deploy")
        .arg(&deploy_path)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    let config = std::fs::read_to_string(out_dir.join("probe.config.json")).ok();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
        config,
    )
}

/// A configuration written under the machine is checked against the values its
/// document declares and written beside the machine as the JSON its reader reads: one
/// object of the values by id, in declaration order, each record's fields in the
/// order its schema declares them, whatever order the deployment wrote them in. The
/// manifest lists each value with its type.
#[test]
fn a_configuration_in_the_deployment_is_written_beside_the_machine() {
    for language in ["rust", "cpp"] {
        let (ok, out, config) = generate_deployed(language, &deployment(CONFIG));
        assert!(ok, "{language} takes the configuration:\n{out}");
        assert_eq!(
            config.as_deref().map(str::trim_end),
            Some(r#"{"limits":{"max_rows":200,"label":"main"},"hosts":["a.example","b.example"]}"#),
            "{language}:\n{out}"
        );
        assert!(
            out.contains(r#""deployment":[{"id":"limits","type":"record:Limits"}"#),
            "the manifest lists each value with its type:\n{out}"
        );
    }
}

/// A file the deployment names is the host's to read at start: the build checks only
/// that the machine reads a configuration, and writes none of its own.
#[test]
fn a_configuration_file_is_left_to_the_host() {
    let (ok, out, config) = generate_deployed(
        "rust",
        &deployment("        config_file: /etc/probe/config.json\n"),
    );
    assert!(ok, "a file the host reads is accepted:\n{out}");
    assert!(
        config.is_none(),
        "the build writes no configuration of its own"
    );
}

/// Each refusal of a configuration the deployment writes, on its own code: a value
/// the document declares and the deployment leaves out, a key the document declares no
/// value of, and a value that is no value of its type by its payload schema.
#[test]
fn each_refusal_of_a_configuration_has_its_own_code() {
    for (lines, code, actual) in [
        (
            "        config:\n          limits: { label: main, max_rows: 200 }\n",
            "mesh/deploy-config-missing",
            "hosts",
        ),
        ("", "mesh/deploy-config-missing", "limits"),
        (
            "        config:\n          limits: { label: main, max_rows: 200 }\n          \
             hosts: []\n          host: [a]\n",
            "mesh/deploy-config-unknown",
            "host",
        ),
        (
            "        config:\n          limits: { label: main, max_rows: -1 }\n          \
             hosts: []\n",
            "mesh/deploy-config-invalid",
            "config/limits/max_rows",
        ),
        (
            "        config:\n          limits: { label: main, max_rows: 1, extra: 2 }\n          \
             hosts: []\n",
            "mesh/deploy-config-invalid",
            "config/limits/extra",
        ),
        (
            "        config:\n          limits: { label: main, max_rows: 1 }\n          \
             hosts: [a, b, c, d, e]\n",
            "mesh/deploy-config-invalid",
            "config/hosts",
        ),
    ] {
        let (ok, out, config) = generate_deployed("rust", &deployment(lines));
        assert!(!ok, "`{lines}` is refused:\n{out}");
        assert!(
            out.contains(&format!("\"code\":\"{code}\"")),
            "`{lines}` is {code}:\n{out}"
        );
        assert!(
            out.contains(&format!("\"actual\":\"{actual}\"")),
            "`{lines}` names `{actual}`:\n{out}"
        );
        assert!(config.is_none(), "a refused configuration is not written");
    }
}

/// The directory of the statechart fixtures, where `static_deployment.scxml` and its
/// `deployment/` stand.
fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel")
}

/// What `generate -l <language> --deploy <deploy>` of the fixture `machine`, each a file
/// of [`fixtures`], writes beside the machine as `<machine>.config.json`.
fn built_configuration(language: &str, deploy: &str, machine: &str) -> String {
    let dir = tempdir().expect("tempdir");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .arg("generate")
        .arg("-l")
        .arg(language)
        .arg("-o")
        .arg(dir.path())
        .arg("--no-format")
        .arg("--deploy")
        .arg(fixtures().join(deploy))
        .arg(fixtures().join(format!("{machine}.scxml")))
        .output()
        .expect("invoke sce-codegen");
    let said =
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{language}:\n{said}");
    std::fs::read_to_string(dir.path().join(format!("{machine}.config.json")))
        .unwrap_or_else(|e| panic!("{language} wrote no configuration ({e}):\n{said}"))
}

/// The configuration `deployment/deploy.yaml` writes under `static_deployment` is the
/// text the Rust and C++ machines are built from in their own tests
/// (`a_machine_reads_its_deployments_values.rs`,
/// `AMachineReadsItsDeploymentsValuesTest.cpp`): what the build writes beside each
/// machine is the committed `deployment/static_deployment.config.json`, byte for byte.
#[test]
fn the_build_writes_the_configuration_the_machines_read() {
    let kept = std::fs::read_to_string(fixtures().join("deployment/static_deployment.config.json"))
        .expect("the committed configuration");
    for language in ["rust", "cpp"] {
        assert_eq!(
            built_configuration(language, "deployment/deploy.yaml", "static_deployment"),
            kept,
            "{language}: the build writes the committed text"
        );
    }
}

/// The table `deployment/table.yaml` writes under `static_deployed_table`, a row a line
/// with its fields in an order of the deployment's own, is the text the Rust and C++
/// machines are built from in those tests: what the build writes beside the machine,
/// for each backend that builds it, is the committed
/// `deployment/static_deployed_table.config.json`, byte for byte, each row's fields in
/// the order the row's schema declares them.
#[test]
fn the_build_writes_the_table_the_machines_read() {
    let kept =
        std::fs::read_to_string(fixtures().join("deployment/static_deployed_table.config.json"))
            .expect("the committed table");
    assert_eq!(
        kept.matches(r#"{"chip":"#).count(),
        24,
        "the committed table holds the rows the scenario reads"
    );
    for language in ["rust", "cpp", "c11"] {
        assert_eq!(
            built_configuration(language, "deployment/table.yaml", "static_deployed_table"),
            kept,
            "{language}: the build writes the committed text"
        );
    }
}

/// The record a row of [`table`]'s list is a value of.
const ROW_SCHEMA: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="row" sce:event-name="i2c.row">
  <datamodel>
    <data id="chip" sce:type="uint8" sce:direction="in"/>
    <data id="reg" sce:type="uint16" sce:direction="in"/>
    <data id="bits" sce:type="uint8" sce:direction="in"/>
    <data id="wait_ms" sce:type="uint16" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A statechart whose deployment supplies a table, a list of at most four records
/// under the limit `i2c_rows`, beside a record and two numbers of its own, and whose
/// `go` transition holds `body`. A statement of the body stands on line
/// [`TABLE_BODY_LINE`].
fn table(body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="row.scxml" as="Row"/>
  <datamodel>
    <data id="rows" sce:type="list&lt;record:Row&gt;[i2c_rows=4]" sce:from="deployment"/>
    <data id="row" sce:type="record:Row">
      <sce:set name="chip" expr="0"/>
      <sce:set name="reg" expr="0"/>
      <sce:set name="bits" expr="0"/>
      <sce:set name="wait_ms" expr="0"/>
    </data>
    <data id="cursor" sce:type="uint32" expr="0"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
{body}
    </transition>
  </state>
</scxml>
"#
    )
}

const TABLE_BODY_LINE: u32 = 18;

fn check_table(args: &[&str], body: &str) -> (bool, String) {
    run(args, &table(body), &[("row.scxml", ROW_SCHEMA)])
}

/// Every way a row of the table is read, by an index: a field of the row in an
/// assignment and in a guard of an `<if>`, the row whole into a record of its schema,
/// and each row as the item of a loop, a field of it read there and by the loop's
/// index. The judge takes them all, and Rust, C++ and C11 lower them.
#[test]
fn a_row_of_a_deployed_table_is_read_by_index_on_rust_cpp_and_c11() {
    let reads = r#"      <assign location="count" expr="count + rows[cursor].reg"/>
      <if cond="rows[cursor].wait_ms &gt; 0">
        <assign location="row" expr="rows[cursor]"/>
      </if>
      <assign location="row" expr="rows[len(rows) - 1]"/>
      <foreach array="rows" item="each" index="i">
        <assign location="count" expr="count + each.wait_ms + rows[i].bits"/>
      </foreach>"#;
    let (ok, out) = check_table(&["check"], reads);
    assert!(ok, "the judge takes each read of a row:\n{out}");
    for language in ["rust", "cpp", "c11"] {
        let (ok, out) = check_table(&["check", "-l", language], reads);
        assert!(ok, "{language} lowers each read of a row:\n{out}");
    }
}

/// Every statement that would write the table, a row of it or a field of a row is
/// refused as `validation/deployment-value-assigned`, on its own row, with the place
/// as written as the record's `actual`; and a field of a row is not written through
/// the item of a loop over the table either, which a `<foreach>` binds to be read.
#[test]
fn every_statement_that_writes_a_deployed_table_is_refused() {
    let writes = [
        (
            r#"      <assign location="rows[0].reg" expr="1"/>"#,
            "rows[0].reg",
        ),
        (
            r#"      <assign location="rows[cursor]" expr="row"/>"#,
            "rows[cursor]",
        ),
        (r#"      <assign location="rows" expr="rows"/>"#, "rows"),
        (r#"      <sce:append target="rows" expr="row"/>"#, "rows"),
        (r#"      <sce:clear target="rows"/>"#, "rows"),
        (
            r#"      <foreach array="rows" item="rows"><assign location="count" expr="1"/></foreach>"#,
            "rows",
        ),
        (
            r#"      <foreach array="rows" item="each" index="rows"><assign location="count" expr="1"/></foreach>"#,
            "rows",
        ),
    ];
    for (body, place) in writes {
        let (ok, out) = check_table(&["check"], body);
        assert!(!ok, "a write of `{place}` is refused:\n{out}");
        assert_refused_at(
            &out,
            "validation/deployment-value-assigned",
            TABLE_BODY_LINE,
        );
        assert!(
            out.contains(&format!("\"actual\":\"{place}\"")),
            "the place written is the record's `actual`:\n{out}"
        );
    }
    let (ok, out) = check_table(
        &["check"],
        r#"      <foreach array="rows" item="each"><assign location="each.reg" expr="1"/></foreach>"#,
    );
    assert!(!ok, "a field of a loop's row is not written:\n{out}");
    assert!(
        out.contains("each.reg"),
        "the refusal names the place:\n{out}"
    );
}

/// What a build of the table machine said and wrote.
struct BuiltTable {
    ok: bool,
    said: String,
    /// The configuration the build wrote beside the machine, if it wrote one.
    config: Option<String>,
    /// The C the build wrote, every `.h` and `.c` file joined; empty for another
    /// language.
    c: String,
}

/// `sce-codegen [--limit <limit>]... generate -l <language> --deploy` of the table
/// machine the fixture directory holds (`static_deployed_table.scxml`, here under the
/// name `probe` a deployment of [`deployment`] gives it), its deployment writing
/// `rows` rows under it.
fn build_table(language: &str, limits: &[&str], rows: usize) -> BuiltTable {
    let dir = tempdir().expect("tempdir");
    let machine = std::fs::read_to_string(fixtures().join("static_deployed_table.scxml"))
        .expect("the table machine")
        .replace(r#"name="static_deployed_table""#, r#"name="probe""#);
    assert!(
        machine.contains(r#"name="probe""#),
        "the fixture is named as the deployment names it"
    );
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, machine).expect("write probe");
    std::fs::copy(
        fixtures().join("schema_i2c_row.scxml"),
        dir.path().join("schema_i2c_row.scxml"),
    )
    .expect("copy the schema of a row");
    let written: Vec<String> = (0..rows)
        .map(|row| format!("{{ chip: 72, reg: {row}, bits: 1, wait_ms: 0 }}"))
        .collect();
    let deploy_path = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy_path,
        deployment(&format!(
            "        config:\n          rows: [{}]\n",
            written.join(", ")
        )),
    )
    .expect("write deploy");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let mut command = Command::new(sce_codegen_bin());
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json");
    for limit in limits {
        command.arg("--limit").arg(limit);
    }
    let out = command
        .arg("generate")
        .arg("-l")
        .arg(language)
        .arg("-o")
        .arg(&out_dir)
        .arg("--no-format")
        .arg("--deploy")
        .arg(&deploy_path)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    BuiltTable {
        ok: out.status.success(),
        said: String::from_utf8_lossy(&out.stderr).into_owned()
            + &String::from_utf8_lossy(&out.stdout),
        config: std::fs::read_to_string(out_dir.join("probe.config.json")).ok(),
        c: c_files(&out_dir),
    }
}

/// Assert `built` refused a table of `rows` rows as past the `bound` the build holds
/// it to: `mesh/deploy-config-invalid` at the table, saying both numbers, and no
/// configuration written.
fn assert_past_the_bound(built: &BuiltTable, rows: usize, bound: u32) {
    assert!(
        !built.ok,
        "{rows} rows are past the {bound} the table holds:\n{}",
        built.said
    );
    assert!(
        built
            .said
            .contains("\"code\":\"mesh/deploy-config-invalid\""),
        "a table past its bound is no value of its type:\n{}",
        built.said
    );
    assert!(
        built.said.contains("\"actual\":\"config/rows\""),
        "the refusal names the table:\n{}",
        built.said
    );
    assert!(
        built
            .said
            .contains(&format!("holds {rows} elements, past the {bound} ")),
        "the refusal says how many rows it was given and how many it holds:\n{}",
        built.said
    );
    assert!(
        built.config.is_none(),
        "a refused configuration is not written"
    );
}

/// The table machine is built by Rust, C++ and C11 from a deployment that fills its
/// table to the bound it is written with, 32 rows: the build writes every row beside
/// the machine, and C11's reader of the configuration opens the list within that
/// bound and holds it in a list of that many rows.
#[test]
fn a_deployed_table_within_its_bound_is_built_by_rust_cpp_and_c11() {
    for language in ["rust", "cpp", "c11"] {
        let built = build_table(language, &[], 32);
        assert!(built.ok, "{language} builds the table:\n{}", built.said);
        let config = built
            .config
            .unwrap_or_else(|| panic!("{language} wrote no configuration:\n{}", built.said));
        assert!(
            config.starts_with(
                r#"{"rows":[{"chip":72,"reg":0,"bits":1,"wait_ms":0},{"chip":72,"reg":1,"#
            ),
            "{language}: each row's fields in the order its schema declares them:\n{config}"
        );
        assert_eq!(
            config.matches(r#"{"chip":"#).count(),
            32,
            "{language}: every row is written"
        );
        if language == "c11" {
            for held in [
                "sce_payload_list_open_within(sce_value, 0u, 32u,",
                "record_row_list_32_t",
                "sce_forge_checked_held_index_from_",
            ] {
                assert!(
                    built.c.contains(held),
                    "no `{held}` in the C11 machine:\n{}",
                    built.c
                );
            }
        }
    }
}

/// A table of one row more than the bound is refused where the machine is built,
/// whichever backend it is built for, before anything is written.
#[test]
fn a_deployed_table_past_its_bound_is_refused_where_the_machine_is_built() {
    for language in ["rust", "cpp", "c11"] {
        assert_past_the_bound(&build_table(language, &[], 33), 33, 32);
    }
}

/// The bound is the limit `i2c_rows`, which a build moves (`sce-codegen --limit`,
/// docs/SCE_ACCEPTED_SUBSET.md §2.15, "A bound is written in the type"): a table the
/// document as written takes is refused by a build given a smaller number, and a
/// build given a larger one takes a table of hundreds of rows, which C11's reader
/// then opens within the number the build was given and holds in a list of it.
#[test]
fn a_limit_moves_the_bound_a_deployed_table_is_held_to() {
    let small = ["i2c_rows=8"];
    let built = build_table("rust", &small, 8);
    assert!(built.ok, "eight rows fit a table of eight:\n{}", built.said);
    assert_past_the_bound(&build_table("rust", &small, 9), 9, 8);

    let large = ["i2c_rows=512"];
    assert_past_the_bound(&build_table("c11", &large, 513), 513, 512);
    let built = build_table("c11", &large, 400);
    assert!(
        built.ok,
        "four hundred rows fit a table of 512:\n{}",
        built.said
    );
    assert_eq!(
        built
            .config
            .as_deref()
            .map(|config| config.matches(r#"{"chip":"#).count()),
        Some(400),
        "every row is written:\n{}",
        built.said
    );
    for held in [
        "sce_payload_list_open_within(sce_value, 0u, 512u,",
        "record_row_list_512_t",
    ] {
        assert!(
            built.c.contains(held),
            "no `{held}` in the C11 machine built at 512:\n{}",
            built.c
        );
    }
    assert!(
        !built.c.contains("record_row_list_32_t"),
        "no list of the bound as written is left in a machine built at 512:\n{}",
        built.c
    );
}
