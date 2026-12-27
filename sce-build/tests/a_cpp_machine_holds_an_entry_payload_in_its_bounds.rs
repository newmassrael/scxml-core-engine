// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The payload a C++ machine reads an event's data in holds each text and byte string of
//! the event's schema in the type of its bound, the type the machine's variables and the
//! schema's own unit hold the same value in (docs/adr/0086, section 7.4).
//!
//! * The raise seam takes a text and a byte string as views of what the host holds, and
//!   answers the refusal of one past its bound before anything is raised (section 5.4).
//! * A value within its bounds is copied once, into the payload the event carries.
//! * A delivery is read into the machine's own place of the event's data, so an entry that
//!   may be absent is absent again after a delivery that carried it.
//! * The machine hands an entry's text and byte string to an algorithm, which takes each
//!   by its bound.
//!
//! The generated text is read by the first test. The second compiles it and runs it.

use crate::common;

use std::path::Path;
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{
    compile_forge_file, compile_scxml_lang_typed, find_template_dir_for, toolchain,
    ForgeCompileOptions,
};

/// The event's schema: a number, a text and a byte string, and one of each that may be
/// absent.
const SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_reading" sce:event-name="reading.taken">
  <datamodel>
    <data id="sensor" sce:type="uint8" sce:direction="in"/>
    <data id="name" sce:type="string[8]" sce:direction="in"/>
    <data id="frame" sce:type="bytes[4]" sce:direction="in"/>
    <data id="title" sce:type="optional&lt;string[8]&gt;" sce:direction="in"/>
    <data id="digest" sce:type="optional&lt;bytes[4]&gt;" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The algorithm the machine hands the text and the byte string to: 100 past the octets of
/// the frame for the reading named `desk`, and what both lengths weigh for another.
const WEIGHT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="reading_weight" version="1.0">
  <sce:signature>
    <sce:param name="name" type="string[8]"/>
    <sce:param name="frame" type="bytes[4]"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="name === 'desk'">
      <sce:return expr="len(frame) + 100"/>
    </sce:if>
    <sce:return expr="len(name) * 16 + len(frame)"/>
  </sce:body>
</scxml>
"#;

/// The machine that keeps what the readings carry.
const MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="reading" datamodel="sce-static" name="reading_desk">
  <sce:import kind="event-schema" src="schema_reading.scxml" as="Reading"/>
  <sce:import kind="algorithm" src="reading_weight.scxml" as="Weight"/>
  <datamodel>
    <data id="sensor" sce:type="uint8" expr="0" sce:direction="out"/>
    <data id="weight" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="title" sce:type="optional&lt;string[8]&gt;" expr="null" sce:direction="out"/>
    <data id="digest" sce:type="optional&lt;bytes[4]&gt;" expr="null" sce:direction="out"/>
    <data id="readings" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="refusals" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="reading">
    <transition event="reading.taken" type="internal">
      <assign location="sensor" expr="_event.data.sensor"/>
      <assign location="weight" expr="Weight(_event.data.name, _event.data.frame)"/>
      <assign location="title" expr="_event.data.title"/>
      <assign location="digest" expr="_event.data.digest"/>
      <assign location="readings" expr="saturatingAdd(readings, 1)"/>
    </transition>
    <transition event="error.execution" type="internal">
      <assign location="refusals" expr="saturatingAdd(refusals, 1)"/>
    </transition>
  </state>
</scxml>
"#;

/// Writes the three documents into `dir`, and every file C++ generates for them into
/// `out`: the units of the schema and the algorithm, and the machine.
fn generate(dir: &Path, out: &Path) {
    for (file, text) in [
        ("schema_reading.scxml", SCHEMA),
        ("reading_weight.scxml", WEIGHT),
        ("reading_desk.scxml", MACHINE),
    ] {
        std::fs::write(dir.join(file), text).expect("write the document");
    }
    let mut files = Vec::new();
    for unit in ["schema_reading.scxml", "reading_weight.scxml"] {
        let generated = compile_forge_file(
            &dir.join(unit),
            Language::Cpp,
            &[],
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| panic!("C++ generates {unit}: {e:?}"));
        files.extend(generated.files);
    }
    let machine = dir.join("reading_desk.scxml");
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

/// The payload holds each text and byte string in the type of its bound, the raise seam
/// takes views and holds them to it, and the lift reads into the machine's own place. Red
/// where `cpp_entry_type` answers the open `std::string` or `std::vector`, where
/// `cpp_entry_seam` asks no check, and where the lift reads a payload beside the place.
#[test]
fn an_entry_payload_is_held_raised_and_read_by_its_bounds() {
    let documents = tempfile::tempdir().expect("a scratch directory");
    let out = tempfile::tempdir().expect("a directory to generate into");
    generate(documents.path(), out.path());
    let code = std::fs::read_to_string(out.path().join("reading_desk_sm.h"))
        .expect("the machine's header");
    let text = "::SCE::Forge::OwnedText<8, ::SCE::Forge::Inline>";
    let bytes = "::SCE::Forge::OwnedBytes<4, ::SCE::Forge::Inline>";
    let bounds = "::SCE::Common::EventPayloadBounds";
    for needle in [
        format!(
            "struct ReadingDeskReadingTakenPayload {{\n    uint8_t sensor;\n    {text} name;\n    \
             {bytes} frame;\n    std::optional<{text}> title;\n    \
             std::optional<{bytes}> digest;\n}};"
        ),
        "[[nodiscard]] ::std::string raiseReadingTaken(uint8_t sensor, ::std::string_view name, \
         ::SCE::Forge::Span<const ::std::uint8_t> frame, \
         std::optional<::std::string_view> title, \
         std::optional<::SCE::Forge::Span<const ::std::uint8_t>> digest) {"
            .to_string(),
        format!("::std::string sceRefused = {bounds}::text(\"name\", name, 8u);"),
        format!("::std::string sceRefused = {bounds}::length(\"frame\", frame.size(), 4u);"),
        "(void)scePayload.name.assign(name);".to_string(),
        "refusal = sceValue.readText(8u, pendingReadingTakenPayload_.name);".to_string(),
        "pendingReadingTakenPayload_.title.reset();".to_string(),
    ] {
        assert!(code.contains(&needle), "no `{needle}`:\n{code}");
    }
    assert!(
        !code.contains("ReadingDeskReadingTakenPayload payload{}"),
        "the payload is read a second time beside its place:\n{code}"
    );
}

/// The program that raises and delivers readings and asks the machine what it kept.
const PROGRAM: &str = r##"#include "reading_desk_sm.h"

#include <cstdint>
#include <cstdio>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace {

using Machine = ::SCE::Generated::reading_desk::reading_desk;

int failures = 0;

void check(bool held, const char *what) {
    if (!held) {
        std::printf("does not hold: %s\n", what);
        ++failures;
    }
}

void raised() {
    Machine machine;
    check(!machine.initialize().has_value(), "the machine starts");
    const std::string name = "desk";
    const std::vector<std::uint8_t> frame{0x00, 0xFF, 0x41};
    check(machine.raiseReadingTaken(3, name, frame, std::string_view("atlas"), frame).empty(),
          "a reading within its bounds is raised");
    machine.step();
    check(machine.sensor() == 3 && machine.weight() == 103U, "the algorithm took the text and the bytes");
    check(machine.title().has_value() && *machine.title() == "atlas", "a text that may be absent");
    check(machine.digest().has_value() && machine.digest()->size() == 3U, "a byte string that may be");

    check(machine.raiseReadingTaken(4, "eight ok", {}, std::nullopt, std::nullopt).empty(),
          "a reading at its bound is raised");
    machine.step();
    check(machine.weight() == 128U, "eight bytes of a name and none of a frame");
    check(!machine.title().has_value() && !machine.digest().has_value(), "absent after a present one");

    const std::vector<std::uint8_t> five(5, 0x41);
    check(machine.raiseReadingTaken(5, "nine byte", frame, std::nullopt, std::nullopt) ==
              "'name' is 9 bytes, past the 8 its type declares",
          "a text past its bound is refused by name");
    check(machine.raiseReadingTaken(5, name, five, std::nullopt, std::nullopt) ==
              "'frame' is 5 bytes, past the 4 its type declares",
          "a byte string past its bound is refused by name");
    check(machine.raiseReadingTaken(5, name, frame, std::string_view("nine byte"), std::nullopt) ==
              "'title' is 9 bytes, past the 8 its type declares",
          "a present text past its bound is refused by name");
    check(machine.raiseReadingTaken(5, name, frame, std::nullopt, five) ==
              "'digest' is 5 bytes, past the 4 its type declares",
          "a present byte string past its bound is refused by name");
    check(machine.raiseReadingTaken(5, "\xC3", frame, std::nullopt, std::nullopt) ==
              "'name' is not well-formed UTF-8",
          "a text no delivery could carry is refused by name");
    machine.step();
    check(machine.readings() == 2U && machine.sensor() == 4, "what is refused is not raised");
    check(machine.refusals() == 0U, "and is no failure of the machine");
}

void delivered() {
    Machine machine;
    check(!machine.initialize().has_value(), "the machine starts");
    machine.raiseExternal(
        "reading.taken",
        R"({"sensor":1,"name":"desk","frame":"a\u00ff","title":"atlas","digest":"abcd"})");
    machine.step();
    check(machine.weight() == 102U && machine.title().has_value() && machine.digest().has_value(),
          "a delivery is read by its types");
    machine.raiseExternal("reading.taken",
                          R"({"sensor":2,"name":"ab","frame":"","title":null,"digest":null})");
    machine.step();
    check(machine.weight() == 32U, "the place holds the delivery after it alone");
    check(!machine.title().has_value() && !machine.digest().has_value(), "absent after a present one");
    machine.raiseExternal("reading.taken",
                          R"({"sensor":3,"name":"nine byte","frame":"","title":null,"digest":null})");
    machine.step();
    check(machine.refusals() == 1U && machine.readings() == 2U && machine.sensor() == 2,
          "a delivery past a bound is refused whole");
}

}  // namespace

int main() {
    raised();
    delivered();
    return failures == 0 ? 0 : 1;
}
"##;

/// The machine compiles with every warning an error and answers what the documents mean,
/// for what a host raises and for what arrives as data. Red where the payload holds a text
/// or a byte string the algorithm's call does not take, where the seam raises a value past
/// its bound, and where a member keeps what the delivery before it left.
#[test]
fn a_machine_answers_what_its_entry_payload_carried() {
    let (Some(compiler), Some(ar)) = (toolchain::locate("g++"), toolchain::locate("ar")) else {
        toolchain::skipped("a_machine_answers_what_its_entry_payload_carried: no g++ or no ar");
        return;
    };
    let documents = tempfile::tempdir().expect("a scratch directory");
    let out = tempfile::tempdir().expect("a directory to generate into");
    generate(documents.path(), out.path());
    // A delivery arrives as JSON, whose text a member of the engine's compiled base reads.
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
