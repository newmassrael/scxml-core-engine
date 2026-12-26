// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An algorithm builds working lists beside the list it returns
//! (SCE_FORGE.md §4.12, byte-buffer-build v2), on every backend that generates
//! algorithms: each buffer is held to its own declared bound, the output in the
//! caller's destination on Rust and C11, every working list in the body's own
//! storage on Rust and the growable backends and on C11 in the
//! `<symbol>_work_t` its caller hands after the destination (docs/adr/0082,
//! section 7), and a loop walks a working list or the output as it walks a list
//! parameter.
//!
//! The document's three buffers declare three bounds (3, 7 and 5), so a
//! backend that gave one buffer another's bound, or held a working list where
//! that backend does not hold one, writes a text this test does not find. A
//! list's bound is part
//! of its type, so every append is held to it on every backend: the document
//! declares `may-fail`, and the backends whose lists grow check each append
//! against the list's own bound and fail `capacity-exceeded` where the
//! bounded ones do. In a body that declares no `may-fail` every append to a
//! list is proven within its bound, or the algorithm is refused on every
//! backend: a working list as long as the list the body walks is proven, and
//! one element shorter is refused. A list so proven has no failure to hand
//! on, so Rust and C11, which write it into the caller's destination, answer
//! nothing for it, as they answer nothing for a byte string so proven.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::emitting_in_part;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

const SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_id" sce:event-name="probe.id">
  <datamodel>
    <data id="hi" sce:type="uint64" sce:direction="in"/>
    <data id="lo" sce:type="uint64" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The ids of `ids` without repeats, at most three, then returned in the order
/// of their `hi` as first seen, at most five: a working list of records
/// (`seen`, bound 3), a working list of numbers (`his`, bound 7) and the
/// output (`out`, bound 5), each walked by a loop that does not append to it.
/// `ids` holds up to 64 entries, more than `seen` or `out` can, so an append
/// may pass its list's bound: the document declares `may-fail`.
const DISTINCT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_distinct" version="1.0">
  <sce:import kind="event-schema" src="probe_id.scxml" as="Id"/>
  <sce:signature>
    <sce:param name="ids" type="list&lt;record:Id&gt;[64]"/>
    <sce:return type="list&lt;record:Id&gt;[5]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;record:Id&gt;[3]"/>
    <sce:var name="his" type="list&lt;uint64&gt;[7]"/>
    <sce:var name="known" type="bool" init="false"/>
    <sce:foreach item="given" in="ids">
      <sce:assign target="known" expr="false"/>
      <sce:foreach item="s" in="seen">
        <sce:if cond="s.hi === given.hi &amp;&amp; s.lo === given.lo">
          <sce:assign target="known" expr="true"/>
        </sce:if>
      </sce:foreach>
      <sce:if cond="!known">
        <sce:append target="seen" expr="given"/>
        <sce:append target="his" expr="given.hi"/>
      </sce:if>
    </sce:foreach>
    <sce:var name="out" type="list&lt;record:Id&gt;[5]"/>
    <sce:foreach item="h" in="his">
      <sce:foreach item="t" in="seen">
        <sce:if cond="t.hi === h">
          <sce:append target="out" expr="t"/>
        </sce:if>
      </sce:foreach>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// The ids' `hi` of `ids`, at most five: the output alone, no working list.
const PLAIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_plain" version="1.0">
  <sce:import kind="event-schema" src="probe_id.scxml" as="Id"/>
  <sce:signature>
    <sce:param name="ids" type="list&lt;record:Id&gt;[64]"/>
    <sce:return type="list&lt;uint64&gt;[5]"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint64&gt;[5]"/>
    <sce:foreach item="given" in="ids">
      <sce:if cond="len(out) &lt; 5">
        <sce:append target="out" expr="given.hi"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// The document and its schema, written into one directory.
fn fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("probe_id.scxml"), SCHEMA).expect("write the schema");
    let document = dir.path().join("probe_distinct.scxml");
    std::fs::write(&document, DISTINCT).expect("write the algorithm");
    (dir, document)
}

/// Every file `language` writes for `document`, as one text.
fn generated(document: &Path, language: Language) -> String {
    let mut options = ForgeCompileOptions::default();
    // Go names every import by its module path.
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/probe".to_string());
    }
    let output = compile_forge_file(document, language, &[], &options).unwrap_or_else(|e| {
        panic!(
            "{}: an algorithm with working lists is generated: {e}",
            language.canonical_name()
        )
    });
    output
        .files
        .into_iter()
        .map(|(_, text)| text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// What `language` writes for each buffer: the bound each holds, where it
/// holds one, and the loops that walk the two working lists.
fn expected(language: Language) -> &'static [&'static str] {
    match language {
        // The output is the caller's destination; each working list is a local
        // of its own bound, `mut` since the body appends to it.
        Language::Rust => &[
            "out: &mut BoundedList<",
            ", 5, SceStorage>",
            "out.clear();",
            "out.reserve(5);",
            "let mut seen = BoundedList::<",
            ", 3, SceStorage>::with_capacity(3);",
            "let mut his = BoundedList::<u64, 7, SceStorage>::with_capacity(7);",
            "for &s in seen.iter() {",
            "for &h in his.iter() {",
            "seen.push(given)?;",
        ],
        // The output behind the destination's pointer; each working list a
        // member of the `<symbol>_work_t` the caller hands after it, every
        // append bounded by its own array.
        Language::C11 => &[
            "(*out).len = 0u;",
            "if ((*out).len < 5u)",
            " items[3];\n        size_t len;\n    } seen;\n",
            "    struct {\n        uint64_t items[7];\n        size_t len;\n    } his;\n} \
             probe_distinct_work_t;",
            // The work after the destination, and the caller's failure record
            // last, which the document's `may-fail` gives the signature.
            "probe_distinct_list_t *out, probe_distinct_work_t *sce_work_, \
             sce_forge_algorithm_failure_t *sce_caller_failure_)",
            "sce_work_->seen.len = 0u;",
            "if (sce_work_->seen.len < 3u)",
            "sce_work_->his.len = 0u;",
            "if (sce_work_->his.len < 7u)",
            "sce_work_->seen.items[__s_i]",
            "sce_work_->his.items[__h_i]",
            // The element first, and the bound read after a failure of it.
            "{ sce_work_->seen.items[sce_work_->seen.len++] = sce_item_; }",
            "{ sce_work_->his.items[sce_work_->his.len++] = sce_item_; }",
            "{ (*out).items[(*out).len++] = sce_item_; }",
        ],
        Language::Cpp => &[
            // Each in the frame of the function, its bound in its type.
            ", 3, ::SCE::Forge::Inline> seen{};",
            ", 7, ::SCE::Forge::Inline> his{};",
            ", 5, ::SCE::Forge::Inline> out{};",
            "uint64_t h : his) {",
            "SCE::Forge::Checked::append(sce_failure_, seen, ",
            "SCE::Forge::Checked::append(sce_failure_, his, static_cast<",
            "SCE::Forge::Checked::append(sce_failure_, out, ",
        ],
        Language::Go => &[
            ", 0, 3)",
            "his := make([]uint64, 0, 7)",
            ", 0, 5)",
            "for _, h := range his {",
            "for _, s := range seen {",
            "seen = scealgorithm.Append(&sceFailure, seen, 3, ",
            "his = scealgorithm.Append(&sceFailure, his, 7, uint64(",
            "out = scealgorithm.Append(&sceFailure, out, 5, ",
        ],
        // A list of numbers is a `SceListBuf`, walked through the element's
        // reader of its slots; a list of records an `ArrayList`.
        Language::Kotlin => &[
            "import com.sce.forge.runtime.SceListBuf",
            ">(3)",
            "val his = SceListBuf(7)",
            ">(5)",
            "for (sceAt_h in 0 until his.size) {",
            "val h = his.getULong(sceAt_h)",
            "for (s in seen) {",
            // The check is typed as the element the list holds.
            "seen.add(com.sce.forge.runtime.SceChecked.roomFor<",
            ">(seen.size, 3, ",
            "his.add(com.sce.forge.runtime.SceChecked.roomFor<ULong>(his.size, 7, ",
            "out.add(com.sce.forge.runtime.SceChecked.roomFor<",
            ">(out.size, 5, ",
        ],
        // A Python list states no bound: each append is checked against the
        // list's own, as on every backend whose lists grow (SCE_FORGE.md §4.12).
        Language::Python => &[
            "seen: list[",
            "his: list[",
            "for h in his:",
            "for s in seen:",
            "sce_algorithm.append(seen, 3, ",
            "sce_algorithm.append(his, 7, ",
            "sce_algorithm.append(out, 5, ",
        ],
        Language::Swift => &[
            "seen.reserveCapacity(3)",
            "var his: [UInt64] = []",
            "his.reserveCapacity(7)",
            "out.reserveCapacity(5)",
            "for h in his {",
            "for s in seen {",
            "try Checked.append(&seen, 3, ",
            "try Checked.append(&his, 7, ",
            "try Checked.append(&out, 5, ",
        ],
    }
}

#[test]
fn each_buffer_is_held_to_its_own_bound_on_every_algorithm_backend() {
    let (_dir, document) = fixture();
    let languages: Vec<Language> = emitting_in_part(ForgeKind::Algorithm).collect();
    assert!(
        languages.contains(&Language::Swift),
        "Swift generates algorithms in part: {languages:?}"
    );
    let mut missing = Vec::new();
    for language in languages {
        let code = generated(&document, language);
        for text in expected(language) {
            if !code.contains(text) {
                missing.push(format!("{}: `{text}`", language.canonical_name()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "what each backend writes for the three buffers is not found:\n{}",
        missing.join("\n")
    );
}

/// C11 holds every working list in the `<symbol>_work_t` its caller hands after
/// the destination, and none in the frame of the function or in the
/// destination (docs/adr/0082, section 7): the body names each only as a member
/// of it, the struct declares each once, and the destination, which a caller
/// keeps, copies and queues, holds the output alone.
#[test]
fn a_c11_working_list_is_held_in_the_work_its_caller_hands() {
    let (_dir, document) = fixture();
    let c11 = generated(&document, Language::C11);
    for name in ["seen", "his"] {
        for read in ["len", "items["] {
            let named = c11.matches(&format!("{name}.{read}")).count();
            let held = c11.matches(&format!("sce_work_->{name}.{read}")).count();
            assert!(
                named > 0 && named == held,
                "`{name}.{read}` is named {named} times, {held} of them in the work its \
                 caller hands:\n{c11}"
            );
        }
        assert_eq!(
            c11.matches(&format!("}} {name};")).count(),
            1,
            "the work declares `{name}` once, and the frame does not:\n{c11}"
        );
    }
    let destination = c11
        .split("typedef struct {")
        .find(|declared| declared.contains("} probe_distinct_list_t;"))
        .unwrap_or_else(|| panic!("the destination is declared:\n{c11}"));
    let destination = &destination[..destination
        .find("} probe_distinct_list_t;")
        .expect("found above")];
    assert!(
        !destination.contains("seen") && !destination.contains("his"),
        "the destination holds a working list:\n{destination}"
    );
}

/// An algorithm that builds no working list takes no work from its caller on
/// C11, and its header declares no `_work_t` (docs/adr/0082, section 7): only a
/// body that builds one changes its signature.
#[test]
fn a_c11_algorithm_with_no_working_list_takes_no_work() {
    let (dir, _) = fixture();
    let document = dir.path().join("probe_plain.scxml");
    std::fs::write(&document, PLAIN).expect("write the algorithm");
    let c11 = generated(&document, Language::C11);
    assert!(c11.contains("probe_plain_list_t *out)"), "{c11}");
    assert!(!c11.contains("_work_t"), "{c11}");
    assert!(!c11.contains("sce_work_"), "{c11}");
}

/// Rust and C11 take no working list from the caller as a parameter of its own:
/// Rust holds each in the body's storage, and C11 in the one struct of them its
/// caller hands.
#[test]
fn a_working_list_is_no_parameter_of_the_function() {
    let (_dir, document) = fixture();
    let rust = generated(&document, Language::Rust);
    assert!(!rust.contains("seen: &mut"), "{rust}");
    assert!(!rust.contains("his: &mut"), "{rust}");
    let c11 = generated(&document, Language::C11);
    assert!(!c11.contains("*seen"), "{c11}");
    assert!(!c11.contains("*his"), "{c11}");
}

/// The ids of `ids`, a list a caller hands of at most 3, whose `hi` is not 0,
/// kept in a working list of `seen` elements and returned in a list of `out`,
/// in a body that declares no `may-fail`: each walk of `ids` makes at most 3
/// rounds of one append each, so each list reaches at most 3 elements.
fn bounded_walk(seen: u32, out: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_kept" version="1.0">
  <sce:import kind="event-schema" src="probe_id.scxml" as="Id"/>
  <sce:signature>
    <sce:param name="ids" type="list&lt;record:Id&gt;[3]"/>
    <sce:return type="list&lt;record:Id&gt;[{out}]"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;record:Id&gt;[{seen}]"/>
    <sce:var name="out" type="list&lt;record:Id&gt;[{out}]"/>
    <sce:foreach item="given" in="ids">
      <sce:if cond="given.hi !== 0">
        <sce:append target="seen" expr="given"/>
      </sce:if>
    </sce:foreach>
    <sce:foreach item="kept" in="seen">
      <sce:append target="out" expr="kept"/>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
    )
}

/// What `language` makes of `bounded_walk(seen, out)`: every file it writes,
/// as one text, or the refusal of the document.
fn compiled(
    seen: u32,
    out: u32,
    language: Language,
) -> Result<String, sce_build::forge::error::Located<sce_build::forge::error::ForgeError>> {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("probe_id.scxml"), SCHEMA).expect("write the schema");
    let document = dir.path().join("probe_kept.scxml");
    std::fs::write(&document, bounded_walk(seen, out)).expect("write the algorithm");
    let mut options = ForgeCompileOptions::default();
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/probe".to_string());
    }
    compile_forge_file(&document, language, &[], &options).map(|output| {
        output
            .files
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// The bound edge, on every backend that generates algorithms. Lists as long
/// as the list the body walks, which its parameter states, are proven and the
/// algorithm is written with no failure; a working list or an output one
/// element shorter is refused at the append that can pass it, by
/// `algorithm/append-past-capacity`, the same refusal on every backend. Red
/// if a list append in a body that declares no `may-fail` is let through
/// unproven (`int_ranges::list_appends_are_proven` answering true for it),
/// or if a walk of a list parameter is not bounded by the bound it states.
#[test]
fn a_list_append_is_proven_up_to_its_bound_and_refused_one_past_it() {
    let languages: Vec<Language> = emitting_in_part(ForgeKind::Algorithm).collect();
    for language in languages {
        let name = language.canonical_name();
        if let Err(refusal) = compiled(3, 3, language) {
            panic!(
                "{name}: lists of the walked list's bound are refused: {}",
                refusal.error
            );
        }
        for (seen, out, buffer, appended) in [(2, 3, "seen", "given"), (3, 2, "out", "kept")] {
            let refusal = match compiled(seen, out, language) {
                Ok(_) => panic!("{name}: `{buffer}` one element short of the walk is generated"),
                Err(refusal) => refusal,
            };
            let record = refusal.error.to_diagnostics().remove(0);
            let why = refusal.error.to_string();
            assert!(
                matches!(record.code, DiagnosticCode::AlgorithmAppendPastCapacity),
                "{name}: {:?}: {why}",
                record.code
            );
            assert!(
                why.contains(&format!(
                    "the append of `{appended}` to `{buffer}` is not proven to keep it within its 2 elements"
                )),
                "{name}: {why}"
            );
        }
    }
}

/// A list whose every append is proven has no failure to hand on (SCE_FORGE.md
/// §4.12), so Rust and C11, which write it into the caller's destination,
/// answer nothing for it: Rust's function states no return and reads each
/// append through the runtime's `proven::appended`, and C11's returns `void`
/// and stops on the branch past the bound the proof leaves unreached. Red if
/// either answers the capacity failure the proof rules out (the Rust list's
/// return type `Result<(), CapacityExceeded>` or C11's `bool` in
/// `ListSpelling::return_type`), or if a proven append is still handed on by
/// `?` or `return false;`.
#[test]
fn a_list_whose_every_append_is_proven_answers_nothing_on_rust_and_c11() {
    let rust = compiled(3, 3, Language::Rust).expect("the proven walk is generated for Rust");
    for written in [
        "sce_forge_runtime::algorithm::proven::appended(seen.push(given));",
        "sce_forge_runtime::algorithm::proven::appended(out.push(kept));",
        "return;",
    ] {
        assert!(
            rust.contains(written),
            "Rust: `{written}` is not found:\n{rust}"
        );
    }
    for refused in ["Result<", "CapacityExceeded", "?;", "Ok(())"] {
        assert!(
            !rust.contains(refused),
            "Rust: `{refused}` is found:\n{rust}"
        );
    }
    let c11 = compiled(3, 3, Language::C11).expect("the proven walk is generated for C11");
    for written in [
        "static inline void probe_kept(",
        "#include \"sce/portability.h\"",
        "else { SCE_UNREACHED(); }",
        "return;",
    ] {
        assert!(
            c11.contains(written),
            "C11: `{written}` is not found:\n{c11}"
        );
    }
    for refused in [
        "static inline bool probe_kept(",
        "return false;",
        "return true;",
    ] {
        assert!(!c11.contains(refused), "C11: `{refused}` is found:\n{c11}");
    }
}

/// Two lists of a signed width, `int16` and `int64`, each appended the bare
/// literal `5` in a body that declares `may-fail`, which checks each append.
const SIGNED_LITERALS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_signed" version="1.0">
  <sce:signature>
    <sce:param name="n" type="int16"/>
    <sce:return type="list&lt;int64&gt;[4]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="small" type="list&lt;int16&gt;[2]"/>
    <sce:append target="small" expr="5"/>
    <sce:append target="small" expr="n"/>
    <sce:var name="out" type="list&lt;int64&gt;[4]"/>
    <sce:append target="out" expr="5"/>
    <sce:foreach item="s" in="small">
      <sce:append target="out" expr="s"/>
    </sce:foreach>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// Kotlin leaves a bare literal for the place it lands in to type, and a
/// `SceListBuf` has an `add` for each of `Long`, `Int`, `Short` and `Byte`,
/// each of which takes it: the check a checked append passes the element
/// through names the element's type, so one `add` is chosen. Red if
/// `ListSpelling::push` writes `roomFor` without its type argument, where
/// `roomFor(out.size, 4, 5)` leaves the four overloads applicable and Kotlin
/// refuses the call as ambiguous.
#[test]
fn a_kotlin_checked_append_names_the_type_of_its_element() {
    let dir = tempfile::tempdir().expect("tempdir");
    let document = dir.path().join("probe_signed.scxml");
    std::fs::write(&document, SIGNED_LITERALS).expect("write the algorithm");
    let kotlin = generated(&document, Language::Kotlin);
    for expected in [
        "small.add(com.sce.forge.runtime.SceChecked.roomFor<Short>(small.size, 2, 5))",
        "out.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(out.size, 4, 5))",
    ] {
        assert!(
            kotlin.contains(expected),
            "`{expected}` is not found:\n{kotlin}"
        );
    }
}
