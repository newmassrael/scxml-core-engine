// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An algorithm reads an element of a list of records at an index by a field
//! of a number or a `bool`, `xs[i].f` (SCE_FORGE.md §4.12), on every backend
//! that generates algorithms: a list parameter's, a working list's and the
//! output's, each as the backend reads any element of that list, and the field
//! as it reads a loop item's. The read is an index read of the integer
//! arithmetic contract (§3.4.1), one rule for every list: checked where it runs
//! in a `may-fail` body unless the analysis proves it inside, and refused in a
//! body that declares no failure unless it proves it.
//!
//! * A `may-fail` body reads a parameter's element at an index no guard holds
//!   inside through each backend's checked read, and a working list's and the
//!   output's under a length guard through its plain read.
//! * A body that declares no failure reads under a length guard, Rust through
//!   the proved read, and is refused at a read no guard holds inside.
//! * A field that is no number or `bool` is refused at the field, by name.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::emitting_in_part;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// A record of a `uint64` and a `uint32`.
const PAIR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_pair" sce:event-name="probe.pair">
  <datamodel>
    <data id="hi" sce:type="uint64" sce:direction="in"/>
    <data id="lo" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record of a `uint64` and a text.
const NAMED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_named" sce:event-name="probe.named">
  <datamodel>
    <data id="hi" sce:type="uint64" sce:direction="in"/>
    <data id="name" sce:type="string" sce:max-size="8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The pairs whose `hi` is above the one at `at`, at most three (`kept`, a
/// working list), then those of them whose `lo` is at least the first one's,
/// at most four (`picked`, the output); fails `precondition` where the first
/// one picked has a `hi` of 7. A parameter's element is read at an index no
/// guard holds inside (`pairs[at].hi`), a working list's and the output's
/// under a length guard (`kept[0].lo`, `picked[0].hi`).
const PICK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_pick" version="1.0">
  <sce:import kind="event-schema" src="probe_pair.scxml" as="Pair"/>
  <sce:signature>
    <sce:param name="pairs" type="list&lt;record:Pair&gt;"/>
    <sce:param name="at" type="uint32"/>
    <sce:return type="list&lt;record:Pair&gt;[4]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="kept" type="list&lt;record:Pair&gt;[3]"/>
    <sce:foreach item="p" in="pairs">
      <sce:if cond="p.hi &gt; pairs[at].hi &amp;&amp; len(kept) &lt; 3">
        <sce:append target="kept" expr="p"/>
      </sce:if>
    </sce:foreach>
    <sce:var name="least" type="uint32" init="0"/>
    <sce:if cond="len(kept) &gt; 0">
      <sce:assign target="least" expr="kept[0].lo"/>
    </sce:if>
    <sce:var name="picked" type="list&lt;record:Pair&gt;[4]"/>
    <sce:foreach item="k" in="kept">
      <sce:if cond="k.lo &gt;= least &amp;&amp; len(picked) &lt; 4">
        <sce:append target="picked" expr="k"/>
      </sce:if>
    </sce:foreach>
    <sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(picked) &gt; 0">
      <sce:assign target="first" expr="picked[0].hi"/>
    </sce:if>
    <sce:require cond="first !== 7"/>
    <sce:return expr="picked"/>
  </sce:body>
</scxml>
"#;

/// An algorithm named `name` over a list of [`PAIR`] records that declares no
/// failure, returning a `uint64`, whose body is `body`.
fn over_pairs(name: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="event-schema" src="probe_pair.scxml" as="Pair"/>
  <sce:signature>
    <sce:param name="pairs" type="list&lt;record:Pair&gt;"/>
    <sce:return type="uint64"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// The first pair's `hi` under a guard that holds the read inside.
const GUARDED: &str = r#"<sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(pairs) &gt; 0">
      <sce:assign target="first" expr="pairs[0].hi"/>
    </sce:if>
    <sce:return expr="first"/>"#;

/// The first pair's `hi`, read where no guard holds it inside.
const UNGUARDED: &str = r#"<sce:return expr="pairs[0].hi"/>"#;

/// The first [`NAMED`] record's text, which is no number or `bool`.
const TEXT_FIELD: &str = r#"<sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(pairs) &gt; 0 &amp;&amp; pairs[0].name === 'a'">
      <sce:assign target="first" expr="1"/>
    </sce:if>
    <sce:return expr="first"/>"#;

/// A directory that holds the schemas and each of `documents`, by its name.
fn written(documents: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("probe_pair.scxml"), PAIR).expect("write the schema");
    std::fs::write(dir.path().join("probe_named.scxml"), NAMED).expect("write the schema");
    for (name, document) in documents {
        std::fs::write(dir.path().join(format!("{name}.scxml")), document)
            .expect("write the algorithm");
    }
    dir
}

/// What `language` generates for the document at `path`. Go is handed the
/// module path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    compile_forge_file(path, language, &[], &options)
}

/// Every file `language` generates for the document at `path`, as one text
/// with no whitespace.
fn compact(path: &Path, language: Language) -> String {
    generated(path, language)
        .unwrap_or_else(|e| {
            panic!(
                "{}: an algorithm that reads a field at an index is generated: {}",
                language.canonical_name(),
                e.error
            )
        })
        .files
        .iter()
        .flat_map(|(_, text)| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// What `language` writes for each read of [`PICK`]: the parameter's checked
/// read, the working list's and the output's plain one.
fn expected(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => &[
            "sce_forge_runtime::algorithm::at_ref(&pairs,at)?.hi",
            "sce_forge_runtime::algorithm::proven::at_ref(&kept,0).lo",
            ",0).hi",
        ],
        Language::C11 => &[
            "sce_forge_checked_index_from_u(&sce_failure_,at,pairs.len)",
            "pairs.data[at].hi",
            "sce_work_->kept.items[0].lo",
            ".items[0].hi",
        ],
        Language::Cpp => &[
            "SCE::Forge::Checked::at(sce_failure_,pairs,at).hi",
            "kept[0].lo",
            "picked[0].hi",
        ],
        Language::Go => &[
            "scealgorithm.AtU(&sceFailure,pairs[:],uint64(at)).Hi",
            "kept[0].Lo",
            "picked[0].Hi",
        ],
        Language::Kotlin => &[
            "com.sce.forge.runtime.SceChecked.at(pairs,at.toLong()).hi",
            "kept[0].lo",
            "picked[0].hi",
        ],
        Language::Python => &[
            "sce_algorithm.at(pairs,at).hi",
            "kept[0].lo",
            "picked[0].hi",
        ],
        Language::Swift => &["(tryChecked.at(pairs,at)).hi", "kept[0].lo", "picked[0].hi"],
    }
}

/// Every backend that generates algorithms reads a field of an element of a
/// parameter's, a working list's and the output's list of records at an
/// index, each as it reads any element of that list.
#[test]
fn every_backend_reads_a_field_of_an_element_at_an_index() {
    let dir = written(&[("probe_pick", PICK)]);
    let path = dir.path().join("probe_pick.scxml");
    let languages: Vec<Language> = emitting_in_part(ForgeKind::Algorithm).collect();
    assert!(
        languages.contains(&Language::Swift),
        "Swift generates algorithms in part: {languages:?}"
    );
    let mut missing = Vec::new();
    for language in languages {
        let code = compact(&path, language);
        for text in expected(language) {
            if !code.contains(text) {
                missing.push(format!(
                    "{}: `{text}` in:\n{code}",
                    language.canonical_name()
                ));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "what each backend writes for a field read at an index is not found:\n{}",
        missing.join("\n")
    );
}

/// Rust reads the output at an index through the proved read of the list the
/// caller's destination holds, and the parameter's element through the checked
/// one, which the guard on `len(picked)` and the missing guard on `at` decide.
#[test]
fn rust_checks_the_read_no_guard_holds_and_proves_the_others() {
    let dir = written(&[("probe_pick", PICK)]);
    let code = compact(&dir.path().join("probe_pick.scxml"), Language::Rust);
    assert!(
        !code.contains("proven::at_ref(&pairs,at)"),
        "`pairs[at]` is no read a guard holds inside:\n{code}"
    );
    assert!(
        !code.contains("algorithm::at_ref(&kept,0)?"),
        "`kept[0]` is held inside by `len(kept) > 0`:\n{code}"
    );
}

/// A body that declares no failure reads a field at an index a length guard
/// holds inside on every backend, and Rust prints it through the proved read.
#[test]
fn a_guarded_read_is_proven_in_a_body_that_declares_no_failure() {
    let dir = written(&[("probe_guarded", &over_pairs("probe_guarded", GUARDED))]);
    let path = dir.path().join("probe_guarded.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let code = compact(&path, language);
        if language == Language::Rust {
            assert!(
                code.contains("sce_forge_runtime::algorithm::proven::at_ref(&pairs,0).hi"),
                "the read is the proved read:\n{code}"
            );
            assert!(
                !code.contains("AlgorithmError"),
                "the algorithm declares no failure:\n{code}"
            );
        }
    }
}

/// A read no guard holds inside, in a body that declares no failure, is refused
/// on every backend as an index read that can miss: the field read at an index
/// is judged as any index read is.
#[test]
fn an_unguarded_read_is_refused_in_a_body_that_declares_no_failure() {
    let dir = written(&[("probe_unguarded", &over_pairs("probe_unguarded", UNGUARDED))]);
    let path = dir.path().join("probe_unguarded.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let lane = language.canonical_name();
        let refusal = match generated(&path, language) {
            Ok(_) => panic!("{lane} generated a read of `pairs[0]` that can miss"),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        assert!(
            matches!(
                record.code,
                DiagnosticCode::AlgorithmUndeclaredIntegerFailure
            ),
            "{lane}: {}",
            refusal.error
        );
    }
}

/// A text field of an element is no field an index reads: it is refused at
/// the field, naming the read and the repair, on every backend.
#[test]
fn a_text_field_is_refused_at_an_index() {
    // The same signature over a list of [`NAMED`] records.
    let document =
        over_pairs("probe_text", TEXT_FIELD).replace("probe_pair.scxml", "probe_named.scxml");
    let dir = written(&[("probe_text", &document)]);
    let path: PathBuf = dir.path().join("probe_text.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let lane = language.canonical_name();
        let refusal = match generated(&path, language) {
            Ok(_) => panic!("{lane} generated a text field read at an index"),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::ExpressionUnsupportedConstruct)
                && why.contains("`pairs[…].name`")
                && why.contains("<sce:foreach> item"),
            "{lane}: {why}"
        );
    }
}
