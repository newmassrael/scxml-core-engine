// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The record a schema's C++ unit declares, and the variant a union's declares, are
//! templates over the storage their texts, byte strings and lists lie in, where they hold
//! one (docs/adr/0086, section 16.12). Each holder names it: an algorithm holds the record
//! in the value itself and allocates nothing, a machine holds its own record on the heap,
//! and what crosses a call between the two is copied text by text.
//!
//! * A schema and a union that hold no text, byte string or list declare the plain struct
//!   they always did.
//! * The parameter's name is a word of the generated text, which no field may take.
//! * Rust, whose units name their storage alike, names a union's in the signature of an
//!   algorithm that takes one.
//!
//! The generated text is read by the first tests. The last two compile it and run it.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::toolchain;

/// The documents, by file: a record of a number, a text and a text that may be absent; a
/// record of numbers alone; a union over each; the algorithms that take and return them;
/// and the machine that calls the algorithms.
const DOCUMENTS: &[(&str, &str)] = &[
    (
        "schema_card.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_card" sce:event-name="card.shown">
  <datamodel>
    <data id="count" sce:type="uint8" sce:direction="in"/>
    <data id="title" sce:type="string[16]" sce:direction="in"/>
    <data id="note" sce:type="optional&lt;string[8]&gt;" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    ),
    (
        "schema_spot.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_spot" sce:event-name="spot.shown">
  <datamodel>
    <data id="across" sce:type="uint16" sce:direction="in"/>
    <data id="down" sce:type="uint16" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    ),
    (
        "schema_pack.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_pack" sce:event-name="pack.shown">
  <sce:import kind="event-schema" src="schema_card.scxml" as="Card"/>
  <sce:import kind="event-schema" src="schema_spot.scxml" as="Spot"/>
  <datamodel>
    <data id="digest" sce:type="bytes" sce:max-size="4" sce:direction="in"/>
    <data id="first" sce:type="record:Card" sce:direction="in"/>
    <data id="spots" sce:type="list&lt;record:Spot&gt;[3]" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    ),
    (
        "shown_kind.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="shown_kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="nothing" value="0"/>
      <sce:variant name="card" value="1"/>
    </data>
  </datamodel>
</scxml>
"#,
    ),
    (
        "union_shown.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="union" name="union_shown">
  <sce:import kind="enum" src="shown_kind.scxml" as="ShownKind"/>
  <sce:import kind="event-schema" src="schema_card.scxml" as="Card"/>
  <datamodel>
    <data id="kind" sce:type="enum:ShownKind">
      <sce:case variant="nothing"/>
      <sce:case variant="card" record="Card"/>
    </data>
  </datamodel>
</scxml>
"#,
    ),
    (
        "union_placed.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="union" name="union_placed">
  <sce:import kind="enum" src="shown_kind.scxml" as="ShownKind"/>
  <sce:import kind="event-schema" src="schema_spot.scxml" as="Spot"/>
  <datamodel>
    <data id="kind" sce:type="enum:ShownKind">
      <sce:case variant="nothing"/>
      <sce:case variant="card" record="Spot"/>
    </data>
  </datamodel>
</scxml>
"#,
    ),
    (
        "card_renamed.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="card_renamed" version="1.0">
  <sce:import kind="event-schema" src="schema_card.scxml" as="Card"/>
  <sce:signature>
    <sce:param name="given" type="record:Card"/>
    <sce:return type="record:Card"/>
  </sce:signature>
  <sce:body>
    <sce:var name="held" type="record:Card">
      <sce:set name="count" expr="given.count"/>
      <sce:set name="title" expr="'renamed'"/>
      <sce:set name="note" expr="null"/>
    </sce:var>
    <sce:if cond="given.note !== null">
      <sce:assign target="held.note" expr="given.note.value"/>
    </sce:if>
    <sce:return expr="held"/>
  </sce:body>
</scxml>
"#,
    ),
    (
        "shown_kept.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="shown_kept" version="1.0">
  <sce:import kind="union" src="union_shown.scxml" as="Shown"/>
  <sce:signature>
    <sce:param name="shown" type="union:Shown"/>
    <sce:return type="union:Shown"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="shown"/>
  </sce:body>
</scxml>
"#,
    ),
    (
        "shown_count.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="shown_count" version="1.0">
  <sce:import kind="enum" src="shown_kind.scxml" as="ShownKind"/>
  <sce:import kind="union" src="union_shown.scxml" as="Shown"/>
  <sce:signature>
    <sce:param name="shown" type="union:Shown"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="shown.kind === ShownKind.card">
      <sce:return expr="shown.count"/>
    </sce:if>
    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#,
    ),
    (
        "card_probe.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="card_probe">
  <sce:import kind="enum" src="shown_kind.scxml" as="ShownKind"/>
  <sce:import kind="event-schema" src="schema_card.scxml" as="Card"/>
  <sce:import kind="union" src="union_shown.scxml" as="Shown"/>
  <sce:import kind="algorithm" src="card_renamed.scxml" as="Renamed"/>
  <sce:import kind="algorithm" src="shown_kept.scxml" as="Kept"/>
  <sce:import kind="algorithm" src="shown_count.scxml" as="Count"/>
  <datamodel>
    <data id="held" sce:type="record:Card">
      <sce:set name="count" expr="3"/>
      <sce:set name="title" expr="'first'"/>
      <sce:set name="note" expr="null"/>
    </data>
    <data id="shown" sce:type="union:Shown">
      <sce:set name="kind" expr="ShownKind.card"/>
      <sce:set name="count" expr="7"/>
      <sce:set name="title" expr="'second'"/>
      <sce:set name="note" expr="null"/>
    </data>
    <data id="counted" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="go" target="called">
      <assign location="held" expr="Renamed(held)"/>
      <assign location="shown" expr="Kept(shown)"/>
      <assign location="counted" expr="Count(shown)"/>
    </transition>
  </state>
  <state id="called">
    <transition event="go" target="settled"
                cond="held.title === 'renamed' &amp;&amp; held.count === 3 &amp;&amp; counted === 7"/>
  </state>
  <state id="settled"/>
</scxml>
"#,
    ),
    // A field of the name the storage parameter takes in the generated C++.
    (
        "schema_taken.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_taken" sce:event-name="taken">
  <datamodel>
    <data id="SceStorage" sce:type="string[8]" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    ),
];

/// A directory that holds each of [`DOCUMENTS`].
fn written() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (file, text) in DOCUMENTS {
        std::fs::write(dir.path().join(file), text).expect("write the document");
    }
    dir
}

/// `sce-codegen generate -l <language> <name>.scxml` of `documents`, into `out`.
fn generate(documents: &Path, name: &str, language: &str, out: &Path) -> Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent");
    Command::new(PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen")))
        .arg("--workspace-root")
        .arg(root)
        .arg("--error-format=json")
        .args(["generate", "-l", language])
        .arg(documents.join(format!("{name}.scxml")))
        .arg("-o")
        .arg(out)
        .output()
        .expect("run sce-codegen")
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout)
}

/// Each document of `names` generated for C++ into one directory.
fn generated(names: &[&str]) -> tempfile::TempDir {
    let documents = written();
    let out = tempfile::tempdir().expect("a directory to generate into");
    for name in names {
        let ran = generate(documents.path(), name, "cpp", out.path());
        assert!(ran.status.success(), "C++ refuses {name}:\n{}", said(&ran));
    }
    out
}

/// The file `file` that `language` generates for the document `name`, on one line.
fn text(name: &str, language: &str, file: &str) -> String {
    let documents = written();
    let out = tempfile::tempdir().expect("a directory to generate into");
    let ran = generate(documents.path(), name, language, out.path());
    assert!(
        ran.status.success(),
        "{language} refuses {name}:\n{}",
        said(&ran)
    );
    let text = std::fs::read_to_string(out.path().join(file))
        .unwrap_or_else(|e| panic!("{name} generates {file}: {e}"));
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Holds `code` to each of `needles`, wherever the formatter breaks its line.
fn holds(name: &str, code: &str, needles: &[&str]) {
    let unspaced = |text: &str| -> String { text.split_whitespace().collect() };
    let held = unspaced(code);
    for needle in needles {
        assert!(
            held.contains(&unspaced(needle)),
            "{name}: no `{needle}`:\n{code}"
        );
    }
}

/// The unit of a schema with a text is a template over the storage of what it holds, and
/// names it wherever a value lies in it: a byte string to its bound, a record that holds a
/// text, a list. A record of numbers is a plain struct, alone and in the list. Red where
/// `cpp_generic` is not asked, and where a byte string is a vector of any length.
#[test]
fn a_schema_unit_is_declared_over_the_storage_of_what_it_holds() {
    holds(
        "schema_card",
        &text("schema_card", "cpp", "schema_card.h"),
        &[
            "template <typename SceStorage> struct SchemaCardPayload {",
            "::SCE::Forge::OwnedText<16, SceStorage> title{};",
            "std::optional<::SCE::Forge::OwnedText<8, SceStorage>> note{};",
        ],
    );
    holds(
        "schema_pack",
        &text("schema_pack", "cpp", "schema_pack.h"),
        &[
            "template <typename SceStorage> struct SchemaPackPayload {",
            "::SCE::Forge::OwnedBytes<4, SceStorage> digest{};",
            "SCE::Generated::SchemaCard::SchemaCardPayload<SceStorage> first{};",
            "::SCE::Forge::OwnedList<SCE::Generated::SchemaSpot::SchemaSpotPayload, 3, SceStorage> \
             spots{};",
        ],
    );
    let plain = text("schema_spot", "cpp", "schema_spot.h");
    holds("schema_spot", &plain, &["struct SchemaSpotPayload {"]);
    assert!(
        !plain.contains("SceStorage"),
        "a record of numbers names no storage:\n{plain}"
    );
}

/// The unit of a union names the storage where a case's record holds a text, and none where
/// none does.
#[test]
fn a_union_unit_is_declared_over_the_storage_of_its_cases() {
    holds(
        "union_shown",
        &text("union_shown", "cpp", "union_shown.h"),
        &[
            "template <typename SceStorage> struct UnionShown {",
            "::SCE::Generated::SchemaCard::SchemaCardPayload<SceStorage> value;",
        ],
    );
    let plain = text("union_placed", "cpp", "union_placed.h");
    holds("union_placed", &plain, &["struct UnionPlaced {"]);
    assert!(
        !plain.contains("SceStorage"),
        "a union of numbers names no storage:\n{plain}"
    );
}

/// An algorithm names the record and the union it takes and answers in the value itself.
#[test]
fn an_algorithm_holds_a_record_and_a_union_in_place() {
    let card = "SCE::Generated::SchemaCard::SchemaCardPayload<::SCE::Forge::Inline>";
    holds(
        "card_renamed",
        &text("card_renamed", "cpp", "card_renamed.h"),
        &[
            &format!("inline {card} card_renamed("),
            "::SCE::Forge::OwnedText<16, ::SCE::Forge::Inline>::literal(\"renamed\")",
            "held.note = ::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>(",
        ],
    );
    let shown = "SCE::Generated::UnionShown::UnionShown<::SCE::Forge::Inline>";
    holds(
        "shown_kept",
        &text("shown_kept", "cpp", "shown_kept.h"),
        &[&format!("inline {shown} shown_kept(")],
    );
}

/// A Rust algorithm that takes a union names the storage of the unit's enum, which is its
/// own parameter: the enum has no default for one, so a signature without it does not
/// compile. Red where `algorithm_union_type` names the enum alone.
#[test]
fn a_rust_algorithm_names_the_storage_of_a_union_it_takes() {
    let code = text("shown_kept", "rust", "shown_kept.rs");
    holds(
        "shown_kept",
        &code,
        &[
            "pub fn shown_kept<SceStorage: ::sce_forge_runtime::portable::ListStorage>(",
            "union_shown::UnionShown::<SceStorage>",
        ],
    );
}

/// A machine hands an algorithm its record and its union by copies in the types the
/// algorithm's unit declares, and takes the answer back in its own: both hold each text
/// in place, and each side is spelled with the storage it names.
#[test]
fn a_call_copies_each_text_into_the_storage_of_the_side_it_arrives_at() {
    let code = text("card_probe", "cpp", "card_probe_sm.h");
    holds(
        "card_probe",
        &code,
        &[
            "SCE::Generated::SchemaCard::SchemaCardPayload<::SCE::Forge::Inline>{/*count=*/p0.count, \
             /*title=*/::SCE::Forge::OwnedText<16, ::SCE::Forge::Inline>(p0.title), \
             /*note=*/std::optional<::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>>(p0.note)}",
            "::SCE::Forge::OwnedText<16, ::SCE::Forge::Inline>(r.title)",
            "std::optional<::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>>(r.note)",
            "::SCE::Forge::OwnedText<16, ::SCE::Forge::Inline>(sceCase.value.title)",
        ],
    );
}

/// The storage parameter is a name of the generated struct's scope, so a field that takes it
/// is refused by name, as a field of any backend's reserved word is: for the backend whose
/// word it is and for one whose unit names no storage alike, so that a schema one backend
/// generates is a schema every backend may. Red where C++'s words miss the name.
#[test]
fn a_field_named_as_the_storage_parameter_is_refused_by_name() {
    let documents = written();
    for language in ["cpp", "go"] {
        let out = tempfile::tempdir().expect("a directory to generate into");
        let refused = generate(documents.path(), "schema_taken", language, out.path());
        let why = said(&refused);
        assert!(
            !refused.status.success()
                && why.contains("validation/reserved-code-identifier")
                && why.contains("SceStorage"),
            "{language} refuses the field by its name:\n{why}"
        );
    }
}

/// Compiles `source` against what `out` holds with `flags`, and runs it.
fn runs(compiler: &Path, out: &Path, source: &str, flags: &[&str]) {
    let unit = out.join("program.cpp");
    std::fs::write(&unit, source).expect("write the unit");
    let program = out.join("program");
    let mut command = Command::new(compiler);
    command.arg("-std=c++17").args(flags);
    for directory in common::cpp_engine::engine_include_dirs() {
        command.arg("-I").arg(directory);
    }
    let built = command
        .arg("-I")
        .arg(out)
        .arg(&unit)
        .arg("-o")
        .arg(&program)
        .output()
        .expect("run the compiler");
    assert!(
        built.status.success(),
        "the unit compiles against the generated files:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("run the program");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
}

/// The program that holds a card in both storages and calls the algorithms with it.
const UNITS: &str = r##"#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <new>
#include <optional>
#include <type_traits>

#include "card_renamed.h"
#include "schema_card.h"
#include "schema_pack.h"
#include "shown_count.h"
#include "shown_kept.h"
#include "union_shown.h"

namespace {

namespace F = ::SCE::Forge;
namespace G = ::SCE::Generated;

using Card = G::SchemaCard::SchemaCardPayload<F::Inline>;
using GrownCard = G::SchemaCard::SchemaCardPayload<F::Heap>;
using Pack = G::SchemaPack::SchemaPackPayload<F::Inline>;
using Shown = G::UnionShown::UnionShown<F::Inline>;

static_assert(!std::is_same<Card, GrownCard>::value, "a storage is part of the type");
static_assert(sizeof(Card) >= 25U, "the bytes of a card in place lie in the card");

std::size_t allocations = 0U;
int failures = 0;

void check(bool held, const char *what) {
    if (!held) {
        std::printf("does not hold: %s\n", what);
        ++failures;
    }
}

Card card() {
    Card made{};
    made.count = 7U;
    made.title = F::OwnedText<16, F::Inline>::literal("sixteen bytes ok");
    made.note = F::OwnedText<8, F::Inline>::literal("ab");
    return made;
}

void in_place() {
    const Card renamed = G::CardRenamed::card_renamed(card());
    check(renamed.count == 7U && renamed.title == "renamed", "a record answered in place");
    check(renamed.note.has_value() && *renamed.note == "ab", "its text that may be absent");
    Card bare = card();
    bare.note.reset();
    check(!G::CardRenamed::card_renamed(bare).note.has_value(), "and that text absent");

    const Shown shown{Shown::Card{card()}};
    const Shown kept = G::ShownKept::shown_kept(shown);
    check(kept.kind() == G::ShownKind::ShownKind::Card, "the case of a union answered in place");
    check(kept.provenCard().title == "sixteen bytes ok", "and its text");
    check(G::ShownCount::shown_count(kept) == 7U, "a field of the case an algorithm reads");
    check(G::ShownCount::shown_count(Shown{Shown::Nothing{}}) == 0U, "and the case that holds none");

    Pack pack{};
    pack.digest = F::OwnedBytes<4, F::Inline>::literal({0x01, 0x02, 0x03});
    pack.first = card();
    check(pack.spots.push(G::SchemaSpot::SchemaSpotPayload{1U, 2U}), "a record of numbers in a list");
    const Pack copied = pack;
    check(copied.digest.size() == 3U && copied.first.title == card().title && copied.spots.size() == 1U,
          "a record of a byte string, a record and a list copied whole");
}

}  // namespace

// The allocation functions of this program, each counted, and never taken into
// their callers, which would see memory of one kind given back as the other.
[[gnu::noinline]] void *operator new(std::size_t size) {
    ++allocations;
    if (void *memory = std::malloc(size == 0U ? 1U : size)) {
        return memory;
    }
    throw std::bad_alloc();
}

[[gnu::noinline]] void operator delete(void *memory) noexcept {
    std::free(memory);
}

[[gnu::noinline]] void operator delete(void *memory, std::size_t) noexcept {
    std::free(memory);
}

int main() {
    in_place();
    check(allocations == 0U, "a record held in place allocates nothing");

    GrownCard grown{};
    grown.title = F::OwnedText<16, F::Heap>(card().title);
    check(grown.title == "sixteen bytes ok" && allocations != 0U, "the same text on the heap");
    return failures == 0 ? 0 : 1;
}
"##;

/// A record and a union an algorithm takes and answers lie in the value: the units compile
/// as C++17 with every warning an error, answer what the documents mean, and allocate
/// nothing. Red where a unit's record, or an algorithm's name of it, is on the heap.
#[test]
fn a_record_held_in_place_allocates_nothing() {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped("a_record_held_in_place_allocates_nothing: g++ not on PATH");
        return;
    };
    let out = generated(&[
        "schema_card",
        "schema_spot",
        "schema_pack",
        "shown_kind",
        "union_shown",
        "card_renamed",
        "shown_kept",
        "shown_count",
    ]);
    runs(
        &compiler,
        out.path(),
        UNITS,
        &[
            "-Wall",
            "-Wextra",
            "-Wpedantic",
            "-Wconversion",
            "-Wsign-conversion",
            "-Wold-style-cast",
            "-Wshadow",
            "-Werror",
        ],
    );
}

/// The program that has the machine call each algorithm.
const MACHINE: &str = r##"#include "card_probe_sm.h"

#include <cstdio>

using Machine = ::SCE::Generated::card_probe::card_probe;

int main() {
    Machine machine;
    if (machine.initialize()) {
        std::puts("the machine does not start");
        return 1;
    }
    machine.processEvent(Machine::Event::Go);
    machine.processEvent(Machine::Event::Go);
    if (machine.getCurrentState() != Machine::State::Settled) {
        std::puts("what the algorithms answered did not reach the machine");
        return 1;
    }
    return 0;
}
"##;

/// A machine whose record and union lie on the heap calls the algorithms that hold them in
/// place, and holds what they answered: the copies compile both ways and lose nothing.
#[test]
fn a_machine_calls_an_algorithm_whose_record_lies_in_place() {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped(
            "a_machine_calls_an_algorithm_whose_record_lies_in_place: g++ not on PATH",
        );
        return;
    };
    let out = generated(&[
        "schema_card",
        "shown_kind",
        "union_shown",
        "card_renamed",
        "shown_kept",
        "shown_count",
        "card_probe",
    ]);
    runs(
        &compiler,
        out.path(),
        MACHINE,
        &["-Wall", "-Wextra", "-Werror"],
    );
}
