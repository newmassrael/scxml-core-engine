# ADR 0240 — A reply names the request it answers, by the invokeid the document kept, and answers only a request its peer sent

- Status: Accepted (2026-12-17), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked. Built in the Rust lane and the Rust host core; every other lane refuses D1 and D2 by
  name (D3), and the other host cores are owed D4.
- Date: 2026-12-17
- Amends: `SCE_MESH.md` §10.5 (a request has one reply, and a second is refused) and §10.7 (the two paragraphs on
  replies); `docs/SCE_ACCEPTED_SUBSET.md` §2.15 and §3.3; ADR 0214 S15 (it gains the line "Amended by: ADR 0240"):
  the members of `_event` a `sce-static` document reads beside its payload are two, the origin and the invokeid.
- Related: ADR 0107 (D4, the reply cache; D5, the checkpoint), ADR 0113 (D2, an instance's origin), ADR 0182 (a send
  between two pools of one store), ADR 0005 (decision 3, a computed target), ADR 0159 and 0168 (the compiled class).
- Requested by: a downstream consumer, 2026-12-17: a client asks a machine by `<invoke type="sce:mesh-rpc">`, the
  machine asks another one, and answers the client when that one's reply comes, in a later macrostep and possibly in
  a process that restored the session.

## Context

A reply is matched to its request by the wire `invoke_id`, the one field of `_event` that makes the return trip
(SCE_MESH.md §10.7). The engine wrote it: every `<send>` to a Mesh peer carried out the invokeid of the event being
processed. That is the request's only while the request is processed. The Rust host core already kept a request open
after the macrostep that took it, and across a checkpoint; what was missing was in the document and in the router.

1. The document could not read the id: `_event.invokeid` was refused under `sce-static`.
2. It could not name it: a reply made while another event was processed carried that event's id, or none.
3. The router did not ask whose the id was. A reply to one peer made while another peer's request was processed
   carried the other's id. It went out as an answer to a request its receiver never made, and it filled the §10.5 reply
   cache of the request it did not answer, so the peer that had asked was answered, on its retry, with a reply meant
   for someone else.

## Decision

### D1. `sce:answers` names the request

`<send sce:answers="<text expression>">` is the Correlation Identifier pattern (Hohpe and Woolf, *Enterprise
Integration Patterns*, 2003): the replier copies the request's identifier into the reply, and the identifier is data
the application may keep. The expression is a text computed from the machine's fields when the send runs.

It is taken only on a send whose event the target's peer table lists as a reply. A peer table lists as replies the
`service.response.*` events the machine sends that peer, which the document says by itself: the event is written and of
that pattern, and the target is a peer the document writes (`#peer`) or an instance of an open machine, reached by the
route `mesh://<machine>/{instance}`, whose table is the open machine's. On any other send it is
`scxml/static-datamodel-rule`, as it is under another data model; blank, it is `validation/empty-value`.

### D2. `_event.invokeid` is read under `sce-static`

It is a text compared and stored as any text is, as `_event.origin` is (ADR 0214, S15): the RFC 4122 text of a wire
id, 36 bytes, so a `string` of `sce:capacity="36"` holds any a request carries; the id of the invocation, for an
event an invocation raised; and empty, for an event that carries none.

### D3. A lane prints both, or refuses the document by name

The Rust machine reads the invokeid it holds of the event it processes, and hands the host the computed id in
`HostSendRequest::invoke_id` in place of it. An expression that fails is an argument that cannot be evaluated:
`error.execution`, and nothing is sent. Every other lane and the Interpreter's lowering refuse either by its name
(`generate/unsupported-feature`), since a lane that dropped the attribute would answer another request in silence.

### D4. A reply answers only a request its peer sent and that is still unanswered

The host core holds each request open to its answer under the link that sent it. A reply that carries an id is
performed only when that id is of a request the reply's own target sent and that no reply has answered. Any other is
`error.communication` with `SEND_FAILED` (§16.7 row 2), and nothing is written. The rule holds for the id the engine
carries out by itself and for one the document names, so it also ends the fault of Context, 3.

A request is held open on every binding. On one with a §10.5 window it is the window's entry; on one without, it is
kept by itself, at most as many for a sender as a window holds ids, the earliest going first. A checkpoint keeps both.
A reply sent with no request current still carries no id, and is delivered as the event it names.

A causal route (`delivery: causal`, ADR 0085) is a binding without a window, and the group is its link. Before this
decision a reply over one was offered to the group with whatever id the engine handed the router. It is now offered
only when the id is of a request the route delivered to this copy: the request is held where every other is, once the
causal layer delivers it, and is answered when the layer accepts the reply. A reply the layer refuses took no number
and reached no copy, so its request stays open. Each copy that was delivered the request holds it and may answer it
once; which of them does is the documents' to say, as it is for any change of a group. Since the checkpoint of a
causal copy can now hold a request of its group, its restore tells of nothing lost from it (§16.7 row 17), as before:
the route repairs what the copy lacks.

The requester's half over a causal route does not exist, and the build says so (decided 2026-12-18). `<invoke
type="sce:mesh-rpc">` on such a binding wrote its request past the causal layer in every core, with no tag, so each
copy refused it on arrival as `ENVELOPE_CORRUPT` and the invocation was never answered; and a reply the route delivers
is an event and completes no invocation. A group has no one responder, so this is no gap of the cores to close: the
document is refused when its machine is generated (`mesh/topology-request-over-one-way-binding`, ADR 0182, D5 as
amended), and it asks the group with a send whose answer is a later send. The responder's half above stays, since a
request that reaches a copy with its tag and its id is one the machine is told of.

### D5. The formal model refuses both by name

No event of the model carries a wire id, so a document that reads `_event.invokeid` or writes `sce:answers` is
`formal/no-translation` at that construct. The correlation is the host core's, held by its tests.

## Rejected

- **The engine remembers the request.** It would answer the last request taken, which is wrong as soon as two wait at
  once, and the choice among them is the document's.
- **A `<param>` or a field of the reply's data.** Every requester would then match replies by a convention of each
  application, and the host core could neither refuse a wrong answer nor answer a repeated request.
- **Answer by the target alone.** `_event.origin` names who asked and not what: one peer may have two requests open.
- **A second reply replaces the first.** A repeat of the request would get one answer or the other by when it came
  (§10.5 gives a request one reply).
- **Taking the attribute on any send and dropping it where it means nothing.** A document would say an answer is an
  answer, and nothing would hold it.

## Conformance

| What | Held by |
|---|---|
| D1, its refusals and each lane's | `sce-build/tests/a_reply_names_the_request_it_answers.rs` |
| D2 | `sce-build/tests/a_static_machine_reads_no_event_metadata.rs` |
| D1 to D4 in a generated machine, over a stop and a restore | `tests/server/tests/a_request_is_answered_later_by_the_id_it_came_with.rs` |
| D4 | `backends/rust/mesh/src/router.rs`, `inbound.rs` and `pool/tests/queuing.rs` |
| D4 over a causal route | `a_request_over_a_causal_route_is_answered_once_across_a_restore`, `router.rs` |
| D4, the refusal and its repairs | `every_backend_refuses_a_request_over_a_causal_route`, `mesh_error_format_json.rs` |
| D4, the send and its later answer | `a_question_to_a_causal_group_is_answered_by_a_members_later_send`, `router.rs` |
| D5 | the tests of `formal/static_terms.rs` and `formal/document_model.rs` |

## Owed

- D4 in the Kotlin, Swift and C++ host cores, which stamp the id the engine handed them and do not ask whose it is.
- D1 and D2 in the other lanes, each when its host core has D4.
