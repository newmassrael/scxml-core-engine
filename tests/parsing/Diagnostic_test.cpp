// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#include "SourceScan.h"
#include "factory/NodeFactory.h"
#include "parsing/Diagnostic.h"
#include "parsing/DiagnosticBatchFormatter.h"
#include "parsing/ParseError.h"
#include "parsing/SCXMLParser.h"
#include "parsing/SemanticError.h"
#include "parsing/TemplateError.h"
#include "parsing/XIncludeError.h"
#include "parsing/XIncludeExpander.h"

#include <gtest/gtest.h>

#include <algorithm>
#include <array>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <memory>
#include <optional>
#include <regex>
#include <set>
#include <sstream>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

// Standing consumer for `SCE::parsing::Diagnostic` and the concrete
// `TemplateError` refit (§wire-W1 commit-series). Two layers:
//
//   1. Abstract-base contract (FakeDiagnostic) — removing any pure
//      virtual override reds the build with "cannot declare variable
//      of abstract type", so the interface stays load-bearing per
//      `feedback_built_but_unconsumed.md`.
//
//   2. v1-schema conformance for each TemplateError subtype's
//      `to_json()` output — required fields present with the exact
//      Rust wire names, code returns the Rust `xml/template-*`
//      DiagnosticCode literal, id matches `^fnv1a:[0-9a-f]{16}$`,
//      no unexpected fields, optional `location` shape matches the
//      schema's `{file, line, col}` envelope.
//
// Together the two layers pin the C++ producer to the schema in
// `schemas/sce-diagnostic.v1.schema.json`, which the Rust side
// (`sce-build/src/forge/diagnostic.rs`) drives as the authority.

namespace SCE::parsing {
namespace {

class FakeDiagnostic : public Diagnostic {
public:
    FakeDiagnostic() : Diagnostic({}) {}

    std::string_view code() const noexcept override {
        return "xml/template-cycle";
    }

    std::string_view stage() const noexcept override {
        return "xml";
    }

    nlohmann::ordered_json to_json() const override {
        nlohmann::ordered_json j;
        j["v"] = 1;
        j["id"] = "fnv1a:0000000000000000";
        j["code"] = code();
        j["stage"] = "xml";
        j["message"] = "fake";
        return j;
    }

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<FakeDiagnostic>(*this);
    }
};

TEST(DiagnosticBase, FakeSubtypeImplementsContract) {
    FakeDiagnostic d;
    EXPECT_EQ(d.code(), std::string_view{"xml/template-cycle"});
    EXPECT_FALSE(d.location().has_value());

    const auto j = d.to_json();
    EXPECT_EQ(j["v"].get<int>(), 1);
    EXPECT_EQ(j["code"].get<std::string>(), "xml/template-cycle");
    EXPECT_EQ(j["stage"].get<std::string>(), "xml");
    EXPECT_EQ(j["message"].get<std::string>(), "fake");
}

TEST(DiagnosticBase, PolymorphicErasureViaBaseReference) {
    FakeDiagnostic concrete;
    const Diagnostic &erased = concrete;
    EXPECT_EQ(erased.code(), std::string_view{"xml/template-cycle"});
    EXPECT_FALSE(erased.location().has_value());
    EXPECT_EQ(erased.to_json()["code"].get<std::string>(), "xml/template-cycle");
}

// ── v1 schema conformance for TemplateError subtypes ───────────────

namespace conformance {

bool matchesIdRegex(const std::string &id) {
    static const std::regex kPattern{R"(^fnv1a:[0-9a-f]{16}$)"};
    return std::regex_match(id, kPattern);
}

// ── schema-derived key sets ─────────────────────────────────────────
//
// The envelope's legal and required keys are READ from
// `schemas/sce-diagnostic.v1.schema.json` rather than restated here.
//
// They used to be hand-written `std::set` literals whose comment claimed
// to mirror the schema. The claim was never enforced: when `generator`
// became required, this suite noticed nothing, and a probe that added a
// required field the C++ producer does not emit still passed 66/66. A
// mirror that only holds while someone remembers is not a guard, and
// `parsing/Diagnostic.h` declares this side conforms *field-for-field*
// — so the forgetting is a wire-contract break, not a test-hygiene nit.
//
// Deriving also inverts who has to act: adding a field to the schema now
// reds this suite until the C++ producer emits it, which is the order
// the contract wants.

const nlohmann::json &diagnosticSchema() {
    static const nlohmann::json schema = [] {
        std::ifstream in{SCE_DIAGNOSTIC_SCHEMA_PATH};
        EXPECT_TRUE(in.is_open()) << "cannot open wire schema at " << SCE_DIAGNOSTIC_SCHEMA_PATH;
        nlohmann::json parsed;
        in >> parsed;
        return parsed;
    }();
    return schema;
}

// The `generator` pattern, read from the schema like the key sets below, so
// the value this producer stamps is held to the shape the schema declares
// rather than to a copy of it that drifts when the schema moves. JSON Schema
// patterns are ECMA-262 expressions, the grammar `std::regex` reads by
// default.
const std::string &generatorPattern() {
    static const std::string pattern =
        diagnosticSchema().at(nlohmann::json::json_pointer{"/properties/generator/pattern"}).get<std::string>();
    return pattern;
}

bool matchesGeneratorRegex(const std::string &generator) {
    static const std::regex kPattern{generatorPattern()};
    return std::regex_match(generator, kPattern);
}

// Keys the schema declares under a `properties` object, addressed by
// JSON pointer so the envelope and the nested `location` object share
// one reader.
//
// `minKeys` is the caller's measured floor, not a guess: a reader that
// silently returned an empty set would make every "no unexpected key"
// assertion vacuously true, and the suite would go green having checked
// nothing at all.
std::set<std::string> schemaProperties(const std::string &pointer, std::size_t minKeys) {
    std::set<std::string> keys;
    const auto &node = diagnosticSchema().at(nlohmann::json::json_pointer{pointer});
    for (const auto &item : node.items()) {
        keys.insert(item.key());
    }
    EXPECT_GE(keys.size(), minKeys) << "schema " << pointer << " yielded " << keys.size()
                                    << " keys; below the measured floor the assertions are vacuous";
    return keys;
}

std::set<std::string> schemaRequired(const std::string &pointer, std::size_t minKeys) {
    std::set<std::string> keys;
    for (const auto &item : diagnosticSchema().at(nlohmann::json::json_pointer{pointer})) {
        keys.insert(item.get<std::string>());
    }
    EXPECT_GE(keys.size(), minKeys) << "schema " << pointer << " yielded " << keys.size()
                                    << " required keys; below the measured floor this proves nothing";
    return keys;
}

void assertSchemaConformantBase(const nlohmann::ordered_json &j, std::string_view expectedCode,
                                std::string_view expectedStage = "xml") {
    // Every key the schema marks required must be present. Read from the
    // schema, so a field promoted to required there reds this suite until
    // the C++ producer emits it — rather than passing until someone
    // remembers to add a line here.
    for (const auto &key : schemaRequired("/required", 6)) {
        ASSERT_TRUE(j.contains(key)) << "missing schema-required key '" << key << "': " << j.dump();
    }

    // Value-level checks the key set cannot express. These stay explicit
    // because they encode what this producer specifically must say, not
    // merely which keys exist.
    EXPECT_EQ(j.at("v").get<int>(), 1);
    EXPECT_EQ(j.at("code").get<std::string>(), std::string{expectedCode});
    EXPECT_EQ(j.at("stage").get<std::string>(), std::string{expectedStage});
    EXPECT_TRUE(matchesIdRegex(j.at("id").get<std::string>()))
        << "id '" << j.at("id").get<std::string>() << "' does not match ^fnv1a:[0-9a-f]{16}$";
    EXPECT_TRUE(matchesGeneratorRegex(j.at("generator").get<std::string>()))
        << "generator '" << j.at("generator").get<std::string>() << "' does not match " << generatorPattern();
    EXPECT_FALSE(j.at("message").get<std::string>().empty());
}

// The schema closes its envelope with `additionalProperties: false`, and
// nlohmann::json does not enforce that for us — so the legal set is read
// from the schema's own `properties` and applied here.
void assertNoUnexpectedKeys(const nlohmann::ordered_json &j) {
    const auto allowed = schemaProperties("/properties", 11);
    for (const auto &item : j.items()) {
        EXPECT_TRUE(allowed.count(item.key()) == 1)
            << "top-level key '" << item.key() << "' is not declared in the wire schema";
    }
}

}  // namespace conformance

TEST(TemplateErrorWire, TemplateNotFoundConformsToV1Schema) {
    const TemplateNotFound err("missing.sce-template.xml", "/project/missing.sce-template.xml");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-not-found");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_FALSE(j.contains("location"));
}

TEST(TemplateErrorWire, TemplateReadErrorConformsToV1Schema) {
    const TemplateReadError err("unreadable.sce-template.xml", "permission denied");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-read-error");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(TemplateErrorWire, TemplateMalformedConformsToV1Schema) {
    const TemplateMalformed err("bad.sce-template.xml", "expanded template is malformed: unexpected end of file");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-malformed");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(TemplateErrorWire, TemplateMissingAttributeConformsToV1Schema) {
    const TemplateMissingAttribute err;
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-missing-attribute");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(TemplateErrorWire, TemplateMissingParamConformsToV1Schema) {
    const TemplateMissingParam err("guard.sce-template.xml", "condition");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-missing-param");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(TemplateErrorWire, TemplateUnknownParamConformsToV1Schema) {
    const TemplateUnknownParam err("guard.sce-template.xml", "state", "condition, action");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-unknown-param");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(TemplateErrorWire, TemplateCycleConformsToV1Schema) {
    const TemplateCycle err("a.sce-template.xml", "/a.sce-template.xml -> /b.sce-template.xml -> /a.sce-template.xml");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-cycle");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(TemplateErrorWire, TemplateTooDeepConformsToV1Schema) {
    const TemplateTooDeep err(32);
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-too-deep");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(TemplateErrorWire, LocationFieldShapeWhenPresent) {
    TemplateCycle err("a.sce-template.xml", "/a.sce-template.xml -> /a.sce-template.xml");
    err.setLocation(DiagnosticLocation{"/project/main.scxml", 12u, 5u});

    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/template-cycle");
    conformance::assertNoUnexpectedKeys(j);

    ASSERT_TRUE(j.contains("location"));
    const auto &loc = j.at("location");
    ASSERT_TRUE(loc.contains("file"));
    ASSERT_TRUE(loc.contains("line"));
    ASSERT_TRUE(loc.contains("col"));
    EXPECT_EQ(loc.at("file").get<std::string>(), "/project/main.scxml");
    EXPECT_EQ(loc.at("line").get<unsigned>(), 12u);
    EXPECT_EQ(loc.at("col").get<unsigned>(), 5u);

    // The location envelope is closed too, and its legal set is read
    // from the same schema for the same reason the top-level one is.
    const auto allowedLocationKeys = conformance::schemaProperties("/properties/location/properties", 3);
    for (const auto &item : loc.items()) {
        EXPECT_TRUE(allowedLocationKeys.count(item.key()) == 1)
            << "location key '" << item.key() << "' is not declared in the wire schema";
    }
}

TEST(TemplateErrorWire, IdIsStableAcrossCalls) {
    // Identity is content-addressed (§wire-W1 / SCE_ERROR_CONTRACT.md):
    // re-rendering the same logical error must not shift its id.
    const TemplateCycle err("a.sce-template.xml", "/a.sce-template.xml -> /a.sce-template.xml");
    EXPECT_EQ(err.to_json().at("id").get<std::string>(), err.to_json().at("id").get<std::string>());
}

// ── XInclude wire-layer probes ────────────────────────────────────
//
// Parallel structure to `TemplateErrorWire` above for the
// `xml/xinclude-*` Rust DiagnosticCode family (7 codes pinned in
// `schemas/sce-diagnostic.v1.schema.json` lines 27-32 and
// `sce-build/src/forge/diagnostic.rs::DiagnosticCode::Xml*`).
//
// `XIncludeExpansionError` implements `SCE::parsing::Diagnostic`
// (§wire-W3)
// with 7 typed leaf subtypes — `XIncludeMissingHref`,
// `XIncludeNotFound`, `XIncludeReadError`, `XIncludeCycle`,
// `XIncludeTooDeep`, `XIncludeMalformed`, `XIncludeUnsupported`.
// Catching by base reference still works (the leaf is-a
// `XIncludeExpansionError`); the additional `EXPECT_EQ(e.code(), ...)`
// probe asserts virtual dispatch lands on the right leaf so a
// future throw-site rewrite that picks the wrong subtype reds here.

TEST(XIncludeErrorWire, MissingHrefCarriesActionableFragmentInMessage) {
    // Mirrors Rust `xml/xinclude-missing-href`. Both the missing-href
    // and empty-href shapes collapse onto the same Rust code (the
    // empty string never resolves), so a single C++ subtype handles
    // both — `XIncludeMissingHref`. The message names the missing
    // attribute so an operator/consumer can dispatch the repair without
    // re-parsing the call site.
    const std::string src = R"(<root><xi:include xmlns:xi="http://www.w3.org/2001/XInclude"/></root>)";
    try {
        SCE::parsing::expandStringX(src, "inline", "", {});
        FAIL() << "expandStringX must throw on missing href";
    } catch (const SCE::parsing::XIncludeExpansionError &e) {
        const std::string what = e.what();
        EXPECT_NE(what.find("href"), std::string::npos) << what;
        EXPECT_EQ(e.code(), std::string_view{"xml/xinclude-missing-href"});
    }
}

TEST(XIncludeErrorWire, EmptyHrefCarriesActionableFragmentInMessage) {
    const std::string src = R"(<root><xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href=""/></root>)";
    try {
        SCE::parsing::expandStringX(src, "inline", "", {});
        FAIL() << "expandStringX must throw on empty href";
    } catch (const SCE::parsing::XIncludeExpansionError &e) {
        const std::string what = e.what();
        EXPECT_NE(what.find("href"), std::string::npos) << what;
        EXPECT_EQ(e.code(), std::string_view{"xml/xinclude-missing-href"});
    }
}

// ── v1 schema conformance for XIncludeError subtypes ──────────────
//
// Mirror of the TemplateError schema-conformance tests above for the
// 7 typed xinclude leaves promoted in §wire-W3. Each test constructs
// a leaf with an example message and asserts the to_json() envelope
// passes the shared `assertSchemaConformantBase` + `assertNoUnexpectedKeys`
// curated checks against `schemas/sce-diagnostic.v1.schema.json`.

TEST(XIncludeErrorWire, MissingHrefConformsToV1Schema) {
    const XIncludeMissingHref err;
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/xinclude-missing-href");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_FALSE(j.contains("location"));
}

TEST(XIncludeErrorWire, NotFoundConformsToV1Schema) {
    const XIncludeNotFound err("missing.xml", "/project/missing.xml");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/xinclude-not-found");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(XIncludeErrorWire, ReadErrorConformsToV1Schema) {
    const XIncludeReadError err("frag.xml", "Permission denied");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/xinclude-read-error");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(XIncludeErrorWire, CycleConformsToV1Schema) {
    const XIncludeCycle err("a.xml", "/a.xml -> /b.xml -> /a.xml");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/xinclude-cycle");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(XIncludeErrorWire, TooDeepConformsToV1Schema) {
    const XIncludeTooDeep err(10);
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/xinclude-too-deep");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(XIncludeErrorWire, MalformedConformsToV1Schema) {
    const XIncludeMalformed err("bad.xml", "unexpected end of file");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/xinclude-malformed");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(XIncludeErrorWire, UnsupportedConformsToV1Schema) {
    const XIncludeUnsupported err("frag.xml", "parse=\"text\" (only parse=\"xml\" is supported)", "text");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/xinclude-unsupported");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(XIncludeErrorWire, UnsupportedReportsTheSpellingOnlyWhereTheRowHoldsIt) {
    // `actual` is what the author wrote on the include's row — the mode,
    // not the description of it — matching Rust's `observed`.
    const XIncludeUnsupported spelled("frag.xml", "parse=\"text\" (only parse=\"xml\" is supported)", "text");
    EXPECT_EQ(spelled.to_json().at("actual"), "text");

    // Re-attributed to an outer include, the record names a row the inner
    // token is not on, so it carries none (Rust `remap_nested`).
    try {
        spelled.rethrowAttributedTo("outer.xml");
        FAIL() << "rethrowAttributedTo returned";
    } catch (const XIncludeUnsupported &outer) {
        const auto j = outer.to_json();
        EXPECT_FALSE(j.contains("actual")) << j.dump();
        // The description still names the feature, and it is what the
        // id is derived from.
        EXPECT_EQ(outer.keyFragments(), (std::vector<std::string>{"outer.xml", spelled.keyFragments()[1]}));
    }
}

TEST(XIncludeErrorWire, IdDiffersAcrossSubtypesWithTheSameKeyFragments) {
    // Mixing each subtype's code() into the FNV-1a key keeps the id
    // distinct even when the key fragments coincide — the canonical
    // key prepends `code | stage | file` before them, so flipping the
    // code flips the id. Mirrors the sister
    // `TemplateErrorWire.IdDiffersAcrossSubtypesWithTheSameKeyFragments`.
    const XIncludeCycle a("shared.xml", "shared detail");
    const XIncludeMalformed b("shared.xml", "shared detail");
    EXPECT_NE(a.to_json().at("id").get<std::string>(), b.to_json().at("id").get<std::string>());
}

// ── Canonical-JSON string (§wire-W2 deliverable #3) ────────────────

TEST(TemplateErrorWire, CanonicalJsonStringIsKeyOrderStable) {
    // `to_canonical_json_string()` must produce the same bytes for
    // the same diagnostic across calls — that is the contract any
    // byte-diff consumer relies on. The producer-side
    // `nlohmann::ordered_json` insertion order is irrelevant after
    // canonicalisation; re-running on the same object hits std::map
    // alphabetical order both times.
    //
    // Load-bearing bite: change `dump(-1, ' ', false)` in
    // `Diagnostic.cpp` to `dump(2)` (pretty-print) and this test
    // stays green for the equality assertion BUT the no-whitespace
    // assertion below reds with a leading space at every key.
    const TemplateCycle err("a.sce-template.xml", "/a.sce-template.xml -> /b.sce-template.xml -> /a.sce-template.xml");

    const std::string a = err.to_canonical_json_string();
    const std::string b = err.to_canonical_json_string();
    EXPECT_EQ(a, b);

    // Required v1 fields are present in the canonical string.
    EXPECT_NE(a.find("\"v\":1"), std::string::npos) << a;
    EXPECT_NE(a.find("\"code\":\"xml/template-cycle\""), std::string::npos) << a;
    EXPECT_NE(a.find("\"stage\":\"xml\""), std::string::npos) << a;

    // No-whitespace contract: dump(-1, ' ', false) emits compact
    // form. A pretty-print regression introduces literal '\n' or
    // indent spacing.
    EXPECT_EQ(a.find('\n'), std::string::npos) << a;
    EXPECT_EQ(a.find("\": "), std::string::npos) << "found ': ' (with space) — canonical dump must be "
                                                    "compact: "
                                                 << a;
}

TEST(TemplateErrorWire, CanonicalJsonStringHasAlphabeticalKeyOrder) {
    // Producer-side `to_json()` emits keys in insertion order
    // (v, id, code, stage, message, location). Canonicalisation
    // re-parses through std::map so the byte stream lands keys
    // alphabetically — `code`, `id`, `message`, `stage`, `v` for
    // the location-less subtypes. Pin the alphabetisation by
    // checking that `code` precedes `v` in the canonical string
    // (it would not in the producer's insertion order).
    const TemplateMissingAttribute err;
    const std::string canonical = err.to_canonical_json_string();

    const auto code_pos = canonical.find("\"code\":");
    const auto v_pos = canonical.find("\"v\":");
    ASSERT_NE(code_pos, std::string::npos) << canonical;
    ASSERT_NE(v_pos, std::string::npos) << canonical;
    EXPECT_LT(code_pos, v_pos) << "canonical string did not alphabetise keys: " << canonical;
}

// ── Batch NDJSON formatter (§wire-W2 deliverable #2) ───────────────

TEST(TemplateErrorWire, BatchFormatterEmitsOneRecordPerDiagnosticAsNdjson) {
    // Three subtypes share a vector. `emit_json_diagnostics` writes
    // one JSON record per line, '\n'-delimited, no array wrapper.
    // The reader parses each line with `nlohmann::json::parse` and
    // confirms required v1 fields.
    //
    // Load-bearing bite: change the trailing '\n' to ',' in
    // `DiagnosticBatchFormatter.cpp` and the per-line parse below
    // reds with `nlohmann::json::parse_error` on line 2 (the comma
    // glues two records into a single malformed line).
    std::vector<std::unique_ptr<Diagnostic>> diags;
    diags.push_back(
        std::make_unique<TemplateCycle>("a.sce-template.xml", "/a.sce-template.xml -> /a.sce-template.xml"));
    diags.push_back(std::make_unique<TemplateMalformed>("bad.sce-template.xml", "root element must be <sce:template>"));
    diags.push_back(std::make_unique<TemplateMissingAttribute>());

    std::ostringstream oss;
    emit_json_diagnostics(diags, oss);

    const std::string ndjson = oss.str();
    ASSERT_FALSE(ndjson.empty());
    EXPECT_EQ(ndjson.back(), '\n') << "NDJSON must end on the trailing record's newline: " << ndjson;

    // Split on '\n'; with a trailing '\n' there are 3 record lines
    // plus one empty trailing fragment after the last delimiter.
    std::vector<std::string> lines;
    std::string current;
    for (char c : ndjson) {
        if (c == '\n') {
            lines.push_back(std::move(current));
            current.clear();
        } else {
            current += c;
        }
    }
    if (!current.empty()) {
        lines.push_back(std::move(current));
    }

    ASSERT_EQ(lines.size(), 3u) << ndjson;

    static const std::array<std::string_view, 3> kExpectedCodes = {
        "xml/template-cycle",
        "xml/template-malformed",
        "xml/template-missing-attribute",
    };

    for (std::size_t i = 0; i < lines.size(); ++i) {
        const std::string &line = lines[i];
        nlohmann::json parsed;
        ASSERT_NO_THROW(parsed = nlohmann::json::parse(line)) << "line " << i << " failed to parse: " << line;
        conformance::assertSchemaConformantBase(parsed, kExpectedCodes[i]);
        conformance::assertNoUnexpectedKeys(parsed);
    }
}

TEST(TemplateErrorWire, BatchFormatterSkipsNullEntries) {
    // Defensive: a hand-assembled vector with a null entry must
    // not corrupt the line-based reader. The skip is documented
    // in `DiagnosticBatchFormatter.cpp`.
    std::vector<std::unique_ptr<Diagnostic>> diags;
    diags.push_back(std::make_unique<TemplateCycle>("a.sce-template.xml", "cycle"));
    diags.push_back(nullptr);
    diags.push_back(std::make_unique<TemplateMalformed>("bad.sce-template.xml", "malformed"));

    std::ostringstream oss;
    emit_json_diagnostics(diags, oss);

    const std::string ndjson = oss.str();
    std::size_t newlines = 0;
    for (char c : ndjson) {
        if (c == '\n') {
            ++newlines;
        }
    }
    EXPECT_EQ(newlines, 2u) << "null entry must be skipped, not emitted as empty line: " << ndjson;
}

TEST(TemplateErrorWire, BatchFormatterEmptyVectorWritesNothing) {
    std::vector<std::unique_ptr<Diagnostic>> diags;
    std::ostringstream oss;
    emit_json_diagnostics(diags, oss);
    EXPECT_TRUE(oss.str().empty());
}

// ── SCXMLParser boundary flatten (§wire-W1 audit #1 / W2) ──────────

TEST(SCXMLParserBoundary, ParseContentSurfacesTypedTemplateDiagnostic) {
    // `<sce:use/>` without the required `template` attribute fires
    // `TemplateMissingAttribute` from `TemplateExpander` at the call
    // site (no file resolution). The boundary flatten in
    // `SCXMLParser::parseContent` adds a typed catch arm AHEAD of
    // the existing `std::exception&` fallback that records the
    // diagnostic via `Diagnostic::clone()` so `getDiagnostics()`
    // returns the typed object alongside the legacy string vector
    // (Q4-B coexistence).
    //
    // Standing-consumer load-bearing-ness: removing the
    // `recordDiagnostic(tpl.clone())` line in the typed catch arm
    // reds this test with `getDiagnostics().size() == 0` because
    // the flatten happens via `addError` only.
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       xmlns:sce=\"http://sce.dev/ext\""
                                         "       version=\"1.0\""
                                         "       initial=\"s1\""
                                         "       name=\"boundary_test\">"
                                         "  <state id=\"s1\">"
                                         "    <sce:use/>"
                                         "  </state>"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);

    EXPECT_EQ(model, nullptr);

    // Q4-B: legacy string-vector surface remains populated.
    EXPECT_TRUE(parser.hasErrors());
    EXPECT_FALSE(parser.getErrorMessages().empty());

    // §wire-W1 audit #1 closure: typed surface populated.
    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u) << "expected exactly one typed diagnostic";
    ASSERT_NE(diags[0], nullptr);
    EXPECT_EQ(diags[0]->code(), std::string_view{"xml/template-missing-attribute"});

    // Round-trip through `to_json()` to confirm the cloned object
    // preserved its dynamic type (a sliced base copy would dispatch
    // to a different override or fail to compile against pure-virt).
    const auto j = diags[0]->to_json();
    EXPECT_EQ(j.at("code").get<std::string>(), "xml/template-missing-attribute");
    EXPECT_EQ(j.at("stage").get<std::string>(), "xml");
}

TEST(SCXMLParserBoundary, EndToEndParseGetDiagnosticsEmitNdjson) {
    // Full pipeline:
    //   parseContent (broken `<sce:use/>`)
    //     → SCXMLParser::getDiagnostics() (typed surface)
    //     → emit_json_diagnostics (batch NDJSON)
    //     → nlohmann::json::parse per line
    //     → assert code matches `xml/template-missing-attribute`.
    //
    // Q4-B coexistence: legacy `getErrorMessages()` is also
    // populated. §wire-W2 deliverable plus §W1 audit #1 closure
    // composed in one fixture.
    //
    // Load-bearing bite: drop the `<sce:use/>` line from the
    // fixture (pasted as `<state id=\"s1\"/>`) and the
    // `getDiagnostics().size() == 1` assertion below reds with
    // "expected at least one diagnostic, got 0".
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       xmlns:sce=\"http://sce.dev/ext\""
                                         "       version=\"1.0\""
                                         "       initial=\"s1\""
                                         "       name=\"e2e_test\">"
                                         "  <state id=\"s1\">"
                                         "    <sce:use/>"
                                         "  </state>"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);
    ASSERT_EQ(model, nullptr);

    // Q4-B: legacy string-vector surface is populated.
    EXPECT_TRUE(parser.hasErrors());
    EXPECT_FALSE(parser.getErrorMessages().empty());

    // Typed surface via the boundary flatten.
    const auto &diags = parser.getDiagnostics();
    ASSERT_GE(diags.size(), 1u) << "expected at least one typed diagnostic from SCXMLParser";

    // Run the typed vector through the batch formatter.
    std::ostringstream oss;
    emit_json_diagnostics(diags, oss);
    const std::string ndjson = oss.str();
    ASSERT_FALSE(ndjson.empty());

    // Parse the first line as a v1 schema record. With one
    // diagnostic emitted, `lines[0]` is the only record.
    const auto firstNewline = ndjson.find('\n');
    ASSERT_NE(firstNewline, std::string::npos) << "NDJSON output is missing line delimiter: " << ndjson;
    const std::string firstLine = ndjson.substr(0, firstNewline);

    nlohmann::json parsed;
    ASSERT_NO_THROW(parsed = nlohmann::json::parse(firstLine)) << firstLine;

    conformance::assertSchemaConformantBase(parsed, "xml/template-missing-attribute");
    conformance::assertNoUnexpectedKeys(parsed);
}

TEST(SCXMLParserBoundary, ParseContentSurfacesTypedXIncludeDiagnostic) {
    // Mirrors the TemplateError sister test above for the W3-5
    // boundary surfacing. `<xi:include/>` without `href` fires
    // `XIncludeMissingHref` from `expandStringX`; the typed
    // exception is re-thrown by `PugiXMLDocument::processXInclude`
    // and caught by `SCXMLParser::parseContent`'s typed catch arm
    // ahead of the existing `std::exception&` fallback.
    //
    // Standing-consumer load-bearing-ness: removing the
    // `recordDiagnostic(xie.clone())` call in the typed catch arm
    // reds this test with `getDiagnostics().size() == 0` because
    // the legacy `addError` only populates the string surface.
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       xmlns:xi=\"http://www.w3.org/2001/XInclude\""
                                         "       version=\"1.0\""
                                         "       initial=\"s1\""
                                         "       name=\"xinc_missing_href_test\">"
                                         "  <state id=\"s1\">"
                                         "    <xi:include/>"
                                         "  </state>"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);

    EXPECT_EQ(model, nullptr);

    // Q4-B: legacy string-vector surface remains populated.
    EXPECT_TRUE(parser.hasErrors());
    EXPECT_FALSE(parser.getErrorMessages().empty());

    // §wire-W3: typed surface populated with the leaf's wire code.
    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u) << "expected exactly one typed diagnostic";
    ASSERT_NE(diags[0], nullptr);
    EXPECT_EQ(diags[0]->code(), std::string_view{"xml/xinclude-missing-href"});

    // Round-trip through to_json() to confirm the cloned object
    // preserved its dynamic type — a sliced base copy would dispatch
    // to a different code() override or fail to compile against the
    // pure-virtual.
    const auto j = diags[0]->to_json();
    EXPECT_EQ(j.at("code").get<std::string>(), "xml/xinclude-missing-href");
    EXPECT_EQ(j.at("stage").get<std::string>(), "xml");
}

TEST(SCXMLParserBoundary, GetDiagnosticsEmptyOnSuccessfulParse) {
    // Successful parse leaves `diagnostics_` empty — the typed
    // surface is opt-in and must not accumulate noise on the
    // happy path. Sanity-checks `initParsing()` clears the vector
    // between successive parses on the same parser instance.
    constexpr const char *kValidScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                        "       version=\"1.0\""
                                        "       initial=\"s1\""
                                        "       name=\"valid_test\">"
                                        "  <state id=\"s1\"/>"
                                        "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kValidScxml);
    EXPECT_NE(model, nullptr);
    EXPECT_TRUE(parser.getDiagnostics().empty());
}

TEST(TemplateErrorWire, IdDiffersAcrossSubtypesWithSameMessage) {
    // Mixing each subtype's code() into the FNV-1a key keeps the id
    // distinct even when the key fragments coincide — the canonical
    // key prepends `code | stage | file` before them, so flipping the
    // code flips the id.
    const TemplateCycle a("shared.scxml", "shared detail");
    const TemplateMalformed b("shared.scxml", "shared detail");
    EXPECT_NE(a.to_json().at("id").get<std::string>(), b.to_json().at("id").get<std::string>());
}

// ── v1 schema conformance for ParseError subtypes (W4 α-strict) ──
//
// Mirror of the TemplateError + XIncludeError schema-conformance
// tests above for the 5 typed parser-entry leaves promoted in RFC
// §W4. Each test constructs a leaf with an example message and
// asserts the to_json() envelope passes the shared
// `assertSchemaConformantBase` + `assertNoUnexpectedKeys` curated
// checks against `schemas/sce-diagnostic.v1.schema.json`.
//
// Three of the five leaves (ParseXmlFailed, ParseException,
// ParseNoRootElement) reuse the existing `xml/parse` wire code
// because the Rust error model has no distinct producer for those
// scenarios — see `ParseError.h` per-leaf comments and §wire-W4 D2.
// Schema conformance still applies per-leaf (each `to_json()` must
// pass) even when the wire code is shared.

TEST(ParseErrorWire, FileNotFoundConformsToV1Schema) {
    const ParseFileNotFound err("File not found: /nonexistent/path.scxml");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/file-not-found");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_FALSE(j.contains("location"));
}

TEST(ParseErrorWire, ParseXmlFailedConformsToV1Schema) {
    const ParseXmlFailed err("Parse error: unexpected end tag </scxml> at offset 42");
    const auto j = err.to_json();
    // Reuses xml/parse (no Rust producer for a distinct parser-entry
    // code; pugi err detail is embedded in the message text).
    conformance::assertSchemaConformantBase(j, "xml/parse");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(ParseErrorWire, ParseExceptionConformsToV1Schema) {
    const ParseException err("Exception while parsing file: out of memory");
    const auto j = err.to_json();
    // Reuses xml/parse (Rust has no exception model — Result-based).
    conformance::assertSchemaConformantBase(j, "xml/parse");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(ParseErrorWire, NoRootElementConformsToV1Schema) {
    const ParseNoRootElement err;
    const auto j = err.to_json();
    // Reuses xml/parse (roxmltree rejects root-less input at parse
    // time, so no Rust producer for this specific scenario).
    conformance::assertSchemaConformantBase(j, "xml/parse");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(ParseErrorWire, WrongRootElementConformsToV1Schema) {
    const ParseWrongRootElement err("Root element is not 'scxml', found: html");
    const auto j = err.to_json();
    conformance::assertSchemaConformantBase(j, "xml/wrong-root-element");
    conformance::assertNoUnexpectedKeys(j);
}

TEST(ParseErrorWire, IdDiffersAcrossSubtypesWithTheSameKeyFragments) {
    // Mixing each subtype's code() into the FNV-1a key keeps the id
    // distinct even when the key fragments coincide. Tested across
    // leaves with DIFFERENT wire codes (file-not-found vs
    // wrong-root-element) — the three leaves that share `xml/parse`
    // (ParseXmlFailed / ParseException / ParseNoRootElement) declare
    // no key fragments at all, so within one document they collide by
    // design: a document has one parse failure.
    const std::string shared = "shared";
    const ParseFileNotFound a(shared);
    const ParseWrongRootElement b(shared);
    EXPECT_NE(a.to_json().at("id").get<std::string>(), b.to_json().at("id").get<std::string>());
}

// ── SCXMLParser boundary surfacing for parser-entry leaves ────────

TEST(SCXMLParserBoundary, ParseFileSurfacesTypedFileNotFoundDiagnostic) {
    // `parseFile` against a non-existent path fires
    // `PugiXMLParser::parseFile`'s `ParseFileNotFound` typed throw
    // (D1-C); SCXMLParser's `catch (const ParseError &pe)` arm
    // surfaces it on `getDiagnostics()` while populating the legacy
    // string vector for Q4-B coexistence.
    //
    // Standing-consumer load-bearing-ness: removing the
    // `recordDiagnostic(pe.clone())` line in the typed catch arm
    // reds this test with `getDiagnostics().size() == 0` (the
    // legacy `addError` only populates the string surface).
    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseFile("/this/path/should/not/exist/foo.scxml");

    EXPECT_EQ(model, nullptr);

    // Q4-B: legacy string-vector surface populated.
    EXPECT_TRUE(parser.hasErrors());
    EXPECT_FALSE(parser.getErrorMessages().empty());

    // §wire-W4 D1-C: typed surface populated with the leaf's wire code.
    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u) << "expected exactly one typed diagnostic";
    ASSERT_NE(diags[0], nullptr);
    EXPECT_EQ(diags[0]->code(), std::string_view{"xml/file-not-found"});

    // Round-trip through to_json() to confirm the cloned object
    // preserved its dynamic type — a sliced base copy would dispatch
    // to a different code() override or fail to compile against the
    // pure-virtual.
    const auto j = diags[0]->to_json();
    EXPECT_EQ(j.at("code").get<std::string>(), "xml/file-not-found");
    EXPECT_EQ(j.at("stage").get<std::string>(), "xml");
}

TEST(SCXMLParserBoundary, ParseContentSurfacesTypedWrongRootElementDiagnostic) {
    // `parseContent` against a document whose root tag is not
    // `<scxml>` reaches `parseAbstractDocument`'s root-tag check,
    // which throws `ParseWrongRootElement` (D1-C). SCXMLParser's
    // typed catch arm surfaces it on `getDiagnostics()`.
    //
    // Standing-consumer load-bearing-ness: removing the root-tag
    // check in `parseAbstractDocument` would silently produce an
    // empty model rather than a typed diagnostic — exactly the
    // failure mode the W4 typed surface exists to catch
    // (`feedback_silently_broken_hooks.md`).
    constexpr const char *kWrongRootScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                            "<not-scxml/>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kWrongRootScxml);

    EXPECT_EQ(model, nullptr);

    EXPECT_TRUE(parser.hasErrors());
    EXPECT_FALSE(parser.getErrorMessages().empty());

    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u);
    ASSERT_NE(diags[0], nullptr);
    EXPECT_EQ(diags[0]->code(), std::string_view{"xml/wrong-root-element"});

    const auto j = diags[0]->to_json();
    EXPECT_EQ(j.at("code").get<std::string>(), "xml/wrong-root-element");
}

// ── Consumer-fragility tests (load-bearing — §wire-W4 D8) ──────────
//
// These two tests codify what the typed surface UNLOCKS: behavior
// that string-parsing cannot deliver robustly. Without them, W4 is
// `feedback_built_but_unconsumed.md` — surface exists but no caller
// distinguishes it from string parsing. The dispatch lambda in
// `TypedCodeDistinguishesFailureClassWhereStringParsingIsFragile`
// IS the consumer; the surface IS what makes it possible.

TEST(ParseErrorConsumer, TypedCodeDistinguishesFailureClassWhereStringParsingIsFragile) {
    // Two distinct parse failures — file-not-found (path retry
    // strategy) vs wrong-root-element (syntax suggestion strategy).
    // A real consumer (LSP / CI report / build tool / consumer) needs
    // to dispatch on the failure CLASS, not on the message text.
    // This test proves typed code() makes that dispatch reliable;
    // the parallel string-parsing path would have to
    // startsWith("File not found:") and would silently break if a
    // future PR edited the message text.
    SCE::SCXMLParser p1(std::make_shared<SCE::NodeFactory>());
    p1.parseFile("/nonexistent/path.scxml");

    SCE::SCXMLParser p2(std::make_shared<SCE::NodeFactory>());
    constexpr const char *kWrongRoot = "<?xml version=\"1.0\"?><not-scxml/>";
    p2.parseContent(kWrongRoot);

    ASSERT_EQ(p1.getDiagnostics().size(), 1u);
    ASSERT_EQ(p2.getDiagnostics().size(), 1u);

    // THE consumer pattern — typed dispatch:
    auto retry_strategy = [](const Diagnostic &d) -> std::string {
        if (d.code() == std::string_view{"xml/file-not-found"}) {
            return "PATH_RETRY";
        }
        if (d.code() == std::string_view{"xml/wrong-root-element"}) {
            return "SYNTAX_FIX";
        }
        return "GENERIC";
    };
    EXPECT_EQ(retry_strategy(*p1.getDiagnostics()[0]), "PATH_RETRY");
    EXPECT_EQ(retry_strategy(*p2.getDiagnostics()[0]), "SYNTAX_FIX");
}

TEST(ParseErrorConsumer, TypedCodeStableAcrossDivergentMessages) {
    // Codifies that `code()` IS the wire-stable handle: two instances
    // of one leaf whose payloads render different messages still
    // dispatch to the same branch, while a consumer keyed on the
    // rendered text follows only the instance it was written against.
    //
    // The older form of this test built the divergence by handing the
    // two instances different message strings. That is no longer
    // constructible — a leaf renders its own message from the Rust
    // variant's fields, which is what stops the message and the id's
    // key fragments from drifting apart — so the divergence comes from
    // the payload instead. The invariant under test is unchanged.
    const ParseFileNotFound today("/tmp/foo.scxml");
    const ParseFileNotFound unreadable("/srv/build/bar.scxml", "Permission denied");

    EXPECT_EQ(today.code(), unreadable.code()) << "wire code() must be invariant across payloads";
    EXPECT_EQ(today.code(), std::string_view{"xml/file-not-found"});

    // Messages diverge.
    EXPECT_NE(std::string(today.what()), std::string(unreadable.what()));

    // Typed dispatch works on both.
    auto typed_dispatch = [](const ParseError &e) { return e.code() == std::string_view{"xml/file-not-found"}; };
    EXPECT_TRUE(typed_dispatch(today));
    EXPECT_TRUE(typed_dispatch(unreadable));

    // For comparison: a fragile alternative that reads the rendered
    // message. It is coupled to whatever the payload happened to put
    // there, so it follows one instance and silently drops the other.
    auto fragile_string_dispatch = [](const std::exception &e) {
        const std::string m = e.what();
        return m.find("/tmp/foo.scxml") != std::string::npos;
    };
    EXPECT_TRUE(fragile_string_dispatch(today));
    EXPECT_FALSE(fragile_string_dispatch(unreadable)) << "string dispatch silently breaks when the payload changes; "
                                                         "typed code() does not. THIS is what the W4 surface unlocks.";
}

// ── §wire-W5: SCXML semantic-validation typed family ───────────────
//
// Wire-code conformance and ID-stability tests mirror the W4
// `ParseErrorWire` block. Stage assertion is inlined ("validation"
// instead of "xml") because the shared `assertSchemaConformantBase`
// helper hardcodes stage="xml" for the W3/W4 parser-entry family.
//
// Three of the four subtypes REUSE existing `validation/*` wire
// codes per the W4 D4 fold precedent (concept identity); only
// `SemanticTopLevelScriptUnloaded` introduces a NEW wire code with
// a `spec` field anchor (W3C SCXML §5.8). Each leaf test exercises
// both the schema envelope and the leaf-specific payload extras
// (`actual`, `fix.candidates`, `spec`) where they apply.

namespace semantic_conformance {

// W5 variant of the schema-conformance helper. `stage` is fixed to
// "validation" because all four SemanticError leaves share that
// stage (§wire-W5 D2).
void assertSemanticBase(const nlohmann::ordered_json &j, std::string_view expectedCode) {
    // Delegates rather than restating. This used to be a hand-written
    // list of five `contains` checks, and it did not name `generator`
    // — so `SemanticTopLevelScriptUnloaded`, whose `to_json()` rebuilt
    // the envelope key by key, emitted a record the shared schema
    // rejects and this suite called it conformant. The envelope is one
    // fact about the schema; reading it in one place is what makes the
    // claim answerable by the file it is about.
    conformance::assertSchemaConformantBase(j, expectedCode, "validation");
}

}  // namespace semantic_conformance

TEST(SemanticErrorWire, InitialStateUnknownConformsToV1Schema) {
    // Folded onto `validation/invalid-reference` per §wire-W5 D2 — the
    // same wire code forge `ValidationError::InvalidReference` emits.
    // Test pins the fold: a consumer dispatching on
    // `validation/invalid-reference` MUST see this leaf's payload
    // identical to the forge counterpart's payload shape.
    const SemanticInitialStateUnknown err(/*state_id=*/"nope", SemanticInitialStateUnknown::Scope::DocumentRoot,
                                          /*parent_id=*/"",
                                          /*available=*/{"s1", "s2"});
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/invalid-reference");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("actual").get<std::string>(), "nope");
    ASSERT_TRUE(j.contains("fix"));
    EXPECT_EQ(j.at("fix").at("kind").get<std::string>(), "replace_one_of");
    const auto candidates = j.at("fix").at("candidates");
    ASSERT_TRUE(candidates.is_array());
    EXPECT_EQ(candidates.size(), 2u);
    EXPECT_EQ(candidates[0].get<std::string>(), "s1");
    EXPECT_EQ(candidates[1].get<std::string>(), "s2");
}

TEST(SemanticErrorWire, InitialStateUnknownEmptyAvailableSuppressesFix) {
    // When the model has zero declared states, the candidate list is
    // empty and `fix` MUST be omitted (no point suggesting a
    // `replace_one_of` with no choices). Mirrors Rust
    // `scxml_semantic_fields` behaviour: `if available.is_empty()
    // { None } else { Some(Fix::ReplaceOneOf {...}) }`.
    const SemanticInitialStateUnknown err(/*state_id=*/"nope", SemanticInitialStateUnknown::Scope::DocumentRoot,
                                          /*parent_id=*/"",
                                          /*available=*/{});
    const auto j = err.to_json();
    EXPECT_FALSE(j.contains("fix"));
    EXPECT_EQ(j.at("actual").get<std::string>(), "nope");
}

TEST(SemanticErrorWire, TransitionTargetUnknownConformsToV1Schema) {
    const SemanticTransitionTargetUnknown err(/*state=*/"active",
                                              /*target=*/"ghost",
                                              /*available=*/{"idle", "active"});
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/invalid-reference");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("actual").get<std::string>(), "ghost");
    ASSERT_TRUE(j.contains("fix"));
    EXPECT_EQ(j.at("fix").at("candidates").size(), 2u);
}

TEST(SemanticErrorWire, IllegalStateSpecificationConformsToV1Schema) {
    // `validation/attribute-rule-violated` carries the rule in `expected`,
    // the value in `actual`, and no `fix`: which state to drop is the
    // author's decision, and the Rust arm offers none either.
    using Leaf = SemanticIllegalStateSpecification;
    const Leaf err(/*owner=*/"s1", Leaf::Position::TransitionTarget, /*value=*/"a b", Leaf::Breach::NotParallel,
                   /*first=*/"a", /*second=*/"b", /*meet=*/std::string("c"));
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/attribute-rule-violated");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("actual").get<std::string>(), "a b");
    ASSERT_TRUE(j.contains("expected"));
    EXPECT_EQ(j.at("expected").at(0).get<std::string>(), std::string(Leaf::rule()));
    EXPECT_FALSE(j.contains("fix")) << j.dump();
    EXPECT_NE(j.at("message").get<std::string>().find("meet at 'c'"), std::string::npos) << j.dump();
}

TEST(SemanticErrorWire, HistoryDefaultMissingConformsToV1Schema) {
    // The one leaf no conformance test reached. Nothing pointed at the
    // hole: the curated code lists in this file asserted their own
    // length and nothing else, so a wire code with no test looked
    // exactly like a wire code with one. `EveryDeclaredWireCodeIsExercised`
    // is what makes that answerable now.
    //
    // `validation/missing-element` carries `actual` and deliberately no
    // `fix` — SCE_ERROR_CONTRACT §3.1 has no add-child-element variant,
    // so the legal defaults travel in `message`. A `fix` appearing here
    // would put the two producers at odds on one wire code.
    const SemanticHistoryDefaultMissing err(/*history_id=*/"h",
                                            /*parent_id=*/"s1",
                                            /*available=*/{"s1", "s2"});
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/missing-element");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("actual").get<std::string>(), "h");
    EXPECT_FALSE(j.contains("fix")) << "the Rust producer emits no fix for this code: " << j.dump();
}

TEST(SemanticErrorWire, WrongPipelineConformsToV1Schema) {
    // The document declares a kind this engine does not run.
    // `SCE_ERROR_CONTRACT.md` §4.1 routes on that attribute, and until
    // this leaf existed the C++ parser did not read it — it ran forge
    // documents as statecharts while `sce-codegen` rejected them.
    //
    // `actual` carries the declared kind, which is the field the author
    // has to change. No `fix`: §3.1 has no variant for "generate this
    // document with a different tool", and inventing one here would put
    // the two producers at odds on a shared wire code.
    const SemanticWrongPipeline err(/*kind=*/"lookup");
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/wrong-pipeline");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("actual").get<std::string>(), "lookup");
    EXPECT_FALSE(j.contains("fix")) << "the Rust producer emits no fix for this code: " << j.dump();
}

TEST(SemanticErrorWire, UnsupportedDatamodelConformsToV1Schema) {
    // The Interpreter refuses `datamodel="sce-static"`, which generated
    // code runs. Same wire code as the Rust arm that refuses `xpath` and any
    // invented token: `actual` is what the document wrote, the values this
    // engine runs ride `fix.candidates` alone (`expected` stays empty), and
    // the code carries its `spec` anchor after `stage`.
    const SemanticUnsupportedDatamodel err(/*declared=*/"sce-static", /*supported=*/{"null", "ecmascript"},
                                           /*reason=*/"generated code runs it");
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "scxml/unsupported-datamodel");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("spec").get<std::string>(), "W3C SCXML §3.2");
    EXPECT_EQ(j.at("actual").get<std::string>(), "sce-static");
    EXPECT_FALSE(j.contains("expected")) << "the vocabulary rides `fix` alone: " << j.dump();
    ASSERT_TRUE(j.contains("fix")) << j.dump();
    EXPECT_EQ(j.at("fix").at("kind").get<std::string>(), "replace_one_of");
    const auto &candidates = j.at("fix").at("candidates");
    ASSERT_EQ(candidates.size(), 2u);
    EXPECT_EQ(candidates[0].get<std::string>(), "null");
    EXPECT_EQ(candidates[1].get<std::string>(), "ecmascript");
    EXPECT_NE(j.at("message").get<std::string>().find("sce-static"), std::string::npos)
        << "the message names the value it refuses: " << j.dump();
}

// The content-model leaf, one record per breach, against the golden records
// the Rust producer pins for the same payloads
// (`sce-build/src/forge/diagnostic.rs`, the `forge/scxml-child-*` and
// `forge/scxml-root-holds-no-state` goldens): the same message, the same
// `id` from the same key fragments, the same `actual` and `fix`. None of
// the three carries a location, as none of the goldens does.
namespace content_model_golden {

using Breach = SemanticOutsideContentModel::Breach;

const std::vector<std::string> kStateTakes{"onentry",  "onexit", "transition", "initial",   "state",
                                           "parallel", "final",  "history",    "datamodel", "invoke"};

}  // namespace content_model_golden

TEST(SemanticErrorWire, OutsideContentModelUnknownChildConformsToV1Schema) {
    // A child whose name SCXML does not define: `actual` is the tag as
    // written, and the nearest child the parent takes is the one repair.
    using namespace content_model_golden;
    const SemanticOutsideContentModel err(/*parent=*/"state", /*child=*/std::string{"trnsition"}, Breach::Unknown,
                                          /*named=*/{"transition"}, kStateTakes, /*row=*/4u);
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/unexpected-child-element");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("id").get<std::string>(), "fnv1a:477c47294128d2d3") << j.dump();
    EXPECT_EQ(j.at("message").get<std::string>(),
              "<trnsition> is not an element of SCXML, and <state> takes no child of that name (it takes onentry, "
              "onexit, transition, initial, state, parallel, final, history, datamodel, invoke); did you mean "
              "<transition>");
    EXPECT_EQ(j.at("actual").get<std::string>(), "trnsition");
    ASSERT_TRUE(j.contains("fix")) << j.dump();
    EXPECT_EQ(j.at("fix").at("kind").get<std::string>(), "replace_one_of");
    EXPECT_EQ(j.at("fix").at("candidates"), nlohmann::ordered_json::array({"transition"}));
    EXPECT_FALSE(j.contains("expected")) << j.dump();
}

TEST(SemanticErrorWire, OutsideContentModelAbsentChildConformsToV1Schema) {
    // A child the element takes exactly one of, and lacks: nothing is
    // written, so no `actual`, and what to write is the author's, so no fix.
    using namespace content_model_golden;
    const SemanticOutsideContentModel err(/*parent=*/"initial", /*child=*/std::nullopt, Breach::Absent,
                                          /*named=*/{"transition"}, /*takes=*/{"transition"}, /*row=*/3u);
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/missing-element");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("id").get<std::string>(), "fnv1a:9eb208a393b687be") << j.dump();
    EXPECT_EQ(j.at("message").get<std::string>(), "<initial> holds no <transition>, and it takes exactly one");
    EXPECT_FALSE(j.contains("actual")) << j.dump();
    EXPECT_FALSE(j.contains("fix")) << j.dump();
    EXPECT_FALSE(j.contains("expected")) << j.dump();
}

TEST(SemanticErrorWire, OutsideContentModelRootWithNoStateConformsToV1Schema) {
    // A statechart's root that holds none of its states.
    using namespace content_model_golden;
    const SemanticOutsideContentModel err(/*parent=*/"scxml", /*child=*/std::nullopt, Breach::NoneOf,
                                          /*named=*/{"state", "parallel", "final"},
                                          /*takes=*/{"state", "parallel", "final", "datamodel", "script"},
                                          /*row=*/1u);
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/empty-collection");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("id").get<std::string>(), "fnv1a:8f564f3d8780d43f") << j.dump();
    EXPECT_EQ(j.at("message").get<std::string>(),
              "<scxml> holds no <state>, <parallel> or <final>, and a statechart's <scxml> holds at least one of them");
    EXPECT_FALSE(j.contains("actual")) << j.dump();
    EXPECT_FALSE(j.contains("fix")) << j.dump();
}

TEST(SemanticErrorWire, OutsideContentModelSpellsWhatItNamesWithTheTagsPrefix) {
    // A document that writes the namespace with a prefix is named as it is
    // written: the child it lacks takes the prefix of the tag the record
    // stands at, in the message and in the key the id is made from.
    using namespace content_model_golden;
    const SemanticOutsideContentModel prefixed("s:initial", std::nullopt, Breach::Absent, {"transition"},
                                               {"transition"}, 3u);
    const SemanticOutsideContentModel bare("initial", std::nullopt, Breach::Absent, {"transition"}, {"transition"}, 3u);
    EXPECT_EQ(std::string{prefixed.what()}, "<s:initial> holds no <s:transition>, and it takes exactly one");
    EXPECT_EQ(prefixed.keyFragments(), (std::vector<std::string>{"s:initial", "s:transition", "3"}));
    EXPECT_NE(prefixed.to_json().at("id"), bare.to_json().at("id"));
}

TEST(SemanticErrorWire, MissingAttributeConformsToV1Schema) {
    // An `<assign>` with no `location` (W3C SCXML 5.4.1). The Rust arm of
    // `validation/missing-attribute` carries the repair as `add_attribute`
    // on the element that lacks it, and no `actual`; the C++ leaf mirrors it.
    const SemanticMissingAttribute err(/*element=*/"<assign>", /*attr=*/"location");
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/missing-attribute");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("message").get<std::string>(), "<assign> must have an 'location' attribute");
    ASSERT_TRUE(j.contains("fix")) << j.dump();
    EXPECT_EQ(j.at("fix").at("kind").get<std::string>(), "add_attribute");
    EXPECT_EQ(j.at("fix").at("element").get<std::string>(), "<assign>");
    EXPECT_EQ(j.at("fix").at("attr").get<std::string>(), "location");
    EXPECT_FALSE(j.contains("actual"));
}

TEST(SemanticErrorWire, IncompatibleAttributesConformsToV1Schema) {
    // An `<assign>` carrying `expr` beside children (W3C SCXML 5.4.1). The
    // Rust arm of `validation/incompatible-attributes` proposes no repair —
    // which of the two to drop is the author's call — and carries no `actual`.
    const SemanticIncompatibleAttributes err(/*element=*/"<assign>", /*detail=*/"'expr' must not occur here");
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/incompatible-attributes");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("message").get<std::string>(), "<assign>: 'expr' must not occur here");
    EXPECT_FALSE(j.contains("fix"));
    EXPECT_FALSE(j.contains("actual"));
}

TEST(SemanticErrorWire, ExactlyOneAttributeConformsToV1Schema) {
    // A `<param>` carrying both `expr` and `location` (W3C SCXML 5.7). The
    // Rust arm of `validation/exactly-one-attribute` puts the alternatives on
    // `expected`, the attribute written beyond the first on `actual`, and
    // proposes no repair — which one the author meant is not its to say.
    const SemanticExactlyOneAttribute err(/*element=*/"<param>", /*alternatives=*/{"expr", "location"},
                                          /*extra=*/std::optional<std::string>{"location"});
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/exactly-one-attribute");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("message").get<std::string>(),
              "<param>: takes exactly one of expr, location, and 'location' is one too many");
    ASSERT_TRUE(j.contains("expected")) << j.dump();
    EXPECT_EQ(j.at("expected"), nlohmann::ordered_json::array({"expr", "location"}));
    ASSERT_TRUE(j.contains("actual")) << j.dump();
    EXPECT_EQ(j.at("actual").get<std::string>(), "location");
    EXPECT_FALSE(j.contains("fix"));
}

TEST(SemanticErrorWire, ExactlyOneAttributeWithNoneWrittenOmitsActual) {
    // The same code for a `<param>` carrying neither: nothing is written,
    // so nothing rides `actual`, and the message says so.
    const SemanticExactlyOneAttribute err(/*element=*/"<param>", /*alternatives=*/{"expr", "location"},
                                          /*extra=*/std::nullopt);
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/exactly-one-attribute");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("message").get<std::string>(), "<param>: takes exactly one of expr, location, and carries none");
    EXPECT_FALSE(j.contains("actual"));
    EXPECT_FALSE(j.contains("fix"));
}

TEST(SemanticErrorWire, InvalidAttributeConformsToV1Schema) {
    // An `<sce:action effect>` that is neither word (docs/adr/0038). The Rust
    // arm of `validation/invalid-attribute` puts the value written on `actual`
    // and the closed set on `fix` alone, never on `expected` too.
    const SemanticInvalidAttribute err(/*element=*/"<sce:action>", /*attr=*/"effect", /*value=*/"must",
                                       /*allowed=*/{"duty", "notice"});
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/invalid-attribute");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("message").get<std::string>(), "<sce:action>: unknown effect value 'must' (expected: duty, notice)");
    EXPECT_EQ(j.at("actual").get<std::string>(), "must");
    EXPECT_FALSE(j.contains("expected")) << "the candidates ride `fix` alone: " << j.dump();
    ASSERT_TRUE(j.contains("fix")) << j.dump();
    EXPECT_EQ(j.at("fix").at("kind").get<std::string>(), "replace_one_of");
    EXPECT_EQ(j.at("fix").at("candidates"), nlohmann::ordered_json::array({"duty", "notice"}));
}

TEST(SemanticErrorWire, NativeActionSignatureConflictConformsToV1Schema) {
    // One action name that is a duty at one call site and a notice at another
    // (docs/adr/0038). The Rust arm carries the name on `actual` and no fix.
    const SemanticNativeActionSignatureConflict err(/*name=*/"f", /*detail=*/"effect 'notice' here disagrees");
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/native-action-signature-conflict");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("message").get<std::string>(), "<sce:action name=\"f\">: effect 'notice' here disagrees");
    EXPECT_EQ(j.at("actual").get<std::string>(), "f");
    EXPECT_FALSE(j.contains("fix"));
    EXPECT_FALSE(j.contains("expected"));
}

TEST(SemanticErrorWire, NativeActionReleaseConformsToV1Schema) {
    // A `released-by` that cannot be honoured (docs/adr/0038). The Rust arm
    // carries the release the document spells on `actual`, and no fix: the
    // repair is the author's.
    const SemanticNativeActionRelease err(/*name=*/"start_x", /*releasedBy=*/"stop_x", /*detail=*/"names no thing");
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "validation/native-action-release");
    conformance::assertNoUnexpectedKeys(j);
    EXPECT_EQ(j.at("message").get<std::string>(),
              "<sce:action name=\"start_x\" released-by=\"stop_x\">: names no thing");
    EXPECT_EQ(j.at("actual").get<std::string>(), "stop_x");
    EXPECT_FALSE(j.contains("fix"));
    EXPECT_FALSE(j.contains("expected"));
}

TEST(SemanticErrorWire, TopLevelScriptUnloadedConformsToV1Schema) {
    // The 1 NEW wire code §wire-W5 D2 introduces. Carries `spec` field
    // ("W3C SCXML §5.8") because the code has a spec_anchor on the
    // Rust side; key ordering is (v, id, code, stage, spec, message,
    // location?, actual?) per the schema's canonical order.
    const SemanticTopLevelScriptUnloaded err(/*index=*/std::optional<std::size_t>{2},
                                             /*src=*/std::optional<std::string>{"init.js"});
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "scxml/top-level-script-unloaded");
    conformance::assertNoUnexpectedKeys(j);
    ASSERT_TRUE(j.contains("spec"));
    EXPECT_EQ(j.at("spec").get<std::string>(), "W3C SCXML §5.8");
    ASSERT_TRUE(j.contains("actual"));
    EXPECT_EQ(j.at("actual").get<std::string>(), "init.js");
}

TEST(SemanticErrorWire, TopLevelScriptUnloadedAnalyzerPathOmitsActual) {
    // Analyzer-path producer (Rust `analyzer::can_generate_static`)
    // emits with both `index` and `src` as None — wire output omits
    // `actual` but keeps `spec` and the wire `code`. Pins payload
    // asymmetry symmetric across producers (§wire-W5 anti-pattern #5:
    // "NEW wire code count > NEW Rust producer count" — both sides
    // emit the same code; payload detail varies).
    const SemanticTopLevelScriptUnloaded err(/*index=*/std::nullopt,
                                             /*src=*/std::nullopt);
    const auto j = err.to_json();
    semantic_conformance::assertSemanticBase(j, "scxml/top-level-script-unloaded");
    EXPECT_FALSE(j.contains("actual"));
    EXPECT_TRUE(j.contains("spec"));
}

TEST(SemanticErrorWire, IdDistinguishesScopeOnInitialStateUnknown) {
    // Two `SemanticInitialStateUnknown` instances with the SAME
    // unresolved id but DIFFERENT scope (root vs compound) must yield
    // distinct content-hash ids — otherwise a document with the bug
    // at both the root and a compound state would look like one
    // failure to consumers. The scope rides the id as its own key
    // fragment (`scxml-root` vs `scxml-compound:<parent>`), which is
    // what the Rust arm feeds the hash — the distinction no longer
    // depends on the two scopes happening to render different prose.
    const SemanticInitialStateUnknown root("X", SemanticInitialStateUnknown::Scope::DocumentRoot, "", {});
    const SemanticInitialStateUnknown compound("X", SemanticInitialStateUnknown::Scope::CompoundState, "parent", {});
    EXPECT_NE(root.to_json().at("id").get<std::string>(), compound.to_json().at("id").get<std::string>())
        << "root vs compound scope must yield distinct ids";
}

TEST(SemanticErrorWire, IdDiffersAcrossDifferentWireCodes) {
    // Cross-leaf id distinctness when wire codes differ — same as the
    // `ParseErrorWire::IdDiffersAcrossSubtypesWithSameMessage` W4
    // precedent. Leaves that share `validation/invalid-reference`
    // (InitialStateUnknown vs TransitionTargetUnknown) intentionally
    // collide on id when message+payload match — the documented
    // α-strict tradeoff for the fold.
    const SemanticInitialStateUnknown a("x", SemanticInitialStateUnknown::Scope::DocumentRoot, "", {});
    const SemanticOutsideContentModel b("scxml", std::nullopt, SemanticOutsideContentModel::Breach::NoneOf,
                                        {"state", "parallel", "final"}, {"state"}, 1u);
    EXPECT_NE(a.to_json().at("id").get<std::string>(), b.to_json().at("id").get<std::string>())
        << "different wire codes must yield distinct ids";
}

// ── Test-as-consumer fragility tests (§wire-W5 D6) ─────────────────
//
// Mirror W4's `ParseErrorConsumer.TypedCodeDistinguishesFailureClass*`
// tests: a hypothetical consumer dispatching on `code()` MUST be able
// to distinguish W5's failure class from any other semantic class
// using only the wire code. For the 3 fold-reused codes, the test
// also pins that the fold honest at the consumer level — a consumer
// branching on `validation/invalid-reference` receives both forge
// ValidationError::InvalidReference AND SCXML
// SemanticInitialStateUnknown / SemanticTransitionTargetUnknown
// uniformly.

TEST(SemanticErrorConsumer, TypedCodeDistinguishesFailureClassInitialStateUnknown) {
    const SemanticInitialStateUnknown err("nope", SemanticInitialStateUnknown::Scope::DocumentRoot, "", {"s1"});
    auto dispatch = [](const SemanticError &e) { return e.code() == std::string_view{"validation/invalid-reference"}; };
    EXPECT_TRUE(dispatch(err));

    // Round-trip via the SemanticError base reference confirms the
    // dynamic type's `code()` survives polymorphic erasure (a sliced
    // base copy would dispatch to the pure-virtual override).
    const SemanticError &base = err;
    EXPECT_EQ(base.code(), std::string_view{"validation/invalid-reference"});
}

TEST(SemanticErrorConsumer, TypedCodeDistinguishesFailureClassTransitionTargetUnknown) {
    const SemanticTransitionTargetUnknown err("a", "b", {"a", "c"});
    auto dispatch = [](const SemanticError &e) { return e.code() == std::string_view{"validation/invalid-reference"}; };
    EXPECT_TRUE(dispatch(err));
}

TEST(SemanticErrorConsumer, TypedCodeDistinguishesFailureClassHistoryDefaultMissing) {
    const SemanticHistoryDefaultMissing err("h", "p", {"a", "b"});
    auto dispatch = [](const SemanticError &e) { return e.code() == std::string_view{"validation/missing-element"}; };
    EXPECT_TRUE(dispatch(err));

    // §scxml-3.10.2 restricts the default configuration to the
    // containing state's descendants, so the payload carries that set
    // rather than every declared id.
    EXPECT_EQ(err.available(), (std::vector<std::string>{"a", "b"}));
    EXPECT_EQ(err.parent_id(), "p");

    // `validation/missing-element` carries `actual` and no `fix` —
    // SCE_ERROR_CONTRACT §3.1 has no add-child-element variant, and the
    // Rust producer makes the same choice. A `fix` on one side only
    // would make the two producers disagree on a shared wire code.
    const auto json = err.to_json();
    EXPECT_EQ(json.at("actual"), "h");
    EXPECT_FALSE(json.contains("fix"));
}

TEST(SemanticErrorConsumer, TypedCodeDistinguishesFailureClassOutsideContentModel) {
    // One leaf, three codes: the code is the breach's, so a consumer
    // dispatching on it tells a misplaced child from a lacking element and
    // from an empty root without reading the leaf's type.
    using Breach = SemanticOutsideContentModel::Breach;
    const SemanticOutsideContentModel written("scxml", std::string{"transition"}, Breach::NotTaken,
                                              {"state", "parallel", "initial", "history"}, {"state"}, 2u);
    const SemanticOutsideContentModel absent("history", std::nullopt, Breach::Absent, {"transition"}, {"transition"},
                                             2u);
    const SemanticOutsideContentModel empty("scxml", std::nullopt, Breach::NoneOf, {"state", "parallel", "final"},
                                            {"state"}, 1u);
    const SemanticError &base = written;
    EXPECT_EQ(base.code(), std::string_view{"validation/unexpected-child-element"});
    EXPECT_EQ(absent.code(), std::string_view{"validation/missing-element"});
    EXPECT_EQ(empty.code(), std::string_view{"validation/empty-collection"});
    EXPECT_EQ(std::string{written.what()},
              "<transition> is not a child of <scxml> in SCXML (<scxml> takes state); SCXML writes <transition> "
              "under <state>, <parallel>, <initial> or <history>");
}

TEST(SemanticErrorConsumer, TypedCodeDistinguishesFailureClassTopLevelScriptUnloaded) {
    const SemanticTopLevelScriptUnloaded err(std::nullopt, std::nullopt);
    auto dispatch = [](const SemanticError &e) {
        return e.code() == std::string_view{"scxml/top-level-script-unloaded"};
    };
    EXPECT_TRUE(dispatch(err));
}

TEST(SemanticErrorConsumer, FoldHonestAtConsumerLevel) {
    // A consumer branching on `validation/invalid-reference` MUST
    // receive both the forge surface (where ValidationError emits
    // the same code) AND the SCXML surface uniformly. This pins the
    // W4 D4 fold success criterion at the consumer level, applied
    // symmetrically to W5: same wire code = same consumer branch =
    // same repair logic, regardless of producing document type.
    //
    // For W5 the test focuses on the SCXML half: both
    // SemanticInitialStateUnknown and SemanticTransitionTargetUnknown
    // emit `validation/invalid-reference` — a single consumer branch
    // handles both. (The forge half is pinned by Rust's
    // `fold_invariant_holds_for_invalid_reference` test in
    // `sce-build/src/scxml_semantic.rs`.)
    const SemanticInitialStateUnknown a("id", SemanticInitialStateUnknown::Scope::DocumentRoot, "", {});
    const SemanticTransitionTargetUnknown b("s", "t", {});
    EXPECT_EQ(a.code(), b.code()) << "fold reuses `validation/invalid-reference` for both leaves";
    EXPECT_EQ(a.code(), std::string_view{"validation/invalid-reference"});
}

TEST(SemanticErrorConsumer, TypedCodeStableAcrossDivergentMessages) {
    // Mirrors W4's `ParseErrorConsumer.TypedCodeStableUnderMessageTextEdit`.
    // Two instances of one leaf whose payloads render different
    // messages must still share `code()` — a consumer dispatching on
    // the wire code does not break when the human-readable wording
    // varies.
    //
    // The message is no longer something a throw site can vary
    // independently (it is rendered from the payload), so divergence
    // is produced the only way that remains: different payloads.
    const SemanticInitialStateUnknown root("X", SemanticInitialStateUnknown::Scope::DocumentRoot, "", {});
    const SemanticInitialStateUnknown compound("X", SemanticInitialStateUnknown::Scope::CompoundState, "parent", {});
    EXPECT_EQ(root.code(), compound.code());
    EXPECT_NE(std::string(root.what()), std::string(compound.what()));
}

// ── SCXMLParser boundary surfacing for SemanticError leaves (W5) ──
//
// Mirror of W4's `SCXMLParserBoundary.ParseFileSurfacesTypedFileNotFoundDiagnostic`
// pattern: feed a doc that trips each W5 throw site; verify
// (a) `parseContent` returns nullptr,
// (b) Q4-B legacy `getErrorMessages()` is populated,
// (c) typed `getDiagnostics()` carries the expected wire `code()`.
//
// Standing-consumer load-bearing-ness: the catch-arm pair
// (`addError` + `recordDiagnostic`) added in `SCXMLParser.cpp`'s
// `catch (const SCE::parsing::SemanticError &se)` is the sole site
// that bridges the typed throw to both surfaces. Removing
// `recordDiagnostic(se.clone())` reds the
// `getDiagnostics().size() == 1u` assertion below; removing
// `addError(se.what())` reds Q4-B coexistence.

TEST(SCXMLParserBoundary, ParseContentSurfacesTypedInitialStateUnknownDiagnostic) {
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       version=\"1.0\""
                                         "       initial=\"nope\""
                                         "       name=\"boundary_w5_initial\">"
                                         "  <state id=\"s1\"/>"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);

    EXPECT_EQ(model, nullptr);
    EXPECT_TRUE(parser.hasErrors());
    EXPECT_FALSE(parser.getErrorMessages().empty());

    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u);
    ASSERT_NE(diags[0], nullptr);
    EXPECT_EQ(diags[0]->code(), std::string_view{"validation/invalid-reference"});

    const auto j = diags[0]->to_json();
    EXPECT_EQ(j.at("code").get<std::string>(), "validation/invalid-reference");
    EXPECT_EQ(j.at("stage").get<std::string>(), "validation");
    EXPECT_EQ(j.at("actual").get<std::string>(), "nope");
}

TEST(SCXMLParserBoundary, ParseContentSurfacesTypedTransitionTargetUnknownDiagnostic) {
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       version=\"1.0\""
                                         "       initial=\"s1\""
                                         "       name=\"boundary_w5_target\">"
                                         "  <state id=\"s1\">"
                                         "    <transition event=\"go\" target=\"ghost\"/>"
                                         "  </state>"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);

    EXPECT_EQ(model, nullptr);
    EXPECT_TRUE(parser.hasErrors());

    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u);
    EXPECT_EQ(diags[0]->code(), std::string_view{"validation/invalid-reference"});
    EXPECT_EQ(diags[0]->to_json().at("actual").get<std::string>(), "ghost");
}

TEST(SCXMLParserBoundary, ParseContentSurfacesTypedCompoundInitialUnknownDiagnostic) {
    // §wire-W5 D2 fold: compound-state initial uses the SAME wire code
    // (`validation/invalid-reference`) as document-root initial. The
    // typed leaf carries `Scope::CompoundState` for in-process typed
    // dispatch consumers; wire consumers see one branch.
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       version=\"1.0\""
                                         "       initial=\"outer\""
                                         "       name=\"boundary_w5_compound\">"
                                         "  <state id=\"outer\" initial=\"missing\">"
                                         "    <state id=\"inner\"/>"
                                         "  </state>"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);

    EXPECT_EQ(model, nullptr);
    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u);
    EXPECT_EQ(diags[0]->code(), std::string_view{"validation/invalid-reference"});
    EXPECT_EQ(diags[0]->to_json().at("actual").get<std::string>(), "missing");

    // In-process typed dispatch — confirm scope is CompoundState.
    const auto *typed = dynamic_cast<const SemanticInitialStateUnknown *>(diags[0].get());
    ASSERT_NE(typed, nullptr) << "diagnostic must preserve dynamic type";
    EXPECT_EQ(typed->scope(), SemanticInitialStateUnknown::Scope::CompoundState);
    EXPECT_EQ(typed->parentId(), "outer");
}

TEST(SCXMLParserBoundary, ParseContentSurfacesTheEmptyRootAsAContentModelBreach) {
    // Doc with no top-level state/parallel/final children: the root's
    // content model requires at least one, and the content model refuses
    // it at the <scxml> tag before any of the document is read.
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       version=\"1.0\""
                                         "       name=\"boundary_w5_no_states\">"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);

    EXPECT_EQ(model, nullptr);
    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u);
    EXPECT_EQ(diags[0]->code(), std::string_view{"validation/empty-collection"});
    const auto *typed = dynamic_cast<const SemanticOutsideContentModel *>(diags[0].get());
    ASSERT_NE(typed, nullptr) << "diagnostic must preserve dynamic type";
    EXPECT_EQ(typed->breach(), SemanticOutsideContentModel::Breach::NoneOf);
    ASSERT_TRUE(diags[0]->location().has_value());
    // The <scxml> tag's name begins at the 40th character of the one line,
    // after the 38 of the declaration and the `<`.
    EXPECT_EQ(diags[0]->location()->line, std::optional<std::uint32_t>{1u});
    EXPECT_EQ(diags[0]->location()->col, std::optional<std::uint32_t>{40u});
}

TEST(SCXMLParserBoundary, ParseContentSurfacesTypedTopLevelScriptUnloadedDiagnostic) {
    // Top-level `<script src="..."/>` referencing a non-existent file
    // — `FileLoadingHelper::loadExternalScript` fails, `ActionParser`
    // returns nullptr, `parseScxmlNode` throws
    // `SemanticTopLevelScriptUnloaded`. This is the C++-side trigger
    // for the 1 NEW wire code §wire-W5 introduces.
    //
    // The file-load failure case. The other two shapes §5.8 rejects
    // are pinned by `TopLevelScriptMustSpecifyExactlyOneOfSrcOrBody`
    // below; this note used to say the C++ side did not enforce them
    // and that the rule was "Rust-only", which was true and stayed
    // true for as long as the sentence sat here unchallenged.
    constexpr const char *kBrokenScxml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                         "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\""
                                         "       version=\"1.0\""
                                         "       initial=\"s1\""
                                         "       datamodel=\"ecmascript\""
                                         "       name=\"boundary_w5_script\">"
                                         "  <script src=\"/this/path/should/not/exist/missing.js\"/>"
                                         "  <state id=\"s1\"/>"
                                         "</scxml>";

    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    auto model = parser.parseContent(kBrokenScxml);

    EXPECT_EQ(model, nullptr);
    const auto &diags = parser.getDiagnostics();
    ASSERT_EQ(diags.size(), 1u);
    EXPECT_EQ(diags[0]->code(), std::string_view{"scxml/top-level-script-unloaded"});

    const auto j = diags[0]->to_json();
    EXPECT_EQ(j.at("spec").get<std::string>(), "W3C SCXML §5.8");
    EXPECT_EQ(j.at("stage").get<std::string>(), "validation");

    // In-process typed dispatch — confirm payload preserved through
    // catch-arm `clone()`. Index is 1-based per W3C SCXML §5.8
    // ordinal.
    const auto *typed = dynamic_cast<const SemanticTopLevelScriptUnloaded *>(diags[0].get());
    ASSERT_NE(typed, nullptr) << "diagnostic must preserve dynamic type";
    ASSERT_TRUE(typed->index().has_value());
    EXPECT_EQ(*typed->index(), 1u);
    ASSERT_TRUE(typed->src().has_value());
    EXPECT_EQ(*typed->src(), "/this/path/should/not/exist/missing.js");
}

// W3C SCXML §5.8: "A conformant SCXML document MUST specify either the
// 'src' attribute or child content, but not both."
//
// Both halves reject the document, and neither was enforced here. The
// leaf `SemanticTopLevelScriptUnloaded` has documented case (a) —
// "empty content AND empty `src`" — since it landed, and the note in
// the test above recorded the omission as a fact about the C++ side
// rather than as something to fix. Meanwhile the Rust producer
// rejected both shapes, so the two engines disagreed on whether a
// document was acceptable at all — a wider disagreement than the id
// mismatch the cross-producer harness was built for, and one that
// harness cannot see: Rust reports this rejection in its stdout
// manifest (`rejected`), not as a diagnostic.
TEST(SCXMLParserBoundary, TopLevelScriptMustSpecifyExactlyOneOfSrcOrBody) {
    auto parse = [](const char *doc) {
        SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
        auto model = parser.parseContent(doc);
        struct Outcome {
            bool accepted;
            std::string code;
        };
        return Outcome{model != nullptr, parser.getDiagnostics().empty()
                                             ? std::string{}
                                             : std::string{parser.getDiagnostics().front()->code()}};
    };
    constexpr const char *kHead = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"
                                  "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\""
                                  "       initial=\"s1\" name=\"w5_script_cardinality\">";
    constexpr const char *kTail = "  <state id=\"s1\"/></scxml>";

    // Neither: an empty `<script/>` names no script at all.
    const auto neither = parse((std::string{kHead} + "<script/>" + kTail).c_str());
    EXPECT_FALSE(neither.accepted);
    EXPECT_EQ(neither.code, "scxml/top-level-script-unloaded");

    // Both: `src` and a body, where a reader has to guess which wins.
    //
    // `parseContent` has no base directory, so the `src` never resolves
    // and the load-failure path would reject this document on its own —
    // a first draft of this case named a nonexistent file and passed
    // with the cardinality check disabled, proving nothing. The
    // assertion below is on the payload instead: the load-failure path
    // reports the src it failed to read, the cardinality path reports
    // the element that declares two sources at once.
    const auto both = parse((std::string{kHead} + "<script src=\"a.js\">var x = 1;</script>" + kTail).c_str());
    EXPECT_FALSE(both.accepted);
    EXPECT_EQ(both.code, "scxml/top-level-script-unloaded");

    // Exactly one: the conformant shape stays accepted, so the rule
    // rejects the two documents the spec names and not a third.
    const auto body = parse((std::string{kHead} + "<script>var x = 1;</script>" + kTail).c_str());
    EXPECT_TRUE(body.accepted);
    EXPECT_TRUE(body.code.empty());
}

// ── generator stamp resolution ──────────────────────────────────────

// A build made in this project must report the digest of its sources, not
// `unavailable`.
//
// `unavailable` is a legal schema value and the honest answer for a build
// of these sources outside their CMake project, so every schema-shaped
// assertion in this file accepts it. That acceptance is exactly what makes
// the value unable to police itself: when the stamp's definition was first
// attached to `sce_base` — which does not compile `Diagnostic.cpp` — it
// was simply missing here, `beginDiagnosticRecord` took its fallback
// branch, and all 65 tests passed while every record on the wire claimed
// an unidentifiable producer.
//
// This test is the one place that knows something the schema cannot: this
// suite is built by the project that generates the digest header for
// `Diagnostic.cpp`, so `unavailable` means the header stopped reaching it
// rather than that there was nothing to digest. A commit is refused too:
// the stamp names the sources, and a commit compiled into the library made
// every commit a new library.
TEST(DiagnosticWire, GeneratorStampIsTheSourceDigestOfThisBuild) {
    const TemplateNotFound err("probe.sce-template.xml", "/project/probe.sce-template.xml");
    const auto j = err.to_json();
    ASSERT_TRUE(j.contains("generator")) << j.dump();
    const auto generator = j.at("generator").get<std::string>();
    EXPECT_NE(generator, "unavailable") << "this suite is built by the project that writes the digest header, so "
                                           "`unavailable` means SceRuntimeSourceDigest.h is not reaching "
                                           "src/parsing/Diagnostic.cpp — see the digest block of sce/CMakeLists.txt";
    EXPECT_TRUE(std::regex_match(generator, std::regex{R"(^[0-9a-f]{64}$)"}))
        << "generator '" << generator << "' is not a SHA-256 in lowercase hex";
}

// ── Declared-vs-exercised wire code coverage ───────────────────────
//
// Which wire codes exist is a fact about `sce/include/parsing/*Error.h`.
// Which ones this suite exercises is a fact about this file. Both were
// restated here as curated `std::array` lists, and the tests over them
// asserted only their own length and their own uniqueness — so a leaf
// that gained a wire code without gaining a test was indistinguishable
// from one that had both. `validation/missing-element` sat untested that
// way, behind a test named `EveryCuratedCodeIsExercised`.
//
// Deriving both sides makes the claim answerable by the files it is
// about, and reverses the actor the way the schema derivation one level
// up did: a new `code()` override is now red until a test reaches it,
// which is the order the contract wants.

namespace coverage {

// The three scanning primitives live in `SourceScan.h`: the
// cross-producer suite derives its declared-leaf set from the same
// headers, and a second copy of `stripComments` would be a second
// place for one rule to drift — the rule that keeps a code named in
// prose from counting as a code under test.
using SCE::TestSupport::matchAll;
using SCE::TestSupport::readFile;
using SCE::TestSupport::stripComments;

// Every wire code a `Diagnostic` leaf returns from `code()`.
//
// `minCodes` is the measured floor, for the reason the schema reader
// states one: a scanner that stopped matching would return the empty set
// and make the comparison below vacuously true.
std::set<std::string> declaredWireCodes(std::size_t minCodes) {
    // Custom delimiter: the pattern contains `)"`, which would close a
    // bare raw string early.
    static const std::regex kCodeReturn{R"rx(return\s*"([a-z0-9]+/[a-z0-9-]+)"\s*;)rx"};
    std::set<std::string> codes;
    std::size_t headers = 0;
    for (const auto &entry : std::filesystem::directory_iterator{SCE_PARSING_HEADER_DIR}) {
        const auto name = entry.path().filename().string();
        if (name.size() < 7 || name.compare(name.size() - 7, 7, "Error.h") != 0) {
            continue;
        }
        ++headers;
        const auto body = stripComments(readFile(entry.path().string()));
        const auto found = matchAll(body, kCodeReturn);
        codes.insert(found.begin(), found.end());
    }
    EXPECT_GE(headers, 3u) << "found only " << headers << " *Error.h header(s) under " << SCE_PARSING_HEADER_DIR
                           << " — the directory scan is broken, not the headers";
    EXPECT_GE(codes.size(), minCodes) << "derived only " << codes.size() << " wire code(s) from the headers";
    return codes;
}

// Every wire code this suite puts through a conformance assertion.
//
// Keyed on the assertion rather than on the literal: a code appearing in
// a string somewhere is not a code whose emitted record was checked.
std::set<std::string> exercisedWireCodes(std::size_t minCodes) {
    static const std::regex kAssertion{R"rx(assert\w*Base\(\s*\w+\s*,\s*"([a-z0-9]+/[a-z0-9-]+)")rx"};
    const auto body = stripComments(readFile(SCE_DIAGNOSTIC_TEST_SOURCE));
    const auto codes = matchAll(body, kAssertion);
    EXPECT_GE(codes.size(), minCodes) << "found only " << codes.size() << " conformance assertion(s) in "
                                      << SCE_DIAGNOSTIC_TEST_SOURCE;
    return codes;
}

}  // namespace coverage

TEST(DiagnosticWire, EveryDeclaredWireCodeIsExercised) {
    // Floors are the counts measured when this landed: 22 declared, 22
    // exercised. They move up with the surface, never down — a drop
    // means a scanner stopped seeing the tree.
    const auto declared = coverage::declaredWireCodes(22);
    const auto exercised = coverage::exercisedWireCodes(22);

    std::vector<std::string> untested;
    std::set_difference(declared.begin(), declared.end(), exercised.begin(), exercised.end(),
                        std::back_inserter(untested));
    EXPECT_TRUE(untested.empty()) << "wire code(s) a `code()` override returns but no conformance assertion in "
                                     "this suite reaches: "
                                  << ::testing::PrintToString(untested)
                                  << "\nAdd a TEST that builds the leaf, calls to_json(), and passes the code to "
                                     "assertSchemaConformantBase / assertSemanticBase.";

    std::vector<std::string> phantom;
    std::set_difference(exercised.begin(), exercised.end(), declared.begin(), declared.end(),
                        std::back_inserter(phantom));
    EXPECT_TRUE(phantom.empty()) << "this suite asserts conformance for code(s) no leaf declares: "
                                 << ::testing::PrintToString(phantom)
                                 << "\nEither the code was renamed in the header and not here, or the test "
                                    "outlived its leaf.";
}

}  // namespace
}  // namespace SCE::parsing
