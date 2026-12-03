// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#include "parsing/SemanticError.h"

#include "parsing/Diagnostic.h"

#include <nlohmann/json.hpp>

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace SCE::parsing {

// Every `validation/*` and `scxml/*` `DiagnosticCode` in this family
// reports the `validation` stage (§wire-W5 D2's `Stage::Validation`
// reuse). The value is declared once on `SemanticError::stage()`
// rather than as a file-local constant, because the base computes the
// id and needs to read it.

nlohmann::ordered_json SemanticError::baseEnvelope() const {
    nlohmann::ordered_json out = beginRecord();
    out["message"] = std::string{what()};
    appendLocation(out);
    return out;
}

namespace {

// Append `actual` and `fix` to a base envelope that is otherwise
// identical to the forge `validation/invalid-reference` payload. Used
// by both `SemanticInitialStateUnknown` and `SemanticTransitionTargetUnknown`
// — they share the same payload shape because the wire code itself
// is shared (W4 D4 fold).
void appendInvalidReferenceFields(nlohmann::ordered_json &out, const std::string &actual,
                                  const std::vector<std::string> &available) {
    out["actual"] = actual;
    if (!available.empty()) {
        nlohmann::ordered_json fix;
        fix["kind"] = "replace_one_of";
        fix["candidates"] = available;
        out["fix"] = std::move(fix);
    }
}

}  // namespace

nlohmann::ordered_json SemanticInitialStateUnknown::to_json() const {
    auto out = baseEnvelope();
    appendInvalidReferenceFields(out, state_id_, available_);
    return out;
}

nlohmann::ordered_json SemanticTransitionTargetUnknown::to_json() const {
    auto out = baseEnvelope();
    appendInvalidReferenceFields(out, target_, available_);
    return out;
}

const char *SemanticIllegalStateSpecification::rule() noexcept {
    return "W3C SCXML 3.11: a legal state specification -- no state on the list is an "
           "ancestor of another, every two of them lie in different regions of a "
           "<parallel>, and an initial or history default names only descendants of "
           "the state that holds it";
}

std::string SemanticIllegalStateSpecification::positionKey(Position position) {
    // `<element>-<attribute>`, as Rust's `StateSpecificationPosition::element_attribute`.
    switch (position) {
    case Position::TransitionTarget:
        return "transition-target";
    case Position::StateInitial:
        return "state-initial";
    case Position::DocumentInitial:
        return "scxml-initial";
    case Position::HistoryDefault:
        return "history-default";
    }
    return "transition-target";
}

std::string SemanticIllegalStateSpecification::renderMessage(const std::string &owner, Position position,
                                                             const std::string &value, Breach breach,
                                                             const std::string &first, const std::string &second,
                                                             const std::optional<std::string> &meet) {
    // Rendered as Rust's `#[error]` on `IllegalStateSpecification` renders it.
    std::string label;
    switch (position) {
    case Position::TransitionTarget:
        label = "<transition target>";
        break;
    case Position::StateInitial:
        label = "initial";
        break;
    case Position::DocumentInitial:
        label = "<scxml initial>";
        break;
    case Position::HistoryDefault:
        label = "the <history> default target";
        break;
    }
    std::string clause;
    switch (breach) {
    case Breach::Ancestor:
        clause = "'" + first + "' is an ancestor of '" + second + "', and both are on the list";
        break;
    case Breach::NotParallel:
        clause = meet.has_value()
                     ? "'" + first + "' and '" + second + "' meet at '" + *meet +
                           "', which is not a <parallel>, so both cannot be active"
                     : "'" + first + "' and '" + second +
                           "' lie under different children of <scxml>, and a configuration holds exactly one";
        break;
    case Breach::OutsideContainer:
        clause = "'" + first + "' is not a descendant of '" + second + "', which holds the value";
        break;
    }
    return label + (owner.empty() ? std::string{} : " of '" + owner + "'") + " names \"" + value +
           "\", which is not a legal state specification: " + clause + " -- W3C SCXML 3.11";
}

nlohmann::ordered_json SemanticIllegalStateSpecification::to_json() const {
    // `validation/attribute-rule-violated` carries the rule in `expected` and
    // the value in `actual`, and no `fix` — as the Rust arm does.
    auto out = baseEnvelope();
    out["expected"] = nlohmann::ordered_json::array({rule()});
    out["actual"] = value_;
    return out;
}

nlohmann::ordered_json SemanticHistoryDefaultMissing::to_json() const {
    auto out = baseEnvelope();
    // `validation/missing-element` carries `actual` (the offending
    // element) and no `fix` on the Rust side: SCE_ERROR_CONTRACT §3.1
    // has no add-child-element fix variant, so the legal default
    // targets travel in `message` rather than as candidates. The C++
    // envelope mirrors that — an extra `fix` here would make the two
    // producers disagree on the same wire code.
    out["actual"] = history_id_;
    return out;
}

nlohmann::ordered_json SemanticWrongPipeline::to_json() const {
    // `actual` carries the kind that was declared, which is the one
    // thing the author has to change and the only payload the Rust
    // arm of `validation/wrong-pipeline` would have that this one can
    // reproduce. The two producers do not share an id for this code —
    // they reject the document through different stages, and the
    // cross-producer harness records that under this leaf's exemption
    // rather than pretending the fragments could line up.
    auto out = baseEnvelope();
    out["actual"] = kind_;
    return out;
}

nlohmann::ordered_json SemanticUnsupportedDatamodel::to_json() const {
    // The Rust arm: `actual` is what the document wrote, the closed
    // vocabulary rides `fix` alone (`expected` stays empty — §3.2 forbids
    // the same list in both), and the code carries the `spec` anchor
    // "W3C SCXML §3.2". `spec` is spliced in after `stage`, the position the
    // Rust struct declares it at, by copying the envelope wholesale so a
    // future envelope field needs no second edit here (see
    // `SemanticTopLevelScriptUnloaded::to_json`).
    auto envelope = baseEnvelope();
    nlohmann::ordered_json out;
    for (auto it = envelope.begin(); it != envelope.end(); ++it) {
        out[it.key()] = *it;
        if (it.key() == "stage") {
            out["spec"] = "W3C SCXML §3.2";
        }
    }
    out["actual"] = declared_;
    nlohmann::ordered_json fix;
    fix["kind"] = "replace_one_of";
    fix["candidates"] = supported_;
    out["fix"] = std::move(fix);
    return out;
}

namespace {

// `<a>`, `<a> or <b>`, `<a>, <b> or <c>`. Rust `scxml_content_model::tags_listed`.
std::string tagsListed(const std::vector<std::string> &names) {
    std::string out;
    for (std::size_t i = 0; i < names.size(); ++i) {
        if (i != 0) {
            out += i + 1 == names.size() ? " or " : ", ";
        }
        out += "<" + names[i] + ">";
    }
    return out;
}

std::string joined(const std::vector<std::string> &parts, const std::string &separator) {
    std::string out;
    for (std::size_t i = 0; i < parts.size(); ++i) {
        if (i != 0) {
            out += separator;
        }
        out += parts[i];
    }
    return out;
}

// The name after the first `:` of a tag, or the whole tag when it has none,
// as Rust's `split_once(':')` reads it.
std::string localOf(const std::string &tag) {
    const auto colon = tag.find(':');
    return colon == std::string::npos ? tag : tag.substr(colon + 1);
}

}  // namespace

std::string SemanticOutsideContentModel::spelledAsWritten(const std::string &parent,
                                                          const std::optional<std::string> &child,
                                                          const std::string &local) {
    const std::string &tag = child ? *child : parent;
    const auto colon = tag.find(':');
    return colon == std::string::npos ? local : tag.substr(0, colon) + ":" + local;
}

std::string SemanticOutsideContentModel::renderMessage(const std::string &parent,
                                                       const std::optional<std::string> &child, Breach breach,
                                                       const std::vector<std::string> &named,
                                                       const std::vector<std::string> &takes) {
    const std::string written = child.value_or(std::string{});
    const std::string local = localOf(written);
    const std::string taken = takes.empty() ? std::string{"no SCXML element"} : joined(takes, ", ");
    const std::string first = named.empty() ? std::string{} : named.front();
    const auto spelled = [&](const std::vector<std::string> &names) {
        std::vector<std::string> out;
        out.reserve(names.size());
        for (const auto &name : names) {
            out.push_back(spelledAsWritten(parent, child, name));
        }
        return out;
    };
    switch (breach) {
    case Breach::Unknown: {
        std::string said = "<" + written + "> is not an element of SCXML, and <" + parent +
                           "> takes no child of that name (it takes " + taken + ")";
        if (!named.empty()) {
            std::vector<std::string> near;
            for (const auto &name : spelled(named)) {
                near.push_back("<" + name + ">");
            }
            said += "; did you mean " + joined(near, " or ");
        }
        return said;
    }
    case Breach::NotTaken: {
        const std::string under = named.empty() ? "no SCXML element takes <" + local + "> as a child"
                                                : "SCXML writes <" + local + "> under " + tagsListed(named);
        return "<" + written + "> is not a child of <" + parent + "> in SCXML (<" + parent + "> takes " + taken +
               "); " + under;
    }
    case Breach::Repeated:
        return "<" + parent + "> takes at most one <" + local + ">, and this <" + written + "> is one more";
    case Breach::Excludes:
        return "<" + parent + "> takes <" + local + "> or <" + first + "> but not both, and this <" + written +
               "> is written beside a <" + first + ">";
    case Breach::After:
        return "<" + written + "> is written after the <" + first + "> of its <" + parent + ">, and every <" + local +
               "> comes before the <" + first + ">";
    case Breach::Absent:
        return "<" + parent + "> holds no <" + spelledAsWritten(parent, child, first) + ">, and it takes exactly one";
    case Breach::NoneOf:
        return "<" + parent + "> holds no " + tagsListed(spelled(named)) + ", and a statechart's <" + parent +
               "> holds at least one of them";
    }
    return {};
}

std::vector<std::string> SemanticOutsideContentModel::keyFragmentsFor(const std::string &parent,
                                                                      const std::optional<std::string> &child,
                                                                      Breach breach,
                                                                      const std::vector<std::string> &named,
                                                                      const std::optional<std::uint32_t> &row) {
    // (parent, what the record is about, row): the row keeps two breaches of
    // one name apart. What a lacking element lacks is spelled as it would be
    // written, the children of a minimum among several joined by ",".
    std::string about;
    switch (breach) {
    case Breach::Absent:
    case Breach::NoneOf: {
        std::vector<std::string> spelled;
        for (const auto &name : named) {
            spelled.push_back(spelledAsWritten(parent, child, name));
        }
        about = joined(spelled, ",");
        break;
    }
    case Breach::Unknown:
    case Breach::NotTaken:
    case Breach::Repeated:
    case Breach::Excludes:
    case Breach::After:
        about = child.value_or(std::string{});
        break;
    }
    return {parent, about, row ? std::to_string(*row) : std::string{}};
}

nlohmann::ordered_json SemanticOutsideContentModel::to_json() const {
    // The Rust `outside_content_model_payload`: no `expected` on any of the
    // three codes; `actual` is the child as written, for a child that is
    // written; the nearest spellings ride `fix` only for a name SCXML does
    // not define, where the repair needs no judgement.
    auto out = baseEnvelope();
    if (breach_ == Breach::Absent || breach_ == Breach::NoneOf) {
        return out;
    }
    out["actual"] = child_.value_or(std::string{});
    if (breach_ == Breach::Unknown && !named_.empty()) {
        std::vector<std::string> candidates;
        for (const auto &name : named_) {
            candidates.push_back(spelledAsWritten(parent_, child_, name));
        }
        nlohmann::ordered_json fix;
        fix["kind"] = "replace_one_of";
        fix["candidates"] = candidates;
        out["fix"] = std::move(fix);
    }
    return out;
}

nlohmann::ordered_json SemanticTopLevelScriptUnloaded::to_json() const {
    // The one NEW wire code in this family that carries a `spec`
    // anchor. It is spliced in after `stage` — the position the Rust
    // struct declares it at — by rebuilding the envelope in order.
    //
    // The rebuild used to enumerate the keys it carried over and
    // dropped `generator` on the floor, so this leaf alone emitted a
    // record the shared schema rejects (`generator` is required). It
    // survived because the suite\'s per-family assertion restated the
    // required key set by hand instead of reading the schema. Copying
    // the envelope wholesale and inserting into it keeps any future
    // envelope field without a second edit here.
    auto envelope = baseEnvelope();
    nlohmann::ordered_json out;
    for (auto it = envelope.begin(); it != envelope.end(); ++it) {
        out[it.key()] = *it;
        if (it.key() == "stage") {
            out["spec"] = "W3C SCXML §5.8";
        }
    }
    if (src_.has_value()) {
        out["actual"] = *src_;
    }
    return out;
}

nlohmann::ordered_json SemanticMissingAttribute::to_json() const {
    // The Rust arm carries no `expected` or `actual`, and the repair as
    // `add_attribute` on the element that lacks it.
    auto out = baseEnvelope();
    nlohmann::ordered_json fix;
    fix["kind"] = "add_attribute";
    fix["element"] = element_;
    fix["attr"] = attr_;
    out["fix"] = std::move(fix);
    return out;
}

nlohmann::ordered_json SemanticInvalidAttribute::to_json() const {
    // The Rust arm: `actual` is the value written, the closed set rides `fix`
    // alone (`expected` stays empty, the same list is never in both).
    auto out = baseEnvelope();
    out["actual"] = value_;
    nlohmann::ordered_json fix;
    fix["kind"] = "replace_one_of";
    fix["candidates"] = allowed_;
    out["fix"] = std::move(fix);
    return out;
}

nlohmann::ordered_json SemanticNativeActionSignatureConflict::to_json() const {
    // `actual` is the action's name at this call; no `expected` and no fix.
    auto out = baseEnvelope();
    out["actual"] = name_;
    return out;
}

nlohmann::ordered_json SemanticNativeActionRelease::to_json() const {
    // `actual` is the release the document spells; the repair is the author's,
    // so there is no closed candidate set and no fix.
    auto out = baseEnvelope();
    out["actual"] = releasedBy_;
    return out;
}

nlohmann::ordered_json SemanticIncompatibleAttributes::to_json() const {
    // No `expected`, `actual` or `fix` on the Rust arm: which of the two to
    // drop is the author's call, so no single repair is proposed.
    return baseEnvelope();
}

nlohmann::ordered_json SemanticExactlyOneAttribute::to_json() const {
    // The Rust arm: the alternatives ride `expected`, the attribute written
    // beyond the first rides `actual` (absent when none is written), and no
    // fix, because which one the author meant is not the producer's to say.
    auto out = baseEnvelope();
    out["expected"] = alternatives_;
    if (extra_) {
        out["actual"] = *extra_;
    }
    return out;
}

}  // namespace SCE::parsing
