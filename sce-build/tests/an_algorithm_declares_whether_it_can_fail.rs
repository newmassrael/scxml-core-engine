//! `<sce:return may-fail="true">` — the integer arithmetic contract's
//! declaration (SCE_FORGE.md §3.4.1).
//!
//! An algorithm whose integer arithmetic can overflow, divide by zero or
//! take a signed MIN / -1 says so on its signature's return, and its
//! callers receive the failure instead of a wrapped or trapped value. This
//! file holds the declaration itself: that the parser reads every spelling
//! the schema admits and refuses the rest instead of reading them as
//! `false`, that the page shows it and reads it back, and that a backend
//! which has not learned the checked lowering refuses the algorithm rather
//! than emitting an unchecked body behind a signature that promises a
//! failure channel.

use sce_build::forge::codegen_matrix::emitting;
use sce_build::forge::generator::lowers_may_fail;
use sce_build::forge::model::{AlgorithmModel, ForgeDocument, ForgeKind};
use sce_build::forge::parser::parse_forge;
use sce_build::forge::unpseudo;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// An algorithm whose `<sce:return>` carries `attr` verbatim.
fn document(attr: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_may_fail" version="1.0">
  <sce:signature>
    <sce:param name="prev" type="uint32"/>
    <sce:return type="uint32"{attr}/>
  </sce:signature>
  <sce:body>
    <sce:return expr="prev + 1"/>
  </sce:body>
</scxml>
"#
    )
}

fn label() -> DocumentLabel<'static> {
    DocumentLabel {
        identifier: "probe_may_fail",
        diagnostic_label: "probe_may_fail",
    }
}

fn algorithm(text: &str) -> AlgorithmModel {
    match parse_forge(text, label()) {
        Ok(Some(ForgeDocument::Algorithm(m))) => m,
        other => panic!("expected an algorithm, got {other:?}"),
    }
}

#[test]
fn every_spelling_the_schema_admits_is_read() {
    for (attr, want) in [
        ("", false),
        (r#" may-fail="false""#, false),
        (r#" may-fail="0""#, false),
        (r#" may-fail="true""#, true),
        (r#" may-fail="1""#, true),
        (r#" may-fail=" true ""#, true),
    ] {
        assert_eq!(
            algorithm(&document(attr)).signature.may_fail,
            want,
            "<sce:return{attr}>"
        );
    }
}

/// A value outside `xs:boolean` is refused in either build: by the schema
/// when the `xsd` feature is on, and by the parser when it is off, where it
/// would otherwise vanish into `false` — the declaration dropped, and the
/// body lowered unchecked.
#[test]
fn a_value_the_schema_does_not_admit_is_refused_not_read_as_false() {
    let err = parse_forge(&document(r#" may-fail="yes""#), label())
        .expect_err("`yes` is not an xs:boolean");
    let text = err.to_string();
    assert!(
        text.contains("may-fail") && text.contains("yes"),
        "the refusal names the attribute and its value: {text}"
    );
}

/// Whether the algorithm can fail is the signature's to say; a body's
/// return saying it too would be a second answer that can disagree.
#[test]
fn a_body_return_cannot_declare_it() {
    let text = document("").replace(
        r#"<sce:return expr="prev + 1"/>"#,
        r#"<sce:return expr="prev + 1" may-fail="true"/>"#,
    );
    let err = parse_forge(&text, label()).expect_err("refused on a body's return");
    assert!(err.to_string().contains("may-fail"), "{err}");
    assert_eq!(
        err.location.line,
        Some(8),
        "placed at the body's <sce:return>: {err}"
    );
}

#[test]
fn the_page_shows_the_declaration_and_reads_it_back() {
    let document = ForgeDocument::Algorithm(algorithm(&document(r#" may-fail="true""#)));
    let rendered = sce_build::forge::pseudo::render(&document).expect("an algorithm renders");
    assert!(
        rendered
            .lines()
            .any(|l| l.starts_with("algorithm ") && l.trim_end().ends_with("-> uint32 may-fail")),
        "the signature line carries the clause:\n{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| panic!("{e:?}\n{rendered}"));
    assert_eq!(
        unpseudo::ir_for_comparison(&document).expect("a model serialises"),
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        "the declaration was lost between the renderer and the reader:\n{rendered}"
    );
}

/// Generate `text` (written as `<stem>.scxml` beside `support`) for `lang`.
fn generate(
    stem: &str,
    text: &str,
    support: &[(&str, &str)],
    lang: Language,
) -> Result<String, String> {
    let dir = tempfile::tempdir().expect("tempdir");
    for (file, body) in support {
        std::fs::write(dir.path().join(file), body).expect("write support document");
    }
    let path = dir.path().join(format!("{stem}.scxml"));
    std::fs::write(&path, text).expect("write document");
    sce_build::compile_forge_file(&path, lang, &[], &ForgeCompileOptions::default())
        .map(|out| out.files[0].1.clone())
        .map_err(|e| e.to_string())
}

/// A backend lowers `may-fail` in the commit that teaches it the checked
/// lowering, and refuses it until then; the refusal is of the declaration,
/// not of the document.
#[test]
fn only_a_backend_with_the_checked_lowering_accepts_the_algorithm() {
    assert!(
        lowers_may_fail(Language::Rust),
        "Rust lowers may-fail since the checked lowering landed"
    );
    for lang in emitting(ForgeKind::Algorithm) {
        let outcome = generate(
            "probe_may_fail",
            &document(r#" may-fail="true""#),
            &[],
            lang,
        );
        match (lowers_may_fail(lang), outcome) {
            (true, Ok(_)) => {}
            (true, Err(err)) => panic!("{lang:?} lowers may-fail and refused it: {err}"),
            (false, Ok(_)) => panic!("{lang:?} emitted a may-fail algorithm it does not check"),
            (false, Err(text)) => assert!(
                text.contains("feature unsupported") && text.contains("may-fail"),
                "{lang:?}: {text}"
            ),
        }
    }
}

/// The same increment, guarded so the range analysis proves it cannot pass
/// `uint32`'s maximum: an algorithm that needs no declaration.
fn guarded_document() -> String {
    document("").replace(
        r#"<sce:return expr="prev + 1"/>"#,
        r#"<sce:if cond="prev &lt; 4294967295">
      <sce:return expr="prev + 1"/>
    </sce:if>
    <sce:return expr="prev"/>"#,
    )
}

/// The contract, enforced (SCE_FORGE.md §3.4.1): an operation the analysis
/// cannot prove safe, in an algorithm that does not declare `may-fail`, is
/// refused — on every backend alike, at the operation as written — and the
/// same operation behind a guard that bounds it is accepted.
#[test]
fn an_undeclared_operation_that_can_fail_is_refused_where_it_is_written() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("probe_may_fail.scxml");
    std::fs::write(&path, document("")).expect("write document");
    for &lang in Language::ALL {
        let err = sce_build::compile_forge_file(&path, lang, &[], &ForgeCompileOptions::default())
            .err()
            .unwrap_or_else(|| panic!("{lang:?} accepted `prev + 1` without may-fail"));
        let text = err.to_string();
        assert!(
            text.contains("`prev + 1` can overflow (uint32)") && text.contains("may-fail"),
            "{lang:?}: {text}"
        );
        assert_eq!(
            err.location.line,
            Some(8),
            "{lang:?}: placed at the body's <sce:return>: {text}"
        );
    }
    std::fs::write(&path, guarded_document()).expect("write document");
    // Accepted wherever an algorithm is emitted at all; a backend with no
    // emitter refuses every algorithm, guarded or not.
    for lang in emitting(ForgeKind::Algorithm) {
        if let Err(err) =
            sce_build::compile_forge_file(&path, lang, &[], &ForgeCompileOptions::default())
        {
            panic!("{lang:?} refused the guarded increment the analysis proves: {err}");
        }
    }
}

/// A shift by a count below 0 has no exact result (SCE_FORGE.md §3.4.1, "The
/// width of a shift"): an algorithm that does not declare `may-fail` is refused
/// at a shift whose count the analysis cannot prove at least 0, on every backend
/// alike, and accepted once a guard bounds the count or its type is unsigned.
#[test]
fn an_undeclared_shift_by_a_count_that_can_be_below_zero_is_refused() {
    let shifting = |count_type: &str, body: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_shift" version="1.0">
  <sce:signature>
    <sce:param name="x" type="uint32"/>
    <sce:param name="k" type="{count_type}"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
        )
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("probe_shift.scxml");
    std::fs::write(
        &path,
        shifting("int32", r#"<sce:return expr="x &lt;&lt; k"/>"#),
    )
    .expect("write document");
    for &lang in Language::ALL {
        let err = sce_build::compile_forge_file(&path, lang, &[], &ForgeCompileOptions::default())
            .err()
            .unwrap_or_else(|| {
                panic!("{lang:?} accepted a shift by an int32 count without may-fail")
            });
        let text = err.to_string();
        assert!(
            // The operation as the attribute writes it (`AttributeSpelling`).
            text.contains("`x &lt;&lt; k` can shift by a count below 0 (int32)")
                && text.contains("may-fail"),
            "{lang:?}: {text}"
        );
        assert_eq!(
            err.location.line,
            Some(9),
            "{lang:?}: placed at the body's <sce:return>: {text}"
        );
    }
    for accepted in [
        shifting(
            "int32",
            r#"<sce:if cond="k &gt;= 0">
      <sce:return expr="x &lt;&lt; k"/>
    </sce:if>
    <sce:return expr="x"/>"#,
        ),
        shifting("uint8", r#"<sce:return expr="x &gt;&gt; k"/>"#),
    ] {
        std::fs::write(&path, accepted).expect("write document");
        for lang in emitting(ForgeKind::Algorithm) {
            if let Err(err) =
                sce_build::compile_forge_file(&path, lang, &[], &ForgeCompileOptions::default())
            {
                panic!("{lang:?} refused a shift by a count proven at least 0: {err}");
            }
        }
    }
}

/// Rust checks every integer operation the analysis cannot prove at its
/// declared width and returns the value inside the `Result` the checks `?`
/// out of; the same document
/// without the declaration, its operation proven, emits the proven operation
/// (SCE_FORGE.md §3.4.1, "A proven operation in Rust") and a plain return.
#[test]
fn rust_checks_each_operation_and_returns_through_a_result() {
    let checked = generate(
        "probe_may_fail",
        &document(r#" may-fail="true""#),
        &[],
        Language::Rust,
    )
    .expect("Rust lowers may-fail");
    for needle in [
        "-> Result<u32, sce_forge_runtime::algorithm::AlgorithmError>",
        "sce_forge_runtime::algorithm::checked::u32::add(prev, 1)?",
        "return Ok(",
    ] {
        assert!(checked.contains(needle), "missing `{needle}`:\n{checked}");
    }
    let plain = generate("probe_may_fail", &guarded_document(), &[], Language::Rust)
        .expect("a proven algorithm generates without the declaration");
    assert!(
        !plain.contains("Result<")
            && !plain.contains("?;")
            && plain.contains("sce_forge_runtime::algorithm::proven::u32::add(prev, 1)"),
        "an undeclared algorithm returns its value through the proven operation:\n{plain}"
    );
}

/// An integer division that lands in a real is real division (SCE_FORGE.md
/// §3.4.1's table), so it is not an integer operation to check — while the
/// integer operation beside it still is.
#[test]
fn a_division_in_float_context_stays_real_division() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_float_ctx" version="1.0">
  <sce:signature>
    <sce:param name="a" type="int32"/>
    <sce:param name="b" type="int32"/>
    <sce:return type="int32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="x" type="float64" init="a / b"/>
    <sce:return expr="a / b"/>
  </sce:body>
</scxml>
"#;
    let out = generate("probe_float_ctx", text, &[], Language::Rust).expect("Rust lowers it");
    assert_eq!(
        out.matches("sce_forge_runtime::algorithm::checked::i32::div(a, b)?")
            .count(),
        1,
        "only the integer division is checked:\n{out}"
    );
    assert!(
        out.contains("a as f64 / b as f64"),
        "the real division stays real:\n{out}"
    );
}

/// An algorithm that does not declare `may-fail` has nowhere to pass a
/// callee's failure on, and no guard of its own can bound what another
/// algorithm does — so its call to a `may-fail` one is refused where it is
/// written.
#[test]
fn an_undeclared_algorithm_cannot_call_a_may_fail_algorithm() {
    let caller = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_caller" version="1.0">
  <sce:import kind="algorithm" src="probe_may_fail.scxml" as="tick"/>
  <sce:signature>
    <sce:param name="n" type="uint32"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="tick(n)"/>
  </sce:body>
</scxml>
"#;
    let callee = document(r#" may-fail="true""#);
    let err = generate(
        "probe_caller",
        caller,
        &[("probe_may_fail.scxml", &callee)],
        Language::Rust,
    )
    .expect_err("a call to a may-fail algorithm is refused");
    assert!(
        err.contains("declares may-fail") && err.contains("cannot be received"),
        "{err}"
    );
    // The statement form is refused the same way.
    let statement = caller.replace(
        r#"<sce:return expr="tick(n)"/>"#,
        r#"<sce:call target="tick" args="n"/>
    <sce:return expr="n"/>"#,
    );
    let err = generate(
        "probe_caller",
        &statement,
        &[("probe_may_fail.scxml", &callee)],
        Language::Rust,
    )
    .expect_err("a <sce:call> of a may-fail algorithm is refused");
    assert!(
        err.contains("declares may-fail") && err.contains("cannot be received"),
        "{err}"
    );
}

/// An algorithm with a precondition on `month`: `attr` on its signature's
/// return.
fn precondition_document(attr: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_require" version="1.0">
  <sce:signature>
    <sce:param name="month" type="uint8"/>
    <sce:return type="uint8"{attr}/>
  </sce:signature>
  <sce:body>
    <sce:require cond="month &gt;= 1 &amp;&amp; month &lt;= 12"/>
    <sce:return expr="month - 1"/>
  </sce:body>
</scxml>
"#
    )
}

/// A precondition fails to the caller, which only a `may-fail` algorithm
/// has: without the declaration it is refused at its `cond`, on every
/// backend alike.
#[test]
fn a_precondition_without_may_fail_is_refused_at_its_condition() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("probe_require.scxml");
    std::fs::write(&path, precondition_document("")).expect("write document");
    for &lang in Language::ALL {
        let err = sce_build::compile_forge_file(&path, lang, &[], &ForgeCompileOptions::default())
            .err()
            .unwrap_or_else(|| panic!("{lang:?} accepted a precondition without may-fail"));
        let text = err.to_string();
        assert!(
            text.contains("<sce:require") && text.contains("drop the precondition"),
            "{lang:?}: {text}"
        );
        assert_eq!(
            err.location.line,
            Some(8),
            "{lang:?}: placed at the <sce:require>: {text}"
        );
    }
}

/// The page shows the precondition and reads it back as the same statement.
#[test]
fn a_precondition_reads_back_from_the_page() {
    let text = precondition_document(r#" may-fail="true""#);
    let document = ForgeDocument::Algorithm(algorithm_named(&text, "probe_require"));
    let rendered = sce_build::forge::pseudo::render(&document).expect("an algorithm renders");
    assert!(
        rendered
            .lines()
            .any(|l| l.trim() == "require month >= 1 && month <= 12"),
        "the page shows the precondition:\n{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| panic!("{e:?}\n{rendered}"));
    assert_eq!(
        unpseudo::ir_for_comparison(&document).expect("a model serialises"),
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        "the precondition was lost between the renderer and the reader:\n{rendered}"
    );
}

/// Each backend returns the `precondition` failure through its own failure
/// channel when the condition does not hold.
#[test]
fn every_backend_returns_a_precondition_failure() {
    let text = precondition_document(r#" may-fail="true""#);
    for lang in emitting(ForgeKind::Algorithm) {
        let out =
            generate("probe_require", &text, &[], lang).unwrap_or_else(|e| panic!("{lang:?}: {e}"));
        let failure = match lang {
            Language::Rust => {
                "return Err(sce_forge_runtime::algorithm::AlgorithmError::Precondition);"
            }
            Language::Kotlin => "com.sce.forge.runtime.AlgorithmError.Precondition",
            Language::Cpp => "SCE::Forge::AlgorithmError::Precondition",
            Language::C11 => "SCE_FORGE_ALGORITHM_PRECONDITION",
            Language::Go => "scealgorithm.Precondition",
            Language::Python => "sce_algorithm.AlgorithmError.PRECONDITION",
            Language::Swift => unreachable!("swift emits no algorithm, so it is not iterated"),
        };
        assert_eq!(
            out.matches(failure).count(),
            1,
            "{lang:?}: one precondition failure:\n{out}"
        );
    }
}

fn algorithm_named(text: &str, name: &'static str) -> AlgorithmModel {
    match parse_forge(
        text,
        DocumentLabel {
            identifier: name,
            diagnostic_label: name,
        },
    ) {
        Ok(Some(ForgeDocument::Algorithm(m))) => m,
        other => panic!("expected an algorithm, got {other:?}"),
    }
}

/// A `may-fail` algorithm passes a callee's failure on from every place a
/// call is written — a `<sce:call>` statement, an initializer, a condition —
/// in each backend's own failure channel (SCE_FORGE.md §3.4.1). Conformance
/// (`algorithm_checked_call`) runs what this spells.
#[test]
fn a_may_fail_caller_passes_the_failure_on_from_every_call() {
    let resources =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources");
    let path = resources.join("algorithm_checked_call.scxml");
    let options = ForgeCompileOptions {
        go_module_prefix: Some("github.com/acme/project/generated".into()),
        ..ForgeCompileOptions::default()
    };
    for lang in emitting(ForgeKind::Algorithm) {
        let out = sce_build::compile_forge_file(&path, lang, &[], &options)
            .unwrap_or_else(|e| panic!("{lang:?}: {e}"));
        let code = &out.files[0].1;
        let passed_on = match lang {
            Language::Rust => "algorithm_checked_arith::algorithm_checked_arith(",
            Language::Kotlin => "com.sce.forge.runtime.SceChecked.take(algorithmCheckedArith(",
            Language::Cpp => "SCE::Forge::Checked::take(sce_failure_,",
            // docs/adr/0175, D11: the take hands the arguments to the function,
            // which writes the value through the take's pointer.
            Language::C11 => "algorithm_checked_arith_take(&sce_failure_, ",
            Language::Go => "scealgorithm.Take[int32](&sceFailure)(",
            // Python's exception passes itself on.
            Language::Python => "algorithm_checked_arith.algorithm_checked_arith(",
            Language::Swift => unreachable!("swift emits no algorithm, so it is not iterated"),
        };
        assert_eq!(
            code.matches(passed_on).count(),
            3,
            "{lang:?}: the three calls pass the failure on:\n{code}"
        );
        if lang == Language::Rust {
            assert_eq!(
                code.matches(")?").count(),
                4,
                "three calls and `s + 1`:\n{code}"
            );
        }
    }
}
