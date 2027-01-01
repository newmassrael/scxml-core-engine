// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

package sce

import (
	"errors"
	"fmt"
	"log"
	"math"
	"sort"
	"strings"
	"time"

	errorreason "github.com/newmassrael/sce-go-runtime/generated/error_reason"
)

// eventOutcome is what the engine did with one event it offered to the active
// configuration.
//
// Its own type rather than a bool, because the obvious bool — "the
// configuration changed" — answers false for two unrelated outcomes: an event
// no transition matched at all, and a microstep of targetless transitions that
// ran their content in place. Only the first is the discard §scxml-3.1.2
// describes, and a count keyed off that bool would report a handled event as
// one. Mirrors the Rust runtime's EventOutcome.
type eventOutcome int

const (
	// eventDiscarded: no transition matched the event in any active state.
	eventDiscarded eventOutcome = iota
	// eventTaken: a transition was selected and its microstep taken.
	eventTaken
)

// Engine is the SCXML execution engine.
//
// Generic over State (S) and Event (E) types. Takes a StatePolicy[S, E]
// interface that encodes the state machine structure. Matches Rust Engine<P>
// from backends/rust/runtime/src/engine.rs and C++ StaticExecutionEngine<StatePolicy>.
//
// # Threading
//
// The rule is ARCHITECTURE.md "Engine Threading" (docs/adr/0084). An engine runs
// no loop of its own: its owner is the goroutine that drives it, and the child
// sessions it starts run on that goroutine too, so a tree has one owner. The
// owner-goroutine operations are entering a run (Initialize, InitializeAsRoot,
// EnterAt), driving it (Step, Tick, ProcessEvent, ProcessEventWithMeta,
// AdvanceTimeUs, AdvanceTimeMs, RunUntilCompletion), raising an external
// event (RaiseExternal, RaiseExternalByName, RaiseExternalWithMeta), ending
// or cancelling a host-run invocation (CompleteHostInvoke, CompleteHostInvokeFrom, FailHostInvoke,
// EndHostInvokeIn, CompleteHostInvokeIn, FailHostInvokeIn, CancelHostInvoke),
// applying a Mesh delivery (ApplyMeshCall, ApplyMeshCalls) and Stop; every other
// method is the owner's too. Another goroutine uses Inbox instead, the one
// handle that is safe for concurrent use; every session of the tree, a child as
// well as the root, has an inbox of its own, and the root's handle posts an input
// naming a session to that session's inbox. Nothing checks the owner at run time:
// the rule holds by the host keeping it, as for any Go value confined to one
// goroutine, and `go test -race` is what finds a call that breaks it.
type Engine[S comparable, E comparable] struct {
	// policy is the generated per-SM policy struct (datamodel, last-transition flags, etc.).
	policy StatePolicy[S, E]

	// currentState is the currently active state (or deepest active state for parallel machines).
	currentState S

	// internalQueue is the §scxml-C-1 internal event queue (high priority).
	internalQueue *EventQueueManager[EventWithMetadata[E]]

	// externalQueue is the §scxml-C-1 external event queue (low priority).
	externalQueue *EventQueueManager[EventWithMetadata[E]]

	// inbox is what other goroutines post to this session (docs/adr/0084),
	// applied at each macrostep boundary before externalQueue is consulted, and
	// before the owner puts an event of its own on externalQueue
	// (enqueueExternal). Made with the engine and never replaced, so Inbox and
	// the tree's directory may read it from any goroutine. See inbox.go.
	inbox *inboxState[E]

	// drainingInbox is set while drainInbox applies what the inbox held; the
	// owner's only.
	drainingInbox bool

	// isRunning tracks whether the engine is currently running.
	isRunning bool

	// terminalState is the §scxml-D-enterStates top-level <final> the run
	// ended in, valid when hasTerminalState — set on entering it, cleared
	// when a run starts. See TerminalState.
	terminalState    S
	hasTerminalState bool

	// interpreterExited says §scxml-D-exitInterpreter has run for this run:
	// the configuration is empty. currentState still names the state the run
	// was last in (S has no "none"), so GetActiveStates answers from this flag
	// rather than from it.
	interpreterExited bool

	// lateBoundStates holds the states whose <data> this run has already
	// bound under late binding — s.isFirstEntry (§scxml-D-enterStates) is
	// false for exactly these. The rule lives here, once, and the generated
	// entry code asks it (ClaimLateBindingFirstEntry). Cleared when a run
	// starts; nil until the first claim.
	lateBoundStates map[S]struct{}

	// completionCallback is the §scxml-6.4 callback invoked when reaching a final state.
	completionCallback func()

	// transitionObserver is told each transition the engine takes, by its row
	// of the emitted transition table (SetTransitionObserver, docs/adr/0089);
	// nil until a host sets one.
	transitionObserver func(TransitionTaken[S])

	// inboxPort is told each event the engine puts on its external queue, when it
	// begins to put it there and once it entered (SetInboxPort, docs/adr/0147,
	// D3; inbox_port.go); nil until a test sets one.
	inboxPort func(InboxEnqueue[E])

	// trace is the trace port SetTracePort set and the step it is being told
	// (docs/adr/0115, D4 and D8; trace_port.go). A build without the tag
	// sce_trace_port holds a field of no size here, and the calls that would
	// fill it do nothing (trace_port_off.go).
	trace traceRecorder

	// onHTTPSend is the §scxml-C-2 HTTP send dispatch callback.
	// Answers the event the receiver replied with (nil for none), or an error
	// when the request was not delivered (SetHTTPSendCallback).
	onHTTPSend func(HttpSendRequest) (*HttpSendResponse, error)

	// hostProcessors holds what serves each §scxml-6.2.5 Event I/O Processor
	// type the host declared to this build. Keyed by the `type` string, which
	// is what a `<send>` names; see host_processor.go.
	hostProcessors map[string]HostSendHandler

	// hostInvokers holds what RUNS each §scxml-6.4.1 `<invoke type>` the host
	// declared. A second map rather than a second use of the one above,
	// because delivering an event is not the same capability as running a
	// process with a lifecycle — see host_processor.go's invoker half.
	hostInvokers map[string]HostInvokeHandler

	// treeInvokers is what runs the host's own `<invoke type>`s for this session,
	// and for every other session of the tree it is the root of: the one registry
	// a parent hands each child it starts or resumes (docs/adr/0045), with the
	// tree's directory of inboxes. Made by NewEngine, or on first use for a zero
	// value; a child's is replaced by its parent's (AdoptHostInvokers). See tree.
	treeInvokers *TreeInvokers

	// enteredAs is the session id this session is entered under in its tree's
	// directory, empty while it is not entered: from its construction, and from
	// the start of each run, to the run's end (enterDirectory, leaveDirectory).
	// The owner's.
	enteredAs string

	// childMeshRouters is the factory of the routers of this machine's
	// children (SCE_MESH.md, Child Sessions in Mesh): registered by the host
	// on a machine it starts, and on a child by the router its parent gave it.
	childMeshRouters ChildMeshRouters

	// owedChildMeshes are the children a restore resumed, whose routers are asked
	// of the factory once the host registers it. See OweChildMesh.
	owedChildMeshes []owedChildMesh

	// installedMesh is the router this machine was given as a child session;
	// nil for a machine its host started, and for a child given none.
	installedMesh ChildMeshRouter

	// startedHostInvokes maps every host-run invocation started and neither
	// completed nor cancelled to its start's token, so the exit chain can be an
	// unconditional call and a completion can be judged against the run it
	// names (§scxml-6.4).
	startedHostInvokes map[hostInvokeKey]startedHostInvoke

	// restoredHostInvokes are the host-run invocations a restore re-armed, which
	// start at the top of the first macrostep the host drives: the host registers
	// its invokers on the engine a restore returns, so none can start before.
	// See startRestoredHostInvokes.
	restoredHostInvokes []restoredHostInvoke

	// nextHostInvokeToken is the token the next host-run start receives.
	nextHostInvokeToken uint64

	// hostInvokeStarts is how many times each host-run `<invoke>` has started
	// in this session, by its id: what numbers a start (HostInvokeRequest.Start;
	// docs/adr/0107, D4). A save writes it and a restore carries it on.
	hostInvokeStarts map[string]uint64

	// autoSendSeq is how many ids this machine has generated for a
	// `<send idlocation>`: the number the last one carried. Counted per machine,
	// not per process, so a machine's ids do not depend on what else ran beside
	// it. See NextAutoSendID.
	autoSendSeq uint64

	// refusedHostInvokeCompletions counts host invokes' `done.invoke` events
	// refused at dequeue; see RefusedHostInvokeCompletions.
	refusedHostInvokeCompletions uint64

	// scheduler is the §scxml-6.2 delayed event scheduler.
	scheduler *PullScheduler[E]

	// clock is where this engine reads "now" from — see SceClock. Nil until
	// first use, so an engine constructed before a clock is installed still
	// gets the MonotonicClock default.
	clock SceClock

	// turnNowUs is the reading clock gave when the current turn began, in
	// microseconds, valid only while inTurn — see beginTurn.
	turnNowUs int64
	inTurn    bool

	// discardedExternalEvents counts events taken off the external queue that
	// no transition matched (§scxml-3.1.2) — see DiscardedExternalEvents.
	discardedExternalEvents uint32

	// lastDiscardedEvent is the most recent event counted above; hasDiscarded
	// says whether there is one, because the zero value of E is a real event.
	lastDiscardedEvent E
	hasDiscarded       bool

	// unseenExternalEvents counts external events this machine never dequeued
	// because it had already stopped — see UnseenExternalEvents. hasUnseen
	// says whether lastUnseenEvent holds one, because the zero value of E is a
	// real event.
	unseenExternalEvents uint32
	lastUnseenEvent      E
	hasUnseen            bool

	// undecodablePayloads counts deliveries whose payload announced structure
	// and that the datamodel could not read as one (§scxml-B-2-8-1) — see
	// UndecodablePayloads. hasUndecodable says whether lastUndecodablePayload
	// holds one, because the zero value of E is a real event.
	undecodablePayloads    uint32
	lastUndecodablePayload E
	hasUndecodable         bool

	// unhandledErrorEvents counts error.* events this engine raised that no
	// transition matched (§scxml-3.12.2) — see UnhandledErrorEvents.
	unhandledErrorEvents uint32

	// lastUnhandledError is the most recent error event counted above;
	// hasUnhandledError says whether there is one, because the zero value of E
	// is a real event.
	lastUnhandledError E
	hasUnhandledError  bool

	// handlingErrorEvent says the drain is currently executing a transition
	// selected by an error.* event — the state in which a newly raised error
	// is a link in a chain rather than a first failure. It is the whole
	// discriminator behind ErrorCascadeEvents: a document answering five
	// hundred separate failures cleanly never sets it twice in a row.
	handlingErrorEvent bool

	// errorCascadeDepth is how many links the current chain has, reset the
	// moment the drain does anything else — see ErrorCascadeEvents.
	errorCascadeDepth uint32

	// errorCascadeEvents counts error.* events refused because the chain that
	// raised them had reached maxErrorCascadeDepth — see ErrorCascadeEvents.
	errorCascadeEvents uint32

	// lastErrorCascadeEvent is the most recent error event refused that way;
	// hasErrorCascadeEvent says whether there is one, because the zero value
	// of E is a real event.
	lastErrorCascadeEvent E
	hasErrorCascadeEvent  bool

	// truncatedMacrosteps counts macrosteps this engine stopped at
	// maxMacrostepMicrosteps with the chain still going — see
	// TruncatedMacrosteps.
	truncatedMacrosteps uint32

	// macrostepMicrostepsTaken counts microsteps taken by the macrostep now in
	// progress, against maxMacrostepMicrosteps. A field rather than a local,
	// for the reason Appendix D's loop is one loop: the eventless branch and
	// the internal-event branch take turns inside a single macrostep, so a
	// counter that lives in either one alone is reset by the other and bounds
	// nothing.
	macrostepMicrostepsTaken int
	// maxMicrosteps is the most microsteps one macrostep takes, see
	// SetMaxMicrostepsPerMacrostep; zero for maxMacrostepMicrosteps.
	maxMicrosteps int

	// lastTruncatedMacrostepState is the state the drain was in when it last
	// stopped that way; hasTruncatedMacrostep says whether there is one,
	// because the zero value of S is a real state.
	lastTruncatedMacrostepState S
	hasTruncatedMacrostep       bool

	// maxExternalEventsPerCall is the budget of one invocation of the main event
	// loop, set by SetMaxExternalEventsPerCall; zero is "not chosen", which is
	// the default — the setter refuses zero, so the two cannot be confused.
	maxExternalEventsPerCall uint32

	// truncatedEventChains counts invocations of the main event loop this engine
	// handed back with an external event still queued — see
	// TruncatedEventChains.
	truncatedEventChains uint32

	// lastTruncatedEvent is the event at the head of the queue the last time a
	// call was handed back that way; hasTruncatedEvent says whether there is one,
	// because the zero value of E is a real event.
	lastTruncatedEvent E
	hasTruncatedEvent  bool

	// macrostepTruncated says the macrostep now in progress has already been
	// stopped at the ceiling. Every host call runs Appendix D's main event
	// loop again, so without this the ceiling is not a ceiling: each call
	// would re-enter the inner loop with the chain it just refused, walk it to
	// the budget again, and count each refusal separately. Cleared where the
	// algorithm starts a macrostep, which is the external dequeue, and where a
	// run starts (Initialize).
	macrostepTruncated bool

	// donedataAtFinal is the §scxml-5.5 + 6.3.1 stashed donedata payload
	// for a top-level <final>. Entry actions stash it here; an invoking
	// parent reads it back via DonedataAtFinal() to lift onto
	// done.invoke.<id>._event.data. Mirrors the C++ AOT
	// stashDonedataAtFinal contract and the Rust Engine::donedata_at_final
	// field.
	donedataAtFinal string
}

// NewEngine constructs a new engine with the given policy instance.
//
// The initial state is set to policy.InitialState(). The engine is not yet
// running -- call Initialize() to enter the initial configuration and begin
// processing events.
//
// The engine is entered in its own tree's directory under the session id its
// policy holds now, so a post naming that session made before the run is kept
// for it, as every post before the run is (docs/adr/0084, D2). An id given
// once the engine is made goes through Engine.SetSessionID, which moves the
// entry; a run entered later is entered again under the id the policy holds
// then.
//
// Matches Rust Engine::new.
func NewEngine[S comparable, E comparable](policy StatePolicy[S, E]) *Engine[S, E] {
	tree := newTreeInvokers()
	engine := &Engine[S, E]{
		policy:          policy,
		currentState:    policy.InitialState(),
		internalQueue:   NewEventQueueManager[EventWithMetadata[E]](),
		externalQueue:   NewEventQueueManager[EventWithMetadata[E]](),
		inbox:           &inboxState[E]{directory: tree.directory},
		treeInvokers:    tree,
		isRunning:       false,
		scheduler:       NewPullScheduler[E](),
		donedataAtFinal: "",
	}
	engine.enterDirectory()
	return engine
}

// ================================================================
// Lifecycle (matches Rust/C++ public API)
// ================================================================

// ParentNeed is implemented by a generated policy: whether its document sends
// to its parent session — a literal <send target="#_parent"> — the generate
// manifest's needs_parent. A policy without it needs no parent.
type ParentNeed interface {
	NeedsParent() bool
}

// RootStartRefusal is why InitializeAsRoot refused to start a machine.
//
// It refuses for either of two reasons, the two the other engines spell
// `NeedsParent` and `ScriptSession(failure)`. RootStartNeedsParent is answered
// as it is, so `err == RootStartNeedsParent` holds. A refusal for the script
// session carries the failure: errors.Is(err, RootStartScriptSession) tells it
// apart, and errors.As(err, &failure) reads the *ScriptSessionFailure.
type RootStartRefusal int

const (
	// RootStartNeedsParent: §scxml-6.2.4 — the document sends to #_parent,
	// and a session its host started has no parent to reach.
	RootStartNeedsParent RootStartRefusal = iota + 1
	// RootStartScriptSession: docs/adr/0096 — the machine's script session
	// could not be established, so nothing was entered and nothing ran.
	RootStartScriptSession
)

// Error is the refusal as a sentence, for a host to report — the same words
// on every engine. A refusal for the script session, as InitializeAsRoot
// answers it, carries the step that failed and the engine's words beside it.
func (r RootStartRefusal) Error() string {
	switch r {
	case RootStartNeedsParent:
		return "the machine sends to #_parent and was started with no parent session"
	case RootStartScriptSession:
		return "the machine's script session could not be established"
	}
	return ""
}

// rootStartScriptSessionRefusal is the refusal RootStartScriptSession carrying
// the failure that refused the start: it is RootStartScriptSession to
// errors.Is, the failure to errors.As, and the failure's sentence as an error.
type rootStartScriptSessionRefusal struct {
	failure *ScriptSessionFailure
}

func (r *rootStartScriptSessionRefusal) Error() string { return r.failure.Error() }

func (r *rootStartScriptSessionRefusal) Unwrap() error { return r.failure }

func (r *rootStartScriptSessionRefusal) Is(target error) bool {
	return target == error(RootStartScriptSession)
}

// RootStartRefusal answers whether a host running this machine as a ROOT —
// started by the host, not by an <invoke> — should refuse to start it, and
// why; nil when it need not.
//
// §scxml-6.2.4: #_parent names the session that invoked this one, and a root
// has none. Initialize still runs such a machine — each such send then raises
// error.communication, which is the default. This answers for a host that
// would rather not start it at all.
func (e *Engine[S, E]) RootStartRefusal() error {
	if need, ok := any(e.policy).(ParentNeed); ok && need.NeedsParent() {
		return RootStartNeedsParent
	}
	return nil
}

// InitializeAsRoot is Initialize for a host that refuses to start a machine
// needing a parent as a root (RootStartRefusal).
//
// It refuses for either of two reasons: a machine that needs a parent,
// RootStartNeedsParent, before anything is established; and a machine whose
// script session cannot be established, a RootStartScriptSession refusal that
// wraps the *ScriptSessionFailure (docs/adr/0096). A refusal starts nothing: no
// state is entered and no executable content runs.
func (e *Engine[S, E]) InitializeAsRoot() error {
	if refusal := e.RootStartRefusal(); refusal != nil {
		return refusal
	}
	if err := e.Initialize(); err != nil {
		var failure *ScriptSessionFailure
		if errors.As(err, &failure) {
			return &rootStartScriptSessionRefusal{failure: failure}
		}
		return err
	}
	return nil
}

// Initialize enters the initial configuration and runs the macrostep loop until
// stable.
//
// Matches Rust Engine::initialize. §scxml-5.3 guarantees datamodel
// initialization happens before any state entry.
//
// A machine with a script engine establishes its script session first, and one
// whose session cannot be established is not started (docs/adr/0096): the
// error is a *ScriptSessionFailure naming the step that failed, no state is
// entered, no executable content runs, no event is taken, the inbox is not
// opened and the engine is not running. A machine without a script engine
// (its policy's NeedsScriptEngine is false) has no session to fail, and its
// start always returns nil.
func (e *Engine[S, E]) Initialize() error {
	// §scxml-3.13: entering the initial configuration is one turn, and the
	// <onentry> handlers it runs arm their <send delay>s against one instant —
	// see beginTurn for what reading the clock per <send> did to two of them.
	opened := e.beginTurn()
	defer e.endTurn(opened)

	// docs/adr/0132: a run starts with nothing waiting. What an ended run left
	// in the delayed-send queue is that run's own, which a new run is not
	// delivered, and the events its internal queue still held are that run's
	// own for the same reason: a run that ended in a top-level <final> with
	// events raised, or was stopped with its <onexit> raising or in a macrostep
	// its budget cut short, leaves them there, and a new run is delivered none.
	// The macrostep the start begins has its whole budget, nothing of it
	// stopped, and no error chain under way. The counts of macrosteps stopped
	// at the budget and of the errors refused are the engine's over its life
	// and are kept. Emptied before the datamodel is, as Appendix D's interpret
	// makes the queues before it initialises the datamodel: the error.execution
	// a failing <data> raises below is the new run's own, which it takes.
	e.scheduler = NewPullScheduler[E]()
	e.internalQueue.Clear()
	e.macrostepMicrostepsTaken = 0
	e.macrostepTruncated = false
	e.errorCascadeDepth = 0

	// §scxml-5.3: Initialize datamodel before any state entry. It establishes
	// the script session first, and a session that cannot be established
	// refuses the start here, before the run is marked running or its inbox
	// opened, so nothing below is reached (docs/adr/0096).
	if e.policy.NeedsDataModelInit() {
		if failure := e.policy.InitializeDataModel(e); failure != nil {
			log.Printf("[sce] Engine::Initialize: refused -- %s", failure)
			return failure
		}
	}

	e.isRunning = true
	e.clearTerminalState()
	e.interpreterExited = false
	e.lateBoundStates = nil
	// docs/adr/0084: a run that ended or was stopped closed the inbox; this one
	// takes posts again, and what was posted before the first run is applied at
	// its first boundary. The session is entered in its tree's directory before
	// its first macrostep, so a post naming it reaches its inbox from now on.
	e.inbox.open()
	e.enterDirectory()

	// §scxml-D-interpret: enterStates([doc.initialTransition]) — the document's
	// own initial transition, whose source is the <scxml> element, entered by
	// the same procedure every microstep enters by. It may name several states
	// and a <history>, so it is a target list, not a leaf to walk down to.
	//
	// docs/adr/0115, D4: the entry into the initial configuration is the run's
	// first step.
	e.traceBeginStart()
	e.enterStates([]EntryTransition[S, HistoryID]{
		{Targets: e.policy.GetDocumentInitialTargets()},
	})
	e.traceEnd()

	// W3C SCXML Appendix D: hand over to the outer loop. The macrostep
	// completes on eventless transitions and internal events, then the invokes
	// for the states just entered run, and only then is anything taken off the
	// external queue — so an autoforward child is live for every event
	// <onentry> queued on the way in.
	log.Printf("[sce] Engine::Initialize: entering main event loop")
	e.runMainEventLoop()
	log.Printf("[sce] Engine::Initialize: main event loop settled")

	// §scxml-6.4: Fire completion callback if we reached a final state during
	// init. The main event loop has already run exitInterpreter, so the
	// child's <onexit> sends are queued ahead of the done.invoke this raises.
	if e.isInFinalState() && e.completionCallback != nil {
		log.Printf("[sce] Engine::Initialize: reached final state during init, invoking completion callback")
		e.completionCallback()
	}
	return nil
}

// EnterAt enters a configuration this document already describes, without
// re-running the <onentry> actions an earlier run already ran (§scxml-3.2).
//
// # What it is for
//
// A host that persisted where a machine was and is bringing it back in a new
// process. Initialize replays the document from its initial state, which runs
// every <onentry> on the way in — a resumed session would send its greeting
// twice, re-arm timers, and re-issue acts whose recipients already received
// them.
//
// # What it takes, and why two arguments
//
// Exactly what the two readers on this engine publish: GetActiveStates and
// GetCurrentState. Handing back both is not redundancy — for a machine with
// <parallel> states the configuration does not determine the current state.
// currentState is the leaf the engine descended to, so which region it sits in
// is a fact about the transition history rather than about the configuration,
// and a set alone cannot recover it.
//
// # What it refuses
//
// Every set that is not a configuration of THIS document — see
// ValidateConfiguration for the rules and ConfigurationRejection for what each
// refusal names. Validation runs before any mutation, so a refused call leaves
// the engine exactly as it was; entering "near" the requested configuration is
// the one outcome this door must never produce, because a host has no way to
// detect it afterwards.
//
// # What it does not do
//
//   - No <onentry>, and no <onexit>: no state is entered or left.
//   - No macrostep. Initialize settles the machine before returning; this does
//     not, because the configuration handed in was already a settled one —
//     running the loop here could take an eventless transition the earlier run
//     had no reason to take, and fire the <send>s on the way. The host drives
//     the machine on with Step or Tick as it otherwise would.
//   - No datamodel restore. §scxml-5.3 declaration still runs, so the variables
//     exist with their document defaults and a host can then put its saved
//     values back through IScriptEngine — the engine does not persist datamodel
//     state and does not pretend to.
//
// The Go twin of the Rust runtime's Engine::enter_at and of the C++
// StaticExecutionEngine::enterAt.
//
// It also refuses a machine whose script session cannot be established, with
// ConfigurationScriptSessionUnavailable and the *ScriptSessionFailure naming the
// step that failed (docs/adr/0096): the session is established before anything
// of the engine is touched, so that refusal too leaves the engine as it was.
//
// Returns a verdict whose Rejection is ConfigurationAccepted on success; the
// rule that was broken otherwise, with the engine untouched.
func (e *Engine[S, E]) EnterAt(configuration []S, current S) ConfigurationVerdict {
	// Before anything is touched: a rejection must not half-enter.
	verdict := ValidateConfiguration[S, E](e.policy, configuration, current)
	if verdict != ConfigurationAccepted {
		log.Printf("[sce] Engine::EnterAt: refused -- %s", verdict)
		return ConfigurationVerdict{Rejection: verdict}
	}

	// §scxml-5.3: the datamodel is declared before anything can read it. This
	// is not a state entry action -- <datamodel> holds <data>, not executable
	// content -- so it runs here for the same reason it runs in Initialize: a
	// cond or an assign evaluated after this call would otherwise reference
	// variables that were never declared. It establishes the script session
	// first, and a session that cannot be established refuses the entry before
	// anything of the engine is touched, as a configuration of another document
	// is (docs/adr/0096).
	if e.policy.NeedsDataModelInit() {
		if failure := e.policy.InitializeDataModel(e); failure != nil {
			log.Printf("[sce] Engine::EnterAt: refused -- %s", failure)
			return ConfigurationVerdict{
				Rejection:            ConfigurationScriptSessionUnavailable,
				ScriptSessionFailure: failure,
			}
		}
	}

	e.currentState = current
	e.interpreterExited = false
	// The restored states were entered by the run being resumed, so their
	// late-bound <data> is that run's — the host restores it, and a later
	// re-entry must not bind it again (§scxml-D-enterStates isFirstEntry).
	e.lateBoundStates = make(map[S]struct{}, len(configuration))
	for _, s := range configuration {
		e.lateBoundStates[s] = struct{}{}
	}
	// A configuration restored AT a top-level <final> is a run that has
	// already ended there; any other is still running.
	e.clearTerminalState()
	e.recordTerminalState(current)

	// §scxml-3.4: a machine that keeps its own active set is handed it back.
	// The condition is the one the generator emits SetActiveStates under, so a
	// policy reached here has the override.
	if e.policy.HasActiveStates() {
		e.policy.SetActiveStates(configuration)
	}

	e.isRunning = true
	// docs/adr/0084: the run resumed here takes posts, and is entered in its
	// tree's directory, as one Initialize enters.
	e.inbox.open()
	e.enterDirectory()
	return ConfigurationVerdict{Rejection: ConfigurationAccepted}
}

// Step processes one macrostep: drain queues and run eventless transitions.
//
// Matches Rust Engine::step. Used by parent SMs to explicitly drive children
// after sending them events (§scxml-6.4).
func (e *Engine[S, E]) Step() {
	// §scxml-3.13: one host call, one reading. The macrostep below can enter a
	// state whose <onentry> arms several <send delay>s, and they are one
	// instant's worth of executable content however long the host takes to run
	// them — see beginTurn.
	opened := e.beginTurn()
	defer e.endTurn(opened)

	e.runMainEventLoop()

	if e.isInFinalState() && e.completionCallback != nil {
		log.Printf("[sce] Engine::Step: invoking completion callback")
		e.completionCallback()
	}
}

// Tick polls the scheduler for ready delayed events, then runs a macrostep.
//
// Matches Rust Engine::tick. Called periodically by callers that have delayed
// <send> operations.
func (e *Engine[S, E]) Tick() {
	// §scxml-3.13: one turn, one reading. Everything below judges due against
	// the instant this tick began, and everything the macrosteps below arm is
	// measured from it — so a tick dispatches what was due when the host called
	// it, and cannot be extended by how long it takes to run (see beginTurn).
	opened := e.beginTurn()
	defer e.endTurn(opened)

	if !e.isRunning {
		return
	}
	if e.isInFinalState() {
		if e.completionCallback != nil {
			log.Printf("[sce] Engine::Tick: final state already reached, invoking completion callback")
			e.completionCallback()
		}
		return
	}

	// The same-instant bound on the scheduler pops below. A scheduler that can
	// deliver an entry due at the instant it is popping is a drain that refills
	// itself: an entry a handler re-arms at that same reading (a `delay` of zero,
	// which reaches this scheduler here, or a `delayexpr` that evaluates to zero)
	// is due now, so this loop pops it in the same call, and each pass takes ONE
	// event, so the budget on the external drain never trips. The pops of entries
	// due AT the reading are bounded by the same budget (ARCHITECTURE.md
	// "External-Event Budget", rule 5).
	//
	// Entries due AT the reading, not every entry popped at it: the reading is
	// latched for the whole tick, so a host that jumps the clock a long way pops
	// every entry that came due on the way at ONE reading, and those are due at
	// earlier instants. A handler arms relative to the latched reading, so what
	// it arms is due at the reading itself or after it, and only the first kind
	// can be popped by this tick. A clock the host moved is bounded by how far it
	// moved and is not cut; a heartbeat across a long jump arms its next beat
	// after the reading and is not popped here at all.
	var poppedDueAtReading uint32

	// §scxml-6.2: dispatch the ready scheduled events, earliest deadline first
	// and one macrostep apart.
	//
	// One at a time, not all at once. <cancel> drops an event that has not been
	// dispatched yet, and a host that woke late holds several past their
	// deadlines: promoting them together makes every later one undroppable
	// before the earlier one's transitions have had a chance to run. That is
	// how a settle timer — arm a long <send delay>, cancel it when the short
	// signal arrives first — delivers the event it was told to cancel.
	// Measured 2026-08-19 on the Go, Rust and Python backends alike.
	//
	// "Due" is judged against the instant this tick began, not against a clock
	// re-read on every pass: a tick that chased its own slowness would dispatch
	// entries the host had not yet reached, in a loop the host cannot get
	// between (see beginTurn).
	for {
		if dueUs, head, hasHead, ready := e.scheduler.NextReadyAt(e.turnNowUs); ready && dueUs == e.turnNowUs {
			if poppedDueAtReading >= e.MaxExternalEventsPerCall() {
				e.recordTruncatedEventChain(head, hasHead)
				break
			}
			poppedDueAtReading++
		}
		act, ok := e.scheduler.PopReadyActAt(e.turnNowUs)
		if !ok {
			break
		}
		if act.HostSend != nil {
			// §scxml-6.2.4: the wait is over, so now the act happens.
			e.performDeferredHostSend(*act.HostSend)
		} else if act.Deadline != nil {
			e.expireHostInvoke(*act.Deadline)
		} else if act.Route != nil {
			// §scxml-6.2: to the target the send named when it was made.
			e.deliverRouted(act)
		} else {
			// §scxml-5.10.1 + §scxml-C-1: the metadata the immediate send
			// stamps, restored when the wait ends, and §scxml-5.10: the name
			// it was sent under.
			due := NewEventWithMetadata(act.Event)
			due.Metadata = SentBySession(act.SendID, act.Sender)
			due.Metadata.Data = act.Data
			due.Metadata.Name = act.Name
			e.enqueueExternal(due)
		}
		// The macrostep this act drives may <cancel> a later one, so the
		// queue is re-consulted after it rather than before.
		e.runMainEventLoop()
		if !e.isRunning || e.isInFinalState() {
			break
		}
	}

	// §scxml-6.4: Tick child state machines
	if e.policy.HasChildTick() {
		e.policy.TickChildren(e)
	}

	// Delegate to Step() for the main event loop + completion callback.
	// §scxml-6.4's invokes are part of that loop and run there, ahead of
	// the external dequeue rather than after it.
	e.Step()
}

// Stop stops the engine. Subsequent Tick/ProcessEvent calls become no-ops.
//
// §scxml-D-exitInterpreter: a run the host stops is exited as one that ended
// — every active state's <onexit> runs, innermost first, and the
// configuration ends empty. A run that already ended has been exited.
//
// The inbox closes with the run, after the exit, and what it still holds is
// applied as a direct call would be now (docs/adr/0084): an event joins the
// external queue of a machine that will not dequeue it, which the next Step
// counts (UnseenExternalEvents), and an ending finds its invocation over.
func (e *Engine[S, E]) Stop() {
	if e.isRunning {
		e.exitInterpreter()
	}
	e.isRunning = false
	e.closeInbox()
}

// exitInterpreter is Appendix D's exitInterpreter (§scxml-D-exitInterpreter):
// exit every state still in the configuration, innermost first, each as
// exitStates exits one — its <onexit>, then its invocations cancelled, then
// it leaves the configuration — and stop running.
//
// Reached two ways, the two the procedure names: the main event loop ends
// because the run entered a top-level <final>, or the host stops a run that
// has not ended. Runs once per run.
func (e *Engine[S, E]) exitInterpreter() {
	if e.interpreterExited {
		return
	}
	// docs/adr/0115, D4: the exit is a step of the run, once.
	e.traceBeginStop()
	configuration := e.GetActiveStates()
	statesToExit := append([]S(nil), configuration...)
	// configuration.toList().sort(exitOrder) — reverse document order.
	sort.SliceStable(statesToExit, func(i, j int) bool {
		return e.policy.GetDocumentOrder(statesToExit[i]) > e.policy.GetDocumentOrder(statesToExit[j])
	})
	for _, state := range statesToExit {
		e.traceExited(state)
		e.policy.ExecuteExitActions(state, e, configuration)
	}
	e.interpreterExited = true
	e.isRunning = false
	e.traceEnd()
}

// IsRunning returns whether the engine is running (not stopped or awaiting completion).
func (e *Engine[S, E]) IsRunning() bool {
	return e.isRunning
}

// GetCurrentState returns the current active (leaf) state.
func (e *Engine[S, E]) GetCurrentState() S {
	return e.currentState
}

// GetActiveStates returns the full list of active states (§scxml-3.11).
//
// Non-parallel machines: returns the hierarchy [leaf, parent, grandparent, ..., root].
// Parallel machines: returns the union of all active regions via
// StatePolicy.GetActiveStates().
func (e *Engine[S, E]) GetActiveStates() []S {
	if e.policy.HasActiveStates() {
		return e.policy.GetActiveStates()
	}
	// §scxml-D-exitInterpreter: a run that has ended has no configuration. (A
	// policy that keeps its own active set emptied it state by state above;
	// this one derives the set from currentState, which still names the
	// final, so the answer has to be given here.)
	if e.interpreterExited {
		return []S{}
	}
	// Walk from current state up to root
	active := make([]S, 0, 8)
	current := e.currentState
	for {
		active = append(active, current)
		parent, ok := e.policy.GetParent(current)
		if !ok {
			break
		}
		current = parent
	}
	return active
}

// admission is what a door made of a delivery just taken off a queue
// (docs/adr/0086, section 4.2).
type admission int

const (
	// admitted: its data fits its type, or the document reads none of it.
	admitted admission = iota
	// inPlace: it is refused whole, and the error.execution that carries the
	// refusal is bound and taken in its place.
	inPlace
	// refusedWhole: it is refused whole, and the document declares no
	// error.execution to take in its place.
	refusedWhole
)

// liftTypedPayload is the door of the event just taken off a queue
// (docs/adr/0086, section 4.2): it binds the event as `_event` with its typed
// `_event.data` view (NL→IR Item C1 Path A), and answers the event the loop
// offers to the configuration with what the door made of it.
//
// A delivery whose data does not fit its type is refused whole: it is never
// offered to the configuration, and the error.execution that carries the
// refusal is bound and taken in its place, where a guard that cannot be
// evaluated is only false (§scxml-3.13). The verdict lives here rather than in
// each generated policy so that every machine answers a payload it cannot read
// the same way. The error.execution it takes in a delivery's place has no door
// of its own, so asking again for it admits it as it is.
func (e *Engine[S, E]) liftTypedPayload(eventWithMeta EventWithMetadata[E]) (EventWithMetadata[E], admission) {
	e.policy.PopulateEventMetadata(&eventWithMeta.Metadata)
	err := e.policy.LiftTypedPayload(eventWithMeta.Event, &eventWithMeta.Metadata)
	if err == nil {
		return eventWithMeta, admitted
	}
	errorEvent, ok := e.policy.GetEventFromName("error.execution")
	if !ok {
		// §scxml-3.12.2 leaves a document that declares no error.execution
		// transition nothing to answer with: the delivery is refused all the
		// same, and nothing is taken in its place.
		e.policy.ClearEventMetadata()
		return eventWithMeta, refusedWhole
	}
	replacement := NewPlatformError(errorEvent, errorreason.ErrorReasonPayloadRefused, fmt.Sprintf(
		"`%s` payload: %s", e.policy.GetEventName(eventWithMeta.Event), err.Error()))
	// The replacement carries no typed payload, so binding it clears the view
	// the refused delivery left half read.
	e.policy.PopulateEventMetadata(&replacement.Metadata)
	return replacement, inPlace
}

// isInFinalState reports whether this session has ended — that is, whether the
// run has entered a <final> whose parent is the <scxml> element (§scxml-3.7).
//
// Appendix D enterStates sets running = false for a <final> only when
// isSCXMLElement(s.parent); a nested one queues done.state.<parent> and the
// machine carries on. So the structural question — "is this state a <final>
// element" — is StatePolicy.IsFinalState, and it is not the completion
// criterion on its own. Everything that means "the machine is done" keys on
// this method: RunUntilCompletion, the completion callback, and the
// done.invoke.<id> a parent emits for an invoked child. The same answer as
// TerminalState's second result.
func (e *Engine[S, E]) isInFinalState() bool {
	return e.hasTerminalState
}

// IsInFinalState is the exported version for external callers.
func (e *Engine[S, E]) IsInFinalState() bool {
	return e.isInFinalState()
}

// TerminalState reports the top-level <final> the run ended in
// (§scxml-D-enterStates), and false while it is still running or when it was
// never started.
//
// The one answer to "where did this run end". It is recorded when the final
// is entered, so it does not depend on what the configuration holds afterwards
// — Appendix D's exitInterpreter leaves the configuration empty.
func (e *Engine[S, E]) TerminalState() (S, bool) {
	return e.terminalState, e.hasTerminalState
}

// ClaimLateBindingFirstEntry is Appendix D's s.isFirstEntry, taken
// (§scxml-D-enterStates): true exactly once per run for state — the entry on
// which a late-binding document binds that state's <data> — and false on every
// entry after it. The generated entry code asks this rather than keeping its
// own flag, so the rule is written once for every machine.
func (e *Engine[S, E]) ClaimLateBindingFirstEntry(state S) bool {
	if _, bound := e.lateBoundStates[state]; bound {
		return false
	}
	if e.lateBoundStates == nil {
		e.lateBoundStates = make(map[S]struct{})
	}
	e.lateBoundStates[state] = struct{}{}
	return true
}

// recordTerminalState records state as the run's terminal state when it is a
// <final> whose parent is the <scxml> element — the one kind of state whose
// entry ends the run (§scxml-D-enterStates).
func (e *Engine[S, E]) recordTerminalState(state S) {
	if !e.policy.IsFinalState(state) {
		return
	}
	if _, hasParent := e.policy.GetParent(state); hasParent {
		return
	}
	e.terminalState = state
	e.hasTerminalState = true
}

func (e *Engine[S, E]) clearTerminalState() {
	var zero S
	e.terminalState = zero
	e.hasTerminalState = false
}

// Policy returns the inner policy (read-only access).
func (e *Engine[S, E]) Policy() StatePolicy[S, E] {
	return e.policy
}

// ================================================================
// Event submission (matches Rust raise / raiseExternal overloads)
// ================================================================

// maxErrorCascadeDepth is how many links an error.* chain may have before the
// engine stops feeding it — see ErrorCascadeEvents.
//
// §scxml-3.12.2 says what to do with an error event nothing matches. It does
// not say what to do when something does match it and that handler fails too:
// the failure raises the same error, the same transition answers it, and the
// machine has no way out. Nothing in the specification bounds that, so the
// number is this engine's to choose, and it is chosen beside
// maxMacrostepMicrosteps — the sibling case of a document that cannot finish a
// macrostep, decided the same way for the same reason.
//
// A hundred links is far past any repair strategy a document plausibly spells
// (a handler that tries a fallback, then a second one, is three) and far short
// of a number a host would wait through: measured 2026-08-19, the Python
// engine ran 37,000 links a second on a two-line document, so an unattended
// supervisor did not hang — it burned a core until it was killed.
const maxErrorCascadeDepth uint32 = 100

// defaultMaxExternalEventsPerCall is how many external events one invocation of
// the main event loop may take off the queue before this engine hands control
// back — see TruncatedEventChains and ARCHITECTURE.md "External-Event Budget",
// the contract every engine here holds.
//
// A machine that answers an event by sending itself the next one, with no
// target, never lets the external queue empty. Every macrostep of it ends, so
// maxMacrostepMicrosteps never applies, and the loop takes the next event
// whenever the queue is not empty: the host call that drove it did not return.
// §scxml-3.13 lets a macrostep fail to end and says nothing of a chain of
// macrosteps, so, as with the microstep ceiling, the number is this engine's to
// choose and the decline has to be visible.
//
// The default is the one the contract states: three orders of magnitude above
// the longest invocation measured over the authoring suite (6 external events).
// It is a margin and not a proof, and a host that hands a machine a backlog it
// means to work through in one call can choose another
// (SetMaxExternalEventsPerCall).
const defaultMaxExternalEventsPerCall uint32 = 10000

// Raise enqueues an internal event with full metadata (high priority)
// (§scxml-C-1).
//
// Matches Rust Engine::raise.
//
// An error.* event raised while an error handler is running is refused once
// the chain reaches maxErrorCascadeDepth — see ErrorCascadeEvents for why the
// engine is the one that has to stop it. Only the engine's own error events
// are refused: an author's <raise> inside an error handler is the document
// doing its job and rides the queue like any other.
func (e *Engine[S, E]) Raise(event EventWithMetadata[E]) {
	// §scxml-3.12.2 names the error events this refuses; the clause itself is
	// silent on a handler that fails, which is why the ceiling is a choice
	// this engine documents rather than a rule it implements.
	if e.handlingErrorEvent && IsErrorEvent(e.policy.GetEventName(event.Event)) {
		e.errorCascadeDepth++
		if e.errorCascadeDepth >= maxErrorCascadeDepth {
			e.errorCascadeEvents++
			e.lastErrorCascadeEvent = event.Event
			e.hasErrorCascadeEvent = true
			if e.errorCascadeEvents == 1 {
				log.Printf("[sce] Engine::Raise: an error handler has raised an error %d times over; "+
					"refusing to feed the chain — the document's error handling is failing",
					maxErrorCascadeDepth)
			}
			return
		}
	}
	e.internalQueue.Raise(event)
}

// RaiseExternal enqueues an external event a host posts, with optional data
// and naming no party (§scxml-C-1 / 6.2): no processor stamped it, so
// `_event.origin` and `_event.origintype` read empty (docs/adr/0090, section
// 3). RaiseExternalFrom names one.
//
// Matches Rust Engine::raise_external.
func (e *Engine[S, E]) RaiseExternal(event E, eventData string) {
	// §scxml-5.10.1: what the host hands the external queue is typed
	// "external" where it enters that queue, and no processor stamped it, so
	// it carries no origin.
	e.RaiseExternalFrom(event, eventData, nil)
}

// RaiseExternalFrom is RaiseExternal with the reply address the host names for
// the event in its own terms (docs/adr/0090, section 2): its processor's type
// and the address a `<send>` of that type reaches the party at. nil names no
// party, and the engine never fills in the SCXML processor's type for a host.
//
// Matches Rust Engine::raise_external_from.
func (e *Engine[S, E]) RaiseExternalFrom(event E, eventData string, origin *EventOrigin) {
	// What the host hands the external queue is typed "external" here, where
	// it enters that queue.
	meta := NewEventWithFields(
		event,
		eventData,
		origin,
		"",                // sendID
		EventTypeExternal, // eventType
		"",                // invokeID
		"",                // target
	)
	e.enqueueExternal(meta)
}

// ResolveEventByName is the event an event that arrives BY NAME is delivered as
// (§scxml-3.12.1).
//
// An event arrives by name from outside the document — a child's autoforward, a
// host — so the names it can arrive under are open, while the enum holds only
// the names the document writes. A transition's descriptor matches an event by
// whole tokens: `request` matches `request.new` whether or not the document
// writes `request.new`. Every descriptor that matches an arriving name is a
// token prefix of it, so is one of the document's names, so is a prefix of the
// LONGEST of those — which therefore matches exactly what the arriving name
// would. That is the event this answers: the name itself when the document
// writes it, else the longest token prefix of it the document does, else the
// wildcard member — the one `event="*"` stands for, which the exact table keeps
// under the name `*` (no document can write that as an event's name) — when the
// document has such a transition, else (_, false): no transition the document
// has could match it.
//
// GetEventFromName stays the exact table; the rule is written once, here, and
// the Rust twin is StatePolicy::resolve_event_by_name.
func (e *Engine[S, E]) ResolveEventByName(name string) (E, bool) {
	candidate := name
	for {
		if event, ok := e.policy.GetEventFromName(candidate); ok {
			return event, true
		}
		at := strings.LastIndexByte(candidate, '.')
		if at < 0 {
			return e.policy.GetEventFromName("*")
		}
		candidate = candidate[:at]
	}
}

// RaiseExternalByName raises an external event by name (§scxml-6.4.1, for
// child autoforward).
//
// The name is delivered as the event ResolveEventByName answers. A name no
// transition of the document could match is silently ignored.
// Matches Rust Engine::raise_external_by_name.
//
// The event names no party, so `_event.origin` and `_event.origintype` read
// empty (docs/adr/0090, section 3); RaiseExternalByNameFrom names one.
func (e *Engine[S, E]) RaiseExternalByName(eventName, eventData string) {
	// §scxml-5.10.1: what a host hands the external queue is typed "external"
	// where it enters that queue, under the name it gave, and with no origin.
	e.RaiseExternalByNameFrom(eventName, eventData, nil)
}

// RaiseExternalByNameFrom is RaiseExternalByName with the reply address the
// host names for the event in its own terms (docs/adr/0090, section 2); nil
// names no party.
func (e *Engine[S, E]) RaiseExternalByNameFrom(eventName, eventData string, origin *EventOrigin) {
	event, ok := e.ResolveEventByName(eventName)
	if !ok {
		log.Printf("[sce] Engine::RaiseExternalByName: event '%s' matches no event of the document, ignoring", eventName)
		return
	}
	// What a host hands the external queue is typed "external" here, where it
	// enters that queue; and `_event.name` is the name it gave.
	meta := NewEventWithFields(event, eventData, origin, "", EventTypeExternal, "", "")
	meta.Metadata.Name = e.arrivalNameOf(event, eventName)
	e.enqueueExternal(meta)
}

// arrivalNameOf is what EventMetadata.Name is for an event that arrived as `name`
// and was delivered as `event` (§scxml-5.10): empty when `event` is the document's
// own name for it, so an event the document raises or sends carries no copy of a
// name its value already holds, and `name` when ResolveEventByName had to cut it
// back to a shorter one.
func (e *Engine[S, E]) arrivalNameOf(event E, name string) string {
	if e.policy.GetEventName(event) == name {
		return ""
	}
	return name
}

// arrivingEvent is the event an event that arrives BY NAME is delivered as, with
// the name it arrived under carried beside it (§scxml-3.12.1 + §scxml-5.10).
//
// The one constructor for every door that turns a name from outside the machine
// into an event of it — a child's `<send target="#_parent">`, a completion
// `done.invoke.<id>`, a host's reply, an HTTP response — so none of them resolves a
// name its own way. False when no transition the document has could match the name:
// it is dropped. `metadata` is what the caller knows (Data, Origin, InvokeID); the
// arrival name replaces whatever it carried, since a name matched against another
// machine's says nothing here. The Rust twin is Engine::arriving_event.
func (e *Engine[S, E]) arrivingEvent(name string, metadata EventMetadata) (EventWithMetadata[E], bool) {
	event, ok := e.ResolveEventByName(name)
	if !ok {
		return EventWithMetadata[E]{}, false
	}
	metadata.Name = e.arrivalNameOf(event, name)
	return EventWithMetadata[E]{Event: event, Metadata: metadata}, true
}

// RaiseExternalByNameWithMeta raises an autoforwarded external event that is
// name-addressed but carries the source event's _event fields (§scxml-6.4).
//
// Autoforward is the one path where an event leaves the machine owning its enum,
// so it crosses by name while the metadata travels with it. Unknown names
// degrade silently: a child need not declare every event its parent forwards.
func (e *Engine[S, E]) RaiseExternalByNameWithMeta(eventName string, metadata EventMetadata) {
	event, ok := e.ResolveEventByName(eventName)
	if !ok {
		log.Printf("[sce] Engine::RaiseExternalByNameWithMeta: event '%s' matches no event of the document, ignoring", eventName)
		return
	}
	// §scxml-5.10: the copy is exact, but what this machine is told the event is
	// called is a fact about THIS machine's names — the source's arrival name was
	// matched against the source's, and says nothing here.
	metadata.Name = e.arrivalNameOf(event, eventName)
	// Target stays empty: the copy is delivered to this machine, never
	// re-routed to the original event's target.
	e.RaiseExternalWithMeta(EventWithMetadata[E]{Event: event, Metadata: metadata})
}

// RaiseExternalWithMeta raises an external event with full metadata (W3C SCXML
// 6.4.1, for child-to-parent events).
//
// Preserves invokeid for parent finalize handlers.
// Matches Rust Engine::raise_external_with_meta.
func (e *Engine[S, E]) RaiseExternalWithMeta(event EventWithMetadata[E]) {
	log.Printf("[sce] Engine::RaiseExternalWithMeta: enqueuing external event with metadata")

	e.enqueueExternal(event)
}

// ProcessEvent processes an external event (convenience API, runs one macrostep)
// (§scxml-3.12).
//
// Matches Rust Engine::process_event.
func (e *Engine[S, E]) ProcessEvent(event E) {
	if !e.isRunning {
		// Refused rather than queued, so the drain in runMainEventLoop never
		// sees it — which is why the count is taken here as well as there.
		e.noteUnseenEvent(event)
		return
	}
	e.RaiseExternal(event, "")
	e.Step()
}

// ProcessEventWithMeta processes an external event with metadata (§scxml-5.10).
//
// Matches Rust Engine::process_event_with_meta.
func (e *Engine[S, E]) ProcessEventWithMeta(event E, metadata EventMetadata) {
	if !e.isRunning {
		// Same refusal as ProcessEvent, same reason it is counted here.
		e.noteUnseenEvent(event)
		return
	}
	meta := EventWithMetadata[E]{
		Event:    event,
		Metadata: metadata,
	}
	e.enqueueExternal(meta)
	e.Step()
}

// ================================================================
// Donedata stash (§scxml-5.5 + 6.3.1)
// ================================================================

// StashDonedataAtFinal records the donedata payload evaluated on a
// top-level <final> entry so an invoking parent can lift it onto
// done.invoke.<id>._event.data.
//
// Matches C++ StaticExecutionEngine::stashDonedataAtFinal and Rust
// Engine::stash_donedata_at_final.
func (e *Engine[S, E]) StashDonedataAtFinal(data string) {
	e.donedataAtFinal = data
}

// DonedataAtFinal returns the donedata payload stashed on top-level
// <final> entry, or "" if none was stashed.
//
// Matches C++ StaticExecutionEngine::donedataAtFinal and Rust
// Engine::donedata_at_final.
func (e *Engine[S, E]) DonedataAtFinal() string {
	return e.donedataAtFinal
}

// ================================================================
// Scheduler passthrough
// ================================================================

// readyAtUs is the deadline of a send delayed by delay: this turn's instant
// plus the delay's microseconds (delayTicksUs), and the latest instant the
// clock holds where the sum would pass it.
func (e *Engine[S, E]) readyAtUs(delay time.Duration) int64 {
	now, ticks := e.schedNowUs(), delayTicksUs(delay)
	if ticks > math.MaxInt64-now {
		return math.MaxInt64
	}
	return now + ticks
}

// ScheduleEvent schedules an event for delayed delivery. Returns the send ID.
//
// The deadline is this turn's instant plus the delay — see beginTurn for why
// the reading is the turn's rather than this statement's.
//
// sender is the id of the sending session — this one for a `<send>` — whose
// published location is the event's origin when it arrives (docs/adr/0090).
func (e *Engine[S, E]) ScheduleEvent(event E, delay time.Duration, sendID, eventData, sender string) string {
	readyAtUs := e.readyAtUs(delay)
	return e.scheduler.ScheduleEventAt(event, readyAtUs, sendID, eventData, sender)
}

// SendNamedExternal is a `<send eventexpr>` this session addresses to its own
// EXTERNAL queue, now or after delay (§scxml-6.2 + §scxml-3.12.1 + §scxml-5.10).
//
// The name is computed at run time, so the document cannot have written it: it
// is delivered as the event ResolveEventByName gives it — the document's own
// event of that name, the longest token prefix of it the document writes, or its
// wildcard — and a name no descriptor of the document could match is dropped, as
// one that arrives from outside is. `_event.name` is the whole name whenever the
// member is not called that, a delayed send's included.
func (e *Engine[S, E]) SendNamedExternal(name string, delay time.Duration, sendID, eventData, sender string) {
	event, ok := e.ResolveEventByName(name)
	if !ok {
		return
	}
	arrival := e.arrivalNameOf(event, name)
	if delay > 0 {
		readyAtUs := e.readyAtUs(delay)
		e.scheduler.ScheduleEventNamedAt(event, readyAtUs, sendID, eventData, sender, arrival)
		return
	}
	meta := NewEventWithMetadata(event)
	meta.Metadata = SentBySession(sendID, sender)
	meta.Metadata.Data = eventData
	meta.Metadata.Name = arrival
	e.RaiseExternalWithMeta(meta)
}

// SendNamedInternal is the internal-queue twin of SendNamedExternal: a
// `<send target="#_internal" eventexpr>`, now or after delay. A delay postpones
// it and does not change the queue (§scxml-6.2).
func (e *Engine[S, E]) SendNamedInternal(name string, delay time.Duration, sendID, eventData, sender string) {
	event, ok := e.ResolveEventByName(name)
	if !ok {
		return
	}
	if delay > 0 {
		e.ScheduleRoutedEvent(event, delay, sendID, eventData, sender,
			ScheduledRoute{Kind: RouteInternalQueue, EventName: name})
		return
	}
	meta := NewEventWithMetadata(event)
	meta.Metadata.Data = eventData
	meta.Metadata.Name = e.arrivalNameOf(event, name)
	e.Raise(meta)
}

// ChildSettler is implemented by a generated policy that invokes: it settles
// what its children sent it while one was driven, so that nothing is between the
// two sessions when the drive returns (§scxml-6.4; docs/adr/0045): the events a
// child sent `#_parent` are raised on this session, and a child that reached its
// final state raises `done.invoke` once. A save at any boundary of the session then
// finds every child's buffer empty.
type ChildSettler[S comparable, E comparable] interface {
	SettleChildren(engine *Engine[S, E])
}

// settleChildren settles the children of the policy after a delivery made to one
// of them, which the child took at once and may have answered.
func (e *Engine[S, E]) settleChildren() {
	if settler, ok := any(e.policy).(ChildSettler[S, E]); ok {
		settler.SettleChildren(e)
	}
}

// InvocationDelivery is implemented by a generated policy that invokes, so it
// can hand a delayed send's event to one of its invocations (§scxml-6.2 +
// §scxml-6.4). It answers whether that invocation was there to take it.
//
// Detected rather than required, as the C++ engine detects its policy's
// delivery hooks: a policy with no invocations — every hand-written test
// policy among them — must not have to say so.
//
// sender is the id of the session that sent the event, this one: the child
// reads the location it publishes as `_event.origin` (docs/adr/0090, section
// 2).
type InvocationDelivery interface {
	DeliverToInvocation(invokeID, eventName, eventData, sendID, sender string) bool
}

// ParentDelivery is implemented by a generated policy, so a delayed
// `<send target="#_parent">` can reach the session that invoked it. Separate
// from InvocationDelivery because the machine that needs it is an invoked
// child, which need not invoke anything itself.
type ParentDelivery interface {
	DeliverToParent(eventName, eventData string) bool
	// HasParentSession answers whether a session invoked this one (W3C SCXML
	// C.1), asked when a `<send targetexpr>` names `#_parent`.
	HasParentSession() bool
}

// ParentSession is implemented by a generated policy, so a send addressed to
// the location the session that invoked this one publishes reaches it as
// `#_parent` does: the address a reply to an event the parent sent
// goes to (docs/adr/0090). Detected rather than required, as ParentDelivery is.
type ParentSession interface {
	IsParentSession(sessionID string) bool
}

// ChildSessionDelivery is implemented by a generated policy that invokes, so a
// send addressed to a child's published location reaches that child
// (§scxml-C-1). IsChildSessionRunning is the test DeliverToChildSession makes;
// sender is the session that sent the event, as for InvocationDelivery.
type ChildSessionDelivery interface {
	DeliverToChildSession(childSessionID, eventName, eventData, sender string) bool
	IsChildSessionRunning(childSessionID string) bool
}

// InvocationRunning is implemented by a generated policy that invokes: whether
// `#_<invokeid>` names an invocation running now (§scxml-6.4 + §scxml-C-1). One
// that has not started, or whose session has reached its final state, is not
// there to address, and a send naming it is reported when it is made.
type InvocationRunning interface {
	IsInvocationRunning(invokeID string) bool
}

// ChildDeadline is implemented by a generated policy that invokes: the nearest
// deadline of any child it is running, as a duration from now, and whether
// there is one (§scxml-6.4).
//
// The parent's Tick ticks every running child, so a moment a child needs is a
// moment of this machine's clock too, and TimeUntilNextScheduled counts it. A
// child that has ended answers nothing, and a child's own children count
// through the child's own answer.
type ChildDeadline interface {
	NextChildDeadline() (time.Duration, bool)
}

// TargetSendOutcome is what became of a <send> handed to SendToTarget.
type TargetSendOutcome int

const (
	// TargetSent means delivered, or scheduled to be when its delay elapses.
	TargetSent TargetSendOutcome = iota
	// TargetNotSupported means the value is not a target: the caller raises
	// error.execution (§scxml-6.2.4).
	TargetNotSupported
	// TargetNotReachable means nothing the value names is there: the caller
	// raises error.communication (§scxml-C-1).
	TargetNotReachable
)

// SendToTarget sends to a target value read at run time (§scxml-6.2.4,
// §scxml-C-1).
//
// A `targetexpr` is a target: whatever value it yields is routed as the same
// value written in `target` is — ClassifyTarget reads it, the table C++
// `SendHelper::classifyTarget` holds — sent at once or, with a positive delay,
// from the scheduler through deliverRouted when it comes due. An invocation or
// a session the value names that is not running now is reported now; one that
// ends while a delayed send waits is reported when it comes due.
//
// event is this machine's spelling of the event, for its own queues, valid
// when hasEvent; a child or a parent resolves eventName.
func (e *Engine[S, E]) SendToTarget(event E, hasEvent bool, eventName, target, ownSessionID string, delay time.Duration, sendID, eventData, sender string) TargetSendOutcome {
	resolved := ClassifyTarget(target, ownSessionID)
	delayed := delay > 0
	var route ScheduledRoute
	switch resolved.Kind {
	case TargetUnsupported, TargetMesh:
		return TargetNotSupported
	case TargetUnreachable:
		return TargetNotReachable
	case TargetSelfExternal:
		if hasEvent {
			// §scxml-5.10: event is the member the sender's name resolved to in
			// THIS machine's document, so its own queues are told the name it
			// was sent under when the member is not called that.
			arrival := e.arrivalNameOf(event, eventName)
			if delayed {
				readyAtUs := e.readyAtUs(delay)
				e.scheduler.ScheduleEventNamedAt(event, readyAtUs, sendID, eventData, sender, arrival)
			} else {
				meta := NewEventWithMetadata(event)
				meta.Metadata = SentBySession(sendID, sender)
				meta.Metadata.Data = eventData
				meta.Metadata.Name = arrival
				e.RaiseExternalWithMeta(meta)
			}
		}
		return TargetSent
	case TargetInternal:
		route = ScheduledRoute{Kind: RouteInternalQueue, EventName: eventName}
	case TargetParent:
		// §scxml-C-1: a session nothing invoked has no parent to address,
		// delayed or not.
		parent, ok := any(e.policy).(ParentDelivery)
		if !ok || !parent.HasParentSession() {
			return TargetNotReachable
		}
		route = ScheduledRoute{Kind: RouteParent, EventName: eventName}
	case TargetInvocation:
		running, ok := any(e.policy).(InvocationRunning)
		if !ok || !running.IsInvocationRunning(resolved.ID) {
			return TargetNotReachable
		}
		route = ScheduledRoute{Kind: RouteInvocation, EventName: eventName, InvokeID: resolved.ID}
	case TargetSession:
		// §scxml-C-1: the location the session that invoked this one
		// publishes is a target, as `#_parent` is — the address a reply to an
		// event the parent sent goes to (docs/adr/0090).
		if parent, ok := any(e.policy).(ParentSession); ok && parent.IsParentSession(resolved.ID) {
			route = ScheduledRoute{Kind: RouteParent, EventName: eventName}
			break
		}
		sessions, ok := any(e.policy).(ChildSessionDelivery)
		if !ok || !sessions.IsChildSessionRunning(resolved.ID) {
			return TargetNotReachable
		}
		route = ScheduledRoute{Kind: RouteSession, EventName: eventName, SessionID: resolved.ID}
	}
	if route.Kind == RouteInternalQueue && !hasEvent {
		return TargetSent
	}
	if delayed {
		e.ScheduleRoutedEvent(event, delay, sendID, eventData, sender, route)
		return TargetSent
	}
	if e.deliverRoutedNow(event, route, eventData, sendID, sender) {
		return TargetSent
	}
	return TargetNotReachable
}

// deliverRoutedNow delivers a send to the target a route names, now — the one
// delivery a send made at once and a delayed send whose wait is over both go
// through (§scxml-6.2.4: a delay postpones a send, it does not change where it
// goes). It answers whether the target was there to take the event.
func (e *Engine[S, E]) deliverRoutedNow(event E, route ScheduledRoute, eventData, sendID, sender string) bool {
	switch route.Kind {
	case RouteInternalQueue:
		// An event on the internal queue is an internal event, whose origin the
		// processor leaves blank (docs/adr/0090, section 2): no pair, and no
		// sender.
		meta := NewEventWithMetadata(event)
		meta.Metadata.Data = eventData
		meta.Metadata.SendID = sendID
		if route.EventName != "" {
			meta.Metadata.Name = e.arrivalNameOf(event, route.EventName)
		}
		e.Raise(meta)
		return true
	case RouteInvocation:
		if invocations, ok := any(e.policy).(InvocationDelivery); ok {
			delivered := invocations.DeliverToInvocation(route.InvokeID, route.EventName, eventData, sendID, sender)
			e.settleChildren()
			return delivered
		}
	case RouteSession:
		if sessions, ok := any(e.policy).(ChildSessionDelivery); ok {
			delivered := sessions.DeliverToChildSession(route.SessionID, route.EventName, eventData, sender)
			e.settleChildren()
			return delivered
		}
	case RouteParent:
		if parent, ok := any(e.policy).(ParentDelivery); ok {
			return parent.DeliverToParent(route.EventName, eventData)
		}
	}
	return false
}

// ScheduleRoutedEvent schedules a delayed send whose target is not this
// session's own external queue (§scxml-6.2). Returns the send ID.
//
// A delay postpones a send; it does not change where the send goes. The
// generated send site resolves the target when the send is made and hands it
// over here, so the delivery at the end of the delay reaches it — in the same
// queue as every other delayed send, which is what lets one `<cancel sendid>`
// (§scxml-6.3) reach it. event is this machine's own spelling of the event,
// used for the internal queue; a child or a parent resolves route.EventName.
func (e *Engine[S, E]) ScheduleRoutedEvent(event E, delay time.Duration, sendID, eventData, sender string, route ScheduledRoute) string {
	readyAtUs := e.readyAtUs(delay)
	return e.scheduler.ScheduleRoutedAt(event, readyAtUs, sendID, eventData, sender, route)
}

// deliverRouted delivers a delayed send whose wait is over to the target it
// named.
//
// §scxml-C-1: "If the SCXML Processor cannot dispatch the event to the
// target, it MUST place the error error.communication on the internal event
// queue of the session that attempted to send the event." For a delayed send
// the dispatch is this delivery, so an invocation that has ended in the
// meantime is reported here, not when the send was made.
func (e *Engine[S, E]) deliverRouted(act ReadyAct[E]) {
	if e.deliverRoutedNow(act.Event, *act.Route, act.Data, act.SendID, act.Sender) {
		return
	}
	if communicationError, ok := e.policy.GetEventFromName("error.communication"); ok {
		errEvt := NewPlatformError(communicationError, errorreason.ErrorReasonTargetUnreachable, "<send> named a target that was no longer there when its delay elapsed")
		errEvt.Metadata.SendID = act.SendID
		e.Raise(errEvt)
	}
}

// ScheduleHostSend arms a host-served `<send delay>`, to be performed when the
// delay elapses (§scxml-6.2.4 + §scxml-6.2.5). Returns the send ID.
//
// The delayed twin of PerformHostSend, called by the generated send site in its
// place when the document wrote a delay. §scxml-6.2.4 makes the wait a property
// of the send and not of the processor it named, so the two differ in WHEN the
// act happens and in nothing else — including the §scxml-6.2 report owed when
// nobody performs it, which Tick makes at the deadline.
//
// The act lands in the same queue as ScheduleEvent, so CancelEvent drops it
// (§scxml-6.3) and TimeUntilNextScheduled counts it.
func (e *Engine[S, E]) ScheduleHostSend(request HostSendRequest, delay time.Duration, sendID string) string {
	readyAtUs := e.readyAtUs(delay)
	return e.scheduler.ScheduleHostSendAt(request, readyAtUs, sendID)
}

// NextAutoSendID is the id for a `<send idlocation>`, which the document keeps
// and may name in a `<cancel>` later: `_auto_send_` and the
// number of ids this machine has generated, counted from one. Unique within the
// machine, as the send's id must be, and the same text on every backend (at
// most 31 bytes: the largest `uint64` is twenty digits).
func (e *Engine[S, E]) NextAutoSendID() string {
	e.autoSendSeq++
	return fmt.Sprintf("_auto_send_%d", e.autoSendSeq)
}

// CancelEvent cancels a previously scheduled event by send ID.
func (e *Engine[S, E]) CancelEvent(sendID string) bool {
	return e.scheduler.CancelEvent(sendID)
}

// HasReadyEvents returns whether the scheduler has events ready to fire.
func (e *Engine[S, E]) HasReadyEvents() bool {
	return e.scheduler.HasReadyEventsAt(e.schedNowUs())
}

// TimeUntilNextScheduled reports how long until this machine next needs Tick.
// Zero means something is due now; the bool is false when the scheduler is
// empty and no clock-driven wake-up is owed.
//
// NeedsEventScheduler tells a host *which* entry point to drive the machine
// with. This tells it *when*, and a host that cannot ask has only one move
// left: pick a polling interval. That guess is not free in either direction —
// measured on a document whose <send delay="200ms"> is cancelled by a 100 ms
// signal, a 1 ms interval spends 176 wasted ticks to be on time, a 500 ms one
// fires 300 ms late, and a 250 ms one steps over both deadlines at once. An
// interval cannot straddle two deadlines it was never told about.
//
// The answer feeds a host loop directly — a time.After in a select, a
// context deadline, a ticker reset.
//
// §scxml-6.4: the session's OWN scheduler is not the whole answer. This
// machine's Tick advances every running child, so a child's deadline is a
// deadline of this machine's clock, and the answer is the nearest of the two.
// Counting only the parent's own made a host that walked time by it step over
// a timer its child had armed — or, for a parent that arms nothing itself, be
// told there was nothing to wait for at all.
func (e *Engine[S, E]) TimeUntilNextScheduled() (time.Duration, bool) {
	// A restore that re-armed a host-run invocation owes the machine a tick
	// before any clock does: the invocation starts at the top of the first
	// macrostep and the deadline it keeps is armed there, so until that tick the
	// scheduler holds nothing to wait for and a host asleep on this answer would
	// never drive the machine at all. That is now.
	if len(e.restoredHostInvokes) > 0 {
		return 0, true
	}
	var soonest time.Duration
	found := false
	if nextUs, ok := e.scheduler.NextReadyAtUs(); ok {
		remaining := nextUs - e.schedNowUs()
		if remaining < 0 {
			remaining = 0
		}
		soonest, found = DelayOfUs(uint64(remaining)), true
	}
	if children, ok := any(e.policy).(ChildDeadline); ok {
		if due, ok := children.NextChildDeadline(); ok && (!found || due < soonest) {
			soonest, found = due, true
		}
	}
	return soonest, found
}

// ================================================================
// Clock (§scxml-6.2.2)
// ================================================================

// Clock reports where this engine reads "now" from — see SceClock.
//
// Never nil: an engine that was never given one reads a MonotonicClock, which
// is installed on first use.
func (e *Engine[S, E]) Clock() SceClock {
	if e.clock == nil {
		e.clock = NewMonotonicClock()
	}
	return e.clock
}

// SetClock installs the SceClock this engine measures its <send delay>
// deadlines against.
//
// Must be called before Initialize: the entry configuration's <onentry> can arm
// delayed sends, and swapping the clock under deadlines already computed from
// another one would leave the queue holding two incomparable time bases. That
// is a programming error rather than a recoverable condition, so it panics.
func (e *Engine[S, E]) SetClock(clock SceClock) {
	if clock == nil {
		panic("sce: Engine.SetClock requires a clock; pass NewMonotonicClock() for the default")
	}
	if e.isRunning {
		panic("sce: Engine.SetClock must be called before Initialize(): this engine has " +
			"already armed its entry configuration against the previous clock, and " +
			"deadlines from two clocks do not compare")
	}
	e.clock = clock
}

// AdvanceTimeUs moves this engine's clock forward by us microseconds and runs
// whatever that made due (§scxml-6.2).
//
// The host-owned twin of Tick: Tick asks a clock that moves on its own what
// time it is, this one *sets* what time it is and then ticks. A machine driven
// exclusively through here has no dependency on the load of the machine it runs
// on — the same sequence of calls produces the same configuration every time.
//
// Panics unless Clock is a *ManualClock, because that is the only kind of clock
// a host can move. Calling it against the monotonic default is a programming
// error, not a no-op: it means the caller believes it owns time and it does
// not, and the events it is waiting for will arrive on a schedule it did not
// choose.
func (e *Engine[S, E]) AdvanceTimeUs(us int64) {
	manual, ok := e.Clock().(*ManualClock)
	if !ok {
		panic("sce: Engine.AdvanceTimeUs needs a *ManualClock in Clock(); this engine's " +
			"time is not the host's to move. Call SetClock(NewManualClock(0)) before " +
			"Initialize(), or drive this machine with Tick() and TimeUntilNextScheduled()")
	}
	manual.AdvanceUs(us)
	e.Tick()
}

// AdvanceTimeMs is AdvanceTimeUs by ms whole milliseconds, for a host whose
// steps are counted in them.
func (e *Engine[S, E]) AdvanceTimeMs(ms int64) {
	e.AdvanceTimeUs(msToUs(ms))
}

// NowUs reports this engine's current reading of Clock, in microseconds since
// that clock's origin.
//
// The absolute counterpart of TimeUntilNextScheduled's relative answer. A host
// owning time through a ManualClock uses it to say where in the run it is; a
// host on the wall clock uses it to correlate an engine's deadlines with its
// own log.
func (e *Engine[S, E]) NowUs() int64 {
	return e.schedNowUs()
}

// NowMs is NowUs in the whole milliseconds that have passed: the reading
// rounded down, as a clock's face shows the last mark it passed.
func (e *Engine[S, E]) NowMs() int64 {
	return e.schedNowUs() / 1000
}

// schedNowUs answers §scxml-3.13's question — what time it is, for everything
// this turn arms or judges.
//
// The clause executes a microstep's executable content as one unit and a
// macrostep as a chain of those, so "now" is a property of the turn the engine
// is in rather than of the statement asking for it. Between turns there is no
// turn for it to be a property of, and the host's queries
// (TimeUntilNextScheduled, NowUs) read the clock live.
func (e *Engine[S, E]) schedNowUs() int64 {
	if e.inTurn {
		return e.turnNowUs
	}
	return e.Clock().ElapsedUs()
}

// beginTurn opens a turn: it takes the single clock reading that everything
// inside it uses.
//
// Returns whether this call is the one that opened it, which endTurn needs so a
// nested entry point (ProcessEvent delegating to Step, Tick doing the same)
// does not close the outer turn early.
//
// §scxml-6.2.2 makes a delay the wait the DOCUMENT asks for — "how long the
// processor should wait before dispatching the message". Time the host spent
// descheduled between two statements of one microstep is not part of any delay
// the document wrote, so it must not reach the deadline. Reading the clock per
// statement instead was two defects at once, both measured on this backend:
//
//   - Two <send delay>s executed by one <onentry> took a reading each, so a
//     host descheduled between them by more than the gap between their delays
//     got the later send's deadline first — and the engine then dispatched them
//     in that order, so the document's <cancel> arrived after the event it
//     named. Which of two events the author ordered arrives first became a fact
//     about the host's scheduler.
//   - The dispatch loop in Tick re-read it on every pass, so a tick slow enough
//     to cross the next deadline dispatched that entry too, then the one after
//     it — the engine chasing deadlines its own slowness created, in a loop the
//     host cannot get between.
//
// Neither is reachable from a clock that is read once per turn.
func (e *Engine[S, E]) beginTurn() bool {
	if e.inTurn {
		return false
	}
	e.turnNowUs = e.Clock().ElapsedUs()
	e.inTurn = true
	// docs/adr/0172, D2 and D3: the turn's sample is taken where its clock is
	// read, from the same reading, so an input and `_x.now_ms` are as fixed for
	// the turn as every deadline of it is.
	if opener, ok := any(e.policy).(TurnOpener); ok {
		opener.OpenTurn(e.turnNowUs / 1000)
	}
	return true
}

// endTurn closes a turn opened by beginTurn.
func (e *Engine[S, E]) endTurn(opened bool) {
	if opened {
		e.inTurn = false
	}
}

// DiscardedExternalEvents reports how many events this engine took off the
// external queue and discarded because no transition in any active state
// matched them (§scxml-3.1.2).
//
// Discarding is what the clause requires. This is the part the clause does not
// cover: the host that queued the event cannot otherwise tell that outcome
// from a handled one, because a self transition, a targetless internal
// transition and a discard all leave the configuration alone. Comparing the
// count across a drive is what turns "the machine ignored what I sent" into
// something the program can see.
//
// The C++ Interpreter has answered this all along (processEvent's
// TransitionResult.success, and getStatistics().failedTransitions); this is the
// generated engines' side of the same question.
//
// Counts external-queue events only. An internal <raise> that matches nothing
// is discarded too, but both ends of that are inside the document.
//
// It counts, too, an external delivery its door refused in a document that
// declares no error.execution: nothing is taken in its place, so this is where
// the host sees it (docs/adr/0086, section 4.2).
func (e *Engine[S, E]) DiscardedExternalEvents() uint32 {
	return e.discardedExternalEvents
}

// LastDiscardedEvent reports the most recent event DiscardedExternalEvents
// counted. The bool is false while that count is zero — the zero value of E is
// a real event, so it cannot stand in for "none".
//
// A count says something went nowhere; this says which thing did, which is the
// question a host debugging a stalled supervisor actually has.
func (e *Engine[S, E]) LastDiscardedEvent() (E, bool) {
	return e.lastDiscardedEvent, e.hasDiscarded
}

// NotePayloadReading records which §scxml-B-2-8-1 rung the payload just bound
// got.
//
// Called by generated code immediately after it binds _event, because that is
// the only moment the rung is known. Four of the five readings are the ladder
// working and are recorded by being ignored; the fifth is the one a host is
// wrong about.
func (e *Engine[S, E]) NotePayloadReading(event E, reading PayloadReading) {
	if reading == PayloadUndecodable {
		e.undecodablePayloads++
		e.lastUndecodablePayload = event
		e.hasUndecodable = true
	}
}

// UndecodablePayloads reports how many events arrived carrying a payload that
// announced itself as structure and that the datamodel could not read as one.
//
// §scxml-B-2-8-1 requires the fallback: content the processor cannot interpret
// becomes a space-normalized string. What it does not require — and what
// nothing here used to provide — is any way for the host that SENT that
// payload to learn its fields have stopped existing. The document reads
// _event.data.field, gets nothing, assigns nothing, and the run continues;
// measured 2026-08-22 on three independent Lua implementations, a payload in
// Lua's own table syntax silently emptied every variable the receiving
// transition assigned, including the one that primes the next session.
//
// Counts only the reading a host can act on. Prose delivered as text is the
// ladder working (W3C test 562) and is not counted, because a diagnostic that
// fires when nothing is wrong is one nobody reads.
func (e *Engine[S, E]) UndecodablePayloads() uint32 {
	return e.undecodablePayloads
}

// LastUndecodablePayload reports the most recent event UndecodablePayloads
// counted. The bool is false while that count is zero, for the same reason as
// LastDiscardedEvent: the zero value of E is a real event.
func (e *Engine[S, E]) LastUndecodablePayload() (E, bool) {
	return e.lastUndecodablePayload, e.hasUndecodable
}

// noteUnseenEvent records one external event this machine will never look at.
func (e *Engine[S, E]) noteUnseenEvent(event E) {
	// W3C SCXML Appendix D's main event loop: the loop that would have dequeued this has
	// ended, so the event is not "pending" — it is over.
	e.unseenExternalEvents++
	e.lastUnseenEvent = event
	e.hasUnseen = true
}

// recordUnseenExternalEvents empties the external queue into the count above,
// at the moment the main event loop ends.
//
// Drained rather than left in place so each event is counted exactly once: a
// host that keeps calling Step() on a halted machine would otherwise re-count
// the same queue on every call, and a count that grows while nothing arrives
// is a count nobody can use.
func (e *Engine[S, E]) recordUnseenExternalEvents() {
	for {
		meta, ok := e.externalQueue.Pop()
		if !ok {
			return
		}
		e.noteUnseenEvent(meta.Event)
	}
}

// UnseenExternalEvents reports how many external events the host handed this
// machine that it never looked at, because it had already stopped.
//
// W3C SCXML Appendix D's main event loop exits when the machine reaches a top-level final
// state, and §scxml-3.13 is explicit that the interpreter is then done.
// Refusing the event is therefore correct — and, exactly as with
// DiscardedExternalEvents and UndecodablePayloads, being unable to SAY it
// happened is not part of the clause.
//
// This is the count that separates the third explanation from the other two. A
// host that sent an event and saw nothing move has three candidates:
//
//	dequeued, no transition matched          -> DiscardedExternalEvents
//	dequeued, a transition matched but its
//	  guard was false                        -> neither
//	never dequeued — the machine had stopped -> this one
//
// Measured 2026-08-22: a consumer reported a guarded transition that "never
// fires", and four rewrites of the guard later the guard was still the
// suspect. Driving the same document here fired it on the first try, at that
// consumer's own pinned revision — so the difference was never the guard, and
// nothing in this engine could have said so.
func (e *Engine[S, E]) UnseenExternalEvents() uint32 {
	return e.unseenExternalEvents
}

// LastUnseenEvent reports the most recent event UnseenExternalEvents counted,
// and whether there is one.
//
// A count says an event went unlooked-at; this says which one, which is what a
// host debugging a supervisor that stopped answering actually needs.
func (e *Engine[S, E]) LastUnseenEvent() (E, bool) {
	return e.lastUnseenEvent, e.hasUnseen
}

// UnhandledErrorEvents reports how many error.* events this engine raised that
// no transition in any active state answered.
//
// §scxml-3.12.2 requires the processor to signal its own failures as error.*
// events on the internal queue, and says in the same breath that "they are
// ignored if no transition is found that matches them". Being ignored is the
// clause. Being unable to say it happened is not, and the difference matters to
// exactly one party: the host, which did not write the document, cannot see the
// failure anywhere in the configuration, and is the only one positioned to do
// something about it. A supervisor driving a machine whose <assign> silently
// fails every round reads IsRunning() == true and a plausible state forever.
//
// This is the sibling of DiscardedExternalEvents, and the two are deliberately
// separate counts rather than one. That one stops at the external queue because
// an author's unmatched <raise> has both ends inside the document; an error
// event's sender is the engine, so the same reasoning does not reach it. An
// author's <raise> that matches nothing is still not counted here.
//
// An error the document did answer is not counted either — the document dealt
// with it, and its handling is visible in the configuration the host can
// already read. What this counts is only the silent case.
//
// The C++ Interpreter has answered this all along, through
// getLastStateMachineError() and the message it raises error.execution with;
// this is the generated engines' side of it.
func (e *Engine[S, E]) UnhandledErrorEvents() uint32 {
	return e.unhandledErrorEvents
}

// LastUnhandledError reports the most recent error event UnhandledErrorEvents
// counted. The bool is false while that count is zero — the zero value of E is
// a real event, so it cannot stand in for "none".
//
// Which error it was narrows a silent failure from "something in this machine is
// broken" to a class: error.execution is the document's own executable content
// failing, error.communication is a <send> or <invoke> that could not reach its
// target — two different repairs, and a count alone separates neither.
func (e *Engine[S, E]) LastUnhandledError() (E, bool) {
	return e.lastUnhandledError, e.hasUnhandledError
}

// ErrorCascadeEvents reports how many error.* events this engine refused to
// queue because the error handler that raised them had been failing for
// maxErrorCascadeDepth links running.
//
// §scxml-3.12.2 says an unmatched error event is ignored, and
// UnhandledErrorEvents is that case. This is its opposite and its worse half:
// the document does match the error, and the handler fails the same way every
// time. The failure raises error.execution, the same transition answers it,
// and the drain never empties. Nothing in the clause covers it — it bounds
// what happens to an error nobody wants, not an error everybody wants and
// nobody can handle.
//
// Left to run, that is not a hang: it is a core at 100% forever. Measured
// 2026-08-19 on a two-line document, the Python engine turned 37,000 links a
// second while its configuration never moved and IsRunning() stayed true — the
// exact reading an unattended supervisor takes as healthy. So the engine stops
// feeding the chain and says how often it had to, which is the one fact that
// separates "this machine is idle" from "this machine's error handling is
// broken".
//
// A document that fails five hundred times cleanly counts zero here: the chain
// is measured from handler to handler, not from failure to failure, and any
// other internal event resets it. Nothing is discarded that a working document
// would have processed.
func (e *Engine[S, E]) ErrorCascadeEvents() uint32 {
	return e.errorCascadeEvents
}

// LastErrorCascadeEvent reports the most recent error event ErrorCascadeEvents
// refused. The bool is false while that count is zero — the zero value of E is
// a real event, so it cannot stand in for "none".
//
// Which error it was names the repair: error.execution is a handler whose own
// executable content fails, error.communication one that answers an
// unreachable target by talking to it again.
func (e *Engine[S, E]) LastErrorCascadeEvent() (E, bool) {
	return e.lastErrorCascadeEvent, e.hasErrorCascadeEvent
}

// TruncatedMacrosteps reports how many macrosteps this engine stopped short
// because their chain was still going after maxMacrostepMicrosteps microsteps.
//
// The specification says a macrostep ends in a configuration where nothing is
// enabled by NULL and no internal event is left, and its Principles and
// Constraints add that a macrostep may not terminate and that this "is
// currently allowed". A document with a cyclic eventless transition is
// therefore not malformed, and neither is one whose <raise> answers itself;
// both are documents whose macrostep is infinite, and an engine that runs
// either to the letter never returns.
//
// Both are counted here, because they are the same fact to a host: the
// macrostep it just drove did not reach a stable configuration. Which chain it
// was is what LastTruncatedMacrostepState points at.
//
// This engine does not run it to the letter. It stops, and this count is how a
// host learns that it did — because every other reading says the opposite:
// CurrentState answers, IsRunning is true, and the call returned in
// microseconds. The configuration behind those answers is not the stable one
// the clause promises; it is wherever the hundredth microstep happened to
// land, and the document has more to do that this engine will not do.
//
// A document whose chain is a hundred microsteps long and then settles counts
// zero: the ceiling is on microsteps taken, and the macrostep is only counted
// here when the loop still had work after them — a transition enabled by NULL,
// or an event left on the internal queue. Long chains are ordinary; endless
// ones are not.
func (e *Engine[S, E]) TruncatedMacrosteps() uint32 {
	return e.truncatedMacrosteps
}

// LastTruncatedMacrostepState reports the state this engine was in when it
// last stopped a macrostep that way. The bool is false while
// TruncatedMacrosteps is zero — the zero value of S is a real state, so it
// cannot stand in for "none".
//
// Which state it was is the whole repair: an endless chain is a closed walk
// through the state graph, and this names one state on it — the source of the
// transition that was refused, or the state the drain was standing in when it
// stopped taking internal events. The count alone says a document somewhere
// cannot settle; this says where to look.
func (e *Engine[S, E]) LastTruncatedMacrostepState() (S, bool) {
	return e.lastTruncatedMacrostepState, e.hasTruncatedMacrostep
}

// TruncatedEventChains reports how many invocations of the main event loop this
// engine handed back with an external event still queued, because the
// invocation had already taken MaxExternalEventsPerCall of them
// (ARCHITECTURE.md "External-Event Budget").
//
// TruncatedMacrosteps counts a macrostep that does not end; this counts the
// other way a call fails to return: every macrostep ends, and each one queues
// the event that starts the next (<send event="again"/>, no target, answered by
// a transition that sends it again). The specification bounds neither, and an
// engine that ran either to the letter would never return, with CurrentState
// answering, IsRunning true and no sign that anything went wrong. This is that
// sign.
//
// Counted when the loop still had work after the budget. A call that takes
// exactly the budget and empties the queue counts zero: a long backlog is
// ordinary, an endless one is not. The events left queued stay queued, so a host
// that calls again gets another budget and the machine goes on from where it
// was; what the host learns is that this call did not reach quiet.
//
// A cut of the same-instant bound on the scheduler counts here too (see Tick).
func (e *Engine[S, E]) TruncatedEventChains() uint32 {
	return e.truncatedEventChains
}

// LastTruncatedEvent reports the event at the head of the queue when this
// engine last handed a call back that way. The bool is false while
// TruncatedEventChains is zero — and for a cut of the scheduler whose due entry
// delivers no event of this machine's — because the zero value of E is a real
// event and cannot stand in for "none". In a chain that sends itself an event it
// is that event: the count says a call did not reach quiet and this says what it
// was still taking.
func (e *Engine[S, E]) LastTruncatedEvent() (E, bool) {
	return e.lastTruncatedEvent, e.hasTruncatedEvent
}

// MaxExternalEventsPerCall reports the most external events one invocation of
// the main event loop may take.
func (e *Engine[S, E]) MaxExternalEventsPerCall() uint32 {
	if e.maxExternalEventsPerCall == 0 {
		return defaultMaxExternalEventsPerCall
	}
	return e.maxExternalEventsPerCall
}

// SetMaxExternalEventsPerCall lets a host choose the budget of one invocation. A
// host that hands the machine a backlog it means the machine to work through in
// one call knows its size, and this engine does not. Settable at any time.
//
// A budget below one is refused and changes nothing: a budget that takes no
// event is a machine that cannot run, not a stricter one — every call would
// hand control back with the queue untouched and say it had been cut. So is one
// the counter cannot hold.
func (e *Engine[S, E]) SetMaxExternalEventsPerCall(limit int) error {
	if limit < 1 || uint64(limit) > uint64(math.MaxUint32) {
		return fmt.Errorf("sce: the budget of one call is a whole number of events, at least one and at most %d; got %d",
			uint64(math.MaxUint32), limit)
	}
	e.maxExternalEventsPerCall = uint32(limit)
	return nil
}

// SetMaxMicrostepsPerMacrostep sets the most microsteps one macrostep of this
// machine takes before it is stopped (a thousand where never set), which a host
// that has proven the length of its document's macrosteps sets to that length
// (docs/adr/0242, D6). A limit below one is refused and changes nothing.
func (e *Engine[S, E]) SetMaxMicrostepsPerMacrostep(limit int) error {
	if limit < 1 {
		return fmt.Errorf("sce: a macrostep takes a whole number of microsteps, at least one; got %d", limit)
	}
	e.maxMicrosteps = limit
	return nil
}

// microstepCeiling is the most microsteps one macrostep takes.
func (e *Engine[S, E]) microstepCeiling() int {
	if e.maxMicrosteps == 0 {
		return maxMacrostepMicrosteps
	}
	return e.maxMicrosteps
}

// recordTruncatedEventChain says that a call was handed back with work still
// waiting: the count, and what it was still taking. The bound itself is enforced
// by the caller; this is only the report.
func (e *Engine[S, E]) recordTruncatedEventChain(head E, hasHead bool) {
	e.truncatedEventChains++
	e.lastTruncatedEvent = head
	e.hasTruncatedEvent = hasHead
}

// ================================================================
// Callbacks
// ================================================================

// SetCompletionCallback registers a callback invoked when the engine reaches a
// final state (§scxml-6.4).
func (e *Engine[S, E]) SetCompletionCallback(callback func()) {
	e.completionCallback = callback
}

// SetHTTPSendCallback registers an HTTP send dispatcher callback (§scxml-C-2).
//
// The callback answers what became of the POST. A non-nil error says the
// request could not be delivered, and the engine reports the send as one it was
// unable to dispatch (§scxml-6.2.4). Otherwise the request was delivered: a
// non-nil *HttpSendResponse is the event the receiver answered with, which the
// engine injects into the external queue, and nil is a delivery answered with
// no event.
func (e *Engine[S, E]) SetHTTPSendCallback(callback func(HttpSendRequest) (*HttpSendResponse, error)) {
	e.onHTTPSend = callback
}

// PerformHTTPSend dispatches a BasicHTTP send through the registered callback
// (§scxml-C-2).
//
// The callback is the sole dispatch mechanism; the engine has no knowledge of
// HTTP transport. §scxml-6.2.4: a send the processor is unable to dispatch puts
// error.communication, carrying the send id, on the internal queue. That is a
// callback that reports the request undelivered, and a machine given no
// callback at all, which has no way to dispatch it: neither is dropped unsaid.
func (e *Engine[S, E]) PerformHTTPSend(target, eventName, content string, params map[string][]string, sendID string) {
	if e.onHTTPSend == nil {
		e.raiseUndeliveredHTTPSend(sendID, "no BasicHTTP transport is registered (SetHTTPSendCallback)")
		return
	}
	resp, err := e.onHTTPSend(HttpSendRequest{
		Target:    target,
		EventName: eventName,
		Content:   content,
		Params:    params,
		SendID:    sendID,
	})
	if err != nil {
		e.raiseUndeliveredHTTPSend(sendID, "the BasicHTTP request to "+target+" was not delivered: "+err.Error())
		return
	}
	if resp != nil {
		// The BasicHTTP processor's rules give a response no reply address
		// beyond its data, so it carries no origin (docs/adr/0090, section 2).
		metadata := ExternalMetadata("")
		metadata.Data = resp.EventData
		if meta, ok := e.arrivingEvent(resp.EventName, metadata); ok {
			e.enqueueExternal(meta)
		}
	}
}

// raiseUndeliveredHTTPSend reports a BasicHTTP send this processor was unable
// to dispatch: error.communication carrying the send id, on the internal queue
// (§scxml-6.2.4). A document that declares no error.communication resolves
// nothing, and nothing is raised.
func (e *Engine[S, E]) raiseUndeliveredHTTPSend(sendID, reason string) {
	if communicationError, ok := e.policy.GetEventFromName("error.communication"); ok {
		errEvt := NewPlatformError(communicationError, errorreason.ErrorReasonTargetUnreachable, reason)
		errEvt.Metadata.SendID = sendID
		e.Raise(errEvt)
	}
}

// ScheduleHTTPSend dispatches a BasicHTTP send once its delay has elapsed
// (§scxml-C-2, §scxml-6.2.4).
//
// A delay is a property of the send and not of the processor it named, so a
// delayed BasicHTTP send waits in the queue every delayed send does: one
// deadline order, one `<cancel sendid>` path (§scxml-6.3), one
// TimeUntilNextScheduled answer. Its entry is the host-served shape carrying the
// BasicHTTP type, and the deadline performs the POST through PerformHTTPSend.
//
// A non-positive delay is performed at once: `delay="0s"` is not a deferral, and
// the document must not need a Tick to see it. Returns the send id used.
func (e *Engine[S, E]) ScheduleHTTPSend(target, eventName, content string, params map[string][]string, delay time.Duration, sendID string) string {
	if delay <= 0 {
		e.PerformHTTPSend(target, eventName, content, params, sendID)
		return sendID
	}
	return e.ScheduleHostSend(HostSendRequest{
		ProcessorType: BasicHTTPEventProcessorType,
		EventName:     eventName,
		Target:        target,
		Content:       content,
		Params:        params,
		SendID:        sendID,
	}, delay, sendID)
}

// RunUntilCompletion runs the state machine to completion or timeout
// (§scxml-6.2).
//
// Calls Tick() in a loop until either the final state is reached or timeout
// elapses. Returns true on completion, false on timeout.
//
// pollInterval is a ceiling on the wait between ticks, not the interval
// actually slept: a nearer scheduler deadline (TimeUntilNextScheduled)
// shortens it, so a caller passing an interval coarser than the document's
// delays no longer steps over them.
//
// Matches Rust Engine::run_until_completion.
func (e *Engine[S, E]) RunUntilCompletion(timeout, pollInterval time.Duration) bool {
	// W3C SCXML: if already stopped but reached final state during initialize(), return true
	if !e.isRunning {
		return e.isInFinalState()
	}

	start := time.Now()
	for !e.isInFinalState() {
		if time.Since(start) > timeout {
			return false
		}
		// The scheduler's own answer wins whenever it is nearer: sleeping past
		// a deadline is what turns a coarse interval into a document that
		// behaves differently, and waking on it costs nothing extra.
		wait := pollInterval
		if next, ok := e.TimeUntilNextScheduled(); ok && next < wait {
			wait = next
		}
		time.Sleep(wait)
		e.Tick()
	}
	return true
}

// ================================================================
// Internal: microstep + macrostep implementation
// ================================================================

// runMainEventLoop is the W3C SCXML Appendix D outer loop
// (§scxml-D-mainEventLoop), and the only place the three exported entry points
// express macrostep semantics.
//
// Appendix D names the external queue exactly once per iteration and it is
// after invoke(inv):
//
//	while running:
//	    while running and not macrostepDone:      # eventless + internal only
//	        ... selectEventlessTransitions() / internalQueue.dequeue() ...
//	    for state in statesToInvoke.sort(entryOrder):
//	        for inv in state.invoke.sort(documentOrder):
//	            invoke(inv)
//	    statesToInvoke.clear()
//	    if not internalQueue.isEmpty(): continue
//	    externalEvent = externalQueue.dequeue()
//
// Folding the external drain into the macrostep-completion loop instead is a
// different algorithm, not a shorter one. The invoked children do not exist
// yet while that drain runs, so everything <onentry> queued for this session
// on the way in is consumed with no autoforward child to receive it — and
// there is no later point at which it is delivered. One external event per
// iteration for the same reason: a state entered by event N's transition must
// have its invokes started before N+1 comes off the queue.
//
// Matches Rust Engine::run_main_event_loop.
func (e *Engine[S, E]) runMainEventLoop() {
	// External events this invocation has taken off the queue, against
	// MaxExternalEventsPerCall. A local, because the budget is one invocation's:
	// a cut leaves the queue as it is and the next invocation gets a budget of
	// its own (ARCHITECTURE.md "External-Event Budget").
	var taken uint32
	for {
		// W3C SCXML Appendix D: complete the macrostep on eventless
		// transitions and internal events alone.
		e.completeMacrostep()

		if !e.isRunning || e.isInFinalState() {
			// W3C SCXML Appendix D's main event loop ends here, and whatever the host put on
			// the external queue ends with it. That is the clause: a machine
			// that reached a top-level final state has exited the interpreter.
			// Saying nothing about it is not the clause — see
			// UnseenExternalEvents.
			//
			// The inbox closes with a run that ended, and what was posted to it
			// before is applied first, so an event posted there is counted with
			// the rest (docs/adr/0084). A stopped run closed it in Stop; one never
			// started keeps what was posted for its first boundary.
			if e.isInFinalState() {
				e.closeInbox()
			}
			e.recordUnseenExternalEvents()
			// §scxml-D-exitInterpreter: the loop is over because the run
			// entered a top-level final, so every state still active is exited
			// now — before the completion callback tells a parent.
			if e.isInFinalState() {
				e.exitInterpreter()
			}
			break
		}

		// §scxml-6.4: invokes for states entered during this macrostep.
		if e.policy.HasInvokeSupport() {
			e.policy.ExecutePendingInvokes(e)
		}
		// The host-run invocations a restore re-armed start as the ones the
		// document just entered do (SCE Accepted Subset §2.15), before the
		// external queue is touched.
		e.startRestoredHostInvokes()

		// W3C SCXML Appendix D: invoking may have raised internal error events
		// (and a child that completed synchronously may already have raised
		// done.invoke); handle them before touching the external queue.
		//
		// Not when this macrostep was already stopped at the ceiling: the queue
		// is non-empty because the drain refused it, so looping back is a spin
		// that takes no microstep, logs nothing, and never ends. Falling
		// through to the external dequeue instead is what keeps a machine
		// inside an endless chain reachable at all — the event that rescues it
		// is on that queue, and the clause's priority would otherwise hold it
		// behind a chain that never ends.
		if !e.macrostepTruncated && e.internalQueue.HasEvents() {
			continue
		}

		// docs/adr/0084: the macrostep is complete, and this is the point before
		// the external queue is consulted. What other goroutines posted since the
		// last boundary is applied here, in the order the inbox took it, so an
		// event it carries joins the external queue behind what this macrostep
		// queued.
		e.drainInbox()

		head, queued := e.externalQueue.Front()
		if !queued {
			break
		}
		// Every macrostep this loop runs ends, so maxMacrostepMicrosteps bounds
		// none of this: a machine that sends itself an external event on every
		// one never empties the queue. Past the budget the queue is left exactly
		// as it is and the call hands back, counted.
		if taken >= e.MaxExternalEventsPerCall() {
			e.recordTruncatedEventChain(head.Event, true)
			break
		}
		taken++
		if !e.processNextExternalEvent() {
			break
		}
	}
}

// completeMacrostep is Appendix D's inner loop: take microsteps on eventless
// transitions and internal events until nothing is enabled by NULL and the
// internal queue is empty — the stable configuration a macrostep ends in — or
// until the macrostep's budget is spent.
//
//	while running and not macrostepDone:
//	    enabledTransitions = selectEventlessTransitions()
//	    if enabledTransitions.isEmpty():
//	        if internalQueue.isEmpty():
//	            macrostepDone = true
//	        else:
//	            internalEvent = internalQueue.dequeue()
//	            datamodel["_event"] = internalEvent
//	            enabledTransitions = selectTransitions(internalEvent)
//	    if not enabledTransitions.isEmpty():
//	        microstep(enabledTransitions.toList())
//
// Eventless transitions are selected again after EVERY microstep, whatever took
// it. A targetless transition that only ran content can enable one as surely as
// a transition that entered a state, and the internal event queued behind it
// waits until that has been asked. So does the turn after an internal event no
// transition matched: it took no microstep, but it was bound as _event, and an
// eventless guard may read _event.
//
// One budget for both branches — see maxMacrostepMicrosteps. A <raise>
// answered by a transition that raises again is a macrostep that never ends,
// exactly as a cyclic eventless transition is; until 2026-08-20 the internal
// branch had no ceiling in any of the seven engines here, so that document did
// not return at all.
//
// Matches Rust Engine::complete_macrostep.
func (e *Engine[S, E]) completeMacrostep() {
	// §scxml-D-enterStates sets running = false on entering a top-level
	// <final>; this engine keeps isRunning for the host's Stop and asks the
	// configuration for the other half.
	for e.isRunning && !e.isInFinalState() && !e.macrostepTruncated {
		enabled := e.selectTransitions(e.policy.NullEvent())
		if len(enabled) > 0 {
			if e.macrostepMicrostepsTaken == e.microstepCeiling() {
				// The chain is still going one microstep past the budget, so
				// this is the case the specification calls a macrostep that
				// does not terminate. Refuse the microstep rather than take it,
				// and publish the refusal: the configuration left behind is not
				// a stable one and only the count says so.
				e.refuseMacrostep(e.currentState)
				return
			}
			e.macrostepMicrostepsTaken++
			// docs/adr/0115, D4: a microstep on eventless transitions is a step.
			e.traceBeginEventless()
			e.microstep(enabled)
			e.traceEnd()
			continue
		}

		if !e.internalQueue.HasEvents() {
			// The queue emptied, so the chain — refused or merely finished —
			// is over. A machine whose next macrostep starts a new one starts
			// it from zero, and the count of what was refused stays where the
			// host reads it.
			e.errorCascadeDepth = 0
			return
		}
		if e.macrostepMicrostepsTaken == e.microstepCeiling() {
			// Work is still queued one microstep past the budget. Refuse the
			// microstep rather than take it: the event stays on the queue,
			// which is where the next macrostep will find it.
			e.refuseMacrostep(e.currentState)
			return
		}
		eventWithMeta, ok := e.internalQueue.Pop()
		if !ok {
			return
		}
		e.takeInternalEvent(eventWithMeta, false)
	}
}

// refuseMacrostep stops the macrostep now in progress at
// maxMacrostepMicrosteps, from whichever branch of the inner loop found the
// budget spent, naming stoppedIn — the state the machine is standing in, which
// is on the walk that cannot end, rather than one the refused microstep would
// have entered.
func (e *Engine[S, E]) refuseMacrostep(stoppedIn S) {
	e.recordTruncatedMacrostep(stoppedIn)
	log.Printf("[sce] Engine::completeMacrostep: macrostep still going after %d microsteps; stopped",
		e.microstepCeiling())
}

// takeInternalEvent binds one event taken off the internal queue as _event,
// selects, and takes the microstep it selects (§scxml-D-mainEventLoop).
//
// It also answers the error.execution a door took in a refused external
// delivery's place, which is the engine's own error as any on this queue is;
// external says that is the event, which was taken off the external queue, and
// its step of the run's trace is an external one (docs/adr/0115, D4).
func (e *Engine[S, E]) takeInternalEvent(eventWithMeta EventWithMetadata[E], external bool) {
	// §scxml-5.10: the door binds it as `_event`, or the error.execution taken
	// in its place; a delivery refused with nothing to take in its place took
	// no microstep and moved nothing (docs/adr/0086, section 4.2).
	eventWithMeta, verdict := e.liftTypedPayload(eventWithMeta)
	if verdict == refusedWhole {
		return
	}
	// §scxml-3.12.2: the processor raises error.* into this queue and the
	// clause says they "are ignored if no transition is found that matches
	// them". Ignoring them is the clause; staying silent about it is not.
	// DiscardedExternalEvents deliberately stops at the external queue
	// because an unmatched <raise> has both ends inside the document — but
	// the sender of an error event is this engine, so that reasoning does
	// not reach it. The host never wrote the document, cannot see the
	// failure in the configuration, and is the only party able to act on it.
	//
	// The selection runs first and unconditionally: it is what processes
	// every internal event, and folding it into the condition below would
	// skip it for everything that is not an error.
	// An error raised from here on is raised by an error handler, which is
	// the one situation the engine cannot leave to the document: the
	// handler that failed is the same one that will answer the failure.
	// The flag is what Raise reads to tell that apart from a first
	// failure, and it is cleared before anything else can run so a chain
	// cannot be attributed to the wrong event.
	isError := IsErrorEvent(e.policy.GetEventName(eventWithMeta.Event))
	// The chain is not ended by the drain doing something else. An earlier
	// draft reset the depth on every non-error event, which reads as the
	// careful choice and is the opposite: a handler that raises its own
	// event before failing — a document that logs, then fails, which is
	// most of them — leaves the queue alternating tick, error, tick,
	// error…, and each tick put the ceiling back out of reach. The count
	// needs no such guard, because it only ever rises while an error
	// handler is running.
	e.handlingErrorEvent = isError
	// docs/adr/0115, D4: the event taken is a step, with the microstep it
	// selects or none.
	e.traceBeginEvent(external, eventWithMeta)
	outcome := e.takeEvent(eventWithMeta.Event)
	e.traceEnd()
	e.handlingErrorEvent = false
	if outcome == eventTaken {
		// Appendix D: the loop turn that selects nothing takes no
		// microstep, so it spends no budget. Only a turn that answered the
		// event moved the machine, and only those are what a ceiling on
		// microsteps can be counted in.
		e.macrostepMicrostepsTaken++
	}
	if outcome == eventDiscarded && isError {
		e.unhandledErrorEvents++
		e.lastUnhandledError = eventWithMeta.Event
		e.hasUnhandledError = true
		log.Printf("[sce] Engine::takeInternalEvent: error event matched no transition; unhandled")
	}
	e.policy.ClearEventMetadata()
}

// processNextExternalEvent takes exactly one event off the external queue, runs
// the preliminary <finalize> / autoforward step against it, then selects
// transitions. Reports whether an event was processed.
//
// One event, not a drain: Appendix D returns to the top of the outer loop after
// each external event, so a state entered by this event's transition gets its
// invokes started before the next one is dequeued.
//
// Matches Rust Engine::process_next_external_event.
func (e *Engine[S, E]) processNextExternalEvent() bool {
	eventWithMeta, ok := e.externalQueue.Pop()
	if !ok {
		return false
	}
	// §scxml-6.4: a host-run invocation's `done.invoke` counts only when
	// CompleteHostInvoke confirmed the invocation was still running and stamped
	// its token. Without the stamp it may be a cancelled run's late reply,
	// which the processor ignores — so it is refused here, counted, and never
	// reaches transition selection. Reports true because an event was taken.
	if e.isRefusedHostInvokeCompletion(eventWithMeta) {
		e.refusedHostInvokeCompletions++
		return true
	}
	// Taking an event off the external queue is where
	// a macrostep begins, so it is where the previous one's ceiling stops
	// applying. A machine left inside an endless chain gets a full budget
	// for each event it is given, and each refusal is counted separately —
	// which is what tells a host that spins once from one that spins on
	// everything.
	//
	// Here and not at the entry to the loop above, which reads like the more
	// general boundary and is not one: a machine whose chain was refused would
	// spend a whole budget re-walking it before it ever looked at the event the
	// host sent to get it out. The refused events stay queued either way — this
	// is where the budget that drains them comes back.
	e.macrostepTruncated = false
	e.macrostepMicrostepsTaken = 0
	// The door comes first (docs/adr/0086, section 4.2): a delivery whose
	// data does not fit its type is refused whole. The error.execution taken
	// in its place is the engine's own error, so no <finalize> or autoforward
	// runs for it, and it is answered as one off the internal queue is.
	//
	// §scxml-5.10: the door binds `_event` here, before the preliminary step.
	eventWithMeta, verdict := e.liftTypedPayload(eventWithMeta)
	switch verdict {
	case refusedWhole:
		// Nothing is taken in its place, and it is not dropped unseen: it is
		// counted as a discarded external event, the hook every lane shares for
		// an external event that moved nothing (docs/adr/0086, section 4.2).
		e.discardedExternalEvents++
		e.lastDiscardedEvent = eventWithMeta.Event
		e.hasDiscarded = true
		return true
	case inPlace:
		e.takeInternalEvent(eventWithMeta, true)
		return true
	}
	{
		// §scxml-6.5: Execute finalize before parent's own transition matching
		if e.policy.HasFinalize() {
			e.policy.ExecuteFinalizeForChildEvent(&eventWithMeta, e)
		}
		// W3C SCXML Appendix D mainEventLoop: autoforward belongs to the same
		// preliminary step as <finalize> above — both run against the event
		// this drain has just popped off the external queue, and both run
		// before transition selection. §scxml-6.4.2 fixes the position in
		// prose as well: the parent forwards "at the point at which it removes
		// it from the external event queue".
		//
		// Forwarding where the event is enqueued instead is a different
		// algorithm, not an earlier one. RaiseExternalWithMeta runs inside
		// whatever executable content produced the event, so a transition body
		// that queues two events hands the child both of them before the
		// parent has processed either — the child runs a whole event ahead and
		// the two sessions stop agreeing on what has happened.
		// Run-to-completion is a property of this loop's shape, so the forward
		// has to live in the loop.
		//
		// §scxml-6.4 mandates an exact copy, so the source event's metadata
		// rides along with the name. Target is not forwarded: it is a routing
		// decision owned by the originating <send>, and inheriting it would
		// re-route the child's copy.
		if e.policy.HasAutoforward() {
			// §scxml-5.10: under the name the event arrived under, which is the
			// value's own unless a door cut a longer one back to it.
			name := eventWithMeta.Metadata.Name
			if name == "" {
				name = e.policy.GetEventName(eventWithMeta.Event)
			}
			e.policy.ForwardToAutoforwardChildren(name, eventWithMeta.Metadata, e)
		}
		// §scxml-3.1.2: "If no transition matches in any state, the event is
		// discarded." Discarding it is the rule; being unable to say so is not
		// part of the rule. The host that put this event on the queue is the
		// one party that cannot see the outcome -- a discard leaves the
		// configuration exactly as a self transition does -- and it is the
		// party that got the event wrong. Recorded for the external queue
		// only: an internal <raise> that matches nothing is the document's own
		// business, and both ends of it are in the document.
		//
		// docs/adr/0115, D4: the event taken is a step, with the microstep it
		// selects or none.
		e.traceBeginEvent(true, eventWithMeta)
		outcome := e.takeEvent(eventWithMeta.Event)
		e.traceEnd()
		if outcome == eventDiscarded {
			e.discardedExternalEvents++
			e.lastDiscardedEvent = eventWithMeta.Event
			e.hasDiscarded = true
		}
		e.policy.ClearEventMetadata()
	}
	return true
}

// recordTruncatedMacrostep publishes a macrostep this engine stopped short,
// from whichever branch of Appendix D's inner loop ran out of budget.
//
// One function, two callers, for the reason the budget is one number: a host
// reads a macrostep that did not reach a stable configuration, and the branch
// it died in is a detail of the document, not of the contract. Two copies of
// this would be two chances for one of them to stop setting the flag that keeps
// the same chain from being handed a second budget.
func (e *Engine[S, E]) recordTruncatedMacrostep(state S) {
	e.truncatedMacrosteps++
	e.lastTruncatedMacrostepState = state
	e.hasTruncatedMacrostep = true
	e.macrostepTruncated = true
}

// maxMacrostepMicrosteps is how many microsteps one macrostep may take before
// this engine stops taking them — see TruncatedMacrosteps.
//
// The specification defines a macrostep as a chain of microsteps ending in a
// configuration where nothing is enabled by NULL and the internal queue is
// empty, and its Principles and Constraints say in as many words that such a
// chain need not exist: "A microstep always terminates. A macrostep may not. A
// macrostep that does not terminate may be said to consist of an infinitely
// long sequence of microsteps. This is currently allowed."
//
// So the ceiling is not conformance — it is this engine declining a document
// the specification permits, which is exactly why the decline has to be
// visible.
//
// One budget for the whole inner loop, not one per branch. Appendix D's loop
// takes a microstep on an eventless transition or on an internal event, and a
// document alternating the two is one chain, not two: budgeting the branches
// separately leaves that chain unbounded, which is what a per-call counter on
// the eventless branch alone did here until 2026-08-20.
//
// Ten times maxErrorCascadeDepth, and deliberately not equal to it. This is the
// backstop; the cascade ceiling is a diagnostic that names the error a handler
// keeps failing on, and a backstop that fires first makes that diagnostic
// unreachable. Measured 2026-08-20: with both at a hundred, a handler that
// raises one event of its own per link — two microsteps a link, which is what a
// document that logs before it fails looks like — was cut at fifty links by
// this ceiling and ErrorCascadeEvents never moved. The factor of ten is the
// headroom that keeps the specific report reachable for a handler raising up to
// eight events a link; a busier one is cut here instead, which is coarser but
// still reported.
const maxMacrostepMicrosteps = 1000

// ================================================================
// Appendix D over the generated policy
//
// The policy answers what only the document knows: which of a state's
// transitions an event enables, what a transition's content is, what a state's
// onentry and onexit do, what a history recorded. What Appendix D does with
// those answers is microstep.go, written once for every machine; engineHost is
// how this engine hands it the policy.
//
// A machine with a <parallel> used to take a second microstep written into its
// generated code while every other machine took an LCA walk here. Neither was
// the appendix's, and they disagreed about eventless selection (one never
// looked above the atomic state, the other looked at every active state
// without walking), about the order transition content runs in, about which
// states a transition to an ancestor exits, and about how many targets a
// transition has — both kept only the first.
// ================================================================

// selectTransitions is Appendix D's selectTransitions, or its
// selectEventlessTransitions for the null event: the optimal enabled
// transition set, in selection order.
func (e *Engine[S, E]) selectTransitions(event E) []EnabledTransition[S, HistoryID] {
	// §scxml-5.10: the event whose transitions are about to be selected is the
	// _event their guards read — bound before the first guard runs.
	e.policy.BindCurrentEvent(event, e)
	return SelectTransitions[S, HistoryID, E](e.host(), event)
}

// microstep is Appendix D's microstep: exit, run the transitions' content,
// enter.
func (e *Engine[S, E]) microstep(transitions []EnabledTransition[S, HistoryID]) {
	// docs/adr/0089: the selected set, before the first exit, each transition
	// once and in selection order, as the Python engine tells it.
	if e.transitionObserver != nil {
		for _, transition := range transitions {
			e.transitionObserver(TransitionTaken[S]{
				Source: transition.Source,
				Index:  uint32(transition.TransitionIndex),
			})
		}
	}
	// docs/adr/0115, D4: the rows the step being told takes, in selection order.
	e.traceFired(transitions)
	entry := Microstep[S, HistoryID, E](e.host(), transitions)
	targets := make([][]EntryTarget[S, HistoryID], 0, len(transitions))
	for _, transition := range transitions {
		targets = append(targets, transition.Targets)
	}
	e.settleCurrentState(targets, entry.StatesToEnter)
}

// enterStates is Appendix D's enterStates — for the document's initial
// transition, the whole of §scxml-D-interpret's entry into the initial
// configuration.
func (e *Engine[S, E]) enterStates(transitions []EntryTransition[S, HistoryID]) {
	// §scxml-D-interpret: nothing is active yet.
	entry := EnterStates[S, HistoryID, E](e.host(), transitions, nil)
	targets := make([][]EntryTarget[S, HistoryID], 0, len(transitions))
	for _, transition := range transitions {
		targets = append(targets, transition.Targets)
	}
	e.settleCurrentState(targets, entry.StatesToEnter)
}

// takeEvent offers one event to the configuration and takes the microstep it
// selects.
func (e *Engine[S, E]) takeEvent(event E) eventOutcome {
	enabled := e.selectTransitions(event)
	if len(enabled) == 0 {
		return eventDiscarded
	}
	e.microstep(enabled)
	return eventTaken
}

// settleCurrentState points currentState at the atomic state the last
// transition brought the machine into.
//
// Without a <parallel> the configuration is one chain and the entry set ends
// on its atomic state. With one, currentState is the first state the last
// targeted transition names, dereferenced, then down through the configuration
// to an atomic state — the answer every backend gives. A microstep of
// targetless transitions entered nothing and moves nothing.
//
// targets are the target lists as written, in selection order — the
// microstep's enabled set, or the initial transition.
func (e *Engine[S, E]) settleCurrentState(targets [][]EntryTarget[S, HistoryID], entered []S) {
	if len(entered) == 0 {
		return
	}
	if !e.policy.HasParallelStates() {
		e.currentState = entered[len(entered)-1]
		return
	}
	for i := len(targets) - 1; i >= 0; i-- {
		effective := EffectiveTargetStates[S, HistoryID](PolicyDocument[S, E]{Policy: e.policy}, targets[i])
		if len(effective) > 0 {
			e.currentState = effective[0]
			e.resolveCurrentStateToLeaf()
			return
		}
	}
}

// resolveCurrentStateToLeaf settles currentState on an atomic state.
//
// A transition may target a compound state, or a <parallel>, and
// GetCurrentState must still name the atomic state the machine is IN rather
// than one it is within.
//
// The descent reads the CONFIGURATION rather than recomputing initial or
// history children: the configuration is what the microstep actually entered,
// so a descent through it cannot disagree with what happened. Under a
// <parallel> it takes the first region in document order, so the answer does
// not depend on the order states happened to become active.
func (e *Engine[S, E]) resolveCurrentStateToLeaf() {
	active := e.GetActiveStates()
	// A region holds one atomic state, so this descends once per level; the
	// bound is the parent walk's own, so a parent chain that loops is reported
	// rather than walked forever.
	for depth := 0; depth < MaxHierarchyDepth; depth++ {
		if !e.policy.IsCompoundState(e.currentState) && !e.policy.IsParallelState(e.currentState) {
			return
		}
		// A compound state with no active child is not a configuration this
		// can repair, so it is left as it is rather than guessed at.
		descended := false
		for _, child := range e.policy.GetChildStates(e.currentState) {
			if containsState(active, child) {
				e.currentState = child
				descended = true
				break
			}
		}
		if !descended {
			return
		}
	}
	log.Printf("[sce] Engine::resolveCurrentStateToLeaf: exceeded %d descents from a compound state — "+
		"the parent chain does not terminate", MaxHierarchyDepth)
}

// host is this engine as microstep.go reads it.
func (e *Engine[S, E]) host() engineHost[S, E] {
	return engineHost[S, E]{PolicyDocument: PolicyDocument[S, E]{Policy: e.policy}, engine: e}
}

// engineHost is this engine as microstep.go reads it — that file's Document
// and Run interfaces state what each member answers.
//
// The document is the policy's static tables; the history values and the
// configuration are run-time state, which is why this holds the engine.
type engineHost[S comparable, E comparable] struct {
	PolicyDocument[S, E]
	engine *Engine[S, E]
}

// Configuration implements Run. A copy, because the procedures hold it across
// the exits and entries that change the policy's own set.
func (h engineHost[S, E]) Configuration() []S {
	return append([]S(nil), h.engine.GetActiveStates()...)
}

// FirstEnabledTransition implements Run.
func (h engineHost[S, E]) FirstEnabledTransition(state S, event E) (EnabledTransition[S, HistoryID], bool) {
	return h.engine.policy.FirstEnabledTransition(state, event, h.engine)
}

// ExitState implements Run.
func (h engineHost[S, E]) ExitState(state S, configurationBeforeExit []S) {
	// docs/adr/0115, D4: the step being told exits it, in this order.
	h.engine.traceExited(state)
	h.engine.policy.ExecuteExitActions(state, h.engine, configurationBeforeExit)
}

// TakeTransition implements Run: the policy takes the transition where it is a
// TransitionTaker, and a policy that is none takes nothing.
func (h engineHost[S, E]) TakeTransition(transition EnabledTransition[S, HistoryID]) {
	if taker, ok := any(h.engine.policy).(TransitionTaker[S, E]); ok {
		taker.TakeTransition(transition.Source, transition.TransitionIndex, h.engine)
	}
}

// ExecuteTransitionContent implements Run.
func (h engineHost[S, E]) ExecuteTransitionContent(transition EnabledTransition[S, HistoryID]) {
	h.engine.policy.ExecuteTransitionContent(transition.Source, transition.TransitionIndex, h.engine)
}

// EnterState implements Run.
func (h engineHost[S, E]) EnterState(state S, isDefaultEntry bool) {
	// docs/adr/0115, D4: the step being told enters it, in this order.
	h.engine.traceEntered(state)
	h.engine.policy.ExecuteEntryActions(state, h.engine, isDefaultEntry)
	// §scxml-D-enterStates: a top-level <final> ends the run, and entering one
	// is where the run's terminal state is recorded.
	h.engine.recordTerminalState(state)
}

// ExecuteHistoryDefaultContent implements Run.
func (h engineHost[S, E]) ExecuteHistoryDefaultContent(history HistoryID) {
	h.engine.policy.ExecuteHistoryDefaultContent(history, h.engine)
}
