// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An algorithm that builds a `list<T>` and returns it (SCE_FORGE.md §4.12), written
// for Swift: the buffer is a local `Array` of the element with its capacity
// reserved, `<sce:append>` is `Array.append` where the body is proven within the
// list's bound and the runtime's `Checked.append`, held to that bound, where it
// may fail, and the return is the array by value.
// A list of records holds the schema's struct, which is a value, so the list holds
// its own copy of what is appended.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

const FIXTURES: &str = "sce-build/tests/fixtures/static_datamodel";

/// The Swift source `document` (a path under the repository) is written as.
fn swift_of(document: &str) -> String {
    let output = compile_forge_file(
        &repo_root().join(document),
        Language::Swift,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{document} is written for Swift: {e:?}"));
    let (_, code) = output
        .files
        .into_iter()
        .next()
        .expect("a document that is written writes a file");
    code
}

#[test]
fn a_list_of_numbers_is_a_local_array_the_body_appends_to() {
    let code = swift_of(&format!("{FIXTURES}/algorithm_day_run.scxml"));
    assert!(
        code.contains(
            "func dayRun(_ first: UInt8, _ count: UInt8) throws(AlgorithmError) -> [UInt8]"
        ),
        "{code}"
    );
    assert!(code.contains("var out: [UInt8] = []"), "{code}");
    // The capacity the document declares is reserved, as the C++ buffer's is.
    assert!(code.contains("out.reserveCapacity(8)"), "{code}");
    // The element is the value of the checked sum, narrowed to the element's type
    // by the sum itself; a sum that overflows throws before anything is appended,
    // and a ninth day throws at the list's bound, as it does on every backend.
    assert!(
        code.contains("try Checked.append(&out, 8, (try Checked.add(first, i)))"),
        "{code}"
    );
}

#[test]
fn the_buffer_is_returned_as_it_is_since_a_failure_has_already_left() {
    let code = swift_of(&format!("{FIXTURES}/algorithm_day_run.scxml"));
    assert!(code.contains("return out"), "{code}");
    assert!(!code.contains("sceFailure"), "{code}");
}

#[test]
fn a_list_of_records_holds_the_schemas_struct() {
    let code = swift_of(&format!("{FIXTURES}/algorithm_ledger_add.scxml"));
    assert!(
        code.contains(
            "func ledgerAdd(_ entries: [SchemaEntryPayload], _ id: UInt32, _ amount: Int32) \
             throws(AlgorithmError) -> [SchemaEntryPayload]"
        ),
        "{code}"
    );
    assert!(
        code.contains("var out: [SchemaEntryPayload] = []"),
        "{code}"
    );
    // A record is appended by its name: the struct is a value, so the array keeps a
    // copy, and a loop's item is appended as it is, each held to the list's bound.
    assert!(
        code.contains("try Checked.append(&out, 8, fresh)"),
        "{code}"
    );
    assert!(code.contains("try Checked.append(&out, 8, e)"), "{code}");
}

#[test]
fn an_algorithm_that_does_not_declare_may_fail_returns_its_list_without_throwing() {
    // A list return is a plain return of the array: no thrown failure, no local
    // that a check stands between. `pending` states its bound, the output's, so
    // every append is proven within it and is the array's own.
    let code = swift_of("stdlib/mesh/ordering_prune.scxml");
    assert!(code.contains("-> [OrderingSlotPayload]"), "{code}");
    assert!(!code.contains("throws"), "{code}");
    assert!(!code.contains("sceFailure"), "{code}");
    assert!(!code.contains("Checked.append"), "{code}");
    assert!(code.contains("out.append(slot)"), "{code}");
    assert!(code.contains("return out"), "{code}");
}

#[test]
fn lists_of_records_are_local_arrays_each_of_its_own_bound() {
    // The stable cut of a causal route builds the members it has heard from, the
    // member bit of each entry, the authors the first member names, and the
    // authors in the cut beside the positions of their first entries in working
    // lists, and the cut in the list it returns (SCE_FORGE.md §4.12,
    // byte-buffer-build v2): arrays of two record types and of two number types,
    // each with the capacity its own declaration states reserved.
    // `known` may name more members than a list holds, so the cut may fail, and
    // each append is held to its own list's bound.
    let code = swift_of("stdlib/mesh/causal_cut.scxml");
    assert!(
        code.contains(
            "static func causalCut(_ members: UInt32, _ known: [CausalKnownPayload]) \
             throws(AlgorithmError) -> [CausalEntryPayload]"
        ),
        "{code}"
    );
    for (list, element, bound) in [
        ("holders", "EnvelopeIdPayload", 64),
        ("bitOf", "UInt64", 4096),
        ("named", "EnvelopeIdPayload", 64),
        ("out", "CausalEntryPayload", 64),
        ("stable", "CausalEntryPayload", 64),
        ("firstAt", "UInt32", 64),
    ] {
        assert!(
            code.contains(&format!("var {list}: [{element}] = []")),
            "{list}: {code}"
        );
        assert!(
            code.contains(&format!("{list}.reserveCapacity({bound})")),
            "{list}: {code}"
        );
    }
    // A list declared inside a block is a new array each time the block runs:
    // the lists of the judgement are declared after the test of the members
    // heard from opens it, and before the walk of the authors.
    let test = code
        .find("if UInt32(truncatingIfNeeded: holders.count) >= members {")
        .expect("the test of the members heard from");
    let stable = code
        .find("var stable: [CausalEntryPayload] = []")
        .expect("the authors in the cut");
    let walk = code
        .find("for author in named {")
        .expect("the walk of the authors");
    assert!(test < stable && stable < walk, "{code}");
    // Each list is walked by a loop that does not append to it, and appended to
    // outside that loop; a list of numbers is read at a position.
    assert!(code.contains("for holder in holders {"), "{code}");
    assert!(code.contains("for candidate in stable {"), "{code}");
    for (list, bound, appended) in [
        ("holders", 64, "member"),
        ("bitOf", 4096, "bit"),
        ("named", 64, "column"),
        ("stable", 64, "judged"),
        ("firstAt", 64, "first"),
        ("out", 64, "taken"),
    ] {
        assert!(
            code.contains(&format!("try Checked.append(&{list}, {bound}, {appended})")),
            "{list}: {code}"
        );
    }
    assert!(code.contains("bitOf[Int(t)]"), "{code}");
    assert!(code.contains("firstAt[Int(k)]"), "{code}");
    assert!(code.contains("return out"), "{code}");
    // `known` is walked twice, once to index it and once in each author's
    // judgement, and no walk of it stands inside another (docs/adr/0085,
    // section 3.5).
    assert_eq!(code.matches(" in known {").count(), 2, "{code}");
    let judgement = code
        .find("for entry in known {")
        .expect("a judgement's walk");
    assert!(walk < judgement, "{code}");
}
