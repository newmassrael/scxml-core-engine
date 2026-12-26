// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text an algorithm stores whole in a local, by its `init` or by an
//! `<sce:assign>`, is held to the bound the local's type states
//! (SCE_FORGE.md §3.4.1; docs/adr/0192, the amendment of 2026-12-26). The build
//! proves the value within the bound, from the bounds of what it reads and the
//! guards that reach the store, or an algorithm that declares `may-fail` fails
//! `capacity-exceeded` past it, on every backend and in the Interpreter alike,
//! or the document is refused by name: the local, its bound, what the value can
//! hold, and the two ways out. An optional text and an optional byte string are
//! held so by their present value. C++ holds a text local in place
//! (docs/adr/0086, section 16.12), so it judges every value where it stores it
//! and never after.
//!
//! The bound is what everything after the store reads: `len(held)` of a
//! `string[16]` fits a `uint8`, and a callee whose parameter is a `string[16]`
//! takes `held`. A store past the bound made both false, and nothing failed.
//!
//! What the check answers when the body runs is asked of every lane that runs an
//! algorithm by the conformance fixture `algorithm_text_local`.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// The parameters the bodies below read: `tag`, of the local's own bound,
/// `wide`, longer than it, and `flag`.
const TEXTS: &str = r#"    <sce:param name="tag" type="string[16]"/>
    <sce:param name="wide" type="string[512]"/>
    <sce:param name="flag" type="bool"/>
"#;

/// The optional parameters of the bodies that hold a value that may be absent:
/// `near` of the local's own bound, and `given`, longer than it.
fn optionals(elem: &str) -> String {
    format!(
        r#"    <sce:param name="near" type="optional&lt;{elem}[16]&gt;"/>
    <sce:param name="given" type="optional&lt;{elem}[512]&gt;"/>
"#
    )
}

/// The algorithm `probe` of `params` whose `<sce:return>` states `returned` and
/// whose body is `body`.
fn probe(params: &str, returned: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
{params}    <sce:return {returned}/>
  </sce:signature>
  <sce:body>
{body}  </sce:body>
</scxml>
"#
    )
}

/// A return of the length of a `string[16]`, which its bound alone proves
/// within a `uint8`, in an algorithm that declares no failure and in one that
/// does.
const INFALLIBLE: &str = r#"type="uint8""#;
const MAY_FAIL: &str = r#"type="uint8" may-fail="true""#;

/// The four stores of `held` the build proves: a literal of 16 bytes, a text of
/// the same bound, a longer one a guard bounds, and a choice of the two by the
/// same test.
const PROVEN: &str = r#"    <sce:var name="held" type="string[16]" init="'sixteen bytes ok'"/>
    <sce:if cond="flag">
      <sce:assign target="held" expr="tag"/>
    </sce:if>
    <sce:if cond="len(wide) &lt; 9">
      <sce:assign target="held" expr="wide"/>
    </sce:if>
    <sce:assign target="held" expr="len(wide) &lt;= 16 ? wide : tag"/>
    <sce:return expr="len(held)"/>
"#;

/// `held` given the longer text by its `init`.
const AT_THE_INIT: &str = r#"    <sce:var name="held" type="string[16]" init="wide"/>
    <sce:return expr="len(held)"/>
"#;

/// `held` given the longer text by an `<sce:assign>`.
const AT_AN_ASSIGNMENT: &str = r#"    <sce:var name="held" type="string[16]" init="''"/>
    <sce:if cond="flag">
      <sce:assign target="held" expr="wide"/>
    </sce:if>
    <sce:return expr="len(held)"/>
"#;

/// A directory that holds each of `documents` as `<name>.scxml`, and the path of
/// the first.
fn written(documents: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, document) in documents {
        std::fs::write(dir.path().join(format!("{name}.scxml")), document)
            .expect("write the document");
    }
    let path = dir.path().join(format!("{}.scxml", documents[0].0));
    (dir, path)
}

/// What `language` generates for the document at `path`. Go is handed the module
/// path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(path, language, &[], &options)
}

/// Every file `language` generates for `document`, joined, with no whitespace.
fn compact_unit(document: &str, language: Language) -> String {
    let (_dir, path) = written(&[("probe", document)]);
    let output = generated(&path, language).unwrap_or_else(|refusal| {
        panic!(
            "refused on {}: {}",
            language.canonical_name(),
            refusal.error
        )
    });
    output
        .files
        .iter()
        .flat_map(|(_, text)| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The algorithm of `document` as the Interpreter runs it: what its lowering
/// installs, past the runtime library.
fn lowered(document: &str) -> String {
    let (_dir, path) = written(&[("probe", document)]);
    let installed = lower_algorithm_document(path.to_str().expect("a utf-8 path"))
        .unwrap_or_else(|refusal| panic!("the Interpreter refused it: {}", refusal.error))
        .install;
    let (_, body) = installed
        .split_once("$SceStatic.algorithms.probe = ")
        .expect("the lowering installs `probe`");
    body.to_string()
}

/// `language`'s name of the failure a value past its bound is.
fn capacity_exceeded(language: Language) -> &'static str {
    match language {
        Language::Rust | Language::Cpp => "AlgorithmError::CapacityExceeded",
        Language::Kotlin => "AlgorithmError.CapacityExceeded",
        Language::Go => "scealgorithm.CapacityExceeded",
        Language::C11 => "SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED",
        Language::Python => "AlgorithmError.CAPACITY_EXCEEDED",
        Language::Swift => "AlgorithmError.capacityExceeded",
    }
}

/// The length of the text `held` as `language` reads it, in UTF-8 bytes.
fn length_of_held(language: Language) -> &'static str {
    match language {
        Language::Rust => "held.len()",
        Language::Kotlin => "held.encodeToByteArray().size",
        Language::Cpp => "held.size()",
        Language::Go => "len(held)",
        Language::C11 => "sce_text_length(held)",
        Language::Python => "len(held.encode(\"utf-8\"))",
        Language::Swift => "held.utf8.count",
    }
}

/// The condition of each `if` of `code`, the whole unit `language` generates with
/// no whitespace, whose branch is the failure of a value past its bound.
fn capacity_checks(code: &str, language: Language) -> Vec<String> {
    let failure = capacity_exceeded(language);
    code.match_indices(failure)
        .map(|(at, _)| {
            let before = &code[..at];
            let opened = before.rfind("if").expect("a failure is an `if`'s branch");
            before[opened..].to_string()
        })
        .collect()
}

/// The backends that check a stored value by the length of the local that holds
/// it, after the store: all but C++, whose local has room for its bound and no
/// more ([`cpp_held_store`]).
fn check_after_the_store(languages: &[Language]) -> Vec<Language> {
    languages
        .iter()
        .copied()
        .filter(|&language| language != Language::Cpp)
        .collect()
}

/// The store of `value` in the text `local` of a C++ body that can fail, and the
/// return of the failure the store recorded, in the unit with no whitespace.
fn cpp_held_store(local: &str, value: &str) -> String {
    format!(
        "SCE::Forge::Checked::assign(sce_failure_,{local},{value});\
         if(sce_failure_.failed())return"
    )
}

/// What `refusal`, the answer of `route`, says, held to be
/// `algorithm/value-past-bound`.
fn refusal_text(refusal: Located<ForgeError>, route: &str) -> String {
    let record = refusal.error.to_diagnostics().remove(0);
    let why = refusal.error.to_string();
    assert!(
        matches!(record.code, DiagnosticCode::AlgorithmValuePastBound),
        "{route}: {:?}: {why}",
        record.code
    );
    why
}

/// What each of `languages` and the Interpreter say of the document at `path`,
/// which every one refuses in the same words.
fn refused_everywhere(path: &Path, languages: &[Language]) -> String {
    let mut said: Vec<(String, String)> = Vec::new();
    for &language in languages {
        let route = language.canonical_name().to_string();
        match generated(path, language) {
            Ok(_) => panic!("{route} generated a value past its bound"),
            Err(refusal) => said.push((route.clone(), refusal_text(refusal, &route))),
        }
    }
    let route = "the Interpreter".to_string();
    match lower_algorithm_document(path.to_str().expect("a utf-8 path")) {
        Ok(_) => panic!("{route} lowered a value past its bound"),
        Err(refusal) => said.push((route.clone(), refusal_text(refusal, &route))),
    }
    let (_, first) = said[0].clone();
    for (route, why) in &said {
        assert_eq!(why, &first, "{route} says what every other route does");
    }
    first
}

/// The backends that hold an optional text in an algorithm's local: all but C11,
/// whose optional text is a record's field alone.
fn hold_an_optional_text() -> Vec<Language> {
    Language::ALL
        .iter()
        .copied()
        .filter(|language| *language != Language::C11)
        .collect()
}

/// The backends that hold an optional byte string in an algorithm's local.
const HOLD_OPTIONAL_BYTES: &[Language] = &[Language::Kotlin, Language::Go, Language::Python];

/// A longer text stored in the local is refused on every route in an algorithm
/// that declares no failure, at its `init` and at an assignment. Each body
/// returns `len(held)` as a `uint8`, which the bound of `held` proved to fit
/// while the local held the longer text: 300 bytes answered 44.
#[test]
fn a_text_that_can_pass_its_locals_bound_is_refused_on_every_route() {
    for body in [AT_THE_INIT, AT_AN_ASSIGNMENT] {
        let (_dir, path) = written(&[("probe", &probe(TEXTS, INFALLIBLE, body))]);
        assert_eq!(
            refused_everywhere(&path, Language::ALL),
            "algorithm 'probe': `wide` is not proven within the 16 bytes of the local `held` \
             (it can hold 512 bytes) — declare <sce:return may-fail=\"true\">, under which a \
             longer value fails `capacity-exceeded` when the body runs, or guard the store by the \
             value's `len`"
        );
    }
}

/// The bound of a local is what a call lends it by: `held` is lent to a
/// `string[16]` of the callee, whose own body answers its length as a `uint8` by
/// that bound. The caller that stored a longer text in `held` lent it on past
/// the callee's bound, and is refused at the store.
#[test]
fn a_local_lent_to_a_callee_of_its_bound_holds_no_longer_text() {
    let caller = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe" version="1.0">
  <sce:import kind="algorithm" src="probe_length.scxml" as="probe_length"/>
  <sce:signature>
    <sce:param name="wide" type="string[512]"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:var name="held" type="string[16]" init="wide"/>
    <sce:return expr="probe_length(held)"/>
  </sce:body>
</scxml>
"#;
    let callee = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_length" version="1.0">
  <sce:signature>
    <sce:param name="text" type="string[16]"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(text)"/>
  </sce:body>
</scxml>
"#;
    let (_dir, path) = written(&[("probe", caller), ("probe_length", callee)]);
    let why = refused_everywhere(&path, Language::ALL);
    assert!(
        why.contains("`wide` is not proven within the 16 bytes of the local `held`"),
        "{why}"
    );
}

/// A value the build proves within the bound is stored with no check, in an
/// algorithm that declares no failure and in one that does: on no backend is a
/// value past a bound a failure the body can answer. The Interpreter, which
/// checks what a `may-fail` body does whatever is proven of it, holds the value
/// there, and never in an algorithm that declares no failure. So does C++, whose
/// every store goes through the runtime: in a body that can fail none is made
/// that a broken proof would stop the program at.
#[test]
fn a_text_proven_within_its_locals_bound_is_stored_unchecked() {
    for returned in [INFALLIBLE, MAY_FAIL] {
        let document = probe(TEXTS, returned, PROVEN);
        for &language in Language::ALL {
            let code = compact_unit(&document, language);
            assert!(
                capacity_checks(&code, language).is_empty(),
                "{} checks a proven store:\n{code}",
                language.canonical_name()
            );
        }
        let code = compact_unit(&document, Language::Cpp);
        let (through, never) = if returned == MAY_FAIL {
            ("SCE::Forge::Checked::assign(sce_failure_,held,", "Proven::")
        } else {
            ("SCE::Forge::Proven::assign(held,", "Checked::")
        };
        assert!(
            code.contains("::SCE::Forge::OwnedText<16,::SCE::Forge::Inline>held{};"),
            "C++ holds the local in place:\n{code}"
        );
        assert_eq!(code.matches(through).count(), 4, "each store:\n{code}");
        assert!(!code.contains(never), "and no other:\n{code}");
        let code = lowered(&document);
        assert_eq!(
            code.contains(".bounded("),
            returned == MAY_FAIL,
            "the Interpreter holds a stored text where a body can fail:\n{code}"
        );
    }
}

/// An algorithm that declares `may-fail` stores the longer text and fails
/// `capacity-exceeded` past the bound, by one check of the local's length after
/// the store, on every backend but C++; a store of the same body the build
/// proves has none. C++ and the Interpreter hold each value as they store it.
#[test]
fn a_may_fail_algorithm_holds_a_longer_text_to_the_bound_when_it_runs() {
    let guarded = r#"    <sce:var name="held" type="string[16]" init="'none'"/>
    <sce:if cond="flag">
      <sce:assign target="held" expr="tag"/>
    </sce:if>
    <sce:if cond="!flag">
      <sce:assign target="held" expr="wide"/>
    </sce:if>
    <sce:return expr="len(held)"/>
"#;
    for body in [AT_THE_INIT, AT_AN_ASSIGNMENT, guarded] {
        let document = probe(TEXTS, MAY_FAIL, body);
        for language in check_after_the_store(Language::ALL) {
            let code = compact_unit(&document, language);
            let checks = capacity_checks(&code, language);
            assert_eq!(
                checks.len(),
                1,
                "{} checks the one store it cannot prove:\n{code}",
                language.canonical_name()
            );
            assert!(
                checks[0].contains(length_of_held(language)) && checks[0].contains("16"),
                "{} holds the length of the local to 16: `{}`",
                language.canonical_name(),
                checks[0]
            );
        }
        let code = compact_unit(&document, Language::Cpp);
        assert!(
            code.contains(&cpp_held_store("held", "wide")),
            "C++ holds `wide` to the room of the local:\n{code}"
        );
        let code = lowered(&document);
        assert!(
            code.contains("$SceStatic.bounded(wide, 16)"),
            "the Interpreter holds `wide` to 16 bytes:\n{code}"
        );
    }
}

/// An optional text local is held by its present value: `null`, a text and an
/// optional text of its bound are proven, a longer optional text is refused, and
/// checked where the algorithm declares `may-fail`.
#[test]
fn an_optional_text_local_is_held_by_its_present_value() {
    let of = |value: &str| {
        format!(
            r#"    <sce:var name="kept" type="optional&lt;string[16]&gt;" init="{value}"/>
    <sce:if cond="kept !== null">
      <sce:return expr="len(kept.value)"/>
    </sce:if>
    <sce:return expr="0"/>
"#
        )
    };
    let params = optionals("string");
    for value in ["null", "near", "'none'"] {
        for returned in [INFALLIBLE, MAY_FAIL] {
            let document = probe(&params, returned, &of(value));
            for language in hold_an_optional_text() {
                let code = compact_unit(&document, language);
                assert!(
                    capacity_checks(&code, language).is_empty(),
                    "{} checks `{value}`:\n{code}",
                    language.canonical_name()
                );
            }
        }
    }
    let (_dir, path) = written(&[("probe", &probe(&params, INFALLIBLE, &of("given")))]);
    let why = refused_everywhere(&path, &hold_an_optional_text());
    assert!(
        why.contains(
            "`given` is not proven within the 16 bytes of the local `kept` (it can hold 512 bytes)"
        ),
        "{why}"
    );
    let document = probe(&params, MAY_FAIL, &of("given"));
    let code = compact_unit(&document, Language::Cpp);
    assert!(
        code.contains(&cpp_held_store("kept", "given")),
        "C++ holds the present value to the room of the local:\n{code}"
    );
    for language in check_after_the_store(&hold_an_optional_text()) {
        let code = compact_unit(&document, language);
        let checks = capacity_checks(&code, language);
        assert_eq!(checks.len(), 1, "{}:\n{code}", language.canonical_name());
        assert!(
            checks[0].contains("kept") && checks[0].contains("16"),
            "{} holds the present value to 16: `{}`",
            language.canonical_name(),
            checks[0]
        );
    }
    let code = lowered(&document);
    assert!(
        code.contains(
            "$SceStatic.mapPresent(given, function ($scePresent) { return \
             $SceStatic.bounded($scePresent, 16); })"
        ),
        "the Interpreter holds the present value to 16 bytes:\n{code}"
    );
}

/// An optional byte string is held as an optional text is, on the backends an
/// algorithm's local holds one on.
#[test]
fn an_optional_byte_string_local_is_held_by_its_present_value() {
    let of = |value: &str| {
        format!(
            r#"    <sce:var name="kept" type="optional&lt;bytes[16]&gt;" init="{value}"/>
    <sce:if cond="kept !== null">
      <sce:return expr="len(kept.value)"/>
    </sce:if>
    <sce:return expr="0"/>
"#
        )
    };
    let params = optionals("bytes");
    for &language in HOLD_OPTIONAL_BYTES {
        let lane = language.canonical_name();
        let proven = compact_unit(&probe(&params, MAY_FAIL, &of("near")), language);
        assert!(
            capacity_checks(&proven, language).is_empty(),
            "{lane}:\n{proven}"
        );
        let checked = compact_unit(&probe(&params, MAY_FAIL, &of("given")), language);
        assert_eq!(
            capacity_checks(&checked, language).len(),
            1,
            "{lane}:\n{checked}"
        );
        let (_dir, path) = written(&[("probe", &probe(&params, INFALLIBLE, &of("given")))]);
        let why = match generated(&path, language) {
            Ok(_) => panic!("{lane} generated a byte string past its bound"),
            Err(refusal) => refusal_text(refusal, lane),
        };
        assert!(
            why.contains("`given` is not proven within the 16 bytes of the local `kept`"),
            "{lane}: {why}"
        );
    }
}

/// An optional text an algorithm returns is read by its callers at the bound the
/// return states, and no backend holds it there: it is proven, or refused,
/// whether or not the algorithm declares `may-fail`. A local of the return's
/// type is the way out the refusal names, since a store of the local is held.
#[test]
fn an_optional_text_returned_is_proven_or_refused_on_every_route() {
    let params = optionals("string");
    let infallible = r#"type="optional&lt;string[16]&gt;""#;
    let may_fail = r#"type="optional&lt;string[16]&gt;" may-fail="true""#;
    let given = "    <sce:return expr=\"given\"/>\n";
    for returned in [infallible, may_fail] {
        let (_dir, path) = written(&[("probe", &probe(&params, returned, given))]);
        assert_eq!(
            refused_everywhere(&path, &hold_an_optional_text()),
            "algorithm 'probe': `given` is not proven within the 16 bytes of the value it \
             returns (it can hold 512 bytes) — return a local of the return's own type, which an \
             algorithm that declares <sce:return may-fail=\"true\"> holds to its bound when the \
             body runs, or guard the return by the value's `len`"
        );
        for proven in ["near", "null", "'none'"] {
            let body = format!("    <sce:return expr=\"{proven}\"/>\n");
            for language in hold_an_optional_text() {
                compact_unit(&probe(&params, returned, &body), language);
            }
        }
    }
    let through_a_local = r#"    <sce:var name="kept" type="optional&lt;string[16]&gt;" init="given"/>
    <sce:return expr="kept"/>
"#;
    let document = probe(&params, may_fail, through_a_local);
    let code = compact_unit(&document, Language::Cpp);
    assert!(
        code.contains(&cpp_held_store("kept", "given")),
        "C++ holds the local it returns:\n{code}"
    );
    for language in check_after_the_store(&hold_an_optional_text()) {
        let code = compact_unit(&document, language);
        assert_eq!(
            capacity_checks(&code, language).len(),
            1,
            "{} holds the local it returns:\n{code}",
            language.canonical_name()
        );
    }
}
