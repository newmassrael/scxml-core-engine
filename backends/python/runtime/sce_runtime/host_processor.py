# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Host-supplied Event I/O Processors — the payload types a host registers
a handler for.

W3C SCXML 6.2.5 makes a `<send>` `type` an extensible identifier, so the
set of Event I/O Processors is open by design. SCE implements two of them;
anything else was refused with `error.execution` and no platform could
widen the set — a consumer could name a processor and be refused, but not
name one and be served. A host declares the types it serves at build time
(so codegen emits a dispatch instead of a refusal) and registers a handler
for each at run time.

Mirrors `backends/rust/runtime/src/host_processor.rs`,
`sce/include/core/HostProcessor.h`, `backends/go/runtime/host_processor.go`
and `backends/c/runtime/include/sce/host_processor.h` field for field.
Keeping the shape identical is what lets one host be described once and
ported, and it is the same reason `HttpSendRequest` beside it matches its
siblings.

Shaped after `http.py`, which is the same idea fixed to one type: a request
carrying what `<send>` said, and a reply the engine turns back into an
event. The difference is the key — this one is looked up by the `type`
string.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Callable, Dict, List, Optional

from .event_origin import EventOrigin
from .invoke import DONE_INVOKE_EVENT, DONE_INVOKE_PREFIX


@dataclass
class HostSendRequest:
    """What a `<send>` addressed to a host-served processor said.

    Every field is what the document wrote, not an interpretation of it: a
    handler that wants to reject a malformed request needs to see the same
    thing the author typed.

    `processor_type` is present even though the handler was looked up by
    it, because one handler may be registered for several types and would
    otherwise have to be told which it is by a closure per registration.
    `target` is passed through uninterpreted — the specification leaves a
    target's meaning to the processor that serves it. `params` is a
    multi-map because `<param>` may repeat with the same name and every
    value must be delivered."""

    processor_type: str = ""
    event_name: str = ""
    target: str = ""
    content: str = ""
    params: Dict[str, List[str]] = field(default_factory=dict)
    send_id: str = ""
    #: The event's data exactly as a local delivery of this send would carry
    #: it in `_event.data` (§scxml-5.10): the namelist and `<param>` pairs
    #: as JSON, or the `<content>`, or empty. Computed once by the generated
    #: send site, so a host that forwards the event — the Mesh router puts it
    #: in an envelope — forwards the engine's serialisation rather than a
    #: second one made from `params` that could differ from it.
    event_data: str = ""
    #: `_event.invokeid` of the event being processed when the `<send>`
    #: executed, empty when it had none. A send made while handling an event
    #: carries its invokeid back out, as a W3C child's send to its parent does
    #: (§scxml-6.4.1); a Mesh router matches the reply a document sends to the
    #: request it received by nothing else (SCE_MESH.md §mesh-10.7). Taken
    #: when the send executes, so a delayed one carries the invokeid current
    #: then, not when it fires.
    invoke_id: str = ""
    #: The message as the value the generated code holds, for a processor
    #: whose messages are values and never encodings: the test profile's
    #: test-port processor, whose send carries its specific template's value,
    #: a record of the type the event schema's unit declares
    #: (docs/SCE_TEST_PROFILE.md §12.3; docs/adr/0091, C2), with the name of
    #: that type and the writer of its canonical form in the test log (§12.5),
    #: as one ``sce_runtime.testprofile.TestValue`` (``message_value``).
    #: ``None`` for every other send, whose data is `event_data`, so a send site
    #: that names no value is unchanged.
    #:
    #: A saved state does not carry it: a test-port send has no delay (the test
    #: profile's P6), so none is pending when a machine is saved, and a
    #: restored host send is one of another processor, whose value is ``None``.
    value: Any = None


@dataclass
class HostSendResponse:
    """One event a host-served act produced.

    The engine raises each on the external queue, which is where a reply
    from outside the machine belongs (W3C SCXML C.1). A name the generated
    machine does not declare is dropped, matching what the engine does with
    any such event."""

    event_name: str = ""
    event_data: str = ""
    #: ``_event.origin`` and ``_event.origintype`` of the reply, in the host's
    #: own terms (docs/adr/0090, section 2): the host processor's type and the
    #: address a ``<send>`` of that type reaches the party at. ``None`` when the
    #: reply names no party, and then both fields read empty; the engine never
    #: fills in the SCXML processor's type for a host.
    origin: Optional[EventOrigin] = None


#: What a host registers for one declared processor type.
#:
#: It answers with the events the act produced, IN ORDER. A list rather
#: than a single reply, for one reason: an act can produce two observations
#: that the document must see in a particular order, and every other way of
#: expressing that costs portability or hides state.
#:
#: `examples/ai_loop/` is the case. Its `priming` state leaves on
#: `prompt.sent` — "the session has been told what it is here for" — and
#: only then is the machine somewhere a turn result means anything;
#: reporting the turn first leaves the run sitting in `priming` forever. So
#: prompting a fresh session produces exactly two events with exactly one
#: correct order.
#:
#: An empty list is "performed, nothing to report", which is the common
#: case for a fire-and-forget act and for real work that will answer later
#: through the host's own loop. It is NOT an error, and the engine does not
#: treat it as one.
#:
#: A handler that raises is a host defect and is not caught by the engine —
#: it cannot invent a W3C-meaningful outcome for one, and swallowing it
#: would produce exactly the silence this whole surface exists to remove.
HostSendHandler = Callable[[HostSendRequest], List[HostSendResponse]]


# ── §scxml-6.4.1: `<invoke>` the HOST runs ───────────────────────────────
#
# The clause leaves the invokable set to the platform in the same words 6.2.5
# uses for `<send>`, so a host may implement its own `type` here too — but an
# invoke is not a send. It has a LIFETIME: it starts when the state is entered,
# it is cancelled if the state exits, and the document may be waiting on
# `done.invoke.<id>`. That is why the handler receives an event rather than a
# bare request, and why this is a second registry rather than a second use of
# the first: a host that can deliver an event is not thereby able to run a
# process it must also be able to stop.


@dataclass
class HostInvokeRequest:
    """An ``<invoke>`` the host runs, at the point the state was entered."""

    #: The `type` this ``<invoke>`` named.
    processor_type: str = ""
    #: The invoke's id (§scxml-6.4.1), auto-derived when the author
    #: declared none. This is the name the DOCUMENT waits on: a completion
    #: is ``done.invoke.<invoke_id>``, so a host that finishes
    #: asynchronously must keep it.
    invoke_id: str = ""
    #: ``<invoke src="...">``, empty when the document named none. SCE does
    #: not interpret it — what a src means is the invoked processor's
    #: business.
    src: str = ""
    #: ``<param>`` values keyed by name; a repeated name keeps every value
    #: in document order.
    params: Dict[str, List[str]] = field(default_factory=dict)
    #: The namelist and ``<param>`` pairs as JSON, typed as the data model
    #: holds them — the text a local ``<send>`` with the same pairs would
    #: carry in ``_event.data`` (§scxml-5.10) — or empty when there are none.
    #: Params the build marked as envelope metadata (SCE_MESH.md §mesh-9.5's
    #: ``_mesh_*``) are left out. Computed once by the generated invoke site,
    #: so a host that forwards the request — the Mesh router puts it in an
    #: envelope — forwards the engine's serialisation rather than a second one
    #: made from ``params``, which are text and have lost their types.
    event_data: str = ""
    #: Inline ``<content>``, empty when the document carried none.
    content: str = ""
    #: Which start of this invoke this is. The engine assigns it, and a host
    #: that finishes later hands it back to ``Engine.complete_host_invoke``.
    #:
    #: The id alone cannot say it: a state that exits and is entered again
    #: starts the same ``<invoke>`` a second time under the same id, and a
    #: result the first run produces after it was cancelled would otherwise
    #: read as the second run's (§scxml-6.4 — once the state has exited, what
    #: the cancelled process sends is ignored). Distinct for every start of
    #: every invocation within one engine.
    token: int = 0
    #: The session that started the invocation (`_sessionid`; docs/adr/0045): the
    #: root the host built, or a child session of it, `<parent>.<invokeid>`. The
    #: engine fills it as it starts the invocation.
    #:
    #: The invokers a host registers serve the whole tree of sessions, so a host
    #: that means to serve a type for part of it only refuses the others by this
    #: id (`HostInvokeResponse.refusal`); there is no second registration. It is
    #: also the id a host hands back with the token to end the invocation
    #: (`Engine.complete_host_invoke_in`), which reaches the session that started
    #: it wherever it stands in the tree.
    session_id: str = ""
    #: The incarnation of the root of `session_id`'s tree (docs/adr/0150, D6),
    #: 16 bytes, which a host keys what it keeps of the invocation by beside
    #: `session_id`, `invoke_id` and `start`, so a session made again under an id
    #: an earlier one had is not taken for it. ``None`` for a session restored
    #: from a state saved before format 5, whose identity held none. The engine
    #: fills it as it fills `session_id`.
    incarnation: Optional[bytes] = None
    #: Whether this start is a restore starting the invocation again: the machine
    #: saved while it ran, and the process the host began for it did not outlive
    #: the one that saved. What the host does with that is its business; a host
    #: that cannot tell a second start from a first does not see it.
    restarted: bool = False
    #: Which start of this ``<invoke>`` in its session this is, counted from 1
    #: (docs/SCE_HOST_FEATURES.md, section 1, "Identity"). The engine assigns it,
    #: and a saved state carries it with the invocation and the count of each
    #: ``<invoke>``'s starts.
    #:
    #: With `session_id` and `invoke_id` it names the invocation across a save
    #: and a restore, which `token` does not: a restore starts a running
    #: invocation again under the number it had, so a host that kept what it
    #: answered under that identity answers the repeat with it (docs/adr/0107,
    #: D4). A start the document makes after the earlier one ended takes the
    #: next number.
    start: int = 0


@dataclass
class HostInvokeCancel:
    """An ``<invoke>`` the host was running, at the point its state exited."""

    #: The `type` the ``<invoke>`` named.
    processor_type: str = ""
    #: The invocation being cancelled — the same id its start carried.
    invoke_id: str = ""
    #: The token its start carried, so a host running more than one start of
    #: the same id stops the right one.
    token: int = 0


@dataclass
class HostInvokeEvent:
    """One turn of a host-run invoke's lifecycle.

    Exactly one of ``start`` and ``cancel`` is set. Both arms go to ONE
    registered handler rather than to two separately registered callbacks,
    because a host that can start an invocation and cannot stop it is not a
    working invoker — and two registrations make that state reachable. One
    handler means the pair is registered together or not at all."""

    #: §scxml-6.4: the state was entered and the macrostep has settled.
    #: Begin the invoked process.
    start: Optional[HostInvokeRequest] = None
    #: §scxml-6.4: the state exited. Stop it.
    #:
    #: Delivered only for an invocation that is still running: one that
    #: never started (its state exited before the macrostep ended) has
    #: nothing to tear down, and one that already completed has nothing left
    #: to stop — ``done.invoke`` said the process is over.
    cancel: Optional[HostInvokeCancel] = None


@dataclass
class HostInvokeResponse:
    """A host invoker's answer to a start.

    Read only for a start; an answer to a cancel is ignored, because there
    is nothing left for it to mean."""

    #: Payload for an immediate ``done.invoke.<invoke_id>``, for an
    #: invocation that completed before returning. ``None`` is the ordinary
    #: case: the work outlives the call and the host reports it through
    #: ``Engine.complete_host_invoke`` with the request's token when it
    #: finishes. SCE does not synthesise a completion the host did not report
    #: — an invoked process that never terminates never fires
    #: ``done.invoke``, which is what §scxml-6.4 says.
    done_data: Optional[str] = None
    #: The host could not start the invocation at all: ``_event.data`` for
    #: the ``error.execution`` the engine raises instead (§scxml-6.4.1 —
    #: an invocation that cannot be started is an error of the element, not
    #: an ``error.invoke`` of a process that ran). Text, or JSON when the host
    #: reports a structured reason, as a Mesh router does with SCE_MESH.md
    #: §mesh-10.7.1's ``{"reason":"invokeSrcNotFound", …}``. A refused
    #: invocation never started: its deadline is dropped, no cancel follows,
    #: and a completion reported for it later is refused. It overrides
    #: ``done_data``, since nothing ran to complete.
    refusal: Optional[str] = None


#: A registered invoke-lifecycle handler.
HostInvokeHandler = Callable[[HostInvokeEvent], Optional[HostInvokeResponse]]

#: The reserved ``<param>`` a host-run ``<invoke>`` names its deadline with, in
#: milliseconds. The engine reads it and does not hand it to the host: past the
#: deadline, an invocation still running is cancelled and the document receives
#: ``error.invoke.<id>`` instead of its completion. A neutral name rather than
#: ``sce:mesh-rpc``'s ``_mesh_deadline_ms``, so the two invoke types converge on
#: one spelling.
HOST_INVOKE_DEADLINE_PARAM = "_sce_deadline_ms"

#: The widest count of milliseconds every runtime's clock arithmetic shares.
_MAX_DEADLINE_MS = (1 << 63) - 1


def parse_host_invoke_deadline_ms(written: str) -> Optional[int]:
    """Read the text of a `HOST_INVOKE_DEADLINE_PARAM` value as milliseconds.

    One or more ASCII digits, optionally followed by ``.`` and one or more
    ``0`` — a ``<param expr>`` reaches the request as the text of its value,
    and a script engine may render a whole number ``5000.0`` — within a signed
    64-bit count. Anything else is ``None``: no sign, no whitespace, no
    exponent, no digit separator.

    Spelled out rather than left to ``int``/``float``, which read ``1_000``,
    surrounding whitespace and non-ASCII digits, because every runtime
    implements this and a deadline one backend honours while another refuses
    it would make a document depend on where it was compiled. The table they
    are all held to is
    ``sce-build/tests/fixtures/host_processor/host_invoke_deadline_values.json``.
    """
    whole, dot, fraction = written.partition(".")
    if not whole or any(not ("0" <= c <= "9") for c in whole):
        return None
    if dot and (not fraction or fraction.strip("0")):
        return None
    ms = int(whole)
    return ms if ms <= _MAX_DEADLINE_MS else None


#: The prefix SCE keeps for the Event I/O Processors and invoke types it
#: defines itself: `MESH_PROCESSOR_TYPE` and ``sce:mesh-rpc``. §scxml-6.2.5
#: leaves the processor set open to the platform, and SCE shares that
#: namespace with its host; a host registering a handler under ``sce:`` would
#: not add a processor but replace one of SCE's, with nothing on the wire
#: saying so — so registration refuses it, as the build refuses the same
#: declaration (``cli/reserved-host-type``).
RESERVED_TYPE_PREFIX = "sce:"

#: The ``<send type>`` a Mesh send is lowered to on every backend whose Mesh
#: router the host registers — see `Engine.register_mesh_router`.
MESH_PROCESSOR_TYPE = "sce:mesh"

#: The ``<invoke type>`` a Mesh request/reply is: SCE_MESH.md §mesh-9.5's
#: ``sce:mesh-rpc``, run by the host's Mesh router like any host-run invoke —
#: see `Engine.register_mesh_rpc_invoker`.
MESH_RPC_INVOKE_TYPE = "sce:mesh-rpc"


def is_reserved_type(processor_type: str) -> bool:
    """Whether a host may not register `processor_type`: it starts with
    `RESERVED_TYPE_PREFIX`, spelled exactly.

    The Python copy of the rule the build applies to a declaration. Every
    copy reads
    ``sce-build/tests/fixtures/host_processor/reserved_type_cases.json``, so a
    type one of them refuses is one they all refuse."""
    return processor_type.startswith(RESERVED_TYPE_PREFIX)


def refuse_reserved_type(call: str, processor_type: str) -> None:
    """Raise `ValueError` when a host registers under `RESERVED_TYPE_PREFIX`,
    naming the call and the type — the refusal both registrations share."""
    if is_reserved_type(processor_type):
        raise ValueError(
            f"{call}({processor_type!r}): the `{RESERVED_TYPE_PREFIX}` prefix is "
            "reserved for the processors SCE defines itself; register a Mesh "
            "router with register_mesh_router and register_mesh_rpc_invoker, "
            "and give a host type another prefix, such as `x-`"
        )


class TreeInvokers:
    """The invokers a host registered for the types it serves, shared by every
    session of one tree (docs/adr/0045): the engine the host built makes it, and a
    parent hands its own to each child it starts or resumes. Opaque: a host
    registers through `Engine.register_invoker`, and the generated parent only
    passes it on. The set of invocable types is the processor's, not a session's
    (§scxml-6.4.1)."""

    __slots__ = ("handlers",)

    def __init__(self) -> None:
        self.handlers: Dict[str, HostInvokeHandler] = {}


@dataclass
class HostInvokeEnding:
    """How a host ends a host-run invocation of some session of a tree: the start
    it ends, and whether it completed (``done.invoke``) or failed
    (``error.invoke``), with `data` as the event's ``_event.data``."""

    #: The `type` the request named.
    processor_type: str
    #: The invocation's id, as the request named it.
    invoke_id: str
    #: The token the request carried.
    token: int
    #: True for a completion and False for a failure.
    done: bool
    #: ``_event.data`` of the event the ending raises.
    data: str = ""
    #: ``_event.origin`` and ``_event.origintype`` of that event, for a host
    #: whose invocation stands for a party it can name, in the host's own terms
    #: (docs/adr/0090, section 2): its declared type and the address a
    #: ``<send>`` of that type reaches the party at. ``None`` for a host that
    #: names no party.
    origin: Optional[EventOrigin] = None


@dataclass
class HostInvokeDeadline:
    """The deadline of one start of a host-run invocation, as the scheduler
    holds it. When it comes due the engine ends that start if it is still
    running — cancel to the host, ``error.invoke.<id>`` to the document."""

    #: The invocation's `type`.
    processor_type: str
    #: The invocation's id.
    invoke_id: str
    #: The start this deadline belongs to; a restart under the same id has its
    #: own.
    token: int


def is_host_invoke_completion(event_name: str, invoke_id: str, host_invoke_ids) -> bool:
    """Whether an event named ``event_name`` carrying ``_event.invokeid`` =
    ``invoke_id`` is the completion of a host-run invocation: a
    ``done.invoke.<id>`` whose ``<id>`` is one of ``host_invoke_ids``, or the
    generic ``done.invoke`` a document that names no specific completion
    receives, whose invokeid is one of them.

    Such an event is accepted only through ``Engine.complete_host_invoke``,
    the one path that knows the invocation is still running. Raised any other
    way it could be a cancelled run's late reply (§scxml-6.4), so the engine
    refuses it."""
    if event_name.startswith(DONE_INVOKE_PREFIX):
        return event_name[len(DONE_INVOKE_PREFIX):] in host_invoke_ids
    return event_name == DONE_INVOKE_EVENT and invoke_id in host_invoke_ids
