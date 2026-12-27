// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A C++ machine holds its texts, byte strings, lists and records in itself
//! (docs/adr/0086, section 16.12): in `SCE::Forge::Inline`, whatever holds them, a
//! variable, a record's field or an element of a list. What reads one takes a view of it,
//! or a copy where the reader keeps it: a published variable's reader, a host action's
//! argument, an algorithm's and a validator's parameter, a default, a comparison and a
//! `<send>`'s param.
//!
//! One machine names each of them, and a host asks it what it holds and where. It is
//! compiled with every warning an error by `g++` as the toolchain module finds it.

use crate::common;

use std::path::Path;
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{
    compile_forge_file, compile_scxml_lang_typed, find_template_dir_for, toolchain,
    ForgeCompileOptions,
};

/// The event that brings a visit, and the record the machine keeps one in.
const VISIT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_visit" sce:event-name="visit.asked">
  <datamodel>
    <data id="sensor" sce:type="uint8" sce:direction="in"/>
    <data id="name" sce:type="string[8]" sce:direction="in"/>
    <data id="frame" sce:type="bytes[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The event that brings a text and a byte string that may be absent.
const HINT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_hint" sce:event-name="hint.given">
  <datamodel>
    <data id="title" sce:type="optional&lt;string[8]&gt;" sce:direction="in"/>
    <data id="digest" sce:type="optional&lt;bytes[4]&gt;" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Sixteen for each byte of the name and one for each of the frame.
const WEIGHT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="visit_weight" version="1.0">
  <sce:signature>
    <sce:param name="name" type="string[8]"/>
    <sce:param name="frame" type="bytes[4]"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(name) * 16 + len(frame)"/>
  </sce:body>
</scxml>
"#;

/// Whether one of the sizes is above `floor`.
const ABOVE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="sizes_above" version="1.0">
  <sce:signature>
    <sce:param name="sizes" type="list&lt;uint32&gt;[16]"/>
    <sce:param name="floor" type="uint32"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:foreach item="size" in="sizes">
      <sce:if cond="size > floor">
        <sce:return expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="false"/>
  </sce:body>
</scxml>
"#;

/// Whether a visitor gave a name.
const NAMED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="validator" name="visit_named" version="1.0">
  <datamodel>
    <data id="name" sce:type="string" sce:direction="in"/>
    <data id="valid" sce:type="bool" sce:direction="out" sce:plausibility="name !== ''"/>
  </datamodel>
</scxml>
"#;

/// The machine that keeps the visits.
const MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="visit_desk">
  <sce:import kind="event-schema" src="schema_visit.scxml" as="Visit"/>
  <sce:import kind="event-schema" src="schema_hint.scxml" as="Hint"/>
  <sce:import kind="algorithm" src="visit_weight.scxml" as="Weight"/>
  <sce:import kind="algorithm" src="sizes_above.scxml" as="Above"/>
  <sce:import kind="validator" src="visit_named.scxml" as="Named"/>
  <datamodel>
    <data id="guest" sce:type="string[8]" expr="'nobody'" sce:direction="out"/>
    <data id="frame" sce:type="bytes[4]" expr="'ab'" sce:direction="out"/>
    <data id="spare" sce:type="bytes[4]" expr="'zz'"/>
    <data id="title" sce:type="optional&lt;string[8]&gt;" expr="null" sce:direction="out"/>
    <data id="digest" sce:type="optional&lt;bytes[4]&gt;" expr="null" sce:direction="out"/>
    <data id="last" sce:type="record:Visit" sce:direction="out">
      <sce:set name="sensor" expr="0"/>
      <sce:set name="name" expr="'first'"/>
      <sce:set name="frame" expr="'cd'"/>
    </data>
    <data id="visits" sce:type="list&lt;record:Visit&gt;[2]" sce:direction="out"/>
    <data id="sizes" sce:type="list&lt;uint32&gt;[3]" sce:direction="out"/>
    <data id="marks" sce:type="list&lt;uint32&gt;[5]" sce:direction="out"/>
    <data id="high" sce:type="bool" expr="false" sce:direction="out"/>
    <data id="known" sce:type="bool" expr="false" sce:direction="out"/>
    <data id="same" sce:type="bool" expr="false" sce:direction="out"/>
    <data id="weight" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="octets" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="refusals" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="open">
    <transition event="visit.asked" type="internal">
      <assign location="guest" expr="_event.data.name"/>
      <assign location="frame" expr="_event.data.frame"/>
      <assign location="last" expr="_event.data"/>
      <assign location="known" expr="Named(guest)"/>
      <assign location="weight" expr="Weight(guest, last.frame)"/>
      <sce:append target="sizes" expr="len(frame)"/>
      <sce:append target="visits" expr="last"/>
    </transition>
    <transition event="hint.given" type="internal">
      <assign location="title" expr="_event.data.title"/>
      <assign location="digest" expr="_event.data.digest"/>
      <assign location="guest" expr="title ?? 'nobody'"/>
      <assign location="frame" expr="digest ?? spare"/>
    </transition>
    <transition event="compare" type="internal">
      <assign location="same" expr="frame === (known ? last.frame : spare)"/>
      <assign location="octets" expr="0"/>
      <foreach array="visits" item="visit" index="at">
        <assign location="octets" expr="octets + len(visit.frame) + at"/>
      </foreach>
      <log label="guest" expr="guest"/>
      <log label="title" expr="title"/>
    </transition>
    <transition event="grow" type="internal">
      <foreach array="sizes" item="size" index="at">
        <sce:append target="sizes" expr="size + at + 1"/>
      </foreach>
    </transition>
    <transition event="mark" type="internal">
      <sce:append target="marks" expr="100"/>
      <assign location="high" expr="Above(sizes, 99)"/>
    </transition>
    <transition event="look" type="internal">
      <assign location="high" expr="Above(marks, 99)"/>
    </transition>
    <transition event="double" type="internal">
      <foreach array="sizes" item="size">
        <sce:append target="sizes" expr="size"/>
      </foreach>
    </transition>
    <transition event="tell" type="internal">
      <sce:action name="tell" effect="notice">
        <sce:arg name="name" expr="known ? guest : 'none'"/>
        <sce:arg name="frame" expr="known ? last.frame : spare"/>
        <sce:arg name="note" expr="title"/>
        <sce:arg name="seal" expr="digest"/>
      </sce:action>
    </transition>
    <transition event="again" type="internal">
      <send event="visit.asked">
        <param name="sensor" expr="last.sensor"/>
        <param name="name" expr="guest"/>
        <param name="frame" expr="frame"/>
      </send>
    </transition>
    <transition event="error.execution" type="internal">
      <assign location="refusals" expr="saturatingAdd(refusals, 1)"/>
    </transition>
  </state>
</scxml>
"#;

/// Writes the documents into `dir`, and every file C++ generates for them into `out`: the
/// units the machine imports, and the machine.
fn generate(dir: &Path, out: &Path) {
    let units = [
        ("schema_visit.scxml", VISIT),
        ("schema_hint.scxml", HINT),
        ("visit_weight.scxml", WEIGHT),
        ("sizes_above.scxml", ABOVE),
        ("visit_named.scxml", NAMED),
    ];
    for (file, text) in units.iter().chain([&("visit_desk.scxml", MACHINE)]) {
        std::fs::write(dir.join(file), text).expect("write the document");
    }
    let mut files = Vec::new();
    for (unit, _) in units {
        let generated = compile_forge_file(
            &dir.join(unit),
            Language::Cpp,
            &[],
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| panic!("C++ generates {unit}: {e:?}"));
        files.extend(generated.files);
    }
    let machine = dir.join("visit_desk.scxml");
    let generated = compile_scxml_lang_typed(
        machine.to_str().expect("a UTF-8 path"),
        &find_template_dir_for(Language::Cpp),
        Language::Cpp,
    )
    .unwrap_or_else(|e| panic!("C++ generates the machine: {e:?}"));
    files.extend(generated.files);
    for (name, text) in files {
        std::fs::write(out.join(name), text).expect("write a generated file");
    }
}

/// No place of the machine names the storage that grows, and its host is lent views. Red
/// where `CPP_MACHINE_STORAGE` is `Heap`, where a reader answers a copy, and where the host
/// interface asks for a `std::string` or a `std::vector`.
#[test]
fn every_place_of_a_machine_names_the_storage_in_it() {
    let documents = tempfile::tempdir().expect("a scratch directory");
    let out = tempfile::tempdir().expect("a directory to generate into");
    generate(documents.path(), out.path());
    let code =
        std::fs::read_to_string(out.path().join("visit_desk_sm.h")).expect("the machine's header");
    for needle in [
        "::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>",
        "::SCE::Forge::OwnedBytes<4, ::SCE::Forge::Inline>",
        "::SCE::Forge::OwnedList<VisitDeskVisitRecord, 2, ::SCE::Forge::Inline>",
        "::SCE::Forge::OwnedList<uint32_t, 3, ::SCE::Forge::Inline>",
        "virtual void tell(std::string_view name, SCE::Forge::Span<const std::uint8_t> frame, \
         std::optional<std::string_view> note, \
         std::optional<SCE::Forge::Span<const std::uint8_t>> seal) = 0;",
    ] {
        assert!(code.contains(needle), "no `{needle}`:\n{code}");
    }
    assert!(
        !code.contains("::SCE::Forge::Heap"),
        "a place of the machine grows, and no deployment names one:\n{code}"
    );
}

/// A `<foreach>` walks a list where the machine holds it, and a copy of it only where the
/// body writes it. Red where `CppTarget::foreach_in_place` answers none, and
/// where a list the body writes is walked in place.
#[test]
fn a_loop_copies_the_list_it_walks_only_where_its_body_writes_it() {
    let documents = tempfile::tempdir().expect("a scratch directory");
    let out = tempfile::tempdir().expect("a directory to generate into");
    generate(documents.path(), out.path());
    let code =
        std::fs::read_to_string(out.path().join("visit_desk_sm.h")).expect("the machine's header");
    for needle in [
        "for (::std::uint32_t at = 0U; at < v_visits.size(); ++at) {",
        "[[maybe_unused]] const auto &visit = v_visits[at];",
        "for (::SCE::Forge::ListWalk sceWalk_size(v_sizes); sceWalk_size.more(); \
         sceWalk_size.next()) {",
        "[[maybe_unused]] const auto at = sceWalk_size.position(); \
         [[maybe_unused]] const auto &size = sceWalk_size.element();",
        "for ([[maybe_unused]] const auto &size : sceCopy(v_sizes)) {",
    ] {
        assert!(code.contains(needle), "no `{needle}`:\n{code}");
    }
}

/// A list of numbers is lent to an algorithm as a view of the largest bound a list the
/// parameter could be lent has, and not of the parameter's own or of none. Red where the
/// bound of a list of numbers is not asked for (`AdapterSpec::lent_list_bounds`), which
/// typed the view by a bound of one that no list of the machine converts to.
#[test]
fn a_list_of_numbers_is_lent_within_the_largest_bound_it_could_have() {
    let documents = tempfile::tempdir().expect("a scratch directory");
    let out = tempfile::tempdir().expect("a directory to generate into");
    generate(documents.path(), out.path());
    let code =
        std::fs::read_to_string(out.path().join("visit_desk_sm.h")).expect("the machine's header");
    let taken = "const ::SCE::Forge::List<uint32_t, 5> p0, uint32_t p1";
    assert!(code.contains(taken), "no `{taken}`:\n{code}");
}

/// The program that is the machine's host, and asks it what it holds and where.
const PROGRAM: &str = r##"#include "visit_desk_sm.h"

#include <cstdint>
#include <cstdio>
#include <functional>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>
#include <vector>

namespace {

using Machine = ::SCE::Generated::visit_desk::visit_desk;
using Actions = ::SCE::Generated::visit_desk::VisitDeskActions;
using Visit = ::SCE::Generated::visit_desk::VisitDeskVisitRecord;
using Octets = ::SCE::Forge::Span<const std::uint8_t>;
using Kept = std::vector<std::uint8_t>;

int failures = 0;

void check(bool held, const char *what) {
    if (!held) {
        std::printf("does not hold: %s\n", what);
        ++failures;
    }
}

struct Told final : public Actions {
    std::string name;
    Kept frame;
    std::optional<std::string> note;
    std::optional<Kept> seal;
    int calls = 0;

    void tell(std::string_view lentName, Octets lentFrame, std::optional<std::string_view> lentNote,
              std::optional<Octets> lentSeal) override {
        name = std::string(lentName);
        frame = Kept(lentFrame.begin(), lentFrame.end());
        note.reset();
        if (lentNote.has_value()) {
            note = std::string(*lentNote);
        }
        seal.reset();
        if (lentSeal.has_value()) {
            seal = Kept(lentSeal->begin(), lentSeal->end());
        }
        ++calls;
    }
};

// Whether what stands at `place` stands in `machine`.
bool within(const Machine &machine, const void *place) {
    const std::less<const void *> before;
    const void *const first = &machine;
    const void *const last = &machine + 1;
    return !before(place, first) && before(place, last);
}

static_assert(std::is_same<decltype(std::declval<const Machine &>().guest()), std::string_view>::value,
              "a text is lent as a view of it");
static_assert(std::is_same<decltype(std::declval<const Machine &>().frame()), ::SCE::Forge::Bytes<4>>::value,
              "a byte string is lent as a view of it, within its bound");
static_assert(std::is_same<decltype(std::declval<const Machine &>().visits()), ::SCE::Forge::List<Visit, 2>>::value,
              "and so is a list");
static_assert(std::is_same<decltype(std::declval<const Machine &>().last()), const Visit &>::value,
              "a record is lent where it stands");

void starts(Machine &machine) {
    check(!machine.initialize().has_value(), "the machine starts");
}

void turn(Machine &machine, const char *event) {
    machine.raiseExternal(event);
    machine.step();
}

void kept() {
    Told host;
    Machine machine(host);
    starts(machine);
    check(machine.guest() == "nobody" && machine.frame() == Kept{'a', 'b'}, "each place starts at its literal");
    check(machine.raiseVisitAsked(7, "atlas", Kept{1, 2, 3}).empty(), "a visit within its bounds is raised");
    machine.step();
    check(machine.guest() == "atlas" && machine.frame() == Kept{1, 2, 3}, "a payload's values are kept");
    check(machine.last().sensor == 7 && machine.last().name == "atlas" && machine.last().frame == Kept{1, 2, 3},
          "and its record whole");
    check(machine.known(), "a validator reads a text held in place");
    check(machine.weight() == 83U, "and an algorithm a text and a byte string");
    check(machine.raiseVisitAsked(8, "", {}).empty(), "a visit of nothing is raised");
    machine.step();
    check(!machine.known() && machine.weight() == 0U && machine.guest().empty() && machine.frame().empty(),
          "a longer value leaves nothing behind it");
    check(machine.visits().size() == 2U && machine.visits()[0].name == "atlas" && machine.visits()[1].name.empty(),
          "a list holds each as it was");
    check(machine.sizes() == std::vector<std::uint32_t>{3, 0}, "in order");
    check(within(machine, machine.guest().data()) && within(machine, machine.frame().data()) &&
              within(machine, machine.last().name.data()) && within(machine, machine.visits().data()) &&
              within(machine, machine.visits()[1].frame.data()) && within(machine, machine.sizes().data()),
          "every place lies in the machine");
    check(machine.refusals() == 0U, "and nothing was refused");

    check(machine.raiseVisitAsked(9, "third", Kept{4}).empty(), "a third visit is raised");
    machine.step();
    check(machine.refusals() == 1U && machine.visits().size() == 2U && machine.sizes().size() == 3U,
          "a list at its bound refuses the element, and the block ends there");
}

void compared() {
    Told host;
    Machine machine(host);
    starts(machine);
    turn(machine, "compare");
    check(!machine.same() && machine.octets() == 0U, "the frame is not the spare one, and there is no visit");
    check(machine.raiseVisitAsked(1, "atlas", Kept{1, 2, 3}).empty(), "a visit");
    machine.step();
    check(machine.raiseVisitAsked(2, "desk", Kept{5, 6}).empty(), "and another");
    machine.step();
    turn(machine, "compare");
    check(machine.same() && machine.octets() == 6U, "a byte string is compared with either arm of a conditional");
}

void grown() {
    Told host;
    Machine machine(host);
    starts(machine);
    turn(machine, "grow");
    check(machine.sizes().empty(), "a list of none is walked by no turn");
    check(machine.raiseVisitAsked(1, "atlas", Kept{1, 2, 3}).empty(), "a visit");
    machine.step();
    turn(machine, "grow");
    check(machine.sizes() == std::vector<std::uint32_t>{3, 4}, "a loop walks the list as it was when it began");
    check(machine.refusals() == 0U, "and no element its body appends");
    turn(machine, "double");
    check(machine.sizes() == std::vector<std::uint32_t>{3, 4, 3} && machine.refusals() == 1U,
          "which it appends within the bound, and the block ends at the element past it");
}

void asked() {
    Told host;
    Machine machine(host);
    starts(machine);
    check(machine.raiseVisitAsked(1, "atlas", Kept{1, 2, 3}).empty(), "a visit");
    machine.step();
    turn(machine, "mark");
    check(!machine.high() && machine.marks().size() == 1U, "an algorithm reads the list it is lent");
    turn(machine, "look");
    check(machine.high(), "and the longer one a call beside it lends");
}

void hinted() {
    Told host;
    Machine machine(host);
    starts(machine);
    check(machine.raiseHintGiven(std::string_view("soon"), Octets(Kept{9})).empty(), "a hint is raised");
    machine.step();
    check(machine.guest() == "soon" && machine.frame() == Kept{9}, "a present value is read before its default");
    check(machine.title().has_value() && *machine.title() == "soon" && machine.digest().has_value() &&
              *machine.digest() == Kept{9},
          "and kept");
    check(within(machine, machine.title()->data()) && within(machine, machine.digest()->data()),
          "in the machine as well");
    turn(machine, "tell");
    check(host.calls == 1 && host.name == "none" && host.frame == Kept{'z', 'z'} && host.note == "soon" &&
              host.seal == Kept{9},
          "a host is handed what the machine holds");

    check(machine.raiseHintGiven(std::nullopt, std::nullopt).empty(), "a hint of nothing is raised");
    machine.step();
    check(machine.guest() == "nobody" && machine.frame() == Kept{'z', 'z'}, "an absent value is its default");
    check(!machine.title().has_value() && !machine.digest().has_value(), "and kept absent");
    turn(machine, "tell");
    check(host.calls == 2 && !host.note.has_value() && !host.seal.has_value(), "as the host is told");
}

void sent() {
    Told host;
    Machine machine(host);
    starts(machine);
    turn(machine, "again");
    machine.step();
    check(machine.visits().size() == 1U && machine.visits()[0].name == "nobody" &&
              machine.visits()[0].frame == Kept{'a', 'b'},
          "a value the machine sends itself is the one it holds");
    turn(machine, "tell");
    check(host.name == "nobody" && host.frame == Kept{'a', 'b'}, "and the host is handed the other arm");
    check(machine.refusals() == 0U, "and nothing was refused");
}

}  // namespace

int main() {
    kept();
    compared();
    grown();
    asked();
    hinted();
    sent();
    return failures == 0 ? 0 : 1;
}
"##;

/// The machine compiles with every warning an error, holds what it keeps in its own object
/// and answers what its documents mean. Red where a place grows (its bytes lie outside the
/// machine), and where a reader of one of them takes what a value held in place does not
/// convert to.
#[test]
fn a_machine_holds_what_it_keeps_in_its_own_object() {
    let (Some(compiler), Some(ar)) = (toolchain::locate("g++"), toolchain::locate("ar")) else {
        toolchain::skipped("a_machine_holds_what_it_keeps_in_its_own_object: no g++ or no ar");
        return;
    };
    let documents = tempfile::tempdir().expect("a scratch directory");
    let out = tempfile::tempdir().expect("a directory to generate into");
    generate(documents.path(), out.path());
    // The machine sends an event with parameters, whose data a member of the engine's
    // compiled base writes.
    let flags = ["-std=c++17".to_string()];
    let base = common::cpp_engine::compiled_base(&compiler, &ar, &flags, out.path());
    let unit = out.path().join("program.cpp");
    std::fs::write(&unit, PROGRAM).expect("write the unit");
    let program = out.path().join("program");
    let mut command = Command::new(&compiler);
    command.args(["-std=c++17", "-Wall", "-Wextra", "-Werror"]);
    for directory in common::cpp_engine::engine_include_dirs() {
        command.arg("-I").arg(directory);
    }
    let built = command
        .arg("-I")
        .arg(out.path())
        .arg(&unit)
        .arg(&base)
        .arg("-pthread")
        .arg("-o")
        .arg(&program)
        .output()
        .expect("run the compiler");
    assert!(
        built.status.success(),
        "the unit compiles against the generated files and links:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("run the program");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
}
