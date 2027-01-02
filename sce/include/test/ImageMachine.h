// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A test component run from a suite image (docs/adr/0242, D3 and D4): the
// machine the run drives, over the image's rows by the one engine
// (sce/engine/procedures.h) and its program by test/ImageEval.h. It does what
// the machine generated from the same document does: the branch it takes, the
// statements it runs, the PTCs it creates, and the step it ends at.

#ifndef SCE_CPP_TEST_IMAGE_MACHINE_H
#define SCE_CPP_TEST_IMAGE_MACHINE_H

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "saved/SavedValues.h"
#include "sce/engine/procedures.h"
#include "test/ImageEval.h"
#include "test/ImageHost.h"
#include "test/TestCaseRun.h"

namespace SCE::Test::Image {

/// A value a message of an image's component carries: the value, and the type
/// its canonical form is written by.
struct Carried {
    std::shared_ptr<const SuiteImage> image;
    std::uint32_t type = 0;
    Datum value;
};

/// The canonical form of a carried value.
inline SCE::Saved::JsonValue writeCarried(const Carried &carried) {
    return canonical(carried.image->types, carried.type, carried.value);
}

/// `value` of the type `type` of `image` as a message's value.
inline MessageValue carried(std::shared_ptr<const SuiteImage> image, std::uint32_t type, Datum value) {
    std::string name = image->types.at(type).name;
    return messageValue(Carried{std::move(image), type, std::move(value)}, std::move(name), &writeCarried);
}

/// The value of a variable a module parameter starts, from its saved form.
inline Datum fromSaved(const std::vector<Type> &types, std::uint32_t type, const SCE::Saved::JsonValue &value,
                       const std::string &what) {
    namespace Saved = SCE::Saved;
    const Type &held = types.at(type);
    switch (held.kind) {
    case TypeKind::Bool:
        return Datum::boolean(Saved::savedReadBool(value, what));
    case TypeKind::Int: {
        const bool isSigned = held.integer.isSigned;
        std::uint64_t bits = 0;
        switch (held.integer.bits) {
        case 8:
            bits = isSigned ? static_cast<std::uint64_t>(Saved::savedReadInt8(value, what))
                            : Saved::savedReadUint8(value, what);
            break;
        case 16:
            bits = isSigned ? static_cast<std::uint64_t>(Saved::savedReadInt16(value, what))
                            : Saved::savedReadUint16(value, what);
            break;
        case 32:
            bits = isSigned ? static_cast<std::uint64_t>(Saved::savedReadInt32(value, what))
                            : Saved::savedReadUint32(value, what);
            break;
        default:
            bits = isSigned ? static_cast<std::uint64_t>(Saved::savedReadInt64(value, what))
                            : Saved::savedReadUint64(value, what);
            break;
        }
        return Datum::integer(bits, isSigned);
    }
    case TypeKind::Text:
        return Datum::string(Saved::savedReadString(value, what));
    case TypeKind::Bytes:
        return Datum::bytes(Saved::savedReadBytes(value, what, held.max));
    case TypeKind::Enum: {
        const std::string name = Saved::savedReadString(value, what);
        for (const Variant &variant : held.variants) {
            if (variant.name == name) {
                return Datum::enumerated(detail::bitsOf(variant.value), held.integer.isSigned);
            }
        }
        throw std::runtime_error(what + ": '" + name + "' names no variant of its enum");
    }
    default:
        throw std::runtime_error(what + ": a module parameter of a type that has none");
    }
}

/**
 * @brief The machine of one component of a suite image
 *
 * One run's: made by the factory of machines() and destroyed with its component.
 * A message of a record a host names (ImageHost.h) is sent as the host's value,
 * and one a host hands in is read back as the image's.
 */
class ImageMachine final : public ComponentMachine, private EvalHost {
public:
    ImageMachine(std::shared_ptr<const SuiteImage> image, std::size_t component,
                 std::shared_ptr<const BoundRecords> bound = nullptr)
        : image_(std::move(image)), component_(image_->components.at(component)), bound_(std::move(bound)) {
        build();
    }

    ImageMachine(const ImageMachine &) = delete;
    ImageMachine &operator=(const ImageMachine &) = delete;

    void start(ComponentContext &context) override {
        context_ = &context;
        if (!declareVariables()) {
            return;
        }
        ::SCE::Engine::sce_behaviour_t behaviour = engineBehaviour();
        const ::SCE::Engine::sce_workspace_t workspace = workspaceView();
        settle(::SCE::Engine::sce_engine_enter_initial_configuration(&tables_, &behaviour, &workspace));
        finishMacrostep(0);
    }

    void deliverSnapshot() override {
        if (terminated_ || context_ == nullptr) {
            return;
        }
        scope_.payload = Datum{};
        const std::uint16_t snapshot = eventNumbered("sce.test.snapshot");
        finishMacrostep(step(snapshot) ? 1 : 0);
    }

    bool terminated() const override {
        return terminated_;
    }

    bool macrostepCut() const override {
        return cut_;
    }

private:
    /// A failure of a statement ends its block.
    struct Stop {};

    void build() {
        for (const State &row : component_.states) {
            stateRows_.push_back({row.parent, row.lastDescendant, row.kindInitial});
        }
        for (const History &row : component_.histories) {
            historyRows_.push_back({row.deepParent, row.defaultTransition});
        }
        for (const Transition &row : component_.transitions) {
            transitionRows_.push_back({row.flagsSource, row.targets});
        }
        selection_.first_written = component_.firstWritten.data();
        selection_.triggers = component_.triggers.data();
        selection_.trigger_events = component_.triggerEvents.data();

        bool parallel = false;
        for (const State &row : component_.states) {
            parallel = parallel || static_cast<::SCE::Engine::sce_state_kind_t>(row.kindInitial >> 14) ==
                                       ::SCE::Engine::SCE_STATE_KIND_PARALLEL;
        }
        tables_.states = stateRows_.data();
        tables_.histories = historyRows_.empty() ? nullptr : historyRows_.data();
        tables_.transitions = transitionRows_.data();
        tables_.targets = component_.pool.empty() ? nullptr : component_.pool.data();
        tables_.state_count = static_cast<std::uint16_t>(stateRows_.size());
        tables_.history_count = static_cast<std::uint16_t>(historyRows_.size());
        tables_.transition_count = static_cast<std::uint16_t>(transitionRows_.size());
        tables_.initial = component_.initial;
        tables_.null_event = 0;
        tables_.walk = &::SCE::Engine::sce_engine_general_walk;
        tables_.entry_rows = nullptr;
        tables_.entry_paths = nullptr;
        tables_.history = historyRows_.empty() ? nullptr : &::SCE::Engine::sce_engine_history;
        tables_.parallel = parallel ? &::SCE::Engine::sce_engine_parallel : nullptr;
        tables_.selection = &selection_;
        tables_.candidates = nullptr;

        started_.assign(component_.invocations.size(), false);
        words_ = static_cast<std::uint16_t>((stateRows_.size() + 31) / 32);
        configuration_.assign(words_, 0);
        records_.assign(words_ * historyRows_.size(), 0);
        recorded_ = std::make_unique<bool[]>(historyRows_.size() + 1);
        const Bounds &bounds = component_.bounds;
        sets_.assign(std::size_t{SCE_ENGINE_STATE_SETS} * words_, 0);
        walk_.resize(std::max<std::size_t>(bounds.entryWalk, 1));
        historyDefaults_.resize(std::max<std::size_t>(bounds.historyDefaults, 1));
        enabled_.resize(std::max<std::size_t>(bounds.enabled, 1));
    }

    ::SCE::Engine::sce_workspace_t workspaceView() {
        ::SCE::Engine::sce_workspace_t workspace{};
        workspace.sets = sets_.data();
        workspace.walk = walk_.data();
        workspace.history_defaults = historyDefaults_.data();
        workspace.walk_capacity = static_cast<std::uint16_t>(walk_.size());
        workspace.history_defaults_capacity = static_cast<std::uint16_t>(historyDefaults_.size());
        return workspace;
    }

    ::SCE::Engine::sce_behaviour_t engineBehaviour() {
        static const ::SCE::Engine::sce_behaviour_ops_t ops = [] {
            ::SCE::Engine::sce_behaviour_ops_t out{};
            out.first_enabled_transition = nullptr;
            out.guard_holds = [](void *machine, ::SCE::Engine::sce_transition_id_t transition) {
                return static_cast<ImageMachine *>(machine)->guardHolds(transition);
            };
            out.take_transition = [](void *machine, ::SCE::Engine::sce_transition_id_t transition) {
                static_cast<ImageMachine *>(machine)->take(transition);
            };
            out.exit_state = [](void *machine, ::SCE::Engine::sce_state_id_t state) {
                static_cast<ImageMachine *>(machine)->exit(state);
            };
            out.execute_transition_content = [](void *machine, ::SCE::Engine::sce_transition_id_t transition) {
                static_cast<ImageMachine *>(machine)->content(transition);
            };
            out.enter_state = [](void *machine, ::SCE::Engine::sce_state_id_t state, bool isDefaultEntry) {
                static_cast<ImageMachine *>(machine)->enter(state, isDefaultEntry);
            };
            out.execute_history_default_content = [](void *machine, ::SCE::Engine::sce_history_id_t history) {
                auto *self = static_cast<ImageMachine *>(machine);
                self->content(self->component_.histories.at(history).defaultTransition);
            };
            return out;
        }();
        ::SCE::Engine::sce_behaviour_t behaviour{};
        behaviour.ops = &ops;
        behaviour.machine = this;
        behaviour.store.configuration = configuration_.data();
        behaviour.store.records = records_.empty() ? nullptr : records_.data();
        behaviour.store.recorded = historyRows_.empty() ? nullptr : recorded_.get();
        behaviour.store.words = words_;
        return behaviour;
    }

    // ── Variables and module parameters ──────────────────────────────

    bool declareVariables() {
        bool parameters = false;
        for (const Variable &variable : component_.program.variables) {
            parameters = parameters || variable.parameter.has_value();
        }
        if (parameters && !context_->readModuleParameters([this](const ModuleParameters &given) {
                for (const Variable &variable : component_.program.variables) {
                    if (variable.parameter) {
                        scope_.variables[variable.id] =
                            fromSaved(image_->types, *variable.parameter, given.of(variable.id), variable.id);
                    }
                }
            })) {
            return false;
        }
        for (const Variable &variable : component_.program.variables) {
            if (variable.parameter) {
                continue;
            }
            try {
                scope_.variables[variable.id] = evaluate(variable.start.front());
            } catch (const EvalFailure &failure) {
                context_->dynamicError(failure.what());
                return false;
            }
        }
        return true;
    }

    // ── The macrostep ────────────────────────────────────────────────

    std::uint16_t eventNumbered(const std::string &name) const {
        for (std::size_t i = 0; i < component_.events.size(); ++i) {
            if (component_.events[i] == name) {
                return static_cast<std::uint16_t>(i + 1);
            }
        }
        return 0;
    }

    /// Select by `event` and take the microstep of what was selected.
    bool step(std::uint16_t event) {
        ::SCE::Engine::sce_behaviour_t behaviour = engineBehaviour();
        const ::SCE::Engine::sce_workspace_t workspace = workspaceView();
        ::SCE::Engine::sce_transition_list_t selected{};
        selected.items = enabled_.data();
        selected.capacity = static_cast<std::uint16_t>(enabled_.size());
        ::SCE::Engine::sce_engine_select_transitions(&tables_, &behaviour, event, &selected, &workspace);
        if (selected.count == 0) {
            return false;
        }
        const std::vector<::SCE::Engine::sce_transition_id_t> transitions(enabled_.begin(),
                                                                          enabled_.begin() + selected.count);
        settle(
            ::SCE::Engine::sce_engine_microstep(&tables_, &behaviour, transitions.data(), selected.count, &workspace));
        return true;
    }

    void settle(const ::SCE::Engine::sce_entered_t &entered) {
        if (entered.ended_in != ::SCE::Engine::SCE_ENGINE_ABSENT) {
            ending_ = true;
        }
    }

    /// The eventless microsteps after the `taken` already, to the end of the
    /// macrostep, and what its end does.
    void finishMacrostep(std::uint32_t taken) {
        while (!ending_) {
            if (taken >= component_.ceiling) {
                // Nothing selected past the ceiling is taken (docs/adr/0242, D6).
                if (selects(0)) {
                    cut_ = true;
                }
                break;
            }
            if (!step(0)) {
                break;
            }
            ++taken;
        }
        if (ending_) {
            ::SCE::Engine::sce_behaviour_t behaviour = engineBehaviour();
            ::SCE::Engine::sce_engine_exit_interpreter(&behaviour);
            terminated_ = true;
            return;
        }
        if (!cut_) {
            startInvocations();
        }
    }

    bool selects(std::uint16_t event) {
        ::SCE::Engine::sce_behaviour_t behaviour = engineBehaviour();
        const ::SCE::Engine::sce_workspace_t workspace = workspaceView();
        ::SCE::Engine::sce_transition_list_t selected{};
        selected.items = enabled_.data();
        selected.capacity = static_cast<std::uint16_t>(enabled_.size());
        ::SCE::Engine::sce_engine_select_transitions(&tables_, &behaviour, event, &selected, &workspace);
        return selected.count != 0;
    }

    /// P9: the PTCs of the states entered in this macrostep and still active.
    void startInvocations() {
        for (std::size_t i = 0; i < component_.invocations.size(); ++i) {
            const Invocation &invocation = component_.invocations[i];
            if (!started_[i] && ::SCE::Engine::sce_set_contains(configuration_.data(), invocation.state)) {
                started_[i] = true;
                context_->create(invocation.ptc);
            }
        }
    }

    // ── The engine's hooks ───────────────────────────────────────────

    const TransitionProgram &programOf(::SCE::Engine::sce_transition_id_t transition) const {
        return component_.program.transitions.at(transition);
    }

    bool guardHolds(::SCE::Engine::sce_transition_id_t transition) {
        const TransitionProgram &program = programOf(transition);
        try {
            if (program.branch && !holds(*program.branch, program.matched)) {
                return false;
            }
            return program.condition.empty() || evaluator().truth(program.condition.front());
        } catch (const EvalFailure &failure) {
            context_->dynamicError(failure.what());
            return false;
        }
    }

    bool holds(const Branch &branch, const std::optional<std::vector<Instr>> &matched) {
        switch (branch.kind) {
        case BranchKind::Timeout:
            return context_->timedOut(branch.name);
        case BranchKind::Done:
            return context_->done(branch.name);
        case BranchKind::Receive:
            break;
        }
        const ::SCE::Test::Message *head = context_->snapshotOf(branch.name);
        if (head == nullptr) {
            return false;
        }
        if (!branch.templateRef) {
            return true;
        }
        if (head->event != branch.templateRef->event) {
            return false;
        }
        std::optional<Datum> value = valueOf(*head);
        if (!value) {
            return false;
        }
        std::vector<Datum> arguments;
        if (matched) {
            for (const Instr &each : *matched) {
                arguments.push_back(evaluate(each));
            }
        }
        return evaluator().matchesTemplate(branch.templateRef->unit, std::move(*value), std::move(arguments));
    }

    /// The value of `message` in the image's form; none where it is a value of
    /// no record of this run, which no template matches. A host's value that
    /// its record's type has no form of is a dynamic error.
    std::optional<Datum> valueOf(const ::SCE::Test::Message &message) {
        if (const Carried *carried = message.value.template as<Carried>()) {
            return carried->value;
        }
        if (bound_ == nullptr) {
            return std::nullopt;
        }
        const auto found = bound_->find(message.value.typeName());
        if ((found == bound_->end()) || !found->second.host.holds(message.value)) {
            return std::nullopt;
        }
        try {
            return fromCanonical(image_->types, found->second.record, message.value.canonical(),
                                 message.value.typeName());
        } catch (const ::SCE::Test::TraceRefusal &refusal) {
            context_->dynamicError(refusal.reason());
            return std::nullopt;
        }
    }

    /// `value` of the type `type` as the value of a message: the host's where it
    /// names the record, and the image's otherwise.
    ::SCE::Test::MessageValue sentValue(std::uint32_t type, Datum value) {
        if (bound_ != nullptr) {
            const auto found = bound_->find(image_->types.at(type).name);
            if ((found != bound_->end()) && (found->second.record == type)) {
                try {
                    return found->second.host.make(canonical(image_->types, type, value));
                } catch (const ::SCE::Test::TraceRefusal &refusal) {
                    throw EvalFailure(refusal.reason());
                }
            }
        }
        return carried(image_, type, std::move(value));
    }

    /// The branch taken: what it matched is removed, and what the transition
    /// stores of it runs before any state is left (P4 step 1).
    void take(::SCE::Engine::sce_transition_id_t transition) {
        const TransitionProgram &program = programOf(transition);
        scope_.payload = Datum{};
        if (program.branch) {
            switch (program.branch->kind) {
            case BranchKind::Receive: {
                const ::SCE::Test::Message message = context_->receive(program.branch->name);
                if (std::optional<Datum> value = valueOf(message)) {
                    scope_.payload = std::move(*value);
                }
                break;
            }
            case BranchKind::Timeout:
                context_->timeout(program.branch->name);
                break;
            case BranchKind::Done:
                context_->doneTaken(program.branch->name);
                break;
            }
        }
        runBlockOfStatements(program.take);
    }

    void exit(::SCE::Engine::sce_state_id_t state) {
        for (const Block &block : component_.program.states.at(state).exit) {
            runBlock(block);
        }
        for (std::size_t i = 0; i < component_.invocations.size(); ++i) {
            if (started_[i] && component_.invocations[i].state == state) {
                started_[i] = false;
                context_->kill(component_.invocations[i].ptc);
            }
        }
    }

    void content(::SCE::Engine::sce_transition_id_t transition) {
        runBlock(programOf(transition).content);
    }

    void enter(::SCE::Engine::sce_state_id_t state, bool isDefaultEntry) {
        for (const Block &block : component_.program.states.at(state).entry) {
            runBlock(block);
        }
        if (isDefaultEntry) {
            const ::SCE::Engine::sce_transition_id_t initial = ::SCE::Engine::sce_tables_initial(&tables_, state);
            if (initial != ::SCE::Engine::SCE_ENGINE_ABSENT) {
                content(initial);
            }
        }
    }

    // ── Statements ───────────────────────────────────────────────────

    Evaluator evaluator() {
        return Evaluator(*image_, scope_, *this);
    }

    Datum evaluate(const Instr &instr) {
        return evaluator().eval(instr);
    }

    /// Runs `block`; a failure ends it (W3C SCXML 4.9) and is a dynamic error
    /// of the component (docs/adr/0242, D9).
    void runBlock(const Block &block) {
        try {
            run(block);
        } catch (const Stop &) {
        } catch (const EvalFailure &failure) {
            context_->dynamicError(failure.what());
        }
        scope_.locals.clear();
        stopped_.reset();
    }

    void runBlockOfStatements(const std::vector<Stmt> &statements) {
        try {
            for (const Stmt &statement : statements) {
                run(statement);
            }
        } catch (const Stop &) {
        } catch (const EvalFailure &failure) {
            context_->dynamicError(failure.what());
        }
        stopped_.reset();
    }

    /// Ends the block where a condition that failed said so.
    void endWhereFailed() {
        if (stopped_) {
            stopped_.reset();
            throw Stop{};
        }
    }

    void run(const Block &block) {
        for (const Content &content : block) {
            switch (content.op) {
            case ContentOp::Statement:
                run(content.statement);
                break;
            case ContentOp::If: {
                bool taken = false;
                for (const Arm &arm : content.arms) {
                    if (evaluator().truth(arm.condition)) {
                        run(arm.body);
                        taken = true;
                        break;
                    }
                    // A condition that failed ends the chain: no later arm is
                    // tried and no `<else>` runs.
                    if (stopped_) {
                        taken = true;
                        break;
                    }
                }
                if (!taken) {
                    run(content.body);
                }
                endWhereFailed();
                break;
            }
            case ContentOp::Send:
                send(content);
                break;
            case ContentOp::Foreach: {
                const Datum list = evaluate(content.list.front());
                for (std::size_t i = 0; i < list.items.size(); ++i) {
                    const std::size_t held = scope_.locals.size();
                    scope_.locals.emplace_back(content.item, list.items[i]);
                    if (content.index) {
                        scope_.locals.emplace_back(*content.index, Datum::integer(i, false));
                    }
                    run(content.body);
                    scope_.locals.resize(held);
                }
                break;
            }
            }
        }
    }

    void send(const Content &content) {
        std::vector<Datum> arguments;
        for (const Instr &each : content.message.args) {
            arguments.push_back(evaluate(each));
        }
        const Template *sent = nullptr;
        for (const Template &each : image_->templates) {
            if (each.name == content.message.unit) {
                sent = &each;
            }
        }
        if (sent == nullptr) {
            throw EvalFailure("no template '" + content.message.unit + "'");
        }
        Datum value = evaluator().templateValue(content.message.unit, std::move(arguments));
        context_->send(content.port,
                       ::SCE::Test::Message{content.message.event, sentValue(sent->type, std::move(value))});
    }

    /// Where `place` names: a variable, or a part of one.
    Datum &resolve(const Instr &place) {
        switch (place.op) {
        case Op::Field:
        case Op::Name: {
            for (auto each = scope_.locals.rbegin(); each != scope_.locals.rend(); ++each) {
                if (place.op == Op::Name && each->first == place.text) {
                    return each->second;
                }
            }
            const auto found = scope_.variables.find(place.text);
            if (found != scope_.variables.end()) {
                return found->second;
            }
            break;
        }
        case Op::Member: {
            Datum &of = resolve(place.args.at(0));
            if (of.kind == Kind::Union && place.text == "value" && !of.items.empty()) {
                return of.items.front();
            }
            for (std::size_t i = 0; i < of.names.size() && i < of.items.size(); ++i) {
                if (of.kind == Kind::Record && of.names[i] == place.text) {
                    return of.items[i];
                }
            }
            break;
        }
        case Op::Index: {
            Datum &of = resolve(place.args.at(0));
            const Datum index = evaluate(place.args.at(1));
            if (!(index.flag && static_cast<std::int64_t>(index.number) < 0) && index.number < of.items.size()) {
                return of.items[static_cast<std::size_t>(index.number)];
            }
            break;
        }
        default:
            break;
        }
        throw EvalFailure("a place that is not there");
    }

    void run(const Stmt &statement) {
        switch (statement.op) {
        case StmtOp::Assign: {
            Datum value = evaluate(statement.args.at(1));
            resolve(statement.args.at(0)) = std::move(value);
            break;
        }
        case StmtOp::Append: {
            Datum value = evaluate(statement.args.at(1));
            Datum &list = resolve(statement.args.at(0));
            if (list.items.size() >= statement.number) {
                for (const Stmt &each : statement.body) {
                    run(each);
                }
                throw Stop{};
            }
            list.kind = Kind::List;
            list.items.push_back(std::move(value));
            break;
        }
        case StmtOp::Clear:
            resolve(statement.args.at(0)).items.clear();
            break;
        case StmtOp::Log: {
            if (statement.args.empty()) {
                context_->log(statement.text);
                break;
            }
            const std::string written = Evaluator::written(evaluate(statement.args.front()));
            context_->log(statement.text.empty() ? written : statement.text + ": " + written);
            break;
        }
        case StmtOp::SetVerdict: {
            const std::string reason =
                statement.args.empty() ? std::string() : Evaluator::written(evaluate(statement.args.front()));
            context_->setverdict(verdictNumbered(statement.verdict), reason);
            break;
        }
        case StmtOp::StartTimer:
            if (statement.start == TimerStart::Micros) {
                context_->startTimer(statement.text, static_cast<Duration>(statement.micros.low));
            } else if (statement.start == TimerStart::Seconds) {
                const Datum numerator = evaluate(statement.args.at(0));
                const Datum denominator = evaluate(statement.args.at(1));
                context_->startTimerSeconds(statement.text, static_cast<std::int64_t>(numerator.number),
                                            static_cast<std::int64_t>(denominator.number));
            } else {
                context_->dynamicError("a timer '" + statement.text + "' with no duration");
            }
            break;
        case StmtOp::StopTimer:
            context_->stopTimer(statement.text);
            break;
        case StmtOp::DynamicError:
            context_->dynamicError(statement.text);
            break;
        case StmtOp::Raise:
            context_->dynamicError(statement.detail);
            throw Stop{};
        case StmtOp::Receiving:
            try {
                for (const Stmt &each : statement.body) {
                    run(each);
                }
            } catch (const EvalFailure &) {
                for (const Stmt &each : statement.otherwise) {
                    run(each);
                }
                throw Stop{};
            }
            break;
        case StmtOp::ConditionFailed:
            stopped_ = statement.number;
            break;
        case StmtOp::BindMessage:
            break;
        }
    }

    static ::SCE::Test::Verdict verdictNumbered(std::uint8_t number) {
        switch (number) {
        case 0:
            return ::SCE::Test::Verdict::Pass;
        case 1:
            return ::SCE::Test::Verdict::Inconclusive;
        case 2:
            return ::SCE::Test::Verdict::Fail;
        default:
            return ::SCE::Test::Verdict::None;
        }
    }

    // ── EvalHost ─────────────────────────────────────────────────────

    bool in(const std::string &state) override {
        for (std::size_t i = 0; i < component_.states.size(); ++i) {
            if (component_.states[i].name == state) {
                return ::SCE::Engine::sce_set_contains(configuration_.data(),
                                                       static_cast<::SCE::Engine::sce_state_id_t>(i));
            }
        }
        return false;
    }

    std::string freshSendId() override {
        return context_->name() + "." + std::to_string(++sendIds_);
    }

    void failed(const std::vector<Stmt> &statements) override {
        for (const Stmt &statement : statements) {
            run(statement);
        }
    }

    std::shared_ptr<const SuiteImage> image_;
    const Component &component_;
    std::shared_ptr<const BoundRecords> bound_;
    ComponentContext *context_ = nullptr;
    Scope scope_;

    std::vector<::SCE::Engine::sce_state_row_t> stateRows_;
    std::vector<::SCE::Engine::sce_history_row_t> historyRows_;
    std::vector<::SCE::Engine::sce_transition_row_t> transitionRows_;
    ::SCE::Engine::sce_selection_rows_t selection_{};
    ::SCE::Engine::sce_document_tables_t tables_{};
    std::uint16_t words_ = 0;
    std::vector<::SCE::Engine::sce_state_word_t> configuration_;
    std::vector<::SCE::Engine::sce_state_word_t> records_;
    std::unique_ptr<bool[]> recorded_;
    std::vector<::SCE::Engine::sce_state_word_t> sets_;
    std::vector<::SCE::Engine::sce_walk_step_t> walk_;
    std::vector<::SCE::Engine::sce_history_default_t> historyDefaults_;
    std::vector<::SCE::Engine::sce_transition_id_t> enabled_;

    std::vector<bool> started_;
    std::optional<std::uint32_t> stopped_;
    std::uint64_t sendIds_ = 0;
    bool ending_ = false;
    bool terminated_ = false;
    bool cut_ = false;
};

/// The factory of the machines of the components of `image`, each by its
/// component type's name, with the records a host names (bindRecords()); none
/// for a type the image holds no component of.
inline MachineFactory machines(std::shared_ptr<const SuiteImage> image,
                               std::shared_ptr<const BoundRecords> bound = nullptr) {
    return [image, bound](const std::string &componentType) -> std::unique_ptr<ComponentMachine> {
        for (std::size_t i = 0; i < image->components.size(); ++i) {
            if (image->components[i].name == componentType) {
                return std::make_unique<ImageMachine>(image, i, bound);
            }
        }
        return nullptr;
    };
}

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_MACHINE_H
