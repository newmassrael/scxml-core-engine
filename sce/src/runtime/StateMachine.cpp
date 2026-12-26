// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "runtime/StateMachine.h"
#include "actions/NativeActionContract.h"
#include "runtime/INativeActionHost.h"
#include "scripting/ScriptResultUtils.h"
#include "scripting/SessionRegistry.h"

#include "common/DataModelInitHelper.h"
#include "common/DoneDataHelper.h"
#include "common/ErrorData.h"
#include "common/EventDataHelper.h"
#include "common/LogToLogger.h"
#include "common/SCXMLConstants.h"
#include "common/SendHelper.h"
#include "core/EntryExitHelper.h"
#include "core/EntrySetHelper.h"
#include "core/ParallelTransitionHelper.h"
#ifdef SCE_USE_SPDLOG
#include <spdlog/spdlog.h>
#endif
#include "common/StringUtils.h"
#include "core/TransitionHelper.h"
#include "events/DueActionTarget.h"
#include "events/EventRaiserService.h"
#include "events/HeldUntilItsTurnTarget.h"

#include "factory/NodeFactory.h"
#include "model/ITransitionNode.h"
#include "model/SCXMLModel.h"
#include "parsing/ActionParser.h"
#include "parsing/IXMLParser.h"
#include "parsing/SCXMLParser.h"
#include "parsing/XIncludeProcessor.h"
#include "runtime/ActionExecutorImpl.h"
#include "runtime/EventRaiserImpl.h"
#include "runtime/ExecutionContextImpl.h"
#include "runtime/HistoryManager.h"
#include "runtime/HistoryStateAutoRegistrar.h"
#include "runtime/HistoryValidator.h"
#include "sce/engine/procedures.h"
#include "scripting/IScriptEngine.h"
#include "scripting/ScriptEngineProvider.h"  // For backward-compat static factory methods
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <set>
#include <sstream>
#include <stdexcept>
#include <thread>
#include <variant>

namespace SCE {

namespace {

// What the door is asked through: the reader a document lowered from
// `sce-static` installs, handed the event just bound, and the empty text for a
// document that installs none. The reader answers a text itself (the empty one
// or the sentence of a refusal), so nothing here reads an object of the
// language by its name: a variable of such a document is a global under its id,
// and may be named `String` (docs/adr/0213, D11).
constexpr const char *kDoorRead = "(typeof $sceDequeued === 'function') ? $sceDequeued(_event) : ''";

// The door of a document lowered from `sce-static` (docs/adr/0086, sections 4.2
// and 4.4), asked as the event just taken is bound and before any transition is
// selected for it. A generated machine lifts the payload of an event it reads at
// that moment and refuses a delivery outside its type whole: the lowering's
// library installs `$sceDequeued`, which reads the record of the event's schema
// whole and answers the sentence of a refusal. That sentence is answered here,
// and the engine takes the `error.execution` that carries it in the delivery's
// place, as the generated machines do; the empty text admits the event. Any
// other ECMAScript document installs no reader and is read as it always was; a
// document under another data model is not asked.
std::string readAtTheDoor(IScriptEngine &engine, const std::string &sessionId, const SCXMLModel *model) {
    if (model == nullptr || model->getDatamodel() != "ecmascript") {
        return {};
    }
    const ScriptResult read = engine.evaluateExpression(sessionId, ScriptSource::ecmascript(kDoorRead)).get();
    if (!read.isSuccess()) {
        SCE_LOG_ERROR("StateMachine: the payload door could not be asked: {}", read.getErrorMessage());
        return {};
    }
    return read.getValue<std::string>();
}

}  // namespace

// ── W3C SCXML Appendix D, by the one engine ──────────────────────────────
//
// What Appendix D does with a document is the one engine every generated
// machine runs (sce/engine/procedures.h, read in C++ in the namespace
// `SCE::Engine`; docs/adr/0064, decision 8; docs/adr/0242, the amendment of
// 2026-12-21), over the rows `InterpreterDocument` builds from the parsed
// model. Its procedures read and write the run store below themselves: the
// configuration, one bit for each state by its number, and what each
// `<history>` recorded. What only this engine knows they ask through the hooks
// below: which of a state's own transitions an event enables, what exiting a
// state, entering one and running a transition's or a history's default
// content do. `StateHierarchyManager` keeps the configuration by name for the
// readers of this machine; the hooks keep it in step, a state joining it as it
// is entered and leaving it as it is exited.

/**
 * @brief This machine's run store (`sce_run_store_t`), sized by its document
 *
 * Nothing active and nothing recorded until a run enters its initial
 * configuration; the engine's procedures write it from there.
 */
struct StateMachine::EngineRun {
    explicit EngineRun(const InterpreterDocument &document)
        : words(static_cast<uint16_t>(SCE_ENGINE_STATE_WORDS(document.tables().state_count))),
          histories(document.tables().history_count), configuration(words, 0U),
          records(static_cast<size_t>(words) * histories, 0U), recorded(new bool[histories > 0U ? histories : 1U]()) {}

    sce_run_store_t view() {
        sce_run_store_t store{};
        store.configuration = configuration.data();
        store.records = histories > 0U ? records.data() : nullptr;
        store.recorded = histories > 0U ? recorded.get() : nullptr;
        store.words = words;
        return store;
    }

    /// Nothing active and nothing recorded: the store Appendix D's interpret
    /// begins a run from.
    void clear() {
        ::SCE::Engine::sce_set_clear(configuration.data(), words);
        std::fill(records.begin(), records.end(), 0U);
        std::fill(recorded.get(), recorded.get() + (histories > 0U ? histories : 1U), false);
    }

    /// Stand on exactly `states`, as a restore does.
    void enter(const InterpreterDocument &document, const std::vector<std::string> &states) {
        ::SCE::Engine::sce_set_clear(configuration.data(), words);
        for (const auto &state : states) {
            const sce_state_id_t number = document.stateNumber(state);
            if (number != SCE_ENGINE_ABSENT) {
                static_cast<void>(::SCE::Engine::sce_set_insert(configuration.data(), number));
            }
        }
    }

    /// What `history` recorded, in document order; none before its parent was
    /// ever exited.
    std::optional<std::vector<std::string>> record(const InterpreterDocument &document,
                                                   sce_history_id_t history) const {
        if (history >= histories || !recorded[history]) {
            return std::nullopt;
        }
        const sce_state_word_t *const set = records.data() + static_cast<size_t>(history) * words;
        std::vector<std::string> states;
        for (uint16_t number = 0U; number < document.tables().state_count; ++number) {
            if (::SCE::Engine::sce_set_contains(set, number)) {
                states.push_back(document.stateAt(number));
            }
        }
        return states;
    }

    const uint16_t words;
    const uint16_t histories;
    std::vector<sce_state_word_t> configuration;
    std::vector<sce_state_word_t> records;
    std::unique_ptr<bool[]> recorded;
};

namespace {

/**
 * @brief The buffers one call of the engine works in (`sce_workspace_t`)
 *
 * Each call holds its own: a hook the engine calls runs content, and content
 * can reach this machine again, so no call shares another's buffers.
 */
class EngineWorkspace {
public:
    explicit EngineWorkspace(const InterpreterDocument &document)
        : sets_(static_cast<size_t>(SCE_ENGINE_STATE_SETS) * SCE_ENGINE_STATE_WORDS(document.tables().state_count)),
          walk_(document.walkCapacity()), historyDefaults_(document.historyDefaultsCapacity()) {}

    sce_workspace_t view() {
        sce_workspace_t workspace{};
        workspace.sets = sets_.data();
        workspace.walk = walk_.data();
        workspace.history_defaults = historyDefaults_.data();
        workspace.walk_capacity = static_cast<uint16_t>(walk_.size());
        workspace.history_defaults_capacity = static_cast<uint16_t>(historyDefaults_.size());
        return workspace;
    }

private:
    std::vector<sce_state_word_t> sets_;
    std::vector<sce_walk_step_t> walk_;
    std::vector<sce_history_default_t> historyDefaults_;
};

}  // namespace

/**
 * @brief The hooks the engine's procedures call on this machine
 *
 * Nested in `StateMachine` so they reach what they forward to.
 */
struct StateMachine::EngineHooks {
    static StateMachine &machineOf(void *machine) {
        return *static_cast<StateMachine *>(machine);
    }

    // Appendix D's selection: the first of a state's own transitions, in
    // document order, the event being selected for enables and whose guard
    // holds.
    static sce_transition_id_t firstEnabledTransition(void *machine, sce_state_id_t state, sce_event_id_t) {
        StateMachine &self = machineOf(machine);
        const std::optional<Transition> enabled =
            self.firstEnabledTransition(self.document_->stateAt(state), self.selectionEvent_);
        if (!enabled) {
            return SCE_ENGINE_ABSENT;
        }
        return self.document_->writtenTransition(enabled->source, enabled->transitionIndex);
    }

    // Appendix D's exitStates, of one state: its onexit content and the cancel
    // of its invocations; the engine removes it from the configuration after,
    // and has recorded its histories before.
    static void exitState(void *machine, sce_state_id_t state) {
        StateMachine &self = machineOf(machine);
        self.exitState(self.document_->stateAt(state));
    }

    // Appendix D's executeTransitionContent, of one transition that has content.
    static void executeTransitionContent(void *machine, sce_transition_id_t transition) {
        StateMachine &self = machineOf(machine);
        if (const std::optional<Transition> written = self.document_->writtenTransitionAt(transition)) {
            self.executeTransitionContent(*written);
        }
    }

    // Appendix D's enterStates, of one state the engine has added to the
    // configuration.
    static void enterState(void *machine, sce_state_id_t state, bool isDefaultEntry) {
        StateMachine &self = machineOf(machine);
        self.enterStateInMicrostep(self.document_->stateAt(state), isDefaultEntry);
    }

    // Appendix D's enterStates: a `<history>`'s default content, once its
    // parent is entered, when the history was taken with nothing recorded.
    static void executeHistoryDefaultContent(void *machine, sce_history_id_t history) {
        StateMachine &self = machineOf(machine);
        self.executeHistoryDefaultContent(self.document_->historyAt(history));
    }

    /// This machine as the procedures see it: its hooks, the machine they hand
    /// back, and its run store.
    static sce_behaviour_t behaviourOf(StateMachine &machine) {
        // The guard of a transition is the machine's to ask, inside its own
        // selection, and an interpreted statechart's transition takes nothing
        // before the exits: a test component runs only as generated code
        // (docs/SCE_TEST_PROFILE.md §12.3).
        static const sce_behaviour_ops_t ops = {
            &EngineHooks::firstEnabledTransition,
            nullptr,
            nullptr,
            &EngineHooks::exitState,
            &EngineHooks::executeTransitionContent,
            &EngineHooks::enterState,
            &EngineHooks::executeHistoryDefaultContent,
        };
        sce_behaviour_t behaviour{};
        behaviour.ops = &ops;
        behaviour.machine = &machine;
        behaviour.store = machine.engineRun_->view();
        return behaviour;
    }
};

StateMachine::MacrostepScope::MacrostepScope(StateMachine &machine) : machine_(machine) {
    if (machine_.eventRaiser_) {
        machine_.eventRaiser_->setImmediateMode(false);
    }
    // docs/adr/0172, D2 and D3: a scope is built where a call of the host opens a turn
    // of this machine (the start, an event, a posted input, an ending a host reports,
    // a stop), before anything of the turn runs, so the turn's sample is taken here:
    // the instant the turn opened at and what the host holds for each input. A scope
    // built inside a running turn finds the sample taken.
    if (machine_.cachedExecutorImpl_ && machine_.cachedExecutorImpl_->openTurn()) {
        // A delayed send of this machine's that comes due while the turn runs is
        // not the turn's: the raiser holds it for a turn that opens past it, and
        // hands back now what it held that is due by this reading, which is
        // delivered before anything of the turn runs, as a generated engine's turn
        // takes the sends due at its reading and no other.
        if (auto *raiser = dynamic_cast<EventRaiserImpl *>(machine_.eventRaiser_.get())) {
            for (const auto &deliver : raiser->openTurnAt(machine_.cachedExecutorImpl_->turnReading())) {
                deliver();
            }
        }
    }
}

StateMachine::MacrostepScope::~MacrostepScope() {
    if (machine_.cachedExecutorImpl_ && machine_.cachedExecutorImpl_->closeTurn()) {
        if (auto *raiser = dynamic_cast<EventRaiserImpl *>(machine_.eventRaiser_.get())) {
            raiser->closeTurn();
        }
    }
    if (machine_.eventRaiser_) {
        machine_.eventRaiser_->setImmediateMode(machine_.autoProcessQueuedEvents_);
    }
}

// ── The owner and the inbox (docs/adr/0084, D8) ──────────────────────────
//
// ARCHITECTURE.md "Engine Threading". This engine runs no loop of a thread of its
// own, and its scheduler delivers on the scheduler's threads, so the owner is the
// thread running its macrosteps: a call that finds no thread running the machine
// claims it in the inbox and drives it, the main event loop included, and releases
// it when the loop is done. A call from a thread that finds another one driving
// never waits for it: what it hands the machine is posted, and the driving thread
// applies it at its next macrostep boundary. The handover is the one place the two
// can miss each other: the driving thread releases and then asks whether anything
// was posted, and a poster posts and then asks whether the machine is free. The
// inbox makes those four accesses sequentially consistent, which makes one of the
// two see the other (`EngineInboxState::claimOwner`; `standHere`, `finishDrive`).

/**
 * @brief The calling thread's hold on this machine for one drive
 *
 * Released when it goes, so a drive that throws does not leave the machine owned
 * by a thread that has stopped running it. A hold that holds nothing (the calling
 * thread was already running the machine) releases nothing.
 */
class StateMachine::DriveHold {
public:
    DriveHold(StateMachine &machine, bool held) : machine_(machine), held_(held) {}

    ~DriveHold() {
        if (held_) {
            machine_.inbox_.state().releaseOwner();
        }
    }

    DriveHold(const DriveHold &) = delete;
    DriveHold &operator=(const DriveHold &) = delete;

    /// The drive is over: release the machine, and drive what was posted meanwhile.
    void finish() {
        if (held_) {
            held_ = false;
            machine_.finishDrive();
        }
    }

private:
    StateMachine &machine_;
    bool held_;
};

StateMachine::Standing StateMachine::standHere() {
    Core::EngineInboxState<InboxInput> &inbox = inbox_.state();
    if (inbox.ownedHere()) {
        return Standing::Running;
    }
    // A post this thread made comes before the claim in the order of the
    // handover, which `finishDrive`'s release and read share.
    return inbox.claimOwner() ? Standing::Claimed : Standing::Busy;
}

bool StateMachine::holdForLifecycle() {
    // None of `start`, `stop` and the destructor can be posted, and each must have
    // happened when it returns, so a drive another thread is running is waited for:
    // yielding first, since most drives are short, and then sleeping, so a long one
    // does not keep a core busy.
    constexpr unsigned YIELDS_BEFORE_SLEEPING = 64;
    for (unsigned waited = 0;; ++waited) {
        switch (standHere()) {
        case Standing::Running:
            return false;
        case Standing::Claimed:
            return true;
        case Standing::Busy:
            break;
        }
        if (waited < YIELDS_BEFORE_SLEEPING) {
            std::this_thread::yield();
        } else {
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        }
    }
}

void StateMachine::finishDrive() {
    Core::EngineInboxState<InboxInput> &inbox = inbox_.state();
    // docs/adr/0172, D3: a delayed send that came due while the drive's turn ran was
    // held for a later turn. It is due by now, since its scheduler released it once
    // its moment had passed, so the machine opens that turn, as a generated engine's
    // next tick would.
    const auto holdsDueReleases = [this] {
        const auto *raiser = dynamic_cast<EventRaiserImpl *>(eventRaiser_.get());
        if (!raiser || !cachedExecutorImpl_) {
            return false;
        }
        const std::optional<int64_t> now = cachedExecutorImpl_->clockReading();
        return now.has_value() && raiser->holdsReleasesDueBy(*now);
    };
    for (;;) {
        inbox.releaseOwner();
        // A post made while this thread drove found the machine taken and left its
        // input for this thread; one made from here on finds it free and drives it
        // itself. The release and the read below are two of the handover's four
        // sequentially consistent accesses, with the poster's post and claim
        // (`standHere`), so one of the two threads sees the other's write.
        // A machine not running applies nothing: before its first run what was
        // posted waits for it, and after its run the inbox is closed and empty.
        if (!isRunning_ || (!inbox.holdsPosts() && !holdsDueReleases())) {
            return;
        }
        if (!inbox.claimOwner()) {
            // Another thread took the machine, and applies them.
            return;
        }
        try {
            driveWhatWasPosted();
        } catch (...) {
            inbox.releaseOwner();
            throw;
        }
    }
}

void StateMachine::driveWhatWasPosted() {
    {
        MacrostepScope macrostep(*this);
        if (isRunning_) {
            // A posted input starts a piece of work as a host's call does.
            if (eventRaiser_) {
                eventRaiser_->resetErrorCascadeDepth();
            }
            macrostepTruncated_ = false;
            macrostepMicrostepsTaken_ = 0;
            // The loop applies what was posted at its first macrostep boundary.
            runMainEventLoop();
            if (topLevelFinalReached_) {
                finishAtTopLevelFinal();
            }
        }
    }
    updateStatistics();
}

bool StateMachine::post(InboxInput input) {
    // The name an event is counted under if the inbox refuses it, read before the
    // input moves.
    std::optional<std::string> eventName;
    if (const auto *posted = std::get_if<InboxEvent>(&input)) {
        eventName = posted->event.name;
    }
    if (!inbox_.state().post(std::move(input))) {
        // Refused because the run has ended or was stopped: an event this machine
        // will never look at is counted, as a direct one is
        // (`Statistics::unseenExternalEvents`).
        if (eventName) {
            SCE_LOG_WARN("StateMachine: '{}' was posted from another thread after the run ended", *eventName);
            noteUnseenEvent(*eventName);
        }
        return false;
    }
    // The thread that was running the machine may have finished meanwhile. Then
    // nobody is left to apply the input but this thread.
    if (standHere() == Standing::Claimed) {
        DriveHold hold(*this, true);
        if (isRunning_) {
            driveWhatWasPosted();
        }
        hold.finish();
    }
    return true;
}

std::size_t StateMachine::drainInbox() {
    requireOwnedHere("drainInbox");
    // One drain at a time. Applying a held input can reach the raiser again (a
    // host's cancel handler, which a deadline calls, raising an external event),
    // and that raise asks for the held inputs first; the drain already applying
    // them takes what it held in order, and what was posted since waits for the
    // next one.
    if (drainingInbox_) {
        return 0;
    }
    drainingInbox_ = true;

    struct Draining {
        bool &flag;

        ~Draining() {
            flag = false;
        }
    } draining{drainingInbox_};

    return inbox_.state().drain([this](InboxInput &&input) { applyInboxInput(std::move(input)); });
}

void StateMachine::applyHeldBeforeExternalEnqueue() {
    // docs/adr/0084, D2: the external queue takes events in the order they
    // arrived. What another thread posted before this machine puts an event of its
    // own on that queue arrived first, so the thread running the machine applies
    // it now, not only at the macrostep's boundary. Inside a drain this is
    // nothing: the drain applies what it held in order.
    if (isRunning_ && inbox_.state().ownedHere()) {
        (void)drainInbox();
    }
}

void StateMachine::closeInbox() {
    requireOwnedHere("closeInbox");
    inbox_.state().close();
    drainInbox();
    // docs/adr/0084, D2 as amended at step 10: the session has ended, so it leaves
    // the tree's directory, after what its inbox held was applied; an ending that
    // names it from now on finds no such session.
    treeMembership_.leave();
}

void StateMachine::enterTree() {
    // An ending that names this session, made on any thread, is found here and taken
    // through this session's own door, as `completeHostInvoke` takes one. The entry
    // holds the machine weakly, so a machine that goes is not kept by it.
    const std::weak_ptr<StateMachine> self = weak_from_this();
    treeMembership_ = treeSessions_->enter(sessionId_, [self](const HostInvokeEnding &ending) {
        const std::shared_ptr<StateMachine> machine = self.lock();
        return machine != nullptr && machine->endHostInvokeHere(ending);
    });
}

void StateMachine::applyInboxInput(InboxInput &&input) {
    if (const auto *posted = std::get_if<InboxEvent>(&input)) {
        // What a direct call makes of an event when the machine is not running.
        if (!isRunning_) {
            noteUnseenEvent(posted->event.name);
            return;
        }
        (void)holdDelivery(posted->event, posted->fromExternalQueue);
        return;
    }
    if (const auto *ended = std::get_if<InboxHostInvokeEnding>(&input)) {
        const HostInvokeEnding &ending = ended->ending;
        (void)endHostInvoke(ending.processorType, ending.invokeId, ending.token, !ending.done, ending.data,
                            ending.origin);
        return;
    }
    if (const auto *due = std::get_if<InboxHostInvokeDeadline>(&input)) {
        raiseHostInvokeReport(hostInvokes_.expire(*invokers_, due->deadline));
    }
}

void StateMachine::requireOwnedHere(const char *operation) const {
#ifndef NDEBUG
    if (!inbox_.state().ownedHere()) {
        throw std::logic_error(std::string(operation) +
                               " is an owner-thread operation of this machine and was reached on a thread that is "
                               "not running it (ARCHITECTURE.md \"Engine Threading\"): an input from another thread "
                               "enters through the machine's inbox");
    }
#else
    (void)operation;
#endif
}

StateMachine::TransitionResult StateMachine::postDelivery(EventMetadata event, bool fromExternalQueue) {
    TransitionResult result;
    result.success = false;
    result.eventName = event.name;
    if (post(InboxEvent{std::move(event), fromExternalQueue})) {
        result.errorMessage = "Posted: another thread is running this machine's macrostep, and takes the event at "
                              "its next macrostep boundary";
    } else {
        result.errorMessage = "State machine not running";
    }
    return result;
}

uint64_t StateMachine::refusedInboxPosts() const {
    return inbox_.state().refusedPosts();
}

std::shared_ptr<StateMachine> StateMachine::createFromSCXMLString(const std::string &scxmlContent,
                                                                  const std::string &sessionId) {
    return createFromSCXMLString(ScriptEngineProvider::getScriptEngine(), scxmlContent, sessionId);
}

std::shared_ptr<StateMachine> StateMachine::createFromSCXMLString(IScriptEngine &scriptEngine,
                                                                  const std::string &scxmlContent,
                                                                  const std::string &sessionId) {
    auto sm = std::make_shared<StateMachine>(scriptEngine, sessionId);
    if (!sm->loadSCXMLFromString(scxmlContent)) {
        SCE_LOG_ERROR("StateMachine::createFromSCXMLString: Failed to load SCXML from string");
        return nullptr;
    }
    return sm;
}

/**
 * @brief This engine's scheduler as the host-invoke ledger asks it
 *        (`Core::HostInvokeDeadlineSchedulerTrait`; docs/adr/0084, D5)
 *
 * The ledger hands a deadline over as a moment of the engine's clock and asks for
 * it back by the start's token. This engine's scheduler takes a delay and a send
 * id instead, so the adapter is the narrowest one that turns the first into the
 * second: the clock is the scheduler's own (`IEventScheduler::now`, the logical
 * clock in MANUAL mode), the delay is the moment less that clock's reading now, and
 * the send id is one the document cannot name. The ledger reads the moment off the
 * same clock (`nowUs`, in the microseconds it counts), so the moment and the firing
 * are one clock's: a moment of the steady clock converted against a logical one, or
 * by a second steady reading taken later, came due early. It holds the
 * moment each pending deadline comes due, which the scheduler does not answer by
 * token. The ledger's own logic stays in the ledger.
 *
 * The entry waits in the queue every delayed send waits in, so the scheduler's
 * mode governs it as it governs them. It is armed with no session, so a document's
 * `<cancel>`, which names its own session, never reaches it: the deadline is the
 * engine's. When it comes due on the scheduler's thread it is handed back to the
 * machine (`expireHostInvoke`), which applies it as an owner operation.
 */
class StateMachine::HostInvokeDeadlines {
public:
    explicit HostInvokeDeadlines(StateMachine &machine) : machine_(machine) {}

    /// The clock a deadline is a moment of: the scheduler's it is armed on. With no
    /// scheduler no deadline can be armed, and arming one says so; the reading is
    /// then the clock's epoch.
    uint64_t nowUs() const {
        const std::shared_ptr<IEventScheduler> scheduler = schedulerOf();
        if (!scheduler) {
            return 0;
        }
        // docs/adr/0172, D3: inside a turn, the turn's one reading, so a deadline a
        // start of the turn arms is counted from the instant the turn opened at, as
        // every delay of the turn is, however long the turn took to reach the start.
        if (machine_.cachedExecutorImpl_) {
            if (const auto turn = machine_.cachedExecutorImpl_->turnReadingOn(scheduler)) {
                return static_cast<uint64_t>(*turn);
            }
        }
        const auto reading = scheduler->now().count();
        return reading > 0 ? static_cast<uint64_t>(reading) : 0;
    }

    void scheduleHostInvokeDeadlineAt(uint64_t token, std::shared_ptr<const HostInvokeDeadline> deadline,
                                      uint64_t atUs) {
        const std::shared_ptr<IEventScheduler> scheduler = schedulerOf();
        if (!scheduler) {
            SCE_LOG_ERROR("StateMachine: the deadline of host-run invocation '{}' cannot be armed: session '{}' has "
                          "no scheduler",
                          deadline->invokeId, machine_.sessionId_);
            return;
        }
        const std::string sendId = "_sce_host_invoke_deadline." + machine_.sessionId_ + "." + std::to_string(token);
        // The scheduler adds the delay to a clock counted in nanoseconds, so a
        // delay is held below what that count can carry; the ledger already holds
        // the moment at the clock's maximum rather than letting it wrap.
        const uint64_t now = nowUs();
        const uint64_t waitUs = std::min<uint64_t>(atUs > now ? atUs - now : 0, FARTHEST_DELAY_US);
        const auto delay = std::chrono::microseconds(static_cast<int64_t>(waitUs));

        // Named, in the scheduler's views, by the event it raises if it comes due
        // while the invocation still runs.
        EventDescriptor entry;
        entry.eventName = Core::HostInvokeTimedOut{deadline->invokeId}.eventName();
        entry.type = "platform";
        entry.sendId = sendId;
        entry.delay = delay;
        // The moment it comes due, on the scheduler's clock: the reading `nowUs` gave
        // (the turn's, inside one) plus the wait, not the scheduler's reading when it
        // arms the entry.
        entry.dueAt = std::chrono::microseconds(static_cast<int64_t>(now + waitUs));
        const std::weak_ptr<StateMachine> owner = machine_.weak_from_this();
        // Judged in a turn of this session whose reading is past it, as every delayed
        // send of the session is (docs/adr/0172, D3): one that comes due while a turn
        // runs is held for the next.
        auto act = std::make_shared<DueActionTarget>("host-invoke-deadline", [owner, deadline] {
            if (const auto machine = owner.lock()) {
                machine->expireHostInvoke(*deadline);
            }
        });
        auto target = std::make_shared<HeldUntilItsTurnTarget>(act, machine_.eventRaiser_);
        {
            std::lock_guard<std::mutex> lock(mutex_);
            pending_[token] = Pending{sendId, atUs};
        }
        try {
            (void)scheduler->scheduleEvent(entry, delay, target, sendId, "").get();
        } catch (const std::exception &e) {
            SCE_LOG_ERROR("StateMachine: the deadline of host-run invocation '{}' could not be armed: {}",
                          deadline->invokeId, e.what());
            forget(token);
        }
    }

    void dropHostInvokeDeadline(uint64_t token) {
        std::string sendId;
        {
            std::lock_guard<std::mutex> lock(mutex_);
            const auto pending = pending_.find(token);
            if (pending == pending_.end()) {
                return;
            }
            sendId = pending->second.sendId;
            pending_.erase(pending);
        }
        if (const std::shared_ptr<IEventScheduler> scheduler = schedulerOf()) {
            (void)scheduler->cancelEvent(sendId, "");
        }
        // ... and where it was released while a turn ran and is held for the next.
        if (auto *raiser = dynamic_cast<EventRaiserImpl *>(machine_.eventRaiser_.get())) {
            (void)raiser->cancelHeld(sendId);
        }
    }

    std::optional<uint64_t> hostInvokeDeadlineDueAt(uint64_t token) const {
        std::lock_guard<std::mutex> lock(mutex_);
        const auto pending = pending_.find(token);
        if (pending == pending_.end()) {
            return std::nullopt;
        }
        return pending->second.atUs;
    }

    /// The deadline of start @p token left the scheduler: it is no longer pending.
    void forget(uint64_t token) {
        std::lock_guard<std::mutex> lock(mutex_);
        pending_.erase(token);
    }

private:
    /// About a hundred years: far below what the scheduler's nanosecond clock can
    /// add, and farther than any deadline that is meant to come due.
    static constexpr uint64_t FARTHEST_DELAY_US = 100ULL * 365 * 24 * 60 * 60 * 1000 * 1000;

    /// A deadline the scheduler holds: the entry's send id, and the moment it comes due.
    struct Pending {
        std::string sendId;
        uint64_t atUs = 0;
    };

    std::shared_ptr<IEventScheduler> schedulerOf() const {
        return machine_.eventRaiser_ ? machine_.eventRaiser_->getScheduler() : nullptr;
    }

    StateMachine &machine_;
    // Read and written from the owner and from the scheduler's thread, where an
    // entry leaves the queue.
    mutable std::mutex mutex_;
    std::map<uint64_t, Pending> pending_;
};

StateMachine::StateMachine(IScriptEngine &scriptEngine, const std::string &sessionId)
    : scriptEngine_(scriptEngine), jsEnvironmentReady_(false),
      hostInvokeDeadlines_(std::make_unique<HostInvokeDeadlines>(*this)) {
    if (sessionId.empty()) {
        sessionId_ = SessionRegistry::instance().generateSessionIdString("sm_");
    } else {
        sessionId_ = sessionId;
        SCE_LOG_DEBUG("StateMachine: Created with injected session ID: {}", sessionId_);
    }

    // Script environment uses lazy initialization
    // ActionExecutor and ExecutionContext initialized in setupJSEnvironment

    // Initialize History Manager with SOLID architecture (Dependency Injection)
    initializeHistoryManager();

    // Initialize InvokeExecutor with SOLID architecture (W3C SCXML invoke support)
    invokeExecutor_ = std::make_unique<InvokeExecutor>(scriptEngine_, nullptr);
}

StateMachine::~StateMachine() {
    // CRITICAL: Clear EventRaiser callback to prevent heap-use-after-free
    // EventScheduler threads may still be running and executing callbacks
    // Clearing the callback ensures they won't access destroyed StateMachine
    // DO NOT shutdown EventDispatcher here - it would cancel delayed events needed by W3C tests
    if (eventRaiser_) {
        auto eventRaiserImpl = std::dynamic_pointer_cast<EventRaiserImpl>(eventRaiser_);
        if (eventRaiserImpl) {
            SCE_LOG_DEBUG("StateMachine: Clearing EventRaiser callback before destruction");
            eventRaiserImpl->clearEventCallback();
            eventRaiserImpl->clearForeignEntry();
        }
    }

    // CRITICAL: a drive another thread is running finishes before anything here is
    // torn down (ASAN heap-use-after-free fix), and this thread keeps the machine
    // from then on: it is never released, so no thread drives it again, and what is
    // posted to it is refused once `stop` closes the inbox.
    (void)holdForLifecycle();
    SCE_LOG_DEBUG("StateMachine: No other thread runs this machine, proceeding with destruction");

    // Cleared once no drive can reach it, so none is cut short of its callback.
    completionCallback_ = nullptr;

    // A run still going is exited as a stopped one (§scxml-D-exitInterpreter);
    // one that already ended has nothing left to exit.
    stop();

    // FUNDAMENTAL FIX: Two-Phase Destruction Pattern
    // LIFECYCLE: Explicit Cleanup Stage, then RAII Destruction Stage.
    // The session a run leaves behind outlives the run (its datamodel stays
    // readable), so it is released here, before RAII destruction, while the
    // JSEngine singleton is still alive (releaseSession() is a no-op on an
    // engine already shut down).
    releaseSession();
    SCE_LOG_DEBUG("StateMachine: Destruction complete");
}

bool StateMachine::loadSCXML(const std::string &filename) {
    try {
        auto nodeFactory = std::make_shared<NodeFactory>();
        auto xincludeProcessor = std::make_shared<XIncludeProcessor>();
        SCXMLParser parser(nodeFactory, xincludeProcessor);

        model_ = parser.parseFile(filename);
        if (!model_) {
            SCE_LOG_ERROR("Failed to parse SCXML file: {}", filename);
            return false;
        }

        // Register file path for this session to enable relative path resolution
        SCE::SessionRegistry::instance().registerSessionFilePath(sessionId_, filename);
        SCE_LOG_DEBUG("StateMachine: Registered file path '{}' for session '{}'", filename, sessionId_);

        return initializeFromModel();
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Exception loading SCXML: {}", e.what());
        return false;
    }
}

bool StateMachine::loadSCXMLFromString(const std::string &scxmlContent) {
    try {
        auto nodeFactory = std::make_shared<NodeFactory>();
        auto xincludeProcessor = std::make_shared<XIncludeProcessor>();
        SCXMLParser parser(nodeFactory, xincludeProcessor);

        // Use parseContent method which exists in SCXMLParser
        model_ = parser.parseContent(scxmlContent);
        if (!model_) {
            const auto &errors = parser.getErrorMessages();
            lastLoadError_ = errors.empty() ? "Failed to parse SCXML content" : errors.back();
            SCE_LOG_ERROR("StateMachine: {}", lastLoadError_);
            return false;
        }

        return initializeFromModel();
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Exception parsing SCXML content: {}", e.what());
        return false;
    }
}

bool StateMachine::loadModel(std::shared_ptr<SCXMLModel> model) {
    if (!model) {
        SCE_LOG_ERROR("StateMachine: Cannot load null model");
        return false;
    }

    model_ = model;
    return initializeFromModel();
}

bool StateMachine::start(bool autoProcessQueuedEvents) {
    if (!document_ || document_->documentInitialTargets().empty()) {
        SCE_LOG_ERROR("StateMachine: Cannot start - no initial state defined");
        return false;
    }

    // docs/adr/0038: a document that states a duty is not run by a host that
    // says it only simulates the duties, unless the caller accepted such a host by
    // name. Refused before anything of the machine runs, so an `<onentry>` that
    // takes a duty never reaches a recorder by accident. A document with no duty
    // takes any host, and a machine with no host at all keeps its `error.execution`
    // where the action runs.
    if (nativeActionHost_ && !simulatedNativeActionHostAccepted_ &&
        nativeActionHost_->realization() == ActionRealization::Simulates && NativeActionContract::statesDuty(*model_)) {
        std::string document = SessionRegistry::instance().getSessionFilePath(sessionId_);
        if (document.empty()) {
            document = model_->getName().empty() ? "(unnamed document)" : "'" + model_->getName() + "'";
        }
        SCE_LOG_ERROR("StateMachine: Cannot start {} - it states a duty (<sce:action effect=\"duty\">) and the "
                      "installed host declares that it only simulates the duties; install a host that performs "
                      "them with setNativeActionHost, or accept this one on purpose with "
                      "setSimulatedNativeActionHost",
                      document);
        return false;
    }

    // ARCHITECTURE.md "Engine Threading": the run is entered by the calling thread,
    // which owns the machine until the macrosteps the start runs are done. A start
    // cannot be posted, so a drive another thread is running is waited for.
    DriveHold hold(*this, holdForLifecycle());

    // Interactive mode: the host steps queued events itself
    autoProcessQueuedEvents_ = autoProcessQueuedEvents;

    // A run is a session (§scxml-D-interpret initialises the datamodel
    // afresh). The one an earlier run of this machine left behind — kept so
    // its datamodel stayed readable after it ended — is released here, so the
    // new run does not inherit its values.
    if (!isRunning_ && sessionUsedByARun_) {
        releaseSession();
        // docs/adr/0132: a run starts with nothing waiting. What the ended run
        // raised and never took, and what it armed in the delayed-send queue,
        // are that run's own, and the new run is delivered none of it. A run
        // that ended in a top-level `<final>` emptied its internal queue
        // (`recordUnseenQueuedEvents`); one the host stopped has its
        // `<onexit>` raise into it with no loop left to take what it raised.
        // No error chain is under way when a run starts: the count of the
        // errors refused is the machine's over its life and is kept. Before
        // the environment is set up again below, whose datamodel raises the
        // new run's own `error.execution` for a `<data>` that fails, as
        // Appendix D's interpret makes the queues before the datamodel.
        if (eventRaiser_) {
            while (eventRaiser_->takeQueuedEvent(EventQueue::Internal)) {
                // The ended run raised it, and the ended run is done.
            }
            eventRaiser_->resetErrorCascadeDepth();
        }
        if (eventDispatcher_) {
            (void)eventDispatcher_->cancelEventsForSession(sessionId_);
        }
    }

    // Ensure JS environment initialization
    if (!ensureJSEnvironment()) {
        SCE_LOG_ERROR("StateMachine: Cannot start - JavaScript environment initialization failed");
        return false;
    }

    // Check EventRaiser status at StateMachine start
    if (eventRaiser_) {
        SCE_LOG_DEBUG("StateMachine: EventRaiser status check - EventRaiser: {}, sessionId: {}",
                      (void *)eventRaiser_.get(), sessionId_);
    } else {
        SCE_LOG_WARN("StateMachine: EventRaiser is null - sessionId: {}", sessionId_);
    }

    // docs/adr/0084: a run takes posts from its start (one that ended or was
    // stopped closed the inbox), and what was posted while it was being entered is
    // applied at its first macrostep boundary. The session enters its tree's
    // directory before its first macrostep (D2 as amended at step 10).
    inbox_.state().open();
    enterTree();
    {
        MacrostepScope macrostep(*this);

        // §scxml-D-interpret: initialise the global data structures and the data model,
        // run the global <script>, then enter the initial configuration and set running.
        // Where the last run ended goes before the machine says it runs.
        publishEnd(std::nullopt);
        isRunning_ = true;
        sessionUsedByARun_ = true;
        topLevelFinalReached_ = false;
        macrostepTruncated_ = false;
        macrostepMicrostepsTaken_ = 0;

        enterInitialConfiguration();
        runMainEventLoop();
        if (topLevelFinalReached_) {
            finishAtTopLevelFinal();
        }
    }

    updateStatistics();
    hold.finish();

    SCE_LOG_INFO("StateMachine: Started successfully");
    return true;
}

void StateMachine::stop() {
    // ARCHITECTURE.md "Engine Threading": the run is ended by its owner. A stop
    // cannot be posted, so one called while another thread drives the machine
    // waits for that drive, which applies what was posted before it, to end.
    DriveHold hold(*this, holdForLifecycle());
    SCE_LOG_DEBUG("StateMachine: Stopping state machine (isRunning: {})", isRunning_.load());

    // W3C SCXML Test 250: Exit ALL active states with onexit handlers (only if still running)
    // §scxml-D-exitInterpreter: exit every active state in exit order, running each
    // state's <onexit> content, and clear the configuration.
    if (isRunning_) {
        {
            // The onexit content is executable content like any other: what it
            // raises is queued, not handed straight back to a stopping machine.
            MacrostepScope macrostep(*this);
            exitInterpreter();
        }

        isRunning_ = false;

        // State management delegated to StateHierarchyManager
        if (hierarchyManager_) {
            hierarchyManager_->reset();
        }
    }

    // The session is NOT released here. Stopping ends the run the way reaching
    // a top-level final does (§scxml-D-exitInterpreter), and a run that ended
    // either way leaves its datamodel readable, as the generated engines do;
    // the session goes at destruction or when the next run starts
    // (releaseSession()).

    // docs/adr/0084: the inbox closes with the run, after what it holds is applied
    // as a direct call would be now: an event finds the machine stopped and is
    // counted as unseen, and an ending finds its invocation cancelled by the exit
    // above and is refused by the token check. The next `start` opens it again.
    closeInbox();

    updateStatistics();
    hold.finish();
    SCE_LOG_INFO("StateMachine: Stopped");
}

void StateMachine::releaseSession() {
    // CRITICAL: Always unregister state query callback
    // Race condition prevention: JSEngine worker threads may have queued tasks accessing StateMachine
    scriptEngine_.setStateQueryCallback(nullptr, sessionId_);
    SCE_LOG_DEBUG("StateMachine: Unregistered state query callback from script engine");

    // FUNDAMENTAL FIX: Two-Phase Destruction Pattern
    // LIFECYCLE: Explicit Cleanup Stage
    // W3C SCXML: Destroy JSEngine session before RAII destruction
    // Ensures JSEngine singleton is alive during cleanup (prevents deadlock);
    // on an engine already shut down destroySession() returns at once.
    if (jsEnvironmentReady_) {
        scriptEngine_.destroySession(sessionId_);
        jsEnvironmentReady_ = false;
        SCE_LOG_DEBUG("StateMachine: Destroyed JSEngine session: {}", sessionId_);
    }
    sessionUsedByARun_ = false;
}

StateMachine::TransitionResult StateMachine::processEvent(const std::string &eventName, const std::string &eventData) {
    // §scxml-3.12 classifies an event a host hands to a running machine as
    // an external one, and W3C SCXML Appendix D's mainEventLoop owes every
    // external event the preliminary step — `<finalize>` and the autoforward
    // copy — before it selects transitions for it.
    //
    // That step keys on `isCurrentEventFromExternalQueue()`, which is a
    // thread-local the EventRaiser establishes around each dispatch. A host
    // calling this method goes through no raiser, so the flag it read was
    // whatever the last dispatch left behind: cleared, hence false. Measured
    // 2026-08-21 — an `autoforward` child saw nothing a host delivered this
    // way, while the identical document forwarded the same event when the
    // raiser carried it. The C++ AOT engine had the same defect at its own
    // host-facing door, for the same reason: the step was bound to the path
    // instead of to the event.
    //
    // Establishing the context here rather than forcing the flag deeper keeps
    // the queue category one fact with one owner. The raiser's own callbacks
    // reach the machine through `processDispatchedEvent` below, so an internal
    // event still arrives with `isExternalQueue` false and stays out of the
    // forwarded set — which is what `autoforward_internal_queue` pins.
    EventRaiserImpl::EventContext hostContext;
    hostContext.isExternalQueue = true;
    EventRaiserImpl::EventContextGuard hostGuard(std::move(hostContext));

    return processDispatchedEvent(eventName, eventData);
}

StateMachine::TransitionResult StateMachine::processDispatchedEvent(const std::string &eventName,
                                                                    const std::string &eventData) {
    // §scxml-5.10: the origin pair and the sender from EventRaiser thread-local
    // storage (test 253, 331, 336, 352, 372) — the sender is empty for an event
    // no session sent
    const std::optional<Core::EventOrigin> origin = EventRaiserImpl::getCurrentOrigin();
    const std::string sender = EventRaiserImpl::getCurrentSender();

    // §scxml-5.10: Check if there's a send ID from EventRaiser thread-local storage (for error events)
    std::string sendId = EventRaiserImpl::getCurrentSendId();

    // §scxml-5.10: Check if there's an invoke ID from EventRaiser thread-local storage (test 338)
    std::string invokeId = EventRaiserImpl::getCurrentInvokeId();

    return processEvent(eventName, eventData, origin, sender, sendId, invokeId);
}

StateMachine::TransitionResult StateMachine::processEvent(const std::string &eventName, const std::string &eventData,
                                                          const std::optional<Core::EventOrigin> &origin,
                                                          const std::string &sender, const std::string &sendId,
                                                          const std::string &invokeId) {
    // §scxml-5.10: Get event type from EventRaiser thread-local storage (test 331)
    const std::string eventType = EventRaiserImpl::getCurrentEventType();
    const bool fromExternalQueue = EventRaiserImpl::isCurrentEventFromExternalQueue();

    EventMetadata event(eventName, eventData, eventType, sendId, invokeId, origin, sender);
    // §scxml-5.10: Carry typed event data from EventRaiser thread-local (avoids JSON round-trip)
    event.typedData = EventRaiserImpl::getCurrentTypedData();
    // ARCHITECTURE.md "Engine Threading": the event is taken by the thread running
    // this machine. That is this thread inside its own macrostep, this thread for a
    // drive of its own when no thread runs the machine, and otherwise the thread
    // that does, through the inbox.
    switch (standHere()) {
    case Standing::Running:
        if (!isRunning_) {
            return refuseUnseen(eventName);
        }
        // §scxml-D-mainEventLoop: an event is processed only where the main
        // event loop takes it. One handed to this machine from inside its own
        // running macrostep — by a raiser that delivers synchronously, a host
        // callback bound into the datamodel, an autoforward from a parent this
        // macrostep called into — goes onto the queue it belongs to, and onto
        // the external one behind what other threads posted before it.
        if (fromExternalQueue) {
            applyHeldBeforeExternalEnqueue();
        }
        return holdDelivery(event, fromExternalQueue);
    case Standing::Busy:
        // Another thread runs this machine. Waiting for it would make this thread
        // wait for a whole macrostep, and a thread that macrostep waits for
        // (a script engine's worker calling back into the host) would never return.
        return postDelivery(std::move(event), fromExternalQueue);
    case Standing::Claimed:
        break;
    }
    DriveHold hold(*this, true);

    if (!isRunning_) {
        const TransitionResult refused = refuseUnseen(eventName);
        hold.finish();
        return refused;
    }

    // Check JS environment
    if (!jsEnvironmentReady_) {
        SCE_LOG_ERROR("StateMachine: Cannot process event - JavaScript environment not ready");
        TransitionResult result;
        result.success = false;
        result.errorMessage = "JavaScript environment not ready";
        hold.finish();
        return result;
    }

    TransitionResult result;
    {
        MacrostepScope macrostep(*this);

        // §scxml-3.12.2: a call from the host starts a new piece of work, so any
        // `error.*` chain the last one built is over.
        if (eventRaiser_) {
            eventRaiser_->resetErrorCascadeDepth();
        }
        // The same boundary bounds the macrostep's own chain: the algorithm
        // starts a macrostep at the external dequeue, and for this engine the
        // host's call is that dequeue — so a machine left inside an endless
        // chain gets a full budget for each event it is given, and each refusal is
        // counted separately. It is also the only way a chain refused for leaving
        // events queued ever gets drained: the events are still there, and this is
        // where the budget that drains them comes back.
        macrostepTruncated_ = false;
        macrostepMicrostepsTaken_ = 0;

        // §scxml-D-microstepProcedure: what the visualizer shows belongs to this event
        {
            std::lock_guard<std::mutex> lock(recordMutex_);
            lastEnabledTransitions_.clear();
            lastOptimalTransitions_.clear();
        }

        SCE_LOG_DEBUG("StateMachine: Processing event: '{}' with data: '{}' in session: '{}', sender: '{}'", eventName,
                      eventData, sessionId_, sender);

        // docs/adr/0084: what other threads posted before this call, and the
        // machine's last drive left for this one, is applied first, in the order the
        // inbox took it. In auto mode the event then joins the queue behind it: a
        // thread whose earlier input was posted would otherwise see this one
        // overtake it. The interactive host steps the queue itself, and its event
        // is processed at once, as it always was.
        if (drainInbox() > 0 && autoProcessQueuedEvents_) {
            result = holdDelivery(event, fromExternalQueue);
            runMainEventLoop();
        } else {
            result = processTakenEvent(event, fromExternalQueue);
            // The host's own event is the first external event of this invocation of the
            // loop (ARCHITECTURE.md "External-Event Budget"): it was processed directly
            // above rather than queued first, so the loop starts with one spent.
            runMainEventLoop(1);
        }
        if (topLevelFinalReached_) {
            finishAtTopLevelFinal();
        }
    }

    updateStatistics();
    hold.finish();
    return result;
}

StateMachine::TransitionResult StateMachine::refuseUnseen(const std::string &eventName) {
    SCE_LOG_WARN("StateMachine: Cannot process event - state machine not running");
    // §scxml-3.13: this engine has always told the CALLER — `success` is
    // false and the message names the reason. The count is added because
    // the six generated engines have no return value to carry it, so a
    // host that polls statistics reads the same fact on every backend.
    // See `Statistics::unseenExternalEvents`.
    noteUnseenEvent(eventName);
    TransitionResult result;
    result.success = false;
    result.errorMessage = "State machine not running";
    return result;
}

void StateMachine::noteUnseenEvent(const std::string &eventName) {
    // Counted by the owner, and by a thread whose post the inbox refused.
    std::lock_guard<std::mutex> lock(unseenEventsMutex_);
    ++unseenExternalEvents_;
    lastUnseenEventName_ = eventName;
}

StateMachine::TransitionResult StateMachine::holdDelivery(const EventMetadata &event, bool fromExternalQueue) {
    TransitionResult result;
    result.success = false;
    result.fromState = getCurrentState();
    result.eventName = event.name;

    // §scxml-D-mainEventLoop: onto the tail of the queue it belongs to, in
    // order with everything already waiting there. Holding it anywhere else
    // would be a third queue the loop takes from in some order of its own.
    // The raiser is asked to queue, never to dispatch: dispatching would hand
    // the event straight back into the macrostep it is waiting for.
    const EventQueue queue = fromExternalQueue ? EventQueue::External : EventQueue::Internal;
    if (eventRaiser_ && eventRaiser_->enqueue(event, queue)) {
        result.errorMessage = "Held: a macrostep of this machine is in progress";
        return result;
    }

    // No queue to put it on: the raiser is gone or shut down. The event is
    // refused, and counted the way any event this machine never looks at is.
    SCE_LOG_WARN("StateMachine: '{}' arrived during a macrostep and there is no event queue to hold it", event.name);
    noteUnseenEvent(event.name);
    result.errorMessage = "Refused: a macrostep of this machine is in progress and no event queue can hold the event";
    return result;
}

StateMachine::TransitionResult StateMachine::processTakenEvent(const EventMetadata &event, bool fromExternalQueue) {
    {
        std::lock_guard<std::mutex> lock(recordMutex_);
        stats_.totalEvents++;
    }

    // W3C SCXML Test 252: an invoked session that was cancelled generates no
    // more events for its parent. The child is found by the event's sender,
    // never by its origin's address (docs/adr/0090).
    if (invokeExecutor_ && !event.sender.empty() && invokeExecutor_->shouldFilterCancelledInvokeEvent(event.sender)) {
        SCE_LOG_DEBUG("StateMachine: Filtering event '{}' from cancelled invoke child session: {}", event.name,
                      event.sender);
        return TransitionResult(false, getCurrentState(), getCurrentState(), event.name);
    }

    // §scxml-D-mainEventLoop: datamodel["_event"] = the event just taken, and
    // it stays bound until the loop takes the next one.
    bindCurrentEvent(event);

    // Selection and the microstep it selects, for the event bound as `_event`.
    const auto selectAndTake = [this](const std::string &eventName) {
        const std::vector<Transition> enabled = selectTransitions(eventName);
        if (enabled.empty()) {
            SCE_LOG_DEBUG("StateMachine: No transition enabled by event '{}'", eventName);
            {
                std::lock_guard<std::mutex> lock(recordMutex_);
                stats_.failedTransitions++;
            }
            TransitionResult result;
            result.success = false;
            result.fromState = getCurrentState();
            result.eventName = eventName;
            result.errorMessage = "No valid transitions found";
            return result;
        }

        // What a caller is told about the event: the first transition it
        // selected, from its source to its first target as written.
        const Transition &first = enabled.front();
        std::string firstTarget = first.source;
        if (!first.targets.empty()) {
            firstTarget =
                first.targets.front().isHistory() ? first.targets.front().history() : first.targets.front().state();
        }
        TransitionResult result(true, first.source, firstTarget, eventName);

        takeMicrostep(enabled, eventName);
        return result;
    };

    // The door (docs/adr/0086, section 4.2): a delivery whose data does not fit
    // its type is refused whole, before any transition is selected for it. The
    // `error.execution` that carries the refusal is bound and answered in its
    // place, as the engine's own error: no `<finalize>` or autoforward runs for
    // it, and an error raised while it is answered is a link in its chain.
    const std::string refusal = readAtTheDoor(scriptEngine_, sessionId_, model_.get());
    if (!refusal.empty()) {
        // Its data is the engine's error record (docs/adr/0106, #111), the
        // refusal its `detail`.
        EventMetadata replacement(Common::errorEventName(Common::ErrorReason::PayloadRefused),
                                  Common::errorData(Common::ErrorReason::PayloadRefused, refusal), "platform");
        // Its data read as the raiser reads the data of every event it queues.
        replacement.typedData = EventDataHelper::jsonStringToScriptValue(replacement.data);
        bindCurrentEvent(replacement);
        if (!eventRaiser_) {
            return selectAndTake(replacement.name);
        }
        TransitionResult answered;
        eventRaiser_->dispatchTaken(replacement.name, [&selectAndTake, &replacement, &answered] {
            answered = selectAndTake(replacement.name);
            return answered.success;
        });
        return answered;
    }

    // §scxml-D-mainEventLoop: an external event's preliminary step — the
    // `<finalize>` of the invoke it came from, then the autoforward copy —
    // runs before transitions are selected for it.
    if (!event.sender.empty()) {
        applyFinalize(event.sender, event.name);
    }
    if (fromExternalQueue) {
        autoforward(event);
    }

    return selectAndTake(event.name);
}

void StateMachine::bindCurrentEvent(const EventMetadata &event) {
    {
        std::lock_guard<std::mutex> lock(recordMutex_);
        currentEventData_ = event.data;
    }
    if (!cachedExecutorImpl_) {
        return;
    }
    cachedExecutorImpl_->setCurrentEvent(event);
    // §scxml-B-2-8-1: the binding just chose a rung, and this is the only
    // moment that knows which event it belonged to.
    if (cachedExecutorImpl_->lastPayloadReading() == PayloadReading::Undecodable) {
        std::lock_guard<std::mutex> lock(recordMutex_);
        ++undecodablePayloads_;
        lastUndecodablePayloadEvent_ = event.name;
    }
}

void StateMachine::applyFinalize(const std::string &senderSessionId, const std::string &eventName) {
    // W3C SCXML 1.0 Section 6.4: Execute finalize handler before processing events from invoked children
    // According to W3C SCXML: "finalize markup runs BEFORE the event is processed"
    // The finalize handler is executed when an event arrives from an invoked child
    // and has access to _event.data to update parent variables before transition evaluation
    if (!invokeExecutor_) {
        return;
    }

    // W3C SCXML compliance: the event's sender is the exact child that sent it
    std::string finalizeScript = invokeExecutor_->getFinalizeScriptForChildSession(senderSessionId);
    if (finalizeScript.empty()) {
        return;
    }

    SCE_LOG_DEBUG("StateMachine: Executing finalize handler BEFORE processing event '{}', script: '{}'", eventName,
                  finalizeScript);

    // §scxml-6.5.2: Parse and execute finalize as SCXML executable content
    // Finalize contains elements like <assign>, <script>, <log>, <raise>, <if>, <foreach> etc.
    if (!actionExecutor_) {
        SCE_LOG_WARN("StateMachine: No ActionExecutor available for finalize execution");
        return;
    }
    try {
        // Parse finalize XML content using IXMLParser
        std::string xmlWrapper =
            "<finalize xmlns=\"http://www.w3.org/2005/07/scxml\">" + finalizeScript + "</finalize>";

        // §wire-W4 D1-C: parseContent throws
        // `SCE::parsing::ParseXmlFailed` on malformed input;
        // the outer `catch (std::exception&)` arm catches
        // the typed leaf via base-class slicing.
        auto parser = IXMLParser::create();
        auto document = parser->parseContent(xmlWrapper);

        auto root = document->getRootElement();
        if (!root) {
            SCE_LOG_ERROR("StateMachine: No root element in finalize XML");
            return;
        }

        // Use ActionParser to parse and execute each action in finalize
        ActionParser actionParser(nullptr);
        auto children = root->getChildren();

        // Create execution context
        auto sharedExecutor = std::static_pointer_cast<IActionExecutor>(actionExecutor_);
        ExecutionContextImpl context(sharedExecutor, sessionId_);

        // Execute each action in finalize
        for (const auto &child : children) {
            auto action = actionParser.parseActionNode(child);
            if (action) {
                bool success = action->execute(context);
                SCE_LOG_DEBUG("StateMachine: Finalize action '{}' executed: {}", child->getName(), success);
            }
        }

        SCE_LOG_DEBUG("StateMachine: Finalize handler executed successfully for event '{}'", eventName);
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("StateMachine: Exception during finalize handler execution: {}", e.what());
    }
}

void StateMachine::autoforward(const EventMetadata &event) {
    // §scxml-D-mainEventLoop: auto-forward to child invoke sessions at the
    // one point the algorithm names — immediately after an event is removed
    // from the *external* queue, before transition selection:
    //
    //     externalEvent = externalQueue.dequeue()
    //     if isCancelEvent(externalEvent): running = false; continue
    //     for state in configuration: for inv in state.invoke:
    //         if inv.autoforward: send(inv.id, externalEvent)
    //
    // The loop consults no event name, and 6.4.2 requires an exact copy of
    // "every external event it receives" — including `done.invoke.<id>`,
    // which the same section returns "to the external event queue of the
    // invoking process", so a sibling invoke still
    // running must see it. `error.*` and `done.state.*` stay out of the
    // forwarded set because they are raised onto the internal queue and
    // never reach this point, not because of how they are spelled: this
    // function serves both queues, so the queue category is carried on the
    // dispatch context rather than re-derived from the name.
    //
    // W3C Test 230: events from child sessions ARE autoforwarded back, to
    // verify field preservation.
    // Use shared_ptr to prevent use-after-free if child reaches final state during processEvent
    if (!invokeExecutor_) {
        return;
    }
    auto autoForwardSessions = invokeExecutor_->getAutoForwardSessions(sessionId_);
    if (autoForwardSessions.empty()) {
        return;
    }

    // The copy a child receives is an external event of its own, with this
    // event's metadata — the context a raiser would have established had it
    // delivered the copy.
    // docs/adr/0090: the copy carries the origin and the sender of the event it
    // forwards, unchanged.
    EventRaiserImpl::EventContext forwarded;
    forwarded.origin = event.origin;
    forwarded.sender = event.sender;
    forwarded.sendId = event.sendId;
    forwarded.invokeId = event.invokeId;
    forwarded.eventType = event.type;
    forwarded.typedData = event.typedData;
    forwarded.isExternalQueue = true;
    EventRaiserImpl::EventContextGuard forwardedGuard(std::move(forwarded));

    for (const auto &childStateMachine : autoForwardSessions) {
        if (childStateMachine && childStateMachine->isRunning()) {
            SCE_LOG_DEBUG("W3C SCXML 6.4: Auto-forwarding event '{}' to child session", event.name);
            childStateMachine->processEvent(event.name, event.data, event.origin, event.sender, event.sendId,
                                            event.invokeId);
        }
    }
}

void StateMachine::enterInitialConfiguration() {
    // §scxml-D-interpret: enterStates([doc.initialTransition]) — the
    // document's own initial transition, whose source is the <scxml> element
    // and whose domain is therefore the whole document. A target set, a deep
    // initial, an initial naming a <history>: the entry procedures answer all
    // of them, so nothing here resolves a leaf first. A run begins with
    // nothing active and nothing recorded.
    std::lock_guard<std::recursive_mutex> records(historyRecordsMutex_);
    engineRun_->clear();
    EngineWorkspace space(*document_);
    const sce_workspace_t workspace = space.view();
    sce_behaviour_t behaviour = EngineHooks::behaviourOf(*this);
    static_cast<void>(
        ::SCE::Engine::sce_engine_enter_initial_configuration(&document_->tables(), &behaviour, &workspace));
}

void StateMachine::runMainEventLoop(uint32_t alreadyTaken) {
    requireOwnedHere("runMainEventLoop");
    // External events this invocation has taken off the queue, against
    // `externalEventBudget_`. A local, because the budget is one invocation's: a
    // cut leaves the queue as it is and the next invocation gets a budget of its
    // own (ARCHITECTURE.md "External-Event Budget").
    uint32_t taken = alreadyTaken;

    // §scxml-D-mainEventLoop: one macrostep after another. Each completes on
    // eventless transitions and internal events alone — an eventless
    // selection first, and only when it finds nothing the next internal
    // event. Then the invokes for the states the macrostep entered run, and
    // invoking may raise internal events, which the macrostep takes before it
    // is done. Only then is the next external event taken, and it opens the
    // next macrostep: a state one event enters has its invokes started before
    // the next event comes off the queue.
    while (isRunning_) {
        // A refusal ends the macrostep outright, whatever is left queued: the
        // refused chain is what would be taken next.
        bool refused = false;
        while (isRunning_ && !macrostepTruncated_) {
            const std::vector<Transition> enabled = selectTransitions(std::string{});
            if (!enabled.empty()) {
                if (macrostepMicrostepsTaken_ >= MAX_MACROSTEP_MICROSTEPS) {
                    // The chain is still going one microstep past the budget.
                    // The microstep is refused rather than taken — selection
                    // moves nothing, so refusing it is exact.
                    recordTruncatedMacrostep();
                    refused = true;
                    break;
                }
                ++macrostepMicrostepsTaken_;
                takeMicrostep(enabled, std::string{});
                continue;
            }

            // Interactive mode: the host steps internal events one at a time.
            if (!autoProcessQueuedEvents_ || !eventRaiser_ || !eventRaiser_->hasQueuedInternalEvents()) {
                break;
            }
            if (!mayTakeMicrostep()) {
                // Asked before the event leaves the queue, so a refusal leaves
                // it for the next macrostep rather than swallowing it.
                refused = true;
                break;
            }
            const std::optional<EventMetadata> internalEvent = eventRaiser_->takeQueuedEvent(EventQueue::Internal);
            if (!internalEvent) {
                break;
            }
            eventRaiser_->dispatchTaken(internalEvent->name, [this, &internalEvent] {
                const TransitionResult result = processTakenEvent(*internalEvent, /*fromExternalQueue=*/false);
                if (result.success) {
                    // A turn that selects nothing takes no microstep, so it
                    // spends no budget.
                    ++macrostepMicrostepsTaken_;
                }
                return result.success;
            });
        }

        if (!isRunning_) {
            break;
        }

        // §scxml-6.4: the invokes of the states entered during this macrostep.
        // A macrostep stopped at its ceiling entered states too, and the next
        // one starts from them.
        executePendingInvokes();

        // Invoking may have raised internal events, and a child that finished
        // at once may already have reported: the macrostep takes them before
        // it is done. Not after a refusal — the queue holds what the refusal
        // left there, and going back for it is a turn that takes nothing.
        if (!refused && !macrostepTruncated_ && autoProcessQueuedEvents_ && eventRaiser_ &&
            eventRaiser_->hasQueuedInternalEvents()) {
            continue;
        }

        // docs/adr/0084: the macrostep is complete, and this is the point before
        // the external queue is consulted. What other threads posted since the last
        // boundary is applied here, in the order the inbox took it, so an event it
        // carries joins its queue behind what this macrostep queued. In interactive
        // mode too: the host then steps what was posted as it steps the rest.
        if (drainInbox() > 0 && !refused && !macrostepTruncated_ && autoProcessQueuedEvents_ && eventRaiser_ &&
            eventRaiser_->hasQueuedInternalEvents()) {
            // Applying an input can raise an internal event (an event handed over
            // from the internal queue, an error a deadline's report raises), which
            // comes before anything external, as one raised in the macrostep would.
            continue;
        }

        // Interactive mode: the host steps the external queue itself.
        if (!autoProcessQueuedEvents_) {
            break;
        }

        // The outer loop. A refused chain does not hold the external queue
        // back: the next external event opens a macrostep with a budget of its
        // own, and it is often the very event that gets the machine out.
        //
        // Every macrostep this loop runs ends, so `MAX_MACROSTEP_MICROSTEPS`
        // bounds none of this: a machine that sends itself an external event on
        // every one never empties the queue. The budget is asked once an event is
        // seen waiting and BEFORE it leaves the queue, so past the budget the
        // queue is left exactly as it is and the call hands back, counted.
        const std::optional<std::string> waiting =
            eventRaiser_ ? eventRaiser_->peekQueuedEventName(EventQueue::External) : std::nullopt;
        if (!waiting) {
            break;
        }
        {
            // A refusal is counted with the event it left, which a host reads
            // (`getStatistics`).
            std::lock_guard<std::mutex> lock(recordMutex_);
            if (!externalEventBudget_.admitNext(taken, [&waiting] { return waiting; })) {
                break;
            }
        }
        if (!takeNextExternalEvent()) {
            break;
        }
    }
}

bool StateMachine::takeNextExternalEvent() {
    if (!eventRaiser_) {
        return false;
    }
    const std::optional<EventMetadata> externalEvent = eventRaiser_->takeQueuedEvent(EventQueue::External);
    if (!externalEvent) {
        return false;
    }
    // §scxml-D-mainEventLoop: taking an event off the external queue is where
    // a macrostep begins, so it is where the previous one's ceiling stops
    // applying — a machine inside an endless chain gets a whole budget for
    // each event it is given, and each refusal is counted on its own.
    macrostepTruncated_ = false;
    macrostepMicrostepsTaken_ = 0;
    eventRaiser_->dispatchTaken(externalEvent->name, [this, &externalEvent] {
        return processTakenEvent(*externalEvent, /*fromExternalQueue=*/true).success;
    });
    return true;
}

std::vector<StateMachine::Transition> StateMachine::selectTransitions(const std::string &eventName) {
    selectionCandidates_.clear();
    // The engine asks for each state's enabled transition by the state alone;
    // the event is the one being selected for, read back by the hook.
    selectionEvent_ = eventName;
    EngineWorkspace space(*document_);
    const sce_workspace_t workspace = space.view();
    sce_behaviour_t behaviour = EngineHooks::behaviourOf(*this);
    std::vector<sce_transition_id_t> selected(document_->selectionCapacity());
    sce_transition_list_t enabled{};
    enabled.items = selected.data();
    enabled.count = 0U;
    enabled.capacity = static_cast<uint16_t>(selected.size());
    // The number the engine is asked with says only whether the selection is
    // eventless: the null event's, or any other for a named event. For the null
    // event the walk is §scxml-D-selectEventlessTransitions: the same one over
    // the transitions that have no event.
    const sce_event_id_t nullEvent = document_->tables().null_event;
    const sce_event_id_t event = eventName.empty() ? nullEvent : static_cast<sce_event_id_t>(nullEvent + 1U);
    ::SCE::Engine::sce_engine_select_transitions(&document_->tables(), &behaviour, event, &enabled, &workspace);
    std::vector<Transition> transitions;
    transitions.reserve(enabled.count);
    for (uint16_t i = 0U; i < enabled.count; ++i) {
        if (std::optional<Transition> written = document_->writtenTransitionAt(selected[i])) {
            transitions.push_back(std::move(*written));
        }
    }
    return transitions;
}

std::optional<StateMachine::Transition> StateMachine::firstEnabledTransition(const std::string &state,
                                                                             const std::string &eventName) {
    IStateNode *node = document_->nodeOf(state);
    if (!node) {
        return std::nullopt;
    }

    const auto &transitions = node->getTransitions();
    for (size_t index = 0; index < transitions.size(); ++index) {
        const auto &transitionNode = transitions[index];
        const std::vector<std::string> &descriptors = transitionNode->getEvents();

        // §scxml-3.12: a transition matches an event when any of its
        // descriptors does; an eventless selection considers only
        // transitions that name no event at all.
        const bool eventMatches = eventName.empty()
                                      ? descriptors.empty()
                                      : SCE::Core::TransitionHelper::matchesAnyEventDescriptor(descriptors, eventName);
        if (!eventMatches) {
            continue;
        }

        const std::string &condition = transitionNode->getGuard();
        if (!condition.empty() && !evaluateCondition(condition)) {
            continue;
        }

        Transition enabled;
        enabled.source = state;
        enabled.targets = document_->targetsOf(transitionNode->getTargets());
        enabled.transitionIndex = static_cast<int>(index);
        enabled.hasActions = !transitionNode->getActionNodes().empty();
        enabled.isInternal = transitionNode->isInternal();

        const bool seen =
            std::any_of(selectionCandidates_.begin(), selectionCandidates_.end(), [&enabled](const Transition &t) {
                return t.source == enabled.source && t.transitionIndex == enabled.transitionIndex;
            });
        if (!seen) {
            selectionCandidates_.push_back(enabled);
        }
        return enabled;
    }
    return std::nullopt;
}

void StateMachine::takeMicrostep(const std::vector<Transition> &transitions, const std::string &eventName) {
    // What the interactive visualizer shows about this microstep: everything
    // the selection found and what survived preemption, read off the
    // configuration the transitions are about to exit. Made first and recorded
    // together, so a host reads all of it or none.
    const std::vector<std::string> configuration = hierarchyManager_->getActiveStates();
    std::vector<TransitionDescriptorString> enabledHere;
    enabledHere.reserve(selectionCandidates_.size());
    for (const auto &candidate : selectionCandidates_) {
        enabledHere.push_back(describe(candidate, eventName, configuration));
    }
    std::vector<TransitionDescriptorString> optimalHere;
    optimalHere.reserve(transitions.size());
    for (const auto &transition : transitions) {
        optimalHere.push_back(describe(transition, eventName, configuration));
    }
    const Transition &last = transitions.back();
    std::string lastTarget;
    if (!last.targets.empty()) {
        lastTarget = last.targets.front().isHistory() ? last.targets.front().history() : last.targets.front().state();
    }
    {
        std::lock_guard<std::mutex> lock(recordMutex_);
        lastEnabledTransitions_ = std::move(enabledHere);
        lastOptimalTransitions_ = std::move(optimalHere);
        lastTransitionSource_ = last.source;
        lastTransitionTarget_ = std::move(lastTarget);
        lastTransitionIndex_ = last.transitionIndex;
        stats_.totalTransitions += static_cast<int>(transitions.size());
    }

    std::vector<sce_transition_id_t> ids;
    ids.reserve(transitions.size());
    for (const Transition &transition : transitions) {
        ids.push_back(document_->writtenTransition(transition.source, transition.transitionIndex));
    }
    // The engine records the histories of what the microstep exits.
    std::lock_guard<std::recursive_mutex> records(historyRecordsMutex_);
    EngineWorkspace space(*document_);
    const sce_workspace_t workspace = space.view();
    sce_behaviour_t behaviour = EngineHooks::behaviourOf(*this);
    static_cast<void>(::SCE::Engine::sce_engine_microstep(&document_->tables(), &behaviour, ids.data(),
                                                          static_cast<uint16_t>(ids.size()), &workspace));
    updateStatistics();
}

TransitionDescriptorString StateMachine::describe(const Transition &transition, const std::string &eventName,
                                                  const std::vector<std::string> &configuration) {
    TransitionDescriptorString descriptor;
    descriptor.source = transition.source;
    if (!transition.targets.empty()) {
        descriptor.target = transition.targets.front().isHistory() ? transition.targets.front().history()
                                                                   : transition.targets.front().state();
    }
    descriptor.event = eventName;

    // Appendix D's getEffectiveTargetStates, over what each history recorded
    // so far.
    struct Recorded {
        using State = std::string;
        using History = std::string;

        const StateMachine &machine;

        std::optional<std::vector<State>> historyValue(const History &history) const {
            return machine.recordedHistory(history);
        }

        std::vector<Core::EntryTarget<State, History>> historyDefaultTargets(const History &history) const {
            return machine.document_->historyDefaultTargets(history);
        }
    };

    descriptor.exitSet = Core::ExitSetAlgorithms::computeExitSet(
        transition.source, Core::EntrySetAlgorithms::getEffectiveTargetStates(transition.targets, Recorded{*this}),
        transition.isInternal, transition.isTargetless(), configuration,
        [this](const std::string &s) { return document_->parentOf(s); },
        [this](const std::string &s) { return document_->isCompound(s); });
    descriptor.transitionIndex = transition.transitionIndex;
    descriptor.hasActions = transition.hasActions;
    descriptor.isInternal = transition.isInternal;
    descriptor.isTargetless = transition.isTargetless();
    // The transition tears a `<parallel>` down: one is among what it exits.
    descriptor.isExternal = std::any_of(descriptor.exitSet.begin(), descriptor.exitSet.end(),
                                        [this](const std::string &s) { return document_->isParallel(s); });
    return descriptor;
}

void StateMachine::exitState(const std::string &state) {
    // §scxml-D-exitStates: the state's onexit content, then cancel the
    // invocations it started, then it leaves the configuration.
    executeExitActions(state);
    cancelInvokesOf(state);
    hierarchyManager_->removeStateFromConfiguration(state);
}

void StateMachine::cancelInvokesOf(const std::string &state) {
    IStateNode *node = document_ ? document_->nodeOf(state) : nullptr;
    if (!node || !invokeExecutor_) {
        return;
    }
    for (const auto &invoke : node->getInvoke()) {
        const std::string &invokeid = invoke->getId();
        if (invokeid.empty()) {
            SCE_LOG_WARN("StateMachine::cancelInvokesOf - Found invoke with empty ID in state '{}'", state);
            continue;
        }
        if (invokeExecutor_->isInvokeActive(invokeid)) {
            SCE_LOG_DEBUG("StateMachine: Cancelling active invoke '{}' due to state exit: {}", invokeid, state);
            invokeExecutor_->cancelInvoke(invokeid);
        } else {
            SCE_LOG_DEBUG("StateMachine: NOT cancelling inactive invoke '{}' (may be completing naturally)", invokeid);
        }
    }
}

void StateMachine::enterStateInMicrostep(const std::string &state, bool isDefaultEntry) {
    // §scxml-D-enterStates: the state joins the configuration and the states
    // whose invokes run once the macrostep is complete; under late binding
    // its data is initialized on first entry; then its onentry content, and
    // its initial transition's content if and only if it is entered by
    // default.
    hierarchyManager_->addStateToConfiguration(state);
    IStateNode *node = document_->nodeOf(state);
    if (!node) {
        SCE_LOG_ERROR("StateMachine: entered state '{}' is not in the document", state);
        return;
    }

    deferInvokeExecution(state, node->getInvoke());

    if (dataModelInit_) {
        dataModelInit_->initializeStateDataOnEntry(state);
    }

    executeOnEntryActions(state);

    if (isDefaultEntry) {
        if (const auto initialTransition = node->getInitialTransition()) {
            executeActionNodes(initialTransition->getActionNodes());
        }
    }

    if (node->getType() == Type::FINAL) {
        enterFinalState(state);
    }
}

void StateMachine::enterFinalState(const std::string &finalState) {
    const auto parent = document_->parentOf(finalState);
    if (!parent) {
        // §scxml-D-enterStates: a `<final>` child of `<scxml>` ends the
        // interpretation. Its donedata is what a parent session's
        // done.invoke carries (§scxml-6.4.3), stashed here for the
        // completion callback that runs once the microstep is over.
        pendingDonedataAtFinal_.clear();
        pendingTypedDonedataAtFinal_.reset();
        evaluateDoneData(finalState, pendingDonedataAtFinal_, pendingTypedDonedataAtFinal_);
        topLevelFinalReached_ = true;
        // Where the run ended is published before the machine says it has stopped.
        publishEnd(finalState);
        isRunning_ = false;
        SCE_LOG_INFO("StateMachine: Reached top-level final state: {}, halting processing", finalState);
        return;
    }

    // §scxml-D-enterStates: done.state.<parent>, carrying the `<final>`'s
    // donedata; and when the grandparent is a `<parallel>` every region of
    // which is now in a final state, done.state.<grandparent>. A donedata
    // pair that cannot be evaluated raises error.execution and is ignored
    // (§scxml-5.7); the `<final>` is entered all the same, so both events
    // are raised.
    std::string eventData;
    std::optional<ScriptValue> typedData;
    evaluateDoneData(finalState, eventData, typedData);
    raiseInternal("done.state." + *parent, eventData, std::move(typedData));

    const auto grandparent = document_->parentOf(*parent);
    if (grandparent && document_->isParallel(*grandparent) && stateIsInFinalState(*grandparent)) {
        raiseInternal("done.state." + *grandparent, "", std::nullopt);
    }
}

void StateMachine::raiseInternal(const std::string &eventName, const std::string &eventData,
                                 std::optional<ScriptValue> typedData) {
    if (!eventRaiser_) {
        SCE_LOG_WARN("StateMachine: Cannot queue {} - no event raiser", eventName);
        return;
    }
    // §scxml-5.5: typed data rides the engine-agnostic ScriptValue pipeline
    auto eventRaiserImpl = std::dynamic_pointer_cast<EventRaiserImpl>(eventRaiser_);
    if (eventRaiserImpl && typedData.has_value()) {
        Core::EventMetadata event(eventName, eventData);
        event.typedData = std::move(typedData);
        eventRaiserImpl->raiseEventWithPriority(std::move(event), EventRaiserImpl::EventPriority::INTERNAL);
    } else {
        eventRaiser_->raiseEvent(eventName, eventData);
    }
    SCE_LOG_DEBUG("W3C SCXML: Queued {}", eventName);
}

void StateMachine::executeTransitionContent(const Transition &transition) {
    IStateNode *node = document_->nodeOf(transition.source);
    if (!node) {
        return;
    }
    const auto &transitions = node->getTransitions();
    if (transition.transitionIndex < 0 || static_cast<size_t>(transition.transitionIndex) >= transitions.size()) {
        return;
    }
    executeActionNodes(transitions[static_cast<size_t>(transition.transitionIndex)]->getActionNodes());
}

void StateMachine::executeHistoryDefaultContent(const std::string &history) {
    IStateNode *node = document_->nodeOf(history);
    if (!node || node->getTransitions().empty()) {
        return;
    }
    executeActionNodes(node->getTransitions().front()->getActionNodes());
}

bool StateMachine::stateIsInFinalState(const std::string &state) const {
    const sce_state_id_t number = document_->stateNumber(state);
    if (number == SCE_ENGINE_ABSENT) {
        return false;
    }
    return ::SCE::Engine::sce_engine_is_in_final_state(&document_->tables(), number, engineRun_->configuration.data());
}

void StateMachine::exitInterpreter() {
    // Appendix D's exitInterpreter: every active state exited in exit order, as
    // exitStates exits one (onexit, cancel its invocations, leave the
    // configuration), with no history recorded.
    sce_behaviour_t behaviour = EngineHooks::behaviourOf(*this);
    ::SCE::Engine::sce_engine_exit_interpreter(&behaviour);
}

std::optional<std::vector<std::string>> StateMachine::recordedHistory(const std::string &history) const {
    const sce_history_id_t number = document_->historyNumber(history);
    if (number == SCE_ENGINE_ABSENT) {
        return std::nullopt;
    }
    return engineRun_->record(*document_, number);
}

void StateMachine::finishAtTopLevelFinal() {
    topLevelFinalReached_ = false;
    // §scxml-D-exitInterpreter: the machine has entered a top-level `<final>`,
    // so the interpretation is over — every active state is exited as
    // exitStates exits one (onexit, cancel its invocations, leave the
    // configuration), then the parent session is told (§scxml-6.4.3:
    // done.invoke only after the onexit handlers). The configuration ends
    // empty; where the run ended is `terminalState()`.
    exitInterpreter();
    // docs/adr/0084: the inbox closes with the run, and what was posted before is
    // applied first as a direct call would be now: an event is counted with the
    // rest of what the machine never looked at, and an ending finds its invocation
    // cancelled by the exit above.
    closeInbox();
    recordUnseenQueuedEvents();

    if (completionCallback_) {
        try {
            completionCallback_();
        } catch (const std::exception &e) {
            SCE_LOG_ERROR("StateMachine: Exception in completion callback: {}", e.what());
        }
    }
}

void StateMachine::recordUnseenQueuedEvents() {
    // §scxml-D-exitInterpreter: the loop that would have taken these has
    // ended. An external event still queued was never looked at, which is
    // what `Statistics::unseenExternalEvents` counts; an internal one has both
    // ends inside this document, and ends with it. Emptied rather than left:
    // a host that went on pumping this raiser would hand each one to a machine
    // that refuses it, and it would be counted again — as an external event,
    // whichever queue it was on.
    if (!eventRaiser_) {
        return;
    }
    while (const std::optional<EventMetadata> unseen = eventRaiser_->takeQueuedEvent(EventQueue::External)) {
        noteUnseenEvent(unseen->name);
    }
    while (eventRaiser_->takeQueuedEvent(EventQueue::Internal)) {
        // Nothing to report: the document raised it, and the document is done.
    }
}

std::string StateMachine::getCurrentState() const {
    // W3C SCXML: Thread safety for JSEngine worker thread access
    std::lock_guard<std::mutex> lock(hierarchyManagerMutex_);

    if (!hierarchyManager_) {
        return "";
    }

    return hierarchyManager_->getCurrentState();
}

std::vector<std::string> StateMachine::getActiveStates() const {
    // W3C SCXML: Thread safety for JSEngine worker thread access
    std::lock_guard<std::mutex> lock(hierarchyManagerMutex_);

    if (!hierarchyManager_) {
        SCE_LOG_WARN("StateMachine::getActiveStates: hierarchyManager is null!");
        return {};
    }

    return hierarchyManager_->getActiveStates();
}

bool StateMachine::isRunning() const {
    return isRunning_;
}

bool StateMachine::isStateActive(const std::string &stateId) const {
    // W3C SCXML: Thread safety for JSEngine worker thread access
    std::lock_guard<std::mutex> lock(hierarchyManagerMutex_);

    if (!hierarchyManager_) {
        return false;
    }
    return hierarchyManager_->isStateActive(stateId);
}

bool StateMachine::isStateInFinalState(const std::string &stateId) const {
    if (!model_) {
        SCE_LOG_DEBUG("StateMachine::isStateInFinalState: No model available");
        return false;
    }

    if (stateId.empty()) {
        SCE_LOG_DEBUG("StateMachine::isStateInFinalState: State ID is empty");
        return false;
    }

    auto state = model_->findStateById(stateId);
    bool isFinal = state && state->isFinalState();
    SCE_LOG_DEBUG("StateMachine::isStateInFinalState: stateId='{}', state found: {}, isFinalState: {}", stateId,
                  (void *)state, isFinal);
    return isFinal;
}

bool StateMachine::isInFinalState() const {
    // §scxml-3.7 / §scxml-D-enterStates: only a top-level <final> ends the
    // run — a compound state's <final> child (test294) does not, and neither
    // does a <parallel> whose regions have all completed (§scxml-3.4,
    // test570): it has raised done.state, which still has to be processed. Entering one records it as
    // the terminal state, which is the whole of this answer.
    std::lock_guard<std::mutex> lock(hierarchyManagerMutex_);
    return terminalState_.has_value();
}

std::optional<std::string> StateMachine::terminalState() const {
    std::lock_guard<std::mutex> lock(hierarchyManagerMutex_);
    return terminalState_;
}

void StateMachine::publishEnd(std::optional<std::string> terminalState) {
    std::lock_guard<std::mutex> lock(hierarchyManagerMutex_);
    terminalState_ = std::move(terminalState);
}

int StateMachine::getLastTransitionIndex() const {
    std::lock_guard<std::mutex> lock(recordMutex_);
    return lastTransitionIndex_;
}

std::string StateMachine::getLastTransitionSource() const {
    std::lock_guard<std::mutex> lock(recordMutex_);
    return lastTransitionSource_;
}

std::string StateMachine::getLastTransitionTarget() const {
    std::lock_guard<std::mutex> lock(recordMutex_);
    return lastTransitionTarget_;
}

std::vector<TransitionDescriptorString> StateMachine::getLastEnabledTransitions() const {
    std::lock_guard<std::mutex> lock(recordMutex_);
    return lastEnabledTransitions_;
}

std::vector<TransitionDescriptorString> StateMachine::getLastOptimalTransitions() const {
    std::lock_guard<std::mutex> lock(recordMutex_);
    return lastOptimalTransitions_;
}

bool StateMachine::restoreFromSnapshot(const std::vector<std::string> &states, bool running,
                                       const std::optional<std::string> &terminalState) {
    // Complete state machine restoration for time-travel debugging
    // ARCHITECTURE.md: Template Method pattern - encapsulates restoration lifecycle
    // to prevent temporal coupling and maintain Single Source of Truth

    std::string statesStr;
    for (const auto &s : states) {
        if (!statesStr.empty()) {
            statesStr += ", ";
        }
        statesStr += s;
    }
    SCE_LOG_DEBUG("StateMachine::restoreFromSnapshot: Starting - states: [{}], session: {}", statesStr, sessionId_);

    // Step 1: Ensure JavaScript environment is initialized
    // CRITICAL: JS environment must exist BEFORE state restoration for event processing (Test 192)
    if (!ensureJSEnvironment()) {
        SCE_LOG_ERROR("StateMachine::restoreFromSnapshot: Failed to initialize JS environment for session {}",
                      sessionId_);
        return false;
    }

    // Step 2: Restore state configuration (delegates to internal method)
    // This sets isRunning_ to the recorded flag internally
    restoreActiveStatesDirectly(states, running, terminalState);

    // Verify restoration
    auto restoredStates = getActiveStates();
    std::string restoredStr;
    for (const auto &s : restoredStates) {
        if (!restoredStr.empty()) {
            restoredStr += ", ";
        }
        restoredStr += s;
    }
    SCE_LOG_DEBUG("StateMachine::restoreFromSnapshot: Complete - restored: [{}], running: {}", restoredStr,
                  isRunning_.load());

    return true;
}

void StateMachine::restoreActiveStatesDirectly(const std::vector<std::string> &states, bool running,
                                               const std::optional<std::string> &terminalState) {
    // Time-travel debugging - restore configuration without side effects: the
    // states are written into the configuration and no <onentry> runs.
    // INTERNAL USE ONLY: Called by restoreFromSnapshot() after JS environment initialization

    SCE_LOG_DEBUG("StateMachine::restoreActiveStatesDirectly: Called with {} states", states.size());

    // Mutex scope: Release before getActiveStates() verification to prevent deadlock
    {
        // Thread safety: Lock mutex for hierarchyManager access
        std::lock_guard<std::mutex> lock(hierarchyManagerMutex_);

        if (!hierarchyManager_) {
            SCE_LOG_ERROR("StateMachine::restoreActiveStatesDirectly: hierarchyManager_ is null");
            return;
        }

        // Clear current configuration first
        SCE_LOG_DEBUG("StateMachine::restoreActiveStatesDirectly: Calling hierarchyManager_->reset()");
        hierarchyManager_->reset();

        // Restore states in document order (already provided by vector)
        // No sorting needed - vector from snapshot preserves correct document order (Test 570 fix)
        for (const auto &stateId : states) {
            hierarchyManager_->addStateToConfiguration(stateId);
            SCE_LOG_DEBUG("StateMachine::restoreActiveStatesDirectly: Added state '{}' to configuration", stateId);
        }
        // The engine's configuration, the same states.
        if (engineRun_ && document_) {
            engineRun_->enter(*document_, states);
        }

        // An ended run comes back ended where it ended (§scxml-D-enterStates).
        // The step records that final itself: its configuration is empty
        // (§scxml-D-exitInterpreter), so nothing in `states` could name it.
        // Before the running flag, as the end of a run is published.
        terminalState_ = terminalState;

        // The running flag is the one the step recorded. A child that was
        // running then must come back running to receive its parent's events
        // (Test 192). One whose session had ended must come back ended: when
        // its parent leaves the invoking state, the cancel that follows
        // (§scxml-6.4) purges from the parent's queue what a running session
        // sent (W3C test 252) and keeps what an ended one sent, its
        // done.invoke among them (W3C test 236). Revived as running, an ended
        // child lost its done.invoke to that cancel in a branch taken from
        // the restored step.
        isRunning_ = running;
        // docs/adr/0084: a run restored running takes posts as a started one does,
        // and is in its tree's directory as a started one is; a stop before the
        // restore had closed the inbox.
        if (running) {
            inbox_.state().open();
            enterTree();
        } else {
            treeMembership_.leave();
        }
        SCE_LOG_DEBUG("StateMachine::restoreActiveStatesDirectly: running restored as {}, mutex will release", running);

        // The configuration is the whole of the run state: a `<parallel>`'s
        // regions are its child states in that configuration, read by the
        // shared microstep like any other, so there is nothing further to
        // bring into line with the restored set.
    }  // Mutex released here

    // Verify final state (outside mutex scope to prevent deadlock with getActiveStates())
    SCE_LOG_DEBUG("StateMachine::restoreActiveStatesDirectly: [BEFORE getActiveStates()] Calling getActiveStates()");
    auto finalStates = getActiveStates();
    SCE_LOG_DEBUG("StateMachine::restoreActiveStatesDirectly: [AFTER getActiveStates()] Returned {} states",
                  finalStates.size());
    std::string finalStr;
    for (const auto &s : finalStates) {
        if (!finalStr.empty()) {
            finalStr += ", ";
        }
        finalStr += s;
    }
    SCE_LOG_DEBUG("StateMachine::restoreActiveStatesDirectly: Complete - final states: [{}], running: {}", finalStr,
                  running);
}

bool StateMachine::isInitialStateFinal() const {
    return isStateInFinalState(model_ ? model_->getInitialState() : "");
}

std::string StateMachine::getCurrentEventData() const {
    std::lock_guard<std::mutex> lock(recordMutex_);
    return currentEventData_;
}

const std::string &StateMachine::getSessionId() const {
    return sessionId_;
}

std::shared_ptr<SCXMLModel> StateMachine::getModel() const {
    return model_;
}

StateMachine::Statistics StateMachine::getStatistics() const {
    Statistics stats;
    {
        // What the drive records, copied in one hold of the lock it records
        // under: every count and name below is of one moment of the run.
        std::lock_guard<std::mutex> lock(recordMutex_);
        stats = stats_;
        // The eventless chain is this class's own loop, so unlike the
        // error chain below there is no raiser to ask — the count lives here and
        // is the only reading that separates a machine resting in a stable
        // configuration from one this engine stopped walking.
        stats.truncatedMacrosteps = truncatedMacrosteps_;
        stats.lastTruncatedMacrostepState = lastTruncatedMacrostepState_;
        // The external queue's chain is this class's own loop as well, and its
        // arithmetic is `Core::ExternalEventBudget`'s, shared with the AOT engine.
        stats.truncatedEventChains = externalEventBudget_.cuts();
        stats.lastTruncatedEvent = externalEventBudget_.lastCutHead().value_or(std::string{});
        // §scxml-B-2-8-1: counted here rather than in the executor because the
        // executor binds one event at a time and has nowhere to keep a tally,
        // while this is the object a host holds. The executor answers which rung
        // the LAST binding took; `bindCurrentEvent` turns that into a count.
        stats.undecodablePayloads = undecodablePayloads_;
        stats.lastUndecodablePayloadEvent = lastUndecodablePayloadEvent_;
    }
    // §scxml-3.12.2: the raiser owns the queue an error chain feeds, so it is
    // where the chain is cut and counted; this is where a host already looks.
    if (eventRaiser_) {
        stats.errorCascadeEvents = eventRaiser_->getErrorCascadeEvents();
        stats.lastErrorCascadeEvent = eventRaiser_->getLastErrorCascadeEvent();
    }
    // §scxml-3.13: events handed to a machine that had already stopped. This
    // engine also refuses them through `TransitionResult::success`; the count
    // is what the generated engines can offer, and parity is what makes a
    // document portable between them.
    {
        std::lock_guard<std::mutex> lock(unseenEventsMutex_);
        stats.unseenExternalEvents = unseenExternalEvents_;
        stats.lastUnseenEventName = lastUnseenEventName_;
    }
    return stats;
}

uint32_t StateMachine::getMaxExternalEventsPerCall() const {
    return externalEventBudget_.limit();
}

bool StateMachine::setMaxExternalEventsPerCall(uint32_t limit) {
    return externalEventBudget_.setLimit(limit);
}

bool StateMachine::initializeFromModel() {
    SCE_LOG_DEBUG("StateMachine: Initializing from SCXML model");

    // Extract all states from the model
    const auto &allStates = model_->getAllStates();
    if (allStates.empty()) {
        SCE_LOG_ERROR("StateMachine: No states found in SCXML model");
        return false;
    }

    try {
        // The document as Appendix D reads it: the one engine's rows, and the
        // parents and history defaults a transition's description asks for,
        // answered once; and the run store the engine's procedures write.
        document_ = std::make_unique<InterpreterDocument>(*model_);
        if (document_->documentInitialTargets().empty()) {
            SCE_LOG_ERROR("StateMachine: The document names no initial state and holds no state to default to");
            return false;
        }
        engineRun_ = std::make_unique<EngineRun>(*document_);

        // The configuration
        hierarchyManager_ = std::make_unique<StateHierarchyManager>(model_);

        // SCXML W3C Section 3.6: Auto-register history states from parsed model (SOLID architecture)
        initializeHistoryAutoRegistrar();
        if (historyAutoRegistrar_) {
            historyAutoRegistrar_->autoRegisterHistoryStates(model_, historyManager_.get());
        }

        SCE_LOG_INFO("Model initialized with {} states", allStates.size());
        return true;
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Failed to extract model: {}", e.what());
        return false;
    }
}

bool StateMachine::evaluateCondition(const std::string &condition) {
    if (condition.empty()) {
        SCE_LOG_DEBUG("Empty condition, returning true");
        return true;
    }

    try {
        SCE_LOG_DEBUG("Evaluating condition: '{}'", condition);

        auto future = scriptEngine_.evaluateExpression(sessionId_, condition);
        auto result = future.get();

        if (!SCE::ScriptResultUtils::isSuccess(result)) {
            // §scxml-5.9: Condition evaluation error must raise error.execution
            SCE_LOG_ERROR("W3C SCXML 5.9: Failed to evaluate condition '{}': {}", condition, result.getErrorMessage());

            if (eventRaiser_) {
                eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed,
                                         "Failed to evaluate condition: " + condition);
            }
            return false;
        }

        // Convert result to boolean using integrated JSEngine method
        bool conditionResult = SCE::ScriptResultUtils::resultToBool(result);
        SCE_LOG_DEBUG("Condition '{}' evaluated to: {}", condition, conditionResult ? "true" : "false");

        return conditionResult;

    } catch (const std::exception &e) {
        // §scxml-5.9: Exception during condition evaluation must raise error.execution
        SCE_LOG_ERROR("W3C SCXML 5.9: Exception evaluating condition '{}': {}", condition, e.what());

        if (eventRaiser_) {
            eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed,
                                     "Exception evaluating condition: " + condition);
        }
        return false;
    }
}

void StateMachine::recordTruncatedMacrostep() {
    // The chain was still going one microstep past the budget,
    // which is the case the specification's Principles and Constraints call a
    // macrostep that does not terminate. Publish the refusal: the
    // configuration left behind is not the stable one the clause promises, and
    // every other reading a host has — the current state, `isRunning()`, the
    // call returning — says the opposite.
    const std::string truncatedIn = getCurrentState();
    {
        std::lock_guard<std::mutex> lock(recordMutex_);
        ++truncatedMacrosteps_;
        lastTruncatedMacrostepState_ = truncatedIn;
    }
    macrostepTruncated_ = true;
    SCE_LOG_ERROR("W3C SCXML: macrostep still going after {} microsteps in state '{}'; stopped taking them",
                  MAX_MACROSTEP_MICROSTEPS, truncatedIn);
    SCE_LOG_ERROR("W3C SCXML: Check for a circular eventless transition or a <raise> that answers itself");
}

bool StateMachine::mayTakeMicrostep() {
    if (macrostepTruncated_) {
        // Already refused this macrostep; the same chain does not get a second
        // budget for asking again.
        return false;
    }
    if (macrostepMicrostepsTaken_ < MAX_MACROSTEP_MICROSTEPS) {
        return true;
    }
    // Work is still queued one microstep past the budget, which is the case
    // the specification calls a macrostep that does not terminate. The event
    // stays where it is; this publishes the refusal.
    recordTruncatedMacrostep();
    return false;
}

bool StateMachine::ensureJSEnvironment() {
    if (jsEnvironmentReady_) {
        return true;
    }

    return setupJSEnvironment();
}

bool StateMachine::setupJSEnvironment() {
    SCE_LOG_DEBUG("StateMachine: Script engine available for session setup");

    // Create JavaScript session only if it doesn't exist (for invoke scenarios)
    // Check if session already exists (created by InvokeExecutor for child sessions)
    bool sessionExists = scriptEngine_.hasSession(sessionId_);

    if (!sessionExists) {
        // Create new session for standalone StateMachine
        if (!scriptEngine_.createSession(sessionId_)) {
            SCE_LOG_ERROR("StateMachine: Failed to create JavaScript session");
            return false;
        }
        SCE_LOG_DEBUG("StateMachine: Created new JavaScript session: {}", sessionId_);
    } else {
        SCE_LOG_DEBUG("StateMachine: Using existing JavaScript session (injected): {}", sessionId_);
    }

    // §scxml-5.10: Set up read-only system variables (_sessionid, _name, _ioprocessors)
    std::string sessionName = model_ && !model_->getName().empty() ? model_->getName() : "StateMachine";
    auto ioProcessors = IOProcessorHelper::build(sessionId_, basicHttpAccessUri_);
    auto setupResult = scriptEngine_.setupSystemVariables(sessionId_, sessionName, ioProcessors).get();
    if (!setupResult.isSuccess()) {
        SCE_LOG_ERROR("StateMachine: Failed to setup system variables: {}", setupResult.getErrorMessage());
        return false;
    }

    // Register state query callback for In() function support (§scxml-5.9.1)
    // Uses IScriptEngine interface method instead of JSEngine-specific setStateMachine()
    // RACE CONDITION FIX: Capture weak_ptr to prevent heap-use-after-free (W3C Test 530)
    std::weak_ptr<StateMachine> weakSelf = shared_from_this();
    scriptEngine_.setStateQueryCallback(
        [weakSelf](const std::string &stateId) -> bool {
            if (auto sm = weakSelf.lock()) {
                return sm->isStateActive(stateId);
            }
            return false;
        },
        sessionId_);
    SCE_LOG_DEBUG("StateMachine: Registered state query callback for In() function support");

    // §scxml-5.3: Initialize data model (delegated to DataModelInitializer)
    dataModelInit_ = std::make_unique<DataModelInitializer>(model_, sessionId_, scriptEngine_);
    dataModelInit_->setEventRaiser(eventRaiser_);
    if (model_) {
        // §scxml-6.4: the values the invoking session handed are the initial
        // values of the top-level <data> they name, declared in their place
        // before any state <data> and the top-level <script>; the start takes
        // them once, and drops what names no top-level <data>.
        dataModelInit_->initializeAllDataItems(model_->getBinding(), handedValues_);
    }
    handedValues_.clear();

    // Initialize ActionExecutor and ExecutionContext (needed for script execution)
    if (!initializeActionExecutor()) {
        SCE_LOG_ERROR("StateMachine: Failed to initialize action executor");
        return false;
    }

    // §scxml-5.8: Execute top-level scripts AFTER datamodel init, BEFORE start()
    // §scxml-5.8.2: a <script> that is a child of <scxml> is evaluated at document
    // load time; every other <script> runs as ordinary executable content.
    if (model_) {
        const auto &topLevelScripts = model_->getTopLevelScripts();
        if (!topLevelScripts.empty()) {
            SCE_LOG_INFO("StateMachine: Executing {} top-level script(s) at document load time (W3C SCXML 5.8)",
                         topLevelScripts.size());

            for (size_t i = 0; i < topLevelScripts.size(); ++i) {
                const auto &script = topLevelScripts[i];

                if (!script) {
                    SCE_LOG_WARN("StateMachine: Null script at index {} - skipping (W3C SCXML 5.8)", i);
                    continue;
                }

                if (!executionContext_) {
                    SCE_LOG_ERROR("StateMachine: ExecutionContext is null - cannot execute scripts (W3C SCXML 5.8)");
                    return false;
                }

                SCE_LOG_DEBUG("StateMachine: Executing top-level script #{} (W3C SCXML 5.8)", i + 1);
                bool success = script->execute(*executionContext_);
                if (!success) {
                    SCE_LOG_ERROR(
                        "StateMachine: Top-level script #{} execution failed (W3C SCXML 5.8) - document rejected",
                        i + 1);
                    return false;  // §scxml-5.8: Script failure rejects document
                }
            }
            SCE_LOG_DEBUG("StateMachine: All {} top-level script(s) executed successfully (W3C SCXML 5.8)",
                          topLevelScripts.size());
        }
    }

    // Pass EventDispatcher to ActionExecutor if it was set before initialization
    if (eventDispatcher_ && actionExecutor_) {
        auto actionExecutorImpl = std::dynamic_pointer_cast<ActionExecutorImpl>(actionExecutor_);
        if (actionExecutorImpl) {
            actionExecutorImpl->setEventDispatcher(eventDispatcher_);
            SCE_LOG_DEBUG(
                "StateMachine: EventDispatcher passed to ActionExecutor during JS environment setup for session: {}",
                sessionId_);
        }
    }

    // docs/adr/0084, D4: the tree's event processors, which a host-served <send> asks
    if (cachedExecutorImpl_) {
        cachedExecutorImpl_->setHostEventProcessors(eventProcessors_);
    }

    // The host of the machine's `<sce:action>`s, if one was installed before start
    if (nativeActionHost_ && cachedExecutorImpl_) {
        cachedExecutorImpl_->setNativeActionHost(nativeActionHost_);
    }

    // docs/adr/0172, D2 and D3: whether the document takes a turn's sample, which a
    // lowered document declares as its data model is initialised (above); each turn
    // that opens from here on takes it (`MacrostepScope`).
    if (cachedExecutorImpl_) {
        cachedExecutorImpl_->readTurnSampleDeclaration();
    }

    // Pass EventRaiser to ActionExecutor if available
    if (eventRaiser_ && actionExecutor_) {
        actionExecutor_->setEventRaiser(eventRaiser_);
        SCE_LOG_DEBUG("StateMachine: EventRaiser passed to ActionExecutor for session: {}", sessionId_);
    }

    // W3C SCXML: Auto-initialize EventRaiser if not already set (for standalone StateMachine)
    // This ensures done.state events can be queued during start() when parallel regions complete
    if (!eventRaiser_) {
        auto eventRaiser = std::make_shared<EventRaiserImpl>();
        setEventRaiser(eventRaiser);
        EventRaiserService::getInstance().registerEventRaiser(sessionId_, eventRaiser);
        SCE_LOG_DEBUG("StateMachine: Auto-initialized EventRaiser for session: {}", sessionId_);
    }

    // Register EventRaiser with JSEngine after session creation
    // This handles both cases: EventRaiser set before session creation (deferred) and after
    if (eventRaiser_) {
        // Use EventRaiserService for centralized registration
        if (EventRaiserService::getInstance().registerEventRaiser(sessionId_, eventRaiser_)) {
            SCE_LOG_DEBUG("StateMachine: EventRaiser registered via Service after session creation for session: {}",
                          sessionId_);
        } else {
            SCE_LOG_DEBUG("StateMachine: EventRaiser already registered for session: {}", sessionId_);
        }
    }

    jsEnvironmentReady_ = true;
    SCE_LOG_DEBUG("StateMachine: JavaScript environment setup completed");
    return true;
}

void StateMachine::updateStatistics() {
    std::string currentState = getCurrentState();
    std::lock_guard<std::mutex> lock(recordMutex_);
    stats_.currentState = std::move(currentState);
    stats_.isRunning = isRunning_.load();
}

bool StateMachine::initializeActionExecutor() {
    try {
        // Create ActionExecutor using the same session as StateMachine
        actionExecutor_ = std::make_shared<ActionExecutorImpl>(sessionId_, scriptEngine_);

        // Cache the pointer to avoid dynamic_pointer_cast overhead in hot path
        cachedExecutorImpl_ = dynamic_cast<ActionExecutorImpl *>(actionExecutor_.get());

        // Inject EventRaiser if already set via builder pattern
        if (eventRaiser_) {
            actionExecutor_->setEventRaiser(eventRaiser_);
            SCE_LOG_DEBUG("StateMachine: EventRaiser injected to ActionExecutor during initialization for session: {}",
                          sessionId_);
        }

        // Create ExecutionContext with shared_ptr and sessionId
        executionContext_ = std::make_shared<ExecutionContextImpl>(actionExecutor_, sessionId_);

        SCE_LOG_DEBUG("ActionExecutor and ExecutionContext initialized for session: {}", sessionId_);
        return true;
    } catch (const std::exception &e) {
        SCE_LOG_ERROR("Failed to initialize ActionExecutor: {}", e.what());
        return false;
    }
}

bool StateMachine::executeActionNodes(const std::vector<std::shared_ptr<SCE::IActionNode>> &actions) {
    if (!executionContext_) {
        SCE_LOG_WARN("StateMachine: ExecutionContext not initialized, skipping action node execution");
        return true;  // Not a failure, just no actions to execute
    }

    bool allSucceeded = true;

    // §scxml-4.9: the elements of a block run in document order, and once one of them
    // raises an error the remaining elements of that block are not processed.
    for (const auto &action : actions) {
        if (!action) {
            SCE_LOG_WARN("StateMachine: Null action node encountered, skipping");
            continue;
        }

        try {
            SCE_LOG_DEBUG("Executing action: {}", action->getActionType());
            if (action->execute(*executionContext_)) {
                SCE_LOG_DEBUG("Successfully executed action: {}", action->getActionType());
            } else {
                SCE_LOG_WARN("Failed to execute action: {} - W3C compliance: stopping remaining actions",
                             action->getActionType());
                allSucceeded = false;
                // W3C SCXML specification: If error occurs in executable content,
                // processor MUST NOT process remaining elements in the block
                break;
            }
        } catch (const std::exception &e) {
            SCE_LOG_WARN("Exception executing action {}: {} - W3C compliance: stopping remaining actions",
                         action->getActionType(), e.what());
            allSucceeded = false;
            // W3C SCXML specification: If error occurs in executable content,
            // processor MUST NOT process remaining elements in the block
            break;
        }
    }

    // W3C SCXML compliance: Return true only if all actions succeeded or no actions to execute
    // If any action failed, we stopped execution per W3C spec, so return false to indicate failure
    return actions.empty() || allSucceeded;
}

bool StateMachine::executeExitActions(const std::string &stateId) {
    if (!model_) {
        return true;  // No model, no actions to execute
    }

    // Find the StateNode in the SCXML model
    auto stateNode = model_->findStateById(stateId);
    if (!stateNode) {
        SCE_LOG_DEBUG("State {} not found in SCXML model, skipping exit actions", stateId);
        return true;  // Not an error if state not found in model
    }

    // §scxml-3.9: Execute block-based exit actions — a `<parallel>`'s like any
    // other state's: its regions are states of their own, exited before it
    const auto &exitBlocks = stateNode->getExitActionBlocks();
    if (!exitBlocks.empty()) {
        SCE_LOG_DEBUG("W3C SCXML 3.9: Executing {} exit action blocks for state: {}", exitBlocks.size(), stateId);

        // §scxml-3.9: Build lambda blocks for EntryExitHelper
        // ARCHITECTURE.md Zero Duplication: Delegate to shared Helper (lines 311-373)
        std::vector<std::function<void()>> exitLambdas;
        for (const auto &exitBlock : exitBlocks) {
            exitLambdas.push_back([&, exitBlock]() {
                // §scxml-3.9: Each onexit handler is a separate block
                if (!executeActionNodes(exitBlock)) {
                    SCE_LOG_WARN("W3C SCXML 3.9: Exit action block failed, continuing with remaining blocks");
                    // Lambda return stops THIS block only, next block continues per W3C spec
                }
            });
        }

        // §scxml-3.9: Delegate to EntryExitHelper (Single Source of Truth)
        SCE::Core::EntryExitHelper<InterpreterPolicy, IEventRaiser>::executeExitBlocks(exitLambdas, *eventRaiser_,
                                                                                       stateId);

        // W3C SCXML: State exit succeeds even if some action blocks fail
        return true;
    }

    return true;
}

void StateMachine::initializeHistoryManager() {
    SCE_LOG_DEBUG("StateMachine: Initializing History Manager with SOLID architecture");

    // Create state provider function for dependency injection
    auto stateProvider = [this](const std::string &stateId) -> std::shared_ptr<IStateNode> {
        if (!model_) {
            return nullptr;
        }
        // Find state by ID in the shared_ptr vector
        auto allStates = model_->getAllStates();
        for (const auto &state : allStates) {
            if (state && state->getId() == stateId) {
                return state;
            }
        }
        return nullptr;
    };

    // §scxml-3.10: Create validator for history operations
    auto validator = std::make_unique<HistoryValidator>(stateProvider);

    // §scxml-3.10: Create HistoryManager using shared HistoryHelper (Zero Duplication with AOT)
    historyManager_ = std::make_unique<HistoryManager>(stateProvider, std::move(validator));

    SCE_LOG_INFO("StateMachine: History Manager initialized - using shared HistoryHelper");
}

void StateMachine::initializeHistoryAutoRegistrar() {
    SCE_LOG_DEBUG("StateMachine: Initializing History Auto-Registrar with SOLID architecture");

    // Create state provider function for dependency injection (same as history manager)
    auto stateProvider = [this](const std::string &stateId) -> std::shared_ptr<IStateNode> {
        if (!model_) {
            return nullptr;
        }
        // Find state by ID in the model
        auto allStates = model_->getAllStates();
        for (const auto &state : allStates) {
            if (state && state->getId() == stateId) {
                return state;
            }
        }
        return nullptr;
    };

    // Create HistoryStateAutoRegistrar with dependency injection
    historyAutoRegistrar_ = std::make_unique<HistoryStateAutoRegistrar>(stateProvider);

    SCE_LOG_INFO("StateMachine: History Auto-Registrar initialized with SOLID dependencies");
}

bool StateMachine::registerHistoryState(const std::string &historyStateId, const std::string &parentStateId,
                                        HistoryType type, const std::string &defaultStateId) {
    if (!historyManager_) {
        SCE_LOG_ERROR("StateMachine: History Manager not initialized");
        return false;
    }

    return historyManager_->registerHistoryState(historyStateId, parentStateId, type, defaultStateId);
}

bool StateMachine::isHistoryState(const std::string &stateId) const {
    if (!historyManager_) {
        return false;
    }

    return historyManager_->isHistoryState(stateId);
}

void StateMachine::clearAllHistory() {
    // The records the engine's procedures write as a parent exits, which a
    // `<history>` is entered by: the host clears and reads them from its own
    // thread, never inside a microstep that writes them.
    std::lock_guard<std::recursive_mutex> lock(historyRecordsMutex_);
    if (historyManager_) {
        historyManager_->clearAllHistory();
    }
    if (engineRun_) {
        std::fill(engineRun_->records.begin(), engineRun_->records.end(), 0U);
        std::fill(engineRun_->recorded.get(), engineRun_->recorded.get() + engineRun_->histories, false);
    }
}

std::vector<HistoryEntry> StateMachine::getHistoryEntries() const {
    std::lock_guard<std::recursive_mutex> lock(historyRecordsMutex_);
    if (!engineRun_ || !document_) {
        return {};
    }
    std::vector<HistoryEntry> entries;
    for (uint16_t number = 0U; number < engineRun_->histories; ++number) {
        std::optional<std::vector<std::string>> recorded = engineRun_->record(*document_, number);
        if (!recorded) {
            continue;
        }
        HistoryEntry entry;
        entry.parentStateId = document_->historyParent(document_->historyAt(number));
        entry.type = sce_tables_history_deep(&document_->tables(), number) ? HistoryType::DEEP : HistoryType::SHALLOW;
        entry.recordedStateIds = std::move(*recorded);
        // The store keeps what was recorded, not when.
        entry.timestamp = std::chrono::steady_clock::time_point{};
        entry.isValid = true;
        entries.push_back(std::move(entry));
    }
    return entries;
}

void StateMachine::executeOnEntryActions(const std::string &stateId) {
    if (!model_) {
        SCE_LOG_ERROR("Cannot execute onentry actions: SCXML model is null");
        return;
    }

    // Find the state node
    auto stateNode = model_->findStateById(stateId);
    if (!stateNode) {
        SCE_LOG_ERROR("Cannot find state node for onentry execution: {}", stateId);
        return;
    }

    // §scxml-3.8: Get entry action blocks from the state
    const auto &entryBlocks = stateNode->getEntryActionBlocks();
    if (entryBlocks.empty()) {
        SCE_LOG_DEBUG("No onentry actions to execute for state: {}", stateId);
        return;
    }

    SCE_LOG_DEBUG("W3C SCXML 3.8: Executing {} onentry action blocks for state: {}", entryBlocks.size(), stateId);

    // §scxml-3.8: Build lambda blocks for EntryExitHelper
    // ARCHITECTURE.md Zero Duplication: Delegate to shared Helper (lines 311-373)
    std::vector<std::function<void()>> lambdaBlocks;
    for (const auto &actionBlock : entryBlocks) {
        lambdaBlocks.push_back([&, actionBlock]() {
            // Execute all actions in this block
            for (const auto &action : actionBlock) {
                if (!action) {
                    SCE_LOG_WARN("Null onentry action found in state: {}", stateId);
                    continue;
                }

                SCE_LOG_DEBUG("StateMachine: Executing onentry action: {} in state: {}", action->getActionType(),
                              stateId);

                // Create execution context for the action
                if (actionExecutor_) {
                    auto sharedActionExecutor =
                        std::shared_ptr<IActionExecutor>(actionExecutor_.get(), [](IActionExecutor *) {});
                    ExecutionContextImpl context(sharedActionExecutor, sessionId_);

                    // Execute the action
                    if (!action->execute(context)) {
                        SCE_LOG_WARN("StateMachine: Failed to execute onentry action: {} - W3C SCXML 3.8: "
                                     "stopping remaining actions in THIS block only",
                                     action->getActionType());
                        // §scxml-3.8: If error occurs, stop THIS block via lambda return
                        return;
                    } else {
                        SCE_LOG_DEBUG("StateMachine: Successfully executed onentry action: {} in state: {}",
                                      action->getActionType(), stateId);
                    }
                } else {
                    SCE_LOG_ERROR("Cannot execute onentry action: ActionExecutor is null");
                    return;
                }
            }
        });
    }

    // §scxml-3.8: Delegate to EntryExitHelper (Single Source of Truth)
    // ARCHITECTURE.md Zero Duplication: Shared block orchestration between Interpreter and AOT
    SCE::Core::EntryExitHelper<InterpreterPolicy, IEventRaiser>::executeEntryBlocks(lambdaBlocks, *eventRaiser_,
                                                                                    stateId);
}

// §scxml-G-7: the host of the machine's `<sce:action>`s
void StateMachine::setNativeActionHost(std::shared_ptr<INativeActionHost> host) {
    nativeActionHost_ = std::move(host);
    simulatedNativeActionHostAccepted_ = false;
    if (cachedExecutorImpl_) {
        cachedExecutorImpl_->setNativeActionHost(nativeActionHost_);
    }
}

// docs/adr/0038: the same host seam, with the caller's statement that the host only
// simulates the duties and that is intended.
void StateMachine::setSimulatedNativeActionHost(std::shared_ptr<INativeActionHost> host) {
    setNativeActionHost(std::move(host));
    simulatedNativeActionHostAccepted_ = true;
}

std::shared_ptr<INativeActionHost> StateMachine::getNativeActionHost() const {
    return nativeActionHost_;
}

bool StateMachine::acceptsSimulatedNativeActionHost() const {
    return simulatedNativeActionHostAccepted_;
}

// SCE_MESH.md, Child Sessions in Mesh: the factory the invoke handler asks for
// the router of each child this machine starts.
void StateMachine::registerChildMeshRouters(ChildMeshRouters factory) {
    childMeshRouters_ = std::move(factory);
}

const ChildMeshRouters &StateMachine::getChildMeshRouters() const {
    return childMeshRouters_;
}

// ── The host processor door (docs/adr/0084, D4 and D6) ───────────────────

void StateMachine::registerEventProcessor(const std::string &processorType, HostSendHandler handler) {
    SendHelper::refuseReservedHostType("registerEventProcessor", processorType);
    eventProcessors_->handlers[processorType] = std::move(handler);
}

bool StateMachine::hasEventProcessor(const std::string &processorType) const {
    return eventProcessors_->handlers.find(processorType) != eventProcessors_->handlers.end();
}

void StateMachine::registerInvoker(const std::string &processorType, HostInvokeHandler handler) {
    SendHelper::refuseReservedHostType("registerInvoker", processorType);
    invokers_->handlers[processorType] = std::move(handler);
}

bool StateMachine::hasInvoker(const std::string &processorType) const {
    return invokers_->handlers.find(processorType) != invokers_->handlers.end();
}

void StateMachine::registerMeshRpcInvoker(HostInvokeHandler router) {
    // SCE_MESH.md §19: the router is installed by the call that names itself one,
    // so the reserved type is written here and nowhere else.
    invokers_->handlers[std::string(MESH_RPC_INVOKE_TYPE)] = std::move(router);
}

void StateMachine::adoptHostProcessorsOf(const StateMachine &parent) {
    invokers_ = parent.invokers_;
    // docs/adr/0150, D6: every session of a tree holds its root's incarnation.
    incarnation_ = parent.incarnation_;
    eventProcessors_ = parent.eventProcessors_;
    // docs/adr/0084, D2 as amended at step 10: the tree's directory, which this
    // session enters when it starts.
    treeSessions_ = parent.treeSessions_;
    if (cachedExecutorImpl_) {
        cachedExecutorImpl_->setHostEventProcessors(eventProcessors_);
    }
}

bool StateMachine::performHostInvoke(const HostInvokeRequest &request) {
    const auto report = hostInvokes_.start(*invokers_, request, sessionId_, incarnation_, *hostInvokeDeadlines_,
                                           [this] { return hostInvokeDeadlines_->nowUs(); });
    if (!report.has_value()) {
        return false;
    }
    raiseHostInvokeReport(*report);
    return true;
}

bool StateMachine::cancelHostInvoke(const std::string &processorType, const std::string &invokeId) {
    return hostInvokes_.cancel(*invokers_, processorType, invokeId, *hostInvokeDeadlines_);
}

bool StateMachine::completeHostInvoke(const std::string &processorType, const std::string &invokeId, uint64_t token,
                                      const std::string &doneData, const std::optional<Core::EventOrigin> &origin) {
    return endHostInvokeHere(HostInvokeEnding{/*processorType=*/processorType,
                                              /*invokeId=*/invokeId,
                                              /*token=*/token,
                                              /*done=*/true,
                                              /*data=*/doneData,
                                              /*origin=*/origin});
}

bool StateMachine::failHostInvoke(const std::string &processorType, const std::string &invokeId, uint64_t token,
                                  const std::string &errorData, const std::optional<Core::EventOrigin> &origin) {
    return endHostInvokeHere(HostInvokeEnding{/*processorType=*/processorType,
                                              /*invokeId=*/invokeId,
                                              /*token=*/token,
                                              /*done=*/false,
                                              /*data=*/errorData,
                                              /*origin=*/origin});
}

bool StateMachine::endHostInvokeHere(const HostInvokeEnding &ending) {
    return applyAsOwner(
        [&] {
            return endHostInvoke(ending.processorType, ending.invokeId, ending.token, !ending.done, ending.data,
                                 ending.origin);
        },
        InboxHostInvokeEnding{ending});
}

HostInvokeEndOutcome StateMachine::endHostInvokeIn(const std::string &sessionId, const HostInvokeEnding &ending) {
    // docs/adr/0084, D2 as amended at step 10: the session is found in the tree's
    // directory, safe to read from any thread, and takes the ending through its own
    // door (`endHostInvokeHere`), which applies it, drives it, or posts it to its
    // inbox while another thread runs it.
    return treeSessions_->endHostInvokeIn(sessionId, ending);
}

HostInvokeEndOutcome StateMachine::completeHostInvokeIn(const std::string &sessionId, const std::string &processorType,
                                                        const std::string &invokeId, uint64_t token,
                                                        const std::string &doneData) {
    return endHostInvokeIn(sessionId, HostInvokeEnding{/*processorType=*/processorType,
                                                       /*invokeId=*/invokeId,
                                                       /*token=*/token,
                                                       /*done=*/true,
                                                       /*data=*/doneData,
                                                       /*origin=*/std::nullopt});
}

HostInvokeEndOutcome StateMachine::failHostInvokeIn(const std::string &sessionId, const std::string &processorType,
                                                    const std::string &invokeId, uint64_t token,
                                                    const std::string &errorData) {
    return endHostInvokeIn(sessionId, HostInvokeEnding{/*processorType=*/processorType,
                                                       /*invokeId=*/invokeId,
                                                       /*token=*/token,
                                                       /*done=*/false,
                                                       /*data=*/errorData,
                                                       /*origin=*/std::nullopt});
}

bool StateMachine::applyAsOwner(const std::function<bool()> &apply, InboxInput posted) {
    // ARCHITECTURE.md "Engine Threading": an ending changes the invocation table
    // and the queues, so it is applied by the owner. A call made from inside the
    // running macrostep is applied there, and its loop takes what it queued; one
    // made while another thread runs the machine is posted for that thread, and
    // answers whether the inbox took it.
    switch (standHere()) {
    case Standing::Running:
        return apply();
    case Standing::Busy:
        return post(std::move(posted));
    case Standing::Claimed:
        break;
    }
    // No thread ran the machine: this call is a drive of its own, whose main event
    // loop then takes what it queued.
    DriveHold hold(*this, true);
    bool applied = false;
    {
        MacrostepScope macrostep(*this);
        // What other threads posted before this call, and the machine's last drive
        // left for this one, is applied first, in the order the inbox took it. A
        // machine not running applies none of it: before its first run it waits
        // for the run.
        if (isRunning_) {
            (void)drainInbox();
        }
        applied = apply();
        if (isRunning_) {
            if (eventRaiser_) {
                eventRaiser_->resetErrorCascadeDepth();
            }
            macrostepTruncated_ = false;
            macrostepMicrostepsTaken_ = 0;
            runMainEventLoop();
            if (topLevelFinalReached_) {
                finishAtTopLevelFinal();
            }
        }
    }
    updateStatistics();
    hold.finish();
    return applied;
}

bool StateMachine::endHostInvoke(const std::string &processorType, const std::string &invokeId, uint64_t token,
                                 bool failed, const std::string &data, const std::optional<Core::EventOrigin> &origin) {
    const auto ended = hostInvokes_.endRun(processorType, invokeId, token, failed, data, origin, *hostInvokeDeadlines_);
    if (!ended.has_value()) {
        return false;
    }
    raiseHostInvokeEvent(ended->eventName(), ended->data, ended->invokeId, ended->origin);
    return true;
}

void StateMachine::raiseHostInvokeReport(const Core::HostInvokeReport &report) {
    if (const auto *notStarted = std::get_if<Core::HostInvokeNotStarted>(&report)) {
        // An invocation that could not start is an error of the element.
        if (eventRaiser_) {
            eventRaiser_->raiseEvent("error.execution", notStarted->reason);
        }
    } else if (const auto *completed = std::get_if<Core::HostInvokeCompletedAtOnce>(&report)) {
        // A completion the host returned with the start takes the door a later one takes.
        (void)endHostInvoke(completed->processorType, completed->invokeId, completed->token, false, completed->doneData,
                            std::nullopt);
    } else if (const auto *timedOut = std::get_if<Core::HostInvokeTimedOut>(&report)) {
        raiseHostInvokeEvent(timedOut->eventName(), Core::HostInvokeTimedOut::data(), timedOut->invokeId, std::nullopt);
    }
}

void StateMachine::expireHostInvoke(const HostInvokeDeadline &deadline) {
    hostInvokeDeadlines_->forget(deadline.token);
    // docs/adr/0084, D8: the deadline comes due on the scheduler's thread, and is
    // judged by the thread running the machine, posted to it when that is another.
    (void)applyAsOwner(
        [&] {
            raiseHostInvokeReport(hostInvokes_.expire(*invokers_, deadline));
            return true;
        },
        InboxHostInvokeDeadline{deadline});
}

void StateMachine::raiseHostInvokeEvent(const std::string &name, const std::string &data, const std::string &invokeId,
                                        const std::optional<Core::EventOrigin> &origin) {
    // An event of the invocation, from outside the machine: the external queue,
    // carrying the invocation's id, and the origin the host named for it in its
    // own terms, or none — never the SCXML processor's type by default
    // (docs/adr/0090), so the generated engine and this one agree.
    Core::EventMetadata event(name, data, "external", "", invokeId, origin);
    // Read as the raiser reads the data of every event it is handed.
    if (!data.empty()) {
        event.typedData = EventDataHelper::jsonStringToScriptValue(data);
    }
    // It joins the external queue behind what other threads posted before it.
    applyHeldBeforeExternalEnqueue();
    if (!eventRaiser_ || !eventRaiser_->enqueue(event, EventQueue::External)) {
        SCE_LOG_WARN("StateMachine: '{}' of a host-run invocation has no event queue to take it", name);
        noteUnseenEvent(name);
    }
}

// EventDispatcher management
void StateMachine::setEventDispatcher(std::shared_ptr<IEventDispatcher> eventDispatcher) {
    eventDispatcher_ = eventDispatcher;

    // Pass EventDispatcher to ActionExecutor for send actions
    if (actionExecutor_) {
        auto actionExecutorImpl = std::dynamic_pointer_cast<ActionExecutorImpl>(actionExecutor_);
        if (actionExecutorImpl) {
            actionExecutorImpl->setEventDispatcher(eventDispatcher);
            SCE_LOG_DEBUG("StateMachine: EventDispatcher passed to ActionExecutor for session: {}", sessionId_);
        }
    }

    // Pass EventDispatcher to InvokeExecutor for child session management
    if (invokeExecutor_) {
        invokeExecutor_->setEventDispatcher(eventDispatcher);
        SCE_LOG_DEBUG("StateMachine: EventDispatcher passed to InvokeExecutor for session: {}", sessionId_);

        // W3C SCXML Test 192: Set parent StateMachine for completion callback state checking
        // Only set if this StateMachine is managed by shared_ptr (not during construction)
        // This will be set later in executeInvoke() when actually needed
    }
}

// §scxml-6.4.3: Completion callback management
void StateMachine::setCompletionCallback(CompletionCallback callback) {
    completionCallback_ = callback;
    SCE_LOG_DEBUG("StateMachine: Completion callback {} for session: {}", callback ? "set" : "cleared", sessionId_);
}

// EventRaiser management
void StateMachine::setEventRaiser(std::shared_ptr<IEventRaiser> eventRaiser) {
    SCE_LOG_DEBUG("StateMachine: setEventRaiser called for session: {}", sessionId_);
    // A raiser this machine no longer takes posts nothing to its inbox.
    if (eventRaiser_ && eventRaiser_ != eventRaiser) {
        if (const auto previous = std::dynamic_pointer_cast<EventRaiserImpl>(eventRaiser_)) {
            previous->clearForeignEntry();
        }
    }
    eventRaiser_ = eventRaiser;

    // SCXML W3C compliance: Set EventRaiser callback to StateMachine's processEvent
    // This allows events generated by raise actions to actually trigger state transitions
    if (eventRaiser_) {
        auto eventRaiserImpl = std::dynamic_pointer_cast<EventRaiserImpl>(eventRaiser_);
        if (eventRaiserImpl) {
            SCE_LOG_DEBUG(
                "StateMachine: EventRaiser callback setup - EventRaiser instance: {}, StateMachine instance: {}",
                (void *)eventRaiserImpl.get(), (void *)this);
            // Set StateMachine's dispatch entry point as EventRaiser callback.
            // `processDispatchedEvent`, not `processEvent`: the raiser has
            // already established which queue this event came off, and the
            // host-facing overload would overwrite that with "external" and
            // hand an internal event to every autoforward child.
            eventRaiserImpl->setEventCallback([this](const std::string &eventName,
                                                     const std::string &eventData) -> bool {
                if (isRunning_) {
                    SCE_LOG_DEBUG("EventRaiser callback: StateMachine::processDispatchedEvent called - event: '{}', "
                                  "data: '{}', StateMachine instance: {}",
                                  eventName, eventData, (void *)this);
                    // Use 2-parameter version (no originSessionId from old callback)
                    auto result = processDispatchedEvent(eventName, eventData);
                    SCE_LOG_DEBUG("EventRaiser callback: processEvent result - success: {}, state transition: {} -> {}",
                                  result.success, result.fromState, result.toState);
                    return result.success;
                } else {
                    SCE_LOG_WARN("EventRaiser callback: StateMachine not running - ignoring event '{}'", eventName);
                    return false;
                }
            });
            SCE_LOG_DEBUG(
                "StateMachine: EventRaiser callback set to processEvent - session: {}, EventRaiser instance: {}",
                sessionId_, (void *)eventRaiserImpl.get());

            // docs/adr/0084, D8: a raise the raiser would queue, made on a thread
            // that is not running this machine while another thread is (a delayed
            // `<send>` the scheduler fires, a child reporting from its own thread,
            // a Mesh router's or an HTTP listener's delivery), is posted to this
            // machine's inbox, and the thread running it applies it at its next
            // macrostep boundary. The queues stay the owner's.
            eventRaiserImpl->setForeignEntry(EventRaiserImpl::ForeignEntry{
                [this] { return !inbox_.state().isOwnerHere(); },
                [this](Core::EventMetadata &&event, EventQueue queue) {
                    return post(InboxEvent{std::move(event), queue == EventQueue::External});
                },
                // docs/adr/0084, D2: what was posted before an event this machine
                // puts on the external queue itself is applied first.
                [this] { applyHeldBeforeExternalEnqueue(); }});
        }
    }

    // Register EventRaiser with JSEngine for #_invokeid target support
    // Use EventRaiserService for centralized registration
    if (eventRaiser_) {
        if (EventRaiserService::getInstance().registerEventRaiser(sessionId_, eventRaiser_)) {
            SCE_LOG_DEBUG("StateMachine: EventRaiser registered via Service for session: {}", sessionId_);
        } else {
            SCE_LOG_DEBUG("StateMachine: EventRaiser registration deferred or already exists for session: {}",
                          sessionId_);
        }
    }

    // Pass EventRaiser to ActionExecutor if it exists (during build phase)
    if (actionExecutor_) {
        actionExecutor_->setEventRaiser(eventRaiser);
        SCE_LOG_DEBUG("StateMachine: EventRaiser passed to ActionExecutor for session: {}", sessionId_);
    }
    // Note: If ActionExecutor doesn't exist yet, it will be set during loadSCXMLFromString
}

bool StateMachine::raiseExternalEvent(const std::string &eventName, const std::string &eventData,
                                      const std::optional<Core::EventOrigin> &origin) {
    if (!eventRaiser_) {
        SCE_LOG_WARN("StateMachine: Cannot raise external event - no EventRaiser");
        return false;
    }
    Core::EventMetadata event(eventName, eventData);
    event.origin = origin;
    return eventRaiser_->raiseExternalEvent(event);
}

std::shared_ptr<IEventDispatcher> StateMachine::getEventDispatcher() const {
    return eventDispatcher_;
}

InvokeExecutor *StateMachine::getInvokeExecutor() const {
    return invokeExecutor_.get();
}

std::vector<std::shared_ptr<StateMachine>> StateMachine::getInvokedChildren() {
    if (!invokeExecutor_) {
        return {};
    }

    // Return ALL invoked children for visualization (not just autoForward ones)
    return invokeExecutor_->getAllInvokedSessions(sessionId_);
}

void StateMachine::setSessionFilePath(const std::string &filePath) {
    // JSEngine is a singleton, accessed via instance()
    SessionRegistry::instance().registerSessionFilePath(sessionId_, filePath);
    SCE_LOG_DEBUG("StateMachine: Registered session file path: {} for session: {}", filePath, sessionId_);
}

void StateMachine::setBasicHttpAccessUri(const std::string &accessUri) {
    basicHttpAccessUri_ = accessUri;
    SCE_LOG_DEBUG("StateMachine: BasicHTTP access URI for session {}: {}", sessionId_, accessUri);
}

void StateMachine::setHandedValues(DataModelInitializer::HandedValues values) {
    handedValues_ = std::move(values);
    SCE_LOG_DEBUG("StateMachine: {} value(s) handed to session {} by its invoking session", handedValues_.size(),
                  sessionId_);
}

void StateMachine::deferInvokeExecution(const std::string &stateId,
                                        const std::vector<std::shared_ptr<IInvokeNode>> &invokes) {
    SCE_LOG_DEBUG("StateMachine: Deferring {} invokes for state: {} in session: {}", invokes.size(), stateId,
                  sessionId_);

    // Thread-safe access to pendingInvokes_
    std::lock_guard<std::recursive_mutex> lock(pendingInvokesMutex_);
    size_t beforeSize = pendingInvokes_.size();

    // §scxml-6.4: Defer each invoke individually (matches AOT pattern) through
    // the shared helper, so the Interpreter and the AOT engines schedule with
    // one algorithm (ARCHITECTURE.md Zero Duplication) and both inherit
    // §scxml-D-GlobalVariables' set semantics for `statesToInvoke`.
    for (size_t i = 0; i < invokes.size(); ++i) {
        const auto &invoke = invokes[i];
        // The helper's identity is (state, invokeId), so an anonymous
        // `<invoke>` needs a placeholder that still separates it from its
        // siblings — document order does that and reads better in the log than
        // a bare "(auto-generated)" repeated per invoke.
        std::string invokeId =
            invoke ? (invoke->getId().empty() ? "(auto-generated#" + std::to_string(i) + ")" : invoke->getId())
                   : "null";
        std::string invokeType = invoke ? invoke->getType() : "null";
        SCE_LOG_DEBUG("StateMachine: DETAILED DEBUG - Deferring invoke[{}]: id='{}', type='{}'", i, invokeId,
                      invokeType);

        SCE::Core::InvokeHelper::deferInvoke(pendingInvokes_, PendingInvoke{invokeId, stateId, invoke});
    }

    SCE_LOG_DEBUG("StateMachine: DETAILED DEBUG - Pending invokes count: {} -> {}", beforeSize, pendingInvokes_.size());
}

void StateMachine::executePendingInvokes() {
    // W3C SCXML Test 192: Set parent StateMachine before executing invokes (requires shared_ptr context)
    // This is safe here because executePendingInvokes() is only called when StateMachine is already in shared_ptr
    // context
    if (invokeExecutor_) {
        try {
            invokeExecutor_->setParentStateMachine(shared_from_this());
            SCE_LOG_DEBUG(
                "StateMachine: Parent StateMachine set in InvokeExecutor before executing invokes for session: {}",
                sessionId_);
        } catch (const std::bad_weak_ptr &e) {
            SCE_LOG_WARN("StateMachine: Cannot set parent StateMachine - not managed by shared_ptr yet for session: {}",
                         sessionId_);
        }
    }

    // §scxml-6.4: Execute pending invokes using InvokeHelper (ARCHITECTURE.md Zero Duplication)
    // Uses same pattern as AOT engine - copy-and-clear prevents iterator invalidation
    std::lock_guard<std::recursive_mutex> lock(pendingInvokesMutex_);

    SCE_LOG_DEBUG("StateMachine: Found {} pending invokes to execute for session: {}", pendingInvokes_.size(),
                  sessionId_);

    SCE::Core::InvokeHelper::executePendingInvokes(pendingInvokes_, [this](const PendingInvoke &pending) {
        // W3C SCXML Test 252: Only execute if state is still active (entered-and-not-exited)
        if (!isStateActive(pending.state)) {
            SCE_LOG_DEBUG("StateMachine: Skipping invoke '{}' for inactive state: {}", pending.invokeId, pending.state);
            return;
        }

        SCE_LOG_DEBUG("StateMachine: Executing invoke '{}' for state '{}'", pending.invokeId, pending.state);

        if (invokeExecutor_) {
            std::string invokeid = invokeExecutor_->executeInvoke(pending.invoke, sessionId_);
            if (invokeid.empty()) {
                SCE_LOG_ERROR("StateMachine: Failed to execute invoke '{}' for state: {}", pending.invokeId,
                              pending.state);
                // W3C SCXML: Continue execution even if invokes fail
            }
        } else {
            SCE_LOG_ERROR("StateMachine: Cannot execute invoke - InvokeExecutor is null");
        }
    });
}

// §scxml-5.5: Helper functions moved to DoneDataHelper (Zero Duplication)
// - a string written into JSON text goes through SCE::JsonText (common/JsonText.h)
// ScriptValue -> JSON conversion goes through EventDataHelper::scriptValueToJsonString
// (canonical JSON pipeline; see DoneDataHelper::evaluateContent/evaluateParams).

/**
 * §scxml-5.5 & 5.7: Evaluate donedata into the done event's JSON data.
 *
 * A `<param>` whose location is not valid (an empty one included) or whose
 * expr fails raises error.execution and is ignored; a `<content expr>` that
 * fails raises error.execution and leaves the data empty. Neither stops the
 * done event — §scxml-5.7 says to ignore the name and value, not to withhold
 * the event — so there is nothing to return.
 *
 * @param finalStateId The ID of the final state
 * @param outEventData Output parameter for JSON event data
 */
void StateMachine::evaluateDoneData(const std::string &finalStateId, std::string &outEventData,
                                    std::optional<ScriptValue> &outTypedData) {
    // §scxml-5.5: Initialize output
    outEventData = "";

    if (!model_) {
        return;  // No donedata to evaluate
    }

    auto finalState = model_->findStateById(finalStateId);
    if (!finalState) {
        return;  // No donedata to evaluate
    }

    const auto &doneData = finalState->getDoneData();

    // §scxml-5.5 — route through the shared helpers (Zero Duplication SSoT):
    //   Expression => evaluate against the datamodel.
    //   InlineText => the children, read as a `<send>`'s in-line content is
    //                 read: the expression's value, the XML as written, or
    //                 the space-normalized string. Under the `null` data
    //                 model the expression step reads none, so no engine is
    //                 asked.
    switch (doneData.getContentKind()) {
    case DoneData::ContentKind::Expression:
        SCE_LOG_DEBUG("W3C SCXML 5.5: Evaluating donedata <content expr>: '{}'", doneData.getContent());
        DoneDataHelper::evaluateContent(
            scriptEngine_, sessionId_, doneData.getContent(), outEventData,
            [this](const std::string &msg) {
                SCE_LOG_ERROR("W3C SCXML 5.5: Failed to evaluate donedata content: {}", msg);
                if (eventRaiser_) {
                    eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed, msg);
                }
            },
            &outTypedData);
        return;
    case DoneData::ContentKind::InlineText: {
        SCE_LOG_DEBUG("Reading donedata <content> children: '{}'", doneData.getContent());
        // The Interpreter parses SCXML at run time, so the children are the
        // author's own text; no build step could have lowered them. The one
        // reading, with the expression step answered by the document's data
        // model, as a `<send>`'s in-line content is read
        // (`ActionExecutorImpl::executeSendAction`).
        const DataModelInitHelper::ExpressionReading readExpression =
            doneData.isContentUnderNullDatamodel()
                ? DataModelInitHelper::nullDataModelExpressionReading()
                : DataModelInitHelper::engineExpressionReading(scriptEngine_, sessionId_);
        outEventData = DataModelInitHelper::inlineContentEventData(
            readExpression, ScriptSource::ecmascript(doneData.getContent()), &outTypedData);
        return;
    }
    case DoneData::ContentKind::None:
        break;
    }

    // §scxml-5.5: Evaluate params using shared DoneDataHelper (Zero Duplication)
    const auto &params = doneData.getParams();
    if (!params.empty()) {
        SCE_LOG_DEBUG("W3C SCXML 5.5: Evaluating {} donedata params", params.size());
        // The Interpreter parses SCXML at run time, so a param expression here
        // is always the author's own ECMAScript — there is no build step that
        // could have lowered it. Said once, at the boundary, rather than left
        // to an implicit conversion the vector cannot perform element-wise.
        std::vector<std::pair<std::string, ScriptSource>> taggedParams;
        taggedParams.reserve(params.size());
        for (const auto &param : params) {
            taggedParams.emplace_back(param.first, ScriptSource::ecmascript(param.second));
        }
        DoneDataHelper::evaluateParams(
            scriptEngine_, sessionId_, taggedParams, outEventData,
            [this](const std::string &msg) {
                SCE_LOG_ERROR("W3C SCXML 5.7: {}", msg);
                if (eventRaiser_) {
                    eventRaiser_->raiseError(Common::ErrorReason::ExpressionFailed, msg);
                }
            },
            &outTypedData);
    }
}

}  // namespace SCE
