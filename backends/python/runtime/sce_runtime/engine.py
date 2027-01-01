# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""SCXML execution engine for AOT-generated Python state machines.

The engine is Appendix D's interpreter. Its main event loop
(`_run_main_event_loop`) completes each macrostep on eventless transitions and
internal events, starts the invocations the macrostep's entries deferred, and
only then takes one external event. Each microstep — selection, conflict
removal, the exit set, the transitions' content, the entry set with its
`<history>` and `<initial>` defaults — is `microstep.py`, the runtime's one
transcription of the appendix's procedures, driven through `_MicrostepHost`.
What a state or a transition DOES is the generated policy's
(`policy.StatePolicy`).

Around that core:

- W3C SCXML 5.3: early binding initialises every `<datamodel>` before the
  first entry; `binding="late"` initialises a state's on its first entry.
- W3C SCXML 6.2: `<send>` (immediate and delayed) and `<cancel>` ride a pull
  scheduler with cancel-by-sendid. Virtual time advances through
  `Engine.advance_time_us(us)` (or `advance_time(ms)`); a caller that wants wall-clock behaviour drives it
  from its own dispatch loop.
- W3C SCXML 6.4: `<invoke>` children are started after the macrostep that
  entered their state, driven by the same virtual clock, and cancelled when
  that state is exited.
- The ceilings on an endless macrostep and on an error chain, and the counts
  that report every event this engine had to drop — see the constants below.
"""

from __future__ import annotations

import dataclasses
from collections import deque
from typing import (
    Any,
    Callable,
    Dict,
    Generic,
    List,
    Optional,
    Sequence,
    Set,
    Tuple,
    TypeVar,
)

from .configuration import (
    ConfigurationRejection,
    ConfigurationVerdict,
    validate_configuration,
)
from .event import EventMetadata, EventWithMetadata, is_error_event, platform_error
from .generated.error_reason import ErrorReason
from .event_origin import EventOrigin
from .host_processor import (
    HOST_INVOKE_DEADLINE_PARAM,
    MESH_PROCESSOR_TYPE,
    MESH_RPC_INVOKE_TYPE,
    HostInvokeCancel,
    HostInvokeDeadline,
    HostInvokeEnding,
    HostInvokeEvent,
    HostInvokeHandler,
    HostInvokeRequest,
    HostSendHandler,
    HostSendRequest,
    HostSendResponse,
    TreeInvokers,
    is_host_invoke_completion,
    is_reserved_type,
    parse_host_invoke_deadline_ms,
    refuse_reserved_type,
)
from .child_mesh import (
    MESH_ORIGIN_SCHEME,
    ChildMeshRouter,
    ChildMeshRouters,
    MeshCall,
    MeshRaise,
)
from .http import HttpSendFailure, HttpSendRequest, HttpSendResponse
from .inbox import (
    EngineInbox,
    EngineInboxState,
    InboxExternalEvent,
    InboxExternalEventByName,
    InboxHostInvokeEnding,
    InboxInput,
    InboxMeshDelivery,
    InboxPort,
    TreeInboxes,
)
from . import io_processors
from . import send as send_module
from .invoke import (
    ERROR_INVOKE_PREFIX,
    Invoke,
    PendingInvoke,
    create_done_invoke_event_name,
)
from .microstep import (
    EnabledTransition,
    EntryTarget,
    EntryTransition,
    StateTarget,
    enter_states,
    is_in_final_state,
    microstep,
    recorded_history,
    select_transitions,
)
from .payload_reading import PayloadReading
from .root_start import RootStartRefusal
from .policy import StatePolicy
from .saved_state import StateRefusal
from .scheduler import ScheduledRoute, Scheduler
from .script_session import ScriptSessionFailure, ScriptSessionUnavailable
from .session_id import draw as _draw_session_id
from .session_id import draw_incarnation as _draw_incarnation
from .trace_port import Recorder, StepKind, TracePort, said_data

S = TypeVar("S")
E = TypeVar("E")

# §scxml-C-1 / C.2 — canonical Event I/O Processor URIs surfaced on
# `_event.origintype` for events delivered via the corresponding processor.
# Re-exported from `io_processors`, which needs the same two spellings for the
# `_ioprocessors` entry names; two copies of a URI is one rename away from two
# different URIs.
SCXML_EVENT_PROCESSOR_URI = io_processors.SCXML_EVENT_PROCESSOR_URI
BASIC_HTTP_EVENT_PROCESSOR_URI = io_processors.BASIC_HTTP_EVENT_PROCESSOR_URI

# How many links an `error.*` chain may have before the engine stops feeding
# it — see `Engine.error_cascade_events`.
#
# §scxml-3.12.2 says what to do with an error event nothing matches. It does
# not say what to do when something *does* match it and that handler fails too:
# the failure raises the same error, the same transition answers it, and the
# machine has no way out. Nothing in the specification bounds that, so the
# number is this engine's to choose, and it is the same hundred the Rust, Go
# and C++ engines use for the sibling case of a macrostep that cannot finish.
#
# This engine is where the cost was measured, on 2026-08-19: a two-line
# document turned 37,000 links a second, `initialize()` never returned, the
# configuration never moved and `is_running()` stayed true.
MAX_ERROR_CASCADE_DEPTH = 100

# How many microsteps one macrostep may take before this engine stops taking
# them — see `Engine.truncated_macrosteps`.
#
# The specification defines a macrostep as a chain of microsteps ending in a
# configuration where nothing is enabled by NULL and the internal queue is
# empty, and its Principles and Constraints say in as many words that such a
# chain need not exist: "A microstep always terminates. A macrostep may not. A
# macrostep that does not terminate may be said to consist of an infinitely
# long sequence of microsteps. This is currently allowed."
#
# So the ceiling is not conformance — it is this engine declining a document
# the specification permits, which is exactly why the decline has to be
# visible. Until 2026-08-20 this engine was the only one of the seven that had
# no ceiling on the eventless branch at all: measured that day, `initialize()`
# on a two-state cyclic document did not return, which is the conformant
# reading and also the one no host can act on.
#
# One budget for the whole inner loop, not one per branch. Appendix D's loop
# takes a microstep on an eventless transition *or* on an internal event, and
# a document alternating the two is one chain, not two: budgeting the branches
# separately leaves that chain unbounded, which is what a per-call counter on
# the eventless branch alone did in all seven engines until 2026-08-20 — the
# `<raise>` half of the same document did not return either.
#
# Ten times `MAX_ERROR_CASCADE_DEPTH`, and deliberately not equal to it. This is
# the backstop; the cascade ceiling is a diagnostic that names the error a
# handler keeps failing on, and a backstop that fires first makes that
# diagnostic unreachable. Measured 2026-08-20: with both at a hundred, a handler
# that raises one event of its own per link — two microsteps a link, which is
# what a document that logs before it fails looks like — was cut at fifty links
# by this ceiling and `error_cascade_events` never moved. The factor of ten is
# the headroom that keeps the specific report reachable for a handler raising up
# to eight events a link; a busier one is cut here instead, which is coarser but
# still reported.
MAX_MACROSTEP_MICROSTEPS = 1000

# How many external events one INVOCATION of the main event loop may take off
# the queue before this engine hands control back — see
# `Engine.truncated_event_chains` and ARCHITECTURE.md "External-Event Budget".
#
# The unit is the invocation, not the host call, and the two differ: `send_event`
# and `initialize` run the loop once, while `advance_time` runs it once per due
# scheduled entry and once more at the end, each with a budget of its own. That
# is deliberate. What is unbounded is a drain that refills itself; a clock the
# host moved is bounded by how far it moved, and a legitimate time-driven
# workload (a heartbeat every millisecond across a long jump) must not be
# refused for taking many entries. A scheduler that could deliver a due-now entry
# again while the same call is still popping would need a bound of its own, and
# this one cannot: a zero delay goes straight to the external queue here, and a
# positive one is dated after the instant being processed.
#
# `send_event`, `advance_time` and `initialize` each run the main event loop
# until the external queue is empty. A machine whose handler sends itself an
# external event (`<send event="again"/>` with no target, answered by a
# transition that sends it again) never empties it: every macrostep ends, so
# `MAX_MACROSTEP_MICROSTEPS` never fires, and the call does not return. The
# specification bounds neither (§scxml-3.13 allows a macrostep that does not
# end, and says nothing of a chain of macrosteps), so, as with the microstep
# ceiling, the number is this engine's to choose, and the decline has to be
# visible.
#
# Measured 2026-10-02 through the authoring driver, whose only bound on such a
# design was its processor-time limit: the run was stopped after 25.5 s and
# judged `environment`, "another machine may differ" -- a design that does this
# does it on every host, in as long as the host will wait.
#
# Host-settable (`Engine.set_max_external_events_per_call`), not only a
# constant: a host that hands a machine a backlog it means the machine to work
# through in one call knows it, and this engine does not.
#
# The default is chosen against what a call that ENDS takes, measured on
# 2026-10-02 by counting external events per main-event-loop call over every
# design the authoring suite plays (912 tests, the retry, door, connection and
# vending machines among them): the longest call took 6, and 6 was a test built to
# be long. The W3C corpus was not measured -- its Python tests are generated by the
# hosted lane -- so a default of 10,000, three orders of magnitude above what was
# measured, is a margin and not a proof, and a W3C test that needed more would fail
# there, which is the guard. Lower is faster to refuse a runaway design (10,000
# events took about 3 s here); higher is slower to refuse one and gentler on a
# legitimate backlog.
MAX_EXTERNAL_EVENTS_PER_CALL = 10_000


@dataclasses.dataclass
class _StartedHostInvoke:
    """A host-run invocation started and neither completed nor cancelled: its
    token, and the request the host was handed, which a save writes."""

    token: int
    request: HostInvokeRequest


# What a restored host-run invocation has left of its deadline.
RESTORED_NO_DEADLINE = "none"
RESTORED_DEADLINE_AT = "at"
RESTORED_DEADLINE_PASSED = "passed"


@dataclasses.dataclass
class _RestoredHostInvoke:
    """A host-run invocation a saved state listed, waiting for the first
    macrostep the host drives to start it again. `request` is what the saved
    machine started it with, marked `restarted`; `deadline` says what it has left
    of its deadline and `at_us` is the moment of this engine's clock a deadline in
    `RESTORED_DEADLINE_AT` comes due, worked out from the wall-clock moment the saved
    state holds."""

    request: HostInvokeRequest
    deadline: str = RESTORED_NO_DEADLINE
    at_us: int = 0


class Engine(Generic[S, E]):
    """Generic SCXML engine bound to a concrete StatePolicy.

    Threading: the rule is ARCHITECTURE.md "Engine Threading" (docs/adr/0084).
    This engine runs no loop of its own; its owner is the thread that drives
    it, and the children it starts are driven by that same thread. Its
    owner-thread operations are the calls that drive it (`initialize`,
    `initialize_as_root`, `enter_at`, `send_event`, `advance_time`, `stop`),
    raising an external event (`send_event`, `send_external`,
    `send_external_by_name`), ending or cancelling a host-run invocation
    (`complete_host_invoke`, `fail_host_invoke`, `complete_host_invoke_in`,
    `fail_host_invoke_in`, `end_host_invoke_in`, `cancel_host_invoke`) and
    applying a Mesh delivery (`apply_mesh_calls`, `apply_mesh_call`). Another
    thread uses `inbox` instead, the one thread-safe handle; an input for a
    child session names it, and the post puts it in that session's own inbox.
    The caller's thread is not checked.
    """

    def __init__(
        self,
        policy: StatePolicy[S, E],
        script_engine: "IScriptEngine",
        session_id: Optional[str] = None,
        incarnation: Optional[bytes] = None,
    ) -> None:
        self._policy = policy
        # §scxml-5.10 — each engine owns one script-engine session.
        # The id is allocated up front so the policy can reference it
        # immediately (helpers like `_assign` / `_guard` thread it back
        # into the IScriptEngine without an Optional check). The
        # session itself is not made here: every start makes it, the one
        # place a session is made (`_establish_script_session`,
        # docs/adr/0096), so a session that cannot be established refuses
        # the start instead of failing the construction, and a child's
        # session is made by the child's start rather than on its parent's
        # stack.
        # A child is given its id by the parent that starts it,
        # `<parent>.<invokeid>`, so it comes from the tree alone and is the
        # text every backend writes (docs/adr/0045); a machine a host starts
        # draws one of its own, a UUID version 4 in the one spelling every
        # backend draws (docs/adr/0045, "Questions the owner answered" 2), unless
        # the host gives it.
        self._session_id: str = session_id if session_id is not None else _draw_session_id()
        # docs/adr/0150, D6: the incarnation of this session's root, drawn with
        # the id from the same source unless the host gives it, which a host keys
        # an invocation by. A child holds its parent's, handed to it with the
        # tree (`share_tree_with`), and a restore binds the saved one, `None` for
        # a tree saved before format 5, which held none (`enter_session`).
        self._incarnation: Optional[bytes] = incarnation if incarnation is not None else _draw_incarnation()
        # The id of the session that invoked this one, told by that parent when
        # it starts or resumes this one (`share_tree_with`); `None` for a machine
        # a host started. The location the parent publishes is a target, so a
        # reply to the origin of an event the parent sent reaches it as
        # `#_parent` does (docs/adr/0090; `send_to_target`).
        self._parent_session_id: Optional[str] = None
        # Path B+ RFC Q1=(d) Python=duck-typed ref; Q5=(a) instance member;
        # Q2=(a) mandatory-when-needed: every Engine now ships with its own
        # engine instance, mirroring Kotlin's constructor-injected pattern.
        self._script_engine = script_engine
        # Whether this machine's script session is established: set by
        # `_establish_script_session` once every step succeeded, cleared when
        # the session is released. What runs after the start reads the session
        # and never makes one; content that reaches a session that is not
        # there raises the engine's `SessionNotFoundError`, a defect rather
        # than an error of the document.
        self._script_session_established: bool = False
        # §scxml-C-2-3: inbound BasicHTTP endpoint serving this machine,
        # declared by the deployment before `initialize()`. The address
        # belongs to whoever runs the listener, so the engine takes it from
        # here rather than guessing one. Empty means no such endpoint is
        # deployed, and no BasicHTTP entry is published in `_ioprocessors`.
        self.basic_http_access_uri: str = ""
        # §scxml-5.10 — `_event.invokeid` of the event being processed, kept
        # where the generated send site can read it without a datamodel: a
        # host-served `<send>` carries it back out (SCE_MESH.md §mesh-10.7).
        # Set with `_event`, by `_bind_current_event`, and never otherwise.
        self.current_event_invoke_id: str = ""
        # Back-ref so the policy's helpers (which run as instance
        # methods on the generated module) can find the engine's
        # session without an extra parameter on every call site.
        # The `set_current_event` hook reads `_engine_ref` to reach
        # the script engine since its protocol signature predates
        # the IScriptEngine migration; the back-ref creates a
        # legitimate cycle that Python's GC collects on engine
        # destruction.
        policy._session_id = self._session_id
        policy._engine_ref = self
        # §scxml-D-GlobalVariables: `configuration`, every active state — the
        # atomic ones and every ancestor of theirs — in the order the microstep
        # entered them. A `<state>` or `<parallel>` is in it from the moment
        # §scxml-D-enterStates adds it, before its `<onentry>` runs, so `In()`
        # answers for it there (§scxml-5.9.2, test411).
        self._configuration: List[S] = []
        # Appendix D's procedures read and drive the engine through this
        # adapter (`microstep.Document` / `microstep.Run`), so the engine's
        # public surface does not carry the procedures' vocabulary.
        self._host: _MicrostepHost[S, E] = _MicrostepHost(self)
        # A read-only tap on the run (`set_observer`); None unless a caller asked.
        self._observer: Optional[Callable[[str, Dict[str, Any]], None]] = None
        # docs/adr/0115, D4 and D8: the trace port a test set
        # (`set_trace_port`), told each step of Appendix D the run takes; None
        # unless one was set, and then no step is opened and nothing is kept.
        self._trace: Optional[Recorder] = None
        self._internal_queue: "deque[EventWithMetadata[E]]" = deque()
        self._external_queue: "deque[EventWithMetadata[E]]" = deque()
        # docs/adr/0084 — what other threads post, held until the owner's next
        # macrostep boundary, or until the owner puts an event of its own on the
        # external queue (`_drain_inbox`, `_enqueue_external`). Open from
        # construction, so what is posted before the first run is applied at
        # that run's first boundary; closed with a run that ended or was stopped.
        # It belongs to a tree of its own until a parent hands this session its
        # tree (`share_tree_with`), and is entered in that tree's directory
        # while it takes posts (docs/adr/0084, D2 as amended at step 10).
        self._inbox_state: EngineInboxState[E] = EngineInboxState(TreeInboxes())
        self._inbox_state.tree().enter(self._session_id, self._inbox_state)
        self._inbox: EngineInbox[E] = EngineInbox(self._inbox_state)
        # Set while `_drain_inbox` applies what it took, so the external events
        # those inputs queue do not drain the inbox again (`_drain_inbox`).
        self._draining_inbox: bool = False
        # docs/adr/0147, D3: the inbox port a test set (`set_inbox_port`), told
        # each event the owner puts on the external queue and the close of the
        # inbox; None unless one was set.
        self._inbox_port: Optional[InboxPort] = None
        self._is_running: bool = False
        # §scxml-D-enterStates — the top-level `<final>` the run ended in, set
        # on entering it. See `terminal_state`.
        self._terminal_state: Optional[S] = None
        # §scxml-3.1.2 — events taken off the external queue that no
        # transition matched, and the most recent of them. See
        # `discarded_external_events`.
        self._discarded_external_events: int = 0
        self._last_discarded_event: Optional[E] = None
        # §scxml-3.13 — external events this machine never dequeued because it
        # had already stopped, and the most recent of them. See
        # `unseen_external_events`.
        self._unseen_external_events: int = 0
        self._last_unseen_event: Optional[E] = None
        # §scxml-B-2-8-1 — deliveries whose payload announced structure and
        # that the datamodel could not read as one, and the most recent of
        # them. See `undecodable_payloads`.
        self._undecodable_payloads: int = 0
        self._last_undecodable_payload: Optional[E] = None
        # §scxml-3.12.2 — `error.*` events this engine raised that no
        # transition matched, and the most recent of them. See
        # `unhandled_error_events`.
        self._unhandled_error_events: int = 0
        self._last_unhandled_error: Optional[E] = None
        # The open questions the route of the `<send>` that raised
        # `_last_unhandled_error` rested on, and the questions held for the
        # `error.*` events still queued. See `raise_internal`.
        self._last_unhandled_error_rests_on: Tuple[str, ...] = ()
        self._queued_route_failures: Dict[str, Tuple[str, ...]] = {}
        # §scxml-3.12.2 — the drain is executing a transition an `error.*`
        # event selected, which is the state in which a newly raised error
        # is a link in a chain rather than a first failure. See
        # `error_cascade_events`.
        self._handling_error_event: bool = False
        self._error_cascade_depth: int = 0
        self._error_cascade_events: int = 0
        self._last_error_cascade_event: Optional[E] = None
        # Macrosteps stopped at `MAX_MACROSTEP_MICROSTEPS` with the chain still
        # going, and the state the drain was in when that last happened. See
        # `truncated_macrosteps`.
        self._truncated_macrosteps: int = 0
        self._last_truncated_macrostep_state: Optional[S] = None
        # Host calls handed back with external events still queued, the head of
        # the queue when that last happened, and the budget of one call. See
        # `truncated_event_chains`.
        self._truncated_event_chains: int = 0
        self._last_truncated_event: Optional[E] = None
        self._max_external_events_per_call: int = MAX_EXTERNAL_EVENTS_PER_CALL
        # Microsteps taken by the macrostep now in progress, against
        # `MAX_MACROSTEP_MICROSTEPS`. An attribute rather than a local, for the
        # reason Appendix D's loop is one loop: the eventless branch and the
        # internal-event branch take turns inside a single macrostep, so a
        # counter that lives in either one alone is reset by the other and
        # bounds nothing.
        self._macrostep_microsteps_taken: int = 0
        # See set_max_microsteps_per_macrostep.
        self._max_microsteps_per_macrostep: int = MAX_MACROSTEP_MICROSTEPS
        # Whether the macrostep now in progress has already been stopped that
        # way. The drain is reached more than once per macrostep, so without
        # this the ceiling is not a ceiling: each caller would get a fresh
        # budget and each refusal would be counted separately. Cleared where
        # the algorithm starts a macrostep, which is the external dequeue, and
        # where a run starts (`initialize`).
        self._macrostep_truncated: bool = False
        # §scxml-D-GlobalVariables: `historyValue` — what each `<history>`
        # recorded when its parent was last exited, keyed by the history's
        # string id (a history is not a state and has no State member).
        # Absent until the parent's first exit, which is when the entry
        # procedures fall back to the history's default transition.
        self._history: Dict[str, List[S]] = {}
        # §scxml-6.2 — delayed-event scheduler + virtual clock.
        # Callers advance time via `advance_time_us(us)` or
        # `advance_time(ms)`; the scheduler is pull-based, so the clock is
        # pulled on the owner thread and needs no inbox (ARCHITECTURE.md
        # "Engine Threading"). The clock counts microseconds, the unit a delay
        # is read to, so a deadline is the delay itself added to it.
        self._scheduler: Scheduler[E] = Scheduler()
        self._now_us: int = 0
        # docs/adr/0172: whether a turn is open — a call of the
        # host into the machine (its start, an event it hands it, a move of the
        # clock) — so the policy's sample of it is taken once, by the call that
        # opened it (`_begin_turn`), and not again by one nested inside it.
        self._in_turn: bool = False
        # Auto-generated sendid counter for `<send>` actions without an
        # explicit `id` attribute (§scxml-6.2 — implementations may
        # generate any unique id; we use a deterministic counter so
        # traces remain reproducible).
        self._auto_send_seq: int = 0
        # §scxml-5.3 — states whose local `<datamodel>` has already
        # been initialised. Only consulted under `binding="late"`; under
        # the default early binding the policy initialises every state's
        # data up front and this set stays empty.
        self._initialized_states_data: Set[S] = set()
        # §scxml-6.4 — pending `<invoke>` queue: filled at onentry by
        # `_policy.defer_invokes_on_entry`, drained after the current
        # macrostep settles by `_start_pending_invokes`. Defer-execute
        # is the spec-mandated ordering (entry actions of a compound
        # observe a stable configuration BEFORE any child runs).
        self._pending_invokes: List[PendingInvoke] = []
        # §scxml-6.4 — active invoke instances keyed on `invoke_id`.
        # Populated by `_policy.execute_pending_invokes`; the engine
        # drives lifecycle (tick + drain + cancel) but never instantiates
        # the concrete `Invoke` itself.
        self._active_invokes: Dict[str, Invoke[E]] = {}
        # §scxml-6.4 — per-invoke "done.invoke.<id> already raised"
        # flag. Persistent across `_drive_active_children` calls so the
        # event is raised exactly once even when the child becomes done
        # synchronously during a `forward_event` (parent send to
        # `target="#_<id>"`): the flag is also set by the init-time
        # emission path in `execute_pending_invokes`, and cleared when
        # the invoke is canceled or the engine stops. Mirrors the Rust
        # codegen's `pending_done_invoke_<id>` per-field bool in
        # `tools/codegen/templates/rust/invoke_methods.rs.jinja2`.
        self._done_invoke_emitted: Dict[str, bool] = {}
        # §scxml-C-2 — BasicHTTP Event I/O Processor dispatcher. The
        # engine never links against an HTTP library; callers register a
        # callback via `set_http_send_callback` that receives an
        # `HttpSendRequest` and returns an optional `HttpSendResponse`, or
        # raises `HttpSendFailure`. Used by `perform_http_send`; with `None`
        # no HTTP send can be dispatched, and each is reported as
        # error.communication (matches Rust's "no callback configured" path).
        self._http_send_callback: Optional[
            Callable[[HttpSendRequest], Optional[HttpSendResponse]]
        ] = None
        # §scxml-6.2.5 — what serves each Event I/O Processor type the host
        # declared to this build. Keyed by the `type` string, which is what
        # a `<send>` names; see `host_processor.py`.
        self._host_processors: Dict[str, HostSendHandler] = {}
        # §scxml-6.4.1 — what RUNS each `<invoke type>` the host declared. A
        # second map rather than a second use of the one above, because
        # delivering an event is not the same capability as running a
        # process with a lifecycle; see `host_processor.py`'s invoker half.
        self._host_invokers: Dict[str, HostInvokeHandler] = {}
        # docs/adr/0045 — the invokers a host registered, shared by every session
        # of this machine's tree: made when this machine registers the first, and
        # handed to each child as it is started or resumed (`share_tree_with`).
        # `_host_invokers` above keeps only what is this session's alone, the
        # invoker of a type SCE serves on a session's behalf.
        self._tree_invokers: Optional[TreeInvokers] = None
        # SCE_MESH.md, Child Sessions in Mesh — the factory of the routers of
        # this machine's children (registered by the host, or on a child by the
        # router its parent gave it), and the router this machine was given as
        # a child session.
        self._child_mesh_routers: Optional[ChildMeshRouters] = None
        self._installed_mesh: Optional[ChildMeshRouter] = None
        # docs/adr/0045 — the children a restore resumed, whose routers are asked
        # of the factory once the host has registered it (`owe_child_mesh`).
        self._owed_child_meshes: List[Tuple["Engine[Any, Any]", str, str]] = []
        # §scxml-6.4 — every host-run invocation started and neither
        # completed nor cancelled, with its start's token and the request the host
        # was handed (what a save writes), so the emitted exit chain can be an
        # unconditional call and a completion can be judged against the run it
        # names. One entry per key: an `<invoke>` belongs to one state and a state
        # is in the configuration at most once, so the same id is never running
        # twice; a restart replaces the entry, and its new token is what makes the
        # first run's reply stale.
        self._started_host_invokes: Dict[Tuple[str, str], _StartedHostInvoke] = {}
        # The token the next host-run start receives.
        self._next_host_invoke_token: int = 0
        # docs/adr/0107, D4 — how many times each host-run `<invoke>` has started
        # in this session, by its id: what numbers a start
        # (`HostInvokeRequest.start`). A save writes it and a restore carries it on.
        self._host_invoke_starts: Dict[str, int] = {}
        # docs/adr/0045 — the host-run invocations a restore re-armed, which start
        # at the top of the first macrostep the host drives
        # (`_start_restored_host_invokes`), and until then are neither running nor
        # gone.
        self._restored_host_invokes: List[_RestoredHostInvoke] = []
        # See `refused_host_invoke_completions`.
        self._refused_host_invoke_completions: int = 0
        # §scxml-5.5 + 6.3.1 — donedata stashed when a top-level
        # `<final>` is entered. The invoking parent's `ScxmlInvoke`
        # reads this via `getattr(child, "done_data", None)` so it can
        # lift the value onto `done.invoke.<id>._event.data`. None when
        # the document never set donedata or the final wasn't reached.
        self.done_data: Any = None

    # ── Lifecycle ──────────────────────────────────────────────────

    def root_start_refusal(self) -> Optional[RootStartRefusal]:
        """Whether a host running this machine as a ROOT — started by the
        host, not by an `<invoke>` — should refuse to start it, and why;
        None when it need not.

        W3C SCXML 6.2.4: `#_parent` names the session that invoked this one,
        and a root has none. `initialize` still runs such a machine — each
        such send then raises error.communication, which is the default.
        This answers for a host that would rather not start it at all."""
        return RootStartRefusal.NEEDS_PARENT if self._policy.needs_parent() else None

    def initialize_as_root(self) -> Optional[RootStartRefusal]:
        """`initialize`, for a host that refuses to start a machine needing a
        parent as a root (`root_start_refusal`).

        It refuses for either of two reasons, and answers the refusal rather
        than raising it: `RootStartRefusal.NEEDS_PARENT` before anything is
        established, and `RootStartRefusal.ScriptSession` for a machine whose
        script session cannot be established (docs/adr/0096). A refusal starts
        nothing: no state is entered and no executable content runs."""
        refusal = self.root_start_refusal()
        if refusal is not None:
            return refusal
        try:
            self.initialize()
        except ScriptSessionUnavailable as refused:
            return RootStartRefusal.ScriptSession(refused.failure)
        return None

    def initialize(self) -> None:
        """Enter the initial configuration and drive the macrostep loop until stable.

        The machine's script session is established first, and a machine whose
        session cannot be established is not started (docs/adr/0096): no state
        is entered, no executable content runs, no event is taken, the inbox is
        not opened and the run is not marked running. Every Python machine is
        built over a script engine, so any start may be refused this way.

        Raises `ScriptSessionUnavailable`, naming the step that failed, when the
        script session cannot be established."""
        if self._is_running:
            return
        # §scxml-C-1-1 / §scxml-C-2-3 — bind `_sessionid` / `_name` /
        # `_ioprocessors` into the script-engine session before any datamodel
        # `<data>` is registered: the last of the three steps that establish
        # the session, before anything of the run begins, so a session that
        # cannot be established refuses the start here. The entries come from
        # the same helper every other backend uses, so a machine reads the same
        # entry names and the same addresses whichever one runs it. The
        # BasicHTTP entry appears only once `basic_http_access_uri` names a
        # deployed endpoint — advertising the processor because the document
        # happens to `<send>` through it would publish an address nothing
        # answers on.
        failure = self._establish_script_session()
        if failure is not None:
            raise ScriptSessionUnavailable(failure)
        # docs/adr/0132: a run starts with nothing waiting. What an ended run
        # left in the delayed-send queue is that run's own, which a new run is
        # not delivered, and the events its internal queue still held are that
        # run's own for the same reason: a run that ended in a top-level
        # `<final>` with events raised, or was stopped with its `<onexit>`
        # raising or in a macrostep its budget cut short, leaves them there, and
        # a new run is delivered none. The macrostep the start begins has its
        # whole budget, nothing of it stopped, and no error chain under way. The
        # counts of macrosteps stopped at the budget and of the errors refused
        # are the engine's over its life and are kept. Emptied before the
        # datamodel is, as Appendix D's interpret makes the queues before it
        # initialises the datamodel: the `error.execution` a failing `<data>`
        # raises below is the new run's own, which it takes.
        self._scheduler = Scheduler()
        self._internal_queue.clear()
        self._queued_route_failures.clear()
        self._macrostep_microsteps_taken = 0
        self._macrostep_truncated = False
        self._error_cascade_depth = 0
        # Nor does where an ended run ended answer for this one: a run that
        # ended in a top-level `<final>` left it, and the loop below would take
        # this run as ended too. Nor which states' `<data>` it bound under late binding: each is
        # bound again on its first entry in this run.
        self._terminal_state = None
        self._initialized_states_data.clear()
        self._is_running = True
        # docs/adr/0084: a run that follows one that ended or was stopped takes
        # posts again; what was posted before the first run is still held.
        self._open_inbox()
        # §scxml-5.9.2 — register the `In(state)` predicate against
        # this engine's active configuration. The Lua engine surfaces
        # `In` as a global function in the session scope.
        self._script_engine.set_state_query_callback(
            self._session_id,
            lambda state_id: self._policy.is_state_active(state_id, self),
        )
        # §scxml-5.3 early binding: datamodel initialisation runs before
        # any onentry action fires: the top-level `<data>`, each one a parent
        # handed a value for declared with that value in place of its own
        # (`StatePolicy.hand_values`), the early-bound state `<data>`, then
        # the top-level `<script>`, in the session established above.
        #
        # docs/adr/0172, D2 and D3: the start is one turn, from the datamodel's
        # initialisation to the end of the macrostep it begins, and every guard
        # and expression it runs reads the one sample it opened with.
        opened = self._begin_turn()
        try:
            self._policy.initialize_datamodel(self)
            # §scxml-D-interpret: enter the document's initial transition, whose
            # source is the `<scxml>` element, through the entry procedure every
            # microstep uses. A target deep inside a compound enters the compounds
            # between WITHOUT their defaults (test388), and the other regions of a
            # `<parallel>` on the way get theirs (test413) — both are what
            # computeEntrySet does with a target list, not cases of their own.
            #
            # docs/adr/0115, D4: the entry into the initial configuration is the
            # run's first step.
            trace = self._trace
            if trace is not None:
                trace.begin(StepKind.START)
            enter_states(
                self._host,
                [EntryTransition(None, tuple(self._policy.get_document_initial_targets()))],
            )
            if trace is not None:
                self._trace_end(trace)
            # §scxml-D-mainEventLoop — hand over to the outer loop. The macrostep
            # completes on eventless transitions and internal events, then any
            # `<invoke>` deferred during onentry runs, and only then is anything
            # taken off the external queue — so an autoforward child is live for
            # every event `<onentry>` queued on the way in. Also when the entry
            # walk already ended the run: the loop stops at once, and stopping is
            # where it runs §scxml-D-exitInterpreter (test236: a child that
            # starts in its final still runs that final's `<onexit>` before the
            # parent is told it is done).
            self._run_main_event_loop()
        finally:
            self._end_turn(opened)

    def _begin_turn(self) -> bool:
        """Open a turn: hand the policy the turn's sample, the
        clock's reading and each input as the host holds it now
        (`StatePolicy.open_turn`, docs/adr/0172, D2 and D3), which every guard
        and expression of the turn reads.

        Returns whether this call is the one that opened it, which `_end_turn`
        needs so a call nested inside a turn (a host act that hands the machine
        an event) does not take a second sample or close the outer turn early.
        The clock is this engine's virtual one, which only `advance_time_us` moves,
        and it moves it before the turn it drives opens, so the reading is the
        one every deadline of the turn is judged against."""
        if self._in_turn:
            return False
        # Open before the policy samples, so a host answer that calls back into
        # the engine is a call nested inside this turn and samples nothing; a
        # sample that raises leaves no turn open behind it.
        self._in_turn = True
        try:
            self._policy.open_turn(self._now_us // 1000)
        except BaseException:
            self._in_turn = False
            raise
        return True

    def _end_turn(self, opened: bool) -> None:
        """Close a turn `_begin_turn` opened, and only by the call that opened it."""
        if opened:
            self._in_turn = False

    def enter_at(
        self, configuration: Sequence[S], current: S
    ) -> ConfigurationVerdict:
        """W3C SCXML 3.2 — enter a configuration this document already
        describes, without re-running the `<onentry>` actions an earlier run
        already ran.

        **What it is for.** A host that persisted where a machine was and is
        bringing it back in a new process. `initialize` replays the document
        from its initial state, which runs every `<onentry>` on the way in — a
        resumed session would send its greeting twice, re-arm timers, and
        re-issue acts whose recipients already received them.

        **What it takes, and why two arguments.** Exactly what the two readers
        on this engine publish: `active_configuration` and `current_state`.
        Handing back both is not redundancy — for a machine with `<parallel>`
        states the configuration does not determine which leaf a run was at.

        This engine, unlike the C++/Rust/Go ones, does not STORE a current
        state: `current_state` answers the document-order-earliest atomic
        member of the configuration, which is read off the set handed in. So
        `current` is VALIDATED rather than stored — it pins that the leaf the
        host recorded is an atomic member of the set it recorded beside it.
        That is the honest difference, and it is the same one a run of this
        engine already shows: a parallel machine that entered through
        `initialize` reports the earliest leaf too.

        **What it refuses.** Every set that is not a configuration of THIS
        document — see `validate_configuration` for the rules and
        `ConfigurationRejection` for what each refusal names. Validation runs
        before any mutation, so a refused call leaves the engine exactly as it
        was; entering "near" the requested configuration is the one outcome this
        door must never produce, because a host has no way to detect it
        afterwards.

        It also refuses a machine whose script session cannot be established,
        with `ConfigurationRejection.SCRIPT_SESSION_UNAVAILABLE` and the
        `ScriptSessionFailure` naming the step that failed (docs/adr/0096): the
        session is established before the rest is touched, so nothing is
        entered, the run is not marked running and the inbox is not opened.
        What such a refusal does touch is a session an earlier run of this
        engine left readable, which every start releases before it makes its
        own.

        **What it does not do.** No `<onentry>` and no `<onexit>`: no state is
        entered or left. No macrostep — `initialize` settles the machine before
        returning, this does not, because the configuration handed in was
        already a settled one; the host drives on with `send_event` as it
        otherwise would. No datamodel restore: W3C SCXML 5.3 declaration still
        runs, so the variables exist with their document defaults and a host can
        then put its saved values back through the script engine.

        The Python twin of `Engine::enter_at` (Rust), `enterAt` (C++ and
        Kotlin) and `EnterAt` (Go).

        Returns a verdict whose `rejection` is `ConfigurationRejection.NONE` on
        success (`ConfigurationVerdict.ACCEPTED`); the rule that was broken
        otherwise, or the failure of the script session, with the configuration
        and the inbox untouched.
        """
        # Before anything is touched: a rejection must not half-enter.
        verdict = validate_configuration(self._policy, configuration, current)
        if verdict is not ConfigurationRejection.NONE:
            return ConfigurationVerdict(verdict)

        # The same three steps `initialize` takes before it walks the entry
        # path, in the same order and for the same reasons — a resumed machine
        # reads `_sessionid`, answers `In()`, and finds its `<data>` declared.
        # Only the walk and the macrostep loop are skipped. The session is
        # established first, and one that cannot be refuses the entry before
        # the configuration or the inbox is touched, as a configuration of
        # another document is (docs/adr/0096).
        failure = self._establish_script_session()
        if failure is not None:
            return ConfigurationVerdict(
                ConfigurationRejection.SCRIPT_SESSION_UNAVAILABLE, failure
            )
        self._script_engine.set_state_query_callback(
            self._session_id,
            lambda state_id: self._policy.is_state_active(state_id, self),
        )
        self._policy.initialize_datamodel(self)

        # §scxml-D-GlobalVariables: the restored set IS the configuration. It
        # is stored in document order, which is the order the entry
        # procedures would have added its members in.
        self._configuration = sorted(configuration, key=self._policy.get_document_order)
        # A configuration restored AT a top-level `<final>` is a run that has
        # already ended there; any other is still running.
        self._terminal_state = (
            current
            if self._policy.is_final_state(current) and self._policy.get_parent(current) is None
            else None
        )

        self._is_running = True
        # docs/adr/0084: the run entered here takes posts, as one `initialize`
        # starts does.
        self._open_inbox()
        return ConfigurationVerdict.ACCEPTED

    def stop(self) -> None:
        # §scxml-D-exitInterpreter: a run the host stops is exited as one that
        # ended — every active state's `<onexit>` runs, innermost first, and
        # the configuration ends empty. A run that already ended has been.
        if self._is_running:
            self._exit_interpreter()
        self._is_running = False
        # docs/adr/0084: the inbox closes with the run, after what it holds is
        # applied as a direct call would be now: an event is counted with the
        # unseen ones, and an ending finds its invocation already cancelled.
        self._close_inbox()
        # §scxml-6.4 — engine shutdown cancels every active invoke
        # so child schedulers stop driving and external resources are
        # released. Mirrors Go's `Engine.Stop` cancelling all children.
        for invoke in list(self._active_invokes.values()):
            invoke.cancel()
        self._active_invokes.clear()
        self._done_invoke_emitted.clear()
        # The script-engine session is NOT released here: a run ended by
        # stop() leaves its datamodel readable, as one that ended in a
        # top-level final does. The next start releases it before it makes
        # its own, and `__del__` releases it, which is where Rust's `Drop`
        # impl on Engine releases its own.

    def __del__(self) -> None:
        try:
            self._release_script_session()
        except Exception:
            pass

    # ── The script session (docs/adr/0096) ─────────────────────────

    def _establish_script_session(self) -> Optional[ScriptSessionFailure]:
        """Establish this machine's script session, the first step of every
        start (`initialize`, `initialize_as_root`, `enter_at`, and an invoked
        child's start), and the one place a session is made (docs/adr/0096).

        A session an earlier run left readable is released first: a start is
        a new run, and its datamodel is made anew. Then the three steps, in
        this order: create the session, which loads the shared library into
        it, and bind the system variables `_sessionid`, `_name` and
        `_ioprocessors`. A step that fails releases what the steps before it
        made and is the answer, which names the step; the session is then not
        marked established, so a later start asks for it again rather than
        running over a session that is not there. `None` when every step
        succeeded."""
        self._release_script_session()
        engine = self._script_engine
        try:
            engine.create_session(self._session_id)
        except Exception as failure:
            # The engine keeps no session for a creation that failed.
            return ScriptSessionFailure.of_creation(failure)
        try:
            engine.setup_system_variables(
                self._session_id,
                self._policy.machine_name(),
                io_processors.build(self._session_id, self.basic_http_access_uri),
            )
        except Exception as failure:
            engine.destroy_session(self._session_id)
            return ScriptSessionFailure.of_system_variables(failure)
        self._script_session_established = True
        return None

    def _release_script_session(self) -> None:
        """Destroy the established script session, if there is one."""
        if not self._script_session_established:
            return
        self._script_session_established = False
        self._script_engine.destroy_session(self._session_id)

    def refuse_child_start(
        self,
        child: "Engine[Any, Any]",
        invoked_as: str,
        failure: ScriptSessionFailure,
    ) -> None:
        """End the `<invoke>` named `invoked_as` without a child, because the
        start of `child` was refused for `failure`, its script session not
        established (docs/adr/0096). The path a `src` or a `namelist` that
        cannot be read takes: this machine keeps no child and raises
        `error.execution`, whose data names the invoke and the step, on its
        internal queue, and no `done.invoke` is raised for it. The child never
        ran, so nothing it sent is delivered: its inbox closes and it leaves
        the tree's directory it was entered in for its start, so a post naming
        it is refused, and its Mesh router, installed before the start, is told
        the session ended. A document that declares no `error.execution` is
        told nothing, as for every other error event.

        `invoked_as` is the id `_event.invokeid` would have carried: the id the
        start was made under for an invoke that keeps it in an `idlocation`,
        the document's own id otherwise. Called by the generated parent where
        the child's start raised `ScriptSessionUnavailable`."""
        child._close_inbox()
        child.detach_mesh()
        event = self._policy.get_event_from_name("error.execution")
        if event is not None:
            self.raise_internal(
                event,
                platform_error(
                    ErrorReason.INVOKE_CHILD_INIT_FAILED,
                    failure.child_start_refusal(invoked_as),
                ),
            )

    # ── Public introspection ───────────────────────────────────────

    @property
    def current_state(self) -> S:
        """W3C SCXML — for non-parallel machines the single active leaf.

        For parallel machines this returns the document-order-earliest
        active leaf; callers that need every region should iterate
        `active_leaves` instead.

        A run that has ended has no configuration (§scxml-D-exitInterpreter);
        it answers with the final it ended in, as the typed engines do. Only a
        machine never started answers with its initial state.
        """
        leaves = self.active_leaves
        if leaves:
            return leaves[0]
        if self._terminal_state is not None:
            return self._terminal_state
        return self._policy.initial_state()

    @property
    def active_leaves(self) -> List[S]:
        """The atomic members of the configuration, in document order.

        A `<state>` with children and a `<parallel>` are never leaves: in a
        legal configuration each holds an active child, so the atomic members
        are exactly the states nothing active lies below."""
        return sorted(
            (
                state
                for state in self._configuration
                if not self._policy.is_compound_state(state)
                and not self._policy.is_parallel_state(state)
            ),
            key=self._policy.get_document_order,
        )

    @property
    def is_running(self) -> bool:
        return self._is_running

    @property
    def reached_final(self) -> bool:
        """Whether the run has ended at a top-level `<final>` — the same
        answer as ``terminal_state is not None``."""
        return self._reached_final

    @property
    def _reached_final(self) -> bool:
        return self._terminal_state is not None

    @property
    def terminal_state(self) -> Optional[S]:
        """§scxml-D-enterStates — the top-level `<final>` the run ended in, or
        ``None`` while it is still running or when it was never started.

        The one answer to "where did this run end". It is recorded when the
        final is entered, so it does not depend on what the configuration
        holds afterwards — Appendix D's exitInterpreter leaves the
        configuration empty."""
        return self._terminal_state

    @property
    def policy(self) -> StatePolicy[S, E]:
        """W3C SCXML 6.4 — used by `Invoke` impls to resolve a child
        engine's name→Event lookup. Stays read-only from outside the
        engine; the runtime never mutates the policy itself."""
        return self._policy

    def discarded_external_events(self) -> int:
        """W3C SCXML 3.1.2 — how many events this engine took off the
        external queue and discarded because no transition in any active
        state matched them.

        Discarding is what the clause requires. This is the part the
        clause does not cover: the host that queued the event cannot
        otherwise tell that outcome from a handled one, because a self
        transition, a targetless internal transition and a discard all
        leave the configuration alone. Comparing the count across a drive
        turns "the machine ignored what I sent" into something the
        program can see.

        The C++ Interpreter has answered this all along
        (`processEvent`'s `TransitionResult.success` and
        `getStatistics().failedTransitions`); this is the generated
        engines' side of the same question.

        Counts external-queue events only — an internal `<raise>` that
        matches nothing has both its ends inside the document.
        """
        return self._discarded_external_events

    def last_discarded_event(self) -> Optional[E]:
        """The most recent event `discarded_external_events` counted, or
        `None` while that count is zero.

        A count says something went nowhere; this says which thing did,
        which is the question a host debugging a stalled supervisor
        actually has.
        """
        return self._last_discarded_event

    def note_payload_reading(self, event: E, reading: PayloadReading) -> None:
        """Record which §scxml-B-2-8-1 rung the payload just bound got.

        Called by generated code immediately after it binds `_event`,
        because that is the only moment the rung is known. Four of the
        five readings are the ladder working and are recorded by being
        ignored; the fifth is the one a host is wrong about.
        """
        if reading is PayloadReading.UNDECODABLE:
            self._undecodable_payloads += 1
            self._last_undecodable_payload = event

    def undecodable_payloads(self) -> int:
        """W3C SCXML B.2.8.1 — how many events arrived carrying a payload
        that announced itself as structure and that the datamodel could
        not read as one.

        The clause requires the fallback: content the processor cannot
        interpret becomes a space-normalized string. What it does not
        require — and what nothing here used to provide — is any way for
        the host that SENT that payload to learn its fields have stopped
        existing. The document reads `_event.data.field`, gets nothing,
        assigns nothing, and the run continues; measured 2026-08-22 on
        three independent Lua implementations, a payload in Lua's own
        table syntax silently emptied every variable the receiving
        transition assigned, including the one that primes the next
        session.

        Counts only the reading a host can act on. Prose delivered as
        text is the ladder working (W3C test 562) and is not counted,
        because a diagnostic that fires when nothing is wrong is one
        nobody reads.
        """
        return self._undecodable_payloads

    def last_undecodable_payload(self) -> Optional[E]:
        """The most recent event `undecodable_payloads` counted, or `None`
        while that count is zero. A count says something was lost; this
        says which delivery lost it.
        """
        return self._last_undecodable_payload

    def _note_unseen_event(self, event: E) -> None:
        """Record one external event this machine will never look at.

        §scxml-D-mainEventLoop: the loop that would have dequeued it has
        ended, so the event is not "pending" — it is over.
        """
        self._unseen_external_events += 1
        self._last_unseen_event = event

    def _record_unseen_external_events(self) -> None:
        """Empty the external queue into the count above, at the moment the
        main event loop ends.

        Drained rather than left in place so each event is counted exactly
        once: a host that keeps driving a halted machine would otherwise
        re-count the same queue on every call, and a count that grows while
        nothing arrives is a count nobody can use.
        """
        while self._external_queue:
            self._note_unseen_event(self._external_queue.popleft().event)

    def unseen_external_events(self) -> int:
        """W3C SCXML 3.13 — how many external events the host handed this
        machine that it never looked at, because it had already stopped.

        §scxml-D-mainEventLoop exits when the machine reaches a top-level
        final state, and the clause is explicit that the interpreter is then
        done. Refusing the event is therefore correct — and, exactly as with
        `discarded_external_events` and `undecodable_payloads`, being unable
        to SAY it happened is not part of the clause.

        This is the count that separates the third explanation from the other
        two. A host that sent an event and saw nothing move has three
        candidates:

        ==========================================  =========================
        what happened                               which count moves
        ==========================================  =========================
        dequeued, no transition matched             `discarded_external_events`
        dequeued, matched, but its guard was false  neither
        never dequeued — the machine had stopped    this one
        ==========================================  =========================

        Measured 2026-08-22: a consumer reported a guarded transition that
        "never fires", and four rewrites of the guard later the guard was
        still the suspect. Driving the same document here fired it on the
        first try, at that consumer's own pinned revision — so the difference
        was never the guard, and nothing in this engine could have said so.
        """
        return self._unseen_external_events

    def last_unseen_event(self) -> Optional[E]:
        """The most recent event `unseen_external_events` counted, or `None`
        while that count is zero. A count says an event went unlooked-at;
        this says which one.
        """
        return self._last_unseen_event

    def unhandled_error_events(self) -> int:
        """W3C SCXML 3.12.2 — how many `error.*` events this engine raised
        that no transition in any active state answered.

        The clause requires the processor to signal its own failures as
        `error.*` events on the internal queue, and says in the same breath
        that "they are ignored if no transition is found that matches them".
        Being ignored is the clause. Being unable to say it happened is not,
        and the difference matters to exactly one party: the host, which did
        not write the document, cannot see the failure anywhere in the
        configuration, and is the only one positioned to do something about
        it. A supervisor driving a machine whose `<assign>` silently fails
        every round reads `is_running() == True` and a plausible state
        forever.

        This is the sibling of `discarded_external_events`, and the two are
        deliberately separate counts rather than one. That one stops at the
        external queue because an author's unmatched `<raise>` has both ends
        inside the document; an error event's sender is the engine, so the
        same reasoning does not reach it. An author's `<raise>` that matches
        nothing is still not counted here.

        An error the document *did* answer is not counted either — the
        document dealt with it, and its handling is visible in the
        configuration the host can already read. What this counts is only the
        silent case.

        The C++ Interpreter has answered this all along, through
        `getLastStateMachineError()` and the message it raises
        `error.execution` with; this is the generated engines' side of it.
        """
        return self._unhandled_error_events

    def last_unhandled_error(self) -> Optional[E]:
        """The most recent `error.*` event `unhandled_error_events` counted,
        or `None` while that count is zero.

        Which error it was narrows a silent failure from "something in this
        machine is broken" to a class: `error.execution` is the document's own
        executable content failing, `error.communication` is a `<send>` or
        `<invoke>` that could not reach its target — two different repairs,
        and a count alone separates neither.
        """
        return self._last_unhandled_error

    def last_unhandled_error_rests_on(self) -> Tuple[str, ...]:
        """§scxml-6.2.4 — the ids of the open questions the ROUTE of the `<send>`
        behind `last_unhandled_error` rested on, in the order the document marks
        them, or an empty tuple.

        A `<send>` whose route is chosen at run time (`typeexpr`, `targetexpr`)
        from data the specification left open raises its route failures with
        those questions (`raise_internal(..., rests_on=...)`): the ones the build
        found marked on the send or on the data its route reads
        (`computed_routes[].decisions` on the generator's manifest). A host that
        finds such an error unanswered can say the failure is a question nobody
        has answered showing through, and not a fault of the document.

        ⚠ Only a failure OF THE ROUTE carries them. The same send can fail
        in its event name, its delay, its namelist or its payload, and those are
        faults of the document that no answer to the route's question would
        mend: they carry nothing, so they are not attributed to it.

        Empty is not "the document is at fault": it says the engine was not
        told of a question. The caller decides what the absence means."""
        return self._last_unhandled_error_rests_on

    def error_cascade_events(self) -> int:
        """How many `error.*` events this engine refused to queue because the
        error handler that raised them had been failing for
        `MAX_ERROR_CASCADE_DEPTH` links running.

        §scxml-3.12.2 says an unmatched error event is ignored, and
        `unhandled_error_events` is that case. This is its opposite and its
        worse half: the document *does* match the error, and the handler fails
        the same way every time. The failure raises `error.execution`, the same
        transition answers it, and the drain never empties. Nothing in the
        clause covers it — it bounds what happens to an error nobody wants, not
        an error everybody wants and nobody can handle.

        Left to run, that is not a hang: it is a core at 100% forever. This
        engine is where it was measured, on 2026-08-19 — 37,000 links a second
        while the configuration never moved and `is_running()` stayed true,
        which is the exact reading an unattended supervisor takes as healthy.

        A document that fails five hundred times cleanly counts zero here: the
        chain is measured from *handler to handler*, not from failure to
        failure, and any other internal event resets it. Nothing is discarded
        that a working document would have processed.
        """
        return self._error_cascade_events

    def last_error_cascade_event(self) -> Optional[E]:
        """The most recent `error.*` event `error_cascade_events` refused, or
        `None` while that count is zero.

        Which error it was names the repair: `error.execution` is a handler
        whose own executable content fails, `error.communication` one that
        answers an unreachable target by talking to it again.
        """
        return self._last_error_cascade_event

    def truncated_macrosteps(self) -> int:
        """How many macrosteps this engine stopped short because their chain
        was still going after `MAX_MACROSTEP_MICROSTEPS` microsteps.

        W3C SCXML 3.13 says a macrostep ends in a configuration where nothing
        is enabled by NULL and no internal event is left, and the
        specification's Principles and Constraints add that a macrostep *may not
        terminate* and that this "is currently allowed". A document with a
        cyclic eventless transition is therefore not malformed, and neither is
        one whose `<raise>` answers itself; both are documents whose macrostep
        is infinite, and an engine that runs either to the letter never returns.

        Both are counted here, because they are the same fact to a host: the
        macrostep it just drove did not reach a stable configuration. Which
        chain it was is what `last_truncated_macrostep_state` points at.

        This engine used to do exactly that, and it is the reason the ceiling
        exists: measured 2026-08-20, `initialize()` on a two-state cyclic
        document did not return at all, while the other six engines stopped
        the chain and said nothing about it. Neither answer is one a host can
        act on, which is what this count is for — every other reading says the
        machine is fine: `current_state` answers, `is_running` is `True`, and
        the call returned. The configuration behind those answers is not the
        stable one W3C SCXML 3.13 promises.

        A document whose chain is a hundred microsteps long and then settles
        counts zero: the ceiling is on microsteps *taken*, and the macrostep is
        only counted here when the loop still had work after them — a
        transition enabled by NULL, or an event left on the internal queue.
        Long chains are ordinary; endless ones are not.
        """
        return self._truncated_macrosteps

    def last_truncated_macrostep_state(self) -> Optional[S]:
        """The state this engine was in when it last stopped a macrostep that
        way, or `None` while `truncated_macrosteps` is zero.

        Which state it was is the whole repair: an endless chain is a closed
        walk through the state graph, and this names one state on it — the
        state the eventless drain was refused in, or the one it was standing in
        when it stopped taking internal events. The count alone says a document
        somewhere cannot settle; this says where to look.
        """
        return self._last_truncated_macrostep_state

    def truncated_event_chains(self) -> int:
        """How many times this engine handed a main-event-loop invocation back
        with external events still queued, because it had already taken
        `max_external_events_per_call` of them. One host call is one invocation
        for `send_event` and `initialize` and several for `advance_time`; the
        host's own event counts as the first of its invocation.

        `truncated_macrosteps` counts a macrostep that does not end; this counts
        the other way a call fails to return: every macrostep ends, and each one
        queues the event that starts the next (`<send event="again"/>`, no
        target, answered by a transition that sends it again). The specification
        bounds neither, and an engine that runs either to the letter never
        returns, with `current_state` answering, `is_running` true and no sign
        that anything went wrong. This is that sign.

        Counted when the loop still had work after the budget. A call that takes
        exactly the budget and empties the queue counts zero: a long backlog is
        ordinary, an endless one is not. The events left queued stay queued, so a
        host that calls again gets another budget and the machine goes on from
        where it was; what the host learns is that this call did not reach quiet.
        """
        return self._truncated_event_chains

    def last_truncated_event(self) -> Optional[E]:
        """The event at the head of the external queue when this engine last
        handed a call back that way, or `None` while `truncated_event_chains` is
        zero. In a chain that sends itself an event it is that event: the count
        says a call did not reach quiet and this says what it was still taking.
        """
        return self._last_truncated_event

    def max_external_events_per_call(self) -> int:
        """The most external events one invocation of the main event loop may
        take (the name says `call` because for `send_event` and `initialize` the
        two are the same). See `MAX_EXTERNAL_EVENTS_PER_CALL`."""
        return self._max_external_events_per_call

    def set_max_external_events_per_call(self, limit: int) -> None:
        """Let a host choose the budget of one invocation. A host that hands the
        machine a backlog it means the machine to work through in one call
        knows its size, and this engine does not.

        Refused below one: a budget of zero takes no event, so every call
        would hand control back with the queue untouched and say it had been
        cut, which is a machine that cannot run and not a stricter one."""
        if isinstance(limit, bool) or not isinstance(limit, int) or limit < 1:
            raise ValueError(
                f"the budget of one call is a whole number of events, at least one; "
                f"got {limit!r}"
            )
        self._max_external_events_per_call = limit

    def set_max_microsteps_per_macrostep(self, microsteps: int) -> None:
        """Set the most microsteps one macrostep of this machine takes before
        it is stopped (a thousand where never set), which a host that has proven
        the length of its document's macrosteps sets to that length
        (docs/adr/0242, D6). Refused below one, and changes nothing."""
        if isinstance(microsteps, bool) or not isinstance(microsteps, int) or microsteps < 1:
            raise ValueError(
                f"a macrostep takes a whole number of microsteps, at least one; got {microsteps!r}"
            )
        self._max_microsteps_per_macrostep = microsteps

    def active_configuration(self) -> Set[S]:
        """W3C SCXML 3.3 — every active state (atomic + ancestors)."""
        return set(self._configuration)

    def is_in_final_state(self, state: S) -> bool:
        """Appendix D's isInFinalState, over this engine's configuration.

        What a generated `<final>`'s entry asks of its grandparent: a
        `<parallel>` whose every region is now in a final state is itself
        done, and raises `done.state.<id>` from that same entry."""
        # §scxml-D-isInFinalState: asked of the configuration as it stands.
        return is_in_final_state(self._host, state, self._configuration)

    # ── Event injection ────────────────────────────────────────────

    def send_event(self, event: E, metadata: Optional[EventMetadata] = None) -> None:
        """W3C SCXML 5.10.1 — enqueue an external event and process to stability.

        An owner-thread operation; another thread posts an
        `InboxExternalEvent` to `inbox` instead.

        One turn (docs/adr/0172, D2): the macrostep the event begins reads the
        sample the turn opened with."""
        opened = self._begin_turn()
        try:
            if self._raise_external(event, metadata):
                self._run_main_event_loop()
        finally:
            self._end_turn(opened)

    def _raise_external(self, event: E, metadata: Optional[EventMetadata]) -> bool:
        """The one body of raising an external event the host hands this
        machine, directly (`send_event`) or through the inbox: onto the external
        queue, and `True`, while the run goes on; counted unseen, and `False`,
        once it is over."""
        if not self._is_running:
            # Refused rather than queued, so the drain in
            # `_run_main_event_loop` never sees it — which is why the count is
            # taken here as well as there. See `unseen_external_events`. An
            # input the closing inbox held is told to the inbox port as entering
            # there (`InboxPort.enqueue_begins`).
            port = self._inbox_port if self._draining_inbox else None
            counted = metadata or EventMetadata()
            if port is not None:
                port.enqueue_begins(event, counted, True)
            self._note_unseen_event(event)
            if port is not None:
                port.enqueue_ends(event, counted, True)
            return False
        self._enqueue_external(
            EventWithMetadata(event=event, metadata=metadata or EventMetadata())
        )
        return True

    def _enqueue_external(self, queued: "EventWithMetadata[E]") -> None:
        """The one door onto this machine's external queue while it runs: an
        event the host raises on the owner, a `<send>` to this session, delayed
        or not, a host-served send's reply, a host-run invocation's
        ``done.invoke`` or ``error.invoke``, and what a child this owner drives
        sends its parent.

        docs/adr/0084, D2: the external queue takes events in the order they
        arrived. What another thread posted before this event arrived first (a
        BasicHTTP listener's delivery a synchronous send waited for, W3C test
        201), so the inbox is applied before this event joins the queue, and not
        only at the macrostep boundary. While the inbox is being applied this is
        a plain push: the drain applies what it took in order (`_drain_inbox`).
        Not before a run starts or once it is over: a post made before the first
        run waits for that run's first boundary, and the close that ends a run
        applies what is held then.

        `raise_internal` does not come here, and does not drain: the internal
        queue is the running macrostep's own, and arrival order is a property
        of the external queue."""
        # docs/adr/0147, D3: an event of the owner's own is told before the drain
        # its enqueue begins with; an input the drain applies, inside it.
        port = self._inbox_port
        posted = self._draining_inbox
        if port is not None:
            port.enqueue_begins(queued.event, queued.metadata, posted)
        if self._is_running:
            self._drain_inbox()
        self._external_queue.append(queued)
        if port is not None:
            port.enqueue_ends(queued.event, queued.metadata, posted)

    # ── The inbox (ARCHITECTURE.md "Engine Threading") ─────────────

    @property
    def inbox(self) -> EngineInbox[E]:
        """This engine's inbox: the handle a thread that does not own the engine
        posts external events, host-run invocations' endings and Mesh
        deliveries through (docs/adr/0084). Thread-safe; everything else of the
        engine that changes its state is an owner-thread operation.

        What is posted is applied by the owner at its next macrostep boundary,
        before the external queue is consulted, and before the owner puts an
        event of its own on that queue, in the order the inbox took it,
        each input by the owner-thread operation of the same name. A host that
        drives the engine installs a waker (`EngineInbox.wake_with`) to learn
        when to drive it; ``advance_time(0)`` applies what was posted and moves
        no clock. An input for a child session is posted here naming the
        session, and goes straight to that session's own inbox; the waker is the
        tree's, so a post to a child calls it too, and the drive that reaches
        the child applies it there (ARCHITECTURE.md "Engine Threading")."""
        return self._inbox

    def _drain_inbox(self) -> None:
        """The owner's half of the inbox (docs/adr/0084): apply what the inbox
        held when the drain began, in the order it was taken, each by the
        owner-thread operation of the same name. Reached at the macrostep
        boundary and before an event of the owner's own joins the external
        queue (`_enqueue_external`). What is posted meanwhile waits for the next
        drain."""
        # One drain at a time. Applying an input is the owner-thread operation
        # of the same name, and each of those queues its event through
        # `_enqueue_external`, which drains first: without this flag a drain
        # would start inside the one applying the inputs before it, and take
        # what was posted since ahead of the rest of what it took.
        if self._draining_inbox:
            return
        self._draining_inbox = True
        try:
            for posted in self._inbox_state.take():
                self._apply_inbox_input(posted)
        finally:
            self._draining_inbox = False

    def _open_inbox(self) -> None:
        """Take posts from now on, and be found in the tree's directory by a
        post that names this session."""
        self._inbox_state.open()
        self._inbox_state.tree().enter(self._session_id, self._inbox_state)

    def _close_inbox(self) -> None:
        """Refuse every post from now on, apply what the inbox still holds as a
        direct call would be applied now, and leave the tree's directory, so a
        post that names this session is refused from then on."""
        # Told only when the inbox was open: a run that ended at a top-level
        # `<final>` and is then stopped closes it once.
        port = self._inbox_port if self._inbox_state.is_open() else None
        if port is not None:
            port.close_begins()
        self._inbox_state.close()
        if port is not None:
            port.close_ends()
        self._drain_inbox()
        self._inbox_state.tree().remove(self._session_id, self._inbox_state)

    def _join_inboxes(self, tree: "TreeInboxes[Any]") -> None:
        """Belong to `tree`, the inboxes of the tree a parent is handing this
        session: entered in its directory when this session was entered in its
        own, and woken by its waker. So is every session this machine holds now:
        a child a restore resumed holds children of its own, resumed with it
        before its parent could hand it anything."""
        entered = self._inbox_state.tree().remove(self._session_id, self._inbox_state)
        self._inbox_state.join(tree)
        if entered:
            tree.enter(self._session_id, self._inbox_state)
        for invoke in self._active_invokes.values():
            child = getattr(invoke, "child", None)
            if isinstance(child, Engine):
                child._join_inboxes(tree)

    def _apply_inbox_input(self, posted: InboxInput[E]) -> None:
        """Apply one posted input by the operation a direct call on the owner
        makes, so a posted input and a direct call cannot differ."""
        if isinstance(posted, InboxExternalEvent):
            self._raise_external(posted.event, posted.metadata)
        elif isinstance(posted, InboxExternalEventByName):
            self.send_external_by_name(
                posted.name,
                data=posted.data,
                sendid=posted.send_id,
                invoke_id=posted.invoke_id,
                origin=posted.origin,
            )
        elif isinstance(posted, InboxHostInvokeEnding):
            self._apply_host_invoke_ending(posted)
        else:
            self._apply_mesh_delivery(posted)

    def _apply_host_invoke_ending(self, posted: InboxHostInvokeEnding) -> None:
        """A posted ending, applied by the call the host would have made on the
        owner, on this session: one that named a session was put in that
        session's own inbox when it was posted (`EngineInbox.post`). An ending
        this session does not run is ignored, as §scxml-6.4 ignores what a
        cancelled process sends, and as `complete_host_invoke` answers
        `False`."""
        ending = posted.ending
        if ending.done:
            self.complete_host_invoke(
                ending.processor_type,
                ending.invoke_id,
                ending.token,
                ending.data,
                ending.origin,
            )
        else:
            self.fail_host_invoke(
                ending.processor_type,
                ending.invoke_id,
                ending.token,
                ending.data,
                ending.origin,
            )

    def _apply_mesh_delivery(self, posted: InboxMeshDelivery) -> None:
        """A posted Mesh delivery, applied with `apply_mesh_call` on this
        session: one that named a session was put in that session's own inbox
        when it was posted (`EngineInbox.post`)."""
        self.apply_mesh_call(posted.call)

    def raise_internal(
        self,
        event: E,
        metadata: Optional[EventMetadata] = None,
        rests_on: Tuple[str, ...] = (),
    ) -> None:
        """W3C SCXML 4.4 `<raise>` — enqueue an internal event (drained
        before externals). When no metadata is supplied the event type
        defaults to `"internal"` so guards reading `_event.type` see
        the correct W3C 5.10 classification (`<raise>` events are
        internal-origin, distinct from `external` and `platform`).

        `rests_on` is the open questions the failure being raised rests on: the
        generated code of a `<send>` passes them when the failing step is the
        send's ROUTE, read from data the specification left open. They are held
        beside the event's send id until the event is taken off the queue, and
        kept as `last_unhandled_error_rests_on` if nothing answers it.

        An `error.*` event raised while an error handler is running is refused
        once the chain reaches `MAX_ERROR_CASCADE_DEPTH` — see
        `error_cascade_events` for why the engine is the one that has to stop
        it. Only the engine's own error events are refused: an author's
        `<raise>` inside an error handler is the document doing its job and
        rides the queue like any other."""
        # §scxml-3.12.2 names the error events this refuses; the clause itself
        # is silent on a handler that fails, which is why the ceiling is a
        # choice this engine documents rather than a rule it implements.
        if self._handling_error_event and is_error_event(
            self._policy.get_event_name(event)
        ):
            self._error_cascade_depth += 1
            if self._error_cascade_depth >= MAX_ERROR_CASCADE_DEPTH:
                # No log line: this runtime has no logging surface at all, and
                # the sibling engines' one-time message is a convenience over
                # the counter, not the signal. `error_cascade_events` is the
                # signal, and it is readable here exactly as it is there.
                self._error_cascade_events += 1
                self._last_error_cascade_event = event
                return
        # §scxml-5.10.1: `_event.type` is the queue the event rides — an
        # event on this one is "internal" whatever metadata its caller built
        # (a `<send target="#_internal">` with a payload used to arrive with
        # the dataclass default, "external"); only the processor's own
        # platform events keep their class.
        if metadata is None:
            metadata = EventMetadata(event_type="internal")
        elif metadata.event_type != "platform":
            metadata = dataclasses.replace(metadata, event_type="internal")
        if rests_on and metadata.send_id:
            self._queued_route_failures[metadata.send_id] = rests_on
        self._internal_queue.append(EventWithMetadata(event=event, metadata=metadata))

    # ── BasicHTTP Event I/O Processor (§scxml-C-2) ─────────────

    def set_http_send_callback(
        self,
        callback: Optional[
            Callable[[HttpSendRequest], Optional[HttpSendResponse]]
        ],
    ) -> None:
        """W3C SCXML C.2 — register the dispatcher used by generated
        `<send type="BasicHTTPEventProcessor">` action arms. The
        callback receives the resolved request payload (target URL,
        event name, content, namelist/`<param>` map, sendid) and
        returns the inbound response (`event_name` + `event_data`) the
        engine should inject back onto the external queue. Returning
        `None` is a delivery answered with no event. Raising
        `HttpSendFailure` says the request was not delivered, and the
        engine raises `error.communication` for the send (W3C SCXML
        6.2.4). Passing `None` here clears the callback, and a send made
        with none is reported the same way, since nothing can dispatch it.
        Mirrors `sce_rust_runtime::Engine::set_http_send_callback`."""
        self._http_send_callback = callback

    def perform_http_send(
        self,
        target: str,
        event_name: str,
        content: str,
        params: Dict[str, List[str]],
        send_id: str,
    ) -> None:
        """W3C SCXML C.2 — dispatch a BasicHTTP send through the
        registered callback. Builds the `HttpSendRequest`, invokes the
        callback, and if the response carries an `event_name` that resolves
        on the running policy's enum, injects the event onto the external
        queue with `event_data` bound as `_event.data` (W3C 5.10.3). Mirrors
        `sce_rust_runtime::Engine::perform_http_send` semantics.

        §scxml-6.2.4: a send the processor is unable to dispatch puts
        `error.communication`, carrying the send id, on the internal queue.
        That is a callback that raises `HttpSendFailure`, saying the request
        was not delivered, and a machine given no callback at all, which has
        no way to dispatch it: neither is dropped unsaid."""
        if self._http_send_callback is None:
            self._raise_undelivered_http_send(
                send_id,
                "no BasicHTTP transport is registered (set_http_send_callback)",
            )
            return
        request = HttpSendRequest(
            target=target,
            event_name=event_name,
            content=content,
            params=params,
            send_id=send_id,
        )
        try:
            response = self._http_send_callback(request)
        except HttpSendFailure as failure:
            self._raise_undelivered_http_send(
                send_id,
                f"the BasicHTTP request to {target} was not delivered: {failure}",
            )
            return
        if response is None or not response.event_name:
            return
        self.send_external_by_name(
            response.event_name,
            data=response.event_data,
            sendid=send_id,
        )

    def _raise_undelivered_http_send(self, send_id: str, detail: str) -> None:
        """§scxml-6.2.4 — report a BasicHTTP send this processor was unable
        to dispatch: `error.communication` carrying the send id and the
        `targetUnreachable` record (docs/adr/0106 #111), on the internal
        queue. A document that declares no `error.communication` resolves
        nothing, and nothing is raised."""
        communication_error = self._policy.get_event_from_name("error.communication")
        if communication_error is not None:
            self.raise_internal(
                communication_error,
                platform_error(ErrorReason.TARGET_UNREACHABLE, detail, send_id=send_id),
            )

    # ── Host-served Event I/O Processors (§scxml-6.2.5) ────────

    def register_event_processor(
        self, processor_type: str, handler: HostSendHandler
    ) -> None:
        """W3C SCXML 6.2.5 — register what performs every
        `<send type="<t>">` this machine executes.

        The build's half of the contract is the `--host-processor`
        declaration that made codegen emit a dispatch here instead of a
        refusal. A type declared to the build and never registered raises
        `error.execution` at the send, because from the document's side an
        act nobody performed is the same either way.

        Registering twice for one type replaces the handler: two handlers
        for one type would make dispatch depend on registration order, and
        a host re-registering during a run means to change what serves the
        act. Mirrors `sce_rust_runtime::Engine::register_event_processor`.

        Raises `ValueError` when `processor_type` is under
        `RESERVED_TYPE_PREFIX`; the Mesh router has its own door,
        `register_mesh_router`."""
        refuse_reserved_type("register_event_processor", processor_type)
        self._host_processors[processor_type] = handler

    def register_mesh_router(self, router: HostSendHandler) -> None:
        """Register `router` as the Event I/O Processor Mesh sends reach — the
        build lowers a ``<send target='#peer'>`` to ``<send type="sce:mesh">``
        and reports ``needs_mesh_router`` on its manifest when the machine has
        one.

        The one way to serve `MESH_PROCESSOR_TYPE`:
        `register_event_processor` refuses the reserved prefix, so a router is
        only ever installed by a call that names itself one. Unregistered, a
        Mesh send raises ``error.execution`` as any host processor without a
        handler does; a registered router that cannot reach the peer raises
        ``error.communication`` itself."""
        self._host_processors[MESH_PROCESSOR_TYPE] = router

    def register_mesh_rpc_invoker(self, router: HostInvokeHandler) -> None:
        """Register `router` as the invoker Mesh request/replies reach — the
        build lowers ``<invoke type="sce:mesh-rpc">`` to a host-run invoke of
        `MESH_RPC_INVOKE_TYPE`, with the request's
        event in the reserved ``_mesh_event`` param and its deadline, when the
        document gave one, in ``_mesh_deadline_ms``.

        The invoke half of `register_mesh_router`, and for the same reason the
        one way to serve the type: `register_invoker` refuses the reserved
        prefix. Unregistered, a Mesh request raises ``error.execution`` as any
        host-run invoke without an invoker does; the router answers with
        `complete_host_invoke` or `fail_host_invoke`, naming the peer that
        answered."""
        # SCE_MESH.md §mesh-9.5: the one door that fills the reserved type.
        self._host_invokers[MESH_RPC_INVOKE_TYPE] = router

    def register_child_mesh_routers(self, factory: ChildMeshRouters) -> None:
        """Register the factory of the routers of this machine's children
        (SCE_MESH.md, Child Sessions in Mesh; docs/adr/0043).

        A child session started by ``<invoke type="scxml">`` is given none of
        this machine's registrations: its peer sends would leave under this
        machine's name. The generated parent asks `factory` instead, each time
        an invocation starts a child (on entry, on a restore, and for the
        candidate a hybrid ``<invoke>`` chose), with the invoke's id and the
        stem of the child's document, and installs the answer on the child
        before the child initializes (`start_child_mesh`). A factory that
        answers ``None``, or none registered, leaves the child with no router:
        its peer send raises ``error.execution`` in the child, and nothing
        falls back to this machine's router."""
        self._child_mesh_routers = factory
        # The children a restore resumed before the host had a factory to give:
        # each is asked now, before anything drives it (`owe_child_mesh`).
        owed, self._owed_child_meshes = self._owed_child_meshes, []
        for child, invoke_id, document in owed:
            self.start_child_mesh(child, invoke_id, document)

    def owe_child_mesh(self, child: "Engine[Any, Any]", invoke_id: str, document: str) -> None:
        """Record that `child`, which a restore resumed, is owed the router this
        machine's factory gives the invoke `invoke_id` of the document whose stem
        is `document`: not asked here, since this machine is being restored and its
        host registers the factory of its children's routers only once the restore
        has returned it. `register_child_mesh_routers` asks for each, before
        anything drives the child (SCE_MESH.md, Child Sessions in Mesh;
        docs/adr/0045, section 3, step 3). A factory registered already is asked
        at once."""
        if self._child_mesh_routers is not None:
            self.start_child_mesh(child, invoke_id, document)
            return
        self._owed_child_meshes.append((child, invoke_id, document))

    def start_child_mesh(self, child: "Engine[Any, Any]", invoke_id: str, document: str) -> None:
        """Ask this machine's factory for the router of `child`, which the
        invoke `invoke_id` is starting from the document whose stem is
        `document` (empty for a child written inline), and install the answer
        on `child`. Leaves `child` as it is when no factory is registered or it
        answers ``None``. Called by the generated parent before `child`
        initializes."""
        if self._child_mesh_routers is None:
            return
        router = self._child_mesh_routers(invoke_id, document)
        if router is None:
            return
        child._install_child_mesh_router(router)

    def _install_child_mesh_router(self, router: ChildMeshRouter) -> None:
        """Install `router` as this machine's Mesh router, its request invoker
        and the factory of its children's routers — the three a host installs
        on a machine it starts, served by the one router the parent was given
        for this session."""
        self.register_mesh_router(router.send)
        self.register_mesh_rpc_invoker(router.invoke)
        self._child_mesh_routers = router.child_router
        self._installed_mesh = router

    def apply_mesh_calls(self) -> None:
        """Apply what arrived for this machine on the router its parent gave
        it, in the order the router released it (`apply_mesh_call`). The
        generated parent calls it each time it drives this child, before the
        child's macrostep. Does nothing for a machine given no router."""
        if self._installed_mesh is None:
            return
        for call in self._installed_mesh.take_calls():
            self.apply_mesh_call(call)

    def apply_mesh_call(self, call: MeshCall) -> None:
        """Tell this engine one thing its Mesh endpoint has for it: raise an
        event with the ``_event`` the endpoint built, or end a Mesh request. An
        event name the machine does not declare is dropped, as the engine drops
        any such event; an end the engine no longer waits for is refused by the
        token check. An answer carries ``_event.origin`` ``mesh://<source>`` and
        origin type ``sce:mesh-rpc`` (SCE_MESH.md §mesh-9.5), the pair the Mesh
        transport writes for that peer (docs/adr/0090, section 2); a deadline
        the requester reached itself has no peer to name, and carries none.

        An owner-thread operation; an endpoint that receives on a thread of its
        own posts an `InboxMeshDelivery` to `inbox` instead, naming the session
        when it is not the root."""
        if isinstance(call, MeshRaise):
            metadata = call.metadata
            self.send_external_by_name(
                call.name,
                data=metadata.data,
                sendid=metadata.send_id,
                invoke_id=metadata.invoke_id,
                origin=metadata.origin,
            )
            return
        origin = (
            EventOrigin(MESH_RPC_INVOKE_TYPE, MESH_ORIGIN_SCHEME + call.source)
            if call.source is not None
            else None
        )
        if call.failed:
            self.fail_host_invoke(
                MESH_RPC_INVOKE_TYPE, call.invoke_id, call.token, call.data, origin
            )
        else:
            self.complete_host_invoke(
                MESH_RPC_INVOKE_TYPE, call.invoke_id, call.token, call.data, origin
            )

    def detach_mesh(self) -> None:
        """Tell the router this machine's parent gave it that the session
        ended, once: after the child reached a top-level ``<final>``, or after
        it was stopped because the invoking state exited, so a send the child
        made while stopping was handed over first. Does nothing for a machine
        given no router."""
        router = self._installed_mesh
        if router is None:
            return
        self._installed_mesh = None
        router.detach()

    def has_event_processor(self, processor_type: str) -> bool:
        """Whether a handler is registered for `processor_type`.

        Two things can go wrong with a host-served send — no handler, or a
        handler that answered nothing — and only the first is an error. The
        generated site reads this to tell them apart."""
        return processor_type in self._host_processors

    def perform_host_send(
        self, request: HostSendRequest
    ) -> Optional[List[HostSendResponse]]:
        """W3C SCXML 6.2 — dispatch a host-served `<send>` and raise, in
        order, every event the handler says the act produced.

        With no handler registered this answers `None` and the generated
        site raises `error.execution`, the same outcome an undeclared type
        produces. That is the point: the document asked for an act, and
        from its side "no processor implements this type" and "the
        processor was never wired up" are one fact. Reporting them
        differently would make a wiring mistake look like a document error,
        or worse, look like success. An empty list is a success.

        W3C SCXML C.1: a reply from outside the machine arrives on the
        external queue, like any event the host raises — resolved by name,
        so a reply naming an event this machine does not declare is dropped
        exactly as any such event is. Raised in list order, because a
        handler reporting two observations is reporting a sequence. Each
        reply carries the origin the host named for it, in its own terms, and
        none when it named no party (docs/adr/0090, section 2)."""
        handler = self._host_processors.get(request.processor_type)
        if handler is None:
            return None
        replies = handler(request) or []
        for reply in replies:
            if not reply.event_name:
                continue
            self.send_external_by_name(
                reply.event_name,
                data=reply.event_data,
                sendid=request.send_id,
                origin=reply.origin,
            )
        return replies

    # ── Host-run `<invoke>` (§scxml-6.4.1) ─────────────────────

    def register_invoker(
        self, processor_type: str, handler: HostInvokeHandler
    ) -> None:
        """W3C SCXML 6.4.1 — register what RUNS every ``<invoke type="<t>">``
        this machine executes.

        Separate from `register_event_processor` because they are separate
        contracts: a host that can deliver an event is not thereby able to
        run a process with a lifecycle, and one registry would make
        declaring either silently claim both.

        Registering twice for one type replaces the handler, for the reason
        the send half does. Raises `ValueError` when `processor_type` is under
        `RESERVED_TYPE_PREFIX`, for the reason the send half does.

        docs/adr/0045: the invoker serves every session of this machine's tree,
        the children it starts included, since the set of invocable types is the
        processor's and not a session's (§scxml-6.4.1); each request names the
        session that made it (`HostInvokeRequest.session_id`)."""
        refuse_reserved_type("register_invoker", processor_type)
        self._tree().handlers[processor_type] = handler

    def has_invoker(self, processor_type: str) -> bool:
        """Whether an invoker is registered for `processor_type`."""
        return self._invoker_for(processor_type) is not None

    def _tree(self) -> TreeInvokers:
        """The invokers this session is served by, made when it has none yet."""
        if self._tree_invokers is None:
            self._tree_invokers = TreeInvokers()
        return self._tree_invokers

    def _invoker_for(self, processor_type: str) -> Optional[HostInvokeHandler]:
        """What runs the ``<invoke type>`` `processor_type`: the invoker of a type
        SCE serves on a session's behalf (`RESERVED_TYPE_PREFIX`: a Mesh request) is
        this session's alone, since a child's is its router's and never its
        parent's, which would send under the parent's name (docs/adr/0043); every
        other is the tree's."""
        if is_reserved_type(processor_type):
            return self._host_invokers.get(processor_type)
        return self._tree().handlers.get(processor_type)

    def share_tree_with(self, child: "Engine[Any, Any]") -> None:
        """Hand `child`, a session this machine is starting or resuming, what
        every session of the tree shares, before the child runs.

        The tree's invokers (docs/adr/0045): the types a host registers through
        `register_invoker` serve every session of the tree. An invoker
        registered afterwards serves the child too, since it is the tree's own
        registry the child holds. The Mesh request invoker is not handed on: a
        child's is the router its parent's factory gave it.

        The tree's inboxes (docs/adr/0084, D2 as amended at step 10): the child
        is entered in the tree's directory under its session id, so a post
        naming it goes to its own inbox, and a post there calls the tree's one
        waker, the one the host installed on the root.

        And who its parent is: the child is told this session's id, so a send
        it makes to the location this session publishes, the origin of an event
        this session sent it, reaches this session as `#_parent` does
        (docs/adr/0090).

        And the incarnation of the tree's root, which every session of the tree
        holds (docs/adr/0150, D6)."""
        child.adopt_host_invokers(self._tree())
        child._join_inboxes(self._inbox_state.tree())
        child._parent_session_id = self._session_id
        # docs/adr/0150, D6: every session of a tree holds its root's incarnation.
        child._incarnation = self._incarnation

    def adopt_host_invokers(self, invokers: TreeInvokers) -> None:
        """Be served by `invokers`, the tree's, and hand them on to every child
        this machine holds now: a child a restore resumed holds children of its
        own, resumed with it before its parent could hand it anything."""
        self._tree_invokers = invokers
        for invoke in self._active_invokes.values():
            child = getattr(invoke, "child", None)
            adopt = getattr(child, "adopt_host_invokers", None)
            if adopt is not None:
                adopt(invokers)

    def route_host_invoke_end(self, session_id: str, ending: HostInvokeEnding) -> Tuple[bool, Optional[str]]:
        """Deliver `ending` to the session `session_id` names, if that session is
        this machine or one in the tree below it: the walk of the direct call
        `end_host_invoke_in`, made on the owner between macrosteps. Answers
        whether it is, and the reason it was refused when it is and does not run
        that start: ``(False, None)`` when it is neither."""
        holder = self._session_in_tree(session_id)
        if holder is None:
            return False, None
        if holder._end_host_invoke(
            ending.processor_type,
            ending.invoke_id,
            ending.token,
            create_done_invoke_event_name(ending.invoke_id)
            if ending.done
            else f"{ERROR_INVOKE_PREFIX}{ending.invoke_id}",
            ending.data,
            ending.origin,
        ):
            return True, None
        return True, (
            f"session '{session_id}' is not running start {ending.token} of the "
            f"'{ending.processor_type}' invocation '{ending.invoke_id}': it was cancelled, "
            "has ended, or was started again since"
        )

    def _session_in_tree(self, session_id: str) -> Optional["Engine[Any, Any]"]:
        """The running session `session_id` names in the tree this machine is
        the root of: this machine, or a child session at any depth below it.
        ``None`` when the tree holds none: never started, or ended. The walk a
        direct call made on the owner reaches its session by; a post that names a
        session finds it in the tree's directory instead (`EngineInbox.post`)."""
        if session_id == self._session_id:
            return self
        for invoke in self._active_invokes.values():
            child = getattr(invoke, "child", None)
            if not isinstance(child, Engine):
                continue
            found = child._session_in_tree(session_id)
            if found is not None:
                return found
        return None

    def end_host_invoke_in(self, session_id: str, ending: HostInvokeEnding) -> None:
        """End a host-run invocation of the session `session_id`, this one or one
        below it at any depth, reached by its id as a send to a child session is.
        The session's queue takes ``done.invoke`` or ``error.invoke`` as
        `complete_host_invoke` and `fail_host_invoke` raise them; a child takes it
        when its parent next drives it.

        Raises `StateRefusal` saying which when no session of that id runs in the
        tree, or that session is not running that start of the invocation
        (cancelled, ended, or started again since). Nothing is raised then.

        An owner-thread operation; another thread posts an
        `InboxHostInvokeEnding` naming the session to `inbox` instead."""
        routed, refusal = self.route_host_invoke_end(session_id, ending)
        if not routed:
            raise StateRefusal(
                f"no session '{session_id}' runs in this tree: it was never started, or it has ended"
            )
        if refusal is not None:
            raise StateRefusal(refusal)

    def complete_host_invoke_in(
        self,
        session_id: str,
        processor_type: str,
        invoke_id: str,
        token: int,
        done_data: str = "",
        origin: Optional[EventOrigin] = None,
    ) -> None:
        """`end_host_invoke_in` for a completion: ``done.invoke.<invoke_id>`` with
        `done_data` as ``_event.data``, in the session `session_id` names. What a
        host that serves the whole tree calls with the session id and token the
        request carried. `origin` is what `complete_host_invoke` takes.

        An owner-thread operation; another thread posts an
        `InboxHostInvokeEnding` naming the session to `inbox` instead."""
        self.end_host_invoke_in(
            session_id,
            HostInvokeEnding(processor_type, invoke_id, token, True, done_data, origin),
        )

    def fail_host_invoke_in(
        self,
        session_id: str,
        processor_type: str,
        invoke_id: str,
        token: int,
        error_data: str = "",
        origin: Optional[EventOrigin] = None,
    ) -> None:
        """`end_host_invoke_in` for a failure: ``error.invoke.<invoke_id>`` with
        `error_data` as ``_event.data``. An owner-thread operation, posted from
        another thread as `complete_host_invoke_in` is."""
        self.end_host_invoke_in(
            session_id,
            HostInvokeEnding(processor_type, invoke_id, token, False, error_data, origin),
        )

    def perform_host_invoke(self, request: HostInvokeRequest) -> bool:
        """W3C SCXML 6.4.1 — start a host-run invocation, reporting whether
        anything ran.

        `False` means no invoker was registered, which the generated site
        turns into `error.execution` — an invoke nobody ran is the same fact
        whether the type was undeclared or the handler was never wired up.

        A started invocation is RECORDED here: "is this one still running?"
        is the question both the cancel path and a completion have to answer,
        and answering it in each backend's template would be the same
        bookkeeping written once per language. The token is assigned and
        recorded BEFORE the handler runs, so a handler that completes
        synchronously completes an invocation the engine already knows is
        running.

        W3C SCXML 6.4: a completion the host reports NOW takes the same door
        as one it reports later, `complete_host_invoke`, so the two cannot
        disagree about whether the invocation is over. The engine never
        synthesises a completion the host did not report.

        A ``_sce_deadline_ms`` param is the engine's, not the host's: it is
        taken out of the request and armed with the start. A value that is not
        a whole number of milliseconds raises `error.execution` and starts
        nothing — an argument of the element that cannot be evaluated
        (§scxml-6.4.1) — and the call answers `True` because the report has
        been made; `False` is kept for "no invoker ran it", which is asked
        first because it is the prior fact."""
        handler = self._invoker_for(request.processor_type)
        if handler is None:
            return False
        try:
            deadline_ms = self._take_host_invoke_deadline(request)
        except ValueError as unreadable:
            event = self._policy.get_event_from_name("error.execution")
            if event is not None:
                self.raise_internal(
                    event,
                    platform_error(
                        ErrorReason.PARAM_UNFIT,
                        f"<invoke type='{request.processor_type}' "
                        f"id='{request.invoke_id}'>: {unreadable}",
                    ),
                )
            return True
        self._start_host_invoke(
            handler, request, None if deadline_ms is None else self._now_us + deadline_ms * 1000
        )
        return True

    def _start_host_invoke(
        self,
        handler: HostInvokeHandler,
        request: HostInvokeRequest,
        deadline_at_us: Optional[int],
    ) -> None:
        """The start itself, once the invoker is known and the deadline, if there
        is one, is the moment of this engine's clock it comes due: the token is
        assigned and the run recorded before the handler is asked, so a handler
        that completes at once completes a run the engine already knows. A restore
        starts an invocation again through here, with the deadline it had left (SCE
        Accepted Subset §2.15).

        A start the document makes is numbered on from the count of its
        ``<invoke>``; a restart keeps the number the saved state gave it, whose
        count the restore carried on, since it repeats that start rather than
        making another (docs/adr/0107, D4)."""
        token = self._next_host_invoke_token
        self._next_host_invoke_token += 1
        request.token = token
        if not request.restarted:
            count = self._host_invoke_starts.get(request.invoke_id, 0) + 1
            self._host_invoke_starts[request.invoke_id] = count
            request.start = count
        # docs/adr/0045: the session that starts it, which the host may serve or
        # refuse it by, and names again to end it.
        request.session_id = self._session_id
        # docs/adr/0150, D6: and its root's incarnation, which the host keys the
        # invocation by with it.
        request.incarnation = self._incarnation
        # What a save writes is the request as the host was handed it, so the run
        # keeps its own copy of the parameters the host may go on to change.
        kept = dataclasses.replace(
            request, params={name: list(values) for name, values in request.params.items()}
        )
        key = (request.processor_type, request.invoke_id)
        self._started_host_invokes[key] = _StartedHostInvoke(token, kept)
        if deadline_at_us is not None:
            self._scheduler.schedule(
                deadline_at_us,
                "",
                None,
                "",
                host_invoke_deadline=HostInvokeDeadline(
                    processor_type=request.processor_type,
                    invoke_id=request.invoke_id,
                    token=token,
                ),
            )
        response = handler(HostInvokeEvent(start=request))
        if response is not None and response.refusal is not None:
            # §scxml-6.4.1: the host could not start it, so it never
            # started — taken back out of the running set with its deadline
            # dropped, and the element's error raised with what the host said.
            del self._started_host_invokes[key]
            self._scheduler.drop_host_invoke_deadline(token)
            event = self._policy.get_event_from_name("error.execution")
            if event is not None:
                # The host's refusal is the event's data as the host wrote it:
                # the host owns the shape of what it refuses with, as a peer
                # owns the status of its reply (docs/adr/0106 #111), so it is
                # not wrapped in a code of the engine's vocabulary.
                self.raise_internal(
                    event, EventMetadata(event_type="platform", data=response.refusal)
                )
            return
        if response is not None and response.done_data is not None:
            self.complete_host_invoke(
                request.processor_type, request.invoke_id, token, response.done_data
            )

    def rearm_host_invoke(
        self, request: HostInvokeRequest, deadline: str, at_us: int
    ) -> None:
        """A host-run invocation a saved state listed: it starts again, from
        `request`, at the top of the first macrostep the host drives. A restore
        calls this once per invocation, in the order the state lists them."""
        request.restarted = True
        self._restored_host_invokes.append(_RestoredHostInvoke(request, deadline, at_us))

    def _start_restored_host_invokes(self) -> None:
        """Start the invocations a restore re-armed, as the macrostep's start
        would start ones the document had just entered (§scxml-6.4).

        A deadline that came due while the machine was away ends the invocation
        without a start: the host is not asked to begin what it would be told to
        stop at once, and the document receives the ``error.invoke`` the deadline
        raises. An invoker that is not registered by now is the same error a
        document's own start gets."""
        if not self._restored_host_invokes:
            return
        restored, self._restored_host_invokes = self._restored_host_invokes, []
        for host in restored:
            invoke_id = host.request.invoke_id
            # A request SCE sends on the document's behalf (a Mesh request) may
            # already have reached its peer, which would act on it twice if it were
            # sent again, and the router that carried it is gone with the process
            # that saved it. It is not started: the document is told the call was
            # interrupted, and sends a new one if it means to ask again.
            if host.deadline == RESTORED_DEADLINE_PASSED:
                self._raise_host_invoke_failure(invoke_id, "deadline")
            elif is_reserved_type(host.request.processor_type):
                self._raise_host_invoke_failure(invoke_id, "interrupted")
            else:
                handler = self._invoker_for(host.request.processor_type)
                if handler is None:
                    event = self._policy.get_event_from_name("error.execution")
                    if event is not None:
                        self.raise_internal(
                            event,
                            platform_error(
                                ErrorReason.PROCESSOR_UNREGISTERED,
                                "<invoke> names an invoker the host declared but never registered",
                            ),
                        )
                    continue
                self._start_host_invoke(
                    handler,
                    host.request,
                    host.at_us if host.deadline == RESTORED_DEADLINE_AT else None,
                )

    def _raise_host_invoke_failure(self, invoke_id: str, reason: str) -> None:
        """Tell the document a host-run invocation failed, as
        ``error.invoke.<id>`` with the reason as its data: ``"deadline"`` for a
        deadline that passed, ``"interrupted"`` when a restore found a call it must
        not send again. The JSON spelling of the string, as every other backend
        carries it: §scxml-B-2-8-1 reads data as JSON first, so a bare word would
        reach ``_event.data`` only through the fallback rung."""
        name = f"{ERROR_INVOKE_PREFIX}{invoke_id}"
        event = self._policy.resolve_event_by_name(name)
        if event is None:
            return
        self._enqueue_external(
            EventWithMetadata(
                event=event,
                metadata=EventMetadata(
                    event_type="external",
                    data=f'"{reason}"',
                    invoke_id=invoke_id,
                    # §scxml-5.10: `_event.name` is the specific name, whichever
                    # descriptor of the document (`error.invoke.<id>`,
                    # `error.invoke`, `error`) it was matched through.
                    name=name if self._policy.get_event_from_name(name) is None else "",
                ),
            )
        )

    def complete_host_invoke(
        self,
        processor_type: str,
        invoke_id: str,
        token: int,
        done_data: str,
        origin: Optional[EventOrigin] = None,
    ) -> bool:
        """W3C SCXML 6.4 — a host-run invocation finished; raise its
        ``done.invoke.<invoke_id>`` with `done_data` as ``_event.data``.

        `token` is the one the invocation's start request carried. The
        completion is accepted only while that start is still running, and
        accepting it ends the invocation, so it is accepted at most once and
        the state's exit no longer cancels it. Returns `False` — raising
        nothing — for a completion of an invocation that was cancelled,
        already completed, or restarted since (a stale token): W3C SCXML 6.4
        has the processor ignore what a cancelled process sends, and a
        restarted ``<invoke>`` is a different process under the same id.

        This is the only way a host-run invocation's ``done.invoke`` reaches
        the document. One raised through the ordinary external-event API
        skips the check above, so the engine refuses it.

        `origin` is the completion's ``_event.origin`` and ``_event.origintype``
        as one pair (W3C SCXML 5.10.1, docs/adr/0090), for a host whose
        invocation stands for another party it can name, in the host's own
        terms — as a Mesh router's ``sce:mesh-rpc`` stands for the peer that
        answered (``mesh://<peer>``). ``None`` for a host that names no party:
        both fields then read empty, and the engine fills in no type.

        An owner-thread operation: a host whose invocation finishes on a thread
        of its own posts an `InboxHostInvokeEnding` to `inbox` instead, and the
        owner applies it with this call at its next macrostep boundary."""
        return self._end_host_invoke(
            processor_type,
            invoke_id,
            token,
            create_done_invoke_event_name(invoke_id),
            done_data,
            origin,
        )

    def fail_host_invoke(
        self,
        processor_type: str,
        invoke_id: str,
        token: int,
        error_data: str,
        origin: Optional[EventOrigin] = None,
    ) -> bool:
        """W3C SCXML 6.4 — a host-run invocation failed; raise its
        ``error.invoke.<invoke_id>`` — or the generic ``error.invoke`` when the
        document names no specific one — with `error_data` as ``_event.data``.

        The same door as `complete_host_invoke`, and the same rules: accepted
        only while start `token` is still running, ending the invocation, so
        a run ends once — by success, failure or deadline, whichever comes
        first. Returns `False`, raising nothing, for an invocation that was
        cancelled, already ended, or restarted since. An owner-thread operation,
        posted from another thread as `complete_host_invoke` is."""
        return self._end_host_invoke(
            processor_type,
            invoke_id,
            token,
            f"{ERROR_INVOKE_PREFIX}{invoke_id}",
            error_data,
            origin,
        )

    def _end_host_invoke(
        self,
        processor_type: str,
        invoke_id: str,
        token: int,
        event_name: str,
        data: str,
        origin: Optional[EventOrigin],
    ) -> bool:
        """The one body behind a host-run invocation's completion and
        failure: the token check, the deadline drop, and the event."""
        key = (processor_type, invoke_id)
        running = self._started_host_invokes.get(key)
        if running is None or running.token != token:
            return False
        del self._started_host_invokes[key]
        self._scheduler.drop_host_invoke_deadline(token)
        # §scxml-5.10.1: the completion is an event of the invocation, so
        # `_event.invokeid` is the invocation's id — the one the event names
        # and the host was handed.
        self.send_external_by_name(
            event_name,
            data=data,
            invoke_id=invoke_id,
            origin=origin,
            host_invoke_token=token,
        )
        return True

    def refused_host_invoke_completions(self) -> int:
        """How many host-run invocations' ``done.invoke`` events the engine
        refused because they did not arrive through `complete_host_invoke`.

        A refusal is correct — such an event may be a cancelled run's late
        reply — and saying it happened is not optional: a host that raised
        its completion the old way and saw the document never move would
        otherwise have nothing to find."""
        return self._refused_host_invoke_completions

    def _refuses_host_invoke_completion(
        self, event_name: str, metadata: EventMetadata
    ) -> bool:
        """W3C SCXML 6.4 — whether an event named `event_name` is a host-run
        invocation's ``done.invoke`` that did not come through
        `complete_host_invoke`. Counts the refusal when it is."""
        if metadata.host_invoke_token is not None:
            return False
        if not is_host_invoke_completion(
            event_name, metadata.invoke_id, self._policy.host_invoke_ids()
        ):
            return False
        self._refused_host_invoke_completions += 1
        return True

    def cancel_host_invoke(self, processor_type: str, invoke_id: str) -> bool:
        """W3C SCXML 6.4 — stop a host-run invocation whose state has exited.

        Unconditional from the emitted exit chain; the engine knows whether
        the invocation is still running and stays silent when it never
        started or already completed."""
        # One a restore re-armed and has not started again was never started by
        # this engine, so there is nothing to tell the host to stop; it is dropped,
        # so it is never started.
        self._restored_host_invokes = [
            restored
            for restored in self._restored_host_invokes
            if not (
                restored.request.processor_type == processor_type
                and restored.request.invoke_id == invoke_id
            )
        ]
        key = (processor_type, invoke_id)
        started = self._started_host_invokes.pop(key, None)
        if started is None:
            return False
        self._scheduler.drop_host_invoke_deadline(started.token)
        return self._deliver_host_invoke_cancel(processor_type, invoke_id, started.token)

    def _deliver_host_invoke_cancel(
        self, processor_type: str, invoke_id: str, token: int
    ) -> bool:
        """Tell the host to stop start `token` of `invoke_id`."""
        handler = self._invoker_for(processor_type)
        if handler is None:
            return False
        handler(
            HostInvokeEvent(
                cancel=HostInvokeCancel(
                    processor_type=processor_type, invoke_id=invoke_id, token=token
                )
            )
        )
        return True

    def _expire_host_invoke(self, deadline: HostInvokeDeadline) -> None:
        """The deadline of a host-run invocation start came due. If that start
        is still running, end it: the host is told to stop, and the document
        receives ``error.invoke.<id>`` — or the generic ``error.invoke`` when it
        names no specific one — with ``_event.invokeid`` set and
        ``_event.data`` the string ``"deadline"``.

        Through the same door a completion takes, so exactly one of the two
        happens: a completion that arrives afterwards finds nothing, and a
        deadline that fires after a completion finds nothing either."""
        key = (deadline.processor_type, deadline.invoke_id)
        running = self._started_host_invokes.get(key)
        if running is None or running.token != deadline.token:
            return
        del self._started_host_invokes[key]
        if not self._deliver_host_invoke_cancel(
            deadline.processor_type, deadline.invoke_id, deadline.token
        ):
            return
        self._raise_host_invoke_failure(deadline.invoke_id, "deadline")

    @staticmethod
    def _take_host_invoke_deadline(request: HostInvokeRequest) -> Optional[int]:
        """Take ``_sce_deadline_ms`` out of `request`.

        ``None`` when the document gave none, the milliseconds for one value
        `parse_host_invoke_deadline_ms` reads, and `ValueError` naming what was
        written otherwise, including the name given twice."""
        values = request.params.pop(HOST_INVOKE_DEADLINE_PARAM, None)
        if values is None:
            return None
        if len(values) == 1:
            ms = parse_host_invoke_deadline_ms(values[0])
            if ms is not None:
                return ms
        raise ValueError(
            f"{HOST_INVOKE_DEADLINE_PARAM}={','.join(values)!r} "
            "is not a whole number of milliseconds"
        )

    # ── <send> / <cancel> / scheduler API (§scxml-6.2) ─────────

    def send_external_by_name(
        self,
        event_name: str,
        data: Any = "",
        sendid: str = "",
        invoke_id: str = "",
        origin: Optional[EventOrigin] = None,
        host_invoke_token: Optional[int] = None,
        sender: Optional[str] = None,
    ) -> None:
        """W3C SCXML 5.10 + 6.4 — enqueue an external event addressed by
        its wire name (`done.invoke.<id>`, `error.execution`, or any
        child-raised `<send target='#_parent'>` name). Unknown names
        drop silently; matches W3C 5.10.1 ("if no transition is enabled
        the event is lost"). Used by the runtime to lift child-raised
        events onto the parent's external queue with the originating
        invoke's metadata intact.

        `origin` is the pair the processor that delivers the event wrote, and
        `sender` the id of the session that sent it, written by the processor
        that delivered it from that session (the SCXML one for a local session,
        the Mesh transport for a remote child or parent) and `None` for any
        other sender (docs/adr/0090). A host that posts an event names its
        origin in its own terms, or none; nothing here fills one in.

        `host_invoke_token` is `complete_host_invoke`'s to set. A host-run
        invocation's ``done.invoke`` without it is refused here, by its wire
        name, before the dot-token fallback below could turn it into the
        generic ``done.invoke`` the dequeue check no longer recognises."""
        metadata = EventMetadata(
            send_id=sendid,
            event_type="external",
            data=data,
            invoke_id=invoke_id,
            origin=origin,
            sender=sender,
            host_invoke_token=host_invoke_token,
        )
        # §scxml-3.13 / 6.3.1 — a wire name like `done.invoke._invoke_0`
        # surfaces on a document that only declares the generic
        # `done.invoke` descriptor: the policy resolves it through its
        # dot-token prefixes, and token-prefix matching at the transition
        # layer then catches both forms uniformly.
        event = self._policy.resolve_event_by_name(event_name)
        if event is not None and self._policy.get_event_from_name(event_name) is None:
            # §scxml-5.10: the machine is told the name the event arrived
            # under, not the shorter descriptor it was matched through.
            metadata.name = event_name
        if not self._is_running:
            # Once the run is over the event is counted with the unseen ones,
            # as a typed one is (`_raise_external`), and as the Kotlin and Rust
            # engines count what arrives by name then: what the inbox held when
            # the run was stopped is applied as a direct call would be, and is
            # never lost unsaid (docs/adr/0084; docs/adr/0147, D1). A name no
            # event of the document takes is dropped, as it is while the run
            # goes on. The refusal of a host-run invocation's completion is the
            # dequeue's, and no dequeue follows.
            if event is not None:
                self._raise_external(event, metadata)
            return
        if self._refuses_host_invoke_completion(event_name, metadata):
            return
        if event is None:
            return
        self._enqueue_external(EventWithMetadata(event=event, metadata=metadata))

    def send_external(
        self,
        event: E,
        sendid: str = "",
        data: Any = "",
        origin: Optional[EventOrigin] = None,
    ) -> None:
        """W3C SCXML 6.2 — enqueue an external event the host posts, with no
        delay. Drained by the macrostep loop AFTER any pending internal events.
        Unlike `raise_internal`, this does NOT immediately drive the
        loop; it queues so that the current handler can finish first.
        `data` carries the event's payload (W3C SCXML 5.10).

        `origin` is the reply address the host names for the event, in its own
        terms (docs/adr/0090, section 2): its processor's type and the address
        a `<send>` of that type reaches the party at. ``None``, the default, is
        a host that names no party, and the event then reads ``_event.origin``
        and ``_event.origintype`` as ''; the engine does not fill in the SCXML
        processor's type for an event no session sent."""
        metadata = EventMetadata(
            send_id=sendid,
            event_type="external",
            data=data,
            origin=origin,
        )
        self._enqueue_external(EventWithMetadata(event=event, metadata=metadata))

    def sent_by_this_session(
        self, sendid: str = "", data: Any = "", name: str = ""
    ) -> EventMetadata:
        """W3C SCXML C.1 — the metadata of an external event this session sends
        through the SCXML Event I/O Processor, to itself, a child or a session
        it names: the pair that processor writes for this session
        (`io_processors.scxml_origin`), with this session as the event's
        sender (docs/adr/0090, section 2). The one place the pair is built for
        what this session sends, so an immediate, a delayed and a routed send
        cannot name their sender apart. `name` is the name the event was sent
        under when that is not its member's own (`arrival_name_of`)."""
        return EventMetadata(
            send_id=sendid,
            event_type="external",
            data=data,
            origin=io_processors.scxml_origin_of(self._session_id),
            sender=self._session_id or None,
            name=name,
        )

    def arrival_name_of(self, event: E, name: str) -> str:
        """§scxml-5.10 — what `EventMetadata.name` is for an event sent as
        `name` and delivered as `event`: empty when `event` is the document's
        own event of that name, so an event the document raises or sends
        carries no copy of a name its member already holds, and `name` when
        `resolve_event_by_name` had to cut it back to a shorter one or to the
        wildcard. A `<send eventexpr>` computes its name, so the generated send
        site asks."""
        return "" if self._policy.get_event_name(event) == name else name

    def send_to_self(
        self, event: E, sendid: str = "", data: Any = "", name: str = ""
    ) -> None:
        """W3C SCXML 6.2 + C.1 — a `<send>` this session addressed to itself.

        The event `send_external` enqueues, named by its sender: C.1 gives
        `_event.origin` one meaning for every event the SCXML Event I/O
        Processor delivers — the location the SENDER published, the address a
        reply goes back to — and a session sending to itself is such a sender.
        `send_external` carries what the host names because a host that injects
        an event is not this session. `name` is the name the event was sent
        under when that is not `event`'s own (`arrival_name_of`)."""
        metadata = self.sent_by_this_session(sendid, data, name)
        self._enqueue_external(EventWithMetadata(event=event, metadata=metadata))

    def deliver_to_child_session(
        self, child_session_id: str, event_name: str, data: Any = ""
    ) -> bool:
        """W3C SCXML C.1 — deliver an event addressed to a child's published
        location.

        Each invoked child owns a session id, and that id is what the child's
        `_ioprocessors` entry names, so a `<send>` whose target decodes to one
        of them is addressed to that child rather than to this machine. A
        `False` return means the address names no live child of ours and the
        event takes the normal external path — the routing half of C.1 is what
        makes the published location a usable target rather than a string that
        merely compares equal. The child is found by its session id, and the
        event carries this session's pair as its origin, so the child can answer
        it (docs/adr/0090, section 2).
        """
        if not child_session_id:
            return False
        for invoke in self._active_invokes.values():
            if invoke.session_id() == child_session_id and not invoke.is_done():
                invoke.forward_event(event_name, self.sent_by_this_session(data=data))
                return True
        return False

    def schedule_send(
        self, event: E, delay_us: int, sendid: str = "", data: Any = "", name: str = ""
    ) -> None:
        """W3C SCXML 6.2 — schedule `event` for delivery `delay_us`
        microseconds after the current virtual time. Callers later move time
        forward via `advance_time_us(...)`; the scheduler is then drained into the
        external queue. `data` is preserved across the scheduler delay
        and surfaces on `_event.data` when the event is delivered, and so is
        `name`, the name the event was sent under when that is not its own."""
        if delay_us <= 0:
            self.send_to_self(event, sendid, data, name)
            return
        self._scheduler.schedule(self._now_us + delay_us, sendid, event, data, name=name)

    def schedule_routed_send(
        self,
        event: Optional[E],
        delay_us: int,
        sendid: str,
        data: Any,
        kind: str,
        event_name: str = "",
        invoke_id: str = "",
    ) -> None:
        """W3C SCXML 6.2 — schedule a delayed send whose target is not this
        session's own external queue.

        A delay postpones a send; it does not change where the send goes. The
        generated send site resolves the target when the send is made and
        names it here — `kind` ``"internal"``, ``"invocation"`` (with
        `invoke_id`) or ``"parent"`` — so the delivery at the end of the delay
        reaches it. It shares the queue with every other delayed send, which
        is what lets one `<cancel sendid>` (W3C SCXML 6.3) reach it.

        `event` is this machine's own event, used for the internal queue; a
        child or a parent resolves `event_name`. For the internal queue
        `event_name` is the name the event was sent under, which is
        `_event.name` there when `event` is not called that (§scxml-5.10)."""
        route = ScheduledRoute(kind=kind, event_name=event_name, invoke_id=invoke_id)
        if delay_us <= 0:
            self._deliver_routed(event, sendid, data, route)
            return
        self._scheduler.schedule(
            self._now_us + delay_us, sendid, event, data, route=route
        )

    def _deliver_routed(
        self,
        event: Optional[E],
        sendid: str,
        data: Any,
        route: ScheduledRoute,
        rests_on: Tuple[str, ...] = (),
    ) -> None:
        """W3C SCXML 6.2 + C.1 — deliver a delayed send whose wait is over to
        the target it named.

        "If the SCXML Processor cannot dispatch the event to the target, it
        MUST place the error error.communication on the internal event queue
        of the session that attempted to send the event." For a delayed send
        the dispatch is this delivery, so an invocation that has ended in the
        meantime is reported here, not when the send was made. That refusal is
        a failure of the send's ROUTE, so it carries `rests_on`, the open
        questions the route rested on when the send was made."""
        if self._deliver_routed_now(event, sendid, data, route):
            return
        communication_error = self._policy.get_event_from_name("error.communication")
        if communication_error is not None:
            self.raise_internal(
                communication_error,
                platform_error(
                    ErrorReason.TARGET_UNREACHABLE,
                    "<send> named a target that was no longer there when its delay elapsed",
                    send_id=sendid,
                ),
                rests_on=rests_on,
            )

    def _deliver_routed_now(
        self, event: Optional[E], sendid: str, data: Any, route: ScheduledRoute
    ) -> bool:
        """W3C SCXML 6.2.4 + C.1 — deliver a send to the target a route names,
        now: the one delivery a send made at once and a delayed send whose wait
        is over both go through (a delay postpones a send, it does not change
        where it goes). Answers whether the target was there to take it."""
        if route.kind == "internal":
            if event is not None:
                name = self.arrival_name_of(event, route.event_name) if route.event_name else ""
                self.raise_internal(event, EventMetadata(send_id=sendid, data=data, name=name))
            return True
        if route.kind == "parent":
            parent_queue = self._policy._parent_queue
            if parent_queue is None:
                return False
            parent_queue.append((route.event_name, data))
            return True
        if route.kind == "session":
            return self.deliver_to_child_session(route.session_id, route.event_name, data)
        invoke = self._active_invokes.get(route.invoke_id)
        if invoke is not None and not invoke.is_done():
            invoke.forward_event(route.event_name, self.sent_by_this_session(sendid, data))
            return True
        return False

    def send_to_target(
        self,
        event: Optional[E],
        event_name: str,
        target: str,
        delay_us: int,
        sendid: str,
        data: Any,
        rests_on: Tuple[str, ...] = (),
    ) -> str:
        """W3C SCXML 6.2.4 + C.1 — send to a target value read at run time.

        A `targetexpr` is a target: whatever value it yields is routed as the
        same value written in `target` is — `send.classify_target` reads it,
        the table C++ `SendHelper::classifyTarget` holds — sent at once or,
        with a positive `delay_us`, from the scheduler through
        `_deliver_routed` when it comes due. An invocation or a session the
        value names that is not running now is reported now; one that ends
        while a delayed send waits is reported when it comes due.

        Answers ``"sent"``, ``"unsupported"`` (the caller raises
        error.execution) or ``"unreachable"`` (error.communication). `event`
        is this machine's spelling of the event, for its own queues; a child
        or a parent resolves `event_name`. `rests_on` is the open questions the
        route rests on: kept with a delayed send, so the refusal made when its
        wait is over can name them (the caller names them for one made now)."""
        kind, address = send_module.classify_target(target, self._session_id)
        if kind in (send_module.TARGET_UNSUPPORTED, send_module.TARGET_MESH):
            return "unsupported"
        if kind == send_module.TARGET_UNREACHABLE:
            return "unreachable"
        if kind == send_module.TARGET_SELF:
            if event is not None:
                name = self.arrival_name_of(event, event_name)
                if delay_us > 0:
                    self.schedule_send(event, delay_us, sendid, data, name)
                else:
                    self.send_to_self(event, sendid, data, name)
            return "sent"
        if kind == send_module.TARGET_INVOCATION:
            invoke = self._active_invokes.get(address)
            if invoke is None or invoke.is_done():
                return "unreachable"
            route = ScheduledRoute(kind="invocation", event_name=event_name, invoke_id=address)
        elif kind == send_module.TARGET_SESSION and address == self._parent_session_id:
            # §scxml-C-1: the location the session that invoked this one
            # publishes is a target, as `#_parent` is: the address a reply to
            # an event the parent sent goes to (docs/adr/0090).
            if self._policy._parent_queue is None:
                return "unreachable"
            route = ScheduledRoute(kind="parent", event_name=event_name)
        elif kind == send_module.TARGET_SESSION:
            if not any(
                i.session_id() == address and not i.is_done()
                for i in self._active_invokes.values()
            ):
                return "unreachable"
            route = ScheduledRoute(kind="session", event_name=event_name, session_id=address)
        elif kind == send_module.TARGET_PARENT:
            # §scxml-C-1: a session nothing invoked has no parent to
            # reach, delayed or not.
            if self._policy._parent_queue is None:
                return "unreachable"
            route = ScheduledRoute(kind="parent", event_name=event_name)
        else:
            route = ScheduledRoute(kind="internal", event_name=event_name)
        if delay_us > 0:
            self._scheduler.schedule(
                self._now_us + delay_us, sendid, event, data, route=route, rests_on=rests_on
            )
            return "sent"
        return "sent" if self._deliver_routed_now(event, sendid, data, route) else "unreachable"

    def schedule_host_send(
        self,
        request: HostSendRequest,
        delay_us: int,
        sendid: str = "",
        rests_on: Tuple[str, ...] = (),
    ) -> None:
        """W3C SCXML 6.2.4 + 6.2.5 — arm a host-served `<send delay>`, to
        be performed when the delay elapses.

        The delayed twin of `perform_host_send`, called by the generated
        send site in its place when the document wrote a delay. W3C SCXML
        6.2.4 makes the wait a property of the send and not of the
        processor it named, so the two differ in WHEN the act happens and
        in nothing else — including the W3C SCXML 6.2 report owed when
        nobody performs it, which the scheduler drain makes at the
        deadline.

        The act lands in the same queue as `schedule_send`, so
        `cancel_send` drops it (W3C SCXML 6.3) and
        `time_until_next_scheduled_us` counts it.

        A non-positive delay is performed at once, matching
        `schedule_send`: a `delay="0s"` is not a deferral and the
        document must not need a tick to see it.

        `rests_on` is the open questions the send's route rests on, for the
        refusal this makes when nobody performs the act: it is a failure of the
        route, made now or when the wait is over."""
        if delay_us <= 0:
            self._perform_deferred_host_send(request, rests_on)
            return
        self._scheduler.schedule(
            self._now_us + delay_us, sendid, None, "", host_send=request, rests_on=rests_on
        )

    def schedule_http_send(
        self,
        target: str,
        event_name: str,
        content: str,
        params: Dict[str, List[str]],
        delay_us: int,
        sendid: str = "",
    ) -> None:
        """W3C SCXML C.2 + 6.2.4 — dispatch a BasicHTTP send once its delay
        has elapsed.

        A delay is a property of the send and not of the processor it
        named, so a delayed BasicHTTP send waits in the queue every delayed
        send does: one deadline order, one `cancel_send` path (W3C SCXML
        6.3), one `time_until_next_scheduled_us` answer. Its entry is the
        host-served shape carrying the BasicHTTP type, and the deadline
        performs the POST through `perform_http_send`.

        A non-positive delay is performed at once, like `schedule_send`: a
        `delay="0s"` is not a deferral and the document must not need a
        tick to see it."""
        if delay_us <= 0:
            self.perform_http_send(target, event_name, content, params, sendid)
            return
        self.schedule_host_send(
            HostSendRequest(
                processor_type=BASIC_HTTP_EVENT_PROCESSOR_URI,
                event_name=event_name,
                target=target,
                content=content,
                params=params,
                send_id=sendid,
            ),
            delay_us,
            sendid,
        )

    def _perform_deferred_host_send(
        self, request: HostSendRequest, rests_on: Tuple[str, ...] = ()
    ) -> None:
        """W3C SCXML 6.2 + 6.2.4 — perform a host-served send whose delay
        has elapsed, and report it if nobody did.

        The immediate path raises `error.execution` at the send site,
        which knows the document's event enum by name. A deferred one
        cannot: that site returned when the send was armed, so the engine
        owes the report — and it can make it, because
        `get_event_from_name` is the same lookup `perform_host_send`
        already uses to turn a handler's replies into events. A document
        that declares no `error.execution` transition resolves nothing and
        nothing is raised, which is what the generated site's own template
        guard does.

        Without this, a wiring mistake on a delayed send is perfect
        silence: the act never happens, nothing says so, and the document
        goes on waiting for a reply that has nobody left to come from."""
        # §scxml-C-2 + 6.2.4 — a delayed BasicHTTP send waits in this
        # queue as a host-served one does, and its deadline performs the
        # POST the immediate send would have made, through the same
        # callback, so the reply it draws comes back as it does from an
        # immediate one.
        if request.processor_type == BASIC_HTTP_EVENT_PROCESSOR_URI:
            self.perform_http_send(
                request.target,
                request.event_name,
                request.content,
                request.params,
                request.send_id,
            )
            return
        if self.perform_host_send(request) is not None:
            return
        if self.has_event_processor(request.processor_type):
            return
        event = self._policy.get_event_from_name("error.execution")
        if event is None:
            return
        # The same queue and the same classification the immediate site
        # uses: §scxml-6.2 puts a send's own failure on the INTERNAL
        # queue, and a consumer must not have to know whether the send it
        # wrote carried a delay. §scxml-6.2.4 / §scxml-5.10 (test 332): the
        # error event MUST carry the sendid, and a deferred send always has
        # one — the scheduler needed it to be cancellable.
        self.raise_internal(
            event,
            platform_error(
                ErrorReason.PROCESSOR_UNREGISTERED,
                f"<send type='{request.processor_type}'> names a processor the host "
                "declared but never registered",
                send_id=request.send_id,
            ),
            rests_on=rests_on,
        )

    def cancel_send(self, sendid: str) -> None:
        """W3C SCXML 6.2.2 — drop a previously scheduled `<send>` by id.
        No-op on empty sendid (matches W3C: cancel requires an id)."""
        self._scheduler.cancel(sendid)

    def advance_time(self, ms: int) -> None:
        """`advance_time_us` by `ms` whole milliseconds, for a host whose
        steps are counted in them."""
        if ms < 0:
            raise ValueError("advance_time requires a non-negative delta")
        self.advance_time_us(ms * 1000)

    def advance_time_us(self, us: int) -> None:
        """Move virtual time forward by `us` microseconds and drain every
        scheduled event whose deadline has now passed. The drained
        events go onto the external queue and the macrostep loop runs
        until stable. Active invoke children are also ticked: their
        schedulers share the parent's virtual-time progression so a
        child `<send delay>` fires at the same absolute time on both
        sides."""
        if us < 0:
            raise ValueError("advance_time_us requires a non-negative delta")
        # The host-run invocations a restore re-armed start at the top of the first
        # macrostep the host drives, before this clock moves, so the deadline each
        # kept is armed against the moment it was worked out for.
        self._start_restored_host_invokes()
        self._now_us += us
        # docs/adr/0172, D2 and D3: the move is one turn at the moment the clock
        # moved to, whose sample every macrostep it runs reads.
        opened = self._begin_turn()
        try:
            # §scxml-6.4 — propagate the time delta to every active
            # child so its scheduler stays in lock-step with the parent's
            # virtual clock. Done BEFORE draining the parent scheduler so
            # any child-raised `<send target="#_parent">` lands in the
            # parent's external queue on the same tick the parent processes
            # its own schedules.
            self._drive_active_children(us)
            # §scxml-6.2 — dispatch the due events one macrostep apart rather
            # than appending them together. `<cancel>` drops an event that has
            # not been delivered yet, and a step that jumped over several
            # deadlines holds several: appending them all first makes every
            # later one undroppable before the earlier one's transitions have
            # run. On this virtual clock the host's step size alone decided it,
            # so the same document reached a state it forbids at
            # `advance_time(250)` and not at `advance_time(150)` (measured
            # 2026-08-19).
            while True:
                entry = self._scheduler.pop_due(self._now_us)
                if entry is None:
                    break
                if entry.host_send is not None:
                    # §scxml-6.2.4: the wait is over, so now the act happens.
                    # Everything the immediate send site does happens here
                    # instead — including reporting an act nobody performed,
                    # which that site cannot do for a deferred send because it
                    # returned long before the deadline.
                    self._perform_deferred_host_send(entry.host_send, entry.rests_on)
                elif entry.host_invoke_deadline is not None:
                    self._expire_host_invoke(entry.host_invoke_deadline)
                elif entry.route is not None:
                    # §scxml-6.2: to the target the send named when it was made.
                    self._deliver_routed(
                        entry.event, entry.sendid, entry.data, entry.route, entry.rests_on
                    )
                else:
                    # §scxml-C-1: scheduler drain is the SCXML processor's
                    # delayed-delivery path for a `<send>` this session addressed
                    # to itself — its origin and sender are send_to_self's, since
                    # waiting must not cost the event its sender.
                    metadata = self.sent_by_this_session(entry.sendid, entry.data, entry.name)
                    self._enqueue_external(
                        EventWithMetadata(event=entry.event, metadata=metadata)
                    )
                if not self._is_running or self._reached_final:
                    break
                self._run_main_event_loop()
                if not self._is_running or self._reached_final:
                    return
            # §scxml-6.2 — `_drive_active_children` and the scheduler
            # drain both append onto `_external_queue`; the parent's
            # macrostep must run whenever either produced an event so the
            # parent observes `done.invoke.<id>` and any child-raised
            # `<send target="#_parent">` on the same tick (test347, test236).
            if self._is_running and not self._reached_final:
                self._run_main_event_loop()
        finally:
            self._end_turn(opened)

    def time_until_next_scheduled_us(self) -> Optional[int]:
        """How far virtual time must move, in microseconds, for this
        machine's next scheduled event to come due. `0` means one is due
        now; `None` means the scheduler is empty and no clock movement is
        owed.

        `needs_event_scheduler()` tells a host *which* entry point to
        drive the machine with. This tells it *how far*, and a host that
        cannot ask has only one move left: pick a step size. That guess
        is not free — on this backend the host owns the clock outright,
        so a step coarser than the document's delays does not merely
        arrive late, it steps over deadlines the document distinguishes
        between. The generated W3C wrappers move time in fixed 50 ms
        steps for exactly this reason: nothing told them any better.

        ⚠ The session's OWN scheduler is not the whole answer. `advance_time`
        ticks every active invoke child by the same delta (W3C SCXML 6.4: a
        child `<send delay>` fires at the same absolute time on both sides), so
        a child's deadline is a deadline of this machine's clock too: a host that
        walks time by this answer and was told only the parent's stepped over the
        child's, and a child that re-arms a timer was dated from the end of the
        move. Measured 2026-10-02: a child that speaks 400 ms after it starts, by
        two timers of 200, had spoken at 600 ms in three moves of 200 and had not
        in one move of 600. The answer is the nearest of the session's own and
        each unfinished child's (a child's own children included, since it asks the
        same question).

        A restore that re-armed a host-run invocation owes the machine a tick
        before any clock does: the invocation starts at the top of the first
        macrostep and the deadline it keeps is armed there, so until that tick the
        scheduler holds nothing to wait for and a host asleep on this answer would
        never drive the machine at all. That is now.

        So is a post the inbox holds (docs/adr/0084): it is applied at the next
        macrostep boundary the host drives, and a host that sleeps on this answer
        without a waker would otherwise sleep past it."""
        if self._restored_host_invokes:
            return 0
        if self._inbox_state.holds_posts():
            return 0
        soonest: Optional[int] = None
        next_due = self._scheduler.peek_next_due_us()
        if next_due is not None:
            soonest = max(0, next_due - self._now_us)
        for invoke in self._active_invokes.values():
            if invoke.is_done():
                continue
            child = getattr(invoke, "child", None)
            ask = getattr(child, "time_until_next_scheduled_us", None)
            if ask is None:
                continue
            due = ask()
            if due is not None and (soonest is None or due < soonest):
                soonest = due
        return soonest

    def time_until_next_scheduled_ms(self) -> Optional[int]:
        """`time_until_next_scheduled_us` in whole milliseconds, for a host
        whose steps are counted in them: a wait that is no whole number of
        milliseconds is rounded up, so a host that moves the clock this far
        reaches the deadline, never stops short of it."""
        due = self.time_until_next_scheduled_us()
        return None if due is None else -(-due // 1000)

    @property
    def now_us(self) -> int:
        """Current virtual time in microseconds since engine construction."""
        return self._now_us

    @property
    def now_ms(self) -> int:
        """Current virtual time in the whole milliseconds that have passed
        since engine construction: `now_us` rounded down."""
        return self._now_us // 1000

    def _next_auto_sendid(self) -> str:
        """Generate a deterministic sendid for `<send>` actions that did
        not specify an explicit `id`."""
        self._auto_send_seq += 1
        return f"_auto_send_{self._auto_send_seq}"

    # ── Microstep / macrostep core ────────────────────────────────

    def _run_main_event_loop(self) -> None:
        """The outer loop, and the only place the public entry points express
        macrostep semantics.

        Appendix D names the external queue exactly once per iteration and
        it is *after* ``invoke(inv)``::

            while running:
                while running and not macrostepDone:   # eventless + internal only
                    ... selectEventlessTransitions() / internalQueue.dequeue() ...
                for state in statesToInvoke.sort(entryOrder):
                    for inv in state.invoke.sort(documentOrder):
                        invoke(inv)
                statesToInvoke.clear()
                if not internalQueue.isEmpty(): continue
                externalEvent = externalQueue.dequeue()

        Folding the external drain into the macrostep-completion loop
        instead is a different algorithm, not a shorter one. The invoked
        children do not exist yet while that drain runs, so everything
        ``<onentry>`` queued for this session on the way in is consumed with
        no ``autoforward`` child to receive it — and there is no later point
        at which it is delivered. One external event per iteration for the
        same reason: a state entered by event N's transition must have its
        invokes started before N+1 comes off the queue.

        One invocation of this loop takes at most `max_external_events_per_call`
        external events. Each iteration above ends a macrostep, so
        `MAX_MACROSTEP_MICROSTEPS` bounds none of this: a machine that sends
        itself an external event on every one never empties the queue, and this
        loop did not return. Past the budget the queue is left as it is and the
        invocation hands back, counted in `truncated_event_chains`. `advance_time`
        invokes this once per due scheduled entry, each with a budget of its own:
        see the comment on `MAX_EXTERNAL_EVENTS_PER_CALL`.
        """
        taken = 0
        while True:
            # §scxml-D-mainEventLoop: complete the macrostep on eventless
            # transitions and internal events alone.
            self._process_internal_queue()
            if not self._is_running or self._reached_final:
                # §scxml-D-mainEventLoop ends here, and whatever the host put
                # on the external queue ends with it. That is the clause; being
                # unable to say it happened is not. See
                # `unseen_external_events`. The inbox closes with a run that
                # ended, and what was posted before is applied first, so an
                # event posted to it is counted with the rest (docs/adr/0084).
                if self._reached_final:
                    self._close_inbox()
                self._record_unseen_external_events()
                # §scxml-D-exitInterpreter: the loop is over because the run
                # entered a top-level final, so every state still active is
                # exited now — before any parent is told the child is done.
                if self._reached_final:
                    self._exit_interpreter()
                return
            # §scxml-6.4: invokes for states entered during this macrostep.
            self._start_pending_invokes()
            # The host-run invocations a restore re-armed start as the ones the
            # document just entered do (SCE Accepted Subset §2.15), before the
            # external queue is touched.
            self._start_restored_host_invokes()
            # §scxml-6.4: what an invoked child sent this session is an
            # external event of this session the moment it is sent. A child
            # runs synchronously — when it starts, and when a `<send
            # target="#_<id>">` hands it an event — so its replies are waiting
            # in its parent-bound queue now. They used to be collected only by
            # `advance_time`, so a host driving the machine with `send_event`
            # alone never saw a child answer: the parent sat waiting on a reply
            # already sent. Collected here, without moving any clock, before
            # the external queue is read.
            self._drive_active_children(0)
            # §scxml-D-mainEventLoop: invoking may have raised internal error
            # events (and a child that completed during its own initialise may
            # already have raised `done.invoke`); handle them before touching
            # the external queue.
            #
            # Not when this macrostep was already stopped at the ceiling: the
            # queue is non-empty because the drain refused it, so looping back
            # is a spin that takes no microstep, says nothing, and never ends.
            # Falling through to the external dequeue instead is what keeps a
            # machine inside an endless chain reachable at all — the event that
            # rescues it is on that queue, and the clause's internal-first
            # priority would otherwise hold it behind a chain that never ends.
            if self._internal_queue and not self._macrostep_truncated:
                continue
            # docs/adr/0084: the macrostep is complete, and this is the point
            # before the external queue is consulted. What other threads posted
            # since the last drain is applied here, in the order the inbox took
            # it, so an event it carries joins the external queue behind what
            # this macrostep queued before it arrived (an event the macrostep
            # queued later drained the inbox first). Applying an input queues
            # external events only, so it leaves the internal queue as it found
            # it.
            self._drain_inbox()
            if not self._external_queue:
                return
            if taken >= self._max_external_events_per_call:
                self._truncated_event_chains += 1
                self._last_truncated_event = self._external_queue[0].event
                return
            taken += 1
            self._process_next_external_event()

    def _process_internal_queue(self) -> None:
        """Eventless transitions first, then one internal event, until neither
        is available."""
        # §scxml-D-selectEventlessTransitions: eventless transitions are
        # exhausted before an internal event is taken, and the pair repeats
        # until neither is available.
        while self._is_running and not self._reached_final:
            self._drain_eventless()
            if self._reached_final or not self._is_running:
                return
            if self._macrostep_truncated:
                # The eventless branch of this same macrostep ran out of
                # budget. Dequeuing now would hand the chain a second one.
                return
            if self._internal_queue and (
                self._macrostep_microsteps_taken == self._max_microsteps_per_macrostep
            ):
                # Work is still queued one microstep past the budget, so this
                # is the case the specification calls a macrostep that cannot
                # end. Refuse the microstep rather than take it: the event
                # stays on the queue, which is where the next macrostep will
                # find it, and the count says the configuration a host reads
                # now is not a stable one.
                self._record_truncated_macrostep()
                return
            if not self._internal_queue:
                # The queue emptied, so the chain — refused or merely finished
                # — is over. A machine whose next macrostep starts a new one
                # starts it from zero, and the count of what was refused stays
                # where the host reads it.
                self._error_cascade_depth = 0
                return
            # §scxml-3.12.2 — the processor raises `error.*` into this queue
            # and the clause says they "are ignored if no transition is found
            # that matches them". Ignoring them is the clause; staying silent
            # about it is not. `discarded_external_events` deliberately stops
            # at the external queue because an unmatched `<raise>` has both
            # ends inside the document — but the sender of an error event is
            # this engine, so that reasoning does not reach it. The host never
            # wrote the document, cannot see the failure in the configuration,
            # and is the only party able to act on it.
            #
            # The dispatch runs first and unconditionally: it is what processes
            # every internal event, and folding it into the condition below
            # would skip it for everything that is not an error.
            #
            # The door binds it, or the `error.execution` taken in its place; a
            # delivery refused with nothing to take in its place took no
            # microstep and moved nothing (docs/adr/0086, section 4.2).
            taken = self._admit(self._internal_queue.popleft())
            if taken is None:
                continue
            # docs/adr/0115, D4: the event taken off the internal queue is a
            # step, with the microstep it selects or none.
            trace = self._trace
            if trace is not None:
                trace.begin(StepKind.INTERNAL, self._taken_name(taken[0]), self._taken_data(taken[0]))
            self._answer_internal(taken[0])
            if trace is not None:
                self._trace_end(trace)

    def _admit(
        self, evt: EventWithMetadata[E]
    ) -> Optional[Tuple[EventWithMetadata[E], bool]]:
        """The door of an event just taken off a queue (docs/adr/0086, section
        4.2): bind its typed `_event.data` view, and answer the event the loop
        offers to the configuration and whether a door took it in a refused
        delivery's place.

        A delivery whose data does not fit its type is refused whole: it is
        never offered to the configuration, and the `error.execution` that
        carries the refusal is taken in its place. `None` is a delivery
        refused in a document that declares no `error.execution`: nothing is
        taken in its place. The verdict lives here rather than in each
        generated policy so every machine answers alike."""
        refusal = self._policy.lift_event_payload(evt.event, evt.metadata)
        if refusal is None:
            return evt, False
        # A document that declares no `error.execution` transition has nothing
        # to answer with: the delivery is refused all the same, and nothing is
        # taken in its place.
        error = self._policy.get_event_from_name("error.execution")
        if error is None:
            return None
        replacement = EventWithMetadata(
            event=error, metadata=platform_error(ErrorReason.PAYLOAD_REFUSED, refusal)
        )
        # The replacement carries no typed payload, so its own door clears the
        # view the refused delivery left half read.
        self._policy.lift_event_payload(replacement.event, replacement.metadata)
        return replacement, True

    def _answer_internal(self, evt: EventWithMetadata[E]) -> None:
        """Select for `evt`, taken off the internal queue or taken by a door in
        a refused delivery's place, take the microstep it selects, and count
        what became of it."""
        # An error raised from here on is raised *by an error handler*, which
        # is the one situation the engine cannot leave to the document: the
        # handler that failed is the same one that will answer the failure.
        # The flag is what `raise_internal` reads to tell that apart from a
        # first failure, and it is cleared before anything else can run so a
        # chain cannot be attributed to the wrong event.
        is_error = is_error_event(self._policy.get_event_name(evt.event))
        # What a send said its route rested on leaves with the error it
        # raised, answered or not: it is read below only for the error no
        # transition matched, and kept no longer than the event is queued.
        rests_on = (
            self._queued_route_failures.pop(evt.metadata.send_id, ())
            if is_error and self._queued_route_failures
            else ()
        )
        # The chain is not ended by the drain doing something else. An earlier
        # draft reset the depth on every non-error event, which reads as the
        # careful choice and is the opposite: a handler that raises its own
        # event before failing — a document that logs, then fails, which is
        # most of them — leaves the queue alternating `tick, error, tick,
        # error…`, and each `tick` put the ceiling back out of reach. The count
        # needs no such guard, because it only ever rises while an error
        # handler is running.
        self._handling_error_event = is_error
        selected = self._dispatch(evt)
        self._handling_error_event = False
        if selected:
            # Appendix D: the loop turn that selects nothing takes no
            # microstep, so it spends no budget. Only a turn that answered the
            # event moved the machine, and only those are what a ceiling on
            # microsteps can be counted in.
            self._macrostep_microsteps_taken += 1
        if not selected and is_error:
            self._unhandled_error_events += 1
            self._last_unhandled_error = evt.event
            self._last_unhandled_error_rests_on = rests_on

    def _process_next_external_event(self) -> None:
        """Take exactly one event off the external queue, run the preliminary
        ``<finalize>`` / autoforward step against it, then select transitions.

        Both preliminary steps key off *which queue the event came from*, not
        off the event's name or its ``_event.type`` classification: Appendix D
        applies them to `externalQueue.dequeue()`'s result and to nothing
        else, so expressing that as the caller is what makes it exact.
        """
        # §scxml-D-mainEventLoop — one external event per iteration of the
        # outer loop, taken after the macrostep has completed.
        evt = self._external_queue.popleft()
        # §scxml-6.4 — a host-run invocation's `done.invoke` counts only when
        # `complete_host_invoke` confirmed the invocation was still running
        # and stamped its token. Without the stamp it may be a cancelled run's
        # late reply, which the processor ignores — so it is refused here,
        # counted, and never reaches transition selection. Events enqueued by
        # wire name were judged at `send_external_by_name`; this catches the
        # typed paths.
        if self._refuses_host_invoke_completion(
            self._policy.get_event_name(evt.event), evt.metadata
        ):
            return
        # Taking an event off the external queue is where a macrostep begins,
        # so it is where the previous one's ceiling stops applying. A machine
        # left inside an endless chain gets a full budget for each event it
        # is given, and each refusal is counted separately — which is what
        # tells a host that spins once from one that spins on everything.
        #
        # Here and not at the entry to the loop above, which reads like the
        # more general boundary and is not one: a machine whose chain was
        # refused would spend a whole budget re-walking it before it ever
        # looked at the event the host sent to get it out. The refused events
        # stay queued either way — this is where the budget that drains them
        # comes back.
        self._macrostep_truncated = False
        self._macrostep_microsteps_taken = 0
        # The door comes first (docs/adr/0086, section 4.2): a delivery whose
        # data does not fit its type is refused whole. The `error.execution`
        # taken in its place is the engine's own error, so no `<finalize>` or
        # autoforward runs for it, and it is answered as one off the internal
        # queue is.
        taken = self._admit(evt)
        if taken is None:
            # Nothing is taken in its place, and it is not dropped unseen: it is
            # counted as a discarded external event, the hook every lane shares
            # for an external event that moved nothing (docs/adr/0086, section
            # 4.2).
            self._discarded_external_events += 1
            self._last_discarded_event = evt.event
            return
        evt, in_place = taken
        # docs/adr/0115, D4: the event taken off the external queue is a step,
        # with the microstep it selects or none. An `error.execution` a door
        # took in a refused delivery's place is that step's event, named by its
        # own name.
        trace = self._trace
        if trace is not None:
            trace.begin(StepKind.EXTERNAL, self._taken_name(evt), self._taken_data(evt))
        if in_place:
            self._answer_internal(evt)
        else:
            # §scxml-6.5 — `<finalize>` runs before transition selection for
            # events originating from invoked children, so the finalize body can
            # write child-derived values back into the parent datamodel that
            # subsequent guards then read.
            #
            # `_event` is bound here once, for both the finalize body and the
            # transition selection after it: §scxml-5.10 binds it when the
            # event is selected for processing, and `<finalize>` writes the
            # datamodel, not `_event`. The typed payload was lifted once, at the
            # door, whatever binds `_event` after it.
            already_bound = bool(evt.metadata.invoke_id)
            if already_bound:
                self._bind_current_event(evt)
                self._policy.execute_finalize_for_child_event(evt, self)
            # §scxml-6.4.1 — autoforward into every active child marked
            # `autoforward="true"`, before transition selection, so the child
            # observes the event in the same iteration the parent does.
            self._route_to_child(evt)
            # §scxml-3.1.2 — discarding an event no transition matched is the
            # rule; being unable to say so is not part of the rule. The host
            # that queued this event is the one party that cannot see the
            # outcome (a discard leaves the configuration exactly as a self
            # transition does) and the party that got the event wrong.
            # Counted for the external queue only: an internal `<raise>` that
            # matches nothing has both its ends inside the document.
            if not self._dispatch(evt, already_bound=already_bound):
                self._discarded_external_events += 1
                self._last_discarded_event = evt.event
        if trace is not None:
            self._trace_end(trace)

    def _record_truncated_macrostep(self) -> None:
        """Publish a macrostep this engine stopped short, from whichever branch
        of Appendix D's inner loop ran out of budget.

        One method, two callers, for the reason the budget is one number: a
        host reads a macrostep that did not reach a stable configuration, and
        the branch it died in is a detail of the document, not of the contract.
        Two copies of this would be two chances for one of them to stop setting
        the flag that keeps the same chain from being handed a second budget.

        No log line: this runtime has no logging surface at all, and the
        sibling engines' message is a convenience over the counter, not the
        signal. `truncated_macrosteps` is the signal, and it is readable here
        exactly as it is there.
        """
        self._truncated_macrosteps += 1
        self._last_truncated_macrostep_state = self.current_state
        self._macrostep_truncated = True

    def _drain_eventless(self) -> None:
        """W3C SCXML 3.13: fire all enabled eventless transitions until none
        remain, or until the macrostep's `MAX_MACROSTEP_MICROSTEPS` microsteps
        have been taken and the chain is still going — see
        `truncated_macrosteps` for why the ceiling is reported rather than
        merely applied."""
        if self._macrostep_truncated:
            # This macrostep was already stopped at the ceiling. Re-entering
            # the drain would hand the same chain a second budget, which is the
            # runaway the ceiling exists to refuse.
            return
        null_evt = self._policy.null_event()
        # Microsteps taken, not loop turns: the turn that finds nothing enabled
        # is how a macrostep ends, and counting it would spend the budget on
        # the proof that no budget was needed. The count lives on the engine
        # because the macrostep does — see `_macrostep_microsteps_taken`.
        while self._is_running and not self._reached_final:
            transitions = select_transitions(self._host, null_evt)
            if not transitions:
                # Nothing is enabled by NULL — the macrostep
                # reached the stable configuration the clause describes, and
                # nothing was refused however long the chain was.
                return
            if self._macrostep_microsteps_taken == self._max_microsteps_per_macrostep:
                # The chain is still going one microstep past the budget, so
                # this is the case the specification calls a macrostep that
                # cannot end. Refuse the microstep rather than take it, and
                # publish the refusal: the configuration left behind is not a
                # stable one and only this counter says so.
                self._record_truncated_macrostep()
                return
            # docs/adr/0115, D4: a microstep on eventless transitions is a step.
            trace = self._trace
            if trace is not None:
                trace.begin(StepKind.EVENTLESS)
            self._take_microstep(transitions)
            if trace is not None:
                self._trace_end(trace)
            self._macrostep_microsteps_taken += 1

    def _bind_current_event(self, evt: EventWithMetadata[E]) -> None:
        """§scxml-5.10 — bind `_event` for the event selected for processing,
        and keep its invokeid where a host-served `<send>` reads it."""
        self._policy.set_current_event(evt.event, evt.metadata)
        self.current_event_invoke_id = evt.metadata.invoke_id

    def _dispatch(self, evt: EventWithMetadata[E], already_bound: bool = False) -> bool:
        # §scxml-5.10 — bind `_event` into the datamodel before the
        # microstep so transition guards and action expressions can
        # read `_event.name`, `_event.data`, etc. Eventless transitions
        # do not update `_event` (handled separately in
        # `_drain_eventless`), matching W3C 5.10.2 which only refreshes
        # `_event` when the processor "selects an event for
        # processing". `already_bound` is the external dequeue saying it
        # bound this event itself, before `<finalize>` — once per event.
        if not already_bound:
            self._bind_current_event(evt)
        if self._observer is not None:
            self._observe("event", name=self._policy.get_event_name(evt.event))
        # §scxml-6.5 / 6.4.1 — the `<finalize>` and autoforward
        # preliminary steps belong to the external dequeue and run in
        # `_process_next_external_event`, which is the only caller that
        # can know the event came off that queue.
        transitions = select_transitions(self._host, evt.event)
        if not transitions:
            # §scxml-3.1.2 — "If no transition matches in any state, the
            # event is discarded." Reported rather than merely done, so
            # the external dequeue can count it; see
            # `discarded_external_events`.
            if self._observer is not None:
                self._observe("discarded", name=self._policy.get_event_name(evt.event))
            return False
        self._take_microstep(transitions)
        return True

    def _take_microstep(self, transitions: Sequence[EnabledTransition[S]]) -> None:
        """One microstep over the selected transitions, told to the observer first.

        The one place a selection is turned into a microstep, so a trace sees
        the eventless chain and the event-driven step alike and cannot miss one."""
        trace = self._trace
        if trace is not None:
            # docs/adr/0115, D4: the rows the step being told takes, in
            # selection order, by the pairs the observer is told.
            for chosen in transitions:
                trace.fired(self._policy.get_state_name(chosen.source), chosen.transition_index)
        if self._observer is not None:
            for chosen in transitions:
                self._observe(
                    "transition",
                    source=self._policy.get_state_name(chosen.source),
                    index=chosen.transition_index,
                    event=chosen.event,
                    targets=[self._target_name(target) for target in chosen.targets],
                    internal=chosen.is_internal,
                )
        microstep(self._host, transitions)

    def _target_name(self, target: EntryTarget) -> str:
        """A target token as the document wrote it: a state's name, or `history:<id>`."""
        if isinstance(target, StateTarget):
            return self._policy.get_state_name(target.state)
        return f"history:{target.history}"

    def set_observer(
        self, observer: Optional[Callable[[str, Dict[str, Any]], None]]
    ) -> None:
        """Attach a read-only tap on the run, or detach it with ``None``.

        ``observer(kind, fields)`` is called as things happen, in order:

        - ``"event"`` — an event is taken for processing (``name``);
        - ``"discarded"`` — no transition of any active state matched it (``name``);
        - ``"transition"`` — one was selected (``source``, ``index``, ``event`` as the
          document wrote it, ``targets``, ``internal``). ``source`` and ``index`` name
          its row of the emitted transition table (the row's ``from_state``, whose
          ``str`` is that name, and its ``index``), the pair every engine's transition
          observer names a transition by (docs/adr/0089); a run's set of pairs is the
          share of the table it took;
        - ``"exit"`` / ``"enter"`` — a state leaves / joins the configuration (``state``).

        A diagnostic and nothing more. It is given names and plain values and is never
        asked anything, so a machine with none attached does exactly what it did, and
        one with one attached reaches the same configurations and sends. It must not
        call back into the engine. An exception it raises is not swallowed: a trace
        that silently stopped would read as "nothing happened", which is the one thing
        it exists to tell apart.
        """
        self._observer = observer

    def _observe(self, kind: str, **fields: Any) -> None:
        if self._observer is not None:
            self._observer(kind, fields)

    def set_trace_port(self, port: TracePort) -> None:
        """Tell `port` each step this engine takes from now on, as the run
        trace format names the steps (docs/adr/0115, D4 and D8).

        `port(step)` is called once each step of Appendix D is over, in the
        order the run takes them, from inside the call that drove the engine
        (`initialize`, `send_event`, `advance_time`, `stop` and their
        siblings): the entry into the initial configuration, each microstep on
        eventless transitions, each event taken off the internal or the external
        queue with the microstep it selects (none when it selects nothing), and
        the exit of the interpreter. Each `TraceStep` holds the transitions it
        took, the states it exited and entered in order, and the configuration
        it left, or, for the exit, the top-level `<final>` the run ended in.
        The step is the port's to keep. `trace_port.RunTrace.push` is a port:
        it keeps what it is told and writes the file `sce-codegen formal
        traces` judges.

        Like the observer, a port reads and is never asked anything, so a run
        with one set is the run without, and it must not call back into the
        engine. Setting a port replaces the one set before.

        Each step also says the data the model holds (docs/adr/0156, D17): the
        variables it left, the data of the event it took, and the calls of the
        host it made, which the machine tells from now on as it hands each to
        its host (`StatePolicy.tell_trace_calls`)."""
        self._trace = Recorder(port)
        self._policy.tell_trace_calls(self._trace.called)

    def clear_trace_port(self) -> None:
        """Tell no trace port anything; the engine is then as it was before one
        was set, and the machine calls its host as it did."""
        self._trace = None
        self._policy.tell_trace_calls(None)

    def set_inbox_port(self, port: InboxPort) -> None:
        """Tell `port` each event the owner puts on the external queue and the
        close of the inbox from now on, each as two calls around it
        (`InboxPort`, docs/adr/0147, D3). A test that writes a run of the inbox
        as an inbox history sets one before the run and reads its clock in each
        call.

        A port reads and is never asked anything, so a run with one set is the
        run without, and it must not call back into the engine. Set it on the
        owner, or before the run starts. Setting a port replaces the one set
        before."""
        self._inbox_port = port

    def clear_inbox_port(self) -> None:
        """Tell no inbox port anything; the engine is then as it was before one
        was set."""
        self._inbox_port = None

    def _taken_name(self, evt: EventWithMetadata[E]) -> str:
        """The name `_event.name` holds while `evt` is taken: the one it
        arrived under, which is its member's own unless a door cut a longer one
        back to it or delivered it as the wildcard member."""
        return evt.metadata.name or self._policy.get_event_name(evt.event)

    def _taken_data(self, evt: EventWithMetadata[E]) -> Optional[str]:
        """The data a run trace says `evt` carried (docs/adr/0156, D17): what
        its delivery carried, of an event whose data the model gives a type,
        and `None` of every other."""
        if not self._policy.traces_event_data(evt.event):
            return None
        return said_data(evt.metadata.data)

    def _trace_end(self, trace: Recorder) -> None:
        """The step `trace` is telling is over: tell its port, with the
        configuration the step left in document order, or the top-level
        `<final>` the run ended in (docs/adr/0115, D4), and the variables it
        left, in the saved form (docs/adr/0156, D17)."""
        policy = self._policy
        configuration = [
            policy.get_state_name(state)
            for state in sorted(self._configuration, key=policy.get_document_order)
        ]
        ended = self._terminal_state
        trace.end(
            configuration,
            None if ended is None else policy.get_state_name(ended),
            policy.trace_datamodel(),
        )

    def _mark_root_final_if_top_level(self, final_state: S) -> None:
        """If a `<final>` at the top of the document is entered, the engine
        terminates (§scxml-D-enterStates: `running = false`). A `<final>`
        anywhere else raises `done.state` events from its entry instead, which
        the generated policy does.

        The states are not exited here: the microstep that entered the final
        is still running. The main event loop ends on the flag set here and
        runs `_exit_interpreter` then (test236: a child invoke's
        `<final><onexit><send target='#_parent'>` must reach the parent)."""
        parent = self._policy.get_parent(final_state)
        if parent is None:
            self._terminal_state = final_state
            self._is_running = False

    def _exit_interpreter(self) -> None:
        """Appendix D's exitInterpreter (§scxml-D-exitInterpreter): exit every
        state still in the configuration, innermost first, each as exitStates
        exits one — its `<onexit>`, then its invocations cancelled, then it
        leaves the configuration.

        Reached two ways, the two the procedure names: the main event loop
        ends because the run entered a top-level `<final>`, or the host stops
        a run that has not ended. The configuration it leaves is empty, so a
        second call exits nothing."""
        # docs/adr/0115, D4: the exit is a step of the run once, while states are
        # active. A later call, which exits nothing, is no step of Appendix D.
        trace = self._trace if self._configuration else None
        if trace is not None:
            trace.begin(StepKind.STOP)
        # `configuration.toList().sort(exitOrder)` — reverse document order.
        for state in sorted(
            self._configuration, key=self._policy.get_document_order, reverse=True
        ):
            if trace is not None:
                trace.exited(self._policy.get_state_name(state))
            self._policy.execute_exit_actions(state, self)
            self._policy.cancel_invokes_for_state(state, self)
            self._configuration.remove(state)
        self._is_running = False
        if trace is not None:
            self._trace_end(trace)

    # ── Invoke drivers ─────────────────────────────────────────

    def _start_pending_invokes(self) -> None:
        """W3C SCXML 6.4 — instantiate every invoke deferred during the
        current macrostep. The policy hook walks `_pending_invokes`,
        clears it, and inserts the resulting `Invoke` instances into
        `_active_invokes`. Children that complete during their own
        initialise raise `done.invoke.<id>` and any child-side
        `<send target='#_parent'>` onto the parent's external queue;
        `_run_main_event_loop` is the caller and picks them up on its
        next iteration."""
        if not self._pending_invokes:
            return
        self._policy.execute_pending_invokes(self)

    def _drive_active_children(self, us: int) -> None:
        """W3C SCXML 6.4 — tick every active child, propagating the
        same virtual-time delta the parent received so their schedulers
        stay synchronised, then promote any parent-bound events onto
        the parent's external queue. Children that reach their final
        configuration during this drive raise `done.invoke.<id>` once
        and stay in the active map (marked done) until the owning
        state exits and `cancel_invokes_for_state` removes them."""
        if not self._active_invokes:
            return
        # Iterate over a snapshot so cancellation during the loop
        # (e.g. parent transition triggered by a child-raised event)
        # cannot mutate the dict we are walking.
        for invoke_id, invoke in list(self._active_invokes.items()):
            already_done = invoke.is_done()
            if not already_done and us > 0:
                # Advance child clock to the parent's new wall time so
                # any child `<send delay>` due at this tick promotes
                # into the child's external queue.
                self._advance_child_time(invoke, us)
            invoke.tick()
            # The id its events carry: the one the start was made under for an
            # `<invoke>` that keeps it in an `idlocation`, the document's own
            # otherwise.
            carried_id = getattr(invoke, "event_invoke_id", "") or invoke_id
            for event_name, data in invoke.drain_events():
                self.send_external_by_name(
                    event_name,
                    data=data,
                    invoke_id=carried_id,
                    origin=invoke.origin(),
                    sender=invoke.session_id() or None,
                )
            # §scxml-6.3.1 — lift the child's terminal donedata onto
            # `done.invoke.<id>._event.data`. Gated on the persistent
            # `_done_invoke_emitted` map (not a local `was_done` snapshot)
            # so the event is raised exactly once even when the child
            # became done synchronously during a parent `<send target=
            # "#_<id>">` (its `forward_event` runs the child's macrostep
            # to completion before this driver is next entered).
            if invoke.is_done() and not self._done_invoke_emitted.get(invoke_id, False):
                self.send_external_by_name(
                    create_done_invoke_event_name(carried_id),
                    data=invoke.done_data() or "",
                    invoke_id=carried_id,
                )
                self._done_invoke_emitted[invoke_id] = True

    def _advance_child_time(self, invoke: Invoke[E], us: int) -> None:
        """Forward a virtual-time delta of `us` microseconds to a child
        engine if the underlying `Invoke` exposes one. `ScxmlInvoke.child`
        returns the wrapped child engine; HTTP / other invoke kinds don't
        carry their own clock so the call is skipped silently."""
        child = getattr(invoke, "child", None)
        if child is None:
            return
        advance = getattr(child, "advance_time_us", None)
        if advance is None:
            return
        advance(us)

    def _route_to_child(self, evt: EventWithMetadata[E]) -> None:
        """W3C SCXML 6.4.1 — autoforward an external event into every
        active child whose `<invoke autoforward="true"/>` requested it.
        Skips internally-raised events (W3C 6.4.6 explicitly forwards
        only externally-triggered ones) and platform `#_…` events."""
        if evt.metadata.event_type != "external":
            return
        if not self._active_invokes:
            return
        # §scxml-5.10: under the name the event arrived under, which is the
        # member's own unless a door cut a longer one back to it or delivered it
        # as the wildcard member.
        name = self._taken_name(evt)
        if not name:
            return
        # §scxml-6.4 requires an exact copy, so the whole metadata goes
        # with the name — the child must see the same `_event.data`,
        # `_event.origin`, `_event.sendid` and `_event.invokeid` the parent saw.
        self._policy.forward_to_autoforward_children(name, evt.metadata, self)



class _MicrostepHost(Generic[S, E]):
    """An `Engine` as Appendix D's procedures read and drive it — the
    `microstep.Document` and `microstep.Run` of that module.

    Structure comes from the policy's tables; the run-time half — the
    configuration, what each `<history>` recorded — from the engine. What
    exiting and entering a state DO is here too, and it is the only place:
    `microstep` decides WHICH states, in which order, and this does each one.
    """

    def __init__(self, engine: "Engine[S, E]") -> None:
        self._engine = engine
        self._policy = engine._policy

    # ── microstep.Document ────────────────────────────────────────

    def parent_of(self, state: S) -> Optional[S]:
        return self._policy.get_parent(state)

    def is_compound(self, state: S) -> bool:
        return self._policy.is_compound_state(state)

    def is_parallel(self, state: S) -> bool:
        return self._policy.is_parallel_state(state)

    def is_final(self, state: S) -> bool:
        return self._policy.is_final_state(state)

    def child_states(self, state: S) -> Sequence[S]:
        return self._policy.get_child_states(state)

    def initial_targets(self, state: S) -> Sequence[EntryTarget]:
        return self._policy.get_initial_targets(state)

    def history_parent(self, history: str) -> S:
        return self._policy.get_history_parent(history)

    def history_value(self, history: str) -> Optional[Sequence[S]]:
        return self._engine._history.get(history)

    def history_default_targets(self, history: str) -> Sequence[EntryTarget]:
        return self._policy.get_history_default_targets(history)

    def document_order(self, state: S) -> int:
        return self._policy.get_document_order(state)

    # ── microstep.Run ─────────────────────────────────────────────

    def configuration(self) -> Sequence[S]:
        return self._engine._configuration

    def first_enabled_transition(
        self, state: S, event: E
    ) -> Optional[EnabledTransition[S]]:
        return self._policy.first_enabled_transition(state, event, self._engine)

    def exit_state(self, state: S, configuration_before_exit: Sequence[S]) -> None:
        engine = self._engine
        # §scxml-D-exitStates: every history of an exiting state records the
        # configuration as it stood before the microstep's first exit — the
        # snapshot this is handed, so the order the states are exited in cannot
        # change what any of them records.
        for history_id in self._policy.get_history_states_in(state):
            deep = self._policy.get_history_type(history_id) == "deep"
            engine._history[history_id] = recorded_history(
                self, state, deep, configuration_before_exit
            )
        # §scxml-D-exitStates: onexit, cancel the invocations, then leave the
        # configuration — so an outer `<onexit>` reading `In(child)` sees the
        # child already gone (test409).
        self._policy.execute_exit_actions(state, engine)
        # §scxml-6.4 — also drops any invoke still pending from this
        # macrostep, which is §scxml-D-exitStates' `statesToInvoke.delete(s)`.
        self._policy.cancel_invokes_for_state(state, engine)
        engine._configuration.remove(state)
        # docs/adr/0115, D4: the step being told exits it, in this order.
        if engine._trace is not None:
            engine._trace.exited(self._policy.get_state_name(state))
        if engine._observer is not None:
            engine._observe("exit", state=self._policy.get_state_name(state))

    def take_transition(self, transition: EnabledTransition[S]) -> None:
        self._policy.take_transition(
            transition.source, transition.transition_index, self._engine
        )

    def execute_transition_content(self, transition: EnabledTransition[S]) -> None:
        self._policy.execute_transition_content(
            transition.source, transition.transition_index, self._engine
        )

    def enter_state(self, state: S, is_default_entry: bool) -> None:
        engine = self._engine
        policy = self._policy
        # §scxml-D-enterStates: into the configuration first, so the state's
        # own `<onentry>` already finds it there. The configuration is an
        # ordered set: a state it holds is not added again (docs/adr/0191, D7).
        if state not in engine._configuration:
            engine._configuration.append(state)
        # docs/adr/0115, D4: the step being told enters it, in this order.
        if engine._trace is not None:
            engine._trace.entered(self._policy.get_state_name(state))
        if engine._observer is not None:
            engine._observe("enter", state=self._policy.get_state_name(state))
        # §scxml-D-enterStates, §scxml-5.3: late binding initialises a
        # state's `<datamodel>` on its first entry.
        if policy.is_late_binding() and state not in engine._initialized_states_data:
            policy.init_state_datamodel(state, engine)
            engine._initialized_states_data.add(state)
        policy.execute_entry_actions(state, engine, is_default_entry)
        # §scxml-D-enterStates: `statesToInvoke.add(s)`. Deferred, not started
        # — the invocations run once the macrostep has settled.
        policy.defer_invokes_on_entry(state, engine)
        if policy.is_final_state(state):
            engine._mark_root_final_if_top_level(state)

    def execute_history_default_content(self, history: str) -> None:
        self._policy.execute_history_default_content(history, self._engine)
