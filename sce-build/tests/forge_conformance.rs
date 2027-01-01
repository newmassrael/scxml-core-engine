// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Forge conformance tests: what the generator writes for a forge document
// compiles, runs and answers as the document says, in each language.
//
// Whether it is the text committed under tests/forge/expected/ is asked by a
// package of its own, sce-forge-goldens, which a landing runs. This target is
// the hosted lane's, and an author's before a printer's change is handed over.

mod common;

use std::path::Path;

use common::forge_documents::{
    codecs_of_set, conformance_capacities, expected_dir, golden_options, golden_options_for,
    project_root, render_rust_with, resource_dir, views_options, GOLDEN_GO_MODULE_PREFIX,
};

/// [`conformance_capacities`] of the codecs the set `documents` reaches: a
/// deployment refuses a capacity for a codec its set does not hold, which is
/// how a misspelled name is caught.
fn conformance_capacities_of(
    dir: &std::path::Path,
    documents: &[&str],
) -> sce_build::forge::model::CodecCapacities {
    let names: std::collections::BTreeSet<String> = codecs_of_set(dir, documents)
        .into_iter()
        .map(|m| m.name)
        .collect();
    conformance_capacities()
        .into_iter()
        .filter(|(codec, _)| names.contains(codec))
        .collect()
}

/// RFC §synth-5-B codec test-vector trunk gate-rejection helper.
/// Asserts that compiling the named codec SCXML for the given
/// language yields exactly one output file (the primary codec
/// header / module) — i.e. no sidecar emission. The 4 trunk-gated
/// backends (Cpp / Kotlin / Go / Python) take this path while their
/// sidecar emission stays consumer-gated; once a closure lifts the
/// gate, the matching `forge_codec_..._<lang>_no_sidecar_until_closure`
/// test gives way to a `Vectors` row of the goldens (`sce-forge-goldens`).
fn assert_no_codec_sidecar_until_closure(
    scxml_name: &str,
    language: sce_build::generator::Language,
) {
    let scxml_path = resource_dir().join(format!("{scxml_name}.scxml"));
    let content = std::fs::read_to_string(&scxml_path)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", scxml_path.display()));
    let stem = scxml_name;
    let base_dir = scxml_path.parent().unwrap();
    let options = golden_options(language);
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric(stem),
        language,
        base_dir,
        &options,
    )
    .unwrap_or_else(|e| {
        panic!(
            "Trunk gate expects primary codec to compile cleanly for \
             {scxml_name} ({language:?}); got error: {e}"
        )
    });
    assert_eq!(
        output.files.len(),
        1,
        "Test-vector trunk gate: codec '{scxml_name}' on {language:?} must emit exactly one file \
         (primary codec, no sidecar). Got {} files: {:?}",
        output.files.len(),
        output
            .files
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>()
    );
}

// ── Inline kind conformance ────────────────────────────────────
//
// An inline kind IS a standalone kind (owner's decision, 2026-09-22):
// the `<data sce:kind>` element takes the role a `<scxml>` root takes in
// a document of its own, and the statechart emits its artifact as a
// sibling named `<machine>_<id>`. The tests below are that sentence as a
// predicate — each sibling is compared against what the DOCUMENT path
// emits for the same body under the same name, on all six backends.
//
// What they replaced was three layers over a second renderer: fragment
// goldens, per-language assertions describing the shape that renderer
// produced, and a full-file C++ golden. Measured 2026-09-22, the
// renderer understood four of the eighteen kinds and emitted for one
// backend of six, so five backends silently got nothing while the
// goldens stayed green. A golden pins what a renderer did; this pins
// what the decision says, so the two forms cannot drift apart without
// the drift itself being the failure.

/// The sce: extension namespace, as the fixtures and the parser spell it.
const SCE_EXT_NAMESPACE: &str = "http://sce.dev/ext";

/// Every kind a statechart fixture declares in place, as the standalone
/// document it is.
///
/// The body is SLICED from the same bytes the statechart parser read and
/// rewrapped in the `<scxml sce:kind>` root a document of that kind
/// carries, so the tree holds one copy of it. A hand-kept second copy
/// would let this comparison pass while the two forms said different
/// things, which is the drift the inline/standalone split cost before.
fn inline_kinds_as_documents(fixture_text: &str) -> Vec<(String, String)> {
    let doc = roxmltree::Document::parse(fixture_text).expect("fixture parses as XML");
    let mut out = Vec::new();
    for data in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "data")
    {
        let Some(kind) = data.attribute((SCE_EXT_NAMESPACE, "kind")) else {
            continue;
        };
        let id = data
            .attribute("id")
            .expect("a kind declared in place carries an id");
        let body = data
            .children()
            .filter(|n| n.is_element())
            .map(|n| &fixture_text[n.range()])
            .collect::<Vec<_>>()
            .join("\n");
        out.push((
            id.to_string(),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                 <scxml xmlns=\"http://www.w3.org/2005/07/scxml\"\n\
                 \x20      xmlns:sce=\"{SCE_EXT_NAMESPACE}\"\n\
                 \x20      sce:kind=\"{kind}\" version=\"1.0\">\n\
                 {body}\n\
                 </scxml>\n"
            ),
        ));
    }
    out
}

/// Drop the lines that say WHERE the code came from and WHEN.
///
/// Two documents carrying the same body do not carry the same bytes:
/// the source hash is over the text, and the SCE-MAP markers carry the
/// file name and the line the element sits on. Those lines are the
/// difference this comparison is not about — what the markers say is
/// pinned by the standalone suite's own goldens, per document.
fn strip_provenance(code: &str) -> String {
    code.lines()
        .filter(|line| {
            let line = line.trim();
            !(line.contains("SCE-MAP:")
                || line.contains("source-hash:")
                || line.contains("From:")
                || line.contains("Source:"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every kind a statechart declares in place reaches `language` as the
/// artifact its document form would have produced.
fn assert_inline_kinds_are_standalone(scxml_name: &str, language: sce_build::generator::Language) {
    let scxml_path = resource_dir().join(format!("{scxml_name}.scxml"));
    let fixture_text = std::fs::read_to_string(&scxml_path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", scxml_path.display()));
    let declared = inline_kinds_as_documents(&fixture_text);
    assert!(
        !declared.is_empty(),
        "{scxml_name} declares no kind in place, so it measures nothing here"
    );

    let tdir = sce_build::find_template_dir_for(language);
    let emitted =
        sce_build::compile_scxml_lang_typed(scxml_path.to_str().unwrap(), &tdir, language)
            .unwrap_or_else(|e| {
                panic!("statechart codegen ({language:?}) failed for {scxml_name}: {e}")
            });
    let emitted_names: Vec<&str> = emitted.files.iter().map(|(n, _)| n.as_str()).collect();

    let mut sibling_count = 0usize;
    for (id, document) in &declared {
        // The name the parser composed, spelled here the one way the
        // contract states it: `<machine>_<id>`, where `<machine>` is the
        // statechart's own artifact label.
        let identifier = format!("{scxml_name}_{id}");
        let want = sce_build::compile_forge_from_string(
            document,
            sce_build::DocumentLabel::asymmetric(&identifier, &format!("{identifier}.scxml")),
            language,
        )
        .unwrap_or_else(|e| {
            panic!("the document form of '{id}' does not compile ({language:?}): {e}")
        });

        for (name, want_code) in &want.files {
            let (_, got_code) = emitted
                .files
                .iter()
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| {
                    panic!(
                        "{scxml_name} ({language:?}) emitted no sibling '{name}' for the kind \
                         declared as '{id}'. It emitted: {emitted_names:?}"
                    )
                });
            let want_body = strip_provenance(want_code);
            // What is left after the provenance lines go must still be
            // the code. A normalizer that ate the body would make any
            // two artifacts equal, and this comparison would then pass
            // for a backend that emitted a header and nothing else.
            assert!(
                want_body.lines().filter(|l| !l.trim().is_empty()).count() > 4,
                "nothing is left of '{name}' ({language:?}) once provenance is stripped, so the \
                 comparison below would hold for any two files"
            );
            assert_eq!(
                strip_provenance(got_code),
                want_body,
                "the sibling '{name}' {scxml_name} emits for '{id}' ({language:?}) is not what \
                 the same kind emits as a document"
            );
            sibling_count += 1;
        }
    }

    // One file per declared kind is the floor, not the expectation: a
    // kind may emit a pair. Zero is what a silent-skip looks like, and
    // it is what every backend but C++ used to produce.
    assert!(
        sibling_count >= declared.len(),
        "{scxml_name} ({language:?}) declares {} kind(s) in place and only {sibling_count} \
         sibling artifact(s) were compared",
        declared.len()
    );

    assert!(
        emitted.files.len() > sibling_count,
        "{scxml_name} ({language:?}) emitted {} file(s), all of them siblings — the machine's \
         own artifact is missing",
        emitted.files.len()
    );

    // Rust is the backend this suite can hold to a grammar without an
    // external toolchain, so it is where "the pair compiles together" is
    // asked: a sibling that parses alone but leaves the machine
    // unparseable is the failure a per-file check cannot see.
    if matches!(language, sce_build::generator::Language::Rust) {
        for (name, code) in &emitted.files {
            syn::parse_file(code)
                .unwrap_or_else(|e| panic!("generated Rust '{name}' fails syn parse: {e}"));
        }
    }
}

/// SCE byte-buffer-build (SCE_FORGE.md §4.12): Rust compile+run gate for the
/// COBS encode fixture. Builds the generated `bytes`-returning algorithm in a
/// standalone Cargo project — proving the `sce-portable-bytes` dependency and
/// the signature that writes into the caller's `SceBytes<N>` and answers
/// `Result<(), AlgorithmError>`, as an algorithm that declares may-fail
/// does (docs/adr/0082), link — and
/// asserts the canonical COBS reference vectors at runtime. Byte goldens alone
/// would not catch a miscompiled buffer-build body
/// (`feedback_byte_goldens_not_compile`).
///
/// Its vectors come from the same `COBS_VECTORS` table the other five
/// backends render, and that is not decoration: while the table was being
/// introduced this harness kept a hand-written copy, and a deliberately
/// corrupted vector turned every other backend red while Rust stayed green —
/// the gate that reads its own copy of the answer cannot disagree with it.
#[test]
fn forge_rust_algorithm_cobs_encode_runtime() {
    let checks = cobs_cases(|_, input, want| format!("        ck(&[{input}], &[{want}]);"));
    let harness = format!(
        "#[cfg(test)]\n\
         mod tests {{\n\
         \x20   use crate::algorithm_cobs_encode::algorithm_cobs_encode as cobs;\n\
         \n\
         \x20   fn ck(input: &[u8], want: &[u8]) {{\n\
         \x20       let mut got = sce_forge_runtime::portable::SceBytes::<32, sce_forge_runtime::portable::Inline>::new();\n\
         \x20       cobs(input, &mut got).expect(\"COBS output fits the 32-byte buffer\");\n\
         \x20       assert_eq!(got.as_slice(), want, \"COBS({{input:02x?}})\");\n\
         \x20   }}\n\
         \n\
         \x20   #[test]\n\
         \x20   fn cobs_reference_vectors() {{\n\
         {checks}\n\
         \x20   }}\n\
         }}\n"
    );
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        &["algorithm_cobs_encode.scxml"],
        &[("cobs_vectors.rs", &harness)],
        "algorithm_cobs_encode_runtime",
    )
    .expect("COBS encode must compile against sce-portable-bytes and match the reference vectors");
}

/// The algorithm `long_run`, which returns the numbers below `count`: a list
/// of 65536 numbers at most, 512 KiB inline (`BoundedList<u64, 65536, Inline>`).
///
/// The document is written here rather than kept among the shared resources:
/// the sweeps that generate every resource for every backend would meet C11's
/// refusal of a list this large, which ADR 0082 removes in a later step.
const LONG_RUN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm"
       name="long_run"
       version="1.0">
  <sce:signature>
    <sce:param name="count" type="uint32"/>
    <sce:return type="list&lt;uint64&gt;" returns-max-size="65536" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint64&gt;" capacity="65536"/>
    <sce:var name="i" type="uint64" init="0"/>
    <sce:while cond="i &lt; count" max-iter="65536">
      <sce:append target="out" expr="i"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// A Rust algorithm writes the list it returns into a destination its caller
/// holds, on the tier with no allocator too (docs/adr/0082): its frame does not
/// grow with the list's bound. The list here is 65536 numbers, 512 KiB inline
/// (`BoundedList<u64, 65536, Inline>`), and the call runs on a thread whose whole stack is
/// 128 KiB. An algorithm that built its list in its own frame and returned it by
/// value, as Rust's did before, overflows that stack and aborts the test.
#[test]
fn a_rust_list_far_larger_than_the_stack_is_written_where_its_caller_holds_it() {
    const CALL: &str = r#"extern crate std;

use crate::long_run::long_run;

#[test]
fn the_list_is_written_where_the_caller_holds_it() {
    // Made on the test's own thread, whose stack holds it, and moved to the heap.
    let mut out = std::boxed::Box::new(
        sce_forge_runtime::portable::BoundedList::<u64, 65536, sce_forge_runtime::portable::Inline>::new(),
    );
    let worker = std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            long_run(65536, &mut *out).expect("65536 numbers fit the list's bound");
            let held = out.as_slice();
            (held.len(), held[0], held[65535])
        })
        .expect("a thread is started");
    assert_eq!(worker.join().expect("the call returned"), (65536, 0, 65535));
}
"#;
    let dir = std::env::temp_dir().join(format!(
        "sce_long_run_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("a directory for the document");
    std::fs::write(dir.join("long_run.scxml"), LONG_RUN).expect("the document is written");
    let mut files = generate_files_for_codec_set(
        &dir,
        &["long_run.scxml"],
        sce_build::generator::Language::Rust,
    )
    .expect("the algorithm generates for Rust");
    let _ = std::fs::remove_dir_all(&dir);
    files.push(("long_run_test.rs".to_string(), CALL.to_string()));
    rustc_run_generated_set(files, "long_run_no_alloc", "test", RustcProfile::NoAlloc)
        .expect("a list of 512 KiB is written by a call on a stack of 128 KiB");
}

/// docs/adr/0175, D9: a Rust machine takes the list a call returns into its
/// variable with the list held once on the stack, in the destination the call
/// writes, and copies it from there into the variable where it stands. The
/// statement is the one the lowering writes for `held = long_run(count)`
/// ([`StaticTarget::receiving_held_list`]), run with the algorithm generated
/// beside it, in a build with debug assertions, where every temporary of a
/// function has a slot of its own.
///
/// What one copy needs is measured, not assumed: the test binary runs again,
/// once for each stack it tries, the call alone into its destination on a
/// thread of that stack, and the least stack it returns on is the stack of one
/// copy. An overflow aborts the process it happens in, which is why each try is
/// a process of its own. The statement then returns on that stack and a quarter
/// of the list more; the same assignment with the call's block written as a
/// value, which holds the list a second time in the block's temporary, does
/// not, so the stack tells the two apart.
#[test]
fn a_rust_list_a_machine_takes_from_a_call_is_held_once_on_the_stack() {
    use sce_build::forge::expr::{rust_destination_statements, rust_list_call_into_destination};
    use sce_build::forge::static_lowering::{ListCall, StaticTarget, RUST_TARGET};

    const PROBES: &str = r#"extern crate std;

use crate::long_run::long_run;
use sce_forge_runtime::portable::{BoundedList, Inline};
use std::boxed::Box;
use std::process::Command;
use std::string::ToString;

/// The bound of the list the algorithm returns.
const BOUND: usize = 65536;
/// What the list holds at its bound.
const LIST_BYTES: usize = BOUND * 8;
/// The variable that names the probe a run of this binary is.
const PROBE: &str = "SCE_HELD_LIST_PROBE";
/// The variable that says the stack the probe runs on, in bytes.
const STACK: &str = "SCE_HELD_LIST_STACK";
/// What a probe prints once it has returned.
const RETURNED: &str = "the probe returned";
/// The test this binary runs again for each probe.
const TEST: &str = "a_list_a_call_returns_is_held_once_by_the_statement_that_takes_it";

/// The variable a statement takes the list into, in the storage a machine
/// generated with no deployment holds it in.
type Held = BoundedList<u64, BOUND, Inline>;

/// The call alone, into its destination: the one copy no statement that takes
/// the list does without.
fn destination_alone(count: u32) -> bool {
    type SceStorage = Inline;
    __ALONE__
}

/// The statement a machine lowers `held = long_run(count)` to.
fn taken(held: &mut Held, count: u32) -> bool {
    type SceStorage = Inline;
    __TAKEN__
}

/// The same assignment with the call's block written as a value.
fn copied(held: &mut Held, count: u32) -> bool {
    type SceStorage = Inline;
    __COPIED__
}

/// Run the probe `which` on a thread whose stack is `stack` bytes, the
/// variable made on this thread and moved to the heap before it starts, and
/// print [`RETURNED`] once it has returned what it should.
fn run_probe(which: &str, stack: usize) {
    let mut held = Box::new(Held::new());
    let probe = which.to_string();
    let (failed, len, last) = std::thread::Builder::new()
        .stack_size(stack)
        .spawn(move || {
            let failed = match probe.as_str() {
                "destination_alone" => destination_alone(BOUND as u32),
                "taken" => taken(&mut held, BOUND as u32),
                "copied" => copied(&mut held, BOUND as u32),
                other => panic!("no probe is named `{other}`"),
            };
            (failed, held.as_slice().len(), held.as_slice().last().copied())
        })
        .expect("the probe's thread starts")
        .join()
        .expect("the probe returned");
    assert!(!failed, "`{which}` failed");
    if which == "destination_alone" {
        assert_eq!((len, last), (0, None), "the call alone writes no variable");
    } else {
        assert_eq!(
            (len, last),
            (BOUND, Some(BOUND as u64 - 1)),
            "`{which}` holds the list"
        );
    }
    std::println!("{RETURNED}");
}

/// Whether the probe `which` returns on a stack of `stack` bytes, run by this
/// test binary again; `false` when it overflows that stack.
fn returns_on(which: &str, stack: usize) -> bool {
    let run = Command::new(std::env::current_exe().expect("the test binary"))
        .args([TEST, "--nocapture", "--test-threads=1"])
        .env(PROBE, which)
        .env(STACK, stack.to_string())
        .output()
        .expect("the test binary runs again");
    let out = std::string::String::from_utf8_lossy(&run.stdout);
    let err = std::string::String::from_utf8_lossy(&run.stderr);
    if run.status.success() && out.contains(RETURNED) {
        return true;
    }
    assert!(
        err.contains("has overflowed its stack"),
        "`{which}` on {stack} bytes neither returned nor overflowed:\n{out}\n{err}"
    );
    false
}

/// The least stack, to 32 KiB, the probe `which` returns on.
fn least_stack(which: &str) -> usize {
    const STEP: usize = 32 * 1024;
    let (mut short, mut enough) = (STEP, 16 * 1024 * 1024);
    assert!(returns_on(which, enough), "`{which}` returns on {enough} bytes");
    while enough - short > STEP {
        let middle = (short + enough) / 2 / 4096 * 4096;
        if returns_on(which, middle) {
            enough = middle;
        } else {
            short = middle;
        }
    }
    enough
}

#[test]
fn a_list_a_call_returns_is_held_once_by_the_statement_that_takes_it() {
    if let Ok(which) = std::env::var(PROBE) {
        let stack = std::env::var(STACK)
            .expect("a probe is run with its stack")
            .parse::<usize>()
            .expect("the stack is a number of bytes");
        run_probe(&which, stack);
        return;
    }
    // Only a build that gives every temporary a slot of its own holds the
    // copies this counts; an optimized one may hold fewer of either. The test
    // that writes this probe has cargo build it in the dev profile.
    assert!(
        cfg!(debug_assertions),
        "the copies of a list a call returns are counted in the dev profile, and this build is \
         optimized"
    );
    let one_copy = least_stack("destination_alone");
    let room = one_copy + LIST_BYTES / 4;
    assert!(
        returns_on("taken", room),
        "the statement a machine takes the list with holds more than the one copy \
         its destination is: it overflows {room} bytes, where the call alone \
         returns on {one_copy}"
    );
    assert!(
        !returns_on("copied", room),
        "the call's block written as a value returns on {room} bytes, so this \
         stack tells no second copy of the list from one"
    );
}
"#;

    let call = rust_list_call_into_destination("long_run", &["count"]);
    let write = |value: &str| RUST_TARGET.assign_list("held", value);
    let taken = RUST_TARGET
        .receiving_held_list(ListCall::Direct("long_run"), &call, "held", &write, "")
        .expect("a list call is taken from its destination");
    let (statements, _) =
        rust_destination_statements(&call).expect("the call's block is read back");
    let alone = RUST_TARGET.receiving_statement(statements, "");
    let copied = RUST_TARGET.receiving_statement(&write(&call), "");
    let probes = PROBES
        .replace("__ALONE__", &alone)
        .replace("__TAKEN__", &taken)
        .replace("__COPIED__", &copied);

    let dir = std::env::temp_dir().join(format!(
        "sce_held_list_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("a directory for the document");
    std::fs::write(dir.join("long_run.scxml"), LONG_RUN).expect("the document is written");
    let mut files = generate_files_for_codec_set(
        &dir,
        &["long_run.scxml"],
        sce_build::generator::Language::Rust,
    )
    .expect("the algorithm generates for Rust");
    let _ = std::fs::remove_dir_all(&dir);
    files.push(("long_run_test.rs".to_string(), probes));
    rustc_run_generated_set(files, "held_list_no_alloc", "test", RustcProfile::NoAlloc)
        .expect("a list a machine takes from a call is held once on the stack");
}

/// A Rust algorithm reserves its destination's bound right after it empties
/// it, for a list as for bytes (whose golden is `algorithm_cobs_encode.rs`),
/// as the C++ and Go buffers reserve theirs: on the heap tier the destination
/// then takes the whole list in one allocation, where pushing one element at a
/// time grew it by doublings, and a destination the caller keeps allocates
/// once. On the inline tier the reservation does nothing.
#[test]
fn a_rust_list_destination_is_reserved_for_its_bound_once_it_is_emptied() {
    const DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm"
       name="short_run"
       version="1.0">
  <sce:signature>
    <sce:param name="count" type="uint32"/>
    <sce:return type="list&lt;uint64&gt;" returns-max-size="12" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint64&gt;" capacity="12"/>
    <sce:var name="i" type="uint64" init="0"/>
    <sce:while cond="i &lt; count" max-iter="12">
      <sce:append target="out" expr="i"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;
    let dir = std::env::temp_dir().join(format!(
        "sce_short_run_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("a directory for the document");
    std::fs::write(dir.join("short_run.scxml"), DOCUMENT).expect("the document is written");
    let files = generate_files_for_codec_set(
        &dir,
        &["short_run.scxml"],
        sce_build::generator::Language::Rust,
    );
    let _ = std::fs::remove_dir_all(&dir);
    let files = files.expect("the algorithm generates for Rust");
    let body = files
        .iter()
        .map(|(_, text)| text.as_str())
        .find(|text| text.contains("pub fn short_run<"))
        .expect("a file defines the algorithm");
    // The destination is kept in the storage its caller chose, a type parameter
    // of the algorithm (docs/adr/0086, section 16.3), so the function is named
    // with its generics.
    assert!(
        body.contains("pub fn short_run<SceStorage: ::sce_forge_runtime::portable::ListStorage>("),
        "the algorithm is generic over the storage of its destination:\n{body}"
    );
    assert!(
        body.contains("out: &mut BoundedList<u64, 12, SceStorage>"),
        "the destination is a parameter of the list's bound:\n{body}"
    );
    assert!(
        body.contains("    out.clear();\n    out.reserve(12);\n"),
        "the destination is emptied, then reserved for its bound:\n{body}"
    );
}

/// Per-backend RUN gates for the COBS byte-buffer-build fixture: each emit is
/// built and executed against the shared `COBS_VECTORS` table.
///
/// These are what decide the non-Rust encoders are CORRECT. The compile gates
/// below decide only that they build, and the goldens only that they have not
/// changed — a golden records whatever the generator last emitted, so a
/// lowering defect that survives `UPDATE_GOLDEN` is recorded as the expected
/// answer rather than caught. C++ additionally had no compile coverage at all
/// (its `bytes` params lowered to `std::span`, C++20, while the shared codec
/// compile gate is `-std=c++17`; they are the runtime's `SCE::Forge::Span`
/// now, docs/adr/0059); `run_cobs_vectors_cpp` builds at C++17 and closes
/// that hole as a side effect of running.
#[test]
fn forge_cpp_algorithm_cobs_encode_runtime() {
    run_cobs_vectors_cpp(&resource_dir(), "algorithm_cobs_encode_cpp_runtime")
        .expect("COBS encode C++ output must compile and match the reference vectors");
}

#[test]
fn forge_c11_algorithm_cobs_encode_runtime() {
    run_cobs_vectors_c11(&resource_dir(), "algorithm_cobs_encode_c11_runtime")
        .expect("COBS encode C11 output must compile and match the reference vectors");
}

#[test]
fn forge_go_algorithm_cobs_encode_runtime() {
    run_cobs_vectors_go(&resource_dir(), "algorithm_cobs_encode_go_runtime")
        .expect("COBS encode Go output must compile and match the reference vectors");
}

#[test]
fn forge_python_algorithm_cobs_encode_runtime() {
    run_cobs_vectors_python(&resource_dir(), "algorithm_cobs_encode_python_runtime")
        .expect("COBS encode Python output must compile and match the reference vectors");
}

#[test]
fn forge_kotlin_algorithm_cobs_encode_runtime() {
    run_cobs_vectors_kotlin(&resource_dir(), "algorithm_cobs_encode_kotlin_runtime")
        .expect("COBS encode Kotlin output must compile and match the reference vectors");
}

// Per-backend compile gates for the COBS byte-buffer-build fixture. The
// generated source must actually compile, not merely byte-match a golden
// (`feedback_byte_goldens_not_compile`). C++ has no entry here — the run gate
// above is its compile coverage, at the C++17 a consumer builds it at
// (docs/adr/0059).

#[test]
fn forge_c11_algorithm_cobs_encode_compiles() {
    compile_codec_set_c11(
        &resource_dir(),
        &["algorithm_cobs_encode.scxml"],
        "algorithm_cobs_encode_c11",
    )
    .expect("COBS encode C11 output must compile");
}

#[test]
fn forge_go_algorithm_cobs_encode_compiles() {
    compile_codec_set_go(
        &resource_dir(),
        &["algorithm_cobs_encode.scxml"],
        "algorithm_cobs_encode_go",
    )
    .expect("COBS encode Go output must compile");
}

#[test]
fn forge_python_algorithm_cobs_encode_compiles() {
    compile_codec_set_python(
        &resource_dir(),
        &["algorithm_cobs_encode.scxml"],
        "algorithm_cobs_encode_python",
    )
    .expect("COBS encode Python output must compile");
}

#[test]
fn forge_kotlin_algorithm_cobs_encode_compiles() {
    compile_codec_set_kotlin(
        &resource_dir(),
        &["algorithm_cobs_encode.scxml"],
        "algorithm_cobs_encode_kotlin",
    )
    .expect("COBS encode Kotlin output must compile");
}

/// Rust compile+run: decode → re-encode byte-exact for flag=0 (weights
/// absent) and flag=1 (weights present, count borrowed from the
/// unconditional `links_len`), proving the gated repeat drives its loop
/// off the plain count local with no Option unwrap.
#[test]
fn forge_rust_codec_repeat_unconditional_count_runtime() {
    const HARNESS: &str = r#"// Injected by forge_rust_codec_repeat_unconditional_count_runtime.
#[cfg(test)]
mod tests {
    use crate::codec_repeat_unconditional_count::{
        CodecRepeatUnconditionalCount as Ls, CodecRepeatUnconditionalCountOptionsH as Lists,
    };
    use ::sce_forge_runtime::codec::SceCursor;

    fn roundtrip(frame: &[u8]) -> Ls<'_> {
        let mut cursor = SceCursor::new(frame);
        let view = Ls::decode(&mut cursor).expect("decode linkstate frame");
        assert_eq!(
            view.encode_to_vec().as_slice(),
            frame,
            "re-encode must be byte-exact"
        );
        view
    }

    #[test]
    fn weights_absent_when_flag_clear() {
        // options.H=0, links_len=2: links present, weights off the wire.
        let frame = [0x00u8, 0x02, 0xCA, 0xFE, 0xBE, 0xEF];
        let ls = roundtrip(&frame);
        assert_eq!(ls.links_len, 2);
        match &ls.options_h {
            Lists::NotH { links } => assert_eq!(links.len(), 2),
            Lists::H { .. } => panic!("weights absent when options.H clear"),
        }
    }

    #[test]
    fn weights_borrow_unconditional_count_when_flag_set() {
        // options.H=1: the unconditional links_len=2 drives BOTH links and
        // the gated weights (no own count on the wire), so the two are one
        // value of one count (docs/adr/0065 §6 R5).
        let frame = [
            0x01u8, 0x02, 0xCA, 0xFE, 0xBE, 0xEF, 0x11, 0x11, 0x22, 0x22,
        ];
        let ls = roundtrip(&frame);
        assert_eq!(ls.links_len, 2);
        match &ls.options_h {
            Lists::H { links_weights } => {
                assert_eq!(links_weights.first().len(), 2);
                assert_eq!(
                    links_weights.second().len(),
                    2,
                    "weights count borrowed from unconditional links_len"
                );
            }
            Lists::NotH { .. } => panic!("weights present when options.H set"),
        }
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        &[
            "codec_repeat_unconditional_count.scxml",
            "codec_repeat_elem.scxml",
        ],
        &[("ls_roundtrip.rs", HARNESS)],
        "codec_repeat_unconditional_count_runtime",
    )
    .expect("gated repeat over an unconditional count must round-trip byte-exact for both flags");
}

/// A list read to the end whose entries may read to the end compiles on C++
/// under warnings as errors: the test of each entry but its last, over the
/// `reads_to_end` of the entry's codec, a codec whose last read a flag
/// decides (docs/adr/0102, amendment of 2026-12-22).
#[test]
fn forge_cpp_codec_read_to_end_list_compiles() {
    compile_codec_set_cpp(
        &resource_dir(),
        &[
            "codec_read_to_end_list.scxml",
            "codec_present_if_tail.scxml",
        ],
        "codec_read_to_end_list_cpp",
    )
    .expect("a list held to where its entries end must compile under g++ -Werror");
}

/// A batch of units read to the end, each a variant whose carry arm may read
/// to the end, compiles on C++ under warnings as errors: the variant's
/// `reads_to_end` answers by the arm the value holds, and the batch tests each
/// unit but its last by it (docs/adr/0102, amendment of 2026-12-22).
#[test]
fn forge_cpp_codec_message_batch_compiles() {
    compile_codec_set_cpp(
        &project_root().join("sce-build/tests/fixtures/test_profile/codec_message"),
        &[
            "codec_message_batch.scxml",
            "codec_message_unit.scxml",
            "codec_message_beat.scxml",
            "codec_message_carry.scxml",
            "codec_message_envelope.scxml",
            "codec_message_call.scxml",
            "codec_message_cast.scxml",
            "codec_message_stray.scxml",
            "codec_message_key.scxml",
            "codec_message_ext.scxml",
            "codec_message_bare.scxml",
            "codec_message_number.scxml",
        ],
        "codec_message_batch_cpp",
    )
    .expect("a batch held to where its units end must compile under g++ -Werror");
}

/// The same list compiles on C11 under warnings as errors: the walk of each
/// entry but its last over `codec_present_if_tail_reads_to_end` of the
/// entry's source, which the entry's codec declares (docs/adr/0102, amendment
/// of 2026-12-22).
#[test]
fn forge_c11_codec_read_to_end_list_compiles() {
    compile_codec_set_c11(
        &resource_dir(),
        &[
            "codec_read_to_end_list.scxml",
            "codec_present_if_tail.scxml",
        ],
        "codec_read_to_end_list_c11",
    )
    .expect("a list held to where its entries end must compile under gcc -Werror");
}

#[test]
fn forge_cpp_codec_repeat_unconditional_count_compiles() {
    compile_codec_set_cpp(
        &resource_dir(),
        &[
            "codec_repeat_unconditional_count.scxml",
            "codec_repeat_elem.scxml",
        ],
        "codec_repeat_unconditional_count_cpp",
    )
    .expect("unconditional-count gated repeat C++ output must compile");
}

#[test]
fn forge_c11_codec_repeat_unconditional_count_compiles() {
    compile_codec_set_c11(
        &resource_dir(),
        &[
            "codec_repeat_unconditional_count.scxml",
            "codec_repeat_elem.scxml",
        ],
        "codec_repeat_unconditional_count_c11",
    )
    .expect("unconditional-count gated repeat C11 output must compile");
}

#[test]
fn forge_go_codec_repeat_unconditional_count_compiles() {
    compile_codec_set_go(
        &resource_dir(),
        &[
            "codec_repeat_unconditional_count.scxml",
            "codec_repeat_elem.scxml",
        ],
        "codec_repeat_unconditional_count_go",
    )
    .expect("unconditional-count gated repeat Go output must compile");
}

#[test]
fn forge_python_codec_repeat_unconditional_count_compiles() {
    compile_codec_set_python(
        &resource_dir(),
        &[
            "codec_repeat_unconditional_count.scxml",
            "codec_repeat_elem.scxml",
        ],
        "codec_repeat_unconditional_count_python",
    )
    .expect("unconditional-count gated repeat Python output must compile");
}

#[test]
fn forge_kotlin_codec_repeat_unconditional_count_compiles() {
    compile_codec_set_kotlin(
        &resource_dir(),
        &[
            "codec_repeat_unconditional_count.scxml",
            "codec_repeat_elem.scxml",
        ],
        "codec_repeat_unconditional_count_kotlin",
    )
    .expect("unconditional-count gated repeat Kotlin output must compile");
}

// ── Test-vector trunk gate-rejection: 4 backends × 3 fixtures = 12 ──
//
// Each test asserts that the named codec compiles cleanly to its
// primary file but emits NO sidecar on the targeted backend. When
// per-language closures land, each test rotates to its matching
// `Vectors` row of the goldens, `sce-forge-goldens` (the recurring
// trunk-then-closures rotation pattern).

#[test]
fn forge_codec_zenoh_close_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure("codec_zenoh_close", sce_build::generator::Language::Cpp);
}

#[test]
fn forge_codec_zenoh_close_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_close",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_zenoh_close_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure("codec_zenoh_close", sce_build::generator::Language::Go);
}

#[test]
fn forge_codec_zenoh_close_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_close",
        sce_build::generator::Language::Python,
    );
}

#[test]
fn forge_codec_zenoh_frame_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure("codec_zenoh_frame", sce_build::generator::Language::Cpp);
}

#[test]
fn forge_codec_zenoh_frame_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_frame",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_zenoh_frame_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure("codec_zenoh_frame", sce_build::generator::Language::Go);
}

#[test]
fn forge_codec_zenoh_frame_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_frame",
        sce_build::generator::Language::Python,
    );
}

#[test]
fn forge_codec_zenoh_locator_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_locator",
        sce_build::generator::Language::Cpp,
    );
}

#[test]
fn forge_codec_zenoh_locator_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_locator",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_zenoh_locator_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_locator",
        sce_build::generator::Language::Go,
    );
}

#[test]
fn forge_codec_zenoh_locator_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_locator",
        sce_build::generator::Language::Python,
    );
}

#[test]
fn forge_codec_zenoh_fragment_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_fragment",
        sce_build::generator::Language::Cpp,
    );
}

#[test]
fn forge_codec_zenoh_fragment_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_fragment",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_zenoh_fragment_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_fragment",
        sce_build::generator::Language::Go,
    );
}

#[test]
fn forge_codec_zenoh_fragment_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_zenoh_fragment",
        sce_build::generator::Language::Python,
    );
}

#[test]
fn forge_codec_length_ref_dotted_basic_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_dotted_basic",
        sce_build::generator::Language::Cpp,
    );
}

#[test]
fn forge_codec_length_ref_dotted_basic_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_dotted_basic",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_length_ref_dotted_basic_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_dotted_basic",
        sce_build::generator::Language::Go,
    );
}

#[test]
fn forge_codec_length_ref_dotted_basic_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_dotted_basic",
        sce_build::generator::Language::Python,
    );
}

// ── §synth-5-F build-time const-fold (host interpreter) ───────────────

/// RFC §synth-5-F α-residual contract: parser still produces the
/// `<sce:fold>` IR shape that the host interpreter consumes in β.
/// Pins three structural contracts the evaluator depends on:
///   1. `array<u16, N>` outer-type syntax accepted (Rust-style alias).
///   2. `<sce:fold range="START..END" as="i" elem-type="...">` body
///      parses with the algorithm-statement vocabulary inside it.
///   3. `<sce:yield expr="..."/>` is the fold's terminal child.
#[test]
fn forge_algorithm_const_fold_smoke_parses() {
    use sce_build::forge::model::{AlgorithmConstType, ForgeDocument, SceType};
    use sce_build::forge::parser::parse_forge;
    use sce_build::DocumentLabel;

    let scxml_path = resource_dir().join("algorithm_const_fold_smoke.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    let doc = parse_forge(
        &content,
        DocumentLabel::symmetric("algorithm_const_fold_smoke"),
    )
    .expect("fold-form const must parse cleanly")
    .expect("fixture is sce:kind=\"algorithm\"");
    let alg = match doc {
        ForgeDocument::Algorithm(m) => m,
        other => panic!("expected Algorithm doc, got {:?}", other.kind()),
    };

    assert_eq!(alg.consts.len(), 1, "fixture declares exactly one const");
    let c = &alg.consts[0];
    assert_eq!(c.name, "DOUBLED");
    assert!(
        c.compute_at_build,
        "compute_at_build must be set when <sce:fold> body is present"
    );
    assert!(
        c.init.is_none(),
        "fold-form const must not carry init=; got {:?}",
        c.init
    );

    match &c.sce_type {
        AlgorithmConstType::Array { elem, len } => {
            assert_eq!(
                *elem,
                SceType::Uint16,
                "Rust-style `u16` alias must map to Uint16"
            );
            assert_eq!(*len, 4, "array<u16, 4> declared length");
        }
        other => panic!("fold-form const must carry array shape, got {other:?}"),
    }

    let fold = c.fold.as_ref().expect("fold-form const carries FoldBody");
    assert_eq!(fold.range_start, 0);
    assert_eq!(fold.range_end, 4);
    assert_eq!(fold.iter_var, "i");
    assert_eq!(fold.elem_type, SceType::Uint16);
    assert_eq!(fold.yield_expr, "doubled");
    assert_eq!(
        fold.body.len(),
        1,
        "fixture's fold body has one <sce:var> before <sce:yield>"
    );
}

/// RFC §synth-5-F γ wire codes: each of the three `algorithm/const-*`
/// diagnostics maps a §synth-5-F failure mode onto a typed
/// [`GenerateError`] variant. β shipped these as
/// `generate/unsupported-feature` slug payloads; γ promotes them to
/// first-class wire codes so consumers dispatch on the structured
/// `ForgeError` variant rather than substring-matching the message.
///
/// `algorithm/const-fold-budget-exceeded` — an iteration budget set
/// below the fold's element count surfaces as `ConstFoldBudgetExceeded`
/// with the configured `budget` quoted verbatim. Pins the
/// `--const-fold-budget=N` plumbing through
/// `ForgeCompileOptions::const_fold_budget`.
#[test]
fn forge_const_fold_budget_exceeded_rejects_oversized_fold() {
    use sce_build::forge::error::{ForgeError, GenerateError};

    let scxml_path = resource_dir().join("algorithm_const_fold_smoke.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    let opts = sce_build::ForgeCompileOptions {
        const_fold_budget: Some(2), // smoke fixture has 4 elements
        ..Default::default()
    };
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("algorithm_const_fold_smoke"),
        sce_build::generator::Language::Rust,
        scxml_path.parent().unwrap(),
        &opts,
    );
    let err = match result {
        Ok(_) => panic!("budget=2 must reject the smoke fixture's 4-element fold"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Generate(ref boxed)
                if matches!(**boxed, GenerateError::ConstFoldBudgetExceeded { budget: 2, .. })
        ),
        "budget-exceeded error must surface as the typed variant; got: {err:?}"
    );
}

/// `algorithm/const-not-foldable` — fold body referencing an
/// identifier outside fold scope cannot reduce to a build-time value.
#[test]
fn forge_const_not_foldable_rejects_unscoped_ident() {
    use sce_build::forge::error::{ForgeError, GenerateError};

    let scxml_path = resource_dir().join("algorithm_const_not_foldable.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("algorithm_const_not_foldable"),
        sce_build::generator::Language::Rust,
        scxml_path.parent().unwrap(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("unscoped ident in fold body must reject"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Generate(ref boxed)
                if matches!(
                    **boxed,
                    GenerateError::ConstNotFoldable { ref detail, .. } if detail.contains("unbound_outer")
                )
        ),
        "unscoped-ident failure must surface as ConstNotFoldable naming the offender; got: {err:?}"
    );
}

/// `algorithm/const-yield-type-mismatch` — a fold whose yield
/// expression produces a float cannot be coerced into a uint16 slot.
#[test]
fn forge_const_yield_type_mismatch_rejects_float_into_uint() {
    use sce_build::forge::error::{ForgeError, GenerateError};
    use sce_build::forge::model::SceType;

    let scxml_path = resource_dir().join("algorithm_const_yield_type_mismatch.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("algorithm_const_yield_type_mismatch"),
        sce_build::generator::Language::Rust,
        scxml_path.parent().unwrap(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("float-into-uint16 yield must reject"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Generate(ref boxed)
                if matches!(
                    **boxed,
                    GenerateError::ConstYieldTypeMismatch {
                        expected: SceType::Uint16, ref produced, ..
                    } if produced == "float"
                )
        ),
        "float-yield must surface as typed ConstYieldTypeMismatch with expected=Uint16; got: {err:?}"
    );
}

/// `algorithm/const-integer-failure` — the integer arithmetic contract
/// (SCE_FORGE.md §3.4.1) at build time: an operation of a fold that leaves
/// its width refuses the build on every backend alike, on the `<sce:const>`
/// row, rather than wrapping into the table.
#[test]
fn forge_const_integer_failure_refuses_an_overflowing_fold() {
    use sce_build::forge::error::{ForgeError, GenerateError};
    use sce_build::forge::int_ranges::HazardKind;

    let scxml_path = resource_dir().join("algorithm_const_integer_failure.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    for lang in emitting_backends() {
        let err = match sce_build::compile_forge_with_imports(
            &content,
            sce_build::DocumentLabel::symmetric("algorithm_const_integer_failure"),
            lang,
            scxml_path.parent().unwrap(),
            &sce_build::ForgeCompileOptions::default(),
        ) {
            Ok(_) => panic!("{lang:?}: a fold that overflows uint8 must be refused"),
            Err(e) => e,
        };
        assert!(
            matches!(
                err.error,
                ForgeError::Generate(ref boxed)
                    if matches!(
                        **boxed,
                        GenerateError::ConstIntegerFailure {
                            ref const_name, ref operation, hazard, ref ty, ref observed, ..
                        } if const_name == "DOUBLED" && operation == "i * 2"
                            && hazard == HazardKind::Overflow && **ty == *"uint8"
                            && observed == "128 * 2"
                    )
            ),
            "{lang:?}: must surface as ConstIntegerFailure at `i * 2`, 128 * 2; got: {err:?}"
        );
        assert_eq!(
            err.location.line,
            Some(21),
            "{lang:?}: placed at the <sce:const> row: {err:?}"
        );
    }
}

// ── Origin-aware owned projection (`generate --owned-origin`, Rust)
// The `codec_origin_*` fixtures reach a byte or text container every way an
// owned mirror can: a text field, an embed, an optional embed, a repeat, and a
// variant with one arm that holds bytes and one that holds none. They are the
// one family whose Rust golden is generated WITH the option, because a golden
// is a module named for its fixture and the parents call their elements'
// `try_into_owned_in_origin`, so the family has to agree. Every other
// language ignores the option and has the ordinary golden.

fn origin_options() -> sce_build::ForgeCompileOptions {
    let mut opts = golden_options(sce_build::generator::Language::Rust);
    opts.owned_origin = true;
    opts
}

/// Every list of one entry that carries nothing from one entry to the next
/// reads it by the one walk the entry's module writes, `{Entry}Walk`, and not
/// by a marker type of its own: two codecs that list `CodecTlvEntry` name the
/// same type, and keep their own names as aliases of it (docs/adr/0049,
/// amendment of 2026-11-25).
#[test]
fn forge_views_lists_of_one_entry_share_its_walk_rust() {
    let shared = "super::codec_tlv_entry::CodecTlvEntryWalk";
    for (name, own) in [
        ("codec_tlv_chain_basic", "CodecTlvChainBasicExtensionsWalk"),
        (
            "codec_tlv_chain_present_if_basic",
            "CodecTlvChainPresentIfBasicEntriesWalk",
        ),
    ] {
        let text = render_rust_with(name, &views_options());
        assert!(
            text.contains(&format!("ListView<'a, {shared}, 0>")),
            "{name}: its list does not read by {shared}:\n{text}"
        );
        assert!(
            text.contains(&format!("pub type {own} = {shared};")),
            "{name}: `{own}` is not an alias of {shared}:\n{text}"
        );
        assert!(
            !text.contains(&format!("pub struct {own};")),
            "{name}: the list still writes a walk of its own:\n{text}"
        );
    }
    let entry = render_rust_with("codec_tlv_entry", &views_options());
    assert!(
        entry.contains("pub struct CodecTlvEntryWalk;"),
        "codec_tlv_entry writes no walk for its lists:\n{entry}"
    );
    assert!(
        entry.contains("impl ::sce_forge_runtime::codec::ListWalk<0> for CodecTlvEntryWalk {"),
        "codec_tlv_entry's walk reads no entry:\n{entry}"
    );
}

/// A list whose entry takes a flag input reads by the entry's walk too, when it
/// carries nothing: the walk hands the input over from the list's arguments, as
/// the entry declares it.
#[test]
fn forge_views_a_list_of_an_entry_with_inputs_shares_its_walk_rust() {
    let text = render_rust_with("codec_repeat_flag_carrier", &views_options());
    assert!(
        text.contains("ListView<'a, super::codec_chain_flag_entry::CodecChainFlagEntryWalk, 1>"),
        "codec_repeat_flag_carrier: its list does not read by the entry's walk:\n{text}"
    );
    let entry = render_rust_with("codec_chain_flag_entry", &views_options());
    assert!(
        entry
            .contains("impl ::sce_forge_runtime::codec::ListWalk<1> for CodecChainFlagEntryWalk {"),
        "codec_chain_flag_entry's walk does not take its one input:\n{entry}"
    );
    assert!(
        entry.contains("CodecChainFlagEntryView::read_into_with(_r, _out, _a[0], _h)"),
        "codec_chain_flag_entry's walk does not hand its input over:\n{entry}"
    );
}

/// A chain that carries a value from one entry to the next reads by a walk of
/// its own, since what it carries is its own: the entry's walk carries nothing.
#[test]
fn forge_views_a_list_that_carries_a_value_keeps_its_own_walk_rust() {
    let text = render_rust_with("codec_chain_prev_carrier", &views_options());
    assert!(
        text.contains("pub struct CodecChainPrevCarrierEntriesWalk;"),
        "codec_chain_prev_carrier: the chain has no walk of its own:\n{text}"
    );
    assert!(
        text.contains("NonEmptyListView<'a, CodecChainPrevCarrierEntriesWalk, 2>"),
        "codec_chain_prev_carrier: the chain does not read by its own walk:\n{text}"
    );
    assert!(
        !text.contains("CodecChainPrevEntryWalk"),
        "codec_chain_prev_carrier: the chain reads by the entry's walk:\n{text}"
    );
}

/// Without the option no view is rendered: the output is what it was before the
/// option existed, which every other golden of this file holds for the whole
/// set. This one says so for the two shapes a view would add the most to.
#[test]
fn forge_views_are_not_rendered_unless_asked_for() {
    for name in ["codec_tlv_chain_basic", "codec_variant_dispatch"] {
        let scxml_path = resource_dir().join(format!("{name}.scxml"));
        let content = std::fs::read_to_string(&scxml_path).unwrap();
        let render = |opts: &sce_build::ForgeCompileOptions| {
            sce_build::compile_forge_with_imports(
                &content,
                sce_build::DocumentLabel::symmetric(name),
                sce_build::generator::Language::Rust,
                scxml_path.parent().unwrap(),
                opts,
            )
            .unwrap()
            .files
            .remove(0)
            .1
        };
        let plain = render(&golden_options(sce_build::generator::Language::Rust));
        assert!(
            !plain.contains("View"),
            "{name}: a view is rendered without the option"
        );
        let with = render(&views_options());
        assert!(with.contains("View"), "{name}: no view with the option");
        // Additive: every line of the plain output is still there, in order,
        // so the eager type and its decode are what they were. A decode past a
        // capacity reads its frame whole in one pass and asks nothing of a view
        // (docs/adr/0077 §7), so the option changes no line of it.
        let mut lines = with.lines();
        for line in plain.lines() {
            assert!(
                lines.any(|l| l == line),
                "{name}: the option changed a line of the plain output: {line:?}"
            );
        }
    }
}

/// The option ADDS the origin projection and changes nothing else.
///
/// For every codec document in the corpus, the Rust output with the option on
/// is the output with it off followed by the origin projection — byte for byte
/// up to that tail — and a codec with no owned mirror has no projection to add
/// and is identical. This is the property the committed goldens cannot state
/// for themselves: they are all generated with the option off, so a change
/// that moved a byte of the default output would be caught by them, but one
/// that made the option change something else would not.
///
/// The origin projection is the last thing in the module: the last thing in a
/// positional codec's template, and, for a CBOR codec, the text appended after
/// the codec's source interface. A change that put something after it would
/// break the prefix test below, and that is a change to make deliberately
/// rather than by accident.
#[test]
fn the_origin_option_only_appends_the_origin_projection() {
    use sce_build::generator::Language::Rust;
    let mut checked = 0usize;
    let mut with_mirror = 0usize;
    let mut names: Vec<String> = std::fs::read_dir(resource_dir())
        .expect("resources")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("codec_") && n.ends_with(".scxml"))
        .collect();
    names.sort();
    for name in &names {
        let src = std::fs::read_to_string(resource_dir().join(name)).expect("read fixture");
        let stem = name.trim_end_matches(".scxml");
        let generate = |opts: &sce_build::ForgeCompileOptions| {
            sce_build::compile_forge_with_imports(
                &src,
                sce_build::DocumentLabel::symmetric(stem),
                Rust,
                &resource_dir(),
                opts,
            )
        };
        let (Ok(default), Ok(origin)) =
            (generate(&golden_options(Rust)), generate(&origin_options()))
        else {
            // A fixture that is a refusal on purpose refuses both ways.
            continue;
        };
        let (_, off) = &default.files[0];
        let (_, on) = &origin.files[0];
        checked += 1;
        if off.contains("try_into_owned_in") {
            with_mirror += 1;
            assert!(
                on.trim().starts_with(off.trim_end()) || on.starts_with(off.trim_end()),
                "{stem}: the option changed the default output; it may only append"
            );
            assert!(
                on.contains("try_into_owned_in_origin"),
                "{stem}: has an owned mirror but no origin projection with the option on"
            );
            assert!(
                !off.contains("try_into_owned_in_origin"),
                "{stem}: the origin projection leaked into the default output"
            );
        } else {
            assert_eq!(
                on.trim(),
                off.trim(),
                "{stem}: has no owned mirror, so the option has nothing to add"
            );
        }
    }
    // A property over an empty sweep holds for anything: the corpus is large
    // and most of it is borrowed, so a collapse of either count is a broken
    // enumeration, not a smaller corpus.
    assert!(checked >= 100, "only {checked} codec fixtures generated");
    assert!(
        with_mirror >= 50,
        "only {with_mirror} codec fixtures carry an owned mirror"
    );
}

/// The documents the origin fixtures import, then the fixtures.
const ORIGIN_SET: &[&str] = &[
    "codec_origin_leaf.scxml",
    "codec_origin_scalar.scxml",
    "codec_origin_envelope.scxml",
    "codec_origin_choice.scxml",
];

/// What the origin projection DOES, run: a profile that shares its origin ends
/// up holding the frame it was decoded from — the SAME memory, not a copy of
/// it — at every depth the projection reaches, and releases the frame when its
/// last owned value is dropped. The control is the copying projection of the
/// same profile, which must not.
///
/// The profiles here are a test's own; this crate ships none. `Sharing` holds
/// every byte field in a container that shares the frame (`Arc<Vec<u8>>` plus
/// a range) and copies text; that container, for a slice that is not part of
/// the origin, copies — a choice the trait leaves to the container and this
/// test makes explicit. `Mixed` is one profile that shares one byte field and
/// copies the one beside it, because it holds the two in two containers
/// (docs/adr/0077 §7, amendment of 2026-11-15).
#[test]
fn an_origin_profile_shares_the_frame_it_was_decoded_from() {
    const HARNESS: &str = r#"// Injected by an_origin_profile_shares_the_frame_*.
#[cfg(test)]
mod tests {
    use crate::codec_origin_choice::{CodecOriginChoice, CodecOriginChoiceOwnedVariant};
    use crate::codec_origin_envelope::CodecOriginEnvelope;
    use crate::codec_origin_leaf::CodecOriginLeafDataField;
    use crate::codec_zenoh_init_body::{
        CodecZenohInitBody, CodecZenohInitBodyCookieField, CodecZenohInitBodyZidField,
    };
    use ::sce_forge_runtime::codec::{
        copy_from_origin, copy_str_from_origin, subrange_of, CodecError, Copying, Fewest,
        FromOrigin, FromOriginStr, GrowBytes, GrowStr, HoldsBytes, HoldsList, HoldsStr,
        OriginStorage, SceByteBuf, SceCursor,
    };
    use std::any::TypeId;
    use std::sync::Arc;

    /// The buffer a value is decoded from. The type is this test's own, so a
    /// container of the runtime's can be given a constructor from it here: the
    /// orphan rule admits `impl FromOrigin<Frame> for GrowBytes` because
    /// `Frame` is local.
    struct Frame(Arc<Vec<u8>>);

    impl Frame {
        fn of(bytes: &[u8]) -> Self {
            Self(Arc::new(bytes.to_vec()))
        }
    }

    /// Bytes that name the frame they live in, and where.
    #[derive(Debug, Clone)]
    struct Shared {
        frame: Arc<Vec<u8>>,
        range: core::ops::Range<usize>,
    }
    impl PartialEq for Shared {
        fn eq(&self, other: &Self) -> bool {
            self.as_slice() == other.as_slice()
        }
    }
    impl SceByteBuf for Shared {
        fn from_slice(b: &[u8]) -> Result<Self, CodecError> {
            Ok(Self { frame: Arc::new(b.to_vec()), range: 0..b.len() })
        }
        fn as_slice(&self) -> &[u8] {
            &self.frame[self.range.clone()]
        }
    }
    impl Fewest for Shared {
        fn fewest<const MIN: usize>() -> Self {
            Self { frame: Arc::new(vec![0; MIN]), range: 0..MIN }
        }
    }
    // The container decides: a slice of the frame is held as a range of it.
    impl FromOrigin<Frame> for Shared {
        fn from_origin(origin: &Frame, view: &[u8]) -> Result<Self, CodecError> {
            match subrange_of(&origin.0[..], view) {
                Some(range) if !view.is_empty() => {
                    Ok(Shared { frame: Arc::clone(&origin.0), range })
                }
                // Not part of the origin, or empty: this container copies.
                _ => Shared::from_slice(view),
            }
        }
    }
    // The runtime's growable containers copy, and say so.
    impl FromOrigin<Frame> for GrowBytes {
        fn from_origin(origin: &Frame, view: &[u8]) -> Result<Self, CodecError> {
            copy_from_origin(origin, view)
        }
    }
    impl FromOriginStr<Frame> for GrowStr {
        fn from_origin_str(origin: &Frame, view: &str) -> Result<Self, CodecError> {
            copy_str_from_origin(origin, view)
        }
    }

    /// Every byte field held in a `Shared`, every text copied.
    #[derive(Debug, Clone, PartialEq)]
    struct Sharing;
    impl<Tag> HoldsList<Tag> for Sharing {
        type List<T> = Vec<T> where T: Default + core::fmt::Debug + Clone + PartialEq;
    }
    impl<Tag> HoldsStr<Tag> for Sharing {
        type Str = GrowStr;
    }
    impl<Tag> HoldsBytes<Tag> for Sharing {
        type Bytes = Shared;
    }
    impl Copying for Sharing {}
    impl OriginStorage for Sharing {
        type Origin = Frame;
    }

    /// One profile, two containers for bytes: the frame-sized fields shared,
    /// a short id copied, as a host shares a payload and copies the metadata
    /// beside it. Each byte field it answers for is named in the list below;
    /// a field left out has no container at this profile, so a projection
    /// that reaches it does not compile.
    #[derive(Debug, Clone, PartialEq)]
    struct Mixed;
    impl<Tag> HoldsList<Tag> for Mixed {
        type List<T> = Vec<T> where T: Default + core::fmt::Debug + Clone + PartialEq;
    }
    impl<Tag> HoldsStr<Tag> for Mixed {
        type Str = GrowStr;
    }
    impl OriginStorage for Mixed {
        type Origin = Frame;
    }
    macro_rules! mixed_holds {
        ($($bytes:ty => $($tag:ty),+;)+) => {
            $($(
                impl HoldsBytes<$tag> for Mixed {
                    type Bytes = $bytes;
                }
            )+)+
        };
    }
    mixed_holds! {
        // Frame-sized: a range of the frame, shared.
        Shared => CodecOriginLeafDataField, CodecZenohInitBodyCookieField;
        // At most 16 bytes: copied.
        GrowBytes => CodecZenohInitBodyZidField;
    }

    // hdr (has_opt) | note_len | note | m | required | optional | items
    const ENVELOPE: [u8; 13] = [
        0x01, 0x02, b'h', b'i', 0x02, // hdr, note "hi", m = 2
        0x01, 0xA1, // required: len 1, [A1]
        0x02, 0xB1, 0xB2, // optional: len 2, [B1 B2]
        0x01, 0xC1, // items[0]
        0x00, // items[1]: empty
    ];

    // version | cbyte (zid of 3 bytes) | zid | sn_res | batch_size (LE)
    // | cookie_len (VLE) | cookie, decoded with both flag inputs set.
    const INIT_BODY: [u8; 13] = [
        0x05, 0x21, // version, cbyte
        0x01, 0x02, 0x03, // zid
        0x33, 0xFE, 0xCA, // sn_res, batch_size
        0x04, 0xBA, 0xBE, 0x11, 0x22, // cookie_len, cookie
    ];

    #[test]
    fn decoded_bytes_are_the_frames_own_memory_at_every_depth() {
        let frame = Frame::of(&ENVELOPE);
        let base = frame.0.as_ptr();
        let view = CodecOriginEnvelope::decode(&mut SceCursor::new(&frame.0)).expect("decode");
        let owned = view
            .try_into_owned_in_origin::<Sharing>(&frame)
            .expect("project");

        // Three nested leaves, each in the frame at the offset it was read.
        let at = |bytes: &Shared, offset: usize, len: usize| {
            assert_eq!(bytes.as_slice().len(), len);
            assert_eq!(
                bytes.as_slice().as_ptr(),
                base.wrapping_add(offset),
                "must be the frame's memory at offset {offset}, not a copy"
            );
        };
        at(&owned.required.data, 6, 1);
        at(&owned.optional.as_option().expect("optional present").data, 8, 2);
        at(&owned.items[0].data, 11, 1);
        // An empty slice carries nothing to share; this profile copies it.
        assert!(owned.items[1].data.as_slice().is_empty());
        // Text is copied by this profile and still equals what was decoded.
        assert_eq!(owned.note.as_str(), "hi");

        // required + optional + items[0] hold the frame; the frame itself is
        // the fourth owner. Dropping the value releases every one of them.
        assert_eq!(Arc::strong_count(&frame.0), 4);
        drop(owned);
        assert_eq!(Arc::strong_count(&frame.0), 1);
    }

    #[test]
    fn the_copying_projection_of_the_same_profile_shares_nothing() {
        let frame = Frame::of(&ENVELOPE);
        let base = frame.0.as_ptr();
        let view = CodecOriginEnvelope::decode(&mut SceCursor::new(&frame.0)).expect("decode");
        let copied = view.try_into_owned_in::<Sharing>().expect("project");
        assert_eq!(copied.required.data.as_slice(), &[0xA1]);
        assert_ne!(copied.required.data.as_slice().as_ptr(), base.wrapping_add(6));
        assert_eq!(Arc::strong_count(&frame.0), 1, "a copy does not hold the frame");
    }

    #[test]
    fn a_slice_that_is_not_from_the_origin_is_the_profiles_to_decide() {
        let frame = Frame::of(&ENVELOPE);
        let other = Frame::of(&[0xEE; 4]);
        let view = CodecOriginEnvelope::decode(&mut SceCursor::new(&frame.0)).expect("decode");
        // Decoded from `frame`, projected against `other`: this container copies.
        let owned = view
            .try_into_owned_in_origin::<Sharing>(&other)
            .expect("project");
        assert_eq!(owned.required.data.as_slice(), &[0xA1]);
        assert_eq!(Arc::strong_count(&other.0), 1);
        assert_eq!(Arc::strong_count(&frame.0), 1);
    }

    #[test]
    fn the_origin_projection_agrees_with_the_copying_one_on_every_value() {
        let frame = Frame::of(&ENVELOPE);
        let view = || CodecOriginEnvelope::decode(&mut SceCursor::new(&frame.0)).expect("decode");
        let shared = view().try_into_owned_in_origin::<Sharing>(&frame).unwrap();
        let copied = view().try_into_owned_in::<Sharing>().unwrap();
        assert_eq!(shared, copied, "sharing changes where bytes live, not what they are");
        // ...and the owned value re-encodes to the frame it came from.
        assert_eq!(
            shared
                .try_as_borrowed()
                .expect("within every bound")
                .encode_to_vec(),
            ENVELOPE.to_vec()
        );
    }

    #[test]
    fn a_variant_shares_through_the_arm_that_holds_bytes_and_moves_the_one_that_does_not() {
        // tag 1 -> leaf (len 2, [D1 D2]); tag 2 -> scalar (7); tag 9 -> default.
        let leaf = Frame::of(&[0x01, 0x02, 0xD1, 0xD2]);
        let view = CodecOriginChoice::decode(&mut SceCursor::new(&leaf.0)).expect("decode leaf arm");
        let owned = view.try_into_owned_in_origin::<Sharing>(&leaf).expect("project");
        match &owned.body {
            CodecOriginChoiceOwnedVariant::CodecOriginLeaf(b) => {
                assert_eq!(b.data.as_slice().as_ptr(), leaf.0.as_ptr().wrapping_add(2));
            }
            other => panic!("tag 1 must select the leaf arm, got {other:?}"),
        }
        assert_eq!(Arc::strong_count(&leaf.0), 2);

        let scalar = Frame::of(&[0x02, 0x07]);
        let view = CodecOriginChoice::decode(&mut SceCursor::new(&scalar.0)).expect("decode scalar arm");
        let owned = view.try_into_owned_in_origin::<Sharing>(&scalar).expect("project");
        assert_eq!(Arc::strong_count(&scalar.0), 1, "a scalar arm holds nothing of the frame");
        drop(owned);
    }

    #[test]
    fn one_profile_shares_one_byte_field_and_copies_the_one_beside_it() {
        // Two containers, two types: the test cannot pass by one container
        // doing both.
        type Zid = <Mixed as HoldsBytes<CodecZenohInitBodyZidField>>::Bytes;
        type Cookie = <Mixed as HoldsBytes<CodecZenohInitBodyCookieField>>::Bytes;
        assert_eq!(TypeId::of::<Zid>(), TypeId::of::<GrowBytes>());
        assert_eq!(TypeId::of::<Cookie>(), TypeId::of::<Shared>());

        let frame = Frame::of(&INIT_BODY);
        let base = frame.0.as_ptr();
        let view = CodecZenohInitBody::decode(&mut SceCursor::new(&frame.0), 1, 1).expect("decode");
        let owned = view.try_into_owned_in_origin::<Mixed>(&frame).expect("project");

        // The cookie is the frame's memory at the offset it was read.
        let cookie = owned.cookie.as_option().expect("cookie present");
        assert_eq!(cookie.as_slice(), &[0xBA, 0xBE, 0x11, 0x22]);
        assert_eq!(
            cookie.as_slice().as_ptr(),
            base.wrapping_add(9),
            "the cookie must be the frame's memory, not a copy"
        );
        // The id holds the same bytes in memory of its own.
        assert_eq!(owned.zid.as_slice(), &[0x01, 0x02, 0x03]);
        assert_eq!(
            subrange_of(&frame.0[..], owned.zid.as_slice()),
            None,
            "the id must be a copy, not the frame's memory"
        );
        // The frame and the one field that shares it; dropping the value
        // releases it.
        assert_eq!(Arc::strong_count(&frame.0), 2);
        drop(owned);
        assert_eq!(Arc::strong_count(&frame.0), 1);
    }

    #[test]
    fn the_fields_a_mixed_profile_shares_are_the_frames_own_memory_at_every_depth() {
        let frame = Frame::of(&ENVELOPE);
        let base = frame.0.as_ptr();
        let view = CodecOriginEnvelope::decode(&mut SceCursor::new(&frame.0)).expect("decode");
        let owned = view.try_into_owned_in_origin::<Mixed>(&frame).expect("project");
        assert_eq!(owned.required.data.as_slice().as_ptr(), base.wrapping_add(6));
        assert_eq!(
            owned.optional.as_option().expect("optional present").data.as_slice().as_ptr(),
            base.wrapping_add(8)
        );
        assert_eq!(owned.items[0].data.as_slice().as_ptr(), base.wrapping_add(11));
        assert_eq!(owned.note.as_str(), "hi");
        assert_eq!(Arc::strong_count(&frame.0), 4);
    }
}
"#;
    // The origin family, and a codec of two byte fields for `Mixed` to hold in
    // two containers.
    let mut set = ORIGIN_SET.to_vec();
    set.push("codec_zenoh_init_body.scxml");
    let mut files = generate_files_for_codec_set_with(
        &resource_dir(),
        &set,
        sce_build::generator::Language::Rust,
        origin_options(),
    )
    .expect("generate the origin family");
    files.push(("origin_sharing.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "origin_sharing", "test", RustcProfile::Alloc)
        .expect("an origin profile must share the frame, and release it with the last owned value");
}

/// An origin profile that holds a byte field in a container with no
/// constructor from its origin does not compile at the projection: there is no
/// copying default to fall back on (docs/adr/0077 §7, amendment of 2026-11-15),
/// so a choice the profile did not make is a compile error naming the missing
/// `FromOrigin`, not a projection that copies without a word. The assertion
/// checks the diagnostic and the trait, not merely that the build failed: a
/// typo in the harness would fail it too.
#[test]
fn an_origin_profile_whose_container_has_no_constructor_from_its_origin_does_not_compile() {
    const HARNESS: &str = r#"// Injected by an_origin_profile_whose_container_has_no_constructor_*.
#[cfg(test)]
mod tests {
    use crate::codec_origin_leaf::CodecOriginLeaf;
    use ::sce_forge_runtime::codec::{GrowBytes, HoldsBytes, OriginStorage, SceCursor};

    /// This test's own origin, so that the impl missing below is one this
    /// crate could have written.
    struct Frame(Vec<u8>);

    #[derive(Debug, Clone, PartialEq)]
    struct Forgetful;
    impl<Tag> HoldsBytes<Tag> for Forgetful {
        type Bytes = GrowBytes;
    }
    impl OriginStorage for Forgetful {
        type Origin = Frame;
    }
    // No `impl FromOrigin<Frame> for GrowBytes`: nothing says whether the
    // field shares the frame or copies out of it.

    #[test]
    fn project() {
        let frame = Frame(vec![0x01, 0xAA]);
        let view = CodecOriginLeaf::decode(&mut SceCursor::new(&frame.0)).expect("decode");
        let _ = view.try_into_owned_in_origin::<Forgetful>(&frame);
    }
}
"#;
    let mut files = generate_files_for_codec_set_with(
        &resource_dir(),
        &["codec_origin_leaf.scxml"],
        sce_build::generator::Language::Rust,
        origin_options(),
    )
    .expect("generate the origin leaf");
    files.push(("origin_forgotten.rs".to_string(), HARNESS.to_string()));
    let err = rustc_run_generated_set(files, "origin_forgotten", "test", RustcProfile::Alloc)
        .expect_err("a container with no constructor from the origin must not compile");
    assert!(
        err.contains("E0277") && err.contains("FromOrigin<"),
        "expected E0277 naming the missing `FromOrigin`, got:\n{err}"
    );
}

/// The documents the chain-membership fixtures import, then the fixtures.
const CHAIN_HAS_SET: &[&str] = &[
    "codec_zenoh_ext_unit.scxml",
    "codec_zenoh_ext_zint.scxml",
    "codec_zenoh_ext_zbuf.scxml",
    "codec_zenoh_ext_entry.scxml",
    "codec_chain_has_slice.scxml",
    "codec_chain_has_envelope.scxml",
    "codec_chain_has_marker_slice.scxml",
    "codec_chain_has_marker.scxml",
    "codec_chain_has_tagged_entry.scxml",
    "codec_chain_has_tagged.scxml",
];

/// The documents of [`CHAIN_HAS_SET`] whose Rust golden is generated with
/// views too (`expected/views/`): a chain an arm refines, which a view's
/// builder fills entry by entry.
const CHAIN_HAS_VIEW_SET: &[&str] = &[
    "codec_chain_has_tagged_entry.scxml",
    "codec_chain_has_tagged.scxml",
];

/// A chain's list a projection builds into an arm (a lent value re-borrowed
/// from an owned one, a view's builder) is bound at its type, which names its
/// entries (docs/adr/0077 §7, amendment of 2026-12-17). The profile's list is a
/// projection, `<P as HoldsList<Tag>>::List<T>`, that no trait solver has to
/// read `T` back from: rustc's next trait solver refuses a list left to
/// inference there (E0283) at the calls on it, `SceList::last_mut` and
/// `try_project_bounded_into`. Every list the generated sets make empty is
/// bound at the profile's list of its entries, and where the nightly the gates
/// pin is installed each set is compiled under that solver as well, once the
/// set with its lists left to inference is refused there (E0283).
#[test]
fn a_chain_list_built_into_an_arm_names_its_entries_to_the_next_trait_solver() {
    use sce_build::generator::Language;
    const EMPTY: &str = "::sce_forge_runtime::codec::SceList::empty()";
    let mut sets = Vec::new();
    for (views, documents) in [(false, CHAIN_HAS_SET), (true, CHAIN_HAS_VIEW_SET)] {
        let mut opts = golden_options(Language::Rust);
        opts.views = views;
        let files =
            generate_files_for_codec_set_with(&resource_dir(), documents, Language::Rust, opts)
                .unwrap_or_else(|e| panic!("views {views}: the chain set generates: {e}"));
        let mut bound = 0;
        for (name, body) in &files {
            for (at, _) in body.match_indices(EMPTY) {
                let start = body[..at]
                    .rfind("let ")
                    .unwrap_or_else(|| panic!("views {views}: {name}: `{EMPTY}` is bound"));
                let binding = &body[start..at];
                let ty = binding
                    .trim_end()
                    .strip_suffix('=')
                    .and_then(|b| b.split_once(':'))
                    .map(|(_, ty)| ty.trim());
                assert!(
                    ty.is_some_and(
                        |ty| ty.contains(" as ::sce_forge_runtime::codec::HoldsList<")
                            && ty.contains(">::List<")
                            && !ty.contains("List<_>")
                    ),
                    "views {views}: {name} makes a list empty in a binding that does not \
                     name the profile's list of its entries: `{binding}`"
                );
                bound += 1;
            }
        }
        let calls = |call: &str| {
            files
                .iter()
                .map(|(_, body)| body.matches(call).count())
                .sum::<usize>()
        };
        // Hold the sets to the calls the next solver refused, so a fixture that
        // stops building a chain into an arm cannot empty the check.
        assert!(
            bound > 0 && calls("try_project_bounded_into(&mut _v,") > 0,
            "views {views}: the chain set re-borrows no chain into an arm"
        );
        if views {
            assert!(
                calls("SceList::last_mut(&mut _v)") > 0,
                "the chain set's view builds no chain into an arm entry by entry"
            );
        }
        sets.push((views, files));
    }

    let Some(bin) = pinned_nightly_bin() else {
        sce_build::toolchain::skipped(
            "a_chain_list_built_into_an_arm_names_its_entries_to_the_next_trait_solver: the \
             pinned nightly is not installed, so the sets were not compiled under the next \
             trait solver; the bindings above were read",
        );
        return;
    };
    // The solver alone is judged here: the lints a nightly adds are its own,
    // and the run's own toolchain holds the sets to every warning.
    let nightly = RustToolchain {
        bin,
        rustflags: "-Znext-solver=globally --cap-lints=warn",
        target_dir: "sce_rustc_check_next_solver",
    };
    // The set with each list left to inference, as it was generated before,
    // must be refused there first: on a toolchain whose solver read the
    // entries back, the sets below would compile whatever they bind.
    let untyped: Vec<(String, String)> = sets[0]
        .1
        .iter()
        .map(|(name, body)| (name.clone(), untyped_lists(body)))
        .collect();
    let probe = "chain_next_solver_probe";
    match rustc_run_generated_set_on(untyped, probe, "build", RustcProfile::Alloc, Some(&nightly)) {
        Ok(()) => panic!(
            "the next trait solver took a chain's list left to inference, so a compile \
             under it proves nothing of the bindings"
        ),
        Err(e) => {
            // A refused build keeps its project for a reader; this one is
            // refused on purpose.
            if let Some(dir) = e.lines().find_map(|line| line.strip_prefix("proj_dir: ")) {
                let _ = std::fs::remove_dir_all(dir);
            }
            assert!(
                e.contains("E0283"),
                "the chain set with its lists left to inference is refused, but not as \
                 the next trait solver refuses an entry type it cannot read (E0283):\n{e}"
            );
        }
    }
    for (views, files) in sets {
        let id = if views {
            "chain_next_solver_views"
        } else {
            "chain_next_solver"
        };
        rustc_run_generated_set_on(files, id, "build", RustcProfile::Alloc, Some(&nightly))
            .unwrap_or_else(|e| {
                panic!("views {views}: the chain set compiles under the next trait solver:\n{e}")
            });
    }
}

/// `body` with each list it makes empty left to inference, as the generator
/// bound it before the amendment of 2026-12-17 (docs/adr/0077 §7).
fn untyped_lists(body: &str) -> String {
    const EMPTY: &str = " = ::sce_forge_runtime::codec::SceList::empty()";
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(at) = rest.find("let mut _v: ") {
        let typed = &rest[at..];
        let end = typed
            .find(EMPTY)
            .expect("a list bound at its type is made empty");
        out.push_str(&rest[..at]);
        out.push_str("let mut _v");
        rest = &typed[end..];
    }
    out.push_str(rest);
    out
}

/// The directory of the nightly the gates pin (`SCE_RUST_NIGHTLY` in
/// `scripts/lib/rust_toolchains.sh`), where its `cargo` and `rustc` both are:
/// `~/.local/rust/<toolchain>/bin`, where `scripts/install_rust.sh` puts a
/// declared toolchain, or the toolchain rustup installed under that name.
fn pinned_nightly_bin() -> Option<std::path::PathBuf> {
    let pins = project_root().join("scripts/lib/rust_toolchains.sh");
    let text = std::fs::read_to_string(&pins).unwrap_or_else(|e| panic!("{}: {e}", pins.display()));
    let toolchain = text
        .lines()
        .find_map(|line| line.strip_prefix("SCE_RUST_NIGHTLY=\"")?.strip_suffix('"'))
        .unwrap_or_else(|| panic!("{} pins no SCE_RUST_NIGHTLY", pins.display()));
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    let rustup = std::env::var_os("RUSTUP_HOME")
        .map_or_else(|| home.join(".rustup"), std::path::PathBuf::from)
        .join("toolchains");
    let installed = std::fs::read_dir(&rustup)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&format!("{toolchain}-")))
        })
        .map(|path| path.join("bin"));
    std::iter::once(home.join(".local/rust").join(toolchain).join("bin"))
        .chain(installed)
        .find(|bin| bin.join("cargo").is_file() && bin.join("rustc").is_file())
}

/// `generate --inline-encode` (docs/adr/0061) marks the functions that write each
/// codec `#[inline(always)]` and changes nothing else. A codec set that nests
/// bodies, lists, a chain and a variant, generated with it, still compiles as
/// a program, and the text the option adds is the attribute, the window sink's
/// name and the one function that tells the trait to write a window through that
/// sink, and it marks to be inlined a writer its set otherwise keeps out of
/// line (docs/adr/0219): with the option off nothing is marked inline, and the
/// two outputs differ in no other line.
#[test]
fn inline_encode_marks_the_writing_functions_and_changes_nothing_else() {
    let dir = resource_dir();
    let rust = sce_build::generator::Language::Rust;
    let off = generate_files_for_codec_set_with(&dir, CHAIN_HAS_SET, rust, golden_options(rust))
        .expect("generate with the option off");
    let mut on_opts = golden_options(rust);
    on_opts.inline_encode = true;
    let on = generate_files_for_codec_set_with(&dir, CHAIN_HAS_SET, rust, on_opts)
        .expect("generate with the option on");
    assert_eq!(off.len(), on.len());
    let mut marked = 0usize;
    for ((name, plain), (_, inlined)) in off.iter().zip(&on) {
        assert!(
            !plain.contains("#[inline(always)]"),
            "{name}: marked with the option off"
        );
        // The window is written through the sink that asks to be inlined when the
        // codec's writes are, and the trait is told so by one function; those
        // are the only other differences.
        const WINDOW_CHOICE: &str = "\n    fn write_window(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {\n        Self::write_window(src, window)\n    }\n";
        assert!(
            !inlined.contains("#[inline(never)]\n    pub fn write_printed"),
            "{name}: a writer kept out of line with the option on"
        );
        let out_of_line = |l: &&str| l.trim() != "#[inline(never)]";
        let plain: String = plain
            .lines()
            .filter(out_of_line)
            .map(|l| format!("{l}\n"))
            .collect();
        let kept: String = inlined
            .lines()
            .filter(out_of_line)
            .filter(|l| l.trim() != "#[inline(always)]")
            .map(|l| {
                format!(
                    "{}\n",
                    l.replace("codec::WindowSink::new", "codec::SliceSink::new")
                )
            })
            .collect();
        marked += inlined.lines().count() - kept.lines().count();
        assert!(
            kept.contains(WINDOW_CHOICE) == inlined.contains("SourceWrite<S> for"),
            "{name}: the option did not choose the window sink for the trait"
        );
        let kept = kept.replace(WINDOW_CHOICE, "");
        assert_eq!(
            kept.lines().collect::<Vec<_>>(),
            plain.lines().collect::<Vec<_>>(),
            "{name}: the option changed more than the attribute, the window's sink and its choice"
        );
    }
    assert!(marked > 0, "no function was marked");
    // The marked set is also a program, under the same lints as the others.
    if let Err(e) = rustc_run_generated_set(on, "inline_encode_rust", "build", RustcProfile::Alloc)
    {
        panic!("the set generated with --inline-encode does not compile:\n{e}");
    }
}

/// `generate --inline-decode` (docs/adr/0136) marks the function that reads each
/// codec's body `#[inline(always)]`, where the set otherwise keeps it out of
/// line (`#[inline(never)]`, a body the set reads from two sites or more) or
/// leaves it to the compiler (no attribute, a body read from one site), and
/// changes nothing else (docs/adr/0137). A codec set that nests bodies, lists, a
/// chain and a variant, generated with it, differs from the set without it only
/// in those lines, and still compiles as a program.
#[test]
fn inline_decode_marks_the_body_reads_and_changes_nothing_else() {
    let dir = resource_dir();
    let rust = sce_build::generator::Language::Rust;
    let documents: Vec<String> = CHAIN_HAS_SET
        .iter()
        .map(|document| dir.join(document).display().to_string())
        .collect();
    let mut off_opts = golden_options(rust);
    let views = off_opts.views;
    off_opts.body_reads = sce_build::forge::body_reads::of_documents(&documents, &[], |_| views);
    let off = generate_files_for_codec_set_with(&dir, CHAIN_HAS_SET, rust, off_opts.clone())
        .expect("generate with the option off");
    let mut on_opts = off_opts;
    on_opts.inline_decode = sce_build::forge::body_reads::InlineDecode::Every;
    let on = generate_files_for_codec_set_with(&dir, CHAIN_HAS_SET, rust, on_opts)
        .expect("generate with the option on");
    assert_eq!(off.len(), on.len());
    let (mut replaced, mut added) = (0usize, 0usize);
    for ((name, plain), (_, inlined)) in off.iter().zip(&on) {
        let (plain, inlined): (Vec<&str>, Vec<&str>) =
            (plain.lines().collect(), inlined.lines().collect());
        let (mut p, mut i) = (0usize, 0usize);
        while i < inlined.len() {
            let (a, b) = (plain.get(p).copied(), inlined[i]);
            if a == Some(b) {
                (p, i) = (p + 1, i + 1);
                continue;
            }
            assert_eq!(
                b.trim(),
                "#[inline(always)]",
                "{name}: the option changed more than a body read's attribute at {a:?}"
            );
            if a.map(str::trim) == Some("#[inline(never)]") {
                replaced += 1;
                p += 1;
            } else {
                added += 1;
            }
            i += 1;
        }
        assert_eq!(p, plain.len(), "{name}: the option removed lines");
    }
    assert!(replaced > 0, "no body read the set shares was marked");
    assert!(added > 0, "no body read of one site was marked");
    if let Err(e) = rustc_run_generated_set(on, "inline_decode_rust", "build", RustcProfile::Alloc)
    {
        panic!("the set generated with --inline-decode does not compile:\n{e}");
    }
}

/// The request family of the zenoh resources, every codec its request reaches.
const REQUEST_SET: &[&str] = &[
    "codec_zenoh_ext_unit.scxml",
    "codec_zenoh_ext_zint.scxml",
    "codec_zenoh_ext_zbuf.scxml",
    "codec_zenoh_ext_entry.scxml",
    "codec_zenoh_timestamp.scxml",
    "codec_zenoh_encoding.scxml",
    "codec_zenoh_wireexpr.scxml",
    "codec_zenoh_msg_put.scxml",
    "codec_zenoh_msg_del.scxml",
    "codec_zenoh_query.scxml",
    "codec_zenoh_request.scxml",
];

/// A declaration that reads a key expression whose inner body a length bounds,
/// with every codec it reaches.
const KEYEXPR_SET: &[&str] = &[
    "codec_zenoh_decl_ext_keyexpr_inner.scxml",
    "codec_zenoh_decl_ext_keyexpr.scxml",
    "codec_zenoh_undecl_subscriber.scxml",
];

/// Two chains over one entry codec, one of which knows one identity and keeps its
/// body, with every codec they reach.
const ONE_IDENTITY_SET: &[&str] = &[
    "codec_walks_unit.scxml",
    "codec_walks_count.scxml",
    "codec_walks_run.scxml",
    "codec_walks_entry.scxml",
    "codec_walks_origin.scxml",
    "codec_walks_one_a.scxml",
    "codec_walks_one_h.scxml",
];

/// A codec set generated with a codec named hot (docs/adr/0140), as the tests of
/// hot sets read it.
struct HotSet {
    /// The documents of the set, each in the resources.
    set: &'static [&'static str],
    /// The codec the build names hot.
    named: &'static str,
    /// A codec the named one reads, hot by the closure.
    child: &'static str,
    /// A codec that reads `child` and that no hot body reads, so cold.
    cold: &'static str,
    /// Whether every codec of the set is generated with its view.
    views: bool,
    /// The chains of the named codec a build names for their last entry to be
    /// read in place (docs/adr/0225, D7), each `<codec>.<chain>`: none of a
    /// codec without a view, or without a chain that knows one identity.
    chains: &'static [&'static str],
    /// The name of the crate the set is compiled as.
    test_id: &'static str,
}

/// The hot sets. In the chain-membership set the envelope is named, so the chain's
/// entry it holds is read from a hot body and from the cold marker; in the request
/// family the put is named, so the timestamp and the chain's entry are read from the
/// hot put and from the cold delete, query and request; in the key expression's set
/// the body a length bounds is read held in place by the hot key expression, eager
/// and as a view; in the set of a chain that tells its entries what came before
/// them the carrier is named, so its chain, which carries a value from one entry to
/// the next and so has a walk of its own, is read by a rule held in place that ends
/// and carries by the chain's rule; and in the set of a chain that knows one
/// identity the codec that holds it is named, and the chain too, so the site of the
/// chain reads that identity's last entry in place, by the form held in place of the
/// entry, which a cold codec's chain reads out of line.
const HOT_SETS: [HotSet; 5] = [
    HotSet {
        set: CHAIN_HAS_SET,
        named: "codec_chain_has_envelope",
        child: "codec_zenoh_ext_entry",
        cold: "codec_chain_has_marker",
        views: false,
        chains: &[],
        test_id: "hot_sites_chain_has_rust",
    },
    HotSet {
        set: REQUEST_SET,
        named: "codec_zenoh_msg_put",
        child: "codec_zenoh_ext_entry",
        cold: "codec_zenoh_msg_del",
        views: true,
        chains: &[],
        test_id: "hot_sites_request_views_rust",
    },
    HotSet {
        set: KEYEXPR_SET,
        named: "codec_zenoh_decl_ext_keyexpr",
        child: "codec_zenoh_decl_ext_keyexpr_inner",
        cold: "codec_zenoh_undecl_subscriber",
        views: true,
        chains: &[],
        test_id: "hot_sites_keyexpr_views_rust",
    },
    HotSet {
        set: PREV_ENTRY_FLAG_SET,
        named: "codec_chain_prev_carrier",
        child: "codec_chain_prev_entry",
        cold: "codec_chain_prev_gated",
        views: true,
        chains: &[],
        test_id: "hot_sites_prev_entry_views_rust",
    },
    HotSet {
        set: ONE_IDENTITY_SET,
        named: "codec_walks_one_h",
        child: "codec_walks_entry",
        cold: "codec_walks_one_a",
        views: true,
        chains: &["codec_walks_one_h.extensions"],
        test_id: "hot_sites_one_identity_views_rust",
    },
];

/// The options the set of `case` is generated with, its codecs `named` named hot and
/// the last entry of their chains `chains` read in place: the count of the set's sites, every codec
/// with its view or none, and no codec named where `named` is empty, the build that
/// names none.
fn hot_set_options(
    case: &HotSet,
    named: &[&str],
    chains: &[&str],
) -> sce_build::ForgeCompileOptions {
    use sce_build::forge::body_reads::InlineDecode;
    let documents: Vec<String> = case
        .set
        .iter()
        .map(|document| resource_dir().join(document).display().to_string())
        .collect();
    let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| case.views);
    let mut opts = golden_options(sce_build::generator::Language::Rust);
    opts.views = case.views;
    if !named.is_empty() {
        let hot = sites
            .hot_codecs(named)
            .and_then(|lists| sites.inline_chains(lists, chains))
            .unwrap_or_else(|e| {
                panic!("{named:?} are codecs of the set and {chains:?} chains of them: {e}")
            });
        opts.inline_decode = InlineDecode::Codecs(hot);
    }
    opts.body_reads = sites;
    opts
}

/// The files the set of `case` generates for Rust with its codecs `named` named hot
/// and the last entry of their chains `chains` read in place.
fn generate_hot_set(case: &HotSet, named: &[&str], chains: &[&str]) -> Vec<(String, String)> {
    generate_hot_set_with(
        case,
        named,
        chains,
        sce_build::forge::body_reads::ColdCodecs::Tables,
    )
}

/// The files the set of `case` generates for Rust with its codecs `named` named hot,
/// the last entry of their chains `chains` read in place and its cold codecs
/// generated by `cold` (docs/adr/0180, D1).
fn generate_hot_set_with(
    case: &HotSet,
    named: &[&str],
    chains: &[&str],
    cold: sce_build::forge::body_reads::ColdCodecs,
) -> Vec<(String, String)> {
    let mut opts = hot_set_options(case, named, chains);
    opts.cold_codecs = cold;
    generate_files_for_codec_set_with(
        &resource_dir(),
        case.set,
        sce_build::generator::Language::Rust,
        opts,
    )
    .unwrap_or_else(|e| panic!("generate the set of {} with {named:?} hot: {e}", case.named))
}

/// A set generated with codecs named hot (docs/adr/0140) still compiles as a
/// program, without views and with them: each hot body is printed in its entry
/// points and in its forms held in place, which every site of a hot body's form
/// held in place calls through an arm, an embedded body, a chain's rule held in
/// place and the one entry read in place of a view's chain the build names, and
/// every entry point, of a hot codec or a cold one, reads what it holds by the entry
/// points, as the walks of the lists do ([`HOT_SETS`]). A cold body printed reads
/// and writes each field through the runtime's field forms out of line
/// (docs/adr/0173 decision 3), and the set compiles with its cold codecs generated
/// as the build asks (`ColdCodecs::Tables`) and printed (`ColdCodecs::Printed`),
/// with the set's chains named and with none.
///
/// Turns red where the site of a chain no build names reads an entry in place, or
/// that of one it names does not.
#[test]
fn a_set_with_hot_codecs_compiles_with_and_without_views() {
    use sce_build::forge::body_reads::ColdCodecs;
    for case in &HOT_SETS {
        let named = case.named;
        let opts = hot_set_options(case, &[named], case.chains);
        assert!(
            opts.inline_decode.is_hot(case.child) && !opts.inline_decode.is_hot(case.cold),
            "{}, which {named} reads, is not hot, or {}, which reads it, is",
            case.child,
            case.cold
        );
        let none: &[&str] = &[];
        let mut builds = vec![
            (ColdCodecs::Tables, "tables", case.chains),
            (ColdCodecs::Printed, "printed", case.chains),
        ];
        // A set with no chain to name is generated so by the first alike.
        if !case.chains.is_empty() {
            builds.push((ColdCodecs::Tables, "tables_no_chain", none));
        }
        for (cold, build, chains) in builds {
            let files = generate_hot_set_with(case, &[named], chains, cold);
            assert_eq!(
                files
                    .iter()
                    .any(|(_, code)| code.contains("::SoleLast::new(")),
                !chains.is_empty(),
                "the set of {named} reads a chain's last entry in place otherwise than its \
                 build names one ({build})"
            );
            assert!(
                files.iter().any(|(_, code)| code.contains("_inline(")),
                "no form held in place was printed or called with {named} hot ({build})"
            );
            let of = |codec: &str| -> String {
                files
                    .iter()
                    .filter(|(file, _)| file.starts_with(codec))
                    .map(|(_, code)| code.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            assert!(
                !of(named).contains("::sce_forge_runtime::cold::")
                    && !of(case.child).contains("::sce_forge_runtime::cold::"),
                "a hot body of the set of {named} calls a field form out of line ({build})"
            );
            if cold == ColdCodecs::Printed {
                assert!(
                    of(case.cold).contains("::sce_forge_runtime::cold::"),
                    "the cold {} printed reads no field out of line with {named} hot",
                    case.cold
                );
                assert!(
                    !files
                        .iter()
                        .any(|(_, code)| code.contains("::sce_forge_runtime::table::TableType for")),
                    "a codec of the set of {named} states its layout with its cold codecs printed"
                );
            } else {
                // A cold codec is a table of its value's layout, or a unit
                // says why a table does not state it (docs/adr/0180, D1): its
                // own, or that of the codec it holds, which a codec counts as
                // one a table states, since one that is not says why itself.
                let says_why =
                    |codec: &str| of(codec).contains("is not a table of its value's layout");
                assert!(
                    of(case.cold).contains("::sce_forge_runtime::table::read_in_place(cursor, ")
                        || says_why(case.cold)
                        || says_why(case.child),
                    "the cold {} is neither read by its table nor says, or holds {} that says, why it is printed with {named} hot",
                    case.cold,
                    case.child
                );
            }
            let test_id = format!("{}_{build}", case.test_id);
            if let Err(e) = rustc_run_generated_set(files, &test_id, "build", RustcProfile::Alloc) {
                panic!("the set generated with {named} hot ({build}) does not compile:\n{e}");
            }
        }
    }
}

/// A hot view read into a place by the form held there (docs/adr/0227, D4 as
/// amended 2026-12-26) reads as a fresh read by the entry points does, whatever
/// the place held: the request with its key expression embedded and the arms of
/// its body, each frame read over what each other left, an arm of the frame's own
/// and of another, the default arm, and a put's timestamp and encoding present
/// before and not after. A frame refused is refused by the same name with the
/// cursor where it was, and the next frame read into that place reads as a fresh
/// read does. The read is handed to the cursor as a hot read of a consumer hands
/// it, with no set named and by the document's.
///
/// Turns red where the form held in place leaves a field, an arm or a gated body
/// of the place unwritten, or judges a frame otherwise than the entry point.
#[test]
fn a_hot_view_read_into_its_place_by_the_form_held_there_reads_as_a_fresh_read() {
    const HARNESS: &str = r#"// Injected by
// a_hot_view_read_into_its_place_by_the_form_held_there_reads_as_a_fresh_read.
#[cfg(test)]
mod tests {
    use crate::codec_zenoh_request::{CodecZenohRequestView, CodecZenohRequestViewVariant};
    use ::sce_forge_runtime::codec::{ByDocument, CodecError, SceCursor};

    type ReadInto = for<'f> fn(&mut SceCursor<'f>, &mut CodecZenohRequestView<'f>) -> Result<(), CodecError>;

    fn by_the_cursor<'f>(cursor: &mut SceCursor<'f>, out: &mut CodecZenohRequestView<'f>) -> Result<(), CodecError> {
        cursor.read_frame(|reader| CodecZenohRequestView::read_into_with_inline(reader, out, &mut ()))
    }

    fn by_the_document<'f>(cursor: &mut SceCursor<'f>, out: &mut CodecZenohRequestView<'f>) -> Result<(), CodecError> {
        cursor.read_frame_by(ByDocument, &mut (), |reader, hook| {
            CodecZenohRequestView::read_into_with_inline(reader, out, hook)
        })
    }

    const READS: [(&str, ReadInto); 2] = [("the cursor", by_the_cursor), ("the document", by_the_document)];

    fn joined(parts: [&[u8]; 3]) -> Vec<u8> {
        parts.concat()
    }

    fn frames() -> Vec<Vec<u8>> {
        let mut long = vec![0x1C, 0x05, 0xAC, 0x02, 0x01, 0x81, 0x01];
        long.extend([0x07; 129]);
        let mut frames: Vec<Vec<u8>> = vec![
            // A key in letters, of eight bytes and of three times eight and one.
            joined([&[0x3C, 0x05, 0x00, 0x08], b"test/thr", &[0x01, 0x02, 0x78, 0x79]]),
            joined([&[0x3C, 0x05, 0x00, 0x19], b"demo/example/of/long/keys", &[0x01, 0x02, 0x78, 0x79]]),
            // A key with a letter outside ASCII.
            joined([&[0x3C, 0x05, 0x00, 0x04], "a/\u{E9}".as_bytes(), &[0x01, 0x01, 0x7A]]),
            // A key and a chain of two entries, and a key by its number and a chain of one.
            joined([&[0xBC, 0x05, 0x00, 0x08], b"test/thr", &[0xA1, 0x1A, 0x03, 0x01, 0x02, 0x78, 0x79]]),
            vec![0x9C, 0x05, 0x03, 0x21, 0x1A, 0x01, 0x03, 0x61, 0x62, 0x63],
            // A put with a timestamp and an encoding.
            vec![0x1C, 0x05, 0x03, 0x61, 0x05, 0x01, 0xAB, 0x03, 0x02, 0x61, 0x62, 0x01, 0x7A],
            // A delete, a query, and a body no arm names.
            vec![0x1C, 0x05, 0x03, 0x22, 0x05, 0x01, 0xAB],
            vec![0x1C, 0x05, 0x03, 0x63, 0x07, 0x01, 0x61],
            vec![0x1C, 0x05, 0x03, 0x27, 0x09],
        ];
        // A number of two bytes, and a length of two.
        frames.push(long);
        frames
    }

    fn fresh(bytes: &[u8]) -> CodecZenohRequestView<'_> {
        CodecZenohRequestView::decode(&mut SceCursor::new(bytes))
            .unwrap_or_else(|e| panic!("the frame {bytes:x?} decodes: {e:?}"))
    }

    fn read_over<'f>(place: &mut CodecZenohRequestView<'f>, bytes: &'f [u8], held: &[u8], by: &str, read: ReadInto) {
        let mut cursor = SceCursor::new(bytes);
        assert_eq!(read(&mut cursor, place), Ok(()), "{bytes:x?} over {held:x?}, by {by}");
        assert_eq!(*place, fresh(bytes), "{bytes:x?} over {held:x?}, by {by}");
        assert_eq!(cursor.remaining(), 0, "{bytes:x?} over {held:x?}, by {by}");
    }

    #[test]
    fn a_frame_reads_as_into_a_fresh_place_over_whatever_the_place_held() {
        let frames = frames();
        let mut arms = [false; 4];
        for read in &frames {
            arms[match fresh(read).body {
                CodecZenohRequestViewVariant::CodecZenohMsgPut(_) => 0,
                CodecZenohRequestViewVariant::CodecZenohMsgDel(_) => 1,
                CodecZenohRequestViewVariant::CodecZenohQuery(_) => 2,
                CodecZenohRequestViewVariant::Default { .. } => 3,
            }] = true;
            for (by, form) in READS {
                let mut place = CodecZenohRequestView::default();
                read_over(&mut place, read, &[], by, form);
                for held in &frames {
                    let mut place = fresh(held);
                    read_over(&mut place, read, held, by, form);
                }
            }
        }
        assert_eq!(arms, [true; 4], "an arm of the body no frame reads");
    }

    #[test]
    fn a_frame_is_refused_as_the_entry_point_refuses_it() {
        let frames = frames();
        let refused = [
            // The byte that is no letter stands after the first eight.
            (
                joined([&[0x3C, 0x05, 0x00, 0x09], b"aaaaaaaa\xFF", &[0x01, 0x01, 0x7A]]),
                CodecError::InvalidUtf8,
            ),
            (joined([&[0x3C, 0x05, 0x00, 0x08], b"test", &[]]), CodecError::NeedMoreBytes),
        ];
        for (bytes, refusal) in &refused {
            let entry = CodecZenohRequestView::decode(&mut SceCursor::new(bytes)).map(|_| ());
            assert_eq!(entry.as_ref(), Err(refusal), "{bytes:x?} by the entry point");
            for (by, form) in READS {
                for held in &frames {
                    let mut place = fresh(held);
                    let mut cursor = SceCursor::new(bytes);
                    assert_eq!(form(&mut cursor, &mut place).as_ref(), Err(refusal), "{bytes:x?} over {held:x?}, by {by}");
                    assert_eq!(cursor.remaining(), bytes.len(), "{bytes:x?} over {held:x?}, by {by}");
                    read_over(&mut place, &frames[0], bytes, by, form);
                }
            }
        }
    }
}
"#;
    let mut files = generate_hot_set(&HOT_SETS[1], &["codec_zenoh_request"], &[]);
    files.push(("hot_into_place.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "hot_into_place_rust", "test", RustcProfile::Alloc)
        .expect("a hot view read into its place held there must read as a fresh read");
}

/// The entry points of the runtime's interpreter over a codec's table
/// (docs/adr/0180, D3): its reads and its writes, which hold the scan of every
/// chain a table states.
const TABLE_ENTRY_POINTS: [&str; 11] = [
    "read",
    "read_hooked",
    "read_handed",
    "read_in_place",
    "read_in_place_handed",
    "write",
    "write_setting",
    "write_total",
    "write_total_setting",
    "measure",
    "measure_setting",
];

/// Where each call of an entry point of the interpreter over a codec's table
/// ([`TABLE_ENTRY_POINTS`]) begins in `code`.
fn table_entry_calls(code: &str) -> Vec<usize> {
    let path = "::sce_forge_runtime::table::";
    code.match_indices(path)
        .filter(|(at, _)| {
            let rest = &code[at + path.len()..];
            TABLE_ENTRY_POINTS.iter().any(|name| {
                rest.strip_prefix(name)
                    .is_some_and(|after| after.starts_with('(') || after.starts_with("::<"))
            })
        })
        .map(|(at, _)| at)
        .collect()
}

/// Which bytes of `code` are code: false for each byte of a comment, a string
/// or a character literal, whose braces and words are none of the program's.
fn code_bytes(code: &str) -> Vec<bool> {
    let b = code.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut plain = vec![true; b.len()];
    let mut i = 0;
    while i < b.len() {
        let start = i;
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                    i += 1;
                }
                i = (i + 2).min(b.len());
            }
            b'r' if (i == 0 || !ident(b[i - 1])) && matches!(b.get(i + 1), Some(b'"' | b'#')) => {
                let mut j = i + 1;
                while b.get(j) == Some(&b'#') {
                    j += 1;
                }
                if b.get(j) != Some(&b'"') {
                    // A raw identifier, `r#name`.
                    i += 1;
                    continue;
                }
                let close = format!("\"{}", "#".repeat(j - i - 1));
                i = code[j + 1..]
                    .find(&close)
                    .map_or(b.len(), |at| j + 1 + at + close.len());
            }
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i = (i + 1).min(b.len());
            }
            b'\'' if b.get(i + 1) == Some(&b'\\') => {
                i += 2;
                while i < b.len() && b[i] != b'\'' {
                    i += 1;
                }
                i = (i + 1).min(b.len());
            }
            b'\'' if b.get(i + 2) == Some(&b'\'') => i += 3,
            _ => {
                i += 1;
                continue;
            }
        }
        plain[start..i].fill(false);
    }
    plain
}

/// A function generated code defines, as [`functions_of`] finds it.
struct GeneratedFn<'c> {
    /// Its name.
    name: &'c str,
    /// The attributes on the lines right above its signature, each trimmed.
    attributes: Vec<&'c str>,
    /// Its body, from its opening brace to its closing one.
    body: core::ops::Range<usize>,
}

/// Every function `code` defines with a body, a method of an impl among them;
/// a declaration of a trait's, which has none, is not one.
fn functions_of(code: &str) -> Vec<GeneratedFn<'_>> {
    let b = code.as_bytes();
    let plain = code_bytes(code);
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut out = Vec::new();
    for (at, _) in code.match_indices("fn ") {
        if !plain[at] || (at > 0 && ident(b[at - 1])) {
            continue;
        }
        let name_at = at + 3;
        let name_len = code[name_at..].bytes().take_while(|&c| ident(c)).count();
        if name_len == 0 {
            continue;
        }
        // The signature ends at its body's brace or, for a declaration, at
        // its semicolon, outside every parenthesis, bracket and angle bracket.
        let mut depth = 0usize;
        let mut open = None;
        for (j, (&c, &is_code)) in b.iter().zip(&plain).enumerate().skip(name_at + name_len) {
            if !is_code {
                continue;
            }
            match c {
                b'(' | b'[' | b'<' => depth += 1,
                b'>' if b[j - 1] == b'-' => {}
                b')' | b']' | b'>' => depth = depth.saturating_sub(1),
                b';' if depth == 0 => break,
                b'{' if depth == 0 => {
                    open = Some(j);
                    break;
                }
                _ => {}
            }
        }
        let Some(open) = open else {
            continue;
        };
        let mut braces = 0usize;
        let mut close = b.len();
        for (j, (&c, &is_code)) in b.iter().zip(&plain).enumerate().skip(open) {
            if !is_code {
                continue;
            }
            match c {
                b'{' => braces += 1,
                b'}' => {
                    braces -= 1;
                    if braces == 0 {
                        close = j + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        let line_start = code[..at].rfind('\n').map_or(0, |n| n + 1);
        let attributes = code[..line_start]
            .lines()
            .rev()
            .map(str::trim)
            .take_while(|line| line.starts_with("#[") || line.starts_with("//"))
            .filter(|line| line.starts_with("#["))
            .collect();
        out.push(GeneratedFn {
            name: &code[name_at..name_at + name_len],
            attributes,
            body: open..close,
        });
    }
    out
}

/// What no hot body holds (docs/adr/0180, D8, which keeps docs/adr/0155 section
/// 6): in each set generated with a codec named hot and its cold codecs as
/// tables ([`HOT_SETS`]), no hot codec and no form held in place calls the
/// runtime's interpreter over a table, whose reads and writes hold the scan of
/// every chain a table states; and every function that does call it, the read,
/// the read in place, the view's read, each form's write, a profile's read and
/// write, an arm's entry, holds one call of one entry point and is
/// `#[inline(always)]`, so no read or write of a table codec is a symbol of its
/// own. A view's scan of a chain by its rule as data (`walk_chain_with`,
/// docs/adr/0173 decision 4) is no call of the interpreter: a hot view scans
/// its chains by it, held in place.
#[test]
fn no_hot_body_calls_a_table_and_a_table_codec_is_one_call_held_in_place() {
    let mut table_calls = 0usize;
    for case in &HOT_SETS {
        let named = case.named;
        let files = generate_hot_set_with(
            case,
            &[named],
            case.chains,
            sce_build::forge::body_reads::ColdCodecs::Tables,
        );
        for (file, code) in &files {
            let calls = table_entry_calls(code);
            let hot = [named, case.child]
                .into_iter()
                .any(|codec| file.starts_with(codec));
            assert!(
                !hot || calls.is_empty(),
                "{file}, a hot codec of the set of {named}, calls the interpreter over a \
                 table:\n{code}"
            );
            let functions = functions_of(code);
            let mut held: Vec<usize> = vec![0; functions.len()];
            for call in calls {
                // The innermost function whose body holds the call.
                let within = functions
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.body.contains(&call))
                    .max_by_key(|(_, f)| f.body.start)
                    .map(|(at, _)| at)
                    .unwrap_or_else(|| {
                        panic!("{file}: a call of the interpreter is in no function:\n{code}")
                    });
                held[within] += 1;
            }
            for (function, calls) in functions.iter().zip(held) {
                if calls == 0 {
                    continue;
                }
                let body = &code[function.body.clone()];
                assert!(
                    !function.name.ends_with("_inline"),
                    "{file}: `{}`, a form held in place, calls the interpreter over a \
                     table:\n{body}",
                    function.name
                );
                assert_eq!(
                    calls, 1,
                    "{file}: `{}` calls the interpreter over a table more than once:\n{body}",
                    function.name
                );
                assert!(
                    function.attributes.contains(&"#[inline(always)]"),
                    "{file}: `{}`, one call of the interpreter over a table, is not \
                     `#[inline(always)]` ({:?}):\n{body}",
                    function.name,
                    function.attributes
                );
                table_calls += 1;
            }
        }
    }
    assert!(
        table_calls > 0,
        "no function of a hot set calls the interpreter over a table, so none was held to D8"
    );
}

/// A cold codec decodes what a hot read decodes and refuses what it refuses: the
/// request family generated with the put named hot reads the delete, the query
/// and the key expression off the hot path, each frame decodes to the value
/// whose encode is the frame again, and a frame past a bound, short or not
/// UTF-8 is refused as the printed read refuses it. Printed, each field is read
/// and written out of line (docs/adr/0173 decision 3).
#[test]
fn a_cold_codec_decodes_and_writes_back_its_frames() {
    const HARNESS: &str = r#"// Injected by a_cold_codec_decodes_and_writes_back_its_frames.
#[cfg(test)]
mod tests {
    use crate::codec_zenoh_msg_del::CodecZenohMsgDelIn;
    use crate::codec_zenoh_query::CodecZenohQueryIn;
    use crate::codec_zenoh_wireexpr::CodecZenohWireexpr;
    use ::sce_forge_runtime::codec::{CodecError, Heap, Maybe, SceCursor};

    // The delete and the query hold their bodies at a storage profile, and
    // have no name of a borrowed form.
    type CodecZenohMsgDel = CodecZenohMsgDelIn<Heap>;
    type CodecZenohQuery = CodecZenohQueryIn<Heap>;

    /// The bytes of an encode, whether it can refuse a value or not.
    trait Written {
        fn written(self) -> Vec<u8>;
    }

    impl Written for Vec<u8> {
        fn written(self) -> Vec<u8> {
            self
        }
    }

    impl<E: core::fmt::Debug> Written for Result<Vec<u8>, E> {
        fn written(self) -> Vec<u8> {
            self.expect("the value encodes")
        }
    }

    #[test]
    fn a_query_writes_its_frame_back() {
        let frames: [&[u8]; 5] = [&[0x03], &[0x23, 0x01], &[0x43, 0x02, 0xAA, 0xBB], &[0x63, 0x07, 0x00], &[0x83, 0x01]];
        for frame in frames {
            let query = CodecZenohQuery::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(query.encode_to_vec().written(), frame.to_vec(), "{frame:x?}");
        }
        let query = CodecZenohQuery::decode(&mut SceCursor::new(&[0x63, 0x07, 0x00])).expect("decode");
        assert_eq!(query.consolidation, Maybe::some(7));
        assert_eq!(query.parameters_len, Maybe::some(0));
        let short = CodecZenohQuery::decode(&mut SceCursor::new(&[0x43, 0x02, 0xAA])).map(|_| ());
        assert_eq!(short, Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_delete_writes_its_frame_back() {
        let frames: [&[u8]; 5] = [&[0x02], &[0x42], &[0x22, 0x05, 0x01, 0xAB], &[0x82, 0x01], &[0xA2, 0x05, 0x01, 0xAB, 0x81, 0x01]];
        for frame in frames {
            let delete = CodecZenohMsgDel::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(delete.encode_to_vec().written(), frame.to_vec(), "{frame:x?}");
        }
    }

    #[test]
    fn a_key_expression_reads_and_refuses_its_frames() {
        let plain = CodecZenohWireexpr::decode(&mut SceCursor::new(&[0x05]), 0).expect("decode");
        assert_eq!((plain.id, plain.suffix_len), (5, Maybe::none()));
        let suffixed =
            CodecZenohWireexpr::decode(&mut SceCursor::new(&[0x05, 0x02, b'a', b'b']), 1).expect("decode");
        assert_eq!((suffixed.id, suffixed.suffix_len), (5, Maybe::some(2)));
        // A suffix of 70000 bytes is past the bound of 65535.
        let long = CodecZenohWireexpr::decode(&mut SceCursor::new(&[0x05, 0xF0, 0xA2, 0x04]), 1).map(|_| ());
        assert_eq!(long, Err(CodecError::LengthOutOfRange));
        let broken = CodecZenohWireexpr::decode(&mut SceCursor::new(&[0x05, 0x01, 0xFF]), 1).map(|_| ());
        assert_eq!(broken, Err(CodecError::InvalidUtf8));
    }
}
"#;
    let case = &HOT_SETS[1];
    // Printed, the cold codecs read and write each field through the runtime's
    // field forms out of line (docs/adr/0173 decision 3).
    let mut printed = generate_hot_set_with(
        case,
        &[case.named],
        case.chains,
        sce_build::forge::body_reads::ColdCodecs::Printed,
    );
    for codec in [
        "codec_zenoh_msg_del",
        "codec_zenoh_query",
        "codec_zenoh_wireexpr",
    ] {
        assert!(
            printed.iter().any(|(file, code)| file.starts_with(codec)
                && code.contains("::sce_forge_runtime::cold::")),
            "{codec} printed with {} hot reads no field out of line",
            case.named
        );
    }
    printed.push(("cold_tables.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(printed, "cold_printed_rust", "test", RustcProfile::Alloc)
        .expect("a cold codec printed must decode, refuse and write back its frames");
}

/// A cold codec with a field a disjunction gates (`a || b`) reads and writes
/// its frames: each frame decodes to the value whose encode is the frame again
/// and decodes to it once more, a frame short of the field the disjunction
/// opens is refused, and a value that sets a flag of the disjunction and holds
/// its field absent is refused rather than written as a zero.
#[test]
fn a_cold_codec_gated_by_a_disjunction_writes_its_frames_back() {
    const DISJUNCTION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big"
       name="codec_cold_disjunction">
  <datamodel>
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="wants_a" bit="0"/>
      <sce:flag name="wants_b" bit="1"/>
    </sce:flags>
    <sce:field id="extra" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="flags.wants_a"/>
    <sce:field id="seq" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="flags.wants_a || flags.wants_b"/>
  </datamodel>
</scxml>
"#;
    const ROOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_root">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;
    const HARNESS: &str = r#"// Injected by a_cold_codec_gated_by_a_disjunction_*.
#[cfg(test)]
mod tests {
    use crate::codec_cold_disjunction::CodecColdDisjunction;
    use ::sce_forge_runtime::codec::{CodecError, Maybe, SceCursor};

    /// The bytes of an encode, whether it can refuse a value or not.
    trait Written {
        fn written(self) -> Vec<u8>;
    }

    impl Written for Vec<u8> {
        fn written(self) -> Vec<u8> {
            self
        }
    }

    impl<E: core::fmt::Debug> Written for Result<Vec<u8>, E> {
        fn written(self) -> Vec<u8> {
            self.expect("the value encodes")
        }
    }

    #[test]
    fn a_disjunction_writes_its_frame_back() {
        let frames: [&[u8]; 4] = [&[0x00], &[0x01, 0x07, 0x12, 0x34], &[0x02, 0x12, 0x34], &[0x03, 0x07, 0x12, 0x34]];
        for frame in frames {
            let read = CodecColdDisjunction::decode(&mut SceCursor::new(frame)).expect("decode");
            let written = read.encode_to_vec().written();
            assert_eq!(written, frame.to_vec(), "{frame:x?}");
            let again = CodecColdDisjunction::decode(&mut SceCursor::new(&written)).expect("decode again");
            assert_eq!(again, read, "{frame:x?}");
        }
        let b = CodecColdDisjunction::decode(&mut SceCursor::new(&[0x02, 0x12, 0x34])).expect("decode");
        assert_eq!((b.extra, b.seq), (Maybe::none(), Maybe::some(0x1234)));
        let none = CodecColdDisjunction::decode(&mut SceCursor::new(&[0x00])).expect("decode");
        assert_eq!((none.extra, none.seq), (Maybe::none(), Maybe::none()));
        let short = CodecColdDisjunction::decode(&mut SceCursor::new(&[0x02, 0x12])).map(|_| ());
        assert_eq!(short, Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_flag_of_the_disjunction_set_over_an_absent_field_is_refused() {
        let value = CodecColdDisjunction { flags: 0x02, ..CodecColdDisjunction::default() };
        assert!(value.encode_to_vec().is_err(), "{value:?}");
    }
}
"#;
    use sce_build::forge::body_reads::InlineDecode;
    let dir = std::env::temp_dir().join(format!("sce_cold_disjunction_rt_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the set");
    let names = ["codec_cold_root.scxml", "codec_cold_disjunction.scxml"];
    for (name, text) in names.iter().zip([ROOT, DISJUNCTION]) {
        std::fs::write(dir.join(name), text).expect("a document of the set");
    }
    let documents: Vec<String> = names
        .iter()
        .map(|name| dir.join(name).display().to_string())
        .collect();
    let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| false);
    let hot = sites
        .hot_codecs(["codec_cold_root"])
        .unwrap_or_else(|e| panic!("codec_cold_root is a codec of the set: {e}"));
    let mut opts = golden_options(sce_build::generator::Language::Rust);
    opts.inline_decode = InlineDecode::Codecs(hot);
    opts.body_reads = sites;
    let files =
        generate_files_for_codec_set_with(&dir, &names, sce_build::generator::Language::Rust, opts);
    let _ = std::fs::remove_dir_all(&dir);
    let mut files = files.unwrap_or_else(|e| panic!("the set generates: {e}"));
    files.push(("cold_disjunction.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "cold_disjunction_rust", "test", RustcProfile::Alloc)
        .expect("a cold codec gated by a disjunction must read, refuse and write back its frames");
}

/// A cold codec whose every form a table states is read and written through the
/// table of its value's layout (docs/adr/0180, D3), at the default profile and
/// at a deployment's: each frame decodes to the value whose encode is the frame
/// again, a ZInt its carrier's flag opens, a byte string a length counts, a
/// list of a codec of its own table a count counts, a text a length counts and
/// bytes to the frame's end each read where the printed body reads them, and a
/// frame short, past a bound or not UTF-8 is refused. A codec the build keeps
/// printed holds the record and reads it by the record's read. What the tables
/// ask of a profile is each codec's `{Codec}Stated`, declared beside its
/// storage traits, which ask nothing of it (docs/adr/0180, D2). The impls of
/// `{Codec}From<'f>` and `{Codec}Write` that read and write a value by its
/// table ask it, and no public signature does: a read asks `{Codec}From<'f>`
/// and a write `{Codec}Write` of either codec, as in a build with no table.
/// The deployment given the build's lists states itself to the tables, and the
/// set compiles with it.
#[test]
fn a_cold_codec_read_by_its_table_writes_its_frames_back_at_each_profile() {
    const ENTRY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_table_entry">
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="value" sce:type="uint16" sce:byte="1" sce:bit-size="16"/>
  </datamodel>
</scxml>
"#;
    const RECORD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_table_record">
  <sce:import src="codec_table_entry.scxml" kind="codec" as="codec_table_entry"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_id" bit="0"/>
    </sce:flags>
    <sce:field id="id" sce:type="uint32" sce:byte="1" sce:bit-size="vle"
               sce:present-if="header.has_id"/>
    <sce:field id="key_len" sce:type="uint16" sce:byte="2" sce:bit-size="vle"/>
    <sce:field id="key" sce:type="bytes" sce:byte="3" sce:bit-size="length-ref"
               sce:length-field="key_len" sce:max-size="8"/>
    <sce:field id="count" sce:type="uint8" sce:byte="4" sce:bit-size="8"/>
    <sce:repeat id="entries" type="codec_table_entry" sce:byte="5"
                count="count" max-count="4"/>
    <sce:field id="note_len" sce:type="uint16" sce:byte="6" sce:bit-size="vle"/>
    <sce:field id="note" sce:type="string" sce:byte="7" sce:bit-size="length-ref"
               sce:length-field="note_len" sce:max-size="16"/>
    <sce:field id="rest" sce:type="bytes" sce:byte="8" sce:bit-size="tail"
               sce:max-size="16"/>
  </datamodel>
</scxml>
"#;
    const HOLDER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_table_holder">
  <sce:import src="codec_table_record.scxml" kind="codec" as="codec_table_record"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="record" type="codec_table_record" sce:byte="1"/>
  </datamodel>
</scxml>
"#;
    const ROOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_table_root">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;
    const HARNESS: &str = r#"// Injected by a_cold_codec_read_by_its_table_writes_its_frames_back_at_each_profile.
#[cfg(test)]
mod tests {
    use crate::codec_table_holder::{CodecTableHolder, CodecTableHolderIn};
    use crate::codec_table_record::{CodecTableRecord, CodecTableRecordIn};
    use crate::narrow::Narrow;
    use ::sce_forge_runtime::codec::{CodecError, Maybe, SceCursor, SliceSink};

    /// The bytes of an encode, whether it can refuse a value or not.
    trait Written {
        fn written(self) -> Vec<u8>;
    }

    impl Written for Vec<u8> {
        fn written(self) -> Vec<u8> {
            self
        }
    }

    impl<E: core::fmt::Debug> Written for Result<Vec<u8>, E> {
        fn written(self) -> Vec<u8> {
            self.expect("the value encodes")
        }
    }

    const FRAMES: [&[u8]; 3] = [
        &[0x00, 0x00, 0x00, 0x00],
        &[0x01, 0x2A, 0x02, 0xAA, 0xBB, 0x01, 0x07, 0x12, 0x34, 0x02, b'h', b'i', 0xCC],
        &[0x00, 0x00, 0x02, 0x01, 0x00, 0x01, 0x02, 0x00, 0x02, 0x00],
    ];

    #[test]
    fn a_record_writes_its_frame_back_at_the_default_profile() {
        for frame in FRAMES {
            let read = CodecTableRecord::decode(&mut SceCursor::new(frame)).expect("decode");
            let written = read.encode_to_vec().written();
            assert_eq!(written, frame.to_vec(), "{frame:x?}");
            let again = CodecTableRecord::decode(&mut SceCursor::new(&written)).expect("decode again");
            assert_eq!(again, read, "{frame:x?}");
        }
    }

    #[test]
    fn a_record_writes_its_frame_back_at_a_deployment() {
        for frame in FRAMES {
            let held = CodecTableRecordIn::<Narrow>::decode(&mut SceCursor::new(frame)).expect("decode");
            let mut window = [0u8; 64];
            let mut sink = SliceSink::new(&mut window[..]);
            held.encode(&mut sink).expect("the frame fits the window");
            let written = sink.position();
            assert_eq!(&window[..written], frame, "{frame:x?}");
        }
        let frame: &[u8] = &[0x01, 0x2A, 0x02, 0xAA, 0xBB, 0x01, 0x07, 0x12, 0x34, 0x02, b'h', b'i', 0xCC];
        let held = CodecTableRecordIn::<Narrow>::decode(&mut SceCursor::new(frame)).expect("decode");
        assert_eq!((held.header, held.id, held.key_len, held.count), (0x01, Maybe::some(42), 2, 1));
        assert_eq!(&held.key[..], &[0xAA, 0xBB][..]);
        let entries = held.entries.as_slice();
        assert_eq!((entries.len(), entries[0].kind, entries[0].value), (1, 7, 0x1234));
        assert_eq!((held.note_len, held.note.as_str()), (2, "hi"));
        assert_eq!(&held.rest[..], &[0xCC][..]);
    }

    #[test]
    fn a_printed_holder_reads_and_writes_the_record_by_its_table() {
        for frame in FRAMES {
            let mut framed = vec![0x05];
            framed.extend_from_slice(frame);
            let read = CodecTableHolder::decode(&mut SceCursor::new(&framed)).expect("decode");
            let record = CodecTableRecord::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!((read.tag, &read.record), (0x05, &record), "{framed:x?}");
            assert_eq!(read.encode_to_vec().written(), framed, "{framed:x?}");
            let held = CodecTableHolderIn::<Narrow>::decode(&mut SceCursor::new(&framed)).expect("decode");
            let mut window = [0u8; 64];
            let mut sink = SliceSink::new(&mut window[..]);
            held.encode(&mut sink).expect("the frame fits the window");
            let written = sink.position();
            assert_eq!(&window[..written], &framed[..], "{framed:x?}");
        }
    }

    #[test]
    fn a_record_short_past_a_bound_or_not_utf8_is_refused() {
        let short = CodecTableRecord::decode(&mut SceCursor::new(&[0x01])).map(|_| ());
        assert_eq!(short, Err(CodecError::NeedMoreBytes));
        let short = CodecTableRecord::decode(&mut SceCursor::new(&[0x00, 0x00, 0x01, 0x07])).map(|_| ());
        assert_eq!(short, Err(CodecError::NeedMoreBytes));
        let long_key = [0x00, 0x09, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x00];
        assert!(CodecTableRecord::decode(&mut SceCursor::new(&long_key)).is_err());
        let many = [0x00, 0x00, 0x05, 1, 0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5];
        assert!(CodecTableRecord::decode(&mut SceCursor::new(&many)).is_err());
        let not_text = [0x00, 0x00, 0x00, 0x01, 0xFF];
        assert!(CodecTableRecord::decode(&mut SceCursor::new(&not_text)).is_err());
    }
}
"#;
    use sce_build::forge::body_reads::InlineDecode;
    let dir = std::env::temp_dir().join(format!("sce_cold_table_rt_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the set");
    let names = [
        "codec_table_root.scxml",
        "codec_table_entry.scxml",
        "codec_table_record.scxml",
        "codec_table_holder.scxml",
    ];
    for (name, text) in names.iter().zip([ROOT, ENTRY, RECORD, HOLDER]) {
        std::fs::write(dir.join(name), text).expect("a document of the set");
    }
    let documents: Vec<String> = names
        .iter()
        .map(|name| dir.join(name).display().to_string())
        .collect();
    let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| false);
    let hot = sites
        .build_lists(["codec_table_root"], ["codec_table_holder"])
        .unwrap_or_else(|e| panic!("the build's lists name codecs of the set: {e}"));
    let mut opts = golden_options(sce_build::generator::Language::Rust);
    opts.inline_decode = InlineDecode::Codecs(hot);
    opts.body_reads = sites;
    let files = generate_files_for_codec_set_with(
        &dir,
        &names,
        sce_build::generator::Language::Rust,
        opts.clone(),
    );
    let paths: Vec<std::path::PathBuf> = names.iter().map(|name| dir.join(name)).collect();
    let refs: Vec<&std::path::Path> = paths.iter().map(|p| p.as_path()).collect();
    let deployment = sce_build::forge::deployment::RustDeployment {
        name: "Narrow".to_string(),
        source: "deploy.yaml".to_string(),
        ..Default::default()
    };
    let stated = sce_build::compile_rust_deployment(&refs, &deployment, &opts);
    // The same set with the record kept printed: the holder, cold, holds a codec
    // no table states in this build, which is the build's choice and not the
    // holder's shape, so the holder is printed and its unit says nothing of why.
    let record_printed = opts
        .body_reads
        .build_lists(["codec_table_root"], ["codec_table_record"])
        .unwrap_or_else(|e| panic!("the build's lists name codecs of the set: {e}"));
    let mut printed_opts = opts.clone();
    printed_opts.inline_decode = InlineDecode::Codecs(record_printed);
    let printed_files = generate_files_for_codec_set_with(
        &dir,
        &names,
        sce_build::generator::Language::Rust,
        printed_opts,
    );
    let _ = std::fs::remove_dir_all(&dir);
    let printed_files = printed_files.unwrap_or_else(|e| panic!("the set generates: {e}"));
    let printed_holder = printed_files
        .iter()
        .find(|(file, _)| file.starts_with("codec_table_holder"))
        .map(|(_, code)| code.as_str())
        .expect("the set writes the holder");
    assert!(
        !printed_holder.contains("TableType for CodecTableHolderIn")
            && !printed_holder.contains("is not a table of its value's layout"),
        "the holder of a record its build keeps printed is a table, or says the build's choice is its own"
    );
    let mut files = files.unwrap_or_else(|e| panic!("the set generates: {e}"));
    let stated = stated.unwrap_or_else(|e| panic!("the deployment generates: {e:?}"));
    for (codec, laid_out, read) in [
        (
            "codec_table_entry",
            "TableType for CodecTableEntry",
            "::sce_forge_runtime::table::read_in_place(cursor, _out)",
        ),
        (
            "codec_table_record",
            "TableType for CodecTableRecordIn<S>",
            "<S as CodecTableRecordFrom<'f>>::read_into_by_form(cursor, _out)",
        ),
    ] {
        assert!(
            files.iter().any(|(file, code)| file.starts_with(codec)
                && code.contains(laid_out)
                && code.contains(read)),
            "{codec} is not read by the table of its value's layout"
        );
    }
    // Each place a table states is checked by a call that names its type as a
    // parameter, and not by a binding of a function type around it, which a
    // deep place makes too complex a type to name (`clippy::type_complexity`).
    for (file, code) in &files {
        if code.contains("::sce_forge_runtime::table::TableType for") {
            assert!(
                code.contains("::sce_forge_runtime::table::place_is::<Self, ")
                    && !code.contains("let _: fn(&Self) -> &"),
                "{file} checks a place of its table by a binding of a function type"
            );
        }
    }
    let code_of = |codec: &str| -> &str {
        files
            .iter()
            .find(|(file, _)| file.starts_with(codec))
            .map(|(_, code)| code.as_str())
            .unwrap_or_else(|| panic!("the set writes {codec}"))
    };
    let record = code_of("codec_table_record");
    let holder = code_of("codec_table_holder");
    for (codec, code) in [("CodecTableRecord", record), ("CodecTableHolder", holder)] {
        let storage = code
            .lines()
            .find(|line| line.starts_with(&format!("pub trait {codec}Storage:")))
            .unwrap_or_else(|| panic!("{codec} declares its storage trait"));
        assert!(
            !storage.contains("StatedProfile"),
            "{codec}'s storage trait asks what only a table asks: {storage}"
        );
        assert!(
            code.contains(&format!("pub trait {codec}Stated: {codec}Storage + ::sce_forge_runtime::table::StatedProfile")),
            "{codec} does not declare what its table asks of a profile"
        );
        assert!(
            code.contains(&format!(" where S: {codec}From<'f> {{")),
            "a read of {codec} asks the profile more than {codec}From"
        );
        assert!(
            code.contains(&format!(" where S: {codec}Write {{")),
            "a write of {codec} asks the profile more than {codec}Write"
        );
        assert!(
            !code.contains(&format!("{codec}From<'f> + {codec}Stated {{"))
                && !code.contains(&format!("{codec}Write, S: {codec}Stated")),
            "a public read or write of {codec} asks what only a table asks"
        );
        assert!(
            !code.contains("is not a table of its value's layout"),
            "{codec}, which a table states, says why it is not one"
        );
    }
    fn impl_of<'c>(code: &'c str, head: &str, tail: &str) -> &'c str {
        code.lines()
            .find(|line| line.starts_with(head) && line.ends_with(tail))
            .unwrap_or_else(|| panic!("no impl {head} .. {tail}"))
    }
    let record_from = impl_of(record, "impl<'f, S: ", "> CodecTableRecordFrom<'f> for S {");
    assert!(
        record_from.ends_with(
            " + CodecTableRecordStated + ::sce_forge_runtime::table::LendsFor<'f>> CodecTableRecordFrom<'f> for S {"
        ),
        "the record's read by its table does not ask what the table asks: {record_from}"
    );
    let holder_from = impl_of(holder, "impl<'f, S: ", "> CodecTableHolderFrom<'f> for S {");
    assert!(
        !holder_from.contains("Stated") && !holder_from.contains("LendsFor"),
        "the printed holder's read asks what only a table asks: {holder_from}"
    );
    assert_eq!(
        impl_of(record, "impl<S: ", "> CodecTableRecordWrite for S {"),
        "impl<S: CodecTableRecordStorage + CodecTableRecordStated> CodecTableRecordWrite for S {",
        "the record's write through its table does not ask what the table asks"
    );
    assert_eq!(
        impl_of(holder, "impl<S: ", "> CodecTableHolderWrite for S {"),
        "impl<S: CodecTableHolderStorage + super::codec_table_record::CodecTableRecordWrite> CodecTableHolderWrite for S {",
        "the printed holder's write asks what only a table asks, or not the write of \
         the record it holds, the same trait in every build (docs/adr/0180, D5)"
    );
    let holder_stated = holder
        .lines()
        .find(|line| line.starts_with("pub trait CodecTableHolderStated:"))
        .expect("the holder declares what a table asks of a profile");
    assert!(
        holder_stated.contains("::CodecTableRecordStated"),
        "the holder's stated trait does not ask what the record's asks: {holder_stated}"
    );
    assert!(
        !holder.contains("TableType for CodecTableHolderIn")
            && !holder.contains("CodecTableHolderWrite>::write_by_form(self"),
        "the holder the build keeps printed is written through a table"
    );
    assert!(
        stated.files.iter().any(|(_, code)| code
            .contains("unsafe impl ::sce_forge_runtime::table::StatedProfile for Narrow")),
        "the deployment does not state itself to the set's tables"
    );
    files.extend(stated.files);
    files.push(("cold_table.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "cold_table_rust", "test", RustcProfile::Alloc)
        .expect("a cold codec read by its table must read, refuse and write back its frames");
}

/// A cold codec with a variant is written by the entry of the arm its value
/// holds (docs/adr/0171): each frame
/// decodes to the value whose encode is the frame again, a tag no arm names is
/// the default's, a short frame is refused, and the entry of an arm writes the
/// frame of a value that holds it.
#[test]
fn a_cold_variant_decodes_and_writes_back_its_frames() {
    const ARM_NUMBER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_arm_number">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;
    const ARM_PAIR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_arm_pair">
  <datamodel>
    <sce:field id="first" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="second" sce:type="uint16" sce:byte="1" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;
    const VARIANT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_variant">
  <sce:import src="codec_cold_arm_number.scxml" kind="codec" as="codec_cold_arm_number"/>
  <sce:import src="codec_cold_arm_pair.scxml" kind="codec" as="codec_cold_arm_pair"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="4"/>
    </sce:flags>
    <sce:field id="id" sce:type="uint16" sce:byte="1" sce:bit-size="vle"/>
    <sce:variant tag="header.kind">
      <sce:arm value="0x02" type="codec_cold_arm_pair"/>
      <sce:arm value="0x01" type="codec_cold_arm_number" default="true"/>
      <sce:default type="codec_cold_arm_number"/>
    </sce:variant>
  </datamodel>
</scxml>
"#;
    const ROOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_cold_root">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;
    const HARNESS: &str = r#"// Injected by a_cold_variant_decodes_and_writes_back_its_frames.
#[cfg(test)]
mod tests {
    use crate::codec_cold_arm_number::CodecColdArmNumber;
    use crate::codec_cold_arm_pair::{CodecColdArmPair, CodecColdArmPairParts};
    use crate::codec_cold_variant::{
        CodecColdVariant, CodecColdVariantEnvelopeParts, CodecColdVariantVariant, CodecColdVariantWire,
    };
    use ::sce_forge_runtime::codec::{CodecError, SceCursor, VecSink};

    /// The bytes of an encode, whether it can refuse a value or not.
    trait Written {
        fn written(self) -> Vec<u8>;
    }

    impl Written for Vec<u8> {
        fn written(self) -> Vec<u8> {
            self
        }
    }

    impl<E: core::fmt::Debug> Written for Result<Vec<u8>, E> {
        fn written(self) -> Vec<u8> {
            self.expect("the value encodes")
        }
    }

    #[test]
    fn a_variant_writes_its_frame_back() {
        let frames: [&[u8]; 4] = [&[0x01, 0x05, 0x2A], &[0x52, 0x07, 0x09, 0xAC, 0x02], &[0x0F, 0x01, 0x03], &[0xF1, 0x00, 0x00]];
        for frame in frames {
            let read = CodecColdVariant::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(read.encode_to_vec().written(), frame.to_vec(), "{frame:x?}");
        }
        let pair = CodecColdVariant::decode(&mut SceCursor::new(&[0x52, 0x07, 0x09, 0xAC, 0x02])).expect("decode");
        assert_eq!((pair.header, pair.id), (0x52, 7));
        assert_eq!(pair.body, CodecColdVariantVariant::CodecColdArmPair(CodecColdArmPair { first: 9, second: 300 }));
        let other = CodecColdVariant::decode(&mut SceCursor::new(&[0x0F, 0x01, 0x03])).expect("decode");
        assert!(
            matches!(other.body, CodecColdVariantVariant::Default { tag, body: CodecColdArmNumber { value: 3 } } if tag.get() == 15),
            "{other:?}"
        );
        let short = CodecColdVariant::decode(&mut SceCursor::new(&[0x02, 0x07, 0x09])).map(|_| ());
        assert_eq!(short, Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn an_arms_entry_writes_the_frame_of_a_value_that_holds_the_arm() {
        let frame: &[u8] = &[0x52, 0x07, 0x09, 0xAC, 0x02];
        let value = CodecColdVariant::decode(&mut SceCursor::new(frame)).expect("decode");
        // The sender fills the parts of the fields beside the arm and of the
        // arm's body (docs/adr/0180, D5).
        let envelope = CodecColdVariantEnvelopeParts { header: value.header, id: value.id };
        let pair = CodecColdArmPairParts { first: 9, second: 300 };
        let mut bytes = Vec::new();
        let Ok(()) = CodecColdVariantWire::encode_codec_cold_arm_pair(&envelope, &pair, &mut VecSink::new(&mut bytes));
        assert_eq!(bytes, frame.to_vec());
    }
}
"#;
    use sce_build::forge::body_reads::InlineDecode;
    let dir = std::env::temp_dir().join(format!("sce_cold_variant_rt_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the set");
    let names = [
        "codec_cold_root.scxml",
        "codec_cold_arm_number.scxml",
        "codec_cold_arm_pair.scxml",
        "codec_cold_variant.scxml",
    ];
    for (name, text) in names.iter().zip([ROOT, ARM_NUMBER, ARM_PAIR, VARIANT]) {
        std::fs::write(dir.join(name), text).expect("a document of the set");
    }
    let documents: Vec<String> = names
        .iter()
        .map(|name| dir.join(name).display().to_string())
        .collect();
    let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| false);
    let hot = sites
        .hot_codecs(["codec_cold_root"])
        .unwrap_or_else(|e| panic!("codec_cold_root is a codec of the set: {e}"));
    let mut opts = golden_options(sce_build::generator::Language::Rust);
    opts.inline_decode = InlineDecode::Codecs(hot);
    opts.body_reads = sites;
    let files =
        generate_files_for_codec_set_with(&dir, &names, sce_build::generator::Language::Rust, opts);
    let _ = std::fs::remove_dir_all(&dir);
    let mut files = files.unwrap_or_else(|e| panic!("the set generates: {e}"));
    files.push(("cold_variant.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "cold_variant_rust", "test", RustcProfile::Alloc)
        .expect("a cold variant must read, refuse and write back its frames");
}

/// A codec of a byte field after the length the encode derives, which a sender
/// may lend as a run it walks (docs/adr/0204).
const WALKED_RUN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_walked_run">
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload_len" sce:type="uint64" sce:byte="1" sce:bit-size="vle"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="64"/>
  </datamodel>
</scxml>
"#;

/// The codec a build names hot beside [`WALKED_RUN`], so that one off its hot
/// path is printed cold or a table.
const WALKED_ROOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_walked_root">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
  </datamodel>
</scxml>
"#;

/// A byte field written from a run its sender walks, a chain of chunks, writes
/// the frame the same chunks laid out write, the length prefix the encode
/// derives from the run included, and a walk of no chunk writes the empty
/// field (docs/adr/0204). It holds in each form a build gives the codec:
/// printed where nothing is named hot, which writes the run by its own write;
/// printed off a hot path, which writes it by the one cold write of a run out
/// of line; and a table of its parts' layout, which the runtime's one
/// interpreter writes (docs/adr/0180, D1 and D5).
#[test]
fn a_byte_field_written_from_a_walked_run_writes_the_frame_of_its_chunks_laid_out() {
    const HARNESS: &str = r#"// Injected by a_byte_field_written_from_a_walked_run_writes_the_frame_of_its_chunks_laid_out.
#[cfg(test)]
mod tests {
    use crate::codec_walked_run::{CodecWalkedRunParts, CodecWalkedRunWire};
    use ::sce_forge_runtime::codec::{Bounded, FrameBytes, FrameRun, OnBytes, RunWalk, VecSink};

    /// A payload its sender lends by walking its chunks, as it walks the links
    /// of a chain of chunks.
    struct Chunks<'s>(&'s [&'s [u8]]);

    impl RunWalk for Chunks<'_> {
        fn len(&self) -> usize {
            self.0.iter().map(|chunk| chunk.len()).sum()
        }

        fn each(&self, mut f: OnBytes<'_>) {
            for chunk in self.0 {
                f.call(chunk);
            }
        }
    }

    /// The bytes the parts `parts` encode to.
    fn encoded(parts: &CodecWalkedRunParts<'_>) -> Vec<u8> {
        let mut bytes = Vec::new();
        parts
            .encode(&mut VecSink::new(&mut bytes))
            .expect("the parts are written");
        bytes
    }

    #[test]
    fn a_walked_payload_writes_the_frame_of_its_chunks_laid_out() {
        let chunks: [&[u8]; 4] = [b"wal", b"", b"ked ", b"run"];
        let walk = Chunks(&chunks);
        let walked = CodecWalkedRunParts {
            tag: 7,
            payload: Bounded::new(FrameRun::walked(&walk)).expect("ten bytes lie inside 64"),
        };
        let pieces = chunks.map(FrameBytes::new);
        let laid = CodecWalkedRunParts {
            tag: 7,
            payload: Bounded::new(FrameRun::new(&pieces)).expect("ten bytes lie inside 64"),
        };
        let by_walk = encoded(&walked);
        // The tag, the length the encode derives from the run, then its bytes.
        assert_eq!(by_walk, b"\x07\x0awalked run".to_vec());
        assert_eq!(by_walk, encoded(&laid), "a walked run is written otherwise than laid out");
        assert_eq!(CodecWalkedRunWire::measure(&walked).len(), by_walk.len());
        assert!(walked.payload.same_bytes(&laid.payload));
        // A walk of no chunk is the empty payload.
        let no_chunk: [&[u8]; 0] = [];
        let none = Chunks(&no_chunk);
        let empty = CodecWalkedRunParts {
            tag: 7,
            payload: Bounded::new(FrameRun::walked(&none)).expect("no byte lies inside 64"),
        };
        assert_eq!(encoded(&empty), vec![0x07, 0x00]);
    }
}
"#;
    use sce_build::forge::body_reads::{ColdCodecs, InlineDecode};
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let names = ["codec_walked_root.scxml", "codec_walked_run.scxml"];
    for (name, text) in names.iter().zip([WALKED_ROOT, WALKED_RUN]) {
        std::fs::write(dir.path().join(name), text).expect("a document of the set");
    }
    let documents: Vec<String> = names
        .iter()
        .map(|name| dir.path().join(name).display().to_string())
        .collect();
    for (build, cold) in [
        ("printed", None),
        ("cold", Some(ColdCodecs::Printed)),
        ("table", Some(ColdCodecs::Tables)),
    ] {
        let mut opts = golden_options(Language::Rust);
        if let Some(cold) = cold {
            let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| false);
            let hot = sites
                .hot_codecs(["codec_walked_root"])
                .unwrap_or_else(|e| panic!("codec_walked_root is a codec of the set: {e}"));
            opts.inline_decode = InlineDecode::Codecs(hot);
            opts.body_reads = sites;
            opts.cold_codecs = cold;
        }
        let mut files = generate_files_for_codec_set_with(dir.path(), &names, Language::Rust, opts)
            .unwrap_or_else(|e| panic!("the set generates ({build}): {e}"));
        let run = files
            .iter()
            .filter(|(file, _)| file.starts_with("codec_walked_run"))
            .map(|(_, code)| code.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let by_cold_write = run.contains("::sce_forge_runtime::cold::put_run(w, ");
        let by_table = run.contains("TableType for CodecWalkedRunParts");
        assert_eq!(
            (by_cold_write, by_table),
            (build == "cold", build == "table"),
            "the walked run's codec is not in the form the {build} build gives it:\n{run}"
        );
        files.push(("walked_run.rs".to_string(), HARNESS.to_string()));
        rustc_run_generated_set(
            files,
            &format!("walked_run_{build}"),
            "test",
            RustcProfile::Alloc,
        )
        .unwrap_or_else(|e| {
            panic!("a byte field written from a walked run writes its chunks ({build}): {e}")
        });
    }
}

/// The session and declaration bodies of the request family's protocol, read
/// once per session or declaration, read and write their frames off the hot
/// path (docs/adr/0173 decision 2): each frame decodes, handed the
/// inputs its parent hands, to the value whose encode is the frame again, the
/// inputs the value says written as it says them, the init's `zid` counted by
/// its nibble plus one and the fields its input `S` decides held as one group,
/// and the interest's flag `N` the input its key expression says, or the bit
/// the value presents where it holds no key expression.
#[test]
fn the_session_and_declaration_bodies_write_their_frames_back() {
    const BODIES: [&str; 11] = [
        "codec_zenoh_undecl_kexpr.scxml",
        "codec_zenoh_wireexpr.scxml",
        "codec_zenoh_init_body.scxml",
        "codec_zenoh_open_body.scxml",
        "codec_zenoh_interest_body.scxml",
        "codec_zenoh_decl_kexpr.scxml",
        "codec_zenoh_decl_subscriber.scxml",
        "codec_zenoh_decl_token.scxml",
        "codec_zenoh_decl_queryable.scxml",
        "codec_zenoh_decl_ext_keyexpr_inner.scxml",
        "codec_zenoh_decl_ext_keyexpr.scxml",
    ];
    const HARNESS: &str = r#"// Injected by the_session_and_declaration_bodies_write_their_frames_back.
#[cfg(test)]
mod tests {
    use crate::codec_zenoh_decl_kexpr::CodecZenohDeclKexprIn;
    use crate::codec_zenoh_decl_queryable::CodecZenohDeclQueryableIn;
    use crate::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberIn;
    use crate::codec_zenoh_decl_token::CodecZenohDeclTokenIn;
    use crate::codec_zenoh_init_body::CodecZenohInitBodyIn;
    use crate::codec_zenoh_interest_body::CodecZenohInterestBodyIn;
    use crate::codec_zenoh_open_body::CodecZenohOpenBodyIn;
    use ::sce_forge_runtime::codec::{CodecError, Heap, SceCursor};

    type Init = CodecZenohInitBodyIn<Heap>;
    type Open = CodecZenohOpenBodyIn<Heap>;
    type Interest = CodecZenohInterestBodyIn<Heap>;
    type DeclKexpr = CodecZenohDeclKexprIn<Heap>;
    type DeclSubscriber = CodecZenohDeclSubscriberIn<Heap>;
    type DeclToken = CodecZenohDeclTokenIn<Heap>;
    type DeclQueryable = CodecZenohDeclQueryableIn<Heap>;

    #[test]
    fn an_init_body_writes_its_frame_back() {
        // S and A set: the version, the cbyte (zid of three bytes), the zid,
        // the sizes S decides, and the cookie A decides.
        let both: &[u8] = &[0x05, 0x21, 0x01, 0x02, 0x03, 0x33, 0xFE, 0xCA, 0x04, 0xBA, 0xBE, 0x11, 0x22];
        let init = Init::decode(&mut SceCursor::new(both), 1, 1).expect("decode");
        assert!(init.s.is_some_and(|s| s.sn_res == 0x33 && s.batch_size == 0xCAFE), "{init:?}");
        assert_eq!(init.encode_to_vec(), both.to_vec());
        // Neither: the group and the cookie are absent.
        let neither: &[u8] = &[0x05, 0x21, 0x01, 0x02, 0x03];
        let init = Init::decode(&mut SceCursor::new(neither), 0, 0).expect("decode");
        assert!(init.s.is_none() && init.cookie.is_none(), "{init:?}");
        assert_eq!(init.encode_to_vec(), neither.to_vec());
        // A zid of one byte, the nibble zero.
        let one: &[u8] = &[0x05, 0x01, 0x09];
        let init = Init::decode(&mut SceCursor::new(one), 0, 0).expect("decode");
        assert_eq!(init.encode_to_vec(), one.to_vec());
        let short = Init::decode(&mut SceCursor::new(&[0x05, 0x21, 0x01]), 0, 0).map(|_| ());
        assert_eq!(short, Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn an_open_body_writes_its_frame_back() {
        let cookie: &[u8] = &[0x0A, 0x01, 0x02, 0xAA, 0xBB];
        let open = Open::decode(&mut SceCursor::new(cookie), 0).expect("decode");
        assert_eq!(open.encode_to_vec(), cookie.to_vec());
        let none: &[u8] = &[0x0A, 0x01];
        let open = Open::decode(&mut SceCursor::new(none), 1).expect("decode");
        assert!(open.cookie.is_none(), "{open:?}");
        assert_eq!(open.encode_to_vec(), none.to_vec());
    }

    #[test]
    fn an_interest_body_writes_the_input_its_key_expression_says() {
        for frame in [
            &[0x01u8][..],
            &[0x10, 0x05],
            &[0x30, 0x05, 0x02, b'a', b'b'],
            // N set where no key expression is: the bit the value presents.
            &[0x21],
        ] {
            let interest = Interest::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(interest.encode_to_vec(), frame.to_vec(), "{frame:x?}");
        }
    }

    #[test]
    fn a_declaration_body_writes_the_input_its_key_expression_says() {
        let plain: &[u8] = &[0x07, 0x05];
        let suffixed: &[u8] = &[0x07, 0x05, 0x01, b'x'];
        let kexpr = DeclKexpr::decode(&mut SceCursor::new(plain), 0).expect("decode");
        assert_eq!(kexpr.encode_to_vec(), plain.to_vec());
        let kexpr = DeclKexpr::decode(&mut SceCursor::new(suffixed), 1).expect("decode");
        assert_eq!(kexpr.encode_to_vec(), suffixed.to_vec());
        let subscriber = DeclSubscriber::decode(&mut SceCursor::new(suffixed), 1).expect("decode");
        assert_eq!(subscriber.encode_to_vec(), suffixed.to_vec());
        let token = DeclToken::decode(&mut SceCursor::new(plain), 0).expect("decode");
        assert_eq!(token.encode_to_vec(), plain.to_vec());
        // Z set: the extension's type and value, held as one group.
        let extended: &[u8] = &[0x03, 0x05, 0x02, 0x07];
        let queryable = DeclQueryable::decode(&mut SceCursor::new(extended), 0, 1).expect("decode");
        assert_eq!(queryable.encode_to_vec(), extended.to_vec());
        let bare: &[u8] = &[0x03, 0x05];
        let queryable = DeclQueryable::decode(&mut SceCursor::new(bare), 0, 0).expect("decode");
        assert_eq!(queryable.encode_to_vec(), bare.to_vec());
    }
}
"#;
    use sce_build::forge::body_reads::InlineDecode;
    let documents: Vec<String> = BODIES
        .iter()
        .map(|name| resource_dir().join(name).display().to_string())
        .collect();
    let sites = sce_build::forge::body_reads::of_documents(&documents, &[], |_| false);
    let hot = sites
        .hot_codecs(["codec_zenoh_undecl_kexpr"])
        .unwrap_or_else(|e| panic!("codec_zenoh_undecl_kexpr is a codec of the set: {e}"));
    let mut opts = golden_options(sce_build::generator::Language::Rust);
    opts.inline_decode = InlineDecode::Codecs(hot);
    opts.body_reads = sites;
    let mut files = generate_files_for_codec_set_with(
        &resource_dir(),
        &BODIES,
        sce_build::generator::Language::Rust,
        opts,
    )
    .unwrap_or_else(|e| panic!("the set generates: {e}"));
    files.push(("session_bodies.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "session_bodies_rust", "test", RustcProfile::Alloc)
        .expect("the session and declaration bodies must read and write back their frames");
}

/// The declarations of the public face of a generated module, in order: each
/// line that declares a `pub` struct, enum, union, trait or type alias, or a
/// `pub` field, as written. An item visible to the modules of the set alone
/// (`pub(super)`) is no part of it, and neither is the sealed trait of a table
/// codec's own forms, hidden as it is ([`declares_a_sealed_form`]).
fn public_declarations(code: &str) -> Vec<&str> {
    const ITEMS: [&str; 5] = [
        "pub struct ",
        "pub enum ",
        "pub union ",
        "pub trait ",
        "pub type ",
    ];
    code.lines()
        .map(str::trim)
        .filter(|line| {
            (ITEMS.iter().any(|item| line.starts_with(item)) && !declares_a_sealed_form(line))
                || declares_a_pub_field(line)
        })
        .collect()
}

/// Whether `line`, trimmed, declares `{Codec}Form` or `{Codec}EnvelopeForm`
/// of a codec read by its table: a hidden trait only the codec's own forms
/// implement. A printed codec has none, its source being the trait every form
/// is written through (docs/adr/0171, amendment of 2026-12-17).
fn declares_a_sealed_form(line: &str) -> bool {
    line.strip_prefix("pub trait ")
        .and_then(|rest| rest.split_once(": "))
        .is_some_and(|(name, supertrait)| {
            name.ends_with("Form")
                && (supertrait == "::sce_forge_runtime::__private::Form {"
                    || supertrait.ends_with("EnvelopeForm {"))
        })
}

/// The layout of the types of a generated module, in order: each `#[repr(..)]`
/// it writes and each arm of an enum written with its discriminant
/// (`Name(Body) = 0,`), as written. A type's layout is part of its public face
/// (docs/adr/0180, D2), so naming a codec hot changes none of them.
fn layout_declarations(code: &str) -> Vec<&str> {
    code.lines()
        .map(str::trim)
        .filter(|line| line.starts_with("#[repr(") || states_a_discriminant(line))
        .collect()
}

/// Whether `line`, trimmed, is an arm of an enum written with its
/// discriminant: `Name(Body) = 0,` or the close of a struct arm, `} = 2,`.
fn states_a_discriminant(line: &str) -> bool {
    line.strip_suffix(',')
        .and_then(|arm| arm.rsplit_once(" = "))
        .is_some_and(|(arm, discriminant)| {
            !discriminant.is_empty()
                && discriminant.chars().all(|c| c.is_ascii_digit())
                && (arm == "}" || arm.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        })
}

/// Whether `line`, trimmed, declares a `pub` field: `pub name: Type,`.
fn declares_a_pub_field(line: &str) -> bool {
    line.strip_prefix("pub ")
        .and_then(|rest| rest.split_once(':'))
        .is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
        })
}

/// Whether a read is on the build's hot path says where the read is held in
/// place, never what a type is (docs/adr/0140): each set generated with a codec
/// named hot declares, file by file and in the same order, every `pub` struct,
/// enum, union, trait, type alias and field the set generated with none named
/// declares, in the same text, and lays each out alike: the same `#[repr(..)]`
/// and the same discriminants of a variant's enum (docs/adr/0180, D2). What an
/// accessor of `{Codec}Source` returns is the one thing that follows the form
/// the build gives the codec: a source of whatever type holds the value where
/// the codec is printed, the type its parts hold where a table reads it
/// (docs/adr/0171, amendment of 2026-12-17). A list
/// of a hot view names its entry's one walk as the same list of a cold view
/// does, and the walks and the chain rules held in place a hot body's form
/// held in place reads by are visible to the modules of the set alone, or to
/// their own module.
#[test]
fn a_set_with_hot_codecs_declares_the_public_types_of_the_set_with_none() {
    // A set without lists (the key expression's) still compares its types; the
    // floor is that some set with views declares a list, so a walk is compared,
    // and that some set lays out a variant's enum, so a layout is compared.
    let mut lists_compared = false;
    let mut variants_compared = false;
    for case in &HOT_SETS {
        let named = case.named;
        let cold = generate_hot_set(case, &[], &[]);
        let hot = generate_hot_set(case, &[named], case.chains);
        assert_eq!(
            cold.iter().map(|(file, _)| file).collect::<Vec<_>>(),
            hot.iter().map(|(file, _)| file).collect::<Vec<_>>(),
            "the set of {named} writes other files with it named hot"
        );
        assert_ne!(cold, hot, "naming {named} hot changed nothing in its set");
        if case.views {
            lists_compared |= hot.iter().any(|(_, code)| {
                public_declarations(code)
                    .iter()
                    .any(|declaration| declaration.contains("ListView<"))
            });
        }
        variants_compared |= cold
            .iter()
            .any(|(_, code)| layout_declarations(code).contains(&"#[repr(C, u8)]"));
        for ((file, plain), (_, held)) in cold.iter().zip(&hot) {
            assert_eq!(
                public_declarations(plain),
                public_declarations(held),
                "{file}: a public type or field differs with {named} named hot"
            );
            assert_eq!(
                layout_declarations(plain),
                layout_declarations(held),
                "{file}: the layout of a type differs with {named} named hot"
            );
        }
    }
    assert!(
        lists_compared,
        "no set with views declares a list, so no walk was compared"
    );
    assert!(
        variants_compared,
        "no set lays out a variant's enum where it names no codec hot, so no layout was compared"
    );
}

/// A consumer names a list of a view by its entry's one walk whatever codecs the
/// build names hot (docs/adr/0140): compiled against the request family with the
/// put named hot, a crate that names the put's extensions
/// `ListView<'a, CodecZenohExtEntryWalk, 0>`, holds the cold delete's extensions
/// where the hot put holds its own, and walks either by the one walk.
#[test]
fn a_consumer_names_a_hot_views_list_by_its_entrys_one_walk() {
    const CONSUMER: &str = r#"
use crate::codec_zenoh_ext_entry::CodecZenohExtEntryWalk;
use crate::codec_zenoh_msg_del::CodecZenohMsgDelView;
use crate::codec_zenoh_msg_put::CodecZenohMsgPutView;
use sce_forge_runtime::codec::{Bounded, ListView};

/// The extensions of a message, as a consumer names their type.
pub type Extensions<'a> = Bounded<ListView<'a, CodecZenohExtEntryWalk, 0>, { usize::MAX }, 1>;

/// The extensions of the hot put, by the type the consumer names.
pub fn put_extensions<'v, 'a>(put: &'v CodecZenohMsgPutView<'a>) -> Option<&'v Extensions<'a>> {
    put.extensions.as_option()
}

/// The put holding the extensions the cold delete holds.
pub fn put_with_extensions_of<'a>(
    mut put: CodecZenohMsgPutView<'a>,
    del: &CodecZenohMsgDelView<'a>,
) -> CodecZenohMsgPutView<'a> {
    put.extensions = del.extensions.clone();
    put
}

/// How many entries a list of extensions holds, walked by the entry's one walk.
pub fn count(list: &ListView<'_, CodecZenohExtEntryWalk, 0>) -> usize {
    list.iter().count()
}

/// How many extensions the hot put and the cold delete hold together.
pub fn extensions_of_both(put: &CodecZenohMsgPutView<'_>, del: &CodecZenohMsgDelView<'_>) -> usize {
    let put = put.extensions.as_option().map_or(0, |list| count(list));
    let del = del.extensions.as_option().map_or(0, |list| count(list));
    put + del
}
"#;
    let case = &HOT_SETS[1];
    assert_eq!(
        (case.named, case.views),
        ("codec_zenoh_msg_put", true),
        "the consumer is written against the request family's views with the put hot"
    );
    let mut files = generate_hot_set(case, &[case.named], case.chains);
    files.push(("hot_consumer.rs".to_string(), CONSUMER.to_string()));
    if let Err(e) = rustc_run_generated_set(
        files,
        "hot_sites_consumer_rust",
        "build",
        RustcProfile::Alloc,
    ) {
        panic!(
            "a consumer that names the entry's one walk does not compile against the hot set:\n{e}"
        );
    }
}

/// A golden is text; this is the gate that it is also a program. The
/// chain-membership lowering names locals, entry accessors and members on
/// both the decode and the encode site, in six spellings each, and a name
/// wrong on one site is a compile error only the host compiler sees.
/// Collect-then-assert so a regression lists every failing backend.
#[test]
fn chain_has_codecs_compile_on_every_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = rustc_compile_codec_set(&dir, CHAIN_HAS_SET, "chain_has_rust") {
        failures.push(format!("Rust:\n{e}"));
    }
    if let Err(e) = compile_codec_set_cpp(&dir, CHAIN_HAS_SET, "chain_has_cpp") {
        failures.push(format!("Cpp:\n{e}"));
    }
    if let Err(e) = compile_codec_set_kotlin(&dir, CHAIN_HAS_SET, "chain_has_kotlin") {
        failures.push(format!("Kotlin:\n{e}"));
    }
    if let Err(e) = compile_codec_set_go(&dir, CHAIN_HAS_SET, "chain_has_go") {
        failures.push(format!("Go:\n{e}"));
    }
    if let Err(e) = compile_codec_set_python(&dir, CHAIN_HAS_SET, "chain_has_python") {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = compile_codec_set_c11(&dir, CHAIN_HAS_SET, "chain_has_c11") {
        failures.push(format!("C11:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "chain-membership codecs must compile on every backend. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

/// The documents the flag-taking-entry fixtures import, then the fixtures:
/// three that hand the flag to the entries of a TLV chain and six that hand
/// it to the elements of a repeat, plain, gated, on one side of a gate beside
/// the fields it decides with the repeat, the flag a carrier's or the codec's
/// own input, and sharing its count with another list, gated or always there.
const FLAG_ENTRY_SET: &[&str] = &[
    "codec_chain_flag_entry.scxml",
    "codec_repeat_elem.scxml",
    "codec_chain_flag_carrier.scxml",
    "codec_chain_flag_forward.scxml",
    "codec_repeat_flag_carrier.scxml",
    "codec_repeat_flag_gated.scxml",
    "codec_repeat_flag_group.scxml",
    "codec_repeat_flag_forward_group.scxml",
    "codec_repeat_flag_aligned_group.scxml",
    "codec_repeat_flag_aligned_always.scxml",
];

/// A chain or a repeat applies one entry codec many times, and that codec can
/// declare flag-inputs the parent binds at its import. The statements called
/// the entry as `decode(cursor)` and `encode(w)` whatever it declared, so a
/// codec the generator accepted and whose flag-bind it validated was a call
/// with too few arguments in every backend: a compile error in five of them
/// and a `TypeError` on the first decode in Python, which no golden shows
/// because a golden is text. This is the gate that it is a program.
#[test]
fn entries_that_take_a_flag_compile_on_every_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = rustc_compile_codec_set(&dir, FLAG_ENTRY_SET, "flag_entry_rust") {
        failures.push(format!("Rust:\n{e}"));
    }
    if let Err(e) = compile_codec_set_cpp(&dir, FLAG_ENTRY_SET, "flag_entry_cpp") {
        failures.push(format!("Cpp:\n{e}"));
    }
    if let Err(e) = compile_codec_set_kotlin(&dir, FLAG_ENTRY_SET, "flag_entry_kotlin") {
        failures.push(format!("Kotlin:\n{e}"));
    }
    if let Err(e) = compile_codec_set_go(&dir, FLAG_ENTRY_SET, "flag_entry_go") {
        failures.push(format!("Go:\n{e}"));
    }
    if let Err(e) = compile_codec_set_python(&dir, FLAG_ENTRY_SET, "flag_entry_python") {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = compile_codec_set_c11(&dir, FLAG_ENTRY_SET, "flag_entry_c11") {
        failures.push(format!("C11:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "entries that take a flag must compile on every backend. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

/// The entries of a chain and the elements of a repeat are handed the flag
/// their import binds, and the value has to exist where they read it: a
/// carrier flag the streaming decoder has not read yet is a name that is not
/// bound, a compile error in the generated code, so it is refused where the
/// document is, as it is for an embed. The same bind that names a flag nothing
/// declares is refused for the same reason it is on an embed.
#[test]
fn an_entry_flag_that_cannot_be_supplied_is_refused_where_the_document_is() {
    // (case, the parent's datamodel, a phrase the refusal must contain)
    const CASES: &[(&str, &str, &str)] = &[
        (
            "a carrier declared after the chain that reads it",
            r#"<sce:tlv-chain id="entries" type="codec_chain_flag_entry" sce:byte="0"
                   max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"/>
    <sce:flags id="head" sce:type="uint8" sce:byte="1" sce:bit-size="8">
      <sce:flag name="W" bit="0"/>
    </sce:flags>"#,
            "head",
        ),
        (
            "a carrier declared after the repeat that reads it",
            r#"<sce:field id="count" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="entries" type="codec_chain_flag_entry" sce:byte="1"
                count="count" max-count="4"/>
    <sce:flags id="head" sce:type="uint8" sce:byte="2" sce:bit-size="8">
      <sce:flag name="W" bit="0"/>
    </sce:flags>"#,
            "head",
        ),
        (
            "a bind to a flag the carrier does not declare",
            r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="V" bit="0"/>
    </sce:flags>
    <sce:tlv-chain id="entries" type="codec_chain_flag_entry" sce:byte="1"
                   max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"/>"#,
            "'W'",
        ),
    ];
    for (case, datamodel, phrase) in CASES {
        let scxml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="chain_flag_refusal">
  <sce:import src="codec_chain_flag_entry.scxml" kind="codec" as="codec_chain_flag_entry">
    <sce:flag-bind input="wide" source="head.W"/>
  </sce:import>
  <datamodel>
    {datamodel}
  </datamodel>
</scxml>"#
        );
        let message = match sce_build::compile_forge_with_imports(
            &scxml,
            sce_build::DocumentLabel::symmetric("chain_flag_refusal"),
            sce_build::generator::Language::Rust,
            &resource_dir(),
            &sce_build::ForgeCompileOptions::default(),
        ) {
            Ok(_) => panic!("{case}: the document must be refused"),
            Err(e) => e.error.to_string(),
        };
        assert!(
            message.contains(phrase),
            "{case}: the refusal must name `{phrase}`; got: {message}"
        );
    }
}

/// Every way an `<sce:entry-flag-bind>` can be wrong is a refusal that names
/// what is wrong and where, and none of them reaches the host compiler: a bind
/// with no identifier to read, an input the entry codec does not declare, an
/// input with two sources, a value no entry can have, a value the identifier
/// leaves a bit out of, an input bound twice, a value that is not a number,
/// an input of the entry codec that nothing binds, and an input that only one
/// of the codec's consumers of the entry codec is given. Each is a document
/// that differs from a valid one in one place; the expected text is a phrase of
/// the rule it breaks, so a refusal that stops saying why is as much a
/// regression as one that stops happening.
#[test]
fn an_entry_flag_bind_that_cannot_hold_is_refused_with_its_reason() {
    const BIND_TAGGED: &str = r#"<sce:flag-bind input="tagged" source="head.T"/>"#;
    const BIND_AFTER: &str =
        r#"<sce:entry-flag-bind input="after_marker" previous-entry-id="0x4"/>"#;
    const ENTRY_ID: &str = r#"entry-id="header.ext_id""#;
    // (case, the flag-binds on the import, the chain's own attributes after
    //  its termination, the chain's children, what follows the chain, a phrase
    //  the refusal must contain)
    const CASES: &[(&str, &str, &str, &str, &str, &str)] = &[
        (
            "a bind on a chain that declares no identifier",
            BIND_TAGGED,
            "",
            BIND_AFTER,
            "",
            "must declare entry-id",
        ),
        (
            "an input the entry codec does not declare",
            BIND_TAGGED,
            ENTRY_ID,
            r#"<sce:entry-flag-bind input="missing" previous-entry-id="0x4"/>"#,
            "",
            "declares no <sce:flag-input> 'missing'",
        ),
        (
            "an input the import binds as well",
            r#"<sce:flag-bind input="tagged" source="head.T"/>
    <sce:flag-bind input="after_marker" source="head.T"/>"#,
            ENTRY_ID,
            BIND_AFTER,
            "",
            "an input has one source",
        ),
        (
            "an identifier wider than the one the chain reads",
            BIND_TAGGED,
            ENTRY_ID,
            r#"<sce:entry-flag-bind input="after_marker" previous-entry-id="0x10"/>"#,
            "",
            "no entry can have it",
        ),
        (
            "an identifier with a bit the chain leaves out",
            BIND_TAGGED,
            r#"entry-id="header" entry-id-except="header.Z""#,
            r#"<sce:entry-flag-bind input="after_marker" previous-entry-id="0x84"/>"#,
            "",
            "leaves out",
        ),
        (
            "the same input bound twice",
            BIND_TAGGED,
            ENTRY_ID,
            r#"<sce:entry-flag-bind input="after_marker" previous-entry-id="0x4"/>
      <sce:entry-flag-bind input="after_marker" previous-entry-id="0x5"/>"#,
            "",
            "more than once",
        ),
        (
            "an identifier that is not a number",
            BIND_TAGGED,
            ENTRY_ID,
            r#"<sce:entry-flag-bind input="after_marker" previous-entry-id="four"/>"#,
            "",
            "an unsigned integer",
        ),
        (
            "an input of the entry codec that nothing binds",
            "",
            ENTRY_ID,
            BIND_AFTER,
            "",
            r#"no matching <sce:flag-bind input="tagged"/>"#,
        ),
        (
            "an input only the chain supplies, left unbound for another consumer",
            BIND_TAGGED,
            ENTRY_ID,
            BIND_AFTER,
            r#"<sce:field id="n" sce:type="uint8" sce:byte="20" sce:bit-size="8"/>
    <sce:repeat id="more" type="codec_chain_prev_entry" sce:byte="21"
                count="n" max-count="2"/>"#,
            r#"no matching <sce:flag-bind input="after_marker"/>"#,
        ),
        (
            "an input only the chain supplies, left unbound for a variant arm",
            BIND_TAGGED,
            ENTRY_ID,
            BIND_AFTER,
            r#"<sce:variant tag="head.T">
      <sce:arm value="0" type="codec_chain_prev_entry"/>
      <sce:arm value="1" type="codec_chain_prev_entry" default="true"/>
    </sce:variant>"#,
            r#"no matching <sce:flag-bind input="after_marker"/>"#,
        ),
    ];
    for (case, import_binds, id_attrs, children, after, phrase) in CASES {
        // A variant on `head.T` derives the flag the import binds as well, so
        // the chain's entries are checked against it and the encode can refuse
        // (docs/adr/0065 §6 R8a); no other case's encode refuses anything.
        let declares = if after.contains("<sce:variant") {
            r#"sce:encode-may-fail="true" "#
        } else {
            ""
        };
        let scxml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" {declares}sce:default-endian="big" name="prev_bind_refusal">
  <sce:import src="codec_chain_prev_entry.scxml" kind="codec" as="codec_chain_prev_entry">
    {import_binds}
  </sce:import>
  <datamodel>
    <sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="T" bit="0"/>
    </sce:flags>
    <sce:tlv-chain id="entries" type="codec_chain_prev_entry" sce:byte="1"
                   max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z" {id_attrs}>
      {children}
    </sce:tlv-chain>
    {after}
  </datamodel>
</scxml>"#
        );
        let message = match sce_build::compile_forge_with_imports(
            &scxml,
            sce_build::DocumentLabel::symmetric("prev_bind_refusal"),
            sce_build::generator::Language::Rust,
            &resource_dir(),
            &sce_build::ForgeCompileOptions::default(),
        ) {
            Ok(_) => panic!("{case}: the document must be refused"),
            Err(e) => e.error.to_string(),
        };
        assert!(
            message.contains(phrase),
            "{case}: the refusal must contain `{phrase}`; got: {message}"
        );
    }
}

/// An identifier of a chain's entry read off a whole field has the bits a frame
/// holds of it, which may be fewer than its type's: a predicate that looks for
/// one past them is false for every message and refused.
#[test]
fn an_entry_identifier_is_of_the_bits_a_frame_holds_of_its_field() {
    let read = |name: &str| {
        let path = resource_dir().join(format!("{name}.scxml"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    };
    // An identifier of fewer bits than its type is one the encode can refuse.
    let may_fail = |document: String| {
        document.replace(
            r#"sce:kind="codec""#,
            r#"sce:kind="codec" sce:encode-may-fail="true""#,
        )
    };
    let entry = may_fail(read("codec_chain_has_tagged_entry").replace(
        r#"id="entry_type" sce:type="uint8""#,
        r#"id="entry_type" sce:type="uint16""#,
    ));
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("codec_chain_has_tagged_entry.scxml"), entry)
        .expect("write the entry codec");
    let generated = |looked_for: &str| {
        let parent = may_fail(
            read("codec_chain_has_tagged")
                .replace("entries.has(7)", &format!("entries.has({looked_for})")),
        );
        sce_build::compile_forge_with_imports(
            &parent,
            sce_build::DocumentLabel::symmetric("codec_chain_has_tagged"),
            sce_build::generator::Language::Rust,
            dir.path(),
            &sce_build::ForgeCompileOptions::default(),
        )
        .map(|_| ())
        .map_err(|e| e.error.to_string())
    };
    assert_eq!(generated("0xff"), Ok(()));
    let refused = generated("0x100").expect_err("no entry's identifier is 0x100");
    assert!(refused.contains("holds 8 bits"), "{refused}");
}

/// The entry codec, then the parents that tell its entries what came before
/// them: a plain chain and a gated one that leaves a flag out of its identifier,
/// each ending on an entry flag and each ending with the frame.
const PREV_ENTRY_SET: &[&str] = &[
    "codec_chain_prev_entry.scxml",
    "codec_chain_prev_carrier.scxml",
    "codec_chain_prev_gated.scxml",
    "codec_chain_prev_tail.scxml",
    "codec_chain_prev_tail_gated.scxml",
];

/// The entry codec and the parents of [`PREV_ENTRY_SET`] whose chains end on an
/// entry flag, each generated with its view as the goldens of `expected/views/`
/// are: the set a hot carrier's rule held in place ends and carries by the
/// chain's rule in ([`HOT_SETS`]).
const PREV_ENTRY_FLAG_SET: &[&str] = &[
    "codec_chain_prev_entry.scxml",
    "codec_chain_prev_carrier.scxml",
    "codec_chain_prev_gated.scxml",
];

/// A flag-input only the chain can know — 1 for an entry whose immediately
/// preceding entry has a given identifier — is a local the chain's loop
/// declares, hands to every `decode` and `encode`, and rewrites from each entry.
/// Text that looks right is not the gate: the local's type has to be the
/// parameter's, the rewrite has to read the identifier the way the chain
/// declares it, and the argument has to land in the callee's declared position
/// beside the input bound at the import. This is the gate that it is a program.
#[test]
fn a_chain_that_tells_its_entries_what_came_before_them_compiles_on_every_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = rustc_compile_codec_set(&dir, PREV_ENTRY_SET, "prev_entry_rust") {
        failures.push(format!("Rust:\n{e}"));
    }
    if let Err(e) = compile_codec_set_cpp(&dir, PREV_ENTRY_SET, "prev_entry_cpp") {
        failures.push(format!("Cpp:\n{e}"));
    }
    if let Err(e) = compile_codec_set_kotlin(&dir, PREV_ENTRY_SET, "prev_entry_kotlin") {
        failures.push(format!("Kotlin:\n{e}"));
    }
    if let Err(e) = compile_codec_set_go(&dir, PREV_ENTRY_SET, "prev_entry_go") {
        failures.push(format!("Go:\n{e}"));
    }
    if let Err(e) = compile_codec_set_python(&dir, PREV_ENTRY_SET, "prev_entry_python") {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = compile_codec_set_c11(&dir, PREV_ENTRY_SET, "prev_entry_c11") {
        failures.push(format!("C11:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "a chain that tells its entries what came before them must compile on every backend. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

/// The extensions of an upstream zenoh Query, read the way a consumer would
/// write them: a variant entry whose ZBuf arm takes `after_shm`, and a chain that
/// supplies it from the identifier of the entry before. The unit and z64 arms
/// are the ones `codec_zenoh_ext_entry` already has; they come first because a
/// document is generated after what it imports.
const QUERY_VALUE_SET: &[&str] = &[
    "codec_zenoh_ext_unit.scxml",
    "codec_zenoh_ext_zint.scxml",
    "codec_zenoh_value_slice.scxml",
    "codec_zenoh_value_zbuf.scxml",
    "codec_zenoh_value_entry.scxml",
    "codec_zenoh_query_value.scxml",
];

/// The same bar as `a_chain_that_tells_its_entries_what_came_before_them_compiles_
/// on_every_backend`, for the consumer's shape: the flag-input crosses a variant
/// arm (the entry hands `after_shm` to its ZBuf arm), a repeat gated on it, and a
/// chain that supplies it.
#[test]
fn a_query_value_chain_compiles_on_every_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = rustc_compile_codec_set(&dir, QUERY_VALUE_SET, "query_value_rust") {
        failures.push(format!("Rust:\n{e}"));
    }
    if let Err(e) = compile_codec_set_cpp(&dir, QUERY_VALUE_SET, "query_value_cpp") {
        failures.push(format!("Cpp:\n{e}"));
    }
    if let Err(e) = compile_codec_set_kotlin(&dir, QUERY_VALUE_SET, "query_value_kotlin") {
        failures.push(format!("Kotlin:\n{e}"));
    }
    if let Err(e) = compile_codec_set_go(&dir, QUERY_VALUE_SET, "query_value_go") {
        failures.push(format!("Go:\n{e}"));
    }
    if let Err(e) = compile_codec_set_python(&dir, QUERY_VALUE_SET, "query_value_python") {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = compile_codec_set_c11(&dir, QUERY_VALUE_SET, "query_value_c11") {
        failures.push(format!("C11:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "a query value chain must compile on every backend. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

/// Every way a chain-membership predicate or its `entry-id` can be wrong is
/// a refusal that names what is wrong and where, and none of them reaches the
/// host compiler. Each case is a document differing from a valid one in one
/// place; the expected text is a phrase of the rule it breaks, so a refusal
/// that stops saying why is as much a regression as one that stops happening.
#[test]
fn a_chain_membership_predicate_or_entry_id_that_is_wrong_is_refused_with_its_reason() {
    // (case, tlv-chain attributes, the predicate on the field after it,
    //  a phrase the refusal must contain)
    const CASES: &[(&str, &str, &str, &str)] = &[
        (
            "no entry-id declared",
            r#"terminate-on="entry-flag" entry-flag-name="Z""#,
            "ext.has(1)",
            "must say which part of an entry is its identifier",
        ),
        (
            "has() on a field that is not a chain",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header.ext_id""#,
            "lead.has(1)",
            "is not one",
        ),
        (
            "a flag written on a chain",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header.ext_id""#,
            "ext.Z",
            "write 'ext.has(<value>)'",
        ),
        (
            "a value that is not a number",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header.ext_id""#,
            "ext.has(two)",
            "unsigned integer",
        ),
        (
            "an entry codec with no such carrier",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="nope.ext_id""#,
            "ext.has(1)",
            "declares no flags carrier 'nope'",
        ),
        (
            "a carrier with no such flag",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header.nope""#,
            "ext.has(1)",
            "declares no flag 'nope'",
        ),
        (
            "a one-bit flag as an identifier",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header.Z""#,
            "ext.has(1)",
            "one-bit flag",
        ),
        (
            "a value the identifier cannot hold",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header.ext_id""#,
            "ext.has(16)",
            "holds 4 bits",
        ),
        (
            "a chain that ends only with the frame, before the field it gates",
            r#"entry-id="header.ext_id""#,
            "ext.has(1)",
            "so it must be the last read of the codec",
        ),
        (
            "entry-id-except without entry-id",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id-except="header.Z""#,
            "ext.has(1)",
            "the chain must declare entry-id",
        ),
        (
            "entry-id-except on a single flag",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header.ext_id" entry-id-except="header.Z""#,
            "ext.has(1)",
            "has no other flags to leave out",
        ),
        (
            "a left-out flag of some other field",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="other.Z""#,
            "ext.has(1)",
            "is not a flag of 'header'",
        ),
        (
            "a left-out entry that is not field.flag",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="Z""#,
            "ext.has(1)",
            "whitespace-separated list of '<field>.<flag>'",
        ),
        (
            "an empty list of left-out flags",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except=" ""#,
            "ext.has(1)",
            "at least one '<field>.<flag>'",
        ),
        (
            "a flag left out twice",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="header.Z header.Z""#,
            "ext.has(1)",
            "is listed more than once",
        ),
        (
            "a left-out flag the field does not declare",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="header.nope""#,
            "ext.has(1)",
            "declares no flag 'nope'",
        ),
        (
            "left-out flags that cover every bit",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="header.ext_id header.M header.enc header.Z""#,
            "ext.has(1)",
            "leaves nothing to tell one kind of entry from another",
        ),
        (
            "a value with a left-out bit set",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="header.Z""#,
            "ext.has(0x92)",
            "the identifier without those bits is 18",
        ),
        (
            "a value wider than the field",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="header.Z""#,
            "ext.has(0x112)",
            "holds 8 bits",
        ),
        (
            "a negated group of clauses, which no lane prints yet",
            r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header" entry-id-except="header.Z""#,
            "!(ext.has(0x12) || ext.has(0x13))",
            "is gated on `!(ext.has(0x12) || ext.has(0x13))`, a formula that is no disjunction of \
             clauses (docs/adr/0100 §1.3), which has no Rust lowering yet",
        ),
    ];

    for (case, chain_attrs, predicate, phrase) in CASES {
        let scxml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="chain_has_refusal">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <datamodel>
    <sce:field id="lead" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="ext" type="codec_zenoh_ext_entry" sce:byte="1"
                   max-depth="4" {chain_attrs}/>
    <sce:field id="after" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="{predicate}"/>
  </datamodel>
</scxml>"#
        );
        let result = sce_build::compile_forge_with_imports(
            &scxml,
            sce_build::DocumentLabel::symmetric("chain_has_refusal"),
            sce_build::generator::Language::Rust,
            &resource_dir(),
            &sce_build::ForgeCompileOptions::default(),
        );
        let message = match result {
            Ok(_) => panic!("{case}: the document must be refused"),
            Err(e) => e.error.to_string(),
        };
        assert!(
            message.contains(phrase),
            "{case}: the refusal must say `{phrase}`; got: {message}"
        );
    }

    // A chain declared AFTER the field that tests it is a forward reference,
    // which the streaming decoder cannot honour.
    let forward = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="chain_has_forward">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <datamodel>
    <sce:field id="after" sce:type="uint8" sce:byte="0" sce:bit-size="8"
               sce:present-if="ext.has(1)"/>
    <sce:tlv-chain id="ext" type="codec_zenoh_ext_entry" sce:byte="1"
                   max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header.ext_id"/>
  </datamodel>
</scxml>"#;
    let message = match sce_build::compile_forge_with_imports(
        forward,
        sce_build::DocumentLabel::symmetric("chain_has_forward"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("a predicate over a chain declared later must be refused"),
        Err(e) => e.error.to_string(),
    };
    assert!(
        message.contains("not declared earlier"),
        "forward reference must say so; got: {message}"
    );

    // A chain that ends only with the frame is its codec's last read, so no
    // field follows it for a '.has(…)' predicate to gate: its identifier is
    // refused unless a bind or an admission reads it.
    let last = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="chain_has_last">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <datamodel>
    <sce:field id="lead" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="ext" type="codec_zenoh_ext_entry" sce:byte="1"
                   max-depth="4" entry-id="header.ext_id"/>
  </datamodel>
</scxml>"#;
    let message = match sce_build::compile_forge_with_imports(
        last,
        sce_build::DocumentLabel::symmetric("chain_has_last"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("an identifier of a chain that ends with the frame must be refused"),
        Err(e) => e.error.to_string(),
    };
    assert!(
        message.contains("ends only when the frame does"),
        "an identifier no field after the chain reads must say so; got: {message}"
    );
}

/// What a chain identifier leaves out is a flag of a field made of flags. An
/// entry codec whose identifier field is a plain integer has no flags to leave
/// out, and the refusal says so at `entry-id-except`, the attribute the author
/// has to change, not at `entry-id`.
#[test]
fn a_plain_integer_identifier_has_no_flags_to_leave_out() {
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="chain_has_plain_except">
  <sce:import src="codec_chain_has_tagged_entry.scxml" kind="codec" as="codec_chain_has_tagged_entry"/>
  <datamodel>
    <sce:tlv-chain id="entries" type="codec_chain_has_tagged_entry" sce:byte="0"
                   max-depth="3"
                   terminate-on="entry-flag" entry-flag-name="more"
                   entry-id="entry_type" entry-id-except="entry_type.x"/>
    <sce:field id="after" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="entries.has(1)"/>
  </datamodel>
</scxml>"#;
    let error = match sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("chain_has_plain_except"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("flags cannot be left out of a field that is not made of flags"),
        Err(e) => e.error.to_string(),
    };
    assert!(
        error.contains("entry-id-except") && error.contains("is not a flags carrier"),
        "the refusal must be about entry-id-except and say why; got: {error}"
    );
}

/// A bare `entry-id` names an integer field of the entry codec (SCE_FORGE.md,
/// "The chain says where an entry keeps its identifier"). A field of an enum's
/// type is no such field, so a chain told apart by one is refused where the
/// import is resolved, before any language is rendered: no backend prints a
/// read of it.
///
/// Turns red where `resolve_chain_entry_identifier` admits a field whose type
/// has no integer width, or where the check runs for some backends only.
#[test]
fn an_identifier_of_an_enums_type_is_refused_on_every_backend() {
    const ENTRY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="kind_entry" version="1.0">
  <sce:import src="enum_session_state.scxml" kind="enum" as="session"/>
  <datamodel>
    <sce:field id="kind" sce:type="enum:session" sce:byte="0" sce:bit-size="8"/>
    <sce:flags id="ctl" sce:type="uint8" sce:byte="1" sce:bit-size="8">
      <sce:flag name="more" bit="0"/>
    </sce:flags>
  </datamodel>
</scxml>"#;
    const CHAIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="kind_chain" version="1.0">
  <sce:import src="kind_entry.scxml" kind="codec" as="kind_entry"/>
  <datamodel>
    <sce:tlv-chain id="entries" type="kind_entry" sce:byte="0"
                   max-depth="3" terminate-on="entry-flag" entry-flag-name="more"
                   entry-id="kind"/>
    <sce:field id="priority" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="entries.has(2)"/>
  </datamodel>
</scxml>"#;
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::copy(
        resource_dir().join("enum_session_state.scxml"),
        dir.path().join("enum_session_state.scxml"),
    )
    .expect("the enum resource copies");
    std::fs::write(dir.path().join("kind_entry.scxml"), ENTRY).expect("write the entry");
    for &language in sce_build::generator::Language::ALL {
        let error = match sce_build::compile_forge_with_imports(
            CHAIN,
            sce_build::DocumentLabel::symmetric("kind_chain"),
            language,
            dir.path(),
            // Go resolves an `<sce:import>` under a module prefix, which it is
            // refused without before any document is read.
            &golden_options(language),
        ) {
            Ok(_) => panic!("{language:?}: a chain told apart by an enum field must be refused"),
            Err(e) => e.error.to_string(),
        };
        assert!(
            error.contains("entry-id")
                && error.contains(
                    "the field 'kind' of the entry codec 'kind_entry' is not an unsigned \
                     integer, so it cannot identify a kind of entry"
                ),
            "{language:?}: the refusal must be at entry-id and say why; got: {error}"
        );
    }
}

/// A field of part of its bytes is an unsigned number of its bits
/// (SCE_FORGE.md, "Where a fixed field's bits lie"), so a signed type there is
/// refused where the document is read, before any language is rendered. No
/// backend reads such a field, so none has to sign-extend one: the Kotlin and
/// C++ reads of a field narrower than a byte give the unsigned number of its
/// bits and nothing else.
///
/// Turns red where `bit_layout::refusal` admits a signed type for a field that
/// is not whole.
#[test]
fn a_signed_field_of_part_of_its_bytes_is_refused_on_every_backend() {
    const NIBBLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="signed_nibble" version="1.0">
  <datamodel>
    <sce:field id="low" sce:type="int8" sce:byte="0" sce:bit-size="4"/>
    <sce:field id="high" sce:type="uint8" sce:byte="0" sce:bit-offset="4" sce:bit-size="4"/>
  </datamodel>
</scxml>"#;
    for &language in sce_build::generator::Language::ALL {
        let error = match sce_build::compile_forge_from_string(
            NIBBLE,
            sce_build::DocumentLabel::symmetric("signed_nibble"),
            language,
        ) {
            Ok(_) => panic!("{language:?}: a signed field of four bits must be refused"),
            Err(e) => e.error.to_string(),
        };
        assert!(
            error.contains("holds an unsigned number of its bits") && error.contains("not `int8`"),
            "{language:?}: the refusal must say a part of a byte is unsigned; got: {error}"
        );
    }
}

/// A field of part of its bytes holds an unsigned number of its bits, and an
/// enum's value is the variant that declares its carrier's number, so an enum
/// there has an unsigned carrier: one whose carrier is signed is refused once
/// the codec's imports name the carrier, before any language is rendered, with
/// the rule the parse gives a signed integer type and the carrier named. The
/// same field of an enum whose carrier is unsigned is not refused for its bits.
///
/// Turns red where `bit_layout::refusal` takes every enum as unsigned, or
/// `refuse_codec_bits_by_carrier` is not asked once the imports are resolved.
#[test]
fn an_enum_of_a_signed_carrier_in_part_of_its_bytes_is_refused_on_every_backend() {
    const SIGNED_ENUM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="enum_signed_nibble" sce:underlying-type="int8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="-1"/>
      <sce:variant name="high" value="1"/>
    </data>
  </datamodel>
</scxml>"#;
    const UNSIGNED_ENUM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="enum_unsigned_nibble" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="1"/>
      <sce:variant name="high" value="2"/>
    </data>
  </datamodel>
</scxml>"#;
    // The codec holding a nibble of the enum `src` names, beside a nibble of
    // an unsigned integer in the same byte.
    let nibble = |src: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="codec_enum_nibble" version="1.0">
  <sce:import src="{src}" kind="enum" as="mode"/>
  <datamodel>
    <sce:field id="low" sce:type="enum:mode" sce:byte="0" sce:bit-size="4"/>
    <sce:field id="high" sce:type="uint8" sce:byte="0" sce:bit-offset="4" sce:bit-size="4"/>
  </datamodel>
</scxml>"#
        )
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("enum_signed_nibble.scxml"), SIGNED_ENUM)
        .expect("write the signed enum");
    std::fs::write(dir.path().join("enum_unsigned_nibble.scxml"), UNSIGNED_ENUM)
        .expect("write the unsigned enum");
    let signed = nibble("enum_signed_nibble.scxml");
    let unsigned = nibble("enum_unsigned_nibble.scxml");
    for &language in sce_build::generator::Language::ALL {
        let compile = |source: &str| {
            sce_build::compile_forge_with_imports(
                source,
                sce_build::DocumentLabel::symmetric("codec_enum_nibble"),
                language,
                dir.path(),
                &golden_options(language),
            )
        };
        let error = match compile(signed.as_str()) {
            Ok(_) => {
                panic!("{language:?}: an enum of a signed carrier in four bits must be refused")
            }
            Err(e) => e,
        };
        let text = error.error.to_string();
        assert!(
            text.contains("holds an unsigned number of its bits")
                && text.contains("an enum whose carrier is unsigned")
                && text.contains("not `enum:mode`, whose carrier is `int8`"),
            "{language:?}: the refusal must say a part of a byte is unsigned and name the \
             carrier; got: {text}"
        );
        assert_eq!(
            error.location.line,
            Some(6),
            "{language:?}: the refusal stands on the row the field is declared on"
        );
        // Whatever else a backend says of the codec, its bits are not refused.
        if let Err(e) = compile(unsigned.as_str()) {
            let text = e.error.to_string();
            assert!(
                !text.contains("holds an unsigned number of its bits"),
                "{language:?}: an enum of an unsigned carrier in four bits holds an unsigned \
                 number; got: {text}"
            );
        }
    }
}

// ── A signed field is the signed type of its width ──────────────────
//
// A field of a signed integer type, or of an enum whose carrier is signed, is
// read as the signed type of its width, two's complement, and written as the
// bytes of that value, on every backend. A frame's bytes are unsigned in every
// language but Kotlin, so a read that stops at them hands Rust and Go a value of
// a type their field is not, which neither compiles, and Python a number that is
// not the value.

/// An enum of a signed carrier, closed, whose variants leave numbers between
/// them that it does not declare.
const SIGNED_LEVEL_ENUM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="enum_signed_level" sce:underlying-type="int8">
  <datamodel>
    <data id="variants">
      <sce:variant name="fault" value="-128"/>
      <sce:variant name="low" value="-1"/>
      <sce:variant name="nominal" value="0"/>
      <sce:variant name="high" value="100"/>
    </data>
  </datamodel>
</scxml>"#;

/// Every signed width at its place in a frame laid out by byte, one of them
/// little-endian, with the frames of a negative and a positive value of each.
const SIGNED_WIDTHS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_signed_widths" version="1.0">
  <datamodel>
    <sce:field id="trim" sce:type="int8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="bias" sce:type="int16" sce:byte="1" sce:bit-size="16"/>
    <sce:field id="drift" sce:type="int32" sce:byte="3" sce:bit-size="32"/>
    <sce:field id="epoch" sce:type="int64" sce:byte="7" sce:bit-size="64"/>
    <sce:field id="skew" sce:type="int16" sce:byte="15" sce:bit-size="16" sce:endian="little"/>
  </datamodel>
  <sce:test-vector hex="fefed4fffeee90fffffffed5fa0e00feff">
    <sce:decoded field="trim" value="-2"/>
    <sce:decoded field="bias" value="-300"/>
    <sce:decoded field="drift" value="-70000"/>
    <sce:decoded field="epoch" value="-5000000000"/>
    <sce:decoded field="skew" value="-2"/>
  </sce:test-vector>
  <sce:test-vector hex="7f7fff7fffffff7fffffffffffffff2c01">
    <sce:decoded field="trim" value="127"/>
    <sce:decoded field="bias" value="32767"/>
    <sce:decoded field="drift" value="2147483647"/>
    <sce:decoded field="epoch" value="9223372036854775807"/>
    <sce:decoded field="skew" value="300"/>
  </sce:test-vector>
</scxml>"#;

/// An enum of a signed carrier and a signed byte in a frame laid out by byte.
const SIGNED_LEVEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_signed_level" version="1.0">
  <sce:import src="enum_signed_level.scxml" kind="enum" as="status"/>
  <datamodel>
    <sce:field id="level" sce:type="enum:status" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="trim" sce:type="int8" sce:byte="1" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

/// The same in a frame read field by field: an enum of a signed carrier and a
/// signed byte that every frame holds, and a signed word and a signed byte that
/// each a flag of its own gates.
const SIGNED_GATED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_signed_gated" version="1.0">
  <sce:import src="enum_signed_level.scxml" kind="enum" as="status"/>
  <datamodel>
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_bias" bit="0"/>
      <sce:flag name="has_trim" bit="1"/>
    </sce:flags>
    <sce:field id="level" sce:type="enum:status" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="step" sce:type="int8" sce:byte="2" sce:bit-size="8"/>
    <sce:field id="bias" sce:type="int16" sce:byte="3" sce:bit-size="16"
               sce:present-if="flags.has_bias"/>
    <sce:field id="trim" sce:type="int8" sce:byte="5" sce:bit-size="8"
               sce:present-if="flags.has_trim"/>
  </datamodel>
</scxml>"#;

/// The documents above in a scratch directory, by the file names a compile of
/// the set reads them in: the enum before the codecs that import it.
fn signed_fixtures() -> (tempfile::TempDir, [&'static str; 4]) {
    let documents = [
        ("enum_signed_level.scxml", SIGNED_LEVEL_ENUM),
        ("codec_signed_widths.scxml", SIGNED_WIDTHS),
        ("codec_signed_level.scxml", SIGNED_LEVEL),
        ("codec_signed_gated.scxml", SIGNED_GATED),
    ];
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    (dir, documents.map(|(name, _)| name))
}

/// Every file `language` generates of the document `document` of `dir`, joined.
fn generated_text(dir: &Path, document: &str, language: sce_build::generator::Language) -> String {
    let source = std::fs::read_to_string(dir.join(document))
        .unwrap_or_else(|e| panic!("read {document}: {e}"));
    sce_build::compile_forge_with_imports(
        &source,
        sce_build::DocumentLabel::symmetric(document.trim_end_matches(".scxml")),
        language,
        dir,
        &golden_options_for(language, dir, &[document]),
    )
    .unwrap_or_else(|e| panic!("{language:?}: {document} generates: {e:?}"))
    .files
    .into_iter()
    .map(|(_, text)| text)
    .collect::<Vec<_>>()
    .join("\n")
}

/// Each backend reads a signed field as the signed type of its width: a byte
/// as the signed byte of its bits, a word as its bits taken two's complement,
/// little-endian as big, an enum's signed carrier before the enum's conversion
/// takes it, and in a frame read field by field as in one laid out by byte.
/// Python, whose integers have no width, computes the two's complement of the
/// bits. Kotlin's `Byte` is signed already; Swift reads the signed integer
/// type itself from the cursor.
///
/// Turns red where `byte_read` reads a signed byte as the unsigned number of
/// its bits on any backend, or `decode_multibyte_unified` leaves a signed
/// word's fold unsigned.
#[test]
fn a_signed_field_is_read_as_the_signed_type_of_its_width_on_every_backend() {
    use sce_build::generator::Language;
    type Needles = &'static [&'static str];
    // The language, then what its code of the frame laid out by byte, of the
    // enum at a byte and of the frame read field by field holds.
    let cases: [(Language, Needles, Needles, Needles); 7] = [
        (
            Language::Rust,
            &[
                "let trim = raw[0] as i8;",
                "let bias = (((raw[1] as u16) << 8) | raw[2] as u16) as i16;",
                "let skew = (raw[15] as u16 | ((raw[16] as u16) << 8)) as i16;",
                "trim() as u8)?;",
            ],
            &["from_underlying(raw[0] as i8)", "let trim = raw[1] as i8;"],
            &[
                "from_underlying(raw[0] as i8)",
                "Some(raw[0] as i8)",
                "Some((((raw[0] as u16) << 8) | raw[1] as u16) as i16)",
            ],
        ),
        (
            Language::Go,
            &[
                ":= int8(raw[0])",
                "int16(uint16(raw[1])<<8 | uint16(raw[2]))",
                "int16(uint16(raw[15]) | uint16(raw[16])<<8)",
            ],
            &["FromUnderlying(int8(raw[0]))", ":= int8(raw[1])"],
            &[
                "FromUnderlying(int8(raw[0]))",
                "= int8(raw[0])",
                "int16(uint16(raw[0])<<8 | uint16(raw[1]))",
            ],
        ),
        (
            Language::C11,
            &[
                "(int8_t)raw[0]",
                "(int16_t)(((uint16_t)raw[1] << 8) | raw[2])",
                "(int16_t)(raw[15] | ((uint16_t)raw[16] << 8))",
            ],
            &["_from_underlying((int8_t)raw[0]", "(int8_t)raw[1]"],
            &[
                "_from_underlying((int8_t)raw[0]",
                "(int16_t)(((uint16_t)raw[0] << 8) | raw[1])",
            ],
        ),
        (
            Language::Cpp,
            &[
                "static_cast<int8_t>(raw[0])",
                "static_cast<int16_t>((static_cast<uint16_t>(raw[1]) << 8) | raw[2])",
                "static_cast<int16_t>(raw[15] | (static_cast<uint16_t>(raw[16]) << 8))",
            ],
            &[
                "from_underlying(static_cast<int8_t>(raw[0]))",
                "static_cast<int8_t>(raw[1])",
            ],
            &[
                "from_underlying(static_cast<int8_t>(raw[0]))",
                "static_cast<int16_t>((static_cast<uint16_t>(raw[0]) << 8) | raw[1])",
            ],
        ),
        (
            Language::Python,
            &[
                "f_trim = (raw[0] ^ 0x80) - 0x80",
                "f_bias = (((raw[1] << 8) | raw[2]) ^ 0x8000) - 0x8000",
                "f_skew = ((raw[15] | (raw[16] << 8)) ^ 0x8000) - 0x8000",
            ],
            &[
                "from_underlying((raw[0] ^ 0x80) - 0x80)",
                "f_trim = (raw[1] ^ 0x80) - 0x80",
            ],
            &[
                "from_underlying((raw[0] ^ 0x80) - 0x80)",
                "(((raw[0] << 8) | raw[1]) ^ 0x8000) - 0x8000",
            ],
        ),
        (
            Language::Kotlin,
            &[
                "val trim = raw[0]\n",
                "(((raw[1].toInt() and 0xFF) shl 8) or (raw[2].toInt() and 0xFF)).toShort()",
            ],
            &["fromUnderlying(raw[0])", "val trim = raw[1]\n"],
            &["fromUnderlying(raw[0])", "val _v = raw[0]\n"],
        ),
        (
            Language::Swift,
            &[
                "cursor.peekInteger(Int8.self, at: 0, .big)",
                "cursor.peekInteger(Int16.self, at: 1, .big)",
                "cursor.peekInteger(Int16.self, at: 15, .little)",
            ],
            &["cursor.peekInteger(Int8.self, at: 0, .big)"],
            &[],
        ),
    ];
    let (dir, _) = signed_fixtures();
    for (language, widths, level, gated) in cases {
        for (document, needles) in [
            ("codec_signed_widths.scxml", widths),
            ("codec_signed_level.scxml", level),
            ("codec_signed_gated.scxml", gated),
        ] {
            if needles.is_empty() {
                continue;
            }
            let text = generated_text(dir.path(), document, language);
            for needle in needles {
                assert!(
                    text.contains(needle),
                    "{language:?}: {document} must read its signed fields signed: missing \
                     `{needle}`\n--- code ---\n{text}"
                );
            }
        }
    }
}

/// What the Rust codecs of [`signed_fixtures`] read back: an enum's negative
/// carrier as its variant, a signed byte and a gated signed word as their
/// negative values, and the same frame written again; a negative carrier no
/// variant declares is refused. The frames of each signed width are the test
/// vectors of `codec_signed_widths`, which its sidecar runs.
const SIGNED_HARNESS: &str = r#"// Injected by a_signed_field_round_trips_on_rust.
#[cfg(test)]
mod tests {
    use crate::codec_signed_gated::CodecSignedGated;
    use crate::codec_signed_level::CodecSignedLevel;
    use crate::enum_signed_level::EnumSignedLevel;
    use ::sce_forge_runtime::codec::{CodecError, Maybe, SceCursor};

    #[test]
    fn a_negative_carrier_is_its_variant_in_a_frame_laid_out_by_byte() {
        let frame = [0xFFu8, 0x80];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecSignedLevel::decode(&mut cursor).expect("decode a declared frame");
        assert_eq!(view.level, EnumSignedLevel::Low);
        assert_eq!(view.trim, -128);
        assert_eq!(view.encode_to_vec().as_slice(), &frame);
    }

    #[test]
    fn a_negative_carrier_no_variant_declares_is_refused() {
        // -2 lies between -128 and -1, which the closed set declares.
        let frame = [0xFEu8, 0x00];
        let mut cursor = SceCursor::new(&frame);
        assert_eq!(
            CodecSignedLevel::decode(&mut cursor),
            Err(CodecError::UndeclaredEnumValue)
        );
    }

    #[test]
    fn a_frame_read_field_by_field_reads_its_signed_fields_signed() {
        let frame = [0x03u8, 0x80, 0x7F, 0xFE, 0xD4, 0xFE];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecSignedGated::decode(&mut cursor).expect("decode with both gated fields");
        assert_eq!(view.level, EnumSignedLevel::Fault);
        assert_eq!(view.step, 127);
        assert_eq!(view.bias, Maybe::some(-300));
        assert_eq!(view.trim, Maybe::some(-2));
        assert_eq!(view.encode_to_vec().as_slice(), &frame);
    }

    #[test]
    fn a_gated_signed_field_is_absent_where_its_flag_is_clear() {
        let frame = [0x00u8, 0xFF, 0xFF];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecSignedGated::decode(&mut cursor).expect("decode without the gated fields");
        assert_eq!(view.level, EnumSignedLevel::Low);
        assert_eq!(view.step, -1);
        assert!(view.bias.is_none());
        assert!(view.trim.is_none());
        assert_eq!(view.encode_to_vec().as_slice(), &frame);
    }
}
"#;

/// The Rust codecs of [`signed_fixtures`] compile under `-D warnings` and
/// read and write their signed fields as their values ([`SIGNED_HARNESS`], and
/// the test vectors of `codec_signed_widths`).
///
/// Turns red where a Rust signed read is the `u8` or unsigned word of its
/// bytes (`byte_read`, `decode_multibyte_unified`), or a write hands an `i8`
/// to `write_u8` (`rust_byte_written`).
#[test]
fn a_signed_field_round_trips_on_rust() {
    let (dir, documents) = signed_fixtures();
    rustc_test_codec_set_with_extra(
        dir.path(),
        &documents,
        &[("signed_round_trip.rs", SIGNED_HARNESS)],
        "signed_round_trip",
    )
    .expect("a signed field must compile and round-trip as its value on Rust");
}

/// The codecs of [`signed_fixtures`] compile on C11, C++, Go, Python and
/// Kotlin.
///
/// Turns red where the Go read of a signed field is the `byte` or unsigned word
/// of its bytes, or a Go write puts an `int8` in a `[]byte` literal
/// (`go_byte_written`); the other four convert a signed read in any case.
#[test]
fn a_signed_field_compiles_on_every_backend() {
    let (dir, documents) = signed_fixtures();
    compile_codec_set_c11(dir.path(), &documents, "signed_fields_c11")
        .unwrap_or_else(|e| panic!("C11:\n{e}"));
    compile_codec_set_cpp(dir.path(), &documents, "signed_fields_cpp")
        .unwrap_or_else(|e| panic!("C++:\n{e}"));
    compile_codec_set_go(dir.path(), &documents, "signed_fields_go")
        .unwrap_or_else(|e| panic!("Go:\n{e}"));
    compile_codec_set_python(dir.path(), &documents, "signed_fields_python")
        .unwrap_or_else(|e| panic!("Python:\n{e}"));
    compile_codec_set_kotlin(dir.path(), &documents, "signed_fields_kotlin")
        .unwrap_or_else(|e| panic!("Kotlin:\n{e}"));
}

// ── A field narrower than its type is extended into it ──────────────
//
// A field of `N` bits whose type, or enum carrier, has more holds the number of
// its `N` bits in that type: zero-extended where the type is unsigned and
// sign-extended from bit `N - 1` where it is signed, and the encode writes those
// `N` bits and refuses a number they do not hold (SCE_FORGE.md, "Where a fixed
// field's bits lie"). Rust, Kotlin
// and Go read a byte or a fold as the type of the bytes' width, which is not
// the field's, and a signed fold of fewer bytes than its type was not
// sign-extended.

/// An enum of a signed carrier of 16 bits, whose variants an 8-bit field holds.
const NARROW_LEVEL_ENUM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="enum_narrow_level" sce:underlying-type="int16">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="-1"/>
      <sce:variant name="high" value="5"/>
    </data>
  </datamodel>
</scxml>"#;

/// Fields of whole bytes fewer than their type has, in a frame laid out by
/// byte: a byte of a `uint16` and of an `int16`, three bytes of an `int32`, four
/// of a `uint64` and five of an `int64`, with the frames of a value of each
/// below zero, at the top of its bits and at the bottom.
const NARROW_WIDTHS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="codec_narrow_widths" version="1.0">
  <datamodel>
    <sce:field id="wide" sce:type="uint16" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="small" sce:type="int16" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="mid" sce:type="int32" sce:byte="2" sce:bit-size="24"/>
    <sce:field id="big" sce:type="uint64" sce:byte="5" sce:bit-size="32"/>
    <sce:field id="span" sce:type="int64" sce:byte="9" sce:bit-size="40"/>
  </datamodel>
  <sce:test-vector hex="c8fefeee90ee6b2800fed5fa0e00">
    <sce:decoded field="wide" value="200"/>
    <sce:decoded field="small" value="-2"/>
    <sce:decoded field="mid" value="-70000"/>
    <sce:decoded field="big" value="4000000000"/>
    <sce:decoded field="span" value="-5000000000"/>
  </sce:test-vector>
  <sce:test-vector hex="ff7f7fffffffffffff7fffffffff">
    <sce:decoded field="wide" value="255"/>
    <sce:decoded field="small" value="127"/>
    <sce:decoded field="mid" value="8388607"/>
    <sce:decoded field="big" value="4294967295"/>
    <sce:decoded field="span" value="549755813887"/>
  </sce:test-vector>
  <sce:test-vector hex="0080800000000000008000000000">
    <sce:decoded field="wide" value="0"/>
    <sce:decoded field="small" value="-128"/>
    <sce:decoded field="mid" value="-8388608"/>
    <sce:decoded field="big" value="0"/>
    <sce:decoded field="span" value="-549755813888"/>
  </sce:test-vector>
</scxml>"#;

/// Bits of one byte held in integers wider than a byte.
const NARROW_BITS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="codec_narrow_bits" version="1.0">
  <datamodel>
    <sce:field id="nib" sce:type="uint16" sce:byte="0" sce:bit-size="4"/>
    <sce:field id="top" sce:type="uint32" sce:byte="0" sce:bit-offset="4" sce:bit-size="4"/>
  </datamodel>
</scxml>"#;

/// The same in a frame read field by field: a signed byte of an `int16`, two
/// bytes of a `uint32`, an enum of a signed 16-bit carrier in one byte, and a
/// gated three bytes of an `int32`.
const NARROW_GATED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="codec_narrow_gated" version="1.0">
  <sce:import src="enum_narrow_level.scxml" kind="enum" as="grade"/>
  <datamodel>
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_mid" bit="0"/>
    </sce:flags>
    <sce:field id="small" sce:type="int16" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="wide" sce:type="uint32" sce:byte="2" sce:bit-size="16"/>
    <sce:field id="level" sce:type="enum:grade" sce:byte="4" sce:bit-size="8"/>
    <sce:field id="mid" sce:type="int32" sce:byte="5" sce:bit-size="24"
               sce:present-if="flags.has_mid"/>
  </datamodel>
</scxml>"#;

/// The documents above in a scratch directory, by the file names a compile of
/// the set reads them in: the enum before the codec that imports it.
fn narrow_fixtures() -> (tempfile::TempDir, [&'static str; 4]) {
    let documents = [
        ("enum_narrow_level.scxml", NARROW_LEVEL_ENUM),
        ("codec_narrow_widths.scxml", NARROW_WIDTHS),
        ("codec_narrow_bits.scxml", NARROW_BITS),
        ("codec_narrow_gated.scxml", NARROW_GATED),
    ];
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    (dir, documents.map(|(name, _)| name))
}

/// Each backend reads a field narrower than its type into that type: a byte
/// widened to a `uint16`, a signed byte, three signed bytes and five signed
/// bytes sign-extended from their top bit, four bytes zero-extended into a
/// `uint64`, bits of one byte widened to a `uint16`, and an enum's 16-bit
/// signed carrier sign-extended from one byte before the enum takes it, in a
/// frame read field by field as in one laid out by byte. Each one-byte write
/// takes the low byte of the wider value.
///
/// Turns red where `whole_read` reads one byte of a wider type as a byte,
/// `decode_multibyte_unified` folds into the type of the bytes' width or leaves
/// a signed fold unextended, the bits of one byte are not widened in
/// `generate_decode_expr`, or `rust_byte_written` hands a `u16` to `write_u8`.
#[test]
fn a_field_narrower_than_its_type_is_extended_into_it_on_every_backend() {
    use sce_build::generator::Language;
    type Needles = &'static [&'static str];
    // The language, then what its code of the frame laid out by byte, of the
    // bits of one byte and of the frame read field by field holds.
    let cases: [(Language, Needles, Needles, Needles); 7] = [
        (
            Language::Rust,
            &[
                "let wide = raw[0] as u16;",
                "let small = (raw[1] as i16 ^ 0x80) - 0x80;",
                "let mid = ((((raw[2] as i32) << 16) | ((raw[3] as i32) << 8) | raw[4] as i32) \
                 ^ 0x800000) - 0x800000;",
                "let big = ((raw[5] as u64) << 24) | ((raw[6] as u64) << 16) | \
                 ((raw[7] as u64) << 8) | raw[8] as u64;",
                "^ 0x8000000000) - 0x8000000000;",
                "wide() as u8)?;",
            ],
            &["(raw[0] & 0x0F) as u16", "((raw[0] >> 4) & 0x0F) as u32"],
            &[
                "(raw[0] as i16 ^ 0x80) - 0x80\n",
                "((raw[0] as u32) << 8) | raw[1] as u32\n",
                "from_underlying((raw[0] as i16 ^ 0x80) - 0x80)",
            ],
        ),
        (
            Language::Go,
            &[
                ":= uint16(raw[0])",
                ":= (int16(raw[1]) ^ 0x80) - 0x80",
                "((int32(raw[2])<<16 | int32(raw[3])<<8 | int32(raw[4])) ^ 0x800000) - 0x800000",
                "uint64(raw[5])<<24 | uint64(raw[6])<<16 | uint64(raw[7])<<8 | uint64(raw[8])",
            ],
            &[
                "uint16((raw[0] >> 0) & 0x0F)",
                "uint32((raw[0] >> 4) & 0x0F)",
            ],
            &[
                "= (int16(raw[0]) ^ 0x80) - 0x80",
                "uint32(raw[0])<<8 | uint32(raw[1])",
                "FromUnderlying((int16(raw[0]) ^ 0x80) - 0x80)",
            ],
        ),
        (
            Language::C11,
            &[
                "(int16_t)((raw[1] ^ 0x80) - 0x80)",
                "(int32_t)(((((int32_t)raw[2] << 16) | ((int32_t)raw[3] << 8) | raw[4]) \
                 ^ 0x800000) - 0x800000)",
                "((uint64_t)raw[5] << 24)",
            ],
            &[
                "(uint16_t)((raw[0] >> 0) & 0x0F)",
                "(uint32_t)((raw[0] >> 4) & 0x0F)",
            ],
            &[
                "(int16_t)((raw[0] ^ 0x80) - 0x80)",
                "_from_underlying((int16_t)((raw[0] ^ 0x80) - 0x80)",
            ],
        ),
        (
            Language::Cpp,
            &[
                "static_cast<uint16_t>(raw[0])",
                "static_cast<int16_t>((raw[1] ^ 0x80) - 0x80)",
                "static_cast<int32_t>((((static_cast<int32_t>(raw[2]) << 16) | \
                 (static_cast<int32_t>(raw[3]) << 8) | raw[4]) ^ 0x800000) - 0x800000)",
            ],
            &[
                "static_cast<uint16_t>((raw[0] >> 0) & 0x0F)",
                "static_cast<uint32_t>((raw[0] >> 4) & 0x0F)",
            ],
            &["from_underlying(static_cast<int16_t>((raw[0] ^ 0x80) - 0x80))"],
        ),
        (
            Language::Python,
            &[
                "f_small = (raw[1] ^ 0x80) - 0x80",
                "f_mid = (((raw[2] << 16) | (raw[3] << 8) | raw[4]) ^ 0x800000) - 0x800000",
                "f_span = (((raw[9] << 32) | (raw[10] << 24) | (raw[11] << 16) | (raw[12] << 8) \
                 | raw[13]) ^ 0x8000000000) - 0x8000000000",
            ],
            &[],
            &["from_underlying((raw[0] ^ 0x80) - 0x80)"],
        ),
        (
            Language::Kotlin,
            &[
                "val wide = ((raw[0].toInt() and 0xFF)).toUShort()",
                "val small = (((raw[1].toInt() and 0xFF) xor 0x80) - 0x80).toShort()",
                "xor 0x800000) - 0x800000)",
                "((raw[5].toLong() and 0xFFL) shl 24)",
                "xor 0x8000000000L) - 0x8000000000L)",
            ],
            &[
                "((raw[0].toInt() ushr 0) and 0x0F).toUShort()",
                "((raw[0].toInt() ushr 4) and 0x0F).toUInt()",
            ],
            &["fromUnderlying((((raw[0].toInt() and 0xFF) xor 0x80) - 0x80).toShort())"],
        ),
        (
            Language::Swift,
            &[
                "(Int16(truncatingIfNeeded: (cursor.peekInteger(UInt8.self, at: 1, .big) >> 0) \
                 & 0xFF) ^ 0x80) - 0x80",
                "& 0xFFFFFF) ^ 0x800000) - 0x800000",
                "& 0xFFFFFFFFFF) ^ 0x8000000000) - 0x8000000000",
            ],
            &[],
            &[],
        ),
    ];
    let (dir, _) = narrow_fixtures();
    for (language, widths, bits, gated) in cases {
        for (document, needles) in [
            ("codec_narrow_widths.scxml", widths),
            ("codec_narrow_bits.scxml", bits),
            ("codec_narrow_gated.scxml", gated),
        ] {
            if needles.is_empty() {
                continue;
            }
            let text = generated_text(dir.path(), document, language);
            for needle in needles {
                assert!(
                    text.contains(needle),
                    "{language:?}: {document} must read its narrow fields into their types: \
                     missing `{needle}`\n--- code ---\n{text}"
                );
            }
        }
    }
}

/// What the Rust codecs of [`narrow_fixtures`] read back: bits of one byte as
/// their wider integers, a signed byte, a word and a gated three bytes as their
/// values, an enum's negative carrier from one byte as its variant, and the
/// same frame written again. The frames of every width laid out by byte are the
/// test vectors of `codec_narrow_widths`, which its sidecar runs. And what they
/// refuse: a number past the bits of its field at each end it has, one under a
/// gate where the value holds it, each before a byte is written.
const NARROW_HARNESS: &str = r#"// Injected by a_field_narrower_than_its_type_round_trips_on_rust.
#[cfg(test)]
mod tests {
    use crate::codec_narrow_bits::CodecNarrowBits;
    use crate::codec_narrow_gated::CodecNarrowGated;
    use crate::codec_narrow_widths::CodecNarrowWidths;
    use crate::enum_narrow_level::EnumNarrowLevel;
    use ::sce_forge_runtime::codec::{CodecError, Maybe, SceCursor};

    /// The frame of a value each of whose numbers its field holds.
    fn written(frame: Result<Vec<u8>, CodecError>) -> Vec<u8> {
        frame.expect("every number lies within the bits of its field")
    }

    #[test]
    fn bits_of_one_byte_are_read_into_wider_integers() {
        let frame = [0x39u8];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecNarrowBits::decode(&mut cursor).expect("decode a byte of two nibbles");
        assert_eq!(view.nib, 9u16);
        assert_eq!(view.top, 3u32);
        assert_eq!(written(view.encode_to_vec()).as_slice(), &frame);
    }

    #[test]
    fn a_frame_read_field_by_field_extends_its_narrow_fields() {
        let frame = [0x01u8, 0xFE, 0xBE, 0xEF, 0xFF, 0xFE, 0xEE, 0x90];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecNarrowGated::decode(&mut cursor).expect("decode with the gated field");
        assert_eq!(view.small, -2i16);
        assert_eq!(view.wide, 0xBEEFu32);
        assert_eq!(view.level, EnumNarrowLevel::Low);
        assert_eq!(view.mid, Maybe::some(-70000i32));
        assert_eq!(written(view.encode_to_vec()).as_slice(), &frame);
    }

    #[test]
    fn a_gated_narrow_field_is_absent_where_its_flag_is_clear() {
        let frame = [0x00u8, 0x80, 0x00, 0x01, 0x05];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecNarrowGated::decode(&mut cursor).expect("decode without the gated field");
        assert_eq!(view.small, -128i16);
        assert_eq!(view.wide, 1u32);
        assert_eq!(view.level, EnumNarrowLevel::High);
        assert!(view.mid.is_none());
        assert_eq!(written(view.encode_to_vec()).as_slice(), &frame);
    }

    #[test]
    fn a_number_past_the_bits_of_its_field_is_refused() {
        let frame = [0u8; 14];
        let zero = || {
            CodecNarrowWidths::decode(&mut SceCursor::new(&frame)).expect("decode zeros")
        };
        let past: [fn(&mut CodecNarrowWidths); 8] = [
            |v| v.wide = 256,
            |v| v.small = 128,
            |v| v.small = -129,
            |v| v.mid = 1 << 23,
            |v| v.mid = -(1 << 23) - 1,
            |v| v.big = 1 << 32,
            |v| v.span = 1 << 39,
            |v| v.span = -(1 << 39) - 1,
        ];
        for (i, set) in past.into_iter().enumerate() {
            let mut value = zero();
            set(&mut value);
            assert_eq!(value.encode_to_vec(), Err(CodecError::ValueOutOfRange), "value {i}");
        }
        let held: [fn(&mut CodecNarrowWidths); 4] = [
            |v| v.wide = 255,
            |v| v.small = -128,
            |v| v.mid = (1 << 23) - 1,
            |v| v.span = -(1 << 39),
        ];
        for (i, set) in held.into_iter().enumerate() {
            let mut value = zero();
            set(&mut value);
            assert!(value.encode_to_vec().is_ok(), "value {i}");
        }
        let mut bits = CodecNarrowBits::decode(&mut SceCursor::new(&[0u8])).expect("decode zeros");
        bits.top = 16;
        assert_eq!(bits.encode_to_vec(), Err(CodecError::ValueOutOfRange));
    }

    #[test]
    fn a_gated_number_past_its_bits_is_refused_where_the_value_holds_it() {
        let frame = [0x01u8, 0, 0, 0, 0xFF, 0, 0, 0];
        let mut value =
            CodecNarrowGated::decode(&mut SceCursor::new(&frame)).expect("decode the gated field");
        value.mid = Maybe::some(1 << 23);
        assert_eq!(value.encode_to_vec(), Err(CodecError::ValueOutOfRange));
        value.mid = Maybe::some(-(1 << 23));
        assert!(value.encode_to_vec().is_ok());
        value.wide = 0x1_0000;
        assert_eq!(value.encode_to_vec(), Err(CodecError::ValueOutOfRange));
    }
}
"#;

/// The Rust codecs of [`narrow_fixtures`] compile under `-D warnings` and read
/// and write their narrow fields as their values ([`NARROW_HARNESS`], and the
/// test vectors of `codec_narrow_widths`).
///
/// Turns red where a Rust read of a narrow field is the integer of its bytes'
/// width, a signed one is not sign-extended (`decode_multibyte_unified`), a
/// write of one byte hands a wider integer to `write_u8` (`rust_byte_written`),
/// or the encode writes the low bits of a number its field does not hold
/// (`Plan::value_checks`).
#[test]
fn a_field_narrower_than_its_type_round_trips_on_rust() {
    let (dir, documents) = narrow_fixtures();
    rustc_test_codec_set_with_extra(
        dir.path(),
        &documents,
        &[("narrow_round_trip.rs", NARROW_HARNESS)],
        "narrow_round_trip",
    )
    .expect("a narrow field must compile and round-trip as its value on Rust");
}

/// The codecs of [`narrow_fixtures`] compile on C11, C++, Go, Python and
/// Kotlin.
///
/// Turns red where the Go or Kotlin read of a narrow field is the type of its
/// bytes' width (`whole_read`, the bits of one byte in `generate_decode_expr`),
/// or a Go or Kotlin write of one byte hands a wider integer where a byte is
/// taken (`go_byte_written`, `kotlin_byte_written`, the Kotlin view of
/// `encode_multibyte_unified`).
#[test]
fn a_field_narrower_than_its_type_compiles_on_every_backend() {
    let (dir, documents) = narrow_fixtures();
    compile_codec_set_c11(dir.path(), &documents, "narrow_fields_c11")
        .unwrap_or_else(|e| panic!("C11:\n{e}"));
    compile_codec_set_cpp(dir.path(), &documents, "narrow_fields_cpp")
        .unwrap_or_else(|e| panic!("C++:\n{e}"));
    compile_codec_set_go(dir.path(), &documents, "narrow_fields_go")
        .unwrap_or_else(|e| panic!("Go:\n{e}"));
    compile_codec_set_python(dir.path(), &documents, "narrow_fields_python")
        .unwrap_or_else(|e| panic!("Python:\n{e}"));
    compile_codec_set_kotlin(dir.path(), &documents, "narrow_fields_kotlin")
        .unwrap_or_else(|e| panic!("Kotlin:\n{e}"));
}

/// A negated group is a formula, not a disjunction of clauses (docs/adr/0100
/// §1.3): the parser reads it as the tree the author wrote, and every lane
/// refuses it by name (`generate/unsupported-feature`) until its step of that
/// record, quoting the attribute whole wherever in it the group stands. A
/// refusal that quoted a fragment split on `||`, such as `' ext.has(2))'`,
/// would name nothing the author typed. The codec declares
/// `sce:encode-may-fail`, as any codec whose field a chain's membership gates
/// must, so the gate's shape is the one thing refused.
#[test]
fn a_negated_group_is_refused_as_what_the_author_wrote() {
    for predicate in [
        "!(ext.has(1) || ext.has(2))",
        "ext.has(3) || !(ext.has(1) || ext.has(2))",
    ] {
        let scxml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="chain_has_group">
  <sce:import src="codec_zenoh_ext_entry.scxml" kind="codec" as="codec_zenoh_ext_entry"/>
  <datamodel>
    <sce:tlv-chain id="ext" type="codec_zenoh_ext_entry" sce:byte="0"
                   max-depth="4"
                   terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header.ext_id"/>
    <sce:field id="after" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="{predicate}"/>
  </datamodel>
</scxml>"#
        );
        let error = match sce_build::compile_forge_with_imports(
            &scxml,
            sce_build::DocumentLabel::symmetric("chain_has_group"),
            sce_build::generator::Language::Rust,
            &resource_dir(),
            &sce_build::ForgeCompileOptions::default(),
        ) {
            Ok(_) => panic!("{predicate}: a negated group must be refused"),
            Err(e) => e.error,
        };
        let detail = match &error {
            sce_build::forge::error::ForgeError::Generate(boxed) => match boxed.as_ref() {
                sce_build::forge::error::GenerateError::UnsupportedFeature { detail, .. } => {
                    detail.clone()
                }
                other => {
                    panic!("{predicate}: expected generate/unsupported-feature, got {other:?}")
                }
            },
            other => panic!("{predicate}: expected generate/unsupported-feature, got {other:?}"),
        };
        assert_eq!(
            detail,
            format!(
                "codec 'chain_has_group': the field 'after' is gated on `{predicate}`, a formula \
                 that is no disjunction of clauses (docs/adr/0100 §1.3), which has no Rust \
                 lowering yet"
            ),
            "{predicate}: the refusal must name the formula as the author wrote it"
        );
    }
}

/// What the chain-membership predicate DOES, run on the Rust backend: the
/// decoder gates fields on the entries the chain carried, the encoder
/// reproduces the wire from the decoded value, and the encoder refuses a
/// message whose chain and gated fields contradict each other — before it
/// writes a byte.
///
/// The envelope's chain is itself gated by `header.E`, so the absent chain
/// is a case too: no entries, `has(0x2)` false, the other layout.
#[test]
fn chain_has_decides_the_wire_layout_and_the_encoder_refuses_a_contradiction() {
    const HARNESS: &str = r#"// Injected by chain_has_decides_the_wire_layout_*.
#[cfg(test)]
mod tests {
    use crate::codec_chain_has_envelope::{
        CodecChainHasEnvelope, CodecChainHasEnvelopeExtensionsHas0x2 as Has0x2,
        CodecChainHasEnvelopeExtensionsHas0x2Key as KindTwo,
    };
    use crate::codec_chain_has_tagged::{
        CodecChainHasTagged, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide as Tagged,
        CodecChainHasTaggedEntriesHas0x7Key as KindSeven,
        CodecChainHasTaggedEntriesHas0x9Key as KindNine,
    };
    use crate::codec_chain_has_tagged_entry::CodecChainHasTaggedEntry;
    use crate::codec_zenoh_ext_entry::{CodecZenohExtEntry, CodecZenohExtEntryVariant};
    use ::sce_forge_runtime::codec::{Chain, SceCursor};

    // header E=1, one entry of kind 2 (last), then the SLICED layout:
    // a count of 1, and one slice (kind 0, len 2, bytes AA BB).
    const SLICED: [u8; 7] = [0x80, 0x02, 0x01, 0x00, 0x02, 0xAA, 0xBB];
    // header E=1, entries of kind 3 (more) and 4 (last): no kind 2, so the
    // PLAIN layout: a length of 2 and two bytes.
    const PLAIN: [u8; 6] = [0x80, 0x83, 0x04, 0x02, 0xAA, 0xBB];

    fn decode_env(frame: &[u8]) -> CodecChainHasEnvelope<'_> {
        CodecChainHasEnvelope::decode(&mut SceCursor::new(frame)).expect("decode envelope")
    }

    // The gate on an entry with content is a group of the chain, held whole
    // where the gate holds (docs/adr/0065 §6 R6b): the slices are on that side,
    // the payload on the other.
    #[test]
    fn a_kind_two_entry_selects_the_sliced_layout() {
        let v = decode_env(&SLICED);
        match &v.extensions_has_0x2 {
            Has0x2::Has0x2 { extensions, slices } => {
                assert_eq!(extensions.len(), 1);
                assert_eq!(slices.len(), 1);
                assert_eq!(slices[0].bytes, &[0xAA, 0xBB][..]);
            }
            Has0x2::NotHas0x2 { .. } => panic!("slices follow a kind-2 entry"),
        }
        assert_eq!(v.encode_to_vec(), SLICED.to_vec());
    }

    #[test]
    fn no_kind_two_entry_selects_the_plain_layout() {
        let v = decode_env(&PLAIN);
        match &v.extensions_has_0x2 {
            Has0x2::NotHas0x2 { extensions, payload } => {
                assert_eq!(extensions.as_ref().map(|e| e.len()), Some(2));
                assert_eq!(*payload, &[0xAA, 0xBB][..]);
            }
            Has0x2::Has0x2 { .. } => panic!("no kind-2 entry leaves the payload"),
        }
        assert_eq!(v.encode_to_vec(), PLAIN.to_vec());
    }

    // header E=0: no chain at all, so no kind 2 either: PLAIN again.
    #[test]
    fn an_absent_chain_has_no_entries() {
        let frame = [0x00u8, 0x01, 0xCC];
        let v = decode_env(&frame);
        match &v.extensions_has_0x2 {
            Has0x2::NotHas0x2 { extensions, payload } => {
                assert!(extensions.is_none());
                assert_eq!(*payload, &[0xCC][..]);
            }
            Has0x2::Has0x2 { .. } => panic!("an absent chain holds no entry"),
        }
        assert_eq!(v.encode_to_vec(), frame.to_vec());
    }

    #[test]
    fn a_chain_and_its_layout_cannot_disagree() {
        // A chain that holds a kind-2 entry is no chain of the plain side, and
        // one that holds none is no chain of the sliced side: neither is a
        // value, so the contradiction the encode once refused cannot be
        // presented.
        let entry = |header: u8| CodecZenohExtEntry {
            header,
            body: CodecZenohExtEntryVariant::CodecZenohExtUnit(Default::default()),
        };
        let kind_two = ::sce_forge_runtime::codec::BoundedList::<_, 4, ::sce_forge_runtime::portable::Inline>::from_slice(&[entry(0x02)])
            .expect("one entry");
        assert!(Chain::<_, (), (KindTwo,), 4, 1>::new(kind_two.clone()).is_none());
        assert!(Chain::<_, (KindTwo,), (), 4, 1>::new(kind_two).is_some());
        let kind_three = ::sce_forge_runtime::codec::BoundedList::<_, 4, ::sce_forge_runtime::portable::Inline>::from_slice(&[entry(0x03)])
            .expect("one entry");
        assert!(Chain::<_, (KindTwo,), (), 4, 1>::new(kind_three).is_none());
    }

    // `priority` is present where `entries.has(7) || header.wide`, `checksum`
    // where `!entries.has(9)`: the three atoms make one group of an arm for
    // each assignment, each holding the chain, which is always present
    // (docs/adr/0065 §6 R6b). `wide` is the arm's to say.
    #[test]
    fn a_plain_field_identifier_joined_with_a_flag_clause() {
        // Kind 7 present: `priority` follows. No kind 9: `checksum` follows.
        let kind7: [u8; 7] = [0x00, 0x07, 0x00, 0x01, 0x55, 0x12, 0x34];
        // `wide` set although no kind 7: `priority` still follows (the `||`).
        // Kind 9 present: no `checksum`.
        let wide9: [u8; 5] = [0x01, 0x09, 0x00, 0x02, 0x66];
        // Neither: no `priority`, a `checksum`.
        let neither: [u8; 6] = [0x00, 0x01, 0x00, 0x03, 0xAB, 0xCD];
        for frame in [&kind7[..], &wide9[..], &neither[..]] {
            let v = CodecChainHasTagged::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(v.encode_to_vec(), frame.to_vec());
        }
        let v = CodecChainHasTagged::decode(&mut SceCursor::new(&kind7)).unwrap();
        match v.entries_has_0x7_has_0x9_header_wide {
            Tagged::Has0x7 { entries, priority, checksum } => {
                assert_eq!(entries.len(), 1);
                assert_eq!((priority, checksum), (0x55, 0x1234));
            }
            other => panic!("kind 7 and no kind 9, not wide: {other:?}"),
        }
        let v = CodecChainHasTagged::decode(&mut SceCursor::new(&wide9)).unwrap();
        match v.entries_has_0x7_has_0x9_header_wide {
            Tagged::Has0x9Wide { priority, .. } => assert_eq!(priority, 0x66),
            other => panic!("kind 9, wide: {other:?}"),
        }
        let v = CodecChainHasTagged::decode(&mut SceCursor::new(&neither)).unwrap();
        match v.entries_has_0x7_has_0x9_header_wide {
            Tagged::Neither { checksum, .. } => assert_eq!(checksum, 0xABCD),
            other => panic!("neither kind, not wide: {other:?}"),
        }

        // The `||` the encoder once evaluated is the arm's: a chain without
        // kind 7 is no chain of an arm where it holds, so `priority` cannot be
        // supplied beside it while `wide` is clear.
        let entry = |entry_type: u8| CodecChainHasTaggedEntry { entry_type, ..Default::default() };
        let one = ::sce_forge_runtime::codec::BoundedList::<_, 3, ::sce_forge_runtime::portable::Inline>::from_slice(&[entry(1)])
            .expect("one entry");
        assert!(Chain::<_, (KindSeven,), (KindNine,), 3, 1>::new(one.clone()).is_none());
        assert!(Chain::<_, (), (KindSeven, KindNine), 3, 1>::new(one).is_some());

        // A value's default is the chain's own, one default entry of kind 0,
        // in the arm that kind selects with `wide` clear.
        let v = CodecChainHasTagged::default();
        assert!(matches!(v.entries_has_0x7_has_0x9_header_wide, Tagged::Neither { .. }));
        let bytes = v.encode_to_vec();
        assert_eq!(CodecChainHasTagged::decode(&mut SceCursor::new(&bytes)).unwrap(), v);
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        CHAIN_HAS_SET,
        &[("chain_has_behaviour.rs", HARNESS)],
        "chain_has_behaviour",
    )
    .expect("chain-membership predicates must decide the layout and the encoder must refuse a contradiction");
}

/// What an identifier that leaves the continuation flag out DOES, run on the
/// Rust backend. The marker entry is `0x12`, and is `0x92` when another entry
/// follows it; both are the marker. An entry that shares only the 4-bit id —
/// the mandatory bit clear, or another encoding — is not.
///
/// Each frame is also encoded back, which makes the encoder evaluate the same
/// masked identifier from the value it was given and agree with the decoder.
#[test]
fn an_identifier_without_its_continuation_flag_finds_the_marker_wherever_it_stands() {
    const HARNESS: &str = r#"// Injected by an_identifier_without_its_continuation_flag_*.
#[cfg(test)]
mod tests {
    use crate::codec_chain_has_marker::{
        CodecChainHasMarker, CodecChainHasMarkerExtensionsHas0x12 as Has0x12,
        CodecChainHasMarkerExtensionsHas0x12Key as MarkerKey,
    };
    use crate::codec_zenoh_ext_entry::{CodecZenohExtEntry, CodecZenohExtEntryVariant};
    use ::sce_forge_runtime::codec::{Chain, Placed, SceCursor};

    // The marker (0x12) is the last entry; the SLICED layout follows: a count
    // of 1 and one slice (kind 0, len 2, bytes AA BB).
    const MARKER_LAST: [u8; 7] = [0x80, 0x12, 0x01, 0x00, 0x02, 0xAA, 0xBB];
    // The marker has its continuation flag set (0x92) because an entry of
    // kind 3 follows it. It is the same marker: SLICED.
    const MARKER_THEN_ENTRY: [u8; 8] = [0x80, 0x92, 0x03, 0x01, 0x00, 0x02, 0xAA, 0xBB];
    // Kind 2 without the mandatory bit (0x02): not the marker, so PLAIN: a
    // length of 2 and two bytes.
    const SAME_ID_NOT_MANDATORY: [u8; 5] = [0x80, 0x02, 0x02, 0xAA, 0xBB];
    // The same entry with its continuation flag set (0x82), then a last entry:
    // still not the marker.
    const SAME_ID_NOT_MANDATORY_THEN_ENTRY: [u8; 6] = [0x80, 0x82, 0x03, 0x02, 0xAA, 0xBB];
    // Kind 2 with the mandatory bit but the ZInt encoding (0x32, one VLE body
    // byte): a different entry than the unit marker, so PLAIN.
    const SAME_ID_OTHER_ENCODING: [u8; 6] = [0x80, 0x32, 0x05, 0x02, 0xAA, 0xBB];

    fn decode_frame(frame: &[u8]) -> CodecChainHasMarker<'_> {
        CodecChainHasMarker::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    // The marker's gate is a group of the chain (docs/adr/0065 §6 R6a): the
    // slices are on the side that holds the marker, the payload on the other.
    fn assert_sliced(frame: &[u8]) {
        let v = decode_frame(frame);
        match &v.extensions_has_0x12 {
            Has0x12::Has0x12 { slices, .. } => {
                assert_eq!(slices.len(), 1);
                assert_eq!(slices[0].data, &[0xAA, 0xBB][..]);
            }
            Has0x12::NotHas0x12 { .. } => panic!("the marker brings the slices"),
        }
        assert_eq!(v.encode_to_vec(), frame.to_vec());
    }

    fn assert_plain(frame: &[u8]) {
        let v = decode_frame(frame);
        match &v.extensions_has_0x12 {
            Has0x12::NotHas0x12 { payload, .. } => assert_eq!(*payload, &[0xAA, 0xBB][..]),
            Has0x12::Has0x12 { .. } => panic!("an entry that is not the marker leaves the payload"),
        }
        assert_eq!(v.encode_to_vec(), frame.to_vec());
    }

    #[test]
    fn the_marker_is_found_at_the_end_of_the_chain() {
        assert_sliced(&MARKER_LAST);
    }

    #[test]
    fn the_marker_is_found_with_its_continuation_flag_set() {
        assert_sliced(&MARKER_THEN_ENTRY);
    }

    #[test]
    fn an_entry_that_shares_only_the_id_is_not_the_marker() {
        assert_plain(&SAME_ID_NOT_MANDATORY);
        assert_plain(&SAME_ID_NOT_MANDATORY_THEN_ENTRY);
        assert_plain(&SAME_ID_OTHER_ENCODING);
    }

    #[test]
    fn an_absent_chain_has_no_marker() {
        let frame = [0x00u8, 0x01, 0xCC];
        let v = decode_frame(&frame);
        match &v.extensions_has_0x12 {
            Has0x12::NotHas0x12 { extensions, payload } => {
                assert!(extensions.is_none());
                assert_eq!(*payload, &[0xCC][..]);
            }
            Has0x12::Has0x12 { .. } => panic!("an absent chain holds no marker"),
        }
        assert_eq!(v.encode_to_vec(), frame.to_vec());
    }

    #[test]
    fn a_chain_and_its_layout_cannot_disagree() {
        // The marker read through the same mask the gate reads (0x92 is the
        // marker with its continuation flag set). A chain that holds it is no
        // chain of the side without the marker, and a place after it is not
        // its first: neither is a value, so the contradiction the encode once
        // refused cannot be presented.
        let marker = CodecZenohExtEntry {
            header: 0x92,
            body: CodecZenohExtEntryVariant::CodecZenohExtUnit(Default::default()),
        };
        let held = ::sce_forge_runtime::codec::BoundedList::<_, 4, ::sce_forge_runtime::portable::Inline>::from_slice(&[marker])
            .expect("one entry");
        assert!(Chain::<_, (), (MarkerKey,), 4, 1>::new(held.clone()).is_none());
        assert!(Placed::<_, MarkerKey, 4>::new(held, 1).is_none());
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        CHAIN_HAS_SET,
        &[("chain_has_marker_behaviour.rs", HARNESS)],
        "chain_has_marker_behaviour",
    )
    .expect("a masked identifier must find the marker whether or not its continuation flag is set");
}

// docs/adr/0222: `codec_zenoh_encoding_build_limit` is `codec_zenoh_encoding`
// whose schema bound the build that compiles the tree fixes. Its Rust tree is
// compiled as a consumer compiles it: `limits` beside the tree's modules, the
// test module beside them.

/// The schema of 256 bytes a frame of `codec_zenoh_encoding_build_limit`
/// carries, one past the default 255: `packed_id` with `has_schema` set, the
/// length as a VLE (`0x80 0x02`), then the schema.
const BUILD_LIMIT_FRAME: &str = r#"
use crate::codec_zenoh_encoding_build_limit::CodecZenohEncodingBuildLimit as Encoding;
use ::sce_forge_runtime::codec::SceCursor;

/// `packed_id` with `has_schema` set, a schema of `len` bytes, `len` below
/// 16384, so its length is a VLE of two bytes.
fn frame(len: usize) -> ::std::vec::Vec<u8> {
    let mut frame = ::std::vec![0x01, (len & 0x7F) as u8 | 0x80, (len >> 7) as u8];
    frame.resize(3 + len, b'a');
    frame
}
"#;

/// The tree of `codec_zenoh_encoding_build_limit` with `limits` beside its
/// modules and the test module `harness` beside them, as a crate that compiles
/// the tree holds them.
fn build_limit_tree(limits: &str, harness: &str) -> Vec<(String, String)> {
    let mut files = generate_files_for_codec_set(
        &resource_dir(),
        &["codec_zenoh_encoding_build_limit.scxml"],
        sce_build::generator::Language::Rust,
    )
    .expect("the Rust tree of a codec whose bound the build fixes is generated");
    files.push(("limits.rs".to_string(), limits.to_string()));
    files.push((
        "schema_bound_test.rs".to_string(),
        format!("{BUILD_LIMIT_FRAME}{harness}"),
    ));
    files
}

/// A crate that states no value of the limit takes the default the document
/// writes from the codec's `build_limits` module: a schema of 256 bytes is
/// refused as a length past the bound, before it is held, and one of 255 is
/// read whole and written back to the same bytes. The frame the build states is
/// the frame a tree with the number states (269 bytes for
/// `codec_zenoh_encoding`). Red if the guard compares with anything but the
/// constant, or if the default module is not generated.
#[test]
fn a_build_limit_left_to_its_default_refuses_a_schema_past_it() {
    const HARNESS: &str = r#"
#[test]
fn a_schema_past_the_default_is_refused() {
    assert_eq!(crate::limits::SCHEMA_MAX, 255);
    assert_eq!(Encoding::MAX_ENCODED_BYTES, 269);
    let past = frame(256);
    assert_eq!(
        Encoding::decode(&mut SceCursor::new(&past)).err(),
        Some(::sce_forge_runtime::codec::CodecError::LengthOutOfRange)
    );
    let within = frame(255);
    let value = Encoding::decode(&mut SceCursor::new(&within)).expect("a schema at the bound");
    assert_eq!(value.encode_to_vec(), within);
}
"#;
    let limits = "//! The limits of the build: each the default its codec states.\n\
                  pub use super::codec_zenoh_encoding_build_limit::build_limits::*;\n";
    rustc_run_generated_set(
        build_limit_tree(limits, HARNESS),
        "build_limit_default",
        "test",
        RustcProfile::Alloc,
    )
    .expect("a build that keeps the default refuses a schema past 255 and reads one of 255");
}

/// The same tree compiled with the limit at `4294967295`, the most a VLE u64
/// length may give a bound: the frame of a 256-byte schema the default refuses
/// is read whole and written back to the same bytes, and the frame the build
/// states moves with the constant. The tree is the same file as the one the
/// default build compiles; only `limits` differs. Red if any read of the
/// schema's bound is a number of the generation.
#[test]
fn a_build_limit_the_crate_raises_reads_a_schema_past_the_default() {
    const HARNESS: &str = r#"
#[test]
fn a_schema_past_the_default_is_read_whole_and_written_back() {
    assert_eq!(Encoding::MAX_ENCODED_BYTES, 14 + 4_294_967_295);
    let past = frame(256);
    let value = Encoding::decode(&mut SceCursor::new(&past))
        .expect("a schema of 256 bytes is within the build's limit");
    assert_eq!(value.encode_to_vec(), past);
}
"#;
    let limits = "//! The limits of the build: a schema as long as its length says.\n\
                  pub const SCHEMA_MAX: usize = 4_294_967_295;\n";
    rustc_run_generated_set(
        build_limit_tree(limits, HARNESS),
        "build_limit_raised",
        "test",
        RustcProfile::Alloc,
    )
    .expect("a build that raises the limit reads a schema of 256 bytes");
}

/// A value of the limit that bounds no length of the field, `0` or one past
/// what its VLE u64 length field may give a bound (`u32::MAX`), is refused by
/// the build that compiles the tree, at the generated assertion that names the
/// limit, the field and the codec. Red if the assertion is not generated or
/// checks another range.
#[test]
fn a_build_limit_of_zero_or_past_its_length_field_does_not_compile() {
    for (value, id) in [
        ("0", "build_limit_zero"),
        ("4_294_967_296", "build_limit_past"),
    ] {
        let limits = format!("pub const SCHEMA_MAX: usize = {value};\n");
        let refusal = rustc_run_generated_set(
            build_limit_tree(&limits, ""),
            id,
            "build",
            RustcProfile::Alloc,
        )
        .expect_err("a limit that bounds no length of the field does not compile");
        assert!(
            refusal.contains(
                "the build limit `schema_max` of the field `schema` of the codec \
                 `codec_zenoh_encoding_build_limit` is 1 to 4294967295"
            ),
            "{value}: {refusal}"
        );
    }
}

/// A tree that declares no build limit is the tree it was: no `limits` is read,
/// no default module is written, and the golden of `codec_zenoh_encoding` holds
/// it byte for byte (`forge_rust_codec_zenoh_encoding`). Red if the generator
/// writes any of it for a codec that declares no limit.
#[test]
fn a_tree_that_declares_no_build_limit_names_none() {
    let files = generate_files_for_codec_set(
        &resource_dir(),
        &["codec_zenoh_encoding.scxml"],
        sce_build::generator::Language::Rust,
    )
    .expect("the Rust tree of codec_zenoh_encoding is generated");
    for (name, text) in &files {
        assert!(
            !text.contains("super::limits") && !text.contains("build_limits"),
            "{name} names a build limit its document does not declare"
        );
    }
}

/// Every backend but Rust refuses a codec whose bound the build fixes by name,
/// `generate/unsupported-feature`, naming the field and the limit: none has a
/// constant a crate that compiles the tree supplies. Red if one writes the
/// codec with the default as a number.
#[test]
fn a_build_limit_is_refused_by_name_on_every_other_backend() {
    use sce_build::generator::Language;
    // Rust is the one backend whose crate supplies the limit as a constant.
    for lang in Language::ALL
        .iter()
        .copied()
        .filter(|&lang| lang != Language::Rust)
    {
        let refusal = generate_files_for_codec_set_with(
            &resource_dir(),
            &["codec_zenoh_encoding_build_limit.scxml"],
            lang,
            golden_options(lang),
        )
        .expect_err("a codec whose bound the build fixes is refused");
        assert!(
            refusal.contains("UnsupportedFeature")
                && refusal
                    .contains("the field 'schema' is bounded by the build limit 'schema_max'"),
            "{lang:?}: {refusal}"
        );
    }
}

/// RFC §synth-5-B string-typing parser validation: `sce:type="string"`
/// pairs with `sce:bit-size="length-ref"` or `"tail"` (docs/adr/0099,
/// amendment of 2026-12-17). A text of a number of bits is refused with
/// `validation/attribute-rule-violated` on `sce:bit-size`, whose rule names
/// the two sizes a text may have, before any codegen runs.
#[test]
fn forge_codec_string_with_fixed_bit_size_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_string_fixed_reject">
  <datamodel>
    <sce:field id="payload" sce:type="string" sce:byte="0" sce:bit-size="64" sce:max-size="8"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("codec_string_fixed_reject"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "sce:type=\"string\" + bit-size=\"64\" must reject \
             with validation/attribute-rule-violated"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::AttributeRuleViolated { attr, rule, .. }
                        if attr == "sce:bit-size"
                            && rule.contains("\"length-ref\" or \"tail\"")
                )
        ),
        "must surface ValidationError::AttributeRuleViolated on sce:bit-size naming \
         length-ref and tail; got: {:?}",
        err.error
    );
}

// RFC §synth-5-B: TLV chain emit landed on cpp/kotlin/go/
// python via the host-language list shape (std::vector / MutableList /
// []T / List); the previous `forge_codec_tlv_chain_rejects_on_cpp`
// gate-rejection test was retired in the same change. Positive byte-
// golden tests for `codec_tlv_chain_basic` on the 4 newly supported
// backends live alongside the existing Rust + C11 tests below. The DMA
// alignment primitive stays MCU-only — its gate-rejection test
// remains at `forge_codec_dma_aligned_basic_rejects_on_*`.

/// A chain and a list whose protocol states no bound, as two documents beside
/// the entry codecs they import (docs/adr/0077 §7).
const OPEN_CHAIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_open_chain">
  <sce:import src="codec_tlv_entry.scxml" kind="codec" as="codec_tlv_entry"/>
  <datamodel>
    <sce:field id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="codec_tlv_entry" sce:byte="1"/>
  </datamodel>
</scxml>
"#;

const OPEN_LIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_open_list">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="codec_repeat_elem"/>
  <datamodel>
    <sce:repeat id="frags" type="codec_repeat_elem" sce:byte="0" until-eof="true"/>
  </datamodel>
</scxml>
"#;

/// A directory holding [`OPEN_CHAIN`], [`OPEN_LIST`] and the entry codecs
/// they import, and the documents of the set by file name.
fn open_lists() -> (tempfile::TempDir, [&'static str; 4]) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for entry in ["codec_tlv_entry.scxml", "codec_repeat_elem.scxml"] {
        std::fs::copy(resource_dir().join(entry), dir.path().join(entry)).expect("copy an entry");
    }
    std::fs::write(dir.path().join("codec_open_chain.scxml"), OPEN_CHAIN).expect("write");
    std::fs::write(dir.path().join("codec_open_list.scxml"), OPEN_LIST).expect("write");
    (
        dir,
        [
            "codec_tlv_entry.scxml",
            "codec_repeat_elem.scxml",
            "codec_open_chain.scxml",
            "codec_open_list.scxml",
        ],
    )
}

/// A list the protocol states no bound of has none (docs/adr/0077 §7): it reads
/// as many entries as the frame holds, more than any default once stood in for
/// the bound, on a profile whose list grows and in a view; a deployment holds it
/// at the capacity it gives, and refuses past it with `CapacityExceeded`.
#[test]
fn a_list_with_no_bound_reads_what_its_frame_holds() {
    const HARNESS: &str = r#"// Injected by a_list_with_no_bound_reads_what_its_frame_holds.
#[cfg(test)]
mod tests {
    use crate::codec_open_chain::{CodecOpenChainIn, CodecOpenChainView};
    use crate::codec_open_list::{CodecOpenListIn, CodecOpenListView};
    use crate::narrow::Narrow;
    use ::sce_forge_runtime::codec::{CodecError, Heap, Lent, SceCursor};

    // Twenty entries of no body each, past the 16 a default once held a list
    // with no bound to.
    fn chain(entries: usize) -> Vec<u8> {
        let mut frame = vec![0x01];
        for _ in 0..entries {
            frame.extend_from_slice(&[0x10, 0x00]);
        }
        frame
    }
    fn list(entries: usize) -> Vec<u8> {
        (0..entries as u16).flat_map(|n| n.to_be_bytes()).collect()
    }

    #[test]
    fn a_growing_profile_and_a_view_read_every_entry() {
        let frame = chain(20);
        let held = CodecOpenChainIn::<Heap>::decode(&mut SceCursor::new(&frame)).expect("chain");
        assert_eq!(held.extensions.len(), 20);
        let lent = CodecOpenChainIn::<Lent<'_, Heap>>::decode(&mut SceCursor::new(&frame))
            .expect("lent chain");
        assert_eq!(lent.extensions.len(), 20);
        let view = CodecOpenChainView::decode(&mut SceCursor::new(&frame)).expect("view");
        assert_eq!(view.extensions.len(), 20);
        let frame = list(20);
        let held = CodecOpenListIn::<Heap>::decode(&mut SceCursor::new(&frame)).expect("list");
        assert_eq!(held.frags.len(), 20);
        let view = CodecOpenListView::decode(&mut SceCursor::new(&frame)).expect("view");
        assert_eq!(view.frags.len(), 20);
    }

    #[test]
    fn a_deployment_holds_its_capacity_and_refuses_past_it() {
        let held = CodecOpenChainIn::<Narrow>::decode(&mut SceCursor::new(&chain(2)))
            .expect("two entries");
        assert_eq!(held.extensions.len(), 2);
        assert_eq!(
            CodecOpenChainIn::<Narrow>::decode(&mut SceCursor::new(&chain(3))).err(),
            Some(CodecError::CapacityExceeded)
        );
        assert_eq!(
            CodecOpenListIn::<Narrow>::decode(&mut SceCursor::new(&list(3))).err(),
            Some(CodecError::CapacityExceeded)
        );
    }

    #[test]
    fn a_value_with_more_entries_than_any_default_round_trips() {
        let frame = chain(20);
        let held = CodecOpenChainIn::<Heap>::decode(&mut SceCursor::new(&frame)).expect("chain");
        assert_eq!(held.encode_to_vec(), frame);
    }
}
"#;
    use sce_build::generator::Language;
    let (dir, set) = open_lists();
    let mut opts = golden_options(Language::Rust);
    opts.views = true;
    let mut files = generate_files_for_codec_set_with(dir.path(), &set, Language::Rust, opts)
        .expect("a codec set with lists of no bound generates");
    let paths: Vec<std::path::PathBuf> = set.iter().map(|d| dir.path().join(d)).collect();
    let refs: Vec<&std::path::Path> = paths.iter().map(|p| p.as_path()).collect();
    let capacities = [
        (
            "codec_open_chain".to_string(),
            [("extensions".to_string(), 2)].into(),
        ),
        (
            "codec_open_list".to_string(),
            [("frags".to_string(), 2)].into(),
        ),
    ]
    .into();
    let deployment = sce_build::forge::deployment::RustDeployment {
        name: "Narrow".to_string(),
        capacities,
        storage: Default::default(),
        gates: Default::default(),
        source: "deploy.yaml".to_string(),
    };
    let output =
        sce_build::compile_rust_deployment(&refs, &deployment, &golden_options(Language::Rust))
            .expect("the deployment generates");
    files.extend(output.files);
    files.push(("open_lists.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "open_lists", "test", RustcProfile::Alloc)
        .expect("a list with no bound reads what its frame holds");
}

/// What cannot hold a list the protocol states no bound of says so, naming the
/// list (docs/adr/0077 §7): a C11 tree with no capacity for it, since C11 holds
/// every list in an array, and a deployment that gives it none. The other
/// backends grow, and read the list to its end. A Rust tree with no views holds
/// it as any profile it names does: its decode past a capacity reads the frame
/// in one pass and judges it by no other form (amendment of 2026-11-05), so the
/// refusal a judge at the list's bound once needed is gone.
#[test]
fn what_cannot_hold_a_list_with_no_bound_refuses_it() {
    use sce_build::forge::diagnostic::SingleDiagnostic;
    use sce_build::generator::Language;
    let (dir, _) = open_lists();
    let compile = |language: Language, opts: sce_build::ForgeCompileOptions| {
        sce_build::compile_forge_with_imports(
            OPEN_CHAIN,
            sce_build::DocumentLabel::symmetric("codec_open_chain"),
            language,
            dir.path(),
            &opts,
        )
    };
    let rust = compile(Language::Rust, golden_options(Language::Rust))
        .expect("a Rust tree with no views generates a list with no bound");
    let rust = &rust.files[0].1;
    assert!(
        !rust.contains("View::decode") && !rust.contains("past_capacity"),
        "a Rust decode past a capacity judges the frame a second time:\n{rust}"
    );

    let refused = compile(Language::C11, golden_options(Language::C11))
        .expect_err("C11 refuses a list it holds no number of");
    assert_eq!(
        refused.diagnostic_payload().code.as_str(),
        "codec/capacity-invalid"
    );
    assert!(
        refused.to_string().contains("C11 holds every list"),
        "{refused}"
    );
    let mut held = golden_options(Language::C11);
    held.codec_capacities = [(
        "codec_open_chain".to_string(),
        [("extensions".to_string(), 4)].into(),
    )]
    .into();
    let header = compile(Language::C11, held).expect("C11 holds a capacity it is given");
    let header = &header.files[0].1;
    assert!(header.contains("extensions[4];"), "{header}");
    assert!(header.contains("for (;;) {"), "{header}");

    let deployment = sce_build::forge::deployment::RustDeployment {
        name: "Bare".to_string(),
        source: "deploy.yaml".to_string(),
        ..Default::default()
    };
    let path = dir.path().join("codec_open_chain.scxml");
    match sce_build::compile_rust_deployment(
        &[path.as_path()],
        &deployment,
        &golden_options(Language::Rust),
    ) {
        Err(sce_build::forge::deployment::RustDeploymentError::Refused(e)) => {
            assert!(
                e.to_string().contains("'codec_open_chain.extensions'"),
                "{e}"
            );
            assert!(e.to_string().contains("needs a capacity"), "{e}");
        }
        Err(other) => panic!("a deployment with no capacity for an open list: {other}"),
        Ok(_) => panic!("a deployment with no capacity for an open list is refused"),
    }

    for (language, head) in [
        (Language::Cpp, "for (;;) {"),
        (Language::Kotlin, "while (true) {"),
        (Language::Go, "for {"),
        (Language::Python, "while True:"),
    ] {
        let files = compile(language, golden_options(language))
            .unwrap_or_else(|e| panic!("{language:?} grows a list with no bound: {e}"))
            .files;
        let text = &files[0].1;
        assert!(text.contains(head), "{language:?}: {text}");
    }
}

/// A text whose length a `u8` carries and a byte string to the end of the
/// frame, neither with a `sce:max-size` (docs/adr/0077 §7): the text is bounded
/// by the width of its length, 255, and the byte string by nothing.
const OPEN_BYTES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_open_bytes">
  <datamodel>
    <sce:field id="name_len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="name" sce:type="string" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="name_len"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="tail"/>
  </datamodel>
</scxml>
"#;

/// A byte string the protocol states no bound of has none, and one whose length
/// a field carries is bounded by that field's width (docs/adr/0077 §1, §7). The
/// lent form borrows both from the frame at `Inline`, which holds the text at
/// 255 and has no container for the byte string; a growing profile holds what
/// the frame holds and writes it back; a deployment holds the byte string at
/// the capacity it gives, and refuses past it with `CapacityExceeded`. A tree
/// with no views takes it, since the lent form that judges a frame past a
/// capacity borrows it.
#[test]
fn a_byte_string_with_no_bound_reads_what_its_frame_holds() {
    const HARNESS: &str = r#"// Injected by a_byte_string_with_no_bound_reads_what_its_frame_holds.
#[cfg(test)]
mod tests {
    use crate::codec_open_bytes::{CodecOpenBytes, CodecOpenBytesIn};
    use crate::narrow::Narrow;
    use ::sce_forge_runtime::codec::{CodecError, Heap, SceCursor};

    // A text of `name` bytes and a payload of `payload` bytes, past the 256 a
    // default once held a byte string with no bound to.
    fn frame(name: usize, payload: usize) -> Vec<u8> {
        let mut frame = vec![name as u8];
        frame.extend(std::iter::repeat_n(b'n', name));
        frame.extend((0..payload).map(|n| n as u8));
        frame
    }

    #[test]
    fn the_lent_form_at_inline_borrows_every_byte() {
        let frame = frame(255, 300);
        let lent = CodecOpenBytes::decode(&mut SceCursor::new(&frame)).expect("lent");
        assert_eq!(lent.name.len(), 255);
        assert_eq!(lent.payload.len(), 300);
    }

    #[test]
    fn a_growing_profile_holds_every_byte_and_writes_it_back() {
        let frame = frame(255, 300);
        let held = CodecOpenBytesIn::<Heap>::decode(&mut SceCursor::new(&frame)).expect("held");
        assert_eq!(held.payload.as_bytes().len(), 300);
        assert_eq!(held.encode_to_vec(), frame);
    }

    #[test]
    fn a_deployment_holds_its_capacity_and_refuses_past_it() {
        let held = CodecOpenBytesIn::<Narrow>::decode(&mut SceCursor::new(&frame(3, 4)))
            .expect("four bytes");
        assert_eq!(held.payload.as_bytes().len(), 4);
        assert_eq!(
            CodecOpenBytesIn::<Narrow>::decode(&mut SceCursor::new(&frame(3, 5))).err(),
            Some(CodecError::CapacityExceeded)
        );
    }
}
"#;
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("codec_open_bytes.scxml");
    std::fs::write(&path, OPEN_BYTES).expect("write");
    let mut files = generate_files_for_codec_set_with(
        dir.path(),
        &["codec_open_bytes.scxml"],
        Language::Rust,
        golden_options(Language::Rust),
    )
    .expect("a tree with no views generates a byte string with no bound");
    let codec = &files
        .iter()
        .find(|(name, _)| name.contains("codec_open_bytes"))
        .expect("the codec's file")
        .1;
    // The parts a sender fills hold it as a run of slices with no bound in
    // bytes (docs/adr/0180, D5).
    assert!(
        codec.contains(
            "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, { usize::MAX }>"
        ),
        "a byte string with no bound has one shape: {codec}"
    );
    // A text is bounded by its length's width; the parts hold it as the run
    // of the texts a sender gathers it from, bounded by their sum at that
    // width (docs/adr/0180, amendment of 2026-12-17).
    assert!(
        codec.contains(
            "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameTextRun<'a>, 255>"
        ),
        "the parts hold a text bounded by its length's width: {codec}"
    );
    assert!(
        codec.contains("SceString<255, ::sce_forge_runtime::portable::Inline>"),
        "Inline holds the text at its bound: {codec}"
    );
    assert!(
        codec.contains("`Inline` does not answer for `payload`"),
        "Inline holds no byte string with no bound: {codec}"
    );
    let capacities = [(
        "codec_open_bytes".to_string(),
        [("payload".to_string(), 4)].into(),
    )]
    .into();
    let deployment = sce_build::forge::deployment::RustDeployment {
        name: "Narrow".to_string(),
        capacities,
        storage: Default::default(),
        gates: Default::default(),
        source: "deploy.yaml".to_string(),
    };
    let output = sce_build::compile_rust_deployment(
        &[path.as_path()],
        &deployment,
        &golden_options(Language::Rust),
    )
    .expect("the deployment generates");
    files.extend(output.files);
    files.push(("open_bytes.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "open_bytes", "test", RustcProfile::Alloc)
        .expect("a byte string with no bound reads what its frame holds");
}

/// What cannot hold a byte string the protocol states no bound of says so,
/// naming it (docs/adr/0077 §7): a C11 tree with no capacity for it, since C11
/// holds every byte string in an array, and a deployment that gives it none.
/// The other backends grow, and read it to the end of the frame. (Swift writes
/// no text of variable length, and refuses the document for that.)
#[test]
fn what_cannot_hold_a_byte_string_with_no_bound_refuses_it() {
    use sce_build::forge::diagnostic::SingleDiagnostic;
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("codec_open_bytes.scxml");
    std::fs::write(&path, OPEN_BYTES).expect("write");
    let compile = |language: Language, opts: sce_build::ForgeCompileOptions| {
        sce_build::compile_forge_with_imports(
            OPEN_BYTES,
            sce_build::DocumentLabel::symmetric("codec_open_bytes"),
            language,
            dir.path(),
            &opts,
        )
    };
    let refused = compile(Language::C11, golden_options(Language::C11))
        .expect_err("C11 refuses a byte string it holds no number of");
    assert_eq!(
        refused.diagnostic_payload().code.as_str(),
        "codec/capacity-invalid"
    );
    assert!(
        refused.to_string().contains("'codec_open_bytes.payload'"),
        "{refused}"
    );
    assert!(
        refused.to_string().contains("C11 holds every byte string"),
        "{refused}"
    );
    let mut held = golden_options(Language::C11);
    held.codec_capacities = [(
        "codec_open_bytes".to_string(),
        [("payload".to_string(), 8)].into(),
    )]
    .into();
    let header = compile(Language::C11, held).expect("C11 holds a capacity it is given");
    let header = &header.files[0].1;
    assert!(header.contains("payload[8];"), "{header}");
    assert!(header.contains("name[255];"), "{header}");

    let deployment = sce_build::forge::deployment::RustDeployment {
        name: "Bare".to_string(),
        source: "deploy.yaml".to_string(),
        ..Default::default()
    };
    match sce_build::compile_rust_deployment(
        &[path.as_path()],
        &deployment,
        &golden_options(Language::Rust),
    ) {
        Err(sce_build::forge::deployment::RustDeploymentError::Refused(e)) => {
            assert!(e.to_string().contains("'codec_open_bytes.payload'"), "{e}");
            assert!(e.to_string().contains("needs a capacity"), "{e}");
        }
        Err(other) => panic!("a deployment with no capacity for an open byte string: {other}"),
        Ok(_) => panic!("a deployment with no capacity for an open byte string is refused"),
    }

    for language in [
        Language::Cpp,
        Language::Kotlin,
        Language::Go,
        Language::Python,
    ] {
        compile(language, golden_options(language))
            .unwrap_or_else(|e| panic!("{language:?} grows a byte string with no bound: {e}"));
    }
}

/// A gated byte string whose length a VLE `uint64` carries and that states no
/// `sce:max-size`, so it has no bound (docs/adr/0077 §7): the shape of a
/// consumer's cookie and query parameters.
const OPEN_GATED_BYTES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_open_gated_bytes">
  <datamodel>
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_payload" bit="0"/>
    </sce:flags>
    <sce:field id="payload_size" sce:type="uint64" sce:byte="1" sce:bit-size="vle"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="payload_size" sce:present-if="flags.has_payload"/>
  </datamodel>
</scxml>
"#;

/// A gated byte string with no bound generates on every backend that grows,
/// and in Rust, where its parts hold it as `Bounded<FrameRun<'a>, { usize::MAX }>`, compiles; only C11, which holds it in an
/// array, asks for a capacity. The gated read once asked C11's question of its
/// array on every backend and panicked on a field it had no number for.
#[test]
fn a_gated_byte_string_with_no_bound_generates_on_every_backend_that_grows() {
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(
        dir.path().join("codec_open_gated_bytes.scxml"),
        OPEN_GATED_BYTES,
    )
    .expect("write");
    let compile = |language: Language| {
        sce_build::compile_forge_with_imports(
            OPEN_GATED_BYTES,
            sce_build::DocumentLabel::symmetric("codec_open_gated_bytes"),
            language,
            dir.path(),
            &golden_options(language),
        )
    };
    let rust = compile(Language::Rust).expect("Rust generates a gated byte string with no bound");
    let code = &rust.files[0].1;
    // The gate decides the payload and the length together, so the value holds
    // them as the arms of one sum (docs/adr/0065 §6 R4b), the payload in it
    // with no bound, which the parts hold as a run of slices (docs/adr/0180,
    // D5).
    assert!(
        code.contains(
            "::sce_forge_runtime::codec::Bounded<::sce_forge_runtime::codec::FrameRun<'a>, { usize::MAX }>"
        ),
        "{code}"
    );
    rustc_run_generated_set(rust.files, "open_gated_bytes", "build", RustcProfile::Alloc)
        .expect("the Rust codec compiles");
    for language in [
        Language::Cpp,
        Language::Kotlin,
        Language::Go,
        Language::Python,
    ] {
        compile(language).unwrap_or_else(|e| {
            panic!("{language:?} grows a gated byte string with no bound: {e}")
        });
    }
    let refused =
        compile(Language::C11).expect_err("C11 refuses a byte string it holds no number of");
    assert!(
        refused
            .to_string()
            .contains("'codec_open_gated_bytes.payload'"),
        "{refused}"
    );
}

/// A CBOR map whose text states no bound: no type of the language, since a CBOR
/// entry is a value of it (docs/adr/0101, section 1.3), so it is refused at its
/// type.
const OPEN_MAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="codec_open_map" version="1.0">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="note" sce:type="string" sce:key="1" sce:direction="out"/>
  </datamodel>
</scxml>
"#;

/// The deployment of the documents with no bound: two entries of each list, four
/// bytes of the payload, and of the content-line component eight bytes of the
/// description, two attendees and two categories.
fn narrow_deployment() -> sce_build::forge::deployment::RustDeployment {
    let capacities = [
        (
            "codec_open_chain".to_string(),
            [("extensions".to_string(), 2)].into(),
        ),
        (
            "codec_open_list".to_string(),
            [("frags".to_string(), 2)].into(),
        ),
        (
            "codec_open_bytes".to_string(),
            [("payload".to_string(), 4)].into(),
        ),
        (
            "codec_open_line".to_string(),
            [
                ("description".to_string(), 8),
                ("attendee".to_string(), 2),
                ("categories".to_string(), 2),
            ]
            .into(),
        ),
    ]
    .into();
    sce_build::forge::deployment::RustDeployment {
        name: "Narrow".to_string(),
        capacities,
        storage: Default::default(),
        gates: Default::default(),
        source: "deploy.yaml".to_string(),
    }
}

/// A CBOR map whose text states its bound, 64 bytes, which a deployment holds at
/// a smaller capacity (docs/adr/0077 §7).
const CAPPED_MAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="codec_capped_map" version="1.0">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="note" sce:type="string[64]" sce:key="1" sce:direction="out"/>
  </datamodel>
</scxml>
"#;

/// The deployment of [`CAPPED_MAP`]: eight bytes of its text.
fn capped_map_deployment() -> sce_build::forge::deployment::RustDeployment {
    sce_build::forge::deployment::RustDeployment {
        name: "Narrow".to_string(),
        capacities: [(
            "codec_capped_map".to_string(),
            [("note".to_string(), 8)].into(),
        )]
        .into(),
        storage: Default::default(),
        gates: Default::default(),
        source: "deploy.yaml".to_string(),
    }
}

/// A CBOR text that states no bound is no type of the language (docs/adr/0101,
/// section 1.3): every backend refuses the map at the entry's type, where it
/// once held the text at no bound on six backends and refused it on C11 alone.
#[test]
fn a_cbor_text_with_no_bound_is_refused_at_its_type_on_every_backend() {
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    for &language in Language::ALL {
        let refused = sce_build::compile_forge_with_imports(
            OPEN_MAP,
            sce_build::DocumentLabel::symmetric("codec_open_map"),
            language,
            dir.path(),
            &golden_options(language),
        )
        .err()
        .unwrap_or_else(|| panic!("{language:?} refuses a CBOR text with no bound"));
        let why = refused.to_string();
        assert!(
            why.contains("entry 'note'") && why.contains("has no bound"),
            "{language:?}: {why}"
        );
    }
}

/// A map's text is held within the bound its type states: the decoded map and a
/// growing profile hold up to it, a frame past it is refused on decode, and a
/// deployment holds the text at the smaller capacity it gives and refuses past
/// it with `CapacityExceeded` (docs/adr/0077 §7).
#[test]
fn a_cbor_text_is_held_within_its_bound_and_a_deployment_capacity() {
    const HARNESS: &str = r#"// Injected by a_cbor_text_is_held_within_its_bound_and_a_deployment_capacity.
#[cfg(test)]
mod tests {
    use crate::codec_capped_map::{CodecCappedMap, CodecCappedMapOwned};
    use crate::narrow::Narrow;
    use ::sce_forge_runtime::codec::{CodecError, Heap, SceCursor};

    // `{1: "nnn..."}` with a text of `len` bytes, its length in the shortest
    // head that holds it.
    fn frame(len: usize) -> Vec<u8> {
        let mut frame = vec![0xa1, 0x01];
        match len {
            0..=23 => frame.push(0x60 | len as u8),
            _ => frame.extend_from_slice(&[0x78, len as u8]),
        }
        frame.extend(std::iter::repeat_n(b'n', len));
        frame
    }

    #[test]
    fn the_map_and_a_growing_profile_hold_up_to_the_bound() {
        let frame = frame(64);
        let map = CodecCappedMap::decode(&mut SceCursor::new(&frame)).expect("map");
        assert_eq!(map.note.len(), 64);
        let held: CodecCappedMapOwned<Heap> = map.try_into_owned_in().expect("held");
        assert_eq!(held.note.as_text().len(), 64);
        assert_eq!(held.encode_to_vec(), frame);
        assert_eq!(
            CodecCappedMap::decode(&mut SceCursor::new(&self::frame(65))).err(),
            Some(CodecError::CborOutOfRange)
        );
    }

    #[test]
    fn a_deployment_holds_its_capacity_and_refuses_past_it() {
        let frame8 = frame(8);
        let map = CodecCappedMap::decode(&mut SceCursor::new(&frame8)).expect("eight");
        let held: CodecCappedMapOwned<Narrow> = map.try_into_owned_in().expect("held");
        assert_eq!(held.note.as_text().len(), 8);
        let frame9 = frame(9);
        let map = CodecCappedMap::decode(&mut SceCursor::new(&frame9)).expect("nine");
        assert_eq!(
            map.try_into_owned_in::<Narrow>().err(),
            Some(CodecError::CapacityExceeded)
        );
    }
}
"#;
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("codec_capped_map.scxml");
    std::fs::write(&path, CAPPED_MAP).expect("write");
    let mut files = generate_files_for_codec_set_with(
        dir.path(),
        &["codec_capped_map.scxml"],
        Language::Rust,
        golden_options(Language::Rust),
    )
    .expect("a map with a bounded text generates");
    let output = sce_build::compile_rust_deployment(
        &[path.as_path()],
        &capped_map_deployment(),
        &golden_options(Language::Rust),
    )
    .expect("the deployment generates");
    files.extend(output.files);
    files.push(("capped_map.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "capped_map", "test", RustcProfile::Alloc)
        .expect("a CBOR text is held within its bound and a deployment's capacity");
}

/// A content-line codec whose text, repeated property and line of values the
/// protocol bounds by nothing (docs/adr/0077 §7): an iCalendar `DESCRIPTION` is
/// as long, and an `ATTENDEE` repeats as often, as its sender writes it. The
/// attendees are required, so a list with no bound still needs a line; the
/// resources have a bound, held on both sides.
const OPEN_LINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="content-line" sce:codec-format="2" sce:component="VEVENT"
       sce:encode-may-fail="true" name="codec_open_line" version="1.0">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="description" sce:type="string" sce:property="DESCRIPTION" sce:value="text"/>
    <data id="attendee" sce:type="string" sce:property="ATTENDEE" sce:repeated="true" sce:max-size="64"/>
    <data id="categories" sce:type="optional&lt;string&gt;" sce:property="CATEGORIES" sce:separator="," sce:max-size="16"/>
    <data id="resources" sce:type="optional&lt;string&gt;" sce:property="RESOURCES" sce:repeated="true" sce:max-count="3" sce:max-size="16"/>
  </datamodel>
</scxml>
"#;

/// The deployment of [`OPEN_LINE`] alone: eight bytes of the description, two
/// attendees, two categories.
fn open_line_deployment() -> sce_build::forge::deployment::RustDeployment {
    let mut deployment = narrow_deployment();
    deployment
        .capacities
        .retain(|codec, _| codec == "codec_open_line");
    deployment
}

/// A content-line text and lists the protocol states no bound of have none: a
/// growing profile reads what the component holds, past any number a default
/// once stood in for, and writes it back; a deployment holds each at the
/// capacity it gives and refuses past it with `CapacityExceeded`, while a line
/// past a bound the protocol does state is still the line's own error, on
/// decode and on encode (docs/adr/0077 §7).
#[test]
fn a_content_line_text_and_list_with_no_bound_read_what_the_component_holds() {
    const HARNESS: &str = r#"// Injected by a_content_line_text_and_list_with_no_bound_read_what_the_component_holds.
#[cfg(test)]
mod tests {
    use crate::codec_open_line::CodecOpenLineIn;
    use crate::narrow::Narrow;
    use ::sce_forge_runtime::codec::{CodecError, Heap, SceCursor, SceList, SceStr};

    // A component with a description of `len` bytes, `attendees` attendees and
    // `categories` categories on one line.
    fn component(len: usize, attendees: usize, categories: usize) -> String {
        let mut out = String::from("BEGIN:VEVENT\r\n");
        let description = "d".repeat(len);
        let mut line = format!("DESCRIPTION:{description}");
        // A content line is folded at 75 octets: a CRLF and a space.
        while line.len() > 75 {
            let rest = line.split_off(75);
            out.push_str(&line);
            out.push_str("\r\n");
            line = format!(" {rest}");
        }
        out.push_str(&line);
        out.push_str("\r\n");
        for n in 0..attendees {
            out.push_str(&format!("ATTENDEE:mailto:a{n}@example.org\r\n"));
        }
        if categories > 0 {
            let all: Vec<String> = (0..categories).map(|n| format!("c{n}")).collect();
            out.push_str(&format!("CATEGORIES:{}\r\n", all.join(",")));
        }
        out.push_str("END:VEVENT\r\n");
        out
    }

    #[test]
    fn a_growing_profile_holds_every_byte_line_and_value() {
        let wire = component(300, 40, 30);
        let v = CodecOpenLineIn::<Heap>::decode(&mut SceCursor::new(wire.as_bytes()))
            .expect("a growing profile holds it");
        assert_eq!(v.description.as_str().len(), 300);
        assert_eq!(v.attendee.as_slice().len(), 40);
        assert_eq!(v.categories.as_slice().len(), 30);
        let again = v.encode_to_vec().expect("encodes");
        let back = CodecOpenLineIn::<Heap>::decode(&mut SceCursor::new(&again)).expect("reads back");
        assert_eq!(back, v);
    }

    #[test]
    fn a_deployment_holds_its_capacity_and_refuses_past_it() {
        let wire = component(8, 2, 2);
        let v = CodecOpenLineIn::<Narrow>::decode(&mut SceCursor::new(wire.as_bytes()))
            .expect("within every capacity");
        assert_eq!(v.description.as_str().len(), 8);
        for wire in [component(9, 2, 2), component(8, 3, 2), component(8, 2, 3)] {
            assert_eq!(
                CodecOpenLineIn::<Narrow>::decode(&mut SceCursor::new(wire.as_bytes())),
                Err(CodecError::CapacityExceeded),
                "{wire}"
            );
        }
    }

    #[test]
    fn a_bound_the_protocol_states_is_held_on_both_sides() {
        let wire = "BEGIN:VEVENT\r\nDESCRIPTION:d\r\nRESOURCES:a\r\nRESOURCES:b\r\n\
                    RESOURCES:c\r\nRESOURCES:d\r\nEND:VEVENT\r\n";
        assert_eq!(
            CodecOpenLineIn::<Heap>::decode(&mut SceCursor::new(wire.as_bytes())),
            Err(CodecError::LineTooMany)
        );
        // The attendees are required, and any number of them is in the bound.
        let mut v = CodecOpenLineIn::<Heap>::new();
        assert_eq!(v.encode_to_vec(), Err(CodecError::LineRequiredMissing));
        v.attendee
            .try_push(SceStr::from_view("mailto:a@example.org").expect("a text"))
            .expect("a growing list");
        for _ in 0..4 {
            v.resources
                .try_push(SceStr::from_view("r").expect("a text"))
                .expect("a growing list");
        }
        assert_eq!(v.encode_to_vec(), Err(CodecError::LineTooMany));
    }
}
"#;
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("codec_open_line.scxml");
    std::fs::write(&path, OPEN_LINE).expect("write");
    let mut files = generate_files_for_codec_set_with(
        dir.path(),
        &["codec_open_line.scxml"],
        Language::Rust,
        golden_options(Language::Rust),
    )
    .expect("a content-line codec with no bound generates");
    let output = sce_build::compile_rust_deployment(
        &[path.as_path()],
        &open_line_deployment(),
        &golden_options(Language::Rust),
    )
    .expect("the deployment generates");
    files.extend(output.files);
    files.push(("open_line.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "open_line", "test", RustcProfile::Alloc)
        .expect("a content-line text with no bound reads what its component holds");
}

/// A decode counts the lines of a repeated property only where the count is
/// judged: past a bound the protocol states, or none where the property is
/// required. Of a list that is neither, no count is kept, since nothing reads it.
#[test]
fn a_content_line_list_counts_its_lines_only_where_the_count_is_judged() {
    use sce_build::generator::Language;
    const BOUND: &str = r#"sce:max-count="3" "#;
    assert!(OPEN_LINE.contains(BOUND));
    let keeps_a_count = |document: &str| {
        let dir = tempfile::tempdir().expect("a scratch directory");
        std::fs::write(dir.path().join("codec_open_line.scxml"), document).expect("write");
        let files = generate_files_for_codec_set_with(
            dir.path(),
            &["codec_open_line.scxml"],
            Language::Rust,
            golden_options(Language::Rust),
        )
        .expect("a content-line codec generates");
        let holds = |what: &str| files.iter().any(|(_, text)| text.contains(what));
        assert!(
            holds("attendee_count"),
            "the required attendees are counted"
        );
        holds("resources_count")
    };
    assert!(keeps_a_count(OPEN_LINE), "the resources have a bound");
    assert!(
        !keeps_a_count(&OPEN_LINE.replace(BOUND, "")),
        "a list with no bound that may be empty is not counted"
    );
}

/// What cannot hold a content-line text or list the protocol states no bound
/// of says so, naming it (docs/adr/0077 §7): C11, which holds each in an array
/// of its bound, and a deployment that gives it no capacity. A capacity that
/// names no container of the codec, or is past a bound, is refused.
#[test]
fn what_cannot_hold_a_content_line_text_with_no_bound_refuses_it() {
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("codec_open_line.scxml");
    std::fs::write(&path, OPEN_LINE).expect("write");
    let refused = sce_build::compile_forge_with_imports(
        OPEN_LINE,
        sce_build::DocumentLabel::symmetric("codec_open_line"),
        Language::C11,
        dir.path(),
        &golden_options(Language::C11),
    )
    .expect_err("C11 refuses a text it holds no number of");
    assert!(
        refused.to_string().contains("'description'")
            && refused.to_string().contains("sce:max-size"),
        "{refused}"
    );

    let refused_with = |capacities: &[(&str, u32)]| {
        let mut deployment = open_line_deployment();
        deployment.capacities = [(
            "codec_open_line".to_string(),
            capacities
                .iter()
                .map(|(id, n)| (id.to_string(), *n))
                .collect(),
        )]
        .into();
        match sce_build::compile_rust_deployment(
            &[path.as_path()],
            &deployment,
            &golden_options(Language::Rust),
        ) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("{capacities:?} is refused"),
        }
    };
    // The attendees and the categories have no bound, and none is given here.
    let why = refused_with(&[("description", 8)]);
    assert!(
        why.contains("attendee") && why.contains("needs a capacity"),
        "{why}"
    );
    let why = refused_with(&[("description", 8), ("attendee", 2), ("nothing", 2)]);
    assert!(
        why.contains("nothing") && why.contains("no text or list"),
        "{why}"
    );
    // The text of one attendee is bounded at 64 bytes, and three resources.
    let why = refused_with(&[
        ("description", 8),
        ("attendee", 2),
        ("categories", 2),
        ("attendee_value", 65),
    ]);
    assert!(why.contains("past the field's bound 64"), "{why}");
    let why = refused_with(&[
        ("description", 8),
        ("attendee", 2),
        ("categories", 2),
        ("resources", 4),
    ]);
    assert!(why.contains("past the field's bound 3"), "{why}");
}

/// A driver of the C11 form of [`OPEN_LINE`] at the capacities of
/// [`narrow_deployment`]: eight bytes of the description, two attendees, two
/// categories, every other text and list at its bound.
const OPEN_LINE_C_DRIVER: &str = r#"#include <stdio.h>
#include <string.h>

#include "codec_open_line.h"

static int failures = 0;
#define CHECK(cond, what)                                                              \
    do {                                                                               \
        if (!(cond)) {                                                                 \
            fprintf(stderr, "FAIL: %s\n", what);                                       \
            ++failures;                                                                \
        }                                                                              \
    } while (0)

static codec_open_line_t v;

static sce_forge_codec_status_t decode(const char *text) {
    sce_forge_cursor_t c = sce_forge_cursor_init((const uint8_t *)text, strlen(text));
    return codec_open_line_decode(&c, &v);
}

int main(void) {
    uint8_t out[CODEC_OPEN_LINE_MAX_BYTES];
    size_t n = 0;
    sce_forge_cursor_t back;
    static codec_open_line_t again;

    CHECK(decode("BEGIN:VEVENT\r\nDESCRIPTION:dddddddd\r\nATTENDEE:a\r\nATTENDEE:b\r\n"
                 "CATEGORIES:p,q\r\nRESOURCES:r\r\nEND:VEVENT\r\n") == SCE_FORGE_CODEC_OK,
          "a component inside every capacity");
    CHECK(v.description_len == 8U && v.attendee_count == 2U && v.categories_count == 2U &&
              v.resources_count == 1U,
          "what it holds");
    CHECK(codec_open_line_encode_to_buf(&v, out, sizeof out, &n) == SCE_FORGE_CODEC_OK,
          "a buffer of MAX_BYTES holds what this node writes");
    back = sce_forge_cursor_init(out, n);
    CHECK(codec_open_line_decode(&back, &again) == SCE_FORGE_CODEC_OK &&
              again.description_len == 8U && again.attendee_count == 2U,
          "what is written is read back");

    CHECK(decode("BEGIN:VEVENT\r\nDESCRIPTION:ddddddddd\r\nATTENDEE:a\r\nEND:VEVENT\r\n") ==
              SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a description past its capacity, with no bound");
    CHECK(decode("BEGIN:VEVENT\r\nDESCRIPTION:d\r\nATTENDEE:a\r\nATTENDEE:b\r\nATTENDEE:c\r\n"
                 "END:VEVENT\r\n") == SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a third attendee past two held");
    CHECK(decode("BEGIN:VEVENT\r\nDESCRIPTION:d\r\nATTENDEE:a\r\nCATEGORIES:p,q,r\r\nEND:VEVENT\r\n") ==
              SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a third category past two held");
    /* A required entry that is absent is refused before a capacity, as the
     * description is here. */
    CHECK(decode("BEGIN:VEVENT\r\nATTENDEE:a\r\nATTENDEE:b\r\nATTENDEE:c\r\nEND:VEVENT\r\n") ==
              SCE_FORGE_CODEC_LINE_REQUIRED_MISSING,
          "the description absent, after a third attendee past two held");

    /* What the protocol refuses is refused first: the frame is read on past
     * what this node cannot hold. */
    CHECK(decode("BEGIN:VEVENT\r\nDESCRIPTION:ddddddddd\r\nATTENDEE:a\r\nRESOURCES:a\r\n"
                 "RESOURCES:b\r\nRESOURCES:c\r\nRESOURCES:d\r\nEND:VEVENT\r\n") ==
              SCE_FORGE_CODEC_LINE_TOO_MANY,
          "a fourth resource past its bound, after a description past its capacity");
    CHECK(decode("BEGIN:VEVENT\r\nATTENDEE:a\r\nATTENDEE:b\r\nATTENDEE:c\r\nATTENDEE:d\x01\r\n"
                 "END:VEVENT\r\n") == SCE_FORGE_CODEC_LINE_BAD_VALUE,
          "a control character in an attendee past two held");
    CHECK(decode("BEGIN:VEVENT\r\nDESCRIPTION:ddddddddd\r\nEND:VEVENT\r\n") ==
              SCE_FORGE_CODEC_LINE_REQUIRED_MISSING,
          "the attendees absent, after a description past its capacity");
    CHECK(decode("BEGIN:VEVENT\r\nATTENDEE:a\r\nCATEGORIES:p,q,,r\r\nEND:VEVENT\r\n") ==
              SCE_FORGE_CODEC_LINE_BAD_VALUE,
          "an empty category past two held");
    return failures == 0 ? 0 : 1;
}
"#;

/// C11 holds a content-line text and list the protocol states no bound of at
/// the capacity a deployment gives it (docs/adr/0077 §7): each array is sized
/// at it, a component inside it is read and written back through a buffer of
/// `..._MAX_BYTES`, and one past it is read whole, so a refusal the protocol
/// makes comes first and `CAPACITY_EXCEEDED` last, as in Rust.
#[test]
fn c11_holds_a_content_line_text_with_no_bound_at_its_capacity() {
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut opts = golden_options(Language::C11);
    opts.codec_capacities = open_line_deployment().capacities;
    let output = sce_build::compile_forge_with_imports(
        OPEN_LINE,
        sce_build::DocumentLabel::symmetric("codec_open_line"),
        Language::C11,
        dir.path(),
        &opts,
    )
    .expect("C11 holds a content-line codec at the capacities it is given");
    let header = &output.files[0].1;
    for needle in [
        "char description[8];",
        "char attendee[2][64];",
        "char categories[2][16];",
        "char resources[3][16];",
        "sce_forge_cl_property_read_string(&line, SIZE_MAX, 8U, true, v->description, &v->description_len)",
        "sce_forge_cl_property_read_strings(&line, ',', SIZE_MAX, 2U, 16U, 16U,",
    ] {
        assert!(header.contains(needle), "{needle}\n{header}");
    }
    run_c_driver(dir.path(), "codec_open_line.h", header, OPEN_LINE_C_DRIVER);
}

/// A heap node's deployment holds a field on the heap to its policy limit
/// (docs/adr/0077 §7): the capacity the deploy input gives it, refused past it
/// with `CapacityExceeded` as an inline node refuses past its array, the frame
/// read whole first; a field the protocol bounds by nothing and the deployment
/// limits by nothing grows, where an inline deployment refuses to generate it.
#[test]
fn a_heap_node_holds_a_field_to_its_policy_limit() {
    const HARNESS: &str = r#"// Injected by a_heap_node_holds_a_field_to_its_policy_limit.
#[cfg(test)]
mod tests {
    use crate::codec_open_bytes::CodecOpenBytesIn;
    use crate::codec_open_line::CodecOpenLineIn;
    use crate::codec_open_list::CodecOpenListIn;
    use crate::policy::Policy;
    use ::sce_forge_runtime::codec::{CodecError, SceCursor};

    #[test]
    fn a_list_holds_its_limit_and_refuses_past_it() {
        let two = [0x00, 0x01, 0x00, 0x02];
        let held = CodecOpenListIn::<Policy>::decode(&mut SceCursor::new(&two)).expect("two");
        assert_eq!(held.frags.len(), 2);
        let three = [0x00, 0x01, 0x00, 0x02, 0x00, 0x03];
        assert_eq!(
            CodecOpenListIn::<Policy>::decode(&mut SceCursor::new(&three)).err(),
            Some(CodecError::CapacityExceeded)
        );
    }

    #[test]
    fn a_byte_string_holds_its_limit_and_refuses_past_it() {
        let four = [0x01, b'n', 0x01, 0x02, 0x03, 0x04];
        let held = CodecOpenBytesIn::<Policy>::decode(&mut SceCursor::new(&four)).expect("four");
        assert_eq!(held.payload.len(), 4);
        let five = [0x01, b'n', 0x01, 0x02, 0x03, 0x04, 0x05];
        assert_eq!(
            CodecOpenBytesIn::<Policy>::decode(&mut SceCursor::new(&five)).err(),
            Some(CodecError::CapacityExceeded)
        );
    }

    // A text of a frame is held from the frame's view, to the limit and no
    // further: the name's length could say up to 255.
    #[test]
    fn a_text_holds_its_limit_and_refuses_past_it() {
        let two = [0x02, b'a', b'b', 0x01];
        let held = CodecOpenBytesIn::<Policy>::decode(&mut SceCursor::new(&two)).expect("two");
        assert_eq!(held.name.len(), 2);
        let three = [0x03, b'a', b'b', b'c', 0x01];
        assert_eq!(
            CodecOpenBytesIn::<Policy>::decode(&mut SceCursor::new(&three)).err(),
            Some(CodecError::CapacityExceeded)
        );
    }

    #[test]
    fn a_field_with_no_bound_and_no_limit_grows() {
        let mut wire = String::from("BEGIN:VEVENT\r\nDESCRIPTION:d\r\n");
        for n in 0..40 {
            wire.push_str(&format!("ATTENDEE:mailto:a{n}@x\r\n"));
        }
        wire.push_str("END:VEVENT\r\n");
        let held = CodecOpenLineIn::<Policy>::decode(&mut SceCursor::new(wire.as_bytes()))
            .expect("forty attendees on a heap node");
        assert_eq!(held.attendee.len(), 40);
        let past = "BEGIN:VEVENT\r\nDESCRIPTION:ddddddddd\r\nATTENDEE:a\r\nEND:VEVENT\r\n";
        assert_eq!(
            CodecOpenLineIn::<Policy>::decode(&mut SceCursor::new(past.as_bytes())).err(),
            Some(CodecError::CapacityExceeded)
        );
    }
}
"#;
    use sce_build::forge::deployment::NodeStorage;
    use sce_build::generator::Language;
    let (dir, lists) = open_lists();
    std::fs::write(dir.path().join("codec_open_bytes.scxml"), OPEN_BYTES).expect("write");
    std::fs::write(dir.path().join("codec_open_line.scxml"), OPEN_LINE).expect("write");
    let set: Vec<&str> = lists
        .iter()
        .copied()
        .chain(["codec_open_bytes.scxml", "codec_open_line.scxml"])
        .collect();
    // A list with no bound judges a frame past a capacity by its view.
    let mut opts = golden_options(Language::Rust);
    opts.views = true;
    let mut files = generate_files_for_codec_set_with(dir.path(), &set, Language::Rust, opts)
        .expect("the documents with no bound generate");
    // The narrow capacities as policy limits, and none for the attendees, which
    // the protocol bounds by nothing either.
    let mut deployment = narrow_deployment();
    deployment.name = "Policy".to_string();
    deployment.storage = NodeStorage::Heap;
    if let Some(line) = deployment.capacities.get_mut("codec_open_line") {
        line.remove("attendee");
    }
    // A limit on the name below the 255 its length's width bounds it by.
    if let Some(bytes) = deployment.capacities.get_mut("codec_open_bytes") {
        bytes.insert("name".to_string(), 2);
    }
    let paths: Vec<std::path::PathBuf> = set.iter().map(|d| dir.path().join(d)).collect();
    let refs: Vec<&std::path::Path> = paths.iter().map(|p| p.as_path()).collect();
    let output =
        sce_build::compile_rust_deployment(&refs, &deployment, &golden_options(Language::Rust))
            .expect("a heap node's deployment generates a field it gives no limit");
    let policy = output
        .files
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<String>();
    assert!(policy.contains("CappedVec<T, 2>"), "{policy}");
    assert!(policy.contains("CappedStr<8>"), "{policy}");
    assert!(policy.contains("CappedStr<2>"), "{policy}");
    assert!(policy.contains("CappedBytes<4>"), "{policy}");
    assert!(policy.contains("GrowVec<T>"), "{policy}");
    files.extend(output.files);
    files.push(("policy_harness.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "heap_policy", "test", RustcProfile::Alloc)
        .expect("a heap node holds each field to its limit");

    // The same set on an inline node, which holds the attendees in an array of
    // no size, is refused, naming them.
    deployment.storage = NodeStorage::Inline;
    match sce_build::compile_rust_deployment(&refs, &deployment, &golden_options(Language::Rust)) {
        Err(e) => assert!(
            e.to_string().contains("attendee") && e.to_string().contains("needs a capacity"),
            "{e}"
        ),
        Ok(_) => panic!("an inline node holds no field of no bound and no capacity"),
    }
}

/// A driver of the C11 forms of [`OPEN_LIST`], [`OPEN_CHAIN`] and [`OPEN_BYTES`]
/// at the capacities of [`narrow_deployment`]: two entries of each list, four
/// bytes of the payload.
const OPEN_POSITIONAL_C_DRIVER: &str = r#"#include <stdio.h>
#include <string.h>

#include "codec_open_bytes.h"
#include "codec_open_chain.h"
#include "codec_open_list.h"

static int failures = 0;
#define CHECK(cond, what)                                                              \
    do {                                                                               \
        if (!(cond)) {                                                                 \
            fprintf(stderr, "FAIL: %s\n", what);                                       \
            ++failures;                                                                \
        }                                                                              \
    } while (0)

static codec_open_list_t list;
static codec_open_chain_t chain;
static codec_open_bytes_t bytes;

int main(void) {
    static const uint8_t two[] = {0x00, 0x01, 0x00, 0x02};
    static const uint8_t three[] = {0x00, 0x01, 0x00, 0x02, 0x00, 0x03};
    /* Three entries and a byte of a fourth: the frame ends inside an entry. */
    static const uint8_t cut[] = {0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00};
    sce_forge_cursor_t c = sce_forge_cursor_init(two, sizeof two);
    CHECK(codec_open_list_decode(&c, &list) == SCE_FORGE_CODEC_OK && list.frags_len == 2U,
          "a list that fills its capacity");
    c = sce_forge_cursor_init(three, sizeof three);
    CHECK(codec_open_list_decode(&c, &list) == SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a third entry past two held");
    c = sce_forge_cursor_init(cut, sizeof cut);
    CHECK(codec_open_list_decode(&c, &list) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
          "a frame cut inside an entry, after an entry past what is held");

    /* A header, then entries {type, len, body}; a body holds at most 32. */
    static const uint8_t chain_two[] = {0x07, 0x01, 0x01, 0xaa, 0x02, 0x01, 0xbb};
    static const uint8_t chain_three[] = {0x07, 0x01, 0x01, 0xaa, 0x02, 0x01, 0xbb, 0x03, 0x01, 0xcc};
    uint8_t chain_long[10 + 2 + 40];
    memcpy(chain_long, chain_three, sizeof chain_three);
    chain_long[10] = 0x04;
    chain_long[11] = 40;
    memset(chain_long + 12, 0xdd, 40);
    c = sce_forge_cursor_init(chain_two, sizeof chain_two);
    CHECK(codec_open_chain_decode(&c, &chain) == SCE_FORGE_CODEC_OK && chain.extensions_len == 2U,
          "a chain that fills its capacity");
    c = sce_forge_cursor_init(chain_three, sizeof chain_three);
    CHECK(codec_open_chain_decode(&c, &chain) == SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a third entry past two held");
    c = sce_forge_cursor_init(chain_long, sizeof chain_long);
    CHECK(codec_open_chain_decode(&c, &chain) == SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE,
          "a body past its bound, after an entry past what is held");

    /* name_len, name, then the payload to the end. */
    static const uint8_t four[] = {0x01, 'n', 0x01, 0x02, 0x03, 0x04};
    static const uint8_t five[] = {0x01, 'n', 0x01, 0x02, 0x03, 0x04, 0x05};
    c = sce_forge_cursor_init(four, sizeof four);
    CHECK(codec_open_bytes_decode(&c, &bytes) == SCE_FORGE_CODEC_OK && bytes.payload_len == 4U,
          "a payload that fills its capacity");
    c = sce_forge_cursor_init(five, sizeof five);
    CHECK(codec_open_bytes_decode(&c, &bytes) == SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a payload past its capacity");
    return failures == 0 ? 0 : 1;
}
"#;

/// C11's positional codecs hold a list, a chain and a byte string at the
/// capacity a deployment gives them as a store after a parse (docs/adr/0077
/// §7): past it the frame is read whole, so a refusal the frame's own rules
/// make comes first and `CAPACITY_EXCEEDED` last, as Rust judges it by the
/// view.
#[test]
fn c11_reads_a_positional_frame_past_a_capacity_whole() {
    use sce_build::generator::Language;
    let (dir, lists) = open_lists();
    std::fs::write(dir.path().join("codec_open_bytes.scxml"), OPEN_BYTES).expect("write");
    let set: Vec<&str> = lists
        .iter()
        .copied()
        .chain(["codec_open_bytes.scxml"])
        .collect();
    let mut opts = golden_options(Language::C11);
    let mut capacities = narrow_deployment().capacities;
    capacities.retain(|codec, _| {
        ["codec_open_list", "codec_open_chain", "codec_open_bytes"].contains(&codec.as_str())
    });
    opts.codec_capacities = capacities;
    let files = generate_files_for_codec_set_with(dir.path(), &set, Language::C11, opts)
        .expect("C11 holds the documents at the capacities it is given");
    for (name, text) in &files {
        std::fs::write(dir.path().join(name), text).expect("write a header");
    }
    let header = |name: &str| {
        files
            .iter()
            .find(|(file, _)| file == name)
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| {
                panic!(
                    "no {name} among {:?}",
                    files.iter().map(|f| &f.0).collect::<Vec<_>>()
                )
            })
    };
    let list = header("codec_open_list.h");
    assert!(list.contains("bool _over = false;"), "{list}");
    assert!(
        list.contains("if (_over) return SCE_FORGE_CODEC_CAPACITY_EXCEEDED;"),
        "{list}"
    );
    // The entry codecs are given no capacity and hold nothing a capacity
    // sizes, so they are written as they were.
    assert!(!header("codec_repeat_elem.h").contains("_over"));
    run_c_driver(
        dir.path(),
        "codec_open_list.h",
        &list,
        OPEN_POSITIONAL_C_DRIVER,
    );
}

/// A driver of the C11 form of `codec_chain_has_tagged` held at one entry of its
/// chain of three: an entry past the one held is read into the last row, and the
/// gates after the chain are decided by the kinds of every entry read, so a frame
/// cut after the chain is refused for that and `CAPACITY_EXCEEDED` is said only of
/// a frame read whole (docs/adr/0077 §7).
const CHAIN_KINDS_C_DRIVER: &str = r#"#include <stdio.h>
#include <string.h>

#include "codec_chain_has_tagged.h"

static int failures = 0;
#define CHECK(cond, what)                                                              \
    do {                                                                               \
        if (!(cond)) {                                                                 \
            fprintf(stderr, "FAIL: %s\n", what);                                       \
            ++failures;                                                                \
        }                                                                              \
    } while (0)

static codec_chain_has_tagged_t v;

static sce_forge_codec_status_t decode(const uint8_t *frame, size_t len) {
    sce_forge_cursor_t c = sce_forge_cursor_init(frame, len);
    return codec_chain_has_tagged_decode(&c, &v);
}

int main(void) {
    /* A header, then entries {type, ctl, body} while ctl's bit 0 says another
     * follows; `priority` follows where a type-7 entry is, `checksum` where no
     * type-9 entry is. */
    static const uint8_t one[] = {0x80, 0x07, 0x00, 0x11, 0x42, 0x12, 0x34};
    /* Types 0x89, 7 and 9: the 7 is read into the row the 9 then takes. */
    static const uint8_t seven_between[] = {0x80, 0x89, 0x89, 0x81, 0x07, 0x05, 0x80, 0x09, 0x00, 0x09};
    static const uint8_t seven_between_whole[] = {0x80, 0x89, 0x89, 0x81, 0x07, 0x05,
                                                  0x80, 0x09, 0x00, 0x09, 0x42};
    /* Types 9 and 1: the 9 is read into the row the 1 then takes. */
    static const uint8_t nine_first[] = {0x80, 0x09, 0x01, 0x00, 0x01, 0x00, 0x00};
    /* The entries are a group's chain (docs/adr/0065 §6 R6b): the type-7 entry
     * and the clear `wide` select the arm that holds `priority` and `checksum`. */
    CHECK(decode(one, sizeof one) == SCE_FORGE_CODEC_OK &&
              v.entries_has_0x7_has_0x9_header_wide.kind ==
                  CODEC_CHAIN_HAS_TAGGED_ENTRIES_HAS_0X7_HAS_0X9_HEADER_WIDE_HAS0X7 &&
              v.entries_has_0x7_has_0x9_header_wide.arm.has0x7.entries.len == 1U &&
              v.entries_has_0x7_has_0x9_header_wide.arm.has0x7.priority == 0x42 &&
              v.entries_has_0x7_has_0x9_header_wide.arm.has0x7.checksum == 0x1234,
          "a chain that fills its capacity");
    CHECK(decode(seven_between, sizeof seven_between) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
          "a frame cut before the field a type-7 entry past the capacity gates");
    CHECK(decode(seven_between_whole, sizeof seven_between_whole) == SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a frame read whole past the capacity, its type-7 entry not held");
    CHECK(decode(nine_first, sizeof nine_first) == SCE_FORGE_CODEC_CAPACITY_EXCEEDED,
          "a frame read whole past the capacity, its type-9 entry not held");
    return failures == 0 ? 0 : 1;
}
"#;

/// A C11 chain held at fewer entries than its walk reads notes the kinds its
/// gates ask for of every entry it reads, held or not, as the Rust decode does
/// (docs/adr/0077 §7): the fields after it are read as the frame says, not as
/// the entries its array kept say.
#[test]
fn c11_reads_the_kinds_of_a_chain_past_its_capacity() {
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let set = [
        "codec_chain_has_tagged_entry.scxml",
        "codec_chain_has_tagged.scxml",
    ];
    for document in set {
        std::fs::copy(resource_dir().join(document), dir.path().join(document))
            .expect("copy a document");
    }
    let mut opts = golden_options(Language::C11);
    opts.codec_capacities = [(
        "codec_chain_has_tagged".to_string(),
        [("entries".to_string(), 1)].into(),
    )]
    .into();
    let files = generate_files_for_codec_set_with(dir.path(), &set, Language::C11, opts)
        .expect("C11 holds the chain at the capacity it is given");
    for (name, text) in &files {
        std::fs::write(dir.path().join(name), text).expect("write a header");
    }
    let header = files
        .iter()
        .find(|(file, _)| file == "codec_chain_has_tagged.h")
        .map(|(_, text)| text.clone())
        .unwrap_or_else(|| {
            panic!(
                "no codec_chain_has_tagged.h among {:?}",
                files.iter().map(|f| &f.0).collect::<Vec<_>>()
            )
        });
    assert!(
        header.contains(
            "if ((uint64_t)(_k_entries.data[_just].entry_type) == 7ULL) _has_entries_7 = true;"
        ),
        "{header}"
    );
    assert!(
        !header.contains("_i < out->entries_len"),
        "the decode reads the kinds off the entries it held:\n{header}"
    );
    run_c_driver(
        dir.path(),
        "codec_chain_has_tagged.h",
        &header,
        CHAIN_KINDS_C_DRIVER,
    );
}

/// Write `header` as `header_name` into `dir` beside the C program `driver`,
/// compile them as C11 with the strictest warnings and the address and
/// undefined-behaviour sanitizers, and run it: every check the driver makes
/// holds.
fn run_c_driver(dir: &std::path::Path, header_name: &str, header: &str, driver: &str) {
    std::fs::write(dir.join(header_name), header).expect("write the header");
    let source = dir.join("driver.c");
    std::fs::write(&source, driver).expect("write the driver");
    let binary = dir.join("driver");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let backends_c = project_root().join("backends/c");
    let compiled = std::process::Command::new(&cc)
        .args([
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=all",
            "-I",
        ])
        .arg(dir)
        .arg("-I")
        .arg(backends_c.join("forge-runtime/include"))
        .arg("-I")
        .arg(backends_c.join("runtime/include"))
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("the C compiler runs");
    assert!(
        compiled.status.success(),
        "the driver compiles against the generated header:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = std::process::Command::new(&binary)
        .output()
        .expect("the driver runs");
    assert!(
        run.status.success(),
        "the driver's checks hold:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// A driver of the C11 form of [`CAPPED_MAP`] held at eight bytes of its text: a
/// map past the capacity is read whole, so the refusals the map's own rules make
/// come first and `CAPACITY_EXCEEDED` last, as Rust's projection answers it
/// after its decode (docs/adr/0077 §7). A key given twice after a text past the
/// capacity is therefore the map's own refusal, `CBOR_DUPLICATE_KEY`
/// (docs/adr/0101, section 3.3), as every other lane's decode answers it before
/// a capacity is judged.
const CAPPED_MAP_C_DRIVER: &str = r#"#include <stdio.h>
#include <string.h>

#include "codec_capped_map.h"

static int failures = 0;
#define CHECK(cond, what)                                                              \
    do {                                                                               \
        if (!(cond)) {                                                                 \
            fprintf(stderr, "FAIL: %s\n", what);                                       \
            ++failures;                                                                \
        }                                                                              \
    } while (0)

static codec_capped_map_t v;

static sce_forge_codec_status_t decode(const uint8_t *frame, size_t len) {
    sce_forge_cursor_t c = sce_forge_cursor_init(frame, len);
    return codec_capped_map_decode(&c, &v);
}

int main(void) {
    /* {1: "nnnnnnnn"} and {1: "nnnnnnnnn"}. */
    static const uint8_t eight[] = {0xa1, 0x01, 0x68, 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n'};
    static const uint8_t nine[] = {0xa1, 0x01, 0x69, 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n'};
    /* {1: nine bytes that are no UTF-8 text}. */
    static const uint8_t nine_bad[] = {0xa1, 0x01, 0x69, 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n', 0xff};
    /* {1: "nnnnnnnnn", 1: "n"}: a key given twice. */
    static const uint8_t twice[] = {0xa2, 0x01, 0x69, 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n', 0x01, 0x61, 'n'};
    /* {2: "nnnnnnnnn", 3: 0}: keys the codec skips, and the text's key absent. */
    static const uint8_t absent[] = {0xa2, 0x02, 0x69, 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n', 'n', 0x03, 0x00};
    CHECK(decode(eight, sizeof eight) == SCE_FORGE_CODEC_OK && v.note_len == 8U, "a text that fills its capacity");
    CHECK(decode(nine, sizeof nine) == SCE_FORGE_CODEC_CAPACITY_EXCEEDED, "a text past its capacity");
    CHECK(decode(nine_bad, sizeof nine_bad) == SCE_FORGE_CODEC_INVALID_UTF8,
          "a text past its capacity that is no UTF-8 text");
    CHECK(decode(twice, sizeof twice) == SCE_FORGE_CODEC_CBOR_DUPLICATE_KEY,
          "a key given twice, after a text past its capacity");
    CHECK(decode(absent, sizeof absent) == SCE_FORGE_CODEC_CBOR_REQUIRED_KEY_MISSING, "the text's key absent");
    CHECK(decode(nine, sizeof nine - 1U) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
          "a text past its capacity and past the input");
    return failures == 0 ? 0 : 1;
}
"#;

/// C11 holds a map's text in an array of the bound its type states, or of the
/// smaller capacity it is given, and refuses a text past the capacity apart from
/// one past the bound (docs/adr/0077 §7). A deployment that gives the text no
/// capacity holds it at its bound.
#[test]
fn c11_holds_a_cbor_text_at_its_bound_or_the_capacity_it_is_given() {
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("codec_capped_map.scxml");
    std::fs::write(&path, CAPPED_MAP).expect("write");
    let compile = |language: Language, opts: sce_build::ForgeCompileOptions| {
        sce_build::compile_forge_with_imports(
            CAPPED_MAP,
            sce_build::DocumentLabel::symmetric("codec_capped_map"),
            language,
            dir.path(),
            &opts,
        )
    };
    let at_bound = compile(Language::C11, golden_options(Language::C11))
        .expect("C11 holds a text at the bound its type states");
    let at_bound = &at_bound.files[0].1;
    assert!(at_bound.contains("char note[64];"), "{at_bound}");
    let mut held = golden_options(Language::C11);
    held.codec_capacities = [(
        "codec_capped_map".to_string(),
        [("note".to_string(), 8)].into(),
    )]
    .into();
    let header = compile(Language::C11, held).expect("C11 holds a capacity it is given");
    let header = &header.files[0].1;
    assert!(header.contains("char note[8];"), "{header}");
    // The largest frame this node writes holds the text at its capacity: the
    // map head, the key, and a text of eight bytes behind its one-byte head.
    assert!(
        header.contains("#define CODEC_CAPPED_MAP_MAX_BYTES 11U"),
        "{header}"
    );
    assert!(
        header.contains(
            "sce_forge_codec_note_capacity(sce_forge_cbor_read_text(&c, 64U, 8, v->note, &v->note_len), &over);"
        ),
        "{header}"
    );
    run_c_driver(
        dir.path(),
        "codec_capped_map.h",
        header,
        CAPPED_MAP_C_DRIVER,
    );

    let deployment = sce_build::forge::deployment::RustDeployment {
        name: "Bare".to_string(),
        source: "deploy.yaml".to_string(),
        ..Default::default()
    };
    sce_build::compile_rust_deployment(
        &[path.as_path()],
        &deployment,
        &golden_options(Language::Rust),
    )
    .unwrap_or_else(|e| panic!("a deployment holds a bounded text at its bound: {e}"));
}

/// What has no bound compiles on the heap-free tier (docs/adr/0077 §7): with no
/// allocator the default profile is `Inline`, which holds no such field, so the
/// default profile's `try_into_owned` is written only for a codec `Inline`
/// holds, and every other item compiles; the lent form borrows a byte string at
/// `Inline`, and a deployment stores each field at its capacity.
#[test]
fn what_has_no_bound_compiles_on_the_heap_free_tier() {
    const PROBE: &str = r#"// Injected by what_has_no_bound_compiles_on_the_heap_free_tier.
use crate::codec_open_bytes::{CodecOpenBytes, CodecOpenBytesIn};
use crate::codec_open_chain::CodecOpenChainIn;
use crate::codec_open_list::CodecOpenListIn;
use crate::codec_open_line::CodecOpenLineIn;
use crate::narrow::Narrow;
use ::sce_forge_runtime::codec::SceCursor;

/// How many bytes and entries each form held of `frame`.
pub fn probe(frame: &[u8]) -> usize {
    let lent = CodecOpenBytes::decode(&mut SceCursor::new(frame)).map_or(0, |v| v.payload.len());
    let held = CodecOpenBytesIn::<Narrow>::decode(&mut SceCursor::new(frame))
        .map_or(0, |v| v.payload.as_bytes().len());
    let chain = CodecOpenChainIn::<Narrow>::decode(&mut SceCursor::new(frame))
        .map_or(0, |v| v.extensions.len());
    let list = CodecOpenListIn::<Narrow>::decode(&mut SceCursor::new(frame))
        .map_or(0, |v| v.frags.len());
    let line = CodecOpenLineIn::<Narrow>::decode(&mut SceCursor::new(frame))
        .map_or(0, |v| v.description.as_str().len() + v.attendee.as_slice().len());
    lent + held + chain + list + line
}
"#;
    use sce_build::generator::Language;
    let (dir, lists) = open_lists();
    std::fs::write(dir.path().join("codec_open_bytes.scxml"), OPEN_BYTES).expect("write");
    std::fs::write(dir.path().join("codec_open_line.scxml"), OPEN_LINE).expect("write");
    let set: Vec<&str> = lists
        .iter()
        .copied()
        .chain(["codec_open_bytes.scxml", "codec_open_line.scxml"])
        .collect();
    let mut opts = golden_options(Language::Rust);
    opts.views = true;
    let mut files = generate_files_for_codec_set_with(dir.path(), &set, Language::Rust, opts)
        .expect("the documents with no bound generate");
    let paths: Vec<std::path::PathBuf> = set.iter().map(|d| dir.path().join(d)).collect();
    let refs: Vec<&std::path::Path> = paths.iter().map(|p| p.as_path()).collect();
    let output = sce_build::compile_rust_deployment(
        &refs,
        &narrow_deployment(),
        &golden_options(Language::Rust),
    )
    .expect("the deployment generates");
    files.extend(output.files);
    files.push(("open_probe.rs".to_string(), PROBE.to_string()));
    rustc_run_generated_set(files, "open_no_alloc", "build", RustcProfile::NoAlloc)
        .expect("what has no bound compiles with no allocator");
}

/// A field's place in the document is its place on the wire, whichever element
/// declares it. Read a `<data>` before every `<sce:flags>`, and a codec that
/// mixes them decodes its header from the frame's second byte with no error.
#[test]
fn a_codec_reads_its_fields_in_the_order_the_document_writes_them() {
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="mixed_elements">
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="1"/>
    </sce:flags>
    <data id="len" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="tail" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;
    let output = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("mixed_elements"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("a codec may mix the elements that declare its fields");
    let code = output
        .files
        .iter()
        .map(|(_, code)| code.as_str())
        .collect::<String>();
    let at = |field: &str| {
        code.find(&format!("    pub {field}: u8,"))
            .unwrap_or_else(|| panic!("no field `{field}`:\n{code}"))
    };
    assert!(
        at("header") < at("len") && at("len") < at("tail"),
        "the fields are not in document order:\n{code}"
    );
}

/// What a node does past what it holds is the deployment's (docs/adr/0077 §7),
/// so a chain's document states no policy for it. The grammar refuses a
/// document that still does, whatever the policy says: ignoring `truncate`
/// would give its author a chain that refuses where they asked it to drop.
#[test]
fn a_chain_states_no_policy_for_what_a_node_cannot_hold() {
    for policy in ["reject", "truncate", "diagnostic-event"] {
        let scxml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="stated_policy">
  <sce:import src="codec_tlv_entry.scxml" kind="codec" as="codec_tlv_entry"/>
  <datamodel>
    <sce:field id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="codec_tlv_entry" sce:byte="1"
                   max-depth="4" on-overflow="{policy}"/>
  </datamodel>
</scxml>"#
        );
        let result = sce_build::compile_forge_with_imports(
            &scxml,
            sce_build::DocumentLabel::symmetric("stated_policy"),
            sce_build::generator::Language::Rust,
            &resource_dir(),
            &sce_build::ForgeCompileOptions::default(),
        );
        let err = match result {
            Ok(_) => panic!("a chain stating on-overflow=\"{policy}\" compiled"),
            Err(e) => e,
        };
        assert!(
            err.error.to_string().contains("on-overflow"),
            "the refusal must name the attribute; got: {:?}",
            err.error
        );
    }
}

/// RFC §synth-5-B B3 MCU gate: a codec with `sce:dma-burst-align` on any
/// field rejects when targeting cpp via the existing codec-content
/// MCU mechanism (mirrors TLV chain). The diagnostic kind name folds
/// the codec identifier + the MCU-only-features marker.
#[test]
fn forge_codec_dma_aligned_rejects_on_cpp() {
    use sce_build::forge::error::{ForgeError, GenerateError};

    let scxml_path = resource_dir().join("codec_dma_aligned_basic.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("Cannot read codec_dma_aligned_basic.scxml");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_dma_aligned_basic"),
        sce_build::generator::Language::Cpp,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "codec containing sce:dma-burst-align must reject on Cpp via \
             codegen/mcu-class-kind-on-non-mcu-language"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Generate(boxed)
                if matches!(
                    boxed.as_ref(),
                    GenerateError::CodegenMcuClassKindOnNonMcuLanguage { language, .. }
                        if language == "cpp"
                )
        ),
        "must surface CodegenMcuClassKindOnNonMcuLanguage targeting cpp; got: {:?}",
        err.error
    );
}

/// The same gate on Swift: DMA alignment is a sub-feature only an MCU-class backend writes, so
/// Swift answers the typed diagnostic the other non-MCU backends do, and not a refusal by name of
/// a construct it has yet to lower.
#[test]
fn forge_codec_dma_aligned_rejects_on_swift() {
    use sce_build::forge::error::{ForgeError, GenerateError};

    let scxml_path = resource_dir().join("codec_dma_aligned_basic.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("Cannot read codec_dma_aligned_basic.scxml");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_dma_aligned_basic"),
        sce_build::generator::Language::Swift,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "codec containing sce:dma-burst-align must reject on Swift via \
             codegen/mcu-class-kind-on-non-mcu-language"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Generate(boxed)
                if matches!(
                    boxed.as_ref(),
                    GenerateError::CodegenMcuClassKindOnNonMcuLanguage { language, .. }
                        if language == "swift"
                )
        ),
        "must surface CodegenMcuClassKindOnNonMcuLanguage targeting swift; got: {:?}",
        err.error
    );
}

/// RFC §synth-5-B B3: misaligned `sce:byte` rejects with
/// `codec/dma-alignment-unsatisfiable` (e.g. byte=33 against
/// burst-align=32). The reason string names both numbers and the
/// closest aligned offsets so the author sees the repair direction.
#[test]
fn forge_codec_dma_misaligned_byte_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="misaligned">
  <datamodel>
    <sce:field id="msg_id"   sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="aligned_payload" sce:type="bytes" sce:byte="33"
               sce:bit-size="tail" sce:max-size="32"
               sce:dma-burst-align="32"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("misaligned"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "byte=33 with burst-align=32 must reject with \
             codec/dma-alignment-unsatisfiable"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::CodecDmaAlignmentUnsatisfiable {
                        codec, field, burst_align: 32, ..
                    } if codec == "misaligned" && field == "aligned_payload"
                )
        ),
        "must surface CodecDmaAlignmentUnsatisfiable naming codec + field + burst_align; got: {:?}",
        err.error
    );
}

/// RFC §synth-5-B B3 "fixed-offset positions only — no VLE-
/// following alignment": a `sce:dma-burst-align` field after any
/// variable-length predecessor (vle here) rejects with the same
/// diagnostic. The reason names the offending predecessor + its
/// bit-size kind so the repair is unambiguous.
#[test]
fn forge_codec_dma_after_vle_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="vle_then_dma">
  <datamodel>
    <sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="aligned_payload" sce:type="bytes" sce:byte="32"
               sce:bit-size="tail" sce:max-size="32"
               sce:dma-burst-align="32"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("vle_then_dma"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "sce:dma-burst-align after a vle field must reject with \
             codec/dma-alignment-unsatisfiable"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::CodecDmaAlignmentUnsatisfiable {
                        codec, field, burst_align: 32, reason,
                    } if codec == "vle_then_dma"
                        && field == "aligned_payload"
                        && reason.contains("vle")
                        && reason.contains("'value'")
                )
        ),
        "reason must name the offending predecessor + its bit-size; got: {:?}",
        err.error
    );
}

/// RFC §synth-5-B B3: non-power-of-2 burst-align value (3, 5, ...) rejects
/// with the generic `validation/invalid-attribute` slot — the repair
/// is text-level (pick a power of 2). v0: 0 also rejects (alignment
/// to a 0-byte boundary is meaningless).
#[test]
fn forge_codec_dma_non_power_of_two_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="bad_align">
  <datamodel>
    <sce:field id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="aligned_payload" sce:type="bytes" sce:byte="3"
               sce:bit-size="tail" sce:max-size="32"
               sce:dma-burst-align="3"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("bad_align"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "sce:dma-burst-align=\"3\" must reject with \
             validation/attribute-rule-violated"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::AttributeRuleViolated { attr, value, .. }
                        if attr == "sce:dma-burst-align" && value == "3"
                )
        ),
        "must surface ValidationError::AttributeRuleViolated naming dma-burst-align + 3; got: {:?}",
        err.error
    );
}

/// RFC §synth-5-B B2: `codec/repeat-count-refs-later-field` build-time check —
/// a `<sce:repeat sce:count="num_frags">` whose `num_frags` field is
/// declared *after* the repeat must reject so the streaming decoder
/// never reaches the loop without a value to count against. The
/// rejection names the codec, the offending repeat field, and the
/// unresolved count target.
#[test]
fn forge_codec_repeat_forward_count_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="forward_count">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="codec_repeat_elem"/>
  <datamodel>
    <sce:repeat id="frags" type="codec_repeat_elem" sce:byte="0"
                count="num_frags" max-count="32"/>
    <sce:field id="num_frags" sce:type="uint8" sce:byte="64" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("forward_count"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "forward-reference of <sce:repeat sce:count=\"...\"> must reject \
             with codec/repeat-count-refs-later-field"
        ),
        Err(e) => e,
    };
    let inner = err.error;
    assert!(
        matches!(
            inner,
            ForgeError::Validation(ref boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::CodecRepeatCountRefsLaterField {
                        field, refers_to, ..
                    } if field == "frags" && refers_to == "num_frags"
                )
        ),
        "must surface as ValidationError::CodecRepeatCountRefsLaterField with the offending repeat and count target; got: {inner:?}"
    );
}

/// RFC §synth-5-B co-gating contract — repeat-with-present-if. A gated
/// `<sce:repeat sce:count="X" sce:present-if="P"/>` requires the count
/// source `X` to be readable wherever the repeat runs, which holds in
/// two accepted cases: `X` co-gated with the IDENTICAL predicate `P`, OR
/// `X` unconditional (always on the wire, decoded before the repeat — the
/// ordering validator enforces count-before-repeat). A count gated by a
/// DIFFERENT predicate than the repeat is rejected with
/// `validation/invalid-attribute`.
///
/// Case 1: count field has NO present-if (unconditional) — ACCEPTED.
/// The count is always on the wire and read before the gated repeat, so
/// the decoder drives the loop off a plain count load (no Option unwrap).
/// Mirrors zenoh `LinkState.link_weights` (count borrowed from the
/// unconditional `links`). Was rejected before the unconditional-count
/// lift; the `codec_repeat_unconditional_count` fixture is the full
/// round-trip companion.
#[test]
fn forge_codec_repeat_present_if_unconditional_count_accepts() {
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="cogating_unconditional">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="codec_repeat_elem"/>
  <datamodel>
    <sce:flags id="carrier" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_list" bit="0"/>
    </sce:flags>
    <sce:field id="num_elems" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:repeat id="elems" type="codec_repeat_elem" sce:byte="2"
                count="num_elems" max-count="32"
                sce:present-if="carrier.has_list"/>
  </datamodel>
</scxml>"#;
    sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("cogating_unconditional"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("an unconditional count source for a gated repeat must be accepted");
}

/// Case 2: count field has a DIFFERENT present-if predicate
/// (predicate identity mismatch). Same gate vs. different gate is the
/// most subtle authoring mistake — the wire would still parse but the
/// presence semantics would diverge between count and repeat.
#[test]
fn forge_codec_repeat_present_if_count_predicate_mismatch_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="cogating_mismatch">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="codec_repeat_elem"/>
  <datamodel>
    <sce:flags id="carrier" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_list"  bit="0"/>
      <sce:flag name="has_count" bit="1"/>
    </sce:flags>
    <sce:field id="num_elems" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="carrier.has_count"/>
    <sce:repeat id="elems" type="codec_repeat_elem" sce:byte="2"
                count="num_elems" max-count="32"
                sce:present-if="carrier.has_list"/>
  </datamodel>
</scxml>"#;
    let err = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("cogating_mismatch"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect_err("must reject co-gating contract violation");
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "sce:present-if")
        ),
        "must surface as AttributeRuleViolated on sce:present-if; got: {:?}",
        err.error
    );
}

/// Case 3: the repeat is UNCONDITIONAL but its count source is gated. An
/// always-present repeat would be decoded with no count when the gate is
/// off — the inverse of the accepted unconditional-count shape. Without
/// this check the decoder would read the gated count (an Option) as a
/// plain value and emit code that fails downstream
/// (`feedback_byte_goldens_not_compile`); reject it at codegen time.
#[test]
fn forge_codec_repeat_unconditional_with_gated_count_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="gated_count_ungated_repeat">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="codec_repeat_elem"/>
  <datamodel>
    <sce:flags id="carrier" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_count" bit="0"/>
    </sce:flags>
    <sce:field id="num_elems" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="carrier.has_count"/>
    <sce:repeat id="elems" type="codec_repeat_elem" sce:byte="2"
                count="num_elems" max-count="32"/>
  </datamodel>
</scxml>"#;
    let err = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("gated_count_ungated_repeat"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect_err("an unconditional repeat with a gated count must be rejected");
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "sce:present-if")
        ),
        "must surface as AttributeRuleViolated on sce:present-if; got: {:?}",
        err.error
    );
}

/// The co-gating contract of a length-ref field's length. The rule
/// of a repeat's count, for the sibling `sce:length-field` names: a gated
/// length must gate the field it measures with the IDENTICAL predicate, so
/// the decode reads the length as the value its local holds under the one test
/// of that value, and no frame reaches an unwrap of an absent length.
///
/// Case 1: the identical predicate on both — ACCEPTED.
#[test]
fn forge_codec_length_present_if_identical_predicate_accepts() {
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="length_cogated">
  <datamodel>
    <sce:flags id="carrier" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_body" bit="0"/>
      <sce:flag name="has_len"  bit="1"/>
    </sce:flags>
    <sce:field id="body_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="carrier.has_body"/>
    <sce:field id="body" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="body_len" sce:max-size="8"
               sce:present-if="carrier.has_body"/>
  </datamodel>
</scxml>"#;
    sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("length_cogated"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("a length gated as the field it measures must be accepted");
}

/// Case 2: the length gated by a DIFFERENT predicate than the field: the
/// field could be on the wire with no length to read it by.
#[test]
fn forge_codec_length_present_if_predicate_mismatch_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="length_mismatch">
  <datamodel>
    <sce:flags id="carrier" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_body" bit="0"/>
      <sce:flag name="has_len"  bit="1"/>
    </sce:flags>
    <sce:field id="body_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="carrier.has_len"/>
    <sce:field id="body" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="body_len" sce:max-size="8"
               sce:present-if="carrier.has_body"/>
  </datamodel>
</scxml>"#;
    let err = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("length_mismatch"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect_err("a length gated apart from the field it measures must be rejected");
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, ref rule, .. }
                    if attr == "sce:present-if" && rule.contains("length source field 'body_len'"))
        ),
        "must surface as AttributeRuleViolated on sce:present-if naming the length; got: {:?}",
        err.error
    );
}

/// Case 3: the field UNCONDITIONAL, its length gated: an always-present field
/// would be read with no length when the gate is off.
#[test]
fn forge_codec_length_gated_for_an_unconditional_field_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="length_gated_field_not">
  <datamodel>
    <sce:flags id="carrier" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_body" bit="0"/>
      <sce:flag name="has_len"  bit="1"/>
    </sce:flags>
    <sce:field id="body_len" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="carrier.has_len"/>
    <sce:field id="body" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="body_len" sce:max-size="8"/>
  </datamodel>
</scxml>"#;
    let err = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("length_gated_field_not"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect_err("an unconditional field with a gated length must be rejected");
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, ref rule, .. }
                    if attr == "sce:present-if" && rule.contains("an unconditional field"))
        ),
        "must surface as AttributeRuleViolated on sce:present-if; got: {:?}",
        err.error
    );
}

// ── RFC §synth-5-B dotted-path length-field parser-validation rejects ──
//
// Mirrors present-if's reject coverage (forward-reference,
// non-flags-bearing carrier, missing flag, single-bit flag rejected
// for length-source semantics). Every failure folds into the
// generic `validation/attribute-rule-violated` (no new diagnostic).

/// Forward-reference: carrier declared AFTER the length-ref payload.
/// Streaming decoder cannot read the carrier byte before reaching the
/// payload, so codegen must reject at parse time.
#[test]
fn forge_codec_length_field_dotted_forward_ref_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="forward_ref">
  <datamodel>
    <sce:field id="payload" sce:type="bytes" sce:byte="0" sce:bit-size="length-ref"
               sce:length-field="hdr.payload_len" sce:max-size="15"/>
    <sce:flags id="hdr" sce:type="uint8" sce:byte="64" sce:bit-size="8">
      <sce:flag name="payload_len" bit="4" width="4"/>
    </sce:flags>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("forward_ref"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "forward-reference of dotted-path length-field must reject with validation/attribute-rule-violated"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::AttributeRuleViolated { attr, .. } if attr == "sce:length-field"
                )
        ),
        "must surface as AttributeRuleViolated on sce:length-field; got: {:?}",
        err.error
    );
}

/// Single-bit flag rejected: width=1 only ever carries 0 or 1, which is
/// the present-if grammar's domain (bit-test), not the length-field
/// grammar's (value-extract). Forces authors to declare a multi-bit
/// flag when they want a length source.
#[test]
fn forge_codec_length_field_dotted_single_bit_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="single_bit_len">
  <datamodel>
    <sce:flags id="hdr" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="one_bit" bit="0"/>
    </sce:flags>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="hdr.one_bit" sce:max-size="15"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("single_bit_len"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "single-bit flag (width=1) must reject as length source; that's the present-if grammar's domain"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::AttributeRuleViolated { attr, rule, .. }
                        if attr == "sce:length-field" && rule.contains("multi-bit")
                )
        ),
        "must mention multi-bit requirement; got: {:?}",
        err.error
    );
}

/// Non-flags-bearing carrier: dotted-path LHS must be a `<sce:flags>`
/// container, not a plain `<sce:field>`.
#[test]
fn forge_codec_length_field_dotted_non_flags_carrier_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="plain_carrier">
  <datamodel>
    <sce:field id="hdr" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="hdr.bogus" sce:max-size="15"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("plain_carrier"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("dotted-path against a non-flags-bearing carrier must reject"),
        Err(e) => e,
    };
    assert!(
        matches!(
            &err.error,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::AttributeRuleViolated { attr, rule, .. }
                        if attr == "sce:length-field" && rule.contains("flags-bearing")
                )
        ),
        "must mention flags-bearing requirement; got: {:?}",
        err.error
    );
}

// ── RFC §synth-5-B test-vector primitive (B2-test-vector prep) ─────
// `<sce:test-vector hex value/>` parses into AlgorithmModel.test_vectors
// for sce:kind="algorithm" only. Multi-field codec test vectors defer
// to B5 alongside the Zenoh msg-set authoring; v1 rejects test-vector
// declarations under any other kind so the deferral is explicit and
// authors don't silently lose oracle coverage. The four tests below
// pin (1) the positive parse path, (2) the kind-gate rejection, and
// (3+4) the two attribute-text-level malformations that reuse the
// generic validation/invalid-attribute slot.

/// Positive: an algorithm with a single `<sce:test-vector>` parses
/// cleanly into the IR. Verifies the canonical RFC §synth-5-B example
/// (CRC16-CCITT-FALSE: "123456789" → 0x29B1) round-trips through the
/// hex decoder and the integer literal parser, and that the source
/// line of the element is preserved for future per-backend test
/// function naming.
#[test]
fn forge_algorithm_test_vector_parses() {
    use sce_build::forge::model::{ForgeDocument, TestVectorValue};
    use sce_build::forge::parser::parse_forge;
    use sce_build::DocumentLabel;

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="crc_oracle">
  <sce:signature>
    <sce:param name="data" type="bytes[256]"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="0xFFFF"/>
  </sce:body>
  <sce:test-vector hex="313233343536373839" value="0x29B1"/>
</scxml>"#;

    let doc = parse_forge(scxml, DocumentLabel::symmetric("crc_oracle"))
        .expect("algorithm with <sce:test-vector> must parse cleanly")
        .expect("fixture is sce:kind=\"algorithm\"");
    let alg = match doc {
        ForgeDocument::Algorithm(m) => m,
        other => panic!("expected Algorithm doc, got {:?}", other.kind()),
    };

    assert_eq!(
        alg.test_vectors.len(),
        1,
        "fixture declares one <sce:test-vector>"
    );
    let tv = &alg.test_vectors[0];
    assert_eq!(
        tv.args.len(),
        1,
        "`hex` hands the one byte-string parameter its argument"
    );
    assert_eq!(tv.args[0].param, "data");
    assert_eq!(
        tv.args[0].value,
        TestVectorValue::Bytes(vec![0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39]),
        "hex='313233343536373839' decodes to ASCII '123456789' bytes"
    );
    assert_eq!(
        tv.value,
        TestVectorValue::Uint(0x29B1),
        "value='0x29B1' parses as Uint(0x29B1) for uint16 return type"
    );
    assert!(
        tv.source_line >= 1,
        "source_line tracks the SCXML row of the <sce:test-vector> element"
    );
}

/// RFC §synth-5-B test-vector positive: a codec with multiple `<sce:test-vector>`
/// rows parses cleanly into the IR. Pins the field-name resolution
/// (must match a declared `<sce:field>`), the per-type literal
/// dispatch (uint integer + bytes hex), and the source_line tracking.
#[test]
fn forge_codec_test_vector_parses() {
    use sce_build::forge::model::{DecodedFieldValue, DecodedValue, ForgeDocument};
    use sce_build::forge::parser::parse_forge;
    use sce_build::DocumentLabel;

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="frame_oracle">
  <datamodel>
    <sce:field id="sn" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="tail" sce:max-size="32"/>
  </datamodel>
  <sce:test-vector hex="01cafe">
    <sce:decoded field="sn" value="1"/>
    <sce:decoded field="payload" hex="cafe"/>
  </sce:test-vector>
</scxml>"#;

    let doc = parse_forge(scxml, DocumentLabel::symmetric("frame_oracle"))
        .expect("codec with <sce:test-vector> must parse cleanly")
        .expect("fixture is sce:kind=\"codec\"");
    let codec = match doc {
        ForgeDocument::Codec(m) => m,
        other => panic!("expected Codec doc, got {:?}", other.kind()),
    };

    assert_eq!(
        codec.test_vectors.len(),
        1,
        "fixture declares one <sce:test-vector>"
    );
    let tv = &codec.test_vectors[0];
    assert_eq!(tv.hex, vec![0x01, 0xCA, 0xFE]);
    let DecodedValue::Plain { fields } = &tv.decoded;
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].name, "sn");
    assert!(matches!(fields[0].value, DecodedFieldValue::Uint(1)));
    assert_eq!(fields[1].name, "payload");
    assert!(matches!(&fields[1].value, DecodedFieldValue::Bytes(bs) if bs == &vec![0xCA, 0xFE]));
}

/// RFC §synth-5-B test-vector negative: `<sce:decoded field="...">` referencing a
/// field id that does not exist in the codec rejects with the
/// generic `validation/invalid-attribute` slot — the repair stays
/// attribute-text-level so no new diagnostic warranted.
#[test]
fn forge_codec_test_vector_unknown_field_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="frame_oracle">
  <datamodel>
    <sce:field id="reason" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
  <sce:test-vector hex="01">
    <sce:decoded field="bogus" value="1"/>
  </sce:test-vector>
</scxml>"#;

    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("frame_oracle"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "<sce:decoded field=\"bogus\"> must reject — bogus is not a declared codec field"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::InvalidAttribute { ref attr, .. } if attr == "field")
        ),
        "must surface as ValidationError::InvalidAttribute targeting `field`; got: {:?}",
        err.error
    );
}

/// Negative: `<sce:test-vector>` declared under `sce:kind="codec"` (or
/// any non-algorithm kind) rejects with the typed
/// `algorithm/test-vector-unsupported-kind` diagnostic so the v1
/// algorithm-only restriction is explicit at parse time. Multi-field
/// non-supported kinds (filter / transform / lookup / etc.) cannot
/// host a hex-bytes round-trip oracle in v1 — the parser-side gate
/// keeps the rejection anchored at the offending element rather
/// than letting it leak into codegen. With `<sce:test-vector>`
/// support landed for codec, this test rotates from "codec rejects" to
/// "filter still rejects" as the canary for the kind-allowlist gate.
#[test]
fn forge_test_vector_on_filter_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    use sce_build::forge::model::ForgeKind;

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="filter" name="session_filter">
  <datamodel>
    <data id="rawSignal" sce:type="float64" sce:direction="in"/>
    <data id="smoothed" sce:type="float64" sce:direction="out"
          sce:filter="low-pass" sce:alpha="0.1"/>
  </datamodel>
  <sce:test-vector hex="01" value="0x01"/>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("session_filter"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "<sce:test-vector> under sce:kind=\"filter\" must reject \
             with algorithm/test-vector-unsupported-kind"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::TestVectorUnsupportedKind {
                        ref name, kind: ForgeKind::Filter,
                    } if name == "session_filter"
                )
        ),
        "must surface as ValidationError::TestVectorUnsupportedKind naming the document and the rejected kind; got: {:?}",
        err.error
    );
}

/// Negative: malformed `hex` (odd-length) reuses the generic
/// `validation/attribute-rule-violated` slot — the repair stays
/// attribute-text-level (fix the hex string), no new diagnostic
/// variant warranted.
#[test]
fn forge_test_vector_invalid_hex_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    use sce_build::forge::parser::parse_forge;
    use sce_build::DocumentLabel;

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="crc_oracle">
  <sce:signature>
    <sce:param name="data" type="bytes[256]"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="0xFFFF"/>
  </sce:body>
  <sce:test-vector hex="ABC" value="0x29B1"/>
</scxml>"#;

    let err = parse_forge(scxml, DocumentLabel::symmetric("crc_oracle"))
        .expect_err("odd-length hex must reject");
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "hex")
        ),
        "odd-length hex must surface as AttributeRuleViolated on attr='hex'; got: {:?}",
        err.error
    );
}

/// Negative: malformed `value` literal (non-numeric on integer return
/// type) reuses `validation/attribute-rule-violated`. Same rationale as
/// the hex case — repair stays attribute-text-level.
#[test]
fn forge_test_vector_invalid_value_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    use sce_build::forge::parser::parse_forge;
    use sce_build::DocumentLabel;

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="crc_oracle">
  <sce:signature>
    <sce:param name="data" type="bytes[256]"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="0xFFFF"/>
  </sce:body>
  <sce:test-vector hex="01" value="not_a_number"/>
</scxml>"#;

    let err = parse_forge(scxml, DocumentLabel::symmetric("crc_oracle"))
        .expect_err("non-numeric value on integer return type must reject");
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "value")
        ),
        "non-numeric value must surface as AttributeRuleViolated on attr='value'; got: {:?}",
        err.error
    );
}

/// The algorithm document a test-vector refusal below is judged in: `params`
/// and `ret` the signature's children, `body` its body, `rows` what follows
/// it.
fn vector_document(params: &str, ret: &str, body: &str, rows: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="vector_oracle" version="1.0">
  <sce:signature>
    {params}
    {ret}
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
  {rows}
</scxml>"#
    )
}

/// What `check` says of `document`: the validation error it refuses it with.
fn vector_refusal(document: &str) -> sce_build::forge::error::ValidationError {
    use sce_build::forge::error::ForgeError;
    let err = sce_build::forge::parser::parse_forge(
        document,
        sce_build::DocumentLabel::symmetric("vector_oracle"),
    )
    .expect_err("the row must be refused where the document is read");
    match err.error {
        ForgeError::Validation(boxed) => *boxed,
        other => panic!("expected a validation error, got {other:?}"),
    }
}

/// The `attr` and `rule` of an `AttributeRuleViolated` on `element`.
fn vector_rule(error: sce_build::forge::error::ValidationError, element: &str) -> (String, String) {
    use sce_build::forge::error::ValidationError;
    match error {
        ValidationError::AttributeRuleViolated {
            element: on,
            attr,
            rule,
            ..
        } if on == element => (attr, rule),
        other => panic!("expected AttributeRuleViolated on {element}, got {other:?}"),
    }
}

/// A row hands each parameter its argument by name, `<sce:given>`, in any
/// order, and the row holds them in the signature's order, each read by its
/// parameter's type; the expected value is read by the return's.
#[test]
fn forge_algorithm_test_vector_given_binds_each_parameter_by_name() {
    use sce_build::forge::model::{ForgeDocument, TestVectorValue};
    let document = vector_document(
        r#"<sce:param name="now" type="uint32"/>
    <sce:param name="data" type="bytes[256]"/>
    <sce:param name="label" type="string[256]"/>
    <sce:param name="armed" type="bool"/>"#,
        r#"<sce:return type="bytes[4]"/>"#,
        r#"<sce:var name="out" type="bytes[4]"/>
    <sce:return expr="out"/>"#,
        r#"<sce:test-vector value="0A0B">
    <sce:given param="armed" value="true"/>
    <sce:given param="label" value="K-A."/>
    <sce:given param="data" value="0102"/>
    <sce:given param="now" value="0x10"/>
  </sce:test-vector>"#,
    );
    let doc = sce_build::forge::parser::parse_forge(
        &document,
        sce_build::DocumentLabel::symmetric("vector_oracle"),
    )
    .expect("a row that gives every parameter parses")
    .expect("the document is an algorithm");
    let ForgeDocument::Algorithm(alg) = doc else {
        panic!("expected an algorithm");
    };
    let row = &alg.test_vectors[0];
    let params: Vec<&str> = row.args.iter().map(|a| a.param.as_str()).collect();
    assert_eq!(
        params,
        ["now", "data", "label", "armed"],
        "the signature's order"
    );
    assert_eq!(row.args[0].value, TestVectorValue::Uint(0x10));
    assert_eq!(
        row.args[0].value_text, "0x10",
        "a number keeps its spelling"
    );
    assert_eq!(row.args[1].value, TestVectorValue::Bytes(vec![0x01, 0x02]));
    assert_eq!(row.args[2].value, TestVectorValue::Text("K-A.".into()));
    assert_eq!(row.args[3].value, TestVectorValue::Bool(true));
    assert_eq!(row.value, TestVectorValue::Bytes(vec![0x0A, 0x0B]));
}

/// A `<sce:given>` that names no parameter, or names one a second time, is
/// refused on its `param`.
#[test]
fn forge_algorithm_test_vector_given_names_each_declared_parameter_once() {
    let params = r#"<sce:param name="a" type="uint8"/>"#;
    let ret = r#"<sce:return type="uint8"/>"#;
    let body = r#"<sce:return expr="a"/>"#;
    let unknown = vector_document(
        params,
        ret,
        body,
        r#"<sce:test-vector value="1"><sce:given param="b" value="1"/></sce:test-vector>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&unknown), "sce:given");
    assert_eq!(attr, "param");
    assert!(rule.contains("declares no parameter `b`"), "{rule}");
    let twice = vector_document(
        params,
        ret,
        body,
        r#"<sce:test-vector value="1">
    <sce:given param="a" value="1"/>
    <sce:given param="a" value="2"/>
  </sce:test-vector>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&twice), "sce:given");
    assert_eq!(attr, "param");
    assert!(rule.contains("its second"), "{rule}");
}

/// A row that gives a parameter no argument is refused naming the
/// `<sce:given>` it lacks.
#[test]
fn forge_algorithm_test_vector_without_an_argument_is_refused() {
    use sce_build::forge::error::ValidationError;
    use sce_build::forge::model::ForgeKind;
    let document = vector_document(
        r#"<sce:param name="a" type="uint8"/>
    <sce:param name="b" type="uint8"/>"#,
        r#"<sce:return type="uint8"/>"#,
        r#"<sce:return expr="a"/>"#,
        r#"<sce:test-vector value="1"><sce:given param="a" value="1"/></sce:test-vector>"#,
    );
    match vector_refusal(&document) {
        ValidationError::MissingElement {
            kind: ForgeKind::Algorithm,
            element,
        } => assert_eq!(element, r#"<sce:given param="b">"#),
        other => panic!("expected MissingElement, got {other:?}"),
    }
}

/// `hex` and `<sce:given>` are two spellings of a row's arguments, and a row
/// writes one of them.
#[test]
fn forge_algorithm_test_vector_hex_and_given_together_are_refused() {
    let document = vector_document(
        r#"<sce:param name="data" type="bytes[256]"/>"#,
        r#"<sce:return type="uint8"/>"#,
        r#"<sce:return expr="0"/>"#,
        r#"<sce:test-vector hex="01" value="1"><sce:given param="data" value="01"/></sce:test-vector>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&document), "sce:given");
    assert_eq!(attr, "param");
    assert!(rule.contains("never both"), "{rule}");
}

/// A float, and a value no literal writes (a list), are refused with the
/// reason, where `check` reads the document.
#[test]
fn forge_algorithm_test_vector_of_a_type_no_literal_writes_is_refused() {
    let ret = r#"<sce:return type="bool"/>"#;
    let body = r#"<sce:return expr="true"/>"#;
    let float = vector_document(
        r#"<sce:param name="x" type="float32"/>"#,
        ret,
        body,
        r#"<sce:test-vector value="true"><sce:given param="x" value="1.5"/></sce:test-vector>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&float), "sce:given");
    assert_eq!(attr, "value");
    assert!(
        rule.contains("float32") && rule.contains("tolerance"),
        "{rule}"
    );
    let list = vector_document(
        r#"<sce:param name="xs" type="list&lt;int32&gt;[64]"/>"#,
        ret,
        body,
        r#"<sce:test-vector value="true"><sce:given param="xs" value="1"/></sce:test-vector>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&list), "sce:given");
    assert_eq!(attr, "value");
    assert!(rule.contains("conformance harness"), "{rule}");
}

/// A text or a byte string longer than the bound of its slot is refused: no
/// backend holds it.
#[test]
fn forge_algorithm_test_vector_past_its_bound_is_refused() {
    let text = vector_document(
        "",
        r#"<sce:return type="string[4]"/>"#,
        r#"<sce:var name="out" type="string[4]"/>
    <sce:return expr="out"/>"#,
        r#"<sce:test-vector value="K-A.B"/>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&text), "sce:test-vector");
    assert_eq!(attr, "value");
    assert!(
        rule.contains("5 bytes") && rule.contains("at most"),
        "{rule}"
    );
    let bytes = vector_document(
        "",
        r#"<sce:return type="bytes[2]"/>"#,
        r#"<sce:var name="out" type="bytes[2]"/>
    <sce:return expr="out"/>"#,
        r#"<sce:test-vector value="010203"/>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&bytes), "sce:test-vector");
    assert_eq!(attr, "value");
    assert!(
        rule.contains("3 bytes") && rule.contains("at most"),
        "{rule}"
    );
    let argument = vector_document(
        r#"<sce:param name="data" type="bytes[2]"/>"#,
        r#"<sce:return type="uint8"/>"#,
        r#"<sce:return expr="0"/>"#,
        r#"<sce:test-vector value="0"><sce:given param="data" value="010203"/></sce:test-vector>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&argument), "sce:given");
    assert_eq!(attr, "value");
    assert!(
        rule.contains("3 bytes") && rule.contains("at most"),
        "{rule}"
    );
}

/// An algorithm that holds a map takes the seed and the storage of its maps
/// after its declared parameters, which no row hands it: its rows are
/// refused rather than emitted as nothing.
#[test]
fn forge_algorithm_test_vector_on_an_algorithm_holding_a_map_is_refused() {
    let document = vector_document(
        r#"<sce:param name="m" type="map&lt;uint32, uint64&gt;[64]"/>
    <sce:param name="least" type="uint64"/>"#,
        r#"<sce:return type="bool"/>"#,
        r#"<sce:var name="found" type="bool" init="false"/>
    <sce:foreach in="m" item="v" key="k">
      <sce:if cond="v &gt; least &amp;&amp; k &gt; 0">
        <sce:assign target="found" expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="found"/>"#,
        r#"<sce:test-vector value="false"><sce:given param="least" value="1"/></sce:test-vector>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&document), "sce:test-vector");
    assert_eq!(attr, "value");
    assert!(rule.contains("holds a map or a set"), "{rule}");
}

/// RFC §synth-5-B: `codec/variant-arm-unreachable` build-time check —
/// a `<sce:variant>` over a uint8 tag with two arms and no
/// `<sce:default>` leaves 254 tag values uncovered, so the parser
/// must reject with the typed diagnostic naming the codec, the tag,
/// the tag's type, the arm count, and the practically-enumerable
/// domain size. The rejection is what makes the runtime decode
/// total — generated codegen omits the unreachable fallback branch.
#[test]
fn forge_codec_variant_missing_default_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="missing_default">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <sce:import src="codec_variant_session_close.scxml" kind="codec" as="codec_variant_session_close"/>
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="msg_id">
      <sce:arm value="0x01" type="codec_variant_session_open"/>
      <sce:arm value="0x02" type="codec_variant_session_close"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("missing_default"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "missing-default + non-exhaustive arms must reject with codec/variant-arm-unreachable"
        ),
        Err(e) => e,
    };
    let inner = err.error;
    assert!(
        matches!(
            inner,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantArmUnreachable {
                        ref tag_field, arm_count: 2, domain_size: Some(256), ..
                    } if tag_field == "msg_id"
                )
        ),
        "must surface as ValidationError::CodecVariantArmUnreachable with the offending tag and arm count; got: {inner:?}"
    );
}

/// RFC variant-default-uniformity: `<sce:arm default="true"/>`
/// is accepted on at most one arm — a second declaration raises
/// `codec/variant-duplicate-default-arm` with both offending arm
/// values preserved on the diagnostic so authors can identify
/// which arm to demote. Independent of the catch-all `<sce:default>`
/// element (per RFC §3 the two are distinct concepts).
#[test]
fn forge_codec_variant_duplicate_default_arm_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="dup_default_arm">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <sce:import src="codec_variant_session_close.scxml" kind="codec" as="codec_variant_session_close"/>
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="msg_id">
      <sce:arm value="0x01" type="codec_variant_session_open" default="true"/>
      <sce:arm value="0x02" type="codec_variant_session_close" default="true"/>
      <sce:default type="codec_variant_session_open"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("dup_default_arm"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "two <sce:arm default=\"true\"/> must reject with codec/variant-duplicate-default-arm"
        ),
        Err(e) => e,
    };
    let inner = err.error;
    assert!(
        matches!(
            inner,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantDuplicateDefaultArm {
                        ref codec, first_arm_value: 0x01, second_arm_value: 0x02,
                    } if codec == "dup_default_arm"
                )
        ),
        "must surface as ValidationError::CodecVariantDuplicateDefaultArm with both arm values; got: {inner:?}"
    );
}

/// RFC variant-default-uniformity: when the outer
/// `<sce:arm default="true" value="X"/>` selects an inner codec
/// that declares `<sce:flag value="Y"/>` on its matching peek-byte
/// flag with X ≠ Y, codegen rejects with `codec/variant-default-
/// arm-mid-mismatch`. The inner codec's `Default::default()` would
/// emit Y; the outer's dispatch table at decode time would route
/// Y to whichever arm has `value="Y"` — not the marked-default
/// arm — so round-trip is broken.
#[test]
fn forge_codec_variant_default_arm_mid_mismatch_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    // codec_default_marker_arm_a declares <sce:flag name="kind"
    // value="0x01"/>. Mark a hypothetical outer arm with
    // value="0x03" default="true" → expected slice 0x03 vs inner
    // 0x01 → mismatch.
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="mid_mismatch_outer">
  <sce:import src="codec_default_marker_arm_a.scxml" kind="codec" as="codec_default_marker_arm_a"/>
  <sce:import src="codec_default_marker_arm_b.scxml" kind="codec" as="codec_default_marker_arm_b"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="2"/>
      </sce:peek-byte>
      <sce:arm value="0x03" type="codec_default_marker_arm_a" default="true"/>
      <sce:arm value="0x02" type="codec_default_marker_arm_b"/>
      <sce:default type="codec_default_marker_arm_b"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("mid_mismatch_outer"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "outer arm value 0x03 vs inner flag value 0x01 must reject \
             with codec/variant-arm-mid-mismatch"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantArmMidMismatch {
                        ref codec,
                        arm_value: 0x03,
                        ref inner_codec,
                        ref inner_flag,
                        inner_flag_value: 0x01,
                        ..
                    } if codec == "mid_mismatch_outer"
                        && inner_codec == "codec_default_marker_arm_a"
                        && inner_flag == "kind"
                )
        ),
        "must surface as ValidationError::CodecVariantArmMidMismatch \
         with the 4-tuple (codec, arm_value, inner_codec, inner_flag_value); \
         got: {:?}",
        err.error
    );
}

/// RFC variant-default-uniformity: when the outer
/// `<sce:arm default="true"/>` selects an inner codec that does
/// NOT declare `<sce:flag value="..."/>` on its dispatch field —
/// either because the inner has no flags carrier at offset 0
/// (recursion-stripped leaf) or because the matching flag is declared
/// without a value — codegen rejects with `codec/variant-arm-
/// inner-mid-undeclared`. Without the wire-MID baked into the
/// inner's Default, round-trip would zero-fill the dispatch byte
/// and land in the catch-all arm.
#[test]
fn forge_codec_variant_arm_inner_mid_undeclared_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    // codec_variant_session_open has a uint16 field at offset 0
    // (no <sce:flags> carrier), so the inner has no
    // codec_first_flags → my validator's first early-return path
    // fires with the peek-byte's flag name as the expected
    // location.
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="inner_mid_undeclared_outer">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <sce:import src="codec_variant_session_close.scxml" kind="codec" as="codec_variant_session_close"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="2"/>
      </sce:peek-byte>
      <sce:arm value="0x01" type="codec_variant_session_open" default="true"/>
      <sce:arm value="0x02" type="codec_variant_session_close"/>
      <sce:default type="codec_variant_session_close"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("inner_mid_undeclared_outer"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "inner codec with no <sce:flag value=> must reject with \
             codec/variant-arm-inner-mid-undeclared when an outer arm \
             selects it as default"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantArmInnerMidUndeclared {
                        ref codec,
                        arm_value: 0x01,
                        ref inner_codec,
                        ref expected_flag,
                    } if codec == "inner_mid_undeclared_outer"
                        && inner_codec == "codec_variant_session_open"
                        && expected_flag == "kind"
                )
        ),
        "must surface as ValidationError::CodecVariantArmInnerMidUndeclared \
         keyed on (codec, arm_value, inner_codec, expected_flag); got: {:?}",
        err.error
    );
}

/// RFC variant-default-uniformity: every
/// `<sce:variant>` must declare an `<sce:arm default="true"/>` —
/// codegen rejects the legacy "no marker = pick first declared
/// arm" implicit fallback that led to the default-arm
/// fallback defect. The catch-all `<sce:default>` is a separate concept
/// and does not satisfy the requirement.
#[test]
fn forge_codec_variant_no_default_arm_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="no_default_arm">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <sce:import src="codec_variant_session_close.scxml" kind="codec" as="codec_variant_session_close"/>
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="msg_id">
      <sce:arm value="0x01" type="codec_variant_session_open"/>
      <sce:arm value="0x02" type="codec_variant_session_close"/>
      <sce:default type="codec_variant_session_close"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("no_default_arm"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "variant with no <sce:arm default=\"true\"/> must reject with \
             codec/variant-no-default-arm even when <sce:default> catch-all \
             is declared"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantNoDefaultArm { ref codec }
                        if codec == "no_default_arm"
                )
        ),
        "must surface as ValidationError::CodecVariantNoDefaultArm; got: {:?}",
        err.error
    );
}

/// RFC variant-default-uniformity: `default="..."` on
/// `<sce:arm>` is typed as `xs:boolean` in the XSD, so a misspelling
/// like `default="yes"` is caught at the structural XSD layer before
/// the parser runs. The parser's own fallback (rejecting non-"true"/
/// "false" tokens) provides defense-in-depth for paths where the
/// XSD validator is not invoked, but in the production pipeline the
/// schema layer always fires first.
#[test]
fn forge_codec_variant_arm_invalid_default_value_rejects() {
    use sce_build::forge::error::ForgeError;

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="bad_default_value">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="msg_id">
      <sce:arm value="0x01" type="codec_variant_session_open" default="yes"/>
      <sce:default type="codec_variant_session_open"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("bad_default_value"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("non-boolean default= attribute must reject"),
        Err(e) => e,
    };
    let inner = err.error;
    assert!(
        matches!(&inner, ForgeError::Xml(_)),
        "must surface at the XSD layer (xs:boolean rejects 'yes'); got: {inner:?}"
    );
}

/// RFC variant-default-uniformity: `<sce:flag value="N"/>`
/// must fit the declared bit-range — values exceeding
/// `(1 << width) - 1` reject because the high bits would silently
/// overlap adjacent flags' ranges. The `priority` field in
/// `codec_qos_byte` is width=3, so any value > 7 must reject.
#[test]
fn forge_codec_flag_value_out_of_range_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="flag_value_oor">
  <datamodel>
    <sce:flags id="qos" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="priority" bit="0" width="3" value="0x10"/>
      <sce:flag name="reliable" bit="3"/>
    </sce:flags>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("flag_value_oor"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("<sce:flag value=> exceeding (1<<width)-1 must reject"),
        Err(e) => e,
    };
    let inner = err.error;
    assert!(
        matches!(
            &inner,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::AttributeRuleViolated { attr, .. } if attr == "value"
                )
        ),
        "must surface as ValidationError::AttributeRuleViolated on the value attribute; got: {inner:?}"
    );
}

/// RFC variant-default-uniformity: `<sce:flag value="N"/>`
/// must parse as an unsigned integer (decimal or 0x-hex). A
/// non-numeric token rejects with the same `validation/numeric-parse`
/// shape as the existing `bit=`/`width=` parser.
#[test]
fn forge_codec_flag_value_malformed_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="flag_value_bad">
  <datamodel>
    <sce:flags id="qos" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="priority" bit="0" width="3" value="abc"/>
      <sce:flag name="reliable" bit="3"/>
    </sce:flags>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("flag_value_bad"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("<sce:flag value=> non-numeric must reject"),
        Err(e) => e,
    };
    let inner = err.error;
    assert!(
        matches!(
            &inner,
            ForgeError::Validation(boxed)
                if matches!(
                    boxed.as_ref(),
                    ValidationError::NumericParse { attr, .. } if attr == "value"
                )
        ),
        "must surface as ValidationError::NumericParse on the value attribute; got: {inner:?}"
    );
}

/// RFC variant-default-uniformity: happy path — a single
/// arm with `default="true"` AND a catch-all `<sce:default>`
/// coexist without conflict (the two declarations
/// answer independent questions). Verifies that codegen still
/// succeeds end-to-end; the default-marker surface is parse-only
/// so no emission shape changes here.
#[test]
fn forge_codec_variant_default_arm_and_catch_all_coexist() {
    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="default_arm_with_catch_all">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <sce:import src="codec_variant_session_close.scxml" kind="codec" as="codec_variant_session_close"/>
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="msg_id">
      <sce:arm value="0x01" type="codec_variant_session_open" default="true"/>
      <sce:arm value="0x02" type="codec_variant_session_close"/>
      <sce:default type="codec_variant_session_open"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("default_arm_with_catch_all"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("default=\"true\" on one arm + <sce:default> catch-all must coexist");
}

/// RFC variant-default-uniformity (Rust): the inner arm body
/// codec with `<sce:flag value="0x02"/>` on its dispatch flag must
/// emit a manual `impl Default` that bakes the wire-MID into the
/// carrier byte. Without this, `CodecDefaultMarkerArmB::default()`
/// would zero-fill the header and break the round-trip invariant.
#[test]
fn forge_codec_default_marker_arm_b_emits_baked_default_rust() {
    let scxml_path = resource_dir().join("codec_default_marker_arm_b.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("codec_default_marker_arm_b.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_default_marker_arm_b"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for arm B fixture must succeed");
    let (_, generated) = &output.files[0];
    assert!(
        !generated.contains("#[derive(Default)]"),
        "arm B has <sce:flag value=>; the codec struct must use a manual \
         impl Default rather than #[derive(Default)] so the wire-MID \
         constant is baked in. Generated source:\n{generated}"
    );
    assert!(
        generated.contains("impl Default for CodecDefaultMarkerArmB"),
        "arm B's generated source must contain a manual `impl Default for \
         CodecDefaultMarkerArmB`. Generated source:\n{generated}"
    );
    assert!(
        generated.contains("header: 0x02u8"),
        "arm B's Default impl must initialize `header` to the wire-MID \
         literal `0x02u8` (value=\"0x02\" shifted by bit=0). Generated \
         source:\n{generated}"
    );
    // Syntactic validation — caught early if any template branch
    // produces invalid Rust.
    syn::parse_file(generated)
        .unwrap_or_else(|e| panic!("generated arm B source must parse as valid Rust: {e}"));
}

/// RFC variant-default-uniformity (C++): the inner arm body
/// codec with `<sce:flag value="0x02"/>` on its dispatch flag must
/// emit a default member initializer `std::uint8_t header{0x02u}` so
/// a freshly-constructed instance carries the wire-MID for its
/// dispatch tag. C++'s analog of Rust's manual `impl Default` is a
/// brace-init right on the field declaration.
#[test]
fn forge_codec_default_marker_arm_b_emits_baked_default_cpp() {
    let scxml_path = resource_dir().join("codec_default_marker_arm_b.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("codec_default_marker_arm_b.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_default_marker_arm_b"),
        sce_build::generator::Language::Cpp,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for arm B fixture must succeed (cpp)");
    let (_, generated) = &output.files[0];
    // Arm B is printed from its plan (docs/adr/0081 step 4): it holds the
    // carrier privately, behind its `header()` accessor, and a default-made
    // value still holds the declared flag value.
    assert!(
        generated.contains("header_{0x02u}"),
        "arm B's value must hold `header` with a default member \
         initializer `{{0x02u}}` (value=\"0x02\" shifted by bit=0). \
         Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (C++): the outer codec's
/// `body` `std::variant` member must use `std::in_place_index<N>{}`
/// to select the declared default arm — `N` is the 0-based index of
/// the arm marked `default="true"`. Without this, `std::variant`'s
/// default constructor would pick the first alternative (arm A,
/// index 0), and the round-trip dispatch would land in the wrong
/// arm.
#[test]
fn forge_codec_variant_default_marker_outer_emits_declared_arm_cpp() {
    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path)
        .expect("codec_variant_default_marker.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::Cpp,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for outer marker fixture must succeed (cpp)");
    let (_, generated) = &output.files[0];
    // Arm B is the second declared (index 1) — value=0x02 marked
    // default="true". The outer body member must select index 1, not
    // 0 (the legacy std::variant default). We use `in_place_index_t`
    // explicitly (not `in_place_index<N>{}`, which is a variable
    // template and won't parse in member-init position). The codec is
    // printed from its plan (docs/adr/0081 step 4), which holds the body
    // privately as `body_`.
    assert!(
        generated.contains("body_{std::in_place_index_t<1>{}}"),
        "outer body must use `std::in_place_index_t<1>{{}}` to select \
         the declared-default arm B. Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (Kotlin): the inner arm
/// body codec with `<sce:flag value="0x02"/>` on its dispatch flag
/// must emit a UByte-typed default `header: UByte = 0x02.toUByte()`
/// on the data class primary constructor so a freshly-constructed
/// instance carries the wire-MID for its dispatch tag. Kotlin's
/// `u`/`uL` literal suffixes produce UInt / ULong respectively, so
/// UByte / UShort carriers narrow from Int via `.toU{Byte,Short}()`
/// — mirroring the existing `kotlin_default()` zero pattern
/// (`"0.toUByte()"`).
#[test]
fn forge_codec_default_marker_arm_b_emits_baked_default_kotlin() {
    let scxml_path = resource_dir().join("codec_default_marker_arm_b.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("codec_default_marker_arm_b.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_default_marker_arm_b"),
        sce_build::generator::Language::Kotlin,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for arm B fixture must succeed (kotlin)");
    let (_, generated) = &output.files[0];
    assert!(
        generated.contains("header: UByte = 0x02.toUByte()"),
        "arm B's data class must declare `header: UByte` with a \
         default value of `0x02.toUByte()` (value=\"0x02\" shifted by \
         bit=0). Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (Kotlin): the outer
/// codec's primary-constructor `body` default must construct the
/// declared default arm — the one marked `default="true"` — rather
/// than the first declared alternative. Kotlin has no positional
/// `std::variant`-style constructor, so the template selects the arm
/// by sealed-class subtype directly (`Variant.CodecDefaultMarkerArmB(...)`).
#[test]
fn forge_codec_variant_default_marker_outer_emits_declared_arm_kotlin() {
    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path)
        .expect("codec_variant_default_marker.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::Kotlin,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for outer marker fixture must succeed (kotlin)");
    let (_, generated) = &output.files[0];
    // Arm B is marked `default="true"`. The outer body default must
    // wrap a CodecDefaultMarkerArmB instance, not the first declared
    // arm (CodecDefaultMarkerArmA). Arm body types are referenced by
    // FQN in the Kotlin emit to keep imported-codec resolution
    // unambiguous when two imports share a class name.
    assert!(
        generated.contains(
            "CodecVariantDefaultMarkerVariant.CodecDefaultMarkerArmB(\
             com.sce.generated.codec_default_marker_arm_b.CodecDefaultMarkerArmB())"
        ),
        "outer body default must wrap the arm marked \
         default=\"true\" (CodecDefaultMarkerArmB). Generated source:\n{generated}"
    );
    assert!(
        !generated.contains(
            "CodecVariantDefaultMarkerVariant.CodecDefaultMarkerArmA(\
             com.sce.generated.codec_default_marker_arm_a.CodecDefaultMarkerArmA())"
        ),
        "outer body default must NOT wrap the first declared arm \
         (CodecDefaultMarkerArmA) when another arm is marked \
         default=\"true\". Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (Python): the inner arm
/// body codec with `<sce:flag value="0x02"/>` on its dispatch flag
/// must declare the default `0x02` on the `@dataclass` so a
/// freshly-constructed instance carries the wire-MID for its dispatch
/// tag. The codec is printed from its plan (docs/adr/0081 §2), which
/// holds `header` to its 8 bits by the element's own `BoundedInt`
/// class.
#[test]
fn forge_codec_default_marker_arm_b_emits_baked_default_python() {
    let scxml_path = resource_dir().join("codec_default_marker_arm_b.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("codec_default_marker_arm_b.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_default_marker_arm_b"),
        sce_build::generator::Language::Python,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for arm B fixture must succeed (python)");
    let (_, generated) = &output.files[0];
    assert!(
        generated.contains("header: CodecDefaultMarkerArmBHeaderInt = 0x02"),
        "arm B's @dataclass must declare \
         `header: CodecDefaultMarkerArmBHeaderInt = 0x02` \
         (value=\"0x02\" shifted by bit=0). Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (Python): the outer codec's `body`
/// must default to a value of the arm marked `default="true"`, made by
/// that arm's class. The codec is printed from its plan (docs/adr/0081
/// §2): its variant is the union of the arms' own classes and the
/// default arm, so the arm a value holds is the class of its `body`.
#[test]
fn forge_codec_variant_default_marker_outer_emits_declared_arm_python() {
    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path)
        .expect("codec_variant_default_marker.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::Python,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for outer marker fixture must succeed (python)");
    let (_, generated) = &output.files[0];
    assert!(
        generated.contains(
            "body: CodecVariantDefaultMarkerVariant = \
             field(default_factory=lambda: sce_codec_default_marker_arm_b.CodecDefaultMarkerArmB())"
        ),
        "outer body must default to a value of the arm marked \
         default=\"true\" (CodecDefaultMarkerArmB). Generated source:\n{generated}"
    );
    assert!(
        !generated.contains(
            "body: CodecVariantDefaultMarkerVariant = \
             field(default_factory=lambda: sce_codec_default_marker_arm_a.CodecDefaultMarkerArmA())"
        ),
        "outer body must NOT default to the first declared arm \
         (CodecDefaultMarkerArmA) when another arm is marked default. \
         Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (Go): the inner arm body
/// codec with `<sce:flag value="0x02"/>` must emit a `NewT()`
/// constructor returning a struct literal with `header: uint8(0x02)`
/// baked in, the element the printed value holds unexported and
/// presents through `Header()` (docs/adr/0081 §3). Go has no Default
/// trait, so round-trip safety requires callers use `NewT()` instead
/// of `T{}` (the zero-value).
#[test]
fn forge_codec_default_marker_arm_b_emits_baked_default_go() {
    let scxml_path = resource_dir().join("codec_default_marker_arm_b.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("codec_default_marker_arm_b.scxml must exist");
    let opts = sce_build::ForgeCompileOptions {
        go_module_prefix: Some("github.com/test/codec".to_string()),
        ..sce_build::ForgeCompileOptions::default()
    };
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_default_marker_arm_b"),
        sce_build::generator::Language::Go,
        &resource_dir(),
        &opts,
    )
    .expect("forge codegen for arm B fixture must succeed (go)");
    let (_, generated) = &output.files[0];
    assert!(
        generated.contains("func NewCodecDefaultMarkerArmB() *CodecDefaultMarkerArmB"),
        "arm B must emit a `NewCodecDefaultMarkerArmB()` constructor. \
         Generated source:\n{generated}"
    );
    assert!(
        generated.contains("header: uint8(0x02),"),
        "NewCodecDefaultMarkerArmB must bake `header: uint8(0x02)` \
         (value=\"0x02\" shifted by bit=0). Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (Go): the outer codec, printed
/// from its plan (docs/adr/0081 §3), must present the declared
/// default arm for a value handed none: its `Body()` answers that
/// arm, and the arm's own `Body()` answers the inner codec's
/// `New<Arm>()`, so `NewT().Encode()` writes the declared arm with
/// its baked header and round-trips. The first declared arm is
/// never the one a value made by default holds.
#[test]
fn forge_codec_variant_default_marker_outer_emits_declared_arm_go() {
    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path)
        .expect("codec_variant_default_marker.scxml must exist");
    let opts = sce_build::ForgeCompileOptions {
        go_module_prefix: Some("github.com/test/codec".to_string()),
        ..sce_build::ForgeCompileOptions::default()
    };
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::Go,
        &resource_dir(),
        &opts,
    )
    .expect("forge codegen for outer marker fixture must succeed (go)");
    let (_, generated) = &output.files[0];
    assert!(
        generated.contains("func NewCodecVariantDefaultMarker() *CodecVariantDefaultMarker"),
        "outer must emit a `NewCodecVariantDefaultMarker()` constructor. \
         Generated source:\n{generated}"
    );
    assert!(
        generated.contains(
            "\tif s.body == nil {\n\t\treturn CodecVariantDefaultMarkerVariantCodecDefaultMarkerArmB{}\n"
        ),
        "a value handed no arm must present the declared default arm \
         (CodecDefaultMarkerArmB). Generated source:\n{generated}"
    );
    assert!(
        generated.contains(
            "func (a CodecVariantDefaultMarkerVariantCodecDefaultMarkerArmB) Body() \
             codec_default_marker_arm_b.CodecDefaultMarkerArmBSource {\n\
             \tif a.body == nil {\n\
             \t\treturn codec_default_marker_arm_b.NewCodecDefaultMarkerArmB()\n"
        ),
        "the declared default arm must present its body made by the \
         inner codec's own NewT(). Generated source:\n{generated}"
    );
    assert!(
        !generated.contains("return CodecVariantDefaultMarkerVariantCodecDefaultMarkerArmA{}"),
        "a value handed no arm must NOT present the first declared arm \
         (CodecDefaultMarkerArmA) when another arm is marked default. \
         Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (C11): the inner arm body
/// codec with `<sce:flag value="0x02"/>` must emit a designated-
/// initializer macro `<UPPER>_DEFAULT_INIT { .header = 0x02u, }` so
/// `codec_t x = <UPPER>_DEFAULT_INIT;` constructs an instance whose
/// wire byte is the arm's MID. C has no Default trait; the macro is
/// the textbook header-only equivalent (no linkage / no function-
/// call overhead, composable from outer codec's own macro).
#[test]
fn forge_codec_default_marker_arm_b_emits_baked_default_c11() {
    let scxml_path = resource_dir().join("codec_default_marker_arm_b.scxml");
    let content =
        std::fs::read_to_string(&scxml_path).expect("codec_default_marker_arm_b.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_default_marker_arm_b"),
        sce_build::generator::Language::C11,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for arm B fixture must succeed (c11)");
    let (_, generated) = &output.files[0];
    assert!(
        generated.contains("#define CODEC_DEFAULT_MARKER_ARM_B_DEFAULT_INIT"),
        "arm B must emit the `_DEFAULT_INIT` macro. Generated source:\n{generated}"
    );
    assert!(
        generated.contains(".header = 0x02u,"),
        "arm B's `_DEFAULT_INIT` macro must bake `.header = 0x02u` \
         (value=\"0x02\" shifted by bit=0). Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (C11): the outer codec
/// must emit a `_DEFAULT_INIT` macro whose body initializes the
/// Variant `.kind` to the declared default arm's enum constant and
/// composes the inner arm's own `_DEFAULT_INIT` into the matching
/// union slot. Macro composition keeps wire-MID propagation
/// compile-time-constant without a runtime constructor call.
#[test]
fn forge_codec_variant_default_marker_outer_emits_declared_arm_c11() {
    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path)
        .expect("codec_variant_default_marker.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::C11,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for outer marker fixture must succeed (c11)");
    let (_, generated) = &output.files[0];
    assert!(
        generated.contains("#define CODEC_VARIANT_DEFAULT_MARKER_DEFAULT_INIT"),
        "outer must emit the `_DEFAULT_INIT` macro. Generated source:\n{generated}"
    );
    assert!(
        generated
            .contains(".kind = CODEC_VARIANT_DEFAULT_MARKER_BODY_KIND_CODEC_DEFAULT_MARKER_ARM_B,"),
        "outer `_DEFAULT_INIT` must select the declared default arm's \
         kind enum (CODEC_VARIANT_DEFAULT_MARKER_BODY_KIND_CODEC_DEFAULT_MARKER_ARM_B). \
         Generated source:\n{generated}"
    );
    assert!(
        generated.contains(
            ".arm = { .codec_default_marker_arm_b = CODEC_DEFAULT_MARKER_ARM_B_DEFAULT_INIT }"
        ),
        "outer `_DEFAULT_INIT` must compose the inner arm's own \
         `_DEFAULT_INIT` macro into the union slot. Generated \
         source:\n{generated}"
    );
    assert!(
        !generated
            .contains(".kind = CODEC_VARIANT_DEFAULT_MARKER_BODY_KIND_CODEC_DEFAULT_MARKER_ARM_A,"),
        "outer `_DEFAULT_INIT` must NOT select the first declared arm \
         (CODEC_DEFAULT_MARKER_ARM_A) when another arm is marked \
         default. Generated source:\n{generated}"
    );
}

/// RFC variant-default-uniformity (Rust): the outer codec's
/// `*Variant::default()` must pick the arm marked `default="true"`
/// (not the first declared arm). Combined with the inner manual
/// Default (previous test), this closes the round-trip dispatch
/// loop — `Outer::default().encode()` produces a byte stream that
/// `Outer::decode()` resolves back to the same arm variant.
#[test]
fn forge_codec_variant_default_marker_outer_emits_declared_arm_rust() {
    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path)
        .expect("codec_variant_default_marker.scxml must exist");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("forge codegen for outer marker fixture must succeed");
    let (_, generated) = &output.files[0];
    // The declared-default arm is `CodecDefaultMarkerArmB` (value=0x02
    // is marked `default="true"`). The Variant::default() impl must
    // pick it, NOT the first declared arm (CodecDefaultMarkerArmA).
    assert!(
        generated.contains("Self::CodecDefaultMarkerArmB(CodecDefaultMarkerArmB::default())"),
        "outer Variant::default() must select the arm marked \
         default=\"true\" (CodecDefaultMarkerArmB) — not the first \
         declared arm. Generated source:\n{generated}"
    );
    assert!(
        !generated.contains("Self::CodecDefaultMarkerArmA(CodecDefaultMarkerArmA::default())"),
        "outer Variant::default() must NOT select the first declared arm \
         (CodecDefaultMarkerArmA) when another arm is marked \
         default=\"true\". Generated source:\n{generated}"
    );
    syn::parse_file(generated)
        .unwrap_or_else(|e| panic!("generated outer source must parse as valid Rust: {e}"));
}

/// RFC §synth-5-B multi-bit-flag dispatch: `<sce:variant
/// tag="<carrier>.<flag>"/>` requires the carrier to be a
/// `<sce:flags>`-bearing field. Pointing at a plain field rejects
/// with `validation/invalid-attribute` so the author sees the
/// correct repair (either author the carrier as `<sce:flags>` or
/// switch to bare `tag="<field>"` whole-field dispatch).
#[test]
fn forge_codec_variant_dotted_tag_carrier_not_flags_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="dotted_carrier_plain">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <datamodel>
    <data id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="header.mid">
      <sce:arm value="0x01" type="codec_variant_session_open"/>
      <sce:default type="codec_variant_session_open"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("dotted_carrier_plain"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "dotted-form variant tag with non-flags carrier must reject with validation/attribute-rule-violated"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "tag")
        ),
        "must surface as ValidationError::AttributeRuleViolated on the variant's tag attribute; got: {:?}",
        err.error
    );
}

/// RFC §synth-5-B multi-bit-flag dispatch: the named flag must exist
/// on the carrier. Typo'd or undeclared flag names reject with
/// `validation/invalid-attribute`, naming the available flags so
/// the author sees the right repair.
#[test]
fn forge_codec_variant_dotted_tag_unknown_flag_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="dotted_unknown_flag">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5"/>
      <sce:flag name="z"   bit="5"/>
    </sce:flags>
    <sce:variant tag="header.kind">
      <sce:arm value="0x01" type="codec_variant_session_open"/>
      <sce:default type="codec_variant_session_open"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("dotted_unknown_flag"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!(
            "dotted-form variant tag with unknown flag must reject with validation/invalid-attribute"
        ),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::InvalidAttribute { ref attr, ref allowed, .. }
                        if attr == "tag"
                            && allowed.iter().any(|c| c.ends_with(".mid"))
                            && allowed.iter().any(|c| c.ends_with(".z"))
                )
        ),
        "must surface as ValidationError::InvalidAttribute offering the declared flags; got: {:?}",
        err.error
    );
}

/// RFC §synth-5-B multi-bit-flag dispatch: when the named bit-range
/// has small width (e.g. width=1 → domain {0,1}), the arm-domain
/// validator computes domain = `1 << width` and the
/// `codec/variant-arm-unreachable` diagnostic still surfaces if
/// arms don't cover that domain without `<sce:default>`. This pins
/// the FlagBitRange branch of the exhaustiveness check.
#[test]
fn forge_codec_variant_dotted_tag_arm_unreachable_uses_flag_width() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="dotted_underexhaustive">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="codec_variant_session_open"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="2"/>
    </sce:flags>
    <sce:variant tag="header.kind">
      <sce:arm value="0x00" type="codec_variant_session_open"/>
      <sce:arm value="0x01" type="codec_variant_session_open"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("dotted_underexhaustive"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("2-arm coverage of width-2 domain (4 values) without default must reject"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantArmUnreachable {
                        ref tag_field, arm_count: 2, domain_size: Some(4), ..
                    } if tag_field == "header.kind"
                )
        ),
        "must surface as ValidationError::CodecVariantArmUnreachable with width-derived domain=4 \
         and dotted tag display; got: {:?}",
        err.error
    );
}

/// The test-vector sidecar `language` writes beside the unit of the
/// resource fixture `scxml_name`.
fn vector_sidecar_of(scxml_name: &str, language: sce_build::generator::Language) -> String {
    let path = resource_dir().join(format!("{scxml_name}.scxml"));
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", path.display()));
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric(scxml_name),
        language,
        &resource_dir(),
        &golden_options(language),
    )
    .unwrap_or_else(|e| panic!("Forge codegen failed for {scxml_name} ({language:?}): {e}"));
    // The unit is named by the document's `name` where it states one, and
    // its sidecar after it.
    output
        .files
        .into_iter()
        .find(|(name, _)| name.contains("_test."))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{scxml_name} ({language:?}) wrote no test-vector sidecar"))
}

/// A byte string an algorithm returns is a row's value: the Rust sidecar
/// writes it into a destination of the runtime's `Inline` storage, as any
/// caller does, and compares its bytes; the sidecar reads the unit through
/// `super`, a module of its own beside it.
#[test]
fn forge_rust_algorithm_cobs_encode_test_vector_sidecar_writes_into_a_destination() {
    let text = vector_sidecar_of(
        "algorithm_cobs_encode",
        sce_build::generator::Language::Rust,
    );
    for wanted in [
        "use super::algorithm_cobs_encode::*;",
        "<::sce_forge_runtime::portable::Inline as ::sce_forge_runtime::portable::ListStorage>::empty_list()",
        "algorithm_cobs_encode(&[0x11u8, 0x22u8, 0x00u8, 0x33u8], &mut out).map(|()| out)",
        "let expected: &[u8] = &[0x03u8, 0x11u8, 0x22u8, 0x02u8, 0x33u8];",
        "actual.as_slice(), expected,",
    ] {
        assert!(text.contains(wanted), "missing `{wanted}`:\n{text}");
    }
    assert_eq!(
        text.matches("#[test]").count(),
        5,
        "one test per row:\n{text}"
    );
}

/// The C11 sidecar hands a byte string over as a view of an array the row
/// declares, and reads the value from the `_bytes_t` destination the unit
/// writes it into. The encoding follows its caller's input, so the unit
/// declares `may-fail`: a row hands it the failure it reports through and
/// judges the destination only where the call answered that it wrote it.
/// Turns red if a row calls the unit without its failure, which no compiler
/// takes, or compares a destination the call did not write.
#[test]
fn forge_c11_algorithm_cobs_encode_test_vector_sidecar_writes_into_a_destination() {
    let text = vector_sidecar_of("algorithm_cobs_encode", sce_build::generator::Language::C11);
    for wanted in [
        "algorithm_cobs_encode_bytes_t actual;",
        "static const uint8_t arg0[] = { 0x11, 0x22, 0x00, 0x33 };",
        "sce_forge_algorithm_failure_t failure = { false, SCE_FORGE_ALGORITHM_OVERFLOW };",
        "const bool ok = algorithm_cobs_encode((sce_forge_bytes_view_t){ arg0, sizeof arg0 }, &actual, &failure);",
        "const bool ok = algorithm_cobs_encode((sce_forge_bytes_view_t){ (const uint8_t *)0, 0u }, &actual, &failure);",
        "static const uint8_t expected[] = { 0x03, 0x11, 0x22, 0x02, 0x33 };",
        "bool same = ok && (size_t)actual.len == expected_len;",
        "actual.bytes[k] == expected[k]",
        "sce_text_put_text(&_report, sce_forge_algorithm_error_name(failure.error));",
    ] {
        assert!(text.contains(wanted), "missing `{wanted}`:\n{text}");
    }
    assert!(!text.contains("memcpy"), "a row copies no bytes:\n{text}");
}

/// A byte string returned with no `may-fail` has every append proven within
/// its capacity, so its Rust unit answers nothing and its C11 unit returns
/// `void` (SCE_FORGE.md §4.12): a row calls it with no answer to read and
/// judges the destination it wrote. Turns red if either sidecar reads an
/// answer of the call, which its unit does not give.
#[test]
fn forge_algorithm_proven_bytes_test_vector_sidecar_reads_no_answer() {
    use sce_build::generator::Language;
    let document = vector_document(
        r#"<sce:param name="b0" type="uint8"/>
    <sce:param name="bs" type="uint8"/>"#,
        r#"<sce:return type="bytes[8]"/>"#,
        r#"<sce:var name="out" type="bytes[8]"/>
    <sce:append target="out" expr="b0"/>
    <sce:append target="out" expr="bs"/>
    <sce:return expr="out"/>"#,
        r#"<sce:test-vector value="0709">
    <sce:given param="b0" value="7"/>
    <sce:given param="bs" value="9"/>
  </sce:test-vector>"#,
    );
    let sidecar = |language: Language| {
        sce_build::compile_forge_with_imports(
            &document,
            sce_build::DocumentLabel::symmetric("vector_oracle"),
            language,
            &resource_dir(),
            &golden_options(language),
        )
        .unwrap_or_else(|e| panic!("Forge codegen failed for vector_oracle ({language:?}): {e}"))
        .files
        .into_iter()
        .find(|(name, _)| name.contains("_test."))
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("vector_oracle ({language:?}) wrote no test-vector sidecar"))
    };
    let rust = sidecar(Language::Rust);
    for wanted in [
        "<::sce_forge_runtime::portable::Inline as ::sce_forge_runtime::portable::ListStorage>::empty_list()",
        "&mut out);\n        out\n    };",
        "let expected: &[u8] = &[0x07u8, 0x09u8];",
        "actual.as_slice(), expected,",
    ] {
        assert!(rust.contains(wanted), "missing `{wanted}`:\n{rust}");
    }
    for unwanted in [".map(|()| out)", "unwrap_or_else"] {
        assert!(
            !rust.contains(unwanted),
            "the call answers nothing, so `{unwanted}` reads no answer:\n{rust}"
        );
    }
    let c11 = sidecar(Language::C11);
    for wanted in [
        "_bytes_t actual;",
        "&actual);",
        "bool same = (size_t)actual.len == expected_len;",
        "actual.bytes[k] == expected[k]",
    ] {
        assert!(c11.contains(wanted), "missing `{wanted}`:\n{c11}");
    }
    for unwanted in ["const bool ok", "!ok", "the destination refused the value"] {
        assert!(
            !c11.contains(unwanted),
            "the call returns void, so `{unwanted}` reads no answer:\n{c11}"
        );
    }
}

/// A text an algorithm builds in a text buffer is a row's value as written:
/// Rust compares it with the `Inline` text it wrote, and C11 with the
/// `_text_t` destination, a `may-fail` row failing on the failure the unit
/// reports.
#[test]
fn forge_algorithm_text_buffer_test_vector_sidecar_compares_the_text() {
    use sce_build::generator::Language;
    let rust = vector_sidecar_of("algorithm_text_buffer", Language::Rust);
    for wanted in [
        "use super::algorithm_text_buffer::*;",
        "ListStorage>::empty_text()",
        "algorithm_text_buffer(0x41u32, &mut out).map(|()| out)",
        r#"let expected: &str = "K-é.";"#,
        "actual.as_str(), expected,",
    ] {
        assert!(rust.contains(wanted), "missing `{wanted}`:\n{rust}");
    }
    let c11 = vector_sidecar_of("algorithm_text_buffer", Language::C11);
    for wanted in [
        "algorithm_text_buffer_text_t actual;",
        "sce_forge_algorithm_failure_t failure = { false, SCE_FORGE_ALGORITHM_OVERFLOW };",
        "algorithm_text_buffer((uint32_t)0x41u, &actual, &failure);",
        r#"static const char expected[] = "K-\303\251.";"#,
        "actual.text[k] == expected[k]",
        "sce_forge_algorithm_error_name(failure.error)",
    ] {
        assert!(c11.contains(wanted), "missing `{wanted}`:\n{c11}");
    }
}

/// Each parameter a row gives by `<sce:given>` is an argument in the
/// signature's order, a byte string each on every backend.
#[test]
fn forge_algorithm_bytes_equal_test_vector_sidecar_passes_every_argument() {
    use sce_build::generator::Language;
    let rust = vector_sidecar_of("algorithm_bytes_equal", Language::Rust);
    assert!(
        rust.contains("bytes_equal(&[0x01u8, 0x02u8], &[0x01u8, 0x03u8])"),
        "{rust}"
    );
    assert!(rust.contains("bytes_equal(&[], &[])"), "{rust}");
    let go = vector_sidecar_of("algorithm_bytes_equal", Language::Go);
    assert!(
        go.contains("[]byte{0x01, 0x02}, []byte{0x01, 0x03}"),
        "{go}"
    );
}

/// `hex` writes the one argument of an algorithm whose one parameter is a
/// byte string. Against any other parameter it is refused where the document
/// is read, naming the `<sce:given>` that writes it instead, rather than
/// when a backend renders the row.
#[test]
fn forge_test_vector_non_bytes_signature_rejects() {
    let document = vector_document(
        r#"<sce:param name="value" type="uint32"/>"#,
        r#"<sce:return type="uint16"/>"#,
        r#"<sce:return expr="0"/>"#,
        r#"<sce:test-vector hex="00" value="0x0000"/>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&document), "sce:test-vector");
    assert_eq!(attr, "hex");
    assert!(
        rule.contains("the parameter `value` is uint32") && rule.contains(r#"param="value""#),
        "{rule}"
    );
    let two = vector_document(
        r#"<sce:param name="a" type="bytes[256]"/>
    <sce:param name="b" type="bytes[256]"/>"#,
        r#"<sce:return type="uint16"/>"#,
        r#"<sce:return expr="0"/>"#,
        r#"<sce:test-vector hex="00" value="0"/>"#,
    );
    let (attr, rule) = vector_rule(vector_refusal(&two), "sce:test-vector");
    assert_eq!(attr, "hex");
    assert!(rule.contains("2 parameter(s)"), "{rule}");
}

/// Every generated Rust algorithm is total under the lints a consumer denies on
/// a panic-free path (`sce_build::rust_lint_policy`): a body that does not
/// declare `may-fail` prints the integer operations and index reads its
/// interval analysis proved through `sce_forge_runtime::algorithm::proven`, and
/// one that does through the runtime's checked helpers, so the crate holds no
/// operator and no index of its own (SCE_FORGE.md §3.4.1). Read over every Rust
/// algorithm golden, which `sce-forge-goldens` holds to the generator, compiled as
/// one crate of sibling modules against the runtime.
///
/// A probe that indexes an array is run with the same flags first and must be
/// refused: on a toolchain where the lints judged nothing, every golden would
/// pass.
#[test]
fn a_rust_algorithm_is_clean_under_the_panic_free_lints() {
    use sce_build::rust_lint_policy::PANIC_FREE_LINTS;
    let Some(clippy) = sce_build::toolchain::locate("clippy-driver") else {
        sce_build::toolchain::skipped(
            "a_rust_algorithm_is_clean_under_the_panic_free_lints: clippy-driver not on PATH",
        );
        return;
    };
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let runtime = common::rust_runtime::rustc_flags(scratch.path());
    let lint = |crate_name: &str, src: &Path| {
        let mut command = std::process::Command::new(&clippy);
        command
            .args(["--edition", "2021", "--crate-type", "rlib"])
            .args(["--crate-name", crate_name])
            .args(&runtime);
        for name in PANIC_FREE_LINTS {
            command.args(["-D", name]);
        }
        command
            .arg("--out-dir")
            .arg(scratch.path())
            .arg(src)
            .output()
            .expect("run clippy-driver")
    };

    let probe = scratch.path().join("probe.rs");
    std::fs::write(
        &probe,
        "pub fn at(table: &[u8; 4], i: usize) -> u8 {\n    table[i]\n}\n",
    )
    .expect("write the probe");
    let refused = lint("probe", &probe);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success()
            && (said.contains("indexing_slicing") || said.contains("indexing-slicing")),
        "clippy-driver let an array index through under -D clippy::indexing_slicing, \
         so a clean algorithm below would prove nothing.\nstderr:\n{said}",
    );

    let mut modules: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(expected_dir())
        .expect("read the goldens")
        .map(|entry| entry.expect("a directory entry").path())
        .filter_map(|path| {
            let stem = path.file_stem()?.to_str()?.to_string();
            // A test-vector sidecar (`<unit>_test.rs`) is test code, which
            // asserts by panicking; the lints judge the algorithms.
            (stem.starts_with("algorithm_")
                && !stem.ends_with("_test")
                && path.extension()? == "rs")
                .then_some((stem, path))
        })
        .collect();
    modules.sort();
    assert!(
        modules.len() >= 9,
        "only {} Rust algorithm goldens were found; the lint run would be thin",
        modules.len()
    );
    let proven = modules
        .iter()
        .filter(|(_, path)| {
            std::fs::read_to_string(path)
                .expect("read a golden")
                .contains("sce_forge_runtime::algorithm::proven::")
        })
        .count();
    assert!(
        proven > 0,
        "no Rust algorithm golden prints a proven operation through the runtime"
    );
    let library = scratch.path().join("algorithms.rs");
    let text: String = modules
        .iter()
        .map(|(stem, path)| format!("#[path = {:?}]\npub mod {stem};\n", path.to_string_lossy()))
        .collect();
    std::fs::write(&library, text).expect("write the crate root");
    let linted = lint("algorithms", &library);
    assert!(
        linted.status.success(),
        "a generated Rust algorithm is not clean under the panic-free lints \
         {PANIC_FREE_LINTS:?}.\nstderr:\n{}",
        String::from_utf8_lossy(&linted.stderr),
    );
}

/// The owned mirror reaches the heap-free tier — including for a codec that
/// owns embedded bodies and a bounded list, the shapes that previously had no
/// owned form there at all.
///
/// `codec_nested_parent` holds a required embed, an optional embed and a
/// `<sce:repeat>` of a borrowed body; every one of those containers is chosen
/// by the storage profile, so naming `Inline` must resolve them to
/// inline `BoundedList` storage with no allocator in reach. The probe compiles
/// `#![no_std]` with no `alloc` feature and no `#[global_allocator]`, so a
/// single reachable `Vec` / `String` / `Box` in the emitted mirror is a hard
/// error rather than a silent heap dependency.
///
/// The extra source is what makes this a real gate: it *instantiates* the
/// mirror at the inline profile and exercises both projection directions.
/// Compiling the module alone would only prove the generic code parses —
/// monomorphisation is where a stray `alloc` container would surface.
#[test]
fn forge_rust_codec_owned_mirror_compiles_without_an_allocator() {
    const PROBE: &str = r#"
use crate::codec_nested_parent::{CodecNestedParent, CodecNestedParentOwned};
use sce_forge_runtime::codec::{CodecError, Inline, SceCursor};

/// Decode a frame and keep it past the buffer's lifetime, on a target with no
/// allocator. Returns the owned value so the whole projection chain is
/// monomorphised at `Inline` and cannot be optimised away as unreachable.
pub fn decode_to_inline_owned(
    buf: &[u8],
) -> Result<CodecNestedParentOwned<Inline>, CodecError> {
    let mut cursor = SceCursor::new(buf);
    CodecNestedParent::decode(&mut cursor)?.try_into_owned_in::<Inline>()
}

/// The inverse projection, also at the inline profile: an owned value
/// re-borrowed and written back through the caller-owned slice sink — the
/// no-alloc encode path.
pub fn reencode_inline_owned(
    owned: &CodecNestedParentOwned<Inline>,
    out: &mut [u8],
) -> Result<usize, CodecError> {
    use sce_forge_runtime::codec::{SceSink, SliceSink};
    let mut sink = SliceSink::new(out);
    owned.try_as_borrowed()?.encode(&mut sink)?;
    Ok(SceSink::position(&sink))
}
"#;
    rustc_run_codec_set(
        &resource_dir(),
        // The whole import closure, so the parent's `use super::` edges
        // resolve inside the probe crate.
        &[
            "codec_zenoh_locator.scxml",
            "codec_nested_body.scxml",
            "codec_nested_parent.scxml",
        ],
        &[("inline_owned_probe.rs", PROBE)],
        "codec_owned_no_alloc",
        "build",
        RustcProfile::NoAlloc,
    )
    .expect(
        "the owned mirror must compile and monomorphise at the inline storage \
         profile with no allocator available",
    );
}

/// An observer holds a threshold state per monitor and nothing else, so it has
/// no member for the state of a stateful kind it imports. Accepting the import
/// emitted `smoother.update(x)` against a member nothing declared, in every
/// backend and with nothing said; it is refused, in all six.
#[test]
fn an_observer_importing_a_stateful_kind_is_refused_in_every_backend() {
    let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="observer" version="1.0">
  <sce:import src="filter_moving_average.scxml" kind="filter" as="smoother"/>
  <datamodel>
    <data id="coolantTemp" sce:type="float64" sce:direction="in"/>
    <data id="alarm" sce:monitor="threshold"
          sce:enter="smoother.update(coolantTemp) &gt; 110.0"
          sce:leave="smoother.update(coolantTemp) &lt; 100.0"
          sce:on-enter="raiseAlarm" sce:on-leave="clearAlarm"/>
  </datamodel>
</scxml>"#;
    for lang in emitting_backends() {
        let refusal = match sce_build::compile_forge_with_imports(
            document,
            sce_build::DocumentLabel::symmetric("observer_with_a_filter"),
            lang,
            &resource_dir(),
            &golden_options(lang),
        ) {
            Ok(_) => panic!("{lang:?}: an observer cannot hold a filter's state"),
            Err(refusal) => refusal,
        };
        let message = refusal.error.to_string();
        assert!(
            message.contains("observer 'observer_with_a_filter'")
                && message.contains("'smoother'")
                && message.contains("holds state"),
            "{lang:?}: the refusal names the observer, the import and why: {message}"
        );
    }
}

// ── Inline kind conformance ──────────────────────────────────
//
// Two fixtures, six backends each. `inline_mixed` declares a lookup, a
// condition and a transform in one machine; `inline_codec` declares the
// one kind that emits a payload type and its (de)serialization pair, so
// the two cover both emit shapes. The predicate they share is in
// `assert_inline_kinds_are_standalone`.

#[test]
fn forge_inline_mixed_cpp() {
    assert_inline_kinds_are_standalone("inline_mixed", sce_build::generator::Language::Cpp);
}

#[test]
fn forge_inline_mixed_kotlin() {
    assert_inline_kinds_are_standalone("inline_mixed", sce_build::generator::Language::Kotlin);
}

#[test]
fn forge_inline_mixed_rust() {
    assert_inline_kinds_are_standalone("inline_mixed", sce_build::generator::Language::Rust);
}

#[test]
fn forge_inline_mixed_go() {
    assert_inline_kinds_are_standalone("inline_mixed", sce_build::generator::Language::Go);
}

#[test]
fn forge_inline_mixed_python() {
    assert_inline_kinds_are_standalone("inline_mixed", sce_build::generator::Language::Python);
}

#[test]
fn forge_inline_mixed_c11() {
    assert_inline_kinds_are_standalone("inline_mixed", sce_build::generator::Language::C11);
}

#[test]
fn forge_inline_codec_cpp() {
    assert_inline_kinds_are_standalone("inline_codec", sce_build::generator::Language::Cpp);
}

#[test]
fn forge_inline_codec_kotlin() {
    assert_inline_kinds_are_standalone("inline_codec", sce_build::generator::Language::Kotlin);
}

#[test]
fn forge_inline_codec_rust() {
    assert_inline_kinds_are_standalone("inline_codec", sce_build::generator::Language::Rust);
}

#[test]
fn forge_inline_codec_go() {
    assert_inline_kinds_are_standalone("inline_codec", sce_build::generator::Language::Go);
}

#[test]
fn forge_inline_codec_python() {
    assert_inline_kinds_are_standalone("inline_codec", sce_build::generator::Language::Python);
}

#[test]
fn forge_inline_codec_c11() {
    assert_inline_kinds_are_standalone("inline_codec", sce_build::generator::Language::C11);
}

// ── Named Context typedef emission ─────────────────────────────
//
// The C++ codegen exposes one `using {Id}Type` alias per
// `<sce:context>` declaration, on both the Policy struct (source of
// truth) and the user-facing SM class (re-export). Consumers (traits,
// test harnesses) reference the alias instead of duplicating the
// underlying type across SCXML and C++ — drift between the two is
// then a compile error rather than a silent mismatch. The guard is a
// closed reserved-id list in the parser (`RESERVED_CONTEXT_IDS`).

fn compile_scxml_for_test(scxml: &str) -> String {
    // `compile_scxml_lang` takes a filesystem path; serialise the inline
    // SCXML to a unique temp file so parallel test runs cannot collide.
    // Stdlib only — no `tempfile` dep pulled in for a single test helper.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let pid = std::process::id();
    let path = std::env::temp_dir().join(format!("sce_ctx_test_{pid}_{id}.scxml"));
    std::fs::write(&path, scxml).expect("write fixture");
    let tdir = sce_build::find_template_dir_for(sce_build::generator::Language::Cpp);
    let output = sce_build::compile_scxml_lang(
        path.to_str().unwrap(),
        &tdir,
        sce_build::generator::Language::Cpp,
    )
    .expect("compile_scxml_lang");
    let _ = std::fs::remove_file(&path);
    // files[0] is the header by construction.
    output.files[0].1.clone()
}

#[test]
fn cpp_context_typedef_single_with_cpp_type() {
    // `cpp:type` provided → typedef aliases the concrete type, on
    // both the Policy struct and the user-facing class.
    let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                    xmlns:sce="http://sce.dev/ext"
                    xmlns:cpp="urn:sce:cpp"
                    version="1.0" name="fixture" initial="s1">
        <sce:context id="hw" cpp:type="Hardware" cpp:include="hardware.h"/>
        <state id="s1"/>
    </scxml>"#;
    let header = compile_scxml_for_test(scxml);
    assert!(
        header.contains("using HwType = Hardware;"),
        "Policy struct should expose `using HwType = Hardware;`\n{header}"
    );
    assert!(
        header.contains("using HwType = typename PolicyType::HwType;"),
        "User-facing class should re-export `using HwType = typename PolicyType::HwType;`\n{header}"
    );
}

#[test]
fn cpp_context_typedef_single_duck_typed() {
    // No `cpp:type` → typedef aliases the template parameter, which
    // preserves duck typing (consumers pick the concrete type at
    // instantiation) while still exposing `FooType` on the class.
    let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                    xmlns:sce="http://sce.dev/ext"
                    version="1.0" name="fixture" initial="s1">
        <sce:context id="enemy"/>
        <state id="s1"/>
    </scxml>"#;
    let header = compile_scxml_for_test(scxml);
    assert!(
        header.contains("using EnemyType = EnemyT;"),
        "Policy struct should alias the template parameter for duck typing\n{header}"
    );
    assert!(
        header.contains("using EnemyType = typename PolicyType::EnemyType;"),
        "User-facing class should re-export EnemyType\n{header}"
    );
}

#[test]
fn cpp_reserved_ids_cover_all_sm_class_type_aliases() {
    // Extractor regression guard for the template-derived
    // `parser::RESERVED_CONTEXT_IDS`. The LazyLock scans the template
    // source with the same `using {Id}Type =` pattern used here; this
    // test renders a context-less fixture and verifies that every
    // literal alias reaching the rendered output is also in the
    // reserved set.
    //
    // Because the reserved list is *derived from* the template source
    // at first access, source-vs-rendered divergence is the only way
    // this test can fail: either the derive regex missed an alias the
    // Jinja2 compiler still emits (e.g., a different spacing pattern),
    // or a future `using {Id}Type =` was reached through an unexpected
    // expansion path. The failure message names the lowercased id and
    // points at `RESERVED_CONTEXT_IDS` in `sce-build/src/parser.rs` so
    // the extractor can be widened in a single place.
    let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                    version="1.0" name="fixture" initial="s1">
        <state id="s1"/>
    </scxml>"#;
    let header = compile_scxml_for_test(scxml);

    let re = regex::Regex::new(r"using\s+([A-Z][A-Za-z0-9_]*)Type\s*=").unwrap();
    let mut missing: Vec<String> = Vec::new();
    for cap in re.captures_iter(&header) {
        let prefix = &cap[1];
        let lowered = prefix.to_ascii_lowercase();
        if !sce_build::parser::RESERVED_CONTEXT_IDS.contains(&lowered.as_str()) {
            missing.push(format!(
                "`using {prefix}Type` in rendered output but {lowered:?} missing from template-derived RESERVED_CONTEXT_IDS"
            ));
        }
    }
    assert!(
        missing.is_empty(),
        "Template-derived `RESERVED_CONTEXT_IDS` does not cover every alias \
         reaching the rendered header — the regex extractor in `sce-build/src/parser.rs` \
         needs widening:\n  {}",
        missing.join("\n  "),
    );
}

#[test]
fn cpp_context_typedef_multi_mixed() {
    // Two contexts, one concrete + one duck-typed. Verifies the
    // per-id rule scales uniformly — no special cases for 1 vs N.
    let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                    xmlns:sce="http://sce.dev/ext"
                    xmlns:cpp="urn:sce:cpp"
                    version="1.0" name="fixture" initial="s1">
        <sce:context id="combo"/>
        <sce:context id="berserk" cpp:type="doom::BerserkState" cpp:include="berserk.h"/>
        <state id="s1"/>
    </scxml>"#;
    let header = compile_scxml_for_test(scxml);
    for expected in [
        "using ComboType = ComboT;",
        "using BerserkType = doom::BerserkState;",
        "using ComboType = typename PolicyType::ComboType;",
        "using BerserkType = typename PolicyType::BerserkType;",
    ] {
        assert!(
            header.contains(expected),
            "Expected typedef `{expected}` not found in header\n{header}"
        );
    }
}

// ── Negative tests: ForgeCompileOptions validation ──────────────
//
// These guard the fail-fast contract of `resolve_imports`: when Go
// cross-file codegen is asked for but `go_module_prefix` is missing or
// malformed, `compile_forge_with_imports` must return `Err` rather than
// silently emitting broken `import "bare_name"` lines. Every case
// drives the real `crossfile_procedure_codec.scxml` fixture (which has
// an `<sce:import>`) through the public entry point so the tests catch
// regressions in either the validator or its call site.

fn crossfile_scxml() -> (String, std::path::PathBuf) {
    let scxml_path = resource_dir().join("crossfile_procedure_codec.scxml");
    let content = std::fs::read_to_string(&scxml_path)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", scxml_path.display()));
    (content, scxml_path)
}

/// Run Go crossfile codegen against a fixture with `<sce:import>` and
/// return the expected `Err` message. Panics if codegen unexpectedly
/// succeeds, since `GeneratedOutput` deliberately does not implement
/// `Debug` (which rules out `Result::expect_err`).
fn expect_go_crossfile_err(options: sce_build::ForgeCompileOptions, test_label: &str) -> String {
    let (content, scxml_path) = crossfile_scxml();
    let base_dir = scxml_path.parent().unwrap();
    match sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("crossfile_procedure_codec"),
        sce_build::generator::Language::Go,
        base_dir,
        &options,
    ) {
        Ok(_) => panic!("{test_label}: Go crossfile codegen should have failed but succeeded"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn forge_go_crossfile_rejects_missing_module_prefix() {
    let options = sce_build::ForgeCompileOptions::default();
    let err = expect_go_crossfile_err(options, "missing prefix");
    assert!(
        err.contains("go_module_prefix"),
        "error should mention go_module_prefix, got: {err}"
    );
}

#[test]
fn forge_go_crossfile_rejects_empty_module_prefix() {
    let options = sce_build::ForgeCompileOptions {
        go_module_prefix: Some("///".to_string()),
        ..Default::default()
    };
    let err = expect_go_crossfile_err(options, "empty prefix");
    assert!(
        err.contains("empty"),
        "error should mention empty prefix, got: {err}"
    );
}

#[test]
fn forge_go_crossfile_rejects_whitespace_in_module_prefix() {
    let options = sce_build::ForgeCompileOptions {
        go_module_prefix: Some("github.com/acme/proj generated".to_string()),
        ..Default::default()
    };
    let err = expect_go_crossfile_err(options, "whitespace prefix");
    assert!(
        err.contains("whitespace"),
        "error should mention whitespace, got: {err}"
    );
}

// ═══════════════════════════════════════════════════════════════
// ── Rust golden compile gate ─────────────────────────────────
// ═══════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════
// ── Cross-file import combination matrix ─────────────────────
// ═══════════════════════════════════════════════════════════════

/// Dynamically verify that cross-file import combinations produce
/// syntactically valid code across the listed backends. No golden files
/// needed — codegen success + syn parse (for Rust) is the gate.
///
/// Tests import patterns beyond the existing 3 golden-backed combos:
///   - filter → transform (stateful imports stateless)
///   - observer → condition (stateful imports stateless)
///   - validator → lookup (stateful imports stateless)
///
/// `languages` parameter lets per-test callers narrow the matrix when a
/// backend does not implement the importing kind (e.g. C11 supports
/// procedure/codec/validator imports; filter/observer C11 import
/// lowering is not implemented, so those rows omit C11).
///
/// Each combination:
///   1. Reads the importing kind's SCXML with an <sce:import> reference
///   2. Runs compile_forge_with_imports for every listed backend
///   3. Asserts codegen succeeds and output is non-empty
///   4. For Rust output, syn::parse_file verifies syntax validity
fn assert_crossfile_codegen_languages(
    scxml_name: &str,
    languages: &[sce_build::generator::Language],
) {
    let scxml_path = resource_dir().join(format!("{scxml_name}.scxml"));
    let content = std::fs::read_to_string(&scxml_path)
        .unwrap_or_else(|e| panic!("Cannot read {}: {e}", scxml_path.display()));
    let base_dir = scxml_path.parent().unwrap();

    for lang in languages {
        let options = golden_options(*lang);
        let result = sce_build::compile_forge_with_imports(
            &content,
            sce_build::DocumentLabel::symmetric(scxml_name),
            *lang,
            base_dir,
            &options,
        );
        match result {
            Ok(output) => {
                assert!(
                    !output.files.is_empty(),
                    "{scxml_name} ({lang:?}): codegen produced no files"
                );
                // Rust-specific: verify syntax with syn
                if matches!(lang, sce_build::generator::Language::Rust) {
                    for (filename, code) in &output.files {
                        if let Err(e) = syn::parse_file(code) {
                            panic!("{scxml_name} ({lang:?}) {filename}: syn parse error: {e}");
                        }
                    }
                }
            }
            Err(e) => {
                panic!("{scxml_name} ({lang:?}): cross-file codegen failed: {e}");
            }
        }
    }
}

/// Every backend that emits a machine: the ones the cross-file rows run on.
/// A backend that emits nothing yet is refused at the entry point instead
/// (`a_backend_with_no_emitter_is_refused`).
fn emitting_backends() -> Vec<sce_build::generator::Language> {
    sce_build::forge::codegen_matrix::emitting(sce_build::forge::model::ForgeKind::Statechart)
        .collect()
}

/// Every backend that supports the importing kind. The rows for kinds
/// whose C11 import lowering exists (procedure/validator) take every
/// emitting backend; filter/observer rows take this list, which omits C11.
fn backends_lowering_filter_and_observer_imports() -> Vec<sce_build::generator::Language> {
    emitting_backends()
        .into_iter()
        // C11: no C11 import lowering for the filter and observer kinds.
        .filter(|lang| *lang != sce_build::generator::Language::C11)
        .collect()
}

/// Existing golden-backed combos, verified here as codegen-all-languages too.
#[test]
fn crossfile_matrix_procedure_codec() {
    assert_crossfile_codegen_languages("crossfile_procedure_codec", &emitting_backends());
}

#[test]
fn crossfile_matrix_procedure_codec_mutate() {
    assert_crossfile_codegen_languages("crossfile_procedure_codec_mutate", &emitting_backends());
}

#[test]
fn crossfile_matrix_procedure_filter() {
    assert_crossfile_codegen_languages("crossfile_procedure_filter", &emitting_backends());
}

#[test]
fn crossfile_matrix_validator_transform() {
    assert_crossfile_codegen_languages("crossfile_validator_transform", &emitting_backends());
}

#[test]
fn crossfile_matrix_validator_transform_widening() {
    assert_crossfile_codegen_languages(
        "crossfile_validator_transform_widening",
        &emitting_backends(),
    );
}

#[test]
fn crossfile_matrix_filter_transform() {
    assert_crossfile_codegen_languages(
        "crossfile_filter_transform",
        &backends_lowering_filter_and_observer_imports(),
    );
}

#[test]
fn crossfile_matrix_observer_condition() {
    assert_crossfile_codegen_languages(
        "crossfile_observer_condition",
        &backends_lowering_filter_and_observer_imports(),
    );
}

#[test]
fn crossfile_matrix_validator_codec() {
    assert_crossfile_codegen_languages("crossfile_validator_codec", &emitting_backends());
}

#[test]
fn crossfile_matrix_validator_filter() {
    assert_crossfile_codegen_languages("crossfile_validator_filter", &emitting_backends());
}

#[test]
fn crossfile_matrix_validator_condition() {
    assert_crossfile_codegen_languages("crossfile_validator_condition", &emitting_backends());
}

#[test]
fn crossfile_matrix_validator_lookup() {
    assert_crossfile_codegen_languages("crossfile_validator_lookup", &emitting_backends());
}

#[test]
fn crossfile_matrix_validator_interpolation() {
    assert_crossfile_codegen_languages("crossfile_validator_interpolation", &emitting_backends());
}

/// RFC §synth-5-B length-arith validation: standalone `sce:length-arith`
/// without `sce:length-field` rejects with `validation/invalid-attribute`
/// — the offset has no source to apply to.
#[test]
fn forge_codec_length_arith_without_length_field_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="bad_arith">
  <datamodel>
    <sce:field id="payload" sce:type="bytes" sce:byte="0" sce:bit-size="length-ref"
               sce:length-arith="+1" sce:max-size="16"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("bad_arith"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("length-arith without length-field must reject"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "sce:length-arith")
        ),
        "must surface as AttributeRuleViolated on sce:length-arith; got: {:?}",
        err.error
    );
}

/// A `length-ref` field reads its length from the field `sce:length-field`
/// names, and the model holds that name inside the size: a length-ref field
/// that names none is refused by the parser as a missing attribute, so no
/// generator is handed a length with nowhere to read it from.
#[test]
fn forge_codec_length_ref_without_length_field_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="codec" name="x"><datamodel><sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="length-ref"/></datamodel></scxml>"#;
    let err = match sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("x"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("a length-ref field that names no length field must reject"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::MissingAttribute { ref attr, .. } if attr == "sce:length-field")
        ),
        "must surface as MissingAttribute of sce:length-field; got: {:?}",
        err.error
    );
}

/// `sce:length-field` names where a `length-ref` field's length is read
/// from, and no other size reads one: beside a `tail` it would be read by
/// nothing, so it is refused on the attribute rather than dropped.
#[test]
fn forge_codec_length_field_beside_another_size_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let scxml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="stray_length_field">
  <datamodel>
    <sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="tail"
               sce:length-field="len" sce:max-size="16"/>
  </datamodel>
</scxml>"#;
    let err = match sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("stray_length_field"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("a length field beside a tail must reject"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(**boxed, ValidationError::AttributeRuleViolated { ref attr, .. } if attr == "sce:length-field")
        ),
        "must surface as AttributeRuleViolated on sce:length-field; got: {:?}",
        err.error
    );
}

/// A bound attribute names its limit as a type's bracket does, `name=N`
/// (docs/adr/0077 section 8), and the number is the bracket's: at least one,
/// within 32 bits. A `name=N` whose number is not is refused on the
/// attribute that writes it, on a field, a repeat and a chain alike. The
/// grammar takes each of these texts (its pattern holds the name and digits),
/// so the refusal is the parser's.
#[test]
fn forge_codec_malformed_named_bound_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    for (imports, body, attr, what) in [
        (
            "",
            r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="frame=0"/>"#,
            "sce:max-size",
            "a named size of zero",
        ),
        (
            r#"<sce:import src="codec_simple_frame.scxml" kind="codec" as="elem"/>"#,
            r#"<sce:field id="n" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="items" type="elem" sce:byte="1" count="n" max-count="items=0"/>"#,
            "max-count",
            "a named count of zero",
        ),
        (
            r#"<sce:import src="codec_simple_frame.scxml" kind="codec" as="entry"/>"#,
            r#"<sce:field id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="ext" type="entry" sce:byte="1" max-depth="depth=4294967296"/>"#,
            "max-depth",
            "a named depth past 32 bits",
        ),
    ] {
        let scxml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="bad_bound">
  {imports}
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
        );
        let err = match sce_build::compile_forge_with_imports(
            &scxml,
            sce_build::DocumentLabel::symmetric("bad_bound"),
            sce_build::generator::Language::Rust,
            &resource_dir(),
            &sce_build::ForgeCompileOptions::default(),
        ) {
            Ok(_) => panic!("{what}: a malformed named bound must reject"),
            Err(e) => e,
        };
        assert!(
            matches!(
                err.error,
                ForgeError::Validation(ref boxed)
                    if matches!(**boxed, ValidationError::AttributeRuleViolated { attr: ref a, .. } if a == attr)
            ),
            "{what}: must surface as AttributeRuleViolated on {attr}; got: {:?}",
            err.error
        );
    }
}

/// RFC §synth-5-B length-arith validation: arithmetic offset must be ±1.
/// v1 grammar restricts the value (parser rejects 0 and `|x|>1`);
/// widening defers to a reachable consumer.
#[test]
fn forge_codec_length_arith_out_of_range_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    for bad in ["0", "+2", "-2", "5", "-3"] {
        let scxml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="bad_arith_range">
  <datamodel>
    <sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="len" sce:length-arith="{bad}" sce:max-size="16"/>
  </datamodel>
</scxml>"#
        );
        let result = sce_build::compile_forge_with_imports(
            &scxml,
            sce_build::DocumentLabel::symmetric("bad_arith_range"),
            sce_build::generator::Language::Rust,
            &resource_dir(),
            &sce_build::ForgeCompileOptions::default(),
        );
        let err = match result {
            Ok(_) => panic!("length-arith={bad} must reject (v1 limits to ±1)"),
            Err(e) => e,
        };
        assert!(
            matches!(
                err.error,
                ForgeError::Validation(ref boxed)
                    if matches!(**boxed, ValidationError::InvalidAttribute { ref attr, .. } if attr == "sce:length-arith")
            ),
            "length-arith={bad} must surface as InvalidAttribute; got: {:?}",
            err.error
        );
    }
}

// ────────────────────────────────────────────────────────────────────
// RFC variant-default-overlay — deploy.yaml-overrides-SCXML
// tests.
//
// The wire-spec invariants (bit positions, MID values) stay in the
// SCXML; the *choice* of which arm a default-constructed instance
// dispatches to moves into the deploy overlay so consumers pick
// their own default without forking the codec. These tests exercise
// the three observable outcomes:
//
//   1. Overlay names a codec + valid arm value → that arm becomes
//      the Default-trait starting arm, overriding any SCXML-side
//      `default="true"` marker.
//   2. Overlay is absent (compile-without-deploy path) → SCXML's
//      own `default="true"` marker carries the choice unchanged.
//      Preserves backward compat for the 107 existing
//      `compile_forge_with_imports` call sites.
//   3. Overlay names a value that no `<sce:arm value=...>` declares
//      → `codec/variant-default-overlay-arm-not-declared` fires
//      with a `Fix::ReplaceOneOf` carrying the declared arm values.
// ────────────────────────────────────────────────────────────────────

/// Build a minimal deploy YAML carrying only `variant_defaults:`.
/// `topology: {}` is the smallest legal value (HashMap<_, _>::new()
/// shape) — overlay-only tests do not need machines/platforms.
fn deploy_with_variant_defaults(entries: &[(&str, u64)]) -> String {
    let mut yaml = String::from("version: \"1.0\"\ntopology: {}\nvariant_defaults:\n");
    for (codec, arm_value) in entries {
        yaml.push_str(&format!("  {codec}: {arm_value:#x}\n"));
    }
    yaml
}

/// Compile `codec_variant_default_marker` with no deploy overlay —
/// the SCXML's `<sce:arm value="0x02" default="true"/>` marker is
/// the only signal. The generated Rust output bakes 0x02 into the
/// `Default::default()` call site for the outer codec's variant.
#[test]
fn forge_variant_default_overlay_absent_falls_back_to_scxml_marker() {
    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("compile without deploy must succeed — SCXML marker is sole signal");

    let (_, generated) = &output.files[0];
    // The SCXML marker picks arm 0x02 (codec_default_marker_arm_b)
    // as Default. Verify the generated Default impl references arm_b's
    // body type — the C++/Kotlin equivalent literals would also work,
    // but the Rust template emits `CodecDefaultMarkerArmB::default()`
    // verbatim in the variant's Default impl.
    assert!(
        generated.contains("CodecDefaultMarkerArmB"),
        "SCXML default marker selects arm 0x02 (arm_b); generated code must \
         reference CodecDefaultMarkerArmB. Output excerpt:\n{}",
        &generated[..generated.len().min(2000)]
    );
}

/// Parse `codec_variant_default_marker` and apply a deploy overlay
/// picking arm 0x01. Verify the parsed IR's `is_default` flag flips
/// from the SCXML-declared arm (0x02) to the overlay-declared arm
/// (0x01). This bypasses codegen so the test doesn't need the
/// orchestrator-level import resolution — the overlay step is
/// itself an IR mutation and is observable at the parser exit.
#[test]
fn forge_variant_default_overlay_overrides_scxml_marker() {
    use sce_build::forge::model::ForgeDocument;
    use sce_build::forge::parser::parse_forge_with_imports;
    use sce_build::forge::variant_default_overlay::apply_variant_default_overlay;
    use sce_build::mesh::deploy::parse_deploy_str;

    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    let mut parsed = parse_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
    )
    .expect("parse succeeds")
    .expect("forge document parsed");

    // SCXML side baseline: arm 0x02 carries `default="true"`.
    {
        let variant = match &parsed.document {
            ForgeDocument::Codec(c) => c.variant.as_ref().expect("codec has variant"),
            _ => panic!("expected codec document"),
        };
        let arm_a = variant.arms.iter().find(|a| a.value == 0x01).unwrap();
        let arm_b = variant.arms.iter().find(|a| a.value == 0x02).unwrap();
        assert!(!arm_a.is_default, "pre-overlay: arm_a (0x01) not default");
        assert!(arm_b.is_default, "pre-overlay: arm_b (0x02) is default");
    }

    let deploy_yaml = deploy_with_variant_defaults(&[("codec_variant_default_marker", 0x01)]);
    let deploy = parse_deploy_str(&deploy_yaml).expect("deploy parses");

    apply_variant_default_overlay(
        &mut parsed.document,
        &deploy,
        "codec_variant_default_marker",
    )
    .expect("overlay applies cleanly when arm value is declared");

    // Post-overlay: arm_a (0x01) becomes default, arm_b (0x02) loses
    // its SCXML-side default flag.
    let variant = match &parsed.document {
        ForgeDocument::Codec(c) => c.variant.as_ref().expect("codec still has variant"),
        _ => panic!("expected codec document"),
    };
    let arm_a = variant.arms.iter().find(|a| a.value == 0x01).unwrap();
    let arm_b = variant.arms.iter().find(|a| a.value == 0x02).unwrap();
    assert!(
        arm_a.is_default,
        "overlay 0x01 must set is_default on arm_a"
    );
    assert!(
        !arm_b.is_default,
        "overlay 0x01 must clear is_default on arm_b (SCXML marker overridden)"
    );
}

/// Compile `codec_variant_default_marker` with a deploy overlay whose
/// arm value is not declared by any `<sce:arm value=...>` —
/// `codec/variant-default-overlay-arm-not-declared` fires with the
/// declared arm values as a `Fix::ReplaceOneOf` candidate set.
#[test]
fn forge_variant_default_overlay_unknown_arm_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    use sce_build::mesh::deploy::parse_deploy_str;

    let scxml_path = resource_dir().join("codec_variant_default_marker.scxml");
    let content = std::fs::read_to_string(&scxml_path).expect("read fixture");

    // 0xff is not declared by any arm — the codec's variant only
    // names 0x01 and 0x02.
    let deploy_yaml = deploy_with_variant_defaults(&[("codec_variant_default_marker", 0xff)]);
    let deploy = parse_deploy_str(&deploy_yaml).expect("deploy parses");

    let result = sce_build::compile_forge_with_deploy(
        &content,
        sce_build::DocumentLabel::symmetric("codec_variant_default_marker"),
        sce_build::generator::Language::Rust,
        Some(&deploy),
        None,
    );
    let err = match result {
        Ok(_) => panic!("overlay names arm value 0xff that no <sce:arm> declares — must reject"),
        Err(e) => e,
    };

    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantDefaultOverlayArmNotDeclared {
                        ref codec, overlay_arm_value: 0xff, ref declared_arms,
                    } if codec == "codec_variant_default_marker"
                        && declared_arms == &[0x01u64, 0x02u64]
                )
        ),
        "must surface as ValidationError::CodecVariantDefaultOverlayArmNotDeclared \
         with declared_arms = [0x01, 0x02]; got: {:?}",
        err.error
    );
}

// ── RFC §synth-5-B variant parent-tag dispatch (4 parser/validator tests) ─
//
// Tests below exercise the parser + validator + diagnostic surface;
// the positive codegen round-trip is covered by
// `forge_parent_tag_round_trip_local_nonlocal` further down.

// RFC §synth-5-B parent-tag dispatch: the positive round-trip test
// (`forge_parent_tag_round_trip_local_nonlocal`
// below) exercises the full encode → decode → encode chain on a
// 2-arm parent-tag variant. The negative-path coverage lives in
// the four parse-time / cross-doc diagnostics:
// `forge_parent_tag_parent_tag_without_rpf_rejects`,
// `forge_parent_tag_parent_tag_flag_not_in_rpf_rejects`,
// `forge_parent_tag_parent_flag_derivation_conflict_rejects` (Q-3),
// `forge_parent_tag_parent_tag_variant_before_carrier_rejects` (Q-6).

/// Write a parent-tag-dispatch cross-codec fixture set to a fresh temp directory and
/// return the directory + the parent codec's SCXML path. Layout:
/// - `codec_b5nu_parent.scxml`     — parent envelope (header flags + embed)
/// - `codec_b5nu_keyexpr.scxml`    — parent-tag-dispatched variant carrier
/// - `codec_b5nu_local.scxml`      — Local arm body (1-byte payload)
/// - `codec_b5nu_nonlocal.scxml`   — Nonlocal arm body (2-byte payload)
///
/// Each fixture is independently parseable; cross-doc validation runs
/// when the parent resolves its imports through the temp directory.
fn parent_tag_write_round_trip_fixture(
    parent_extra_field: &str,
    parent_header_static: &str,
) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_fixture_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_keyexpr.scxml" kind="codec" as="codec_b5nu_keyexpr">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"{parent_header_static}/>
    </sce:flags>
    {parent_extra_field}
    <sce:embed id="key" type="codec_b5nu_keyexpr" sce:byte="1"/>
  </datamodel>
</scxml>"#
    );

    let keyexpr = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_local.scxml" kind="codec" as="codec_b5nu_local"/>
  <sce:import src="codec_b5nu_nonlocal.scxml" kind="codec" as="codec_b5nu_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="codec_b5nu_nonlocal" default="true"/>
      <sce:arm value="0x01" type="codec_b5nu_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_b5nu_parent.scxml"), &parent).expect("write parent");
    std::fs::write(dir.join("codec_b5nu_keyexpr.scxml"), keyexpr).expect("write keyexpr");
    std::fs::write(dir.join("codec_b5nu_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("codec_b5nu_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let parent_path = dir.join("codec_b5nu_parent.scxml");
    (dir, parent_path)
}

/// Parent-tag positive round-trip — a parent codec embeds a parent-tag-
/// dispatched variant codec. Codegen succeeds for Rust; emitted code
/// contains the `parent_flags`-driven decode dispatch and the encode-
/// side `_derived_header` local that OR's the active arm's bit into
/// the carrier byte. This exercises the full dispatch surface end-to-
/// end (variant_obj Parent branch + `parent_tag_derivation_block` +
/// `inject_parent_tag_carrier_suffix`).
#[test]
fn forge_parent_tag_round_trip_local_nonlocal_rust() {
    let (dir, parent_path) = parent_tag_write_round_trip_fixture("", "");

    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_b5nu_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("codegen must succeed for valid parent-tag variant");

    // Parent codec's encode emits a `_derived_header` local before any
    // byte append, and the carrier emit ORs it into `self.header`.
    let parent_rust = output
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_b5nu_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");
    assert!(
        parent_rust.contains("let _d_header_m: u8 ="),
        "parent encode must declare `_derived_header: u8`\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("CodecB5nuKeyexprVariantForm::CodecB5nuLocal(_) => 1"),
        "match must shift Local arm value 0x01 into bit 6 (0x40)\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("CodecB5nuKeyexprVariantForm::CodecB5nuNonlocal(_) => 0"),
        "match must shift Nonlocal arm value 0x00 into bit 6 (0x00)\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("w.write_u8(_c_header)?;"),
        "carrier emit must OR in _derived_header through the sink\n{parent_rust}"
    );

    // Child variant codec's decode dispatches on parent_flags.
    let keyexpr_rust = sce_build::compile_forge_with_imports(
        &std::fs::read_to_string(dir.join("codec_b5nu_keyexpr.scxml")).unwrap(),
        sce_build::DocumentLabel::symmetric("codec_b5nu_keyexpr"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("keyexpr codegen must succeed")
    .files
    .iter()
    .find(|(name, _)| name.contains("codec_b5nu_keyexpr"))
    .map(|(_, body)| body.clone())
    .expect("keyexpr codec emit");
    assert!(
        keyexpr_rust.contains("match tag {"),
        "β leaf variant decode must dispatch on caller-tag `match tag {{}}`\n{keyexpr_rust}"
    );
    assert!(
        keyexpr_rust.contains("pub fn decode(cursor: &mut SceCursor<'_>, tag: u8)"),
        "β leaf decode must take `tag: u8` parameter\n{keyexpr_rust}"
    );
    // Dispatcher self-gen cosmetic gap — variant-only
    // dispatchers (no own `<sce:field>` siblings before the variant)
    // must NOT emit the dead prefix-decode block. Downstream
    // follow-up: under `warnings = "deny"`, the unused `let raw = ...`
    // would trip rustc's `unused_variables` lint. Negative assertion
    // mirrors the 11287248 / b35dbb66 substring-pattern.
    assert!(
        !keyexpr_rust.contains("let raw = cursor.take_array::<0>();"),
        "variant-only dispatcher must NOT emit dead prefix-decode `let raw`\n{keyexpr_rust}"
    );
    assert!(
        !keyexpr_rust.contains("cursor.advance(0);"),
        "variant-only dispatcher must NOT emit no-op `cursor.advance(0)`\n{keyexpr_rust}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Rust compile+run: the owned mirror of a parent whose carrier bits are
/// derived from the arm an embedded dispatcher holds encodes the bytes the
/// projection followed by the borrowed `encode` writes.
///
/// The owned `encode` names the dispatcher's owned variant enum to derive the
/// carrier, so that enum has to be in scope in the parent's module, which the
/// goldens never exercise (none has a parent-tag derivation). Here the local arm
/// holds bytes, which makes the dispatcher, and so the parent, a borrowed
/// codec with an owned mirror. The owned header is left with the wrong bit on
/// purpose, so the frame is right only if the derivation runs on the owned
/// side too.
#[test]
fn forge_rust_parent_tag_owned_encode_runtime() {
    const HARNESS: &str = r#"// Injected by forge_rust_parent_tag_owned_encode_runtime.
#[cfg(test)]
mod tests {
    use crate::codec_b5nu_parent::CodecB5nuParent as Parent;
    use ::sce_forge_runtime::codec::SceCursor;

    fn owned_of(frame: &[u8]) -> crate::codec_b5nu_parent::CodecB5nuParentOwned {
        Parent::decode(&mut SceCursor::new(frame))
            .expect("decode parent frame")
            .try_into_owned()
            .expect("within every bound")
    }

    fn check(frame: &[u8]) {
        let owned = owned_of(frame);
        let projected = owned.as_borrowed().encode_to_vec();
        assert_eq!(projected.as_slice(), frame, "projection re-encodes the frame");
        assert_eq!(
            owned.encode_to_vec().as_slice(),
            projected.as_slice(),
            "owned encode must write what the projection writes"
        );

        // The carrier's M bit is derived from the arm, not read back: with it
        // cleared on the owned value both forms still write the arm's bit.
        let mut wrong = owned_of(frame);
        wrong.header ^= 0x40;
        assert_eq!(
            wrong.encode_to_vec().as_slice(),
            wrong.as_borrowed().encode_to_vec().as_slice(),
            "the derivation runs on the owned form as it does on the projection"
        );
    }

    #[test]
    fn the_local_arm_is_written_alike() {
        // header.M = 1 selects the local arm: a kind byte, then the bytes to the end.
        check(&[0x5du8, 0x07, 0xAA, 0xBB, 0xCC]);
    }

    #[test]
    fn the_nonlocal_arm_is_written_alike() {
        // header.M = 0 selects the nonlocal arm: a 16-bit payload.
        check(&[0x1du8, 0x12, 0x34]);
    }
}
"#;
    let (dir, _) = parent_tag_write_round_trip_fixture("", "");
    // The local arm carries bytes, so the dispatcher and the parent are borrowed.
    std::fs::write(
        dir.join("codec_b5nu_local.scxml"),
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="tail" sce:max-size="64"/>
  </datamodel>
</scxml>"#,
    )
    .expect("write local with bytes");
    rustc_test_codec_set_with_extra(
        &dir,
        &[
            "codec_b5nu_local.scxml",
            "codec_b5nu_nonlocal.scxml",
            "codec_b5nu_keyexpr.scxml",
            "codec_b5nu_parent.scxml",
        ],
        &[("owned_encode_roundtrip.rs", HARNESS)],
        "parent_tag_owned_encode_runtime",
    )
    .expect("an owned parent with a derived carrier must encode what its projection encodes");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A codec of one tail field has a minimum length of zero bytes, and a
/// minimum-length guard over zero guards nothing: `length < 0` is always false
/// for an unsigned length, which `rustc` (`unused_comparisons`) and `gcc` /
/// `g++` (`-Wtype-limits`) refuse under the warnings-as-errors the generated
/// code is built with. The guard is emitted only when there is a minimum to
/// guard, in every backend, so the three that refuse it compile and the three
/// that tolerate it do not carry a check that cannot fire.
#[test]
fn forge_a_codec_of_one_tail_field_has_no_vacuous_length_guard() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("sce_tail_only_fixture_{}_{id}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");
    let source = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="bytes" sce:byte="0" sce:bit-size="tail" sce:max-size="64"/>
  </datamodel>
</scxml>"#;
    std::fs::write(dir.join("codec_tail_only.scxml"), source).expect("write fixture");
    let set = ["codec_tail_only.scxml"];

    rustc_compile_codec_set(&dir, &set, "tail_only_rust")
        .expect("a one-tail-field codec must compile under rustc -D warnings");
    compile_codec_set_cpp(&dir, &set, "tail_only_cpp")
        .expect("a one-tail-field codec must compile under g++ -Werror");
    compile_codec_set_c11(&dir, &set, "tail_only_c11")
        .expect("a one-tail-field codec must compile under gcc -Werror");

    // The backends that tolerate the comparison must not carry it either.
    for lang in [
        sce_build::generator::Language::Go,
        sce_build::generator::Language::Kotlin,
        sce_build::generator::Language::Python,
    ] {
        let output = sce_build::compile_forge_with_imports(
            source,
            sce_build::DocumentLabel::symmetric("codec_tail_only"),
            lang,
            &dir,
            &sce_build::ForgeCompileOptions::default(),
        )
        .expect("codegen of a one-tail-field codec");
        for (name, body) in &output.files {
            for line in body.lines() {
                let squeezed: String = line.split_whitespace().collect();
                assert!(
                    !(squeezed.contains("rameLen<0") || squeezed.contains("rame_len<0")),
                    "{lang:?} {name}: a length compared with a zero minimum: {line}"
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dispatch-inversion β (caller-tag) shape — fixture writer with
/// parent-side `<sce:variant-dispatch flag="header.M"/>` declared on
/// the import and a β-shape leaf (no `tag=` attribute, no RPF). Mirrors the
/// pure-β `parent_tag_inversion_beta_write_fixture` shape but kept under
/// its original name so the original positive round-trip test can
/// assert the encode-side `_derived_header` block fires.
fn parent_tag_inversion_write_round_trip_fixture() -> (std::path::PathBuf, std::path::PathBuf) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_inv_fixture_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_keyexpr.scxml" kind="codec" as="codec_b5nu_keyexpr">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="codec_b5nu_keyexpr" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let keyexpr = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_local.scxml" kind="codec" as="codec_b5nu_local"/>
  <sce:import src="codec_b5nu_nonlocal.scxml" kind="codec" as="codec_b5nu_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="codec_b5nu_nonlocal" default="true"/>
      <sce:arm value="0x01" type="codec_b5nu_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_b5nu_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_b5nu_keyexpr.scxml"), keyexpr).expect("write keyexpr");
    std::fs::write(dir.join("codec_b5nu_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("codec_b5nu_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let parent_path = dir.join("codec_b5nu_parent.scxml");
    (dir, parent_path)
}

/// Dispatch-inversion positive round-trip — parent's import-site
/// `<sce:variant-dispatch flag="header.M"/>` drives the new parent-local
/// validator and the new collector data-source path. Encode-side
/// codegen output must be byte-identical to the legacy leaf-side form
/// (parent's `_derived_header` local + match block over the variant's
/// active arm) — the inversion path must emit the same codegen
/// output as the leaf-side form.
#[test]
fn forge_parent_tag_inversion_round_trip_emits_derive_block() {
    let (dir, parent_path) = parent_tag_inversion_write_round_trip_fixture();

    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_b5nu_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("inversion-form codegen must succeed");

    let parent_rust = output
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_b5nu_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");
    // Parent encode block sourced from parent.embed_dispatch produces
    // the same locals + match shape as the legacy leaf-side path.
    assert!(
        parent_rust.contains("let _d_header_m: u8 ="),
        "parent encode must declare `_derived_header: u8` from inversion source\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("CodecB5nuKeyexprVariantForm::CodecB5nuLocal(_) => 1"),
        "match must shift Local arm value 0x01 into bit 6 (0x40)\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("w.write_u8(_c_header)?;"),
        "carrier emit must OR in _derived_header through the sink\n{parent_rust}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Dispatch-inversion negative: parent's `<sce:variant-dispatch
/// flag="header.X"/>` references a flag `X` that is not declared on
/// carrier `header`. Cross-doc validator surfaces
/// `codec/variant-dispatch-flag-not-resolved` with the declared flag
/// names as repair candidates.
#[test]
fn forge_parent_tag_inversion_flag_not_resolved_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_inv_flag_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_keyexpr.scxml" kind="codec" as="codec_b5nu_keyexpr">
    <sce:variant-dispatch flag="header.X"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="codec_b5nu_keyexpr" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let keyexpr = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_local.scxml" kind="codec" as="codec_b5nu_local"/>
  <sce:import src="codec_b5nu_nonlocal.scxml" kind="codec" as="codec_b5nu_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="codec_b5nu_nonlocal" default="true"/>
      <sce:arm value="0x01" type="codec_b5nu_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_b5nu_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_b5nu_keyexpr.scxml"), keyexpr).expect("write keyexpr");
    std::fs::write(dir.join("codec_b5nu_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("codec_b5nu_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let parent_path = dir.join("codec_b5nu_parent.scxml");
    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_b5nu_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("undeclared flag must surface variant-dispatch-flag-not-resolved"),
        Err(e) => e,
    };
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecVariantDispatchFlagNotResolved {
                parent_codec,
                embedded_alias,
                flag_source,
                ..
            } => {
                assert_eq!(parent_codec, "codec_b5nu_parent");
                assert_eq!(embedded_alias, "codec_b5nu_keyexpr");
                assert_eq!(flag_source, "header.X");
            }
            other => panic!("expected CodecVariantDispatchFlagNotResolved, got: {other:?}"),
        },
        other => panic!("expected CodecVariantDispatchFlagNotResolved, got: {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// Dispatch-inversion β shape — pure caller-tag round-trip.
///
/// Leaf has **no** `<sce:requires-parent-flags>` and its
/// `<sce:variant>` carries **no** `tag=` attribute (the β
/// caller-tag shape). Decode signature is therefore `decode(cursor, tag: u8)`.
/// Parent declares `<sce:variant-dispatch flag="header.M"/>` so the
/// parent's decode call site extracts `(header >> 6) & 0x1` and
/// passes the masked value as the leaf's `tag` argument.
///
/// Encode side stays byte-identical to the legacy form (per the
/// RFC's "same codegen output" promise) — only the data source for
/// `_derived_header` shifts from `leaf.codec_parent_tag_*` to
/// `parent.embed_dispatch`.
fn parent_tag_inversion_beta_write_fixture() -> (std::path::PathBuf, std::path::PathBuf) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_beta_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_beta_keyexpr.scxml" kind="codec" as="codec_b5nu_beta_keyexpr">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="codec_b5nu_beta_keyexpr" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let keyexpr = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_beta_local.scxml" kind="codec" as="codec_b5nu_beta_local"/>
  <sce:import src="codec_b5nu_beta_nonlocal.scxml" kind="codec" as="codec_b5nu_beta_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="codec_b5nu_beta_nonlocal" default="true"/>
      <sce:arm value="0x01" type="codec_b5nu_beta_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_b5nu_beta_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_b5nu_beta_keyexpr.scxml"), keyexpr).expect("write keyexpr");
    std::fs::write(dir.join("codec_b5nu_beta_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("codec_b5nu_beta_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let parent_path = dir.join("codec_b5nu_beta_parent.scxml");
    (dir, parent_path)
}

/// Dispatch-inversion β — leaf decode gains `tag: u8`; parent
/// decode call site extracts the tag from the carrier and passes it.
#[test]
fn forge_parent_tag_inversion_beta_emits_caller_tag_signature() {
    let (dir, parent_path) = parent_tag_inversion_beta_write_fixture();

    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let output = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_b5nu_beta_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("β-shape parent codegen must succeed");

    let leaf_path = dir.join("codec_b5nu_beta_keyexpr.scxml");
    let leaf_content = std::fs::read_to_string(&leaf_path).expect("read leaf");
    // β leaf must compile on all 6 backends to satisfy the
    // 5-backend parity contract — smoke each language so a
    // single-language regression doesn't slip through.
    for lang in emitting_backends()
        .into_iter()
        // Rust: compiled outside this loop, the parent above and the leaf
        // below, where its output is asserted on.
        .filter(|lang| *lang != sce_build::generator::Language::Rust)
    {
        let mut opts = sce_build::ForgeCompileOptions::default();
        if matches!(lang, sce_build::generator::Language::Go) {
            opts.go_module_prefix = Some("github.com/test/codec".to_string());
        }
        let _ = sce_build::compile_forge_with_imports(
            &content,
            sce_build::DocumentLabel::symmetric("codec_b5nu_beta_parent"),
            lang,
            &dir,
            &opts,
        )
        .unwrap_or_else(|e| panic!("β-shape parent codegen failed on {lang:?}: {e:?}"));
        let _ = sce_build::compile_forge_with_imports(
            &leaf_content,
            sce_build::DocumentLabel::symmetric("codec_b5nu_beta_keyexpr"),
            lang,
            &dir,
            &opts,
        )
        .unwrap_or_else(|e| panic!("β-shape leaf codegen failed on {lang:?}: {e:?}"));
    }
    let leaf_output = sce_build::compile_forge_with_imports(
        &leaf_content,
        sce_build::DocumentLabel::symmetric("codec_b5nu_beta_keyexpr"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("β-shape leaf codegen must succeed");

    let leaf_rust = leaf_output
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_b5nu_beta_keyexpr"))
        .map(|(_, body)| body.clone())
        .expect("β leaf codec emit");
    // β leaf gains `tag: u8` decode parameter.
    assert!(
        leaf_rust.contains("pub fn decode(cursor: &mut SceCursor<'_>, tag: u8)"),
        "β leaf decode must take `tag: u8` parameter\n{leaf_rust}"
    );
    // β leaf encode is sink-based with no extra positional args —
    // active arm from enum discriminant.
    assert!(
        leaf_rust.contains("pub fn encode<K: SceSink>(&self, w: &mut K)"),
        "β leaf encode must be sink-based with (&self, w: &mut K) signature\n{leaf_rust}"
    );
    // β leaf dispatches by matching the `tag` parameter directly.
    assert!(
        leaf_rust.contains("match tag {"),
        "β leaf decode must `match tag {{}}`\n{leaf_rust}"
    );

    let parent_rust = output
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_b5nu_beta_parent"))
        .map(|(_, body)| body.clone())
        .expect("β parent codec emit");
    // Parent decode call site extracts the tag from the carrier byte
    // and passes the masked u8 value to the leaf's decode.
    assert!(
        parent_rust.contains("(header >> 6) & 0x1"),
        "parent decode must compute `(header >> 6) & 0x1` for `tag` arg\n{parent_rust}"
    );
    // Encode side remains byte-identical — the `_derived_header`
    // derivation block still fires (data source: parent.embed_dispatch).
    assert!(
        parent_rust.contains("let _d_header_m: u8 ="),
        "parent encode still derives `_derived_header` via inversion source\n{parent_rust}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Dispatch-inversion static-value conflict: parent's `<sce:flag
/// name="M" value="0x01"/>` static constant conflicts with the
/// variant-dispatch derivation
/// (the bit is derived from the active arm, not a constant).
/// Cross-doc validator surfaces `codec/variant-dispatch-flag-has-static-value`.
#[test]
fn forge_parent_tag_inversion_dispatch_flag_static_value_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    let (dir, parent_path) = parent_tag_write_round_trip_fixture(
        "",                 // no extra middle field
        r#" value="0x01""#, // STATIC value= on M flag conflicts with dispatch
    );

    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let err = match sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_b5nu_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("cross-doc validator must reject the static-value conflict"),
        Err(e) => e,
    };

    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantDispatchFlagHasStaticValue {
                        ref parent_codec, ref carrier, ref flag, ..
                    } if parent_codec == "codec_b5nu_parent"
                        && carrier == "header"
                        && flag == "M"
                )
        ),
        "got: {:?}",
        err.error
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dispatch-inversion declaration-order negative — parent puts the
/// embed field BEFORE the flags-carrier header field, breaking the
/// carrier-before-variant rule. Cross-doc validator surfaces
/// `codec/variant-dispatch-carrier-after-embed`.
#[test]
fn forge_parent_tag_inversion_dispatch_carrier_after_embed_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_qD5_order_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Parent puts the embed field BEFORE the flags-carrier header field
    // — a declaration-order violation under the inversion form.
    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_qD5_keyexpr.scxml" kind="codec" as="codec_b5nu_qD5_keyexpr">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:embed id="key" type="codec_b5nu_qD5_keyexpr" sce:byte="0"/>
    <sce:flags id="header" sce:type="uint8" sce:byte="2" sce:bit-size="8">
      <sce:flag name="M" bit="6"/>
    </sce:flags>
  </datamodel>
</scxml>"#;
    let keyexpr = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_b5nu_qD5_local.scxml" kind="codec" as="codec_b5nu_qD5_local"/>
  <sce:import src="codec_b5nu_qD5_nonlocal.scxml" kind="codec" as="codec_b5nu_qD5_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="codec_b5nu_qD5_nonlocal" default="true"/>
      <sce:arm value="0x01" type="codec_b5nu_qD5_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;
    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;
    std::fs::write(dir.join("codec_b5nu_qD5_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_b5nu_qD5_keyexpr.scxml"), keyexpr).expect("write keyexpr");
    std::fs::write(dir.join("codec_b5nu_qD5_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("codec_b5nu_qD5_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let err = match sce_build::compile_forge_with_imports(
        parent,
        sce_build::DocumentLabel::symmetric("codec_b5nu_qD5_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    ) {
        Ok(_) => panic!("cross-doc validator must reject the order violation"),
        Err(e) => e,
    };
    assert!(
        matches!(
            err.error,
            ForgeError::Validation(ref boxed)
                if matches!(
                    **boxed,
                    ValidationError::CodecVariantDispatchCarrierAfterEmbed {
                        ref parent_codec, ref carrier, ..
                    } if parent_codec == "codec_b5nu_qD5_parent"
                        && carrier == "header"
                )
        ),
        "got: {:?}",
        err.error
    );
    // On the carrier's row, which names it; the embed it must precede
    // rides `related` on its own row — a relation between two fields,
    // reported with both coordinates rather than as two indices in prose.
    assert_eq!(err.location.line, Some(10), "{err:?}");
    let related: Vec<_> = err
        .related()
        .iter()
        .map(|site| (site.role, site.location.line, site.actual.as_deref()))
        .collect();
    assert_eq!(
        related,
        [(
            sce_build::forge::error::RelatedRole::MustFollow,
            Some(9),
            Some("key")
        )]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// RFC §synth-5-B dispatcher consumer-parity — three independent gaps
// surfaced by a consumer against
// pin `b719ee3e`. Tests below pin the textbook closures:
//
// * Gap 2 (`forge_parent_tag_consumer_parity_alias_neq_stem_rust`) —
//   parent imports the dispatcher with `as="renamed_alias"` distinct
//   from the dispatcher's stem; the encode-side match must reference
//   the dispatcher's stem-derived variant enum, not the alias's
//   PascalCase. The earlier regression `forge_parent_tag_round_trip_local_
//   nonlocal_rust` happens to use `as == stem`, which masked this bug.
//
// * Gap 3 (`forge_parent_tag_consumer_parity_present_if_gated_rust`) —
//   parent gates the dispatcher embed with `sce:present-if`; the
//   encode-side derivation must wrap the match in `Option` handling
//   (`if let Some` for Rust; absent → derived carrier bit = 0).
//
// * Gap 1 positive (`forge_parent_tag_consumer_parity_chain_forwarding_
//   resolves`) — dispatcher itself receives the flag via its own
//   `<sce:flag-inputs>` and forwards it to the arm body via a bare-
//   name `<sce:flag-bind source="...">` on the variant-arm import
//   (the flag-inversion surface replaces the legacy RPF chain mechanism).
//   The negative pair (chain_unresolved/chain_bit_drift) is gone —
//   their typed validators were removed with the RPF struct.

/// Parent-tag-dispatch consumer-parity Gap 2 — alias ≠ stem at the parent's
/// import. The dispatcher's stem (`b5nu_consumer_disp`) drives the
/// emitted variant enum type (`B5nuConsumerDispVariant`); the parent
/// imports it under `as="renamed_alias"`. Regression: the original
/// `embed_type_pascal: filters::to_pascal_case(alias.clone())` would
/// have emitted `RenamedAliasVariant::...` — failing to compile.
#[test]
fn forge_parent_tag_consumer_parity_alias_neq_stem_rust() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_alias_neq_stem_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_consumer_disp.scxml" kind="codec" as="renamed_alias">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="renamed_alias" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let disp = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_consumer_local.scxml" kind="codec" as="b5nu_consumer_local"/>
  <sce:import src="b5nu_consumer_nonlocal.scxml" kind="codec" as="b5nu_consumer_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="b5nu_consumer_nonlocal" default="true"/>
      <sce:arm value="0x01" type="b5nu_consumer_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("b5nu_consumer_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("b5nu_consumer_disp.scxml"), disp).expect("write disp");
    std::fs::write(dir.join("b5nu_consumer_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("b5nu_consumer_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let output = sce_build::compile_forge_with_imports(
        parent,
        sce_build::DocumentLabel::symmetric("b5nu_consumer_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("codegen must succeed when alias differs from dispatcher stem");

    let parent_rust = output
        .files
        .iter()
        .find(|(name, _)| name.contains("b5nu_consumer_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");

    // The emit MUST reference the dispatcher's stem-derived variant
    // enum (`B5nuConsumerDispVariant`), NOT the consumer's alias
    // PascalCased (`RenamedAliasVariant`).
    assert!(
        parent_rust.contains("B5nuConsumerDispVariantForm::B5nuConsumerLocal(_) => 1"),
        "match must use dispatcher's stem-derived variant enum name; \
         got:\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("B5nuConsumerDispVariantForm::B5nuConsumerNonlocal(_) => 0"),
        "match must reference Nonlocal arm via stem-derived enum; \
         got:\n{parent_rust}"
    );
    assert!(
        !parent_rust.contains("RenamedAliasVariant"),
        "emit must NOT contain alias-derived `RenamedAliasVariant` \
         (Gap 2 regression);\n{parent_rust}"
    );
    // The parent reads the dispatcher's arm through the dispatcher's own source
    // (ADR 0058), by path, so it imports the struct alone: a variant enum named
    // for the derivation is one more name that nothing reads.
    assert!(
        parent_rust.contains("use super::b5nu_consumer_disp::B5nuConsumerDisp;"),
        "use statement must import the struct alone; got:\n{parent_rust}"
    );
    assert!(
        !parent_rust.contains("B5nuConsumerDispVariant}"),
        "use statement must not name the variant enum; got:\n{parent_rust}"
    );

    // RFC §synth-5-B dispatcher self-gen — end-to-end rustc-compile
    // verification of the full 4-codec emit (parent + dispatcher + 2
    // arm bodies). Substring assertions above check shape; this proves
    // composition into a compilable crate.
    rustc_compile_codec_set(
        &dir,
        &[
            "b5nu_consumer_parent.scxml",
            "b5nu_consumer_disp.scxml",
            "b5nu_consumer_local.scxml",
            "b5nu_consumer_nonlocal.scxml",
        ],
        "alias_neq_stem",
    )
    .expect("alias-neq-stem fixture must rustc-compile clean");

    let _ = std::fs::remove_dir_all(&dir);
}

/// The parent of Gap 3 and its documents, written to a fresh directory named
/// by `label` that the caller removes: `header` holds `R` (bit 4), the gate
/// of the embedded dispatcher `key`, and `M` (bit 6), the tag of its arm,
/// `0` for the two-byte `nonlocal` (the default) and `1` for the one-byte
/// `local`.
fn gated_dispatch_fixture(label: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_{label}_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Parent has header.R (presence gate) AND header.M (variant tag).
    // The dispatcher embed `key` is gated by header.R; when R=0 the
    // keyexpr field is absent on the wire, and the encode keeps the M the
    // header the source presents holds.
    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_consumer_gated_disp.scxml" kind="codec" as="b5nu_consumer_gated_disp">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="R" bit="4"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="b5nu_consumer_gated_disp" sce:byte="1" sce:present-if="header.R"/>
  </datamodel>
</scxml>"#;

    let disp = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_consumer_gated_local.scxml" kind="codec" as="b5nu_consumer_gated_local"/>
  <sce:import src="b5nu_consumer_gated_nonlocal.scxml" kind="codec" as="b5nu_consumer_gated_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="b5nu_consumer_gated_nonlocal" default="true"/>
      <sce:arm value="0x01" type="b5nu_consumer_gated_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("b5nu_consumer_gated_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("b5nu_consumer_gated_disp.scxml"), disp).expect("write disp");
    std::fs::write(dir.join("b5nu_consumer_gated_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("b5nu_consumer_gated_nonlocal.scxml"), nonlocal)
        .expect("write nonlocal");
    dir
}

/// Parent-tag-dispatch consumer-parity Gap 3 — parent gates the dispatcher embed
/// with `sce:present-if`. Encode-side derivation maps the body's `Option`
/// to the tag of the arm it holds; with the embed absent nothing says the
/// flag, and the carrier keeps the bit the source presents (docs/adr/0065 §6
/// R4a), as the decode left it.
/// Regression: the original emitter produced `match &self.<f>.body { ... }`
/// unconditionally — fails to compile when `<f>` is `Option<T>`; a later one
/// wrote the flag clear for an absent embed, so a frame with `R=0, M=1`
/// decoded and encoded again lost its `M`.
#[test]
fn forge_parent_tag_consumer_parity_present_if_gated_rust() {
    let dir = gated_dispatch_fixture("present_if");
    let parent =
        std::fs::read_to_string(dir.join("b5nu_consumer_gated_parent.scxml")).expect("read parent");

    let output = sce_build::compile_forge_with_imports(
        &parent,
        sce_build::DocumentLabel::symmetric("b5nu_consumer_gated_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("codegen must succeed when dispatcher embed is present-if-gated");

    let parent_rust = output
        .files
        .iter()
        .find(|(name, _)| name.contains("b5nu_consumer_gated_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");

    // The match is mapped over the body's `Option`: without it the emit reads
    // the dispatcher's arm of a body that may be absent and fails to compile.
    assert!(
        parent_rust.contains("let _d_header_m: Option<u8> = src.key().map(|_x| match "),
        "the tag must be the arm of the present-if-gated embed, and none \
         where it is absent;\n{parent_rust}"
    );
    // With no body there the fold leaves the presented M in place.
    assert!(
        parent_rust.contains(
            "if let Some(_n) = _d_header_m {\n            \
             _c_header = (_c_header & !0x40) | (_n << 6);"
        ),
        "M must be folded into the header only where the embed says it;\n{parent_rust}"
    );
    assert!(
        !parent_rust.contains("None => 0 }"),
        "an absent embed must not write M clear;\n{parent_rust}"
    );
    // Defensive — the unconditional pattern must not appear.
    assert!(
        !parent_rust.contains("match &self.key.body {"),
        "emit must NOT use the unconditional `match &self.key.body` shape \
         (Gap 3 regression);\n{parent_rust}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Rust compile+run of the Gap 3 parent: each frame decodes and encodes back
/// to itself. With `R` clear the dispatcher is absent and nothing says `M`,
/// so the encode keeps the `M` the decode read (docs/adr/0065 §6 R4a); with
/// `R` set the arm the body holds says it, whatever the stored header holds.
///
/// Turns red where `derive_parent_tag` writes `M` for an absent body (the
/// `unsaid` branch), as it once wrote it clear: `0x40` then encodes as
/// `0x00`.
#[test]
fn forge_parent_tag_consumer_parity_present_if_gated_rust_runtime() {
    const HARNESS: &str = r#"// Injected by forge_parent_tag_consumer_parity_present_if_gated_rust_runtime.
#[cfg(test)]
mod tests {
    use crate::b5nu_consumer_gated_parent::B5nuConsumerGatedParent as Parent;
    use ::sce_forge_runtime::codec::SceCursor;

    fn round_trip(frame: &[u8]) {
        let v = Parent::decode(&mut SceCursor::new(frame)).expect("decode parent frame");
        assert_eq!(v.encode_to_vec().as_slice(), frame, "re-encode must be byte-exact");
    }

    #[test]
    fn an_absent_key_keeps_the_m_the_frame_holds() {
        let frame = [0x40u8];
        let v = Parent::decode(&mut SceCursor::new(&frame)).expect("decode parent frame");
        assert!(v.key.is_none(), "R clear leaves the key out");
        assert_eq!(v.header, 0x40, "the decode keeps M");
        round_trip(&frame);
    }

    #[test]
    fn an_absent_key_keeps_m_clear_too() {
        round_trip(&[0x00u8]);
    }

    #[test]
    fn a_present_key_writes_the_m_of_its_arm() {
        // M = 1: the one-byte local arm; M = 0: the two-byte nonlocal arm.
        round_trip(&[0x50u8, 0x07]);
        round_trip(&[0x10u8, 0x12, 0x34]);
        // The arm says M, not the stored header.
        let frame = [0x50u8, 0x07];
        let mut v = Parent::decode(&mut SceCursor::new(&frame)).expect("decode parent frame");
        v.header &= !0x40;
        assert_eq!(v.encode_to_vec().as_slice(), &frame);
    }
}
"#;
    let dir = gated_dispatch_fixture("present_if_runtime");
    rustc_test_codec_set_with_extra(
        &dir,
        &[
            "b5nu_consumer_gated_local.scxml",
            "b5nu_consumer_gated_nonlocal.scxml",
            "b5nu_consumer_gated_disp.scxml",
            "b5nu_consumer_gated_parent.scxml",
        ],
        &[("gated_parent_roundtrip.rs", HARNESS)],
        "present_if_gated_runtime",
    )
    .expect("a parent whose gated dispatcher is absent must write back the M it read");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Parent-tag-dispatch consumer-parity Gap 1 positive — dispatcher itself
/// declares `<sce:requires-parent-flags>` forwarding the carrier; an
/// arm body that consults a sibling parent flag (other than the
/// variant tag flag) resolves against the dispatcher's forwarding
/// source. Regression: the original `validate_cross_codec_parent_flags`
/// would have errored with the legacy "no field named X" message.
#[test]
fn forge_parent_tag_consumer_parity_chain_forwarding_resolves() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_chain_pos_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // dispatcher: β-shape variant (caller-tag) + flag-input `N` that
    // the dispatcher receives from its grandparent and forwards to
    // arm_a via a bare-name flag-bind on the variant-arm import.
    // Chain-forwarding is no longer a separate mechanism — it is just
    // a parent codec whose `<sce:flag-bind source="N">` references
    // its own `<sce:flag-input name="N">` rather than a local
    // carrier flag (the flag-inversion surface folded the legacy
    // parent-flags chain forwarding into the flag-input shape).
    let dispatcher = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_chain_arm_a.scxml" kind="codec" as="b5nu_chain_arm_a">
    <sce:flag-bind input="N" source="N"/>
  </sce:import>
  <sce:import src="b5nu_chain_arm_b.scxml" kind="codec" as="b5nu_chain_arm_b"/>
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="b5nu_chain_arm_b" default="true"/>
      <sce:arm value="0x01" type="b5nu_chain_arm_a"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    // arm_a declares its own flag-input `N` — the dispatcher
    // satisfies this via `<sce:flag-bind input="N" source="N"/>` on
    // its variant-arm import, forwarding its own `n` parameter.
    let arm_a = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:present-if="N"/>
  </datamodel>
</scxml>"#;

    let arm_b = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("b5nu_chain_disp.scxml"), dispatcher).expect("write disp");
    std::fs::write(dir.join("b5nu_chain_arm_a.scxml"), arm_a).expect("write arm_a");
    std::fs::write(dir.join("b5nu_chain_arm_b.scxml"), arm_b).expect("write arm_b");

    // Cross-doc validator at the dispatcher level walks each arm
    // body's RPF and resolves them against the dispatcher (parent).
    // With the chain-aware validator, the Forwarding source covers
    // arm_a's `header.N` need. Codegen for the dispatcher itself
    // succeeds (independent of any grandparent's embedding).
    let output = sce_build::compile_forge_with_imports(
        dispatcher,
        sce_build::DocumentLabel::symmetric("b5nu_chain_disp"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("chain-forwarding source must resolve arm body's RPF");

    // Dispatcher self-gen — the dispatcher's own generated
    // decode/encode must thread `n` (the dispatcher's own flag-input
    // parameter, name resolved via `<sce:flag-bind source="N"/>`'s
    // bare-name chain-forwarder shape) to arm bodies, NOT a bare
    // `header` identifier (which would reference a nonexistent local
    // at decode and a nonexistent field at encode).
    let disp_rust = output
        .files
        .iter()
        .find(|(name, _)| name.contains("b5nu_chain_disp"))
        .map(|(_, body)| body.clone())
        .expect("dispatcher codec emit");
    // Decode site: arm body's decode receives the dispatcher's `n`
    // input verbatim (FlagBindSource::Input passthrough).
    assert!(
        disp_rust.contains("B5nuChainArmA::read_into(cursor, _b, n)"),
        "dispatcher decode must pass `n` to arm_a; got:\n{disp_rust}"
    );
    assert!(
        !disp_rust.contains("B5nuChainArmA::read_into(cursor, _b, header)"),
        "dispatcher decode must NOT pass bare `header`;\n{disp_rust}"
    );
    // Encode site: arm_a says `N` itself (its one gated field), so it is
    // handed nothing, and neither is the dispatcher: it says `N` by that arm,
    // and arm_b does not read it (docs/adr/0065 §6 R4e).
    assert!(
        disp_rust.contains("B5nuChainArmAForm::write_form(_b, w)?"),
        "dispatcher encode must thread the sink alone to arm_a; got:\n{disp_rust}"
    );
    assert!(
        disp_rust.contains("B5nuChainArmAWire::input_n(_b))"),
        "dispatcher must say `N` by the arm that reads it; got:\n{disp_rust}"
    );
    assert!(
        !disp_rust.contains("b.encode(w, self.header)"),
        "dispatcher encode must NOT reference `self.header` \
         (no such field on chain-forwarder dispatcher);\n{disp_rust}"
    );

    // RFC §synth-5-B dispatcher self-gen — end-to-end rustc-compile
    // verification of the dispatcher + 2 arm bodies. Validates Gap
    // 4/5's Forwarding-source argument substitution produces actually
    // compilable Rust (not just shape-correct strings).
    rustc_compile_codec_set(
        &dir,
        &[
            "b5nu_chain_disp.scxml",
            "b5nu_chain_arm_a.scxml",
            "b5nu_chain_arm_b.scxml",
        ],
        "chain_forwarding",
    )
    .expect("chain-forwarding dispatcher must rustc-compile clean");

    let _ = std::fs::remove_dir_all(&dir);
}

// RFC §synth-5-B dispatcher self-gen — per-backend regression fixtures for the variant arm
// dispatch substitution when the dispatcher resolves the flag carrier
// via Forwarding (own `<sce:requires-parent-flags>`). Each fixture
// reuses the same dispatcher + arm body fixture set and asserts the
// language-specific emit shape catches Gap 4/5 (Forwarding-source
// argument substitution) + per-backend variant body discrimination
// (Gap 7 Go field-presence, Gap 8 Python `.kind` string).

/// Helper — write the standard dispatcher-self-gen fixture set
/// (flag-inversion shape): dispatcher with its own
/// `<sce:flag-input name="N">` (chain-forwarder receiving N from its
/// own caller) + variant arm imports binding arm_a's input `N` via
/// bare-name source (`<sce:flag-bind input="N" source="N"/>`), plus
/// arm_a (declares `<sce:flag-input name="N">`) and arm_b (plain).
fn parent_tag_dsg_write_fixture(namespace: &str) -> (std::path::PathBuf, String, String, String) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_dsg_{namespace}_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir dsg fixture");

    let disp_id = format!("b5nu_dsg_{namespace}_disp");
    let arm_a_id = format!("b5nu_dsg_{namespace}_arm_a");
    let arm_b_id = format!("b5nu_dsg_{namespace}_arm_b");

    let dispatcher = format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="{arm_a_id}.scxml" kind="codec" as="{arm_a_id}">
    <sce:flag-bind input="N" source="N"/>
  </sce:import>
  <sce:import src="{arm_b_id}.scxml" kind="codec" as="{arm_b_id}"/>
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="{arm_b_id}" default="true"/>
      <sce:arm value="0x01" type="{arm_a_id}"/>
    </sce:variant>
  </datamodel>
</scxml>"#
    );

    let arm_a = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8" sce:present-if="N"/>
  </datamodel>
</scxml>"#;

    let arm_b = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join(format!("{disp_id}.scxml")), &dispatcher).expect("write disp");
    std::fs::write(dir.join(format!("{arm_a_id}.scxml")), arm_a).expect("write arm_a");
    std::fs::write(dir.join(format!("{arm_b_id}.scxml")), arm_b).expect("write arm_b");

    (dir, disp_id, arm_a_id, arm_b_id)
}

/// Helper — invoke `compile_forge_with_imports` on the dispatcher SCXML
/// and return the dispatcher's emitted source. Uses `golden_options`
/// so per-language requirements (e.g. Go's `go_module_prefix`) are
/// satisfied. The file lookup tolerates Kotlin's nested package-path
/// emit by searching both the disp_id stem and a PascalCase variant.
fn parent_tag_dsg_compile_disp(
    dir: &std::path::Path,
    disp_id: &str,
    lang: sce_build::generator::Language,
) -> String {
    let src = std::fs::read_to_string(dir.join(format!("{disp_id}.scxml")))
        .expect("read dispatcher SCXML");
    let output = sce_build::compile_forge_with_imports(
        &src,
        sce_build::DocumentLabel::symmetric(disp_id),
        lang,
        dir,
        &golden_options(lang),
    )
    .expect("dispatcher codegen must succeed (chain-forwarding fixture)");
    let pascal = parent_tag_id_to_pascal(disp_id);
    output
        .files
        .iter()
        .find(|(name, _)| name.contains(disp_id) || name.contains(&pascal))
        .map_or_else(
            || {
                let names: Vec<&str> = output.files.iter().map(|(n, _)| n.as_str()).collect();
                panic!("dispatcher codec emit not found; available files: {names:?}");
            },
            |(_, body)| body.clone(),
        )
}

fn parent_tag_id_to_pascal(id: &str) -> String {
    id.split('_')
        .map(|s| {
            let mut c = s.chars();
            match c.next() {
                Some(ch) => ch.to_uppercase().chain(c).collect::<String>(),
                None => String::new(),
            }
        })
        .collect()
}

/// RFC §synth-5-B dispatcher self-gen — rustc-compile harness.
/// Compile every SCXML in `scxml_filenames` to Rust via
/// `compile_forge_with_imports`, write the emitted `.rs` files into a
/// standalone temp Cargo project that depends on the workspace's
/// `sce-forge-runtime` via path, and invoke `cargo build`. The harness
/// closes the systemic learning that `feedback_byte_goldens_not_compile`
/// captured for byte goldens — substring assertions check shape, but
/// only an end-to-end rustc invocation proves the emit actually
/// composes into a compilable crate. Returns `Ok(())` on clean build
/// and `Err(stderr-with-stdout)` on any failure.
fn rustc_compile_codec_set(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    test_id: &str,
) -> Result<(), String> {
    rustc_run_codec_set(
        dir,
        scxml_filenames,
        &[],
        test_id,
        "build",
        RustcProfile::Alloc,
    )
}

/// `<sce:test-vector>` round-trip runtime harness. Same setup as
/// `rustc_compile_codec_set` but invokes `cargo test` so the
/// sidecar's `#[test]` functions actually execute. Required when a
/// fixture's assertion IS the verification (e.g. multi-byte
/// length-ref locks the simple-path let-binding refactor — byte
/// goldens only prove sidecar SOURCE is stable; running the
/// generated round-trip is what proves the codec encodes and
/// decodes the multi-byte payload correctly at runtime).
fn rustc_test_codec_set(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    test_id: &str,
) -> Result<(), String> {
    rustc_run_codec_set(
        dir,
        scxml_filenames,
        &[],
        test_id,
        "test",
        RustcProfile::Alloc,
    )
}

/// Variant of `rustc_test_codec_set` that injects extra hand-written
/// source files into the temp Cargo project alongside the generated
/// codec modules. Required when the regression assertion is a
/// cross-codec runtime invariant (e.g. parent → dispatcher arg-order
/// round-trip) that `<sce:test-vector>` cannot express because it is
/// flat-field-only and does not decode through variant arms / embeds.
///
/// `extra_sources` entries are `(filename_with_ext, file_contents)`
/// pairs; the helper writes each into the project's `src/` and adds
/// the expected `mod` declaration to `src/lib.rs`. Use the `_test`
/// suffix to opt into the same `#[cfg(test)] mod` wrapper the
/// generated sidecars receive.
fn rustc_test_codec_set_with_extra(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    extra_sources: &[(&str, &str)],
    test_id: &str,
) -> Result<(), String> {
    rustc_run_codec_set(
        dir,
        scxml_filenames,
        extra_sources,
        test_id,
        "test",
        RustcProfile::Alloc,
    )
}

/// Which tier the generated codec set is compiled against.
///
/// The two are genuinely different compile targets, not a verbosity knob:
/// `NoAlloc` has no allocator at all, so any reachable `alloc` symbol is a
/// hard error. It is the only way to prove that an owned mirror holding
/// lists / embedded bodies reaches the heap-free tier.
#[derive(Clone, Copy, PartialEq)]
enum RustcProfile {
    /// std-class consumer: the `alloc` feature on, heap facade exercised.
    Alloc,
    /// The same consumer at the debug info cargo's default dev profile asks
    /// for, whatever the run's environment says. A build machine and the
    /// disk-bound CI lane both turn it down, and the compiler lays out types
    /// for full debug info that it never lays out otherwise.
    AllocFullDebugInfo,
    /// MCU-class consumer: `#![no_std]`, no allocator, no `alloc` feature.
    NoAlloc,
}

fn rustc_run_codec_set(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    extra_sources: &[(&str, &str)],
    test_id: &str,
    cargo_subcommand: &str,
    profile: RustcProfile,
) -> Result<(), String> {
    let mut all_files =
        generate_files_for_codec_set(dir, scxml_filenames, sce_build::generator::Language::Rust)?;
    all_files.extend(
        extra_sources
            .iter()
            .map(|(name, content)| (name.to_string(), content.to_string())),
    );
    rustc_run_generated_set(all_files, test_id, cargo_subcommand, profile)
}

fn rustc_run_generated_set(
    all_files: Vec<(String, String)>,
    test_id: &str,
    cargo_subcommand: &str,
    profile: RustcProfile,
) -> Result<(), String> {
    rustc_run_generated_set_on(all_files, test_id, cargo_subcommand, profile, None)
}

/// A Rust toolchain other than the run's own, as [`rustc_run_generated_set_on`]
/// builds a set with it.
struct RustToolchain {
    /// The directory its `cargo` and `rustc` are in.
    bin: std::path::PathBuf,
    /// What every crate of the build is compiled with (`RUSTFLAGS`).
    rustflags: &'static str,
    /// The target directory under `target/`: one of its own, since a compiler
    /// reads no other compiler's artifacts.
    target_dir: &'static str,
}

/// [`rustc_run_generated_set`] on `toolchain`, or on the run's own where it is
/// `None`.
fn rustc_run_generated_set_on(
    all_files: Vec<(String, String)>,
    test_id: &str,
    cargo_subcommand: &str,
    profile: RustcProfile,
    toolchain: Option<&RustToolchain>,
) -> Result<(), String> {
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    // Standalone temp Cargo project. `[workspace]` empty section
    // detaches it from the enclosing SCE workspace's `[workspace]`
    // root so its target dir / resolver / member set is isolated.
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let proj_dir = std::env::temp_dir().join(format!("sce_rustc_check_{test_id}_{pid}_{counter}"));
    std::fs::create_dir_all(proj_dir.join("src")).map_err(|e| format!("mkdir src: {e}"))?;

    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let forge_runtime = std::path::Path::new(manifest_dir)
        .join("..")
        .join("backends/rust/forge-runtime")
        .canonicalize()
        .map_err(|e| format!("canonicalize sce-forge-runtime: {e}"))?;
    // A `bytes`-returning algorithm imports `SceBytes` / `CapacityExceeded`
    // from the shared leaf crate through the runtime's `portable` re-export
    // (docs/adr/0053, amendment of 2026-12-07), so the harness project depends
    // on the runtime alone, as a consumer does, and a unit that named the leaf
    // crate itself would not compile here.
    //
    // A generated codec's `VecSink` import and `encode_to_vec` facade exist
    // where the runtime is built with `alloc`, and a generated bounded
    // collection's slots are on the heap there and in the value elsewhere: the
    // runtime asks its own feature (`with_alloc!`, `slots::Slots`;
    // docs/adr/0053, amendment of 2026-12-07), so this crate declares no
    // feature for generated code, as no consumer does. The alloc profile turns
    // `alloc` on for the runtime crates, so the heap facade is exercised in
    // the rustc-check + sidecar round-trip tests; the no-alloc profile leaves
    // it off, which is what makes a reachable `alloc` symbol a hard error
    // rather than a silent dependency.
    let dep_features = match profile {
        RustcProfile::Alloc | RustcProfile::AllocFullDebugInfo => r#", features = ["alloc"]"#,
        RustcProfile::NoAlloc => "",
    };
    let cargo_toml = format!(
        r#"[package]
name = "sce_rustc_check_{test_id}"
version = "0.0.1"
edition = "2021"

[lib]
path = "src/lib.rs"

[dependencies]
sce-forge-runtime = {{ path = "{}", default-features = false{dep_features} }}

[workspace]

# RFC §5.B dispatcher self-gen — mirror the strictness
# a downstream consumer applies in their workspace (`warnings = "deny"`).
# Lint regressions like dead `let raw` bindings for variant-only
# dispatchers (R125c2 cosmetic Gap) become hard compile errors here,
# so the harness catches them at SCE-side fixture time.
[lints.rust]
warnings = "deny"
"#,
        forge_runtime.display(),
    );
    std::fs::write(proj_dir.join("Cargo.toml"), cargo_toml)
        .map_err(|e| format!("write Cargo.toml: {e}"))?;

    // Write each generated `.rs` file under src/ and declare it in
    // src/lib.rs. Multiple compile_forge_with_imports invocations on
    // sibling SCXML may emit identical sidecar/helper files (test
    // vectors etc.); the dedupe set keeps src/ tidy and lib.rs's
    // `pub mod` declarations unique. Non-`.rs` emits (e.g. test JSON
    // sidecars) are filtered out — they're not source modules.
    let mut lib_rs = String::new();
    if profile == RustcProfile::NoAlloc {
        // No `std`, and deliberately no `#[global_allocator]`: the bare-metal
        // shape a generated codec must reach.
        lib_rs.push_str("#![no_std]\n");
    }
    // The crate names the runtime it declares: a set whose units name nothing
    // of it leaves the dependency unused, which a build that denies warnings
    // refuses.
    lib_rs.push_str("use sce_forge_runtime as _;\n");
    let mut seen: HashSet<String> = HashSet::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        let ext_is_rs = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e == "rs");
        if !ext_is_rs {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        // A test-vector sidecar ends with `_test` and is a module of its
        // own beside its unit's, declared as a consumer declares it
        // (`#[cfg(test)] mod <unit>_test;`): it reads the unit through
        // `super` and the runtime by absolute paths, so it needs no scope
        // of imports from the crate that holds it.
        let is_test_sidecar = stem.ends_with("_test");
        if !seen.insert(stem.to_string()) {
            continue;
        }
        std::fs::write(proj_dir.join("src").join(format!("{stem}.rs")), content)
            .map_err(|e| format!("write {stem}.rs: {e}"))?;
        if is_test_sidecar {
            lib_rs.push_str(&format!("#[cfg(test)]\nmod {stem};\n"));
        } else {
            lib_rs.push_str(&format!("pub mod {stem};\n"));
        }
    }
    std::fs::write(proj_dir.join("src/lib.rs"), lib_rs)
        .map_err(|e| format!("write lib.rs: {e}"))?;

    // One cargo target dir shared across all harness invocations, to
    // amortize the sce-forge-runtime (path dep) build rather than rebuild
    // it per test. Concurrent harness tests invoke cargo against this dir
    // simultaneously; collision-safety is NOT per-test isolation (there is
    // no per-id target dir) but two real mechanisms: (1) cargo's
    // target-dir lock serializes concurrent builds — a dirty path dep is
    // rebuilt once while the others wait; (2) each test's unique package
    // name `sce_rustc_check_{test_id}` gets its own fingerprint/output
    // subdir within the shared target. Verified stable under max-contention
    // stress (dirty path dep + cold target, repeated) — the serialization
    // only costs wall-clock, never correctness.
    let workspace_target = std::path::Path::new(manifest_dir)
        .join("..")
        .join("target")
        .join(toolchain.map_or("sce_rustc_check", |t| t.target_dir));

    let run = common::run_cargo_offline_first(&proj_dir, || {
        let mut cmd = match toolchain {
            Some(t) => {
                // Its own compiler, whatever a rustup proxy on the path or a
                // toolchain file would pick, with its flags alone. A warning
                // refuses nothing there, whatever the caller's cargo is told
                // (scripts/lib/rust_warnings.sh): a release's lints are its
                // own, and the run's own toolchain judges the set by them.
                let mut cmd = std::process::Command::new(t.bin.join("cargo"));
                cmd.env("RUSTC", t.bin.join("rustc"))
                    .env("RUSTFLAGS", t.rustflags)
                    .env("CARGO_BUILD_WARNINGS", "warn")
                    .env_remove("CARGO_ENCODED_RUSTFLAGS")
                    .env_remove("RUSTUP_TOOLCHAIN");
                cmd
            }
            None => std::process::Command::new("cargo"),
        };
        cmd.arg(cargo_subcommand)
            .arg("--quiet")
            .current_dir(&proj_dir)
            .env("CARGO_TARGET_DIR", &workspace_target);
        // The generated crate's own documentation, every warning an error, as
        // a consumer's doc lane builds it: a broken link in a generated doc
        // comment stops it there.
        if cargo_subcommand == "doc" {
            cmd.arg("--no-deps").env("RUSTDOCFLAGS", "-D warnings");
        }
        if profile == RustcProfile::AllocFullDebugInfo {
            cmd.env("CARGO_PROFILE_DEV_DEBUG", "full")
                .env("CARGO_PROFILE_TEST_DEBUG", "full");
        }
        cmd
    });
    let output = run.output;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "cargo {cargo_subcommand} FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            proj_dir.display()
        ));
    }

    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// The generated Rust of a codec of every shape documents with no warning, a
/// broken intra-doc link among them: a consumer builds its codecs' docs with
/// `RUSTDOCFLAGS="-D warnings"`, and a link the generator writes to an item
/// that has moved (a static that went to `{Codec}Wire`) stops it in every file.
///
/// A codec that takes a profile and holds a list the protocol bounds by nothing
/// declares `{Codec}In` and no `{Codec}` (docs/adr/0077 §7), so a doc of its
/// view that names `{Codec}` links nothing. The generator takes such a codec
/// with views only, so the views run adds the query value set, whose codecs
/// all take a profile with no lent alias: a list, a variant and a chain.
#[test]
fn the_generated_codecs_document_with_no_broken_link() {
    use sce_build::generator::Language;
    let set = [
        "codec_repeat_elem.scxml",
        "codec_repeat_basic.scxml",
        "codec_tlv_entry.scxml",
        "codec_tlv_chain_basic.scxml",
        "codec_zenoh_locator.scxml",
        "codec_embed_basic.scxml",
        "codec_present_if_basic.scxml",
        "codec_zenoh_put.scxml",
        "codec_default_marker_arm_a.scxml",
        "codec_default_marker_arm_b.scxml",
        "codec_variant_default_marker.scxml",
        "codec_cbor_map.scxml",
        "codec_content_line_event.scxml",
    ];
    for views in [false, true] {
        let mut opts = golden_options(Language::Rust);
        opts.views = views;
        let mut documents = set.to_vec();
        if views {
            documents.extend_from_slice(QUERY_VALUE_SET);
        }
        let files =
            generate_files_for_codec_set_with(&resource_dir(), &documents, Language::Rust, opts)
                .expect("the codec set generates");
        if views {
            // The run is about a module with no `{Codec}`: hold the set to
            // having one, so a fixture that gains a bound cannot empty it.
            let (_, zbuf) = files
                .iter()
                .find(|(name, _)| {
                    std::path::Path::new(name)
                        .file_name()
                        .is_some_and(|n| n == "codec_zenoh_value_zbuf.rs")
                })
                .expect("the query value set generates codec_zenoh_value_zbuf.rs");
            assert!(
                zbuf.contains("pub struct CodecZenohValueZbufIn<")
                    && !zbuf.contains("pub type CodecZenohValueZbuf<"),
                "codec_zenoh_value_zbuf must take a profile with no lent alias:\n{zbuf}"
            );
        }
        let id = if views {
            "doc_links_views"
        } else {
            "doc_links"
        };
        rustc_run_generated_set(files, id, "doc", RustcProfile::Alloc).unwrap_or_else(|e| {
            panic!("views {views}: the generated docs link what they name:\n{e}")
        });
    }
}

/// The growable profile holds a field in a type that names `{ usize::MAX }` as
/// its bound. Full debug info describes a type's arguments, so a type that
/// carried that bound as an array would stop every consumer on cargo's default
/// dev profile while a build at reduced debug info compiled it. A generated
/// codec is written over any profile, so the types are laid out only where a
/// consumer names `Heap`: the function below that decodes at it.
#[test]
fn a_growable_field_compiles_at_the_debug_info_a_consumer_builds_with() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "sce_growable_full_debug_{}_{id}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");
    for (name, kind) in [
        ("codec_growable_bytes", "bytes"),
        ("codec_growable_text", "string"),
    ] {
        let source = format!(
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="{kind}" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="16"/>
  </datamodel>
</scxml>"#
        );
        std::fs::write(dir.join(format!("{name}.scxml")), source).expect("write fixture");
    }
    let set = ["codec_growable_bytes.scxml", "codec_growable_text.scxml"];
    const CONSUMER: &str = r#"// Injected by a_growable_field_compiles_at_the_debug_info_a_consumer_builds_with.
use crate::codec_growable_bytes::CodecGrowableBytesIn;
use crate::codec_growable_text::CodecGrowableTextIn;
use ::sce_forge_runtime::codec::{CodecError, Heap, SceCursor};

pub fn bytes(frame: &[u8]) -> Result<CodecGrowableBytesIn<Heap>, CodecError> {
    CodecGrowableBytesIn::<Heap>::decode(&mut SceCursor::new(frame))
}

pub fn text(frame: &[u8]) -> Result<CodecGrowableTextIn<Heap>, CodecError> {
    CodecGrowableTextIn::<Heap>::decode(&mut SceCursor::new(frame))
}
"#;

    rustc_run_codec_set(
        &dir,
        &set,
        &[("growing_consumer.rs", CONSUMER)],
        "growable_full_debug_info",
        "build",
        RustcProfile::AllocFullDebugInfo,
    )
    .expect("a growable field must compile at full debug info");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Parent-tag dispatcher self-gen — Cpp dispatcher emit threads its
/// own `<sce:flag-input name="N">` parameter (snake `n`) to arm body
/// decode/encode calls via the bare-name flag-bind on the variant arm
/// import (flag-inversion chain-forwarder shape).
#[test]
fn forge_parent_tag_dispatcher_self_gen_cpp() {
    let (dir, disp_id, arm_a_id, arm_b_id) = parent_tag_dsg_write_fixture("cpp");
    let disp = parent_tag_dsg_compile_disp(&dir, &disp_id, sce_build::generator::Language::Cpp);
    let arm_a_pascal = parent_tag_id_to_pascal(&arm_a_id);
    assert!(
        disp.contains(&format!("{arm_a_pascal}::decode(cursor, n)")),
        "Cpp dispatcher decode must pass `n` to arm_a; got:\n{disp}"
    );
    assert!(
        !disp.contains(&format!("{arm_a_pascal}::decode(cursor, header)")),
        "Cpp dispatcher decode must NOT pass bare `header`;\n{disp}"
    );
    let arm_a_file = format!("{arm_a_id}.scxml");
    let arm_b_file = format!("{arm_b_id}.scxml");
    let disp_file = format!("{disp_id}.scxml");
    compile_codec_set_cpp(
        &dir,
        &[&disp_file, &arm_a_file, &arm_b_file],
        "forge_parent_tag_dispatcher_self_gen_cpp",
    )
    .expect("Cpp dispatcher emit must compile under g++ -Werror");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Parent-tag dispatcher self-gen — Kotlin dispatcher emit threads its
/// `N` flag-input parameter to arm body encode calls (Kotlin uses
/// to_camel_case; single-letter uppercase `N` is identity).
#[test]
fn forge_parent_tag_dispatcher_self_gen_kotlin() {
    let (dir, disp_id, arm_a_id, arm_b_id) = parent_tag_dsg_write_fixture("kotlin");
    let disp = parent_tag_dsg_compile_disp(&dir, &disp_id, sce_build::generator::Language::Kotlin);
    assert!(
        disp.contains("N: UByte"),
        "Kotlin dispatcher must declare `N: UByte` flag-input param; got:\n{disp}"
    );
    assert!(
        !disp.contains("this.header"),
        "Kotlin dispatcher must NOT reference this.header on chain-forwarder dispatcher;\n{disp}"
    );
    let disp_file = format!("{disp_id}.scxml");
    let arm_a_file = format!("{arm_a_id}.scxml");
    let arm_b_file = format!("{arm_b_id}.scxml");
    compile_codec_set_kotlin(
        &dir,
        &[&disp_file, &arm_a_file, &arm_b_file],
        "forge_parent_tag_dispatcher_self_gen_kotlin",
    )
    .expect("Kotlin dispatcher emit must compile under kotlinc -Werror");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Parent-tag dispatcher self-gen — Go dispatcher emit threads its `N`
/// flag-input parameter at arm calls (Go uses to_camel_case for input
/// names; single-letter uppercase `N` is identity).
#[test]
fn forge_parent_tag_dispatcher_self_gen_go() {
    let (dir, disp_id, arm_a_id, arm_b_id) = parent_tag_dsg_write_fixture("go");
    let disp = parent_tag_dsg_compile_disp(&dir, &disp_id, sce_build::generator::Language::Go);
    let arm_a_pascal = parent_tag_id_to_pascal(&arm_a_id);
    assert!(
        disp.contains(&format!("Decode{arm_a_pascal}(cursor, N)")),
        "Go dispatcher decode must pass `N` to arm_a; got:\n{disp}"
    );
    // RFC §synth-5-B writer-based encode: the arm body is written into the
    // parent sink. Arm A says `N` by the field gated on it alone
    // (docs/adr/0065 §6 R4a), so the dispatcher, printed from its plan, hands
    // its encode none: the arm reads it off its own value.
    assert!(
        disp.contains(&format!("{arm_a_id}.EncodeSource(_b.Body(), w)"))
            && !disp.contains("Encode(w, N)"),
        "Go dispatcher encode must write arm A's body into `w` and hand it no `N`; got:\n{disp}"
    );
    assert!(
        !disp.contains("s.Header"),
        "Go dispatcher must NOT reference s.Header on chain-forwarder dispatcher;\n{disp}"
    );
    let disp_file = format!("{disp_id}.scxml");
    let arm_a_file = format!("{arm_a_id}.scxml");
    let arm_b_file = format!("{arm_b_id}.scxml");
    compile_codec_set_go(
        &dir,
        &[&disp_file, &arm_a_file, &arm_b_file],
        "forge_parent_tag_dispatcher_self_gen_go",
    )
    .expect("Go dispatcher emit must compile under `go build ./... && go vet ./...`");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Parent-tag dispatcher self-gen — C11 dispatcher emit threads its `n`
/// flag-input parameter (snake_case) at arm calls.
#[test]
fn forge_parent_tag_dispatcher_self_gen_c11() {
    let (dir, disp_id, arm_a_id, arm_b_id) = parent_tag_dsg_write_fixture("c11");
    let disp = parent_tag_dsg_compile_disp(&dir, &disp_id, sce_build::generator::Language::C11);
    assert!(
        disp.contains("uint8_t n"),
        "C11 dispatcher must declare `uint8_t n` flag-input param; got:\n{disp}"
    );
    assert!(
        !disp.contains("decode(cursor, out->header)") && !disp.contains("decode(cursor, self->header)"),
        "C11 dispatcher must NOT reference out->/self->header at arm calls on chain-forwarder dispatcher;\n{disp}"
    );
    let disp_file = format!("{disp_id}.scxml");
    let arm_a_file = format!("{arm_a_id}.scxml");
    let arm_b_file = format!("{arm_b_id}.scxml");
    compile_codec_set_c11(
        &dir,
        &[&disp_file, &arm_a_file, &arm_b_file],
        "forge_parent_tag_dispatcher_self_gen_c11",
    )
    .expect("C11 dispatcher emit must compile under gcc -Werror");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Parent-tag dispatcher self-gen Gap 7 — the Go consumer, printed from its
/// plan, dispatches on the arm type the printed dispatcher holds, each named
/// by the dispatcher's package, and NOT by a bare arm type name (which would
/// lack its package qualifier when arm bodies live in separate packages).
#[test]
fn forge_parent_tag_consumer_field_presence_dispatch_go() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_go_consumer_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_go_disp.scxml" kind="codec" as="b5nu_go_disp">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="b5nu_go_disp" sce:byte="1"/>
  </datamodel>
</scxml>"#;
    let disp = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_go_local.scxml" kind="codec" as="b5nu_go_local"/>
  <sce:import src="b5nu_go_nonlocal.scxml" kind="codec" as="b5nu_go_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="b5nu_go_nonlocal" default="true"/>
      <sce:arm value="0x01" type="b5nu_go_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;
    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;
    std::fs::write(dir.join("b5nu_go_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("b5nu_go_disp.scxml"), disp).expect("write disp");
    std::fs::write(dir.join("b5nu_go_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("b5nu_go_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let output = sce_build::compile_forge_with_imports(
        parent,
        sce_build::DocumentLabel::symmetric("b5nu_go_parent"),
        sce_build::generator::Language::Go,
        &dir,
        &golden_options(sce_build::generator::Language::Go),
    )
    .expect("Go consumer codegen must succeed");
    let parent_go = output
        .files
        .iter()
        .find(|(name, _)| name.contains("b5nu_go_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");

    // The dispatcher and its parent are printed from their plans
    // (docs/adr/0081 step 4): the dispatcher presents its arm as an
    // interface, so the parent switches on the arm type it holds, each named
    // by the dispatcher's package (Gap 7: never a bare arm type).
    assert!(
        parent_go.contains("\tswitch src.Key().Body().(type) {\n"),
        "Go consumer must switch on the arm type the embedded body holds; got:\n{parent_go}"
    );
    assert!(
        parent_go
            .contains("\tcase b5nu_go_disp.B5nuGoDispVariantB5nuGoLocal:\n\t\t_pHeaderM |= 0x1\n"),
        "Go consumer must dispatch on the Local arm by its qualified type; got:\n{parent_go}"
    );
    assert!(
        parent_go.contains("\tcase b5nu_go_disp.B5nuGoDispVariantB5nuGoNonlocal:\n"),
        "Go consumer must dispatch on the Nonlocal arm by its qualified type; got:\n{parent_go}"
    );
    assert!(
        !parent_go.contains("Body.B5nuGoLocal") && !parent_go.contains("case B5nuGoDisp"),
        "Go consumer must name no arm field and no unqualified arm type (Gap 7);\n{parent_go}"
    );
    compile_codec_set_go(
        &dir,
        &[
            "b5nu_go_parent.scxml",
            "b5nu_go_disp.scxml",
            "b5nu_go_local.scxml",
            "b5nu_go_nonlocal.scxml",
        ],
        "forge_parent_tag_consumer_field_presence_dispatch_go",
    )
    .expect("Go consumer dispatch emit must compile under `go build ./... && go vet ./...`");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Parent-tag dispatcher self-gen Gap 8 — the Python consumer derives the
/// dispatch flag from the arm the dispatcher holds, read through the
/// dispatcher's own `tag`, which tells the arm by its class: the value of a
/// printed dispatcher holds the arm itself (docs/adr/0081 step 4).
#[test]
fn forge_parent_tag_consumer_kind_string_dispatch_python() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_b5nu_py_consumer_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_py_disp.scxml" kind="codec" as="b5nu_py_disp">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="b5nu_py_disp" sce:byte="1"/>
  </datamodel>
</scxml>"#;
    let disp = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="b5nu_py_local.scxml" kind="codec" as="b5nu_py_local"/>
  <sce:import src="b5nu_py_nonlocal.scxml" kind="codec" as="b5nu_py_nonlocal"/>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="b5nu_py_nonlocal" default="true"/>
      <sce:arm value="0x01" type="b5nu_py_local"/>
    </sce:variant>
  </datamodel>
</scxml>"#;
    let local = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;
    let nonlocal = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="payload" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"#;
    std::fs::write(dir.join("b5nu_py_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("b5nu_py_disp.scxml"), disp).expect("write disp");
    std::fs::write(dir.join("b5nu_py_local.scxml"), local).expect("write local");
    std::fs::write(dir.join("b5nu_py_nonlocal.scxml"), nonlocal).expect("write nonlocal");

    let output = sce_build::compile_forge_with_imports(
        parent,
        sce_build::DocumentLabel::symmetric("b5nu_py_parent"),
        sce_build::generator::Language::Python,
        &dir,
        &golden_options(sce_build::generator::Language::Python),
    )
    .expect("Python consumer codegen must succeed");
    let parent_py = output
        .files
        .iter()
        .find(|(name, _)| name.contains("b5nu_py_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");

    // The parent and the dispatcher are printed from their plans (docs/adr/
    // 0081 step 4): the dispatcher's value holds the arm itself, and the
    // parent derives M from the tag the dispatcher's own `tag` answers for
    // the arm the body holds, masked to M's one bit.
    assert!(
        parent_py.contains("    _p_header_m = 0\n") && parent_py.contains(".tag(src.key) & 0x1\n"),
        "Python consumer must derive M through the dispatcher's `tag`; got:\n{parent_py}"
    );
    assert!(
        !parent_py.contains(".body.kind"),
        "Python consumer reads no `kind` of a printed dispatcher;\n{parent_py}"
    );
    compile_codec_set_python(
        &dir,
        &[
            "b5nu_py_parent.scxml",
            "b5nu_py_disp.scxml",
            "b5nu_py_local.scxml",
            "b5nu_py_nonlocal.scxml",
        ],
        "forge_parent_tag_consumer_kind_string_dispatch_python",
    )
    .expect("Python consumer dispatch emit must py_compile under `python3 -W error`");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether `binary`, which `test_id`'s harness (`compile_codec_set_*`) compiles
/// with, is missing here. Then the harness is given up, through
/// [`sce_build::toolchain::skipped`]: a developer without (say) `kotlinc` can
/// still run the rest, and a lane that requires its tools fails instead.
///
/// Resolution goes through [`sce_build::toolchain`], which searches
/// past `PATH` into the versioned install directories distributions
/// use. A `PATH`-only probe reports "absent" for a Clang installed as
/// `/usr/lib/llvm-19/bin/clang`, and this function's answer decides
/// whether a whole backend's compile harness runs — so a wrong "absent"
/// silently removes coverage rather than failing.
fn lacks(test_id: &str, binary: &str) -> bool {
    if sce_build::toolchain::locate(binary).is_some() {
        return false;
    }
    sce_build::toolchain::skipped(&format!("{test_id}: no {binary} found"));
    true
}

/// Generate per-backend emit files for the given SCXML inputs.
///
/// Mirrors the rustc harness's generation pass: walks each input
/// SCXML, calls `compile_forge_with_imports` for it (which transitively
/// resolves imports + emits files for every imported codec), and
/// returns the flat list of (filename, content) tuples ready to write
/// into a temp project. Filters out test-vector sidecars whose
/// extension doesn't match the target backend's source extension —
/// e.g. a `.json` sidecar isn't a Cpp source so it's silently dropped
/// before reaching the compiler.
fn generate_files_for_codec_set(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    lang: sce_build::generator::Language,
) -> Result<Vec<(String, String)>, String> {
    generate_files_for_codec_set_with(
        dir,
        scxml_filenames,
        lang,
        golden_options_for(lang, dir, scxml_filenames),
    )
}

/// `golden_options` with a deployment that holds `capacity` entries of
/// `codec_repeat_basic`'s list, whose bound is 32 (docs/adr/0077 §7).
fn with_capacity_of_frags(
    lang: sce_build::generator::Language,
    capacity: u32,
) -> sce_build::ForgeCompileOptions {
    let mut opts = golden_options(lang);
    opts.codec_capacities = [(
        "codec_repeat_basic".to_string(),
        [("frags".to_string(), capacity)].into(),
    )]
    .into();
    opts
}

/// The file of the Rust deployment `name` of the codec set `documents`, at
/// `capacities` (docs/adr/0077 §7).
fn deployment_file(
    documents: &[&str],
    name: &str,
    capacities: sce_build::forge::model::CodecCapacities,
    gates: std::collections::BTreeMap<String, String>,
) -> Result<(String, String), sce_build::forge::deployment::RustDeploymentError> {
    let output = deployment_output(documents, name, capacities, gates)?;
    Ok(output
        .files
        .into_iter()
        .next()
        .expect("a deployment is one file"))
}

/// [`deployment_file`] with the documents it read.
fn deployment_output(
    documents: &[&str],
    name: &str,
    capacities: sce_build::forge::model::CodecCapacities,
    gates: std::collections::BTreeMap<String, String>,
) -> Result<sce_build::generator::GeneratedOutput, sce_build::forge::deployment::RustDeploymentError>
{
    let paths: Vec<std::path::PathBuf> = documents.iter().map(|d| resource_dir().join(d)).collect();
    let refs: Vec<&std::path::Path> = paths.iter().map(|p| p.as_path()).collect();
    let deployment = sce_build::forge::deployment::RustDeployment {
        name: name.to_string(),
        capacities,
        storage: Default::default(),
        gates,
        source: "deploy.yaml".to_string(),
    };
    sce_build::compile_rust_deployment(
        &refs,
        &deployment,
        &golden_options(sce_build::generator::Language::Rust),
    )
}

/// A deployment that holds two of `codec_repeat_basic`'s list of 32.
fn narrow_frags() -> sce_build::forge::model::CodecCapacities {
    [(
        "codec_repeat_basic".to_string(),
        [("frags".to_string(), 2)].into(),
    )]
    .into()
}

/// A deployment's capacity is what a form that stores a field holds, and the
/// field's bound stays the language (docs/adr/0077 §7): a frame inside the bound
/// and past the capacity is refused by the eager decode on that deployment with
/// `CapacityExceeded` and read by the view, which stores nothing; a frame past
/// the bound is malformed for both. The deployment is a type of its own file, so
/// the tree's `Inline` still holds the bound, in the same build.
#[test]
fn a_form_that_stores_refuses_past_its_capacity_and_a_view_reads_on() {
    const HARNESS: &str = r#"// Injected by a_form_that_stores_refuses_past_its_capacity_*.
#[cfg(test)]
mod tests {
    use crate::codec_nested_parent::CodecNestedParentIn;
    use crate::codec_repeat_basic::{CodecRepeatBasic, CodecRepeatBasicIn, CodecRepeatBasicView};
    use crate::narrow::Narrow;
    use ::sce_forge_runtime::codec::{CodecError, Lent, SceCursor};

    type Held<'a> = CodecRepeatBasicIn<Lent<'a, Narrow>>;

    // Three entries: inside the bound of 32, past the capacity of 2.
    const THREE: [u8; 7] = [3, 0, 1, 0, 2, 0, 3];
    // Two entries, which the capacity holds.
    const TWO: [u8; 5] = [2, 0, 1, 0, 2];
    // A count past the bound: malformed, whatever a form holds.
    const PAST: [u8; 1] = [33];

    #[test]
    fn the_eager_decode_holds_its_capacity() {
        let held = Held::decode(&mut SceCursor::new(&TWO)).expect("two entries");
        assert_eq!(held.frags.len(), 2);
        assert_eq!(
            Held::decode(&mut SceCursor::new(&THREE)).err(),
            Some(CodecError::CapacityExceeded)
        );
        assert_eq!(
            CodecRepeatBasicIn::<Narrow>::decode(&mut SceCursor::new(&THREE)).err(),
            Some(CodecError::CapacityExceeded)
        );
    }

    #[test]
    fn the_tree_holds_no_deployment_capacity() {
        let held = CodecRepeatBasic::decode(&mut SceCursor::new(&THREE)).expect("three");
        assert_eq!(held.frags.len(), 3);
    }

    #[test]
    fn a_view_stores_nothing_and_reads_up_to_the_bound() {
        let view = CodecRepeatBasicView::decode(&mut SceCursor::new(&THREE)).expect("three");
        assert_eq!(view.frags.len(), 3);
    }

    // The eager decode reads past the third entry, which it does not hold, and
    // the frame is cut short at the fourth: it is judged as the frame it is,
    // not as one the node cannot hold (docs/adr/0077 §7).
    #[test]
    fn a_frame_is_judged_whole_before_it_is_called_too_big_to_hold() {
        const CUT: [u8; 8] = [4, 0, 1, 0, 2, 0, 3, 0];
        assert_eq!(
            Held::decode(&mut SceCursor::new(&CUT)).err(),
            Some(CodecError::NeedMoreBytes)
        );
        let mut into = Held::default();
        assert_eq!(
            Held::decode_into(&mut SceCursor::new(&CUT), &mut into).err(),
            Some(CodecError::NeedMoreBytes)
        );
    }

    #[test]
    fn a_frame_past_the_bound_is_malformed_for_every_form() {
        assert_eq!(
            Held::decode(&mut SceCursor::new(&PAST)).err(),
            Some(CodecError::TooManyElements)
        );
        assert_eq!(
            CodecRepeatBasicView::decode(&mut SceCursor::new(&PAST)).err(),
            Some(CodecError::TooManyElements)
        );
    }

    // A body past its capacity has read its own frame whole and says so, and
    // the parent notes it and reads on: a list the frame then cuts short is
    // judged as the frame it is, and only a frame read whole is called too big
    // to hold (docs/adr/0077 §7). The parent holds no list past a capacity of
    // its own here, so the body's refusal is what the decode reads past.
    #[test]
    fn a_body_past_its_capacity_is_read_past_to_the_end_of_the_frame() {
        // No optional body, one body in the list, which the frame cuts short,
        // and a required body of two locators, past the capacity of one.
        const CUT: [u8; 7] = [0x00, 0x01, 0x02, 0x01, b'a', 0x01, b'b'];
        // The same with no body in the list: the frame read whole.
        const WHOLE: [u8; 7] = [0x00, 0x00, 0x02, 0x01, b'a', 0x01, b'b'];
        // A required body of one locator, which the capacity holds.
        const ONE: [u8; 5] = [0x00, 0x00, 0x01, 0x01, b'a'];
        let held = CodecNestedParentIn::<Narrow>::decode(&mut SceCursor::new(&ONE))
            .expect("one locator");
        assert_eq!(held.required_body.locs.len(), 1);
        assert_eq!(
            CodecNestedParentIn::<Narrow>::decode(&mut SceCursor::new(&CUT)).err(),
            Some(CodecError::NeedMoreBytes)
        );
        assert_eq!(
            CodecNestedParentIn::<Narrow>::decode(&mut SceCursor::new(&WHOLE)).err(),
            Some(CodecError::CapacityExceeded)
        );
    }
}
"#;
    let language = sce_build::generator::Language::Rust;
    let mut files = generate_files_for_codec_set_with(
        &resource_dir(),
        &[
            "codec_repeat_elem.scxml",
            "codec_repeat_basic.scxml",
            "codec_zenoh_locator.scxml",
            "codec_nested_body.scxml",
            "codec_nested_parent.scxml",
        ],
        language,
        views_options(),
    )
    .expect("the codec set generates");
    // Two of the list's entries, and one locator of each nested body's four.
    let mut capacities = narrow_frags();
    capacities.insert(
        "codec_nested_body".to_string(),
        [("locs".to_string(), 1)].into(),
    );
    files.push(
        deployment_file(
            &["codec_repeat_basic.scxml", "codec_nested_parent.scxml"],
            "Narrow",
            capacities,
            Default::default(),
        )
        .expect("the deployment generates"),
    );
    files.push(("capacity_behaviour.rs".to_string(), HARNESS.to_string()));
    rustc_run_generated_set(files, "capacity_behaviour", "test", RustcProfile::Alloc)
        .expect("a form holds its capacity, and the bound stays the language");
}

/// One Rust tree serves every deployment in a build (docs/adr/0077 §7): what a
/// deploy input gives a field is checked where the tree is generated, and
/// changes no byte of it.
#[test]
fn a_rust_tree_is_the_same_tree_whatever_a_deployment_holds() {
    let language = sce_build::generator::Language::Rust;
    let set = ["codec_repeat_elem.scxml", "codec_repeat_basic.scxml"];
    let plain = generate_files_for_codec_set_with(
        &resource_dir(),
        &set,
        language,
        golden_options(language),
    )
    .expect("the codec set generates");
    let deployed = generate_files_for_codec_set_with(
        &resource_dir(),
        &set,
        language,
        with_capacity_of_frags(language, 2),
    )
    .expect("the codec set generates under a deployment");
    assert_eq!(plain, deployed);
}

/// A deployment answers for every field of every codec its set holds or
/// imports, a CBOR map's among them, so a codec that holds others is stored
/// on it whole; and it is a heap-free profile, on a build with no allocator
/// (docs/adr/0077 §7).
#[test]
fn a_deployment_answers_for_every_field_of_its_set() {
    const PROBE: &str = r#"// Injected by a_deployment_answers_for_every_field_of_its_set.
use crate::codec_cbor_map::{CodecCborMap, CodecCborMapOwned};
use crate::codec_zenoh_request::{CodecZenohRequestIn, CodecZenohRequestOwned};
use crate::mcu::Mcu;
use ::sce_forge_runtime::codec::{CodecError, Lent};

pub fn stored() -> CodecZenohRequestOwned<Mcu> {
    Default::default()
}

// A CBOR map is stored by its projection, after the whole map has parsed.
pub fn mirrored(map: CodecCborMap<'_>) -> Result<CodecCborMapOwned<Mcu>, CodecError> {
    map.try_into_owned_in::<Mcu>()
}

pub fn lent<'a>(frame: &'a [u8]) -> Option<CodecZenohRequestIn<Lent<'a, Mcu>>> {
    CodecZenohRequestIn::<Lent<'a, Mcu>>::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(frame)).ok()
}

// A storing decode copies each byte string into the deployment's own buffer,
// which it can only as a profile that copies.
pub fn copied(frame: &[u8]) -> Option<CodecZenohRequestOwned<Mcu>> {
    CodecZenohRequestOwned::<Mcu>::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(frame)).ok()
}
"#;
    let language = sce_build::generator::Language::Rust;
    let set = ["codec_zenoh_request.scxml", "codec_cbor_map.scxml"];
    // A deployment holds every field inline, so each field the protocol bounds
    // by nothing takes a capacity (docs/adr/0077 §7): the conformance run's,
    // with the payload of a Put held at 64.
    let mut capacities = conformance_capacities_of(&resource_dir(), &set);
    capacities
        .entry("codec_zenoh_msg_put".to_string())
        .or_default()
        .insert("payload".to_string(), 64);
    let output = deployment_output(&set, "Mcu", capacities, Default::default())
        .expect("the deployment generates");
    // The tree is every document the deployment read: the set and what it imports.
    let mut closure: Vec<String> = output
        .deps
        .iter()
        .filter(|path| path.extension().is_some_and(|e| e == "scxml"))
        .filter_map(|path| path.file_name()?.to_str().map(str::to_string))
        .collect();
    closure.sort();
    closure.dedup();
    assert!(
        closure.len() > set.len(),
        "the set imports codecs: {closure:?}"
    );
    let closure: Vec<&str> = closure.iter().map(String::as_str).collect();
    let mut files =
        generate_files_for_codec_set_with(&resource_dir(), &closure, language, views_options())
            .expect("the codec set generates");
    let (name, text) = output
        .files
        .into_iter()
        .next()
        .expect("a deployment is one file");
    assert_eq!(name, "mcu.rs");
    // The capacity it is given, and the bound where it is given none.
    assert!(
        text.contains("HoldsBytes<super::codec_zenoh_msg_put::CodecZenohMsgPutPayloadField> for Mcu {\n    type Bytes = ::sce_forge_runtime::codec::SceBytes<64, ::sce_forge_runtime::portable::Inline>;"),
        "{text}"
    );
    assert!(
        text.contains("HoldsStr<super::codec_cbor_map::CodecCborMapSourceField> for Mcu {\n    type Str = ::sce_forge_runtime::codec::SceString<64, ::sce_forge_runtime::portable::Inline>;"),
        "{text}"
    );
    files.push((name, text));
    files.push(("deployment_probe.rs".to_string(), PROBE.to_string()));
    rustc_run_generated_set(
        files,
        "deployment_every_field",
        "build",
        RustcProfile::NoAlloc,
    )
    .expect("a deployment answers for every field its set declares");
}

/// A field at its length's whole width (a `u32` length, the protocol's bound,
/// docs/adr/0077 §7) makes a frame past `u32`. The largest frame is counted
/// without overflow, a backend that states it as a constant states none, and a
/// heap facade reserves nothing and grows to what is written: no target holds
/// a buffer of that size. Before, the count overflowed, panicking in a debug
/// generator and wrapping to a small wrong figure in a release one.
#[test]
fn a_frame_past_u32_states_no_constant_and_reserves_nothing() {
    const WIDE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="codec_wide_payload">
  <datamodel>
    <sce:field id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload_len" sce:type="uint32" sce:byte="1" sce:bit-size="vle"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="4294967295"/>
  </datamodel>
</scxml>
"#;
    use sce_build::generator::Language;
    let compile = |language: Language| {
        sce_build::compile_forge_with_imports(
            WIDE,
            sce_build::DocumentLabel::symmetric("codec_wide_payload"),
            language,
            &resource_dir(),
            &golden_options(language),
        )
        .unwrap_or_else(|e| panic!("{language:?}: the codec generates: {e}"))
        .files
    };
    let text = |files: &[(String, String)], ext: &str| {
        files
            .iter()
            .find(|(name, _)| name.starts_with("codec_wide_payload") && name.ends_with(ext))
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| panic!("the codec's {ext} file"))
    };
    let rust = compile(Language::Rust);
    let rust_text = text(&rust, ".rs");
    assert!(!rust_text.contains("MAX_ENCODED_BYTES"), "{rust_text}");
    assert!(
        rust_text.contains("let mut _sce_v: Vec<u8> = Vec::new();"),
        "{rust_text}"
    );
    let cpp = text(&compile(Language::Cpp), ".h");
    assert!(!cpp.contains("MAX_ENCODED_BYTES"), "{cpp}");
    assert!(!cpp.contains(".reserve("), "{cpp}");
    let go = text(&compile(Language::Go), ".go");
    assert!(go.contains("_dst := make([]byte, 0)"), "{go}");
    rustc_run_generated_set(rust, "wide_payload", "build", RustcProfile::Alloc)
        .expect("a codec whose largest frame passes u32 compiles");
}

/// A codec the build compiles under a `cfg` of its own is answered for under the
/// same one, which the caller names (docs/adr/0077 §7).
#[test]
fn a_deployment_answers_a_gated_codec_under_its_gate() {
    let gates = [(
        "codec_repeat_basic".to_string(),
        "feature = \"repeat\"".to_string(),
    )]
    .into();
    let (_, text) = deployment_file(
        &["codec_repeat_basic.scxml"],
        "Narrow",
        narrow_frags(),
        gates,
    )
    .expect("the deployment generates");
    assert!(
        text.contains(
            "#[cfg(feature = \"repeat\")]\nimpl ::sce_forge_runtime::codec::HoldsList<super::codec_repeat_basic::CodecRepeatBasicFragsField> for Narrow {"
        ),
        "{text}"
    );
}

/// What a deployment cannot answer is refused, each by what is wrong with it
/// (docs/adr/0077 §7): a capacity no form can hold or for no codec of the set,
/// a gate for no codec of the set, and a name that is not a type's.
#[test]
fn a_deployment_that_names_what_its_set_has_not_is_refused() {
    use sce_build::forge::deployment::RustDeploymentError;
    use sce_build::forge::diagnostic::SingleDiagnostic;

    let set = ["codec_repeat_basic.scxml"];
    for (capacities, phrase) in [
        (
            [(
                "codec_repeat_basic".to_string(),
                [("frags".to_string(), 33)].into(),
            )]
            .into(),
            "past the field's bound 32",
        ),
        (
            [(
                "codec_nothing".to_string(),
                [("frags".to_string(), 2)].into(),
            )]
            .into(),
            "no document of the set is a codec of this name",
        ),
    ] {
        match deployment_file(&set, "Narrow", capacities, Default::default()) {
            Err(RustDeploymentError::Refused(e)) => {
                assert_eq!(
                    e.diagnostic_payload().code.as_str(),
                    "codec/capacity-invalid"
                );
                assert!(e.to_string().contains(phrase), "{e}");
            }
            other => panic!("{phrase}: refused as a capacity, got {other:?}"),
        }
    }
    let gates = [("codec_nothing".to_string(), "feature = \"x\"".to_string())].into();
    match deployment_file(&set, "Narrow", narrow_frags(), gates) {
        Err(RustDeploymentError::Usage(detail)) => {
            assert!(detail.contains("'codec_nothing'"), "{detail}")
        }
        other => panic!("a gate for no codec: {other:?}"),
    }
    match deployment_file(&set, "narrow", narrow_frags(), Default::default()) {
        Err(RustDeploymentError::Usage(detail)) => {
            assert!(detail.contains("not a Rust type name"), "{detail}")
        }
        other => panic!("a name that is no type's: {other:?}"),
    }
}

/// C11 stores every field, so its array is the capacity, and a frame past it is
/// refused with the code of its own (docs/adr/0077 §7).
#[test]
fn c11_holds_a_field_in_an_array_of_its_capacity() {
    let language = sce_build::generator::Language::C11;
    let files = generate_files_for_codec_set_with(
        &resource_dir(),
        &["codec_repeat_elem.scxml", "codec_repeat_basic.scxml"],
        language,
        with_capacity_of_frags(language, 2),
    )
    .expect("the codec set generates");
    let header = files
        .iter()
        .find(|(name, _)| name.starts_with("codec_repeat_basic"))
        .map(|(_, text)| text.as_str())
        .expect("the codec's header");
    assert!(header.contains("frags[2];"), "{header}");
    // A frame past the capacity is read whole and answered last; one past the
    // bound is too many, whatever is held (docs/adr/0077 §7).
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in &files {
        std::fs::write(dir.path().join(name), text).expect("write a header");
    }
    run_c_driver(
        dir.path(),
        "codec_repeat_basic.h",
        header,
        REPEAT_BASIC_C_DRIVER,
    );
}

/// A driver of the C11 form of `codec_repeat_basic` (a count, then that many
/// two-byte entries, at most 32) held at two entries.
const REPEAT_BASIC_C_DRIVER: &str = r#"#include <stdio.h>
#include <string.h>

#include "codec_repeat_basic.h"

static int failures = 0;
#define CHECK(cond, what)                                                              \
    do {                                                                               \
        if (!(cond)) {                                                                 \
            fprintf(stderr, "FAIL: %s\n", what);                                       \
            ++failures;                                                                \
        }                                                                              \
    } while (0)

static codec_repeat_basic_t v;

static sce_forge_codec_status_t decode(const uint8_t *frame, size_t len) {
    sce_forge_cursor_t c = sce_forge_cursor_init(frame, len);
    return codec_repeat_basic_decode(&c, &v);
}

int main(void) {
    static const uint8_t two[] = {0x02, 0x00, 0x01, 0x00, 0x02};
    static const uint8_t three[] = {0x03, 0x00, 0x01, 0x00, 0x02, 0x00, 0x03};
    /* Three entries said, and the frame ends inside the third. */
    static const uint8_t cut[] = {0x03, 0x00, 0x01, 0x00, 0x02, 0x00};
    /* Thirty-three entries said, past the bound of 32. */
    static const uint8_t past[] = {0x21};
    CHECK(decode(two, sizeof two) == SCE_FORGE_CODEC_OK && v.frags_len == 2U, "a list that fills its capacity");
    CHECK(decode(three, sizeof three) == SCE_FORGE_CODEC_CAPACITY_EXCEEDED, "a third entry past two held");
    CHECK(decode(cut, sizeof cut) == SCE_FORGE_CODEC_NEED_MORE_BYTES,
          "a frame cut inside an entry past what is held");
    CHECK(decode(past, sizeof past) == SCE_FORGE_CODEC_TOO_MANY_ELEMENTS, "a count past the bound");
    return failures == 0 ? 0 : 1;
}
"#;

/// A capacity no form can hold is refused where the deployment reaches the
/// codec, with what is wrong with it (docs/adr/0077 §7).
#[test]
fn a_capacity_no_form_can_hold_is_refused() {
    use sce_build::forge::diagnostic::SingleDiagnostic;

    let dir = resource_dir();
    let source = std::fs::read_to_string(dir.join("codec_repeat_basic.scxml")).expect("the codec");
    for (field, capacity, phrase) in [
        ("nothing", 2, "the codec has no such field"),
        ("num_frags", 2, "stores no variable length"),
        ("frags", 0, "at least one"),
        ("frags", 33, "past the field's bound 32"),
    ] {
        let mut opts = golden_options(sce_build::generator::Language::Rust);
        opts.codec_capacities = [(
            "codec_repeat_basic".to_string(),
            [(field.to_string(), capacity)].into(),
        )]
        .into();
        let refused = match sce_build::compile_forge_with_imports(
            &source,
            sce_build::DocumentLabel::symmetric("codec_repeat_basic"),
            sce_build::generator::Language::Rust,
            &dir,
            &opts,
        ) {
            Ok(_) => panic!("{field}: the capacity must be refused"),
            Err(e) => e,
        };
        assert_eq!(
            refused.diagnostic_payload().code.as_str(),
            "codec/capacity-invalid"
        );
        assert!(refused.to_string().contains(phrase), "{refused}");
    }
}

/// [`generate_files_for_codec_set`] under explicit options.
fn generate_files_for_codec_set_with(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    lang: sce_build::generator::Language,
    opts: sce_build::ForgeCompileOptions,
) -> Result<Vec<(String, String)>, String> {
    let mut all_files: Vec<(String, String)> = Vec::new();
    let mut shared = Vec::new();
    for filename in scxml_filenames {
        let src = std::fs::read_to_string(dir.join(filename))
            .map_err(|e| format!("read {filename}: {e}"))?;
        let stem = filename.trim_end_matches(".scxml");
        let output = sce_build::compile_forge_with_imports(
            &src,
            sce_build::DocumentLabel::symmetric(stem),
            lang,
            dir,
            &opts,
        )
        .map_err(|e| format!("codegen {filename}: {e:?}"))?;
        all_files.extend(output.files);
        shared.extend(output.shared);
    }
    // docs/adr/0225, D6: the bodies the set's codecs share are one module of the
    // set beside its codec modules, which a set whose codecs share none has not.
    let module = sce_build::compile_rust_shared_bodies(&shared, &opts)
        .map_err(|e| format!("the set's shared bodies: {e}"))?;
    all_files.extend(module.files);
    Ok(all_files)
}

/// RFC codegen-per-backend-compile-harness — Cpp compile gate.
///
/// Writes every emitted `.h` into a temp dir, writes a one-line
/// aggregator `.cpp` that `#include`s each header (forces multi-TU
/// resolution), invokes `g++ -c -std=c++17 -Wall -Wextra -Werror
/// -Wunused -Wuninitialized` against the backends/cpp/forge-runtime
/// header-only include tree, and returns stderr+stdout verbatim on
/// failure. Header-only runtime ⇒ no link step, so `-c` (compile to
/// `.o`) is enough to surface type-check + cross-TU resolution bugs.
fn compile_codec_set_cpp(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    test_id: &str,
) -> Result<(), String> {
    let files =
        generate_files_for_codec_set(dir, scxml_filenames, sce_build::generator::Language::Cpp)?;
    compile_generated_set_cpp(files, test_id)
}

fn compile_generated_set_cpp(
    all_files: Vec<(String, String)>,
    test_id: &str,
) -> Result<(), String> {
    if lacks(test_id, "g++") {
        return Ok(());
    }
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let proj_dir = std::env::temp_dir().join(format!("sce_cpp_check_{test_id}_{pid}_{counter}"));
    std::fs::create_dir_all(&proj_dir).map_err(|e| format!("mkdir: {e}"))?;

    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let runtime_include = std::path::Path::new(manifest_dir)
        .join("..")
        .join("backends/cpp/forge-runtime")
        .join("include")
        .canonicalize()
        .map_err(|e| format!("canonicalize backends/cpp/forge-runtime/include: {e}"))?;

    let mut seen: HashSet<String> = HashSet::new();
    let mut header_includes: Vec<String> = Vec::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "h" && ext != "hpp" {
            continue;
        }
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        if !seen.insert(basename.to_string()) {
            continue;
        }
        std::fs::write(proj_dir.join(basename), content)
            .map_err(|e| format!("write {basename}: {e}"))?;
        header_includes.push(format!("#include \"{basename}\""));
    }

    // Aggregator TU forces multi-header cross-resolution. Each header
    // is included exactly once (header-only library convention — they
    // must include-guard themselves to allow multiple TU inclusion;
    // single inclusion here proves header-internal type completeness).
    let aggregator = format!(
        "// Generated aggregator for codegen compile-gate test.\n\
         {}\n\
         int sce_cpp_check_anchor() {{ return 0; }}\n",
        header_includes.join("\n"),
    );
    std::fs::write(proj_dir.join("aggregate.cpp"), aggregator)
        .map_err(|e| format!("write aggregate.cpp: {e}"))?;

    let object_out = proj_dir.join("aggregate.o");
    let output = std::process::Command::new("g++")
        .arg("-c")
        .arg("-std=c++17")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg("-Wunused")
        .arg("-Wuninitialized")
        .arg(format!("-I{}", runtime_include.display()))
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&object_out)
        .arg("aggregate.cpp")
        .current_dir(&proj_dir)
        .output()
        .map_err(|e| format!("g++ invocation: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "g++-compile FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            proj_dir.display()
        ));
    }
    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// RFC codegen-per-backend-compile-harness — C11 compile gate.
///
/// Same shape as `compile_codec_set_cpp` but routed through `gcc
/// -std=c11`. The C11 sce-forge-runtime tree under `backends/c/forge-runtime`
/// mirrors the Cpp INTERFACE library convention (header-only,
/// freestanding-mode-safe libc headers only — `stdint`, `stdbool`,
/// `stddef`, `string`).
fn compile_codec_set_c11(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    test_id: &str,
) -> Result<(), String> {
    let files =
        generate_files_for_codec_set(dir, scxml_filenames, sce_build::generator::Language::C11)?;
    compile_generated_set_c11(files, test_id)
}

fn compile_generated_set_c11(
    all_files: Vec<(String, String)>,
    test_id: &str,
) -> Result<(), String> {
    if lacks(test_id, "gcc") {
        return Ok(());
    }
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let proj_dir = std::env::temp_dir().join(format!("sce_c11_check_{test_id}_{pid}_{counter}"));
    std::fs::create_dir_all(&proj_dir).map_err(|e| format!("mkdir: {e}"))?;

    let mut seen: HashSet<String> = HashSet::new();
    let mut header_includes: Vec<String> = Vec::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "h" {
            continue;
        }
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        if !seen.insert(basename.to_string()) {
            continue;
        }
        std::fs::write(proj_dir.join(basename), content)
            .map_err(|e| format!("write {basename}: {e}"))?;
        header_includes.push(format!("#include \"{basename}\""));
    }

    let aggregator = format!(
        "/* Generated aggregator for codegen compile-gate test. */\n\
         {}\n\
         int sce_c11_check_anchor(void) {{ return 0; }}\n",
        header_includes.join("\n"),
    );
    std::fs::write(proj_dir.join("aggregate.c"), aggregator)
        .map_err(|e| format!("write aggregate.c: {e}"))?;

    let object_out = proj_dir.join("aggregate.o");
    let output = std::process::Command::new("gcc")
        .arg("-c")
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg("-Wunused")
        .arg("-Wuninitialized")
        .args(c11_include_args()?)
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&object_out)
        .arg("aggregate.c")
        .current_dir(&proj_dir)
        .output()
        .map_err(|e| format!("gcc invocation: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "gcc-compile FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            proj_dir.display()
        ));
    }
    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// RFC codegen-per-backend-compile-harness — Go compile gate.
///
/// Writes every emitted `.go` into a temp module dir under
/// `pkg/` with a single `package codecs` import, synthesises a `go.mod`
/// declaring the module + `replace github.com/newmassrael/sce-forge-runtime
/// => <canonical path>`, and invokes `go build ./...` + `go vet ./...`.
/// Go's compiler errors on unused locals natively (matches Gap 7
/// R125c1 / R125c2 root causes); `go vet` adds shadowing + unreachable
/// checks.
fn compile_codec_set_go(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    test_id: &str,
) -> Result<(), String> {
    let files =
        generate_files_for_codec_set(dir, scxml_filenames, sce_build::generator::Language::Go)?;
    compile_generated_set_go(files, test_id)
}

fn compile_generated_set_go(all_files: Vec<(String, String)>, test_id: &str) -> Result<(), String> {
    if lacks(test_id, "go") {
        return Ok(());
    }
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let proj_dir = std::env::temp_dir().join(format!("sce_go_check_{test_id}_{pid}_{counter}"));
    std::fs::create_dir_all(&proj_dir).map_err(|e| format!("mkdir: {e}"))?;

    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let runtime_path = std::path::Path::new(manifest_dir)
        .join("..")
        .join("backends/go/forge-runtime")
        .canonicalize()
        .map_err(|e| format!("canonicalize backends/go/forge-runtime: {e}"))?;

    // Go requires one-package-per-directory. The Go backend emits
    // each codec as a flat `<codec_id>.go` with `package <codec_id>`
    // and sibling-codec imports under `<module_prefix>/<codec_id>`.
    // Lift each emitted .go file into its own subdirectory keyed on
    // the file's stem (matches the codec_id used in the import path).
    // A unit's `<sce:test-vector>` sidecar, `<codec_id>_test.go`, is
    // a test file of the unit's own package, so it goes into the unit's
    // directory: `go build` leaves it out and `go vet` checks it there.
    let mut seen: HashSet<String> = HashSet::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "go" {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        if !seen.insert(stem.to_string()) {
            continue;
        }
        let package = stem.strip_suffix("_test").unwrap_or(stem);
        let pkg_dir = proj_dir.join(package);
        std::fs::create_dir_all(&pkg_dir)
            .map_err(|e| format!("mkdir {}: {e}", pkg_dir.display()))?;
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        std::fs::write(pkg_dir.join(basename), content)
            .map_err(|e| format!("write {filename}: {e}"))?;
    }

    // The Go backend's emit imports sibling codecs under the
    // `go_module_prefix` declared in golden_options — match the
    // synthesised module's name to that prefix so `go build` resolves
    // imports locally. The replace directive then routes
    // sce-forge-runtime imports to the in-tree path-dep, mirroring
    // the rustc harness's Cargo path-dep approach.
    let go_mod = format!(
        "module {GOLDEN_GO_MODULE_PREFIX}\n\
         \n\
         go 1.23.0\n\
         \n\
         require github.com/newmassrael/sce-forge-runtime v0.0.0\n\
         \n\
         replace github.com/newmassrael/sce-forge-runtime => {}\n",
        runtime_path.display(),
    );
    std::fs::write(proj_dir.join("go.mod"), go_mod).map_err(|e| format!("write go.mod: {e}"))?;

    let build_out = std::process::Command::new("go")
        .arg("build")
        .arg("./...")
        .current_dir(&proj_dir)
        .output()
        .map_err(|e| format!("go build invocation: {e}"))?;
    if !build_out.status.success() {
        let stderr = String::from_utf8_lossy(&build_out.stderr);
        let stdout = String::from_utf8_lossy(&build_out.stdout);
        return Err(format!(
            "go-build FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            proj_dir.display()
        ));
    }

    let vet_out = std::process::Command::new("go")
        .arg("vet")
        .arg("./...")
        .current_dir(&proj_dir)
        .output()
        .map_err(|e| format!("go vet invocation: {e}"))?;
    if !vet_out.status.success() {
        let stderr = String::from_utf8_lossy(&vet_out.stderr);
        let stdout = String::from_utf8_lossy(&vet_out.stdout);
        return Err(format!(
            "go-vet FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            proj_dir.display()
        ));
    }

    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// RFC codegen-per-backend-compile-harness — Python compile gate.
///
/// Routes every emitted `.py` through `python3 -W error -m py_compile`
/// which validates syntax + import-time warnings (DeprecationWarning,
/// SyntaxWarning) as hard errors. AST-only — no runtime side effect,
/// so missing-runtime-module errors fire visibly at import resolution
/// inside the emit's `from sce_forge_runtime import ...` lines.
///
/// `PYTHONPATH` is augmented with the in-tree `backends/python/forge-runtime`
/// dir so `import sce_forge_runtime.codec` resolves at compile time
/// without requiring `pip install -e` — same model as `replace` in Go.
fn compile_codec_set_python(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    test_id: &str,
) -> Result<(), String> {
    let files =
        generate_files_for_codec_set(dir, scxml_filenames, sce_build::generator::Language::Python)?;
    compile_generated_set_python(files, test_id)
}

fn compile_generated_set_python(
    all_files: Vec<(String, String)>,
    test_id: &str,
) -> Result<(), String> {
    if lacks(test_id, "python3") {
        return Ok(());
    }
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let proj_dir = std::env::temp_dir().join(format!("sce_py_check_{test_id}_{pid}_{counter}"));
    std::fs::create_dir_all(&proj_dir).map_err(|e| format!("mkdir: {e}"))?;

    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let runtime_path = std::path::Path::new(manifest_dir)
        .join("..")
        .join("backends/python/forge-runtime")
        .canonicalize()
        .map_err(|e| format!("canonicalize backends/python/forge-runtime: {e}"))?;

    let mut seen: HashSet<String> = HashSet::new();
    let mut py_files: Vec<std::path::PathBuf> = Vec::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "py" {
            continue;
        }
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        if !seen.insert(basename.to_string()) {
            continue;
        }
        let out = proj_dir.join(basename);
        std::fs::write(&out, content).map_err(|e| format!("write {basename}: {e}"))?;
        py_files.push(out);
    }

    if py_files.is_empty() {
        let _ = std::fs::remove_dir_all(&proj_dir);
        return Err(format!(
            "{test_id}: no .py files generated — emit-file extension drift?"
        ));
    }

    let output = std::process::Command::new("python3")
        .arg("-W")
        .arg("error")
        .arg("-m")
        .arg("py_compile")
        .args(&py_files)
        .env("PYTHONPATH", &runtime_path)
        .current_dir(&proj_dir)
        .output()
        .map_err(|e| format!("python3 py_compile invocation: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "py_compile FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            proj_dir.display()
        ));
    }
    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// One frame of `codec_chain_has_marker`, and the layout it must decode as.
///
/// The frames are the contract of a masked identifier and are shared by every
/// backend that runs them: the marker entry is `0x12` and is `0x92` when
/// another entry follows it, and entries that share only the 4-bit id (the
/// mandatory bit clear, or another encoding) are not the marker.
struct MarkerFrame {
    name: &'static str,
    bytes: &'static [u8],
    /// `true` when the chain carries the marker, so the slice layout follows.
    sliced: bool,
}

const MARKER_FRAMES: &[MarkerFrame] = &[
    MarkerFrame {
        name: "marker_last",
        bytes: &[0x80, 0x12, 0x01, 0x00, 0x02, 0xAA, 0xBB],
        sliced: true,
    },
    MarkerFrame {
        name: "marker_then_entry",
        bytes: &[0x80, 0x92, 0x03, 0x01, 0x00, 0x02, 0xAA, 0xBB],
        sliced: true,
    },
    MarkerFrame {
        name: "same_id_not_mandatory",
        bytes: &[0x80, 0x02, 0x02, 0xAA, 0xBB],
        sliced: false,
    },
    MarkerFrame {
        name: "same_id_not_mandatory_then_entry",
        bytes: &[0x80, 0x82, 0x03, 0x02, 0xAA, 0xBB],
        sliced: false,
    },
    MarkerFrame {
        name: "same_id_other_encoding",
        bytes: &[0x80, 0x32, 0x05, 0x02, 0xAA, 0xBB],
        sliced: false,
    },
    MarkerFrame {
        name: "absent_chain",
        bytes: &[0x00, 0x01, 0xCC],
        sliced: false,
    },
];

/// The frame whose chain holds the marker with its continuation flag set; the
/// encoder must find the marker in it through the same mask the decoder used.
const MARKER_WITH_FLAG_SET: &str = "marker_then_entry";

fn marker_frame_bytes(frame: &MarkerFrame) -> String {
    frame
        .bytes
        .iter()
        .map(|b| format!("0x{b:02X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A scratch directory that no other run of this process shares.
fn marker_scratch_dir(prefix: &str) -> Result<std::path::PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "{prefix}_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    Ok(dir)
}

/// Generate `set` in Python into a package named `pkg_name` and run `program`
/// (which imports from that package) under `python3 -W error`. A missing
/// `python3` is skipped, or refused where the lane requires its tools.
fn run_python_program(
    dir: &std::path::Path,
    set: &[&str],
    pkg_name: &str,
    program: String,
) -> Result<(), String> {
    if lacks(&format!("{pkg_name}_exec_python"), "python3") {
        return Ok(());
    }
    let files = generate_files_for_codec_set(dir, set, sce_build::generator::Language::Python)?;
    let proj = marker_scratch_dir("sce_exec_py")?;
    let pkg = proj.join(pkg_name);
    std::fs::create_dir_all(&pkg).map_err(|e| format!("mkdir: {e}"))?;
    std::fs::write(pkg.join("__init__.py"), "").map_err(|e| format!("write: {e}"))?;
    for (filename, content) in &files {
        if filename.ends_with(".py") {
            let basename = std::path::Path::new(filename)
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("invalid filename: {filename}"))?;
            std::fs::write(pkg.join(basename), content)
                .map_err(|e| format!("write {basename}: {e}"))?;
        }
    }
    std::fs::write(proj.join("run.py"), program).map_err(|e| format!("write run.py: {e}"))?;
    let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends/python/forge-runtime")
        .canonicalize()
        .map_err(|e| format!("canonicalize backends/python/forge-runtime: {e}"))?;
    let mut command = std::process::Command::new("python3");
    command
        .arg("-W")
        .arg("error")
        .arg("run.py")
        .env("PYTHONPATH", &runtime)
        .current_dir(&proj);
    marker_run("python3 run.py", command, &proj)?;
    let _ = std::fs::remove_dir_all(&proj);
    Ok(())
}

/// Generate `set` in Go, one package per document under the golden module
/// prefix, and run `program` as the test file of a package named `exec_name`
/// with `go test`. A missing `go` is skipped, or refused where the lane
/// requires its tools.
fn run_go_program(
    dir: &std::path::Path,
    set: &[&str],
    exec_name: &str,
    program: String,
) -> Result<(), String> {
    if lacks(&format!("{exec_name}_go"), "go") {
        return Ok(());
    }
    let files = generate_files_for_codec_set(dir, set, sce_build::generator::Language::Go)?;
    let proj = marker_scratch_dir("sce_exec_go")?;
    let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../backends/go/forge-runtime")
        .canonicalize()
        .map_err(|e| format!("canonicalize backends/go/forge-runtime: {e}"))?;
    std::fs::write(
        proj.join("go.mod"),
        format!(
            "module {GOLDEN_GO_MODULE_PREFIX}\n\ngo 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            runtime.display()
        ),
    )
    .map_err(|e| format!("write go.mod: {e}"))?;
    let mut seen = std::collections::HashSet::new();
    for (filename, content) in &files {
        let path = std::path::Path::new(filename);
        if path.extension().and_then(|e| e.to_str()) != Some("go") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        if !seen.insert(stem.to_string()) {
            continue;
        }
        let pkg_dir = proj.join(stem);
        std::fs::create_dir_all(&pkg_dir).map_err(|e| format!("mkdir: {e}"))?;
        std::fs::write(pkg_dir.join(format!("{stem}.go")), content)
            .map_err(|e| format!("write {stem}.go: {e}"))?;
    }
    let exec_dir = proj.join(exec_name);
    std::fs::create_dir_all(&exec_dir).map_err(|e| format!("mkdir: {e}"))?;
    std::fs::write(exec_dir.join(format!("{exec_name}_test.go")), program)
        .map_err(|e| format!("write {exec_name}_test.go: {e}"))?;
    let mut command = std::process::Command::new("go");
    command
        .arg("test")
        .arg(format!("./{exec_name}/"))
        .current_dir(&proj);
    marker_run("go test", command, &proj)?;
    let _ = std::fs::remove_dir_all(&proj);
    Ok(())
}

/// Run `command` and turn a failing status into the text of what it said.
fn marker_run(
    what: &str,
    mut command: std::process::Command,
    proj_dir: &std::path::Path,
) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|e| format!("{what} invocation: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "{what} FAILED\nproj_dir: {}\nSTDOUT:\n{}\nSTDERR:\n{}",
        proj_dir.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

fn marker_python_program() -> String {
    let frames: String = MARKER_FRAMES
        .iter()
        .map(|f| {
            format!(
                "    (\"{}\", bytes([{}]), {}),\n",
                f.name,
                marker_frame_bytes(f),
                if f.sliced { "True" } else { "False" }
            )
        })
        .collect();
    let flagged = MARKER_FRAMES
        .iter()
        .find(|f| f.name == MARKER_WITH_FLAG_SET)
        .expect("the frame the encoder is held to exists");
    format!(
        r#"from marker_pkg.codec_chain_has_marker import (
    CodecChainHasMarker,
    CodecChainHasMarkerExtensionsHas0x12Has0x12 as Sliced,
    CodecChainHasMarkerExtensionsHas0x12NotHas0x12 as Plain,
    CodecChainHasMarkerExtensionsHas0x12NotHas0x12Chain as PlainChain,
)
from sce_forge_runtime.codec import PresentIfMismatch, SceCursor

FRAMES = [
{frames}]

def decode(frame):
    # A refused frame raises the CodecError that names why (docs/adr/0099,
    # amendment of 2026-11-16).
    return CodecChainHasMarker.decode(SceCursor(frame))

for name, frame, sliced in FRAMES:
    v = decode(frame)
    arm = v.extensions_has_0x12
    if sliced:
        assert isinstance(arm, Sliced), name + ": plain layout on a marker"
        assert len(arm.slices) == 1, name + ": slices missing"
    else:
        assert isinstance(arm, Plain), name + ": slices without a marker"
    assert v.encode_to_bytes() == frame, name + ": round trip"

# A plain layout under a marker is no value: the chain of the arm without the
# marker is made of no list that holds it, read through the same mask.
arm = decode(bytes([{flagged_bytes}])).extensions_has_0x12
assert isinstance(arm, Sliced), "{MARKER_WITH_FLAG_SET}: decode"
try:
    PlainChain(arm.extensions)
except PresentIfMismatch:
    pass
else:
    raise AssertionError("a plain layout was made under a marker")
"#,
        flagged_bytes = marker_frame_bytes(flagged),
    )
}

fn marker_go_program() -> String {
    let frames: String = MARKER_FRAMES
        .iter()
        .map(|f| {
            format!(
                "\t{{\"{}\", []byte{{{}}}, {}}},\n",
                f.name,
                marker_frame_bytes(f),
                f.sliced
            )
        })
        .collect();
    let flagged = MARKER_FRAMES
        .iter()
        .position(|f| f.name == MARKER_WITH_FLAG_SET)
        .expect("the frame the encoder is held to exists");
    format!(
        r#"package marker_exec

import (
	"bytes"
	"errors"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	marker "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_has_marker"
)

type frame struct {{
	name   string
	bytes  []byte
	sliced bool
}}

var frames = []frame{{
{frames}}}

func decode(t *testing.T, f frame) *marker.CodecChainHasMarker {{
	t.Helper()
	cursor := codec.NewSceCursor(f.bytes)
	v, err := marker.DecodeCodecChainHasMarker(&cursor)
	if err != nil {{
		t.Fatalf("%s: decode: %v", f.name, err)
	}}
	return v
}}

func TestMarkerLayout(t *testing.T) {{
	for _, f := range frames {{
		v := decode(t, f)
		if f.sliced {{
			if v.PayloadLen.IsPresent() || v.Payload.IsPresent() {{
				t.Errorf("%s: plain fields on a marker", f.name)
			}}
			slices, _ := v.Slices.Get()
			if count, ok := v.SliceCount.Get(); !ok || count != 1 || len(slices) != 1 {{
				t.Errorf("%s: slices missing", f.name)
			}}
		}} else {{
			if v.SliceCount.IsPresent() || v.Slices.IsPresent() {{
				t.Errorf("%s: slices without a marker", f.name)
			}}
			if !v.PayloadLen.IsPresent() {{
				t.Errorf("%s: plain layout missing", f.name)
			}}
		}}
		out, err := v.EncodeToBytes()
		if err != nil || !bytes.Equal(out, f.bytes) {{
			t.Errorf("%s: round trip: %v % x", f.name, err, out)
		}}
	}}
}}

func TestEncoderReadsTheMarkerThroughTheSameMask(t *testing.T) {{
	v := decode(t, frames[{flagged}])
	var absent marker.CodecChainHasMarker
	v.SliceCount = absent.SliceCount
	v.Slices = absent.Slices
	v.PayloadLen = optional.Some(uint64(2))
	v.Payload = optional.Some([]byte{{0xAA, 0xBB}})
	if _, err := v.EncodeToBytes(); !errors.Is(err, codec.ErrPresentIfMismatch) {{
		t.Errorf("a plain layout under a marker must be refused, got %v", err)
	}}
}}
"#
    )
}

fn marker_cpp_program() -> String {
    let frames: String = MARKER_FRAMES
        .iter()
        .map(|f| {
            format!(
                "        {{\"{}\", {{{}}}, {}}},\n",
                f.name,
                marker_frame_bytes(f),
                f.sliced
            )
        })
        .collect();
    let flagged = MARKER_FRAMES
        .iter()
        .position(|f| f.name == MARKER_WITH_FLAG_SET)
        .expect("the frame the encoder is held to exists");
    format!(
        r#"#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <optional>
#include <type_traits>
#include <utility>
#include <variant>
#include <vector>

#include "codec_chain_has_marker.h"

namespace Ns = ::SCE::Generated::CodecChainHasMarker;
using Marker = Ns::CodecChainHasMarker;
using Sliced = Ns::CodecChainHasMarkerExtensionsHas0x12Has0x12;
using Plain = Ns::CodecChainHasMarkerExtensionsHas0x12NotHas0x12;
using Key = Ns::CodecChainHasMarkerExtensionsHas0x12Key;
using PlainChain = std::decay_t<decltype(std::declval<const Plain&>().extensions())>::value_type;
using Entry = std::decay_t<decltype(*std::declval<const Sliced&>().extensions().rest().begin())>;

namespace {{
struct Frame {{
    const char* name;
    std::vector<std::uint8_t> bytes;
    bool sliced;
}};

int failures = 0;

void expect(bool ok, const char* name, const char* what) {{
    if (!ok) {{
        std::fprintf(stderr, "FAIL %s: %s\n", name, what);
        ++failures;
    }}
}}

::SCE::Forge::Decoded<Marker> decode(const Frame& f) {{
    ::SCE::Forge::SceCursor cursor(f.bytes.data(), f.bytes.size());
    return Marker::decode(cursor);
}}
}}  // namespace

int main() {{
    const std::vector<Frame> frames = {{
{frames}    }};
    for (const Frame& f : frames) {{
        auto v = decode(f);
        if (!v) {{
            expect(false, f.name, "decode");
            continue;
        }}
        const auto* sliced = std::get_if<Sliced>(&v->extensions_has_0x12());
        if (f.sliced) {{
            expect(sliced != nullptr, f.name, "plain layout on a marker");
            expect(sliced != nullptr && sliced->slices().size() == 1, f.name, "slices missing");
        }} else {{
            expect(std::holds_alternative<Plain>(v->extensions_has_0x12()), f.name,
                   "slices without a marker");
        }}
        expect(v->encode_to_vec() == f.bytes, f.name, "round trip");
    }}

    // A plain layout under a marker is no value: the chain of the arm without
    // the marker is made of no list that holds it, read through the same mask.
    auto v = decode(frames[{flagged}]);
    const auto* sliced = v ? std::get_if<Sliced>(&v->extensions_has_0x12()) : nullptr;
    if (sliced == nullptr) {{
        expect(false, "{MARKER_WITH_FLAG_SET}", "decode");
        return 1;
    }}
    std::vector<Entry> whole(sliced->extensions().rest().begin(), sliced->extensions().rest().end());
    whole.insert(whole.begin() + static_cast<std::ptrdiff_t>(sliced->extensions().place()), Key::named());
    expect(!PlainChain::make(::SCE::Forge::Span<const Entry>(whole.data(), whole.size())).has_value(),
           "{MARKER_WITH_FLAG_SET}", "a plain layout was made under a marker");
    return failures == 0 ? 0 : 1;
}}
"#
    )
}

fn marker_c_program() -> String {
    let arrays: String = MARKER_FRAMES
        .iter()
        .enumerate()
        .map(|(i, f)| {
            format!(
                "static const uint8_t F{i}[] = {{{}}};\n",
                marker_frame_bytes(f)
            )
        })
        .collect();
    let table: String = MARKER_FRAMES
        .iter()
        .enumerate()
        .map(|(i, f)| {
            format!(
                "    {{\"{}\", F{i}, sizeof F{i}, {}}},\n",
                f.name,
                i32::from(f.sliced)
            )
        })
        .collect();
    format!(
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "codec_chain_has_marker.h"

typedef struct {{
    const char *name;
    const uint8_t *bytes;
    size_t len;
    int sliced;
}} frame_t;

{arrays}
static const frame_t FRAMES[] = {{
{table}}};

static int failures = 0;

static void expect(int ok, const char *name, const char *what) {{
    if (!ok) {{
        fprintf(stderr, "FAIL %s: %s\n", name, what);
        ++failures;
    }}
}}

int main(void) {{
    for (size_t i = 0; i < sizeof FRAMES / sizeof FRAMES[0]; ++i) {{
        const frame_t *f = &FRAMES[i];
        codec_chain_has_marker_t v;
        memset(&v, 0, sizeof v);
        sce_forge_cursor_t cursor = sce_forge_cursor_init(f->bytes, f->len);
        if (codec_chain_has_marker_decode(&cursor, &v) != SCE_FORGE_CODEC_OK) {{
            expect(0, f->name, "decode");
            continue;
        }}
        /* The slices are held in the arm of the marker's gate (docs/adr/0065
         * §6 R6a), and the payload in the other. */
        if (f->sliced) {{
            expect(v.extensions_has_0x12.kind == CODEC_CHAIN_HAS_MARKER_EXTENSIONS_HAS_0X12_HAS0X12 &&
                       v.extensions_has_0x12.arm.has0x12.slices.len == 1,
                   f->name, "slices missing");
        }} else {{
            expect(v.extensions_has_0x12.kind == CODEC_CHAIN_HAS_MARKER_EXTENSIONS_HAS_0X12_NOT_HAS0X12,
                   f->name, "slices without a marker");
        }}
        uint8_t out[2048];
        size_t out_len = 0;
        sce_forge_codec_status_t st =
            codec_chain_has_marker_encode_to_buf(&v, out, sizeof out, &out_len);
        expect(st == SCE_FORGE_CODEC_OK && out_len == f->len && memcmp(out, f->bytes, f->len) == 0,
               f->name, "round trip");
    }}
    return failures == 0 ? 0 : 1;
}}
"#
    )
}

/// A backend whose generated code is a header-only library the test compiles
/// with its own C or C++ compiler against the in-tree runtime, and runs.
struct NativeMarkerBackend {
    tool: &'static str,
    language: sce_build::generator::Language,
    /// Directories of the in-tree runtime's headers, relative to this crate.
    runtime_includes: &'static [&'static str],
    header_extensions: &'static [&'static str],
    standard: &'static str,
    source_name: &'static str,
    /// The documents the program includes, in dependency order.
    set: &'static [&'static str],
    program: fn() -> String,
}

fn run_marker_native(dir: &std::path::Path, backend: &NativeMarkerBackend) -> Result<(), String> {
    let tool = backend.tool;
    if lacks(&format!("marker_exec_{tool}"), tool) {
        return Ok(());
    }
    let files = generate_files_for_codec_set(dir, backend.set, backend.language)?;
    let proj = marker_scratch_dir(&format!("sce_marker_{tool}"))?;
    let mut seen = std::collections::HashSet::new();
    for (filename, content) in &files {
        let path = std::path::Path::new(filename);
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !backend.header_extensions.contains(&ext) {
            continue;
        }
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        if seen.insert(basename.to_string()) {
            std::fs::write(proj.join(basename), content)
                .map_err(|e| format!("write {basename}: {e}"))?;
        }
    }
    std::fs::write(proj.join(backend.source_name), (backend.program)())
        .map_err(|e| format!("write {}: {e}", backend.source_name))?;
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut compile = std::process::Command::new(tool);
    compile
        .arg(format!("-std={}", backend.standard))
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg(format!("-I{}", proj.display()));
    for include in backend.runtime_includes {
        let resolved = manifest
            .join(include)
            .canonicalize()
            .map_err(|e| format!("canonicalize {include}: {e}"))?;
        compile.arg(format!("-I{}", resolved.display()));
    }
    compile
        .arg("-o")
        .arg("marker_exec")
        .arg(backend.source_name)
        .current_dir(&proj);
    marker_run(&format!("{tool} compile"), compile, &proj)?;
    let mut run = std::process::Command::new(proj.join("marker_exec"));
    run.current_dir(&proj);
    marker_run("marker_exec", run, &proj)?;
    let _ = std::fs::remove_dir_all(&proj);
    Ok(())
}

/// What a masked identifier DOES on the backends that can be run from here:
/// every one decodes the same frames to the same layouts and encodes them back
/// to the same bytes, and a backend that carries presence in a wrapper refuses a
/// plain layout under a marker whose continuation flag is set; C++, whose value
/// holds the layout in the arm of the marker's gate, makes no chain of the plain
/// arm that holds the marker (docs/adr/0065 §6 R6a). A backend that
/// read `0x92` as another kind would pass its golden and its compile gate and
/// fail here, as `has(0x12)` on the wrong byte is a program that compiles.
///
/// Rust is run by `an_identifier_without_its_continuation_flag_*`; the Kotlin
/// read is held to its golden and the compile gate, which fix its text.
#[test]
fn a_masked_identifier_finds_the_marker_on_every_runnable_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();

    if let Err(e) = run_python_program(&dir, CHAIN_HAS_SET, "marker_pkg", marker_python_program()) {
        failures.push(format!("Python:\n{e}"));
    }

    if let Err(e) = run_go_program(&dir, CHAIN_HAS_SET, "marker_exec", marker_go_program()) {
        failures.push(format!("Go:\n{e}"));
    }

    let native = [
        (
            "Cpp",
            NativeMarkerBackend {
                tool: "g++",
                language: sce_build::generator::Language::Cpp,
                runtime_includes: &["../backends/cpp/forge-runtime/include"],
                header_extensions: &["h", "hpp"],
                standard: "c++17",
                source_name: "marker_exec.cpp",
                set: CHAIN_HAS_SET,
                program: marker_cpp_program,
            },
        ),
        (
            "C11",
            NativeMarkerBackend {
                tool: "gcc",
                language: sce_build::generator::Language::C11,
                runtime_includes: &[
                    "../backends/c/forge-runtime/include",
                    "../backends/c/runtime/include",
                ],
                header_extensions: &["h"],
                standard: "c11",
                source_name: "marker_exec.c",
                set: CHAIN_HAS_SET,
                program: marker_c_program,
            },
        ),
    ];
    for (label, backend) in &native {
        if let Err(e) = run_marker_native(&dir, backend) {
            failures.push(format!("{label}:\n{e}"));
        }
    }

    assert!(
        failures.is_empty(),
        "a masked identifier must decode, encode and refuse the same way on every backend that runs. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

// ── A value past its bound: what the generated encode DOES ─────────────────
//
// Kotlin, and a Go codec on the template's encode, hold a byte string and a
// list in a container any length fits, so their encode refuses a value outside
// the field's bound before its first byte, with the error a decode of that
// frame gives (docs/adr/0077 §3), and their convenience facade answers no
// frame. A C++ codec printed from its plan
// presents a byte string as `Bytes<MAX>` and a list as `List<T, MAX>`, which
// hold the bound, so such a value cannot be made and its encode refuses
// nothing (docs/adr/0081 step 4). A printed Python codec holds them as
// `BoundedBytes` and `BoundedTuple`, which refuse the value where it is made
// with the same error, and derives the length and the count it writes. A Go
// codec printed from its plan presents a byte string as `codec.Bytes` and a
// list as `codec.List` of its bound, which `codec.MakeBytes` and
// `codec.MakeList` make only within it, so they refuse there and the encode
// does not. Rust cannot be handed such a value either
// (its types hold the bounds), and C11 is held by `codec_encode_bound_test.c`.
// `codec_length_ref` holds at most 32 bytes and `codec_repeat_basic` at most
// 32 two-byte entries.

const BOUND_SET: &[&str] = &[
    "codec_length_ref.scxml",
    "codec_repeat_elem.scxml",
    "codec_repeat_basic.scxml",
];

/// [`BOUND_SET`] and a codec the Go template encodes, whose list a slice holds:
/// a parent that hands its entries a flag is not printed from its plan.
const BOUND_GO_SET: &[&str] = &[
    "codec_length_ref.scxml",
    "codec_repeat_elem.scxml",
    "codec_repeat_basic.scxml",
    "codec_chain_flag_entry.scxml",
    "codec_repeat_flag_carrier.scxml",
];

fn bound_python_program() -> String {
    r#"from bound_pkg.codec_length_ref import CodecLengthRef
from bound_pkg.codec_repeat_basic import CodecRepeatBasic
from bound_pkg.codec_repeat_elem import CodecRepeatElem
from sce_forge_runtime.codec import LengthOutOfRange, TooManyElements

def refused(make, error):
    try:
        value = make()
    except error:
        return
    raise AssertionError(f"{type(value).__name__} was made past its bound")

refused(lambda: CodecLengthRef(msg_id=1, payload=bytes(33)), LengthOutOfRange)
at = CodecLengthRef(msg_id=1, payload=bytes(32)).encode_to_bytes()
assert at == bytes([1, 32]) + bytes(32), at
refused(lambda: CodecRepeatBasic(frags=[CodecRepeatElem() for _ in range(33)]), TooManyElements)
full = CodecRepeatBasic(frags=[CodecRepeatElem() for _ in range(32)]).encode_to_bytes()
assert len(full) == 1 + 32 * 2, len(full)
"#
    .to_string()
}

fn bound_go_program() -> String {
    format!(
        r#"package bound_exec

import (
	"bytes"
	"errors"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/codec"
	flagentry "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_flag_entry"
	lengthref "{GOLDEN_GO_MODULE_PREFIX}/codec_length_ref"
	repeat "{GOLDEN_GO_MODULE_PREFIX}/codec_repeat_basic"
	elem "{GOLDEN_GO_MODULE_PREFIX}/codec_repeat_elem"
	carrier "{GOLDEN_GO_MODULE_PREFIX}/codec_repeat_flag_carrier"
)

func TestAValuePastItsBoundIsRefusedBeforeItsFirstByte(t *testing.T) {{
	// The byte string is printed from its plan (docs/adr/0081 step 4): it is
	// held to its bound as a type, made only within it, and its length is
	// derived.
	if _, err := codec.MakeBytes[lengthref.CodecLengthRefPayloadBound](make([]byte, 33)); !errors.Is(err, codec.ErrLengthOutOfRange) {{
		t.Fatalf("33 bytes past a bound of 32: error %v, want codec.ErrLengthOutOfRange", err)
	}}
	payload, err := codec.MakeBytes[lengthref.CodecLengthRefPayloadBound](make([]byte, 32))
	if err != nil {{
		t.Fatalf("32 bytes at the bound are made: %v", err)
	}}
	at := lengthref.MakeCodecLengthRef(1, payload)
	if got := at.EncodeToBytes(); !bytes.Equal(got, append([]byte{{1, 32}}, make([]byte, 32)...)) {{
		t.Fatalf("32 bytes at the bound encode, their length derived: %v", got)
	}}
	// The list is printed from its plan too: it is a codec.List of sources of
	// its entries' codec, held to its bound as a type, made only within it,
	// and its count is derived.
	entries := func(n int) []elem.CodecRepeatElemSource {{
		sources := make([]elem.CodecRepeatElemSource, n)
		for i := range sources {{
			entry := elem.MakeCodecRepeatElem(uint16(i))
			sources[i] = &entry
		}}
		return sources
	}}
	if _, err := codec.MakeList[repeat.CodecRepeatBasicFragsBound](entries(33)); !errors.Is(err, codec.ErrTooManyElements) {{
		t.Fatalf("33 entries past a bound of 32: error %v, want codec.ErrTooManyElements", err)
	}}
	frags, err := codec.MakeList[repeat.CodecRepeatBasicFragsBound](entries(32))
	if err != nil {{
		t.Fatalf("32 entries at the bound are made: %v", err)
	}}
	full := repeat.MakeCodecRepeatBasic(frags)
	if got := full.EncodeToBytes(); len(got) != 1+32*2 || got[0] != 32 {{
		t.Fatalf("32 entries at the bound encode, their count derived: %v", got)
	}}
}}

// A codec on the template's encode holds its list in a slice any length fits,
// so its encode is what refuses one past the bound of 4, before the head and
// the count are written.
func TestASlicePastItsBoundIsRefusedBeforeItsFirstByte(t *testing.T) {{
	past := carrier.CodecRepeatFlagCarrier{{Count: 5, Entries: make([]flagentry.CodecChainFlagEntry, 5)}}
	written := []byte{{}}
	if err := past.Encode(codec.NewBytesSink(&written)); !errors.Is(err, codec.ErrTooManyElements) || len(written) != 0 {{
		t.Fatalf("5 entries past a bound of 4: error %v after %d byte(s), want codec.ErrTooManyElements after none", err, len(written))
	}}
	// A zero entry presents the wide arm, a header and two bytes, as the head says.
	at := carrier.CodecRepeatFlagCarrier{{Head: 1, Count: 4, Entries: make([]flagentry.CodecChainFlagEntry, 4)}}
	got, err := at.EncodeToBytes()
	if err != nil || !bytes.Equal(got, append([]byte{{1, 4}}, make([]byte, 4*3)...)) {{
		t.Fatalf("4 entries at the bound encode: %v, error %v", got, err)
	}}
}}
"#
    )
}

fn bound_cpp_program() -> String {
    r#"#include <cstdint>
#include <cstdio>
#include <utility>
#include <vector>

#include "codec_length_ref.h"
#include "codec_repeat_basic.h"

using LengthRef = ::SCE::Generated::CodecLengthRef::CodecLengthRef;
using Repeat = ::SCE::Generated::CodecRepeatBasic::CodecRepeatBasic;
using Elem = ::SCE::Generated::CodecRepeatElem::CodecRepeatElem;
using ::SCE::Forge::CodecError;

int main() {
    int failures = 0;
    auto check = [&](bool ok, const char *what) {
        if (!ok) {
            std::fprintf(stderr, "%s\n", what);
            ++failures;
        }
    };

    using Payload = decltype(std::declval<const LengthRef &>().payload());
    const std::vector<std::uint8_t> past(33, 0);
    check(!Payload::make(past).has_value(), "33 bytes past a bound of 32 cannot be made");

    const std::vector<std::uint8_t> bound(32, 0);
    const auto at_payload = Payload::make(bound);
    check(at_payload.has_value(), "32 bytes at the bound are made");
    if (at_payload.has_value()) {
        const LengthRef at{1, *at_payload};
        const std::vector<std::uint8_t> at_bytes = at.encode_to_vec();
        check(at_bytes.size() == 34 && at_bytes[1] == 32, "32 bytes at the bound encode, their length derived");
    }

    // The list is printed from its plan too (docs/adr/0081 step 4): it is held
    // to its bound as a type, and its count is derived.
    using Frags = decltype(std::declval<const Repeat &>().frags());
    const std::vector<Elem> many(33, Elem{});
    check(!Frags::make(many).has_value(), "33 entries past a bound of 32 cannot be made");

    const std::vector<Elem> full(32, Elem{});
    const auto at_frags = Frags::make(full);
    check(at_frags.has_value(), "32 entries at the bound are made");
    if (at_frags.has_value()) {
        const Repeat at{*at_frags};
        const std::vector<std::uint8_t> full_bytes = at.encode_to_vec();
        check(full_bytes.size() == 1 + 32 * 2 && full_bytes[0] == 32,
              "32 entries at the bound encode, their count derived");
    }

    return failures == 0 ? 0 : 1;
}
"#
    .to_string()
}

#[test]
fn a_value_past_its_bound_is_refused_before_its_first_byte_on_every_runnable_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = run_python_program(&dir, BOUND_SET, "bound_pkg", bound_python_program()) {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = run_go_program(&dir, BOUND_GO_SET, "bound_exec", bound_go_program()) {
        failures.push(format!("Go:\n{e}"));
    }
    let cpp = NativeMarkerBackend {
        tool: "g++",
        language: sce_build::generator::Language::Cpp,
        runtime_includes: &["../backends/cpp/forge-runtime/include"],
        header_extensions: &["h", "hpp"],
        standard: "c++17",
        source_name: "bound_exec.cpp",
        set: BOUND_SET,
        program: bound_cpp_program,
    };
    if let Err(e) = run_marker_native(&dir, &cpp) {
        failures.push(format!("Cpp:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "a value past its bound must be refused before its first byte on every backend that runs. \
         Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

// ── A tail past its bound: what the generated decode DOES ──────────────────
//
// The bytes that remain are a tail's length, so a tail past its bound is always
// whole in the frame. In Rust the field's own type refuses it with the same error
// as the decode's check (docs/adr/0077 §3), so no frame tells the two apart there.
// Python, Go and C++ hold the bytes in a container any length fits, and the
// decode's check is all that refuses it (§2), so it is held on them.

const TAIL_SET: &[&str] = &["codec_declared_bounds_gated.scxml"];

fn tail_python_program() -> String {
    r#"from tail_pkg.codec_declared_bounds_gated import CodecDeclaredBoundsGated
from sce_forge_runtime.codec import LengthOutOfRange, SceCursor

try:
    past = CodecDeclaredBoundsGated.decode(SceCursor(bytes([0, 1, 2, 3])))
except LengthOutOfRange:
    pass
else:
    raise AssertionError(f"three bytes past a bound of two were accepted: {past}")
at = CodecDeclaredBoundsGated.decode(SceCursor(bytes([0, 1, 2])))
assert at is not None and bytes(at.rest) == bytes([1, 2]), at
"#
    .to_string()
}

fn tail_go_program() -> String {
    format!(
        r#"package tail_exec

import (
	"bytes"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/codec"
	gated "{GOLDEN_GO_MODULE_PREFIX}/codec_declared_bounds_gated"
)

func TestATailPastItsBoundIsRefused(t *testing.T) {{
	past := codec.NewSceCursor([]byte{{0, 1, 2, 3}})
	if v, err := gated.DecodeCodecDeclaredBoundsGated(&past); err != codec.ErrLengthOutOfRange {{
		t.Fatalf("three bytes past a bound of two: error %v value %+v", err, v)
	}}
	at := codec.NewSceCursor([]byte{{0, 1, 2}})
	v, err := gated.DecodeCodecDeclaredBoundsGated(&at)
	// The codec is printed from its plan (docs/adr/0081 step 4): its tail is
	// a codec.Bytes of its bound, read through its method.
	if err != nil || !bytes.Equal(v.Rest().Bytes(), []byte{{1, 2}}) {{
		t.Fatalf("two bytes at the bound: error %v value %+v", err, v)
	}}
}}
"#
    )
}

fn tail_cpp_program() -> String {
    r#"#include <cstdint>
#include <cstdio>
#include <optional>
#include <vector>

#include "codec_declared_bounds_gated.h"

using Gated = ::SCE::Generated::CodecDeclaredBoundsGated::CodecDeclaredBoundsGated;
using ::SCE::Forge::CodecError;

int main() {
    const std::vector<std::uint8_t> past{0, 1, 2, 3};
    ::SCE::Forge::SceCursor past_cursor(past.data(), past.size());
    const auto refused = Gated::decode(past_cursor);
    if (refused.has_value()) {
        std::fprintf(stderr, "three bytes past a bound of two were accepted\n");
        return 1;
    }
    if (refused.error() != CodecError::LengthOutOfRange) {
        std::fprintf(stderr, "a tail past its bound is refused as a length out of range\n");
        return 1;
    }
    const std::vector<std::uint8_t> at{0, 1, 2};
    ::SCE::Forge::SceCursor at_cursor(at.data(), at.size());
    const auto value = Gated::decode(at_cursor);
    // The codec is printed from its plan (docs/adr/0081 step 4): its value
    // presents the tail through its accessor, held to the bound as `Bytes<2>`.
    if (!value.has_value() || value->rest().size() != 2) {
        std::fprintf(stderr, "two bytes at the bound decode\n");
        return 1;
    }
    return 0;
}
"#
    .to_string()
}

#[test]
fn a_tail_past_its_bound_is_refused_on_every_backend_no_type_holds_it_on() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = run_python_program(&dir, TAIL_SET, "tail_pkg", tail_python_program()) {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = run_go_program(&dir, TAIL_SET, "tail_exec", tail_go_program()) {
        failures.push(format!("Go:\n{e}"));
    }
    let cpp = NativeMarkerBackend {
        tool: "g++",
        language: sce_build::generator::Language::Cpp,
        runtime_includes: &["../backends/cpp/forge-runtime/include"],
        header_extensions: &["h", "hpp"],
        standard: "c++17",
        source_name: "tail_exec.cpp",
        set: TAIL_SET,
        program: tail_cpp_program,
    };
    if let Err(e) = run_marker_native(&dir, &cpp) {
        failures.push(format!("Cpp:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "a tail past its bound must be refused where only the decode's check can. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

// ── A list's reservation: what a decode asks for before it reads ───────────
//
// No decode reserves memory from a number the frame only states (docs/adr/0077
// §7). A bound keeps that number small, so a frame cannot show the difference
// while every list has one; these hold the reservation where it is written and
// the cursor's answer directly. Kotlin and Python lists grow as entries are read,
// C11 and Rust store in fixed room, so only C++ and Go reserve.

/// The documents of a list read by count, gated and not.
const RESERVE_SET: &[&str] = &[
    "codec_repeat_elem.scxml",
    "codec_repeat_basic.scxml",
    "codec_repeat_present_if_basic.scxml",
];

/// The argument of each `marker` in `text`, up to the end of its line's statement.
fn reservations<'t>(text: &'t str, marker: &str) -> Vec<&'t str> {
    text.lines()
        .filter_map(|line| line.split_once(marker).map(|(_, rest)| rest.trim()))
        .collect()
}

#[test]
fn a_decode_reserves_for_a_list_only_what_its_frame_backs() {
    let dir = resource_dir();
    let mut backed = 0usize;
    for (language, marker, answer) in [
        (
            sce_build::generator::Language::Cpp,
            ".reserve(",
            "cursor.entries_backed(",
        ),
        (
            sce_build::generator::Language::Go,
            ", 0, ",
            "cursor.EntriesBacked(",
        ),
    ] {
        let files =
            generate_files_for_codec_set(&dir, RESERVE_SET, language).expect("the set generates");
        for (name, text) in &files {
            for reservation in reservations(text, marker) {
                if reservation.starts_with(answer) {
                    backed += 1;
                    continue;
                }
                // What the document fixes or the encoder's own largest frame is
                // no number of the frame's.
                assert!(
                    reservation.starts_with("MAX_ENCODED_BYTES")
                        || reservation.starts_with(|c: char| c.is_ascii_digit()),
                    "{name} reserves `{reservation}`, a number the frame only states"
                );
            }
        }
    }
    // A plain and a gated list on each backend, so a walk that found nothing fails.
    assert_eq!(backed, 4, "the list decodes of the set were not found");
}

#[test]
fn a_claimed_count_is_cut_to_what_the_frame_backs_on_every_backend_that_reserves() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();
    let go = format!(
        r#"package backed_exec

import (
	"math"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/codec"
	_ "{GOLDEN_GO_MODULE_PREFIX}/codec_repeat_basic"
)

func TestAClaimedCountIsCutToWhatTheFrameBacks(t *testing.T) {{
	c := codec.NewSceCursor(make([]byte, 4))
	for _, want := range []struct {{
		claimed uint64
		backed  int
	}}{{{{0, 0}}, {{2, 2}}, {{4, 4}}, {{5, 4}}, {{math.MaxUint64, 4}}}} {{
		if got := c.EntriesBacked(want.claimed); got != want.backed {{
			t.Fatalf("a count of %d backed by 4 bytes: %d, want %d", want.claimed, got, want.backed)
		}}
	}}
}}
"#
    );
    if let Err(e) = run_go_program(&dir, RESERVE_SET, "backed_exec", go) {
        failures.push(format!("Go:\n{e}"));
    }
    let cpp = NativeMarkerBackend {
        tool: "g++",
        language: sce_build::generator::Language::Cpp,
        runtime_includes: &["../backends/cpp/forge-runtime/include"],
        header_extensions: &["h", "hpp"],
        standard: "c++17",
        source_name: "backed_exec.cpp",
        set: RESERVE_SET,
        program: backed_cpp_program,
    };
    if let Err(e) = run_marker_native(&dir, &cpp) {
        failures.push(format!("Cpp:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "a claimed count must be cut to what the frame backs. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

fn backed_cpp_program() -> String {
    r#"#include <cstdint>
#include <cstdio>

#include "codec_repeat_basic.h"

int main() {
    const std::uint8_t bytes[4] = {0, 0, 0, 0};
    const ::SCE::Forge::SceCursor cursor(bytes, sizeof(bytes));
    int failures = 0;
    auto check = [&](std::size_t got, std::size_t want) {
        if (got != want) {
            std::fprintf(stderr, "backed %zu, want %zu\n", got, want);
            ++failures;
        }
    };
    check(cursor.entries_backed(std::uint8_t{0}), 0);
    check(cursor.entries_backed(std::uint8_t{2}), 2);
    check(cursor.entries_backed(std::uint32_t{4}), 4);
    check(cursor.entries_backed(std::uint16_t{5}), 4);
    check(cursor.entries_backed(UINT64_MAX), 4);
    return failures == 0 ? 0 : 1;
}
"#
    .to_string()
}

// ── Entries that take a flag: what the generated code DOES ─────────────────
//
// The frames, shared by every backend's program. The carrier codec reads
// `head.W` (bit 0) and hands it to every entry; the forward codec has the
// chain only when `head.E` (bit 0) is set and is handed `wide` by its caller.
// An entry is a header byte (kind in bits 0..3, Z at bit 7 on all but the
// last), then one byte (`wide` = 0) or two bytes big endian (`wide` = 1).

/// W clear: two short entries.
const FLAG_NARROW: &[u8] = &[0x00, 0x83, 0x11, 0x05, 0x22];

/// W (or E) set: two wide entries, 0x1234 and 0xABCD.
const FLAG_WIDE: &[u8] = &[0x01, 0x83, 0x12, 0x34, 0x05, 0xAB, 0xCD];

/// E set: two short entries, for a caller that says `wide` = 0.
const FLAG_FORWARD_NARROW: &[u8] = &[0x01, 0x83, 0x11, 0x05, 0x22];

/// E clear: no chain at all.
const FLAG_FORWARD_ABSENT: &[u8] = &[0x00];

// The repeat fixtures carry a count byte after `head` and lay the same entries
// out after it. `codec_repeat_flag_carrier` reads `head.W`; the gated one
// reads `head.W` as well and has the count and the elements only when
// `head.L` (bit 1) is set.

/// W clear: a count of two, then two short elements.
const FLAG_REPEAT_NARROW: &[u8] = &[0x00, 0x02, 0x83, 0x11, 0x05, 0x22];

/// W set: a count of two, then two wide elements.
const FLAG_REPEAT_WIDE: &[u8] = &[0x01, 0x02, 0x83, 0x12, 0x34, 0x05, 0xAB, 0xCD];

/// L set, W clear: the gated repeat, short elements.
const FLAG_GATED_NARROW: &[u8] = &[0x02, 0x02, 0x83, 0x11, 0x05, 0x22];

/// L and W set: the gated repeat, wide elements.
const FLAG_GATED_WIDE: &[u8] = &[0x03, 0x02, 0x83, 0x12, 0x34, 0x05, 0xAB, 0xCD];

/// L clear (W set): neither the count nor the elements are on the wire.
const FLAG_GATED_ABSENT: &[u8] = &[0x01];

/// `bytes` as the body of an array literal, `0x00, 0x83, …`.
fn flag_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("0x{b:02X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `program` with each `@NAME@` of the shared frames replaced by its bytes.
fn flag_frames_in(program: &str) -> String {
    program
        .replace("@NARROW@", &flag_hex(FLAG_NARROW))
        .replace("@WIDE@", &flag_hex(FLAG_WIDE))
        .replace("@FWD_NARROW@", &flag_hex(FLAG_FORWARD_NARROW))
        .replace("@FWD_ABSENT@", &flag_hex(FLAG_FORWARD_ABSENT))
        .replace("@REP_NARROW@", &flag_hex(FLAG_REPEAT_NARROW))
        .replace("@REP_WIDE@", &flag_hex(FLAG_REPEAT_WIDE))
        .replace("@GATED_NARROW@", &flag_hex(FLAG_GATED_NARROW))
        .replace("@GATED_WIDE@", &flag_hex(FLAG_GATED_WIDE))
        .replace("@GATED_ABSENT@", &flag_hex(FLAG_GATED_ABSENT))
}

fn chain_flag_python_program() -> String {
    flag_frames_in(
        r#"from flag_pkg.codec_chain_flag_carrier import CodecChainFlagCarrier
from flag_pkg.codec_chain_flag_forward import CodecChainFlagForward
from flag_pkg.codec_repeat_flag_carrier import CodecRepeatFlagCarrier
from flag_pkg.codec_repeat_flag_gated import CodecRepeatFlagGated
from flag_pkg.codec_chain_flag_entry import (
    CodecChainFlagEntryWideNotWide as NotWide,
    CodecChainFlagEntryWideWide as Wide,
)
from sce_forge_runtime.codec import SceCursor

NARROW = bytes([@NARROW@])
WIDE = bytes([@WIDE@])
FWD_NARROW = bytes([@FWD_NARROW@])
FWD_ABSENT = bytes([@FWD_ABSENT@])
REP_NARROW = bytes([@REP_NARROW@])
REP_WIDE = bytes([@REP_WIDE@])
GATED_NARROW = bytes([@GATED_NARROW@])
GATED_WIDE = bytes([@GATED_WIDE@])
GATED_ABSENT = bytes([@GATED_ABSENT@])

# A refused frame raises the CodecError that names why (docs/adr/0099,
# amendment of 2026-11-16).
def carrier(frame):
    return CodecChainFlagCarrier.decode(SceCursor(frame))

def forward(frame, wide):
    return CodecChainFlagForward.decode(SceCursor(frame), wide)

def shape(e):
    # The short value or the long one, the two arms of the one sum `wide`
    # decides (docs/adr/0065 section 6, R4b).
    if isinstance(e.wide, Wide):
        return (e.header, None, e.wide.long_value)
    assert isinstance(e.wide, NotWide), type(e.wide).__name__
    return (e.header, e.wide.short_value, None)

v = carrier(NARROW)
assert [shape(e) for e in v.entries] == [(0x83, 0x11, None), (0x05, 0x22, None)], "carrier narrow"
assert v.encode_to_bytes() == NARROW, "carrier narrow round trip"

v = carrier(WIDE)
assert [shape(e) for e in v.entries] == [(0x83, None, 0x1234), (0x05, None, 0xABCD)], "carrier wide"
assert v.encode_to_bytes() == WIDE, "carrier wide round trip"

v = forward(FWD_NARROW, 0)
assert [shape(e) for e in v.entries] == [(0x83, 0x11, None), (0x05, 0x22, None)], "forward narrow"
assert v.encode_to_bytes() == FWD_NARROW, "forward narrow round trip"

# The encode is not handed `wide`: the value says it, by the list's start
# (docs/adr/0065 section 6, R4a).
v = forward(WIDE, 1)
assert [shape(e) for e in v.entries] == [(0x83, None, 0x1234), (0x05, None, 0xABCD)], "forward wide"
assert v.encode_to_bytes() == WIDE, "forward wide round trip"

# The same bytes under the other answer: the value the caller gave reached the
# entries, and they are not read as wide.
v = forward(WIDE, 0)
assert shape(v.entries[0]) == (0x83, 0x12, None), "forward flag ignored"

v = forward(FWD_ABSENT, 1)
assert v.entries is None, "forward chain without its gate"
assert v.encode_to_bytes() == FWD_ABSENT, "forward absent round trip"

# A repeat hands its elements the same value, plain and gated.
def repeat(codec, frame):
    return codec.decode(SceCursor(frame))

NARROW_SHAPES = [(0x83, 0x11, None), (0x05, 0x22, None)]
WIDE_SHAPES = [(0x83, None, 0x1234), (0x05, None, 0xABCD)]

v = repeat(CodecRepeatFlagCarrier, REP_NARROW)
assert [shape(e) for e in v.entries] == NARROW_SHAPES, "repeat narrow"
assert v.encode_to_bytes() == REP_NARROW, "repeat narrow round trip"

v = repeat(CodecRepeatFlagCarrier, REP_WIDE)
assert [shape(e) for e in v.entries] == WIDE_SHAPES, "repeat wide"
assert v.encode_to_bytes() == REP_WIDE, "repeat wide round trip"

v = repeat(CodecRepeatFlagGated, GATED_NARROW)
assert [shape(e) for e in v.entries] == NARROW_SHAPES, "gated repeat narrow"
assert v.encode_to_bytes() == GATED_NARROW, "gated repeat narrow round trip"

v = repeat(CodecRepeatFlagGated, GATED_WIDE)
assert [shape(e) for e in v.entries] == WIDE_SHAPES, "gated repeat wide"
assert v.encode_to_bytes() == GATED_WIDE, "gated repeat wide round trip"

v = repeat(CodecRepeatFlagGated, GATED_ABSENT)
assert v.entries is None, "gated repeat without its gate"
assert v.encode_to_bytes() == GATED_ABSENT, "gated repeat absent round trip"
"#,
    )
}

fn chain_flag_go_program() -> String {
    flag_frames_in(&format!(
        r#"package chain_flag_exec

import (
	"bytes"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/codec"
	carrier "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_flag_carrier"
	forward "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_flag_forward"
	flagentry "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_flag_entry"
	repcarrier "{GOLDEN_GO_MODULE_PREFIX}/codec_repeat_flag_carrier"
	repgated "{GOLDEN_GO_MODULE_PREFIX}/codec_repeat_flag_gated"
)

var (
	narrow        = []byte{{@NARROW@}}
	wide          = []byte{{@WIDE@}}
	fwdNarrow     = []byte{{@FWD_NARROW@}}
	fwdAbsent     = []byte{{@FWD_ABSENT@}}
	repNarrow     = []byte{{@REP_NARROW@}}
	repWide       = []byte{{@REP_WIDE@}}
	gatedNarrow   = []byte{{@GATED_NARROW@}}
	gatedWide     = []byte{{@GATED_WIDE@}}
	gatedAbsent   = []byte{{@GATED_ABSENT@}}
)

type entry struct {{
	header uint8
	short  int
	long   int
}}

// entryOf reads an entry through its methods: the header, and the value the
// arm of its wide group holds, -1 for the one the arm does not hold (the
// entry's value says wide by that arm, docs/adr/0065 §6 R4a).
func entryOf(e *flagentry.CodecChainFlagEntry) entry {{
	switch a := e.Wide().(type) {{
	case flagentry.CodecChainFlagEntryWideWide:
		return entry{{e.Header(), -1, int(a.LongValue())}}
	case flagentry.CodecChainFlagEntryWideNotWide:
		return entry{{e.Header(), int(a.ShortValue()), -1}}
	}}
	return entry{{e.Header(), -1, -1}}
}}

func decodeCarrier(t *testing.T, frame []byte) *carrier.CodecChainFlagCarrier {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := carrier.DecodeCodecChainFlagCarrier(&cursor)
	if err != nil {{
		t.Fatalf("carrier decode: %v", err)
	}}
	return v
}}

func decodeForward(t *testing.T, frame []byte, flag byte) *forward.CodecChainFlagForward {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := forward.DecodeCodecChainFlagForward(&cursor, flag)
	if err != nil {{
		t.Fatalf("forward decode: %v", err)
	}}
	return v
}}

func carrierEntries(v *carrier.CodecChainFlagCarrier) []entry {{
	var out []entry
	for i := range v.Entries {{
		out = append(out, entryOf(&v.Entries[i]))
	}}
	return out
}}

func forwardEntries(v *forward.CodecChainFlagForward) []entry {{
	var out []entry
	list, _ := v.Entries.Get()
	for i := range list {{
		out = append(out, entryOf(&list[i]))
	}}
	return out
}}

func same(a, b []entry) bool {{
	if len(a) != len(b) {{
		return false
	}}
	for i := range a {{
		if a[i] != b[i] {{
			return false
		}}
	}}
	return true
}}

// mustEncode answers the bytes of an encode that refuses a list past its bound
// (docs/adr/0077 §3), failing the test where it refuses one of these values.
func mustEncode(t *testing.T) func([]byte, error) []byte {{
	return func(b []byte, err error) []byte {{
		t.Helper()
		if err != nil {{
			t.Fatalf("encode refused a value within its bounds: %v", err)
		}}
		return b
	}}
}}

func TestChainEntriesAreHandedTheFlagTheirImportBinds(t *testing.T) {{
	narrowEntries := []entry{{{{0x83, 0x11, -1}}, {{0x05, 0x22, -1}}}}
	wideEntries := []entry{{{{0x83, -1, 0x1234}}, {{0x05, -1, 0xABCD}}}}

	c := decodeCarrier(t, narrow)
	if !same(carrierEntries(c), narrowEntries) {{
		t.Errorf("carrier narrow: %v", carrierEntries(c))
	}}
	if !bytes.Equal(mustEncode(t)(c.EncodeToBytes()), narrow) {{
		t.Errorf("carrier narrow round trip")
	}}

	c = decodeCarrier(t, wide)
	if !same(carrierEntries(c), wideEntries) {{
		t.Errorf("carrier wide: %v", carrierEntries(c))
	}}
	if !bytes.Equal(mustEncode(t)(c.EncodeToBytes()), wide) {{
		t.Errorf("carrier wide round trip")
	}}

	f := decodeForward(t, fwdNarrow, 0)
	if !same(forwardEntries(f), narrowEntries) {{
		t.Errorf("forward narrow: %v", forwardEntries(f))
	}}
	if !bytes.Equal(mustEncode(t)(f.EncodeToBytes(0)), fwdNarrow) {{
		t.Errorf("forward narrow round trip")
	}}

	f = decodeForward(t, wide, 1)
	if !same(forwardEntries(f), wideEntries) {{
		t.Errorf("forward wide: %v", forwardEntries(f))
	}}
	if !bytes.Equal(mustEncode(t)(f.EncodeToBytes(1)), wide) {{
		t.Errorf("forward wide round trip")
	}}

	// The same bytes under the other answer: the caller's value reached the
	// entries, and they are not read as wide.
	f = decodeForward(t, wide, 0)
	forwarded, _ := f.Entries.Get()
	if first := entryOf(&forwarded[0]); first.long != -1 || first.short != 0x12 {{
		t.Errorf("forward flag ignored: %v", forwardEntries(f))
	}}

	f = decodeForward(t, fwdAbsent, 1)
	if f.Entries.IsPresent() {{
		t.Errorf("forward chain without its gate: %v", forwardEntries(f))
	}}
	if !bytes.Equal(mustEncode(t)(f.EncodeToBytes(1)), fwdAbsent) {{
		t.Errorf("forward absent round trip")
	}}
}}

func decodeRepeat(t *testing.T, frame []byte) *repcarrier.CodecRepeatFlagCarrier {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := repcarrier.DecodeCodecRepeatFlagCarrier(&cursor)
	if err != nil {{
		t.Fatalf("repeat decode: %v", err)
	}}
	return v
}}

func decodeGated(t *testing.T, frame []byte) *repgated.CodecRepeatFlagGated {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := repgated.DecodeCodecRepeatFlagGated(&cursor)
	if err != nil {{
		t.Fatalf("gated repeat decode: %v", err)
	}}
	return v
}}

func repeatEntries(v *repcarrier.CodecRepeatFlagCarrier) []entry {{
	var out []entry
	for i := range v.Entries {{
		out = append(out, entryOf(&v.Entries[i]))
	}}
	return out
}}

func gatedEntries(v *repgated.CodecRepeatFlagGated) []entry {{
	var out []entry
	list, _ := v.Entries.Get()
	for i := range list {{
		out = append(out, entryOf(&list[i]))
	}}
	return out
}}

func TestRepeatElementsAreHandedTheFlagTheirImportBinds(t *testing.T) {{
	narrowEntries := []entry{{{{0x83, 0x11, -1}}, {{0x05, 0x22, -1}}}}
	wideEntries := []entry{{{{0x83, -1, 0x1234}}, {{0x05, -1, 0xABCD}}}}

	r := decodeRepeat(t, repNarrow)
	if !same(repeatEntries(r), narrowEntries) {{
		t.Errorf("repeat narrow: %v", repeatEntries(r))
	}}
	if !bytes.Equal(mustEncode(t)(r.EncodeToBytes()), repNarrow) {{
		t.Errorf("repeat narrow round trip")
	}}

	r = decodeRepeat(t, repWide)
	if !same(repeatEntries(r), wideEntries) {{
		t.Errorf("repeat wide: %v", repeatEntries(r))
	}}
	if !bytes.Equal(mustEncode(t)(r.EncodeToBytes()), repWide) {{
		t.Errorf("repeat wide round trip")
	}}

	g := decodeGated(t, gatedNarrow)
	if !same(gatedEntries(g), narrowEntries) {{
		t.Errorf("gated repeat narrow: %v", gatedEntries(g))
	}}
	if !bytes.Equal(mustEncode(t)(g.EncodeToBytes()), gatedNarrow) {{
		t.Errorf("gated repeat narrow round trip")
	}}

	g = decodeGated(t, gatedWide)
	if !same(gatedEntries(g), wideEntries) {{
		t.Errorf("gated repeat wide: %v", gatedEntries(g))
	}}
	if !bytes.Equal(mustEncode(t)(g.EncodeToBytes()), gatedWide) {{
		t.Errorf("gated repeat wide round trip")
	}}

	g = decodeGated(t, gatedAbsent)
	if g.Entries.IsPresent() {{
		t.Errorf("gated repeat without its gate: %v", gatedEntries(g))
	}}
	if !bytes.Equal(mustEncode(t)(g.EncodeToBytes()), gatedAbsent) {{
		t.Errorf("gated repeat absent round trip")
	}}
}}
"#
    ))
}

fn chain_flag_c_program() -> String {
    flag_frames_in(
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "codec_chain_flag_carrier.h"
#include "codec_chain_flag_forward.h"
#include "codec_repeat_flag_carrier.h"
#include "codec_repeat_flag_gated.h"

static const uint8_t NARROW[] = {@NARROW@};
static const uint8_t WIDE[] = {@WIDE@};
static const uint8_t FWD_NARROW[] = {@FWD_NARROW@};
static const uint8_t FWD_ABSENT[] = {@FWD_ABSENT@};
static const uint8_t REP_NARROW[] = {@REP_NARROW@};
static const uint8_t REP_WIDE[] = {@REP_WIDE@};
static const uint8_t GATED_NARROW[] = {@GATED_NARROW@};
static const uint8_t GATED_WIDE[] = {@GATED_WIDE@};
static const uint8_t GATED_ABSENT[] = {@GATED_ABSENT@};

static int failures = 0;

static void expect(int ok, const char *what) {
    if (!ok) {
        fprintf(stderr, "FAIL %s\n", what);
        ++failures;
    }
}

/* An entry holds the short value while `wide` does not hold and the long one
 * while it does, as the arm of its `wide` group (docs/adr/0065 §6 R4): the
 * group's `kind` names the arm, and the arm holds its member. A zero expected
 * stands for the value the other arm holds: no entry of these fixtures carries
 * the value zero. */
static int entry_is(const codec_chain_flag_entry_t *e, uint8_t header, uint8_t s, uint16_t l) {
    if (e->header != header) {
        return 0;
    }
    if (e->wide.kind == CODEC_CHAIN_FLAG_ENTRY_WIDE_NOT_WIDE) {
        return l == 0 && s != 0 && e->wide.arm.not_wide.short_value == s;
    }
    if (e->wide.kind == CODEC_CHAIN_FLAG_ENTRY_WIDE_WIDE) {
        return s == 0 && l != 0 && e->wide.arm.wide.long_value == l;
    }
    return 0;
}

static int carrier_decode(const uint8_t *bytes, size_t len, codec_chain_flag_carrier_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_chain_flag_carrier_decode(&cursor, v) == SCE_FORGE_CODEC_OK;
}

static int forward_decode(const uint8_t *bytes, size_t len, uint8_t wide,
                          codec_chain_flag_forward_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_chain_flag_forward_decode(&cursor, v, wide) == SCE_FORGE_CODEC_OK;
}

static int repeat_decode(const uint8_t *bytes, size_t len, codec_repeat_flag_carrier_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_repeat_flag_carrier_decode(&cursor, v) == SCE_FORGE_CODEC_OK;
}

static int gated_decode(const uint8_t *bytes, size_t len, codec_repeat_flag_gated_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_repeat_flag_gated_decode(&cursor, v) == SCE_FORGE_CODEC_OK;
}

int main(void) {
    uint8_t out[64];
    size_t out_len = 0;
    codec_chain_flag_carrier_t c;
    codec_chain_flag_forward_t f;
    codec_repeat_flag_carrier_t r;
    codec_repeat_flag_gated_t g;

    expect(carrier_decode(NARROW, sizeof NARROW, &c), "carrier narrow decode");
    expect(c.entries_len == 2 && entry_is(&c.entries[0], 0x83, 0x11, 0) &&
               entry_is(&c.entries[1], 0x05, 0x22, 0),
           "carrier narrow");
    expect(codec_chain_flag_carrier_encode_to_buf(&c, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof NARROW && memcmp(out, NARROW, sizeof NARROW) == 0,
           "carrier narrow round trip");

    expect(carrier_decode(WIDE, sizeof WIDE, &c), "carrier wide decode");
    expect(c.entries_len == 2 && entry_is(&c.entries[0], 0x83, 0, 0x1234) &&
               entry_is(&c.entries[1], 0x05, 0, 0xABCD),
           "carrier wide");
    expect(codec_chain_flag_carrier_encode_to_buf(&c, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof WIDE && memcmp(out, WIDE, sizeof WIDE) == 0,
           "carrier wide round trip");

    expect(forward_decode(FWD_NARROW, sizeof FWD_NARROW, 0, &f), "forward narrow decode");
    expect(f.entries.present && f.entries.value.len == 2 &&
               entry_is(&f.entries.value.data[0], 0x83, 0x11, 0) &&
               entry_is(&f.entries.value.data[1], 0x05, 0x22, 0),
           "forward narrow");
    /* The encode is not handed `wide`: the value says it, by the start of
     * the entries' law (docs/adr/0065 §6 R4a, R8). */
    expect(codec_chain_flag_forward_encode_to_buf(&f, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof FWD_NARROW && memcmp(out, FWD_NARROW, sizeof FWD_NARROW) == 0,
           "forward narrow round trip");

    expect(forward_decode(WIDE, sizeof WIDE, 1, &f), "forward wide decode");
    expect(f.entries.present && f.entries.value.len == 2 &&
               entry_is(&f.entries.value.data[0], 0x83, 0, 0x1234) &&
               entry_is(&f.entries.value.data[1], 0x05, 0, 0xABCD),
           "forward wide");
    expect(codec_chain_flag_forward_encode_to_buf(&f, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof WIDE && memcmp(out, WIDE, sizeof WIDE) == 0,
           "forward wide round trip");

    /* The same bytes under the other answer: the caller's value reached the
     * entries, and they are not read as wide. */
    expect(forward_decode(WIDE, sizeof WIDE, 0, &f), "forward flag decode");
    expect(f.entries.present && f.entries.value.len >= 1 &&
               f.entries.value.data[0].wide.kind == CODEC_CHAIN_FLAG_ENTRY_WIDE_NOT_WIDE &&
               f.entries.value.data[0].wide.arm.not_wide.short_value == 0x12,
           "forward flag ignored");

    expect(forward_decode(FWD_ABSENT, sizeof FWD_ABSENT, 1, &f), "forward absent decode");
    expect(!f.entries.present && f.entries.value.len == 0, "forward chain without its gate");
    expect(codec_chain_flag_forward_encode_to_buf(&f, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof FWD_ABSENT && memcmp(out, FWD_ABSENT, sizeof FWD_ABSENT) == 0,
           "forward absent round trip");

    /* A repeat hands its elements the same value, plain and gated. */
    expect(repeat_decode(REP_NARROW, sizeof REP_NARROW, &r), "repeat narrow decode");
    expect(r.entries_len == 2 && entry_is(&r.entries[0], 0x83, 0x11, 0) &&
               entry_is(&r.entries[1], 0x05, 0x22, 0),
           "repeat narrow");
    expect(codec_repeat_flag_carrier_encode_to_buf(&r, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof REP_NARROW && memcmp(out, REP_NARROW, sizeof REP_NARROW) == 0,
           "repeat narrow round trip");

    expect(repeat_decode(REP_WIDE, sizeof REP_WIDE, &r), "repeat wide decode");
    expect(r.entries_len == 2 && entry_is(&r.entries[0], 0x83, 0, 0x1234) &&
               entry_is(&r.entries[1], 0x05, 0, 0xABCD),
           "repeat wide");
    expect(codec_repeat_flag_carrier_encode_to_buf(&r, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof REP_WIDE && memcmp(out, REP_WIDE, sizeof REP_WIDE) == 0,
           "repeat wide round trip");

    expect(gated_decode(GATED_NARROW, sizeof GATED_NARROW, &g), "gated repeat narrow decode");
    expect(g.entries.present && g.entries.value.len == 2 &&
               entry_is(&g.entries.value.data[0], 0x83, 0x11, 0) &&
               entry_is(&g.entries.value.data[1], 0x05, 0x22, 0),
           "gated repeat narrow");
    expect(codec_repeat_flag_gated_encode_to_buf(&g, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof GATED_NARROW &&
               memcmp(out, GATED_NARROW, sizeof GATED_NARROW) == 0,
           "gated repeat narrow round trip");

    expect(gated_decode(GATED_WIDE, sizeof GATED_WIDE, &g), "gated repeat wide decode");
    expect(g.entries.present && g.entries.value.len == 2 &&
               entry_is(&g.entries.value.data[0], 0x83, 0, 0x1234) &&
               entry_is(&g.entries.value.data[1], 0x05, 0, 0xABCD),
           "gated repeat wide");
    expect(codec_repeat_flag_gated_encode_to_buf(&g, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof GATED_WIDE && memcmp(out, GATED_WIDE, sizeof GATED_WIDE) == 0,
           "gated repeat wide round trip");

    expect(gated_decode(GATED_ABSENT, sizeof GATED_ABSENT, &g), "gated repeat absent decode");
    expect(!g.entries.present && g.entries.value.len == 0, "gated repeat without its gate");
    expect(codec_repeat_flag_gated_encode_to_buf(&g, out, sizeof out, &out_len) ==
                   SCE_FORGE_CODEC_OK &&
               out_len == sizeof GATED_ABSENT &&
               memcmp(out, GATED_ABSENT, sizeof GATED_ABSENT) == 0,
           "gated repeat absent round trip");

    return failures == 0 ? 0 : 1;
}
"#,
    )
}

fn chain_flag_cpp_program() -> String {
    flag_frames_in(
        r#"#include <cstdint>
#include <cstdio>
#include <optional>
#include <variant>
#include <vector>

#include "codec_chain_flag_carrier.h"
#include "codec_chain_flag_forward.h"
#include "codec_repeat_flag_carrier.h"
#include "codec_repeat_flag_gated.h"

using Carrier = ::SCE::Generated::CodecChainFlagCarrier::CodecChainFlagCarrier;
using Forward = ::SCE::Generated::CodecChainFlagForward::CodecChainFlagForward;
using Repeat = ::SCE::Generated::CodecRepeatFlagCarrier::CodecRepeatFlagCarrier;
using Gated = ::SCE::Generated::CodecRepeatFlagGated::CodecRepeatFlagGated;
using Entry = ::SCE::Generated::CodecChainFlagEntry::CodecChainFlagEntry;
using Wide = ::SCE::Generated::CodecChainFlagEntry::CodecChainFlagEntryWideWide;
using Narrow = ::SCE::Generated::CodecChainFlagEntry::CodecChainFlagEntryWideNotWide;

namespace {
const std::vector<std::uint8_t> NARROW = {@NARROW@};
const std::vector<std::uint8_t> WIDE = {@WIDE@};
const std::vector<std::uint8_t> FWD_NARROW = {@FWD_NARROW@};
const std::vector<std::uint8_t> FWD_ABSENT = {@FWD_ABSENT@};
const std::vector<std::uint8_t> REP_NARROW = {@REP_NARROW@};
const std::vector<std::uint8_t> REP_WIDE = {@REP_WIDE@};
const std::vector<std::uint8_t> GATED_NARROW = {@GATED_NARROW@};
const std::vector<std::uint8_t> GATED_WIDE = {@GATED_WIDE@};
const std::vector<std::uint8_t> GATED_ABSENT = {@GATED_ABSENT@};

int failures = 0;

void expect(bool ok, const char* what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL %s\n", what);
        ++failures;
    }
}

// An entry holds the short value while `wide` does not hold and the long one
// while it does, as the arm of its `wide` group.
bool entry_is(const Entry& e, std::uint8_t header, std::optional<std::uint8_t> s,
              std::optional<std::uint16_t> l) {
    if (e.header() != header) {
        return false;
    }
    if (const auto* narrow = std::get_if<Narrow>(&e.wide())) {
        return s == narrow->short_value() && !l;
    }
    if (const auto* wide = std::get_if<Wide>(&e.wide())) {
        return l == wide->long_value() && !s;
    }
    return false;
}

::SCE::Forge::Decoded<Carrier> carrier(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Carrier::decode(cursor);
}

::SCE::Forge::Decoded<Forward> forward(const std::vector<std::uint8_t>& frame, std::uint8_t wide) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Forward::decode(cursor, wide);
}

::SCE::Forge::Decoded<Repeat> repeat(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Repeat::decode(cursor);
}

::SCE::Forge::Decoded<Gated> gated(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Gated::decode(cursor);
}
}  // namespace

int main() {
    const std::optional<std::uint8_t> none8;
    const std::optional<std::uint16_t> none16;

    // A printed carrier derives its flag from the start of the entries' law, so
    // its encode is handed nothing (docs/adr/0065 §6 R8).
    auto c = carrier(NARROW);
    expect(c.has_value(), "carrier narrow decode");
    if (c) {
        const auto entries = c->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, 0x11, none16) &&
                   entry_is(entries[1], 0x05, 0x22, none16) && !entries.start(),
               "carrier narrow");
        expect(c->encode_to_vec() == NARROW, "carrier narrow round trip");
    }

    c = carrier(WIDE);
    expect(c.has_value(), "carrier wide decode");
    if (c) {
        const auto entries = c->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, none8, 0x1234) &&
                   entry_is(entries[1], 0x05, none8, 0xABCD) && entries.start(),
               "carrier wide");
        expect(c->encode_to_vec() == WIDE, "carrier wide round trip");
    }

    auto f = forward(FWD_NARROW, 0);
    expect(f.has_value() && f->entries().has_value(), "forward narrow decode");
    if (f && f->entries()) {
        const auto entries = *f->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, 0x11, none16) &&
                   entry_is(entries[1], 0x05, 0x22, none16),
               "forward narrow");
        expect(::SCE::Generated::CodecChainFlagForward::input_wide(*f) == std::optional<std::uint8_t>(0),
               "forward narrow says its input clear");
        expect(f->encode_to_vec() == FWD_NARROW, "forward narrow round trip");
    }

    f = forward(WIDE, 1);
    expect(f.has_value() && f->entries().has_value(), "forward wide decode");
    if (f && f->entries()) {
        const auto entries = *f->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, none8, 0x1234) &&
                   entry_is(entries[1], 0x05, none8, 0xABCD),
               "forward wide");
        expect(::SCE::Generated::CodecChainFlagForward::input_wide(*f) == std::optional<std::uint8_t>(1),
               "forward wide says its input set");
        expect(f->encode_to_vec() == WIDE, "forward wide round trip");
    }

    // The same bytes under the other answer: the caller's value reached the
    // entries, and they are not read as wide.
    f = forward(WIDE, 0);
    expect(f.has_value() && f->entries().has_value() && !f->entries()->empty(), "forward flag decode");
    if (f && f->entries() && !f->entries()->empty()) {
        const auto* narrow = std::get_if<Narrow>(&(*f->entries())[0].wide());
        expect(narrow != nullptr && narrow->short_value() == 0x12, "forward flag ignored");
    }

    f = forward(FWD_ABSENT, 1);
    expect(f.has_value() && !f->entries().has_value(), "forward chain without its gate");
    if (f) {
        expect(!::SCE::Generated::CodecChainFlagForward::input_wide(*f).has_value(),
               "forward without its chain says nothing of its input");
        expect(f->encode_to_vec() == FWD_ABSENT, "forward absent round trip");
    }

    // A repeat hands its elements the same value, plain and gated.
    auto r = repeat(REP_NARROW);
    expect(r.has_value(), "repeat narrow decode");
    if (r) {
        const auto entries = r->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, 0x11, none16) &&
                   entry_is(entries[1], 0x05, 0x22, none16),
               "repeat narrow");
        expect(r->encode_to_vec() == REP_NARROW, "repeat narrow round trip");
    }

    r = repeat(REP_WIDE);
    expect(r.has_value(), "repeat wide decode");
    if (r) {
        const auto entries = r->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, none8, 0x1234) &&
                   entry_is(entries[1], 0x05, none8, 0xABCD),
               "repeat wide");
        expect(r->encode_to_vec() == REP_WIDE, "repeat wide round trip");
    }

    auto g = gated(GATED_NARROW);
    expect(g.has_value() && g->entries().has_value(), "gated repeat narrow decode");
    if (g && g->entries()) {
        const auto entries = *g->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, 0x11, none16) &&
                   entry_is(entries[1], 0x05, 0x22, none16),
               "gated repeat narrow");
        expect(g->encode_to_vec() == GATED_NARROW, "gated repeat narrow round trip");
    }

    g = gated(GATED_WIDE);
    expect(g.has_value() && g->entries().has_value(), "gated repeat wide decode");
    if (g && g->entries()) {
        const auto entries = *g->entries();
        expect(entries.size() == 2 && entry_is(entries[0], 0x83, none8, 0x1234) &&
                   entry_is(entries[1], 0x05, none8, 0xABCD),
               "gated repeat wide");
        expect(g->encode_to_vec() == GATED_WIDE, "gated repeat wide round trip");
    }

    g = gated(GATED_ABSENT);
    expect(g.has_value() && !g->entries().has_value(), "gated repeat without its gate");
    if (g) {
        expect(g->encode_to_vec() == GATED_ABSENT, "gated repeat absent round trip");
    }
    return failures == 0 ? 0 : 1;
}
"#,
    )
}

/// What a chain or a repeat does with an entry codec that takes a flag, on the
/// backends that can be run from here: every entry is handed the value its
/// import binds — the parent's carrier flag, or the flag the parent was itself
/// given, on a plain chain, a gated one, and a plain and a gated repeat — and
/// encode hands the entries the same. One that called the entry with too few
/// arguments is a compile error in four of them and a `TypeError` in Python,
/// which is what this replaces; one that handed the entries a CONSTANT would
/// pass the compile gate and fail here, as the same bytes decode differently
/// under the other answer.
///
/// An entry encoder printed from its plan writes by the arm of the `wide`
/// group the entry holds, and a printed parent reads the flag it hands its
/// entries off the start of the entries' law (docs/adr/0065 §6 R4a, R8), so
/// the round trips of C11 and Python hold that the arms the handed flag
/// decoded write the same layout back. Where an encode is still handed the
/// flag, the argument is held by the compile gate and the goldens.
///
/// Rust is run by `entries_are_handed_the_flag_their_import_binds_in_rust`;
/// Kotlin is held to its golden and the compile gate.
#[test]
fn entries_are_handed_the_flag_their_import_binds_on_every_runnable_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();

    if let Err(e) = run_python_program(
        &dir,
        FLAG_ENTRY_SET,
        "flag_pkg",
        chain_flag_python_program(),
    ) {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = run_go_program(
        &dir,
        FLAG_ENTRY_SET,
        "chain_flag_exec",
        chain_flag_go_program(),
    ) {
        failures.push(format!("Go:\n{e}"));
    }
    let native = [
        (
            "Cpp",
            NativeMarkerBackend {
                tool: "g++",
                language: sce_build::generator::Language::Cpp,
                runtime_includes: &["../backends/cpp/forge-runtime/include"],
                header_extensions: &["h", "hpp"],
                standard: "c++17",
                source_name: "marker_exec.cpp",
                set: FLAG_ENTRY_SET,
                program: chain_flag_cpp_program,
            },
        ),
        (
            "C11",
            NativeMarkerBackend {
                tool: "gcc",
                language: sce_build::generator::Language::C11,
                runtime_includes: &[
                    "../backends/c/forge-runtime/include",
                    "../backends/c/runtime/include",
                ],
                header_extensions: &["h"],
                standard: "c11",
                source_name: "marker_exec.c",
                set: FLAG_ENTRY_SET,
                program: chain_flag_c_program,
            },
        ),
    ];
    for (label, backend) in &native {
        if let Err(e) = run_marker_native(&dir, backend) {
            failures.push(format!("{label}:\n{e}"));
        }
    }
    assert!(
        failures.is_empty(),
        "a chain or a repeat must hand each entry the flag its import binds on every backend that runs. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

/// The Rust half of the test above: the same frames and the same answers,
/// run as `cargo test` over the generated crate.
#[test]
fn entries_are_handed_the_flag_their_import_binds_in_rust() {
    const HARNESS: &str = r#"// Injected by entries_are_handed_the_flag_their_import_binds_in_rust.
#[cfg(test)]
mod tests {
    use crate::codec_chain_flag_carrier::CodecChainFlagCarrier;
    use crate::codec_chain_flag_forward::{CodecChainFlagForward, CodecChainFlagForwardWire};
    use crate::codec_repeat_flag_carrier::CodecRepeatFlagCarrier;
    use crate::codec_repeat_flag_gated::CodecRepeatFlagGated;
    use ::sce_forge_runtime::codec::SceCursor;

    const NARROW: [u8; 5] = [@NARROW@];
    const WIDE: [u8; 7] = [@WIDE@];
    const FWD_NARROW: [u8; 5] = [@FWD_NARROW@];
    const FWD_ABSENT: [u8; 1] = [@FWD_ABSENT@];
    const REP_NARROW: [u8; 6] = [@REP_NARROW@];
    const REP_WIDE: [u8; 8] = [@REP_WIDE@];
    const GATED_NARROW: [u8; 6] = [@GATED_NARROW@];
    const GATED_WIDE: [u8; 8] = [@GATED_WIDE@];
    const GATED_ABSENT: [u8; 1] = [@GATED_ABSENT@];

    fn carrier(frame: &[u8]) -> CodecChainFlagCarrier<'_> {
        CodecChainFlagCarrier::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    fn forward(frame: &[u8], wide: u8) -> CodecChainFlagForward<'_> {
        CodecChainFlagForward::decode(&mut SceCursor::new(frame), wide).expect("decode")
    }

    type Shape = (u8, Option<u8>, Option<u16>);

    /// The value an entry holds, as the short value or the long one: the two
    /// sides of the one sum `wide` decides (docs/adr/0065 section 6, R4b).
    fn layout(e: &crate::codec_chain_flag_entry::CodecChainFlagEntry) -> (Option<u8>, Option<u16>) {
        use crate::codec_chain_flag_entry::CodecChainFlagEntryWide as Wide;
        match e.wide {
            Wide::Wide { long_value } => (None, Some(long_value)),
            Wide::NotWide { short_value } => (Some(short_value), None),
        }
    }

    fn shapes(entries: &[crate::codec_chain_flag_entry::CodecChainFlagEntry]) -> Vec<Shape> {
        entries
            .iter()
            .map(|e| {
                let (short, long) = layout(e);
                (e.header, short, long)
            })
            .collect()
    }

    const NARROW_ENTRIES: [Shape; 2] = [(0x83, Some(0x11), None), (0x05, Some(0x22), None)];
    const WIDE_ENTRIES: [Shape; 2] = [(0x83, None, Some(0x1234)), (0x05, None, Some(0xABCD))];

    // The list holds the flag it hands every entry as its start, and the encode
    // writes the flag from it (docs/adr/0065 section 6, R8), so no encode here
    // can refuse.
    #[test]
    fn a_clear_bit_of_the_parent_carrier_gives_every_entry_the_short_layout() {
        let v = carrier(&NARROW);
        assert_eq!(shapes(&v.entries), NARROW_ENTRIES.to_vec());
        assert!(!v.entries.start());
        assert_eq!(v.encode_to_vec(), NARROW.to_vec());
    }

    #[test]
    fn a_set_bit_of_the_parent_carrier_gives_every_entry_the_wide_layout() {
        let v = carrier(&WIDE);
        assert_eq!(shapes(&v.entries), WIDE_ENTRIES.to_vec());
        assert!(v.entries.start());
        assert_eq!(v.encode_to_vec(), WIDE.to_vec());
    }

    #[test]
    fn the_flag_a_parent_is_given_reaches_every_entry_of_a_gated_chain() {
        let v = forward(&FWD_NARROW, 0);
        assert_eq!(shapes(v.entries.as_option().expect("chain")), NARROW_ENTRIES.to_vec());
        assert_eq!(CodecChainFlagForwardWire::input_wide(&v), Some(false));
        assert_eq!(v.encode_to_vec(), FWD_NARROW.to_vec());

        let v = forward(&WIDE, 1);
        assert_eq!(shapes(v.entries.as_option().expect("chain")), WIDE_ENTRIES.to_vec());
        assert_eq!(CodecChainFlagForwardWire::input_wide(&v), Some(true));
        assert_eq!(v.encode_to_vec(), WIDE.to_vec());
    }

    #[test]
    fn the_same_bytes_decode_differently_under_the_other_answer() {
        // A chain that handed its entries a constant would read both alike.
        let wide = forward(&WIDE, 1);
        let narrow = forward(&WIDE, 0);
        let wide_first = &wide.entries.as_option().expect("chain")[0];
        let narrow_first = &narrow.entries.as_option().expect("chain")[0];
        assert_eq!(layout(wide_first), (None, Some(0x1234)));
        assert_eq!(layout(narrow_first), (Some(0x12), None));
    }

    #[test]
    fn a_gated_chain_without_its_gate_holds_no_entries() {
        let v = forward(&FWD_ABSENT, 1);
        assert!(v.entries.is_none());
        // Nothing says the input while the chain is absent.
        assert_eq!(CodecChainFlagForwardWire::input_wide(&v), None);
        assert_eq!(v.encode_to_vec(), FWD_ABSENT.to_vec());
    }

    fn repeat(frame: &[u8]) -> CodecRepeatFlagCarrier<'_> {
        CodecRepeatFlagCarrier::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    fn gated(frame: &[u8]) -> CodecRepeatFlagGated<'_> {
        CodecRepeatFlagGated::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    #[test]
    fn a_repeat_hands_every_element_the_flag_of_the_parent_carrier() {
        let v = repeat(&REP_NARROW);
        assert_eq!(shapes(&v.entries), NARROW_ENTRIES.to_vec());
        assert_eq!(v.encode_to_vec(), REP_NARROW.to_vec());

        let v = repeat(&REP_WIDE);
        assert_eq!(shapes(&v.entries), WIDE_ENTRIES.to_vec());
        assert_eq!(v.encode_to_vec(), REP_WIDE.to_vec());
    }

    #[test]
    fn an_empty_repeat_keeps_the_flag_it_hands_no_element() {
        // W set and no element: the frame states the flag before the list, and
        // the list's start holds it, so the value writes it back.
        let frame = [0x01u8, 0x00];
        let v = repeat(&frame);
        assert!(v.entries.is_empty());
        assert!(v.entries.start());
        assert_eq!(v.encode_to_vec(), frame.to_vec());
    }

    #[test]
    fn a_gated_repeat_hands_every_element_the_flag_of_the_parent_carrier() {
        let v = gated(&GATED_NARROW);
        assert_eq!(shapes(v.entries.as_option().expect("list")), NARROW_ENTRIES.to_vec());
        assert_eq!(v.encode_to_vec(), GATED_NARROW.to_vec());

        let v = gated(&GATED_WIDE);
        assert_eq!(shapes(v.entries.as_option().expect("list")), WIDE_ENTRIES.to_vec());
        assert_eq!(v.encode_to_vec(), GATED_WIDE.to_vec());
    }

    #[test]
    fn a_gated_repeat_without_its_gate_holds_no_elements() {
        // The flag is the value's while the list is absent.
        let v = gated(&GATED_ABSENT);
        assert!(v.entries.is_none());
        assert_eq!(v.encode_to_vec(), GATED_ABSENT.to_vec());
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        FLAG_ENTRY_SET,
        &[("chain_flag_behaviour.rs", &flag_frames_in(HARNESS))],
        "chain_flag_behaviour",
    )
    .expect("a chain or a repeat must hand each entry the flag its import binds");
}

// ── A chain that tells its entries what came before them: what the code DOES ─
//
// The entry (`codec_chain_prev_entry`) is a header byte — `ext_id` in bits 0..3,
// Z at bit 7 on all but the last — then one byte when `after_marker` is 0 or two
// bytes big endian when it is 1, then one more byte, `tag`, when `tagged`. The
// marker is an entry whose identifier is 4. `after_marker` is the chain's: 1 for
// an entry whose immediately preceding entry is the marker. `tagged` is bound at
// the import to `head.T`, bit 0 of the byte before the chain.

/// The marker, then an entry after it: the second entry is wide.
const PREV_AFTER_MARKER: &[u8] = &[0x00, 0x84, 0x11, 0x03, 0x12, 0x34];

/// No marker: the second entry is as short as the first.
const PREV_NO_MARKER: &[u8] = &[0x00, 0x83, 0x11, 0x03, 0x22];

/// The marker, a wide entry, then one more: only the entry right after the
/// marker is wide, the third is short. A walk that asked "was there a marker
/// before" instead of "is the one before a marker" reads the third as wide.
const PREV_ADJACENT: &[u8] = &[0x00, 0x84, 0x11, 0x83, 0x12, 0x34, 0x03, 0x77];

/// T set: every entry carries a tag, and the input bound at the import and the
/// one the chain supplies reach the entry in its declared order.
const PREV_TAGGED: &[u8] = &[0x01, 0x84, 0x11, 0xA1, 0x03, 0x12, 0x34, 0xA2];

/// A chain of the marker alone: the first entry has no entry before it.
const PREV_ONLY: &[u8] = &[0x00, 0x04, 0x11];

/// The gated parent, E set (bit 1), the marker with its Z set and then a wide entry.
const PREV_GATED_AFTER: &[u8] = &[0x02, 0x84, 0x11, 0x03, 0x12, 0x34];

/// The marker in the middle of the chain, with Z set because it is not the last,
/// then a wide entry: the identifier without Z is still 4.
const PREV_GATED_MIDDLE: &[u8] = &[0x02, 0x83, 0x11, 0x84, 0x22, 0x03, 0x12, 0x34];

/// The gated parent with T and E both set.
const PREV_GATED_TAGGED: &[u8] = &[0x03, 0x84, 0x11, 0xA1, 0x03, 0x12, 0x34, 0xA2];

/// E clear: no chain on the wire.
const PREV_GATED_ABSENT: &[u8] = &[0x00];

/// `program` with each `@NAME@` of the frames above replaced by its bytes.
fn prev_frames_in(program: &str) -> String {
    program
        .replace("@P_AFTER@", &flag_hex(PREV_AFTER_MARKER))
        .replace("@P_NONE@", &flag_hex(PREV_NO_MARKER))
        .replace("@P_ADJ@", &flag_hex(PREV_ADJACENT))
        .replace("@P_TAGGED@", &flag_hex(PREV_TAGGED))
        .replace("@P_ONLY@", &flag_hex(PREV_ONLY))
        .replace("@G_AFTER@", &flag_hex(PREV_GATED_AFTER))
        .replace("@G_MIDDLE@", &flag_hex(PREV_GATED_MIDDLE))
        .replace("@G_TAGGED@", &flag_hex(PREV_GATED_TAGGED))
        .replace("@G_ABSENT@", &flag_hex(PREV_GATED_ABSENT))
}

fn chain_prev_python_program() -> String {
    prev_frames_in(
        r#"from prev_pkg.codec_chain_prev_carrier import CodecChainPrevCarrier
from prev_pkg.codec_chain_prev_gated import CodecChainPrevGated
from prev_pkg.codec_chain_prev_tail import CodecChainPrevTail
from prev_pkg.codec_chain_prev_tail_gated import CodecChainPrevTailGated
from prev_pkg.codec_chain_prev_entry import (
    CodecChainPrevEntryAfterMarkerAfterMarker as AfterMarker,
    CodecChainPrevEntryAfterMarkerNotAfterMarker as NotAfterMarker,
)
from sce_forge_runtime.codec import SceCursor

AFTER = bytes([@P_AFTER@])
NONE = bytes([@P_NONE@])
ADJ = bytes([@P_ADJ@])
TAGGED = bytes([@P_TAGGED@])
ONLY = bytes([@P_ONLY@])
G_AFTER = bytes([@G_AFTER@])
G_MIDDLE = bytes([@G_MIDDLE@])
G_TAGGED = bytes([@G_TAGGED@])
G_ABSENT = bytes([@G_ABSENT@])

def shape(e):
    # The short value or the long one, the two arms of the one sum
    # `after_marker` decides (docs/adr/0065 section 6, R4b), and the tag.
    arm = e.after_marker
    if isinstance(arm, AfterMarker):
        return (e.header, None, arm.long_value, e.tag)
    assert isinstance(arm, NotAfterMarker), type(arm).__name__
    return (e.header, arm.short_value, None, e.tag)

def entries_of(codec, frame, label):
    # A refused frame raises the CodecError that names why (docs/adr/0099,
    # amendment of 2026-11-16).
    return codec.decode(SceCursor(frame))

def check(codec, frame, expected, label):
    v = entries_of(codec, frame, label)
    assert [shape(e) for e in v.entries] == expected, label
    assert v.encode_to_bytes() == frame, label + " round trip"

check(CodecChainPrevCarrier, AFTER,
      [(0x84, 0x11, None, None), (0x03, None, 0x1234, None)], "after the marker")
check(CodecChainPrevCarrier, NONE,
      [(0x83, 0x11, None, None), (0x03, 0x22, None, None)], "no marker")
check(CodecChainPrevCarrier, ADJ,
      [(0x84, 0x11, None, None), (0x83, None, 0x1234, None), (0x03, 0x77, None, None)],
      "only the entry right after the marker")
check(CodecChainPrevCarrier, TAGGED,
      [(0x84, 0x11, None, 0xA1), (0x03, None, 0x1234, 0xA2)], "tagged")
check(CodecChainPrevCarrier, ONLY,
      [(0x04, 0x11, None, None)], "the marker alone")

check(CodecChainPrevGated, G_AFTER,
      [(0x84, 0x11, None, None), (0x03, None, 0x1234, None)], "gated after the marker")
check(CodecChainPrevGated, G_MIDDLE,
      [(0x83, 0x11, None, None), (0x84, 0x22, None, None), (0x03, None, 0x1234, None)],
      "gated marker with Z set")
check(CodecChainPrevGated, G_TAGGED,
      [(0x84, 0x11, None, 0xA1), (0x03, None, 0x1234, 0xA2)], "gated tagged")
v = entries_of(CodecChainPrevGated, G_ABSENT, "gated absent")
assert v.entries is None, "gated chain without its gate"
assert v.encode_to_bytes() == G_ABSENT, "gated absent round trip"

# A chain that ends with the frame is told the same, with no flag to end on.
check(CodecChainPrevTail, AFTER,
      [(0x84, 0x11, None, None), (0x03, None, 0x1234, None)], "tail after the marker")
check(CodecChainPrevTail, ADJ,
      [(0x84, 0x11, None, None), (0x83, None, 0x1234, None), (0x03, 0x77, None, None)],
      "tail only the entry right after the marker")
check(CodecChainPrevTail, TAGGED,
      [(0x84, 0x11, None, 0xA1), (0x03, None, 0x1234, 0xA2)], "tail tagged")
check(CodecChainPrevTailGated, G_AFTER,
      [(0x84, 0x11, None, None), (0x03, None, 0x1234, None)], "tail gated after the marker")
check(CodecChainPrevTailGated, G_MIDDLE,
      [(0x83, 0x11, None, None), (0x84, 0x22, None, None), (0x03, None, 0x1234, None)],
      "tail gated marker with Z set")
v = entries_of(CodecChainPrevTailGated, G_ABSENT, "tail gated absent")
assert v.entries is None, "tail gated chain without its gate"
assert v.encode_to_bytes() == G_ABSENT, "tail gated absent round trip"
"#,
    )
}

fn chain_prev_go_program() -> String {
    prev_frames_in(&format!(
        r#"package chain_prev_exec

import (
	"bytes"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/codec"
	"github.com/newmassrael/sce-forge-runtime/optional"
	carrier "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_prev_carrier"
	gated "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_prev_gated"
	entrypkg "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_prev_entry"
	tail "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_prev_tail"
	tailgated "{GOLDEN_GO_MODULE_PREFIX}/codec_chain_prev_tail_gated"
)

var (
	after       = []byte{{@P_AFTER@}}
	none        = []byte{{@P_NONE@}}
	adj         = []byte{{@P_ADJ@}}
	tagged      = []byte{{@P_TAGGED@}}
	only        = []byte{{@P_ONLY@}}
	gAfter      = []byte{{@G_AFTER@}}
	gMiddle     = []byte{{@G_MIDDLE@}}
	gTagged     = []byte{{@G_TAGGED@}}
	gAbsent     = []byte{{@G_ABSENT@}}
)

// u8 reads an optional value as -1 when it is absent.
func u8(p optional.Of[uint8]) int {{
	if v, ok := p.Get(); ok {{
		return int(v)
	}}
	return -1
}}

type entry struct {{
	header uint8
	short  int
	long   int
	tag    int
}}

// entryOf reads an entry through its methods: the header, the value the arm
// of its after-marker group holds, -1 for the one the arm does not hold (the
// entry's value says after_marker by that arm, docs/adr/0065 §6 R4a), and
// its tag.
func entryOf(e *entrypkg.CodecChainPrevEntry) entry {{
	switch a := e.AfterMarker().(type) {{
	case entrypkg.CodecChainPrevEntryAfterMarkerAfterMarker:
		return entry{{e.Header(), -1, int(a.LongValue()), u8(e.Tag())}}
	case entrypkg.CodecChainPrevEntryAfterMarkerNotAfterMarker:
		return entry{{e.Header(), int(a.ShortValue()), -1, u8(e.Tag())}}
	}}
	return entry{{e.Header(), -1, -1, u8(e.Tag())}}
}}

func shapes(list []entrypkg.CodecChainPrevEntry) []entry {{
	var out []entry
	for i := range list {{
		out = append(out, entryOf(&list[i]))
	}}
	return out
}}

func same(a, b []entry) bool {{
	if len(a) != len(b) {{
		return false
	}}
	for i := range a {{
		if a[i] != b[i] {{
			return false
		}}
	}}
	return true
}}

// mustEncode answers the bytes of an encode that refuses a chain past its
// depth (docs/adr/0077 §3), failing the test where it refuses one of these.
func mustEncode(t *testing.T) func([]byte, error) []byte {{
	return func(b []byte, err error) []byte {{
		t.Helper()
		if err != nil {{
			t.Fatalf("encode refused a value within its bounds: %v", err)
		}}
		return b
	}}
}}

func checkCarrier(t *testing.T, frame []byte, expected []entry, label string) {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := carrier.DecodeCodecChainPrevCarrier(&cursor)
	if err != nil {{
		t.Fatalf("%s decode: %v", label, err)
	}}
	if !same(shapes(v.Entries), expected) {{
		t.Errorf("%s: %v", label, shapes(v.Entries))
	}}
	if !bytes.Equal(mustEncode(t)(v.EncodeToBytes()), frame) {{
		t.Errorf("%s round trip", label)
	}}
}}

func checkGated(t *testing.T, frame []byte, expected []entry, label string) {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := gated.DecodeCodecChainPrevGated(&cursor)
	if err != nil {{
		t.Fatalf("%s decode: %v", label, err)
	}}
	entries, _ := v.Entries.Get()
	if !same(shapes(entries), expected) {{
		t.Errorf("%s: %v", label, shapes(entries))
	}}
	if !bytes.Equal(mustEncode(t)(v.EncodeToBytes()), frame) {{
		t.Errorf("%s round trip", label)
	}}
}}

func checkTail(t *testing.T, frame []byte, expected []entry, label string) {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := tail.DecodeCodecChainPrevTail(&cursor)
	if err != nil {{
		t.Fatalf("%s decode: %v", label, err)
	}}
	if !same(shapes(v.Entries), expected) {{
		t.Errorf("%s: %v", label, shapes(v.Entries))
	}}
	if !bytes.Equal(mustEncode(t)(v.EncodeToBytes()), frame) {{
		t.Errorf("%s round trip", label)
	}}
}}

func checkTailGated(t *testing.T, frame []byte, expected []entry, label string) {{
	t.Helper()
	cursor := codec.NewSceCursor(frame)
	v, err := tailgated.DecodeCodecChainPrevTailGated(&cursor)
	if err != nil {{
		t.Fatalf("%s decode: %v", label, err)
	}}
	entries, _ := v.Entries.Get()
	if expected == nil {{
		if v.Entries.IsPresent() {{
			t.Errorf("%s: a chain without its gate holds %v", label, shapes(entries))
		}}
	}} else if !same(shapes(entries), expected) {{
		t.Errorf("%s: %v", label, shapes(entries))
	}}
	if !bytes.Equal(mustEncode(t)(v.EncodeToBytes()), frame) {{
		t.Errorf("%s round trip", label)
	}}
}}

func TestAChainTellsItsEntriesWhatCameBeforeThem(t *testing.T) {{
	checkCarrier(t, after, []entry{{{{0x84, 0x11, -1, -1}}, {{0x03, -1, 0x1234, -1}}}}, "after the marker")
	checkCarrier(t, none, []entry{{{{0x83, 0x11, -1, -1}}, {{0x03, 0x22, -1, -1}}}}, "no marker")
	checkCarrier(t, adj, []entry{{{{0x84, 0x11, -1, -1}}, {{0x83, -1, 0x1234, -1}}, {{0x03, 0x77, -1, -1}}}},
		"only the entry right after the marker")
	checkCarrier(t, tagged, []entry{{{{0x84, 0x11, -1, 0xA1}}, {{0x03, -1, 0x1234, 0xA2}}}}, "tagged")
	checkCarrier(t, only, []entry{{{{0x04, 0x11, -1, -1}}}}, "the marker alone")

	checkGated(t, gAfter, []entry{{{{0x84, 0x11, -1, -1}}, {{0x03, -1, 0x1234, -1}}}}, "gated after the marker")
	checkGated(t, gMiddle, []entry{{{{0x83, 0x11, -1, -1}}, {{0x84, 0x22, -1, -1}}, {{0x03, -1, 0x1234, -1}}}},
		"gated marker with Z set")
	checkGated(t, gTagged, []entry{{{{0x84, 0x11, -1, 0xA1}}, {{0x03, -1, 0x1234, 0xA2}}}}, "gated tagged")

	cursor := codec.NewSceCursor(gAbsent)
	v, err := gated.DecodeCodecChainPrevGated(&cursor)
	if err != nil {{
		t.Fatalf("gated absent decode: %v", err)
	}}
	if v.Entries.IsPresent() {{
		t.Errorf("gated chain without its gate: %v", v.Entries)
	}}
	if !bytes.Equal(mustEncode(t)(v.EncodeToBytes()), gAbsent) {{
		t.Errorf("gated absent round trip")
	}}

	// A chain that ends with the frame is told the same, with no flag to end on.
	checkTail(t, after, []entry{{{{0x84, 0x11, -1, -1}}, {{0x03, -1, 0x1234, -1}}}}, "tail after the marker")
	checkTail(t, adj, []entry{{{{0x84, 0x11, -1, -1}}, {{0x83, -1, 0x1234, -1}}, {{0x03, 0x77, -1, -1}}}},
		"tail only the entry right after the marker")
	checkTail(t, tagged, []entry{{{{0x84, 0x11, -1, 0xA1}}, {{0x03, -1, 0x1234, 0xA2}}}}, "tail tagged")
	checkTailGated(t, gAfter, []entry{{{{0x84, 0x11, -1, -1}}, {{0x03, -1, 0x1234, -1}}}}, "tail gated after the marker")
	checkTailGated(t, gMiddle, []entry{{{{0x83, 0x11, -1, -1}}, {{0x84, 0x22, -1, -1}}, {{0x03, -1, 0x1234, -1}}}},
		"tail gated marker with Z set")
	checkTailGated(t, gAbsent, nil, "tail gated absent")
}}
"#
    ))
}

fn chain_prev_c_program() -> String {
    prev_frames_in(
        r#"#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "codec_chain_prev_carrier.h"
#include "codec_chain_prev_gated.h"
#include "codec_chain_prev_tail.h"
#include "codec_chain_prev_tail_gated.h"

static const uint8_t AFTER[] = {@P_AFTER@};
static const uint8_t NONE[] = {@P_NONE@};
static const uint8_t ADJ[] = {@P_ADJ@};
static const uint8_t TAGGED[] = {@P_TAGGED@};
static const uint8_t ONLY[] = {@P_ONLY@};
static const uint8_t G_AFTER[] = {@G_AFTER@};
static const uint8_t G_MIDDLE[] = {@G_MIDDLE@};
static const uint8_t G_TAGGED[] = {@G_TAGGED@};
static const uint8_t G_ABSENT[] = {@G_ABSENT@};

static int failures = 0;

static void expect(int ok, const char *what) {
    if (!ok) {
        fprintf(stderr, "FAIL %s\n", what);
        ++failures;
    }
}

/* A field gated by `sce:present-if` alone is the optional value of its element
 * (`present`, `value`). A zero expected stands for an absent one: no entry of
 * these fixtures carries the value zero. */
static int held(bool present, unsigned long long value, unsigned long long want) {
    return want == 0 ? !present : present && value == want;
}

/* The short value or the long one, the two arms of the `after_marker` group
 * (docs/adr/0065 §6 R4): the group's `kind` names the arm, and the arm holds
 * its member. A zero expected stands for the value the other arm holds. */
static int arm_is(const codec_chain_prev_entry_t *e, uint8_t s, uint16_t l) {
    if (e->after_marker.kind == CODEC_CHAIN_PREV_ENTRY_AFTER_MARKER_NOT_AFTER_MARKER) {
        return l == 0 && s != 0 && e->after_marker.arm.not_after_marker.short_value == s;
    }
    if (e->after_marker.kind == CODEC_CHAIN_PREV_ENTRY_AFTER_MARKER_AFTER_MARKER) {
        return s == 0 && l != 0 && e->after_marker.arm.after_marker.long_value == l;
    }
    return 0;
}

static int entry_is(const codec_chain_prev_entry_t *e, uint8_t header, uint8_t s, uint16_t l,
                    uint8_t tag) {
    return e->header == header && arm_is(e, s, l) && held(e->tag.present, e->tag.value, tag);
}

static int carrier_decode(const uint8_t *bytes, size_t len, codec_chain_prev_carrier_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_chain_prev_carrier_decode(&cursor, v) == SCE_FORGE_CODEC_OK;
}

static int gated_decode(const uint8_t *bytes, size_t len, codec_chain_prev_gated_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_chain_prev_gated_decode(&cursor, v) == SCE_FORGE_CODEC_OK;
}

static int carrier_round_trips(const codec_chain_prev_carrier_t *v, const uint8_t *frame,
                               size_t len) {
    uint8_t out[64];
    size_t out_len = 0;
    return codec_chain_prev_carrier_encode_to_buf(v, out, sizeof out, &out_len) ==
               SCE_FORGE_CODEC_OK &&
           out_len == len && memcmp(out, frame, len) == 0;
}

static int gated_round_trips(const codec_chain_prev_gated_t *v, const uint8_t *frame,
                             size_t len) {
    uint8_t out[64];
    size_t out_len = 0;
    return codec_chain_prev_gated_encode_to_buf(v, out, sizeof out, &out_len) ==
               SCE_FORGE_CODEC_OK &&
           out_len == len && memcmp(out, frame, len) == 0;
}

static int tail_decode(const uint8_t *bytes, size_t len, codec_chain_prev_tail_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_chain_prev_tail_decode(&cursor, v) == SCE_FORGE_CODEC_OK;
}

static int tail_round_trips(const codec_chain_prev_tail_t *v, const uint8_t *frame, size_t len) {
    uint8_t out[64];
    size_t out_len = 0;
    return codec_chain_prev_tail_encode_to_buf(v, out, sizeof out, &out_len) ==
               SCE_FORGE_CODEC_OK &&
           out_len == len && memcmp(out, frame, len) == 0;
}

static int tail_gated_decode(const uint8_t *bytes, size_t len, codec_chain_prev_tail_gated_t *v) {
    memset(v, 0, sizeof *v);
    sce_forge_cursor_t cursor = sce_forge_cursor_init(bytes, len);
    return codec_chain_prev_tail_gated_decode(&cursor, v) == SCE_FORGE_CODEC_OK;
}

static int tail_gated_round_trips(const codec_chain_prev_tail_gated_t *v, const uint8_t *frame,
                                  size_t len) {
    uint8_t out[64];
    size_t out_len = 0;
    return codec_chain_prev_tail_gated_encode_to_buf(v, out, sizeof out, &out_len) ==
               SCE_FORGE_CODEC_OK &&
           out_len == len && memcmp(out, frame, len) == 0;
}

int main(void) {
    codec_chain_prev_carrier_t c;
    codec_chain_prev_gated_t g;
    codec_chain_prev_tail_t t;
    codec_chain_prev_tail_gated_t tg;

    expect(carrier_decode(AFTER, sizeof AFTER, &c), "after the marker decode");
    expect(c.entries_len == 2 && entry_is(&c.entries[0], 0x84, 0x11, 0, 0) &&
               entry_is(&c.entries[1], 0x03, 0, 0x1234, 0),
           "after the marker");
    expect(carrier_round_trips(&c, AFTER, sizeof AFTER), "after the marker round trip");

    expect(carrier_decode(NONE, sizeof NONE, &c), "no marker decode");
    expect(c.entries_len == 2 && entry_is(&c.entries[0], 0x83, 0x11, 0, 0) &&
               entry_is(&c.entries[1], 0x03, 0x22, 0, 0),
           "no marker");
    expect(carrier_round_trips(&c, NONE, sizeof NONE), "no marker round trip");

    expect(carrier_decode(ADJ, sizeof ADJ, &c), "adjacent decode");
    expect(c.entries_len == 3 && entry_is(&c.entries[0], 0x84, 0x11, 0, 0) &&
               entry_is(&c.entries[1], 0x83, 0, 0x1234, 0) &&
               entry_is(&c.entries[2], 0x03, 0x77, 0, 0),
           "only the entry right after the marker");
    expect(carrier_round_trips(&c, ADJ, sizeof ADJ), "adjacent round trip");

    expect(carrier_decode(TAGGED, sizeof TAGGED, &c), "tagged decode");
    expect(c.entries_len == 2 && entry_is(&c.entries[0], 0x84, 0x11, 0, 0xA1) &&
               entry_is(&c.entries[1], 0x03, 0, 0x1234, 0xA2),
           "tagged");
    expect(carrier_round_trips(&c, TAGGED, sizeof TAGGED), "tagged round trip");

    expect(carrier_decode(ONLY, sizeof ONLY, &c), "the marker alone decode");
    expect(c.entries_len == 1 && entry_is(&c.entries[0], 0x04, 0x11, 0, 0), "the marker alone");
    expect(carrier_round_trips(&c, ONLY, sizeof ONLY), "the marker alone round trip");

    expect(gated_decode(G_AFTER, sizeof G_AFTER, &g), "gated after the marker decode");
    expect(g.entries.present && g.entries.value.len == 2 &&
               entry_is(&g.entries.value.data[0], 0x84, 0x11, 0, 0) &&
               entry_is(&g.entries.value.data[1], 0x03, 0, 0x1234, 0),
           "gated after the marker");
    expect(gated_round_trips(&g, G_AFTER, sizeof G_AFTER), "gated after the marker round trip");

    expect(gated_decode(G_MIDDLE, sizeof G_MIDDLE, &g), "gated marker with Z set decode");
    expect(g.entries.present && g.entries.value.len == 3 &&
               entry_is(&g.entries.value.data[0], 0x83, 0x11, 0, 0) &&
               entry_is(&g.entries.value.data[1], 0x84, 0x22, 0, 0) &&
               entry_is(&g.entries.value.data[2], 0x03, 0, 0x1234, 0),
           "gated marker with Z set");
    expect(gated_round_trips(&g, G_MIDDLE, sizeof G_MIDDLE), "gated marker with Z set round trip");

    expect(gated_decode(G_TAGGED, sizeof G_TAGGED, &g), "gated tagged decode");
    expect(g.entries.present && g.entries.value.len == 2 &&
               entry_is(&g.entries.value.data[0], 0x84, 0x11, 0, 0xA1) &&
               entry_is(&g.entries.value.data[1], 0x03, 0, 0x1234, 0xA2),
           "gated tagged");
    expect(gated_round_trips(&g, G_TAGGED, sizeof G_TAGGED), "gated tagged round trip");

    expect(gated_decode(G_ABSENT, sizeof G_ABSENT, &g), "gated absent decode");
    expect(!g.entries.present && g.entries.value.len == 0, "gated chain without its gate");
    expect(gated_round_trips(&g, G_ABSENT, sizeof G_ABSENT), "gated absent round trip");

    /* A chain that ends with the frame is told the same, with no flag to end on. */
    expect(tail_decode(AFTER, sizeof AFTER, &t), "tail after the marker decode");
    expect(t.entries_len == 2 && entry_is(&t.entries[0], 0x84, 0x11, 0, 0) &&
               entry_is(&t.entries[1], 0x03, 0, 0x1234, 0),
           "tail after the marker");
    expect(tail_round_trips(&t, AFTER, sizeof AFTER), "tail after the marker round trip");

    expect(tail_decode(ADJ, sizeof ADJ, &t), "tail adjacent decode");
    expect(t.entries_len == 3 && entry_is(&t.entries[0], 0x84, 0x11, 0, 0) &&
               entry_is(&t.entries[1], 0x83, 0, 0x1234, 0) &&
               entry_is(&t.entries[2], 0x03, 0x77, 0, 0),
           "tail only the entry right after the marker");
    expect(tail_round_trips(&t, ADJ, sizeof ADJ), "tail adjacent round trip");

    expect(tail_decode(TAGGED, sizeof TAGGED, &t), "tail tagged decode");
    expect(t.entries_len == 2 && entry_is(&t.entries[0], 0x84, 0x11, 0, 0xA1) &&
               entry_is(&t.entries[1], 0x03, 0, 0x1234, 0xA2),
           "tail tagged");
    expect(tail_round_trips(&t, TAGGED, sizeof TAGGED), "tail tagged round trip");

    expect(tail_gated_decode(G_AFTER, sizeof G_AFTER, &tg), "tail gated after the marker decode");
    expect(tg.entries.present && tg.entries.value.len == 2 &&
               entry_is(&tg.entries.value.data[0], 0x84, 0x11, 0, 0) &&
               entry_is(&tg.entries.value.data[1], 0x03, 0, 0x1234, 0),
           "tail gated after the marker");
    expect(tail_gated_round_trips(&tg, G_AFTER, sizeof G_AFTER),
           "tail gated after the marker round trip");

    expect(tail_gated_decode(G_MIDDLE, sizeof G_MIDDLE, &tg), "tail gated marker with Z set decode");
    expect(tg.entries.present && tg.entries.value.len == 3 &&
               entry_is(&tg.entries.value.data[0], 0x83, 0x11, 0, 0) &&
               entry_is(&tg.entries.value.data[1], 0x84, 0x22, 0, 0) &&
               entry_is(&tg.entries.value.data[2], 0x03, 0, 0x1234, 0),
           "tail gated marker with Z set");
    expect(tail_gated_round_trips(&tg, G_MIDDLE, sizeof G_MIDDLE),
           "tail gated marker with Z set round trip");

    expect(tail_gated_decode(G_ABSENT, sizeof G_ABSENT, &tg), "tail gated absent decode");
    expect(!tg.entries.present && tg.entries.value.len == 0, "tail gated chain without its gate");
    expect(tail_gated_round_trips(&tg, G_ABSENT, sizeof G_ABSENT),
           "tail gated absent round trip");

    return failures == 0 ? 0 : 1;
}
"#,
    )
}

fn chain_prev_cpp_program() -> String {
    prev_frames_in(
        r#"#include <cstdint>
#include <cstdio>
#include <optional>
#include <variant>
#include <vector>

#include "codec_chain_prev_carrier.h"
#include "codec_chain_prev_gated.h"
#include "codec_chain_prev_tail.h"
#include "codec_chain_prev_tail_gated.h"

using Carrier = ::SCE::Generated::CodecChainPrevCarrier::CodecChainPrevCarrier;
using Gated = ::SCE::Generated::CodecChainPrevGated::CodecChainPrevGated;
using Tail = ::SCE::Generated::CodecChainPrevTail::CodecChainPrevTail;
using TailGated = ::SCE::Generated::CodecChainPrevTailGated::CodecChainPrevTailGated;
using Entry = ::SCE::Generated::CodecChainPrevEntry::CodecChainPrevEntry;

namespace {
const std::vector<std::uint8_t> AFTER = {@P_AFTER@};
const std::vector<std::uint8_t> NONE = {@P_NONE@};
const std::vector<std::uint8_t> ADJ = {@P_ADJ@};
const std::vector<std::uint8_t> TAGGED = {@P_TAGGED@};
const std::vector<std::uint8_t> ONLY = {@P_ONLY@};
const std::vector<std::uint8_t> G_AFTER = {@G_AFTER@};
const std::vector<std::uint8_t> G_MIDDLE = {@G_MIDDLE@};
const std::vector<std::uint8_t> G_TAGGED = {@G_TAGGED@};
const std::vector<std::uint8_t> G_ABSENT = {@G_ABSENT@};

int failures = 0;

void expect(bool ok, const char* what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL %s\n", what);
        ++failures;
    }
}

using Bytes = std::optional<std::uint8_t>;
using Wide = std::optional<std::uint16_t>;
using After = ::SCE::Generated::CodecChainPrevEntry::CodecChainPrevEntryAfterMarkerAfterMarker;
using NotAfter = ::SCE::Generated::CodecChainPrevEntry::CodecChainPrevEntryAfterMarkerNotAfterMarker;

// An entry holds the short value while `after_marker` does not hold and the
// long one while it does, as the arm of its `after_marker` group.
bool entry_is(const Entry& e, std::uint8_t header, Bytes s, Wide l, Bytes tag) {
    if (e.header() != header || e.tag() != tag) {
        return false;
    }
    if (const auto* before = std::get_if<NotAfter>(&e.after_marker())) {
        return s == before->short_value() && !l;
    }
    if (const auto* after = std::get_if<After>(&e.after_marker())) {
        return l == after->long_value() && !s;
    }
    return false;
}

::SCE::Forge::Decoded<Carrier> carrier(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Carrier::decode(cursor);
}

::SCE::Forge::Decoded<Gated> gated(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Gated::decode(cursor);
}

::SCE::Forge::Decoded<Tail> tail(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return Tail::decode(cursor);
}

::SCE::Forge::Decoded<TailGated> tail_gated(const std::vector<std::uint8_t>& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return TailGated::decode(cursor);
}
}  // namespace

int main() {
    const Bytes none8;
    const Wide none16;

    auto c = carrier(AFTER);
    expect(c.has_value(), "after the marker decode");
    if (c) {
        expect(c->entries().size() == 2 && entry_is(c->entries()[0], 0x84, 0x11, none16, none8) &&
                   entry_is(c->entries()[1], 0x03, none8, 0x1234, none8),
               "after the marker");
        expect(c->encode_to_vec() == AFTER, "after the marker round trip");
    }

    c = carrier(NONE);
    expect(c.has_value(), "no marker decode");
    if (c) {
        expect(c->entries().size() == 2 && entry_is(c->entries()[0], 0x83, 0x11, none16, none8) &&
                   entry_is(c->entries()[1], 0x03, 0x22, none16, none8),
               "no marker");
        expect(c->encode_to_vec() == NONE, "no marker round trip");
    }

    c = carrier(ADJ);
    expect(c.has_value(), "adjacent decode");
    if (c) {
        expect(c->entries().size() == 3 && entry_is(c->entries()[0], 0x84, 0x11, none16, none8) &&
                   entry_is(c->entries()[1], 0x83, none8, 0x1234, none8) &&
                   entry_is(c->entries()[2], 0x03, 0x77, none16, none8),
               "only the entry right after the marker");
        expect(c->encode_to_vec() == ADJ, "adjacent round trip");
    }

    c = carrier(TAGGED);
    expect(c.has_value(), "tagged decode");
    if (c) {
        expect(c->entries().size() == 2 && entry_is(c->entries()[0], 0x84, 0x11, none16, 0xA1) &&
                   entry_is(c->entries()[1], 0x03, none8, 0x1234, 0xA2),
               "tagged");
        expect(c->encode_to_vec() == TAGGED, "tagged round trip");
    }

    c = carrier(ONLY);
    expect(c.has_value(), "the marker alone decode");
    if (c) {
        expect(c->entries().size() == 1 && entry_is(c->entries()[0], 0x04, 0x11, none16, none8),
               "the marker alone");
        expect(c->encode_to_vec() == ONLY, "the marker alone round trip");
    }

    auto g = gated(G_AFTER);
    expect(g.has_value() && g->entries().has_value(), "gated after the marker decode");
    if (g && g->entries()) {
        const auto list = *g->entries();
        expect(list.size() == 2 && entry_is(list[0], 0x84, 0x11, none16, none8) &&
                   entry_is(list[1], 0x03, none8, 0x1234, none8),
               "gated after the marker");
        expect(g->encode_to_vec() == G_AFTER, "gated after the marker round trip");
    }

    g = gated(G_MIDDLE);
    expect(g.has_value() && g->entries().has_value(), "gated marker with Z set decode");
    if (g && g->entries()) {
        const auto list = *g->entries();
        expect(list.size() == 3 && entry_is(list[0], 0x83, 0x11, none16, none8) &&
                   entry_is(list[1], 0x84, 0x22, none16, none8) &&
                   entry_is(list[2], 0x03, none8, 0x1234, none8),
               "gated marker with Z set");
        expect(g->encode_to_vec() == G_MIDDLE, "gated marker with Z set round trip");
    }

    g = gated(G_TAGGED);
    expect(g.has_value() && g->entries().has_value(), "gated tagged decode");
    if (g && g->entries()) {
        const auto list = *g->entries();
        expect(list.size() == 2 && entry_is(list[0], 0x84, 0x11, none16, 0xA1) &&
                   entry_is(list[1], 0x03, none8, 0x1234, 0xA2),
               "gated tagged");
        expect(g->encode_to_vec() == G_TAGGED, "gated tagged round trip");
    }

    g = gated(G_ABSENT);
    expect(g.has_value() && !g->entries().has_value(), "gated chain without its gate");
    if (g) {
        expect(g->encode_to_vec() == G_ABSENT, "gated absent round trip");
    }

    // A chain that ends with the frame is told the same, with no flag to end on.
    auto t = tail(AFTER);
    expect(t.has_value(), "tail after the marker decode");
    if (t) {
        expect(t->entries().size() == 2 && entry_is(t->entries()[0], 0x84, 0x11, none16, none8) &&
                   entry_is(t->entries()[1], 0x03, none8, 0x1234, none8),
               "tail after the marker");
        expect(t->encode_to_vec() == AFTER, "tail after the marker round trip");
    }

    t = tail(ADJ);
    expect(t.has_value(), "tail adjacent decode");
    if (t) {
        expect(t->entries().size() == 3 && entry_is(t->entries()[0], 0x84, 0x11, none16, none8) &&
                   entry_is(t->entries()[1], 0x83, none8, 0x1234, none8) &&
                   entry_is(t->entries()[2], 0x03, 0x77, none16, none8),
               "tail only the entry right after the marker");
        expect(t->encode_to_vec() == ADJ, "tail adjacent round trip");
    }

    t = tail(TAGGED);
    expect(t.has_value(), "tail tagged decode");
    if (t) {
        expect(t->entries().size() == 2 && entry_is(t->entries()[0], 0x84, 0x11, none16, 0xA1) &&
                   entry_is(t->entries()[1], 0x03, none8, 0x1234, 0xA2),
               "tail tagged");
        expect(t->encode_to_vec() == TAGGED, "tail tagged round trip");
    }

    auto tg = tail_gated(G_AFTER);
    expect(tg.has_value() && tg->entries().has_value(), "tail gated after the marker decode");
    if (tg && tg->entries()) {
        const auto list = *tg->entries();
        expect(list.size() == 2 && entry_is(list[0], 0x84, 0x11, none16, none8) &&
                   entry_is(list[1], 0x03, none8, 0x1234, none8),
               "tail gated after the marker");
        expect(tg->encode_to_vec() == G_AFTER, "tail gated after the marker round trip");
    }

    tg = tail_gated(G_MIDDLE);
    expect(tg.has_value() && tg->entries().has_value(), "tail gated marker with Z set decode");
    if (tg && tg->entries()) {
        const auto list = *tg->entries();
        expect(list.size() == 3 && entry_is(list[0], 0x83, 0x11, none16, none8) &&
                   entry_is(list[1], 0x84, 0x22, none16, none8) &&
                   entry_is(list[2], 0x03, none8, 0x1234, none8),
               "tail gated marker with Z set");
        expect(tg->encode_to_vec() == G_MIDDLE, "tail gated marker with Z set round trip");
    }

    tg = tail_gated(G_ABSENT);
    expect(tg.has_value() && !tg->entries().has_value(), "tail gated chain without its gate");
    if (tg) {
        expect(tg->encode_to_vec() == G_ABSENT, "tail gated absent round trip");
    }
    return failures == 0 ? 0 : 1;
}
"#,
    )
}

/// What a chain does with an input only it can know, on the backends that can
/// be run from here: each entry decodes by the entry before it — wide right
/// after the marker and short everywhere else, however far down the chain —
/// and encodes back to the bytes it came from. A chain that handed its entries a
/// CONSTANT, or that rewrote the value from the wrong entry (the one it had
/// just decoded, not the one it had just decoded BEFORE handing it on), or that
/// asked whether a marker was ever seen instead of whether one came just
/// before, reads some frame here differently.
///
/// Only C11 can show the encode half, for the reason the flag-input test gives:
/// its encoder reads the value as the truth about an entry's optional field. On
/// every other backend the encode argument is held by the compile gate and the
/// goldens, which is why the walk's rewrite is mutation-checked on C11.
///
/// Rust is run by `a_chain_tells_its_entries_what_came_before_them_in_rust`;
/// Kotlin is held to its golden and the compile gate.
#[test]
fn a_chain_tells_its_entries_what_came_before_them_on_every_runnable_backend() {
    let dir = resource_dir();
    let mut failures: Vec<String> = Vec::new();

    if let Err(e) = run_python_program(
        &dir,
        PREV_ENTRY_SET,
        "prev_pkg",
        chain_prev_python_program(),
    ) {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = run_go_program(
        &dir,
        PREV_ENTRY_SET,
        "chain_prev_exec",
        chain_prev_go_program(),
    ) {
        failures.push(format!("Go:\n{e}"));
    }
    let native = [
        (
            "Cpp",
            NativeMarkerBackend {
                tool: "g++",
                language: sce_build::generator::Language::Cpp,
                runtime_includes: &["../backends/cpp/forge-runtime/include"],
                header_extensions: &["h", "hpp"],
                standard: "c++17",
                source_name: "marker_exec.cpp",
                set: PREV_ENTRY_SET,
                program: chain_prev_cpp_program,
            },
        ),
        (
            "C11",
            NativeMarkerBackend {
                tool: "gcc",
                language: sce_build::generator::Language::C11,
                runtime_includes: &[
                    "../backends/c/forge-runtime/include",
                    "../backends/c/runtime/include",
                ],
                header_extensions: &["h"],
                standard: "c11",
                source_name: "marker_exec.c",
                set: PREV_ENTRY_SET,
                program: chain_prev_c_program,
            },
        ),
    ];
    for (label, backend) in &native {
        if let Err(e) = run_marker_native(&dir, backend) {
            failures.push(format!("{label}:\n{e}"));
        }
    }
    assert!(
        failures.is_empty(),
        "a chain must tell its entries what came before them on every backend that runs. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

/// The Rust half of the test above: the same frames and the same answers, run
/// as `cargo test` over the generated crate.
#[test]
fn a_chain_tells_its_entries_what_came_before_them_in_rust() {
    const HARNESS: &str = r#"// Injected by a_chain_tells_its_entries_what_came_before_them_in_rust.
#[cfg(test)]
mod tests {
    use crate::codec_chain_prev_carrier::CodecChainPrevCarrier;
    use crate::codec_chain_prev_entry::CodecChainPrevEntry;
    use crate::codec_chain_prev_gated::CodecChainPrevGated;
    use crate::codec_chain_prev_tail::CodecChainPrevTail;
    use crate::codec_chain_prev_tail_gated::CodecChainPrevTailGated;
    use ::sce_forge_runtime::codec::SceCursor;

    const AFTER: [u8; 6] = [@P_AFTER@];
    const NONE: [u8; 5] = [@P_NONE@];
    const ADJ: [u8; 8] = [@P_ADJ@];
    const TAGGED: [u8; 8] = [@P_TAGGED@];
    const ONLY: [u8; 3] = [@P_ONLY@];
    const G_AFTER: [u8; 6] = [@G_AFTER@];
    const G_MIDDLE: [u8; 8] = [@G_MIDDLE@];
    const G_TAGGED: [u8; 8] = [@G_TAGGED@];
    const G_ABSENT: [u8; 1] = [@G_ABSENT@];

    type Shape = (u8, Option<u8>, Option<u16>, Option<u8>);

    /// Each entry as the short value or the long one, the two sides of the one
    /// sum `after_marker` decides (docs/adr/0065 section 6, R4b), and its tag.
    fn shapes(entries: &[CodecChainPrevEntry]) -> Vec<Shape> {
        use crate::codec_chain_prev_entry::CodecChainPrevEntryAfterMarker as AfterMarker;
        entries
            .iter()
            .map(|e| match e.after_marker {
                AfterMarker::AfterMarker { long_value } => (e.header, None, Some(long_value), e.tag.as_option().copied()),
                AfterMarker::NotAfterMarker { short_value } => {
                    (e.header, Some(short_value), None, e.tag.as_option().copied())
                }
            })
            .collect()
    }

    fn carrier(frame: &[u8]) -> CodecChainPrevCarrier<'_> {
        CodecChainPrevCarrier::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    fn gated(frame: &[u8]) -> CodecChainPrevGated<'_> {
        CodecChainPrevGated::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    #[test]
    fn an_entry_right_after_the_marker_is_wide() {
        let v = carrier(&AFTER);
        assert_eq!(
            shapes(&v.entries),
            vec![(0x84, Some(0x11), None, None), (0x03, None, Some(0x1234), None)]
        );
        assert_eq!(v.encode_to_vec(),AFTER.to_vec());
    }

    #[test]
    fn without_a_marker_every_entry_is_short() {
        let v = carrier(&NONE);
        assert_eq!(
            shapes(&v.entries),
            vec![(0x83, Some(0x11), None, None), (0x03, Some(0x22), None, None)]
        );
        assert_eq!(v.encode_to_vec(),NONE.to_vec());
    }

    #[test]
    fn only_the_entry_right_after_the_marker_is_wide() {
        let v = carrier(&ADJ);
        assert_eq!(
            shapes(&v.entries),
            vec![
                (0x84, Some(0x11), None, None),
                (0x83, None, Some(0x1234), None),
                (0x03, Some(0x77), None, None),
            ]
        );
        assert_eq!(v.encode_to_vec(),ADJ.to_vec());
    }

    #[test]
    fn the_input_bound_at_the_import_and_the_one_the_chain_supplies_both_arrive() {
        let v = carrier(&TAGGED);
        assert_eq!(
            shapes(&v.entries),
            vec![(0x84, Some(0x11), None, Some(0xA1)), (0x03, None, Some(0x1234), Some(0xA2))]
        );
        assert_eq!(v.encode_to_vec(),TAGGED.to_vec());
    }

    #[test]
    fn the_first_entry_has_no_entry_before_it() {
        let v = carrier(&ONLY);
        assert_eq!(shapes(&v.entries), vec![(0x04, Some(0x11), None, None)]);
        assert_eq!(v.encode_to_vec(),ONLY.to_vec());
    }

    #[test]
    fn a_gated_chain_tells_its_entries_the_same() {
        let v = gated(&G_AFTER);
        assert_eq!(
            shapes(v.entries.as_option().expect("chain")),
            vec![(0x84, Some(0x11), None, None), (0x03, None, Some(0x1234), None)]
        );
        assert_eq!(v.encode_to_vec(),G_AFTER.to_vec());

        let v = gated(&G_TAGGED);
        assert_eq!(
            shapes(v.entries.as_option().expect("chain")),
            vec![(0x84, Some(0x11), None, Some(0xA1)), (0x03, None, Some(0x1234), Some(0xA2))]
        );
        assert_eq!(v.encode_to_vec(),G_TAGGED.to_vec());
    }

    #[test]
    fn a_marker_with_its_continuation_flag_set_is_still_the_marker() {
        // 0x84 is the marker with Z set; the identifier leaves Z out, so the
        // entry after it is wide although its byte is not 0x04.
        let v = gated(&G_MIDDLE);
        assert_eq!(
            shapes(v.entries.as_option().expect("chain")),
            vec![
                (0x83, Some(0x11), None, None),
                (0x84, Some(0x22), None, None),
                (0x03, None, Some(0x1234), None),
            ]
        );
        assert_eq!(v.encode_to_vec(),G_MIDDLE.to_vec());
    }

    #[test]
    fn a_gated_chain_without_its_gate_holds_no_entries() {
        let v = gated(&G_ABSENT);
        assert!(v.entries.is_none());
        assert_eq!(v.encode_to_vec(),G_ABSENT.to_vec());
    }

    fn tail(frame: &[u8]) -> CodecChainPrevTail<'_> {
        CodecChainPrevTail::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    fn tail_gated(frame: &[u8]) -> CodecChainPrevTailGated<'_> {
        CodecChainPrevTailGated::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    #[test]
    fn a_chain_that_ends_with_the_frame_is_told_what_came_before_each_entry() {
        let v = tail(&AFTER);
        assert_eq!(
            shapes(&v.entries),
            vec![(0x84, Some(0x11), None, None), (0x03, None, Some(0x1234), None)]
        );
        assert_eq!(v.encode_to_vec(),AFTER.to_vec());

        let v = tail(&ADJ);
        assert_eq!(
            shapes(&v.entries),
            vec![
                (0x84, Some(0x11), None, None),
                (0x83, None, Some(0x1234), None),
                (0x03, Some(0x77), None, None),
            ]
        );
        assert_eq!(v.encode_to_vec(),ADJ.to_vec());

        let v = tail(&TAGGED);
        assert_eq!(
            shapes(&v.entries),
            vec![(0x84, Some(0x11), None, Some(0xA1)), (0x03, None, Some(0x1234), Some(0xA2))]
        );
        assert_eq!(v.encode_to_vec(),TAGGED.to_vec());
    }

    #[test]
    fn a_gated_chain_that_ends_with_the_frame_is_told_the_same() {
        let v = tail_gated(&G_AFTER);
        assert_eq!(
            shapes(v.entries.as_option().expect("chain")),
            vec![(0x84, Some(0x11), None, None), (0x03, None, Some(0x1234), None)]
        );
        assert_eq!(v.encode_to_vec(),G_AFTER.to_vec());

        let v = tail_gated(&G_MIDDLE);
        assert_eq!(
            shapes(v.entries.as_option().expect("chain")),
            vec![
                (0x83, Some(0x11), None, None),
                (0x84, Some(0x22), None, None),
                (0x03, None, Some(0x1234), None),
            ]
        );
        assert_eq!(v.encode_to_vec(),G_MIDDLE.to_vec());

        let v = tail_gated(&G_ABSENT);
        assert!(v.entries.is_none());
        assert_eq!(v.encode_to_vec(),G_ABSENT.to_vec());
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        PREV_ENTRY_SET,
        &[("chain_prev_behaviour.rs", &prev_frames_in(HARNESS))],
        "chain_prev_behaviour",
    )
    .expect("a chain must tell its entries what came before them");
}

/// A codec a parent sets a flag of is sized with that flag, as it is written
/// (docs/adr/0200): `size_of_in` takes the flags `write_printed_in` takes, a
/// chain sizes each entry with the flag that says another follows, and
/// `size_of` is the size with none set. The entry of [`PREV_ENTRY_SET`] has
/// such a flag, `Z` of its header, beside a field each side of a sum: the crate
/// compiles only where every size binds the flags its prologue folds, and each
/// size is the length the write writes.
#[test]
fn a_codec_a_parent_sets_a_flag_of_is_sized_with_the_flag_in_rust() {
    const HARNESS: &str = r#"// Injected by a_codec_a_parent_sets_a_flag_of_is_sized_with_the_flag_in_rust.
#[cfg(test)]
mod tests {
    use crate::codec_chain_prev_carrier::{CodecChainPrevCarrier, CodecChainPrevCarrierWire};
    use crate::codec_chain_prev_entry::{CodecChainPrevEntryOverrides, CodecChainPrevEntryWire};
    use crate::codec_chain_prev_gated::{CodecChainPrevGated, CodecChainPrevGatedWire};
    use crate::codec_chain_prev_tail::{CodecChainPrevTail, CodecChainPrevTailWire};
    use ::sce_forge_runtime::codec::{CountSink, SceCursor};

    const AFTER: [u8; 6] = [@P_AFTER@];
    const NONE: [u8; 5] = [@P_NONE@];
    const ADJ: [u8; 8] = [@P_ADJ@];
    const TAGGED: [u8; 8] = [@P_TAGGED@];
    const ONLY: [u8; 3] = [@P_ONLY@];
    const G_AFTER: [u8; 6] = [@G_AFTER@];
    const G_MIDDLE: [u8; 8] = [@G_MIDDLE@];
    const G_ABSENT: [u8; 1] = [@G_ABSENT@];

    /// A size, whether the codec's encode can refuse (a `Result`) or not.
    trait InBytes {
        fn in_bytes(self) -> usize;
    }

    impl InBytes for usize {
        fn in_bytes(self) -> usize {
            self
        }
    }

    impl<E: core::fmt::Debug> InBytes for Result<usize, E> {
        fn in_bytes(self) -> usize {
            self.expect("a value the codec decoded is sized")
        }
    }

    #[test]
    fn a_chain_is_the_size_of_the_frame_it_was_read_from() {
        for frame in [&AFTER[..], &NONE[..], &ADJ[..], &TAGGED[..], &ONLY[..]] {
            let v = CodecChainPrevCarrier::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(CodecChainPrevCarrierWire::size_of(&v).in_bytes(), frame.len());
        }
        for frame in [&AFTER[..], &ADJ[..], &TAGGED[..]] {
            let v = CodecChainPrevTail::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(CodecChainPrevTailWire::size_of(&v).in_bytes(), frame.len());
        }
        for frame in [&G_AFTER[..], &G_MIDDLE[..], &G_ABSENT[..]] {
            let v = CodecChainPrevGated::decode(&mut SceCursor::new(frame)).expect("decode");
            assert_eq!(CodecChainPrevGatedWire::size_of(&v).in_bytes(), frame.len());
        }
    }

    #[test]
    fn an_entry_is_the_size_its_write_writes_with_the_flag_a_parent_sets() {
        let flags = [
            CodecChainPrevEntryOverrides::default(),
            CodecChainPrevEntryOverrides::header_z(true),
            CodecChainPrevEntryOverrides::header_z(false),
        ];
        for frame in [&AFTER[..], &ADJ[..], &TAGGED[..]] {
            let v = CodecChainPrevCarrier::decode(&mut SceCursor::new(frame)).expect("decode");
            for e in v.entries.iter() {
                for over in &flags {
                    let mut count = CountSink::new();
                    assert!(CodecChainPrevEntryWire::write_printed_in(e, &mut count, over).is_ok());
                    assert_eq!(CodecChainPrevEntryWire::size_of_in(e, over).in_bytes(), count.len());
                }
                assert_eq!(
                    CodecChainPrevEntryWire::size_of(e).in_bytes(),
                    CodecChainPrevEntryWire::size_of_in(e, &flags[0]).in_bytes()
                );
            }
        }
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        PREV_ENTRY_SET,
        &[("chain_prev_size.rs", &prev_frames_in(HARNESS))],
        "chain_prev_size",
    )
    .expect("a codec a parent sets a flag of must be sized with the flag");
}

// ── An upstream zenoh Query's value: the consumer's shape, on the real bytes ──
//
// `codec_zenoh_query_value` is a chain over `codec_zenoh_value_entry`, whose ZBuf
// arm lays its body out by `after_shm`, which the chain sets from the entry
// before. The bytes below are the tail upstream's `z_get_shm` wrote, captured on
// the wire: the marker (0x84), then a ZBuf (0x43) whose declared length, the VLE
// `82 08`, is 1026 and not the 11 bytes after it. Read as an ordinary ZBuf, a
// decoder asks for 1026 bytes of a frame that has 11 and stops.

/// The captured tail: marker, then a ZBuf in sliced form.
const QUERY_SHM: &[u8] = &[
    0x84, 0x43, 0x82, 0x08, 0x00, 0x01, 0x01, 0x07, 0x80, 0x08, 0xAE, 0xCF, 0x01, 0x00, 0x00,
];

/// No marker: a ZBuf whose length is true and whose value is that many bytes.
const QUERY_PLAIN: &[u8] = &[0x43, 0x04, 0xDE, 0xAD, 0xBE, 0xEF];

/// An extension that is not the marker between the marker and the ZBuf: the ZBuf
/// is not right after the marker, so it is the plain layout.
const QUERY_NOT_ADJACENT: &[u8] = &[0x84, 0x85, 0x43, 0x04, 0xDE, 0xAD, 0xBE, 0xEF];

fn query_value_python_program() -> String {
    flag_hex_frames(
        r#"from qv_pkg.codec_zenoh_ext_unit import CodecZenohExtUnit
from qv_pkg.codec_zenoh_query_value import CodecZenohQueryValue
from qv_pkg.codec_zenoh_value_zbuf import CodecZenohValueZbuf
from sce_forge_runtime.codec import SceCursor

SHM = bytes([@SHM@])
PLAIN = bytes([@PLAIN@])
NOT_ADJACENT = bytes([@NOT_ADJACENT@])

def read(frame, label):
    v = CodecZenohQueryValue.decode(SceCursor(frame))
    assert v is not None, label + " decode"
    return v

# The captured bytes: the marker, then the ZBuf in sliced form.
v = read(SHM, "shm")
assert [e.header for e in v.exts] == [0x84, 0x43], "shm headers"
assert isinstance(v.exts[0].body, CodecZenohExtUnit), "the marker is a unit extension"
# The entry holds the arm itself, and the ZBuf the side of `after_shm` its
# frame says, as one field (docs/adr/0065 §6 R4b): the sliced side holds the
# declared length, which no content says, and the slices, whose count and
# each slice's length the encode derives.
z = v.exts[1].body
assert isinstance(z, CodecZenohValueZbuf), "the ZBuf is the second extension"
sliced = z.after_shm
assert sliced.value_len == 1026, "the declared length is read, not trusted"
assert not hasattr(sliced, "value"), "no plain value after the marker"
assert sliced.encoding == 0 and len(sliced.slices) == 1, "encoding and slice count"
assert [(s.kind, s.data) for s in sliced.slices] == [
    (1, bytes([0x80, 0x08, 0xAE, 0xCF, 0x01, 0x00, 0x00]))
], "the slice"
assert v.encode_to_bytes() == SHM, "shm round trip"

# No marker: the same ZBuf header, an ordinary body, whose length the encode
# derives from the value.
v = read(PLAIN, "plain")
plain = v.exts[0].body.after_shm
assert plain.value == bytes([0xDE, 0xAD, 0xBE, 0xEF]), "plain value"
assert not hasattr(plain, "slices"), "no sliced body without the marker"
assert v.encode_to_bytes() == PLAIN, "plain round trip"

# An extension between the marker and the ZBuf: adjacency, so the plain layout.
v = read(NOT_ADJACENT, "not adjacent")
plain = v.exts[2].body.after_shm
assert plain.value == bytes([0xDE, 0xAD, 0xBE, 0xEF]), "not adjacent"
assert not hasattr(plain, "slices"), "not adjacent holds no slices"
assert v.encode_to_bytes() == NOT_ADJACENT, "not adjacent round trip"
"#,
    )
}

/// `program` with each `@NAME@` of the Query frames replaced by its bytes.
fn flag_hex_frames(program: &str) -> String {
    program
        .replace("@SHM@", &flag_hex(QUERY_SHM))
        .replace("@PLAIN@", &flag_hex(QUERY_PLAIN))
        .replace("@NOT_ADJACENT@", &flag_hex(QUERY_NOT_ADJACENT))
}

/// A Query's value in shared memory is read, on the bytes upstream wrote. Python
/// runs the generated codec; Rust (the language a consumer of this shape uses) is
/// run by `a_query_value_in_shared_memory_is_read_in_rust`, and every other
/// backend is held to the compile gate above, which is where a flag-input that
/// crosses a variant arm, a gated repeat and a chain can fail to type.
#[test]
fn a_query_value_in_shared_memory_is_read_in_python() {
    run_python_program(
        &resource_dir(),
        QUERY_VALUE_SET,
        "qv_pkg",
        query_value_python_program(),
    )
    .expect("a query value in shared memory must be read");
}

/// The Rust half of the test above, as `cargo test` over the generated crate.
#[test]
fn a_query_value_in_shared_memory_is_read_in_rust() {
    const HARNESS: &str = r#"// Injected by a_query_value_in_shared_memory_is_read_in_rust.
#[cfg(test)]
mod tests {
    use crate::codec_zenoh_query_value::CodecZenohQueryValueIn;
    use crate::codec_zenoh_value_entry::CodecZenohValueEntryVariantIn as CodecZenohValueEntryVariant;
    use crate::codec_zenoh_value_zbuf::CodecZenohValueZbufIn;
    use crate::codec_zenoh_value_zbuf::CodecZenohValueZbufAfterShm as AfterShm;
    use ::sce_forge_runtime::codec::{Heap, Lent, Maybe, SceCursor};

    // The chain and the slices state no bound (docs/adr/0077 §7), so the tree
    // names no eager form of these codecs at the default profile; the test
    // takes it at the growing one.
    type CodecZenohQueryValue<'a> = CodecZenohQueryValueIn<Lent<'a, Heap>>;
    type CodecZenohValueZbuf<'a> = CodecZenohValueZbufIn<Lent<'a, Heap>>;

    const SHM: [u8; 15] = [@SHM@];
    const PLAIN: [u8; 6] = [@PLAIN@];
    const NOT_ADJACENT: [u8; 8] = [@NOT_ADJACENT@];

    fn decode(frame: &[u8]) -> CodecZenohQueryValue<'_> {
        CodecZenohQueryValue::decode(&mut SceCursor::new(frame)).expect("decode")
    }

    fn zbuf<'a, 'b>(v: &'b CodecZenohQueryValue<'a>, at: usize) -> &'b CodecZenohValueZbuf<'a> {
        match &v.exts[at].body {
            CodecZenohValueEntryVariant::CodecZenohValueZbuf(z) => z,
            _ => panic!("extension {at} is not a ZBuf"),
        }
    }

    #[test]
    fn the_zbuf_after_the_marker_is_read_in_sliced_form() {
        let v = decode(&SHM);
        assert_eq!(v.exts.len(), 2);
        assert_eq!(v.exts[0].header, 0x84);
        assert!(matches!(
            v.exts[0].body,
            CodecZenohValueEntryVariant::CodecZenohExtUnit(_)
        ));
        assert_eq!(v.exts[1].header, 0x43);
        let z = zbuf(&v, 1);
        // The sliced side of the one sum `after_shm` decides (docs/adr/0065
        // section 6, R4b). The declared length is read and carried on it; it
        // is not what bounds the body.
        let AfterShm::AfterShm { value_len, encoding, slices } = &z.after_shm else {
            panic!("a plain value after the marker");
        };
        assert_eq!(*value_len, 1026);
        assert_eq!(*encoding, 0);
        assert_eq!(z.slice_count, Maybe::some(1));
        assert_eq!(slices.len(), 1);
        assert_eq!(slices[0].kind, 1);
        assert_eq!(slices[0].len, 7);
        assert_eq!(slices[0].data, &[0x80, 0x08, 0xAE, 0xCF, 0x01, 0x00, 0x00]);
        assert_eq!(v.encode_to_vec(),SHM.to_vec());
    }

    #[test]
    fn without_a_marker_the_zbuf_is_an_ordinary_value() {
        let v = decode(&PLAIN);
        let z = zbuf(&v, 0);
        // The plain side: its length is the value's, derived and not held.
        let AfterShm::NotAfterShm { value } = &z.after_shm else {
            panic!("a sliced body without the marker");
        };
        assert_eq!(*value, &[0xDE, 0xAD, 0xBE, 0xEF][..]);
        assert_eq!(v.encode_to_vec(),PLAIN.to_vec());
    }

    #[test]
    fn a_zbuf_that_is_not_right_after_the_marker_is_an_ordinary_value() {
        let v = decode(&NOT_ADJACENT);
        assert_eq!(v.exts.len(), 3);
        let z = zbuf(&v, 2);
        let AfterShm::NotAfterShm { value } = &z.after_shm else {
            panic!("a sliced body after an extension that is not the marker");
        };
        assert_eq!(*value, &[0xDE, 0xAD, 0xBE, 0xEF][..]);
        assert_eq!(v.encode_to_vec(),NOT_ADJACENT.to_vec());
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        QUERY_VALUE_SET,
        &[("query_value_behaviour.rs", &flag_hex_frames(HARNESS))],
        "query_value_behaviour",
    )
    .expect("a query value in shared memory must be read");
}

/// RFC codegen-per-backend-compile-harness — Kotlin compile gate.
///
/// Invokes `kotlinc -Werror` with this tree's Kotlin forge runtime on the
/// classpath (`common::kotlin::forge_runtime_jar`, which builds it), against
/// every emitted `.kt`.
fn compile_codec_set_kotlin(
    dir: &std::path::Path,
    scxml_filenames: &[&str],
    test_id: &str,
) -> Result<(), String> {
    let files =
        generate_files_for_codec_set(dir, scxml_filenames, sce_build::generator::Language::Kotlin)?;
    compile_generated_set_kotlin(files, test_id)
}

fn compile_generated_set_kotlin(
    all_files: Vec<(String, String)>,
    test_id: &str,
) -> Result<(), String> {
    if lacks(test_id, "kotlinc") {
        return Ok(());
    }
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let proj_dir = std::env::temp_dir().join(format!("sce_kt_check_{test_id}_{pid}_{counter}"));
    std::fs::create_dir_all(&proj_dir).map_err(|e| format!("mkdir: {e}"))?;

    let jar_path = common::kotlin::forge_runtime_jar("kotlinc", env!("CARGO_TARGET_TMPDIR"));

    let mut seen: HashSet<String> = HashSet::new();
    let mut kt_files: Vec<std::path::PathBuf> = Vec::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "kt" {
            continue;
        }
        // Per-codec emit may be nested under a package-path subdir
        // (`com/sce/forge/.../X.kt`). Flatten to basename for the
        // compile gate — kotlinc doesn't require the on-disk layout
        // to match the package name (only `-d` output does), and a
        // single dir keeps the cleanup paths simple.
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        // A `<sce:test-vector>` sidecar (`*TestVectors.kt`) is a test
        // source: it needs the kotlin-test dependency of the `jvmTest`
        // source set, which this gate's classpath (the runtime jar alone)
        // does not hold. The Gradle conformance run compiles and runs it.
        if basename.ends_with("TestVectors.kt") {
            continue;
        }
        if !seen.insert(basename.to_string()) {
            continue;
        }
        let out = proj_dir.join(basename);
        std::fs::write(&out, content).map_err(|e| format!("write {basename}: {e}"))?;
        kt_files.push(out);
    }

    if kt_files.is_empty() {
        let _ = std::fs::remove_dir_all(&proj_dir);
        return Err(format!(
            "{test_id}: no .kt files generated — emit-file extension drift?"
        ));
    }

    let class_out = proj_dir.join("classes");
    std::fs::create_dir_all(&class_out).map_err(|e| format!("mkdir classes: {e}"))?;

    let output = common::kotlin::kotlinc("kotlinc")
        .arg("-Werror")
        .arg("-cp")
        .arg(&jar_path)
        .arg("-d")
        .arg(&class_out)
        .args(&kt_files)
        .current_dir(&proj_dir)
        .output()
        .map_err(|e| format!("kotlinc invocation: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "kotlinc FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            proj_dir.display()
        ));
    }
    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

// ── SCE byte-buffer-build (SCE_FORGE.md §4.12): cross-backend RUN gate ──
//
// A byte golden proves the emit did not CHANGE; the compile gates above prove
// it BUILDS. Neither asks whether it computes the right bytes. Until this
// landed, `forge_rust_algorithm_cobs_encode_runtime` was the only place any
// COBS emit was ever executed, so a lowering defect confined to one of the
// other five backends would have shipped behind a green suite — the emit
// would still compile, and its golden would simply record the wrong output as
// the expected one.
//
// The reference vectors are declared ONCE and rendered into every backend's
// driver. Five hand-written copies of the same table would be five places for
// a vector to drift, and a drifted copy is indistinguishable from a correct
// one when each backend is the only thing reading its own.

/// Canonical COBS vectors (`SCE_FORGE.md` §4.12): input, expected encoding.
const COBS_VECTORS: &[(&[u8], &[u8])] = &[
    (&[], &[0x01]),
    (&[0x00], &[0x01, 0x01]),
    (&[0x11, 0x22, 0x00, 0x33], &[0x03, 0x11, 0x22, 0x02, 0x33]),
    (&[0x11, 0x00, 0x00], &[0x02, 0x11, 0x01, 0x01]),
    (&[0x11, 0x22, 0x33], &[0x04, 0x11, 0x22, 0x33]),
];

/// One vector's bytes as a comma-separated `0x..` list — the spelling every
/// target language accepts inside its own array/list literal.
fn cobs_byte_list(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("0x{b:02x}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Render the vector table with a per-language case template.
///
/// `case` receives (index, input literal, expected literal) and returns one
/// line of the driver's table.
fn cobs_cases(case: impl Fn(usize, &str, &str) -> String) -> String {
    COBS_VECTORS
        .iter()
        .enumerate()
        .map(|(i, (input, want))| case(i, &cobs_byte_list(input), &cobs_byte_list(want)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Write every emitted file carrying `ext` flat into `proj_dir`, de-duplicated
/// by basename. Shared by the four backends whose emit needs no directory
/// structure (Go is the exception — one package per directory).
fn write_flat_emit(
    proj_dir: &std::path::Path,
    all_files: &[(String, String)],
    ext: &str,
) -> Result<Vec<String>, String> {
    use std::collections::HashSet;
    let mut seen: HashSet<String> = HashSet::new();
    let mut written: Vec<String> = Vec::new();
    for (filename, content) in all_files {
        let path = std::path::Path::new(filename);
        if path.extension().and_then(|e| e.to_str()) != Some(ext) {
            continue;
        }
        let basename = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid filename: {filename}"))?;
        if !seen.insert(basename.to_string()) {
            continue;
        }
        std::fs::write(proj_dir.join(basename), content)
            .map_err(|e| format!("write {basename}: {e}"))?;
        written.push(basename.to_string());
    }
    if written.is_empty() {
        return Err(format!(
            "no .{ext} files generated — emit-file extension drift?"
        ));
    }
    Ok(written)
}

/// Run one built driver and turn a non-zero exit into the test's failure text.
/// The driver prints the offending vector itself, so its stdout is the report.
fn run_cobs_driver(
    mut cmd: std::process::Command,
    proj_dir: &std::path::Path,
    test_id: &str,
    what: &str,
) -> Result<(), String> {
    let out = cmd
        .current_dir(proj_dir)
        .output()
        .map_err(|e| format!("{what} invocation: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{what} FAILED for {test_id}\nproj_dir: {}\nSTDOUT:\n{}\nSTDERR:\n{}",
            proj_dir.display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        ));
    }
    Ok(())
}

/// Create the per-run temp project directory, keyed so parallel tests and
/// concurrent `cargo test` processes never collide.
fn cobs_proj_dir(tag: &str, test_id: &str) -> Result<std::path::PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_{tag}_run_{test_id}_{pid}_{counter}"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir: {e}"))?;
    Ok(dir)
}

/// Resolve a backend runtime directory under `backends/`.
fn backend_runtime_dir(rel: &str) -> Result<std::path::PathBuf, String> {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .map_err(|e| format!("canonicalize {rel}: {e}"))
}

/// The include flags every generated C11 forge unit is compiled with: the forge
/// runtime's headers, and the C11 runtime's, whose `sce/text.h` a generated
/// header includes for its text routines in place of `<string.h>`
/// (docs/adr/0110 D1). One list, so a driver build cannot fall behind it.
fn c11_include_args() -> Result<[String; 2], String> {
    Ok([
        format!(
            "-I{}",
            backend_runtime_dir("backends/c/forge-runtime/include")?.display()
        ),
        format!(
            "-I{}",
            backend_runtime_dir("backends/c/runtime/include")?.display()
        ),
    ])
}

/// C++ COBS run gate, at the `-std=c++17` a consumer builds the generated code
/// at (docs/adr/0059). An algorithm's `bytes` parameter is the runtime's
/// `SCE::Forge::Span`, so the driver hands it the case's `std::vector`; what it
/// answers is compared with one as well. The last case is the overflow, as the
/// C11 gate states it.
fn run_cobs_vectors_cpp(dir: &std::path::Path, test_id: &str) -> Result<(), String> {
    if lacks(test_id, "g++") {
        return Ok(());
    }
    let proj_dir = cobs_proj_dir("cpp", test_id)?;
    let all_files = generate_files_for_codec_set(
        dir,
        &["algorithm_cobs_encode.scxml"],
        sce_build::generator::Language::Cpp,
    )?;
    write_flat_emit(&proj_dir, &all_files, "h").map_err(|e| format!("{test_id}: {e}"))?;

    let cases = cobs_cases(|_, input, want| format!("        {{ {{{input}}}, {{{want}}} }},"));
    let driver = format!(
        "// Driver for {test_id}: the emitted COBS encoder against the §4.12\n\
         // reference vectors. Exits non-zero on the first mismatch.\n\
         #include \"algorithm_cobs_encode.h\"\n\
         #include <cstdint>\n\
         #include <cstdio>\n\
         #include <vector>\n\
         \n\
         int main() {{\n\
         \x20   struct Case {{ std::vector<std::uint8_t> in; std::vector<std::uint8_t> want; }};\n\
         \x20   const std::vector<Case> cases = {{\n\
         {cases}\n\
         \x20   }};\n\
         \x20   for (std::size_t i = 0; i < cases.size(); ++i) {{\n\
         \x20       const auto got = SCE::Generated::AlgorithmCobsEncode::algorithm_cobs_encode(cases[i].in);\n\
         \x20       if (!got.ok() || got.value() != cases[i].want) {{\n\
         \x20           std::printf(\"vector %zu: COBS output mismatch\\n\", i);\n\
         \x20           return 1;\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   // §4.12: past the bound the call answers the failure and no bytes.\n\
         \x20   // 40 non-zero bytes encode to 41, which the bound of 32 cannot hold.\n\
         \x20   std::vector<std::uint8_t> big;\n\
         \x20   for (std::uint8_t i = 1; i <= 40; ++i) big.push_back(i);\n\
         \x20   const auto past = SCE::Generated::AlgorithmCobsEncode::algorithm_cobs_encode(big);\n\
         \x20   if (past.ok() || past.error() != SCE::Forge::AlgorithmError::CapacityExceeded) {{\n\
         \x20       std::printf(\"overflow: not answered as capacity-exceeded\\n\");\n\
         \x20       return 1;\n\
         \x20   }}\n\
         \x20   return 0;\n\
         }}\n"
    );
    std::fs::write(proj_dir.join("driver.cpp"), driver)
        .map_err(|e| format!("write driver.cpp: {e}"))?;

    let runtime_include = backend_runtime_dir("backends/cpp/forge-runtime")?.join("include");
    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("g++");
    build
        .arg("-std=c++17")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg(format!("-I{}", runtime_include.display()))
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.cpp");
    run_cobs_driver(build, &proj_dir, test_id, "g++-build")?;
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "cpp-run",
    )?;

    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// C11 COBS run gate. Its last case, as the C++ gate's, feeds more than the
/// 32-byte `returns-max-size` and asserts the call answers `false` with
/// `capacity-exceeded` in the caller's failure record, which is the C11 half of
/// §4.12's "overflow is a declared failure, never silent truncation".
fn run_cobs_vectors_c11(dir: &std::path::Path, test_id: &str) -> Result<(), String> {
    if lacks(test_id, "gcc") {
        return Ok(());
    }
    let proj_dir = cobs_proj_dir("c11", test_id)?;
    let all_files = generate_files_for_codec_set(
        dir,
        &["algorithm_cobs_encode.scxml"],
        sce_build::generator::Language::C11,
    )?;
    write_flat_emit(&proj_dir, &all_files, "h").map_err(|e| format!("{test_id}: {e}"))?;

    // C forbids an empty initializer list, so every literal carries a trailing
    // sentinel byte that `sizeof - 1` removes again — which also makes the
    // zero-length input vector a valid declaration instead of `{ , 0 }`.
    let pad_literal = |bytes: &str| {
        if bytes.is_empty() {
            "0".to_string()
        } else {
            format!("{bytes}, 0")
        }
    };
    let cases = cobs_cases(|i, input, want| {
        let (input, want) = (pad_literal(input), pad_literal(want));
        format!(
            "    {{ static const uint8_t in{i}[] = {{ {input} }};\n\
             \x20     static const uint8_t want{i}[] = {{ {want} }};\n\
             \x20     if (!check({i}, in{i}, sizeof(in{i}) - 1u, want{i}, sizeof(want{i}) - 1u)) return 1; }}"
        )
    });
    let driver = format!(
        "/* Driver for {test_id}: the emitted COBS encoder against the §4.12\n\
         \x20* reference vectors, plus the overflow contract. Exits non-zero on\n\
         \x20* the first mismatch. The trailing 0 in each literal keeps a\n\
         \x20* zero-length vector a valid array declaration; `sizeof - 1`\n\
         \x20* removes it again. */\n\
         #include \"algorithm_cobs_encode.h\"\n\
         #include <stdio.h>\n\
         #include <string.h>\n\
         \n\
         static bool check(int idx, const uint8_t *in, size_t in_len,\n\
         \x20                 const uint8_t *want, size_t want_len) {{\n\
         \x20   sce_forge_bytes_view_t view = {{ .data = in, .len = in_len }};\n\
         \x20   algorithm_cobs_encode_bytes_t got;\n\
         \x20   sce_forge_algorithm_failure_t failure = {{ false, SCE_FORGE_ALGORITHM_OVERFLOW }};\n\
         \x20   if (!algorithm_cobs_encode(view, &got, &failure)) {{ printf(\"vector %d: not written\\n\", idx); return false; }}\n\
         \x20   if (got.len != want_len || memcmp(got.bytes, want, want_len) != 0) {{\n\
         \x20       printf(\"vector %d: COBS output mismatch\\n\", idx);\n\
         \x20       return false;\n\
         \x20   }}\n\
         \x20   return true;\n\
         }}\n\
         \n\
         int main(void) {{\n\
         {cases}\n\
         \x20   /* §4.12: past `returns-max-size` the call reports failure\n\
         \x20    * rather than truncating silently. 40 non-zero bytes encode to\n\
         \x20    * 41, which the 32-byte destination cannot hold. */\n\
         \x20   {{ static uint8_t big[40];\n\
         \x20     for (size_t i = 0; i < sizeof(big); ++i) big[i] = (uint8_t)(i + 1);\n\
         \x20     sce_forge_bytes_view_t view = {{ .data = big, .len = sizeof(big) }};\n\
         \x20     algorithm_cobs_encode_bytes_t got;\n\
         \x20     sce_forge_algorithm_failure_t failure = {{ false, SCE_FORGE_ALGORITHM_OVERFLOW }};\n\
         \x20     if (algorithm_cobs_encode(view, &got, &failure)) {{ printf(\"overflow: reported written\\n\"); return 1; }}\n\
         \x20     if (!failure.failed || failure.error != SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED) {{ printf(\"overflow: not recorded as capacity-exceeded\\n\"); return 1; }}\n\
         \x20     if (got.len > 32u) {{ printf(\"overflow: wrote past the cap\\n\"); return 1; }} }}\n\
         \x20   return 0;\n\
         }}\n"
    );
    std::fs::write(proj_dir.join("driver.c"), driver)
        .map_err(|e| format!("write driver.c: {e}"))?;

    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("gcc");
    build
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .args(c11_include_args()?)
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.c");
    run_cobs_driver(build, &proj_dir, test_id, "gcc-build")?;
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "c11-run",
    )?;

    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// Go COBS run gate. The emit is one package per directory (matching
/// `compile_codec_set_go`), with the driver as `package main` at the module
/// root importing it under the golden module prefix.
fn run_cobs_vectors_go(dir: &std::path::Path, test_id: &str) -> Result<(), String> {
    if lacks(test_id, "go") {
        return Ok(());
    }
    let proj_dir = cobs_proj_dir("go", test_id)?;
    let all_files = generate_files_for_codec_set(
        dir,
        &["algorithm_cobs_encode.scxml"],
        sce_build::generator::Language::Go,
    )?;
    let pkg_dir = proj_dir.join("algorithm_cobs_encode");
    std::fs::create_dir_all(&pkg_dir).map_err(|e| format!("mkdir pkg: {e}"))?;
    write_flat_emit(&pkg_dir, &all_files, "go").map_err(|e| format!("{test_id}: {e}"))?;

    let runtime_path = backend_runtime_dir("backends/go/forge-runtime")?;
    let go_mod = format!(
        "module {GOLDEN_GO_MODULE_PREFIX}\n\
         \n\
         go 1.23.0\n\
         \n\
         require github.com/newmassrael/sce-forge-runtime v0.0.0\n\
         \n\
         replace github.com/newmassrael/sce-forge-runtime => {}\n",
        runtime_path.display(),
    );
    std::fs::write(proj_dir.join("go.mod"), go_mod).map_err(|e| format!("write go.mod: {e}"))?;

    let cases =
        cobs_cases(|_, input, want| format!("\t\t{{[]byte{{{input}}}, []byte{{{want}}}}},"));
    let driver = format!(
        "// Driver for {test_id}: the emitted COBS encoder against the §4.12\n\
         // reference vectors. Exits non-zero on the first mismatch.\n\
         package main\n\
         \n\
         import (\n\
         \t\"bytes\"\n\
         \t\"fmt\"\n\
         \t\"os\"\n\
         \n\
         \tcobs \"{GOLDEN_GO_MODULE_PREFIX}/algorithm_cobs_encode\"\n\
         )\n\
         \n\
         func main() {{\n\
         \tcases := []struct{{ in, want []byte }}{{\n\
         {cases}\n\
         \t}}\n\
         \tfor i, c := range cases {{\n\
         \t\tif got, err := cobs.AlgorithmCobsEncode(c.in); err != nil || !bytes.Equal(got, c.want) {{\n\
         \t\t\tfmt.Printf(\"vector %d: COBS output mismatch (got %x want %x, err %v)\\n\", i, got, c.want, err)\n\
         \t\t\tos.Exit(1)\n\
         \t\t}}\n\
         \t}}\n\
         }}\n"
    );
    std::fs::write(proj_dir.join("main.go"), driver).map_err(|e| format!("write main.go: {e}"))?;

    let mut run = std::process::Command::new("go");
    run.arg("run").arg(".");
    run_cobs_driver(run, &proj_dir, test_id, "go-run")?;

    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// Python COBS run gate.
fn run_cobs_vectors_python(dir: &std::path::Path, test_id: &str) -> Result<(), String> {
    if lacks(test_id, "python3") {
        return Ok(());
    }
    let proj_dir = cobs_proj_dir("py", test_id)?;
    let all_files = generate_files_for_codec_set(
        dir,
        &["algorithm_cobs_encode.scxml"],
        sce_build::generator::Language::Python,
    )?;
    write_flat_emit(&proj_dir, &all_files, "py").map_err(|e| format!("{test_id}: {e}"))?;

    let cases = cobs_cases(|_, input, want| format!("    (bytes([{input}]), bytes([{want}])),"));
    let driver = format!(
        "# Driver for {test_id}: the emitted COBS encoder against the §4.12\n\
         # reference vectors. Exits non-zero on the first mismatch.\n\
         import sys\n\
         \n\
         from algorithm_cobs_encode import algorithm_cobs_encode\n\
         \n\
         CASES = [\n\
         {cases}\n\
         ]\n\
         \n\
         for i, (data, want) in enumerate(CASES):\n\
         \x20   got = algorithm_cobs_encode(data)\n\
         \x20   if got != want:\n\
         \x20       print(f\"vector {{i}}: COBS output mismatch (got {{got.hex()}} want {{want.hex()}})\")\n\
         \x20       sys.exit(1)\n"
    );
    std::fs::write(proj_dir.join("driver.py"), driver)
        .map_err(|e| format!("write driver.py: {e}"))?;

    let runtime_path = backend_runtime_dir("backends/python/forge-runtime")?;
    let mut run = std::process::Command::new("python3");
    run.arg("-W")
        .arg("error")
        .arg("driver.py")
        .env("PYTHONPATH", &runtime_path);
    run_cobs_driver(run, &proj_dir, test_id, "python-run")?;

    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// Kotlin COBS run gate. Needs the forge runtime on the classpath both to
/// compile (the emit imports `SceByteBuf`) and to run.
fn run_cobs_vectors_kotlin(dir: &std::path::Path, test_id: &str) -> Result<(), String> {
    if lacks(test_id, "kotlinc") {
        return Ok(());
    }
    if lacks(test_id, "java") {
        return Ok(());
    }
    let jar_path = common::kotlin::forge_runtime_jar("kotlinc", env!("CARGO_TARGET_TMPDIR"));
    let proj_dir = cobs_proj_dir("kt", test_id)?;
    let all_files = generate_files_for_codec_set(
        dir,
        &["algorithm_cobs_encode.scxml"],
        sce_build::generator::Language::Kotlin,
    )?;
    write_flat_emit(&proj_dir, &all_files, "kt").map_err(|e| format!("{test_id}: {e}"))?;

    let cases = cobs_cases(|_, input, want| {
        format!("        Pair(byteArrayOf({input}), byteArrayOf({want})),")
    });
    let driver = format!(
        "// Driver for {test_id}: the emitted COBS encoder against the §4.12\n\
         // reference vectors. Exits non-zero on the first mismatch.\n\
         import com.sce.forge.runtime.AlgorithmResult\n\
         import com.sce.generated.algorithm_cobs_encode.algorithmCobsEncode\n\
         \n\
         fun main() {{\n\
         \x20   val cases = listOf(\n\
         {cases}\n\
         \x20   )\n\
         \x20   for ((i, case) in cases.withIndex()) {{\n\
         \x20       val got = when (val r = algorithmCobsEncode(case.first)) {{\n\
         \x20           is AlgorithmResult.Ok -> r.value\n\
         \x20           is AlgorithmResult.Failed -> null\n\
         \x20       }}\n\
         \x20       if (got == null || !got.contentEquals(case.second)) {{\n\
         \x20           println(\"vector $i: COBS output mismatch\")\n\
         \x20           kotlin.system.exitProcess(1)\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n"
    );
    std::fs::write(proj_dir.join("Driver.kt"), driver)
        .map_err(|e| format!("write Driver.kt: {e}"))?;

    // `-include-runtime` bundles the Kotlin stdlib into the jar. Compiling to
    // a class directory instead leaves `kotlin.Pair` unresolvable at run time,
    // and the alternative — locating `kotlin-stdlib.jar` ourselves — means
    // guessing at an install layout that differs between SDKMAN, the distro
    // package and the runner image. The forge runtime jar is a separate
    // classpath entry because `-include-runtime` bundles only the stdlib.
    let app_jar = proj_dir.join("driver.jar");
    let mut build = common::kotlin::kotlinc("kotlinc");
    build
        .arg("-Werror")
        .arg("-cp")
        .arg(&jar_path)
        .arg("-include-runtime")
        .arg("-d")
        .arg(&app_jar)
        .arg("AlgorithmCobsEncode.kt")
        .arg("Driver.kt");
    run_cobs_driver(build, &proj_dir, test_id, "kotlinc-build")?;

    let classpath = format!("{}:{}", app_jar.display(), jar_path.display());
    let mut run = std::process::Command::new("java");
    run.arg("-cp").arg(&classpath).arg("DriverKt");
    run_cobs_driver(run, &proj_dir, test_id, "kotlin-run")?;

    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

// ── An enum field in a record an algorithm takes and returns ──────────
//
// SCE_FORGE.md §4.12 lets an event-schema document carry an `enum:` field and an
// algorithm take and return that schema as a `record:`. Nothing ran it. Measured
// 2026-10-07, three of the six backends emitted a set that did not build:
//
//   * the event-schema file imported the enum by a module (Python), a package
//     (Kotlin) or an import line (Go) it did not have, because it re-derived the
//     statement from names instead of taking the one `forge_import_identity`
//     writes;
//   * a Go algorithm whose body used an enum-valued conditional named
//     `scealgorithm.Choose` without importing it, because the import followed
//     the `may-fail` flag and not the text.
//
// The shared conformance harness cannot hold an enum field in a record
// (`read_record_fields` has no canonical type for one), so these gates run each
// backend's emit directly, all six against ONE table: a gate that reads its own
// copy of the answer cannot disagree with it.
//
// The documents are the reference policy of SCE_FORGE.md §5.6, which is kept
// under `tests/forge/resources` (`policy_mode`, `policy_settings`,
// `policy_layer`, `policy_strict_needs_limit`) so a reader meets the same files
// this test runs. They are compiled in here and written to a fresh temp
// directory when a gate runs, because a gate removes the directory it generates
// into and that one must never be the resources directory.

const POLICY_MODE_DOC: &str = include_str!("../../tests/forge/resources/policy_mode.scxml");

const POLICY_SETTINGS_DOC: &str = include_str!("../../tests/forge/resources/policy_settings.scxml");

/// The stricter mode wins whatever the mask says; every other field comes from
/// `over` when its mask bit is set and from `base` otherwise. The enum is read in
/// a comparison AND produced by a conditional — the two places a backend can
/// spell an enum differently from a number.
const POLICY_LAYER_DOC: &str = include_str!("../../tests/forge/resources/policy_layer.scxml");

const LAYER_DOC_FILES: &[&str] = &[
    "policy_mode.scxml",
    "policy_settings.scxml",
    "policy_layer.scxml",
];

/// One settings value: `(mode, limit_days, burst, locked)`, mode 0 = relaxed and
/// 1 = strict.
type PolicySettings = (u8, u16, u32, bool);

struct LayerCase {
    base: PolicySettings,
    over: PolicySettings,
    mask: u64,
    want: PolicySettings,
}

/// The shared answer. Each row is worked from the rule in `POLICY_LAYER_DOC`:
/// the mode is `over`'s when `over` is strict and `base`'s otherwise, and a
/// field follows its mask bit (1 = limit_days, 2 = burst, 4 = locked).
const LAYER_CASES: &[LayerCase] = &[
    // over is strict: its mode wins; bits 0 and 1 take over's limit and burst,
    // bit 2 is clear so `locked` stays base's.
    LayerCase {
        base: (0, 7, 50, false),
        over: (1, 30, 10, true),
        mask: 0b011,
        want: (1, 30, 10, false),
    },
    // over is relaxed and the mask is empty: nothing of over's is taken.
    LayerCase {
        base: (0, 7, 50, false),
        over: (0, 30, 10, true),
        mask: 0,
        want: (0, 7, 50, false),
    },
    // base is already strict and over is relaxed: base's mode stays; bit 2 takes
    // over's `locked`.
    LayerCase {
        base: (1, 7, 50, false),
        over: (0, 30, 10, true),
        mask: 0b100,
        want: (1, 7, 50, true),
    },
    // The widest values of each field, and a strict over that zeroes them.
    LayerCase {
        base: (0, 65535, 4_294_967_295, true),
        over: (1, 0, 0, false),
        mask: 0b111,
        want: (1, 0, 0, false),
    },
    // Every mask bit set: all three fields come from over, and the mode keeps
    // base's because over is relaxed. This row is here to spell the largest
    // `uint64` in each language (`u64::MAX`, `18446744073709551615uL`, ...); the
    // rule reads only bits 0 to 2, so it does not tell a narrowed mask apart.
    LayerCase {
        base: (0, 1, 1, false),
        over: (0, 2, 2, true),
        mask: u64::MAX,
        want: (0, 2, 2, true),
    },
];

/// Write `docs` (file name, text) into a fresh temp directory and return it. The
/// caller removes it once its generation pass is done.
fn temp_docs_dir(test_id: &str, docs: &[(&str, &str)]) -> Result<std::path::PathBuf, String> {
    let dir = cobs_proj_dir("temp_docs", test_id)?;
    for (name, text) in docs {
        std::fs::write(dir.join(name), text).map_err(|e| format!("write {name}: {e}"))?;
    }
    Ok(dir)
}

/// The emit of `docs` for `lang`, with the temp documents removed.
fn generate_temp_docs(
    lang: sce_build::generator::Language,
    test_id: &str,
    docs: &[(&str, &str)],
) -> Result<Vec<(String, String)>, String> {
    let dir = temp_docs_dir(test_id, docs)?;
    let names: Vec<&str> = docs.iter().map(|(name, _)| *name).collect();
    let files = generate_files_for_codec_set(&dir, &names, lang);
    let _ = std::fs::remove_dir_all(&dir);
    files
}

/// The three layering documents, in the order they import each other.
fn layer_docs() -> [(&'static str, &'static str); 3] {
    [
        (LAYER_DOC_FILES[0], POLICY_MODE_DOC),
        (LAYER_DOC_FILES[1], POLICY_SETTINGS_DOC),
        (LAYER_DOC_FILES[2], POLICY_LAYER_DOC),
    ]
}

fn layer_docs_dir(test_id: &str) -> Result<std::path::PathBuf, String> {
    temp_docs_dir(test_id, &layer_docs())
}

/// The emit of the three layering documents for `lang`.
fn layer_generate(
    lang: sce_build::generator::Language,
    test_id: &str,
) -> Result<Vec<(String, String)>, String> {
    generate_temp_docs(lang, test_id, &layer_docs())
}

/// The table, one line per row, with each language's own spelling of a row.
fn layer_rows(row: impl Fn(&LayerCase) -> String) -> String {
    LAYER_CASES.iter().map(row).collect::<Vec<_>>().join("\n")
}

fn policy_mode_variant(mode: u8) -> &'static str {
    ["relaxed", "strict"][mode as usize]
}

/// `mode` spelled as a variant of the enum on a backend that writes it
/// `<Enum><sep><Variant>` in PascalCase (`PolicyMode::Strict`).
fn policy_mode_pascal(mode: u8) -> &'static str {
    ["Relaxed", "Strict"][mode as usize]
}

#[test]
fn forge_rust_enum_record_layer_runtime() {
    let test_id = "enum_record_layer_rust";
    let settings = |s: PolicySettings| {
        format!(
            "S {{ mode: PolicyMode::{}, limit_days: {}, burst: {}, locked: {} }}",
            policy_mode_pascal(s.0),
            s.1,
            s.2,
            s.3
        )
    };
    let rows = layer_rows(|c| {
        format!(
            "        ck({}, {}, {}u64, {});",
            settings(c.base),
            settings(c.over),
            c.mask,
            settings(c.want)
        )
    });
    let harness = "#[cfg(test)]\n\
         mod tests {\n\
         \x20   use crate::policy_layer::policy_layer;\n\
         \x20   use crate::policy_mode::PolicyMode;\n\
         \x20   use crate::policy_settings::PolicySettingsPayload as S;\n\
         \n\
         \x20   fn ck(base: S, over: S, mask: u64, want: S) {\n\
         \x20       let got = policy_layer(base, over, mask);\n\
         \x20       assert_eq!(got.mode, want.mode, \"mode\");\n\
         \x20       assert_eq!(got.limit_days, want.limit_days, \"limit_days\");\n\
         \x20       assert_eq!(got.burst, want.burst, \"burst\");\n\
         \x20       assert_eq!(got.locked, want.locked, \"locked\");\n\
         \x20   }\n\
         \n\
         \x20   #[test]\n\
         \x20   fn layering_table() {\n\
         @ROWS@\n\
         \x20   }\n\
         }\n"
    .replace("@ROWS@", &rows);
    let docs = layer_docs_dir(test_id).expect("write the layer documents");
    let result = rustc_test_codec_set_with_extra(
        &docs,
        LAYER_DOC_FILES,
        &[("layer_vectors.rs", &harness)],
        test_id,
    );
    let _ = std::fs::remove_dir_all(&docs);
    result.expect("an algorithm over an enum-field record must compile and match the table");
}

/// A Rust event-schema that imports an enum reaches it as a sibling module,
/// `use super::<snake>;`, the statement every other generated Rust file uses
/// for what it imports. The runtime test above mounts the modules at the crate
/// root, where `use crate::<snake>;` resolves too; a tree that mounts them
/// under a module of its own (`mod static_datamodel { mod schema_item; .. }`,
/// or the conformance harness's `mod fixtures`) resolves only the sibling
/// form, and a crate-root path there was a build failure. Read from the
/// emit, with no compiler, so it holds on a host without `rustc` too.
#[test]
fn forge_rust_event_schema_reaches_its_enum_as_a_sibling() {
    let files = layer_generate(
        sce_build::generator::Language::Rust,
        "enum_record_sibling_rust",
    )
    .expect("generate the layer documents");
    let (_, settings) = files
        .iter()
        .find(|(name, _)| name.ends_with("policy_settings.rs"))
        .unwrap_or_else(|| {
            let names: Vec<&String> = files.iter().map(|(name, _)| name).collect();
            panic!("no policy_settings.rs among {names:?}")
        });
    assert!(
        settings.contains("use super::policy_mode;"),
        "the schema reaches its enum as a sibling:\n{settings}"
    );
    assert!(
        !settings.contains("use crate::"),
        "the schema names nothing from the crate root:\n{settings}"
    );
}

#[test]
fn forge_cpp_enum_record_layer_runtime() {
    let test_id = "enum_record_layer_cpp";
    if lacks(test_id, "g++") {
        return;
    }
    let proj_dir = cobs_proj_dir("cpp", test_id).expect("project dir");
    let all_files = layer_generate(sce_build::generator::Language::Cpp, test_id)
        .expect("generate the layer documents");
    write_flat_emit(&proj_dir, &all_files, "h").expect("write the emit");

    let settings = |s: PolicySettings| {
        format!(
            "{{M::{}, {}, {}u, {}}}",
            policy_mode_pascal(s.0),
            s.1,
            s.2,
            s.3
        )
    };
    let rows = layer_rows(|c| {
        format!(
            "    {{{}, {}, {}ull, {}}},",
            settings(c.base),
            settings(c.over),
            c.mask,
            settings(c.want)
        )
    });
    let driver = "#include \"policy_layer.h\"\n\
         #include <cstdint>\n\
         #include <cstdio>\n\
         \n\
         using S = SCE::Generated::PolicySettings::PolicySettingsPayload;\n\
         using M = SCE::Generated::PolicyMode::PolicyMode;\n\
         \n\
         struct Row { S base; S over; std::uint64_t mask; S want; };\n\
         \n\
         int main() {\n\
         \x20   const Row rows[] = {\n\
         @ROWS@\n\
         \x20   };\n\
         \x20   int i = 0;\n\
         \x20   for (const Row& r : rows) {\n\
         \x20       const S got = SCE::Generated::PolicyLayer::policy_layer(r.base, r.over, r.mask);\n\
         \x20       if (got.mode != r.want.mode || got.limitDays != r.want.limitDays ||\n\
         \x20           got.burst != r.want.burst || got.locked != r.want.locked) {\n\
         \x20           std::printf(\"row %d: layering mismatch\\n\", i);\n\
         \x20           return 1;\n\
         \x20       }\n\
         \x20       ++i;\n\
         \x20   }\n\
         \x20   return 0;\n\
         }\n"
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("driver.cpp"), driver).expect("write driver.cpp");

    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("g++");
    build
        .arg("-std=c++20")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.cpp");
    run_cobs_driver(build, &proj_dir, test_id, "g++-build").expect("the emit must compile");
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "cpp-run",
    )
    .expect("the emit must match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_c11_enum_record_layer_runtime() {
    let test_id = "enum_record_layer_c11";
    if lacks(test_id, "gcc") {
        return;
    }
    let proj_dir = cobs_proj_dir("c11", test_id).expect("project dir");
    let all_files = layer_generate(sce_build::generator::Language::C11, test_id)
        .expect("generate the layer documents");
    write_flat_emit(&proj_dir, &all_files, "h").expect("write the emit");

    let settings = |s: PolicySettings| {
        format!(
            "{{ .mode = POLICY_MODE_{}, .limitDays = {}, .burst = {}u, .locked = {} }}",
            policy_mode_variant(s.0).to_uppercase(),
            s.1,
            s.2,
            s.3
        )
    };
    let rows = layer_rows(|c| {
        format!(
            "    {{ {}, {}, {}ull, {} }},",
            settings(c.base),
            settings(c.over),
            c.mask,
            settings(c.want)
        )
    });
    let driver = "#include \"policy_layer.h\"\n\
         #include <stdio.h>\n\
         \n\
         typedef struct {\n\
         \x20   PolicySettingsPayload_t base;\n\
         \x20   PolicySettingsPayload_t over;\n\
         \x20   uint64_t mask;\n\
         \x20   PolicySettingsPayload_t want;\n\
         } row_t;\n\
         \n\
         int main(void) {\n\
         \x20   static const row_t rows[] = {\n\
         @ROWS@\n\
         \x20   };\n\
         \x20   for (size_t i = 0; i < sizeof(rows) / sizeof(rows[0]); ++i) {\n\
         \x20       PolicySettingsPayload_t got;\n\
         \x20       policy_layer(&rows[i].base, &rows[i].over, rows[i].mask, &got);\n\
         \x20       if (got.mode != rows[i].want.mode || got.limitDays != rows[i].want.limitDays ||\n\
         \x20           got.burst != rows[i].want.burst || got.locked != rows[i].want.locked) {\n\
         \x20           printf(\"row %zu: layering mismatch\\n\", i);\n\
         \x20           return 1;\n\
         \x20       }\n\
         \x20   }\n\
         \x20   return 0;\n\
         }\n"
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("driver.c"), driver).expect("write driver.c");

    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("gcc");
    build
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-pedantic")
        .arg("-Werror")
        .args(c11_include_args().expect("the C11 runtime include directories"))
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.c");
    run_cobs_driver(build, &proj_dir, test_id, "gcc-build").expect("the emit must compile");
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "c11-run",
    )
    .expect("the emit must match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_go_enum_record_layer_runtime() {
    let test_id = "enum_record_layer_go";
    if lacks(test_id, "go") {
        return;
    }
    let proj_dir = cobs_proj_dir("go", test_id).expect("project dir");
    let all_files = layer_generate(sce_build::generator::Language::Go, test_id)
        .expect("generate the layer documents");

    // One package per directory, named by the file's stem (the layout
    // `compile_codec_set_go` and the cobs gate use).
    let mut seen = std::collections::HashSet::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        if path.extension().and_then(|e| e.to_str()) != Some("go") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("a file stem");
        if !seen.insert(stem.to_string()) {
            continue;
        }
        let pkg_dir = proj_dir.join(stem);
        std::fs::create_dir_all(&pkg_dir).expect("mkdir package");
        std::fs::write(
            pkg_dir.join(path.file_name().expect("a file name")),
            content,
        )
        .expect("write package file");
    }
    assert_eq!(
        seen.len(),
        3,
        "mode, settings and merge each emit a package"
    );

    let runtime_path =
        backend_runtime_dir("backends/go/forge-runtime").expect("the Go forge runtime");
    let go_mod = format!(
        "module {GOLDEN_GO_MODULE_PREFIX}\n\
         \n\
         go 1.23.0\n\
         \n\
         require github.com/newmassrael/sce-forge-runtime v0.0.0\n\
         \n\
         replace github.com/newmassrael/sce-forge-runtime => {}\n",
        runtime_path.display(),
    );
    std::fs::write(proj_dir.join("go.mod"), go_mod).expect("write go.mod");

    let settings = |s: PolicySettings| {
        format!(
            "lset.PolicySettingsPayload{{Mode: lmode.PolicyMode{}, LimitDays: {}, Burst: {}, Locked: {}}}",
            policy_mode_pascal(s.0),
            s.1,
            s.2,
            s.3
        )
    };
    let rows = layer_rows(|c| {
        format!(
            "\t\t{{{}, {}, {}, {}}},",
            settings(c.base),
            settings(c.over),
            c.mask,
            settings(c.want)
        )
    });
    let driver = "package main\n\
         \n\
         import (\n\
         \t\"fmt\"\n\
         \t\"os\"\n\
         \n\
         \tlmerge \"@PREFIX@/policy_layer\"\n\
         \tlmode \"@PREFIX@/policy_mode\"\n\
         \tlset \"@PREFIX@/policy_settings\"\n\
         )\n\
         \n\
         type row struct {\n\
         \tbase, over lset.PolicySettingsPayload\n\
         \tmask       uint64\n\
         \twant       lset.PolicySettingsPayload\n\
         }\n\
         \n\
         func main() {\n\
         \trows := []row{\n\
         @ROWS@\n\
         \t}\n\
         \tfor i, r := range rows {\n\
         \t\tif got := lmerge.PolicyLayer(r.base, r.over, r.mask); got != r.want {\n\
         \t\t\tfmt.Printf(\"row %d: got %+v want %+v\\n\", i, got, r.want)\n\
         \t\t\tos.Exit(1)\n\
         \t\t}\n\
         \t}\n\
         }\n"
    .replace("@PREFIX@", GOLDEN_GO_MODULE_PREFIX)
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("main.go"), driver).expect("write main.go");

    let mut run = std::process::Command::new("go");
    run.arg("run").arg(".");
    run_cobs_driver(run, &proj_dir, test_id, "go-run")
        .expect("the emit must compile and match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_python_enum_record_layer_runtime() {
    let test_id = "enum_record_layer_python";
    if lacks(test_id, "python3") {
        return;
    }
    let proj_dir = cobs_proj_dir("py", test_id).expect("project dir");
    let all_files = layer_generate(sce_build::generator::Language::Python, test_id)
        .expect("generate the layer documents");

    // The emit imports its siblings with `from . import ...`, so it is a
    // package. `py_compile` would pass a file that names a module it does not
    // have; only importing it says whether it does.
    let pkg_dir = proj_dir.join("pkg");
    std::fs::create_dir_all(&pkg_dir).expect("mkdir pkg");
    std::fs::write(pkg_dir.join("__init__.py"), "").expect("write __init__.py");
    write_flat_emit(&pkg_dir, &all_files, "py").expect("write the emit");

    let settings = |s: PolicySettings| {
        format!(
            "S(PolicyMode.{}, {}, {}, {})",
            policy_mode_variant(s.0).to_uppercase(),
            s.1,
            s.2,
            if s.3 { "True" } else { "False" }
        )
    };
    let rows = layer_rows(|c| {
        format!(
            "    ({}, {}, {}, {}),",
            settings(c.base),
            settings(c.over),
            c.mask,
            settings(c.want)
        )
    });
    let driver = "import sys\n\
         \n\
         from pkg.policy_layer import policy_layer\n\
         from pkg.policy_mode import PolicyMode\n\
         from pkg.policy_settings import PolicySettingsPayload as S\n\
         \n\
         ROWS = [\n\
         @ROWS@\n\
         ]\n\
         \n\
         for i, (base, over, mask, want) in enumerate(ROWS):\n\
         \x20   got = policy_layer(base, over, mask)\n\
         \x20   if got != want:\n\
         \x20       print(f\"row {i}: got {got} want {want}\")\n\
         \x20       sys.exit(1)\n"
        .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("driver.py"), driver).expect("write driver.py");

    let mut run = std::process::Command::new("python3");
    run.arg("-W").arg("error").arg("driver.py");
    run_cobs_driver(run, &proj_dir, test_id, "python-run")
        .expect("the emit must import and match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_kotlin_enum_record_layer_runtime() {
    let test_id = "enum_record_layer_kotlin";
    if lacks(test_id, "kotlinc") {
        return;
    }
    if lacks(test_id, "java") {
        return;
    }
    let proj_dir = cobs_proj_dir("kt", test_id).expect("project dir");
    let all_files = layer_generate(sce_build::generator::Language::Kotlin, test_id)
        .expect("generate the layer documents");
    let written = write_flat_emit(&proj_dir, &all_files, "kt").expect("write the emit");

    let settings = |s: PolicySettings| {
        format!(
            "settings(PolicyMode.{}, {}, {}L, {})",
            policy_mode_variant(s.0).to_uppercase(),
            s.1,
            s.2,
            s.3
        )
    };
    let rows = layer_rows(|c| {
        format!(
            "        Row({}, {}, {}uL, {}),",
            settings(c.base),
            settings(c.over),
            c.mask,
            settings(c.want)
        )
    });
    let driver = "import com.sce.generated.policy_layer.policyLayer\n\
         import com.sce.generated.policy_mode.PolicyMode\n\
         import com.sce.generated.policy_settings.PolicySettingsPayload\n\
         \n\
         class Row(\n\
         \x20   val base: PolicySettingsPayload,\n\
         \x20   val over: PolicySettingsPayload,\n\
         \x20   val mask: ULong,\n\
         \x20   val want: PolicySettingsPayload,\n\
         )\n\
         \n\
         fun settings(mode: PolicyMode, limitDays: Int, burst: Long, locked: Boolean) =\n\
         \x20   PolicySettingsPayload(mode, limitDays.toUShort(), burst.toUInt(), locked)\n\
         \n\
         fun main() {\n\
         \x20   val rows = listOf(\n\
         @ROWS@\n\
         \x20   )\n\
         \x20   for ((i, r) in rows.withIndex()) {\n\
         \x20       val got = policyLayer(r.base, r.over, r.mask)\n\
         \x20       if (got != r.want) {\n\
         \x20           println(\"row $i: got $got want ${r.want}\")\n\
         \x20           kotlin.system.exitProcess(1)\n\
         \x20       }\n\
         \x20   }\n\
         }\n"
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("Driver.kt"), driver).expect("write Driver.kt");

    // `-include-runtime` bundles the Kotlin stdlib so the jar runs on its own;
    // see `run_cobs_vectors_kotlin`. This emit imports nothing of the forge
    // runtime, so no runtime jar is needed.
    let app_jar = proj_dir.join("driver.jar");
    let mut build = common::kotlin::kotlinc("kotlinc");
    build
        .arg("-Werror")
        .arg("-include-runtime")
        .arg("-d")
        .arg(&app_jar);
    for name in &written {
        build.arg(name);
    }
    build.arg("Driver.kt");
    run_cobs_driver(build, &proj_dir, test_id, "kotlinc-build").expect("the emit must compile");

    let mut run = std::process::Command::new("java");
    run.arg("-cp").arg(&app_jar).arg("DriverKt");
    run_cobs_driver(run, &proj_dir, test_id, "kotlin-run").expect("the emit must match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

// ── A validator that takes an enum and reads it in a cross-field rule ──
//
// The same enum path as the layering gates above, through the other kind that
// reads an enum: SCE_FORGE.md §4.7's `sce:plausibility` names an `enum:` input
// and compares it to a variant. Measured 2026-10-08 it builds and agrees on all
// six backends, so this is a guard and not a repair: the enum import of a
// validator is written by a different emitter than an event-schema's, and the
// shared harness cannot hold an enum input either.

const POLICY_STRICT_NEEDS_LIMIT_DOC: &str =
    include_str!("../../tests/forge/resources/policy_strict_needs_limit.scxml");

fn limit_docs() -> [(&'static str, &'static str); 2] {
    [
        ("policy_mode.scxml", POLICY_MODE_DOC),
        (
            "policy_strict_needs_limit.scxml",
            POLICY_STRICT_NEEDS_LIMIT_DOC,
        ),
    ]
}

struct LimitCase {
    mode: u8,
    limit_days: u16,
    valid: bool,
    reason: &'static str,
}

/// The shared answer. The range is checked before the cross-field rule, so a
/// strict mode with an out-of-range limit reports the range.
const LIMIT_CASES: &[LimitCase] = &[
    LimitCase {
        mode: 1,
        limit_days: 0,
        valid: false,
        reason: "plausibility_failed",
    },
    LimitCase {
        mode: 1,
        limit_days: 5,
        valid: true,
        reason: "",
    },
    LimitCase {
        mode: 0,
        limit_days: 0,
        valid: true,
        reason: "",
    },
    LimitCase {
        mode: 0,
        limit_days: 400,
        valid: false,
        reason: "limit_days_out_of_range",
    },
    LimitCase {
        mode: 1,
        limit_days: 400,
        valid: false,
        reason: "limit_days_out_of_range",
    },
    LimitCase {
        mode: 1,
        limit_days: 365,
        valid: true,
        reason: "",
    },
    LimitCase {
        mode: 0,
        limit_days: 365,
        valid: true,
        reason: "",
    },
];

fn limit_rows(row: impl Fn(&LimitCase) -> String) -> String {
    LIMIT_CASES.iter().map(row).collect::<Vec<_>>().join("\n")
}

#[test]
fn forge_rust_enum_validator_runtime() {
    let test_id = "enum_validator_rust";
    let rows = limit_rows(|c| {
        format!(
            "        ck(PolicyMode::{}, {}, {}, \"{}\");",
            policy_mode_pascal(c.mode),
            c.limit_days,
            c.valid,
            c.reason
        )
    });
    let harness = "#[cfg(test)]\n\
         mod tests {\n\
         \x20   use crate::policy_mode::PolicyMode;\n\
         \x20   use crate::policy_strict_needs_limit::PolicyStrictNeedsLimit;\n\
         \n\
         \x20   fn ck(mode: PolicyMode, limit_days: u16, valid: bool, reason: &str) {\n\
         \x20       let got = PolicyStrictNeedsLimit::new().validate(mode, limit_days);\n\
         \x20       assert_eq!(got.valid, valid, \"valid for ({mode:?}, {limit_days})\");\n\
         \x20       assert_eq!(got.reason, reason, \"reason for ({mode:?}, {limit_days})\");\n\
         \x20   }\n\
         \n\
         \x20   #[test]\n\
         \x20   fn limit_table() {\n\
         @ROWS@\n\
         \x20   }\n\
         }\n"
    .replace("@ROWS@", &rows);
    let docs = temp_docs_dir(test_id, &limit_docs()).expect("write the validator documents");
    let names: Vec<&str> = limit_docs().iter().map(|(name, _)| *name).collect();
    let result =
        rustc_test_codec_set_with_extra(&docs, &names, &[("limit_vectors.rs", &harness)], test_id);
    let _ = std::fs::remove_dir_all(&docs);
    result.expect("a validator over an enum input must compile and match the table");
}

#[test]
fn forge_cpp_enum_validator_runtime() {
    let test_id = "enum_validator_cpp";
    if lacks(test_id, "g++") {
        return;
    }
    let proj_dir = cobs_proj_dir("cpp", test_id).expect("project dir");
    let all_files = generate_temp_docs(sce_build::generator::Language::Cpp, test_id, &limit_docs())
        .expect("generate the validator documents");
    write_flat_emit(&proj_dir, &all_files, "h").expect("write the emit");

    let rows = limit_rows(|c| {
        format!(
            "    ck(M::{}, {}, {}, \"{}\");",
            policy_mode_pascal(c.mode),
            c.limit_days,
            c.valid,
            c.reason
        )
    });
    let driver = "#include \"policy_strict_needs_limit.h\"\n\
         #include <cstdint>\n\
         #include <cstdio>\n\
         #include <string>\n\
         \n\
         using M = SCE::Generated::PolicyMode::PolicyMode;\n\
         \n\
         static int failures = 0;\n\
         \n\
         static void ck(M mode, std::uint16_t limit_days, bool valid, const std::string& reason) {\n\
         \x20   SCE::Generated::PolicyStrictNeedsLimit::PolicyStrictNeedsLimit v;\n\
         \x20   const auto got = v.validate(mode, limit_days);\n\
         \x20   if (got.valid != valid || std::string(got.reason) != reason) {\n\
         \x20       std::printf(\"FAIL (%d, %u)\\n\", static_cast<int>(mode), static_cast<unsigned>(limit_days));\n\
         \x20       ++failures;\n\
         \x20   }\n\
         }\n\
         \n\
         int main() {\n\
         @ROWS@\n\
         \x20   return failures ? 1 : 0;\n\
         }\n"
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("driver.cpp"), driver).expect("write driver.cpp");

    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("g++");
    build
        .arg("-std=c++20")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.cpp");
    run_cobs_driver(build, &proj_dir, test_id, "g++-build").expect("the emit must compile");
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "cpp-run",
    )
    .expect("the emit must match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_c11_enum_validator_runtime() {
    let test_id = "enum_validator_c11";
    if lacks(test_id, "gcc") {
        return;
    }
    let proj_dir = cobs_proj_dir("c11", test_id).expect("project dir");
    let all_files = generate_temp_docs(sce_build::generator::Language::C11, test_id, &limit_docs())
        .expect("generate the validator documents");
    write_flat_emit(&proj_dir, &all_files, "h").expect("write the emit");

    let rows = limit_rows(|c| {
        format!(
            "    ck(POLICY_MODE_{}, {}, {}, \"{}\");",
            policy_mode_variant(c.mode).to_uppercase(),
            c.limit_days,
            c.valid,
            c.reason
        )
    });
    let driver = "#include \"policy_strict_needs_limit.h\"\n\
         #include <stdio.h>\n\
         #include <string.h>\n\
         \n\
         static int failures = 0;\n\
         \n\
         static void ck(PolicyMode_t mode, uint16_t limit_days, bool valid, const char *reason) {\n\
         \x20   policy_strict_needs_limit_result_t got = policy_strict_needs_limit_validate(mode, limit_days);\n\
         \x20   if (got.valid != valid || strcmp(got.reason, reason) != 0) {\n\
         \x20       printf(\"FAIL (%d, %u)\\n\", (int)mode, (unsigned)limit_days);\n\
         \x20       ++failures;\n\
         \x20   }\n\
         }\n\
         \n\
         int main(void) {\n\
         @ROWS@\n\
         \x20   return failures ? 1 : 0;\n\
         }\n"
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("driver.c"), driver).expect("write driver.c");

    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("gcc");
    build
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-pedantic")
        .arg("-Werror")
        .args(c11_include_args().expect("the C11 runtime include directories"))
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.c");
    run_cobs_driver(build, &proj_dir, test_id, "gcc-build").expect("the emit must compile");
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "c11-run",
    )
    .expect("the emit must match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_go_enum_validator_runtime() {
    let test_id = "enum_validator_go";
    if lacks(test_id, "go") {
        return;
    }
    let proj_dir = cobs_proj_dir("go", test_id).expect("project dir");
    let all_files = generate_temp_docs(sce_build::generator::Language::Go, test_id, &limit_docs())
        .expect("generate the validator documents");

    let mut seen = std::collections::HashSet::new();
    for (filename, content) in &all_files {
        let path = std::path::Path::new(filename);
        if path.extension().and_then(|e| e.to_str()) != Some("go") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("a file stem");
        if !seen.insert(stem.to_string()) {
            continue;
        }
        let pkg_dir = proj_dir.join(stem);
        std::fs::create_dir_all(&pkg_dir).expect("mkdir package");
        std::fs::write(
            pkg_dir.join(path.file_name().expect("a file name")),
            content,
        )
        .expect("write package file");
    }
    assert_eq!(seen.len(), 2, "mode and validator each emit a package");

    // An enum answers a number it declares as the runtime's optional value
    // (docs/adr/0055, section 5), so its package needs the forge runtime.
    let runtime_path =
        backend_runtime_dir("backends/go/forge-runtime").expect("the Go forge runtime");
    std::fs::write(
        proj_dir.join("go.mod"),
        format!(
            "module {GOLDEN_GO_MODULE_PREFIX}\n\
             \n\
             go 1.23.0\n\
             \n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\
             \n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            runtime_path.display(),
        ),
    )
    .expect("write go.mod");

    let rows = limit_rows(|c| {
        format!(
            "\tck(lmode.PolicyMode{}, {}, {}, \"{}\")",
            policy_mode_pascal(c.mode),
            c.limit_days,
            c.valid,
            c.reason
        )
    });
    let driver = "package main\n\
         \n\
         import (\n\
         \t\"fmt\"\n\
         \t\"os\"\n\
         \n\
         \tlmode \"@PREFIX@/policy_mode\"\n\
         \tvmod \"@PREFIX@/policy_strict_needs_limit\"\n\
         )\n\
         \n\
         func main() {\n\
         \tfailures := 0\n\
         \tck := func(m lmode.PolicyMode, l uint16, valid bool, reason string) {\n\
         \t\tgot := vmod.NewPolicyStrictNeedsLimit().Validate(m, l)\n\
         \t\tif got.Valid != valid || got.Reason != reason {\n\
         \t\t\tfmt.Printf(\"FAIL (%v, %d): got %v/%q\\n\", m, l, got.Valid, got.Reason)\n\
         \t\t\tfailures++\n\
         \t\t}\n\
         \t}\n\
         @ROWS@\n\
         \tif failures != 0 {\n\
         \t\tos.Exit(1)\n\
         \t}\n\
         }\n"
    .replace("@PREFIX@", GOLDEN_GO_MODULE_PREFIX)
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("main.go"), driver).expect("write main.go");

    let mut run = std::process::Command::new("go");
    run.arg("run").arg(".");
    run_cobs_driver(run, &proj_dir, test_id, "go-run")
        .expect("the emit must compile and match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_python_enum_validator_runtime() {
    let test_id = "enum_validator_python";
    if lacks(test_id, "python3") {
        return;
    }
    let proj_dir = cobs_proj_dir("py", test_id).expect("project dir");
    let all_files = generate_temp_docs(
        sce_build::generator::Language::Python,
        test_id,
        &limit_docs(),
    )
    .expect("generate the validator documents");

    let pkg_dir = proj_dir.join("pkg");
    std::fs::create_dir_all(&pkg_dir).expect("mkdir pkg");
    std::fs::write(pkg_dir.join("__init__.py"), "").expect("write __init__.py");
    write_flat_emit(&pkg_dir, &all_files, "py").expect("write the emit");

    let rows = limit_rows(|c| {
        format!(
            "ck(PolicyMode.{}, {}, {}, \"{}\")",
            policy_mode_variant(c.mode).to_uppercase(),
            c.limit_days,
            if c.valid { "True" } else { "False" },
            c.reason
        )
    });
    let driver = "import sys\n\
         \n\
         from pkg.policy_mode import PolicyMode\n\
         from pkg.policy_strict_needs_limit import PolicyStrictNeedsLimit\n\
         \n\
         failures = 0\n\
         \n\
         \n\
         def ck(mode, limit_days, valid, reason):\n\
         \x20   global failures\n\
         \x20   got = PolicyStrictNeedsLimit().validate(mode, limit_days)\n\
         \x20   if got.valid != valid or got.reason != reason:\n\
         \x20       print(f\"FAIL ({mode}, {limit_days}): got {got}\")\n\
         \x20       failures += 1\n\
         \n\
         \n\
         @ROWS@\n\
         sys.exit(1 if failures else 0)\n"
        .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("driver.py"), driver).expect("write driver.py");

    let mut run = std::process::Command::new("python3");
    run.arg("-W").arg("error").arg("driver.py");
    run_cobs_driver(run, &proj_dir, test_id, "python-run")
        .expect("the emit must import and match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_kotlin_enum_validator_runtime() {
    let test_id = "enum_validator_kotlin";
    if lacks(test_id, "kotlinc") {
        return;
    }
    if lacks(test_id, "java") {
        return;
    }
    let proj_dir = cobs_proj_dir("kt", test_id).expect("project dir");
    let all_files = generate_temp_docs(
        sce_build::generator::Language::Kotlin,
        test_id,
        &limit_docs(),
    )
    .expect("generate the validator documents");
    let written = write_flat_emit(&proj_dir, &all_files, "kt").expect("write the emit");

    let rows = limit_rows(|c| {
        format!(
            "    ck(PolicyMode.{}, {}, {}, \"{}\")",
            policy_mode_variant(c.mode).to_uppercase(),
            c.limit_days,
            c.valid,
            c.reason
        )
    });
    let driver = "import com.sce.generated.policy_mode.PolicyMode\n\
         import com.sce.generated.policy_strict_needs_limit.PolicyStrictNeedsLimit\n\
         \n\
         var failures = 0\n\
         \n\
         fun ck(mode: PolicyMode, limitDays: Int, valid: Boolean, reason: String) {\n\
         \x20   val got = PolicyStrictNeedsLimit().validate(mode, limitDays.toUShort())\n\
         \x20   if (got.valid != valid || got.reason != reason) {\n\
         \x20       println(\"FAIL ($mode, $limitDays): got ${got.valid}/${got.reason}\")\n\
         \x20       failures++\n\
         \x20   }\n\
         }\n\
         \n\
         fun main() {\n\
         @ROWS@\n\
         \x20   if (failures != 0) kotlin.system.exitProcess(1)\n\
         }\n"
    .replace("@ROWS@", &rows);
    std::fs::write(proj_dir.join("Driver.kt"), driver).expect("write Driver.kt");

    let app_jar = proj_dir.join("driver.jar");
    let mut build = common::kotlin::kotlinc("kotlinc");
    build
        .arg("-Werror")
        .arg("-include-runtime")
        .arg("-d")
        .arg(&app_jar);
    for name in &written {
        build.arg(name);
    }
    build.arg("Driver.kt");
    run_cobs_driver(build, &proj_dir, test_id, "kotlinc-build").expect("the emit must compile");

    let mut run = std::process::Command::new("java");
    run.arg("-cp").arg(&app_jar).arg("DriverKt");
    run_cobs_driver(run, &proj_dir, test_id, "kotlin-run").expect("the emit must match the table");
    let _ = std::fs::remove_dir_all(&proj_dir);
}

#[test]
fn forge_codec_length_ref_uint16_le_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_le",
        sce_build::generator::Language::Cpp,
    );
}

#[test]
fn forge_codec_length_ref_uint16_le_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_le",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_length_ref_uint16_le_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_le",
        sce_build::generator::Language::Go,
    );
}

#[test]
fn forge_codec_length_ref_uint16_le_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_le",
        sce_build::generator::Language::Python,
    );
}

#[test]
fn forge_codec_fixed_after_lengthref_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_fixed_after_lengthref",
        sce_build::generator::Language::Cpp,
    );
}

#[test]
fn forge_codec_fixed_after_lengthref_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_fixed_after_lengthref",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_fixed_after_lengthref_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_fixed_after_lengthref",
        sce_build::generator::Language::Go,
    );
}

#[test]
fn forge_codec_fixed_after_lengthref_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_fixed_after_lengthref",
        sce_build::generator::Language::Python,
    );
}

// Runtime round-trip gate: compile + execute the generated codec and
// its `<sce:test-vector>`-driven sidecar. With the pre-fix positional
// emit, encode placed `crc32` ahead of `payload` and decode read it at
// the constant offset 4 — every vector here carries `payload_len != 1`,
// so a constant offset-4 read cannot coincidentally round-trip.
#[test]
fn forge_codec_fixed_after_lengthref_round_trip_runtime() {
    rustc_test_codec_set(
        &resource_dir(),
        &["codec_fixed_after_lengthref.scxml"],
        "fixed_after_lengthref_round_trip",
    )
    .expect("fixed-field-after-length-ref codec must round-trip via cargo test");
}

// The byte-compared C11 golden does not prove the header compiles; the
// streaming branch emits per-field `peek`/`advance` locals that a stale
// positional emit would not. Compile it under gcc -Werror so an unused
// or shadowed local is caught here, not downstream on the MCU.
#[test]
fn forge_codec_fixed_after_lengthref_c11_compiles() {
    compile_codec_set_c11(
        &resource_dir(),
        &["codec_fixed_after_lengthref.scxml"],
        "fixed_after_lengthref_c11",
    )
    .expect("fixed-field-after-length-ref C11 codec must compile under gcc -Werror");
}

// Counterpart to the length-ref case: a `tail` payload consumes the rest
// of the frame, so a field declared after it is unreachable. Unlike a
// bounded length-ref (routed to the streaming path), this layout is never
// well-formed and is rejected at parse time. Inline SCXML keeps the
// malformed shape out of the fixture corpus.
#[test]
fn forge_codec_field_after_tail_rejected() {
    let scxml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="codec_field_after_tail">
  <datamodel>
    <sce:field id="header"  sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="tail" sce:max-size="32"/>
    <sce:field id="crc"     sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric("codec_field_after_tail"),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("a fixed field after a tail field must be rejected at parse time"),
        Err(e) => format!("{e:?}"),
    };
    assert!(
        err.contains("tail") && err.contains("last read of the codec"),
        "rejection must explain the tail-must-be-last rule; got: {err}"
    );
}

#[test]
fn forge_codec_length_ref_uint16_be_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_be",
        sce_build::generator::Language::Cpp,
    );
}

#[test]
fn forge_codec_length_ref_uint16_be_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_be",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_length_ref_uint16_be_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_be",
        sce_build::generator::Language::Go,
    );
}

#[test]
fn forge_codec_length_ref_uint16_be_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint16_be",
        sce_build::generator::Language::Python,
    );
}

#[test]
fn forge_codec_length_ref_uint32_le_cpp_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint32_le",
        sce_build::generator::Language::Cpp,
    );
}

#[test]
fn forge_codec_length_ref_uint32_le_kotlin_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint32_le",
        sce_build::generator::Language::Kotlin,
    );
}

#[test]
fn forge_codec_length_ref_uint32_le_go_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint32_le",
        sce_build::generator::Language::Go,
    );
}

#[test]
fn forge_codec_length_ref_uint32_le_python_no_sidecar_until_closure() {
    assert_no_codec_sidecar_until_closure(
        "codec_length_ref_uint32_le",
        sce_build::generator::Language::Python,
    );
}

// Runtime round-trip gate: actually execute the sidecar `#[test]`
// functions via `cargo test`, not just byte-compare their source.
// This is the load-bearing assertion that the simple-path
// let-binding refactor fixes the multi-byte fold — the 256-byte
// test vector in each fixture would have round-tripped to a 0- or
// 1-byte payload under the pre-refactor `raw[len_off]` emit, so
// passing this gate is the runtime proof. One test compiles +
// runs all 3 fixtures together to amortise the cargo build cost.

#[test]
fn forge_codec_length_ref_multibyte_round_trip_runtime() {
    rustc_test_codec_set(
        &resource_dir(),
        &[
            "codec_length_ref_uint16_le.scxml",
            "codec_length_ref_uint16_be.scxml",
            "codec_length_ref_uint32_le.scxml",
        ],
        "length_ref_multibyte_round_trip",
    )
    .expect("multi-byte length-ref fixtures must round-trip via cargo test");
}

/// `sce:max-size` is part of the field's value type, a bound on the wire
/// (docs/adr/0077 §1); the storage profile sizes its storage from it. Two
/// end-to-end guards against `codec_tail` (`sce:max-size="32"`), compiled in
/// the `default = ["alloc"]` temp crate (the AP profile downstream consumers
/// ship):
///   1. decode path — a tail of 32 bytes decodes and its owned form carries
///      all 32; a tail of 33 is refused with `LengthOutOfRange`, the error a
///      byte length outside its bound is refused with on every backend
///      (docs/adr/0077 §4), and not with `NeedMoreBytes`, which would tell a
///      streaming caller to wait for bytes that cannot help.
///   2. hand-assemble path — build `CodecTailOwned` by hand (the encode-side
///      builder pattern), constructing the `payload` field through
///      `Bounded::from_slice`, the bounds' door (docs/adr/0077 §3). The
///      container and its `N` infer from the field's
///      `Bounded<S::Bytes<32>, 32>` type with NO turbofish and NO hardcoded
///      cap, so a builder never duplicates the SCXML `sce:max-size` SSOT; and
///      bytes past the bound are refused there with `LengthOutOfRange`.
#[test]
fn forge_codec_tail_is_held_to_its_bound_and_its_owned_cap_infers() {
    const HARNESS: &str = r#"// Injected by forge_codec_tail_is_held_to_its_bound_and_its_owned_cap_infers.
#[cfg(test)]
mod tests {
    use crate::codec_tail::{CodecTail, CodecTailOwned};
    use ::sce_forge_runtime::codec::{Bounded, CodecError, SceCursor};

    fn frame(payload: usize) -> Vec<u8> {
        // msg_id, status, then the payload.
        let mut frame = vec![0x01u8, 0x02];
        frame.extend(std::iter::repeat(0xABu8).take(payload));
        frame
    }

    #[test]
    fn a_tail_at_its_bound_decodes_and_one_past_it_is_refused() {
        let at = frame(32);
        let mut cursor = SceCursor::new(&at);
        let view = CodecTail::decode(&mut cursor).expect("a tail of max-size bytes decodes");
        assert_eq!(view.payload.len(), 32);
        let owned = view.try_into_owned().expect("a value within its bound projects");
        assert_eq!(owned.payload.len(), 32);
        assert!(owned.payload.iter().all(|&b| b == 0xAB));

        let past = frame(33);
        let mut cursor = SceCursor::new(&past);
        assert_eq!(
            CodecTail::decode(&mut cursor).err(),
            Some(CodecError::LengthOutOfRange),
            "a tail one byte past max-size is not a frame of the document"
        );
    }

    #[test]
    fn tail_owned_hand_assembled_infers_cap() {
        // Encode-side builder: assemble the owned struct by hand and build
        // the bytes field through its bounds' door. The container and the
        // bounds infer from the field's `Bounded<S::Bytes<32>, 32>` type — no
        // turbofish, no duplicated cap (docs/adr/0077 §3).
        //
        // The binding names the storage profile (bare `CodecTailOwned` = the
        // build's default). A hand-assembled value must: its fields reach the
        // profile only through `S::Bytes<N>`, and an associated type cannot be
        // run backwards to recover `S` from a value. Saying it once on the
        // binding is what then lets `N` infer with no turbofish.
        let data = [0xCDu8; 30];
        let owned: CodecTailOwned = CodecTailOwned {
            msg_id: 7,
            status: 9,
            payload: Bounded::from_slice(&data).expect("within the bound"),
        };
        assert_eq!(owned.payload.as_bytes().len(), 30);
        assert_eq!(owned.payload.as_bytes(), b"\xcd".repeat(30).as_slice());
        // Bytes past the bound are refused where the value is built, with the
        // error a decode of them gives.
        assert_eq!(
            Bounded::<<::sce_forge_runtime::codec::DefaultStorage as ::sce_forge_runtime::codec::HoldsBytes<crate::codec_tail::CodecTailPayloadField>>::Bytes, 32>::from_slice(&[0u8; 33]).err(),
            Some(CodecError::LengthOutOfRange)
        );
        // Re-borrow + encode round-trips through the borrowed view.
        let borrowed = owned.as_borrowed();
        assert_eq!(borrowed.payload.len(), 30);
        let bytes = borrowed.encode_to_vec();
        assert_eq!(bytes.len(), 32);
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(CodecTail::decode(&mut cursor).expect("re-decodes").payload.len(), 30);
    }
}
"#;
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        &["codec_tail.scxml"],
        &[("owned_bounded.rs", HARNESS)],
        "codec_owned_bounded_alloc",
    )
    .expect("a tail must be held to its bound, and its owned cap must infer");
}

/// SCE Forge — the storage profile must be pinned for `N` to infer.
///
/// Sibling of `tail_owned_hand_assembled_infers_cap` above, which shows
/// that `SceBytes::from_slice(&v)` infers `N` with no turbofish. That
/// test pins the profile on the binding (`let owned: CodecTailOwned =
/// …`), and the inference it demonstrates is *conditional on that pin*:
/// a field's type reaches `N` only through `S::Bytes<N>`, so while `S`
/// is unknown `N` is unreadable and the two unknowns fail together.
///
/// This test fixes the other half of the condition. The owned literal is
/// bound without an annotation and its only use is `as_borrowed()` —
/// an `impl<S>` method, which holds for every profile and therefore
/// constrains nothing. rustc has no way to choose `S`, and reports
/// `E0283` on the literal plus `E0284` on the `from_slice` call.
///
/// Why a compile-FAILURE is the right thing to lock:
///
///   * It is the honest contract. `S` is a type parameter with no
///     inference path from a value — an associated type cannot be run
///     backwards — so requiring one annotation is the design, not a
///     defect. Pinning it stops the docs from claiming the inference is
///     unconditional.
///   * It is directional cover. If someone later gives `S` a default
///     that applies to expression inference, or the projection becomes
///     invertible, this test turns red and the doc claim gets revisited
///     deliberately rather than drifting.
///
/// The assertion checks the diagnostic CODE, not merely that the build
/// failed: a typo'd path or a missing fixture would also fail, and
/// asserting only `is_err()` would pass for those reasons and prove
/// nothing about inference.
///
/// Reported by a downstream consumer, whose migration hit exactly this
/// shape three times — the notice had described the `N` property as
/// unconditional because this half was never locked.
#[test]
fn forge_codec_owned_literal_without_pinned_profile_fails_to_infer() {
    const HARNESS: &str = r#"// Injected by forge_codec_owned_literal_without_pinned_profile_fails_to_infer.
#[cfg(test)]
mod tests {
    use crate::codec_tail::CodecTailOwned;
    use ::sce_forge_runtime::codec::Bounded;

    #[test]
    fn owned_literal_with_no_profile_pinning_use() {
        let data = [0xCDu8; 30];
        // No annotation on the binding, and `as_borrowed()` is an
        // `impl<S>` method: nothing here can determine `S`.
        let owned = CodecTailOwned {
            msg_id: 7,
            status: 9,
            payload: Bounded::from_slice(&data).expect("within the bound"),
        };
        let _ = owned.as_borrowed();
    }
}
"#;
    let err = rustc_test_codec_set_with_extra(
        &resource_dir(),
        &["codec_tail.scxml"],
        &[("owned_unpinned.rs", HARNESS)],
        "codec_owned_unpinned_profile",
    )
    .expect_err("an owned literal whose storage profile nothing pins must not compile");

    // E0283 specifically: "type annotations needed" arising from an
    // AMBIGUOUS type — several profiles could satisfy the projection and
    // nothing chooses one. The prose "type annotations
    // needed" is shared with E0282 (nothing known at all) and E0284
    // (const), so matching on it would let a different inference failure
    // pass as this one. Pinning the code is the whole point of the
    // assertion.
    //
    // If a future rustc renumbers this diagnostic, or the shape starts
    // failing as E0282 instead, this test goes red — and that is the
    // intended signal, not brittleness: either would mean the reason
    // this shape fails has changed and the documented condition needs
    // re-checking.
    assert!(
        err.contains("E0283"),
        "expected E0283 (ambiguous storage profile), got:\n{err}"
    );
}

// Plain-id `sce:length-field` sibling-shape validator (parser-time
// rejection). Covers the three reachable failure modes:
//   (1) Fixed sibling with bit-size ∉ {8, 16, 24, 32} — uint64 is
//       unsafe on 32-bit targets; sub-byte non-aligned widths aren't
//       in the per-language fold table.
//   (2) Non-Fixed/Vle sibling (e.g. another length-ref) — can't
//       supply an integer length value.
//   (3) Forward reference — sibling declared after the length-ref
//       payload.

fn assert_length_field_rejects(scxml: &str, name: &str, substring: &str) {
    use sce_build::forge::error::{ForgeError, ValidationError};
    let result = sce_build::compile_forge_with_imports(
        scxml,
        sce_build::DocumentLabel::symmetric(name),
        sce_build::generator::Language::Rust,
        &resource_dir(),
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => {
            panic!(
                "{name}: must reject with validation/attribute-rule-violated on sce:length-field"
            )
        }
        Err(e) => e,
    };
    match &err.error {
        ForgeError::Validation(boxed) => match boxed.as_ref() {
            ValidationError::AttributeRuleViolated { attr, rule, .. }
                if attr == "sce:length-field" =>
            {
                assert!(
                    rule.contains(substring),
                    "{name}: expected the rule to mention {substring:?}, got: {rule}"
                );
            }
            other => panic!(
                "{name}: must surface ValidationError::AttributeRuleViolated on sce:length-field; got: {other:?}"
            ),
        },
        other => panic!(
            "{name}: must surface ValidationError::AttributeRuleViolated on sce:length-field; got: {other:?}"
        ),
    }
}

#[test]
fn forge_codec_length_field_rejects_uint64_sibling() {
    assert_length_field_rejects(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="codec_length_ref_uint64_reject">
  <datamodel>
    <sce:field id="payload_len" sce:type="uint64" sce:byte="0" sce:bit-size="64"/>
    <sce:field id="payload"     sce:type="bytes"  sce:byte="8" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="64"/>
  </datamodel>
</scxml>"#,
        "codec_length_ref_uint64_reject",
        "bit-size=64",
    );
}

#[test]
fn forge_codec_length_field_rejects_non_byte_aligned_sibling() {
    assert_length_field_rejects(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="codec_length_ref_12bit_reject">
  <datamodel>
    <sce:field id="payload_len" sce:type="uint16" sce:byte="0" sce:bit-size="12"/>
    <sce:field id="payload"     sce:type="bytes"  sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="64"/>
  </datamodel>
</scxml>"#,
        "codec_length_ref_12bit_reject",
        "bit-size=12",
    );
}

#[test]
fn forge_codec_length_field_rejects_forward_reference() {
    assert_length_field_rejects(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="codec_length_ref_forward_reject">
  <datamodel>
    <sce:field id="payload"     sce:type="bytes"  sce:byte="0" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="64"/>
    <sce:field id="payload_len" sce:type="uint8"  sce:byte="64" sce:bit-size="8"/>
  </datamodel>
</scxml>"#,
        "codec_length_ref_forward_reject",
        "declared earlier",
    );
}

// ── Flag inversion — flag-input + flag-bind foundation ────────────────
//
// `<sce:flag-inputs>` + `<sce:flag-bind>` add declarative binding syntax
// alongside the legacy `<sce:requires-parent-flags>` + `parent.X`
// predicate form (additive — both shapes coexist). These tests
// exercise parse + cross-doc validate on the new shape; round-trip
// codegen is covered further down.

/// Helper: write a flag-inversion fixture pair to a fresh temp dir.
/// Parent codec declares a local `<sce:flags id="header">` carrier and
/// imports a leaf codec via `<sce:flag-bind input="has_suffix"
/// source="header.N"/>`. Leaf declares `<sce:flag-inputs>` with one
/// 1-bit input `has_suffix`.
fn flag_inversion_write_fixture() -> (std::path::PathBuf, std::path::PathBuf) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_flag_inversion_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_axis1_leaf.scxml" kind="codec" as="codec_axis1_leaf">
    <sce:flag-bind input="has_suffix" source="header.N"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5"/>
      <sce:flag name="N"   bit="5"/>
    </sce:flags>
    <sce:embed id="body" type="codec_axis1_leaf" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let leaf = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="has_suffix" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_axis1_leaf.scxml"), leaf).expect("write leaf");

    let parent_path = dir.join("codec_axis1_parent.scxml");
    (dir, parent_path)
}

/// Positive — leaf with `<sce:flag-inputs>` + parent with
/// `<sce:flag-bind>` parses + validates cleanly. Codegen emit
/// is not yet wired; this test confirms the foundation only.
#[test]
fn flag_inversion_binding_parses_and_validates() {
    let (dir, parent_path) = flag_inversion_write_fixture();

    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_axis1_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    );
    // Parse + validators succeed; codegen for the new shape
    // isn't yet wired, but the existing codegen path emits a plain
    // embed (no axis-1 threading) since the leaf has no other axis-1
    // consumer surface besides the recorded `flag_inputs` field. The
    // test asserts compile-completes — any error is a regression.
    if let Err(e) = result {
        panic!("flag-inversion fixture must parse + validate cleanly; got: {e:?}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// Negative — leaf declares `<sce:flag-input>` but parent's
/// import has no `<sce:flag-bind>` for it. Fires
/// `codec/flag-input-unbound`.
#[test]
fn flag_inversion_input_unbound_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_axis1_unbound_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Parent omits `<sce:flag-bind>` but leaf declares `has_suffix`.
    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_axis1_unbound_leaf.scxml" kind="codec" as="codec_axis1_unbound_leaf"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="N" bit="5"/>
    </sce:flags>
    <sce:embed id="body" type="codec_axis1_unbound_leaf" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let leaf = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="has_suffix" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_unbound_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_axis1_unbound_leaf.scxml"), leaf).expect("write leaf");

    let parent_path = dir.join("codec_axis1_unbound_parent.scxml");
    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_axis1_unbound_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("axis-1 unbound input must surface diagnostic"),
        Err(e) => e,
    };
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecFlagInputUnbound {
                parent_codec,
                embedded_alias,
                input,
                ..
            } => {
                assert_eq!(parent_codec, "codec_axis1_unbound_parent");
                assert_eq!(embedded_alias, "codec_axis1_unbound_leaf");
                assert_eq!(input, "has_suffix");
            }
            other => panic!("expected CodecFlagInputUnbound, got: {other:?}"),
        },
        other => panic!("expected CodecFlagInputUnbound, got: {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// Negative — parent's `<sce:flag-bind input="...">` targets
/// an input the leaf does not declare. Fires
/// `codec/flag-bind-input-not-declared`.
#[test]
fn flag_inversion_bind_input_not_declared_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_axis1_undeclared_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_axis1_undeclared_leaf.scxml" kind="codec" as="codec_axis1_undeclared_leaf">
    <sce:flag-bind input="is_admin" source="header.N"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="N" bit="5"/>
    </sce:flags>
    <sce:embed id="body" type="codec_axis1_undeclared_leaf" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let leaf = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="has_suffix" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_undeclared_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_axis1_undeclared_leaf.scxml"), leaf).expect("write leaf");

    let parent_path = dir.join("codec_axis1_undeclared_parent.scxml");
    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_axis1_undeclared_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("axis-1 undeclared input must surface diagnostic"),
        Err(e) => e,
    };
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecFlagBindInputNotDeclared {
                parent_codec,
                embedded_alias,
                input,
                available_inputs,
                ..
            } => {
                assert_eq!(parent_codec, "codec_axis1_undeclared_parent");
                assert_eq!(embedded_alias, "codec_axis1_undeclared_leaf");
                assert_eq!(input, "is_admin");
                assert!(
                    available_inputs.iter().any(|i| i == "has_suffix"),
                    "available_inputs must list the leaf's declared 'has_suffix' input; got: {available_inputs:?}"
                );
            }
            other => panic!("expected CodecFlagBindInputNotDeclared, got: {other:?}"),
        },
        other => panic!("expected CodecFlagBindInputNotDeclared, got: {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// Negative — parent's flag-bind source names a carrier flag
/// that does not exist on the parent. Fires
/// `codec/flag-bind-source-not-resolved`.
#[test]
fn flag_inversion_bind_source_not_resolved_rejects() {
    use sce_build::forge::error::{ForgeError, ValidationError};

    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_axis1_unresolved_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_axis1_unresolved_leaf.scxml" kind="codec" as="codec_axis1_unresolved_leaf">
    <sce:flag-bind input="has_suffix" source="header.K"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="N" bit="5"/>
    </sce:flags>
    <sce:embed id="body" type="codec_axis1_unresolved_leaf" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let leaf = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="has_suffix" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_unresolved_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_axis1_unresolved_leaf.scxml"), leaf).expect("write leaf");

    let parent_path = dir.join("codec_axis1_unresolved_parent.scxml");
    let content = std::fs::read_to_string(&parent_path).expect("read parent");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_axis1_unresolved_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    );
    let err = match result {
        Ok(_) => panic!("axis-1 unresolved source must surface diagnostic"),
        Err(e) => e,
    };
    match err.error {
        ForgeError::Validation(boxed) => match *boxed {
            ValidationError::CodecFlagBindSourceNotResolved {
                parent_codec,
                embedded_alias,
                input,
                bind_source,
                ..
            } => {
                assert_eq!(parent_codec, "codec_axis1_unresolved_parent");
                assert_eq!(embedded_alias, "codec_axis1_unresolved_leaf");
                assert_eq!(input, "has_suffix");
                assert_eq!(bind_source, "header.K");
            }
            other => panic!("expected CodecFlagBindSourceNotResolved, got: {other:?}"),
        },
        other => panic!("expected CodecFlagBindSourceNotResolved, got: {other:?}"),
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// Positive — chain-forwarder pattern: parent declares its own
/// `<sce:flag-input>` and uses bare-name form on `<sce:flag-bind>` to
/// forward it inward. Mirrors the legacy parent-flags chain forwarding shape
/// translated into the inverted vocabulary.
#[test]
fn flag_inversion_chain_forwarder_bare_name_validates() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_axis1_chain_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Middle codec: declares its own `has_suffix` input, then forwards
    // it to the inner leaf via bare-name source.
    let middle = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="has_suffix" width="1"/>
  </sce:flag-inputs>
  <sce:import src="codec_axis1_chain_inner.scxml" kind="codec" as="codec_axis1_chain_inner">
    <sce:flag-bind input="has_suffix" source="has_suffix"/>
  </sce:import>
  <datamodel>
    <sce:field id="id" sce:type="uint16" sce:byte="0" sce:bit-size="vle"/>
    <sce:embed id="body" type="codec_axis1_chain_inner" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let inner = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="has_suffix" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_chain_middle.scxml"), middle).expect("write middle");
    std::fs::write(dir.join("codec_axis1_chain_inner.scxml"), inner).expect("write inner");

    let middle_path = dir.join("codec_axis1_chain_middle.scxml");
    let content = std::fs::read_to_string(&middle_path).expect("read middle");
    let result = sce_build::compile_forge_with_imports(
        &content,
        sce_build::DocumentLabel::symmetric("codec_axis1_chain_middle"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    );
    if let Err(e) = result {
        panic!("chain forwarder must parse + validate cleanly; got: {e:?}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// Flag inversion — round-trip codegen with predicate consumption.
/// Parent has `<sce:flag-bind input="has_suffix" source="header.N"/>`,
/// leaf has `<sce:flag-input name="has_suffix" width="1"/>` AND a body
/// field gated by `sce:present-if="has_suffix"`. Test asserts:
///   1. Codegen succeeds on all 6 backends.
///   2. Leaf decode/encode signature gains positional `has_suffix: u8`
///      (Rust shape; per-language variants in other languages).
///   3. Parent's embed call-site extracts `((header >> 5) & 0x1)` and
///      threads the resulting u8 to the leaf.
///   4. Leaf's present-if-gated field reads `(has_suffix & 0x01) != 0`.
fn flag_inversion_write_consuming_fixture() -> (std::path::PathBuf, std::path::PathBuf) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_flag_inversion_consuming_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_axis1_b_leaf.scxml" kind="codec" as="codec_axis1_b_leaf">
    <sce:flag-bind input="has_suffix" source="header.N"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5"/>
      <sce:flag name="N"   bit="5"/>
    </sce:flags>
    <sce:embed id="body" type="codec_axis1_b_leaf" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    let leaf = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="has_suffix" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="payload" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="suffix"  sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="has_suffix"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_b_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_axis1_b_leaf.scxml"), leaf).expect("write leaf");
    let parent_path = dir.join("codec_axis1_b_parent.scxml");
    (dir, parent_path)
}

#[test]
fn flag_inversion_emits_typed_param_and_predicate_consumption() {
    let (dir, parent_path) = flag_inversion_write_consuming_fixture();

    let parent_content = std::fs::read_to_string(&parent_path).expect("read parent");
    let leaf_path = dir.join("codec_axis1_b_leaf.scxml");
    let leaf_content = std::fs::read_to_string(&leaf_path).expect("read leaf");

    // Compile-smoke on all 6 backends so a single-language regression
    // surfaces here rather than via the conformance compile-gate.
    for lang in emitting_backends() {
        let mut opts = sce_build::ForgeCompileOptions::default();
        if matches!(lang, sce_build::generator::Language::Go) {
            opts.go_module_prefix = Some("github.com/test/codec".to_string());
        }
        let _ = sce_build::compile_forge_with_imports(
            &parent_content,
            sce_build::DocumentLabel::symmetric("codec_axis1_b_parent"),
            lang,
            &dir,
            &opts,
        )
        .unwrap_or_else(|e| panic!("parent codegen failed on {lang:?}: {e:?}"));
        let _ = sce_build::compile_forge_with_imports(
            &leaf_content,
            sce_build::DocumentLabel::symmetric("codec_axis1_b_leaf"),
            lang,
            &dir,
            &opts,
        )
        .unwrap_or_else(|e| panic!("leaf codegen failed on {lang:?}: {e:?}"));
    }

    // Rust output assertions — signature + predicate + embed extract.
    let parent_out = sce_build::compile_forge_with_imports(
        &parent_content,
        sce_build::DocumentLabel::symmetric("codec_axis1_b_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("parent Rust emit");
    let leaf_out = sce_build::compile_forge_with_imports(
        &leaf_content,
        sce_build::DocumentLabel::symmetric("codec_axis1_b_leaf"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("leaf Rust emit");

    let leaf_rust = leaf_out
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_axis1_b_leaf"))
        .map(|(_, body)| body.clone())
        .expect("leaf codec emit");
    assert!(
        leaf_rust.contains("pub fn decode(cursor: &mut SceCursor<'_>, has_suffix: u8)"),
        "leaf decode must take positional `has_suffix: u8`\n{leaf_rust}"
    );
    // The encode reads the input off the value: `suffix` is its one gated
    // field (docs/adr/0065 §6 R4a).
    assert!(
        leaf_rust.contains("pub fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error>"),
        "leaf encode must take no input, and be total\n{leaf_rust}"
    );
    assert!(
        leaf_rust
            .contains("pub fn input_has_suffix<S: CodecAxis1BLeafForm + ?Sized>(src: &S) -> bool"),
        "leaf must say the input it is no longer handed\n{leaf_rust}"
    );
    assert!(
        leaf_rust.contains("(has_suffix & 0x01u8) != 0"),
        "leaf predicate must read bare flag-input param\n{leaf_rust}"
    );

    let parent_rust = parent_out
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_axis1_b_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");
    assert!(
        parent_rust.contains("(header >> 5) & 0x1"),
        "parent decode embed-site must extract `(header >> 5) & 0x1`\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("CodecAxis1BLeafWire::input_has_suffix(src.body())"),
        "parent encode must derive `header.N` from the body\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("CodecAxis1BLeafForm::write_form(src.body(), w)?"),
        "parent encode must hand the body no input\n{parent_rust}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Flag inversion — variant arm flag-bind threading.
///
/// Direct-`<sce:embed>` flag-bind threading is covered above; this
/// covers the variant-arm-dispatcher gap. The dispatcher must
/// extract the bound source bits from the parent's carrier and thread
/// them to the arm body's `decode`/`encode` call — without this, an
/// arm body that declares `<sce:flag-inputs>` is invoked via
/// `Arm::decode(cursor)?` (zero arg slot beyond the cursor), which
/// rustc rejects since the leaf signature is `decode(cursor, s: u8)`.
///
/// This test exercises the variant arm path with TWO arm bodies (one
/// with flag-inputs, one without) plus a default arm. Compile-smoke on
/// all 6 backends + Rust emit-shape assertions + an end-to-end
/// `rustc_compile_codec_set` gate that proves the threaded code
/// actually compiles cleanly under cargo + rustc + `deny(warnings)`.
#[test]
fn flag_inversion_variant_arm_flag_bind_threading() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_flag_inversion_variant_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Parent envelope: 1-byte header with `mid:5 + S:1`. Variant
    // dispatch on `header.mid`. Arm 0x01 imports a leaf that declares
    // `<sce:flag-input name="S">`; the parent's import binds
    // `input="S" source="header.S"`. Arm 0x02 imports a leaf with no
    // flag-inputs. Default arm reuses the no-input leaf.
    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_axis1_d1_with_input.scxml" kind="codec" as="codec_axis1_d1_with_input">
    <sce:flag-bind input="S" source="header.S"/>
  </sce:import>
  <sce:import src="codec_axis1_d1_no_input.scxml" kind="codec" as="codec_axis1_d1_no_input"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5"/>
      <sce:flag name="S"   bit="6"/>
    </sce:flags>
    <sce:variant tag="header.mid">
      <sce:arm value="0x01" type="codec_axis1_d1_with_input" default="true"/>
      <sce:arm value="0x02" type="codec_axis1_d1_no_input"/>
      <sce:default type="codec_axis1_d1_no_input"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    let with_input = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="S" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="version" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="opt"     sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="S"/>
  </datamodel>
</scxml>"#;

    let no_input = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="reason" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_d1_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_axis1_d1_with_input.scxml"), with_input)
        .expect("write with_input");
    std::fs::write(dir.join("codec_axis1_d1_no_input.scxml"), no_input).expect("write no_input");

    // Compile-smoke on all 6 backends so a single-language regression
    // surfaces immediately rather than via the per-language conformance
    // golden tests.
    for lang in emitting_backends() {
        let mut opts = sce_build::ForgeCompileOptions::default();
        if matches!(lang, sce_build::generator::Language::Go) {
            opts.go_module_prefix = Some("github.com/test/codec".to_string());
        }
        let _ = sce_build::compile_forge_with_imports(
            parent,
            sce_build::DocumentLabel::symmetric("codec_axis1_d1_parent"),
            lang,
            &dir,
            &opts,
        )
        .unwrap_or_else(|e| panic!("variant-arm parent codegen failed on {lang:?}: {e:?}"));
    }

    // Rust emit-shape assertions on the dispatcher.
    let parent_out = sce_build::compile_forge_with_imports(
        parent,
        sce_build::DocumentLabel::symmetric("codec_axis1_d1_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("parent Rust emit");

    let parent_rust = parent_out
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_axis1_d1_parent"))
        .map(|(_, body)| body.clone())
        .expect("parent codec emit");

    // Arm dispatch decode site must extract S from `header` and thread. The
    // call is pinned to its own closing parenthesis: the statement around it
    // notes a capacity the arm reports (docs/adr/0077 §7).
    assert!(
        parent_rust.contains("CodecAxis1D1WithInput::read_into(cursor, _b, (header >> 6) & 0x1)"),
        "variant arm decode must thread `(header >> 6) & 0x1`:\n{parent_rust}"
    );
    // No-input arm must NOT pick up any spurious arg.
    assert!(
        parent_rust.contains("CodecAxis1D1NoInput::read_into(cursor, _b)"),
        "no-input arm decode must remain arg-less:\n{parent_rust}"
    );
    // Encode site: the arm says `S` itself, so it is handed the sink alone,
    // and `header.S` is derived from the arm (docs/adr/0065 §6 R4a).
    assert!(
        parent_rust.contains("CodecAxis1D1WithInputForm::write_form(_b, w)?"),
        "variant arm encode must hand the arm the sink alone:\n{parent_rust}"
    );
    assert!(
        parent_rust.contains("CodecAxis1D1WithInputWire::input_s(_b)"),
        "variant arm encode must derive `header.S` from the arm:\n{parent_rust}"
    );

    // End-to-end rustc-compile gate — substring assertions check shape;
    // this proves the dispatcher + arm bodies compose into a compilable
    // crate (regression: without this gate the threaded code
    // emit would shape-match goldens but fail at the leaf decode arity).
    rustc_compile_codec_set(
        &dir,
        &[
            "codec_axis1_d1_parent.scxml",
            "codec_axis1_d1_with_input.scxml",
            "codec_axis1_d1_no_input.scxml",
        ],
        "flag_inversion_variant",
    )
    .expect("variant arm flag-bind threading must rustc-compile clean");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Flag-inversion + parent-tag dispatch — regression gate
/// for the embed-site call-arg ORDER when the parent's
/// `<sce:import>` of a dispatcher leaf carries BOTH
/// `<sce:variant-dispatch>` AND `<sce:flag-bind>` directives.
///
/// The dispatcher's decode signature is emitted as
/// `decode(cursor{{ params_after_first_arg }}{{ dispatch_tag_param_decl }})`
/// across all 6 backends — i.e. `flag-input` params come BEFORE the
/// caller-tag `tag: u8` param. The parent's `<sce:embed>` call site
/// MUST emit args in the same positional order; emitting `(tag, n)`
/// instead of `(n, tag)` compiles cleanly (both are `u8`) but binds
/// the dispatcher's `n` and `tag` to each other's values at runtime,
/// silently selecting the wrong variant arm at decode and reading
/// the wrong wire bytes.
///
/// The threading fixture (`flag_inversion_variant_arm_flag_bind_threading`)
/// only exercises the DISPATCHER-side arm threading (dispatcher calling
/// its own arm bodies). The parent-imports-a-dispatcher pattern with
/// both directives on the same import was unexercised until this test,
/// which let the order-swap regression land unnoticed (compile-only
/// gating + identical `u8` types = silent semantic corruption).
///
/// Coverage:
///   1. Rust emit-shape substring assertion — proves `((header >> 5)
///      & 0x1) as u8` (flag-bind for N) is emitted BEFORE
///      `(header >> 6) & 0x1` (variant-dispatch for M).
///   2. End-to-end round-trip via `rustc_test_codec_set_with_extra` —
///      a hand-written sidecar exercises the four-corner truth table
///      of (M, N) ∈ {0,1}² with variant discriminant + payload-byte
///      assertions. Cases where `M != N` would either decode to the
///      wrong variant or fail with `NeedMoreBytes` under the bug.
///   3. Compile-smoke on the other 5 backends — the order-swap exists
///      symmetrically in `embed_parent_flags_thread_args` for all
///      backends (single concat call site), so verifying every backend
///      compiles the embed-site emit cleanly catches any per-language
///      drift.
#[test]
fn axis1_inversion_embed_dispatcher_arg_order() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_axis1_embed_disp_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Parent envelope: header (N at bit 5, M at bit 6) + embed of
    // dispatcher. Import carries BOTH variant-dispatch (on header.M)
    // and flag-bind (input N ← source header.N) — the (variant-dispatch
    // + flag-bind) tuple on a single import is the precise pattern
    // missing from the threading test's coverage.
    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big">
  <sce:import src="codec_axis1_embed_disp.scxml" kind="codec" as="codec_axis1_embed_disp">
    <sce:variant-dispatch flag="header.M"/>
    <sce:flag-bind input="N" source="header.N"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="N" bit="5"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="payload" type="codec_axis1_embed_disp" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    // Dispatcher: β-shape variant (no own tag wire byte — caller
    // supplies tag via the parent's variant-dispatch) + flag-input N
    // forwarded to arm_a via a bare-name flag-bind on the variant arm
    // import (chain-forwarder shape). arm_b has no flag-inputs.
    let dispatcher = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_axis1_arm_a.scxml" kind="codec" as="codec_axis1_arm_a">
    <sce:flag-bind input="N" source="N"/>
  </sce:import>
  <sce:import src="codec_axis1_arm_b.scxml" kind="codec" as="codec_axis1_arm_b"/>
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="codec_axis1_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_axis1_arm_b"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    // arm_a: always-present `version` byte + N-gated `opt` suffix. The
    // N-gating is what surfaces the bug: when caller→callee args are
    // swapped, n binds to M's value (which differs from N in the
    // M != N test cases), so the suffix gate misfires.
    let arm_a = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="version" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="opt"     sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="N"/>
  </datamodel>
</scxml>"#;

    // arm_b: single `reason` byte, no flag-inputs. Distinct first byte
    // (0xBB vs arm_a's 0xAA convention) makes wire-shape assertions
    // unambiguous in the round-trip test.
    let arm_b = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="reason" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_axis1_embed_disp_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_axis1_embed_disp.scxml"), dispatcher).expect("write dispatcher");
    std::fs::write(dir.join("codec_axis1_arm_a.scxml"), arm_a).expect("write arm_a");
    std::fs::write(dir.join("codec_axis1_arm_b.scxml"), arm_b).expect("write arm_b");

    // Compile-smoke on all 6 backends + per-language substring emit
    // assertion. The concat order fix lives in the per-language emitter
    // `embed_parent_flags_thread_args` (which all 6 backends share),
    // but the callee-side signature is rendered by 6 separate jinja2
    // templates that each emit `flag-input` params BEFORE the `tag`
    // param. The substring assertions below pin that cross-template
    // invariant: a future regression that swaps the order in just one
    // backend's template would silently produce wrong wire bytes on
    // that backend (rustc / kotlinc / etc. would accept both orderings
    // since flag-input and tag are both u8/UByte/byte). Each backend
    // has a unique bit-extract syntax, so the asserted substring is
    // language-specific; the shared invariant is the relative order
    // (`>>5` for N flag-bind appears BEFORE `>>6` for M variant-dispatch).
    // Per-language emit-shape table. Each row pins TWO invariants
    // independently:
    //   - caller_*  — the parent's `<sce:embed>` call site emits the
    //                 args in callee positional order (flag-bind first,
    //                 then variant-dispatch).
    //   - callee_*  — the dispatcher's own `decode` signature emits
    //                 `params_after_first_arg` (flag-inputs) BEFORE
    //                 `dispatch_tag_param_decl` (tag). Without this,
    //                 a single-backend template drift could swap the
    //                 signature order; the caller-side substring would
    //                 still pass (caller emit unchanged), but the
    //                 callee binding would silently flip the args at
    //                 runtime on that backend only.
    struct LangEmitCheck {
        lang: sce_build::generator::Language,
        parent_stem: &'static str,
        dispatcher_stem: &'static str,
        caller_positive: &'static str,
        caller_negative: &'static str,
        callee_positive: &'static str,
        callee_negative: &'static str,
    }
    let per_lang_emit_checks: &[LangEmitCheck] = &[
        LangEmitCheck {
            lang: sce_build::generator::Language::Rust,
            parent_stem: "codec_axis1_embed_disp_parent",
            dispatcher_stem: "codec_axis1_embed_disp.rs",
            caller_positive: "(header >> 5) & 0x1, (header >> 6) & 0x1",
            caller_negative: "(header >> 6) & 0x1, (header >> 5) & 0x1",
            callee_positive: "pub fn decode(cursor: &mut SceCursor<'_>, n: u8, tag: u8)",
            callee_negative: "pub fn decode(cursor: &mut SceCursor<'_>, tag: u8, n: u8)",
        },
        LangEmitCheck {
            lang: sce_build::generator::Language::Cpp,
            parent_stem: "codec_axis1_embed_disp_parent",
            dispatcher_stem: "codec_axis1_embed_disp.h",
            caller_positive: "static_cast<std::uint8_t>((header >> 5) & 0x1), \
                              static_cast<std::uint8_t>((header >> 6) & 0x1)",
            caller_negative: "static_cast<std::uint8_t>((header >> 6) & 0x1), \
                              static_cast<std::uint8_t>((header >> 5) & 0x1)",
            // In-tree codegen emits the signature unwrapped; the CLI
            // binary applies clang-format which then wraps it. Assert
            // against the raw template form (what the in-tree harness
            // sees) since that's what the test consumes.
            callee_positive: "decode(::SCE::Forge::SceCursor& cursor, \
                              std::uint8_t n, std::uint8_t tag)",
            callee_negative: "decode(::SCE::Forge::SceCursor& cursor, \
                              std::uint8_t tag, std::uint8_t n)",
        },
        LangEmitCheck {
            lang: sce_build::generator::Language::Kotlin,
            parent_stem: "CodecAxis1EmbedDispParent",
            dispatcher_stem: "CodecAxis1EmbedDisp.kt",
            caller_positive: "(((header.toInt() shr 5) and 0x1).toUByte()), \
                              (((header.toInt() shr 6) and 0x1).toUByte())",
            caller_negative: "(((header.toInt() shr 6) and 0x1).toUByte()), \
                              (((header.toInt() shr 5) and 0x1).toUByte())",
            // Kotlin flag-input identifier preserves source-case `N`
            // (no to_snake_case); chain-forwarder signature reads
            // `N: UByte, tag: UByte`.
            callee_positive: "fun decode(cursor: SceCursor, N: UByte, tag: UByte)",
            callee_negative: "fun decode(cursor: SceCursor, tag: UByte, N: UByte)",
        },
        LangEmitCheck {
            lang: sce_build::generator::Language::Go,
            parent_stem: "codec_axis1_embed_disp_parent",
            dispatcher_stem: "codec_axis1_embed_disp.go",
            caller_positive: "byte((Header >> 5) & 0x1), byte((Header >> 6) & 0x1)",
            caller_negative: "byte((Header >> 6) & 0x1), byte((Header >> 5) & 0x1)",
            // Go identifier uses to_camel_case; single-letter `N`
            // stays uppercase under camel-case (identity transform).
            callee_positive: "func DecodeCodecAxis1EmbedDisp(cursor *codec.SceCursor, \
                              N byte, tag byte)",
            callee_negative: "func DecodeCodecAxis1EmbedDisp(cursor *codec.SceCursor, \
                              tag byte, N byte)",
        },
        LangEmitCheck {
            lang: sce_build::generator::Language::Python,
            parent_stem: "codec_axis1_embed_disp_parent",
            dispatcher_stem: "codec_axis1_embed_disp.py",
            // The carrier is read as the decoder bound it: a Python decode's
            // local for a field is `f_<field>`. Both orders are spelled so, or
            // the negative would stay absent for the wrong reason.
            caller_positive: "((f_header >> 5) & 0x1), ((f_header >> 6) & 0x1)",
            caller_negative: "((f_header >> 6) & 0x1), ((f_header >> 5) & 0x1)",
            callee_positive: "def decode(cls, cursor: SceCursor, n: int, tag: int)",
            callee_negative: "def decode(cls, cursor: SceCursor, tag: int, n: int)",
        },
        LangEmitCheck {
            lang: sce_build::generator::Language::C11,
            parent_stem: "codec_axis1_embed_disp_parent",
            dispatcher_stem: "codec_axis1_embed_disp.h",
            caller_positive: "(uint8_t)((out->header >> 5) & 0x1), \
                              (uint8_t)((out->header >> 6) & 0x1)",
            caller_negative: "(uint8_t)((out->header >> 6) & 0x1), \
                              (uint8_t)((out->header >> 5) & 0x1)",
            callee_positive: "codec_axis1_embed_disp_decode(sce_forge_cursor_t *cursor, \
                              codec_axis1_embed_disp_t *out, uint8_t n, uint8_t tag)",
            callee_negative: "codec_axis1_embed_disp_decode(sce_forge_cursor_t *cursor, \
                              codec_axis1_embed_disp_t *out, uint8_t tag, uint8_t n)",
        },
    ];
    // Collect-then-assert so a multi-backend regression surfaces with
    // every failing (caller, callee) row listed at once rather than
    // stopping at the first language's substring miss. Makes the rare
    // "future template change drifts the dispatch arg order on N
    // backends" case easier to diagnose.
    let mut failures: Vec<String> = Vec::new();
    for check in per_lang_emit_checks {
        let mut opts = sce_build::ForgeCompileOptions::default();
        if matches!(check.lang, sce_build::generator::Language::Go) {
            opts.go_module_prefix = Some("github.com/test/codec".to_string());
        }
        // Parent compile — emits the parent struct + its embed-site
        // decode call (caller-side substring lives here).
        let parent_out = sce_build::compile_forge_with_imports(
            parent,
            sce_build::DocumentLabel::symmetric("codec_axis1_embed_disp_parent"),
            check.lang,
            &dir,
            &opts,
        )
        .unwrap_or_else(|e| {
            panic!(
                "embed-dispatcher parent codegen failed on {:?}: {e:?}",
                check.lang
            )
        });
        // Dispatcher compile — emits the dispatcher's own decode
        // signature (callee-side substring lives here).
        // `compile_forge_with_imports` only emits the requested codec,
        // not its transitive imports, so we must compile the
        // dispatcher SCXML in a separate call.
        let dispatcher_out = sce_build::compile_forge_with_imports(
            dispatcher,
            sce_build::DocumentLabel::symmetric("codec_axis1_embed_disp"),
            check.lang,
            &dir,
            &opts,
        )
        .unwrap_or_else(|e| {
            panic!(
                "embed-dispatcher self codegen failed on {:?}: {e:?}",
                check.lang
            )
        });
        let parent_body = parent_out
            .files
            .iter()
            .find(|(name, _)| name.contains(check.parent_stem))
            .map_or_else(
                || {
                    panic!(
                        "{:?}: no emit file matched parent stem `{}`",
                        check.lang, check.parent_stem
                    )
                },
                |(_, b)| b.clone(),
            );
        let dispatcher_body = dispatcher_out
            .files
            .iter()
            .find(|(name, _)| name.ends_with(check.dispatcher_stem))
            .map_or_else(
                || {
                    panic!(
                        "{:?}: no emit file matched dispatcher stem `{}`",
                        check.lang, check.dispatcher_stem
                    )
                },
                |(_, b)| b.clone(),
            );
        if !parent_body.contains(check.caller_positive) {
            failures.push(format!(
                "{:?} caller: missing expected substring `{}` — flag-bind arg must \
                 precede variant-dispatch arg at the embed-site decode call",
                check.lang, check.caller_positive
            ));
        }
        if parent_body.contains(check.caller_negative) {
            failures.push(format!(
                "{:?} caller: found bugged substring `{}` — variant-dispatch arg \
                 must NOT precede flag-bind arg",
                check.lang, check.caller_negative
            ));
        }
        if !dispatcher_body.contains(check.callee_positive) {
            failures.push(format!(
                "{:?} callee: missing expected dispatcher signature substring `{}` \
                 — flag-input params MUST be emitted before the variant-dispatch tag \
                 param per the order the caller-side emitter assumes",
                check.lang, check.callee_positive
            ));
        }
        if dispatcher_body.contains(check.callee_negative) {
            failures.push(format!(
                "{:?} callee: found dispatcher signature substring `{}` — tag MUST NOT \
                 precede flag-input params (would silently re-bind the caller's args)",
                check.lang, check.callee_negative
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "embed-dispatcher arg-order substring assertions failed on {} site(s) \
         across caller + callee axes:\n  - {}",
        failures.len(),
        failures.join("\n  - ")
    );

    // Round-trip sidecar: a hand-written `#[test]` block runs encode →
    // decode across the four-corner (M, N) truth table and asserts on
    // the decoded variant discriminant + payload bytes. The M != N
    // cases (M=0,N=1 and M=1,N=0) are the ones that silently
    // corrupt under the pre-fix arg-swap; the M == N cases pass under
    // both bug and fix (included for completeness so future regressions
    // surface as a partial test failure rather than total).
    let sidecar = r#"
use ::sce_forge_runtime::codec::SceCursor;
use crate::codec_axis1_embed_disp_parent::CodecAxis1EmbedDispParent;
use crate::codec_axis1_embed_disp::{CodecAxis1EmbedDisp, CodecAxis1EmbedDispVariant};
use crate::codec_axis1_arm_a::CodecAxis1ArmA;
use crate::codec_axis1_arm_b::CodecAxis1ArmB;

// M=0, N=1: wire selects ArmA + suffix. Pre-fix the swapped args
// bind tag=N=1 -> ArmB, then ArmB::decode reads `reason=0xAA` and
// leaves the 0x55 suffix byte unconsumed (silent shape mismatch).
#[test]
fn decode_arm_a_with_suffix_m0_n1() {
    let wire = [0x20u8, 0xAAu8, 0x55u8];
    let mut cursor = SceCursor::new(&wire);
    let p = CodecAxis1EmbedDispParent::decode(&mut cursor)
        .expect("well-formed wire must decode");
    match p.payload.body {
        CodecAxis1EmbedDispVariant::CodecAxis1ArmA(arm) => {
            assert_eq!(arm.version, 0xAA, "ArmA.version");
            assert_eq!(arm.opt, ::sce_forge_runtime::codec::Maybe::some(0x55), "ArmA.opt (N-gated, N=1)");
        }
        CodecAxis1EmbedDispVariant::CodecAxis1ArmB(_) => {
            panic!("expected ArmA (M=0) but arg-swap selected ArmB");
        }
    }
}

// M=1, N=0: wire selects ArmB, no suffix. Pre-fix the swapped args
// bind tag=N=0 -> ArmA, then ArmA::decode(cursor, n=M=1) tries to
// read an N-gated `opt` byte that is not on the wire -> NeedMoreBytes.
#[test]
fn decode_arm_b_no_suffix_m1_n0() {
    let wire = [0x40u8, 0xBBu8];
    let mut cursor = SceCursor::new(&wire);
    let p = CodecAxis1EmbedDispParent::decode(&mut cursor)
        .expect("well-formed wire must decode (pre-fix: NeedMoreBytes)");
    match p.payload.body {
        CodecAxis1EmbedDispVariant::CodecAxis1ArmB(arm) => {
            assert_eq!(arm.reason, 0xBB, "ArmB.reason");
        }
        CodecAxis1EmbedDispVariant::CodecAxis1ArmA(_) => {
            panic!("expected ArmB (M=1) but arg-swap selected ArmA");
        }
    }
}

// M=0, N=0: wire selects ArmA, no suffix. Passes under both bug
// and fix because the swap leaves tag=0,n=0 unchanged; included so
// the four-corner table is complete.
#[test]
fn decode_arm_a_no_suffix_m0_n0() {
    let wire = [0x00u8, 0xAAu8];
    let mut cursor = SceCursor::new(&wire);
    let p = CodecAxis1EmbedDispParent::decode(&mut cursor)
        .expect("well-formed wire must decode");
    match p.payload.body {
        CodecAxis1EmbedDispVariant::CodecAxis1ArmA(arm) => {
            assert_eq!(arm.version, 0xAA);
            assert_eq!(arm.opt, ::sce_forge_runtime::codec::Maybe::none());
        }
        _ => panic!("expected ArmA"),
    }
}

// M=1, N=1: wire selects ArmB. ArmB ignores its flag-input (no
// present-if), so this case passes under both bug and fix (tag
// stays 1 either way); fourth corner of the truth table.
#[test]
fn decode_arm_b_with_n_set_m1_n1() {
    let wire = [0x60u8, 0xBBu8];
    let mut cursor = SceCursor::new(&wire);
    let p = CodecAxis1EmbedDispParent::decode(&mut cursor)
        .expect("well-formed wire must decode");
    match p.payload.body {
        CodecAxis1EmbedDispVariant::CodecAxis1ArmB(arm) => {
            assert_eq!(arm.reason, 0xBB);
        }
        _ => panic!("expected ArmB"),
    }
}

// Round-trip: construct -> encode -> decode -> assert variant and
// payload preserved. Exercises the encode side of the
// derivation-block + parent-flag-bind composition end-to-end on the
// (M=0, N=1) corner that's most sensitive to the arg-swap.
#[test]
fn round_trip_arm_a_with_suffix() {
    let p = CodecAxis1EmbedDispParent {
        header: 0x20, // N=1; M is derived from variant choice by parent encode.
        payload: CodecAxis1EmbedDisp {
            body: CodecAxis1EmbedDispVariant::CodecAxis1ArmA(CodecAxis1ArmA {
                version: 0xAA,
                opt: ::sce_forge_runtime::codec::Maybe::some(0x55),
            }),
        },
    };
    let bytes = p.encode_to_vec().expect("encode");
    assert_eq!(bytes, vec![0x20u8, 0xAAu8, 0x55u8], "encode wire bytes");
    let mut cursor = SceCursor::new(&bytes);
    let decoded = CodecAxis1EmbedDispParent::decode(&mut cursor)
        .expect("round-trip decode");
    match decoded.payload.body {
        CodecAxis1EmbedDispVariant::CodecAxis1ArmA(arm) => {
            assert_eq!(arm.version, 0xAA);
            assert_eq!(arm.opt, ::sce_forge_runtime::codec::Maybe::some(0x55));
        }
        _ => panic!("round-trip changed variant"),
    }
    // Suppress unused-import lint on the cross-arm symbol when the
    // ArmB construction path is not exercised in this specific test.
    let _ = std::mem::size_of::<CodecAxis1ArmB>();
}
"#;

    rustc_test_codec_set_with_extra(
        &dir,
        &[
            "codec_axis1_embed_disp_parent.scxml",
            "codec_axis1_embed_disp.scxml",
            "codec_axis1_arm_a.scxml",
            "codec_axis1_arm_b.scxml",
        ],
        &[("codec_axis1_embed_disp_parent_test.rs", sidecar)],
        "axis1_embed_disp_arg_order",
    )
    .expect(
        "embed-dispatcher arg-order round-trip MUST decode the wire in callee positional \
         order (n, tag); pre-fix the swapped args either select the wrong variant or hit \
         NeedMoreBytes on the M != N corners",
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Flag inversion — multi-flag-input order invariant. The
/// dispatcher signature emits `params_after_first_arg` from
/// `m.flag_inputs` (declaration order) and the caller's
/// `embed_flag_bind_thread_args` emits args from
/// `imp.codec_flag_inputs` (same source). Both intrinsically share
/// the same `Vec` so the order is aligned today, but no test pins
/// the invariant — a future refactor that sorts one source without
/// the other would silently re-bind args across multiple positions
/// at the call site. This fixture authors a 3-input dispatcher (N,
/// M, P) at the embed site so the caller emits three positional
/// args in declaration order; the round-trip sidecar verifies each
/// input gates its own field correctly under runtime decode.
///
/// Coverage:
///   - Substring: parent's embed-site call site emits `n, m, p,` then
///     the variant-dispatch arg (or `n, m, p)` if no variant-dispatch
///     is declared on the import).
///   - Substring: dispatcher's own decode signature emits
///     `(cursor, n, m, p, tag)` in that order.
///   - Round-trip: encode with N=1,M=0,P=1 + decode → ArmA with
///     optN=Some, optM=None, optP=Some (only N and P gates fire).
#[test]
fn axis1_inversion_multi_flag_input_order() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_axis1_multi_input_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Parent: header carries three flags N (bit 5), M (bit 6), P (bit
    // 7); embed of dispatcher binds each input to its same-named flag.
    // No variant-dispatch on the parent import (the
    // dispatcher's default arm makes this legal). This isolates the
    // multi-input ORDER invariant from the caller-tag arg-order
    // invariant covered by axis1_inversion_embed_dispatcher_arg_order.
    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big">
  <sce:import src="codec_multi_disp.scxml" kind="codec" as="codec_multi_disp">
    <sce:flag-bind input="N" source="header.N"/>
    <sce:flag-bind input="M" source="header.M"/>
    <sce:flag-bind input="P" source="header.P"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="N" bit="5"/>
      <sce:flag name="M" bit="6"/>
      <sce:flag name="P" bit="7"/>
    </sce:flags>
    <sce:embed id="payload" type="codec_multi_disp" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    // Dispatcher with own-field tag + three flag-inputs N/M/P (NOT
    // caller-tag β shape; the inner tag is read from the dispatcher's
    // own wire bytes). The arms forward all three inputs.
    let dispatcher = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="codec_multi_arm_a.scxml" kind="codec" as="codec_multi_arm_a">
    <sce:flag-bind input="N" source="N"/>
    <sce:flag-bind input="M" source="M"/>
    <sce:flag-bind input="P" source="P"/>
  </sce:import>
  <sce:import src="codec_multi_arm_b.scxml" kind="codec" as="codec_multi_arm_b"/>
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
    <sce:flag-input name="M" width="1"/>
    <sce:flag-input name="P" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <data id="disp_tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="disp_tag">
      <sce:arm value="0x00" type="codec_multi_arm_a" default="true"/>
      <sce:arm value="0x01" type="codec_multi_arm_b"/>
      <sce:default type="codec_multi_arm_b"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

    // arm_a declares three flag-inputs and gates three separate
    // suffix bytes — so a swap of any pair of input args at the call
    // site would shift the present-if test of one byte to the gating
    // flag intended for another byte, surfacing as wrong wire bytes
    // in the round-trip.
    let arm_a = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
    <sce:flag-input name="M" width="1"/>
    <sce:flag-input name="P" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="x"    sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="opt_n" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="N"/>
    <sce:field id="opt_m" sce:type="uint8" sce:byte="2" sce:bit-size="8" sce:present-if="M"/>
    <sce:field id="opt_p" sce:type="uint8" sce:byte="3" sce:bit-size="8" sce:present-if="P"/>
  </datamodel>
</scxml>"#;

    let arm_b = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel><sce:field id="r" sce:type="uint8" sce:byte="0" sce:bit-size="8"/></datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_multi_parent.scxml"), parent).expect("write parent");
    std::fs::write(dir.join("codec_multi_disp.scxml"), dispatcher).expect("write disp");
    std::fs::write(dir.join("codec_multi_arm_a.scxml"), arm_a).expect("write arm_a");
    std::fs::write(dir.join("codec_multi_arm_b.scxml"), arm_b).expect("write arm_b");

    // Substring assertions on Rust emit — pin caller AND callee order
    // for THREE inputs. Single backend is enough for this invariant
    // since the shared per-language `embed_flag_bind_thread_args` /
    // `compute_flag_input_param_fragments` walk the same Vec for all
    // 6 backends; the round-trip downstream proves the wire is correct.
    let parent_out = sce_build::compile_forge_with_imports(
        parent,
        sce_build::DocumentLabel::symmetric("codec_multi_parent"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("parent multi-input codegen");
    let parent_body = parent_out
        .files
        .iter()
        .find(|(name, _)| name.contains("codec_multi_parent"))
        .map(|(_, b)| b.clone())
        .expect("parent emit");
    // The call's arguments, closed by its own parenthesis: the statement that
    // holds it notes a capacity the body reports and reads on (docs/adr/0077 §7),
    // which is no part of the order pinned here.
    assert!(
        parent_body.contains(
            "CodecMultiDisp::read_into(cursor, &mut _out.payload, \
             (header >> 5) & 0x1, \
             (header >> 6) & 0x1, \
             (header >> 7) & 0x1)"
        ),
        "caller MUST emit (N, M, P) at the embed-site decode call in flag-input \
         declaration order; got:\n{parent_body}"
    );

    let dispatcher_out = sce_build::compile_forge_with_imports(
        dispatcher,
        sce_build::DocumentLabel::symmetric("codec_multi_disp"),
        sce_build::generator::Language::Rust,
        &dir,
        &sce_build::ForgeCompileOptions::default(),
    )
    .expect("dispatcher multi-input codegen");
    let dispatcher_body = dispatcher_out
        .files
        .iter()
        .find(|(name, _)| name.ends_with("codec_multi_disp.rs"))
        .map(|(_, b)| b.clone())
        .expect("dispatcher emit");
    assert!(
        dispatcher_body.contains("pub fn decode(cursor: &mut SceCursor<'_>, n: u8, m: u8, p: u8)"),
        "dispatcher decode signature MUST emit (n, m, p) in flag-input declaration \
         order; got:\n{dispatcher_body}"
    );
    // The arm that reads the three inputs says them, so the encode is handed none
    // (docs/adr/0065 §6 R4e); the decode, above, still is.
    assert!(
        dispatcher_body.contains("pub fn encode<K: SceSink>(&self, w: &mut K) ->"),
        "dispatcher encode takes no input the arm says; got:\n{dispatcher_body}"
    );
    for input in ["n", "m", "p"] {
        assert!(
            dispatcher_body.contains(&format!("CodecMultiArmAWire::input_{input}(_b)")),
            "dispatcher reads `{input}` off the arm that says it; got:\n{dispatcher_body}"
        );
    }

    // Round-trip sidecar — encode with N=1, M=0, P=1 ⇒ wire layout
    // [header=0xA0, disp_tag=0x00, x, optN, optP] (5 bytes; optM
    // skipped because M=0). A swapped arg pair would either skip the
    // wrong byte at encode or read the wrong byte at decode.
    let sidecar = r#"
use ::sce_forge_runtime::codec::SceCursor;
use crate::codec_multi_parent::CodecMultiParent;
use crate::codec_multi_disp::{CodecMultiDisp, CodecMultiDispVariant};
use crate::codec_multi_arm_a::CodecMultiArmA;
use crate::codec_multi_arm_b::CodecMultiArmB;

#[test]
fn multi_input_round_trip_n1_m0_p1() {
    // Construct with N=1, P=1 (M=0 — bit 6 clear).
    let p = CodecMultiParent {
        header: 0xA0u8, // 0b1010_0000 — N at bit 5 + P at bit 7
        payload: CodecMultiDisp {
            disp_tag: 0x00u8,
            body: CodecMultiDispVariant::CodecMultiArmA(CodecMultiArmA {
                x:     0x11u8,
                opt_n: ::sce_forge_runtime::codec::Maybe::some(0x22u8),
                opt_m: ::sce_forge_runtime::codec::Maybe::none(),
                opt_p: ::sce_forge_runtime::codec::Maybe::some(0x44u8),
            }),
        },
    };
    let bytes = p.encode_to_vec().expect("encode");
    // 5 bytes: header + disp_tag + x + optN + optP (optM gated off)
    assert_eq!(
        bytes,
        vec![0xA0u8, 0x00u8, 0x11u8, 0x22u8, 0x44u8],
        "wire bytes for N=1,M=0,P=1 (optM byte must NOT appear)"
    );
    let mut cursor = SceCursor::new(&bytes);
    let decoded = CodecMultiParent::decode(&mut cursor)
        .expect("round-trip decode of well-formed multi-input frame");
    match decoded.payload.body {
        CodecMultiDispVariant::CodecMultiArmA(arm) => {
            assert_eq!(arm.x,     0x11,         "x");
            assert_eq!(arm.opt_n, ::sce_forge_runtime::codec::Maybe::some(0x22), "opt_n gated by N=1");
            assert_eq!(arm.opt_m, ::sce_forge_runtime::codec::Maybe::none(), "opt_m gated off by M=0");
            assert_eq!(arm.opt_p, ::sce_forge_runtime::codec::Maybe::some(0x44), "opt_p gated by P=1");
        }
        _ => panic!("expected ArmA"),
    }
    // Unused-import suppress for the cross-arm symbol on the test
    // case where only ArmA is exercised. Same pattern as the
    // axis1_inversion_embed_dispatcher_arg_order sidecar.
    let _ = std::mem::size_of::<CodecMultiArmB>();
}
"#;
    rustc_test_codec_set_with_extra(
        &dir,
        &[
            "codec_multi_parent.scxml",
            "codec_multi_disp.scxml",
            "codec_multi_arm_a.scxml",
            "codec_multi_arm_b.scxml",
        ],
        &[("codec_multi_parent_test.rs", sidecar)],
        "axis1_multi_input_order",
    )
    .expect(
        "multi-flag-input order round-trip MUST decode correctly with N=1,M=0,P=1 — any \
         swap of input args at the caller or callee site would either skip the wrong \
         byte at encode or read the wrong byte at decode",
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Regression gate for the present-if camelCase field-id bug fixed in
/// the same window as this test's `#[ignore]` removal. Author writes
/// `<sce:field id="optN" sce:present-if="N"/>` (camelCase, since SCE's
/// XML accepts any identifier shape). The Rust struct field is
/// snake-cased to `opt_n` per `LangCtx::codec_field_id`, but pre-fix
/// the streaming present-if helpers (`present_if_decode_fixed` and
/// siblings) and `streaming_fixed_field_encode_rust` baked the raw
/// `field.id` into the generated `let optN = ...` decode local and
/// `self.optN` encode read — producing `rustc E0425` on the ctor and
/// `E0609` on the encode site. Same family as
/// `axis1_inversion_embed_dispatcher_arg_order` (`07afcc45`): one
/// codegen site applied an identifier transform while a sibling
/// didn't, and downstream compilation surfaced the divergence.
///
/// Gate runs the 6-backend compile-smoke matrix. Rust catches the
/// original bug directly; the other 5 backends gate against future
/// template drift (e.g., someone snake-cases the Cpp struct field
/// without updating the helper-rendered references). Cpp/Kotlin keep
/// the camelCase identifier (their `codec_field_id` is identity);
/// Go pascal-cases to `OptN`; C11/Python snake-case to `opt_n`. The
/// shared invariant — across all 6 backends — is that the streaming
/// present-if statements reference the SAME identifier the struct
/// declaration emits.
#[test]
fn axis1_present_if_camelcase_field_compiles() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_camelcase_repro_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Two camelCase fields: one non-gated (`bigX`) and one gated
    // (`optY`). The non-gated form exercises
    // `streaming_fixed_field_encode_rust` — pre-fix that helper also
    // baked raw `field.id` into `w.write_u8(self.bigX)`, surfacing the
    // same E0609 once `has_present_if_fields` flipped the codec into
    // streaming mode. Both shapes must compile cleanly post-fix.
    let leaf = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="bigX" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="optY" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="N"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("codec_camelcase_repro.scxml"), leaf).expect("write leaf");

    // 6-backend compile-smoke matrix. Each backend compiles under its
    // own warnings-as-errors flag; the helpers degrade to skip-with-
    // warn when the toolchain is missing (CI may not carry every
    // compiler). Collect-then-assert so a multi-backend regression
    // lists every failing language at once rather than stopping at
    // the first.
    let mut failures: Vec<String> = Vec::new();

    if let Err(e) = rustc_compile_codec_set(
        &dir,
        &["codec_camelcase_repro.scxml"],
        "axis1_present_if_camelcase_repro_rust",
    ) {
        failures.push(format!("Rust:\n{e}"));
    }
    if let Err(e) = compile_codec_set_cpp(
        &dir,
        &["codec_camelcase_repro.scxml"],
        "axis1_present_if_camelcase_repro_cpp",
    ) {
        failures.push(format!("Cpp:\n{e}"));
    }
    if let Err(e) = compile_codec_set_kotlin(
        &dir,
        &["codec_camelcase_repro.scxml"],
        "axis1_present_if_camelcase_repro_kotlin",
    ) {
        failures.push(format!("Kotlin:\n{e}"));
    }
    if let Err(e) = compile_codec_set_go(
        &dir,
        &["codec_camelcase_repro.scxml"],
        "axis1_present_if_camelcase_repro_go",
    ) {
        failures.push(format!("Go:\n{e}"));
    }
    if let Err(e) = compile_codec_set_python(
        &dir,
        &["codec_camelcase_repro.scxml"],
        "axis1_present_if_camelcase_repro_python",
    ) {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = compile_codec_set_c11(
        &dir,
        &["codec_camelcase_repro.scxml"],
        "axis1_present_if_camelcase_repro_c11",
    ) {
        failures.push(format!("C11:\n{e}"));
    }

    assert!(
        failures.is_empty(),
        "camelCase field id with sce:present-if must produce compilable code on \
         every backend — pre-fix the Rust helper baked raw `field.id` into the \
         streaming statements while the struct declaration applied snake_case. \
         Failures:\n\n{}",
        failures.join("\n\n"),
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Sibling of `axis1_present_if_camelcase_field_compiles` — same root
/// cause (helper-rendered Rust code embedding raw `field.id` against
/// a snake-cased struct declaration), different field kinds. The
/// present-if fix covered `present_if_*` helpers; this test pins the
/// fix that extends through `repeat_streaming_*`, `embed_streaming_*`,
/// and `tlv_chain_streaming_*` (decode/encode/gated variants), plus
/// cross-references like `count` / `embed-length-from` / sibling len
/// fields that name another camelCase identifier inside the helper
/// output.
///
/// Each kind authors a camelCase id (`myItems` / `myChild` /
/// `myChain`) plus where applicable a camelCase sibling-ref
/// (`lenN`) so both the field-id and sibling-id transforms are
/// exercised. Compile-smoke on all 6 backends per kind; collect-then-
/// assert lists every (kind, backend) pair that regresses.
#[test]
fn axis1_camelcase_field_kinds_compile() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();

    // Shared inner codec used by repeat / embed (1-byte body).
    let inner = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="b" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    // TLV entry shape (mirrors codec_tlv_entry.scxml): type byte +
    // length byte + length-ref body. Kept inline so the fixture is
    // self-contained.
    let tlv_entry = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <datamodel>
    <sce:field id="entry_type" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="entry_len"  sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:field id="entry_body" sce:type="bytes" sce:byte="2"
               sce:bit-size="length-ref" sce:length-field="entry_len"
               sce:max-size="8"/>
  </datamodel>
</scxml>"#;

    // Per-kind parent codec, each with a camelCase id (and where
    // applicable a camelCase sibling-ref).
    let repeat_parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="camelcase_inner.scxml" kind="codec" as="camelcase_inner"/>
  <datamodel>
    <sce:field  id="lenN"     sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="myItems"  sce:byte="1" type="camelcase_inner"
                count="lenN" max-count="8"/>
  </datamodel>
</scxml>"#;

    let embed_parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="camelcase_inner.scxml" kind="codec" as="camelcase_inner"/>
  <datamodel>
    <sce:embed id="myChild" type="camelcase_inner" sce:byte="0"/>
  </datamodel>
</scxml>"#;

    let tlv_parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="camelcase_tlv_entry.scxml" kind="codec" as="camelcase_tlv_entry"/>
  <datamodel>
    <sce:tlv-chain id="myChain" type="camelcase_tlv_entry"
                   sce:byte="0" max-depth="4"/>
  </datamodel>
</scxml>"#;

    let kinds: &[(&str, &str, &str, &[&str])] = &[
        (
            "repeat",
            "camelcase_inner.scxml",
            "camelcase_repeat_parent.scxml",
            &["camelcase_inner.scxml", "camelcase_repeat_parent.scxml"],
        ),
        (
            "embed",
            "camelcase_inner.scxml",
            "camelcase_embed_parent.scxml",
            &["camelcase_inner.scxml", "camelcase_embed_parent.scxml"],
        ),
        (
            "tlv_chain",
            "camelcase_tlv_entry.scxml",
            "camelcase_tlv_parent.scxml",
            &["camelcase_tlv_entry.scxml", "camelcase_tlv_parent.scxml"],
        ),
    ];

    let mut failures: Vec<String> = Vec::new();

    for (kind, inner_name, parent_name, scxmls) in kinds {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sce_camelcase_kind_{kind}_{pid}_{id}"));
        std::fs::create_dir_all(&dir).expect("mkdir fixture");

        let inner_body = if *kind == "tlv_chain" {
            tlv_entry
        } else {
            inner
        };
        let parent_body = match *kind {
            "repeat" => repeat_parent,
            "embed" => embed_parent,
            "tlv_chain" => tlv_parent,
            _ => unreachable!(),
        };
        std::fs::write(dir.join(inner_name), inner_body).expect("write inner");
        std::fs::write(dir.join(parent_name), parent_body).expect("write parent");

        let test_id = format!("axis1_camelcase_{kind}");

        if let Err(e) = rustc_compile_codec_set(&dir, scxmls, &format!("{test_id}_rust")) {
            failures.push(format!("[{kind}] Rust:\n{e}"));
        }
        if let Err(e) = compile_codec_set_cpp(&dir, scxmls, &format!("{test_id}_cpp")) {
            failures.push(format!("[{kind}] Cpp:\n{e}"));
        }
        if let Err(e) = compile_codec_set_kotlin(&dir, scxmls, &format!("{test_id}_kotlin")) {
            failures.push(format!("[{kind}] Kotlin:\n{e}"));
        }
        if let Err(e) = compile_codec_set_go(&dir, scxmls, &format!("{test_id}_go")) {
            failures.push(format!("[{kind}] Go:\n{e}"));
        }
        if let Err(e) = compile_codec_set_python(&dir, scxmls, &format!("{test_id}_python")) {
            failures.push(format!("[{kind}] Python:\n{e}"));
        }
        if let Err(e) = compile_codec_set_c11(&dir, scxmls, &format!("{test_id}_c11")) {
            failures.push(format!("[{kind}] C11:\n{e}"));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    assert!(
        failures.is_empty(),
        "camelCase field ids on repeat / embed / tlv-chain must produce \
         compilable code on every backend — pre-fix the Rust helpers in \
         the repeat_streaming_* / embed_streaming_* / tlv_chain_streaming_* \
         family baked raw `field.id` against snake-cased struct fields. \
         Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

/// Cross-codec sibling-reference companion to
/// `axis1_camelcase_field_kinds_compile`. The previous two tests
/// covered camelCase field ids declared inside ONE codec; this test
/// pins the same root cause when an identifier crosses a codec
/// boundary via `<sce:flag-bind source="X.Y"/>` and
/// `<sce:variant-dispatch flag="X.Y"/>` on a parent's `<sce:import>`.
/// Pre-fix the helpers `embed_flag_bind_thread_args` and
/// `caller_tag_arg_decode` emitted raw `self.<camelCase>` /
/// `<camelCase>` against snake-cased Rust struct fields, producing
/// E0425/E0609 the moment the parent's flags carrier used a
/// camelCase id (`myHeader`).
#[test]
fn axis1_camelcase_cross_codec_refs_compile() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("sce_camelcase_xref_{pid}_{id}"));
    std::fs::create_dir_all(&dir).expect("mkdir fixture");

    // Inner codec declares a flag-input — parent threads a bit
    // extracted from its camelCase flags carrier via flag-bind.
    let inner = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:flag-inputs>
    <sce:flag-input name="M" width="1"/>
  </sce:flag-inputs>
  <datamodel>
    <sce:field id="b" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#;

    // Parent uses camelCase `myHeader` flags carrier; flag-bind
    // threads its M bit into the inner's M flag-input. The bit
    // extract appears at both decode-site (bare local) and encode-
    // site (`self.<carrier>`); both must resolve to snake-cased
    // `my_header` in Rust.
    let parent = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big">
  <sce:import src="camelcase_xref_inner.scxml" kind="codec" as="camelcase_xref_inner">
    <sce:flag-bind input="M" source="myHeader.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="myHeader" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="M" bit="0"/>
    </sce:flags>
    <sce:embed id="payload" type="camelcase_xref_inner" sce:byte="1"/>
  </datamodel>
</scxml>"#;

    std::fs::write(dir.join("camelcase_xref_inner.scxml"), inner).expect("write inner");
    std::fs::write(dir.join("camelcase_xref_parent.scxml"), parent).expect("write parent");

    let scxmls = &["camelcase_xref_inner.scxml", "camelcase_xref_parent.scxml"];
    let mut failures: Vec<String> = Vec::new();

    if let Err(e) = rustc_compile_codec_set(&dir, scxmls, "axis1_camelcase_xref_rust") {
        failures.push(format!("Rust:\n{e}"));
    }
    if let Err(e) = compile_codec_set_cpp(&dir, scxmls, "axis1_camelcase_xref_cpp") {
        failures.push(format!("Cpp:\n{e}"));
    }
    if let Err(e) = compile_codec_set_kotlin(&dir, scxmls, "axis1_camelcase_xref_kotlin") {
        failures.push(format!("Kotlin:\n{e}"));
    }
    if let Err(e) = compile_codec_set_go(&dir, scxmls, "axis1_camelcase_xref_go") {
        failures.push(format!("Go:\n{e}"));
    }
    if let Err(e) = compile_codec_set_python(&dir, scxmls, "axis1_camelcase_xref_python") {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = compile_codec_set_c11(&dir, scxmls, "axis1_camelcase_xref_c11") {
        failures.push(format!("C11:\n{e}"));
    }

    assert!(
        failures.is_empty(),
        "camelCase flags-carrier id referenced by <sce:flag-bind source=\"X.Y\"/> \
         (and the parallel <sce:variant-dispatch flag=\"X.Y\"/> path) must produce \
         compilable code on every backend — pre-fix the Rust arms in \
         embed_flag_bind_thread_args and caller_tag_arg_decode baked raw \
         carrier names against snake-cased Rust struct fields. \
         Failures:\n\n{}",
        failures.join("\n\n"),
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ── A codec held under an alias that is not its name ─────

/// The codecs the aliased parents hold, each read from the resources and
/// written under its own name.
const ALIASED_HELD: [&str; 4] = [
    "codec_variant_session_open.scxml",
    "codec_variant_session_close.scxml",
    "codec_repeat_elem.scxml",
    "codec_chain_prev_entry.scxml",
];

/// A variant whose arms and whose catch-all hold codecs imported under
/// aliases that are not their names; the arm the value is made with by
/// default is one of them.
const ALIASED_VARIANT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="aliased_variant">
  <sce:import src="codec_variant_session_open.scxml" kind="codec" as="held_open"/>
  <sce:import src="codec_variant_session_close.scxml" kind="codec" as="held_close"/>
  <datamodel>
    <data id="msg_id" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="msg_id">
      <sce:arm value="0x01" type="held_open"/>
      <sce:arm value="0x02" type="held_close" default="true"/>
      <sce:default type="held_close"/>
    </sce:variant>
  </datamodel>
</scxml>"#;

/// A body of a codec imported under an alias that is not its name.
const ALIASED_EMBED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="aliased_embed">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="held_element"/>
  <datamodel>
    <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:embed id="first" type="held_element" sce:byte="1"/>
  </datamodel>
</scxml>"#;

/// A list of entries of a codec imported under an alias that is not its name.
const ALIASED_REPEAT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="aliased_repeat">
  <sce:import src="codec_repeat_elem.scxml" kind="codec" as="held_element"/>
  <datamodel>
    <sce:field id="num_frags" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="frags" type="held_element" sce:byte="1"
                count="num_frags" max-count="32"/>
  </datamodel>
</scxml>"#;

/// A chain of entries of a codec imported under an alias that is not its name,
/// closed by a flag of its entries and telling each entry whether the one
/// before it was of a kind, the kind read off a flag of the entry's carrier:
/// `codec_chain_prev_carrier` under an alias.
const ALIASED_CHAIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="aliased_chain">
  <sce:import src="codec_chain_prev_entry.scxml" kind="codec" as="held_entry">
    <sce:flag-bind input="tagged" source="head.T"/>
  </sce:import>
  <datamodel>
    <sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="T" bit="0"/>
    </sce:flags>
    <sce:tlv-chain id="entries" type="held_entry" sce:byte="1"
                   max-depth="4" terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header.ext_id">
      <sce:entry-flag-bind input="after_marker" previous-entry-id="0x4"/>
    </sce:tlv-chain>
  </datamodel>
</scxml>"#;

/// The parents that hold a codec under an alias, by file name, with the
/// aliases each gives.
const ALIASED_PARENTS: [(&str, &str, &[&str]); 4] = [
    (
        "aliased_variant.scxml",
        ALIASED_VARIANT,
        &["held_open", "held_close"],
    ),
    ("aliased_embed.scxml", ALIASED_EMBED, &["held_element"]),
    ("aliased_repeat.scxml", ALIASED_REPEAT, &["held_element"]),
    ("aliased_chain.scxml", ALIASED_CHAIN, &["held_entry"]),
];

/// The held codecs and the aliased parents in a scratch directory, and the set
/// a compile reads, the held codecs before the parents that import them.
fn aliased_fixtures() -> (tempfile::TempDir, Vec<&'static str>) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in ALIASED_HELD {
        std::fs::copy(resource_dir().join(name), dir.path().join(name))
            .unwrap_or_else(|e| panic!("copy {name}: {e}"));
    }
    for (name, text, _) in ALIASED_PARENTS {
        std::fs::write(dir.path().join(name), text).unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let mut set: Vec<&'static str> = ALIASED_HELD.to_vec();
    set.extend(ALIASED_PARENTS.map(|(name, _, _)| name));
    (dir, set)
}

/// The file `language` writes for the document `document` of `dir` itself, of
/// those a generation of it writes with the codecs it holds.
fn own_file(dir: &Path, document: &str, language: sce_build::generator::Language) -> String {
    use sce_build::generator::Language;
    let stem = document.trim_end_matches(".scxml");
    let own = match language {
        Language::C11 => format!("{stem}.h"),
        Language::Go => format!("{stem}.go"),
        Language::Rust | Language::Cpp | Language::Kotlin | Language::Python | Language::Swift => {
            panic!("{language:?}: no own file is read here")
        }
    };
    generate_files_for_codec_set(dir, &[document], language)
        .unwrap_or_else(|e| panic!("{language:?}: {document} generates: {e}"))
        .into_iter()
        .find(|(name, _)| {
            Path::new(name).file_name().and_then(|n| n.to_str()) == Some(own.as_str())
        })
        .map(|(_, text)| text)
        .unwrap_or_else(|| panic!("{language:?}: {document} writes no `{own}`"))
}

/// A codec held under an alias is called by the symbols the held codec
/// declares, which its own name spells: on C11 its struct, its decode, the
/// encode over its source, its check, the functions of the inputs it says,
/// the getter of a flag of a chain's entry and the initializer of its default
/// value; on Go its package's decoder. The alias names only what the parent
/// declares for it (an arm's kind and member, a variant's arm type), and no
/// symbol of the held codec is spelled from it, which neither header declares.
///
/// Turns red where `resolve_variant_arm_decoder` or
/// `resolve_variant_arm_encoder` spells a decoder or an encoder from the alias,
/// where the C11 `c_inner_default_init_macro` does, where
/// `chain_entry_identifier` prefixes a C11 getter by the alias, or where
/// `c11_source::body_prefix` or `printed_body` spells a prefix from it.
#[test]
fn a_codec_held_under_an_alias_is_called_by_its_own_name() {
    use sce_build::generator::Language;
    let (dir, _) = aliased_fixtures();
    // The symbols each parent's C11 header calls the codec it holds by, and
    // what its Go file calls the codec's decoder by.
    let expected: [(&str, &[&str], &[&str]); 4] = [
        (
            "aliased_variant.scxml",
            &[
                "codec_variant_session_open_t held_open;",
                "codec_variant_session_open_decode(cursor, &out->body.arm.held_open",
                "codec_variant_session_close_decode(cursor, &out->body.arm.held_close",
                "codec_variant_session_close_decode(cursor, &out->body.arm.default_body",
                ".held_close = CODEC_VARIANT_SESSION_CLOSE_DEFAULT_INIT",
                "codec_variant_session_open_source_ref_t held_open;",
                "codec_variant_session_open_value_source()",
                "codec_variant_session_open_encode_source(",
                "codec_variant_session_close_check_value(",
            ],
            &[
                "codec_variant_session_open.DecodeCodecVariantSessionOpen(cursor)",
                "codec_variant_session_close.DecodeCodecVariantSessionClose(cursor)",
            ],
        ),
        (
            "aliased_embed.scxml",
            &[
                "codec_repeat_elem_t first;",
                "codec_repeat_elem_decode(cursor, &out->first)",
                "codec_repeat_elem_source_ref_t (*first)(const void *ctx);",
                "codec_repeat_elem_value_source()",
                "codec_repeat_elem_encode_source(",
                "codec_repeat_elem_check_value(&self->first)",
            ],
            &["codec_repeat_elem.DecodeCodecRepeatElem(cursor)"],
        ),
        (
            "aliased_repeat.scxml",
            &[
                "codec_repeat_elem_t frags[",
                "codec_repeat_elem_decode(cursor, &out->frags[",
                "codec_repeat_elem_source_t *entry",
                "codec_repeat_elem_value_source()",
                "codec_repeat_elem_encode_source(",
                "codec_repeat_elem_check_value(&self->frags[",
            ],
            &["codec_repeat_elem.DecodeCodecRepeatElem(cursor)"],
        ),
        (
            "aliased_chain.scxml",
            &[
                "codec_chain_prev_entry_t entries[",
                "codec_chain_prev_entry_decode(cursor, &out->entries[",
                "codec_chain_prev_entry_z(&out->entries[_just])",
                "codec_chain_prev_entry_ext_id(&out->entries[_just])",
                "codec_chain_prev_entry_input_tagged(",
                "codec_chain_prev_entry_value_source()",
            ],
            &["codec_chain_prev_entry.DecodeCodecChainPrevEntry(cursor"],
        ),
    ];
    for ((document, c11, go), (_, _, aliases)) in expected.iter().zip(ALIASED_PARENTS) {
        let header = own_file(dir.path(), document, Language::C11);
        for needle in *c11 {
            assert!(
                header.contains(needle),
                "{document}: the C11 header calls the held codec by `{needle}`:\n{header}"
            );
        }
        let package = own_file(dir.path(), document, Language::Go);
        for needle in *go {
            assert!(
                package.contains(needle),
                "{document}: the Go file calls the held codec by `{needle}`:\n{package}"
            );
        }
        for alias in aliases {
            let upper = alias.to_uppercase();
            for symbol in [
                format!("{alias}_t "),
                format!("{alias}_decode("),
                format!("{alias}_encode("),
                format!("{alias}_encoded_t"),
                format!("{alias}_source"),
                format!("{alias}_value_source("),
                format!("{alias}_check_value("),
                format!("{alias}_input_"),
                format!("{alias}_body_ref_t"),
                format!("{alias}_z("),
                format!("{alias}_ext_id("),
                format!("{upper}_DEFAULT_INIT"),
            ] {
                assert!(
                    !header.contains(&symbol),
                    "{document}: the C11 header spells `{symbol}` from the alias `{alias}`, \
                     which the held codec does not declare:\n{header}"
                );
            }
            assert!(
                !package.contains(&format!("{alias}.")),
                "{document}: the Go file names a package by the alias `{alias}`, which \
                 no import declares:\n{package}"
            );
        }
    }
}

/// The parents that hold a codec under an alias, and the codecs they hold,
/// compile on every backend with the strictest warnings: C11 has no implicit
/// declaration of a function its header calls, and Go no package its file
/// does not import.
///
/// Turns red where any backend calls a held codec by its alias.
#[test]
fn a_codec_held_under_an_alias_compiles_on_every_backend() {
    let (dir, set) = aliased_fixtures();
    let dir = dir.path();
    let mut failures: Vec<String> = Vec::new();
    if let Err(e) = rustc_compile_codec_set(dir, &set, "aliased_held_rust") {
        failures.push(format!("Rust:\n{e}"));
    }
    if let Err(e) = compile_codec_set_cpp(dir, &set, "aliased_held_cpp") {
        failures.push(format!("Cpp:\n{e}"));
    }
    if let Err(e) = compile_codec_set_kotlin(dir, &set, "aliased_held_kotlin") {
        failures.push(format!("Kotlin:\n{e}"));
    }
    if let Err(e) = compile_codec_set_go(dir, &set, "aliased_held_go") {
        failures.push(format!("Go:\n{e}"));
    }
    if let Err(e) = compile_codec_set_python(dir, &set, "aliased_held_python") {
        failures.push(format!("Python:\n{e}"));
    }
    if let Err(e) = compile_codec_set_c11(dir, &set, "aliased_held_c11") {
        failures.push(format!("C11:\n{e}"));
    }
    assert!(
        failures.is_empty(),
        "a codec held under an alias that is not its name must compile on every \
         backend. Failures:\n\n{}",
        failures.join("\n\n"),
    );
}

// ── §synth-5-B B2 declared test-vectors — algorithm kind ─────

/// SCE Protocol-Synthesis RFC §synth-5-B B2: a `<sce:test-vector>` an author
/// writes is a claim about what the emitted code computes, and codegen
/// turns it into an executable `#[test]` sidecar. For the algorithm
/// kind nothing ever ran those sidecars — they were emitted and
/// dropped, so the claim stayed a comment.
///
/// What that cost, measured: rewriting `rust_binop`'s `BitXor` arm to
/// `"|"` corrupts CRC16 into a value that is not a CRC at all, and the
/// whole workspace stays green once the two byte goldens are refreshed
/// — 3221 passed, 0 failed. The only thing standing between that edit
/// and a release was a reviewer reading `crc << 1 | 0x1021` in a
/// golden diff and doing the polynomial in their head.
///
/// The declared vector is worth running because its value does not
/// come from us: `0x29B1` over `"123456789"` is the published
/// CRC-16/CCITT-FALSE check value, so it cannot drift along with the
/// generator the way a golden does.
///
/// Fixtures are discovered by scanning rather than by list. Wiring a
/// new fixture into a hand-kept list is precisely the step that was
/// missed here, and a list would let the next one be missed the same
/// way. The lower bound guards only the scan itself — a glob that
/// matches nothing would otherwise report success over an empty set.
#[test]
fn algorithm_declared_test_vectors_execute() {
    let dir = resource_dir();
    let mut fixtures: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("read the forge resource dir") {
        let path = entry.expect("read a resource dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("scxml") {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("read a forge fixture");
        if !src.contains(r#"sce:kind="algorithm""#) {
            continue;
        }
        // Strip XML comments before looking for the element. Fixtures
        // discuss `<sce:test-vector>` in their header comments, and
        // matching that text once picked up a fixture with no vector to
        // run, inflating this gate's own lower bound past what the tree
        // actually declares.
        let declarations = strip_xml_comments(&src);
        if !declarations.contains("<sce:test-vector") {
            continue;
        }
        fixtures.push(
            path.file_name()
                .and_then(|n| n.to_str())
                .expect("fixture filename is valid UTF-8")
                .to_string(),
        );
    }
    fixtures.sort();

    // Counted on the tree that wrote rows of every argument and return
    // form: algorithm_crc16, algorithm_cobs_encode, algorithm_bytes_squeeze
    // (byte strings in and out), algorithm_text_buffer (a text built in a
    // buffer), algorithm_bytes_equal (two `<sce:given>` byte strings) and
    // algorithm_tick_elapsed (three numbers). Raise it when more land —
    // never lower it to match a scan that came back short.
    const DECLARED_VECTOR_FIXTURES: usize = 6;
    assert!(
        fixtures.len() >= DECLARED_VECTOR_FIXTURES,
        "found {} algorithm fixtures declaring <sce:test-vector>, expected at \
         least {DECLARED_VECTOR_FIXTURES}. A scan that comes back short means \
         the discovery is broken, not that the vectors went away — this gate \
         would then run nothing and still pass.",
        fixtures.len(),
    );

    let names: Vec<&str> = fixtures.iter().map(String::as_str).collect();
    rustc_test_codec_set(&dir, &names, "algorithm_vectors").unwrap_or_else(|e| {
        panic!(
            "the algorithm kind's declared <sce:test-vector> assertions must \
             hold when run. Fixtures: {names:?}\n{e}"
        )
    });
}

/// Remove XML comments so a scan reads declarations rather than prose.
fn strip_xml_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(open) = rest.find("<!--") {
        out.push_str(&rest[..open]);
        rest = match rest[open..].find("-->") {
            Some(close) => &rest[open + close + 3..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

// ── transform kind — computed values, not emitted text ─────────

/// The transform kind is "input -> computation -> output", and until
/// now nothing checked the computation.
///
/// Measured: rewriting `rust_binop`'s `Add` arm to `"-"` makes
/// `forge_rust_transform_multi_output` fail as an **Output mismatch**
/// and nothing else — refresh the golden and a Celsius-to-Fahrenheit
/// converter that subtracts 32 ships green. That is the state the
/// algorithm kind was in before its declared vectors were run.
///
/// `<sce:test-vector>` cannot express this yet: the parser accepts it
/// on `Algorithm | Codec` only, and its sidecar binds one scalar
/// return rather than a transform's named outputs. Widening it is a
/// schema change, so the assertions are injected here instead — the
/// same route `forge_rust_algorithm_cobs_encode_runtime` takes.
///
/// Two of the three fixtures are checkable against something outside
/// this repository, which is why they carry the load: the
/// Celsius/Fahrenheit/Kelvin relations are defined, and nibble
/// extraction is fixed by what a nibble is. `transform_temperature`'s
/// sensor scaling is the fixture's own contract, so its case restates
/// the arithmetic independently rather than importing a constant —
/// if someone edits that fixture's `expr`, this must be updated with
/// it, and failing loudly is the intended behaviour.
#[test]
fn transform_rust_emit_computes_the_declared_conversions() {
    const CASES: &str = r#"
#[cfg(test)]
mod transform_value_cases {
    use crate::transform_multi_output::{compute_fahrenheit, compute_kelvin};
    use crate::transform_bitwise::{compute_high_nibble, compute_low_nibble};
    use crate::transform_temperature::compute_temperature;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn celsius_to_fahrenheit_matches_the_defined_scale() {
        // Water's freezing and boiling points, and the point where the
        // two scales read alike — three points pin slope and offset,
        // so a wrong multiplier and a wrong constant cannot cancel.
        assert!(close(compute_fahrenheit(0.0), 32.0));
        assert!(close(compute_fahrenheit(100.0), 212.0));
        assert!(close(compute_fahrenheit(-40.0), -40.0));
    }

    #[test]
    fn celsius_to_kelvin_matches_the_defined_offset() {
        assert!(close(compute_kelvin(0.0), 273.15));
        assert!(close(compute_kelvin(-273.15), 0.0));
    }

    #[test]
    fn nibble_extraction_splits_the_byte() {
        assert_eq!(compute_high_nibble(0xAB), 0x0A);
        assert_eq!(compute_low_nibble(0xAB), 0x0B);
        // A high bit set must not leak across the split.
        assert_eq!(compute_high_nibble(0xF0), 0x0F);
        assert_eq!(compute_low_nibble(0xF0), 0x00);
    }

    #[test]
    fn sensor_scaling_applies_gain_then_offset() {
        // `raw * 0.1 - 40.0`, restated: 400 sits at the offset, and a
        // 250-count step is 25 degrees. Order matters — applying the
        // offset first would put these at -39.96 and -14.96.
        assert!(close(compute_temperature(400), 0.0));
        assert!(close(compute_temperature(650), 25.0));
        assert!(close(compute_temperature(0), -40.0));
    }
}
"#;

    rustc_test_codec_set_with_extra(
        &resource_dir(),
        &[
            "transform_multi_output.scxml",
            "transform_bitwise.scxml",
            "transform_temperature.scxml",
        ],
        &[("transform_value_cases.rs", CASES)],
        "transform_values",
    )
    .unwrap_or_else(|e| panic!("the emitted transforms must compute their declared values\n{e}"));
}

// ── procedure kind — the retry bound, exercised ────────────────

/// The procedure kind's contract is which branch it takes and how
/// many times, and until now only its emitted text was checked.
///
/// `procedure_security_access` is a UDS security-access exchange with
/// `maxRetries` = 3 and a guard pair (`retryCount < maxRetries` /
/// `retryCount >= maxRetries`). Getting that bound wrong is not a
/// cosmetic defect on a real ECU — retrying past the limit is how a
/// security-access attempt counter locks the module out.
///
/// Both arms are exercised because either alone is satisfiable by a
/// broken machine: a procedure that never retries reaches `error`
/// too, and one that ignores the guard entirely still reaches `done`
/// on the happy path. Pinning the request *count* is what separates
/// them, and it is derived from the fixture's own `maxRetries` rather
/// than from anything codegen emitted.
#[test]
fn procedure_rust_emit_honours_the_declared_retry_bound() {
    const CASES: &str = r#"
#[cfg(test)]
mod procedure_retry_cases {
    use crate::procedure_security_access::execute;
    use ::sce_forge_runtime::procedure::ProcedureServiceResponse;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// `maxRetries` in the fixture. The first SecurityAccess attempt is
    /// not a retry, so a bound of N permits N + 1 attempts in total.
    const MAX_RETRIES: usize = 3;

    #[test]
    fn a_failing_seed_request_stops_at_the_retry_bound() {
        let seed_requests = Rc::new(RefCell::new(0usize));
        let counter = Rc::clone(&seed_requests);
        let result = execute(
            move |req| {
                let ok = req.service != "SecurityAccess";
                if req.service == "SecurityAccess" && req.subfunc.as_deref() == Some("0x01") {
                    *counter.borrow_mut() += 1;
                }
                ProcedureServiceResponse { success: ok, data: String::new() }
            },
            |seed| seed.to_vec(),
            0x7E0,
        );
        assert!(result.completed, "the procedure must reach a final state");
        assert_eq!(result.final_state, "error");
        assert_eq!(result.done_data.get("result").map(String::as_str), Some("failure"));
        assert_eq!(
            *seed_requests.borrow(),
            MAX_RETRIES + 1,
            "the seed request must be attempted once plus MAX_RETRIES times; a \
             different count means the guard pair is not bounding the loop"
        );
    }

    #[test]
    fn a_succeeding_exchange_reaches_done_without_retrying() {
        let seed_requests = Rc::new(RefCell::new(0usize));
        let key_payloads: Rc<RefCell<Vec<Vec<u8>>>> = Rc::new(RefCell::new(Vec::new()));
        let counter = Rc::clone(&seed_requests);
        let payloads = Rc::clone(&key_payloads);
        let result = execute(
            move |req| {
                if req.service == "SecurityAccess" && req.subfunc.as_deref() == Some("0x01") {
                    *counter.borrow_mut() += 1;
                    return ProcedureServiceResponse { success: true, data: "SEED".into() };
                }
                if req.service == "SecurityAccess" && req.subfunc.as_deref() == Some("0x02") {
                    payloads.borrow_mut().push(req.payload.clone().unwrap_or_default());
                }
                ProcedureServiceResponse { success: true, data: String::new() }
            },
            |seed| {
                let mut key = seed.to_vec();
                key.push(0xFF);
                key
            },
            0x7E0,
        );
        assert!(result.completed);
        assert_eq!(result.final_state, "done");
        assert_eq!(result.done_data.get("result").map(String::as_str), Some("success"));
        assert_eq!(*seed_requests.borrow(), 1, "a clean exchange must not retry");
        // The key is computed from the seed the ECU returned, not from
        // an empty buffer — the `computeKey(seed)` binding is the point.
        let sent = key_payloads.borrow();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0], b"SEED\xFF".to_vec());
    }
}
"#;

    rustc_test_codec_set_with_extra(
        &resource_dir(),
        &["procedure_security_access.scxml"],
        &[("procedure_retry_cases.rs", CASES)],
        "procedure_retry",
    )
    .unwrap_or_else(|e| panic!("the emitted procedure must honour its retry bound\n{e}"));
}

// ── A `<send>` address reaches the service as the same text everywhere ──
//
// SCE_FORGE.md §4.5: an integer address is sent in decimal, a string as
// written. The C11 generator sent `""` for every address, and no C fixture's
// handler read it, which is how that held — the driver below is the handler
// that reads it.

/// The C11 procedure hands its handler each address form as text, and the
/// runtime's formatter spells the integer extremes a printf without 64-bit
/// conversions could not.
fn run_procedure_address_forms_c11(test_id: &str) -> Result<(), String> {
    if lacks(test_id, "gcc") {
        return Ok(());
    }
    let proj_dir = cobs_proj_dir("c11", test_id)?;
    let all_files = generate_files_for_codec_set(
        &resource_dir(),
        &["procedure_address_forms.scxml"],
        sce_build::generator::Language::C11,
    )?;
    write_flat_emit(&proj_dir, &all_files, "h").map_err(|e| format!("{test_id}: {e}"))?;

    let driver = format!(
        "/* Driver for {test_id}: records the address text each <send> hands\n\
         \x20* its handler, and checks the runtime formatter at the extremes. */\n\
         #include \"procedure_address_forms.h\"\n\
         #include <stdio.h>\n\
         #include <string.h>\n\
         \n\
         static char seen[3][SCE_FORGE_DECIMAL_MAX + 8];\n\
         static int sends = 0;\n\
         \n\
         static sce_forge_procedure_service_response_t handler(\n\
         \x20   const sce_forge_procedure_service_request_t *req, void *user_data) {{\n\
         \x20   (void)user_data;\n\
         \x20   sce_forge_procedure_service_response_t response = {{0}};\n\
         \x20   if (sends < 3 && req->has_addr) {{\n\
         \x20       strncpy(seen[sends], req->addr, sizeof seen[sends] - 1u);\n\
         \x20   }}\n\
         \x20   ++sends;\n\
         \x20   response.success = true;\n\
         \x20   return response;\n\
         }}\n\
         \n\
         static int expect(const char *what, const char *got, const char *want) {{\n\
         \x20   if (strcmp(got, want) != 0) {{\n\
         \x20       printf(\"%s: sent \\\"%s\\\", expected \\\"%s\\\"\\n\", what, got, want);\n\
         \x20       return 1;\n\
         \x20   }}\n\
         \x20   return 0;\n\
         }}\n\
         \n\
         int main(void) {{\n\
         \x20   (void)procedure_address_forms_execute(handler, NULL, 4294967295u, -32768, \"gw-1\");\n\
         \x20   int failed = 0;\n\
         \x20   failed |= expect(\"unsigned\", seen[0], \"4294967295\");\n\
         \x20   failed |= expect(\"signed\", seen[1], \"-32768\");\n\
         \x20   failed |= expect(\"text\", seen[2], \"gw-1\");\n\
         \x20   char buf[SCE_FORGE_DECIMAL_MAX];\n\
         \x20   failed |= expect(\"u64 zero\", sce_forge_decimal_u64(buf, 0u), \"0\");\n\
         \x20   failed |= expect(\"u64 max\", sce_forge_decimal_u64(buf, UINT64_MAX), \"18446744073709551615\");\n\
         \x20   failed |= expect(\"i64 min\", sce_forge_decimal_i64(buf, INT64_MIN), \"-9223372036854775808\");\n\
         \x20   failed |= expect(\"i64 -1\", sce_forge_decimal_i64(buf, -1), \"-1\");\n\
         \x20   return failed;\n\
         }}\n"
    );
    std::fs::write(proj_dir.join("driver.c"), driver)
        .map_err(|e| format!("write driver.c: {e}"))?;

    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("gcc");
    build
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .args(c11_include_args()?)
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.c");
    run_cobs_driver(build, &proj_dir, test_id, "gcc-build")?;
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "c11-run",
    )?;
    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

#[test]
fn forge_c11_procedure_sends_each_address_form_as_text() {
    run_procedure_address_forms_c11("procedure_address_forms_c11")
        .unwrap_or_else(|e| panic!("the C11 procedure must send its addresses as text\n{e}"));
}

/// Every other backend compiles the three forms — C++ in particular, whose
/// `std::to_string` has no overload for the string address.
#[test]
fn procedure_address_forms_compile_on_every_backend() {
    let dir = resource_dir();
    let doc = ["procedure_address_forms.scxml"];
    compile_codec_set_cpp(&dir, &doc, "procedure_address_forms_cpp")
        .unwrap_or_else(|e| panic!("C++:\n{e}"));
    rustc_compile_codec_set(&dir, &doc, "procedure_address_forms_rust")
        .unwrap_or_else(|e| panic!("Rust:\n{e}"));
    compile_codec_set_go(&dir, &doc, "procedure_address_forms_go")
        .unwrap_or_else(|e| panic!("Go:\n{e}"));
    compile_codec_set_python(&dir, &doc, "procedure_address_forms_python")
        .unwrap_or_else(|e| panic!("Python:\n{e}"));
    compile_codec_set_kotlin(&dir, &doc, "procedure_address_forms_kotlin")
        .unwrap_or_else(|e| panic!("Kotlin:\n{e}"));
}

// ── A range bound at the type's own extreme carries no comparison ──
//
// Its comparison is a tautology gcc refuses under -Werror=type-limits (the
// C and C++ gates build with -Wextra -Werror) and rustc under
// -Dunused_comparisons (the Rust gate denies warnings). The elision was
// unsigned-only, and its lower half compared the spelling `"0"`, so a signed
// field at either extreme — and `0x00` — reached those builds.

#[test]
fn validator_integer_extremes_compile_on_every_backend() {
    let dir = resource_dir();
    let doc = ["validator_integer_extremes.scxml"];
    compile_codec_set_c11(&dir, &doc, "validator_integer_extremes_c11")
        .unwrap_or_else(|e| panic!("C11:\n{e}"));
    compile_codec_set_cpp(&dir, &doc, "validator_integer_extremes_cpp")
        .unwrap_or_else(|e| panic!("C++:\n{e}"));
    rustc_compile_codec_set(&dir, &doc, "validator_integer_extremes_rust")
        .unwrap_or_else(|e| panic!("Rust:\n{e}"));
    compile_codec_set_go(&dir, &doc, "validator_integer_extremes_go")
        .unwrap_or_else(|e| panic!("Go:\n{e}"));
    compile_codec_set_python(&dir, &doc, "validator_integer_extremes_python")
        .unwrap_or_else(|e| panic!("Python:\n{e}"));
    compile_codec_set_kotlin(&dir, &doc, "validator_integer_extremes_kotlin")
        .unwrap_or_else(|e| panic!("Kotlin:\n{e}"));
}

// ── An enum-typed codec field travels as the enum's carrier ──────────
//
// The field's type is the enum and the wire's is its carrier, so decode
// converts one way and encode the other. Before this, the emit named the
// enum at the struct and then read and wrote the carrier raw: the Rust
// struct declared `code: EnumUdsNrc` and its decode bound `raw[0]`, its
// encode passed the enum to `write_u8`. Neither compiles — and
// `sce-codegen check` reported `ok` for five backends, because it
// generates without building.
//
// What the two declared sets differ in is one thing: `session` is closed,
// so a carrier value it never declared is not a value of that type and
// the frame does not decode; `nrc` is open, so it carries one.

const ENUM_FIELDS_HARNESS: &str = r#"// Injected by forge_rust_codec_enum_fields_runtime.
#[cfg(test)]
mod tests {
    use crate::codec_enum_fields::CodecEnumFields;
    use crate::enum_session_state::EnumSessionState;
    use crate::enum_uds_nrc::EnumUdsNrc;
    use ::sce_forge_runtime::codec::{CodecError, SceCursor};

    #[test]
    fn declared_values_round_trip_byte_exact() {
        let frame = [64u8, 120, 7];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecEnumFields::decode(&mut cursor).expect("decode a declared frame");
        assert_eq!(view.state, EnumSessionState::SafetySystem);
        assert_eq!(view.code, EnumUdsNrc::ResponsePending);
        assert_eq!(view.detail, 7);
        assert_eq!(view.encode_to_vec().as_slice(), &frame);
    }

    #[test]
    fn an_open_set_carries_a_value_no_variant_declares() {
        // 250 is not in the UDS table; an ECU may still answer with it.
        let frame = [1u8, 250, 0];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecEnumFields::decode(&mut cursor).expect("decode an undeclared nrc");
        assert_eq!(view.code.to_underlying(), 250);
        // And it survives the way back out: carrying the value is the
        // point, so re-encoding must not collapse it onto a declared one.
        assert_eq!(view.encode_to_vec().as_slice(), &frame);
    }

    #[test]
    fn a_closed_set_refuses_a_value_no_variant_declares() {
        // 16 sits BETWEEN two declared values (3 and 64), so a refusal
        // that only bounds-checked the range would let it through.
        let frame = [16u8, 120, 0];
        let mut cursor = SceCursor::new(&frame);
        assert_eq!(
            CodecEnumFields::decode(&mut cursor),
            Err(CodecError::UndeclaredEnumValue)
        );
    }

    #[test]
    fn a_default_constructed_codec_holds_values_of_its_types() {
        // The carrier's zero is not a value of either set — the closed
        // one starts at 1 — so the default must be a declared variant.
        let fresh = CodecEnumFields::new();
        assert_eq!(fresh.state, EnumSessionState::DefaultSession);
        assert_eq!(fresh.code, EnumUdsNrc::GeneralReject);
    }
}
"#;

#[test]
fn forge_rust_codec_enum_fields_runtime() {
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        &[
            "enum_session_state.scxml",
            "enum_uds_nrc.scxml",
            "codec_enum_fields.scxml",
        ],
        &[("enum_fields.rs", ENUM_FIELDS_HARNESS)],
        "codec_enum_fields_runtime",
    )
    .expect("an enum-typed codec field must round-trip, and a closed set must refuse");
}

/// The C11 counterpart. Its conversion is the one shape that cannot
/// return the value — C has no sum type — so a closed set writes through
/// an out-parameter and answers `false`, and this is what proves the
/// generated caller reads that answer rather than the written-through
/// value.
#[test]
fn forge_c11_codec_enum_fields_runtime() {
    run_codec_enum_fields_c11("codec_enum_fields_c11")
        .unwrap_or_else(|e| panic!("the C11 codec must convert its enum fields\n{e}"));
}

fn run_codec_enum_fields_c11(test_id: &str) -> Result<(), String> {
    if lacks(test_id, "gcc") {
        return Ok(());
    }
    let proj_dir = cobs_proj_dir("c11", test_id)?;
    let all_files = generate_files_for_codec_set(
        &resource_dir(),
        &[
            "enum_session_state.scxml",
            "enum_uds_nrc.scxml",
            "codec_enum_fields.scxml",
        ],
        sce_build::generator::Language::C11,
    )?;
    write_flat_emit(&proj_dir, &all_files, "h").map_err(|e| format!("{test_id}: {e}"))?;

    let driver = concat!(
        "/* Driver: decode/encode an enum-typed codec field, and check\n",
        " * that a closed set refuses a carrier value nobody declared. */\n",
        "#include \"codec_enum_fields.h\"\n",
        "#include <stdio.h>\n",
        "#include <string.h>\n",
        "\n",
        "static int fail(const char *what) {\n",
        "    printf(\"%s\\n\", what);\n",
        "    return 1;\n",
        "}\n",
        "\n",
        "int main(void) {\n",
        "    int failed = 0;\n",
        "    const uint8_t declared[3] = { 64u, 120u, 7u };\n",
        "    sce_forge_cursor_t cursor =\n",
        "        sce_forge_cursor_init(declared, sizeof declared);\n",
        "    codec_enum_fields_t view;\n",
        "    memset(&view, 0, sizeof view);\n",
        "    if (codec_enum_fields_decode(&cursor, &view) != SCE_FORGE_CODEC_OK) {\n",
        "        failed |= fail(\"a declared frame must decode\");\n",
        "    }\n",
        "    if (view.state != ENUM_SESSION_STATE_SAFETY_SYSTEM) {\n",
        "        failed |= fail(\"state must be the variant its carrier declares\");\n",
        "    }\n",
        "    if (view.code != ENUM_UDS_NRC_RESPONSE_PENDING) {\n",
        "        failed |= fail(\"code must be the variant its carrier declares\");\n",
        "    }\n",
        "    uint8_t buf[8];\n",
        "    sce_forge_writer_t writer = sce_forge_writer_init_buf(buf, sizeof buf);\n",
        "    if (codec_enum_fields_encode(&view, &writer) != SCE_FORGE_CODEC_OK) {\n",
        "        failed |= fail(\"the decoded view must encode\");\n",
        "    }\n",
        "    if (writer.pos != sizeof declared\n",
        "        || memcmp(buf, declared, sizeof declared) != 0) {\n",
        "        failed |= fail(\"re-encode must be byte-exact\");\n",
        "    }\n",
        "\n",
        "    /* 250 is outside the UDS table, and its set is open. */\n",
        "    const uint8_t open_value[3] = { 1u, 250u, 0u };\n",
        "    cursor = sce_forge_cursor_init(open_value, sizeof open_value);\n",
        "    if (codec_enum_fields_decode(&cursor, &view) != SCE_FORGE_CODEC_OK) {\n",
        "        failed |= fail(\"an open set must carry an undeclared value\");\n",
        "    }\n",
        "    if (enum_uds_nrc_to_underlying(view.code) != 250u) {\n",
        "        failed |= fail(\"the undeclared value must survive the conversion\");\n",
        "    }\n",
        "\n",
        "    /* 16 lies between two declared values of the closed set. */\n",
        "    const uint8_t undeclared[3] = { 16u, 120u, 0u };\n",
        "    cursor = sce_forge_cursor_init(undeclared, sizeof undeclared);\n",
        "    if (codec_enum_fields_decode(&cursor, &view)\n",
        "        != SCE_FORGE_CODEC_UNDECLARED_ENUM_VALUE) {\n",
        "        failed |= fail(\"a closed set must refuse an undeclared value\");\n",
        "    }\n",
        "    return failed;\n",
        "}\n",
    );
    std::fs::write(proj_dir.join("driver.c"), driver)
        .map_err(|e| format!("write driver.c: {e}"))?;

    let exe = proj_dir.join("driver");
    let mut build = std::process::Command::new("gcc");
    build
        .arg("-std=c11")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .args(c11_include_args()?)
        .arg(format!("-I{}", proj_dir.display()))
        .arg("-o")
        .arg(&exe)
        .arg("driver.c");
    run_cobs_driver(build, &proj_dir, test_id, "gcc-build")?;
    run_cobs_driver(
        std::process::Command::new(&exe),
        &proj_dir,
        test_id,
        "c11-run",
    )?;
    let _ = std::fs::remove_dir_all(&proj_dir);
    Ok(())
}

/// The other four backends compile the same fixture. Kotlin and Python
/// are the ones this catches: their per-field default is spelled in the
/// emitted source, so a carrier zero there is a value outside the type
/// (Kotlin will not even compile it).
#[test]
fn codec_enum_fields_compile_on_every_backend() {
    let dir = resource_dir();
    let docs = [
        "enum_session_state.scxml",
        "enum_uds_nrc.scxml",
        "codec_enum_fields.scxml",
    ];
    compile_codec_set_cpp(&dir, &docs, "codec_enum_fields_cpp")
        .unwrap_or_else(|e| panic!("C++:\n{e}"));
    compile_codec_set_go(&dir, &docs, "codec_enum_fields_go")
        .unwrap_or_else(|e| panic!("Go:\n{e}"));
    compile_codec_set_python(&dir, &docs, "codec_enum_fields_python")
        .unwrap_or_else(|e| panic!("Python:\n{e}"));
    compile_codec_set_kotlin(&dir, &docs, "codec_enum_fields_kotlin")
        .unwrap_or_else(|e| panic!("Kotlin:\n{e}"));
}

// ── The same, on the streaming path ──────────────────────────────────
//
// A codec whose layout is not fixed at codegen time emits a second
// decode and encode, and every field takes it — not only the gated one.
// That emission reached for the bare per-language type functions instead
// of the document's imports, so an enum-typed field aborted the
// generator on C++ and C11 (`cpp_type` / `c_type` have no answer for an
// alias) and, where it did emit, read and wrote the carrier raw.

const ENUM_GATED_HARNESS: &str = r#"// Injected by forge_rust_codec_enum_gated_runtime.
#[cfg(test)]
mod tests {
    use crate::codec_enum_gated::CodecEnumGated;
    use crate::enum_session_state::EnumSessionState;
    use crate::enum_uds_nrc::EnumUdsNrc;
    use ::sce_forge_runtime::codec::{CodecError, Maybe, SceCursor};

    #[test]
    fn the_gated_field_is_absent_when_its_flag_is_clear() {
        let frame = [0u8, 34];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecEnumGated::decode(&mut cursor).expect("decode without the gated field");
        assert_eq!(view.code, EnumUdsNrc::ConditionsNotCorrect);
        assert!(view.state.is_none());
        assert_eq!(view.encode_to_vec().as_slice(), &frame);
    }

    #[test]
    fn the_gated_field_round_trips_when_its_flag_is_set() {
        let frame = [1u8, 34, 3];
        let mut cursor = SceCursor::new(&frame);
        let view = CodecEnumGated::decode(&mut cursor).expect("decode with the gated field");
        assert_eq!(view.state, Maybe::some(EnumSessionState::ExtendedDiagnostic));
        assert_eq!(view.encode_to_vec().as_slice(), &frame);
    }

    #[test]
    fn a_closed_set_refuses_on_the_streaming_path_too() {
        let frame = [1u8, 34, 16];
        let mut cursor = SceCursor::new(&frame);
        assert_eq!(
            CodecEnumGated::decode(&mut cursor),
            Err(CodecError::UndeclaredEnumValue)
        );
    }

    #[test]
    fn a_fresh_codec_leaves_the_gated_field_absent() {
        // The ungated field starts at a declared variant; the gated one
        // starts absent, because a default that held a value would claim
        // the field had been on the wire.
        let fresh = CodecEnumGated::new();
        assert_eq!(fresh.code, EnumUdsNrc::GeneralReject);
        assert!(fresh.state.is_none());
    }
}
"#;

#[test]
fn forge_rust_codec_enum_gated_runtime() {
    rustc_test_codec_set_with_extra(
        &resource_dir(),
        &[
            "enum_session_state.scxml",
            "enum_uds_nrc.scxml",
            "codec_enum_gated.scxml",
        ],
        &[("enum_gated.rs", ENUM_GATED_HARNESS)],
        "codec_enum_gated_runtime",
    )
    .expect("a gated enum field must round-trip, and a closed set must refuse");
}

#[test]
fn codec_enum_gated_compiles_on_every_backend() {
    let dir = resource_dir();
    let docs = [
        "enum_session_state.scxml",
        "enum_uds_nrc.scxml",
        "codec_enum_gated.scxml",
    ];
    compile_codec_set_c11(&dir, &docs, "codec_enum_gated_c11")
        .unwrap_or_else(|e| panic!("C11:\n{e}"));
    compile_codec_set_cpp(&dir, &docs, "codec_enum_gated_cpp")
        .unwrap_or_else(|e| panic!("C++:\n{e}"));
    compile_codec_set_go(&dir, &docs, "codec_enum_gated_go").unwrap_or_else(|e| panic!("Go:\n{e}"));
    compile_codec_set_python(&dir, &docs, "codec_enum_gated_python")
        .unwrap_or_else(|e| panic!("Python:\n{e}"));
    compile_codec_set_kotlin(&dir, &docs, "codec_enum_gated_kotlin")
        .unwrap_or_else(|e| panic!("Kotlin:\n{e}"));
}

/// The C++ program for both enum fixtures, which the C++ backend prints from
/// their encode plan (docs/adr/0081 §6): the same frames and answers as the
/// Rust and C11 runs above, a closed set's refusal told apart from running out
/// of bytes by the kind its decode answers, and a value made by default holding the first
/// variant each document declares rather than its carrier's zero.
fn enum_cpp_program() -> String {
    r#"#include <cstdint>
#include <cstdio>
#include <optional>
#include <vector>

#include "codec_enum_fields.h"
#include "codec_enum_gated.h"

using Fields = ::SCE::Generated::CodecEnumFields::CodecEnumFields;
using Gated = ::SCE::Generated::CodecEnumGated::CodecEnumGated;
using Session = ::SCE::Generated::EnumSessionState::EnumSessionState;
using Nrc = ::SCE::Generated::EnumUdsNrc::EnumUdsNrc;
using Frame = std::vector<std::uint8_t>;

namespace {
int failures = 0;

void expect(bool ok, const char* what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL %s\n", what);
        ++failures;
    }
}

template <class C>
::SCE::Forge::Decoded<C> decode(const Frame& frame) {
    ::SCE::Forge::SceCursor cursor(frame.data(), frame.size());
    return C::decode(cursor);
}

// Whether the decode refuses `frame` as a closed set's undeclared value,
// rather than as running out of bytes.
template <class C>
bool refuses_undeclared(const Frame& frame) {
    const auto decoded = decode<C>(frame);
    return !decoded && decoded.error() == ::SCE::Forge::CodecError::UndeclaredEnumValue;
}
}  // namespace

int main() {
    // Each carrier decodes to the variant it declares, and back.
    const Frame declared = {64, 120, 7};
    const auto fields = decode<Fields>(declared);
    expect(fields.has_value(), "fields: a declared frame decodes");
    if (fields) {
        expect(fields->state() == Session::SafetySystem, "fields: state");
        expect(fields->code() == Nrc::ResponsePending, "fields: code");
        expect(fields->detail() == 7, "fields: detail");
        expect(fields->encode_to_vec() == declared, "fields: round trip");
    }

    // 250 is outside the UDS table, and its set is open.
    const Frame open_value = {1, 250, 0};
    const auto open = decode<Fields>(open_value);
    expect(open && ::SCE::Generated::EnumUdsNrc::to_underlying(open->code()) == 250,
           "fields: an open set carries an undeclared value");
    expect(open && open->encode_to_vec() == open_value, "fields: open round trip");

    // 16 lies between two declared values of the closed set.
    const Frame undeclared = {16, 120, 0};
    expect(refuses_undeclared<Fields>(undeclared), "fields: a closed set refuses 16");

    // Made by default, each enum holds the first variant its document declares.
    const Fields fresh;
    expect(fresh.state() == Session::DefaultSession, "fields: default state");
    expect(fresh.code() == Nrc::GeneralReject, "fields: default code");
    const Frame fresh_frame = {1, 16, 0};
    expect(fresh.encode_to_vec() == fresh_frame, "fields: default encode");

    // Made of values of the types, it writes their carriers.
    const Fields made(Session::Programming, Nrc::ConditionsNotCorrect, 9);
    const Frame made_frame = {2, 34, 9};
    expect(made.encode_to_vec() == made_frame, "fields: made");

    // The streaming path: the gated field is absent while its flag is clear.
    const Frame absent = {0, 34};
    const auto without = decode<Gated>(absent);
    expect(without.has_value(), "gated: a frame without the field decodes");
    if (without) {
        expect(without->code() == Nrc::ConditionsNotCorrect, "gated: code");
        expect(!without->state().has_value(), "gated: state absent");
        expect(without->encode_to_vec() == absent, "gated: absent round trip");
    }

    const Frame present = {1, 34, 3};
    const auto with = decode<Gated>(present);
    expect(with && with->state() == std::optional<Session>(Session::ExtendedDiagnostic),
           "gated: state present");
    expect(with && with->encode_to_vec() == present, "gated: present round trip");

    const Frame gated_undeclared = {1, 34, 16};
    expect(refuses_undeclared<Gated>(gated_undeclared),
           "gated: a closed set refuses on the streaming path too");

    // A fresh value leaves the gated field absent, and its flag is derived
    // from the value it is made of.
    const Gated gated_fresh;
    expect(gated_fresh.code() == Nrc::GeneralReject && !gated_fresh.state().has_value(),
           "gated: default");
    const Gated gated_made(0, Nrc::ServiceNotSupported, Session::SafetySystem);
    const Frame gated_made_frame = {1, 17, 64};
    expect(gated_made.encode_to_vec() == gated_made_frame, "gated: made");

    return failures == 0 ? 0 : 1;
}
"#
    .to_string()
}

/// What the C++ backend's printed enum codecs DO: run, not only compiled.
#[test]
fn enum_fields_convert_on_the_cpp_backend() {
    let backend = NativeMarkerBackend {
        tool: "g++",
        language: sce_build::generator::Language::Cpp,
        runtime_includes: &["../backends/cpp/forge-runtime/include"],
        header_extensions: &["h", "hpp"],
        standard: "c++17",
        source_name: "enum_exec.cpp",
        set: &[
            "enum_session_state.scxml",
            "enum_uds_nrc.scxml",
            "codec_enum_fields.scxml",
            "codec_enum_gated.scxml",
        ],
        program: enum_cpp_program,
    };
    run_marker_native(&resource_dir(), &backend)
        .unwrap_or_else(|e| panic!("the C++ codec must convert its enum fields\n{e}"));
}

/// The bounds inside the range keep their comparisons, and only those: the
/// emitted C names each surviving bound once and no extreme at all.
#[test]
fn validator_integer_extremes_keep_only_the_bounds_inside_the_range() {
    let files = generate_files_for_codec_set(
        &resource_dir(),
        &["validator_integer_extremes.scxml"],
        sce_build::generator::Language::C11,
    )
    .expect("the validator generates");
    let emitted: String = files.iter().map(|(_, content)| content.as_str()).collect();
    for kept in ["offset > 100", "count > 200", "load < 10"] {
        assert!(emitted.contains(kept), "missing `{kept}`:\n{emitted}");
    }
    for dropped in [
        "level < -128",
        "level > 127",
        "offset < -32768",
        "count < 0x00",
        "load > 0xFFFF",
    ] {
        assert!(
            !emitted.contains(dropped),
            "emitted `{dropped}`:\n{emitted}"
        );
    }
}

/// SCE Protocol-Synthesis RFC §synth-5-L: the index type is resolved in the element document's
/// namespace, then compiled with the element and enum on every backend that
/// emits a bounded collection.
#[test]
fn bounded_collection_enum_index_compiles_on_every_backend() {
    use sce_build::forge::codegen_matrix::emitting;
    use sce_build::forge::model::ForgeKind;
    use sce_build::generator::Language;
    let dir = tempfile::tempdir().unwrap();
    let documents = [
        (
            "entry_tag.scxml",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
          version="1.0" sce:kind="enum" sce:underlying-type="uint8">
          <datamodel><data id="variants"><sce:variant name="first" value="1"/>
          <sce:variant name="second" value="2"/></data></datamodel></scxml>"#,
        ),
        (
            "entry.scxml",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
          version="1.0" sce:kind="codec" sce:default-endian="big">
          <sce:import src="entry_tag.scxml" kind="enum" as="local_tag"/>
          <datamodel><sce:field id="tag" sce:type="enum:local_tag" sce:byte="0" sce:bit-size="8"/>
          </datamodel></scxml>"#,
        ),
        (
            "entries.scxml",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
          version="1.0" sce:kind="bounded-collection">
          <sce:element-type>entry</sce:element-type><sce:capacity const="4"/>
          <sce:index-by field="tag"/></scxml>"#,
        ),
    ];
    let paths: Vec<_> = documents
        .iter()
        .map(|(name, text)| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        })
        .collect();
    let refs: Vec<_> = paths.iter().map(|p| p.as_path()).collect();
    let mut failures = Vec::new();
    for language in emitting(ForgeKind::BoundedCollection) {
        let result = std::panic::catch_unwind(|| {
            let outputs = sce_build::compile_scxml_with_imports(
                &[],
                &refs,
                &sce_build::find_template_dir_for(language),
                language,
                &golden_options(language),
                None,
            )
            .map_err(|error| format!("{error:?}"))?;
            let mut files: Vec<_> = outputs
                .into_iter()
                .flat_map(|(_, output)| output.files)
                .collect();
            let id = "bounded_collection_enum_index";
            match language {
                Language::Swift => unreachable!("swift emits no bounded collection"),
                Language::Cpp => compile_generated_set_cpp(files, id),
                Language::C11 => compile_generated_set_c11(files, id),
                Language::Go => compile_generated_set_go(files, id),
                Language::Kotlin => compile_generated_set_kotlin(files, id),
                Language::Python => {
                    // Import and call the generated API: py_compile alone
                    // does not resolve deferred annotations or imports.
                    let package = dir.path().join("generated");
                    std::fs::create_dir_all(&package).unwrap();
                    std::fs::write(package.join("__init__.py"), "").unwrap();
                    for (name, text) in &files {
                        if name.ends_with(".py") {
                            std::fs::write(
                                package.join(std::path::Path::new(name).file_name().unwrap()),
                                text,
                            )
                            .unwrap();
                        }
                    }
                    let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../backends/python/forge-runtime");
                    let pythonpath = std::env::join_paths([dir.path(), runtime.as_path()]).unwrap();
                    let run = std::process::Command::new("python3")
                        .args([
                            "-c",
                            r#"
from generated.entries import Entries
from generated.entry import Entry
from generated.entry_tag import EntryTag
from typing import get_type_hints
assert get_type_hints(Entries.find_by_index)['key'] is EntryTag
table = Entries()
value = Entry()
value.tag = EntryTag.FIRST
assert table.insert(value) is not None
assert table.find_by_index(EntryTag.FIRST) is not None
assert table.find_by_index(EntryTag.SECOND) is None
"#,
                        ])
                        .env("PYTHONPATH", pythonpath)
                        .output()
                        .map_err(|e| e.to_string())?;
                    if !run.status.success() {
                        return Err(String::from_utf8_lossy(&run.stderr).into_owned());
                    }
                    Ok(())
                }
                Language::Rust => {
                    files.push((
                        "enum_index_probe.rs".into(),
                        r#"
#[cfg(test)]
mod tests {
    #[test]
    fn find_an_enum_key() {
        let mut table = crate::entries::Entries::new();
        let mut value = crate::entry::Entry::new();
        value.tag = crate::entry_tag::EntryTag::First;
        table.insert(value).unwrap();
        assert!(table.find_by_index(&crate::entry_tag::EntryTag::First).is_some());
        assert!(table.find_by_index(&crate::entry_tag::EntryTag::Second).is_none());
    }
}
"#
                        .into(),
                    ));
                    rustc_run_generated_set(files, id, "test", RustcProfile::Alloc)
                }
            }
        });
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => failures.push(format!("{language:?}: {error}")),
            Err(_) => failures.push(format!("{language:?}: generator panicked")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Algorithms that bind a name nothing reads: a loop item counted and not looked
/// at, over each shape a loop walks; a local that is never read, one that is only
/// written, a record local; and a parameter.
const UNREAD_DOCS: &[(&str, &str)] = &[
    (
        "unread_row.scxml",
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0"
       sce:kind="event-schema" name="unread_row" sce:event-name="unread.row">
  <datamodel><data id="count" sce:type="uint32" sce:direction="in"/></datamodel>
</scxml>"#,
    ),
    (
        "unread_items.scxml",
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0"
       sce:kind="algorithm" name="unread_items">
  <sce:import kind="event-schema" src="unread_row.scxml" as="Row"/>
  <sce:signature>
    <sce:param name="numbers" type="list&lt;int32&gt;[64]"/>
    <sce:param name="rows" type="list&lt;record:Row&gt;[64]"/>
    <sce:param name="octets" type="bytes[256]"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="n" type="uint32" init="0"/>
    <sce:foreach item="number" in="numbers"><sce:assign target="n" expr="n + 1"/></sce:foreach>
    <sce:foreach item="row" in="rows"><sce:assign target="n" expr="n + 1"/></sce:foreach>
    <sce:foreach item="octet" in="octets"><sce:assign target="n" expr="n + 1"/></sce:foreach>
    <sce:return expr="n"/>
  </sce:body>
</scxml>"#,
    ),
    (
        "unread_locals.scxml",
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0"
       sce:kind="algorithm" name="unread_locals">
  <sce:import kind="event-schema" src="unread_row.scxml" as="Row"/>
  <sce:signature>
    <sce:param name="used" type="uint32"/>
    <sce:param name="spare" type="uint32"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="held" type="uint32" init="used"/>
    <sce:var name="written" type="uint32" init="0"/>
    <sce:assign target="written" expr="used"/>
    <sce:var name="kept" type="record:Row"><sce:set name="count" expr="used"/></sce:var>
    <sce:if cond="used &gt; 3">
      <sce:var name="inner" type="bool" init="true"/>
      <sce:return expr="1"/>
    </sce:if>
    <sce:return expr="used"/>
  </sce:body>
</scxml>"#,
    ),
];

/// A name an algorithm binds and nothing reads is legal, and what is generated
/// from it compiles where the target refuses a local that is declared and not
/// used (Go), refuses it under `-Werror` (C and C++) or under the `warnings =
/// "deny"` the Rust harness sets.
#[test]
fn a_name_an_algorithm_binds_and_does_not_read_compiles_on_every_backend() {
    use sce_build::generator::Language;
    let mut failures: Vec<String> = Vec::new();
    // Swift's text is read below: this harness has no Swift compiler.
    for lang in Language::ALL
        .iter()
        .copied()
        .filter(|lang| *lang != Language::Swift)
    {
        let id = format!("unread_{lang:?}").to_lowercase();
        let compiled = generate_temp_docs(lang, &id, UNREAD_DOCS).and_then(|files| match lang {
            Language::Rust => rustc_run_generated_set(files, &id, "build", RustcProfile::Alloc),
            Language::Cpp => compile_generated_set_cpp(files, &id),
            Language::C11 => compile_generated_set_c11(files, &id),
            Language::Go => compile_generated_set_go(files, &id),
            Language::Kotlin => compile_generated_set_kotlin(files, &id),
            Language::Python => compile_generated_set_python(files, &id),
            Language::Swift => unreachable!("no Swift in the list"),
        });
        if let Err(error) = compiled {
            failures.push(format!("{lang:?}: {error}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What says a name is unread is written where nothing reads it, and nowhere else:
/// a loop that reads its item binds it as it always has.
#[test]
fn only_an_unread_name_is_said_to_be_unread() {
    use sce_build::generator::Language;
    let text = |lang: Language, docs: &[(&str, &str)], id: &str| {
        generate_temp_docs(lang, id, docs)
            .expect("the documents generate")
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let swift = text(Language::Swift, UNREAD_DOCS, "unread_swift");
    assert!(swift.contains("for _ in numbers {"), "{swift}");
    assert!(swift.contains("_ = held"), "{swift}");
    let read: Vec<(&str, String)> = UNREAD_DOCS
        .iter()
        .map(|&(name, doc)| {
            (
                name,
                doc.replacen("expr=\"n + 1\"", "expr=\"n + (number &gt; 0 ? 1 : 2)\"", 1)
                    .replace("<sce:return expr=\"used\"/>", "<sce:return expr=\"held\"/>"),
            )
        })
        .collect();
    let read: Vec<(&str, &str)> = read.iter().map(|(n, d)| (*n, d.as_str())).collect();
    let rust = text(Language::Rust, &read, "read_rust");
    assert!(rust.contains("for &number in numbers.iter()"), "{rust}");
    assert!(!rust.contains("let _ = &held;"), "{rust}");
    assert!(rust.contains("for _ in rows.iter()"), "{rust}");
    assert!(rust.contains("let _ = &spare;"), "{rust}");
}
