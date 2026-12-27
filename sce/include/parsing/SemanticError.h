// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#pragma once

#include "parsing/Diagnostic.h"
#include "parsing/PositionMap.h"

#include <nlohmann/json.hpp>

#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace SCE::parsing {

// SCXML semantic-validation typed exception family thrown by
// `SCE::SCXMLParser::parseScxmlNode` and `validateModel` under §wire-W5
// D1 (typed-throw, mirror of W4 D1-C). Each leaf carries a typed
// payload — `SCXMLParser::parseFile` / `parseContent` catch it on the
// `SemanticError` base and surface the typed instance via
// `getDiagnostics()` while populating the legacy `getErrorMessages()`
// string vector for Q4-B coexistence.
//
// Four of the five leaves REUSE existing `validation/*` wire codes
// per the W4 D4 fold precedent (concept identity over namespace
// duplication): `SemanticInitialStateUnknown` and
// `SemanticTransitionTargetUnknown` both map to
// `validation/invalid-reference` — the same wire code forge
// `ValidationError::InvalidReference` emits — and
// `SemanticHistoryDefaultMissing` maps to `validation/missing-element`.
// `SemanticOutsideContentModel` reuses three: a child an element does not
// take, one it requires and lacks, and a root that holds no state.
// Wire-level consumers dispatching on `code()` receive the SAME
// branch for forge-document
// "name does not resolve" failures and SCXML-document
// "name does not resolve" failures; the fold is honest at the wire
// level. In-process C++ consumers can still distinguish the
// SCXML-specific subtypes via `dynamic_cast` if needed for richer
// payload access.
//
// The fifth leaf, `SemanticTopLevelScriptUnloaded`, carries a NEW
// wire code `scxml/top-level-script-unloaded` because §scxml-5.8
// has no forge analog — the rejection rule is unique to SCXML's
// document-loading semantics. §wire-W5 D2 documents the 1-NEW + 4-
// REUSE breakdown.
//
// Stage = "validation" for ALL five leaves: SCXML semantic validation
// IS post-parse semantic validation, the same analytical stage as
// forge `validation/*`. A separate `Stage::ScxmlSemantic` is
// deliberately not added: routing by stage would split one analytical
// stage across two wire values, which §wire-W5 anti-pattern #7 names
// as the mistake.
//
// NEW wire codes are declared only where a matching Rust producer
// exists; producer-less leaves reuse existing codes (§wire-W5).

class SemanticError : public std::runtime_error, public Diagnostic {
public:
    // `Diagnostic` interface. Subtypes override `code()` with their
    // wire string and `to_json()` with payload-aware serialization.
    std::string_view code() const noexcept override = 0;

    // Every `validation/*` and `scxml/*` `DiagnosticCode` in this
    // family reports the `validation` stage in the Rust authority —
    // see `DiagnosticCode::stage()` in
    // `sce-build/src/forge/diagnostic.rs`, and the stage-reuse note at
    // namespace scope in `SemanticError.cpp`.
    std::string_view stage() const noexcept override {
        return "validation";
    }

    nlohmann::ordered_json to_json() const override = 0;

protected:
    // Subtypes render their message and declare their key fragments
    // from the Rust variant\'s fields, so the rendered text and the id
    // input cannot drift apart.
    SemanticError(std::string message, std::vector<std::string> keyFragments)
        : std::runtime_error(std::move(message)), Diagnostic(std::move(keyFragments)) {}

    // Shared envelope for subtypes — the record every leaf opens with,
    // plus `message` and `location`. Subtypes append their own
    // payload fields (`actual`, `fix`) after it.
    nlohmann::ordered_json baseEnvelope() const;
};

// `<scxml initial="X">` or `<state initial="X">` references a state
// that is not declared. Mirrors Rust
// `ScxmlSemanticError::InitialStateUnknown` —
// emits `validation/invalid-reference` with the unresolved id in
// `actual` and the candidate state list in `fix.candidates` (when
// non-empty), enabling automated repair via `replace_one_of`. The
// fold with forge `ValidationError::InvalidReference` is the W4 D4
// precedent applied to SCXML's reference-resolution surface.
class SemanticInitialStateUnknown : public SemanticError {
public:
    enum class Scope {
        DocumentRoot,
        CompoundState,
    };

    SemanticInitialStateUnknown(std::string state_id, Scope scope, std::string parent_id,
                                std::vector<std::string> available)
        : SemanticError("Initial state \'" + state_id + "\' not found (" + renderScope(scope, parent_id) + ")",
                        {scopeKey(scope, parent_id), "initial-state", state_id}),
          state_id_(std::move(state_id)), scope_(scope), parent_id_(std::move(parent_id)),
          available_(std::move(available)) {}

    std::string_view code() const noexcept override {
        return "validation/invalid-reference";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticInitialStateUnknown>(*this);
    }

    // In-process C++ accessors for consumers that dispatch on
    // dynamic_cast and need the typed payload.
    const std::string &stateId() const noexcept {
        return state_id_;
    }

    Scope scope() const noexcept {
        return scope_;
    }

    const std::string &parentId() const noexcept {
        return parent_id_;
    }

    const std::vector<std::string> &available() const noexcept {
        return available_;
    }

private:
    // Rendered into the message. Mirrors Rust
    // `InitialStateScope`\'s `Display`.
    static std::string renderScope(Scope scope, const std::string &parent_id) {
        return scope == Scope::DocumentRoot ? std::string{"document root"} : "state \'" + parent_id + "\'";
    }

    // Fed to the id hash. A separate spelling from the message form
    // because Rust keys on a machine-facing discriminant
    // (`scxml-root` / `scxml-compound:<parent>`) rather than on the
    // prose — it is what keeps a root-level and a compound-level miss
    // of the same state id distinct.
    static std::string scopeKey(Scope scope, const std::string &parent_id) {
        return scope == Scope::DocumentRoot ? std::string{"scxml-root"} : "scxml-compound:" + parent_id;
    }

    std::string state_id_;
    Scope scope_;
    // Empty when scope_ == Scope::DocumentRoot.
    std::string parent_id_;
    std::vector<std::string> available_;
};

// `<transition target="X">` references a state that is not declared.
// Mirrors Rust `ScxmlSemanticError::TransitionTargetUnknown` —
// emits `validation/invalid-reference` with the unresolved target in
// `actual` and `fix.candidates` listing the declared states.
class SemanticTransitionTargetUnknown : public SemanticError {
public:
    SemanticTransitionTargetUnknown(std::string state, std::string target, std::vector<std::string> available)
        : SemanticError("Transition in state \'" + state + "\' references non-existent target state \'" + target + "\'",
                        {"scxml-state:" + state, "transition-target", target}),
          state_(std::move(state)), target_(std::move(target)), available_(std::move(available)) {}

    std::string_view code() const noexcept override {
        return "validation/invalid-reference";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticTransitionTargetUnknown>(*this);
    }

    const std::string &state() const noexcept {
        return state_;
    }

    const std::string &target() const noexcept {
        return target_;
    }

    const std::vector<std::string> &available() const noexcept {
        return available_;
    }

private:
    std::string state_;
    std::string target_;
    std::vector<std::string> available_;
};

// A multi-state `target` or `initial` whose tokens all resolve and which is
// still not a legal state specification (§scxml-3.11): two of its states
// cannot be in one configuration together, or an `initial` / `<history>`
// default names a state outside the state that holds it. Mirrors Rust
// `ScxmlSemanticError::IllegalStateSpecification` and folds onto
// `validation/attribute-rule-violated` (concept identity with forge
// `ValidationError::AttributeRuleViolated`: the value breaks a rule its
// position states). The rule rides `expected`; no `fix` is offered, because
// which state to drop is the author's decision.
//
// The judgement itself is `SCE::Core::checkStateSpecification`, which this
// leaf only reports. Message and key fragments are rendered exactly as the
// Rust variant renders them — the cross-producer harness holds the ids to
// agreement.
class SemanticIllegalStateSpecification : public SemanticError {
public:
    enum class Position {
        TransitionTarget,
        StateInitial,
        DocumentInitial,
        HistoryDefault,
    };

    enum class Breach {
        Ancestor,
        NotParallel,
        OutsideContainer,
    };

    // `first` / `second` read per breach: `Ancestor` — ancestor, descendant;
    // `NotParallel` — the two states, `meet` where they meet (empty = the
    // `<scxml>` element); `OutsideContainer` — the state outside, the
    // container.
    SemanticIllegalStateSpecification(std::string owner, Position position, std::string value, Breach breach,
                                      std::string first, std::string second, std::optional<std::string> meet)
        : SemanticError(renderMessage(owner, position, value, breach, first, second, meet),
                        {"scxml-state:" + owner, positionKey(position), value}),
          owner_(std::move(owner)), position_(position), value_(std::move(value)), breach_(breach),
          first_(std::move(first)), second_(std::move(second)), meet_(std::move(meet)) {}

    std::string_view code() const noexcept override {
        return "validation/attribute-rule-violated";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticIllegalStateSpecification>(*this);
    }

    const std::string &owner() const noexcept {
        return owner_;
    }

    Position position() const noexcept {
        return position_;
    }

    const std::string &value() const noexcept {
        return value_;
    }

    Breach breach() const noexcept {
        return breach_;
    }

    // The rule, stated as the value the position accepts. Identical to Rust
    // `scxml_semantic::LEGAL_STATE_SPECIFICATION_RULE`.
    static const char *rule() noexcept;

private:
    static std::string renderMessage(const std::string &owner, Position position, const std::string &value,
                                     Breach breach, const std::string &first, const std::string &second,
                                     const std::optional<std::string> &meet);
    static std::string positionKey(Position position);

    std::string owner_;
    Position position_;
    std::string value_;
    Breach breach_;
    std::string first_;
    std::string second_;
    std::optional<std::string> meet_;
};

// `<history>` element declares no default configuration. The spec
// requires a single unconditional `<transition>` child naming the
// configuration to enter when the parent state has no stored history;
// without it the pseudostate can never be entered, so the declaration
// is unusable rather than merely incomplete. Mirrors Rust
// `ScxmlSemanticError::HistoryDefaultTransitionMissing`. Folded onto
// `validation/missing-element` per W4 D4 (concept identity with forge
// "required child element is absent" failures).
//
// `available` lists the containing state's children — the default
// configuration is restricted to that state's descendants, so it is
// the legal set the author picks from.
class SemanticHistoryDefaultMissing : public SemanticError {
public:
    SemanticHistoryDefaultMissing(std::string history_id, std::string parent_id, std::vector<std::string> available)
        : SemanticError("History state \'" + history_id + "\' in state \'" + parent_id +
                            "\' declares no default <transition> — W3C SCXML 3.10.2 requires one naming the "
                            "configuration to enter when \'" +
                            parent_id + "\' has no stored history",
                        {"scxml-state:" + parent_id, "history-default-transition", history_id}),
          history_id_(std::move(history_id)), parent_id_(std::move(parent_id)), available_(std::move(available)) {}

    std::string_view code() const noexcept override {
        return "validation/missing-element";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticHistoryDefaultMissing>(*this);
    }

    const std::string &history_id() const noexcept {
        return history_id_;
    }

    const std::string &parent_id() const noexcept {
        return parent_id_;
    }

    const std::vector<std::string> &available() const noexcept {
        return available_;
    }

private:
    std::string history_id_;
    std::string parent_id_;
    std::vector<std::string> available_;
};

// One breach of an SCXML element's content model: a child the element does
// not take, or one it requires and lacks. The judge is
// `ScxmlContentModel.h`'s `outsideContentModel`, which reads the table
// `sce/src/parsing/scxml_content_model.json` that sce-build's
// `scxml_content_model` reads too, so the two engines refuse the same
// documents. Mirrors one Rust `scxml_content_model::OutsideContentModel`
// record, field for field: the same message, the same key fragments
// (parent, child or the children it lacks, row) and the same payload.
//
// A child written where it is not admitted is
// `validation/unexpected-child-element`, its tag as written `actual`, with a
// `replace_one_of` fix only for a name SCXML does not define and a nearest
// spelling the parent takes. A child the element lacks is
// `validation/missing-element` when it takes exactly one of that name, and
// `validation/empty-collection` when the root holds none of its states:
// nothing is written, so there is no `actual`, and what to write is the
// author's, so there is no fix. The root's minimum replaces the leaf that
// refused an empty root after the content model had been read past, so no
// other leaf of this family reports it.
class SemanticOutsideContentModel : public SemanticError {
public:
    // How the record breaks the model. `named` reads per breach:
    // `Unknown` — the nearest spellings the parent takes; `NotTaken` — every
    // element that takes the child; `Repeated` — nothing; `Excludes` and
    // `After` — the sibling; `Absent` — the child the element lacks;
    // `NoneOf` — the children of which it holds none. Local names throughout.
    enum class Breach {
        Unknown,
        NotTaken,
        Repeated,
        Excludes,
        After,
        Absent,
        NoneOf,
    };

    // `parent` and `child` are tags as written, prefix included; `child` is
    // empty for `Absent` and `NoneOf`, whose record stands at the parent.
    // `takes` is the local name of every child the parent takes. `row` is
    // the 1-based row of the tag the record stands at, a key fragment, and
    // empty only for an element built in memory, which has none.
    SemanticOutsideContentModel(std::string parent, std::optional<std::string> child, Breach breach,
                                std::vector<std::string> named, std::vector<std::string> takes,
                                std::optional<std::uint32_t> row)
        : SemanticError(renderMessage(parent, child, breach, named, takes),
                        keyFragmentsFor(parent, child, breach, named, row)),
          parent_(std::move(parent)), child_(std::move(child)), breach_(breach), named_(std::move(named)),
          takes_(std::move(takes)) {}

    std::string_view code() const noexcept override {
        switch (breach_) {
        case Breach::Absent:
            return "validation/missing-element";
        case Breach::NoneOf:
            return "validation/empty-collection";
        case Breach::Unknown:
        case Breach::NotTaken:
        case Breach::Repeated:
        case Breach::Excludes:
        case Breach::After:
            break;
        }
        return "validation/unexpected-child-element";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticOutsideContentModel>(*this);
    }

    const std::string &parent() const noexcept {
        return parent_;
    }

    const std::optional<std::string> &child() const noexcept {
        return child_;
    }

    Breach breach() const noexcept {
        return breach_;
    }

    const std::vector<std::string> &named() const noexcept {
        return named_;
    }

    const std::vector<std::string> &takes() const noexcept {
        return takes_;
    }

private:
    // `local` with the prefix of the tag the record stands at (the child's,
    // or the parent's when the child is absent), so it can stand where that
    // tag's child stands. Rust `OutsideContentModel::spelled_as_written`.
    static std::string spelledAsWritten(const std::string &parent, const std::optional<std::string> &child,
                                        const std::string &local);
    // The Rust `OutsideContentModel::message`, word for word.
    static std::string renderMessage(const std::string &parent, const std::optional<std::string> &child, Breach breach,
                                     const std::vector<std::string> &named, const std::vector<std::string> &takes);
    // The Rust `outside_content_model_payload`'s key fragments.
    static std::vector<std::string> keyFragmentsFor(const std::string &parent, const std::optional<std::string> &child,
                                                    Breach breach, const std::vector<std::string> &named,
                                                    const std::optional<std::uint32_t> &row);

    std::string parent_;
    std::optional<std::string> child_;
    Breach breach_;
    std::vector<std::string> named_;
    std::vector<std::string> takes_;
};

// Top-level `<script>` element rejected per §scxml-5.8 — either
// (a) empty content AND empty `src`, (b) `src` set but file failed to
// load, or (c) script body parse failure. The 1 NEW wire code RFC
// §wire-W5 D2 introduces; emits `spec` field with `"W3C SCXML §5.8"`.
//
// Payload `index` is the 1-based script element ordinal (parser-path
// captures it; analyzer-path leaves it empty); `src` is the offending
// `src` attribute value when set. Both are optional because the
// analyzer-side Rust producer (`analyzer::can_generate_static`) emits
// without parser-captured detail — the wire code identity holds
// across the asymmetry per §wire-W5 anti-pattern #5.
class SemanticTopLevelScriptUnloaded : public SemanticError {
public:
    SemanticTopLevelScriptUnloaded(std::optional<std::size_t> index, std::optional<std::string> src)
        : SemanticError("Top-level <script> rejected per W3C SCXML 5.8", keyFragmentsFor(index, src)),
          index_(std::move(index)), src_(std::move(src)) {}

    std::string_view code() const noexcept override {
        return "scxml/top-level-script-unloaded";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticTopLevelScriptUnloaded>(*this);
    }

    const std::optional<std::size_t> &index() const noexcept {
        return index_;
    }

    const std::optional<std::string> &src() const noexcept {
        return src_;
    }

private:
    // Both payload fields are optional, and the Rust arm pushes only
    // the ones it has — so a diagnostic with neither hashes on
    // `code|stage|file` alone, with no unit separator.
    static std::vector<std::string> keyFragmentsFor(const std::optional<std::size_t> &index,
                                                    const std::optional<std::string> &src) {
        std::vector<std::string> fragments;
        if (index.has_value()) {
            fragments.push_back(std::to_string(*index));
        }
        if (src.has_value()) {
            fragments.push_back(*src);
        }
        return fragments;
    }

    std::optional<std::size_t> index_;
    std::optional<std::string> src_;
};

// The root declares an `sce:kind` this engine does not run.
//
// `SCE_ERROR_CONTRACT.md` §4.1 routes a document by that attribute:
// absent or `"statechart"` goes to the SCXML pipeline, anything else
// to Forge — and it calls the last row a contract guarantee, because
// an author who wrote a kind meant a forge document and a repair
// consumer must be routed accordingly.
//
// Measured 2026-08-12, before this leaf existed: the Rust pipeline
// refused `sce:kind="bogus"` with `xml/schema-validation` and
// `sce:kind="lookup"` with `validation/missing-element`, while this
// parser accepted both and ran them as plain statecharts. That is not
// the mis-routing §4.1 forbids — it is no routing at all, and it made
// the two engines' accepted sets differ on a document an author is
// likely to write by typo.
//
// No kind catalog is consulted, and deliberately: the question is not
// which forge kind this is but whether it is a statechart, so a copy
// of the kind list would be a second source of truth for a decision
// that does not need one. `validation/wrong-pipeline` is the Rust
// authority's own code for a pipeline refusing a document that
// belongs to the other one; the inverse arm (Forge refusing a
// statechart) already emits it from `sce-build/crates/emit/src/lib.rs`.
class SemanticWrongPipeline : public SemanticError {
public:
    explicit SemanticWrongPipeline(std::string kind)
        : SemanticError("Document declares sce:kind=\"" + kind +
                            "\"; the SCXML engine runs statecharts only — generate this document with sce-codegen",
                        {kind}),
          kind_(std::move(kind)) {}

    std::string_view code() const noexcept override {
        return "validation/wrong-pipeline";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticWrongPipeline>(*this);
    }

    const std::string &kind() const noexcept {
        return kind_;
    }

private:
    std::string kind_;
};

// The root declares a `datamodel` this engine does not run.
//
// §scxml-3.2 lets a platform define data models beyond `null` and
// `ecmascript`, and SCE defines one — `sce-static` (SCE Accepted Subset
// §2.15), whose variables are typed and whose integer operations are checked.
// Generated code runs it. The Interpreter does not: it hands every
// expression to its script engine, which evaluates it as ECMAScript, so a
// `uint8` that overflows wraps instead of raising `error.execution`, and an
// imported algorithm is an undefined name.
//
// Measured 2026-09-30 by replaying the fixtures the AOT backends replay
// (`sce-build/tests/fixtures/static_datamodel`): the parser stored the
// attribute as a string no decision consulted, and the Interpreter ran the
// document with a different meaning and no diagnostic. Refusing it is what
// the generated side already does for a backend it cannot lower
// (`generate/unsupported-feature`), so an accepted document never runs with
// a meaning the engine does not give it.
//
// Mirrors Rust `ScxmlSemanticError::UnsupportedDatamodel`, which refuses
// `xpath` and any invented token on the `sce-codegen` side: the same
// `scxml/unsupported-datamodel` code, `actual` the value the document wrote
// and `fix.candidates` the values THIS engine runs. The two producers refuse
// different values (Rust accepts `sce-static`; this engine does not), so no
// fixture puts them on one input — see `CrossProducerDiagnosticId_test.cpp`.
class SemanticUnsupportedDatamodel : public SemanticError {
public:
    SemanticUnsupportedDatamodel(std::string declared, std::vector<std::string> supported, std::string reason)
        : SemanticError("datamodel=\"" + declared + "\" is not run by the Interpreter: " + reason,
                        {"datamodel", declared, "not-interpreted"}),
          declared_(std::move(declared)), supported_(std::move(supported)) {}

    std::string_view code() const noexcept override {
        return "scxml/unsupported-datamodel";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticUnsupportedDatamodel>(*this);
    }

    const std::string &declared() const noexcept {
        return declared_;
    }

    const std::vector<std::string> &supported() const noexcept {
        return supported_;
    }

private:
    std::string declared_;
    std::vector<std::string> supported_;
};

// An element lacks an attribute the Recommendation requires. Mirrors Rust
// `ValidationError::MissingAttribute { element, attr }` — the same
// `validation/missing-attribute` code, the same message, key fragments
// (element, attr), and the same `add_attribute` fix. First raised by
// `ActionParser` for an `<assign>` that names no `location`.
class SemanticMissingAttribute : public SemanticError {
public:
    SemanticMissingAttribute(std::string element, std::string attr)
        : SemanticError(element + " must have an '" + attr + "' attribute", {element, attr}),
          element_(std::move(element)), attr_(std::move(attr)) {}

    std::string_view code() const noexcept override {
        return "validation/missing-attribute";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticMissingAttribute>(*this);
    }

    const std::string &element() const noexcept {
        return element_;
    }

    const std::string &attr() const noexcept {
        return attr_;
    }

private:
    std::string element_;
    std::string attr_;
};

// An attribute carries a value outside the closed set its element accepts.
// Mirrors Rust `ValidationError::InvalidAttribute { element, attr, value,
// allowed }` — `validation/invalid-attribute`, the message "<element>:
// unknown <attr> value '<value>' (expected: a, b)", key fragments (element,
// attr, value), `actual` = the value, and the candidates as a
// `replace_one_of` fix. First raised by `ActionParser` for an
// `<sce:action effect>` that is neither `duty` nor `notice` (docs/adr/0038).
class SemanticInvalidAttribute : public SemanticError {
public:
    SemanticInvalidAttribute(std::string element, std::string attr, std::string value, std::vector<std::string> allowed)
        : SemanticError(message(element, attr, value, allowed), {element, attr, value}), element_(std::move(element)),
          attr_(std::move(attr)), value_(std::move(value)), allowed_(std::move(allowed)) {}

    std::string_view code() const noexcept override {
        return "validation/invalid-attribute";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticInvalidAttribute>(*this);
    }

    const std::string &element() const noexcept {
        return element_;
    }

    const std::string &attr() const noexcept {
        return attr_;
    }

    const std::string &value() const noexcept {
        return value_;
    }

    const std::vector<std::string> &allowed() const noexcept {
        return allowed_;
    }

private:
    // The Rust `#[error]` text, word for word.
    static std::string message(const std::string &element, const std::string &attr, const std::string &value,
                               const std::vector<std::string> &allowed) {
        std::string expected;
        for (size_t i = 0; i < allowed.size(); ++i) {
            expected += (i == 0 ? "" : ", ") + allowed[i];
        }
        return element + ": unknown " + attr + " value '" + value + "' (expected: " + expected + ")";
    }

    std::string element_;
    std::string attr_;
    std::string value_;
    std::vector<std::string> allowed_;
};

// One `<sce:action>` name is a duty at one call site and a notice at another
// (docs/adr/0038, decision 1), so the one host operation that serves them has
// no one answer to give. Mirrors the effect arm of Rust
// `ValidationError::NativeActionSignatureConflict { name, detail }` —
// `validation/native-action-signature-conflict`, message `<sce:action
// name="<name>">: <detail>`, key fragments (name, detail), `actual` = the
// name, and no fix. The Rust variant also carries a conflict of argument
// types, which has no counterpart here: the Interpreter's arguments are
// untyped values.
class SemanticNativeActionSignatureConflict : public SemanticError {
public:
    SemanticNativeActionSignatureConflict(std::string name, std::string detail)
        : SemanticError("<sce:action name=\"" + name + "\">: " + detail, {name, detail}), name_(std::move(name)),
          detail_(std::move(detail)) {}

    std::string_view code() const noexcept override {
        return "validation/native-action-signature-conflict";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticNativeActionSignatureConflict>(*this);
    }

    const std::string &name() const noexcept {
        return name_;
    }

    const std::string &detail() const noexcept {
        return detail_;
    }

private:
    std::string name_;
    std::string detail_;
};

// A `released-by` that cannot be honoured (docs/adr/0038, decision 2): it sits
// off an `<onentry>`, on an action that is not a duty, names no action of the
// document, names one that is not performed on the `<onexit>` of the same
// state, or names a release that is not itself a duty. Mirrors Rust
// `ValidationError::NativeActionRelease { name, released_by, detail }` —
// `validation/native-action-release`, message `<sce:action name="<name>"
// released-by="<released_by>">: <detail>`, key fragments (name, released_by,
// detail), `actual` = the release the document spells, and no fix: moving the
// release, stating a duty or naming another action is the author's call. The
// five detail sentences are SCE's own and both producers spell them alike;
// `CrossProducerDiagnosticId_test` holds them to it.
class SemanticNativeActionRelease : public SemanticError {
public:
    SemanticNativeActionRelease(std::string name, std::string releasedBy, std::string detail)
        : SemanticError("<sce:action name=\"" + name + "\" released-by=\"" + releasedBy + "\">: " + detail,
                        {name, releasedBy, detail}),
          name_(std::move(name)), releasedBy_(std::move(releasedBy)), detail_(std::move(detail)) {}

    std::string_view code() const noexcept override {
        return "validation/native-action-release";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticNativeActionRelease>(*this);
    }

    const std::string &name() const noexcept {
        return name_;
    }

    const std::string &releasedBy() const noexcept {
        return releasedBy_;
    }

    const std::string &detail() const noexcept {
        return detail_;
    }

private:
    std::string name_;
    std::string releasedBy_;
    std::string detail_;
};

// Attributes, or an attribute and content, that cannot occur together on
// one element. Mirrors Rust `ValidationError::IncompatibleAttributes
// { element, detail }` — `validation/incompatible-attributes`, message
// "<element>: <detail>", key fragments (element, detail), no fix. The
// detail is a sentence SCE writes, so both producers must spell it alike;
// `CrossProducerDiagnosticId_test` holds them to it. First raised by
// `ActionParser` for an `<assign>` carrying both `expr` and children.
class SemanticIncompatibleAttributes : public SemanticError {
public:
    SemanticIncompatibleAttributes(std::string element, std::string detail)
        : SemanticError(element + ": " + detail, {element, detail}), element_(std::move(element)),
          detail_(std::move(detail)) {}

    std::string_view code() const noexcept override {
        return "validation/incompatible-attributes";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticIncompatibleAttributes>(*this);
    }

    const std::string &element() const noexcept {
        return element_;
    }

    const std::string &detail() const noexcept {
        return detail_;
    }

private:
    std::string element_;
    std::string detail_;
};

// An element that takes exactly one of several attributes carries none of
// them, or more than one. Mirrors Rust `ValidationError::ExactlyOneAttribute
// { element, alternatives, extra }` — `validation/exactly-one-attribute`,
// the same message, key fragments (element, the alternatives joined by
// ",", the extra attribute or ""), `expected` = the alternatives, `actual`
// = the attribute written beyond the first, and no fix. First raised by
// `ParsingCommon::checkParamAttributes` for a `<param>` naming both or
// neither of `expr` and `location` (§scxml-5.7).
class SemanticExactlyOneAttribute : public SemanticError {
public:
    SemanticExactlyOneAttribute(std::string element, std::vector<std::string> alternatives,
                                std::optional<std::string> extra)
        : SemanticError(message(element, alternatives, extra), {element, join(alternatives, ","), extra.value_or("")}),
          element_(std::move(element)), alternatives_(std::move(alternatives)), extra_(std::move(extra)) {}

    std::string_view code() const noexcept override {
        return "validation/exactly-one-attribute";
    }

    nlohmann::ordered_json to_json() const override;

    std::unique_ptr<Diagnostic> clone() const override {
        return std::make_unique<SemanticExactlyOneAttribute>(*this);
    }

    const std::string &element() const noexcept {
        return element_;
    }

    const std::vector<std::string> &alternatives() const noexcept {
        return alternatives_;
    }

    const std::optional<std::string> &extra() const noexcept {
        return extra_;
    }

private:
    static std::string join(const std::vector<std::string> &parts, const std::string &separator) {
        std::string out;
        for (size_t i = 0; i < parts.size(); ++i) {
            if (i != 0) {
                out += separator;
            }
            out += parts[i];
        }
        return out;
    }

    // The Rust `exactly_one_attribute_message`, word for word.
    static std::string message(const std::string &element, const std::vector<std::string> &alternatives,
                               const std::optional<std::string> &extra) {
        const std::string oneOf = join(alternatives, ", ");
        if (!extra) {
            return element + ": takes exactly one of " + oneOf + ", and carries none";
        }
        return element + ": takes exactly one of " + oneOf + ", and '" + *extra + "' is one too many";
    }

    std::string element_;
    std::vector<std::string> alternatives_;
    std::optional<std::string> extra_;
};

}  // namespace SCE::parsing
