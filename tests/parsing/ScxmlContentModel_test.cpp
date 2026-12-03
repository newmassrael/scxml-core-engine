// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The Interpreter's parser refuses an SCXML child its parent's content model
// does not admit, and an element that lacks a child its model requires, from
// the one table sce-build judges by. The Rust half is
// sce-build/tests/an_scxml_child_outside_its_content_model_is_refused.rs; the
// two producers' records for the same documents are compared by
// CrossProducerDiagnosticIdTests over the semantic_outside_content_model,
// semantic_initial_without_transition and semantic_no_states fixtures.

#include "factory/NodeFactory.h"
#include "parsing/SCXMLParser.h"
#include "parsing/ScxmlContentModel.h"
#include "parsing/SemanticError.h"

#include <gtest/gtest.h>

#include <cstdint>
#include <fstream>
#include <iterator>
#include <memory>
#include <optional>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>

namespace SCE::parsing {
namespace {

// One record the parser made, as a consumer reads it.
struct Record {
    std::string code;
    std::string message;
    std::optional<std::string> actual;
    std::optional<std::uint32_t> line;
    std::optional<std::uint32_t> col;
};

struct Outcome {
    bool built = false;
    std::vector<Record> records;
    std::vector<std::string> errors;
};

Outcome parse(const std::string &document) {
    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    Outcome out;
    out.built = parser.parseContent(document) != nullptr;
    for (const auto &diag : parser.getDiagnostics()) {
        const auto json = diag->to_json();
        Record record;
        record.code = std::string{diag->code()};
        record.message = json.at("message").get<std::string>();
        if (json.contains("actual")) {
            record.actual = json.at("actual").get<std::string>();
        }
        if (diag->location()) {
            record.line = diag->location()->line;
            record.col = diag->location()->col;
        }
        out.records.push_back(std::move(record));
    }
    out.errors = parser.getErrorMessages();
    return out;
}

constexpr const char *kRootStateTakes = "state, parallel, final, datamodel, script";
constexpr const char *kStateTakes = "onentry, onexit, transition, initial, state, parallel, final, history, datamodel, "
                                    "invoke";

TEST(ScxmlContentModelTable, TheEmbeddedTableIsTheFileSceBuildReads) {
    std::ifstream in{SCE_CONTENT_MODEL_JSON_PATH};
    ASSERT_TRUE(in.is_open()) << "cannot open " << SCE_CONTENT_MODEL_JSON_PATH;
    const std::string text{std::istreambuf_iterator<char>(in), std::istreambuf_iterator<char>()};
    const auto file = ScxmlContentModel::fromJson(text);
    const auto &embedded = ScxmlContentModel::table();

    // The build embeds the file whole: every element, in order, with every
    // child, rule and minimum.
    ASSERT_EQ(embedded.executableContent(), file.executableContent());
    ASSERT_EQ(embedded.elements().size(), file.elements().size());
    for (std::size_t i = 0; i < file.elements().size(); ++i) {
        const auto &a = embedded.elements()[i];
        const auto &b = file.elements()[i];
        EXPECT_EQ(a.element, b.element);
        EXPECT_EQ(a.children, b.children) << b.element;
        ASSERT_EQ(a.listed.size(), b.listed.size()) << b.element;
        for (std::size_t k = 0; k < b.listed.size(); ++k) {
            EXPECT_EQ(a.listed[k].name, b.listed[k].name) << b.element;
            EXPECT_EQ(a.listed[k].occurs, b.listed[k].occurs) << b.element;
        }
        EXPECT_EQ(a.exclusive, b.exclusive) << b.element;
        EXPECT_EQ(a.before, b.before) << b.element;
        EXPECT_EQ(a.holdsOneOf, b.holdsOneOf) << b.element;
    }

    // Floors: the Recommendation's elements and executable content, so a
    // reader that read nothing cannot agree with a file that holds nothing.
    EXPECT_EQ(file.elements().size(), 26u);
    EXPECT_EQ(file.executableContent().size(), 8u);

    // The minimums: one <transition> exactly in an <initial> and a
    // <history>, and at least one state in the root, which no other element
    // states.
    for (const char *element : {"initial", "history"}) {
        const auto *model = embedded.find(element);
        ASSERT_NE(model, nullptr) << element;
        EXPECT_EQ(embedded.occurs(*model, "transition"), ScxmlContentModel::Occurs::Once) << element;
    }
    for (const auto &model : embedded.elements()) {
        if (model.element == "scxml") {
            EXPECT_EQ(model.holdsOneOf, (std::vector<std::string>{"state", "parallel", "final"}));
        } else {
            EXPECT_TRUE(model.holdsOneOf.empty()) << model.element;
        }
    }
}

TEST(ScxmlContentModelTable, ATextThatIsNotATableIsRefused) {
    EXPECT_THROW(ScxmlContentModel::fromJson("not json"), std::runtime_error);
    EXPECT_THROW(ScxmlContentModel::fromJson(R"({"executable_content": [], "elements": [{"element": "x"}]})"),
                 std::runtime_error);
    EXPECT_THROW(
        ScxmlContentModel::fromJson(R"({"executable_content": [], "elements": [{"element": "x", "children": {"only": [)"
                                    R"({"name": "y", "occurs": "twice"}]}}]})"),
        std::runtime_error);
}

TEST(ScxmlContentModelRefusal, ATransitionUnderTheRootIsRefusedWhereItIsWritten) {
    const auto outcome = parse(R"(<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a">
  <transition event="go" target="a"/>
  <state id="a"/>
</scxml>
)");
    EXPECT_FALSE(outcome.built) << "the <transition> was dropped and the document built";
    ASSERT_EQ(outcome.records.size(), 1u);
    const auto &record = outcome.records.front();
    EXPECT_EQ(record.code, "validation/unexpected-child-element");
    EXPECT_EQ(record.actual, std::optional<std::string>{"transition"});
    EXPECT_EQ(record.line, std::optional<std::uint32_t>{3u});
    EXPECT_EQ(record.col, std::optional<std::uint32_t>{4u});
    EXPECT_EQ(record.message, std::string{"<transition> is not a child of <scxml> in SCXML (<scxml> takes "} +
                                  kRootStateTakes +
                                  "); SCXML writes <transition> under <state>, <parallel>, <initial> or <history>");
}

TEST(ScxmlContentModelRefusal, AnInitialWithoutItsTransitionIsRefusedAtItsOwnTag) {
    const auto outcome = parse(R"(<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <state id="p">
    <initial/>
    <state id="c"/>
  </state>
</scxml>
)");
    EXPECT_FALSE(outcome.built);
    ASSERT_EQ(outcome.records.size(), 1u);
    const auto &record = outcome.records.front();
    EXPECT_EQ(record.code, "validation/missing-element");
    EXPECT_FALSE(record.actual.has_value()) << "nothing is written, so nothing is actual";
    EXPECT_EQ(record.line, std::optional<std::uint32_t>{4u});
    EXPECT_EQ(record.col, std::optional<std::uint32_t>{6u});
    EXPECT_EQ(record.message, "<initial> holds no <transition>, and it takes exactly one");
}

TEST(ScxmlContentModelRefusal, AHistoryWithoutItsTransitionIsRefusedAtItsOwnTag) {
    const auto outcome = parse(R"(<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <state id="p">
    <state id="c"/>
    <history id="h"/>
  </state>
</scxml>
)");
    EXPECT_FALSE(outcome.built);
    ASSERT_EQ(outcome.records.size(), 1u);
    EXPECT_EQ(outcome.records.front().code, "validation/missing-element");
    EXPECT_EQ(outcome.records.front().line, std::optional<std::uint32_t>{5u});
    EXPECT_EQ(outcome.records.front().message, "<history> holds no <transition>, and it takes exactly one");
}

TEST(ScxmlContentModelRefusal, AStatechartRootWithNoStateIsRefusedAtItsTag) {
    const auto outcome = parse(R"(<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0">
  <datamodel/>
</scxml>
)");
    EXPECT_FALSE(outcome.built);
    ASSERT_EQ(outcome.records.size(), 1u);
    const auto &record = outcome.records.front();
    EXPECT_EQ(record.code, "validation/empty-collection");
    EXPECT_FALSE(record.actual.has_value());
    EXPECT_EQ(record.line, std::optional<std::uint32_t>{2u});
    EXPECT_EQ(record.col, std::optional<std::uint32_t>{2u});
    EXPECT_EQ(record.message, "<scxml> holds no <state>, <parallel> or <final>, and a statechart's <scxml> holds at "
                              "least one of them");
}

TEST(ScxmlContentModelRefusal, ARootHoldingOnlyAFinalHoldsAState) {
    const auto outcome = parse(R"(<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0">
  <final id="done"/>
</scxml>
)");
    EXPECT_TRUE(outcome.built) << (outcome.records.empty() ? std::string{} : outcome.records.front().message);
    EXPECT_TRUE(outcome.records.empty());
}

TEST(ScxmlContentModelRefusal, EveryBreachIsARecordOfItsOwnInDocumentOrder) {
    // What an element lacks stands at its tag, so it is recorded before
    // what that element holds and after what precedes it. A name SCXML does
    // not define is offered the nearest child the parent takes.
    const auto outcome = parse(R"(<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <state id="p">
    <initial/>
    <trnsition target="c"/>
    <state id="c"/>
  </state>
</scxml>
)");
    EXPECT_FALSE(outcome.built);
    ASSERT_EQ(outcome.records.size(), 2u);
    EXPECT_EQ(outcome.records[0].code, "validation/missing-element");
    EXPECT_EQ(outcome.records[0].line, std::optional<std::uint32_t>{4u});
    EXPECT_EQ(outcome.records[1].code, "validation/unexpected-child-element");
    EXPECT_EQ(outcome.records[1].line, std::optional<std::uint32_t>{5u});
    EXPECT_EQ(outcome.records[1].actual, std::optional<std::string>{"trnsition"});
    EXPECT_EQ(outcome.records[1].message,
              std::string{"<trnsition> is not an element of SCXML, and <state> takes no child of that name (it "
                          "takes "} +
                  kStateTakes + "); did you mean <transition>");
    // The legacy surface carries one line per record too.
    EXPECT_EQ(outcome.errors.size(), 2u);
}

TEST(ScxmlContentModelRefusal, TheCountOrderAndPairRulesAreTheTables) {
    struct Case {
        const char *label;
        const char *body;
        const char *code;
        const char *message;
    };

    const std::vector<Case> cases = {
        {"a second <initial>",
         R"(<state id="p"><initial><transition target="c"/></initial><initial><transition target="c"/></initial>)"
         R"(<state id="c"/></state>)",
         "validation/unexpected-child-element", "<state> takes at most one <initial>, and this <initial> is one more"},
        {"<param> beside <content>",
         R"(<state id="p"><onentry><send event="e"><content>x</content><param name="a" expr="1"/></send>)"
         R"(</onentry></state>)",
         "validation/unexpected-child-element",
         "<send> takes <param> or <content> but not both, and this <param> is written beside a <content>"},
        {"an <elseif> after the <else>",
         R"(<state id="p"><onentry><if cond="true"><else/><elseif cond="false"/></if></onentry></state>)",
         "validation/unexpected-child-element",
         "<elseif> is written after the <else> of its <if>, and every <elseif> comes before the <else>"},
    };
    for (const auto &c : cases) {
        const auto outcome =
            parse(std::string{R"(<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">)"} + c.body +
                  "</scxml>");
        EXPECT_FALSE(outcome.built) << c.label;
        ASSERT_EQ(outcome.records.size(), 1u) << c.label;
        EXPECT_EQ(outcome.records.front().code, c.code) << c.label;
        EXPECT_EQ(outcome.records.front().message, c.message) << c.label;
    }
}

TEST(ScxmlContentModelRefusal, APrefixedDocumentIsNamedAsWritten) {
    const auto outcome = parse(R"(<s:scxml xmlns:s="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <s:state id="p">
    <s:initial/>
    <s:state id="c"/>
  </s:state>
</s:scxml>
)");
    EXPECT_FALSE(outcome.built);
    ASSERT_EQ(outcome.records.size(), 1u);
    EXPECT_EQ(outcome.records.front().message, "<s:initial> holds no <s:transition>, and it takes exactly one");
    EXPECT_EQ(outcome.records.front().col, std::optional<std::uint32_t>{6u});
}

TEST(ScxmlContentModelRefusal, AnElementOfAnotherVocabularyIsNotJudged) {
    // Only the SCXML namespace's elements are SCXML's children: a
    // <x:transition> under the root is another vocabulary's, and the
    // Recommendation leaves it to its own reader.
    const auto outcome = parse(R"(<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:x="urn:example:x" version="1.0">
  <x:transition/>
  <state id="a"/>
</scxml>
)");
    EXPECT_TRUE(outcome.built) << (outcome.records.empty() ? std::string{} : outcome.records.front().message);
    EXPECT_TRUE(outcome.records.empty());
}

TEST(ScxmlContentModelRefusal, AFileIsRefusedAtTheAuthorsFileRowAndColumn) {
    // Through `parseFile`, the entry the Interpreter loads a document by: the
    // record names the file as it was given, and the row and column of the
    // tag in it.
    SCE::SCXMLParser parser(std::make_shared<SCE::NodeFactory>());
    EXPECT_EQ(parser.parseFile(SCE_CONTENT_MODEL_FIXTURE), nullptr);
    const auto &diagnostics = parser.getDiagnostics();
    ASSERT_EQ(diagnostics.size(), 1u);
    EXPECT_EQ(diagnostics.front()->code(), std::string_view{"validation/missing-element"});
    ASSERT_TRUE(diagnostics.front()->location().has_value());
    EXPECT_EQ(diagnostics.front()->location()->file, std::string{SCE_CONTENT_MODEL_FIXTURE});
    EXPECT_EQ(diagnostics.front()->location()->line, std::optional<std::uint32_t>{11u});
    EXPECT_EQ(diagnostics.front()->location()->col, std::optional<std::uint32_t>{6u});
    EXPECT_EQ(diagnostics.front()->keyFragments(), (std::vector<std::string>{"initial", "transition", "11"}));
}

}  // namespace
}  // namespace SCE::parsing
