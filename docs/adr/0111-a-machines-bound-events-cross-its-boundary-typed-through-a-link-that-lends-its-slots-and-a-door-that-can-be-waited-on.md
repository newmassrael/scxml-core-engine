# ADR 0111 — A machine's bound events cross its boundary typed, through a link that lends its slots and a door that can be waited on

- Status: Accepted (2026-11-22). Revised twice the same day on the consumer's review (one voice of two of its
  sessions), whose every request is taken below; the consumer has no objection to the second revision. Written under the owner's standing rule (the most long-term correct structure, textbook in its
  foundations, cost ignored; decided, not asked). It is item 4 of the order agreed with a downstream consumer on
  2026-11-19, which the owner confirmed: the boundary binding and the lend contract, before ADR 0100's landing.
  Amended 2026-11-28 on two later requests of the consumer, under the same rule: a machine asks for a link through a
  host-run invocation and receives its handle as the completion's data (D1), and a host ends what it holds by an
  explicit input, a value destroyed without one being counted as a violation of the contract (D3); the order of work
  places them (items 3 and 3a). The steps they join had not started. The amendment was revised the same day on the
  consumer's review of it; the Review table at the end says where each of its twelve points went.
  Amended by: ADR 0154 (accepted 2026-12-05), D4 and D1: "Amended 2026-12-05: one generational index". `SlotIndex`
  is SCE's one generational index, a lent map's slot too: a 64-bit generation, a slot that would wrap retired, one
  16-byte layout on every target; the saved link table's generations widen with it.
- Date: 2026-11-22
- Amends, once landed (each amended document gains an "Amended by: ADR 0111" line in the landing that moves it):
  - ADR 0084 D1, by an owner that is whoever holds the drive (D5);
  - ADR 0084 D2, by an input that is posted and waited for, and by a reply the machine sends later (D5);
  - ADR 0106 #142, by a link a machine imports, link instances at run time, batches and the lending of slots (D1 to
    D3);
  - ADR 0110 D2 item 2, by the JSON reader and writer leaving the C11 core for a separate unit (D2);
  - RFC §synth-5-E's buffer-pool, by a run-time slot count and slot length, storage the caller holds, a headroom, a
    slot index that crosses an interface, a shared book, and a slot lent to an event (D4);
  - the `queue` kind, by a run-time capacity under its bound (D4);
  - ADR 0084 D4 and D6, by one more reserved type a host serves through a registration of its own, `sce:link-dial`
    (D1, amended 2026-11-28);
  - ADR 0045 and the saved state of `docs/SCE_ACCEPTED_SUBSET.md`, by a link table saved as its generations and
    restored closed (D1, amended 2026-11-28);
  - ADR 0115 D7's link connector (`LinkChannel.tla`), by the dial a machine asks for, the lowered frame limit and the
    host's explicit end, and a module of the door's host handles beside it (D1 and D3, amended 2026-11-28);
  - `docs/SCE_ACCEPTED_SUBSET.md`, the paragraphs of each of the above.
- Scope: the Rust lane (`std` and `no_std`) and the C11 lane, which are the two that generate a link and a
  buffer-pool (the kinds are MCU-class elsewhere); the door's ask and drive (D5) on every runtime; the build entry of
  another repository (D6).
- Related: ADR 0079 (a device core does no I/O), ADR 0082 (an algorithm writes into storage its caller holds), ADR 0086
  (a bound is part of a type), ADR 0090 (an event's origin is the reply address its processor writes), ADR 0100 §1.4
  (a codec's flag inputs), ADR 0102 §1.1 (a codec document is a message type whose value is its record view), ADR 0108
  D3/D4 (a run-time limit under a build bound; an empty map is all zero), ADR 0110 (the C11 core is freestanding).
  Added with the amendment of 2026-11-28: ADR 0045 (a saved state holds its running host invocations), ADR 0098 (a
  parent evaluates what an invoke hands), ADR 0099 (no type has a zero), ADR 0115 (the levels of a formal check).

## Context

A consumer is moving a protocol's whole logic into SCE documents, generated for Rust and for C11 from one source set,
and wants the core to be sans-I/O: a deterministic set of machines that performs no I/O, reads no clock of its own,
and sees only typed events. Bytes are decoded at the boundary before a machine sees them, and a machine's output is
encoded on the way out. Concurrency lives only in the seam, through ADR 0084's inbox and door.

What exists, checked at `7f52c3d78ee`:

- **A link already decodes and encodes.** ADR 0106 #142 generates, for Rust and C11, a link's receive path (`pump`:
  poll the driver, decode each frame with the framer, call `inject` for every `<sce:inbound>` row whose `when`
  holds) and its transmit path (`send`: encode an `<sce:outbound>` event's value into a transmit-pool slot or a
  buffer, hand the bytes to `Link::tx`, return the slot).
- **Nothing couples it to a machine.** No statechart imports a link or a codec (ADR 0110 says so). `inject` hands
  the host a value borrowed for the call; the host must convert it and raise it itself. A machine's `<send>` of an
  outbound event has no processor that reaches the link. A link is one value of the generated type; a protocol runs
  several links at once, opened and closed at run time.
- **The C11 core carries event data as JSON text.** A `<send>`'s params, done data and a child's events are written
  as text and read back (`wire.h`, `event_payload.h`); only the per-event `_raise_<event>_typed` entry fills a
  typed payload directly. ADR 0110 left making them typed to this record.
- **The transmit path copies one message per slot.** `Link::tx(TxFrame<&[u8]>)` copies the bytes before it returns,
  so the slot is returned at once. A link that sends from the slot itself, as a DMA engine or a zero-copy stack does,
  cannot be generated, and neither can a batch: the consumer's protocol (zenoh) writes one frame header with one
  sequence number and then appends network messages to the same slot until it is full or flushed, and a message that
  does not fit gives its sequence number back. The consumer's links lend their slots in place, so its two link
  documents generate nothing (its W5).
- **The buffer-pool cannot be lent.** The consumer's transmit lend book is hand-written (its W4) because the kind
  cannot state: a slot count and a slot length fixed at run time under build bounds (the batch size is negotiated
  per link); storage the caller holds; a headroom in front of the frame, into which the link writes its own prefix (a
  stream's length) so that prefix and frame leave in one write; a slot index that crosses an interface (a trait
  object, a C ABI) and a typed handle rebuilt from it; access through a shared reference. The generated pool has
  `SLOT_COUNT` and `SLOT_SIZE` constants, takes `&mut self` for every transition, and hides the index behind a
  typestate handle (`Slot<CpuMut>`).
- **A post answers only whether the inbox took it.** The consumer's C ABI must keep upstream behaviours that need an
  effect applied before a call returns:
  - a put made inside a subscriber callback has completed its delivery to the same process before the put returns
    (the consumer's measurement R3069);
  - zenoh-c runs that delivery on the calling thread, so a program may hold a lock across `z_put` that its own
    callback takes;
  - `z_close` returns when the Close message has left, the links are shut and every callback has finished, which is
    several steps after the call;
  - zenoh-pico's single-threaded build never reads while it puts, and its multi-threaded build without a read task
    lets whichever thread calls `zp_read` run the session.
  ADR 0084 fixes one owner thread per loop and has no way to wait for an input to be applied.
- **A refusal must carry what the protocol decides on.** zenoh 1.10.2 drops the rest of a batch and removes the link
  without a Close on an established link's decode error, ignores a sequence number outside its window, closes with
  `INVALID` on a decode error during establishment and with `GENERIC` on an extension handler's error. The
  decision needs the link, the frame's header and which codec of the frame refused.
- **Another repository builds by linking `sce_build`.** The consumer's build tool calls the library in process, with
  options the command line does not expose, and commits the generated code with a drift check. The library's API is
  not a published interface.

## The textbook structure

- **Parse at the boundary; the core sees only typed values.** Sans-I/O protocol design separates the protocol's state
  machine from its I/O (the h11 and QUIC stacks' "bring your own I/O"). The parser runs where the bytes arrive, and the
  machine receives events of a type (Parnas's information hiding: the wire format is a secret of the boundary
  module). A malformed input is a typed refusal at the boundary, never a partially read value inside.
- **A message type is declared once.** ADR 0102 §1.1: a codec document defines its value (DFDL's infoset), and its
  record view is derived from it. A second declaration of the same fields beside it would be a second definition.
- **An I/O processor carries a `<send>`.** §scxml-6.2: `type` names the Event I/O Processor and `target` the
  destination; a send that cannot be dispatched places `error.communication` on the internal queue. A link is an
  Event I/O Processor whose wire format is its codecs.
- **Zero-copy transmit is buffer lending, and batching is a buffer held open.** A network stack lends its buffers to
  the producer and takes them back at completion (BSD `mbuf` with its leading space for headers, Linux `sk_buff`
  with `skb_reserve` headroom and `skb_push`, DPDK `rte_mbuf`). A batching transmitter keeps one buffer open per
  queue, appends while it fits, and closes it on full or on a flush (Nagle; zenoh's transmission pipeline, one stage
  per priority, taken in strict priority order).
- **A handle that crosses an interface is a generational index.** An index alone is reused once its slot is freed (the
  ABA problem); an index paired with a generation that changes on each reuse is refused when stale (the slot-map
  pattern).
- **A caller that needs an effect applied asks and waits for a reply, and the server may reply later.** The actor
  model's request-reply returns a future the caller waits on, and the actor never blocks (Akka's `ask`, Erlang's
  `gen_server:call`). A server may answer after further work by replying to the caller's address
  (`gen_server:reply`). A wait has a timeout; `gen_server:call` from the server's own process deadlocks, which a
  design must rule out.
- **Whoever finds the structure free runs everyone's requests.** Flat combining (Hendler, Incze, Shavit and Tzafrir,
  SPAA 2010): threads publish requests; the one that takes the lock becomes the combiner and applies them in order,
  and each requester reads its own answer. The structure stays sequential, and no thread is dedicated to it.
- **A tool's published interface is its command line.** A build calls a code generator as a program with versioned
  arguments and machine-readable diagnostics (`protoc` and its plugins, `flatc`), wrapped by a build system's
  module (CMake's `protobuf_generate`) and a Cargo build-script helper (`prost-build`). Linking the generator's
  library makes every internal type a dependency of the consumer.
- **A name that grants a resource is minted by the system, never written by its holder** (added 2026-11-28). A
  capability is an unforgeable reference the system gives (Dennis and Van Horn, 1966; Miller, "Robust Composition",
  2006). A value handed through a channel moves to the receiver only when the channel takes it, and is given back
  otherwise (Rust's `std::sync::mpsc::SendError` holds the value it could not send). A resource a process owns, a
  file descriptor or a socket, ends with that process: it is no part of what a checkpoint restores without the kernel's
  help (Linux's TCP repair mode, which CRIU uses, is that help), and one that loses it is told (an Erlang monitor
  delivers `'DOWN'`, with `noconnection` when the node was lost). A session carried over a new connection is the
  protocol's act, a handshake (TLS 1.3 resumes a session by one, RFC 8446 §2.2).
- **A counted resource ends by an explicit act** (added 2026-11-28). A linear value is used exactly once (Wadler,
  "Linear types can change the world!", 1990), and a session-typed channel ends by an explicit close (Honda,
  Vasconcelos and Kubo, ESOP 1998). Rust's types are affine: a value may be dropped unsaid, or never (`mem::forget`
  is safe, Rust RFC 1066), so a destructor can be a safety net and not the end a protocol counts. A model of a
  protocol has a step for an end only where the end is an act. Freeing a region frees every object in it at once
  (Tofte and Talpin, "Region-based memory management", 1997), which is how a scope's end ends what it holds. And an
  abstraction a program does not use costs it nothing when the compiler can see that it is not used (Stroustrup's
  zero-overhead principle), which a report through a type parameter or a seam gets and a branch on a null hook
  does not.

The works cited in the two bullets added on 2026-11-28 were cited from memory and were not checked against their
sources when the amendment was written; the section and RFC numbers (RFC 8446 §2.2, Rust RFC 1066) and the year of
Tofte and Talpin's paper in particular.

## Decision

### D1. A machine imports a link kind; link instances are values at run time; each row is an event typed by its codec

A statechart imports a link as it imports any forge kind:

```xml
<sce:import kind="link" src="links/session_link.scxml" as="session_link"/>
```

The import names a **link kind**, fixed at build. Its **instances** exist at run time: the host opens one when its
driver dials or accepts, or when the machine asks it to (below), and the coupling (D2) gives it a `link` handle, a
generational index (D4's form) of the built-in type `link:<alias>`. A machine holds handles in its datamodel (a map
from a peer to its links, ADR 0108), compares them, and names one where it sends (D3) or closes (D3). A stale handle
(its instance closed) is refused where it is used, as D4's slot index is.

Each `<sce:inbound>` row of the link is an external event the machine may receive, and each `<sce:outbound>` row a
message it may send through the link. The event's data is the record view (ADR 0102 §1.1) of the row's codec:

- an `<sce:outbound event encode="C">` row's codec is `C`, as today;
- an `<sce:inbound>` row gains `decode="C"`, the codec whose value its event carries; a row that names none
  carries the framer's value, as today. `when` still reads the framer's decoded frame, so a row is chosen by the
  frame's header and its event typed by its body;
- a row's codec may take ADR 0100 §1.4 flag inputs, bound from the framer's decoded header by the row
  (`<sce:input name="flags" expr="decoded.flags"/>`), which is how a body whose layout depends on the header's flags
  is decoded (zenoh's per-message header flags). A codec that decodes the whole frame, header included, takes none.
  An input the row does not bind, or a codec the link does not import, is refused at generation, naming the row.

Every inbound event's `_event.origin` is the handle of the link instance it came from (ADR 0090: the origin is the
reply address its processor writes), and its data includes the framer's header fields when the framer read them
(`_event.data.header`, the framer's record view).

The machine declares nothing more. The record view is derived, so the machine's receive-side and send-side checks
(`forge::event_schema_check::check`, `check_send_side`) read it as they read an imported event schema, and
`sce:interface="closed"` holds a machine to its links' events as to its schemas. A machine that also imports an event
schema for the same event name is refused, by a diagnostic code of its own: one name, one type.

A link is MCU-class (RFC §synth-5-E): the Rust lane, in its `std` and `no_std` profiles alike, and the C11 lane
may import one, so a machine generated for a hosted Rust build and for a firmware image is one document. Importing a
link into a machine generated for another lane is refused as a link document is refused there
(`codegen/mcu-class-kind-on-non-mcu-language`).

(Amended 2026-11-28, on the consumer's request to move a link's dial plan and its deadline into the document; revised
the same day on its review, the table at the end.) An instance enters the machine's **link table**, the book its
handles index (one per imported link kind, of the bound the link declares), in one of two ways, and both give the same
handle:

- **The host opens it on its own**, when its driver accepts, or when the host dials on its own account a link the
  document does not ask for. A link may declare `<sce:opened event="E"/>`; `E` is then posted with the instance's
  record (below) before any event of the instance. A link that declares none makes the handle known first as the
  `_event.origin` of the instance's first event.
- **The machine asks for a dial**, through a host-run invocation (§scxml-6.4.1), whose lifecycle is the one every
  host-run invocation has: the ledger of ADR 0084 D5, an ending posted through the door of ADR 0084 D2, and
  `docs/SCE_ACCEPTED_SUBSET.md`, "Types the host runs".

```xml
<invoke type="sce:link-dial" id="dial" sce:link="tcp_link" sce:request="Dial">
  <param name="locator" expr="next_locator"/>
  <param name="_sce_deadline_ms" expr="dial_ms"/>
</invoke>
```

- **One invocation dials one locator; the plan is the document's.** The host makes one attempt to reach the locator
  it is handed, by the link kind `sce:link` names, and answers with an instance or a failure. Which locators, in
  what order, how often each is tried again, the backoff between tries, which failure takes a locator out of the
  plan, and the deadline of the whole open are the document's: its states, its variables and its own timers (a
  delayed `<send>`). They are where a protocol's profiles differ (one stays on a locator and tries it again, another
  walks the list round after round and drops a locator whose failure cannot be retried), so none of them is the
  host's. Two cases follow with nothing more. A list that mixes schemes is walked by invocations of different link
  kinds, one per locator, each with its own kind's framing and headroom (D4). A peer that goes on dialing the
  locators it has not reached while it already holds links, and reports that it is partly connected, does so by
  further invocations, which may run in parallel regions.
- **The type is SCE's; the service is the host's.** `sce:link-dial` is reserved, as `sce:mesh-rpc` is (ADR 0084
  D6), and the host serves it through a registration of its own per link kind (Rust `register_link_dialer::<L>`, C11
  `<machine>_register_link_dialer_<alias>`), not through `--host-invoker`, whose types are the host's to name and
  whose completion is data the host writes. The request is a host-run request: its `<param>`s, typed by
  `sce:request` as any typed host-run request is, are evaluated by the machine where the invocation starts, as ADR
  0098 Decision 1 has a parent evaluate what it hands, and a value that cannot be evaluated or does not fit its field is
  `error.execution` and starts nothing. The host's part is the I/O of the one attempt.
- **The deadline is the dial's.** `_sce_deadline_ms`, the engine's as for every host-run invocation, measures the dial
  alone: from the start of the invocation to its completion, which the host makes when the transport is connected and
  the instance open, before any message of the protocol has crossed it. The protocol's handshake over the new link is
  the machine's, under its own timers. A deadline over the dial and the handshake together, on one clock, is the
  document's: a delayed `<send>` armed before the first dial and cancelled when the handshake completes.
- **The handle is minted by the coupling, never written by the host.** The host completes the invocation with the
  instance it opened through the generated coupling of that kind (Rust `complete_link_dial(token,
  LinkInstance<L>)`, C11 `<machine>_complete_link_dial_<alias>(m, token, instance)`), not with data. The token check
  every host-run completion passes accepts it; then, in the same owner operation, the instance enters the link table,
  its handle is minted, and `done.invoke.<id>` is queued with the instance's record as its `_event.data`. A handle is
  therefore a capability: a host cannot make one from bytes, and the entry of one kind takes no instance of another
  (in Rust the type, in C11 the pointer type, differs).
- **Its type is decided at generation.** `sce:link` names an imported link alias, and the completion's data is the
  record `sce:std/link/opened.scxml` over that kind:
  - `link`, of type `link:<alias>`;
  - `slot_length` and `frame_limit`, the instance's run-time limits (D3), each a `uint32`;
  - `streamed`, a `bool`: the transport is a byte stream, so the link writes its length prefix into the headroom
    (D4); an instance that is not streamed keeps its frames' boundaries and writes none;
  - `reliable`, a `bool`: the transport delivers what it accepts, in order and without loss, or reports the link
    lost. The two are independent: a WebSocket carries datagrams and is reliable. Both are the instance's, reported
    by the host for the transport it opened, since one link kind may be carried by transports that differ in either;
  - `result`, the record `sce:result` names, when the invocation names one (what the host learned while dialing).

  The same record, without `result`, is the data of a host's own open's `opened` event. An assignment of
  `_event.data.link` to a location of any type but `link:<alias>` or `optional<link:<alias>>` is refused where it
  is written (`scxml/static-datamodel-rule`). Refused at parse, by a code of its own (`validation/link-dial-invoke`):
  no `id` (the done event and the generated entries are named after it); no `sce:link`, or one that names no
  imported link; `typeexpr`; a `namelist` or `<content>`; `sce:link` on an invocation of another type. A machine
  generated for a lane that cannot import a link is refused as an import of one is (above).
- **A failure is a record too.** The host fails the dial with a record, not with free data (Rust
  `fail_link_dial(token, DialFailed)`, C11 `<machine>_fail_link_dial_<alias>(m, token, &failed)`), and the data of
  `error.invoke.<id>` is `sce:std/link/dial_failed.scxml`:
  - `cause`, of the closed enum `unresolved` (the locator's name did not resolve), `unreachable` (no route, or no
    answer), `refused` (the peer refused the connection), `unsupported` (the host does not carry the locator's
    scheme or one of its options), `invalid-locator` (the locator cannot be read), `resources` (the host lacked what
    a dial needs: a descriptor, memory, a slot), `deadline` (the engine's: `_sce_deadline_ms` passed) and `other`;
  - `retriable`, a `bool`: whether the same locator may succeed if tried again. It is `false` for
    `invalid-locator` and `unsupported`, `true` for `deadline`, and the host's judgement for the rest.

  The deadline's `error.invoke.<id>` carries this record (`cause` `deadline`, `retriable` `true`) in place of
  the string `"deadline"` an untyped host-run invocation carries, so the machine reads one type on every failure.
- **A failure, a deadline or a cancel leaves no link.** A failed dial and a deadline are `error.invoke.<id>`, as
  above; leaving the invoking state cancels the start, and the host is told to stop. In each case no instance entered
  the table and nothing of a link is posted. A completion the token check refuses (after a cancel, a deadline or a
  restart, or a second one) mints nothing and hands the instance back to the host (Rust: `Err(Refused(instance))`;
  C11: `false`, the instance still the host's), which closes it with its driver. The instance moves to the machine
  only with an accepted completion, at one point.
- **The handle comes before the instance's events.** The coupling pumps no instance until it is in the table, and its
  first event is queued behind its `done.invoke.<id>` (or its `opened` event) through the external queue's one
  chokepoint (ADR 0084 D2, as amended at step 9), whichever thread pumps (D2). A machine never sees an origin it was
  not given.
- **An unclaimed handle.** If the macrostep that takes `done.invoke.<id>` selects no transition for it, the event is
  discarded, as any event no transition takes is, and the only copy of the handle with it: the engine closes the
  instance as `<sce:link-close armed="discard"/>` would (it has armed nothing) and posts its `closed` with the reason
  `unclaimed` (D3), reported as `link/unclaimed` (the seam of D3). A transition that takes the event and keeps no
  handle loses it as a program loses a file descriptor it does not store: the instance stays open until its peer or
  its host closes it or the run ends (D3), and a document that must not lose one states it as a property (ADR 0115
  D15).
- **The same handle as a host's own open.** A handle from a dial the machine asked for and one from the host's own
  open are of one type, `link:<alias>`, index one table, are refused when stale the same way, and are closed by
  `<sce:link-close>` and reported by `closed` the same way (D3). A machine may hold both in one map.
- **The variable that holds it.** A handle has no zero (ADR 0099), so a variable that holds one before a link is open
  is `optional<link:<alias>>`, and a table of them is a map (`map<PeerId, link:session_link>[8]`, ADR 0108).
  `<assign location="peer" expr="_event.data.link"/>` copies the handle, not the instance: a handle is a value, as an
  integer is (ADR 0108's value semantics), and two locations that hold it name one instance.
- **A saved state holds the table's generations, not its instances.** An instance is a transport's connection, owned
  by the process that runs its driver, and it does not survive that process (the textbook structure, above). A save
  writes, per link kind, each table entry's generation and whether it was open (amended 2026-12-05: one generational
  index; each generation is the 64 bits of D4's `SlotIndex`, saved as a 64-bit integer is, and a restore that would
  advance an entry to `SlotIndex::RETIRED` restores it retired, never taken again); a handle in a location is saved as
  the value it is. A restore opens nothing: every entry the save held open is restored closed with its generation
  advanced, so every saved handle that named it is stale (`stale-link` where it is used, D3), and no later instance
  can be taken for it, which a table restored from generation zero would allow (the ABA case of D4). For each such
  entry the restore posts the link's `closed` with the reason `restored`, behind the saved external queue, so that an
  instance's last event is its `closed`, as in a run. An event of the saved queue that borrowed an rx slot (D2) is
  saved as its value, since the slot is not saved. A dial still running at the save is a running host-run invocation
  and starts again as each does (ADR 0045: `restarted` set, a new token, the deadline it had left), so the host
  dials again. A protocol that resumes its peer's session over a new link does so by its own handshake; a handle
  carried over a restore would let it read a new transport as the old one. The code that writes and reads the
  generations is generated only into what saves: C11's `<machine>_saved.c` (the separate unit of ADR 0110 D2) and
  Rust's save and restore entries, so a machine whose deployment does not save links none of it. The generations
  themselves are kept in every build, since they are what makes a handle stale.
- **In the model.** In `LinkChannel.tla` (ADR 0115 D7) a dial is an invocation the machine starts and the
  environment completes, fails with a `dial_failed` record or lets the deadline take, or the machine cancels by
  leaving its state; the completion is the one step that adds the instance and posts `done.invoke`, and a completion
  after the start has ended is a step that adds nothing. A restore is the step of the restart fault (ADR 0115 D4)
  that closes every open instance with `restored`.

### D2. A received batch is decoded where it arrives, split into its messages, and handed to the machine typed

For each link a machine imports, the generator writes a **receive coupling** beside the machine (`pump_into` in
Rust, `<link>_pump_into` in C11). It runs the link's receive path for one instance and turns each frame into the
events its rows raise.

- **A batch is split into its messages.** A frame may carry several messages: a datagram or a stream frame carries
  several transport messages, and a transport frame several network messages. An inbound row may name a bounded
  list of its codec's value (`each="messages"`), and then raises one event per element, in order, each with the
  frame's header. The framer and the list's element codec read the batch; the machine sees messages.
- **Who applies the events.** When the thread that pumps holds the drive (D5), the coupling hands the machine one
  event at a time, and takes the next only after the previous one's macrostep has completed and its outputs have
  been handed out (D5): a single-threaded session reads one message, runs it, and only then reads the next, so a put
  made from the callback of message 1 leaves before message 2 is read (zenoh-pico's order). When another thread holds
  the drive, the coupling posts each event through ADR 0084's door, typed. Either way decoding happens on the pumping
  thread, before the machine; the owner only ever takes a typed value.
- **A received event holds its frame's slot, not a copy.** A link with an `<sce:rx-pool>` receives into a pool slot,
  and its events borrow from it: the inbox and the external queue hold the slot's index (D4) and the decoded view
  over it, so an inbox entry is a handle and a header, not a frame. The slot is returned when the last event of its
  frame has been taken and every output borrowing from it has been released (D4). What the machine keeps beyond that step it assigns to its own variables,
  which copy (ADR 0108's value semantics). A link without an rx-pool copies each event's value into the inbox entry,
  whose size is then the largest payload of an event the machine receives.
- **A refusal is a typed record, posted where it happened.** A frame or message its framer or its row's codec
  refuses raises no event of the row. A link may declare `<sce:refused event="E"/>`; each refusal is then posted as
  `E` with `_event.origin` the link instance and the record `sce:std/link/link_refusal.scxml`:
  - `path`, an enum the generator writes from the link's codec set: the framer, each row's codec, and each entry
    within them that can refuse (an extension's entry and a body's are two values), so the machine distinguishes an
    extension's failure from a body's (zenoh's `GENERIC` and `INVALID`), which a byte offset cannot;
  - `reason`, the codec's refusal reason, and `offset`, where it was found;
  - `header`, the framer's header when the framer read it, absent otherwise;
  - `no-row` as a `path`: a frame that no row's `when` matches, with its header;
  - `dropped`, the count of the batch's remaining messages: a refusal ends the batch, the messages after it are not
    decoded, and the refusal is posted after the events of the messages before it.
- **A refusal is never lost.** Each link instance keeps a refusal latch: a refusal that finds the inbox full is held
  there and posted when the inbox has room, before any later event of that instance; refusals that arrive while one
  is held are counted into it. A protocol that closes a link on a malformed frame therefore always learns of it,
  whatever the inbox's backpressure.
- **An event the inbox refuses is the link's backpressure.** Under `drop` the event is counted and dropped; under
  `block` the pump stops and leaves the rest in the driver until the next pump; under `signal-event` it is counted
  and the link's backpressure event is posted when the inbox has room again. These are ADR 0106's policies, applied
  to the inbox.
- **Every event that has a type is carried typed inside the core.** A `sce-static` machine carries the data of an
  event whose name has a type (an imported event schema, a link row's record view, a child's done data typed by its
  schema) as that typed value through every position: the external and internal queues, a `<send>` to itself, its
  parent or a child it runs, and a child's done data. Text is written only at a boundary whose format is text: the
  BasicHTTP processor, saved state's text form, the Interpreter's ECMAScript data model, the conformance trace. On
  C11, `wire.h` and `event_payload.h` therefore leave the core and become a separate unit (ADR 0110 D2's item 2),
  which a machine with an event that carries untyped data links and states as a requirement (`payload-text`); a
  machine whose every event with data is typed links no JSON reader. The c11-mcu gate holds this with a fixture whose
  events are all typed and whose image is refused if it links the unit.

### D3. A machine builds its batches in slots its links lend, with an outcome it reads at once

The machine owns its batches. A link declares its transmit **stages**, `<sce:stages count="8"/>`, each an ordered
queue of batches (zenoh's priorities); a link instance holds at most one open batch per stage. Three operations,
executable content that answers in a location as ADR 0108's `<sce:put>` does:

```xml
<sce:link-open   link="peer_link" stage="prio" event="frame.header" outcome="o"> <param .../> </sce:link-open>
<sce:link-append link="peer_link" stage="prio" event="push.message" outcome="o"> <param .../> </sce:link-append>
<sce:link-arm    link="peer_link" stage="prio" outcome="o"/>
```

- **open** lends a free slot of the link's transmit pool to the stage, with the link's headroom (D4) in front, and
  encodes the envelope row's codec (the frame header, with the sequence number the machine gives) at its start;
- **append** encodes a message row's codec at the end of the open batch. A message that does not fit is rolled back
  (the batch's length is what it was) and answers `slot-full`, so the machine gives its sequence number back, arms
  the batch, and opens another;
- **arm** closes the stage's batch and queues the slot for the driver (the pool's `dma-armed-tx`, RFC §synth-5-E).
  An express message is an append followed at once by an arm.

`link` is an expression of the link's handle type (D1); `stage` an expression of `uint8` below the declared
count. Each operation writes its outcome, of the standard enum `sce:std/link/tx_outcome.scxml`, into `outcome`:
`ok`; `slot-full`; `pool-exhausted` (no free slot); `past-limit` (the encoding passes the instance's frame limit);
`slot-short` (the instance's slot length cannot hold the headroom and one byte); `encode-refused` (a value the
codec cannot write, its reason beside it in the outcome's record); `no-open-batch` (append or arm on a stage with
none); `batch-open` (open on a stage that has one); `stale-link` (a closed instance). An operation that does not
answer `ok` changes nothing. None performs I/O, and none raises an event: the outcome is data the machine branches
on in the same transition, which is what a batch's sequence numbers need.

- **Congestion is the machine's, per message.** A message whose policy is to drop treats `pool-exhausted` as its
  drop; one whose policy is to block keeps the message and waits for room. A link may declare
  `<sce:tx-room event="E"/>`, posted for an instance once a slot returns to its pool after an operation of it
  answered `pool-exhausted`. No macrostep waits: a machine that blocks runs its own deadline timer and its own
  congestion close, as the protocol states them. The link's `<sce:backpressure>` governs its receive side only
  (D2), so ADR 0106's generation-time refusal of `block` on a coupled transmit side is not made.
- **An idle link.** A link may declare `<sce:tx-idle event="E"/>`, posted once for an instance when the driver has
  taken every slot it had armed and the instance holds an open batch. The machine arms the batch then, or, while its
  producer is still appending, starts its batching time limit: a batch leaves at once when the link is idle and waits
  for the limit only while it is being filled (zenoh's pipeline: a consumer with nothing to take takes the open batch).
  Without it the only ground to arm is a timer, so a message sent alone waits the whole limit, or the limit is zero
  and batching is lost.
- **The take order.** The driver takes armed slots in strict priority of their stage (the lower stage number first)
  and in arming order within a stage, so a conduit's sequence numbers leave in order.
- **The driver runs outside the macrostep.** Arming a slot wakes the host through the inbox's waker (ADR 0084 D2), and
  the host polls the driver after every macrostep that armed one. The driver takes each armed slot, writes the
  link's prefix into the headroom if it has one, and hands prefix and batch as one contiguous range; the slot
  returns to the pool when the driver reports the send done (`tx_complete`, then `pool_return`). A copying driver
  (today's `Link::tx`) reports it done at once; a lending one (DMA, a zero-copy stack) when the hardware has read
  the bytes. `sce_link_runtime::Link` gains the lending transmit operation beside the copying one.
- **The host holds no batch.** Every batch of a coupled link is a machine's; the host opens none and joins none.
- **One message, one frame.** `<send type="sce:link" target="peer_link" event="E">` is open, append and arm in one,
  for a link whose outbound row encodes a whole frame. Its failure places `error.communication` on the internal queue
  (§scxml-6.2), with `_event.sendid` and `_event.data.reason` the outcome's value (ADR 0106 #111). `target` is an
  expression of the link's handle type; `targetexpr` is how a run-time instance is named.
- **A machine closes a link.** `<sce:link-close link="peer_link"/>` asks the host to close the instance once what it
  armed has been taken; `<sce:link-close link="peer_link" armed="discard"/>` closes it at once, returning its armed
  slots unsent, which is how a protocol drops a link on congestion or on a decode error without a Close, and how a
  link whose peer stops reading is ever closed; a link may declare `<sce:closed event="E"/>`, posted when the instance
  is closed by either side, after which its handle is stale. Its data, and the host's part in a close, are below.
- **A run-time frame limit, lowered by the protocol** (amended 2026-11-28). An instance's slot length and its frame
  limit are given when the host opens it, on its own or by a dial (D1): the transport's own, such as the path's MTU or
  the largest frame the link carries, each at most the pool's build bounds (D4), and the `opened` record states them.
  The batch size a protocol negotiates is known only after its handshake (the smaller of the sizes the two sides
  advertise), so the machine lowers the instance's limit to it:

  ```xml
  <sce:link-limit link="peer_link" frame-limit="negotiated" outcome="o"/>
  ```

  The limit only falls. A value above the instance's current limit answers `not-lower`; zero answers
  `limit-short`; a stage holding an open batch already longer than the value answers `batch-open`; a closed instance
  answers `stale-link`; each changes nothing. `ok` applies the value to every operation after it. The outcome is of
  `sce:std/link/tx_outcome.scxml`, which gains `not-lower` and `limit-short`. In `LinkChannel.tla` it is the
  machine's step `LowerLimit(i, n)`, enabled only for an `n` below the instance's limit, so the limit never rises in
  any behaviour.
- **What the host holds, it ends by saying so** (amended 2026-11-28, on the consumer's request: an end made only by a
  destructor or a reference count is no step of the model). An end that happens when a value is destroyed is not an
  event: the model of ADR 0115 has no step for it, its moment is the allocator's, a cycle of references never comes to
  it, and in Rust it may not come at all (the textbook structure, above). So every handle the host holds that the
  machine counts ends by an explicit input of the host, posted through ADR 0084's door and a step of the model.
  `Drop` stays, as a safety net that keeps the core sound, and what it does is observed as a violation of the
  contract.
  - **A link instance.** The host ends its instance by `close(instance, cause)` (C11 `<link>_close(instance,
    cause)`), `cause` `peer` (the driver saw the peer close, or lost the transport) or `host` (the host's own
    decision, its shutdown among them). Where the machine has asked to close it (`<sce:link-close>`), the host's close
    completes that request and the reason is the machine's. The `closed` event's data is the record
    `sce:std/link/closed.scxml`: `reason`, one of `asked` (the machine's close, its armed slots taken), `discarded`
    (the machine's `armed="discard"`), `peer`, `host`, `unclaimed` (D1), `restored` (D1) and `dropped` (below);
    and `unsent`, the count of armed slots returned unsent. Its `_event.origin` is the instance's handle, as for
    every event of the instance (D1).
  - **A host handle.** A document names the kinds of handle the host holds of what the machine keeps for it (a
    session, a subscription the machine delivers to, a query whose replies it hands out), each with the events that
    end it:

    ```xml
    <sce:host-handle kind="session" capacity="4" released="session.released"/>
    <sce:host-handle kind="subscriber" capacity="64" scope="session"
                     released="subscriber.released" delivery-ended="subscriber.delivery-ended"/>
    ```

    The door keeps a table of `capacity` entries per kind (the bound, ADR 0086), whose index is D4's generational
    form and whose type in the datamodel is `handle:<kind>`. The host takes an entry before it tells the machine of
    the object (Rust `inbox.host_handle::<Session>()`, or `host_handle_in::<Subscriber>(&session)` for a kind with a
    scope; C11 `<machine>_host_handle_take_<kind>`; each answering `full` when the table is), passes its index in the
    event that declares the object, and ends it by `release`, which posts the `released` event, and, for a kind that
    names `delivery-ended`, by `end_delivery`, which posts that event: the host's sink of the machine's outputs for
    the handle is gone, while the handle may still be held. Each is posted at most once, and `release` ends the
    delivery too. Their data is the record `sce:std/host/handle_end.scxml`: `handle`; `how`, `explicit` or
    `dropped`; and `scoped`, the count of handles that ended with it (below). The machine ends a handle from its side
    by `<sce:handle-end handle="h"/>`; the host's later `release` then answers `ended` and posts nothing. An entry is
    free again, its generation advanced, only when both holders have let it go: the machine by taking its
    `released` event or by `<sce:handle-end>`, the host by its `release` or by its value's end. An output addressed
    to a handle whose delivery has ended is not run by the host's adapter and is reported as
    `handle/after-delivery-end`; that is the race of two holders, not a violation.
  - **A scope ends at once.** A kind may name another kind as its `scope`, and each of its handles is then taken in
    a handle of that kind. Ending a scope's handle (the host's `release`, the machine's `<sce:handle-end>`, or the
    safety net below) ends every handle taken in it, in the same step, by one input: the scope's own `released`
    event, whose `scoped` counts them; no event is posted for each, and each of their host values answers `ended`
    from then on. A session's close is therefore one input that ends every subscription, query and publisher of it,
    as freeing a region frees every object in it (the textbook structure, above). Scopes form a tree; a cycle, or a
    scope that names no declared kind, is refused at parse (`validation/host-handle-scope`).
  - **What waits for the last run is the adapter's.** An end is a post (below), so it returns before the machine has
    taken it, and possibly while the host's adapter is still running an output for that handle. An API whose
    contract is that its undeclare returns only after the last callback has run waits in its adapter: it sets the
    entry's delivery-ended bit, after which no new run starts (the word below), waits for the runs in progress to
    finish, posts the end, and returns. The machine waits for nothing.
  - **The table lies in storage the caller may hold.** As a pool (D4), a table may own its `capacity` entries or be
    made over a span its caller lends, under the Lent contract (ADR 0146, which states it in full for ADR 0154, in
    draft): a count `c <= capacity` given at run time, the span's length checked once at construction, all zero
    when empty, the span outliving the table. An entry is one atomic word, whose layout is generated and published:
    the generation, the entry's state (free, held, ended by the machine, ended by the host), the delivery-ended bit,
    and bits left to the holder. An adapter keeps its call latch (its count of runs in progress) in those bits, so
    the check that the delivery has not ended and the latch that admits a run are one compare-and-swap of one word,
    and an end sets its bit in that word, after which no compare-and-swap admits a run. A target without an atomic
    of that width runs the transition inside the deployment's critical section, as a `shared` pool does (D4).
  - **An output's hold on an rx slot** (D4) ends when the host's run of that output returns, by the adapter's
    explicit release; an output the host keeps beyond its run copies what it keeps.
  - **A value of SCE's dropped without its end is a violation, counted and still told.** The violation is exactly
    this: a `LinkInstance` or a `HostHandle`, the values SCE's runtime hands a host, dropped without its end. An
    adapter whose own API's contract makes the drop of a handle its end (an API whose drop of a subscriber is its
    undeclare) calls `release` in that drop, and that is an explicit end, not a violation: the end is the API's act,
    made at the point its contract names. A value of SCE's dropped without its end does what the end would, and
    marks it: the instance's `closed` with the reason `dropped`, the handle's `released` (and its
    `delivery-ended`, if that was not posted) with `how` `dropped`, a scope's ending its scope as `release` would.
    The machine still learns of the end and the core stays sound, but the end is not a clean one, and it is reported
    as `link/dropped` or `handle/dropped` (the seam below). C11 has no destructor, so its ends are the explicit
    calls alone. A value the host forgets without dropping it (`mem::forget`, a leaked reference) is never seen: its
    entry stays held until the run ends, when the engine ends every instance and handle still held, posting nothing to
    a run that has ended, and a host value used after that answers `ended`. That is the one gap the safety net
    leaves, and it holds an entry of its own kind until the run's end, never another holder's.
  - **A violation is reported through a seam, which costs nothing when it does nothing.** The counters, the report
    to the trace port (ADR 0115 D4, D8) and a debug build's log are not in the runtime; they are an observer of the
    host's contract that the deployment gives, and every report named in this decision (`link/dropped`,
    `handle/dropped`, `link/unclaimed`, `handle/after-delivery-end`) goes to it. In Rust the runtime's values take
    the observer as a type parameter (`LinkInstance<L, O: ContractObserver = Unobserved>`); `Unobserved` is a type
    of size zero whose methods are empty, so monomorphisation leaves no code and no field of it, and `Counting`
    (the counters) and `Tracing` (the trace port) are the two the runtime provides. In C11 it is the seam
    `_sce_contract_violation(kind, index)`, declared by the runtime and defined by the deployment as every C11 seam
    is (ADR 0110 D2); an empty definition is removed by link-time optimisation. One program is built either way.
    The safety net itself, the posted end, is no part of the seam: the core's soundness does not wait on an
    observer.
  - **An end is never lost.** An end that finds a bounded inbox full is held in its table entry, as a refusal is held
    in its link's latch (D2), and posted when the inbox has room, before any later input of that instance or handle.
    An end is always a post, never an ask (D5), so it may be made wherever a post may: on any thread, from an
    interrupt, and inside a macrostep, where a callback ends a handle.
  - **In the model.** An end is a step of the environment, written where the environment is (a sketch; the modules
    are written with step 3):

    ```tla
    \* LinkChannel.tla (ADR 0115 D7): the host's end of instance i
    HostClose(i, c) == /\ c \in {"peer", "host"} /\ inst[i] = "open"
                       /\ inst' = [inst EXCEPT ![i] = "closed"]
                       /\ Post(Closed(i, IF asked[i] # "none" THEN asked[i] ELSE c))
    HostDrop(i)     == /\ ~HostEndsExplicitly /\ inst[i] = "open"
                       /\ inst' = [inst EXCEPT ![i] = "closed"]
                       /\ Post(Closed(i, "dropped"))
    ```

    `HostHandle.tla`, beside the connectors, states the door's handle table the same way. Its steps are
    `Take(k, s)`, `Release(h)`, `EndDelivery(h)`, `MachineEnd(h)`, `EndScope(s)` (every handle of the scope `s`
    in one step, with `s` itself), `StartRun(h)`, `FinishRun(h)` and `HostDropHandle(h)`, and an entry is free
    again only after both holders' steps. `StartRun(h)` is enabled only while `h`'s delivery has not ended, so the
    invariant `NoRunAfterDeliveryEnded` (no run of an output for `h` begins after `EndDelivery(h)`, `Release(h)`
    or the end of its scope) holds of every behaviour, and an API's promise that nothing is delivered after its
    undeclare returns refines onto it. `HostEndsExplicitly` is a named assumption of the host (ADR 0115 D6): under
    it no behaviour has a `dropped` end, so a run of the code whose trace reports one (level 5, ADR 0115 D8) is
    refused, TLC naming the step it cannot explain, which is where a test sees the violation; the run that takes the
    assumption out (ADR 0115 D5) shows which properties stand on it. In a document's model (level 4, ADR 0115 D7) the
    end events are inputs of its alphabet, and the exploration's environment gives a handle's ends only after it was
    taken and at most once each, which is `HostHandle.tla`'s promise.

### D4. A pool is lent: run-time counts and lengths, caller-held storage, a headroom, a generational index, a shared book

The buffer-pool kind keeps its seven-state ownership machine (RFC §synth-5-E); what a holder of a slot may do is
unchanged. The generated Rust and C11 pools gain:

- **A run-time slot count and slot length under the build bounds.** `<sce:slot-count>` and `<sce:slot-size>` are
  the bounds `B` and `S`: the storage reserved at build (ADR 0086). A pool is constructed with a count `c`,
  `1 <= c <= B`, and each lending names a length `l <= S` (a link instance's negotiated slot length), so the lent
  slot is `l` bytes long. A value outside its range is refused at construction or at the lending (`Err`;
  `false`). This is U16's rule, the rule ADR 0108 D3/D4 gave a map's run-time limit: the type holds the bound, the
  value holds the limit, and the storage never grows.
- **Storage the caller holds.** A pool may own its storage, as today, or be made over storage the caller holds
  (ADR 0082) and sized at run time: `Pool::over(bytes, c, l)` takes a span of at least `c * l` bytes (aligned as the
  pool declares) and the count and length it is cut into, each within the build bounds, and the book of `B` entries
  stays the pool's own (C11: `<pool>_init_over(&pool, bytes, len, c, l)` on a `<pool>_over_t`). A deployment that sizes its arena by a negotiated
  length lends exactly what it negotiated, and the span is refused at construction when it is short or misaligned.
- **An empty pool is all zero.** The constructor is a `const fn` (C11: a static initializer), and a pool with no slot
  out is all zero bytes (state `free` is 0, generation 0), so a `static` pool lies in `.bss`, as ADR 0108 made an
  empty map.
- **A headroom.** A link names the headroom its framing needs on its pool reference, `<sce:tx-pool ref="p"
  headroom="2"/>` (none for a datagram, the length prefix's width for a stream). The envelope is encoded at the
  headroom's end; on taking the slot the link writes its prefix, at most the headroom, just in front and hands the
  two as one range. A prefix wider than the headroom is refused when the link is generated where its width is known,
  and by the take (counted, the slot returned) where it is not.
- **A slot index that crosses an interface.** A lent slot has a `SlotIndex`: the slot's number and its generation,
  `Copy`, `repr(C)` in Rust and a plain struct in C11. The generation is incremented each time the slot returns to
  `free`. (Amended 2026-12-05: one generational index, by ADR 0154's acceptance.) `SlotIndex` is SCE's one
  generational index, the type a lent map's `MapSlot` is too: `{ slot: u32, reserved: u32, generation: u64 }`, 16
  bytes laid out alike on every target, defined once in Rust (`sce_portable_bytes::SlotIndex`, which a generated
  pool re-exports) and once in C11 (`sce_slot_index_t`, `sce/slot_index.h`, which `<pool>_slot_index_t` names). A
  slot whose generation would reach `SlotIndex::RETIRED` (`u64::MAX`) is retired as it returns to `free`: no
  lending takes it again and it counts toward the count, so no slot is named twice by one generation. As a `u32`
  the generation of one slot lent and returned 10^4 times a second wrapped in about five days. A `shared` pool's
  generation word is a 64-bit atomic where the target has one and is moved in the deployment's critical section
  where it has none (Rust `critical-section`, C11 `SCE_POOL_NO_ATOMIC_64` and the critical seams). The names and
  the calls stay as this record gives them.
  Generated code holds the typestate handle (`Slot<S>`); the index crosses a trait object
  or a C ABI. `pool.reclaim::<S>(index)` (C11: `<pool>_over_reclaim(&pool, index, state)`) rebuilds the handle if the slot is in
  state `S` and its generation is the index's, and refuses otherwise: a stale or forged index is counted as an
  ownership violation (`pool/ownership-violation`) and yields nothing. `Slot::idx()` becomes `Slot::index()`.
- **A shared book.** Every transition takes `&self`; the pool's state book is interior-mutable. A pool declares how
  it is shared, `<sce:sharing>owner</sce:sharing>` (the default) or `shared`:
  - `owner`: whoever holds the drive (D5) uses the pool. The book is `Cell`s and the pool is `!Sync`; a
    transition is a load and a store.
  - `shared`: the drive and a driver context (another thread, an interrupt) both move slots, as a DMA completion
    handler does. Each transition is a compare-and-swap from the state it leaves. On a target with no
    compare-and-swap (ARMv6-M) it runs inside the deployment's critical section (`critical-section` in Rust, the
    seams `_sce_critical_enter` and `_sce_critical_exit` in C11, declared exactly when a pool is `shared`).
  The hardware-owned edges stay `unsafe` in Rust, since the caller asserts what the hardware did.
- **A slot lent to an event and its outputs.** A receive slot whose frame raised events is lent to them (D2). Its
  hold count counts the events that hold it and the outputs that borrow from it (a subscriber's delivery handed out
  after the step, D5), and the slot returns when the count falls to zero: when the last event's macrostep has
  completed and every output that borrows it has been released by the host that ran it.
- **The storage type decides what a pool keeps.** By the rule ADR 0154 gave a map (`MapStorage::Generation` is
  `u32` in lent storage and `()` in a map's own), the book, the generation, the run-time count and length, the
  headroom, the index and the lent holds belong to a pool over storage the caller holds, and the pool over its own
  storage keeps the layout and the code it had before the book: one state byte per slot beside the slots, a handle
  that is the slot's number, a lending that names no length, and transitions that take `&mut`. No document declares
  it; one document gives both types. In Rust, `Storage` gives `Owned` the state array and `Generation = ()` and every
  `SlotStore` (`Over<'a>`) the book and `Generation = u32` (`u64` since the amendment of 2026-12-05);
  `Slot<S, G>` carries `G`, defaulting to the handle of
  the pool over its own storage, and `SlotIndex`, `into_index`, `reclaim` and the rest are `Pool<Over<'_>>`'s. A
  program that owns storage whose slots must cross an interface by index makes `Pool::over` over a `&'static mut`
  buffer. In C11 each form is a header of its own: `<pool>.h` gives the pool over its own storage, the static one,
  with the includes, macros and functions it had before the book, and the lending form, `<pool>_over_t` with
  `<pool>_init_over` and `<pool>_over_*`, is `<pool>_over.h`, which includes `<pool>.h`. C11: the lending form is
  `<pool>_over.h`, and only a program that lends includes it; a unit that keeps every `static inline` it reads (a
  footprint gate built with `-fkeep-inline-functions`) then holds nothing of a form it does not use.
  `<sce:sharing>shared` alone changes the pool over its own storage: a driver context moves its slots too, which one
  state per slot cannot be shared with, so its state is the atomic book (Rust: `Owned` is a `SlotStore`; C11: the
  static pool is a `<pool>_over_t` over the header's storage behind the calls it had before the book, so a shared
  pool's `<pool>.h` includes `<pool>_over.h`, the one pool header that does). A link's send takes its transmit pool
  as its type lends: Rust through the pool's `TxPool` (`&mut` the pool over its own storage, `&` the lending type),
  C11 by two sends, `<link>_send_<row>` in `<link>.h`, which includes `<pool>.h`, and `<link>_send_<row>_over` in
  `<link>_over.h`, which includes `<link>.h` and `<pool>_over.h`.

The `queue` kind takes the run-time capacity by the same rule: `CAPACITY` is the bound, and a queue is constructed
with `c <= CAPACITY`, refused otherwise. Its full policy is unchanged (U17 is a record of its own).

### D5. The owner is whoever holds the drive; a post may be asked and answered, now or by a later reply

ADR 0084 D1 and D2 are amended.

- **The drive.** A loop's state belongs to whoever holds its **drive**: a token taken outside a macrostep and given
  back outside one. Run-to-completion is unchanged: one holder at a time, and the drive never moves inside a step.
  ADR 0084's owner thread is the case of a host that never gives it away. A host may also leave it free, and then any
  thread that calls into the loop takes it, applies its own input and what the inbox holds, runs the loop until it is
  quiet, hands out the outputs, and gives it back (flat combining). No thread need be dedicated to the loop, which is
  zenoh-pico's single-threaded and its read-task-less multi-threaded builds, and the consumer's cooperative engine.
  Rust holds the drive as a `&mut` of the engine obtained from the loop's lock; C11 as a flag taken by
  compare-and-swap (or with interrupts masked, ADR 0084's row 0); the other runtimes as their lock.
- **Outputs are handed to whoever caused them.** A macrostep's outputs (what it sends to host processors, a
  subscriber's delivery among them) are handed out by the drive's holder when the step completes. The output of an
  asked input's macrostep is handed to the asker, on the asker's thread: an ask's completion carries those outputs,
  and the asker runs them before its call returns. zenoh-c's delivery on the calling thread, and a lock the program
  holds across the call, are kept. A host may hand other outputs to other threads (zenoh-c runs a link's callbacks
  concurrently with another link's), and an ask made from such a thread is an ask of another thread.
- **An ask.** The door gains a second kind of post, which returns a completion. An asked input is answered when the
  macrostep that took it has completed, with `processed`, `unseen` (the run had ended, §scxml-3.13) or `refused`
  (the token check refused an ending), and the outputs of that step. An input the inbox refuses is refused at the ask
  and has no completion.
  - An asked input may borrow the asker's data until its completion, since the asker waits for it: the inbox entry
    holds a reference to the caller's payload, not a copy, so a put of a large payload from another thread costs no
    inbox entry of the largest payload's size. A plain post copies, since its poster does not wait.
  - If the drive is free, the asker takes it and the answer is there when the ask returns.
  - If another holds it, the asker waits (Rust `std`: `Completion::wait(deadline)`; `no_std` and C11: a slot of a
    table the deployment sizes, `SCE_MAX_ASKS`, polled or signalled by a callback). A wait takes a deadline and answers
    `timed-out`, the input staying posted; `cancel` withdraws it if the holder has not taken it yet. An interrupt
    handler may not ask, only post: it preempts the holder it would wait for.
  - If the asker holds the drive, between macrosteps (in a callback it is running for a step's output), its ask is
    applied before it returns: the input is applied, and the loop runs until that input's macrostep has completed,
    whose outputs it runs. R3069 holds: a put made in a subscriber callback has completed its delivery before the put
    returns. Inputs other threads posted before the ask are applied first, in their order; events of the holder's own
    receive coupling are not posted (D2), so none of them is applied in between, which keeps zenoh-pico's order of a
    put inside a read. The holder may hand the nested step's outputs to its callback only after that callback returns
    (the consumer's engine defers them so); the completion says the step ran, not that its outputs were run.
  - Nesting is bounded by `SCE_MAX_ASK_DEPTH`, which the deployment sizes; an ask past it is refused (`depth`) and
    applies nothing, its input not posted.
  - An ask made inside a macrostep (from executable content, through a host processor's handler) is refused
    (`inside-macrostep`): applying it there would observe an input in the middle of a step, which ADR 0084 D1
    forbids, and waiting for it would deadlock, which is `gen_server:call`'s error. A document that needs that order
    raises or sends the event itself.
- **A later reply.** An inbound event of an ask carries the asker's reply address as its `_event.origin` (ADR 0090).
  An event schema, or a link row, may declare `reply="explicit"`: its ask is then answered not when its macrostep
  completes but when the machine sends `<send type="sce:reply" target="_event.origin">` to that address, from any
  later step (`gen_server:reply`). `z_close` is such an ask: the machine arms the Close, closes the links, waits
  for their `closed` events and for its callbacks to finish, and then replies. A machine that ends with an explicit
  ask unanswered answers it `unseen`. A close asked from a callback does not wait for that callback.
- **Every runtime.** ADR 0084 holds one threading rule for every engine, so every runtime gains the drive and the ask
  with the same outcomes. Rust and C11 first, since the consumer needs them; the others in the order 0084's step list
  used. ARCHITECTURE.md's threading section states the rule once.

### D6. Another repository builds through the `sce-codegen` command line, a CMake module and a build-script helper

The supported way for a build outside this repository to generate code is the `sce-codegen` program:

- **The command line is the interface, and it covers every option.** Each option of the library's compile entries
  that a consumer uses is a flag: the views and the owned origin (`ForgeCompileOptions`), a deployment's node
  storage, the `no_std` profile, imports. A `validate` subcommand checks a document against the grammar without
  generating. `--error-format=json` diagnostics (SCE_ERROR_CONTRACT.md), `--plan` for the files a run writes, and
  `--write-deps` for the documents it read. `sce-codegen --version` prints the generator's revision and an
  interface version, which changes when a flag a consumer relies on changes.
- **Output forms.** `--emit module` (today's form) and `--emit include`, a form an `include!` can take: no inner
  attributes and no inner doc comments, and no generated tests. A consumer that commits generated code writes into its
  own tree (`--output-dir`) and checks it with `--check`, which answers whether a run would change any file and
  writes nothing. ADR 0097 is this repository's choice; a consumer may commit its outputs.
- **C and C++: the CMake module.** `cmake/SCECodegen.cmake` and `SCECodegenPlan.cmake`, installed with
  `find_package(SCE)`, are that interface, and gain one function for forge documents of every kind,
  `sce_add_forge(TARGET <t> DOCUMENTS <files> LANGUAGE c11|cpp [WITH_IMPORTS])`, declared from the plan as every
  generation is (`sce_add_algorithm` becomes a call of it).
- **Rust: a build-script helper crate.** `sce-codegen-build`, a build dependency, finds the program (`SCE_CODEGEN`,
  else `PATH`), refuses one whose interface version it does not know, runs it with `--plan` and `--write-deps`,
  and prints `cargo:rerun-if-changed` for every document read. Writing module declarations is an option, off when
  the consumer writes its own. It is the one implementation of ADR 0097's build-script flow:
  `sce_build::action::build_script` becomes a client of the same steps, so the two cannot drift.
- **`sce_build`'s library API is not an interface for another repository**, and nothing promises it. The consumer's
  build tool moves to this entry after it lands; that move is the consumer's.

## Consequences

- **A protocol machine sees only typed events,** split into messages, with the link it came from and the header it
  came under; a malformed frame reaches it only as a typed refusal that names where the frame failed, and is never
  lost to a full inbox.
- **A machine builds its own batches,** with the outcome of each step in hand, so a batch's sequence numbers, its
  priorities and its congestion policy are the protocol's logic in the document.
- **No I/O happens inside a macrostep.** The driver takes armed slots when the host polls it, and returns them when
  the hardware is done.
- **A C11 machine whose events are all typed links no JSON reader,** and a received frame is held in its rx slot, not
  copied into the inbox.
- **The pool's API changes** (`&self`, run-time count and length, `over`, `SlotIndex`, `reclaim`); a consumer that
  drives a generated pool by hand follows `docs/SCE_CODEC_CONSUMER_MIGRATION.md`'s section.
- **The owner is a role, not a thread.** A caller can wait for an effect, run the outputs it caused on its own
  thread, and be answered after several steps, without the core giving up run-to-completion or a single holder.
- **Another repository builds from a program, not a library,** so the generator's internals stay free to change.
- **A dial plan and its deadline are the document's** (amended 2026-11-28), and the handle the machine receives is the
  one a host's own open gives. A failed, cancelled or late dial leaves no link, and a restore leaves every saved
  handle stale and says so by `closed`.
- **Every end the machine counts is a step of the model** (amended 2026-11-28), made by the host explicitly. A value
  dropped without one still ends, counted as the host's violation and visible in a run's trace.

## Alternatives rejected

1. **Decode on the owner, at the drain.** The inbox would carry bytes, the owner would parse inside its loop, and a
   malformed frame would be found after the poster had moved on.
2. **A step that calls a codec (the consumer's first request, U4).** It puts the wire format inside the machine.
3. **An event schema written beside each codec.** It states every field twice; ADR 0102 §1.1 rejected it.
4. **A send that encodes one message per slot and reports failure as `error.communication` only.** A batch's
   sequence number must be given back in the same transition that learns the message did not fit; an event on the
   internal queue arrives after the transition has moved on. The outcome in a location answers at once.
5. **The host holding the batch.** It would hold protocol state (which frame is open, its sequence number) outside
   the document, which is what the consumer is moving into it.
6. **A link fixed at build.** A protocol runs several links at once, opened and closed at run time; a close is per
   link.
7. **A plain slot index across the interface.** It is reused once its slot returns; the generation refuses a stale
   holder.
8. **Always atomic, or always `&mut`.** `&mut` cannot be shared with the link that holds an armed slot while the
   session opens another. Always atomic costs a compare-and-swap per transition on a loop that needs none.
9. **A dedicated owner thread.** zenoh-pico and the consumer's cooperative engine have none; the drive passes to
   whoever calls, which flat combining makes safe.
10. **Running an ask's outputs on the drive's holder.** A program that holds a lock across `z_put` that its callback
    takes would deadlock until the deadline.
11. **Applying the owner's own ask later, as an internal event.** It would lose R3069's order.
12. **Publishing `sce_build`'s API.** Every internal type would become a consumer's dependency.
13. **A host-declared invoke type whose `sce:result` carries the handle** (2026-11-28). The host would write a
    capability as data, so it could make one up or complete with another kind's; an instance the coupling opened and
    the table minted at the completion cannot be either.
14. **A `<send>` to the host asking for a link, answered by an event** (2026-11-28). It has no cancel when the state
    is left, no deadline, no single ending and no restart on a restore; a host-run invocation has each, in the one
    ledger of ADR 0084 D5, and a second lifecycle beside it would be a copy.
15. **A handle that survives a restore, its host attaching a new connection to it** (2026-11-28). The protocol state
    the old connection carried (sequence numbers, open batches, what was negotiated) would be read against a
    transport that never carried it; a resumed session is the protocol's handshake.
16. **A link or a handle ended by its value's destruction alone** (2026-11-28). The model has no step for it, its
    moment is the allocator's, a cycle of references never reaches it, and `mem::forget` skips it.
17. **A destructor that refuses: a drop bomb, a `Drop` that panics unless the value was ended** (2026-11-28). A
    panic in a `Drop` that runs while the thread unwinds aborts the process, and the last reference of a C ABI's
    value is counted down in a program that cannot be told why; the safety net keeps the core sound and the
    violation observed.
18. **Compiling the reports out by a build switch (a Cargo feature or `cfg`, a preprocessor macro)** (2026-11-28,
    the consumer's review, 11(b)). The goal, no cost when nothing observes, is taken; the means is not. A switch that
    compiles code out is a second program that nothing tests unless it is built both ways, which ADR 0110 D2 refuses
    ("It never becomes a preprocessor switch"). The observer seam reaches the same cost with one program.
19. **One invocation that walks a list of locators by the host's plan** (2026-11-28, the amendment's first text). A
    protocol's profiles differ in the order, the retries and what a failure takes out, which is protocol logic outside
    the document, and a list that mixes schemes cannot share one link kind's framing.

## Order of work

1. This record.
2. The pool (D4), Rust and C11: run-time count and length, `over`, the all-zero empty pool, the headroom,
   `SlotIndex` and `reclaim`, the `owner` and `shared` books, a slot lent to events, with the kind's conformance
   fixtures; the queue's run-time capacity. Landed with this step: the pool and its conformance contract,
   `tests/forge/conformance/buffer_pool/pool_contract.json`, which the Rust and C11 arms both run. The hold count of a
   slot lent to events and `take_prefixed` are the pool's; the receive coupling (step 5) and the take (step 3) drive
   them. The queue's run-time capacity has not landed. Amended (2026-11-28): the first landing made every pool lend,
   and a consumer measured what an MCU pool that lends nothing then paid (C11 at `-Os`: a pool's text from 820 to 2914
   bytes, its state from a byte per slot to a 24-byte line; Rust: a 4-byte handle grew to 8 on a 32-bit target, and
   every lending checked a run-time length and stored a book line). The storage type now decides it, as a map's does
   (ADR 0154): the pool over its own storage keeps the layout and the code it had before the book, and only the
   lending type, `Over` and `<pool>_over_t`, keeps the book and the generation. The contract runs against each pool's
   lending type, and each arm holds the pool over its own storage to that layout.
   Amended again (2026-11-28): the C11 header still held both forms, each `static inline`, and a footprint gate
   that keeps every inline function a unit reads measured a pool's text at 3434 bytes where the header before the
   book gave 820. The lending form is now a header of its own, `<pool>_over.h` (and a link's sends into it,
   `<link>_over.h`), which only a program that lends includes.
3. The link's transmit side (D3): stages, open, append and arm with their outcomes, the take order, the lending
   `Link` operation, the prefix, `tx-room`, `tx-idle`, `link-close` in both forms and `closed`, on the loopback fixtures
   of `tests/forge/conformance/link_events/`, which gain a lending driver and a batching link. With it (amended
   2026-11-28), the host's explicit end (D3): `close` and its causes, the `closed` record and its reasons, the host
   handle kinds (`<sce:host-handle>`, their table over lent storage and its one-word entry, `released` and
   `delivery-ended`, `<sce:handle-end>`, scopes and their one-step end), an output's hold released when its run
   returns, `Drop` of SCE's values reported as `link/dropped` and `handle/dropped` through the contract observer
   (Rust's type parameter, C11's seam), an end held while the inbox is full, `<sce:link-limit>`, and the steps of
   `LinkChannel.tla` and `HostHandle.tla` with `NoRunAfterDeliveryEnded`; each with a fixture that ends explicitly
   and one that drops, whose trace the model refuses. Amended (2026-12-05): the decisions its first part made, and
   the order of what remains of it, are the amendment of that date at the end of this record.
3a. A machine asks for a dial (D1, amended 2026-11-28), before step 4, whose fixtures open their links by it; the link
   table and its handle type are taken into this step from step 4. `sce:link-dial`, one locator per invocation, its
   registration per link kind, the deadline of the dial alone, the minted handle and the `opened` record with
   `streamed` and `reliable`, `<sce:opened>`, the `dial_failed` record, the completion the token check refuses
   handing the instance back, the unclaimed handle, the saved table's generations (in the saved unit only) and the
   `closed` a restore posts, and the dial's steps in `LinkChannel.tla`; Rust and C11, on the loopback fixtures, with
   a dial that completes, fails retriably and not, passes its deadline, is cancelled, is completed after its cancel,
   and is running when the machine is saved, and a document that walks two locators of two link kinds.
4. A machine imports a link (D1): the grammar, link handles (their table from step 3a), record views as event types,
   `decode`, `each`, row inputs, and the refusals.
   Written (2026-12-07): the decisions it made are the amendment of that date at the end of this record.
5. The receive coupling (D2): one event at a time under the drive, typed posts otherwise, rx slots lent to events,
   the refusal record and its latch; `<send type="sce:link">`; held end to end by a machine that talks to itself over
   a loopback link in Rust and C11, with the same scenario's trace compared between them.
   Written (2026-12-07 and 2026-12-08): the decisions it made are the amendments of those dates at the end of this
   record, the last of which names what remains.
6. Typed carriage inside the C11 core (D2's last item): `wire.h` and `event_payload.h` into the `payload-text`
   unit; the c11-mcu gate gains the all-typed fixture.
7. The drive and the ask (D5): Rust and C11, then the other runtimes; ARCHITECTURE.md.
8. The build entry (D6): the flags, `validate`, `--emit include`, `--check`, the interface version,
   `sce_add_forge`, and the `sce-codegen-build` crate, with this repository's build scripts moved onto its steps.
   Amended (2026-12-08): the entry of a build that is Bazel's, and what it leaves in order, are the amendment of that
   date at the end of this record.

## Open questions

- None for this record. U17 (a full queue's policy) reopens ADR 0062 in a record of its own (order item 4b); U7 (a
  pool of statechart instances chosen by a run-time key) is item 4c.

## Review of the amendment of 2026-11-28

The consumer reviewed the amendment the day it was written and made twelve points. Each is answered here and the
text above carries the answer.

| # | Point | Answer | Where |
|---|---|---|---|
| 1 | Who owns the dial plan | Taken: one invocation dials one locator; the order, the retries, the backoff and the deadline of the whole open are the document's, and the sentence that gave them to the host is gone | D1, "One invocation dials one locator; the plan is the document's"; Alternatives rejected, 19 |
| 2 | A list of mixed schemes; partial connectivity | Taken, as a consequence of 1: one invocation per locator, of that locator's link kind, and further invocations while links are held | D1, the same bullet |
| 3 | A typed failure | Taken: `sce:std/link/dial_failed.scxml`, `cause` (a closed enum) and `retriable`; the deadline carries it too | D1, "A failure is a record too" |
| 4 | What `_sce_deadline_ms` measures | Taken: the dial alone; the handshake and a deadline over both are the machine's | D1, "The deadline is the dial's" |
| 5 | Lowering `frame_limit` | Taken: `<sce:link-limit>`, which only lowers, to a value at most the one `opened` stated | D3, "A run-time frame limit, lowered by the protocol"; Order of work, 3 |
| 6 | `streamed` and `reliable` in `opened` | Taken, as properties of the instance | D1, "Its type is decided at generation" |
| 7 | One name for two operations | Taken: the invocation is `sce:link-dial`; `<sce:link-open>` stays the batch's open | D1; Amends; Order of work, 3a |
| 8 | The scope of the `Drop` violation | Taken: only SCE's `LinkInstance` and `HostHandle` dropped without their end; an adapter whose API makes the drop its end calls `release` in it, an explicit end | D3, "A value of SCE's dropped without its end is a violation" |
| 9 | A session's close ends its handles | Taken: a kind names its `scope`, and the scope's end ends every handle in it in one step | D3, "A scope ends at once"; "In the model" (`EndScope`) |
| 10 | Waiting for the last callback | Taken: the wait is the adapter's; `HostHandle.tla` holds `NoRunAfterDeliveryEnded` | D3, "What waits for the last run is the adapter's"; "In the model" |
| 11(a) | The table's entries in the caller's storage, one word | Taken: the Lent contract, and one atomic word holding the delivery-ended bit and the holder's latch | D3, "The table lies in storage the caller may hold" |
| 11(b) | No cost for the reports | The goal taken, the means changed: an observer seam (a Rust type parameter whose empty case is of size zero; a C11 seam with an empty definition), not a build switch, which ADR 0110 D2 refuses | D3, "A violation is reported through a seam"; Alternatives rejected, 18 |
| 11(c) | The generations' save code only where a machine saves | Taken: generated only into the saved unit | D1, "A saved state holds the table's generations" |
| 12 | The consumer's own release of a link by `Drop` | The consumer's: it moves to the explicit `close(instance, peer \| host)`; nothing in this record | (none) |

## Amendment, 2026-12-05: what the host holds, it ends by saying so

The first part of order step 3 is written: the observer of the host's contract, the door's table of host handles in
Rust and C11, the records an end carries, and the declaration of a handle's kind. Writing them decided what D3 left
open. Each decision is recorded here, and D3's text above is read with them.

- **The observer is a crate both runtimes share.** `ContractObserver`, `Unobserved` (of size zero), `Counting` and
  the reports they are told are the no_std crate `sce-contract-observer` (`backends/rust/contract-observer`), which
  depends on nothing. `sce-link-runtime` and `sce-rust-runtime` both depend on it and re-export it as `contract`,
  so a deployment gives one observer type for a link instance's drop and a host handle's. The reports are one enum,
  `Report`: `LinkDropped` (`link/dropped`), `HandleDropped` (`handle/dropped`), `HandleAfterDeliveryEnd`
  (`handle/after-delivery-end`) and `LinkUnclaimed` (`link/unclaimed`); `is_violation` holds of the first two only.
  The C11 seam is declared in `sce/contract.h`: `_sce_contract_violation(report, index)`, with
  `sce_contract_report_t` taking the same values as `Report`.
- **A handle's index is D4's generational index.** A handle is named by `SlotIndex` (C11 `sce_slot_index_t`), the
  index every lent entry has, whose generation is widened to 64 bits so it never wraps in a deployment's life. The
  record `sce:std/collection/slot_index.scxml` (`slot`, `generation`) is that index as a field. The record an end
  carries is `sce:std/host/handle_end.scxml`: `handle` (the index), `how` (`sce:std/host/handle_end_how.scxml`,
  `explicit` or `dropped`) and `scoped` (how many handles ended with it, at any depth; 0 for a `delivery-ended`).
- **The word holds the entry's state; the generation sits beside it.** D3 asked for one atomic word holding the
  generation, the state, the delivery-ended bit and the adapter's latch. A 64-bit generation cannot share a word that
  a 32-bit target compares and swaps in one instruction. So the entry is one 32-bit atomic word, with the generation
  and the scope link beside it. The word holds:
  - the host's value (none, live, ended) and the machine's hold;
  - the delivery-ended bit, and whether the kind's `delivery-ended` was made;
  - the ends held for a full inbox, with how each came about;
  - the end-with-scope mark;
  - a phase (settled, reserved, taking, refused, closing, retired);
  - the count of runs in progress in its high half.

  The fields beside the word change only while the word gives the entry to one party: the taker, between its
  reservation and its publication, or the step that let the entry go, while the word is closing. Every transition is
  still one compare-and-swap of the word, so the check that the delivery has not ended and the latch that admits a
  run remain one step (`NoRunAfterDeliveryEnded`). An empty entry is all zero. An entry whose generation reaches the
  retired value is never taken again (ADR 0154, D2). The layout is published: Rust `host_handle::word`, C11
  `SCE_HOST_HANDLE_WORD_*`.
- **A scope is linked by its index, and in C11 by its slot.** A handle taken in a scope keeps the scope's index beside
  its word. A take in a scope and the end of that scope order themselves through the reservation phase and a
  sequentially consistent fence on both sides: either the take sees the scope ended and gives the entry back, or the
  scope's end sees the taken handle and ends it. The C11 table keeps the scope's slot alone, which needs no 64-bit
  atomic. That is sound because a scope's slot is free again only after every handle taken in it has ended.
- **The API.** Rust `sce_rust_runtime::host_handle`:
  - the table and its operations: `HandleTable::over` (over a lent span of `HandleEntry`), `take`, `take_in`,
    `holds`, `machine_end`, `taken`, `flush` and `end_run`;
  - the host's value: `HostHandle`, with `release`, `end_delivery`, `close_delivery`, `runs` and `start_run`
    (a `Run` guard);
  - the inbox, behind `EndSink`, whose `post` gives an end back when the inbox is full;
  - the answers: `EndAnswer` (`Posted`, `Held`, `Untold`, `Ended`), `TakeRefused` and `RunRefused`.

  C11 `sce/host_handle.h`: `sce_host_handle_table_init`, `_take`, `_take_in`, `_release`, `_end_delivery`,
  `_close_delivery`, `_runs`, `_start_run`, `_finish_run`, `_holds`, `_machine_end`, `_taken`, `_flush` and
  `_end_run`. The door's generated names (`inbox.host_handle::<Session>()`, `<machine>_host_handle_take_<kind>`)
  call these.
- **The machine-side end of a scope in C11 is two steps.** It marks the end on the scope while keeping its hold, ends
  the handles taken in it, and only then lets go. So no take in the scope's slot can begin before every handle of
  the scope has ended.
- **C11's ends are explicit.** C11 has no destructor, so a C11 host's value is ended only by its calls, and the
  C11 runtime raises only the reports that are no violation of the host's.
- **The declaration.** `<sce:host-handle kind capacity [scope] released [delivery-ended]>` is a direct child of
  the `<scxml>` root, in `schemas/sce-forge-ext.xsd`, read into `SCXMLModel::host_handles`, rendered on the
  statechart page and read back. `kind` is an identifier (a letter, then letters, digits or `_`) and `capacity` a
  positive `u32` (`validation/attribute-rule-violated`). Two declarations of one kind are `validation/duplicate-id`.
  A `scope` that names no declared kind, or scopes that lead back to the kind they start from, are
  `validation/host-handle-scope`. A fault met further along the scopes is refused at the declaration it belongs to.
- **What remains of step 3, in order, each built before the next.**
  - (a)-(d), one step: the datamodel type `handle:<kind>`, the typing of each kind's `released` and
    `delivery-ended` by `handle_end`, `<sce:handle-end>`, and the generated door with a table per kind over
    static storage. In that door, the table's `EndSink` posts into the inbox, and its `flush` and `taken` are
    part of the run loop.
  - (e): the `Tracing` observer and the trace's refusal of a dropped end. The steps of `HostHandle.tla` go into
    the next version of the one run trace format, through the versioning D17 2c is giving it now, so there is
    one format, one reader and one judge, not a second trace.
  - Then step 3a.

## Amendment, 2026-12-06: the build entry

Order step 8 is written: the flags, `validate`, `--emit include`, `--check`, the interface version, `sce_add_forge`
and the `sce-codegen-build` crate, with this repository's build scripts moved onto its steps. Writing them decided
what D6 left open. Each decision is recorded here, and D6's text above is read with them.

- **A build that watches files asks for `--reads`, not `--write-deps`.** A depfile names one target and the
  prerequisites a make-style tool compares against it, which is what a CMake command needs. Cargo asks another
  question: which paths to watch. `--reads <file>` answers it: the files the run read, the paths it looked for and
  did not find, and the tools outside the program it shaped its output with. `sce-codegen-build` watches each
  file read, and for each absent path the nearest directory above it that exists (never a root of the file system),
  so a document put where the run looked starts the build again. A run that could not record what it read writes
  no list; the crate then watches each document's directory and each include directory.
- **The include form declares each unit by its path, and leaves the unit as it is.** `--emit include` writes,
  beside each Rust unit `<unit>.rs`, a file `<unit>.include.rs` that declares it by its absolute path
  (`#[path = "..."] pub mod <unit>;`), and leaves out the `mod.rs` and each unit's tests (`<unit>_test.rs`). A
  machine's `<machine>_sm.rs` is declared as the compiled machines declare theirs, and its items are brought up
  beside the declaration. D6 asked for a form without inner attributes and inner doc comments, so that
  `include!` could take the unit itself. A unit included by its path keeps them, and with them the lint budget
  each unit is audited for, so the form is the declaration and not a second spelling of the unit. A declaration
  is generated code and carries the `SCE-MAP:` marker of the unit it declares, read from the unit, in the item
  form (an outer `#[doc]` and its `//` line), which `include!` takes. The form is Rust's alone: `--emit include` with another language is a usage error. The crate asks for it by default for Rust.
- **`--check` is the name a consumer uses for `--assert-unchanged`.** It is an alias of that global flag, and a
  run that finds a file it would change exits 1 with `forge/generated-output-changed`, as `diff` does
  (SCE_ERROR_CONTRACT.md §6 row 1); every other refusal keeps its own status. The run's manifest is held until the
  tree is judged and printed only when nothing differs, so a failing check writes nothing on standard output. The
  crate reads 0 as unchanged, 1 as changed, with the diagnostics, and anything else as a refusal.
- **The interface version is the crate's to state.** `sce-codegen --version` prints the revision and then a line
  `interface <n>`. That line is written by a macro of `sce-codegen-build` (`interface_line!`), which the program
  is built with, so the program and its client state one number. The crate refuses a program that states no
  interface, or one not in `KNOWN_INTERFACES`. The interface is 1.
- **`validate` reads the grammar and nothing past it.** A forge document is expanded and parsed with its imports,
  and a statechart is parsed with the include directories given. Nothing is generated or written, and a document
  that parses exits 0. Whether a document can be generated is `check`'s question, which is unchanged.
- **A deployment's node storage reaches a run through its deploy input.** D6 listed it among the options a
  consumer sets. It needs no flag of its own: the deployment that declares it is the run's `--deploy`, which the
  crate's `Generation::deploy` and `sce_codegen_generation`'s `DEPLOY` pass. The views, the owned origin and
  `no_std` are the flags `--views`, `--owned-origin` and `--no-std`.
- **`sce_add_forge` declares a set with its imports as one run.** Without `WITH_IMPORTS` each document is a
  generation of its own. With it, the set is one generation, declared through `sce_codegen_generation(... DOCUMENTS
  ... WITH_IMPORTS)`, which the module runs as `generate --with-imports`: one command, one depfile, and every
  file the plan names. `LANGUAGE` is `c11` or `cpp`, the languages a CMake target compiles. `sce_add_algorithm`
  is a call of it for one document in C++, and declares no command of its own.
- **`sce_build::action::build_script` takes the crate's steps.** What Cargo is told (`build_variable`,
  `rerun_if_changed`, `nearest_directory`), the modules a build placed (`modules_in`) and their declarations
  (`write_module_declarations`, `ModuleDeclaration`) are the crate's, and the script's errors carry the crate's.
  The crate depends on nothing and holds the workspace's Rust floor, so a consumer's build script compiles it
  alone.
- **Two consumers outside the workspace hold the entry.** `tests/install_tree_consumer` gains a probe that
  generates a standard algorithm and the one it imports through an installed SCE's `sce_add_forge`, and
  `tests/codegen_build_consumer` is a crate of its own workspace whose build script generates through
  `sce-codegen-build`. `scripts/gate install-consumer` builds and runs both.

## Amendment, 2026-12-06: the door is written, and its runs are judged

Order step 3's (a)-(e), named in the amendment of 2026-12-05, are written. Writing them decided what that amendment left
open. Each decision is recorded here, and D3 and that amendment are read with them.

- **The door is generated per machine and attached to its engine.** A machine that declares kinds generates, in Rust,
  `<Machine>HostHandleStorage` (the entries of every kind, every one empty, made in a constant) and
  `<Machine>HostHandles` (a table per kind over them, the tables of the kinds scoped in each held by it), both of which
  a deployment declares in `static`s; `Engine::attach_host_handles` gives the engine the door. In C11 the entries and
  tables are held beside the inbox in the machine's struct and built with it, and a machine that keeps host handles
  refuses to compile without an inbox. Either way the engine tells the table each end it takes off its external queue,
  flushes the held ends once it has drained its inbox, and ends every handle still held when the run ends. A lane
  whose machine keeps no table (Go, Kotlin, Python, Swift, C++) refuses a document that declares a kind, by name.
- **Each step of a table is told to the contract observer.** `ContractObserver::stepped` (a default that does nothing)
  is told a `DoorStep`: a step of one handle (`HandleStep`: the action of `HostHandle.tla` it is, the kind's name and
  the handle's index) or the run's end (`RunEnd`), which the generated door tells before its tables end their
  handles. A run the adapter did not start is the step `RunRefused`, which is no action of the model: it is where the
  model has no `StartRun` enabled. `close_delivery` tells no step, and the C11 tables tell none.
- **The steps go into the one run trace.** `Tracing<P, O>` sends each step to its port and passes each report to the
  observer it wraps. Version 3 of the run trace format adds a top-level `handles`, one entry per step, each with
  `after`, the count of the run's steps that were over when it was taken. Every lane's writer moved to version 3; the
  Rust lane alone writes door steps.
- **The model ends the run.** `HostHandle.tla` gains `RunEnd`: the machine lets go of every entry, every live value
  answers ended, and the inbox and the held ends are never taken. `HostHandle.cfg`'s count of distinct states in
  `docs/formal/models.json` changes with it and is recorded again by `sce-codegen formal models --record`.
- **A door's runs are judged by the traces judge.** The traces manifest's `doors` names a recorded run, the model and
  the configuration, the model's kinds the door's kinds stand for (`sessions`, `subscribers`), the configuration's
  invariants checked at every state, and its altered runs; or `refused_at`, the step a configuration refuses it at.
  Slot `s` of the sessions' kind is entry `s + 1` and of the subscribers' kind entry `Cs + s + 1`. The judge holds the
  generations itself (a slot's first take at 0, each next at one more, every other step at the last take's) and
  refuses a run whose steps the model cannot name before any checker runs. TLC alone judges a door's run, in a second
  or two, so its units weigh nothing in the parts of the plan and ride beside a document's. An altered run changes one
  field of one step, and may change a step into another that says the same fields: a `run-refused` made a
  `start-run` is refused there, as an output run after its delivery ended. `after` is not judged: the door's steps
  are judged apart from the machine's.
- **The recorded runs.** `tests/forge_link_events.rs` writes two runs of `link_events_subscribers` through
  `Tracing` and holds them byte for byte to `HostHandle.explicit.rust.json`, which holds under `HostHandle.cfg` with
  `NoRunAfterDeliveryEnded` among its invariants, and `HostHandle.dropped.rust.json`, which holds under
  `HostHandle_with_drops.cfg` and is refused at its drop under `HostHandle.cfg` (`HostEndsExplicitly`).
- **What remains.**
  - A run refused between a `close_delivery` and the `end_delivery` after it is a correct run the judge refuses,
    the model having no closed delivery that is not yet told; and the model has no `end_delivery` of a session's
    kind. Each waits on the model's next change.
  - Then step 3a.

## Amendment, 2026-12-06: a machine dials, and keeps the table of its links

Order step 3a, D1 as amended 2026-11-28, is written in Rust and C11 over the loopback fixtures of
`tests/forge/conformance/link_events/` (`link_events_dialer`, which imports `link_events_dialed` and
`link_events_datagram`). Writing it decided what D1 left open. Each decision is recorded here, and D1 is read with
them. Nothing of step 4 is written.

- **The records are the link library's.** `sce:std/link/opened.scxml` (the instance's handle, its limits, `streamed`
  and `reliable`), `dial_failed.scxml` and `dial_cause.scxml` (why a dial failed and whether it may be tried
  again) are added; the link trees generate `slot_index`, which `opened` names as a sibling. A link declares the
  bound of a machine's table of it, `<sce:instances capacity>`, and the event the host's own open posts,
  `<sce:opened event>`. A statechart's `<sce:import kind="link">` is a table kind and `link:<alias>` the type of its
  handle. A lane with no link table (Go, Kotlin, Python, Swift, C++) refuses a dial by name, under
  `validation/link-dial-invoke`.
- **An instance enters the table in two ways, and both mint its handle there.** A dial's one accepted completion, or
  the host's own open of an instance. A completion the token check refuses (after a cancel, a deadline or a restart, or
  a second one) mints nothing and hands the instance back to the host. A dial's deadline, a failure the dialer
  reports and a table with no free entry each end the dial with `dial_failed`; a full table is `resources`, which
  may be tried again, and its instance is handed back. A record's generation crosses as the text of its decimal
  digits, so a 64-bit generation is never rounded.
- **A handle is claimed by the token of the event that carries it.** The handle event is the instance's first. If
  the macrostep that takes it selects no transition, the only copy of the handle is gone: the engine closes the
  instance (`unclaimed`), tells its dialer to close what it opened, posts the link's `closed` and reports
  `link/unclaimed` at the slot. A handle event that cannot be queued is unclaimed at once.
- **A host cannot end a dial as it ends other work.** A dial ends by its completion, its failure, its deadline or its
  cancel; the host's general ending of a host-run invocation refuses one.
- **A saved state holds each entry's generation and whether it was open, never an instance.** The member `links`
  of a format-4 session holds them by the alias of each link, an addition the `pre-release` format took without a
  format step. A restore closes every entry that was open, its generation advanced so each saved handle that named it
  is stale, and posts `closed` (`restored`) behind the saved queue. A dial running at the save starts again,
  restarted, under the identity it had; it is not told it was interrupted, a dial having no effect a second attempt
  repeats.
- **The steps are told and judged.** Each step of a table is a `LinkStep` told to the contract observer and written
  by `Tracing` into the run trace's `handles` (version 3) as an op: `start-dial`, `end-dial`, `complete-dial`,
  `host-open`, `host-close`, `claim` and `unclaim`. The traces manifest's `links` names a recorded run, the
  tables `LinkChannel.tla`'s steps are taken of, the invariants and the altered runs; a step of another model is a
  stutter, so a refusal names its own step. `tests/forge_link_dials.rs` holds its run byte for byte to
  `LinkChannel.dials.rust.json`; a restored run is a new trace.
- **In C11 the machine serves dials itself.** `sce:link-dial` is served by the machine while any dialer is
  registered, not through the registry of host invokers, so installing or restoring the registry cannot replace it.
  Claims are tracked by token in the machine's struct and settled when its event ends. A host registers its dialers
  again after a restore, before the first step, the restore making the machine anew. A C11 table tells no steps, and
  a report goes through the contract seam (`SCE_CONTRACT_LINK_UNCLAIMED`). A machine with no host invokers counts the
  tokens of its handle events itself, saved as `hostinvoketoken`.
- **What remains.** Step 4.

## Amendment, 2026-12-07: a machine imports a link

Order step 4, D1, is written in Rust and C11 over the loopback fixtures of `tests/forge/conformance/link_events/`:
`link_events_session`, whose rows decode a greeting (`link_events_greeting`) and a list of items
(`link_events_batch` of `link_events_item`) behind the framer, and the machine `link_events_sessions`, which imports
it. Writing it decided what D1 left open. Each decision is recorded here, and D1 is read with them. Nothing of step 5
is written, and nothing of the lending transmit side (`batch.rs`, `link_batch.h`) or of `LinkChannel.tla` changed:
the model's deliveries carry no type, so typing them takes no step of its own.

- **The grammar.** An `<sce:inbound>` row takes `decode="C"`, the codec its value is decoded by, `each="F"`, a list
  field each entry of which is an event of its own, and `<sce:input name expr>` children, each the value of a flag
  input of the row's codec (ADR 0100 §1.4), read from the framer's decoded frame as `when` is. An input of a row that
  names no codec is refused at parse (`validation/attribute-rule-violated`), since the framer's value is decoded from
  the bytes alone, and an input bound twice is `validation/duplicate-id`. The rows round-trip through the page, the
  xsd and the forge-ast schema.
- **One judge, two readers.** `forge::link_rows::judge` holds a row to its codec: a codec that takes its variant's tag
  from its caller is refused, since a row hands its decode the bytes and its inputs alone; every flag input the codec
  takes is bound, and no input names one it does not; and `each` names an `<sce:repeat>` field that every value holds
  (no `sce:present-if`). The link's generation and a machine's import read the row through it and refuse in its
  words, `generate/invalid-config`, prefixed by the link's name; so do a codec the link does not import and rows of
  one event that decode values of two codecs. Each input is a flag input's width, a `uint8`.
- **A row's value is decoded behind the framer's.** `decode` reads the bytes after those the framer read, the header
  and the body of a layered protocol, and a row that names no codec carries the framer's own value. A value its codec
  refuses is the link's refusal, as a frame the framer refuses is, and raises nothing. A row that names `each` raises
  its event once for each entry, in the list's order, all of one frame. The codec of an entry is spelled from its own
  document's name, so the link imports the codec it decodes by and not the codecs that one holds.
- **The pump hands each event its value, typed.** The inject callback a link's pump calls takes the event and its
  value together: in Rust `&<Link>Received<'_>`, an enum with a variant for each value a row carries and
  `event()`; in C11 `const <link>_received_t *`, the event and a union of the values, each member `ev_` and the
  event's constant in lower case. Every pump's callback moved to it; the receive coupling (step 5) is its reader.
- **A row's event carries the record view of its value.** The event's data is a record the build derives (ADR 0102
  §1.1): `link`, the handle of the instance it came from (the record `slot_index`, as a dial's `link` is); `header`,
  the framer's view, where the row names `decode` or `each` and the framer says a field; then each field the value
  says, flattened into the data, and none its encoding derives (a count, a length, a flag a gated field is announced
  by). A field a value may not hold is an `optional`, a nested codec a record of its own, a list a list of those
  records under its `max-count`, a run of text or bytes held to its declared bound. A value of a codec that is not
  positional or is a variant, and a field of an enumeration, a chain of entries, a list a value may not hold, or a run
  of no bound, is not held yet: `generate/unsupported-feature`, naming the field and the import. The records are
  named `<Codec>View` and `<Event>Row` (identities `<codec>#record-view` and `sce:link-row#<link>#<event>`), and
  one the document already holds a record under is `validation/duplicate-id`.
- **The handle is `_event.data.link`, not `_event.origin`.** D1 named the origin. A typed machine holds
  `_event.origin` as text for every event, where a handle is a record its table minted; and every other event of a
  link (`done.invoke.<id>`, `opened`, `closed`) carries its handle as `link`. A row's does too, so every event of a
  link names its instance one way, and step 3a's rules hold it: `_event.data.link` is stored only in a variable of
  the type `link:<alias>` (`SCXMLModel::link_carried_by`).
- **Rows of one event carry one value.** Rows may share an event, as a greeting's narrow and wide forms do, chosen
  apart by `when` and decoded by inputs of their own, when their values are of one codec and each holds the header or
  none does. Rows of one event whose values differ are refused by the judge's reader.
- **A row's event is an event of the link's table.** It has no inject seam in either lane, as `opened` and
  `closed` have none: the receive coupling raises it, for an instance the table holds. A row's event another link, a
  link's table or a host handle's end posts too is `validation/duplicate-id`.
- **One event, one type, by a code of its own.** A row's event an imported event schema types too is
  `validation/link-row-typed-twice`, the code D1 asked for. The derived records are bound into the map the imported
  schemas are read from, so the receive and send checks and `sce:interface="closed"` read a row's event as an
  imported schema's.
- **The lanes are step 3a's.** Rust and C11 import a link and type its rows; every other lane, a no_std Rust machine
  and the Interpreter refuse the import by name (`generate/unsupported-feature`), as step 3a decided in place of D1's
  `codegen/mcu-class-kind-on-non-mcu-language`.
- **What remains.** Step 5: the coupling hands each value the pump decodes to the machine as its row's event, with the
  handle of the instance it came from, and `link_events_sessions` is run over the loopback link.

## Amendment, 2026-12-07: a deployment's limits reach both entries, and a consumer calls a seam

A consumer that calls a seam of its own through both build entries is written, `tests/seam_consumer`. Writing it decided
what the entries lacked for it. Each decision is recorded here, and D6 and the amendment of 2026-12-06 on the build
entry are read with them.

- **`sce_add_forge` takes the limits a deployment sets.** `LIMITS name=N...` passes each entry as `--limit name=N` to
  every generation of the call, one document's and a set's alike, as `Generation::limit` does for the crate. A bound a
  document names (`string[label_max=8]`) is then generated at the deployment's number from either entry, so a seam's
  text and the text of the machine that imports it move together. The limits are the generator's to read and refuse,
  and a name no document of a generation carries moves nothing there. `sce_add_state_machine` takes no `LIMITS`: no
  consumer of it needs one yet, and it gains the argument in the same shape when one does.
- **The consumer is a fixture of both entries.** Its statechart `documents/kiosk.scxml` imports the seam
  `documents/dispenser.scxml`, whose label is bounded by the named limit `label_max`. Its crate's build script
  generates both through `sce-codegen-build` with `label_max` at 16, and its tests run the machine through the seam's
  checked caller of the crate's body, to a completion, a broken postcondition and a late return. The probe `seam` of
  `tests/install_tree_consumer` is a C project that generates the seam's C11 header through an installed SCE's
  `sce_add_forge` with `LIMITS label_max=16`, and compiles and runs a C11 body and a world against it with warnings as
  errors. `scripts/gate install-consumer` runs both, and docs/SCE_SEAMS.md section 4.3 walks through them.
- **The C11 program calls the body itself.** No C11 machine calls a seam: the checked caller, the call site and the
  delivery of the completion are not written for C11 (docs/adr/0170, the amendment of order step 4, item 13). That is
  the generator's work and not the entries': `sce_add_forge` already generates and adds what such a machine would
  include. When the C11 caller is written, the probe gains the machine of `kiosk.scxml`.
- **A C11 seam of a byte string is not built against an install yet, and the C runtimes are to be installed
  apart.** Such a header includes `sce/forge/bytes.h`, the C forge runtime's. The install ships the C++ forge runtime
  under `include/sce/forge`, and the C runtime's headers of the same names are not installed: beside the C++ runtime's
  they would collide. The structure decided is that the C runtimes, the forge runtime and the seam runtime, are
  installed as exported targets of their own, each under an include root of its own, so a C project links the target
  whose headers it includes and a C++ project's `sce/forge/*.h` stays the C++ runtime's. An include root shared by both
  runtimes would make which header a project reads depend on the order of its include paths, and renaming the C headers
  would break every C project that names them. Until the install is written so, the consumer's seam holds texts and
  integers alone, whose header includes nothing of SCE's.
- **The C runtimes are installed so, each under a root of its own.** The install lays them out below
  `include/sce-c`, one directory per exported target, as the source tree holds them one directory per target:
  `include/sce-c/forge-runtime` holds the C forge runtime's `sce/forge/*.h` (`SCE::forge_runtime_c`, the name of its
  in-tree alias), `include/sce-c/runtime` the C11 runtime's header tier, `sce/*.h`, which those headers include
  (`SCE::sce_c_runtime`, which the forge runtime links), and `include/sce-c/seam-runtime` the standard seams' headers,
  `seams/generated/*.h`, which the forge runtime's pump of a batching link includes (`SCE::seam_runtime_c`, which links
  the forge runtime its byte strings are held in). Each target names its own directory and no other on its install
  interface. A root per target, rather than one root shared by the three, makes the include path a target gives name
  its headers alone: a C project that includes a header of a target it did not link fails to compile, rather than
  reading it through another target's root, and a target compiles the same headers in a build tree and from an
  install. The bodies of the standard seams are not installed; a deployment links the body of the seam it runs.
- **A C project finds them as components of their own.** They are the export sets `SCE_ForgeRuntimeCTargets` and
  `SCE_SeamRuntimeCTargets`, installed with the components `ForgeRuntimeC` and `SeamRuntimeC`, and
  `find_package(SCE COMPONENTS forge_runtime_c)` and `seam_runtime_c` (which brings the first) load them and no C++
  tier, named as the tiers' components are, after the target with `sce_` left out. A `find_package` with no
  `COMPONENTS` loads them with every tier, which links nothing.
- **`sce_add_forge` links them for C11, and a target that links both forge runtimes is refused.** `LANGUAGE c11` links
  the target with `SCE::forge_runtime_c` and `SCE::seam_runtime_c`, and refuses a configuration that declares
  neither, naming the component. Each forge runtime sets the compatible interface property `SCE_FORGE_RUNTIME`
  (`cpp` and `c11`), so CMake refuses a target that links both when its build is generated: the order of its include
  paths would otherwise choose which `sce/forge/algorithm.h` it reads. Generated C11 is compiled by a target of its
  own; C++ over a C11 body, which waits for the C11 caller (docs/adr/0170, the amendment of order step 4, item 13), is
  a decision of its own when it is written.
- **The consumer's seam of a byte string.** `tests/seam_consumer/documents/receipt.scxml` holds a
  `bytes[code_max=8]`, and the probe `seam` finds the C runtimes alone, generates it beside the dispenser with
  `code_max` at 12, and runs its C11 body. The probe `mixed` links `SCE::sce_base` and `SCE::forge_runtime_c` in
  one target, and `tests/install_tree_consumer/run.sh` holds its configure to failing on `SCE_FORGE_RUNTIME`.

## Amendment, 2026-12-07: a stream is framed by its framer's header, and what the pump refuses is a record

Order step 5 is begun, in Rust and C11, at the link: how a stream link finds its frames, and what its pump hands on
when a frame raises no event. A consumer's protocol frames a byte stream by its own header, an eight-byte header whose
last field is the length of the payload after it, and writes no prefix of SCE's; its documents are committed as
`tests/forge/conformance/link_events/stream_header_frame.scxml`, `stream_header_message.scxml` and
`stream_header_link.scxml`, as given. Writing it decided what D2 and D4 left open. Each decision is recorded here,
and D2 and D4 are read with them. The receive coupling into the machine is not written: its design is decided below,
and it is the next step.

- **A stream link says how its frames are bounded.** By a prefix of its own, the default: the link writes a length
  into the headroom in front of each frame (D4) and reads it back. Or by its framer's header,
  `<sce:framer ref="C" length-field="F" length-counts="following|frame"/>`: the frame is the framer's header and the
  bytes its field `F` counts (`following`, the default), or as many bytes as `F` counts, the header among them
  (`frame`, an IPv4 total length). The link then writes nothing of its own: a frame is the bytes its outbound codec
  writes, so every outbound row encodes by the framer and a slot keeps no headroom (`LinkChannel::framed_by_header`,
  `sce_link_channel_init_framed_by_header`); the generation refuses either otherwise. `length-counts` without
  `length-field` is refused at parse. `sce:std/link/opened.scxml` says both framings.
- **The header is the framer's leading fields of fixed width.** It is the run of the framer's fields from its first
  byte that are each of fixed width and present in every frame, so the header alone places each of them; the length
  field is one of them, an unsigned integer of one to four whole bytes in a byte order a peer reads. Anything else is
  refused at generation, `link/framing-length-field`, naming the link, the framer, the field and why
  (`forge::link_framing`). That is a length field decoder's textbook shape: a header of fixed length, a length field
  at a fixed offset and width, and what it counts.
- **A frame is held to the slot, not to a codec.** The bound a frame is read into is the length of the slot the
  instance receives into, which the deployment chooses and `opened` states; no codec bound of the framer stands in
  for it. The reader (`sce_link_runtime::stream::Deframe`, `sce/forge/link_stream.h`) takes the stream in whatever
  pieces it comes, waits for the header, reads the length, and waits for the rest, gathering the frame into the lent
  slot.
- **An oversize frame is read past, and the stream goes on.** A header that states a length past the slot leaves the
  boundary known: the reader reads that many bytes without storing them, the pump hands on a refusal of path the
  framer and reason `oversize`, and the frames after it are read as any other. The instance stays open. A slot that
  cannot hold a header holds no frame: the pump refuses it as `oversize`, at offset 0 and with no framer value,
  before it takes any of the stream, so the stream keeps where its frames start and a slot that can hold one reads
  it from there.
- **Only a header refused loses the boundary.** A framer that is its header alone judges each header by its decode of
  the header's bytes, and a length that counts the frame and is shorter than the header is a header refused. Either
  loses where frames start: the refusal says it closes the instance, the pump reads nothing more of the stream, and
  `is_lost` answers true for the host to close it. A framer that reads past its header, as the consumer's does (its
  payload, bounded by the length field), holds no value until the whole frame is read, so it judges the frame then:
  its refusal consumes that frame alone and the instance stays open, and such a framer's header is never refused
  alone; a framer that reads a variant's arm after its fields reads past its header too. Its oversize refusal carries
  no framer value, since none exists without the payload; a header-only framer's carries the value of its header.
- **What cannot lose the boundary generates no path for it.** Whether a header can be refused is a fact of the
  document, judged once beside the length (`FrameLength::judge`, `forge::link_framing::HeaderJudge`) and read by
  every lane: a header-only framer's decode refuses a header only where a field of it reads a value from some patterns
  of its bits and not others, a closed enum's (`UndeclaredEnumValue`), or a field held to refuse (a bool, text,
  bytes); a number and an open enum refuse none. A link whose framer refuses no header alone and whose length counts
  what follows cannot lose where its frames start, so it writes no `closes`, no `is_lost` and no header judgment,
  and reads in the reader's form that ends a frame whole or oversize alone (`Deframe::feed_whole`; a NULL
  `header_ok` in C11); a header-only framer's value of a frame is then its total read, with no arm for a refusal
  that cannot come. Where the framer can refuse a header and the length counts what follows, the framer's refusal is
  the one lost header, and its refusal carries the decode's own reason (`Deframe::feed_judged`); a refusal of
  `LengthOutOfRange` is written only where the length counts the frame. The consumer's case, an eight-byte header of
  numbers under `following`, is `link_events_header.scxml`; a closed enum's, `link_events_judged.scxml`.
- **A row decodes behind the header.** Under header framing a row's codec reads the frame from the end of the
  framer's header, not from where the framer's decode stopped: a framer that reads its payload has read it already.
  Under a prefix, or for a datagram, a row reads after the framer's value as step 4 decided.
- **A row's codec refusal and a frame no row holds for consume that frame.** The frame's boundary is known, so each
  is refused and the next frame is read.
- **What the pump refuses is a record.** Every frame or value that raises no event is handed to the pump's `refused`
  as `<Link>Refusal` (C11 `<link>_refusal_t`): `path`, an enum the generator writes from the link's codec set,
  one value named after the alias of the framer and of each codec a row decodes by, and `NoRow` for a frame no
  row's `when` holds for (a link with a row of no `when` has none); `reason`, the codec's refusal, `oversize`, or
  `unmatched`; `offset`, the bytes of the frame read when it was refused; `header`, the framer's value where the
  framer read it; and `closes`, where a header can be refused: a link that cannot lose its boundary, a datagram's and
  a prefix's among them, has no such field. A codec alias spelled as another's path, or as `NoRow`, is refused at
  generation.
  D2's `dropped` is not carried: a row's codec decodes its list whole, so a refusal raises none of its entries and
  no count of the rest is read; it returns if a list is ever decoded entry by entry.
- **A document's own judgments depend only on the document.** A link checked alone and through a machine that
  imports it is judged alike: the event `<sce:closed event>` names is read as its instances' (`LinkInstances`),
  not as its batching transmit side's, so a link with no stages declares it too. Every link fixture is generated
  alone in both lanes (`a_link_document_checks_the_same_alone_as_through_its_importer`).
- **A link declares its listeners.** `<sce:listeners><sce:listener name="N"/></sce:listeners>` names each endpoint the
  host accepts instances on; the deployment binds each name to its endpoint, and the host's accept names the one an
  instance came in on. `opened` then carries `listener`, an enum of the link's names, absent for a dialed instance
  and for a link that declares none, and the machine reads `_event.data.listener` to choose per-listener values.
  `LinkChannel.tla` holds the listener as part of the instance. Rejected: two link kinds whose rows are the same,
  one per endpoint, which duplicates every row and every handle type for a fact of where the instance came from.
  Written by the amendment of 2026-12-08, "a link names its listeners", which decides what this left open.
- **The coupling's design.** The receive coupling is generated in the machine, which names the link module's types
  by the sibling convention every import uses (`super::<document>`, `#include "<document>.h"`). Under the drive it
  lends each row's event its record for the event's turn, by reference (ADR 0124, amendment of 2026-12-07): a bytes
  or text field of the record borrows the instance's rx slot and is not copied, an assignment to a variable copies it
  under that variable's bound, and the slot returns when the last event of its frame and every output borrowing from
  it are done (D4). Off the drive it posts the owned record through ADR 0084's door. The refusal record crosses into
  the machine as `sce:std/link/link_refusal.scxml` with the link's own `path` enum and its framer's view as `header`.
- **What remains**, as the next step, in this order: the receive coupling in Rust and C11; the refusal latch; the
  backpressure policies of the inbox; `<send type="sce:link">`; listeners in the machine and in `LinkChannel.tla`;
  and `link_events_sessions` talking to itself over a loopback link in Rust and C11, the same scenario's trace
  compared between them.

## Amendment, 2026-12-07: the receive coupling, in Rust

The first piece of order step 5's coupling is written in Rust: a machine receives the events its links' rows raise,
under the drive and off it. Writing it decided what the coupling's design above left open. Each decision is recorded
here.

- **The coupling is two traits the machine writes.** `<Machine>Receive`, implemented for the machine's `Engine`, has
  `receive_<alias>(link, received, header)` for each link the document imports whose rows raise events: the pump's
  `inject` calls it, and the event is processed within that call, its record lent by reference
  (`process_event_with`). `<Machine>Post`, implemented for its `EngineInbox`, has `post_<alias>` with the same
  arguments: the record is posted with the event (ADR 0084), and the engine takes it at its next boundary. `link` is
  the handle of the instance the host opened or a dial completed; `received` and `header` are what the pump hands
  on. A post the inbox does not take answers the inbox's refusal without its input
  (`InboxRefusal::map`): the host still holds the frame.
- **Every row's event rides the typed channel**, whether or not a transition reads its data, as D3's ends do: the
  record names the instance it came from, and the engine reads that back when it takes the event.
- **The handle is held to the table where the event is taken.** `StatePolicy::link_row` answers the instance a row's
  event came from. An event of an instance the link's table no longer holds, posted before its close or handed on
  after it, is discarded where the engine takes it, as a delivery its door refused is, and counted among the
  discarded external events. That is what a generational index is for: a handle outlives its instance, and every
  read of it is checked.
- **A row's text and byte string are lent borrowed from the rx slot**, as ADR 0124's amendment of 2026-12-07 writes.
  The record of a row that holds a text or a byte string is read through its borrowed form, `<Machine><Event>Ref<'e>`,
  the row's variant of `<Machine>EventData`: each text is a `&'e str` and each byte string a `&'e [u8]`, present or
  optional, and every other member is copied as it is read. Under the drive the coupling makes it of the slices the
  codec decoded in the slot, copying neither, for the one call that processes the event, and the slot returns when
  the pump's call does (D4). An assignment copies what the machine keeps into the variable's own type under its
  bound. A post makes the owned record, as every queued event carries one, and the owned record reads itself as the
  borrowed form (`data()`), so every reader reads one type. A row whose record holds no text or byte string is lent
  as the owned record by reference: each of its values is copied as it is read, and there is nothing of the slot to
  borrow.
- **The borrowed form holds a number, a truth value, a text, a byte string, an optional one of them, and a record
  of numbers and truth values.** A row whose record holds a text or a byte string beside a list, a union, or a
  record that holds a text or a byte string of its own is refused where the coupling is written, by name: a list
  lent as a slice needs elements of one type whether a slot or a queue lends them, and a nested record that borrows
  needs a copy of it whole into a variable, which the walks over a composed type do not spell yet.
- **A machine whose own readers read the wire gets the wire too.** A script engine or an autoforwarded child reads
  `_event.data` as JSON, so for such a machine the coupling writes it beside the typed data, lent
  (`process_event_with_wire`) or posted (`InboxInput::external_typed_with_data`).
- **What remains of the coupling**, before the rest of step 5's order: C11, which waits on ADR 0124's lend in the
  C11 machine (`process_with`); and the refusal record crossing into the machine as `sce:std/link/link_refusal.scxml`,
  with the link's own path enum and its framer's view as `header`.

## Amendment, 2026-12-07: a build runs a document's test vectors

The build entry's amendment of 2026-12-06 left each unit's tests (`<unit>_test.rs`) out of the include form, so a
crate that generated a codec or an algorithm through `sce-codegen-build` could not run the `<sce:test-vector>` rows
its documents state, and the rows were no test of the crate at all. A consumer asked for them. Each decision is
recorded here, and D6 and that amendment are read with them.

- **The include form writes a unit's tests when asked.** `generate --emit include --test-vectors` keeps
  `<unit>_test.rs`, the file the module form writes beside the unit, and writes beside it
  `<unit>_test.include.rs`, which declares it `#[cfg(test)] #[path = "..."] mod <unit>_test;`. The tests read the unit
  through `super`, so the two are declared in one module, and only a test build compiles them. Without the flag the
  form is as it was; the module form writes the tests always, and the flag there is a usage error. Adding the flag
  changes no flag a consumer relies on, so the interface version stays 1.
- **One generator writes the tests.** The file is the sidecar every Rust lane already wrote for an algorithm or a
  codec with rows, the one this repository's conformance harness compiles; the include form only stops leaving it out.
  The sidecar is a sibling module of its unit in both places and names the runtime by absolute paths, a codec row
  encodes into a slice through the runtime's `SliceSink`, and a text or byte string an algorithm returns is written
  into a destination in the runtime's `Inline` storage, so a crate with no allocator and no feature of its own runs
  them. The rows stay in the document as their one source; nothing is written twice.
- **The crate asks for them by `Generation::test_vectors`.** `ModuleDeclaration` gains `test`, true for a module
  `<unit>_test` placed beside the module `<unit>`, and `write_module_declarations` declares such a module
  `#[cfg(test)]` and private, beside the unit's `pub mod`. A module whose name ends so with no unit beside it is a
  module as any other.
- **`tests/codegen_build_consumer` holds it.** Its build script generates a codec with two rows, an algorithm that
  returns a byte string with three, and an enumeration, with `.test_vectors()`; the crate depends on
  `sce-forge-runtime` with no feature, denies every warning, and its `cargo test` runs the rows.
- **What each backend writes for a row** is stated in the synthesis RFC's "Test-vector integration"
  (docs/spec/synth/rfc-sce-protocol-synthesis.md), which said before that a row was checked at compile time.

## Amendment, 2026-12-08: the receive coupling, in C11

The receive coupling is written in C11, under the drive. Writing it decided what the C11 lane left open. Each decision
is recorded here.

- **The coupling is one function per link.** `<machine>_receive_<link>(sm, instance, received, header)`, for each link
  the document imports whose rows raise events, `<link>` the alias as a C identifier. The pump's `inject` calls it
  with the handle the instance was opened under, and the event is processed within that call. The machine's header
  includes the link's header by the sibling convention every import uses (`#include "<document>.h"`), and names its
  `_received_t` and its framer's `_t`.
- **The record is made in the machine's own storage and lent.** A C machine keeps no buffer of an event's size on a
  stack (ADR 0086, section 8.5 (d)), so the record of each row's event is made in a member of the machine,
  `received`, a union of one record per row's event, and lent by pointer to the call that processes the event
  through the C11 lend of ADR 0124 (amendment of 2026-12-08): the event queued marked as the one lent to, the window
  closed when the call returns. The lend of a row's event is a function of the machine's source alone
  (`<machine>_lend_<event>`): a host reaches a row's event only through its link's coupling, as it reaches no row
  through an inject seam.
- **A text is copied into the record's buffer of its bound, and a byte string is lent.** Every reader of a C machine's
  text reads a buffer that ends in a NUL (`sce_static_string_<N>_t`), and the codec's text in the slot ends in none, so
  a borrowed form would need a reader of its own for every place a text is read. The copy is bounded by the record's
  type, which is the codec's bound, and allocates nothing. A text that holds a NUL is refused: a text that ends in a
  NUL cannot hold one. This is where the C11 lane differs from Rust's, which lends a row's text borrowed from the slot.
  A byte string was copied the same way when this amendment was written. It is lent now, as Rust lends it, and the
  amendment "a C11 machine is lent a row's byte string" below records how.
- **What the coupling makes.** A number and a truth value are copied, a text as above, a byte string the row carries
  as a field of its own lent, a record field by field, an optional number, text or byte string where it is present,
  and a list of records entry by entry.
  An optional record is refused where the coupling is written, by name: the C11 codec does not hold an embedded
  record in an optional value. A value that does not fit its record (a text past its bound or holding a NUL, a byte
  string or a list past its bound) processes nothing, and the call answers false; so does a call while another
  lends, and one to a machine that is not running.
- **The handle is held to the table where the event is taken.** The machine asks, where it takes an external event
  its door admitted, whether the link's table still holds the instance the record names (`sce_link_holds`). An
  event of an instance closed since it was handed on is discarded, as a delivery its door refused is, and counted
  among the discarded external events, as in Rust.
- **What remains of the C11 coupling**: the post off the drive. The C11 inbox writes an input in its slot through a
  writer that cannot fail (`sce_inbox_post_with`), and a row's record can fail to be made, so the post waits on a
  writer that can give its slot back. Then, before the rest of step 5's order, the refusal record crossing into the
  machine as `sce:std/link/link_refusal.scxml`.

## Amendment, 2026-12-08: the post off the drive, in C11

The C11 coupling posts a row's event off the drive. The amendment above left it waiting on a writer of the inbox that
can give its slot back. It is written without one, and the decisions are recorded here.

- **The inbox's writer stays one that cannot fail.** `sce_inbox_post_with` hands its writer a slot the queue has
  already taken, and the queue's rows are the ones held to their models with a writer that always fills its slot
  (docs/adr/0084). A writer that gives a slot back is a second way out of every one of those rows, for one caller.
  The post holds the value to the record before it takes a slot, as `_inbox_post_ending` holds an ending's data to
  the slot before it posts.
- **A record is made in two steps, each a function of the machine's source.** `<machine>_row_fits_<event>` holds the
  value the pump handed on to every bound of the record (a text to its buffer and to holding no NUL, a byte string
  and a list to theirs) and writes nothing; `<machine>_row_make_<event>` writes the record and cannot fail. The drive
  calls both and lends what the second made in the machine's own storage. The post calls the first, and its writer
  calls the second on the record in the inbox's slot, so no record of an event's size is made on the poster's stack,
  which may be an interrupt handler's (docs/adr/0086, section 8.5 (d)). The slot keeps that record, but for a row
  whose record holds a byte string lent, which it keeps as the record's JSON (the amendment "a C11 machine is lent a
  row's byte string" below).
- **The post is one function per link, where the deployment declares an inbox.**
  `<machine>_post_<link>(sm, instance, received, header)`, beside `<machine>_receive_<link>` and of its parameters,
  under `SCE_MAX_INBOX > 0`. A machine built with no inbox has no context to be posted from and has only the drive.
- **The post answers which of three happened** (`sce_link_post_t`, sce/link_table.h): the inbox took the event
  (`SCE_LINK_POST_TAKEN`), the inbox had no room (`SCE_LINK_POST_FULL`), or no record holds the value
  (`SCE_LINK_POST_UNFIT`). They are told apart because what follows differs: a full inbox is the backpressure
  policy's to answer, and one that waits may post again, while a value no record holds is one no later post takes.
  The inbox counts the second among the posts it refused (`_refused_inbox_posts`) and not the third, which never
  reached it, as the Rust post makes no input of a record it cannot make.
- **The slot of `_event.data` holds every row's record.** A schema whose event a row of a link raises is an input of
  the slot (`<MACHINE>_DATA_LEN`, docs/adr/0086, section 8.1) whether or not a transition takes it, as an end of a
  host handle is. The post's writer writes the record's JSON beside the record where something reads it: always for
  a machine whose own readers read the wire (a script engine, an autoforwarded child), and otherwise in a build with
  the machine's trace port, whose run trace says an event's data in that text. With the slot so sized the JSON of a
  record always fits it. For a row whose record holds a byte string lent the JSON is what the slot keeps, in every
  build.
- **What remains**, before the rest of step 5's order: the refusal record crossing into the machine as
  `sce:std/link/link_refusal.scxml`, with the link's own path enum and its framer's view as `header`.

## Amendment, 2026-12-08: a refusal crosses into the machine

A link that names the event its refusals are posted as (`<sce:refused event="E"/>`, D2) now posts them into the
machine that imports it, in Rust. Writing it decided what D2 and the amendment of the pump's refusal left open. Each
decision is recorded here.

- **`E` is an event of the machine, raised by its link's coupling.** It is typed as a row's event is: no host injects
  it, no other producer posts it, and its record carries the handle of the instance as `link`, which the engine holds
  to the link's table where it takes the event. D2's `_event.origin` is that field, as it is for a row.
- **The standard record holds what every link's refusal says alike.** `sce:std/link/link_refusal.scxml` declares `reason`,
  `offset` (a `uint32`, the bytes of the frame read) and `closes`. The machine holds it with what the link itself
  adds: `link` and `path` before its fields, and `header` after them. `dropped` is not carried, as the pump's
  refusal carries none. `closes` is the link's own where its refusal has the field, a link whose stream can lose
  where its frames start (the amendment of 2026-12-07), and false for the refusal of any other link, which has none:
  the machine reads which it is from the link's framer as the link's own generation does (`refusal_closes`).
  The document is named `link_refusal`, for the link: `sce:std/lift/refusal.scxml` is the record a lift keeps why not
  in, the unit a document is written as is named for the document on every backend, and a target that generates
  both directories of the library into one namespace (the SwiftPM target of `backends/swift/tests`) would hold two
  units of one name. A standard document's name is its own across the library, and a test holds it
  (`every_standard_document_has_a_name_no_other_has`).
- **`path` is an enum of the link's own, and no document.** Its variants are the codecs the link's refusals name, each
  by the alias the link imports it under (the framer first, then each codec a row decodes by, in the order the rows
  first name them), and `noRow` last, numbered from 0: the values the C11 link gives its own path. One list
  (`RefusalCodecs`) orders both. The machine holds the enum under `<Link>RefusalPath`, `<Link>` the alias it imports
  the link under, so its text writes `SessionRefusalPath.noRow` as it writes a variant of an enum it imports. A path
  has the values the pump's has: one for each codec, and none yet for an entry within a codec.
- **`reason` is one standard enum for every link.** `sce:std/link/refusal_reason.scxml` holds the link's own two
  reasons (`oversize`, `unmatched`), then each failure a decode answers, under the name the vocabulary of ADR 0099
  gives it and in its order, then `other`. One field says why, whichever of the link or a codec refused, so a guard
  compares one value. The Rust runtime's refusals are an open set (an encode's, a chain hook's), and one outside the
  decode vocabulary is `other`. A test holds the enum to the vocabulary, so a failure added to one is added to both.
- **`header` is optional, and absent where the framer says no field.** It holds the framer's record view where the
  framer read the frame and nothing where the framer itself refused. A link whose framer says no field has no
  `header`, as a row of such a link has none.
- **The record is imported only where a link posts its refusals.** A document that imports a link whose
  `<sce:refused>` is declared imports `sce:std/link/link_refusal.scxml` whether its text does or not; one whose links
  declare none imports nothing more, and its machine is the one it was. The link's own document is what names the
  record in a run's closure, so a run that generates the machine reaches the record through its link.
- **The Rust coupling has two more methods for such a link.** `refused_<link>(link, refusal)` on the engine, which
  processes the event within the call, and `post_refused_<link>(link, refusal)` on the inbox, beside
  `receive_<link>` and `post_<link>`. Both make the record of the link's `<Link>Refusal`: each path and reason
  matched to the machine's value for it, `offset` held to a `uint32`, and `header` made of the framer's value as a
  row's is. The record holds no text of the slot, so it is lent by reference under the drive as an owned record is.
- **A host that drives the engine from both of the pump's callbacks shares it between them.** The pump takes `inject`
  and `refused` apart, and each needs the engine under the drive. The generated link is not changed for this: the
  host holds the engine where both reach it (a `RefCell` on one thread), as the conformance test does.
- **What is refused.** At the import: a refused event another link's table or a host handle's end posts, a
  `<Link>RefusalPath` the document already imports something under, a codec the link imports as `noRow`, and more
  than 255 codecs, since a path is a `uint8`. Where the coupling is written: a link imported as `refused_<link>`
  beside the link whose refusals `post_refused_<link>` posts.
- **What remains**: the C11 coupling of a refusal, which a C11 machine of such a link is refused by name until it is
  written. Then the rest of step 5's order: the refusal latch, the inbox's backpressure policies, the send, the
  listeners, and the machine talking to itself over a loopback link.

## Amendment, 2026-12-08: the C11 machine is told what its link refused

The C11 coupling now makes the record of a refusal, so a C11 machine of a link that declares `<sce:refused>` is
generated and no longer refused by name. Writing it decided the following.

- **Two functions for such a link, beside the rows' two.** `<machine>_refused_<link>(sm, instance, refusal)` processes
  the event within the call, its record made in the machine's own storage and lent (ADR 0124, D2), and
  `<machine>_post_refused_<link>(sm, instance, refusal)` makes it in the slot of the inbox (ADR 0084) and answers a
  `sce_link_post_t`, as a row's post does. Both take the `<link>_refusal_t` the link's header declares, so a host
  passes the pump's `refused` on with the handle of the instance and nothing more.
- **The record is made in two steps, as a row's is.** One function holds the refusal to the record and one writes
  it, since the inbox's writer cannot give a slot back. What the first holds: the path is one the link declares, and
  each text and byte string of the framer's value fits its buffer. A refusal it does not hold is answered `false`
  under the drive and `SCE_LINK_POST_UNFIT` off it, and is not counted as a post the inbox refused.
- **The machine's enum of a path is named `refusal_path_of_<link>`, the link's name last.** A C11 machine declares
  each enum it holds itself, its enumerators the enum's name and the variant's in upper case, and it includes the
  link's header, whose own path is `<link>_refusal_path_t` with enumerators of that very spelling. An enum named
  `<link>_refusal_path` would declare them a second time. The name is the enum's alone: a statechart's text still
  names the enum `<Link>RefusalPath`, and the Rust machine's type is spelled from that alias.
- **A path and a reason are matched by name, never by number.** Each of the link's enumerators is a `case` that
  assigns the machine's enumerator for the variant, so the two enums are held together where the code is written
  and not by the order of their values. The link's reason `CODEC` is read through `status`: each failure of the
  vocabulary of ADR 0099 is its variant of `sce:std/link/refusal_reason.scxml`, and any other status is `other`.
- **`offset` is held to the record's 32 bits.** The link counts bytes in a `size_t`. One past `UINT32_MAX` is
  written as `UINT32_MAX`, compared by the function that compares a length of any width
  (`sce_forge_length_within_bound`), so a target whose `size_t` is 32 bits compiles the same line without a
  comparison that is always true.
- **`header` is present where the refusal points at a value.** The link's refusal holds a pointer to the framer's
  value, NULL where the framer itself refused; the record's optional is present exactly where it is not NULL, and
  its value is made as a row's header is.
- **The slot of `_event.data` is sized for the event.** A post writes the record's JSON beside it, whether or not a
  transition takes the event, so the event is an input of the slot (ADR 0086, section 8.1) and says so, as a row's
  does.
- **Codecs are held to both lanes' spellings where the link is imported.** A codec the link imports under a name
  either lane spells as `noRow`, and two either lane spells alike (`wide_body` and `wideBody`), are refused, since
  each would give one enumerator to two paths.
- **What is refused where the coupling is written**: a link imported as `refused_<link>` beside the link whose
  refusals `_post_refused_<link>` posts, as in Rust.
- **What remains**: the rest of step 5's order. The refusal latch, the inbox's backpressure policies, the send, the
  listeners, and the machine talking to itself over a loopback link.

## Amendment, 2026-12-08: a refusal the inbox has no room for waits in the latch of its instance

D2 says a refusal is never lost: one that finds the inbox full is held in the latch of its link instance and posted
when the inbox has room, before any later event of that instance, with the refusals that arrive meanwhile counted into
it. The latch is now written. Writing it decided the following.

- **The latch is the C11 lane's, where the inbox is bounded.** The inbox a C11 machine is posted into holds
  `SCE_MAX_INBOX` inputs, so `<machine>_post_refused_<link>` can find it full. The inbox a Rust machine's coupling
  posts into (`EngineInbox`, the std profile) has no bound: it refuses a post only for an engine that is gone or a
  session the tree does not hold, never for room. A Rust machine therefore holds no latch, and its record says so
  (below). The bounded Rust inbox (`BoundedInbox`) has no coupling of a link yet; its latch is written with that
  coupling.
- **The record says how many it stands for: `untold`.** `sce:std/link/link_refusal.scxml` gains `untold`, a `uint32`: how
  many later refusals of the instance the latch counted into this one. It is 0 of a refusal the inbox took and of one
  processed under the drive, and always 0 in Rust. A machine that must know of every refusal reads it; one that
  closes the link on any refusal does not need to. This is the count D2 names, carried where the machine reads
  everything else of a refusal, and not D2's `dropped`, which counts the rest of a batch.
- **One latch beside each entry of the link's table, in the machine.** The machine keeps, for each link that names
  `<sce:refused>`, an array of latches as long as the link's table and beside each the record of the refusal it holds,
  in the machine's own type (`<machine>_link_latches_t`). They stand in the part of the machine another context may
  reach, after the inbox, since a poster writes them. A latch is the word `sce_link_latch_t` of `sce/link_latch.h`;
  all zero is empty.
- **The word holds the state, the count and the instance.** Two bits of state (empty, writing, held, taking),
  fourteen bits of count, which stays at 16383, and the low sixteen bits of the generation of the instance the latch
  stands for. A poster moves it from empty to writing by one compare-and-swap, writes the record, which is its own
  while the word says writing, and publishes it. The machine moves a held latch to taking, and empties it in the step
  that answers the count. No step waits for another context, so an interrupt handler posts through it. This is the
  shape D3's amendment of 2026-12-05 gave the door's entry: one 32-bit word, and beside it what only the party the
  word names may touch.
- **Why the word names the instance.** The table of a link's instances is the machine's alone, so a poster cannot ask
  it whether its instance is still the one the entry holds, and a post for an instance the machine closed may be under
  way when the next is opened in the entry. Without the instance in the word such a post could take the latch of the
  new instance, whose refusals would then be counted into a record the machine discards. With it, every step a poster
  takes is a compare-and-swap of a word that names its own instance, and the machine writes the word's instance where
  it opens one. The 64-bit generation does not fit beside the state in a word a 32-bit target swaps, as D3 found;
  sixteen bits tell an instance from the 65535 that follow it in its entry. That is enough because the word guards one
  call under way and not a name that is kept: the handle a document keeps is still judged by all 64 bits where the
  machine takes the event.
- **What a post of a refusal does**, in order: (1) if the latch holds a refusal of the instance, the new one is
  counted into it; (2) otherwise it is offered to the inbox; (3) if the inbox has no room, the latch is taken and the
  record made in it, or, where another post took it in between, the refusal is counted. (1) and (3) answer the new
  `SCE_LINK_POST_HELD`: the machine will be told, and the poster posts it no more. A refusal whose instance is not the
  one the latch stands for, or whose handle is past the table, is never held; with no room in the inbox it answers
  `SCE_LINK_POST_FULL`. Nothing is lost by that, since the machine discards a refusal of an instance its table no
  longer holds.
- **No later event of the instance passes a refusal held.** While the latch of an instance holds a refusal,
  `<machine>_post_<link>` answers a row's event of that instance `SCE_LINK_POST_FULL` and counts it as a post the
  inbox refused, whether or not the inbox has room by then. It is the inbox's refusal, which D2's next decision makes
  the link's backpressure. The events of one instance are posted by its pump, one context at a time, so the order a
  pump hands them on is the order the checks see.
- **The machine posts what its latches hold after each drain.** A drain applies what the inbox held and so makes
  room. Behind it the machine goes through its latches, as it flushes the door's held ends (D3): a held refusal is
  written into a slot of the inbox as a poster would have written it, with `untold` read in the step that empties the
  latch, inside the inbox's writer, where the slot is already the refusal's. A refusal counted before that step is in
  the count; one that comes after finds the latch empty and is posted behind. If the inbox has no room after all, the
  refusal is put back with what was counted meanwhile and waits for the next drain. Posting into the inbox, and not
  applying the refusal at once, is what keeps it behind the events of the instance posted before it: the inbox is
  first in, first out.
- **A post that holds a refusal wakes the owner.** The drain that made room may have passed between the post's offer
  to the inbox and its taking the latch, and the inbox calls its waker only for an input it took. So the post calls
  the waker itself once the latch holds the record (`sce_inbox_wake`), and the owner's next drain posts it.
- **A held or counted refusal is no refused post.** `<machine>_refused_inbox_posts` counts what the machine is not
  told. The inbox gains `sce_inbox_offer_with`, the post of a poster that keeps what the inbox does not take, which
  counts nothing; `sce_inbox_post_with` is that and the count, as before.
- **Opening an instance opens its latch.** A table with latches is minted through `sce_link_mint_latched`: the entry
  taken has its latch set to the new instance, empty. A refusal the latch still held of the instance before, which is
  closed, is let go there, with its count. An entry whose latch a post is writing at that moment is not free yet and
  is passed over, so the open takes another entry or answers that the table is full; the machine never waits for the
  post. A refusal a latch holds for an instance that is closed and whose entry is not opened again is posted by the
  next drain and discarded where the machine takes it, as one the inbox held is.
- **A restart and a restore.** The latches are not saved: a restore closes every instance a saved state held open
  (D1), and a refusal of a closed instance is discarded. A child session started again in its slot keeps its latches
  with its inbox, as it keeps what was posted to it, and the first open in an entry empties that entry's latch.
- **What is not modelled.** `docs/formal/LinkChannel.tla` states the table and the stages of a link, not the inbox it
  posts into, so the latch's word is held by its tests (`link_latch_c`) and the machine's
  (`c11_integration_a_machine_is_told_what_its_link_refused`) and by no model.
- **What remains**: the rest of step 5's order. The inbox's backpressure policies, the send, the listeners, and the
  machine talking to itself over a loopback link; and the latch of a Rust coupling over the bounded inbox, with that
  coupling.

## Amendment, 2026-12-08: the inbox's backpressure, `drop` and `block`

D2 says an event the inbox refuses is the link's backpressure, and names ADR 0106's three policies for it. Two of them
are now written, `drop` and `block`. Writing them decided the following; `signal-event` is the amendment after this
one.

- **The policies are the C11 lane's, where the inbox is bounded.** This is the latch's reason again (the amendment
  above). The inbox a Rust machine's coupling posts into takes every event, so nothing of a link is refused for room
  there, and the Rust link of one policy differs from another's only where it names the policy. A Rust pump that
  stops is written with the coupling over the bounded inbox, as the latch is.
- **What a policy governs is a row's event.** A refusal is never the inbox's to refuse (the latch holds it), and an
  event the drive processes within the pump's call meets no inbox. So a policy is read at one place, the post of a
  row's event off the drive, `<machine>_post_<link>`, and at the pump that hands the event to it.
- **`drop` is what was built.** The post answers `SCE_LINK_POST_FULL`, `<machine>_refused_inbox_posts` counts it, and
  the pump goes on to the next event. The same holds of an event behind a refusal its latch holds.
- **`block` stops at the event, and not at the frame.** D2's words are that the pump stops and leaves the rest in the
  driver. One frame may raise several events, the entries of a list and the rows that hold for it, and the inbox may
  fill between two of them, so the stop cannot be decided before the frame is delivered. The link's `inject`
  therefore answers whether its consumer took the event, a `bool` where it answered nothing, and the receive path
  stops at the first event it did not take. Its consumer answers `true` for an event it took and for one it will never
  take, which lets that one go.
- **The frame is kept, and no room is reserved.** The other way to lose nothing is to reserve room for everything a
  frame raises before delivering it. The inbox is a queue many contexts post into with no step that reserves: asking
  how much room it has and then posting are two steps another poster comes between. And the driver has no step that
  takes a frame back. So the link keeps the frame it stopped at and delivers it again.
- **What a frame hands on is numbered.** Decoding is a function of the frame's bytes, so the same bytes delivered
  again hand on the same events and refusals in the same order. The link counts how many of them a frame handed on
  (`done`), and a delivery passes that many by before it hands on anything. A refusal is numbered as an event is:
  left unnumbered it would be told twice. A refusal never stops the path, since the machine holds what its inbox has
  no room for in a latch; while that latch holds one, the event behind it is answered as a full inbox answers it, so
  the path stops there and the event stays behind the refusal.
- **Where the frame is kept.** A driver holds the bytes of the frame it handed over until it is asked for the next
  (`sce/forge/link.h`). A datagram link keeps the frame as the driver handed it, and asks the driver for nothing, its
  tick among it, until that frame is delivered to its end. A stream link's frame is in the slot the instance receives
  into, which the caller lends again as it was left; the bytes of the piece behind the frame stay with the driver, and
  the next pump reads on from them before it asks for another piece. For that the stream's reader gains
  `sce_link_deframe_step`, which reads a piece up to the first frame it hands on and answers how much it read;
  `sce_link_deframe_feed` is the steps of a whole piece, as it was.
- **A link says that it holds a frame**: `<link>_link_is_blocked`. A host that pumps when its driver has bytes would
  wait for bytes that have already come, so it pumps a link that holds a frame again once the machine has drained.
  Pumped before that, the link hands the same event on again and does nothing else.
- **An event the pump keeps is no refused post.** `<machine>_refused_inbox_posts` counts what the machine is not
  told. The post of a row's event of a link that blocks offers the event to the inbox and counts nothing where it has
  no room (`sce_inbox_offer_with`), nor where the latch of the instance holds a refusal. The host answers the link's
  `inject` with whether the post answered anything but `SCE_LINK_POST_FULL`: an event no record holds
  (`SCE_LINK_POST_UNFIT`) will never be taken.
- **Only a link that blocks is written with the stop.** The C11 header of a link that drops has the receive path it
  had, and so has a link that declares no `<sce:inbound>` row, which injects nothing.
- **The transmit side is not governed**, as D2 says: `send` answers its own outcome.
- **What is not modelled.** `docs/formal/LinkChannel.tla` states no inbox, so the stop is held by the link's tests
  (`link_events_c`) and the machine's (`c11_integration_a_machine_takes_every_event_of_a_link_that_blocks`) and by
  no model.
- **What remains**: `signal-event`, with the event it posts and what it counts; then the send, the listeners, and
  the machine talking to itself over a loopback link; and, with the Rust coupling over the bounded inbox, its latch
  and its stop.

## Amendment, 2026-12-08: the inbox's backpressure, `signal-event`

D2 says that under `signal-event` an event the inbox refuses is counted and the link's backpressure event is posted
when the inbox has room again. That is now written, for the C11 lane. D2 leaves open what the event is called, what
it carries, what is counted against what, and where the event stands among the others. Writing it decided the
following.

- **The link names the event**: `<sce:backpressure event="E">signal-event</sce:backpressure>`. A link names every
  other event its machine is told by, `<sce:opened>`, `<sce:closed>` and `<sce:refused>`; one fixed name would be
  one event for every link a machine imports, and no transition could take one link's and not another's. A link that
  declares a row and `signal-event` names it. `event` with another policy, or on a link that declares no row, is
  refused, since nothing would post it. The event is no other event of the link: an event carries one record.
- **Its record is `sce:std/link/backpressure.scxml`**, one field, `lost`, a `uint32`. A machine holds it with the
  handle of the instance in front, as `link`, as it holds a row's record, and imports the standard record where a link
  it imports signals, whether its text imports it or not, as it does a refusal's.
- **What is counted is counted against the instance.** Every other event of a link says which instance it came from,
  and a count across instances would tell a machine nothing it could act on: which peer to ask again. So each entry
  of the link's table has a tally beside it (`sce/link_latch.h`), one word: the instance the entry holds, by the low
  sixteen bits of its generation as the latch names it, and a count of sixteen bits, which stays at 65535 for a longer
  run.
- **A signal stands for one run, where the run was.** The events of an instance lost between one the inbox took and
  the next it took are a run. While the machine has not been told of a run, no later event of the instance passes it:
  the post counts that event into the run before it asks the inbox (`sce_link_tally_follow`). So the signal reaches
  the machine behind every event of the instance taken before the run and ahead of every one taken after it, and
  `lost` is how many are missing between them. The other reading, a count posted when there is room while events go
  on being taken, gives a number with no place: a machine that reads a sequence could not say where its gap is.
- **The machine posts the signal, at its drain.** When the inbox has room again is what its owner knows: a drain
  makes it. Behind what a drain applied, the machine posts the refusals its latches hold and then, for each instance
  its table holds whose tally counts any, the signal. The count is taken in the step that writes the slot, which is
  the signal's by then: an event counted before that step is in the count, and one that comes after it finds the
  tally empty and is offered to the inbox, behind the signal. A signal the inbox has no room for leaves its tally as
  it is for the next drain. The first event of a run wakes the owner as a refusal held does (`sce_inbox_wake`),
  since the drain that made room may have passed before the event was counted.
- **A refusal and a run.** A refusal is never lost, so it is never counted. An event behind a refusal its latch holds
  does not pass it, as under the other policies, and under this one it is lost and counted into the run. The drain
  posts the refusal before the signal, so the machine is told why before it is told how many. A refusal that comes
  while a run is untold and finds room is posted as it stands, and may be told ahead of the signal of a run that
  began before it: a refusal keeps its place among the events of its instance as far as its latch keeps it, and no
  further.
- **A counted event is no refused post.** `<machine>_refused_inbox_posts` counts what the machine is not told, and
  the machine is told of a tallied event by the count. What it still counts for such a link is an event the tally
  does not stand for: one of an instance whose entry the machine has since opened for another, or of none of the
  table's entries.
- **A closed instance is told nothing.** The drain passes over the tally of an entry whose instance the table no
  longer holds, and opening the next instance in the entry opens its tally for that one, counting nothing. Until
  then an event of the closed instance is counted into a run still untold or offered to the inbox and discarded where
  the machine takes it; no one is told either way.
- **The machine is the event's one producer.** Under the drive each event is processed within its pump's call and
  none is lost, so no entry processes the signal there, and no host injects it.
- **The link's own code is a dropping link's.** Its `inject` answers nothing and its pump goes on. The policy is read
  where a row's event is posted off the drive, `<machine>_post_<link>`, and nowhere else.
- **The Rust lane holds the event's type and never posts it.** The inbox a Rust coupling posts into takes every
  event, so none is lost there; a Rust machine with a transition on the event is written and never takes it. The
  tally is written with the coupling over the bounded inbox, as the latch and the stop are.
- **A restart and a restore.** The tallies are not saved: a restore closes every instance a saved state held open
  (D1). A child session started again in its slot keeps its tallies with its inbox, and the first open in an entry
  empties that entry's tally.
- **What is not modelled.** `docs/formal/LinkChannel.tla` states no inbox, so the tally's word is held by its tests
  (`link_latch_c`) and the machine's (`c11_integration_a_machine_is_told_how_many_events_its_inbox_lost`) and by no
  model.
- **What remains**: the send, the listeners, and the machine talking to itself over a loopback link; and, with the
  Rust coupling over the bounded inbox, its latch, its stop and its tally.

## Amendment, 2026-12-08: the send over a link, as a document writes it

D3 says `<send type="sce:link" target="peer_link" event="E">` is open, append and arm in one, for a link whose outbound
row encodes a whole frame, that its failure places `error.communication` on the internal queue, and that `target` is
an expression of the link's handle type. The statement is now read and judged, in the language-neutral part of the
build; no lane writes it yet, and each refuses it by name. D3 leaves open how the instance is named, how the value
is said, what the statement is among a document's sends, which links it is written for and what a failure is called.
Reading it decided the following.

- **It is a statement of its own.** It is written as a `<send>` and is no send of an Event I/O Processor
  (§scxml-6.2): it queues no event, waits for no delay, mints no id a `<cancel>` names and addresses no session. So the
  build holds it under a tag of its own, `sce_link_send`, told by the literal `type="sce:link"`, and nothing that asks
  what a document's sends deliver, route or schedule reads it as one of them: the row it names is no event of the
  machine, and it costs the internal queue what its failure raises and nothing else. Rejected: reading it as a
  `<send>` whose type every reader of a send would have to test for.
- **`targetexpr` names the instance, and `target` is refused.** D3's example writes `target`, and says in the same
  breath that the value is an expression of the link's handle type. A `target` is a literal, and no literal names an
  instance: the machine's table mints each handle as it runs. So the handle is written where SCXML writes an
  expression, `targetexpr`, and is one of two things: a variable of the link's handle type (`link:<alias>`), or the
  `_event.data.link` of a transition every event of which carries a handle of one link. The link is therefore known
  where the document is read, and so are the row and its codec. Any other expression is refused: a handle is written
  whole from a handle, never computed (D1).
- **The value is said field by field.** Each field of the value the row's codec encodes is given by one `<param>`
  that names it, by `expr` or by `location`, and every field is given exactly once: the codec encodes the value
  whole, and a field left out would be sent as whatever stood there. Each value is held to its field's type as a
  field of a typed request is, an integer of a width the field's range holds whole, a real no wider than the
  field's, a truth value into a `bool`, and never narrowed. `<content>`, `namelist`, `sce:targets` and `sce:types`
  are refused.
- **A row a statechart can say holds numbers and truth values, all of them its own.** A codec that takes a flag input
  from its caller, one a field of which the encoding derives (a count, a length), and one that holds a text, a byte
  string, an enumeration, a list, a record or a value that may be absent are rows the link's host sends. Such a row is
  no refusal of the link or of its import; a send that names it is refused, in words that say which of these the
  codec is. The other shapes are added where a document needs one, each with the lowering that carries it.
- **Only a link that declares no stage.** D3 gives the statement to a link whose row encodes a whole frame. A link
  that batches (`<sce:stages>`) builds each frame on a stage, of the messages appended to it, and its one-message
  frame is the `Link` operation's open, append and arm, which the statement does not spell yet. A send over such a
  link is refused by name.
- **What it does not write.** `eventexpr` and `typeexpr`: the row and the type are read where the document is built.
  `delay` and `delayexpr`: the frame is handed to the link's driver where the statement runs. `idlocation`: nothing
  is queued for a `<cancel>` to name, so no id is minted; the id a failure carries as `_event.sendid` is the one the
  statement writes as `id`, and a statement with none carries none. An attribute removed from every `<send>`
  (`sce:qos` and the rest) is refused on this one as on any other.
- **Only under `datamodel="sce-static"`**, as the import of a link is: the handle and the fields are typed values.
- **What a failure is called.** A send the link or its instance refuses raises `error.communication`, with the
  reason the outcome is (ADR 0106 #111): `staleLink` for a handle the table no longer holds, `poolExhausted`,
  `pastLimit`, `encodeRefused`, `backpressureDrop`, and `sendFailed` for what the driver refuses otherwise. A machine
  no host serves a sender for raises `error.execution`, as a send to a processor no host registered does. A failed
  send ends its block, as any failed statement does (§scxml-4.9). The sender is called inside the macrostep and
  answers before the statement ends, so it does not block.
- **Every refusal is `scxml/static-datamodel-rule`**, where the statement, or the attribute or `<param>` refused, is
  written: the shape where it is read, the handle, the row and the fields where the document's imports resolve, and
  each value with the document's other typed expressions. No diagnostic code is added.
- **The lanes.** The Rust and C11 lanes, which write the machines of links, refuse a document that writes the
  statement by its name until each lowers it; every other lane refuses the import of the link, as before.
- **The fixtures**: `tests/forge/conformance/link_events/link_events_speaker.scxml`, which sends over
  `link_events_spoken.scxml`, whose rows are encoded into a buffer of the instance, and over
  `link_events_spoken_pooled.scxml`, whose row is encoded into a slot of a transmit pool.
- **What remains**: the statement's lowering in Rust and in C11; the listeners; and the machine talking to itself
  over a loopback link; and, with the Rust coupling over the bounded inbox, its latch, its stop and its tally.

## Amendment, 2026-12-08: a link names its listeners

A server accepts instances of one link on more than one endpoint: the same rows on each, and a value of its own for
each, such as the version of the protocol it accepts there. That value is a deployment's, so the machine has to know,
of each instance, which endpoint it came in on. The amendment of 2026-12-07 said a link declares its listeners and
left the rest to the coupling. It is decided here.

- **The grammar.** `<sce:listeners>` under the link's root holds one `<sce:listener name="N"/>` for each endpoint the
  host accepts instances on. The order they are declared in is the order of the enum a listener is a value of. The
  page of a link carries a `listener N` line for each, after its `opened` line.
- **What is refused where the link is read**, so a link checked alone and one read through a machine that imports it
  are refused alike. The list is closed:
  - `<sce:listeners>` with no `<sce:listener>`: a list of none says what no list says;
  - a `<sce:listener>` with no `name`;
  - a name that is no ASCII letter followed by letters, digits and underscores: a statechart writes the name as a
    variant, a deployment as a key, and each backend spells a variant of its own from it;
  - a name given twice, and two names a backend that writes the coupling spells alike;
  - more than 256 names: a listener is a value of a `uint8`;
  - `<sce:listeners>` on a link that names no `<sce:opened>`: that event alone carries the listener, so the names
    would reach no machine.
  A listener with no `name` is refused by the document's grammar, which is checked first. Each of the others is
  `validation/attribute-rule-violated` or `validation/duplicate-id`, at the element that breaks the rule. No
  diagnostic code is added for the link's own document.
- **A link that names none is as it was.** Its `<sce:opened>` carries `sce:std/link/opened.scxml`, the machine
  derives no record and holds no enum for it, and its host opens an instance as before.
- **The type of `opened`.** The event `<sce:opened>` names, of a link that names its listeners, carries a record of
  the link's own: the fields of `sce:std/link/opened.scxml` in their order, the handle among them, and after them
  `listener`, a value of the enum of the link's names. The machine's text names that enum `<Alias>Listener`, after
  the alias it imports the link under, as it names `<Alias>RefusalPath`, and writes a listener as
  `<Alias>Listener.<name>`. `listener` is present in every such event: the host's open of an instance of the link
  names one, so no value of the event has none.
- **A dialed instance has no listener, by the type of its event.** The completion of a dial,
  `done.invoke.<id>`, carries `sce:std/link/opened.scxml` alone, for a link that names its listeners as for one that
  names none, so a transition on it that reads `_event.data.listener` is refused where the document is read. The
  earlier text said the listener is "absent for a dialed instance". Rejected: one record for both events with an
  optional `listener`. Every transition on the host's open would then have to prove present a value that is never
  absent there, and a transition on a dial's completion could read a value that is never present there; the two
  events are already two names, so each keeps the record that says what it carries.
- **A name the document already holds is refused at the link's import**: an import of the document under
  `<Alias>Listener`, another link's enum of that name, or a schema the document imports that types the event of the
  open too, since an event carries one record (`validation/duplicate-id`).
- **The host's accept names the listener.** A lane's open of an instance of a link that names its listeners takes
  the listener as a value of the machine's own enum, so a host cannot name one the link does not declare, and
  cannot open an instance of such a link naming none. The record the table posts carries the listener's name as the
  link declares it, which is how an enum crosses the machine's typed channel.
  - Rust: a link type is `link_table::Unlistened` or `link_table::Listened`, and the generated machine declares
    which. `Engine::open_link::<K>(instance)` asks `K: Unlistened`; `Engine::accept_link::<K>(instance, listener)`
    asks `K: Listened` and takes `K::Listener`, the machine's enum. Both are refused by the compiler for a link of
    the other kind.
  - C11: `<machine>_open_link_<alias>(sm, opened, listener, &handle)`, one more argument for a link that names its
    listeners, of the enum the machine's header declares. C does not hold an enum to its constants, so a value the
    link names no listener by answers `SCE_LINK_STALE` and mints nothing.
  - The C11 record of the open is written into a buffer with room for the longest name, and the event is an input
    of the machine's slot of `_event.data` whether or not a transition takes it, so no name is too long to post.
- **The deployment binds each name to its endpoint.** `machines.<machine>.links.<link>.listeners` maps each name to
  an endpoint, written as `bind` writes one. A link is bound at one endpoint (`bind`) or at one for each listener
  (`listeners`), not both. A name the link declares with no endpoint, and an endpoint for a name the link does not
  declare, are each refused where the deployment is held to its documents.
  - An entry that writes both keys, or neither, is `deploy/link-endpoint-not-exactly-one`, judged where the
    deployment is read, before any other rule of the entry: `bind` was a key every entry wrote, and an entry
    without it was refused by the reading. A `listeners` that holds no name binds nothing and is the key not
    written. The record's `expected` is the two keys, and its `actual` is `listeners` for an entry that writes
    both, where it stands.
  - A name the link declares with no endpoint is `deploy/link-listener-not-bound`. An entry that writes `bind`
    for a link that names its listeners is refused by this, at the first name the link declares: no instance of
    such a link is opened on no listener, so one endpoint binds none of them.
  - An endpoint for a name the link does not declare is `deploy/link-listener-not-declared`, and offers the names
    the link declares, in its order. It is judged before the unbound name: a misspelt name is both, and the record
    that stands on what was written carries what to write. A link that names none offers no name, and the record
    then carries no fix.
  - The endpoint's text is the driver's to read, as `bind`'s is. SCE reads none, so it compares no two: two names
    given one text are not refused here. Rejected: refusing equal texts, which would call two spellings of one
    endpoint two endpoints and call the judgement made.
  - Both cross-document rules pass over a deploy link no document declares, which
    `deploy/link-not-declared-in-forge` already refuses.
- **The model.** `LinkChannel.tla` holds the listener as part of the instance (`via`, 0 for none), given at the one
  step that enters it and by no step after. The model is of a machine's tables and knows no link, so it takes the
  listeners the machine's links name as `1..P` and the host's two ways in as two actions: `HostOpen`, the open of an
  instance of a link that names none, and `HostAccept`, the accept of one on a listener. A dial's completion names
  none (`DialNamesNone`, a part of the protocol, with `DialHasNoListener` the invariant it keeps and
  `LinkChannel_without_dial_names_none.cfg` the run that breaks it). With `P` 0 the model is the one it was, state
  for state, so every run that takes a part out keeps its configuration's reach; `LinkChannel.cfg` holds with two
  listeners and `LinkChannel_two.cfg` with one. Rejected: one `HostOpen` with a listener that may be none. The
  host's open and its accept are two entries in the lanes (`open_link` and `accept_link`), and one action for both
  would let a model of `P` listeners open an instance of a listened link on none.
- **The run trace.** The host's accept is a step of its own, `host-accept`, which says the `listener` by the name
  the link declares, beside its table and its handle; `host-open` stays as it was and says none. Rejected: a
  `listener` on `host-open` that is `null` for a link that names none, which would change every run recorded
  before it. The format's version stays 3, as it did when the link's steps were added: a reader before this refuses
  the op as one it does not know, and reads no run wrongly. The judge of a link table's run knows the listeners from
  the declaration (`listeners`, by table, in the traces manifest): it numbers them for the model, gives the model
  `P`, and refuses with no checker an accept on a name the table's link does not declare, an accept of a table whose
  link names none, and an open of a table whose link names its listeners.
- **The lanes.** The names are judged once, in the language-neutral part of the build. The Rust and C11 lanes,
  which write the machines of links, take the listener at the host's open; every other lane refuses the import of
  the link, as before.
- **The fixtures**: `tests/forge/conformance/link_events/link_events_served.scxml`, a link of two listeners, and
  `link_events_server.scxml`, which imports it, counts the opens of each listener apart, keeps the version it
  accepts of the instance just opened, and dials one instance, whose completion names no listener.
  `stream_header_link.scxml`, the link the request came with, names its two listeners.
- **What is written**: the grammar, its refusals, the type of `opened` and the enum the machine holds
  (`a_link_names_the_listeners_its_host_accepts_on`); the open that names a listener, in Rust
  (`forge_link_dials`) and in C11 (`c11_integration_a_machine_reads_the_listener_an_instance_came_in_on`), over
  the one document `link_events_server.scxml`; and the listener in the model and in the run trace, with the
  recorded run `docs/formal/traces/LinkChannel.accepts.rust.json` of the same machine, which the Rust lane writes
  and the model judges; and the deployment's `listeners`, with its three refusals
  (`a_deployment_binds_each_listener_of_a_link`).
- **What remains**: as before, the send's lowering and the machine talking to itself over a loopback link. No host
  reads a deployment's endpoints from SCE yet, of `bind` or of `listeners`: the deployment states them and the
  build holds them to the link's document, and the host binds what it states.

## Amendment, 2026-12-08: the Rust machine sends over a link

The amendment that reads the send left its lowering to each lane. The Rust lane writes it now. What the statement
does was decided there; what was left open is who holds the instance the frame is handed to, and how the machine
reaches it.

- **The host holds the instance, and registers one sender for each link.** The machine keeps the table of a link's
  handles and never the instances: a generated link is typed by its driver and its world, which the host chooses, and
  the engine is typed by neither. So a send is served the way a dial is, by a registration:
  `engine.register_link_sender::<K>(sender)`, `K` the machine's type of the link, `sender` handed the handle of the
  instance and the value and answering what the instance's own `send` answers. Rejected: the engine owning the
  instances, which would give every engine the type of every driver below it; and a queue of values the host drains
  after the macrostep, which cannot tell the statement whether the frame was taken, and D3 says the failure is the
  statement's.
- **The sender is typed by the link.** The machine's type of each link it sends over implements `LinkSends`, whose
  `Sent` is the link's `Outbound` and whose `Refused` is its `SendError`, so a sender is handed the value its
  instance encodes and no host converts one. The engine keeps the senders of links of different types side by side
  as values of any type and finds one by the link's position; a link names its `Sent`, the `Outbound` at the
  lifetime that outlives every borrow, since what the engine keeps can borrow nothing.
- **The table is asked before the sender.** A handle the machine's table no longer holds fails the send as
  `staleLink` and the sender is not called, so a host is never handed a handle of an instance the machine was told
  is closed. A link no sender is registered for is the send no host serves, `error.execution`
  (`processorUnregistered`).
- **The machine's type of the link names what a failure raises.** The statement calls its `send`, which maps the
  link's own refusal to the reason: the pool's to `poolExhausted`, the codec's to `encodeRefused`, the driver's
  `Backpressure` to `backpressureDrop`, its `Oversize` to `pastLimit`, and anything else of the driver to
  `sendFailed`. An event is raised only where the document names it, as every platform error is.
- **A value is made before the sender is asked.** A field's value that can fail as it is evaluated is evaluated
  first, where its failure is received: it raises `error.execution`, sends nothing and ends the block (§scxml-4.9).
- **A send is no step of the table.** It opens and closes nothing, so the observer of the table is told nothing of
  it, and `LinkChannel.tla` and the recorded runs are as they were.
- **Under the drive, the host cannot hand a frame to the instance it is pumping.** The sender is called inside the
  macrostep, and under the drive (D2) the macrostep runs inside the pump's call of the instance the event came
  from. A Rust host reaches an instance through one exclusive owner, so within that call it holds the instance
  already. Such a host answers a send over that same instance as backpressure, which the machine is told as any
  dropped frame, or posts the row's event instead of handing it on, so the send runs at the engine's next step, the
  pump having returned. A send over any other instance is served as it stands. Rejected: putting the send off until
  the pump returns inside the engine, which again leaves the statement without its outcome.
- **The fixtures**: `link_events_speaker.scxml` gains a field given by an expression that can fail (`window + 1`)
  and the event that makes it fail, and a transition on `pooled.frame`, so both links' rows are received.
- **What is written**: the sender and its service in the Rust runtime; the `Sent` of a Rust link; the lowering
  (`a_statechart_sends_over_a_link_it_holds`, `link_event_paths`); and the machine compiled and run as its host
  serves it, each failure by its cause (`forge_link_sends`).
- **What remains**: the statement's lowering in C11, and the machine talking to itself over a loopback link.

## Amendment, 2026-12-08: a C11 machine is lent a row's byte string

The C11 receive coupling copied a row's byte string into a buffer of its bound in the record, once an event, where the
Rust coupling borrows the slot. A consumer's row carries a body of up to 262140 bytes: the record of its event was
that large, and so was every place of the machine that holds a payload (the storage of received rows, the payload of
the event being processed, each entry of the queues and of the inbox). The byte string is lent now, with the meaning it
has in Rust: read in the slot while the row is processed, copied nowhere, and let go when the call returns. Each
decision is recorded here.

- **The record holds a view.** A byte string a row carries as a field of its own is, in the C11 record of the row's
  event, a `sce_forge_bytes_view_t` (`sce/forge/bytes.h`): a pointer and a count, and no buffer. Its members are
  `data` and `len`, the names of the members of the buffer of a bound (`sce_static_bytes_<N>_t`), so a guard, an
  assignment and the argument of a host action read it by the spelling they read the buffer by,
  `(*sm->event_data.as.<event>).<field>.data` and `.len` (docs/adr/0124, D1). The record's size no longer depends on
  the bound.
- **Under the drive the view is of the bytes the pump decoded.** `<machine>_row_fits_<event>` holds the count to the
  bound the field's type declares, which it names, since a view has no buffer whose `sizeof` is the bound.
  `<machine>_row_make_<event>` then aims the view at the bytes in the value the pump handed on. Nothing is copied.
  The event is processed within the pump's call (`<machine>_receive_<link>`), so every reader reads the slot in
  place, and the record is unmade when the call returns: the machine holds no pointer to bytes that are the pump's
  again. A statechart that keeps the bytes assigns them to a variable of its own, which copies them under the
  variable's bound, as in Rust.
- **A text is still copied.** What the amendment of the receive coupling says of a text stands: a C machine's readers
  and a host action's `const char *` read a text that ends in a NUL, and the codec's text in the slot ends in none.
- **A byte string inside a record, a list or an optional value is still copied, with its holder.** Each is held in
  the type the machine declares for the holder, which every other place of the machine that holds one shares, and
  that type holds the buffer. The handle and the framer's value are such records.
- **A posted row is copied, in the inbox's slot.** A post returns before the machine takes the event, and the slot
  the bytes were decoded in is the pump's again when the pump's call returns (D1), so a view posted would be read
  after its bytes were given back. The copy is unavoidable, and it is made where the inbox already keeps an event's
  data: the post's writer makes the record in the slot, writes its JSON into the slot's data, in every build and not
  under the trace port alone, and unmakes the record, so the slot keeps the bytes as text and no view. The machine
  lifts the record out of that text where it takes the event, as it lifts every delivery that carries its data as
  text (docs/adr/0086, section 4.2): the byte string is read into a buffer of the machine's own, one for each such
  field (`lifted_<event>_<field>`, of the field's bound), and the record's view is aimed at that buffer until the
  next event of the row is lifted. So a posted byte string is written twice, as text into the slot and as bytes out
  of it, and between the two its text moves with its entry as any event's data does. A row whose record holds no
  byte string lent is posted as before, its record kept in the slot.
- **Why the slot keeps text and not a record that owns its bytes.** A record that owns them is a second type for the
  one event, a view under the drive and a buffer off it, and every reader of the machine reads the event's data
  through one (docs/adr/0124, D1). The slot's data is sized for the record's JSON already. And a composed payload
  that reaches a C11 machine through an inject seam is queued as its JSON and lifted where it is taken, so the post
  of such a row is that path and no new one.
- **The JSON's writer holds the view to its bound.** The writer of a byte string in a buffer holds its count to the
  buffer's size. The writer of a view holds it to the bound the field's type declares, and refuses the object past
  it.
- **What remains.** The slot of `_event.data` (`<MACHINE>_DATA_LEN`) is still sized for the JSON of every row's
  record, a byte string at up to six bytes of text for each of its own (`\u00XX`), and every place that holds an
  event's data is that large: each entry of the queues and of the inbox, and the scratch. For a body of 262140 bytes
  that is about 1.5 MB an entry, even in a machine that is only driven and is built without its trace port, which
  writes none of that text. Sizing the slot by what a build writes into it, or an inbox whose slot the machine reads
  in place, is what removes it, and is a decision of docs/adr/0086, section 8.1, not of the coupling. Then: a text
  lent as a counted view, which needs a reader of a counted text in every place a text is read; and a byte string
  inside an optional value, a record or a list lent, which needs the holder's type to hold a view.

## Amendment, 2026-12-08: the build entry in Bazel

A consumer builds with Bazel alone, and D6 named the command line, a CMake module and a build-script crate. The
checkout's Bazel channel (`scripts/sce_repo.bzl`) gave such a build the C++ tiers and no way to generate: it wrapped
`sce-codegen generate` in a rule of its own and wrote the names of the generated files into its build description, the
second list the plan exists to end. The Bazel entry is written. Each decision is recorded here, and D6 and the
amendments of 2026-12-06 and 2026-12-07 on the build entry are read with them.

- **The C runtimes are targets of the checkout's channel.** `@sce//:sce_c_runtime`, `@sce//:sce_forge_runtime_c` and
  `@sce//:sce_seam_runtime_c` have the names and the boundaries of their CMake targets: each is a package of the
  repository `sce_local_repository` creates, whose include root holds that target's headers alone, as the install lays
  them out under `include/sce-c`. Their headers are read through `strip_include_prefix`, as a project's own and not as a
  system's, so the warnings a consumer compiles with judge them. A Bazel target states its own C standard; none is
  given.
- **A plan is asked when a repository is fetched.** Bazel declares an action's outputs when it analyses a package, and
  analysis runs no program, so a rule cannot ask the generator what a generation writes. The fetch of a repository is
  where Bazel runs one before that. `sce_codegen_plan`, a repository rule of `scripts/sce_repo.bzl`, takes the program
  as a file, the documents, the language (`c11` or `cpp`) and the limits, asks `sce-codegen --plan --plan-requires
  --plan-machines generate` for each generation as `cmake/SCECodegenPlan.cmake` asks it, and writes the answer as the
  value `PLAN` of the `plan.bzl` of a repository of its own. A BUILD file loads it and names no generated file. A tree
  artefact, a directory declared in place of its files, was the alternative; it names no file, so a file a generation
  stops writing is found by the compiler that misses it and not by the build.
- **A generation's run is spelled once.** The plan records each generation's arguments after the program, with a place
  for the output directory and one for each document, which only the action knows. `sce_codegen_plan` fills the places
  to ask, and the action fills them to run, so the run a plan answers for is the run the build makes. Both pass
  `--no-format`: formatting changes bytes and never which files, and a formatter on the machine is no input an action
  names.
- **The generator reads the files compiled into it.** Every run the two rules make is given
  `SCE_RUN_TIME_FILES=compiled-in` (ADR 0097, the amendment of 2026-11-29), so the program is the one input that names
  the templates and the schemas, and an action reads nothing of a checkout. The repository is fetched again when another
  variable the generator reads changes, the ones a kept CMake answer is keyed on.
- **What a generation reads is declared, and the plan's read list holds the declaration.** A CMake command learns what
  its run read from the depfile the run writes. A Bazel action is given the files it names before it runs and no others.
  So the documents are labels of source files, what they import and include is the attribute `imports`, and the plan is
  asked with `--reads`: a file of the workspace the generator read that neither attribute names is refused when the
  repository is fetched, with its path, and every file the list names is watched, a path the run looked for and did not
  find among them, so the plan is asked again when one changes or appears.
- **Each generation is one action, and declares the files its plan names.** `sce_codegen_generation`, a rule of
  `scripts/sce_codegen.bzl`, which the repository places at its root (`@sce//:sce_codegen.bzl`), declares each name of a
  generation's answer in the directory `<name>_generated` of the package and runs the generator once. Without
  `with_imports` each document is a generation of its own; with it the set and what it imports is one, as
  `sce_add_forge` has them. A file two generations of a plan would write has the first as its one producer, as a claim
  of the CMake module has it. The limits are the plan's `limits`, one `name=N` each, given to every generation.
- **`sce_generated_library` compiles a plan's files, and the language decides what its dependents see.** It is a macro
  over `cc_library`. For `c11` the generated headers and sources are the library's own, found on an include path given
  as a compile option, which its dependents are not given, and the C forge runtime and the C seam runtime are its
  `implementation_deps`: what depends on the library sees the headers the call names and nothing of SCE's. For `cpp` the
  generated headers are the library's public headers, as a machine's header is included by the program that runs it, and
  the runtime they include is the tier the call's `deps` names. Bazel 7 reads `implementation_deps` under
  `--experimental_cc_implementation_deps`.
- **The text of the two files is held to the plan module.**
  `the_conformance_cmake_route_declares_what_the_generator_plans` reads them as it reads the CMake routes, since Bazel
  is not run there either: the rule asks a plan with the flags `_sce_codegen_plan_arguments` sets, it is fetched again
  for the environment a kept answer is keyed on, and the rules declare a file in one place, from the names of a plan,
  and spell no fragment of a generated name.

What the entry does not do yet, in order:

1. Child generations. A statechart whose generation writes a child document (an inline `<invoke>`, a hybrid one's stub)
   is refused when its plan is asked: the rule asks no `--plan-children` and declares no action for a child. Such a
   document is built with CMake until it does.
2. The compiled tiers of the C runtime. A C11 machine states what it needs linked beside it (`--plan-requires`), and
   `sce_generated_library` refuses a C11 plan that states any: the tiers that implement them (`sce_c_base`,
   `sce_c_text`, the POSIX tier) are no Bazel target. A seam, a codec and every other forge kind state none.
3. The packaged tree. `scripts/package_embed.sh` packages the C++ tiers alone, so the module it writes has neither the C
   runtimes nor these rules; a consumer that generates C11 takes the checkout's channel.

## Amendment, 2026-12-08: one forge runtime to a target, in Bazel

The amendment of 2026-12-07 refuses a CMake target that links both forge runtimes, by the compatible interface property
`SCE_FORGE_RUNTIME`. Bazel has no such property, and its include paths travel further: a path a `cc_library` gives
through `includes` or `strip_include_prefix` reaches every target that depends on it, however far. A C seam library that
took the C forge runtime among its `deps` would put that runtime's root on the include path of the C++ program that
links it, beside the C++ runtime's, and the order of the two would choose which `sce/forge/optional.h` the program
reads, with no word from the build. Each decision is recorded here.

- **A C runtime is no cc target.** `@sce//:sce_c_runtime`, `@sce//:sce_forge_runtime_c` and `@sce//:sce_seam_runtime_c`
  are targets of the rule `sce_c_runtime_headers`, which carries a runtime's headers as the provider `SceCRuntimeInfo`
  and no `CcInfo`. The `deps` of a `cc_library`, a `cc_binary` or a `cc_test` take targets that carry a `CcInfo`, so
  Bazel refuses one of the three there when it analyses the target, naming the provider it lacks. The `cc_library`
  behind each, which holds the headers, is seen by the runtime above it and by the repository's root package alone.
- **A library is handed a C runtime's headers as an implementation dependency, by one file.** `sce_c11_library` of
  `@sce//:sce_codegen.bzl` is a `cc_library` of C written against the runtimes (a seam's body), and
  `sce_generated_library` compiles a C11 plan through it. Each declares, in the caller's package and private to it, a
  target of a rule that file does not export, which turns one runtime's `SceCRuntimeInfo` into the `CcInfo` the library
  takes among its `implementation_deps`. A dependent of the library is given the headers the library names as its own
  and no include root of a C runtime, so a C++ target links a C seam library and goes on reading the C++ forge runtime.
- **A library that is handed the C runtime brings no C++ runtime.** The same target reads what the library itself
  depends on (`deps` and `implementation_deps`) and refuses one that brings a header of `@sce//forge_runtime`, naming
  the library, the runtime and the dependency: CMake's refusal, for the one target that could still read both.
- **What the structure does not hold.** A BUILD file that names the private target a macro declared beside a library, in
  the same package, takes a C runtime's `CcInfo` among its `deps`; no rule of Bazel's tells that from the use it was
  declared for. It takes writing the name of a target no document mentions. Bazel 7 reads `implementation_deps` under
  `--experimental_cc_implementation_deps` and refuses the attribute without it, so a consumer on Bazel 7 states the flag
  once in its `.bazelrc`.
- **The consumer smoke holds the entry and the structure.** `tests/bazel_consumer/seam` is the program of
  `AStatechartCallsASeamTest` in Bazel: the machines shop and desk as C++ over the seams stock and label as a C11
  library with their bodies, each library a `sce_generated_library` of a plan the consumer's MODULE.bazel declares, and
  no generated file named. `scripts/smoke_bazel_consumer.sh` builds and runs it through the checkout's channel at the
  pinned Bazel, with the consumer's `.bazelrc` stating the flag Bazel 7 needs. The C library is compiled as ISO C11 with
  `-Wall -Wextra -Wpedantic -Werror`, and the runtimes' headers are read as its own: the one 128-bit integer on that
  path is the type `sce/seam_call.h` names under `__extension__`, and a bare `__int128`, which only a proof harness
  spells, would fail it. The smoke also asks Bazel for a `cc_library` that names `@sce//:sce_forge_runtime_c` among its
  `deps` and for a `sce_c11_library` that depends on `@sce//:sce_core`, and fails unless each is refused with the words
  of its refusal. Where the toolchain's C compiler reads no 128-bit integer (MSVC) the package is not built, and the
  smoke's verdict says so.

Both builds hold the two runtimes apart by structure because ten of the C forge runtime's 26 headers have the names of
ten of the C++ forge runtime's 24: `algorithm.h`, `broadcast_log.h`, `broadcast_log_narrow.h`, `cbor.h`, `codec.h`,
`content_line.h`, `optional.h`, `queue.h`, `queue_segmented.h` and `text_template.h`, each under `sce/forge/`. Giving
one runtime a prefix of its own would end the collision where it starts, and the refusals of both builds with it: the C
runtimes would be ordinary targets, and a target could link both. What it costs was measured on this tree:

- the 26 headers of `backends/c/forge-runtime/include/sce/forge` move, and with them the directory an install lays out
  under `include/sce-c/forge-runtime`;
- 51 include lines in the 26 C templates under `tools/codegen/templates` name the prefix, and 4 more in the generator's
  own sources, so every generated C11 file changes, and every committed expectation of one;
- 79 include lines in 59 files of `backends/c` name it: the runtime's own headers, the standard seams and their bodies,
  the compiled tiers and the C lane's tests.

A consumer that generates when it builds sees none of that in generated code, which follows the generator. What it sees
is every include line of C it wrote by hand against the runtime (a seam body that builds a byte string includes
`sce/forge/bytes.h`) and the include directory an installed SCE gives it. So the change is mechanical and wide, it is a
break of the C lane's source interface, and it grows with every C body written against the present names. It is not made
here: it is order step 4 below, to be taken before the C runtime's layout is declared stable, and the structure above
holds until then.

The order of what the Bazel entry leaves, continued from the amendment before this one:

4. A prefix of its own for one forge runtime's headers, which ends the collision and both builds' refusals.
   Taken (2026-12-09), in CMake and in Bazel: the C forge runtime's headers are `sce/c/forge/*.h`, and the decisions
   are the amendment of that date at the end of this record.

## Amendment, 2026-12-08: the C11 machine sends over a link

The C11 lane writes the statement's lowering now, to the decisions of the Rust one: the host holds the instances and
registers one sender for each link, the machine's table is asked before the sender, a value is made before the sender
is asked, and a send is no step of the table. What C leaves to decide is what a host registers, and what a link's
header says a value of a row is.

- **A link's header says one value of a row, and one send takes it.** A link with outbound rows declares
  `<link>_outbound_t`, an enumerator for each row; `<link>_sent_t`, the event with a union of one pointer for each
  row, to the value its codec declares; and `<link>_link_send(self, sent)`, which hands the value to the row's own
  `<link>_link_send_<row>`. A link that sends through a pool has `<link>_link_over_send(self, pool, sent)` in
  `<link>_over.h`, for a host that lends its pool (D4). A value that names no row sends nothing and is answered as a
  frame the driver did not send. This is what Rust's `Outbound` and `send` are, and what the receive side's
  `<link>_received_t` is to the rows a link raises. Rejected: a sender for each row, which lets a host serve one row
  of a link and forget another; and a sender handed the event's name and a `void *`, which no compiler holds to the
  row's codec.
- **The host registers one sender for each link the document sends over.**
  `<machine>_register_link_sender_<link>(sm, sender, user_data)`, `sender` a
  `<machine>_link_sender_<link>_fn`: handed `user_data`, the handle of the instance and the `<link>_sent_t`, valid
  for the call, and answering the link's `<link>_send_result_t`. A registration replaces the one before it. A restore
  builds the machine again, so a host registers again after it, as it registers its dialers. A machine that sends over
  no link declares none of it.
- **The machine's translation unit never sends.** A pool over the pool header's own storage is `static`, one in each
  translation unit that includes the header. A send made in the machine's source would take a slot of a pool no host
  sees. So the machine includes a link's header for its types, and the link's send is called in the host's translation
  unit, by the sender: the registration is how the statement reaches the one pool there is.
- **A function for each row the document sends.** `<machine>_link_send_<link>_<row>`, in the machine's source, is
  what a statement of the row calls. It asks the table: a handle the table no longer holds is `staleLink`, and the
  sender is not called. Then a link no sender is registered for is the send no host serves, `error.execution`
  (`processorUnregistered`). Then the sender, whose answer is the outcome: `pool_exhausted` is `poolExhausted`,
  read only of a link that names a pool; a codec status other than `SCE_FORGE_CODEC_OK` is `encodeRefused`;
  `SCE_FORGE_LINK_ERR_BACKPRESSURE` is `backpressureDrop`; any other status of the driver is `sendFailed`. Each is
  raised where the document names the event, under the id the statement writes, with the sentence the Rust machine
  raises, a row of the table of C11 reasons. Two sends whose functions would be named alike, by aliases and events that
  spell one identifier, are refused by name.
- **`pastLimit` has no cause in C11.** The C driver contract answers a frame it did not send as
  `SCE_FORGE_LINK_ERR_DRIVER` or `SCE_FORGE_LINK_ERR_BACKPRESSURE` (`sce/forge/link.h`) and has no answer for a frame
  past the instance's limit, so such a frame is `sendFailed`. A status for it is an addition to that contract and to
  every driver, and is not made here.
- **The statement makes the value, then calls.** The value is the struct the row's codec declares, each field what its
  `<param>` gives, made in a block of the statement's own and handed by pointer. Where a field's value can fail, its
  failure is read before the call and raises `error.execution`, as in Rust. A send that was not made ends its block.
- **Under the drive, whether a send may be made inside the pump is the driver's to say.** No owner stops a C host
  from handing a frame to the instance it is pumping: the link's send encodes into a buffer of its own, or a slot of
  the pool, and calls the driver's `tx`. A driver that cannot be asked to send inside its own `rx` has its host answer
  backpressure, as a Rust host does, or post the row's event. The test's host does the first, so the two lanes are
  held to one scenario.
- **What is written**: the sent value and the one send of a C11 link (`link_event_paths`); the sender, its
  registration, the function of each row and the statement's lowering (`a_statechart_sends_over_a_link_it_holds`);
  the reasons; and `link_events_speaker` compiled and run as its host serves it, each failure by its cause
  (`backends/c/tests/integration/test_a_machine_sends_over_the_links_it_imports.c`).
- **What remains**: the slot of `_event.data` sized by what can enter the queue (docs/adr/0086, section 8.1); and
  the machine talking to itself over a loopback link, in both lanes.

## Amendment, 2026-12-08: the slot holds a row's text in the builds that write it

The amendment of the lend left the slot of `_event.data` sized for the JSON of every row's record in every build. It
is now sized by what a build writes into it, which is a decision of docs/adr/0086 and is recorded there (section 8,
item 7). What it says of the coupling:

- **A row's event is the coupling's input of the slot, whether or not a transition takes it.** The coupling is the
  event's one producer, so the event is sized as the coupling writes it, and so are the event a link's refusals are
  posted as and the one it signals its backpressure by.
- **A machine that is only driven holds no text of a row.** Built with no inbox and no trace port, the machine lends
  each record to the call that processes its event and writes no JSON of it, and its slot counts none: a byte
  string of 262140 bytes no longer costs 1.5 MB an entry there.
- **A build with an inbox holds the text of a row it is lent**, which `<machine>_post_<link>` keeps in the inbox's
  slot. A row whose record holds no byte string lent is kept there as its record, and its text is no input.
- **A build with the trace port holds every row's text**, which its run trace says the event's data in.
- **Data another producer hands the machine under a row's event** is held to the slot as any data is, and refused
  whole past it. A row's event has no inject seam, so no host is told to hand one.
- **What is written**: the three sizes and the header's choice among them
  (`a_statechart_receives_a_link_s_rows`, `a_c11_slot_is_sized_by_the_inputs_its_build_writes`).
- **What remains**: a queue that holds a posted row in a typed form, so that a build with an inbox holds no JSON of
  it either (docs/adr/0086, section 8); and the machine talking to itself over a loopback link, in both lanes.

## Amendment, 2026-12-08: a machine talks to itself, and the two lanes' runs are held to one another

The receive coupling and the send were each held by a host that stood on one side of them: a test that handed the
pump frames it wrote, and a test that read the frames a send left on a wire. Order step 5 ends with the two holding
each other: a machine whose own sends are the frames its own rows raise events for, run in Rust and in C11, with the
run of one lane held to the run of the other. What that left to decide:

- **A machine and a link of their own.** The amendment of 2026-12-07 named `link_events_sessions` for this. It
  sends nothing, and it is the document the receive coupling's generated text is held on, so it stays as it is. The
  link `link_events_speaker` sends over encodes a query of two bytes, which its framer refuses when it comes back.
  A conversation needs a link whose outbound row encodes a frame its inbound row decodes, so
  `link_events_talked` declares one of each: `talked.turn.send` encodes `link_events_turn_frame`, the framer's
  three bytes and one byte behind them, and `talked.turn` decodes `link_events_turn`, that byte, behind a frame of
  message id 7. `link_events_talker` imports it, sends a turn with three left when it is told to begin, and answers
  each turn it hears with one fewer, under the header the turn came behind, until none is left.
- **The conversation ends by itself.** A pump reads until its driver has no frame (D2), in both lanes. Where the
  answer to a frame reaches the wire inside the pump's call, the pump reads it before it returns, so a conversation
  that never ended would never hand the call back. The turns count down, and the turn with none left is answered by
  nothing.
- **Two runs, by where a row's event is processed.** Off the drive, one instance stands on a wire that loops back:
  each pump posts the events of the frame the step before sent, and the machine takes them at its next step. Under
  the drive, a pair of instances stands on wires that cross: the machine speaks over the first its host opened and
  the host pumps the second, so the whole conversation runs within one call of that pump. A pair, and not the one
  instance, because the pump of an instance holds it for its call: a Rust host cannot hand it a frame then, and
  answers a send over it as backpressure, and the C host answers the same so that the lanes are held to one scenario
  (the amendment "the C11 machine sends over a link"). A driven machine that answers over the instance it hears on
  is told each answer failed, which `forge_link_sends` and its C twin hold; it is no conversation.
- **The run is what the trace port tells, recorded beside the document.** Each lane's host turns the machine's
  trace port on and holds the run, byte for byte, to `link_events_talker.<run>.<lane>.json` in
  `tests/forge/conformance/link_events/`, `<run>` being `posted` or `driven`, and records it again when
  `UPDATE_EXPECT` is set, as the lanes' recorded runs of `docs/formal/traces` are kept. They are not kept there:
  that directory holds the runs `sce-codegen formal traces` judges against a model its manifest names, and no model
  gives the rows of a link to this machine. `docs/formal/LinkChannel.tla` states the table and the stages of a
  link, not what its rows hand a machine.
- **The lanes are held to one another, and each to what the document describes.** With no model to give the run, a
  scenario of `sce_build::formal::replay` has nothing to be the run of. Its comparison is the one wanted, though:
  two runs are the same when they take the same steps, through the same rows, exiting and entering the same states,
  each step leaving the same configuration and saying the same data. So
  `a_machine_talks_to_itself_the_same_in_every_lane` reads the two lanes' recorded runs of each conversation and
  holds them to `parting`, the Rust lane's standing where a scenario's would. Agreement alone would pass two lanes
  that are wrong alike, so the steps the document describes are written out by hand three times, in each lane's
  test and in the judge, with the frames on the wire and what the machine counted.
- **What a step says.** The control of the step; the machine's variables once it is over, in the saved form, the
  handle the machine keeps among them; and the data of a row's event where the document's model gives that data a
  type (docs/adr/0156, D17), which both lanes ask of one list: the count of each turn is read there, of the record
  its row decoded. The door's own steps, which version 3 of the format
  reads (`handles`), are written by no C11 port, so neither host writes them and the judge reads none: an instance
  opened is seen as the step that takes its event.
- **The steps are the same under the drive as off it.** From `begin` on, each lane takes the same steps in the two
  runs, which the judge holds: a row's event lent to its step and one posted and taken from the inbox are one
  external step of the run.
- **What is written**: the four documents; the Rust host (`forge_link_loopback`); the C11 host
  (`c11_integration_a_machine_talks_to_itself_over_a_loopback_link`), the first C11 machine that imports a link
  built with its trace port on; and the judge (`a_machine_talks_to_itself_the_same_in_every_lane`).
- **What remains**: a queue that holds a posted row in a typed form (docs/adr/0086, section 8). An outbound row
  encodes its frame whole (D3), so the frame a machine sends and the body its row decodes are two codecs that say
  the same bytes, kept in step by this conversation and by no rule: a row that encodes a body behind the link's
  framer is not designed. The other lanes couple no link, and record no run of this machine.

## Amendment, 2026-12-08: a queue holds a coupled event as its record

docs/adr/0086, section 8, item 8 decides what a queue entry and an inbox slot hold of an event a link's coupling
raises, a row's, a refusal's or a signal's. It is a decision of that section, since it is about the slot of
`_event.data`, and it changes what this record says in four places. Each lands in the order that item gives.

- **A posted row is copied as its bytes.** The amendment "a C11 machine is lent a row's byte string" has a post keep
  a lending row as the record's JSON, and the machine lift the record out of that text where it takes the event. The
  entry keeps the record instead, with the bytes its views lend in the entry's slot, and the take aims the views at
  them. The record stays the one type that amendment asked for: it holds a view under the drive and off it.
- **A saved state holds no coupled event.** D1's sentence "An event of the saved queue that borrowed an rx slot (D2)
  is saved as its value" is withdrawn. A restore closes every instance (D1) and an event of an instance the table no
  longer holds is discarded where it is taken (D2), so the value had no reader. A save leaves such an entry out.
- **A coupled event with no record is refused.** D2 gives a row's event no inject seam and no lend a host calls.
  Text a host or a peer hands the machine under the event's name was still read, a record lifted out of it. It is
  refused at the door now, as a delivery whose data cannot be read is.
- **What remains of D2.** "A received event holds its frame's slot, not a copy" is built in neither lane: a post
  copies, in Rust into the record and in C11 into the entry. Until a link with an `<sce:rx-pool>` lends its slot to
  the events it posts (D4), a build with an inbox holds the bounds of a row's lent byte strings in every entry.

## Amendment, 2026-12-08: a link with an rx-pool lends its frame's slot to the events it posts

D2 decides that "a received event holds its frame's slot, not a copy", and D4 that the slot is lent to the events
of its frame under a hold count. The pool's part is built in both lanes: the lending form has `lend`, `hold`,
`release` and `lent`. The link's part and the machine's are not. A link that names an `<sce:rx-pool>` receives as
one that names none, into a room its caller holds or out of the frame its driver holds, and a post copies: in Rust
into the record, in C11 into the entry, where docs/adr/0086, section 8, item 8 leaves a build with an inbox holding
the bounds of a row's lent byte strings in every entry and slot. This amendment decides what the design left open,
for both lanes alike, and the order it is built in.

- **The pool is the deployment's, in the form that lends.** Only that form has a book, a generation, an index and
  holds (D4), so the receive path over a pool is over a `Pool<St: SlotStore>` in Rust and a `<pool>_over_t` in
  C11. A link that names an rx-pool gains a second pump beside the one it has: `pump_over` in Rust,
  `<link>_pump_over` in C11's `<link>_over.h`, by the rule D4 gave the send. It is handed the pool where the first
  pump of a stream is handed a room, and each slot is lent at the pool's slot length. The pump it had stays: a
  host that only drives and keeps one room needs no pool. The link reads the pool's cache policy as it reads its
  codecs, through its own `<sce:import kind="buffer-pool">`, so a link that names an rx-pool it does not import
  has the first pump alone.
- **The world fills the slot it is handed.** `Link::rx` hands a piece the world holds until it is asked for the
  next, as many frames as the stream had. Over a pool that is the wrong shape twice: every byte is copied out of
  the piece into its slot, and a pool with no free slot leaves the rest of a piece nowhere, since the piece is
  the world's only until the next is asked for. So over a pool the pump asks the world for what it has room for,
  and the world writes it where it is told: `LinkFill::fill(room)` in Rust, a `sce_forge_link_fill_fn` in C11,
  each answering how many bytes it took off the wire, or that nothing is pending. Of a stream the pump asks for
  the rest of a header, then for the rest of the frame the header states, so no fill passes a frame's end and the
  bytes not asked for stay with the world; of datagrams it asks for one whole, and one longer than the room is
  answered by its length, cut to the room, and refused as oversize. No byte is copied between the world and the
  machine. Both stand beside `sce_link_runtime::Link` and `sce_forge_link_ops_t`, which stay as they are, until
  a seam `link_rx` declares the receive side (docs/adr/0170).
- **A frame is gathered in a slot the instance holds armed.** The pump arms a slot (`link_arm_rx`, `free →
  dma-armed-rx`) and hands the world its room; when the frame is whole it runs the two edges RFC §synth-5-E gives
  the context that writes a receive slot, `dma_start_rx` and `rx_complete`, and lends the slot. The transmit side
  runs its two the same way (`take` and `complete` of `TxLend`). The ownership machine is unchanged: no state
  and no edge is added. Between two pumps an instance holds a slot only while a frame of a stream is partly read;
  one that ends there returns it (`close_over`, `<link>_close_over`), as does a stream that lost where its
  frames start.
- **The gathering is the runtime's.** What reads a stream's frames by their header is one reader, whichever way
  its bytes come: `Deframe` and `sce_link_deframe_t` say what they ask for next and what the bytes they were
  given ended, and the reader of pieces is that over a copy. The gathering over a pool is
  `sce_link_runtime::gather` and `sce/forge/link_gather.h`, written once for each lane over the pool's
  operations (`RxLend`, `sce_link_rx_pool_ops_t`), which a generated link supplies over its rx-pool's lending
  form as it supplies `TxLend` over its tx-pool's.
- **A pool that maintains a cache is not filled by a call.** `rx_complete` of a pool whose `cache-policy` is
  `maintain` invalidates the lines of the slot, which is right after a bus master wrote it and loses what the
  processor wrote, and a stream's header is read before its frame is complete. A link whose rx-pool maintains a
  cache is generated with no `pump_over`: its slots are a bus master's to fill, armed and completed by its
  interrupts and not by a call, and until a world does that it receives as a link that names no pool.
- **The slot is lent to the delivery of its frame, and each event posted holds it.** A whole frame is lent with one
  hold, the delivery's (`lend(pool, 1)`). The pump hands `inject` each event of the frame with the index of the
  slot, and releases the delivery's hold when the frame's last event or refusal was handed on. A frame whose event
  the consumer did not take (`block`) keeps the delivery's hold until the pump that delivers it to its end; the
  slot is where the frame waits, in place of the caller's room or the driver's frame. The slot returns to the pool
  at the release that leaves no hold, and the pump arms the next.
- **A pump that finds no free slot stops.** It asks the world for nothing more, as a pump stopped by `block` asks
  for nothing: the bytes stay with the world, and the next pump arms again. This is the pool's backpressure, and it holds
  whatever the link declares for its inbox: a deployment that sizes the pool at `c` slots holds at most `c` frames
  between the wire and the end of their events' macrosteps. The instance answers whether its last pump stopped so
  (`is_starved`).
- **Under the drive nothing more is held.** `receive_<link>` and `<machine>_receive_<link>` lend the record to the
  call that processes the event, as they do, its views now of the pool's slot. The delivery's hold covers the call.
- **A post holds the slot for its event.** The post of a link with an rx-pool is handed the frame's index. For a
  row whose record lends a text or a byte string, the entry holds the record with its views of the slot and the
  index, and one hold of the slot; no byte of the frame is copied. The hold is released when the macrostep of the
  event completes (D4), and where an entry ends without one: an event discarded where it is taken (an instance the
  table no longer holds, a delivery its door refuses), a queue or an inbox emptied (a reset, a restore, the end of
  a run, the machine's destruction). A post the inbox refuses took no hold. A row whose record lends nothing is
  posted as it was, its values copied, and holds nothing.
- **In Rust the hold is a value.** The record a post makes holds a `FrameHold`: the pool behind a shared handle
  and the index. Making one takes a hold, a clone takes another, and its drop releases, so every path an entry ends
  on releases without being written, the engine's own among them. The record keeps each lent member as its place in
  the frame and reads itself as the borrowed form every reader reads (docs/adr/0124), each slice good for as long
  as the record is borrowed. A payload that is posted is `Send`, so the pool a hold names is one whose book is
  shared (`<sce:sharing>shared</sce:sharing>`); the types refuse another.
- **In C11 each place an entry ends is written.** The host registers the pool the instances of a link receive
  into with the machine (`<machine>_register_link_frames_<link>`), as it registers the link's sender. The entry
  keeps the index beside the record, whose views stay aimed at the slot, and the machine calls `<pool>_over_hold`
  where the inbox takes the post and `<pool>_over_release` at each place named above. A post of a row that lends
  made before a pool is registered is not taken. A pool the pumping context and the machine's both move is
  `shared`; one moved by the holder of the drive alone is `owner`, and no check tells the two deployments apart.
- **The slot of `_event.data` holds nothing of such a row.** In a machine whose own readers read typed data, a row
  of a link with an rx-pool is an input of no build (docs/adr/0086, section 8, item 8, whose table gains the row):
  an entry is the index and the record, 16 bytes and the views, where a build with an inbox held the bounds of the
  byte strings. For a row whose body is a byte string of 262140 bytes that is 262141 bytes fewer in every queue
  entry, inbox slot and scratch buffer.
- **A machine whose own readers read the text of every event is not changed.** Its coupling writes the row's text
  into the slot of `_event.data`, which is a copy, and takes no hold (docs/adr/0086, section 8, item 8, the fourth
  row of its table).
- **A saved state.** A save leaves out an entry that holds a coupled record (docs/adr/0086, section 8, item 8), and
  the machine that saved still holds the entry and its slot. A restore empties the queue it replaces, releasing
  what it held.
- **Order.** (a) The reader that says what it asks for, and the gathering over a pool, in each lane's runtime;
  then `pump_over` and `<link>_pump_over`, with a pool and a link of the conformance documents that receive into
  it, held by each lane's host. (b) The C11 coupling: the registration, the post that holds, each
  release, and the slot. (c) The Rust coupling: `FrameHold`, the record that holds one, and the post. (d) The
  machine that talks to itself receives into a pool, so the two lanes' runs are held to one another with the slot
  lent. Each step lands with its tests.
- **What remains**: the seam `link_rx`, which declares what `Link` and `LinkFill` stand in for; a world whose
  bus master fills the slot; an output that borrows from the frame (D4, D5), which no send makes yet, since a
  send encodes its value; and a length an instance lends its slots at that is shorter than the pool's, which no
  document states.

## Amendment, 2026-12-08: a C11 decode lends the byte string it reads

The amendment before this one has a C11 entry keep "the index beside the record, whose views stay aimed at the slot".
Step (a) built the pump over a pool in both lanes, and the C11 views are aimed elsewhere. A C11 codec's value holds a
byte string in an array of its bound (`uint8_t <field>[N]` and `<field>_len`), which `<codec>_decode` copies into;
a link's delivery decodes each row's value into one of its own, on the stack of the context that pumps, and the record's
view is of that copy. So in C11 every frame's byte string is copied once between the slot and the machine, the
delivery's frame is as large as the row's bound (262140 bytes for a consumer's body), and a view of the copy cannot
outlive the delivery: a post that held the slot would hold bytes its record does not read. The Rust codec's value
borrows the bytes it was decoded from, so the Rust lane has none of this. What the rx-pool amendment decided needs
the C11 decode to mean what the Rust one does, and that is decided here, before step (b).

- **A C11 codec has a decode that borrows.** `<codec>_decode_borrowed(cursor, out, …)` reads the frame `<codec>_decode`
  reads, into a `<codec>_borrowed_t`: the members of `<codec>_t`, but the byte string is a `sce_forge_bytes_view_t`
  (`data`, `len`) of the bytes the cursor read it from, and no array. It refuses the frames `<codec>_decode` refuses,
  with the same status at the same position, but one: the capacity a deployment gives the byte string below its bound
  (docs/adr/0077, section 7) is the size of an array the borrowed value does not have, so the bound alone is held. The
  value is good for as long as the bytes the cursor was made over stand, and holds no pointer after that.
- **It is written for a codec whose layout is fixed but for a last byte string.** That is the positional layout
  (`positional_layout_is_valid`) with no variant and a last field of `sce:bit-size="tail"` or a length the frame
  states: every field before it has its offset where the codec is generated, so the byte string's place is the
  frame's start and a constant. It is the shape of a body behind its own fixed fields, which is what a row carries.
  One rule says which codecs have it, read by the codec's generation, by a link's and by a machine's coupling. A codec
  with no byte string of its own has nothing to lend, and `<codec>_t` is its only form.
- **`<codec>_t` and `<codec>_decode` are as they were.** A value a consumer fills to encode, keeps, or compares
  owns its bytes, and `<codec>_encode` reads that type.
- **A C11 link decodes a row's value by it.** Where the codec a row names (`<sce:inbound decode>`) has the decode that
  borrows, the delivery decodes into a `<codec>_borrowed_t`, and the member of `<link>_received_t` for the row's
  event is a pointer to one. This holds for every link, with an rx-pool or none: the view is of the frame where the
  pump received it, the caller's room, the driver's frame or the pool's slot, and the delivery's own frame no longer
  holds the bound. A host that read `received->value.<event>-><field>` and `<field>_len` reads `<field>.data` and
  `<field>.len`. The rows of one event carry one type, so the value is the one that borrows where every row of the
  event decodes by such a codec: an event one of whose rows carries the framer's own value, or an entry of a list, is
  handed on as the value that owns its bytes by every row. One rule says so to the link's generation and to the
  coupling of a machine that imports the link (`c11_value_is_lent`).
- **So a record's view is of the frame.** `<machine>_row_make_<event>` aims the record's view where the codec's view
  points, and under the drive the machine reads the frame in place, in the slot when the link is pumped over a pool.
  A post of a link with no rx-pool keeps the bytes in the slot of its entry, as it did, copied out of the frame once
  where they were copied out of the delivery's value.
- **A post holds the slot for a row whose byte string is a view of it.** That is a row of a link pumped over its
  rx-pool whose codec has the decode that borrows. The rule of the amendment before this one is for such a row: its
  entry is the index and the record, and the slot of `_event.data` holds nothing of it. Any other row of such a link
  is posted as a row of a link with no pool is.
- **The framer's value is not lent.** It is handed on beside every event of the frame and held in a row's record as a
  record of its own (`header`), copied with its holder, so the delivery decodes it by `<framer>_decode`. A row that
  carries the framer's own value (no `decode`) reads that copy. A framer that is its header alone copies nothing of
  a payload, so a link whose frames are long states such a framer and reads the payload by a row's codec.
- **Alternatives rejected.** Aiming the record's view by an offset the link knows, after `<codec>_decode`: the view
  would be of the slot, and the decode would still copy the bound onto the stack of the pumping context for every
  frame. Having `<codec>_t` hold the view: it is the type `<codec>_encode` reads and a consumer fills, and a value
  that owns nothing cannot be kept. Leaving the post to copy with a pool present: the hold would be of a slot nothing
  reads, and the entry would stay as large as the bound.
- **Order.** Step (b) of the amendment before this one opens with it: the decode that borrows and the link that decodes
  by it, with their tests, then the registration, the post that holds, each release, and the slot.
- **What remains**: the decode that borrows for a codec read by a moving cursor (a text, an optional field, a list, an
  embedded body, a variable-length integer), for one that dispatches to a variant, and for a CBOR map or a content
  line, each of which a row may name and whose byte strings are copied meanwhile; the framer's value lent; and a text
  lent as a counted view (the amendment "a C11 machine is lent a row's byte string").

## Amendment, 2026-12-08: where a C11 entry holds its frame's slot, and where it lets go

The two amendments before this one decide that the entry of a row whose byte string is a view of the frame keeps the
index beside the record and holds the slot, and name the places the hold ends. Writing step (b) met choices they
leave open. They are decided here, before the code; the two about a view and about the entry's slot were met in
the code and are recorded with it.

- **An entry says whether it holds.** A C11 event is made zeroed, and a zeroed index names a slot: the first slot of a
  pool, at the generation of its first lending. So the entry keeps a flag beside the index (`framed`, `frame`), false
  in every event but one the post of such a row wrote. A record of such a row whose entry says it holds nothing was
  made by no post: its views are of bytes no one holds for it, and a queue refuses it where it would keep it, as it
  refuses data that does not fit its slot. An entry of any other event that says it holds is refused the same way.
- **One hold, which moves with the entry.** The post takes the one hold of an event. The entry is then moved, never
  copied: from the slot of the inbox to the external queue, and from the queue to the machine's current external
  event. No holder takes a hold of its own, so nothing after the post can fail to take one, and each place an entry
  ends releases once: a queue that has no room for the entry, or drops it as an event the run never saw; the machine's
  current event, when the macrostep of the event is complete, before the inbox is drained and another event taken;
  and `_destroy`, for what the queue, the current event and the inbox still hold. An event discarded where it is
  taken is released where its macrostep would have ended. At that release the machine unbinds the record its readers
  read the event through, as the end of a lend's window does (docs/adr/0124, D5), so no reader is left a view of a
  slot the pool has taken back.
- **The post holds before it offers.** The inbox's writer cannot fail, and the owner may take an input as soon as it
  is written, so the hold is taken before the input is offered and released where the inbox refuses it. A post the
  inbox refuses holds nothing once it returns, under each of the link's backpressures.
- **The views are held to the slot.** The post is handed the frame's index and the value as two arguments, and its
  entry keeps the value's views past the call. It is taken only where the registered pool names a lent slot by that
  index and each byte string of the value lies in that slot. Any other post of such a row is not taken
  (`SCE_LINK_POST_UNFIT`): one made before a pool is registered, one made from the pump that is handed no pool, with
  the index no slot has, and one whose value was decoded from other bytes than the slot's.
- **The post of a link one of whose rows holds is handed the index.** `<machine>_post_<link>` of a link that
  receives into its rx-pool, one of whose rows views its frame, takes the frame's index after the instance's handle,
  for every row of that link, in the order `<link>_inject_over_fn` hands them, so a host's inject hands its arguments
  on; and the machine has `<machine>_register_link_frames_<link>`. A row that holds nothing does not read the index.
  A link none of whose rows holds, since no codec of its rows lends or the machine's own readers read the text of
  every event, is posted as a link with no pool is, with no index and no registration: its entries would keep
  nothing of a slot. `<machine>_receive_<link>` is as it was: under the drive the delivery's hold covers the call.
- **A view takes no hold with it.** The machine reads what its holders hold through views (docs/adr/0086, section
  8.5 (d)), and whoever keeps a view copies it. So a view of a holder says it holds nothing, and an event queued from
  one is refused as an event no post made. The one view that hands a hold on is that of an input the inbox held, to
  the entry of the external queue that keeps it.
- **The entry's slot of `_event.data` holds nothing of such a row.** The record, the index and the flag are the
  entry; the table of docs/adr/0086, section 8, item 8 gains the row.
- **A C11 machine is made in storage its host holds.** `_init` and `_restore` construct a machine and read nothing
  of what the storage held, so neither can release what a machine there held. The rx-pool amendment's "a restore
  empties the queue it replaces, releasing what it held" is, in C11, the host's `_destroy` of the machine it
  replaces, as it is for everything else a C11 machine owns. The pool is registered once, before the first post, and
  stands until the machine is destroyed. It stands, with the inbox, in the part of the machine a child session
  started again in the same slot keeps (docs/adr/0084), so an input posted to the session that ended is released by
  the one that follows it. `_destroy` takes each input the inbox holds when it is called, since an input is read
  nowhere but out of the inbox, and releases the slot of one that holds, as a machine with a script engine takes
  each to free its text. What this leaves: a post made to a child's slot after its session was destroyed, in a slot
  no session is started in again, keeps its hold, since nothing takes that inbox again. A host ends its posts to a
  session before the tree that holds it is destroyed.

## Amendment, 2026-12-09: in Rust a view of the frame holds its slot

The rx-pool amendment's "In Rust the hold is a value" names a `FrameHold` behind "a shared handle", has the record
keep "each lent member as its place in the frame", and has the types refuse a pool that is not `shared`. Writing
step (c) met what those words leave open, and replaces one sentence of them. Each choice is decided here, before the
code.

- **The handle is `&'static dyn FramePool`.** A queued payload carries no borrow (`StatePolicy::Payload` is
  `'static`) and is one type, fixed where the machine is generated, while whether the pool owns its storage or is
  made over the host's is the host's choice (D4). So a hold names its pool through a trait object, by a reference
  that is `'static`: a pool with no slot out is a `const` value that lies in `.bss` (D4), which a deployment
  declares in a `static`, and one cut at run time over a `&'static mut` buffer is leaked once where it is made.
  `FramePool` is `hold`, `release` and `frame`, the bytes of a lent slot. It is an `unsafe` trait and `Sync`:
  its implementation promises that the bytes of a slot stand, written by nothing, from a hold it answered to the
  release of that hold. It stands beside `SlotIndex` in `sce_portable_bytes`, the crate a pool's module and a
  machine's both name already, and needs no allocator. A pool whose `<sce:sharing>` is `shared` implements it over
  every storage that may move to another thread. An `owner`'s pool is not `Sync` and cannot.
- **A view holds.** This replaces "the record keeps each lent member as its place in the frame".
  `FrameHold::take(pool, index)` takes one hold of a lent slot, a clone takes another, and its drop releases.
  `bytes_of(part)` and `text_of(part)` answer a `FrameBytes` and a `FrameText`: a view of a part of the frame that
  holds the slot itself, by a hold of its own, and none for a part that does not lie in the slot. The record a post
  makes holds each text and byte string of its row as such a view, present or optional, and every other member as
  the value it is. A view dereferences to its slice, so the record reads itself as the borrowed form every reader
  reads (docs/adr/0124) by the reading an owned record has. Two views are equal when their bytes are, and `Debug`
  says a view's slot and place, never its bytes. One hold for each view, in place of one for the record beside the
  places of its members, since a view is then good by itself: a text the codec checked once stays the text it was
  for as long as its view lives, and no place is ever read against a frame it was not made in. A generated record
  of a hold and places could promise neither by its types. A record with two views counts two in the book, which
  counts to 2^32 - 1; a clone the book has no count for panics, since a count is never wrapped.
- **The post is handed the pool and the index.** `post_<alias>(link, frames, frame, received, header)`, of a link
  whose posted events hold: `frames` is `&'static` the link's rx-pool in its lending type, named by the sibling
  convention, and `frame` the index `pump_over` hands `inject`, for every row of that link, as in C11. Nothing is
  registered. A C11 machine is told its pool because the machine calls the release; a Rust view carries its pool.
  The types refuse a pool of another document, one whose storage may not move to another thread, and one that does
  not live for the program.
- **Which link holds.** One that is pumped over its rx-pool (`gathers_in`), whose pool is `shared`, one of whose
  rows lends a text or a byte string, in a machine whose own readers read typed data. The other rows of such a link
  are posted as they were, their values copied. A link whose rx-pool is an `owner`'s is posted as a link with no
  pool is, every row copied: that pool is moved by the holder of the drive alone, no value that names it is `Send`,
  and an inbox takes no other (docs/adr/0084). Here the lanes differ. A C11 post holds a slot of either pool, and
  "no check tells the two deployments apart"; in Rust the pool's type tells them apart, and the generator reads the
  same word of the pool's document.
- **A post that cannot hold is refused by a refusal of its own.** `post_<alias>` of such a link answers
  `FramePostRefusal`: `Inbox`, the inbox's refusal as every post answers it, or `Unfit`, C11's
  `SCE_LINK_POST_UNFIT`, where the index names no slot the pool holds lent or a text or a byte string of the value
  does not lie in that slot. Whichever it answers, nothing is held once it returns: the record it made is dropped.
- **The hold ends where the record is dropped.** The engine keeps the record of the event that is `_event` beside
  its turn (docs/adr/0124) and drops it where it takes the next event, internal or external, or where the turn
  returns. A queue or an inbox that is emptied or dropped (a reset, a restore, the end of a run, the engine's own
  drop) drops its entries, and an event discarded where it is taken is dropped as any other. So a slot is the pool's
  again before the engine takes another external event or returns to its host, and sooner where the macrostep takes
  an internal event, by which time `_event` is no longer the row's. C11 releases when the macrostep is complete.
  Both are D4's rule, never before the event's last reader; where within a macrostep the slot returns is not held
  alike between the lanes, and a host reads the pool between the engine's calls.
- **Under the drive, and in a saved state, nothing is changed.** `receive_<alias>` lends the borrowed form made of
  the slot, which the delivery's hold covers. A save leaves out an entry that holds a coupled record, as it did.
- **What the promise rests on.** The pool's `hold` and `release` stay calls by index, which the pump's delivery
  makes and a C ABI may cross, and they are safe calls: a caller that releases a hold it did not take returns a slot
  its views still read, and the book counts it only once no hold is left. The `unsafe` is where the pump's own
  reading of a lent slot already had it (`RxLend::lend`), and is written once, in `sce_portable_bytes`, for every
  machine.
- **Alternatives rejected.** `Arc<Pool>` for the handle: an allocator under a type every profile of a machine
  compiles, and a second count beside the book's. A machine generic over the pool's storage: a parameter through the
  policy and each type it names, for a choice that is the host's. Registering the pool with the engine, as C11 does:
  a post made before the registration would need a refusal no type gives, and the record would name its pool by
  nothing. A hold of an `owner`'s pool that is not `Send`: no inbox takes its record, and a machine under the
  drive is lent the slot already.
- **Order.** Step (c) is two pieces. First `FramePool`, `FrameHold`, `FrameBytes` and `FrameText` in
  `sce_portable_bytes`, and the `shared` pool's implementation, with their tests. Then the coupling: the record
  that holds its views, the post, and its refusal, with the machine `link_events_holder` held in the Rust lane to
  what the C11 lane holds it to.
- **What remains**: every hold of a Rust pool as a value, the delivery's among them, after which the pool has no
  release by index for a caller to misuse; and a list or a nested record that views the frame, which the borrowed
  form does not hold yet (the amendment "the receive coupling, in Rust").

## Amendment, 2026-12-09: the Rust record views its frame as far as its borrowed form reaches

The amendment "in Rust a view of the frame holds its slot" ordered the coupling "with the machine
`link_events_holder` held in the Rust lane to what the C11 lane holds it to". Writing the coupling met that the Rust
lane writes no such machine, and had not before any pool. What that decides:

- **What was met.** The message of `link_events_gathered` is decoded behind its framer, so its record holds
  `header`, the framer's view (D2), and `stream_header_frame` says a `payload`: the view is a record that holds a
  byte string. The borrowed form of a row's record holds a text and a byte string as members of the record itself,
  and no record that holds one (the amendment "the receive coupling, in Rust", "What remains"), so the Rust coupling
  refuses the machine by name where it is generated, as it refuses every machine over a link whose framer says a
  byte string and one of whose rows decodes behind it. `link_events_reader` is refused the same way, and both are
  held by the C11 lane alone.
- **The record that views is defined over the borrowed form.** An event holds its frame's slot where its record has
  a borrowed form and the other three conditions of "Which link holds" stand, and its views are exactly the members
  that form borrows: a text and a byte string of the record itself, present or optional. So the two forms cannot
  come apart, the record reads itself as the form by dereferencing, and a record the borrowed form does not hold is
  refused once, where it was, by one sentence. When the borrowed form holds a record within a record, the view
  follows it there by the same rule.
- **`Unfit` is said of a row that holds.** A row whose record views nothing is posted as the record it owns and
  reads nothing of the pool or of the index, so it is posted whatever the index names, as C11 posts it
  (`SCE_LINK_POST_UNFIT`, "for a row that holds"). The hold a row's views are made of is taken in the arm of that
  row.
- **A row that carries the framer's own value holds too, in Rust.** A Rust decode borrows every text and byte string
  of its value from the frame, the framer's among them, so such a row's record views the slot where the framer says
  a byte string. A C11 framer's value is not lent (the amendment "a C11 decode lends the byte string it reads"), and
  the C11 post of such a row copies. The lanes say the same data to the machine and differ in what they copy, until
  the C11 framer's value is lent.
- **The machine the Rust lane is held on.** `link_events_keeper` imports `link_events_gathered_notes` as `kept`: the
  datagram link of `link_events_noted`, three bytes of `link_events_frame` and a note of `link_events_note` behind
  them, with `<sce:rx-pool ref="link_events_rx_pool"/>`. Its framer says no byte string, so the header its row's
  record holds is plain data, and the note's name and tag are a text and a byte string of the record itself: the
  shape the Rust lane writes, and one the C11 lane writes too, since the note's codec ends in a byte string. The
  Rust lane holds it to what the C11 lane holds `link_events_holder` to: a posted note read in its slot with no
  byte copied, the slot the pool's again once the engine is done with the event, an event queued behind another
  keeping its slot meanwhile, a post that cannot hold answering `Unfit` and holding nothing, and an engine dropped
  returning what its inbox held. Step (d) holds the two lanes to one another on one machine.
- **What remains**, beside what the amendment before this one lists: a record within a record in the borrowed form
  and in the record that views, after which the Rust lane writes `link_events_holder` and `link_events_reader`.

## Amendment, 2026-12-09: the machine that talks to itself receives into a pool

Step (d) of the amendment "a link with an rx-pool lends its frame's slot to the events it posts" has the machine
that talks to itself receive into a pool, "so the two lanes' runs are held to one another with the slot lent".
Writing it met what that sentence leaves open.

- **The link receives into the pool, and each host pumps over it.** `link_events_talked` names
  `<sce:rx-pool ref="link_events_rx_pool"/>`. Each lane's host pumps the instance the machine hears on over a pool
  of that pool's lending type, two slots of 64 bytes over storage the host holds, and its world writes each datagram
  where the pump tells it (`LinkFill`, `sce_forge_link_fill_fn`). The pump that copies stays generated, and no
  host of this machine calls it.
- **What is lent, and what is copied.** Under the drive each event of a frame is processed within the delivery that
  holds the frame's slot, in both lanes. A turn's record is a count and a frame's is the framer's numbers, so no
  record of this link views anything of the slot: a posted event is copied and holds nothing, by "Which link
  holds", in Rust and in C11 alike, and neither machine is handed or registered the pool. Each host holds every
  event to have been handed on with an index its pool holds lent, and every slot to be the pool's again when its
  pump returns, with no release counted twice.
- **The run is not moved by the pool.** A step of the run trace says the event, the rows, the configuration and the
  data, and the pool moves none of them. What each lane records of a conversation, and what
  `a_machine_talks_to_itself_the_same_in_every_lane` holds the two to, are what they were, now of a link that
  receives into a pool.
- **Rejected: a byte string in the turn only so that a post holds.** The turn is what the machine's send encodes
  and its row decodes; a byte string no step reads, written into it to make the post hold, would make the document
  say a conversation it does not have.
- **What remains**: one machine whose posted event holds its slot in both lanes, held to one run, which needs a
  conversation whose turn carries a text or a byte string. Until then the posted hold is held lane by lane, by
  `link_events_holder` in C11 and `link_events_keeper` in Rust.

## Amendment, 2026-12-09: an open no transition takes is refused

A machine imported a link that names an `<sce:opened>` and had no transition that takes its event. Every instance its
host opened was closed as unclaimed when it opened, every row of it was discarded, and nothing said why.

- **The import is refused.** A machine that imports a link naming an `<sce:opened>`, with no transition that takes its
  event by any descriptor (a prefix and `*` included) in any state, is `validation/link-opened-untaken` at the
  link's import (`link_dial::refuse_untaken_opens`), on every route that reads a document. The refusal names the
  import, the event and the link, and says that every instance the host opens is closed the moment it opens.
- **A dial is not judged so.** The machine asks for a dial in a state of its choosing, so a dial whose completion it
  lets go untaken is an instance it chose to have closed; `link_events_dialer` asks for one (`unheeded`).
- **What the rule leaves to the model.** A transition that takes the open in a state the machine is not in when the
  open arrives leaves that instance unclaimed all the same. That is a question of the machine's run, not of its
  text, and the rule does not answer it.

## Amendment, 2026-12-09: the C forge runtime's headers are `sce/c/forge/*.h` (order step 4)

Order step 4 of the amendment "one forge runtime to a target, in Bazel" is taken in the C lane's sources and the CMake
build. A C++ program that calls a C library generated in the C11 lane includes that library's headers, and with them
the C forge runtime's, in a unit that also includes the C++ forge runtime's and the C++ the generator writes. What the
two lanes met on there, and the decision for each:

| What met | Where | Decision |
|---|---|---|
| Include paths | ten names under `sce/forge/` in both runtimes: `algorithm.h`, `broadcast_log.h`, `broadcast_log_narrow.h`, `cbor.h`, `codec.h`, `content_line.h`, `optional.h`, `queue.h`, `queue_segmented.h`, `text_template.h` | the C runtime's 27 headers and its table move to `sce/c/forge/` under the same include root; the C++ runtime keeps `sce/forge/` |
| Runtime include guards | `SCE_FORGE_QUEUE_SEGMENTED_H` in both runtimes | the C runtime's guards are `SCE_C_FORGE_<NAME>_H` |
| Generated include guards | one document generated in both lanes gave both headers `SCE_FORGE_<NAME>_H` (the standard `error_reason.h` is one), so a unit that included both read the second as empty | a generated C11 header's guard is `SCE_C_GENERATED_<NAME>_H`, by one function of the generator for every kind; the C++ guards stay |
| Macros both lanes define | `SCE_QUEUE_SCQ_SPINS`, `SCE_TRACE_PORT`, `SCE_INBOX_PORT`, `SCE_DOCUMENT_DIGEST_<NAME>`, a machine's `<NAME>_TRACE_PORT` and `<NAME>_INBOX_PORT` | kept: each is defined under `#ifndef` with one default, or to one value, so it is one knob for both lanes |
| Names | none: the C++ runtime is in `SCE::Forge`, generated C++ in `SCE::Generated::<Name>`, and the C lane's names are global and prefixed | nothing to change |
| Linkage | three C runtime headers did not open `extern "C"` (`sce/types.h`, `sce/number_text.h`, `sce/payload_reading.h`) | they open it, as the runtime's other headers do |

The prefix is the C runtime's because the C++ runtime's names are the ones an installed SCE's C++ consumers and the
embed manifest already read, and the C runtime's layout had not been declared stable, which is when step 4 said to take
it. With the names apart the structure that held the two runtimes apart in CMake has no reason left: the compatible
interface property `SCE_FORGE_RUNTIME` is withdrawn, a target links both forge runtimes, and the install-tree probe
`mixed` builds and runs a C++ program that includes headers of both, where it held that the configure was refused.
The ctest `c11_headers_beside_the_cpp_forge_runtime` compiles one C++ unit with the ten names of both runtimes, both
lanes' `error_reason.h` and a standard seam's C11 header, at C++20 because a seam's initial state is a designated
initializer.

The Bazel half is taken the same way. The structure of the amendment "one forge runtime to a target, in Bazel" had one
reason, the ten shared names, and is retired with it:

- **A C runtime is a cc target.** `@sce//:sce_c_runtime`, `@sce//:sce_forge_runtime_c` and `@sce//:sce_seam_runtime_c`
  are aliases of the root package to the `cc_library` that holds each runtime's headers, which the root and the
  runtime above it alone see, so a consumer names a runtime by its CMake target's name, among the `deps` of any cc
  target. The provider `SceCRuntimeInfo`, the rule `sce_c_runtime_headers` and the private rule that turned one into
  a `CcInfo` and refused a library that brought the C++ forge runtime are removed from `scripts/sce_codegen.bzl`.
- **Generated C11 keeps its runtimes to itself.** `sce_generated_library` compiles a C11 plan as a `cc_library` that
  takes the C forge runtime and the C seam runtime among its `implementation_deps`, as `sce_add_forge` links them
  `PRIVATE`: a choice of what a dependent is given, no longer a guard. Bazel 7 still reads the attribute under
  `--experimental_cc_implementation_deps`.
- **`sce_c11_library` is removed.** It was the one way to compile C against a runtime while the runtimes were no cc
  targets. C written by hand against a runtime (a seam's body) is a `cc_library` that names the runtimes it includes,
  as a CMake target links them.
- **The consumer smoke builds the mixed unit.** The package `tests/bazel_consumer/seam` builds and runs
  `//seam:both_forge_runtimes_probe`, the C++ unit of the ctest `c11_headers_beside_the_cpp_forge_runtime` from its one
  source (`backends/c/tests/unit`), with the options CMake compiles it with, against `@sce//:sce_core` and
  `@sce//:sce_seam_runtime_c`. The two targets the smoke held to their refusals are gone with the refusals.
  `sce-build`'s `a_c_runtime_is_a_cc_target_of_the_bazel_channel` holds the aliases and the absence of the retired
  names, and `the_bazel_probe_of_both_forge_runtimes_is_the_cmake_unit` holds the probe to the CMake target: its one
  source, the C++ standard and the options CMake states, and the runtimes CMake links, by the names of their aliases.

A consumer's C written by hand against the runtime includes the new names, and a Bazel consumer of
`sce_c11_library` writes a `cc_library` (docs/SCE_CODEC_CONSUMER_MIGRATION.md, "The C forge runtime's headers are
`sce/c/forge/*.h`").

## Amendment, 2026-12-09: a copy holds the bytes it has

A Rust machine that imports a stream link whose row decodes user data of at most 262140 bytes overflowed a stack
of 2 MiB in a debug build, at the first row of the header alone. D2 says "a link without an rx-pool copies each
event's value into the inbox entry, whose size is then the largest payload", and the Rust lane wrote that copy as
the record's own text and byte string at the bound, in place (`SceBytes<262140, Inline>` where the machine keeps
its collections in place). The record is a variant of the machine's payload, so the payload of every event was
the size of that bound: the drive's maker of a row with no byte string (the `_` arm of `receive_<alias>`), an
inbox entry, and each step of the engine, which holds an event with its payload by value, each held a copy of it on
the stack, more than one in a debug build. A host on threads with small stacks cannot run such a machine at all.

- **The copy holds the bytes it has, on the heap.** Where a Rust machine's post copies a row's value, the record
  holds each text and byte string, present or optional, as the portable type of its bound held on the heap:
  `SceString<N, ::sce_rust_runtime::portable::Heap>` and `SceBytes<N, ::sce_rust_runtime::portable::Heap>`. The
  bound stays on the type and holds the copy as before; what the record holds is the bytes the value has. So a
  record is a few words whatever its row's bound, and so is the machine's payload. `link_coupling::rust_row_held`
  names the types, and the typed channel declares the record by it.
- **Where it applies.** A row whose record has a borrowed form (`lent_row`, the amendment "the receive coupling, in
  Rust"), whose post holds no slot of its frame: a link pumped into a room its caller holds, one pumped over an
  `owner`'s pool, which no inbox takes a value of (the amendment "in Rust a view of the frame holds its slot",
  "Which link holds"), and any link of a machine that reads text (below).
- **Why not a view of the slot.** A view needs a slot that outlives the pump's call. A link with no rx-pool reads
  each frame into the room its caller hands `pump`, which the next frame writes over, and an `owner`'s pool lends
  its slots to the holder of the drive alone. The record a post queues outlives the call, so it holds a copy, and
  the copy is what this amendment sizes. A link over a `shared` pool keeps its views and copies nothing.
- **What is not changed.** Under the drive the machine is lent the borrowed form made of the room or the slot, as
  before, and nothing is allocated: a row with a text or a byte string is lent, and the maker of a row with none
  makes a record that holds no buffer. Every reader reads the record through its borrowed form, as a slice, so no
  reader reads the storage, and an `<assign>` copies the slice into the machine's own variable, in the storage the
  machine keeps its own collections in. The heap is the `std` profile's, which every Rust machine that imports a
  link has: a `no_std` Rust machine keeps no link table and is refused such an import (D1).
- **The other lanes.** The C11 lane decodes a row by the codec's borrowing decode and lends the machine the record
  by pointer; its entry holds a view of the slot, or the text it writes, never a payload of the bound by value. The
  C++, Go, Kotlin, Swift and Python lanes write no coupling of a link.
- **Alternatives rejected.** A boxed record: the box is made of a value built first on the stack, at the bound,
  and allocates the bound whatever the frame held. Requiring an rx-pool of every link whose row carries a byte
  string: a deployment's choice of where frames land is not the machine's, and an `owner`'s pool still leaves the
  post nothing to view. Refusing the post of such a row: the post is how a host on another thread hands the machine
  its events (D2).
- **What holds it.** `a_rust_post_that_copies_a_row_holds_its_text_and_byte_string_on_the_heap` and the unit
  tests of `link_coupling` hold the types. `link_events_copied` is `link_events_carried` with no rx-pool, and
  `link_events_copier` imports it; `a_machine_receives_a_row_far_larger_than_its_stack` runs that machine on a
  thread whose stack is 128 KiB, half the bound, under the drive and off it, with user data of the whole bound and
  rows of the header alone, and holds the machine's payload to a few words.
- **A machine that reads text.** A machine whose own readers read the text of every event (a script engine, an
  autoforwarded child: `reads_event_wire`) views no frame, so its post copies, and its door lifts a row's record out
  of the text of the event. It holds the record as a post that copies does, and its lift reads each text and byte
  string, present or optional, out of that text onto the heap, by the runtime's reader of the bound in the heap's
  storage (`link_coupling::rust_heap_reads`). Neither the post nor the lift makes a value of the bound on the stack,
  and its payload is a few words too.
  `a_rust_machine_that_reads_text_lifts_a_row_s_text_and_byte_string_onto_the_heap` and the unit tests of
  `link_coupling` hold it, and `a_machine_that_reads_the_wire_receives_a_row_far_larger_than_its_stack`
  (`backends/rust/forge-conformance`) runs `link_events_forwarder`, which starts a child with autoforward, on the
  stack of 128 KiB: a row of the whole bound under the drive, posted and handed as text alone, and its payload held
  to a few words.
- **An assignment of the row's bytes.** An `<assign>` of a text or a byte string into a variable built the value at
  the variable's bound and moved it, a temporary of that bound on the stack, for every statement and not for a
  link's rows alone. docs/adr/0175, D10 (2026-12-09), writes it where the variable stands; `link_events_copier`
  keeps the user data of the whole bound in a variable of that bound, on the same stack of 128 KiB.

## Amendment, 2026-12-09: a build runs the generator of its own checkout

A consumer's crate built through `sce-codegen-build` against this repository's crates by path generated with the
program `SCE_CODEGEN` named, and that program had been built from an older revision of the checkout than the crates
beside it. The crates were the new revision's and the code compiled against them was the old generator's: a change
the generator had made between the two did not appear, and nothing said why. The program says what it was built from
(the digest of its sources, which `--version` prints and `verify-generator --root <checkout>` recomputes from a
tree); no entry that takes a program from outside asked it. Each decision is recorded here, and D6 and the amendment
of 2026-12-06 on the build entry are read with them.

- **A program is held to the checkout the entry was built from, and refused when it is not that checkout's.** The
  code a generator writes is written for the crates and runtimes of the checkout it was built from, so the question
  is whether the program is the generator of the checkout whose crates the generated code is compiled with. Where
  the entry itself was built from a checkout of the generator's sources, that checkout answers it. A program that
  answers that it was built from other sources is refused, and so is one that cannot answer (built where its sources
  could not be read, or older than the question): failing closed, since a run that cannot be shown to be the
  checkout's generator is the defect this guards against. The refusal names the program, the digest it states, the
  checkout, the digest of the checkout's sources as the program recomputed it, and the command that builds the
  checkout's generator. No switch lets a build run the program anyway: a build that wants another generator builds
  from that generator's checkout.
- **The program answers the question; the entry holds no second digest.** `sce-codegen verify-generator --root
  <checkout>` recomputes the digest with the function the program's own build stamped it with
  (`sce_build::generator_witness::digest_hex`), so both halves of the comparison are one function's.
  `sce-codegen-build` depends on nothing, and a digest of its own would be a second copy of the witness set and of
  SHA-256 that could drift from the program's and refuse correct builds. A program of interface 1 has the command,
  which is now part of what that interface covers.
- **`sce-codegen-build` finds its checkout from the name the compiler gave its file, never from a path it fixes at
  compile time.** `Generator::at`, and through it `Generator::locate` and `Generation::build`, holds the program
  to `source_checkout()`: the directory above the crate's own when it holds the workspace's lock file and the
  generator's package (`sce-build/Cargo.toml`, one of `generator_witness::SOURCE_MARKERS`). Cargo names a
  workspace member's files relative to the workspace's root and a dependency from outside the workspace by its
  absolute path, so `file!()` is the crate's own file in both: an absolute name is taken where it names, a relative
  one under the first directory above the package Cargo runs the process for (`CARGO_MANIFEST_DIR`) or above the
  working directory that holds it. A path taken at compile time (`env!("CARGO_MANIFEST_DIR")`) is the build
  machine's, and the crate is linked into `sce-codegen`, whose bytes must not depend on where it was built
  (`sce_build::source_tree` says why). The checkout the program was held to is `Generator::checkout`.
- **A crate built from no checkout judges a program by its interface alone.** A copy of `sce-codegen-build` unpacked
  from a registry or by `cargo vendor` sits beside no lock file, and the code it generates is compiled against crates
  of the same kind, which no checkout holds either: there is nothing to compare the program to, and a refusal there
  would say "stale" of a comparison that never happened. An installed SCE's CMake module decides the same
  (`cmake/SCEFindCodegen.cmake`). A git dependency is a checkout, and its program is held to that revision.
- **CMake holds a generator its includer named as it holds one it found.** `cmake/SCEFindCodegen.cmake` has asked
  `verify-generator` at configure time and at build time since 2026-08, and `sce_add_forge`, `sce_add_algorithm` and
  every function of `cmake/SCECodegen.cmake` reach it. `cmake/SCECodegenPlan.cmake`, the module every generation is
  declared through, included it only when no includer had named a generator, so a harness configured with
  `-DSCE_CODEGEN=` generated with whatever it named. The module now includes it always; the locator asks once for
  each program a configure names, however often it is included.
- **This repository's own build scripts are their own generator.** `sce_build::action::build_script` runs the build
  script's own executable, which links the generator of the checkout it is built from, and takes no program from
  outside.

- **A build script runs again when a source of the generator changes, and judges again.** Cargo runs a consumer's
  build script again when a file it named changes. The program and what each run read were named; the generator's
  sources were not, so a checkout that moved while the program and the documents stayed kept code an earlier run
  wrote, judged against the checkout as it then was. The set is the generator's to state, so the program states it:
  `verify-generator --list-sources` prints, after a yes, each file of the witness set the digest was just taken over
  (`generator_witness::witness_paths`), one path a line, and nothing after a no. `sce-codegen-build` asks with the
  flag, keeps the list (`Generator::sources`) and names the program and each listed file to Cargo
  (`Generator::watched`). Files rather than the witness trees, since Cargo watches a directory by its own time alone.
  The list is the set the comparison read, so what is watched and what is compared cannot come apart. What a build
  tells Cargo is also what it says it told: `Generation::build_with` prints its `cargo:` lines and returns them
  (`Built::instructions`), the program's and the sources' first, so a test holds the watch to the witness set where
  a printed line alone could not be read back.
- **Bazel holds the program a plan is asked of to the checkout `@sce` was made from, and the consumer names nothing.**
  `sce_local_repository` records the real path of the checkout it links in a file of its repository
  (`sce_checkout.txt`). `sce_codegen_plan` finds `@sce` by an attribute whose default is its root build file
  (`@sce//:BUILD.bazel`), so no consumer's `MODULE.bazel` changes, and one whose SCE repository has another name
  names that file. The record is read when it is there; without it the repository's own tree is taken. Where that
  tree holds the generator's sources (the workspace's lock and `sce-build/Cargo.toml`, the markers
  `sce-codegen-build` reads), the rule asks `verify-generator --root <checkout> --list-sources` before any plan, fails
  on any answer but yes with the program's own answer, and watches each listed source, so the plan is asked again
  when one changes. A tree without them judges the program by what it answers alone, as an installed CMake module
  and a registry copy of `sce-codegen-build` do: an `@sce` made another way, a packaged tree under
  `local_path_override` or `archive_override` or a module from a registry, holds no record and none of those
  sources. The attribute names the root build file rather than the record because Starlark cannot recover from a
  label that names no file, and every shape of `@sce` has the build file its targets are declared in: the rule names
  no file that can be absent, and asks of the one that can as a path. Rejected: a required attribute naming the
  checkout, which every consumer would have to set, for a fact `@sce` already holds; a default label on the record
  itself, which fails where `@sce` was made without one; and a record every packaging writes empty, which would
  make each way of making `@sce` carry a file for this rule's sake.
- **The Gradle and Python locators ask the same question of the program they hand on.** The root Gradle build
  registers `verifySceCodegen`, which runs `verify-generator --root <checkout>` on the binary the modules run, after
  `:buildSceCodegen`, whether that task built it or a CI job downloaded it, and fails the build on any answer but
  yes. It is a task type of its own (`VerifySceCodegen`), untracked, whose binary is an `@InputFile`
  `RegularFileProperty` and whose skip, where no binary is there, is its own predicate over that property: the form
  the configuration cache stores, where a value of the script captured in a closure is not. Every generating task
  depends on it rather than on the build alone. `_sce_codegen.require` asks the same of the binary it found or built
  before it hands it back (`verify`). Neither holds a copy of the comparison, and a
  locator of a checkout with no binary at all keeps its old answer: a Gradle module degrades to the committed trees or
  reports the binary missing, and the Python harness raises.

What remains: nothing of the question this amendment asks. Every entry that takes a generator from outside (the
shell locator, CMake, `sce-codegen-build`, Bazel, Gradle and the Python harness) asks the program
`verify-generator` of the checkout it builds from and refuses any answer but yes; where no checkout exists, each
judges the program by its interface alone.

## Amendment, 2026-12-09: the stack one event takes, measured

A deployment sizes the stack its machine runs on, and the deepest a machine goes is what it takes to process one
event. A deployment of the shape of `stream_peer_server` (a server over a TCP stream whose bulk row carries a body of
up to 262140 bytes) asked for that depth as a number of each machine, and for a test that holds it to a bound. What
that decides:

- **What is measured.** One event is processed by one of two calls of the host's: the pump's call that hands a frame's
  row on under the drive (`receive_<link>`, `_receive_<link>`), the event processed within it, and the step that
  takes an event posted before it (`post_<link>`, `_post_<link>`). Each is measured for each row of the link the
  machine imports, with a frame that fills the row's largest value to its bound, and the machine's number is the
  deepest of them. The machine, its engine and its inbox are built before the call and live where the host keeps
  them, so what a measure holds is the frames of the call.
- **How: by painting, in both lanes.** The stack below the call is written with a known word, the call runs, and the
  deepest word that is no longer that word is its high-water mark, in bytes from where the call was made. In Rust,
  `sce_rust_runtime::stack_meter` (`std`, on Linux and macOS) runs a body on a thread of its own whose stack holds
  the depth painted, and measures each call there, painting again before each. In C11 the test runs each call alone
  on a thread whose stack is a room of the program's (`pthread_attr_setstack`), painted whole before the thread
  starts, and subtracts what a thread that calls nothing writes of the room: its own start, its thread-local storage
  and its descriptor. Painting measures what ran, through every call the machine makes through a pointer (a host's
  duty, a pump's `inject`), and needs nothing of the compiler.
- **What a number means.** It is of the build it was taken in: the compiler, its profile and its target decide the
  frames, so a number bounds a deployment built the same way, and a deployment of another target measures its own
  build with the same test. A frame that reserves more than it writes is seen only as far as it writes; a frame
  larger than a page probes each page of it, so what is missed is less than a page. A call that writes the deepest
  word painted is said to be past the paint, and fails the test whatever its number, since it may have gone deeper.
- **Rejected as the test: the sum of each function's frame along the call graph.** `-fstack-usage` gives each C
  function's frame, and the deepest path of the call graph summed bounds the stack with nothing run. The generated
  machine calls its host's duties and a pump's `inject` through pointers, which a call graph of the generated code
  does not follow, and Rust has no stable form of the same (`-Z emit-stack-sizes` is nightly). The sum stays what a
  target's own build may add beside the test, on a build of its toolchain; it is not the number the test holds.
- **The bound is a row of one table, checked in.** `tests/forge/conformance/stack_bounds.json` holds one row of
  each machine in each lane: the lane (`rust`, `c11`), the machine, the bound in bytes and a status. A measured row
  says too the measure in bytes, the day it was taken and its margin in percent, and its bound is the measure with
  the margin, rounded up to a KiB; an unmeasured row says none of the three and holds a bound of 128 KiB, the stack
  a machine over a row of 262140 bytes is run on elsewhere in the Rust lane, until its machine is measured. Both
  lanes read their rows of it when the test runs (the C11 test is handed its path), and nothing of the environment
  moves a bound: a verdict whose criterion a run's environment could change would be no verdict. A machine the
  table has no row of fails its test. A Rust test holds the table to its shape: each lane and machine once and
  in order, a measured row's bound its measure with its margin, and no text holding a quote, a brace or a bracket,
  which the C11 lane's reading of the table, written for its shape alone, does not read past. The bound is a
  ceiling the machine is held under; a change that takes a machine past it is read before its row is measured
  again.
- **A record writes the rows a run printed.** Each machine's test, in each lane, prints the row its deepest
  measure makes on a line of its own after the mark `stack-bound row: `, whatever its verdict, once every other
  check of the run passed: a run that failed for its bound alone still says what to record, and a run whose
  calls did not do what a host calls them for says nothing. The record is the test
  `the_rows_the_runs_printed_are_recorded_in_the_table`, built with the feature `record-stack-bounds` of
  `sce-forge-conformance`: it reads the output of each lane's run from the files `SCE_STACK_BOUNDS_LOGS` names
  (the prefix `ctest -V` writes before a line is read past), writes the deepest row of each lane and machine over
  the table's, adds a machine the table has none of in its order, keeps every row no run printed, and writes the
  table in the one layout it is checked in in, so that a record changes the lines of the rows it measured alone
  (`the_table_is_checked_in_as_a_record_writes_it`). A row that is measured already is lowered freely and raised
  only where `SCE_STACK_BOUNDS_RAISE` names it (`<lane>/<machine>`): a raise is the change read before its row
  is measured again. Where anything keeps the table from being written, a printed row that contradicts itself or a
  raise no one named, the record fails and leaves the table as it was. The rows are measured on the reference
  build and recorded in a commit of their own, as the formal models' counts are by `formal models --record`.
- **The machines.** `link_events_carrier`, whose posted events view their frame in the slot of a receive pool;
  `link_events_copier`, the same machine over `link_events_copied`, the same link receiving into no pool, whose
  posted events copy the user data of up to 262140 bytes and which keeps it in a variable of that bound; and
  `stream_peer_server` with `stream_peer_link`, its header and its two codecs, which receive into no pool, so that
  a posted event carries its record. The `stream_peer_*` documents are the deployment's shape that
  `an_instance_its_host_opens_is_claimed_by_the_machine` reads too. The tests are
  `one_event_stays_within_its_stack_bound.rs` of `sce-forge-conformance` and
  `test_one_event_stays_within_its_stack_bound.c` (`c11_integration_one_event_stays_within_its_stack_bound`);
  each machine is one Rust test and one part of the C11 run.
- **What the two copying machines hold.** Where a Rust post copies a row's value, its record holds each text and byte
  string on the heap at the length it has (the amendment "a copy holds the bytes it has"), and an `<assign>` of the
  user data writes it where the machine's variable stands (docs/adr/0175, D10). So no step and no pump's call of
  `stream_peer_server` or `link_events_copier` holds a copy of 262140 bytes on the stack, and each Rust test is red
  the day a record holds a row's bytes in place again or an assignment builds a byte string of the bound beside its
  variable. In C11 a post copies the row into the inbox entry, which the machine holds, and the measure says what
  its step and its assignment take of the stack.
- **What remains**: the table's rows measured on the reference build and recorded; a bare-metal target's own measure
  of its build, by the same painting on a task's stack.

## Amendment, 2026-12-14: an event carries a handle, the machine closes what it holds, a row names its listener

A consumer's server holds a stream link of two listeners and four instances, keeps each instance alive by a timer of
its own, and drops an instance whose keepalive fails. Three things were missing for it, and are decided here: an event
the machine sends itself cannot carry the handle of the instance its timer is for; the machine cannot ask its host to
close an instance (D3 designed `<sce:link-close>` and nothing built it); and a row of an instance does not say the
listener the instance came in on, which only its open did. Each is built on the two lanes that generate a link, Rust
and C11, and every other lane refuses the import of the link by name, as before.

- **A field of an event schema is typed `link:<alias>`.** The schema imports the link (`<sce:import kind="link"
  as="alias">`), and the field holds a handle of it. The field's value is the record
  `sce:std/collection/slot_index.scxml`, which the schema imports whether its text does or not
  (`link_handle::derive_schema_slot_import`), under `slot_index` or the first `slot_index_<n>` its imports leave
  free. A statechart that imports the schema holds the field to the link of its own imports whose document is the
  one the schema imports, under whatever alias it gives it (`link_handle::bind_schema_links`); one that imports the
  schema and not that link is refused, since no table of its machine is the one the handle names. A handle is a
  whole field's type, never inside an optional, a list, a map or a record, and a handle field says nothing a handle
  has no use for (`sce:quantity`, `sce:scale`, `sce:offset`, `sce:retain`, `sce:initial`, `sce:max-size`,
  `sce:limit`, `sce:default-covers`): each is `validation/attribute-rule-violated` on the field.
- **A handle is read from a handle place, by one rule.** A place is a variable of type `link:<alias>`, or
  `_event.data.<f>` of a transition every event of which carries a handle of one link in `f`: `link` of each event
  of the link's table (its open, a dial's completion, a row, a refusal, a backpressure signal), or a field a schema
  types `link:<alias>`. An `<assign>` to a handle variable, `<send type="sce:link" targetexpr>`,
  `<sce:link-close link>` and a `<param>` that gives a schema's handle field each name a place
  (`link_handle::Handles::named`), so no statement makes a handle of numbers and none reads one through an
  expression; a carried handle is stored only in a handle variable of its own link. Each refusal is
  `scxml/static-datamodel-rule` where the statement is written.
- **What a handle is, in each lane.** A handle is D4's generational index: `slot`, a `uint32`, and `generation`, a
  `uint64` (ADR 0154, D1). Every lane holds it as the record `slot_index`, in a variable and in a field alike: the
  Rust machine as the record's generated struct, read field by field into `SlotIndex` where the table is asked, and
  the C11 machine as the record's struct, read into `sce_slot_index_t` the same way. A handle variable starts as
  the index that names no entry (`HOST_HANDLE_NO_ENTRY`), whose generation is the retired one, which no table
  mints. Where the data of an event is written as text (the records of a link's events, read by a machine whose own
  readers read text), the handle is `{"slot": <n>, "generation": "<digits>"}`: the generation is the text of its
  digits, since a JSON number is not read whole past 2^53 by every reader.
- **Equality.** Two handles are equal when their slots and their generations are. A record is no operand of `===`
  under `sce-static` (no backend compares two alike), so a document compares the two fields
  (`a.slot === b.slot && a.generation === b.generation`), each an integer of its own width. An instance closed and
  its entry opened again is a handle of another generation: equal slots, unequal handles, and the older is stale.
- **A handle in a delayed send.** An event whose schema holds a handle is sent to the machine itself: no `target`
  but `#_internal`, no `targetexpr`, its fields given by `<param>` and none by `<content>` or `namelist`, each
  handle field from a handle place of its link. The handle names an entry of this machine's table and nothing in
  another session, which is why another target is refused. A delay changes nothing of what the handle is: the
  instance may close before the event comes due, and every statement that uses the handle then asks the table,
  which answers stale (a send raises `error.communication` with `staleLink` and ends its block; a close asks
  nothing). A saved state keeps a pending send with its handle as data; the restore closes every instance open at the
  save and advances its entry's generation (D1, amended 2026-11-28), so the handle it carries is stale when it
  comes due, as every saved handle is.
- **The machine closes an instance, or every instance of a link.** D3's statement, in the form built:

  ```xml
  <sce:link-close link="peer" armed="discard"/>   <!-- one instance, a handle place -->
  <sce:link-close every="kept"/>                   <!-- each instance of the link imported as kept -->
  ```

  - `link` names a handle place, and `every` the alias of a link the document imports; exactly one is written.
    `armed` says `discard` where it is written. The attribute is `link`, as D3 wrote it, and not `targetexpr`:
    `targetexpr` is a send's expression of where an event goes, and a close sends nothing; the value is a place
    either way, held by the one rule above. Each refusal, the statement under any other data model among them, is
    `scxml/static-datamodel-rule` (`forge::link_close::resolve`, run where the document's imports resolve).
  - An instance is asked only while the machine may use it: the table holds it, the event that carried its handle
    was taken (the one being taken counts, and is claimed by the ask), and it was asked nothing before. That is
    `Usable` of `LinkChannel.tla`, and the ask is its `MachineClose(i, how)`, `how` `asked` or `discarded`. An ask
    of any other instance (a stale handle, one asked before, one whose handle event still waits in the queue)
    changes nothing and raises nothing. `every` asks each usable instance in the order of its entry's slot.
  - An asked instance is marked in the table, and from the ask on a send over it fails the table's check as one
    over a closed instance (`staleLink`), so nothing more is armed on an instance the machine let go. The host is
    told through the dialer it registers for the link: Rust `DialerEvent::Ask(LinkCloseAsk { handle, reason })`,
    C11 `SCE_LINK_DIALER_ASK` with `handle` and `reason`. The C11 machine declares
    `<machine>_register_link_dialer_<alias>` where the document dials a link or closes one, since a server that
    accepts and never dials still registers the dialer its closes are told to. The host completes the ask by its
    close (`close_link`, `<machine>_close_link_<alias>`): the link's `closed` carries the machine's reason,
    `asked` or `discarded`, whatever cause the host's call names, and the entry forgets the ask.
  - A close of a usable instance whose link has no dialer registered asks nothing and raises `error.execution`
    (`ProcessorUnregistered`), which ends its block: no one would be told, and the ask would never complete. An
    ask is the engine's alone: a saved state holds none, and the restore closes every instance one could name.
  - `every` closes instances, never a listener. A listener is the host's endpoint, bound by the deployment
    (amendment of 2026-12-08), and the machine holds no value of it to close; a server that stops accepting says so
    to its host by a duty of its own.
  - In the run trace the ask is the link table's step `machine-close`, with its table, its handle and its
    `reason`, which the judge of a link table's run reads as `MachineClose`; the Rust lane writes it through the
    observer (`LinkOp::MachineClose`). The C11 lane writes no link step, as before.
  - The page writes the close of one instance that keeps what it armed as one line, `link-close <place>`, and any
    other form as `link-close:` with a line for each attribute it writes; the Korean page writes the same word as
    its own. Both read back as the statement.
- **Where the failed keepalive is, the handle is a variable's.** `error.communication` is an internal event, taken
  in the macrostep of the statement that raised it, before any later external event, so a handle stored before the
  send (`<assign location="peer" expr="_event.data.link"/>`) names the instance the send failed on when the error is
  taken, and `<sce:link-close link="peer" armed="discard"/>` closes it. Rejected: a handle on the error's
  `_event.data`. Every failed send of every kind raises the one platform error with the one record (the reason and
  `_event.sendid`); a handle on it would give one event two records by where it was raised, and the variable says
  the same with nothing added.
- **Each event of a listened link names its listener.** The record of each row, refusal and backpressure signal of
  a link that names its listeners holds `listener` after `link`, a value of the link's own enum, as the open's
  record does (`link_rows::RowListener`); where the machine also dials the link the field is optional, since a
  dialed instance came in on none. The value is the one the table keeps for the instance, so no host hands it twice:
  the Rust engine reads it of its table's book, which names the listener the entry was last opened for; the C11
  machine reads it of its table under the drive (`<alias>_listeners[slot]`, the listener's position counted from
  one, 0 for none) and, for a post, of the listening word of the instance's entry (`sce/link_latch.h`), published
  before the host is handed the handle. A post of an instance whose entry was opened for another since answers
  `SCE_LINK_POST_STALE` and posts nothing. In the model the listener is `via`, given at the step that enters the
  instance and changed by none after it; a row carries what `via` holds.
- **Totality (ADR 0065).** A schema with a handle field is total as it was: the field is the record `slot_index`,
  two integers each of its full range, so its encode refuses nothing and the schema's `sce:encode-may-fail` is
  judged as before. Reading a handle field cannot fail either, a handle place being a whole field.
- **The bounds (ADR 0169).** A close queues no event: the internal queue's bound counts it as a statement that may
  end its block with `error.execution` (`internal_queue_bound`), which is the state bound of D2.4 of that record. A
  macrostep's cost counts a close as a host action over nothing, and a close of `every` as one over each entry of
  the link's table, its declared capacity (`macrostep_cost`). The table grows by one mark an entry: Rust an
  `Option<CloseAsk>` per entry beside the entry, C11 an `sce_link_close_ask_t <alias>_asked[capacity]` in the machine's
  struct, declared only where the document closes the link.
- **The formal model.** `LinkChannel.tla` had `MachineClose`, `Usable` and `AskedEnds` (a close the machine
  asked ends the instance, under `LiveSpec`'s fairness of the host) since the amendment of 2026-11-28; no model
  changes. A document's own model (level 4, ADR 0115 D7) holds no statement of a link, a send or a close, and refuses
  the document by the statement's name, as it refused a send; the product of a deployment, which instantiates
  `LinkChannel` for a link a member imports (ADR 0214, amendment of 2026-12-09), refuses it the same way through
  the member's model.
- **The fixtures.** `tests/forge/conformance/link_events/link_events_keepalive.scxml`, over `link_events_kept.scxml`
  (two listeners, four instances) and the schema of its timer `link_events_keepalive_due.scxml`: each open arms a
  timer of its instance that carries the handle, each timer sends a keepalive over its instance and arms itself
  again, a failed send closes its instance at once, a request of message id 3 closes every instance, every request
  is counted by its listener, and every close by the reason its `closed` carries. The Rust lane runs it in
  `forge_link_keepalive.rs` and the C11 lane in `test_a_machine_keeps_each_instance_of_its_link_alive.c`;
  `a_machine_asks_its_host_to_close_an_instance_of_its_link.rs`, `an_event_carries_the_handle_of_a_link.rs` and
  `each_event_of_a_listened_link_carries_its_listener.rs` hold the grammar, the refusals and what each lane writes.
- **What remains**: a recorded run of a machine that closes, judged by the model at level 5 (`docs/formal/traces`);
  and a close the C11 lane tells its trace port, when that lane writes the steps of a link table.

## Amendment, 2026-12-15: D7, a slot is lent on, to the host and through it to another machine

A consumer's receiver takes a row whose payload is a byte string of up to 262140 bytes, reads only the frame's
header, and hands the payload to its host by a duty; the host hands it to a second machine, which imports no link,
as the data of an event of its own; that machine decides whether to take it and hands it to a duty of its own. Today
each hand-off is a value. The receiver's duty is lent the bytes for its call (`&[u8]`, a view), so a host that
hands them on copies them, and the second machine's event holds a `bytes[262140]` member, which every queue entry
and every move of the event carries: its replay overflowed an 8 MiB stack in a debug build, as the row's event did
before the amendment "the stack one event takes, measured". What was asked: a field of an event schema that holds a
slot a pool lent, of which the engine stores only the handle; that field lent on as an argument; a slot no one
reuses until its last holder releases it, the machine at the end of the event's step, the host at the end of its
handling, a discarded event where it is discarded; a host path from the first machine's duty to the second
machine's event that copies nothing and refuses a stale generation; and a model in which an unreleased slot is
never reused and a released slot is never read. This amendment adds a decision.

### D7. A slot a machine is lent is lent on: to its host by an argument, and by its host to another machine's event, under the pool's count of holds

- **Reference counting, by the pool's book.** D4 lends a receive slot under a count of holds, and the slot returns at
  the release that leaves none; every event of a frame already holds it so, and D4 names the outputs a host
  releases as holders too. A slot lent on is held by the same count: the host takes a hold of its own for as long
  as it keeps the slot, the second machine's event takes one where it is queued, and each releases its own.
  Rejected: static single ownership, a slot moved from holder to holder with the generator proving that each
  handle is used once. A frame's slot is shared by every event the frame raises (D4), so one owner is already
  not the shape of the data; `_event.data` is read by every statement of the transitions an event selects and of
  their handlers, and SCXML has no move, so a proof of one use would be a linear type discipline over executable
  content, `<if>` and `<foreach>` among it, which refuses ordinary documents; and the host's side is the host's
  code, which no generator sees, so a C host that copies the struct would hold a second owner nothing counts. A
  count costs one atomic step at a hold and one at a release, which the book makes already.
- **The field.** A field of an event schema is declared lent with `sce:lent="true"` on its `<data>`:
  `<data id="body" sce:type="bytes[262140]" sce:lent="true"/>`. Only a byte string with a bound is lent: the bound is
  the most bytes a lent value of the field may hold, and a host's value longer than it is refused where the host
  hands it to the machine. A lent field is never optional, in a list, a map or a record, and says nothing a held slot
  has no use for (`sce:retain`, `sce:initial`, `sce:quantity`, `sce:scale`, `sce:offset`, `sce:max-size`,
  `sce:limit`, `sce:default-covers`, a `sce:since` revision); each refusal is
  `validation/attribute-rule-violated` on the field. A text is not lent: a C11 machine reads a text as a buffer that
  ends in a NUL, which the slot holds none of.
- **What a lent field holds, in each lane.** A view of bytes that lie in a slot a pool lent, which holds the slot by a
  hold of its own: in Rust the `FrameBytes` of D4, as amended 2026-12-09 (`sce_rust_runtime::portable::FrameBytes`:
  the pool as `&'static dyn FramePool`, the slot's index, and where the bytes lie in it); in C11
  `sce_lent_bytes_t` (`sce/lent_bytes.h`): the pool's operations (`sce_slot_lender_t`: `hold`, `release` and
  `frame`, the operations `FramePool` names), the pool, the index, and where the bytes lie. Either is a few words,
  whatever the field's bound. A C11 pool over storage its caller holds answers the operations
  (`<pool>_over_lender`), as a Rust pool whose `<sce:sharing>` is `shared` implements `FramePool`. The bytes are
  read through the pool by the index each time (`sce_lent_bytes_data`), so a view whose slot was released and
  lent again at another generation reads nothing.
- **The machine reads a lent byte string only to lend it on.** A lent field is read by a `<sce:arg>` that lends it
  (below) and by nothing else: no guard, `<assign>`, `<log>`, `<send>`, `<foreach>` or argument for the call reads
  it, each refused by `scxml/static-datamodel-rule` where it is written. The machine routes the slot; a machine that
  reads the bytes declares the field `bytes[N]` and is handed them. So a lent field needs no reader in any lane:
  its member in the borrowed form every reader reads (docs/adr/0124) is the view that holds, in Rust
  `&'e FrameBytes` and in C11 the `sce_lent_bytes_t` itself.
- **An argument lends on.** `<sce:arg name="body" expr="_event.data.body" lent="true"/>` of an `<sce:action>` hands
  the host the view that holds, in place of the bytes for the call. `expr` is a whole `_event.data.<f>` of an event
  every event of the transition carries `f` in, as a lent field, or as a byte string of the record of a link's row
  that holds its frame's slot (D4, the amendments of 2026-12-08 and 2026-12-09: the link is pumped over its rx-pool,
  shared in Rust, and the row's record views its byte string), which is then read by nothing but the arguments
  that lend it, as a lent field is. Any other `lent="true"`, and a lent field read by an argument without it, is
  refused by `scxml/static-datamodel-rule`. The parameter is `&FrameBytes` in Rust and `const sce_lent_bytes_t *`
  in C11, lent for the call as a view is: a host that keeps the slot past the call takes a hold of its own, by a
  clone in Rust and `sce_lent_bytes_hold` in C11, and ends it by the drop and `sce_lent_bytes_release`. The
  signature of an operation says the argument is lent (`lent bytes`), so a call that lends it and a call that does
  not are two signatures, refused as any two are. A run trace says a lent argument as the bytes it views, read
  under the machine's hold, and a recording host keeps a copy, never a hold.
- **A row lent on under the drive.** Under the drive the delivery's hold covers the call and the record holds no
  slot. The drive entry of a link one of whose rows an argument lends on is handed the frame's index as the post is
  (`receive_<link>(link, frames, frame, received, header)` in Rust, `<machine>_receive_<link>(sm, instance, frame,
  received, header)` in C11), and the view the argument lends is made of that slot for the call, so the host may
  take a hold of it. It answers whether it processed the event, and processes nothing where the index names no
  slot the pool holds lent or the byte string does not lie in that slot, as the post answers `Unfit`. A link none
  of whose rows is lent on keeps the drive entry it had.
- **The host hands it to another machine.** The second machine's event is made by its host alone: in Rust its
  payload, whose lent member is a `FrameBytes` (the host's clone of the view its duty was lent), is raised
  (`raise_<event>`) or posted (`InboxInput::external_typed`) as any typed payload is, so no byte moves; in C11 the
  host hands the payload, whose lent member is the `sce_lent_bytes_t` its duty was lent, to
  `<machine>_raise_<event>_typed`, which takes the event's own hold of each lent member before the event is queued.
  A stale generation is refused on both: in Rust no `FrameBytes` names a slot it does not hold, and the one way to
  make one of an index, `FrameHold::take`, refuses an index of another generation; in C11 the hold is the pool's
  `hold`, which refuses an index whose generation is not the slot's, and the raise then answers false with nothing
  queued and nothing held. A C11 machine with an inbox takes the hold where `_inbox_post` takes the input, and
  releases it where the inbox refuses it.
- **Where each hold ends.** The machine's hold of a lent field ends where D4 ends the hold of a frame's event: in Rust
  where the record is dropped, when the engine takes the next event or returns to its host; in C11 when the
  macrostep of the event is complete; and in both where an entry ends without one (an event discarded where it is
  taken, an event no transition selects, a queue or an inbox that refuses it or is emptied, the engine dropped or
  destroyed). A discarded event releases as a taken one does. The host's hold ends where it releases it. The slot
  is the pool's again at the release that leaves none, and only then is it lent again, at the next generation.
- **The pool bounds what is held, not the queues.** Every entry that holds a lent field is a hold of a slot, and the
  slot stays out of the pool while any hold is left; a pump that finds no free slot stops, and the bytes stay with
  the world (D4's backpressure). So the frames held between the wire and their last holder, in the first machine's
  queue, its host, the second machine's queue and its host, are at most the pool's count, whatever the queues
  hold. A queue keeps its own bound (C11: the external queue's capacity and `SCE_MAX_INBOX`; Rust: the inbox
  takes every post), and an entry of a lent field costs the handle's few words in it rather than the field's bound,
  so a queue is sized by how many events it holds and not by their bytes. A queue that refuses an event releases
  its hold at once, and a slot is never held by an event no queue keeps. Holds must end for the pump to go on: a
  host that keeps a hold while it waits for a later frame of the same pool can hold every slot and wait forever,
  so a deployment sizes the pool above the most holds its hosts keep at once.
- **Nothing writes a lent value, and no statement makes one.** A slot is lent to a holder in its own process, and a
  lent field has no form as text or bytes. So an event whose schema holds one is sent by no `<send>` or `<raise>`
  (refused, `scxml/static-datamodel-rule`), is lifted out of no delivery's text (the door refuses one that carries
  no record, as it refuses a row's: docs/adr/0086, section 8, item 8), and is imported by no machine whose own
  readers read the text of every event (a script engine, an autoforwarded child), nor by any data model but
  `sce-static`. A saved state leaves out an entry that holds one, as it leaves out a row's record: a restore lends
  no slot. A run trace says no data of such an event. ADR 0065's totality is not asked: no codec reads or writes
  the schema. Two views are equal when their bytes are, which no statement asks, since none reads them.
- **The lanes.** Rust and C11, the two lanes that couple a link, generate it; every other lane refuses a schema
  that declares a lent field, and an argument that lends, by name, as it refuses the import of a link. C11 refuses,
  by the field's name, a schema that holds a text beside a lent field: a C11 machine holds a text of an event's data
  as a pointer to its host's storage, which the typed raise of any other event copies into the event's JSON and the
  machine reads back where it takes the event, and an event that holds a lent field writes no JSON.
- **The bounds (ADR 0169).** A lent field queues no event and raises none; the argument that lends it is the host
  action it stands in, at that action's cost; a hold and a release are each one step of the book. The state an
  event takes in a queue is the handle's.
- **The model.** `docs/formal/LentSlot.tla` holds a pool of slots, each free or lent at a generation, a book that
  counts the holds of each, and holders, each holding no slot or the handle of one: the delivery a frame is lent
  to, the machines' events and the hosts. A free slot is lent to the delivery at its next generation; a holder takes
  a hold of a handle another holds or once held, which the book takes only where the slot is lent at the handle's
  generation; a holder reads the slot it holds and releases its hold; the slot is free again when its count is
  zero. `Reused` is the invariant that every holder's handle names a slot lent at its generation (an unreleased
  slot is never reused), `ReadHeld` that a holder reads only a slot it holds (a released slot is never read), and
  `BookCounts` that the book counts exactly the holders of each slot. Its two mutants fail them: a release that
  frees the slot while another hold is left, and a hold taken of a stale handle.
- **Alternatives rejected.** Copying in the host, which is what is done today and what is asked to end. A lent type
  spelled in `sce:type`, beside `link:<alias>`: a lent byte string is a byte string held another way, and the
  attribute says how a field is held as `sce:retain` does. Every argument of a byte string of a row that holds its
  slot lent on, unsaid: an operation's parameter would change with the deployment's pool, and a host that kept the
  bytes would keep the slot, which only the document that says `lent` accepts. A field the machine may read as
  bytes: the C11 machine reads every byte string as a view of its own type, so a second reader would be needed in
  each lane's lowering, for a machine that, by declaring the field lent, says it routes the slot.
- **Order.** Each step lands with its tests. (a) The grammar and its refusals: `sce:lent`, `lent` on `<sce:arg>`,
  the lanes that refuse. (b) Rust: the record that holds a lent view, the operation that is lent one, the drive
  handed the frame, and a receiver and a gate of the conformance documents held to the claim: no byte copied from
  the wire to the second machine's duty, each slot back with the pool when the last holder releases it, a
  discarded event releasing, and a stale index refused. (c) C11: `sce/lent_bytes.h`, `<pool>_over_lender`, and the
  same documents held to the same. (d) The model.
- **What remains**: a lent text; a text beside a lent field on C11; a machine that reads a lent byte string; a lent
  field in a list or a record; a slot lent across a process, which no pool spans.
