# ADR 0261 — The standard record list is composed into its parent's model as a copy, and a child that sends to a peer is open to what its exploration gives it

- Status: Proposed
- Date: 2027-01-02
- Scope: `sce-codegen formal properties` and `model` of a machine that invokes a document of the standard library
  or a child that sends to a peer (`sce-build/crates/formal/src/formal/`: `document_model.rs`,
  `properties/children.rs`, `properties.rs`), the exploration document (`<sce:outside>`), and
  `stdlib/shared/record_list.scxml`.
- Amends, as the steps below land: ADR 0214, S21 (what is composed) and S27 (what a scenario says); ADR 0115, D15
  (the exploration).
- Related: ADR 0042 (the list is a part an application invokes), ADR 0043 (a child that talks to peers is a machine
  of the deployment), ADR 0085 (the layer below the list), ADR 0098 (what an `<invoke>` hands), ADR 0156 D8.

## Context

An application keeps a shared list by invoking `sce:std/shared/record_list.scxml` as a child and writes only its
own rules (ADR 0042). A consumer asks that the properties of such a parent be judged. Its rules are the parent's;
the merge of the list is not what it proves.

ADR 0214 composes a child as a copy of its document's model (S20) and refuses by name what it does not hold (S21).
Since literals handed to a child (S21, amended) and lists of a lower count (ADR 0086, §15, item 16) have a model,
what still refuses the list is, measured on the tree by writing its model:

1. the child is taken from the standard library;
2. `taking[took]` and `provisional[len(provisional) - 1]`: an element of a list of records assigned whole to a
   record `<data>`. Every lane lowers it and the judge holds it (ADR 0055, step 9); the model typed it as an
   expression, in which an element never stands whole;
3. three sends to `#_parent` of `record_list.register` and `record_list.value`, whose schemas the document does
   not import, so nothing in it says what their data is;
4. as a child, its sends to `#people` and `#journal`, which leave the family.

With 2 and 3 answered the list's own model is written whole: a flat module of 380 KB, every other form of the
document among those the model already has.

Item 4 is the one that asks for a decision. S21 gives a child nothing from outside, because its host holds no handle
on it. That is true of a child with no peers and false of one with them: ADR 0043 makes it a machine of the
deployment with an endpoint of its own, whose peers put events on its external queue beside what its parent sends.
A composition that dropped the sends and said nothing of what may come would judge a list no one ever wrote to, and
say so nowhere.

## Decision

### D1. The list is a copy, as every child is

The parent's model holds the list as a copy of the list's own model (S20), and not as a contract in its place.

The alternative is the textbook's other route: a module that says what the list promises its parent, with the
parent judged against it and the list shown once to refine it (Abadi and Lamport, *Conjoining Specifications*;
ADR 0156, D8). It is the better route where the product is too large to search or where a verdict must hold at every
size. It does not come first here, for three reasons.

- **It rests on the copy.** A promise nobody has shown of the list is an assumption, and showing it takes the list's
  model whole. Everything that stands in the way of the copy stands in the way of the contract, and nothing of the
  contract is needed by the copy.
- **The list promises its parent little that a parent can lean on without its data.** What it tells is the registers
  a change moved, with their values in the order of their dots. A module that says that is the merge written again,
  and a second writing of the merge is what ADR 0042 exists to avoid.
- **What a copy costs is set by the exploration.** The bounds of the list (1024 adds, 512 values) bound its state
  and are not its size: a run of a few commands holds a few values. The cost is in the states a run reaches, which
  the exploration's events and counts choose, and each bound is a name an exploration's build may lower.

The order of work measures the copy on a small parent. Where the search of a parent an application needs is found
too large, the contract is the next step and this record is amended with the figure that shows it.

### D2. A child of the standard library is the document of its name

`<invoke src="sce:std/...">` names the one document of that name the generator embeds, and the model reads it as
every other reader of the standard library does (`forge::stdlib`). A child written in `<content>` stays refused: it
has no document of its own that a refusal, a digest or a label could name.

### D3. A child that sends to a peer is open, and a verdict names what was not given it

A send of a child to a peer (`#<name>`) is an output of the copy, as it is of a machine judged alone (ADR 0214, D1):
it changes nothing of the copy and no observation says it, since a copy is said by none (S20).

A child that makes one is a machine with peers, and what a peer sends it comes at any moment while it runs. Its
environment is the weakest, as its parent's is (ADR 0214, D3), and is named the same way: every event a transition of
the child takes, that neither its parent sends it nor the exploration gives it, is a bound of each verdict that holds,
"the events the child `<id>` takes that nothing gives it", with their names. A child with no such send keeps S21: it
is given nothing, and no bound is listed for it. ADR 0043 lets a deployment name a child that only receives; its
document does not say so, as the document of a machine that sends nothing does not, and D3 of ADR 0214 lists no bound
for either.

In a product and in a composition of contracts (ADR 0214, D6 and D9) such a child stays refused by name. There a send
to a peer is a wire, the peer may be a member, and a send that no wire carries would be lost with no word of it.

The model holds no failure of the send, as it holds none of a machine's own: a child whose host answers it no router
has the send raise `error.execution`, and a judgement is of a host that kept what the build declares (ADR 0214, D2).
The list makes each such send the last act of its block, so there the two differ by the count `refusals` alone.

### D4. An exploration gives a child its events by the id of its `<invoke>`

```xml
<sce:outside most="3">
  <sce:event name="rename"/>
</sce:outside>
<sce:outside invoke="list" most="1">
  <sce:event name="record_list.change"><sce:value>...</sce:value></sce:event>
</sce:outside>
```

- `invoke` names a child the model composes by the id of its `<invoke>`, and a child of a child by the path of ids
  joined by `/`, the spelling a scenario already names one by (ADR 0043, section 6). At most one `<sce:outside>` names
  each. One that names no child, or a child with no send to a peer, is refused by name: nothing could send to it.
- The events, their values and their count are written and judged as the machine's are, each value held to the schema
  the child's document imports.
- An event comes only while the child runs, at any moment of its run, and joins its external queue, where what its
  parent sends it stands as well: nothing is promised of the order between the two (ADR 0043, section 4). The step
  that takes it is the child's, so its parent waits for it as S23 has it. Where the properties assume that the
  environment waits (`<sce:arrival when="settled"/>`), it waits for the whole family, and `most` is not written.
- An `<sce:assume>` reads what comes to the machine, as before, and restricts nothing that comes to a child. An
  assumption on a child's input is not expressible, so a guarantee judged with one holds for every order and number
  the exploration gives.

### D5. A scenario says what came to a child

A scenario written from a behaviour (ADR 0156, D11; S27) gives the event that came to a child as a step with
`invoke`, which every lane's driver delivers through the child's router.

### D6. The list says the schema of everything it sends

`record_list.scxml` imports `record_register` and `record_value` beside the other events it tells its parent. Its
sends of them are then held to their schemas where they are written, as ADR 0050 has every send held, and not only
where a parent reads them.

## Alternatives rejected

- **A contract in place of the copy, now.** D1.
- **The list with its sends to peers taken out.** A document written for the model alone is judged and another one runs.
- **The sends dropped and no bound named.** Every verdict would hold of a list nobody else writes to, which is the one
  case a shared list is not for, and no reader would be told.
- **The events of a child among the machine's `<sce:outside>`, prefixed by the child's id.** An event's name may hold
  any token, so `list.changed` is a name a machine may take itself.
- **The environment given to every child, with or without peers.** A child of no peer has no endpoint, and its parent's
  guarantees would be judged against events that no host can send.

## Order of work

1. **The copy.** D2, D6, the whole element (item 2 of the context), and D3 with its bound. A small parent of the list in
   the formal fixtures, handed `announce`, with properties that hold only where the list starts and answers, joins the
   pairs the gate judges. The states and the time of its search are written here.

   *Built 2027-01-02* (`placard.scxml`). Where the placard's environment waits for it to settle, its model has 51
   distinct states (61 generated), and each of its seven runs of TLC takes 15 to 36 s, nearly all of it TLC reading the
   list's module. Where three events come at any moment it has 213 distinct states (321 generated) and 47 to 53 s a run.
   That is a search the list's own size does not stand in the way of, so the copy is kept and no contract is needed for
   it (D1).
2. **The child's environment.** D4, on the same parent: a peer's change reaches the list and the parent is told it.

   *Built 2027-01-02* (`placard_peer_properties.scxml`), as decided above, with three things the building decided.
   `most` counts the events of one session of the child, since its copy starts again with its session. An event a child
   is given names no origin, because a child that reads one is refused (ADR 0214, S21), so the parser refuses
   `<sce:origin>` there. And where the events are counted, the most of them is a bound of its own, "the most events from
   outside to a session of the child `list`", and a behaviour that ends with that bound refusing every further event
   judges no progress, as one that ends at the machine's own bound does (ADR 0115, D15). With three events of the
   placard's and one change of a peer its model has 1,578 distinct states (2,442 generated), and a run of TLC takes 20
   to 38 s.
3. **The scenario.** D5.

   *Built 2027-01-02, the form and the model's side*: an input of a scenario says the child an event came to by
   `invoke`, the ids of the `<invoke>`s from the machine to it joined by `/`, as a step of the scenarios every lane
   replays does, and the data in the form the child's own document gives them. An input that names no child reads as it
   did, so the version of the form stays. A child's delayed send that came due is refused as before (S27).
   `placard_peer_broken_properties.scxml` breaks by such an event, so its violation is a scenario that says one.

   *Built 2027-01-02, the Rust lane*: the harness of the scenarios hands such an input to the router the child was given,
   and the run TLC gives of that violation is the run the Rust lane takes of it, step for step and with its data
   (`backends/rust/generator-judged/tests/judged/a_scenario_hands_a_child_what_a_peer_sent_it.rs`).

   *Built 2027-01-02, every lane*: the other six do the same, each with the placard generated in its tree, and
   `sce-build/tests/a_scenario_is_the_run_of_every_lane.rs` holds the run of each to the scenario without TLC. A second
   scenario joins TLC's there, worked out by hand, in which the machine has written a label of its own before the
   peer's comes: the register then holds two values, so a lane that gave the peer's change to the machine, or lost what
   the child held, would show one.

## Sources

- M. Abadi and L. Lamport, "Conjoining Specifications", ACM TOPLAS 17(3), 1995.
- L. Lamport, *Specifying Systems*, 2002, chapter 10.
- N. Lynch and M. Tuttle, "An Introduction to Input/Output Automata", CWI Quarterly 2(3), 1989.
