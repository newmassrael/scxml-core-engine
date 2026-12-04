// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#include "parsing/ScxmlContentModel.h"

#include "parsing/IXMLElement.h"
#include "parsing/ParsingCommon.h"

// The table as the build embedded it: `SCXML_CONTENT_MODEL_JSON`, the text of
// sce/src/parsing/scxml_content_model.json (sce/CMakeLists.txt).
#include "scxml_content_model_json.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <string>
#include <utility>

// The minimums the table states are the Recommendation's: the one
// <transition> of an <initial> (§scxml-3.6.2) and of a <history>
// (§scxml-3.10.2), "Occurs once", at least one of them as well as at most
// one; and at least one <state>, <parallel> or <final> child of a
// statechart's <scxml> (§scxml-3.2.2).

namespace SCE::parsing {

namespace {

using Breach = SemanticOutsideContentModel::Breach;

ScxmlContentModel::Occurs occursFrom(const std::string &word) {
    if (word == "any") {
        return ScxmlContentModel::Occurs::Any;
    }
    if (word == "at-most-one") {
        return ScxmlContentModel::Occurs::AtMostOne;
    }
    if (word == "once") {
        return ScxmlContentModel::Occurs::Once;
    }
    throw std::runtime_error("scxml_content_model.json: \"" + word + "\" is not a number of children");
}

std::vector<std::pair<std::string, std::string>> pairsFrom(const nlohmann::json &entry, const char *key) {
    std::vector<std::pair<std::string, std::string>> pairs;
    if (!entry.contains(key)) {
        return pairs;
    }
    for (const auto &pair : entry.at(key)) {
        if (!pair.is_array() || pair.size() != 2) {
            throw std::runtime_error(std::string{"scxml_content_model.json: a \""} + key +
                                     "\" entry is not a pair of names");
        }
        pairs.emplace_back(pair.at(0).get<std::string>(), pair.at(1).get<std::string>());
    }
    return pairs;
}

ScxmlContentModel::Element elementFrom(const nlohmann::json &entry) {
    ScxmlContentModel::Element model;
    model.element = entry.at("element").get<std::string>();
    const auto &children = entry.at("children");
    const nlohmann::json *listed = nullptr;
    if (children.is_string() && children.get<std::string>() == "value") {
        model.children = ScxmlContentModel::Children::Value;
    } else if (children.is_object() && children.size() == 1 && children.contains("only")) {
        model.children = ScxmlContentModel::Children::Only;
        listed = &children.at("only");
    } else if (children.is_object() && children.size() == 1 && children.contains("executable-content-and")) {
        model.children = ScxmlContentModel::Children::ExecutableContentAnd;
        listed = &children.at("executable-content-and");
    } else {
        throw std::runtime_error("scxml_content_model.json: <" + model.element + ">'s children are not a model");
    }
    if (listed != nullptr) {
        for (const auto &child : *listed) {
            model.listed.push_back(
                {child.at("name").get<std::string>(), occursFrom(child.at("occurs").get<std::string>())});
        }
    }
    model.exclusive = pairsFrom(entry, "exclusive");
    model.before = pairsFrom(entry, "before");
    if (entry.contains("holds_one_of")) {
        model.holdsOneOf = entry.at("holds_one_of").get<std::vector<std::string>>();
    }
    return model;
}

// The Unicode scalar values of `text`, so a distance counts characters as
// Rust's `chars()` does. A byte that does not begin a well-formed sequence
// counts as one character of its own.
std::u32string codePoints(std::string_view text) {
    std::u32string out;
    std::size_t i = 0;
    while (i < text.size()) {
        const auto lead = static_cast<unsigned char>(text[i]);
        std::size_t length = 1;
        char32_t value = lead;
        if (lead >= 0xF0 && lead <= 0xF4) {
            length = 4;
            value = static_cast<char32_t>(lead & 0x07u);
        } else if (lead >= 0xE0 && lead <= 0xEF) {
            length = 3;
            value = static_cast<char32_t>(lead & 0x0Fu);
        } else if (lead >= 0xC2 && lead <= 0xDF) {
            length = 2;
            value = static_cast<char32_t>(lead & 0x1Fu);
        }
        bool wellFormed = length == 1 || i + length <= text.size();
        for (std::size_t k = 1; wellFormed && k < length; ++k) {
            const auto next = static_cast<unsigned char>(text[i + k]);
            wellFormed = (next & 0xC0u) == 0x80u;
            value = static_cast<char32_t>((value << 6) | (next & 0x3Fu));
        }
        if (!wellFormed) {
            length = 1;
            value = lead;
        }
        out.push_back(value);
        i += length;
    }
    return out;
}

// The Levenshtein distance over characters. Rust `near_miss::edit_distance`.
std::size_t editDistance(std::string_view a, std::string_view b) {
    const auto left = codePoints(a);
    const auto right = codePoints(b);
    std::vector<std::size_t> previous(right.size() + 1);
    std::vector<std::size_t> current(right.size() + 1);
    for (std::size_t j = 0; j <= right.size(); ++j) {
        previous[j] = j;
    }
    for (std::size_t i = 0; i < left.size(); ++i) {
        current[0] = i + 1;
        for (std::size_t j = 0; j < right.size(); ++j) {
            const std::size_t substitution = previous[j] + (left[i] != right[j] ? 1 : 0);
            current[j + 1] = std::min({substitution, previous[j + 1] + 1, current[j] + 1});
        }
        std::swap(previous, current);
    }
    return previous[right.size()];
}

// The names in `pool` close enough to `name` to be what the author meant,
// nearest first, ties broken by spelling, at most three. The budget is one
// edit for a name of up to three characters, two up to seven, three beyond.
// Rust `near_miss::near_misses`, the rule the Rust judge names them by.
std::vector<std::string> nearMisses(const std::string &name, const std::vector<std::string> &pool) {
    constexpr std::size_t kSuggestionLimit = 3;
    const std::size_t length = codePoints(name).size();
    const std::size_t budget = length <= 3 ? 1 : (length <= 7 ? 2 : 3);
    std::vector<std::pair<std::size_t, std::string>> scored;
    for (const auto &candidate : pool) {
        const std::size_t distance = editDistance(name, candidate);
        if (distance <= budget) {
            scored.emplace_back(distance, candidate);
        }
    }
    std::sort(scored.begin(), scored.end());
    scored.erase(
        std::unique(scored.begin(), scored.end(), [](const auto &a, const auto &b) { return a.second == b.second; }),
        scored.end());
    std::vector<std::string> out;
    for (const auto &nearest : scored) {
        if (out.size() == kSuggestionLimit) {
            break;
        }
        out.push_back(nearest.second);
    }
    return out;
}

bool holds(const std::vector<std::string> &names, const std::string &name) {
    return std::find(names.begin(), names.end(), name) != names.end();
}

// The record of `breach` under `parent`, standing at `child`'s tag, or at
// the parent's when the breach is a child it lacks (`child` null).
SemanticOutsideContentModel record(const ScxmlContentModel &table, const ScxmlContentModel::Element &model,
                                   const std::shared_ptr<IXMLElement> &parent,
                                   const std::shared_ptr<IXMLElement> &child, Breach breach,
                                   std::vector<std::string> named, const PositionMap &positions) {
    const auto &at = child ? child : parent;
    std::optional<SourcePos> pos;
    if (const auto offset = at->getSourceOffset()) {
        pos = positions.lookup(*offset);
    }
    SemanticOutsideContentModel out(
        parent->getName(), child ? std::optional<std::string>{child->getName()} : std::nullopt, breach,
        std::move(named), table.takes(model), pos ? std::optional<std::uint32_t>{pos->row} : std::nullopt);
    if (pos) {
        out.setLocation(DiagnosticLocation{pos->file.string(), pos->row, pos->col});
    }
    return out;
}

// How a child named `name` breaks `model`, written after the siblings
// `seen`, with what its record names; empty when the model admits it there.
std::optional<std::pair<Breach, std::vector<std::string>>> breachOf(const ScxmlContentModel &table,
                                                                    const ScxmlContentModel::Element &model,
                                                                    const std::string &name,
                                                                    const std::vector<std::string> &seen) {
    const auto occurs = table.occurs(model, name);
    if (!occurs) {
        auto holders = table.takenBy(name);
        if (table.find(name) != nullptr || !holders.empty()) {
            return std::make_pair(Breach::NotTaken, std::move(holders));
        }
        return std::make_pair(Breach::Unknown, nearMisses(name, table.takes(model)));
    }
    if (*occurs != ScxmlContentModel::Occurs::Any && holds(seen, name)) {
        return std::make_pair(Breach::Repeated, std::vector<std::string>{});
    }
    for (const auto &[a, b] : model.exclusive) {
        if (a == name && holds(seen, b)) {
            return std::make_pair(Breach::Excludes, std::vector<std::string>{b});
        }
        if (b == name && holds(seen, a)) {
            return std::make_pair(Breach::Excludes, std::vector<std::string>{a});
        }
    }
    for (const auto &[earlier, later] : model.before) {
        if (earlier == name && holds(seen, later)) {
            return std::make_pair(Breach::After, std::vector<std::string>{later});
        }
    }
    return std::nullopt;
}

void collect(const ScxmlContentModel &table, const std::shared_ptr<IXMLElement> &node, const PositionMap &positions,
             std::vector<SemanticOutsideContentModel> &out) {
    const auto *model = table.find(ParsingCommon::getLocalName(node));
    // An element the namespace does not define: its parent refuses it, and
    // what it holds means nothing. A value is not structure.
    if (model == nullptr || model->children == ScxmlContentModel::Children::Value) {
        return;
    }
    std::vector<std::shared_ptr<IXMLElement>> children;
    std::vector<std::string> names;
    for (const auto &child : node->getChildren()) {
        if (ParsingCommon::isScxmlNamespace(child)) {
            names.push_back(ParsingCommon::getLocalName(child));
            children.push_back(child);
        }
    }

    // What the element lacks, at its own tag, before what it holds: the
    // records stay in the order their tags are written.
    for (const auto &listed : model->listed) {
        if (listed.occurs == ScxmlContentModel::Occurs::Once && !holds(names, listed.name)) {
            out.push_back(record(table, *model, node, nullptr, Breach::Absent, {listed.name}, positions));
        }
    }
    if (!model->holdsOneOf.empty() && std::none_of(model->holdsOneOf.begin(), model->holdsOneOf.end(),
                                                   [&](const std::string &name) { return holds(names, name); })) {
        out.push_back(record(table, *model, node, nullptr, Breach::NoneOf, model->holdsOneOf, positions));
    }

    std::vector<std::string> seen;
    for (std::size_t i = 0; i < children.size(); ++i) {
        if (auto breach = breachOf(table, *model, names[i], seen)) {
            out.push_back(
                record(table, *model, node, children[i], breach->first, std::move(breach->second), positions));
        }
        seen.push_back(names[i]);
        collect(table, children[i], positions, out);
    }
}

// The one-line message of a list of records. Rust `scxml_content_model::summary`.
std::string summary(const std::vector<SemanticOutsideContentModel> &records) {
    if (records.empty()) {
        return "no SCXML child outside its content model";
    }
    if (records.size() == 1) {
        return records.front().what();
    }
    return std::string{records.front().what()} + " (and " + std::to_string(records.size() - 1) +
           " more SCXML child element(s) outside their content model)";
}

}  // namespace

const ScxmlContentModel &ScxmlContentModel::table() {
    static const ScxmlContentModel model = fromJson(SCXML_CONTENT_MODEL_JSON);
    return model;
}

ScxmlContentModel ScxmlContentModel::fromJson(std::string_view text) {
    nlohmann::json parsed;
    try {
        parsed = nlohmann::json::parse(text);
    } catch (const nlohmann::json::exception &e) {
        throw std::runtime_error(std::string{"scxml_content_model.json is not JSON: "} + e.what());
    }
    ScxmlContentModel table;
    try {
        table.executableContent_ = parsed.at("executable_content").get<std::vector<std::string>>();
        for (const auto &entry : parsed.at("elements")) {
            table.elements_.push_back(elementFrom(entry));
        }
    } catch (const nlohmann::json::exception &e) {
        throw std::runtime_error(std::string{"scxml_content_model.json is not a content model: "} + e.what());
    }
    return table;
}

const ScxmlContentModel::Element *ScxmlContentModel::find(std::string_view element) const {
    const auto found = std::find_if(elements_.begin(), elements_.end(),
                                    [&](const Element &model) { return model.element == element; });
    return found == elements_.end() ? nullptr : &*found;
}

std::optional<ScxmlContentModel::Occurs> ScxmlContentModel::occurs(const Element &model, std::string_view name) const {
    for (const auto &child : model.listed) {
        if (child.name == name) {
            return child.occurs;
        }
    }
    if (model.children == Children::ExecutableContentAnd &&
        std::find(executableContent_.begin(), executableContent_.end(), name) != executableContent_.end()) {
        return Occurs::Any;
    }
    return std::nullopt;
}

std::vector<std::string> ScxmlContentModel::takes(const Element &model) const {
    std::vector<std::string> out;
    if (model.children == Children::ExecutableContentAnd) {
        out = executableContent_;
    }
    for (const auto &child : model.listed) {
        out.push_back(child.name);
    }
    return out;
}

std::vector<std::string> ScxmlContentModel::takenBy(std::string_view name) const {
    std::vector<std::string> out;
    for (const auto &model : elements_) {
        if (occurs(model, name)) {
            out.push_back(model.element);
        }
    }
    return out;
}

// §scxml-3.2: a statechart's <scxml> and every element below it held to the
// children the Recommendation admits for it, each element by the table of its
// own section (scxml_content_model.json); what returns is each breach.
std::vector<SemanticOutsideContentModel> outsideContentModel(const std::shared_ptr<IXMLElement> &root,
                                                             const PositionMap &positions) {
    std::vector<SemanticOutsideContentModel> out;
    if (root && ParsingCommon::isScxmlNamespace(root)) {
        collect(ScxmlContentModel::table(), root, positions, out);
    }
    return out;
}

ContentModelRefusal::ContentModelRefusal(std::vector<SemanticOutsideContentModel> records)
    : std::runtime_error(summary(records)), records_(std::move(records)) {}

void refuseOutsideContentModel(const std::shared_ptr<IXMLElement> &root, const PositionMap &positions) {
    auto records = outsideContentModel(root, positions);
    if (!records.empty()) {
        throw ContentModelRefusal(std::move(records));
    }
}

}  // namespace SCE::parsing
