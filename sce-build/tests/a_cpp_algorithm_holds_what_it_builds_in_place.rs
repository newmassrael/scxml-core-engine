// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a C++ algorithm builds, holds in a local and answers lies in the value
//! itself, within the bound its type states (docs/adr/0086, section 16.12): a
//! list, a byte string, a text and an optional text. None of it allocates, and
//! what does not lie within the bound is the algorithm's failure, never a value
//! that grew past it.
//!
//! * A text is lent to an algorithm as a view of it, whatever holds it.
//! * An algorithm that returns a text answers it in a result whether or not it
//!   declares `may-fail`, as Rust and C11 do (docs/adr/0184, D1): what it
//!   returns may be longer than the return says.
//! * Every other algorithm answers a result where it declares `may-fail` alone.
//!
//! The generated text is read by the first tests. The last compiles the units
//! with every warning an error and runs them, each allocation counted.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{compile_forge_file, toolchain, ForgeCompileOptions};

/// An algorithm the tests generate, by its name: the elements its root imports by,
/// its signature, its body and its test vectors.
struct Document {
    name: &'static str,
    imports: &'static str,
    signature: &'static str,
    body: &'static str,
    vectors: &'static str,
}

/// What a document leaves out is empty.
const NOTHING: Document = Document {
    name: "",
    imports: "",
    signature: "",
    body: "",
    vectors: "",
};

/// The algorithms the tests generate.
const DOCUMENTS: &[Document] = &[
    // A text returned from a local and as it is chosen, neither built there.
    Document {
        name: "label_of",
        signature: r#"<sce:param name="tag" type="string[16]"/>
    <sce:param name="flag" type="bool"/>
    <sce:return type="string[16]"/>"#,
        body: r#"<sce:var name="held" type="string[16]" init="''"/>
    <sce:if cond="flag">
      <sce:assign target="held" expr="tag"/>
      <sce:return expr="held"/>
    </sce:if>
    <sce:return expr="len(tag) &gt; 2 ? tag : 'none'"/>"#,
        vectors: r#"<sce:test-vector value="ab">
    <sce:given param="tag" value="ab"/>
    <sce:given param="flag" value="true"/>
  </sce:test-vector>
  <sce:test-vector value="none">
    <sce:given param="tag" value="ab"/>
    <sce:given param="flag" value="false"/>
  </sce:test-vector>"#,
        ..NOTHING
    },
    // A longer text returned by an algorithm that declares no failure.
    Document {
        name: "note_of",
        signature: r#"<sce:param name="wide" type="string[64]"/>
    <sce:return type="string[8]"/>"#,
        body: r#"<sce:return expr="wide"/>"#,
        ..NOTHING
    },
    // A longer text held in a local of one that declares it.
    Document {
        name: "short_of",
        signature: r#"<sce:param name="wide" type="string[64]"/>
    <sce:return type="string[8]" may-fail="true"/>"#,
        body: r#"<sce:var name="held" type="string[8]" init="wide"/>
    <sce:return expr="held"/>"#,
        ..NOTHING
    },
    // A text built by appends, which one of them can carry past the bound.
    Document {
        name: "built_of",
        signature: r#"<sce:param name="more" type="bool"/>
    <sce:return type="string[4]"/>"#,
        body: r#"<sce:var name="out" type="string[4]"/>
    <sce:append target="out" expr="'a'"/>
    <sce:append target="out" expr="233"/>
    <sce:if cond="more">
      <sce:append target="out" expr="'cd'"/>
    </sce:if>
    <sce:return expr="out"/>"#,
        ..NOTHING
    },
    // A text joined of two, which is made before it is held.
    Document {
        name: "joined_of",
        signature: r#"<sce:param name="a" type="string[8]"/>
    <sce:param name="b" type="string[8]"/>
    <sce:return type="string[17]"/>"#,
        body: r#"<sce:return expr="a + '-' + b"/>"#,
        ..NOTHING
    },
    // An optional text, absent, present and proven within its bound.
    Document {
        name: "kept_of",
        signature: r#"<sce:param name="given" type="optional&lt;string[16]&gt;"/>
    <sce:return type="optional&lt;string[16]&gt;"/>"#,
        body: r#"<sce:var name="kept" type="optional&lt;string[16]&gt;" init="given"/>
    <sce:if cond="kept === null">
      <sce:return expr="null"/>
    </sce:if>
    <sce:return expr="kept"/>"#,
        ..NOTHING
    },
    // A longer optional text held by its present value.
    Document {
        name: "kept_short",
        signature: r#"<sce:param name="given" type="optional&lt;string[64]&gt;"/>
    <sce:return type="optional&lt;string[8]&gt;" may-fail="true"/>"#,
        body: r#"<sce:var name="kept" type="optional&lt;string[8]&gt;" init="given"/>
    <sce:return expr="kept"/>"#,
        ..NOTHING
    },
    // Texts read where they are held: an equality, an order and a length.
    Document {
        name: "weight_of",
        signature: r#"<sce:param name="tag" type="string[16]"/>
    <sce:return type="uint8"/>"#,
        body: r#"<sce:var name="held" type="string[16]" init="tag"/>
    <sce:if cond="held === 'one' || held &lt; 'b'">
      <sce:return expr="1"/>
    </sce:if>
    <sce:return expr="len(held)"/>"#,
        ..NOTHING
    },
    // A held text lent to another algorithm.
    Document {
        name: "lent_weight",
        imports: r#"<sce:import kind="algorithm" src="weight_of.scxml" as="Weight"/>"#,
        signature: r#"<sce:param name="tag" type="string[16]"/>
    <sce:return type="uint8"/>"#,
        body: r#"<sce:var name="held" type="string[16]" init="tag"/>
    <sce:return expr="Weight(held)"/>"#,
        ..NOTHING
    },
    // A list and a byte string, each built by appends.
    Document {
        name: "evens_of",
        signature: r#"<sce:param name="xs" type="list&lt;uint16&gt;[8]"/>
    <sce:return type="list&lt;uint16&gt;[4]" may-fail="true"/>"#,
        body: r#"<sce:var name="out" type="list&lt;uint16&gt;[4]"/>
    <sce:foreach item="x" in="xs">
      <sce:if cond="x % 2 === 0">
        <sce:append target="out" expr="x"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="out"/>"#,
        ..NOTHING
    },
    Document {
        name: "frame_of",
        signature: r#"<sce:param name="b" type="uint8"/>
    <sce:return type="bytes[4]"/>"#,
        body: r#"<sce:var name="out" type="bytes[4]"/>
    <sce:append target="out" expr="b"/>
    <sce:append target="out" expr="'ab'"/>
    <sce:return expr="out"/>"#,
        ..NOTHING
    },
];

/// A directory that holds each of [`DOCUMENTS`] as `<name>.scxml`.
fn written() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for document in DOCUMENTS {
        let Document {
            name,
            imports,
            signature,
            body,
            vectors,
        } = document;
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  {imports}
  <sce:signature>
    {signature}
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
  {vectors}
</scxml>
"#
        );
        std::fs::write(dir.path().join(format!("{name}.scxml")), text).expect("write the document");
    }
    dir
}

/// Every file C++ generates for the document `name` of `dir`.
fn generated(dir: &Path, name: &str) -> Vec<(PathBuf, String)> {
    compile_forge_file(
        &dir.join(format!("{name}.scxml")),
        Language::Cpp,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("C++ refuses {name}: {}", refused.error))
    .files
    .into_iter()
    .map(|(file, text)| (PathBuf::from(file), text))
    .collect()
}

/// The header C++ generates for the document `name`, with no whitespace.
fn header(name: &str) -> String {
    let dir = written();
    let (_, text) = generated(dir.path(), name)
        .into_iter()
        .find(|(file, _)| file.as_os_str() == format!("{name}.h").as_str())
        .unwrap_or_else(|| panic!("{name} generates a header of its name"));
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The text of `max` bytes a C++ algorithm holds, as [`header`] writes it.
fn text_of(max: usize) -> String {
    format!("::SCE::Forge::OwnedText<{max},::SCE::Forge::Inline>")
}

/// Holds `code`, the header of `name`, to each of `needles`.
fn holds(name: &str, code: &str, needles: &[String]) {
    for needle in needles {
        assert!(
            code.contains(needle.as_str()),
            "{name}: no `{needle}`:\n{code}"
        );
    }
}

/// An algorithm that returns a text answers a result, declares its local
/// holding none and stores in it where it stays: a failure of a store is
/// returned by the statement after it, and of what it returns by the result
/// itself. Red where the answer is a text alone, and where the empty text its
/// `init` states is stored again.
#[test]
fn an_algorithm_that_returns_a_text_answers_a_result() {
    let code = header("label_of");
    let text = text_of(16);
    let result = format!("SCE::Forge::AlgorithmResult<{text}>");
    holds(
        "label_of",
        &code,
        &[
            "#include<string_view>".to_string(),
            "#include<sce/forge/bounded.h>".to_string(),
            format!("inline{result}label_of(std::string_viewtag,boolflag){{"),
            format!("{text}held{{}};if(flag)"),
            format!(
                "SCE::Forge::Checked::assign(sce_failure_,held,tag);\
                 if(sce_failure_.failed())return{result}::failure(sce_failure_.error());"
            ),
            format!("return{result}::holding(held);"),
            format!("return{result}::holding("),
            "std::string_view(tag):std::string_view(\"none\")".to_string(),
        ],
    );
    let code = header("short_of");
    let text = text_of(8);
    holds(
        "short_of",
        &code,
        &[
            "SCE::Forge::Checked::assign(sce_failure_,held,wide);if(sce_failure_.failed())return"
                .to_string(),
            format!("returnSCE::Forge::Checked::answered<{text}>(sce_failure_,held);"),
        ],
    );
}

/// An optional text is held by its present value: an algorithm that declares no
/// failure answers the value the build proved within the bound, `null` as it is,
/// and one that declares `may-fail` answers it in its result.
#[test]
fn an_optional_text_is_answered_within_its_bound() {
    let kept = format!("std::optional<{}>", text_of(16));
    let code = header("kept_of");
    holds(
        "kept_of",
        &code,
        &[
            format!("inline{kept}kept_of(std::optional<std::string_view>given){{"),
            format!("{kept}kept{{}};SCE::Forge::Proven::assign(kept,given);"),
            "returnstd::nullopt;".to_string(),
            format!("returnSCE::Forge::Proven::answered<{kept}>(kept);"),
        ],
    );
    assert!(
        !code.contains("sce_failure_"),
        "an algorithm that cannot fail records no failure:\n{code}"
    );
    let kept = format!("std::optional<{}>", text_of(8));
    holds(
        "kept_short",
        &header("kept_short"),
        &[
            format!("inlineSCE::Forge::AlgorithmResult<{kept}>kept_short("),
            "SCE::Forge::Checked::assign(sce_failure_,kept,given);".to_string(),
            format!("returnSCE::Forge::Checked::answered<{kept}>(sce_failure_,kept);"),
        ],
    );
}

/// The program that calls each unit and says each check that does not hold.
const PROGRAM: &str = r##"#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <new>
#include <optional>
#include <string>
#include <string_view>

#include "built_of.h"
#include "evens_of.h"
#include "frame_of.h"
#include "joined_of.h"
#include "kept_of.h"
#include "kept_short.h"
#include "label_of_test.h"
#include "lent_weight.h"
#include "note_of.h"
#include "short_of.h"

namespace {

namespace G = ::SCE::Generated;
using ::SCE::Forge::AlgorithmError;

std::size_t allocations = 0U;
int failures = 0;

void check(bool held, const char *what) {
    if (!held) {
        std::printf("does not hold: %s\n", what);
        ++failures;
    }
}

struct Report {
    template <typename T> void differs(std::uint32_t line, const T &actual, const T &) const {
        std::printf("the row at line %u answers '%s'\n", line, std::string(actual).c_str());
    }

    void failed(std::uint32_t line, AlgorithmError error) const {
        std::printf("the row at line %u fails %s\n", line, ::SCE::Forge::contractName(error));
    }
};

constexpr std::string_view LONG = "a text of twenty-six bytes";

template <typename Result> bool past(const Result &result) {
    return !result.ok() && result.error() == AlgorithmError::CapacityExceeded;
}

void texts() {
    const auto label = G::LabelOf::label_of("abc", true);
    check(label.ok() && label.value() == "abc", "a text returned from a local");
    const auto chosen = G::LabelOf::label_of("abc", false);
    check(chosen.ok() && chosen.value() == "abc", "a text chosen by a guard");
    const auto none = G::LabelOf::label_of("ab", false);
    check(none.ok() && none.value() == "none", "and the literal beside it");
    check(past(G::LabelOf::label_of(LONG, true)), "a host's longer text stored in a local fails");

    const auto note = G::NoteOf::note_of("eight ok");
    check(note.ok() && note.value() == "eight ok", "a longer text's return that fits");
    check(past(G::NoteOf::note_of("nine byte")), "one past the return's bound");
    check(past(G::NoteOf::note_of("\xC3")), "one that is no UTF-8");

    const auto held = G::ShortOf::short_of("eight ok");
    check(held.ok() && held.value() == "eight ok", "a longer text's store that fits");
    check(past(G::ShortOf::short_of("nine byte")), "one past the local's bound");

    const auto built = G::BuiltOf::built_of(false);
    check(built.ok() && built.value() == "a\xC3\xA9", "a text built of a text and a code point");
    check(past(G::BuiltOf::built_of(true)), "an append past the bound, whole or not at all");

    const std::optional<std::string_view> absent;
    check(!G::KeptOf::kept_of(absent).has_value(), "an absent text");
    const auto kept = G::KeptOf::kept_of("here");
    check(kept.has_value() && *kept == "here", "a present one");
    const auto gone = G::KeptShort::kept_short(absent);
    check(gone.ok() && !gone.value().has_value(), "an absent text in a result");
    const auto shorter = G::KeptShort::kept_short("eight ok");
    check(shorter.ok() && shorter.value().has_value() && *shorter.value() == "eight ok", "a present one in a result");
    check(past(G::KeptShort::kept_short("nine byte")), "a present one past the bound");

    check(G::WeightOf::weight_of("one") == 1U, "an equality of a held text");
    check(G::WeightOf::weight_of("abc") == 1U, "an order of one");
    check(G::WeightOf::weight_of("four") == 4U, "its length");
    check(G::LentWeight::lent_weight("four") == 4U, "and one lent on");
}

void lists() {
    constexpr std::array<std::uint16_t, 5U> fits{{1U, 2U, 3U, 4U, 6U}};
    const auto evens = G::EvensOf::evens_of(::SCE::Forge::Span<const std::uint16_t>(fits));
    check(evens.ok() && evens.value().size() == 3U && evens.value()[2U] == 6U, "a list built of another");
    constexpr std::array<std::uint16_t, 5U> passes{{2U, 4U, 6U, 8U, 10U}};
    check(past(G::EvensOf::evens_of(::SCE::Forge::Span<const std::uint16_t>(passes))), "an element past the bound");
    const auto frame = G::FrameOf::frame_of(7U);
    check(frame.size() == 3U && frame[0U] == 7U && frame[1U] == 97U && frame[2U] == 98U, "a byte string");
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
    texts();
    lists();
    check(allocations == 0U, "nothing of it allocates");

    const auto joined = G::JoinedOf::joined_of("ab", "cd");
    check(joined.ok() && joined.value() == "ab-cd", "a text joined of two");
    check(past(G::JoinedOf::joined_of("nine byte", "nine byte")), "a host's longer texts joined past the bound");

    const Report report;
    check(G::TestVectors::label_of(report) == 0U, "the rows of the document hold");
    return failures == 0 ? 0 : 1;
}
"##;

/// The units compile as C++17 with every warning an error, and run: each answer
/// and each failure is the one the document means, and none of it allocates.
/// Red where a value of an algorithm grows, where a text past its bound is
/// answered or held, and where a held text is read otherwise than its bytes are.
#[test]
fn the_units_compile_and_run_with_no_allocation() {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped("the_units_compile_and_run_with_no_allocation: g++ not on PATH");
        return;
    };
    let documents = written();
    let out = tempfile::tempdir().expect("a directory to generate into");
    for document in DOCUMENTS {
        for (file, text) in generated(documents.path(), document.name) {
            std::fs::write(out.path().join(file), text).expect("write a generated file");
        }
    }
    let unit = out.path().join("program.cpp");
    std::fs::write(&unit, PROGRAM).expect("write the unit");
    let program = out.path().join("program");
    let built = Command::new(&compiler)
        .args([
            "-std=c++17",
            "-Wall",
            "-Wextra",
            "-Wpedantic",
            "-Wconversion",
            "-Wsign-conversion",
            "-Wold-style-cast",
            "-Wshadow",
            "-Werror",
        ])
        .arg("-I")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../backends/cpp/forge-runtime/include"))
        .arg("-I")
        .arg(out.path())
        .arg(&unit)
        .arg("-o")
        .arg(&program)
        .output()
        .expect("run the compiler");
    assert!(
        built.status.success(),
        "the unit compiles against the generated algorithms:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("run the program");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
}
