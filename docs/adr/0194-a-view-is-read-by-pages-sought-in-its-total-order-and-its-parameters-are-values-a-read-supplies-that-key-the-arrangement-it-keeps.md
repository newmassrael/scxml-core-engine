# ADR 0194 — A view is read by pages sought in its total order, and its parameters are values a read supplies that key the arrangement it keeps

- Status: Accepted (2026-12-05), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked. Steps 2 to 6 of "Order of work" are built: of step 6
  `view_<name>`, `readable:` with `viewer: principal` and `viewer: quoted`, and a page read by a statechart (`.page`).
  "Decided while building" records what they decided.
- Date: 2026-12-05
- Written under the owner's scope rule of 2026-11-22: built on the backend a consumer needs, Rust; the contract is
  general; what is special to one application stays in the application. The request came from a downstream consumer
  whose lists are asked with values and read in pages; this record decides the general facility and names nothing of
  that consumer's documents.
- Amends (ADR 0151, ADR 0152 and ADR 0166 gain an "Amended by" line with this record; every other amended document
  gains one in the landing that moves it):
  - ADR 0151 D1 (a view declares parameters and a page, D1 and D4 here), D2 (a view's value is its first page, D4),
    D3 (a view does not read a view with parameters, D10), D4 (the integrated state of a view with a page is an
    arrangement, and a read has a cost of its own, D5), D7 (two theorems join T1 and T2, D9), D8 (the terms of an
    arrangement, D5), D9 (a page is read by an expression or by the host, and a request is answered with one, D6 and
    D7), D11 (the reference evaluator answers a page, D9) and D12 (the codes of D11 here);
  - ADR 0151, "Not in scope": a query a client writes at run time stays out; a value a client supplies to a plan the
    build made is not one (D3);
  - ADR 0152 D1 (a view with parameters is not `subscribable:`, D10; a deployment may list a view `readable:`, D7)
    and D8 (`max_viewers` counts the viewers a read holds, D7);
  - ADR 0166, open question 9 and "Not in scope": a view's parameters are this record's, values a read supplies and
    not types or bounds, and a view stays outside D1's four parametric kinds (D1 here);
  - `SCE_FORGE.md` §4.13 (the parameters, the page and the read), `docs/SCE_ACCEPTED_SUBSET.md` §2.15 and the
    appendix (D11's codes), `SCE_ERROR_CONTRACT.md` (the same codes), `docs/SCE_SERVER_DEPLOY.md` (`readable:` and
    `read_hold_ms`, D7).
- Scope: `sce-build` (the reader, the plan's rule for a parameter, the checks of the page and of `readable:`), the
  reference evaluator `sce-view-reference` and its specification in `backends/rust/formal-spec/view.rs`, the model of
  a view (ADR 0151 step 4), and the Rust lane: the operators of ADR 0151 step 5 and the machine of its step 6. Every
  other backend and the Interpreter refuse a view by name already (`view/backend-unsupported`), and that is unchanged.
- Related: ADR 0050 and ADR 0086 (a bound by name), ADR 0055 (optional values), ADR 0101 (one deterministic CBOR form
  per type), ADR 0113 (an instance), ADR 0114 (a follower's position, `position_from`), ADR 0116 (who a request is made
  for), ADR 0118 (cost from the plan; Proposed), ADR 0133 (totality where the build proves it), ADR 0151 (the view), ADR
  0152 (a subscription and its pages by key), ADR 0166 (a document's type and bound parameters).

## Context

Read from the tree on 2026-12-05:

- **A view is read into one plan, and refused on Rust by name.** ADR 0151 has landed steps 1 and 2, and step 3 in
  part: `sce-build/src/forge/view/plan.rs` reads a view into a `ViewPlan` of the operators `Scan`, `Filter`,
  `Join`, `Where`, `Group`, `Select`, `Order` and `Cut`, and `sce-view-reference`
  (`backends/rust/view-reference`) evaluates one. No lane maintains one yet, and no machine holds one: a valid view is
  refused as `view/backend-unsupported`.
- **A view's value is one cut.** ADR 0151 D2 makes the value the first rows in the result's total order, at most the
  result's bound, and `total`, the count of all of them. The order is total because the build appends the result's key
  (`PlanOrderKey::from_key`). A reader is given that first cut and nothing after it, and the same cut for every
  reader of one viewer.
- **A view takes no value from its reader.** The plan is a function of the tables and, lifted, of the viewer. A list
  asked with a value (the licenses of one policy, the events of one resource) can only be a view per value, which no
  build can write, or a view of every row and a filter in the reader, which reads every row to answer a few.
- **ADR 0166 leaves a view's parameters to this record.** Its D1 admits four kinds to type and bound parameters, those
  that keep no state between two calls, and a view holds its operators' integrated state (ADR 0151 D4); its open
  question 9 says a view's parameters are that kind's own record's.
- **ADR 0152 pages a value by its key.** A reset of a subscription is read in pages, each after the last key of the one
  before (its D3 and D4). That is a page of a whole value a client holds, in key order, not a page of a question in the
  view's own order.

## The textbook structure

- **A parameterized query is a plan with a hole for a value.** A prepared statement's dynamic parameter (`?`, ISO/IEC
  9075-2:2016, "dynamic parameter specification"; `$1` in PostgreSQL) is bound at execution and never changes the
  plan; a value supplied is not a query written. The meaning of the statement at values is the statement with the
  values in place of its parameters.
- **A maintained view is read by a lookup in the index it keeps.** Differential dataflow keeps each collection an
  operator reads as an *arrangement*, an index of its rows by the key that operator looks up, maintained by each change
  and shared by every reader of that key; a read of a maintained view is a lookup in its arrangement, not a computation
  (McSherry, Lattuada, Schwarzkopf and Roscoe, "Shared Arrangements: practical inter-query sharing for streaming
  dataflows", VLDB 2020). Noria serves a parameterized view (`WHERE story = ?`) from state keyed by the parameter's
  column, so a read is a lookup of the value (Gjengset et al., "Noria: dynamic, partially-stateful data-flow for
  high-performance web applications", OSDI 2018).
- **A selection on a column moves above the operators that carry the column.** `select[c = v]` commutes with a join
  that carries `c`, with another selection, and with a grouping whose key holds `c`:
  `group[G](select[c = v](R))` is the grouping by `G` and `c`, at `c = v` (predicate move-around: Levy, Mumick and
  Sagiv, "Query optimization by predicate move-around", VLDB 1994). Pulled to the top, it is the choice of one part of
  a relation keyed by `c` first.
- **An index answers equalities on its leading columns and one range on the next.** A B-tree of the key `(a, b, c)`
  answers `a = ? and b between ? and ?` by one descent and one scan of what it returns; a range on `c` without `b`
  is not one contiguous part of it (the matching index columns of System R's access path selection: Selinger et al.,
  "Access path selection in a relational database management system", SIGMOD 1979; Winand, *SQL Performance
  Explained* and "Use The Index, Luke", chapter 2).
- **A page is a seek, not an offset** (Winand, "Use The Index, Luke", "Paging Through Results": the seek method,
  keyset pagination). The next page is the rows after the last one shown, by a total order: its cost is that of one
  descent and of the rows it returns, and a row inserted or removed before the position moves no other row into or out
  of the next page. An offset costs the rows it skips and shows a row twice, or never, when a row before it comes or
  goes. The seek is determined only where the order is total: two rows that tie may be split across two pages, one
  shown twice and the other never.
- **A count of a range is a rank in an augmented tree.** A search tree whose nodes keep the size of their subtree
  answers the rank of a key, and so the count of a range, in time logarithmic in its size (an order-statistic tree:
  Cormen, Leiserson, Rivest and Stein, *Introduction to Algorithms*, chapter 14, "Augmenting data structures").

## Decision

### D1. A view declares the values a read supplies, as parameters

A view may declare, after its imports and its viewer and before its tables, any number of value parameters:

```xml
<sce:param name="resource" type="string[36]"/>
<sce:param name="until" type="uint64"/>
```

- **The element is an algorithm's.** `<sce:param name type>` is the element that declares a value an algorithm's
  call supplies (`SCE_FORGE.md` §4.12), of the one type grammar (ADR 0086 §1); here it declares a value a read
  supplies. Each name is unique among the view's parameters.
- **A use is `$name`**, in an expression of a `<sce:where>` (D2). It is ADR 0166's sigil for a document's parameter
  (its D1), and a document's parameters are one namespace: the declaration says what the parameter is and when it is
  bound, and `$` keeps it apart from a row's alias, a key, a column and a limit at every use.
- **A view takes no type or bound parameters** (ADR 0166's sense), and `type-param/kind-not-parametric` still refuses
  them. Its bounds are moved by name already (ADR 0151 D8, ADR 0050), so a bound parameter would add nothing a
  deployment cannot do; and records are nominal with no bounds on their fields (ADR 0166, "Not in scope"), so a plan
  over a row of a type parameter could read no column of it but its key. This answers ADR 0166's open question 9.
- **A parameter is used.** A parameter no expression names is refused (`view/parameter-unused`), as ADR 0166 refuses
  a type parameter no slot names: two reads that differ in it would be two reads of one value.
- **A document of relations (ADR 0151 D5) declares none.** Its one input is the table of tuples and its value the
  derived relations, which a viewer's filter reads whole (`view/parameter-not-keyed`).

### D2. A parameter stands only where the arrangement can answer it

A parameter stands in a top-level conjunct of a `<sce:where>`, in one of two forms, and nowhere else (a third,
`contains(col, $p)`, is the amendment of 2026-12-31's, B1):

- **A lookup:** `col === $p` or `$p === col`, where `col` is a column of a relation in scope: a key, a row's field
  at any depth of records, or a field of the right side of a `left` join, which is of an optional type.
- **A seek bound:** `col OP $p` or `$p OP col`, `OP` one of `<`, `<=`, `>` and `>=`, where `col` is carried unchanged
  into the result's *seek column*: a `<sce:field>` of a `<sce:select>` whose expression is `col`, or of a `<sce:group>`
  whose `by` holds `col`. The seek column is the first column of the result's order that no lookup fixes, a column being
  fixed by a lookup when its field's expression is that lookup's `col`. A lookup fixes its column's value within a
  binding, so the order's columns before the seek column are constant there and the rows a seek bound keeps are one
  range of the binding's order: with `<sce:order by="resource, at desc"/>`, the lookup `e.row.resource === $resource`
  and the bound `e.row.at <= $until`, the seek column is `at`. It costs T3 nothing (D9): T3's range is taken within one
  binding, where the fixed columns are constant.

**Which equality a lookup means.** A lookup is ADR 0151 D2's equality, the one a join, a group and a key use: in a
view, `===` is equality under D2's comparison (ADR 0151, "Decided while building" 4), and the reference evaluator's
`===` is `compare` answering equal (`backends/rust/view-reference/src/expr.rs`, `value.rs`). On an optional
column it agrees with the expression language: ADR 0055 makes equality total over an optional value, two absent values
equal and an absent one equal to no present one, which is D2's order of the sum `none | some(T)` read as equality.
So a lookup of the absent value (`null`, for a parameter of an optional type) selects exactly the rows whose column is
absent, which are the rows the lifted plan keys by the absent value, and T3 holds at that value as at any other. A
column of a record, optional or not, is compared by no `===` of the expression language (ADR 0055, step 9) and is
refused there before this rule reads it.

Each parameter stands in exactly one conjunct, and its type is its column's (`view/parameter-type-mismatch`
otherwise): equality and order are those of ADR 0151 D2, of one type. A parameter anywhere else (under `||` or `!`, in
an `on`, a field, an aggregate, an order, a nest, a `<sce:visible>`), in a second conjunct, compared to a column
that is not the seek column, or in a conjunct of neither form, is refused (`view/parameter-not-keyed`), with the
conjunct and the reason. The reason for the rule: under it, the rows a read of any values can return are a contiguous
part of one index the plan keeps (D5), so every read is a lookup and a seek and nothing is computed per read. A
parameter in any other place makes the answer a computation over the tables for each value read, the ad hoc query
ADR 0151's "Not in scope" and `SCE_FORGE.md` §10's second axis refuse.

### D3. The meaning is the query with the values in place; the plan is lifted over the parameters

- **The meaning.** At values `a` of its parameters, a view's result is the result of its query with each `$p` read as
  its value, a plan of ADR 0151 with no parameter: `Q[a]`. Every statement of ADR 0151 about a view's value (D2's
  order and `total`, D7's noninterference) is a statement about `Q[a]` for every `a`.
- **The plan the build makes.** Each lookup conjunct is taken out of its `Where`, and its column becomes a *parameter
  column* that every operator after it carries, as a lifted plan carries the viewer (ADR 0151 D6): a join keeps it, a
  `Group`'s `by` gains it after the viewer and before the columns written, and the `Order` and the result key begin
  with the viewer, then the parameter columns, then what the document writes. Each seek conjunct is taken out as well,
  and is answered by the read (D4). The result's declared key, with the viewer and the parameter columns before it,
  must be a key the build infers (`view/result-key-not-unique`), so it is unique within each binding of the
  parameters. `ViewPlan::verify` holds the rule of D2: no expression of the plan the build made names a parameter.
- **Why it is the meaning.** A selection on a column commutes with a join and a selection that carry it, and with a
  grouping whose key holds it (Levy, Mumick and Sagiv 1994); pulled to the top, the selection of one value of the
  column is the part of the lifted relation keyed by that value. A seek conjunct is on the result's first order
  column, so the rows it keeps are one range of the order. D9's T3 proves it of every plan the build makes.
- **No value is a plan.** A read supplies values and never an operator, an expression or a column: every plan is still
  the build's (ADR 0151, "Not in scope").

### D4. A page is a seek in the result's total, stable order

A view may declare that it is read by pages, after its result. The events of one resource up to a time, newest first:

```xml
<scxml sce:kind="view" name="resource_events">
  <sce:import kind="event-schema" src="event.scxml" as="Event"/>
  <sce:import kind="event-schema" src="event_line.scxml" as="EventLine"/>
  <sce:import kind="event-schema" src="event_after.scxml" as="EventAfter"/>
  <sce:import kind="event-schema" src="event_page.scxml" as="EventPage"/>
  <sce:param name="resource" type="string[36]"/>
  <sce:param name="until" type="uint64"/>
  <sce:table name="events" type="map&lt;string[36], record:Event&gt;[events_max=100000]" public="true"/>
  <sce:query>
    <sce:from table="events" as="e"/>
    <sce:where cond="e.row.resource === $resource &amp;&amp; e.row.at &lt;= $until"/>
    <sce:select>
      <sce:field name="id" expr="e.key"/>
      <sce:field name="at" expr="e.row.at"/>
      <sce:field name="name" expr="e.row.name"/>
    </sce:select>
    <sce:order by="at desc"/>
  </sce:query>
  <sce:result type="record:EventLine" key="id" bound="event_page=100"/>
  <sce:page type="record:EventPage" after="record:EventAfter"/>
</scxml>
```

The first conjunct is a lookup and the second a seek bound on `at`, the column the order names first. `EventAfter`
declares `at` and `id`; `EventPage` declares `rows`, `total` and `next`.

- **The order is total, and how.** The result's order is the order the document writes, completed by the build with
  the result's key as its last column, ascending (ADR 0151 D2). Within one binding of the viewer and the parameters
  the key is unique (D3), so no two rows of a binding are tied and each row has one position. A view with a page and
  no `<sce:order>` is refused (`view/bound-without-order`, ADR 0151 D2): its order would be its key's alone, which the
  document then writes, `<sce:order by="id"/>`.
- **The seek key.** The position of a row is its *seek key*: the values of the columns the order names, in the order's
  order, then those of the result key's columns the order does not name. Each order term of a view with a page names
  a column of the result (`view/page-mismatch` otherwise), so the seek key is read from the row itself. The record
  `after` names declares exactly those columns, by name, of their types; the record `type` names declares exactly
  `rows`, a list of the result's record at the result's bound, `total`, an unsigned integer of the width the plan
  states (ADR 0151 D2), and `next`, an optional value of the `after` record (`view/page-mismatch` otherwise). The
  author declares both, as the record of a nest is declared and checked (ADR 0151 D2), so they are records of the
  language and cross a wire in a reply's schema as any record does.
- **A page.** A read names the values of the parameters, `after`, an optional seek key, and `limit`, an unsigned
  integer. Its `rows` are the rows of `Q[a]` whose seek key is after `after` in the order (every row when `after` is
  absent), the first of them, at most `min(limit, bound)`; its `total` is the count of all the rows of `Q[a]`, its
  seek bounds applied, and not of those after `after`; and `next` is the seek key of its last row when a row of
  `Q[a]` follows it, and absent when none does. A `limit` above the bound reads the bound: a page shorter than asked is
  a legal answer of keyset pagination, and `next` says whether it is the last. A `limit` of 0 reads no rows and
  answers `total` alone, with `next` absent: it is a count, not a step of a walk. A seek key is compared with `after`
  by ADR 0151 D2's comparison, each column in its direction and with its absent terms.
- **No offset.** A read names no count of rows to skip. A page is found by a descent in the order (D5).
- **A view's value is its first page.** With `after` absent and `limit` its bound, a page's `rows` and `total` are
  ADR 0151 D2's value, so D2's cut is the read of the first page, and a view without parameters and with a page keeps
  that value wherever ADR 0151 reads one (a snapshot, a subscription).
- **Stable.** A row's seek key is a function of its own result row and of nothing else: not of its rank, of the rows
  around it, or of when it was put. So a *walk*, reads each of whose `after` is the `next` of the read before, is held
  to the rule of the seek method: across a walk the rows read are strictly ascending in the order, and every row that
  is in `Q[a]` with the same values, its seek key among them, at every read of a walk that ends with `next` absent is
  read exactly once. A row
  that comes, goes or changes its seek key during the walk is read once or never, by where it stands when the page
  that covers its position is read; a row of a group is its group's, so an order by an aggregate moves a row when its
  group changes. D9's T4 proves it.

### D5. The state is an arrangement, and a read is a lookup and a seek

- **What is kept.** A view with a page keeps its result as an *arrangement*: its rows of every binding, uncut, in one
  ordered index whose key is the viewer, the parameter columns and the seek key, each node of which keeps the count of
  its subtree (an order-statistic tree). ADR 0151 D4 already keeps the ordered result whole, to find the row that
  crosses the cut; a view with a page keeps that index in place of the cut, and its plan ends at `Order`, with no
  `Cut`.
- **What a change costs.** ADR 0151 D4 is unchanged: a changed row costs the rows it reaches, and in the arrangement
  the place a row leaves and the place it takes, each found by one descent.
- **What a read costs.** One descent for each seek bound, one for each end of its rows no bound says, one to the key it
  is read after, and the rows it returns: logarithmic in the arrangement's rows, and linear in the page. A binding with
  no rows answers an empty page with `total` 0, at the cost of its descents, as a viewer with no relations is answered
  (ADR 0151, open question 4). The runtime counts the work of a read in `ViewWork` as it counts a change's.
  Amended 2026-12-31: of a view searched by the members of a JSON value the promise is another. A read looks at no
  more rows than the view states, may show fewer than it was asked for, and gives no `total` (B2, B4).
- **The promise is of counts, and a test holds it.** The rows a page reads and the rows a change reads and writes are
  the same whatever the arrangement holds: a page of 100 rows after a key reads 103, at 10 000 rows as at 1 000 000.
  A test compares the counts and never a time; what the counts cost was measured once ("Measured", below).
- **Each viewer held is one copy, in memory and in the work of a change.** The rows of a viewer stand under that
  viewer, so a row ten viewers may read is held ten times and a change of it is made ten times. Viewers who read as
  one role are one viewer (A6), so what a deployment holds is its rows times its roles, and not times its persons.
- **Its bounds.** The arrangement holds at most the term of the relation before the cut (ADR 0151 D8), and the
  parameters do not change it: the rows of every binding together are the rows of the plan without its lookup and
  seek conjuncts, a term of the tables' bounds; lifted over the viewers, at most `max_viewers` times that. A binding
  is never a bound of its own: the bindings with rows are at most the rows, and every other binding holds nothing.
- **It is derived and not saved** (ADR 0151 D4): a restore builds the arrangement again by one evaluation.

### D6. A machine reads a page by an expression or through its host

- **By an expression of the document**, for a view without a viewer. A variable that holds a view with a page
  (`<data id="events" sce:view="ResourceEvents">`, ADR 0151 D9) is read as `events.page(a1, ..., an, after, limit)`:
  the parameters' values in the order the view declares them, then `after` and `limit`, each held to its type
  (`expression/argument-count-mismatch` and the typing convention of `SCE_FORGE.md` §3.4). Its value is a value of the
  page record, read from the tables as they are where it is read, after deferred maintenance (ADR 0151 D4). A bare
  read of a view with parameters, which names no binding, `.page` on a view that declares no page, and any read of a
  view with a viewer in an expression (ADR 0151 D9) are refused (`view/read-mismatch`). The read is total: every value
  of its arguments has a page (D4), so it raises nothing.
- **Through the host**, for any view with a page. On Rust, `<Machine>Observe::view_<name>` takes the page's arguments:
  `view_<name>(&params, after, limit)` for a view without a viewer, and `view_<name>(&hold, &params, after, limit)` for
  one with a viewer, the hold of ADR 0151 D9. `params` is a struct of the view's parameters in their declared order,
  which the build generates beside the machine, and is left out where the view declares none; `after` is an `Option`
  of a reference to the `after` record; the value is the page record. It reads between two macrosteps, where the views
  are maintained.

### D7. A request is answered with the page and the key the next page starts after

- **By the document**, for a view without a viewer: a transition on the request event reads
  `events.page(_event.data.resource, _event.data.until, _event.data.after, _event.data.limit)` and sends it in its
  reply, as any value is sent. The page carries `next`, which the client sends back as `after` for the next page.
- **By the host, where the deployment declares it**, for any view with a page, and the only way for one with a viewer,
  which no expression reads (ADR 0151 D9). A machine entry may carry `readable:`, a list of entries each naming the
  view's variable, the request event the host answers, and an audience, as `subscribable:` names one (ADR 0152 D1):
  `viewer` for a view with a viewer, the open machines listed otherwise. The request's schema declares exactly the
  view's parameters, by name and type, `after`, an optional value of the `after` record, and `limit`, an unsigned
  integer; its reply's schema is the page record. The host answers the request from the arrangement and the document
  takes no transition on it: a document that also names the event, a schema that does not fit, a view with no page and
  an audience that does not fit the view are refused where the deployment is read (`view/readable-mismatch`).
- **In the session's order.** The request is an input of the session like any other: it is taken from the inbox in
  order and answered between two macrosteps, so its answer reflects every input before it; under `position_from:` it
  waits until the session has followed that far (ADR 0114 D4, ADR 0116 D5), so a client reads what it wrote.
- **For whom.** The viewer is the one the request is made for: the person of the delegation its incarnation acts
  under, for a view of `person`, and the instance, for a view of `instance` (ADR 0116 D1, ADR 0113 D1). The host holds
  the viewer for the read (ADR 0151 D9) and keeps the hold for `read_hold_ms` after its last read, a bound by name
  with no default that the deployment writes where it lists a view of viewers `readable:` (`view/readable-mismatch`
  without it); a held viewer counts once in `max_viewers` (ADR 0152 D8). A request for a view of `person` from an
  incarnation that acts for no person, and a request for a viewer not held while `max_viewers` are kept, are answered
  by the binding's error reply (`rpc_status` not `Ok`, `SCE_MESH.md` §9.5), its reason `no-viewer` or
  `viewers-full`, never by a page; and no kept viewer is evicted to make room (ADR 0151 D8). A hold that lapses is not
  an eviction: it was kept for a time the deployment named, and that time ran out.

### D8. What a page shows, and what it may depend on

- **A page shows only what its viewer may read** (ADR 0151 D7). The lifted plan with its parameter columns is a plan of
  the shapes T1 is proved of: each parameter column is a column of one viewer's partition, and every operator that
  gains it maps one viewer's partition, so T1 holds of it unchanged. A page is a function of one viewer's partition of
  the arrangement and of the read's own arguments. Its seek key is read from rows the viewer was shown, so `next` tells
  the viewer nothing it was not shown.
- **A page read by an expression is certified as any value** (ADR 0151 D10): a view without a viewer reads only public
  tables, so its page is labelled with the join of its arguments' labels.

### D9. The reference, the theorems and the model

- **The reference evaluator answers a page by its meaning.** `sce-view-reference` evaluates `Q[a]` naively, the values
  in place (D3), sorts it, and cuts it after `after` (D4): it never builds the lifted plan. `sce-codegen view eval`
  takes the values of the parameters, `after` and `limit`, and prints the page and its deterministic CBOR bytes.
- **T3, the lifted plan answers as the plan with the values in place**: for every plan with parameters the build can
  make, every viewer and every value `a`, the absent value of an optional parameter included (D2), the part of the
  lifted plan's result keyed by `a`, within the seek bounds at `a`, is `Q[a]`'s result. The seek bounds are taken within
  one binding, where every order column a lookup fixes is constant (D2), so they are one range there. Proved in Verus
  over the specification functions of `backends/rust/formal-spec/view.rs`, by induction on the plan, as T1 is: each
  operator the rule lets a parameter column pass commutes with the selection of one value of it (Levy, Mumick and Sagiv
  1994).
- **T4, a walk reads each unmoved row once**: for every sequence of contents and every walk of reads of `limit` at least
  1 over them that ends with `next` absent, the rows read are strictly ascending in the order, and every row that is in
  `Q[a]` with the same values, its seek key among them, in every content of the walk is read exactly once. Proved in
  Verus over the specification's page function. It rests on two facts. The order is total: a plan whose order is not
  completed by its key fails it. And every read of a walk returns a row while a row follows its `after`, since it
  returns `min(limit, bound)` rows and both are at least 1: `limit` by the statement, and a result's bound because every
  bound a view can name is a positive whole number of 32 bits, written so (ADR 0086 §1, whose grammar reads `B ::=
  <positive integer>`, refused otherwise as `validation/attribute-rule-violated`) or moved so (`sce-codegen --limit`
  refuses 0, `sce-build/src/limits.rs`), and a view takes no bound parameter whose expression could evaluate to 0 (D1;
  ADR 0192 D1). T4 takes `bound >= 1` from them, and a page needs no refusal of its own for it.
- **T2 for the arrangement**: the runtime's ordered, counted index carries contracts that its seek, its rank and its
  maintenance compute the specification's, each proved as ADR 0151 D7's T2 proves an operator (ADR 0115 D13).
- **The model** (ADR 0151 step 4): `sce-codegen model` translates a view with parameters as a TLA+ operator of their
  values, `Q[a]`, and its page as `Page(a, after, limit)`: the rows of `Q[a]` as a sequence sorted by ADR 0151 D2's
  comparison, those after `after`, cut. A machine that reads pages therefore has a model, and ADR 0115 D8's replay
  holds every page a lane answers to it.
- **The model's domains** (as decided while building, item 34: the arguments are drawn from the rows of the two copies a
  statement compares, and beside them, in place of the constants this paragraph names). TLC explores finite sets, and a parameter of `string[36]` or `uint64` has none it can
  enumerate, so the per-document model names each argument's domain as a constant of its configuration, which
  `sce-codegen model` writes:
  - a lookup parameter: the values the model's configuration gives its column, the finite set the model's rows draw
    from, and one value of the column's type outside that set, whose binding is empty; for an optional column, the
    absent value too;
  - a seek bound parameter: each of those values with its predecessor and its successor in ADR 0151 D2's order, where
    the type has them, so `<` and `<=` are each met at a row's value, below it and above it;
  - `after`: absent, and the seek key of every row the configuration's rows can make;
  - `limit`: 0, 1, the result's bound and one past it.

  ADR 0115 D8's replay adds to these domains every value a scenario's reads name, so a page a lane answered is held to
  `Page` at the very arguments it was asked with, and a value outside the configuration's domains is never one the
  model has not explored. `docs/formal/README.md` names T3 and T4 and what each takes as given.
- **The kit's cases** (ADR 0151 D11) gain reads: `tests/forge/conformance/gen_cases.py` writes random values, seek
  keys and limits beside its changes, and the independent model `view_model.py` gives the expected pages, walks across
  changes included.

### D10. A view with parameters is not a table of another view, nor subscribed

- **Not read by a view** (`view/parameterized-view-read`). A view that reads one would pass it values from its own
  rows, a correlated (lateral) read whose plan is instantiated per outer row, or would read every binding, of which a
  seek bound has no finite set. Either is a decision of its own; a view that needs the rows writes its query over the
  tables.
- **Not `subscribable:`** (`view/parameterized-view-subscribed`). A subscription names a value and keeps its changelog
  (ADR 0152 D2); a value per binding would key changelogs by values a client chooses, a decision about ADR 0152's
  bounds and not about pages. A view with a page and without parameters is subscribed as today: its value is its first
  page (D4).

### D11. Refusals

Each is a `DiagnosticCode`, added in the step that makes it, with its row in the appendix of
`docs/SCE_ACCEPTED_SUBSET.md` and the appendix heading's count, its value in `schemas/sce-diagnostic.v1.schema.json`,
its entry in `ALL_DIAGNOSTIC_CODES` and that list's count test, and its line in `SCE_ERROR_CONTRACT.md`'s catalog:
`view/parameter-unused`, `view/parameter-not-keyed`, `view/parameter-type-mismatch`, `view/page-mismatch`,
`view/read-mismatch`, `view/readable-mismatch`, `view/parameterized-view-read` and
`view/parameterized-view-subscribed`. A view with parameters and no page is refused by `view/page-mismatch`: every
read of a binding is a page. The run-time answers `no-viewer` and `viewers-full` (D7) are reasons of an error reply,
not diagnostics.

## Not in scope

A parameter in any place but D2's; a predicate, an operator or an order a client writes; a value of a parameter that
is a set of values (`in`) or a pattern of a text; a range on a column other than the seek column (D2); an offset;
type or bound parameters of a view (ADR 0166); a view that reads a view with parameters, and a subscription to one
binding (D10); state kept for the bindings read alone, evicted and filled again on a miss (Noria's upqueries); one
arrangement shared by two views that key the same rows alike; a page on a lane without an allocator, and every lane
but Rust.

## Consequences

- A list asked with values is a view with parameters, and a read of it costs a descent and its rows, not the tables.
- Every view with a page has a total order by construction, and a client walks it by the key it was last given, with
  no row that stayed unmoved read twice or missed.
- A view's value is its first page, so ADR 0151's value, snapshot and subscription are unchanged.
- The build is still the author of every plan; a request supplies values.
- A view with a page keeps its result whole, not cut: its state is the term of the relation before the cut, as ADR 0151
  D8 already bounds the ordered result.
- A view of viewers is read through the host, by `readable:`, and its reads hold viewers for `read_hold_ms` under
  `max_viewers`.

## Alternatives rejected

- **An offset with the limit.** It costs the rows it skips, and a row that comes or goes before it moves another into
  or out of the next page (Winand).
- **A parameter in any expression, the view evaluated again for each read.** Its cost is the tables', and it is the
  interpreter of a query that ADR 0151 refuses; it gives a consumer of lists nothing a lookup and a seek do not.
- **One view per value, generated.** The values are the client's and unbounded; a build cannot write them.
- **State kept for the bindings read alone** (Noria), a miss computed from the tables. A miss costs the tables, an
  eviction is a policy ADR 0151 D8 refuses for what it keeps, and what is kept becomes a choice of a cache and not a
  term of the plan.
- **A prefix of the seek key as `after`**, to start a range without a seek bound. It needs a record whose trailing
  fields may be absent beside columns of an optional type, whose absence would then mean two things; a seek bound is a
  typed parameter of the column it bounds.
- **An opaque or signed cursor** (`next` as bytes the server makes). The seek key is read from rows the reader was
  shown and names nothing else, so there is nothing to hide; and a cursor the server signs ties a page to a moment,
  which the seek method does not need.
- **Pages by ADR 0152's reset.** It pages a whole value in key order for a client that holds it, and its cursor names a
  generation of a changelog; a page of a question is in the view's order, is held by no one, and needs neither.
- **ADR 0166's type parameters for a view.** No consumer needs one, and a plan over a nominal row of a parameter's type
  reads nothing of it but its key (D1).

## Order of work

Each step lands with a test that fails without it.

1. This record, and the "Amended by" lines of ADR 0151, ADR 0152 and ADR 0166.
2. The reader and the plan: `<sce:param>`, `$name`, `<sce:page>`, D2's rule and D3's lifting in
   `sce-build/src/forge/view`, `ViewPlan::verify` refusing a plan that names a parameter, and the codes of D11 the
   document alone decides: `sce-build/tests/a_view_parameter_keys_the_arrangement_it_keeps.rs`. Red without it:
   `<sce:param>` in a view is an element the reader refuses. Each refusal has a case refused by its code; the view of
   D4, and a group whose lookup column is not in its `by`, are read into plans whose `Group` and `Order` begin with the
   parameter column.
3. The reference evaluator's page (D9), T3 and T4 in Verus, the command's arguments and the generated cases:
   `sce-build/tests/a_page_is_a_seek_in_the_total_order.rs` (a page is the rows after `after`, `next` the last row's
   seek key, a walk over random changes reads each unmoved row once, a limit past the bound reads the bound, a limit of
   0 counts). A mutation casefile, `sce-build/tests/mutations/a_page_is_a_seek_in_the_total_order.cases`, has three
   cases, each of which must turn that test red and make a proof fail: the seek key without the appended key (two tied
   rows split across two pages), a page found by its rank (an offset), and a lookup column not added to a group's
   `by`.
4. The model's page (D9), with ADR 0151 step 4.
5. On Rust, after ADR 0151 step 5: the arrangement as an ordered, counted index with its T2 contracts, and the read:
   `backends/rust/generator-judged/tests/judged/forge_view_pages.rs`, `a_page_read_costs_its_rows_not_the_tables` (the
   `ViewWork` of one read equal with 10 000 and with 20 000 rows of other bindings) and
   `a_maintained_page_equals_its_reference_after_every_change`.
6. The machine, after ADR 0151 step 6: `.page`, `view_<name>` with its arguments, `readable:`, `read_hold_ms`, and
   the reads in the session's order (where each test stands: item 66): `backends/rust/scenarios/tests/view.rs`
   (`a_request_is_answered_with_a_page_and_the_key_the_next_starts_after`,
   `a_read_under_position_from_waits_until_the_session_has_followed_that_far`,
   `a_read_for_a_viewer_past_max_viewers_is_refused_and_no_kept_viewer_is_evicted`), native and on
   `wasm32-unknown-unknown`.
7. The documents named in "Amends".

## Open questions

Each was decided on acceptance, with its reason.

1. **Values, not types.** A view's parameters are values a read supplies (D1); ADR 0166's type and bound parameters
   are not admitted, for the reason D1 gives, and `type-param/kind-not-parametric` stands.
2. **Where a parameter may stand** is where an index answers it: equalities on the leading columns and one range on
   the next (Selinger et al. 1979; Winand), so a lookup on any column and a seek bound on the first order column no
   lookup fixes (D2). The request named the lookup alone; a range of that column is what a list of a time range, newest
   first, asks, and the same descent answers it.
3. **The open side of a range** is a view without that conjunct, or the greatest or least value of the column's type
   where it has one. An absent value of a seek parameter does not mean "no bound": ADR 0151 D2 orders an absent value,
   and a comparison with it has that meaning already.
4. **A limit past the bound reads the bound, and a limit of 0 counts** (D4): a page shorter than asked is legal, and
   `next` says whether more follow; refusing a run-time value would make a read that raises, which a view's read must
   not be.
5. **`total` is of the binding within its seek bounds**, not of what follows `after`: it is ADR 0151 D2's `total` of
   `Q[a]`, the same at every page of a walk over unchanged tables, and found by two ranks (D5).
6. **The page's records are the author's**, checked by shape, as a nest's record is (ADR 0151 D2), so the schemas of
   the requests and replies that carry them name them.
7. **The number.** ADR 0192 is landed and ADR 0193 is taken by another record on a branch of its own; this record is
   0194.

## Amended on review

A formal review of this record (2026-12-05) asked five things, each decided here by the textbook structure:

1. **A lookup on an optional column** (D2, "Which equality a lookup means"): a lookup is ADR 0151 D2's equality, which
   in a view is `===` and agrees with ADR 0055's total equality over an optional value, two absent values equal; so a
   lookup of the absent value selects the rows the lifted plan keys by it, and T3 holds there. No refusal is needed.
2. **A read returns a row while rows remain** (D9, T4): every bound a view can name is at least 1 (ADR 0086 §1,
   `sce-codegen --limit`, and no bound parameter of a view), so `min(limit, bound)` is at least 1 for every read of a
   walk, and T4 takes it from there. No refusal is needed.
3. **The model's domains** (D9): each parameter's, `after`'s and `limit`'s domain is named in the per-document
   configuration, and ADR 0115 D8's replay adds the values a scenario reads.
4. **The seek column** (D2): a seek bound is on the first order column no lookup fixes, since a lookup fixes its own
   column within a binding; T3's range is taken within a binding, so it costs T3 nothing.
5. **T4's wording** (D4, D9): a row read exactly once is one whose values, its seek key among them, are the same in
   every content of the walk.

D11's codes are unchanged: points 1 and 2 are answered by what the language already holds, and points 3 to 5 refuse
nothing new.

## Decided while building

Steps 2 and 3 (2026-12-05), each fork the record left open decided by the textbook:

1. **The column a lookup takes is `_param_<name>`.** A system name, as the viewer's `_viewer` is (ADR 0151, D6): it
   begins with `_`, which no author's name does, so it meets no column of the result. A select and a group give it
   as their first columns after the viewer, a group holds the lookup's column first in its `by` after the viewer,
   and the order and the result's key begin with the columns in the order the view declares its parameters. Each
   is named in the plan (`ParameterRole::Lookup { carried }`), so a reader of the plan needs no rule to find it.
2. **A parameter's type is its column's, by the type grammar's identity.** The parameter and the column read the one
   type, bounds included (`string[64]` is not `string[36]`), an optional field an optional type; a widening is not a
   lookup, since an arrangement keyed by a column answers a value of that column's type and no other.
3. **A conjunct is taken out of its where.** The build reads a where's top-level conjuncts (of `&&`); each that names
   a parameter is taken out of it and the rest is the where, each conjunct as written in its parentheses, joined by
   `&&`; a where every conjunct of which is taken leaves no operator. A parameter named in no top-level conjunct, in
   two, or in a conjunct of any other form (under `||`, in a computation of the column), is
   `view/parameter-not-keyed`, and so is a `$name` in any other expression of the query (a field, a join's
   condition), refused where the build judges that expression.
4. **A seek bound is held where the document is read; the plan carries it as its seek column.** The rule of D2 for
   a bound (its column is the seek column, carried unchanged) is the build's, at the reading of the document, where
   the result's fields and their expressions are; the plan names the bound's column and its seek column
   (`ParameterRole::Seek { op, seek }`, `op` read with the column on the left, `$p > col` as `col < $p`).
   `ViewPlan::verify` holds what the arrangement rests on: no expression names a parameter, every operator after a
   lookup's selection carries its column by the reference evaluator's rule (`page::passes`, proved by Verus), the
   order and the result's key have the columns after the viewer, and the page's seek key is the order after them.
5. **T3 is stated up to the order's input.** `lemma_t3` is proved over a plan of operators that each give rows of
   each row (a where, a join, a select) or group them (`flat` and `grouped` of the specification), for a selection
   of the column by any predicate, so a lookup's equality and a seek bound's range alike. The order's commutation
   with the selection, that the part of the ordered rows a binding holds is that binding's rows ordered, is a sort's
   of a subsequence and is held by test: `arranged_page`, the plan with no selection whose carried columns hold the
   values, answers every read of `sce-build/tests/a_page_is_a_seek_in_the_total_order.rs` as `evaluate_page`, the
   query with the values in place, does.
6. **The page's seek key is named by place.** The plan's page carries `fixed`, the keys of the order a binding fixes
   (the viewer and the lookups' columns), and `written`, the keys the document writes; the seek key is every key
   after the fixed ones (`page::seek_terms`), the result key's columns the build appends among them, which is what
   makes two rows of a binding two seek keys. The evaluator finds where a page begins by a descent over each row's
   comparison with the key read (`page::first_after`), never by a count.
7. **A page found by its rank is the descent that stops at the key read.** The mutation case "a page found by its
   rank (an offset)" is made in the one verified search: a descent that goes left on a row equal to the key read
   finds the rank of the key, the count of rows before it, and begins the page there, as an offset that counts the
   rows read does when no row before it came or went; the last row of each page is then read again. A count carried
   from read to read is no change of a search that is given none, so the case is that search's.
8. **A view read by pages and without parameters has its first page as its value** (D4): `evaluate` answers its
   rows up to the bound and `total`, the value of ADR 0151 D2. One with parameters has no value but its pages, and
   `evaluate` refuses it by name.
9. **The command's page arguments.** `sce-codegen view eval` reads a page where `--page-limit N` is given, named
   apart from the global `--limit NAME=N`, which moves a bound by its name; `--param NAME=JSON` gives a value, in
   the value form of its type, one per parameter, and is refused without `--page-limit`; `--after JSON` is a record
   of the view's `after` record.
10. **The generated pages are a file of their own.** `tests/forge/conformance/view_page_cases.json`, written by the
    same independent model (`view_model.py`) from recorded seeds: each step a put or a remove of an event and then a
    read, a walk while the last page has a `next`. `view_cases.json` is unchanged, so no lane that replays it reads
    a case it does not know.

Step 5, on Rust (2026-12-27):

11. **The arrangement is a weight-balanced tree** (Nievergelt and Reingold 1973; Adams 1993). D5 asks each node for the
    count of its subtree, and this tree balances by that count, so a node keeps one number and not two. Its pair of
    parameters is (3, 2): with the weight of a subtree its count and one more, of two siblings neither weighs over
    3 times the other, and a sibling that does is lifted by one rotation where its inner subtree weighs under 2 times
    its outer one, and by two otherwise. Hirai and Yamamoto 2011 give (3, 2) as the one pair of integers that restores
    the balance after a put and after a take alike, and Adams's first choice as one that does not. What this record
    rests on is not the citation: the contracts of T2 state the balance of every node, and the test asserts it.
12. **The depth is bounded, and no recursion is deeper.** A child weighs at most three quarters of its parent, so a tree
    of `n` rows is at most `1 + log(4/3) ((n + 1) / 2)` deep: 74 for the 2^32 - 1 rows of the greatest bound of one
    table, each weight a whole number. Every operation goes down one path, or for a run of rows the two paths to its
    ends, by recursion, so its stack is bounded by that depth. The test asserts the bound itself at every step.
13. **The tree knows places and no keys** (`view_maintenance::Ranked`). It puts a row at a place, takes one from a place
    and reads a run of places; one descent finds the count of the rows a condition holds of a first run of. So T2 is
    stated of sequences alone: a put is `insert`, a take `remove`, a read `subrange`, and the order is the
    arrangement's. A change makes two descents where one would do, and only the first compares keys.
14. **A node is one allocation.** An arena of nodes named by their indices, sized by the bound, would hold the memory of
    a full table for one that is nearly empty, and one that grows would move every row in the one change that fills it,
    which is work D5's bound does not admit. Beside that a node owned by its parent has no other name, so the proof
    needs no statement that two indices are apart. The arrangement allocates as the other operators' maps do, and a run
    out of memory ends as it does for each of them: the process stops, no state is half changed on disk, and the next
    run builds the arrangement again from its tables, which are what is saved (D5).
15. **One arrangement holds every binding of every viewer**, their rows apart by the first keys of the order. A read
    makes one descent to each end of its rows, a seek bound's in place of the binding's where it says that end, and one
    more to the key it is read after: `total` is the count between the two ends. Both ends are sought by keys that
    begin with the viewer, so neither the rows nor the count of a page has in it a row of another viewer or of another
    binding. A descent counts one row read in `ViewWork`, as the lookup of a place does for a cut, so a read's work is
    the same whatever the other bindings hold.
16. **A step takes every row out of its place before it puts one.** One step may give the place of one row to another
    where an operator's key is not the result's, so the two are not done row by row.
17. **What a change gives.** A view without parameters has its first page as its value (D4), and the arrangement gives
    the change of the first rows of each viewer, as a cut does. One with parameters has no value a subscription or
    another view reads (D10), and it gives the change of its rows.
18. **An optional column takes no seek bound** (`view/parameter-not-keyed`). The expression language orders no value
    that may be absent (ADR 0055), and a seek bound means the conjunct it is written as; the build takes that conjunct
    out of the `<sce:where>` before the language judges it, so D2's reader refuses it itself. A seek bound's rows are
    then one run whatever place an order gives its absent values. An optional column may still be ordered by, and
    looked up.
19. **A seek behind a column a lookup fixes.** An order may name a lookup's own column before the seek column (item 4 of
    the review). The bound is then sought at the values the lookups give those columns, which every row of the binding
    holds, so the rows it admits are still one run.
20. **A read of a page changes nothing.** `page` borrows the circuit and adds its work to a `ViewWork` the reader
    gives, so a guard, or a host between two macrosteps, reads one from a machine it only observes (D6), and the work
    of a read is told apart from the work of the changes, which the circuit counts.
21. **A machine holds a paged view with no parameter by its first page**, as it holds a view cut at its bound.

Step 6, on Rust, the host's read (2026-12-27):

22. **A view with parameters is no variable of the machine**, as one with a viewer is not (ADR 0151 D9): it has a value
    per binding, so neither the snapshot nor a saved state holds one, and an expression that reads the variable is
    refused by name. The machine keeps the circuit and builds it again after a restore. (Item 67 reads its pages.)
23. **The machine names a page's types through the circuit.** The view's unit implements `PagedView` of the runtime for
    its circuit, whose three types are the struct of the parameters' values, the `after` record and the page record, and
    the observer's method is written over it: the machine asks nothing of how a record of another document is spelled.
    The struct of the parameters stands beside the circuit and not, as D6 says, beside the machine, since two machines
    may hold one view.
24. **The model still refuses a view read by pages by name** (D9 is step 4 of the order): a first page would be the
    value it judges, and a host now reads every other one. (Until item 35.)

Step 6, on Rust, everyone (A3 of the amendment below, 2026-12-27):

25. **Everyone is one principal of the derivation.** A tuple that names it, where a direct term admits it, derives a
    fact of a principal no viewer is, and `<sce:computed>` and `<sce:through>` carry the fact as any other. Nothing is
    subtracted from it or intersected with it, which the build sees to, so a viewer stands in a relation where a fact
    of its own or one of everyone says so, and no rule asks which of the two it was. So the strata, the maintenance
    under a change of a tuple and the reference evaluator stay as they were.
26. **What a tuple says that no term admits, it does not say.** Everyone named to a relation that does not admit it,
    or by an identity that is not the blank one, derives nothing and is not refused: tuples are data, and a relation
    that does not know a subject has always read past it.
27. **No object is of the type `everyone`.** The build refuses a relation of such objects, in every document, since a
    tuple's subject of that type would mean two things.
28. **The model refuses a relation that admits everyone by its name**, until `docs/formal/View.tla` states the principal
    (item 36).
29. **The plan says how everyone's rows are kept** (`QueryPlan::everyone`): `once`, or `per-viewer` from the operator that
    reads several rows of one viewer together on, a group, a left join or a cut, with the most rows that is of for each
    viewer kept. This is the report of A3: it is in the plan's data beside the parts of the state, each a term of the
    named bounds. A view none of whose tables may hold a row of everyone says neither, and its circuit is as it was.
30. **Everyone is a viewer of the circuit, the absent value.** The filter gives a row to it alone while everyone may read
    the row's object; the join indexes a side by the condition's values and then by the viewer, so a row of everyone
    finds each viewer's beside it and a viewer's row finds its own and everyone's, each by its key. A join's step lets
    every row that leaves leave before one comes, since a row that goes from a viewer to everyone may join, there and
    here, to rows of one key.
31. **A page reads the first `limit` rows of either run**, so at most twice the rows it shows, and shows the first of
    their merge. A viewer that is not kept is answered no row, everyone's neither: a read is of a viewer the host holds.
32. **A view whose rows of everyone are kept once is a table of no other view**, refused by name
    (`generate/unsupported-feature`): what another view reads of it is a first page of each viewer, which nothing keeps.
33. **A parameter's relation (A4) is asked of the principal and of everyone, both, whichever stands**, two lookups counted
    at each read, and a read of a value the viewer may not name makes every descent of the page and reads no row: its
    work is that of a value nothing is of, to the row. A document of relations that only a parameter names is a table of
    the circuit as one a filter reads is, its change of no row.
34. **The model draws a read's arguments from the rows, not from its configuration** (D9). A document's exploration names
    events, not the values a column comes to hold, and the rows of the two copies a statement of two runs compares tell
    every argument apart: a parameter stands once against one column, so each value no row holds there selects what
    every other does, one stands for all of them; a bound is met at a row's value, before it and after it; and a key
    read after stands at a row of the binding or between two. A parameter stands once because D2 admits it once
    (`view/parameter-not-keyed`): it is a key of the arrangement, one lookup's column or one end of a range, and in two
    conjuncts it would be two keys that must hold one value, which one descent does not seek. Were it to stand twice, a
    value drawn from one column could be told apart by the other, and this reading would lose cases, so the translation
    refuses such a plan by the parameter's name rather than rest on the build. A column that holds no row yet is asked
    of too, with a value no row holds. The limits are D9's. `Page` is of the query with the
    values in place, as the reference is, so a machine's model does not rest on T3.
35. **A statement of a view read by pages compares every page** a viewer reads of the two copies, in place of the one
    value such a view has not, and what the viewer may name (A4) is of what it may read, held fixed as the rest of it
    is. A view read by another is read as its first rows, whether or not a host reads it by pages.
36. **The model holds everyone as the reference does**: one principal, derived where a rule admits it and carried by the
    others, and a viewer stands in a relation where a fact of its own or one of everyone says so. A tuple that names
    everyone of a relation that does not admit it derives nothing, which View.tla did not say while no document could.
37. **The `<sce:visible>` of a parameter takes neither `object` nor `at`.** The object is the value; and the position a
    row was written under orders a row's writer against the relations' (ADR 0151, D9), and no row is written here.
38. **`event:` is the whole name of the request, `service.request.<name>`**, as a client sends it, and the page goes back
    as `service.response.<name>` (`SCE_MESH.md` §9.5). The document imports the schema of each: the request's declares
    the parameters, `after` and `limit`, and the response's is the page record itself, the one document the view's
    `<sce:page>` names, whose `sce:event-name` is therefore the response. A name of any other form would be an event no
    client's request carries.
39. **A machine that declares `readable:` is a keyed pool** (`sessions:`), and its readers are the instances of open
    machines, whose binding is `https`. A binding of theirs that declares `ordering:` is refused: a read passes what waits
    before it (A7), and a sender told of an order its reads do not keep is told a falsehood.
40. **A read leaves nothing behind it.** The pool takes it before its endpoint keeps what it keeps of an input: no
    completion record, no entry of a window of duplicates, no place in `max_instances`, no checkpoint. Those exist so that
    an input's effect happens once, and a read has none. One carried twice is answered twice, each time from the state it
    finds, and its client, which waits for one answer to one `invoke_id`, drops the second. What the endpoint asks before
    it keeps anything it asks of a read as well: that the link names the sender, and that the sender's incarnation is not
    one the server has fenced.
41. **A read is answered from a state that is kept**, never from one a crash could take back. Between two macrosteps
    whose changes the store holds it is answered at once; in a turn whose changes are not yet kept it is answered once the
    turn's checkpoint is. Where the checkpoint is refused, or the session is lost to another host, it is answered
    `Unavailable` and its client carries it again. A reader is told nothing the read model may still forget.
42. **The machine reads its own page.** The deployment gives the build the entries, and the machine is generated with one
    function that takes the event and its data, reads the request by the reader every payload is read by, and writes the
    page by the writer every reply is written by. So the host names no type of the document, and a request whose data is
    no value of its schema is answered as any such request is, `InvalidArgument` with the place in it. A machine no
    deployment lists a view of has no such function.
43. **`limit` is as wide as its schema makes it**, and a number past 32 bits reads as the largest of 32: a page is never
    longer than the result's bound (D4), so nothing is lost by it.
44. **A request carries beside the parameters, `after` and `limit` only what the deployment reads out of every request**: the
    field its `sessions.key_from` names and the one its `position_from` names. A client asks a session, and says how far
    it must have followed, in the request itself, as it does of any other. A field nothing reads is refused, and so is a
    parameter named `after` or `limit`, which the request has no second place for.
45. **`waiting_reads` of a view without a viewer is of one instance** (A7 says it of a principal): the most reads that wait
    are then `waiting_reads` times the `max_instances` of each machine the audience lists, and their sum over the entries
    is what `sessions.max_inbox` must be above. The bound is written exactly where the pool names a `position_from:`,
    since no read waits without one.
46. **A read of a key nobody began a session of begins none**, and is answered `NotFound` with the reason `no-session`,
    which a client reads as "nothing yet". A read is safe, as HTTP uses the word: whoever may ask may ask of any key, and
    a session begun by one would be a row of the store that neither `max_live` nor `idle_ms` bounds, so that asking would
    fill it. The store is asked whether it holds one under no lease; nothing is put in memory, nobody is put out of it to
    make room, and nothing is written. A session begins with what changes it: an envelope, an entry of what the machine
    follows, a row of a queue, or its start with the server.
    - **While another request begins the session** the read waits behind it, as behind any envelope of that key, and is
      answered from the state then kept (item 41).
    - **At a position not yet followed** (`position_from:`) that there is no session is not known yet, since an entry
      through that position may begin it. The read is then not told so, and does not wait either: its place in the table
      could be the one that entry needs. It is `Unavailable` and its client carries it again, until the reader has passed
      the position. A read of a session that is held or kept waits as A7 says.
    - **Where the session ended** after the read was placed and before a run took it, the run begins none for it, and
      answers it so.
47. **`viewer: principal` is written for a view of persons and for one of instances alike**: it is the server's own word of
    who asks, and the view's `<sce:viewer of>` says which of the two things it knows is the viewer. A view of persons is
    let read only where a person is proved to the machine (ADR 0116, D10), whose one issuer makes the subject alone the
    person; and one of instances only where one open machine is joined to it, since an id is told apart among the
    instances of one machine (ADR 0113, D1). Either is `view/readable-mismatch` otherwise.
48. **The deployment's `max_viewers` is the machine's.** An entry's number bounds the generation of its view in place of
    `--limit max_viewers`, which is asked of a machine no deployment lists a view of. A value that is `subscribable:` as
    well has one set of viewers, so the two entries write one number, and two are refused.
49. **A read is two steps, and only the first writes.** The machine holds the viewer (`hold_reader`), which borrows it to
    write, and then reads the page (`answer_read`), which borrows it shared: A7's argument that what waits may be passed
    stays the compiler's to judge. A viewer the first step did not hold is answered `no-viewer` by the second.
50. **A hold keeps a viewer and not its session.** A session nobody else needs leaves memory after `sessions.idle_ms`
    though viewers are held in it, or a reader could keep every session of `max_live` in memory by reading each once. What
    a hold keeps is derived, and the next read derives it again. The pool lets go of the holds that lapsed in the pass
    that lets idle sessions go, and wakes its host for the next.
51. **A read that waits holds no viewer yet**, where A7 says it does: only a run of the session can hold one, and the read
    waits for its run. The bound A7 counts by is kept all the same: of one entry the reads of at most `max_viewers`
    viewers wait, `waiting_reads` of each, whichever of a person's instances ask; the next is shed as `reads-waiting`.
52. **`no-viewer` is `NotFound`, and `viewers-full` is `Unavailable` told at once.** An instance that acts for nobody is
    told so as its request is received, since no session could answer it otherwise. A full set of viewers is told from the
    run that read it, and not lost to be carried again as what is shed is: a place is free when a hold lapses, which is
    `read_hold_ms` away and not the time of one exchange.
53. **The kinds of a viewer are a set, and a viewer of one is a pair.** Two views that name the same kinds have the same
    viewers, however each writes them, so one passes its rows on to the other; two that name others do not, though the
    kinds of one be among the other's. The circuit holds a viewer as the place of its kind and its identity, which a
    host makes by the kind's name (`<View>Viewer::of`), so no viewer of a kind the view does not name is ever held.
54. **`anonymous: single` is refused under `viewer: principal`.** A2 gives it to a gate, which quotes it for a request
    that brought no credential. The server's own word of who asks is a proof, a proof has an issuer, and none makes one
    of nobody, so the kind would never be read: a view that names it is listed for the gates that quote it (item 57). A person
    whose issuer is none of `kinds:` is answered `no-viewer`, as one who acts for nobody is.
55. **A viewer of the model is a kind and an identity, told by one number.** The model asked every relation of the integer
    a viewer was, so where a text names a viewer no tuple was ever of it, and the statement of two runs held of nothing a
    viewer reads. A number is now a kind and an identity, a text by its place among those the machine may hold and one
    it never meets, and a view of one kind whose identities are integers is judged as it was. The kinds and the texts
    multiply the viewers a run goes through: `kind_desk` has two for each text its document writes. An identity a machine
    computes, by a sum or by a join of texts, is judged only where it is one of those kept, as it was before.
56. **A quote is two entries of the envelope**, the subject (key 23) and the issuer that vouches for it (key 24), beside
    `source` and `instance`, which stay the gate's. A subject with no issuer names a kind of one principal; an issuer
    with no subject names nobody and is refused as every quote that is not taken. An entry of a CBOR codec has a key to
    255 for it: the bound of 23 kept a head to one byte, and the envelope had one such key left.
57. **The one principal of a kind written `single` is named `0`**, which is a text and the spelling of an unsigned
    integer, so a tuple names it whatever its `subject_id` is of. The gate quotes the kind alone, and the server
    supplies the name. A kind of several principals quoted with no issuer is no viewer.
58. **A quote is taken where the deployment lists it and refused everywhere else**, where the envelope arrives and before
    anything of it is taken in: a request of a pool that is no read is answered `Unimplemented`, a read whose view
    has no viewer, or one who is not quoted, `no-viewer`, and an event, or anything a router that keeps no pool is
    sent, is dropped and told to the host. Taken in without its quote, any of them would be done for the gate, whose
    rights are others (the confused deputy, Hardy 1988). A binding of a gate is `https`, whose requests are signed,
    so its router quotes over no other.
59. **The host says whom a request is asked for**, one request at a time (`endpoint::Quoter`, `Router::invoke_quoting`):
    the credential is judged by the host, so nothing a document writes or is told quotes anybody. A request the host
    can name nobody for is not sent.
60. **What waits behind a read of a gate is what it asked for the same principal** (A7): a gate asks for all its clients
    from one instance, so to hold its later requests back by the instance would let one client's read hold back every
    client's. What the gate sends for itself keeps an order of its own.
61. **No audit row names a quote, since a read makes none**, where A1 says one does. A row is written by the run that
    did what it records (ADR 0116, D7), and a read runs no macrostep and writes nothing (item 40). The pool's metrics
    count a read as any request, and a gate that must answer for whom it asked logs it, as A6 leaves it. The principal
    who acts in a quoted role is therefore not carried: nothing would write it down.
62. **`by:` is the audience of a quote**, and its machines are held to what an audience's are (open, joined by a binding
    of each side) and to a binding whose two sides sign. No person is proved to the server on it and none is asked for:
    a quote is the machine's word, so `receipt: durable` and an identity provider, which a person's proof needs, are
    not. A machine of the deployment that `by:` does not list is answered `Unimplemented` for the request, as every
    machine outside an audience is, whether or not it quotes.
63. **A view of persons that a gate quotes names the one kind `person`** in `kinds:`, though the view names no kind. The
    server's own word has one issuer a machine, its identity provider's; a gate may know several, so the entry says
    whose subjects the view's persons are. A view of instances is read for nobody quoted: an instance is who sends.
64. **A relation that shows rows is one of one type of object** (ADR 0151, D5): a `<sce:visible>` names the relation
    alone, so A5 calls the product's own `holder`, where it was `reader` beside the asset's.
65. **A gate's binding needs no `receipt: durable`**: a read leaves nothing to receive twice. Where it is durable, for
    what else the gate sends, the server is proved the persons its instances act for as well (ADR 0116, D10), and asks
    `members.person` of a gate that acts for none. A deployment has no word yet for an open machine of nobody.

Step 6, the reads in the session's order and a document's read (2026-12-31):

66. **The tests of step 6 stand in two places.** What a machine answers is the library's to say
    (`backends/rust/scenarios/src/pages.rs`), a test each of `backends/rust/scenarios/tests/view.rs` natively and run by
    name on wasm32. The read that waits is native alone, in
    `backends/rust/tests/tests/a_read_waits_until_its_session_has_followed_that_far.rs`: the waiting is the pool's and not
    the machine's, and the pool commits by the host's clock, which wasm32 has none of.
67. **A document's read is a statement.** A page is a composed value, which no expression makes: it is taken whole, as the
    record an algorithm returns is, so `events.page(...)` is the whole `expr` of an `<assign>` to a variable of the page
    record, and anywhere else it is `view/read-mismatch`. `after` is `null` or a place that holds the record, for the same
    reason. The read is total, as D6 says; what may fail is the value of an argument, a text past its parameter's bound,
    which writes nothing and raises `error.execution`, as its store into a variable would. The certification (ADR 0151,
    D10) reads the page out of the view's tables.

## Measured

On Rust, 2026-12-27, a debug build on one machine shared with other work; bytes are counted by the allocator the
program was given, and are of the build, not of the machine. The table is a map of rows of three numbers and a name of
20 octets, 127 bytes a row in the map itself; the view selects the key, the name and the time of the rows of one
environment, the newest first, and in its second form through a join with a table that says which rows are shown.

| Bytes a row, beside the map | The view | Over the join |
|---|---|---|
| The circuit, no viewer held | 398 | 398 |
| One viewer | 642 | 1 166 |
| Two viewers | 886 | 1 933 |
| Ten viewers | 2 838 | 8 075 |
| Each viewer more | 244 | 767 |

- **They are the same a row at 10 000, 100 000 and 1 000 000 rows.** The rows of two and of ten viewers were measured at
  100 000. A hundred viewers who each read 1 000 000 rows would hold 24 GB of the first view, computed and not
  measured: a view keyed by a person that shows every row is the one whose `max_viewers` a deployment sets by this sum.
- **A row is held once in the index.** It was first held beside its place, the columns of the order written again, for
  224 bytes a row more. The index holds the row alone and compares it by its own columns, the order keys the build
  prints.
- **Counts:** a page of 100 rows reads 103, a change reads 5 and writes 6 (over the join 8 and 8), at each size.
- **Times, which no test holds:** at 1 000 000 rows a page takes 86 microseconds at a place not read before and 43 at one
  just read, the median of 200; a change 22. At 100 000 rows a change takes 13, 28 and 150 with one, two and ten viewers.
- **A viewer who comes pays once, and leaves something to pay.** Taking in 1 000 000 rows took 12 s, and held 1 155 bytes
  a row at the most, since the change of all its rows is made whole before the index takes it. The first request for
  4 KB after it, which touches nothing of the view, then took 337 ms, and the first page 90 ms. The cause is the
  allocator of glibc: with its fast bins off (`glibc.malloc.mxfast=0`) the same request took 1.2 ms and the first page
  3.3 ms, so what they put off is the joining of the pieces that change freed. It is paid once for each viewer that
  comes, by whoever asks next, and not by each read. Giving a viewer its rows in portions of a bound would leave little
  to join and hold less at once; it is an item of its own.

## Amendment of 2026-12-27: whose a read is, and what a request reaches

Accepted on 2026-12-27 by the main session, to which the owner has delegated the decisions of this line, after the
deployment it is written for held its own cases to it. Step 6 builds it, "everyone" (A3) before
`readable:`; what of it is built stands under "Decided while building", from item 25 on.

Written before step 6 builds `readable:`, for a deployment whose readers are not persons alone: a server is asked by a
gate that judged the caller's credential itself, and the caller is a user, a license, a product, an environment, or
nobody the gate knows. It says from what the viewer of a read is taken, who may state it, how a view says two different
separations of its rows, and how a row every viewer may read is kept once. It amends D7 ("For whom"), D4 and D5 (a page
of a view with a viewer is a merge of two runs, A3) and, of ADR 0151, D5 and D6 (`everyone`, `of=`); ADR 0116 D4's quote
is its base.

### A1. The viewer is a principal the server was told by one who may say it

A reader is told apart by what Lampson, Abadi, Burrows and Wobber (1992) call the principal of a channel: what the
server believes of the link the request came on. There are two such beliefs and a deployment names one for each entry
of `readable:`:

| `viewer:` | Whose word | For whom |
|---|---|---|
| `principal` | the server's own: the delegation of the incarnation that asks (ADR 0116 D2), a proof bound to its key | a client that dials the server itself |
| `quoted`, with `by: [<machine>, ...]` | the machine that asks, which judged the credential and quotes the principal (ADR 0116 D4; "the gate quoting the user") | a gate in front of clients the server never meets |

- **What stops a client from stating another's.** The viewer is read from neither a field of the request nor a
  parameter of the view, so nothing a client writes in one names it. A quote is a part of the envelope and stands under
  the signature of the instance that sent it (§22.9); the edge takes one from the machines `by:` lists, over a binding
  under `authenticator: key` with `sign:` and `verify:`, and refuses any other request that carries one. A client
  holds no key of the gate. A deployment that lists a machine and gives its binding no key is refused where it is read
  (`view/readable-mismatch`).
- **What remains trusted, and how far.** A gate can quote any principal of the kinds it is listed for: that is what
  being the gate means, and no protocol takes it away while the credential is judged there. The deployment therefore
  states which kinds each gate may quote (A2), and the audit row names the machine that quoted beside the principal
  (ADR 0116 D7), so a wrong quote is a gate's and is seen as one.
- **A read of nobody is refused.** A request with no principal, or a quote where `principal` is stated, is answered by
  the error reply `no-viewer` (D7), never by the page of a default principal (Saltzer and Schroeder 1975).
- This is the landing that lists a quote, which open question 2 of ADR 0116 waits for. It lists quotes for a read
  alone: `sce:on-behalf` in a document stays refused.

### A2. A principal has a kind, and the kind is part of who it is

A relation tuple's subject is already a pair, `subject_type:subject_id` (ADR 0151 D5). A viewer is given the same pair:

- `<sce:viewer of="principal" kinds="user license product environment staff anonymous"/>` declares a viewer of any of
  the kinds it names; `of="person"` stays as it is, the one kind `person`. The filter compares the kind and the
  identity, so the license 7 is never the user 7, and a viewer held counts once in `max_viewers` whatever its kind.
- **The kind is of the principal and not of its credential.** Every token of the product 5 is the one viewer
  `product:5`, and a license's token and its key are the one viewer `license:7`: what a credential may do is judged
  before the read, and what its principal may see is judged by the read. Tokens as kinds would keep one copy of a
  product's rows for each of its tokens.
- The deployment gives each kind the issuer that vouches for it, one to one: `kinds: { user: "https://id.example" }`.
  A subject is unique within its issuer alone (OpenID Connect Core 1.0, section 2), so two issuers under one kind are
  refused, and so are a kind the view does not declare and one the entry leaves out.
- The identity is the subject as its issuer wrote it, read into the type of the tuples' `subject_id`: a text as it is,
  an unsigned integer where the subject is its one decimal spelling. One that does not fit is answered `no-viewer`:
  neither cut nor folded, it would name another principal.
- **`anonymous` is a kind with one principal in it**, written `anonymous: single` in `kinds:` in place of an issuer.
  The gate quotes it for a request that brought no credential, so every such request is one viewer. It is a statement
  of the gate's and not the lack of one: a request that quotes nobody is still answered `no-viewer` (A1).

### A3. A row every viewer may read is said once, and kept once

**Said.** `everyone` is a subject a tuple may name, `product:5#holder@everyone` (Zanzibar's `user:*`): whoever the
viewer is, and of whatever kind, it stands in that relation. The tuple's `subject_type` is `everyone`, its
`subject_id` the zero or the empty text of its type, its `subject_relation` empty.

- A relation takes such a tuple only where its `<sce:direct everyone="true"/>` says so, as a schema of relations types
  its subjects; to any other relation the tuple derives nothing. So which relations may hold for everyone is known
  before any tuple is, and it is a union's member like any other: `everyone` passes through `<sce:computed>` and
  `<sce:through>`, and the releases of an open product are open without a tuple of their own.
- Under a `<sce:but-not>` or a `<sce:all>` a relation that may hold for everyone is refused
  (`generate/unsupported-feature`). "Everyone but the banned" is a set with no finite list of members, and is a
  decision of its own.
- A table declared `public="true"` is one whose every row everyone may read. It is the same case.

**Kept.** The lifted plan keeps its rows by viewer (ADR 0151 D6), so today a row a million viewers may read is kept once
for each of them that is held. The partition of the rows gains one member, `everyone`, beside the viewers held:

- **A row stands for everyone or for viewers, and never for both.** The filter enters a row everyone may read under
  `everyone` alone, whoever else its tuples name. When the first tuple makes it so, the row leaves every viewer that
  held it and enters `everyone`, and the way back is the reverse: one change of the row, in one step, at the cost of
  the viewers held that its own tuples name.
- **An operator that treats each row alone keeps the parts apart**: a selection, a projection, an inner join and an
  order. A join of a row of `everyone` with one of `everyone` stands for everyone; of either with a viewer's row, for
  that viewer. Each result row comes of one row of each table, so it too is of `everyone` or of viewers and not both.
- **An operator that reads several rows at once does not**: a group, a nest, a left join (the lack of a match is the
  lack of any match) and a cut. Before one of these the rows of `everyone` are handed to each viewer held, as they are
  today. A list is a projection, joins and an order, which is where the size is; a count by group is small. The
  report of the build says of such a view that it copies the rows of `everyone` for each viewer, which operator does,
  and at most how many (`max_viewers` times the bound of the rows that operator reads): an author learns it there and
  not from the memory of a server.
- **A page is the merge of two runs**: the viewer's and everyone's, each found by its own descents in the one index,
  within the same binding, seek bounds and `after`. The runs have no row in common and one order, total over both, so:
  the page is the first `limit` rows of the merge; `total` is the sum of the two counts, and counts no row twice;
  `next` is the seek key of the last row shown wherever either run has a row left, and is a place in that one order, so
  the next read seeks both runs after it. A row that changes parts between two reads keeps its seek key, so a walk
  reads it once (T4). A read costs the descents of two runs in place of one, and at most twice the rows it shows.

A reader that does not want `total` is given it all the same. The two ends of a run are found to know where the page
stops, so the count is their difference; a read of a first page spends nothing on it, and a later page one descent of
each run. An answer without it would be a second shape of the page's record for that.

The counted index and its contracts (D9) are as they were: a run of it is still found by its seeks and its ranks. What
is new to prove is the merge (the first `n` of the merge of two sorted sequences with no key in common are the first
`n` of their sorted union) and, beside T1, that each viewer's rows are those of its own part and of `everyone`.

An anonymous viewer, whom few tuples or none name, then costs its place in `max_viewers` and no row.

### A4. What a principal is related to is a relation; what a request is made in is a parameter

Two rules separate the rows of such a deployment, and they are not of one sort.

- **The principal's relation to the row** (it owns it, is attached to it, is its product, owns its group, administers
  its environment) is a relation of ADR 0151 D5: one relation of the row's object, its members united.
- **The reach of the environment the request is made in** (an isolated one shows its own rows; a shared one its own
  and, to read, the global ones; a global request the global ones alone) is not a function of the principal: one
  administrator reads in one environment now and in another next, and is to be shown each apart. A relation alone would
  show the union of both. It is the level a subject runs at, below its clearance (Bell and LaPadula 1973; a session's
  active roles, Sandhu, Coyne, Feinstein and Youman 1996), and the read supplies it: a parameter.

So the answer to "one relation or two" is one relation of the row, and a parameter with a relation of its own:

- `reaches` is a public table: one row for each environment and each environment it shows. Which environment shows
  which is not a secret, and joined on it a row everyone may read stays everyone's.
- **A parameter may state who may name a value**: a `<sce:visible relations relation/>` within the `<sce:param>`, whose
  object is the value itself. The viewer who does not stand in the relation to it is shown no row, `total` 0, which
  tells it nothing (ADR 0151, open question 4). It is asked once for a read, of the relations' own facts, and no row
  carries it: a filter of the `reaches` rows by `actor` would say the same, and would make every joined row a
  viewer's own.
- **A value the viewer may not name and a value nothing is of are one answer**, in content and in work: the relation
  is asked of either, and the same descents are made and counted, their rows neither shown nor counted where it does
  not hold. A read that stopped at the relation would tell by its work that the environment exists.

A row is shown where the viewer stands in the relation to it **and** in the relation `actor` to the environment the
request names **and** that environment reaches the row's. A client may state any environment; the gate need not check
it, and is not trusted to.

"To read" is all a view says. Who may change a global row is a guard of the machine that decides the change.

### A5. One view worked

`reaches` holds `(e, e)` for every environment and `(e, global)` for a shared one.

```xml
<scxml sce:kind="view" name="assets_in">
  <sce:viewer of="principal" kinds="user license product environment staff anonymous"/>
  <sce:param name="environment" type="uint64">
    <sce:visible relations="Access" relation="actor"/>
  </sce:param>
  <sce:table name="assets" type="map&lt;uint64, record:Asset&gt;[assets_max=1000000]">
    <sce:visible relations="Access" relation="reader" object="key" at="row.relations_at"/>
  </sce:table>
  <sce:table name="reaches" type="map&lt;uint64, record:Reach&gt;[reaches_max=2000]" public="true"/>
  <sce:query>
    <sce:from table="assets" as="a"/>
    <sce:join table="reaches" as="r" on="r.row.shows === a.row.environment"/>
    <sce:where cond="r.row.environment === $environment"/>
    <sce:select>
      <sce:field name="id" expr="a.key"/>
      <sce:field name="reach" expr="r.key"/>
      <sce:field name="name" expr="a.row.name"/>
      <sce:field name="created" expr="a.row.created"/>
    </sce:select>
    <sce:order by="created desc"/>
  </sce:query>
  <sce:result type="record:AssetLine" key="id reach" bound="assets_page=100"/>
  <sce:page type="record:AssetPage" after="record:AssetAfter"/>
</scxml>
```

```xml
<sce:relation name="reader" object="asset">
  <sce:direct everyone="true"/>                             <!-- its owner, who is attached to it, or everyone -->
  <sce:through relation="product" then="holder"/>           <!-- its product, and whoever reads an open one -->
  <sce:through relation="group" then="owner"/>              <!-- the owners of its group -->
  <sce:through relation="environment" then="steward"/>      <!-- who administers its environment -->
</sce:relation>
<sce:relation name="holder" object="product">
  <sce:direct everyone="true"/>
</sce:relation>
<sce:relation name="steward" object="environment">
  <sce:direct subjects="environment#admin"/>                <!-- of a shared one, over the global one, to read -->
  <sce:computed relation="admin"/>
</sce:relation>
<sce:relation name="actor" object="environment">
  <sce:direct everyone="true"/>
  <sce:computed relation="admin"/>
</sce:relation>
```

```yaml
readable:
  - value: assets_in
    event: service.request.list.assets
    audience: viewer
    viewer: quoted
    by: [gate]
    kinds:
      user: "https://id.example"
      license: "urn:gate:license"
      product: "urn:gate:product"
      environment: "urn:gate:environment"
      staff: "urn:gate:staff"
      anonymous: single
    max_viewers: 500
    read_hold_ms: 60000
```

`product`, `group` and `environment` of an asset, `owner` of a group and `admin` of an environment are relations of
`<sce:direct/>`, left out here. With the environments 0 (global), 1 (shared) and 2 (isolated), an asset in each, the
asset of 1 of product 5, and a second asset of 0 that everyone may read:

| Who asks, in which environment | Its tuples | What it is shown |
|---|---|---|
| `user:7`, who owns the asset of 1 and one in 2, in 1 | `asset#reader@user:7` for each, `environment:1#actor` | the one in 1, and the open one of 0 |
| the same user, in 2 | the same: no `actor` of 2 | none, `total` 0 |
| `license:7`, attached to the asset of 1, in 1 | `asset#reader@license:7`, `environment:1#actor` | the one in 1, and the open one of 0 |
| `product:5` by any of its tokens, in 1 | `product:5#holder@product:5`, `environment:1#actor` | the one in 1, and the open one of 0 |
| `anonymous`, in 1, open to everyone | `environment:1#actor@everyone` | the open one of 0 |
| `staff:1`, who administers 1, in 1 | `environment:1#admin@staff:1`, `environment:0#steward@environment:1#admin` | those of 1 and of 0, the open one once |
| `staff:2`, in 2 | `environment:2#admin@staff:2` | those of 2 |
| `staff:0`, in 0 | `environment:0#admin@staff:0` | those of 0 |
| `user:9` quoted by a machine `by:` does not list | | refused at the edge |

The key of the result holds `reach` because the build infers a key from the keys of the joined tables; within one
environment `id` alone is unique, and nothing turns on it.

### A6. What it costs

- A row everyone may read is kept once for each environment that reaches it, however many viewers are held. Any other
  is kept once for each viewer held that its tuples name, and for each environment that reaches it.
- **Who is shown every row of an environment costs, while held, as many rows as the environment has.** Ten
  administrators held at once keep ten copies of its index. The remedy the literature has is to hold the role and not
  the person (Lampson et al., "`A as R`"): the gate quotes `staff:1`, and every administrator of 1 is one viewer. It
  needs no mechanism but A1 and A2, and it is what a deployment of this size does.
- **A role quoted names no person**, and the audit row of such a read names the role. A quote may carry beside it the
  principal who acts in the role (the `A` of `A as R`), which the server writes into the audit row and into nothing
  else: the view, its filter and `max_viewers` read the role alone, so a page never depends on who of the role asked.
  It is optional: a gate that logs each request with the person has the record already.

### A7. A read that waits

Under `position_from:` a read waits in its session's inbox, as every request does (ADR 0116, "Decided while landing
step 5", item 10), and is counted by `sessions.max_inbox`: the one past it is shed as any envelope past it is, answered
`Unavailable`, and carried again by its client. Two things change for a read, both because the session of a read model
is one for the whole deployment (ADR 0151 D9). An envelope that waits holds back the later ones behind it, so one
client's read of a position not yet followed would hold back every client's. What must follow a waiting read is only
what the same instance, and the same quoted principal, sent after it: the rest pass it.

- **Why they may.** Two inputs may change places where one of them changes nothing the other reads. A read changes
  nothing the session has: the circuit's `page` borrows it shared (`&self`), and so does the observer's
  `view_<name>`, so the compiler refuses a read that writes the session, and the host hands a read no other borrow. The
  one thing changed for a read is the set of viewers held, before it and by the host: it adds to the circuit's derived
  state, which no input reads and no save holds. An input that passes a waiting read is then answered as it would have
  been had the read come after it, which is the order the answers tell.
- **How many wait.** `waiting_reads`, written beside `readable:`'s other bounds wherever the machine names a
  `position_from:`, with no default: how many reads of one principal wait at once. The one past it is answered
  `Unavailable` with the reason `reads-waiting`, and its client carries it again. A waiting read holds its viewer, so at
  most `max_viewers` times `waiting_reads` wait of one entry, and a deployment whose `sessions.max_inbox` is not above
  the sum of these over its entries is refused where it is read (`view/readable-mismatch`): no number of reads that wait
  fills the inbox the machine's other inputs need.

### A8. What is refused, and what is tested

`view/readable-mismatch` also names: `viewer:` left out or given beside a view without one; `quoted` without `by:` or
`by:` without `quoted`; a machine in `by:` that is none of the deployment's, or whose binding proves no key; and a
`kinds:` that is not the view's. The tests of step 6 hold each row of A5's table over a server, and beside them: a
request whose data states another principal, a quote from a machine not listed, a quote altered after it was signed, a
forged `after` of another viewer's row, a token and a user of one number, and a read that waits while another client's
is answered. Over the circuit they hold A3: random tuples of `everyone` put and taken among the others, each viewer's
page equal to the reference's, which reads a table whole for each viewer and keeps no part; a walk across a row's
change of part; and the count of rows held, which a new anonymous viewer does not move.

## Amendment of 2026-12-31: a page of the rows whose JSON value has the members a read names

- Status: the facility is approved by the owner as a consumer's request, and its shape was agreed with the consumer
  before this text: the first level alone, at most 8 members a read, `{}` for every row, no `total`, and a bound on the
  work of a read that may leave a page short of rows. What the text decides beside that is which list a read takes
  (B2), that the author states the bound (`examines`), and what is kept (B3). Its steps (B7) are
  built: the document is read and planned, T4 is proved of its walks, the reference evaluator, the generated cases and
  the Rust circuit answer its pages, a machine reads them by a statement and answers its clients with them, and the
  model compares them. The measurement of step 4 is in B8.
- Amends: D2 (a third form of conjunct), D4 (what the page record declares, and what `next` says), D5 (what is kept,
  what a change costs and what a read promises), D9 (the reference, T4 and the model) and D11 (what the codes name
  beside). ADR 0163's amendment of 2026-12-25 made the value (`json_object[B, depth D, members K]`) and
  `docs/formal/Values.tla` the operator (`JsonContains`).

A row may hold an object whose shape no schema states: the labels of a thing, chosen by whoever put it. A reader asks
for the rows that have some of them. That is neither a lookup nor a seek of a column, since the names asked for are
the reader's and there are as many columns as names. It is answered by the index of the other kind the field knows,
the inverted one: from each member to the rows that have it (Zobel and Moffat 2006).

### B1. The form

A conjunct `contains(col, $p)`, where `col` is a column of a relation in scope whose type is a `json_object` and
`$p` a parameter whose type is one too:

```xml
<sce:param name="environment" type="uint64"/>
<sce:param name="labels" type="json_object[1024, depth 1, members 8]"/>
<sce:table name="entries" type="map&lt;uint64, record:Entry&gt;[entries_max=100000]"/>
<sce:query>
  <sce:from table="entries" as="e"/>
  <sce:where cond="e.row.environment === $environment &amp;&amp; contains(e.row.labels, $labels)"/>
  ...
</sce:query>
<sce:result type="record:EntryLine" key="id" bound="entry_page=100"/>
<sce:page type="record:EntryPage" after="record:EntryAfter" examines="entries_examined=1000"/>
```

- **What it means.** A row is kept where its object has each member of `$p`, by name and with the same canonical text
  (ADR 0163, A2 of the amendment). So `{}` keeps every row; the order of members and the spelling of a number or a
  text do not matter; a member that is `null` is a member and not the lack of one; and a member that is an object or
  a list is compared whole. Nothing is matched below the first level: `{"a":{"b":1}}` contains neither `{"b":1}` nor
  `{"a":{}}`. It is `JsonContains` of the model, and `member()` of the language says the same of one name.
- **`$p` has at most 8 members**, the `K` of its type (`view/parameter-type-mismatch` past it), and a depth no greater
  than its column's, since a deeper member is one of no row. Its bytes are what its author gives it.
- **The column is there.** An `optional` one, the right side of a `left` join among them, is refused
  (`view/parameter-not-keyed`): whether a row without an object has every member of `{}` is a question with two
  answers, and no document needs either.
- **It stands before no group.** The operators after the conjunct carry the column from one row to one row: a join, a
  selection, a projection and the order. A `<sce:group>` or a nest after it makes one row of several, whose object is
  of none of them, and is refused (`view/parameter-not-keyed`). An object is no key of a group already.
- **A statement of a statechart gives `$p` the object a place holds** (D6): a field of its event or a variable, of
  bounds no larger than the parameter's and read through no index, since nothing in a document writes one (ADR 0163, A1
  of the amendment). A request of a `readable:` view declares `$p` as a field of its type (D7).
- **One in a view.** A second `contains` is refused by the same code. Two objects of a row searched at once is one
  search over the members of both, and nobody asked for it.

### B2. The page

- **The record declares `rows` and `next`, and no `total`** (`view/page-mismatch` where it does). The count of the rows
  that have several members is the size of an intersection, which no index of single members knows without reading it.
  A count of the rows with one member is known; a record whose `total` is there or not by what was asked would say
  two things by one field.
- **`examines` states the most rows a read looks at**, a bound by name like any other, with no default. It is written
  exactly where the view has a `contains` (`view/page-mismatch` otherwise).
- **What a read answers.** Let `Q[a]` be D3's, the `contains` in place, and `Q'[a]` the same without the `contains`. For
  each member `m` of `$p`, let `L(m)` be the rows of `Q'[a]` after `after` that have it, in the order; for `{}` there
  is one list, all the rows of `Q'[a]` after `after`. The read takes the shortest list, of two as short the one whose
  member's name is first by its bytes, and looks at its rows from the first on. It shows those that are of `Q[a]`, and
  stops when it has shown `min(limit, bound)`, when it has looked at `examines` rows, or at the end of the list.
  `next` is the seek key of the last row it looked at, where the list has a row after it, and absent otherwise.
- **So a page may show fewer rows than were asked for, or none, and still have a `next`.** Only an absent `next` ends a
  walk. A client that shows a screen of 20 reads until it has 20 or until `next` is absent.
- **Every row not after `next` is decided**: a row of `Q[a]` that stands after `after` and is not shown stands after
  `next`, since a row of `Q[a]` is in every list, the one that was read among them. This is D4's rule of a walk, and T4
  holds of it word for word: the lists of two reads may be of two members, and each read decides the rows up to its
  own `next`.
- **A `limit` of 0** shows nothing and has no `next`, as D4 says. Without a `total` it asks nothing.
- **What `next` tells.** It may be the seek key of a row that is not shown. The row is of `Q'[a]` of the same viewer,
  one that reader is shown by asking `{}`, so `next` tells a viewer of no row it may not read, which is what D8 asks.
  Which list was the shortest is a function of the viewer's own rows as well.

### B3. What is kept

- **For each member that some row has, the rows that have it, in the order of the view.** Each such list is an ordered,
  counted index of the arrangement's own kind and by the same keys (viewer, lookups, seek key). So the rows of one
  member in one binding are one run of its list, found by the same descents, and their count is the difference of two
  ranks: which list is the shortest is known before a row of it is read.
- **A row is held once** and the lists hold a reference to it. The text of a member is held once for all the rows that
  have it. Beside its columns a row keeps which members it has, so whether it has the others that were asked for is
  read from the row itself. The object is not kept for the search: where the result shows it, it is a column like
  another, and where it does not, the row is without it.
- **The index of the order without the members stays**, and is the list of `{}`.
- **Its bound** is a term of the plan (ADR 0151 D8): the arrangement's rows times `K` references, and at most as many
  members. The report of the build says it, with `max_viewers` where the view has a viewer.
- **The rows of everyone** (A3) stand in the lists as they stand in the arrangement: a list is read as the merge of two
  runs, and its count is the sum of theirs.
- It is derived and not saved, as the arrangement is.

### B4. What it costs

- **A change** costs, beside what D5 says, one descent for each member the row loses and each it gains, and one for
  each it keeps, in whose list the row as it is now takes the place of the row as it was; a row that moves in the order
  leaves and enters the list of each of its members. So at most `2 K` descents, whatever the tables hold.
- **A read** costs at most three descents for each member asked for in each of the two runs, 48 for 8 members of a
  viewer beside everyone, and at most `examines` rows looked at. (Three where the view has at most one seek bound at
  each end; one more for each bound beside those.) It makes the descents of every list, also where one of them has no
  row, so its cost says no more of the lists than its page does. Beside everyone's rows it reads, in each part of the
  list it takes, at most as many rows again, as a page of any view does (A3). **This is weaker than the promise D5 makes of a page of
  any other view**: the rows looked at are not the rows shown. A read of one member looks at the rows it shows. A read
  of several looks as well at rows that have the rarest of them and not the others.
- **The worst case is a walk, not a read**: two members that many rows have and few have both. The walk looks at every
  row of the shorter list, in reads of `examines` rows each. A deployment that asks such a pair often declares one of
  the two as a column and looks it up.

### B5. The reference, the proof and the model

- The reference evaluator computes B2's sentences by filters over `Q'[a]`, and keeps no list.
- T4 is proved again for B2's page. Its two facts become: the rows of a list are in the order, which is total; and a
  read whose `limit` and `examines` are at least 1 decides a row while its list has one, so a walk over unchanged
  tables ends.
- The model's page gains the member lists, by `JsonContains` of an object of one member (`VwSearchPage` of
  `docs/formal/View.tla`). The objects a page is asked with are made of the members the rows have, which the
  exploration names (ADR 0163, V5), and of one member no row has: none is lost by it, since a member no row has is a
  list of no row, whatever it is and whatever stands beside it. So the bounds of `$p` in bytes and levels refuse none
  of them, and a statement that holds of all of them holds of those a document may ask.
- The cases of the kit draw objects of few names and values, so that lists meet, and hold `{}`, `null`, nested members
  and a number spelled two ways.

### B6. Alternatives rejected

- **Read the rows of the binding and keep those that match.** It keeps nothing beside the arrangement and stops at the
  same bound. A rare member of a large binding then costs as many reads as the binding has portions of `examines`
  rows, all but one of them empty: the case the reader asks most.
- **Read all the lists together, each sought to where the others stand** (Demaine, López-Ortiz and Munro 2000; the
  leapfrog join of Veldhuizen 2014). It is the better algorithm for lists that seldom meet, and is worst-case optimal.
  Which rows it looked at, and so `next` and where a page is cut, would be a property of its steps, which the
  reference, the proof and the model would each have to repeat. The shortest list says it in one sentence, and the
  bound holds a read either way. If a measurement shows that walks of several common members are what a consumer
  waits for, this is the change to make.
- **A table of the members, joined.** A document can write it today, a row for each member, and look one member up.
  Eight would be eight joins with eight parameters, of a number fixed by the document, and the author would keep the
  table.
- **A column for each name, declared.** That is a lookup (D2), and is right where the names are known.
- **Containment at every depth**, as a database's operator of this name has it. Each level would multiply the members
  kept, and nobody asked for it.

### B7. Order of work

1. This record.
2. The reader and the plan: the form of B1, `examines`, the page record without `total`, and the refusals; the reference
   evaluator, the command's arguments and the generated cases; T4.
3. The Rust lane: the lists (B3), the read, and the counts of B4 held by a test. The `ViewWork` of a read of one member
   is the same with 10 000 and with 20 000 rows that lack it; a read of two members never looks past `examines` rows;
   and a change makes as many descents as the members it moves.
4. The machine: a page read by an expression and by `readable:` with an object among its values, natively and on
   `wasm32-unknown-unknown`; and the measurement of what a member costs in bytes and a change in time.
5. The model's page.
6. `SCE_FORGE.md` §4.13, `docs/SCE_ACCEPTED_SUBSET.md` §2.15, `docs/SCE_SERVER_DEPLOY.md` and the migration entry, each
   with the step that moves it.

### B8. Measured

One view of 10 000 and of 100 000 rows of one viewer, read by pages of 100 with `examines` 1000, once as it is and once
searched by the members of an object, over a debug build (the test profile, `opt-level` 1), bytes counted by the
allocator, times the middle and the most of 200. The program that measured is not kept: a time is of one machine, and
the counts B7 names are held by the tests of step 3.

- **A row costs** 160 bytes without a search and 224 with one, before it has a member.
- **A member costs** 49 bytes in a row that shares it with others, whether the row has 8 or 32 of them, and 166 where no
  other row has it: a list of one row holds its own text and its own run. So 10 000 rows of 8 shared members keep
  6.2 MB where the same view without the search keeps 1.6 MB, and 15.5 MB where no two rows share one.
- **A change** of a row that moves reads the index at 2 places without a member, 18 with 8 and 66 with 32: `2 + 2 K`, as
  B4 says. With 10 000 rows it takes 2 µs without a member, 11 to 19 µs with 8 and 20 µs with 32; with 100 000 rows
  4, 19 to 36 and 51 µs.
- **A read** of one member that 100 rows have makes 102 reads, and one of 8 such members 116, with 10 000 rows and with
  100 000, in 7 and 20 µs. A read of two members that no row has together looks at `examines` rows and no more, 1004
  reads in 8 µs with 10 000 rows and 17 µs with 100 000.

A change therefore pays for each member of the row whether or not anyone asks for it, and a view whose rows have many
members nobody reads by is better given a column for the few that are (B6).

## Sources

ISO/IEC 9075-2:2016 (SQL Part 2: Foundation; dynamic parameters); McSherry, Lattuada, Schwarzkopf and Roscoe 2020
("Shared Arrangements: practical inter-query sharing for streaming dataflows", VLDB); Gjengset, Schwarzkopf, Behrens,
Araujo, Ek, Kohler, Kaashoek and Morris 2018 ("Noria: dynamic, partially-stateful data-flow for high-performance web
applications", OSDI); Levy, Mumick and Sagiv 1994 ("Query optimization by predicate move-around", VLDB); Selinger,
Astrahan, Chamberlin, Lorie and Price 1979 ("Access path selection in a relational database management system",
SIGMOD); Winand 2012 (*SQL Performance Explained*, and its web edition "Use The Index, Luke", chapters 2 and 7, "Paging
Through Results"); Cormen, Leiserson, Rivest and Stein 2009 (*Introduction to Algorithms*, third edition, chapter 14);
Nievergelt and Reingold 1973 ("Binary search trees of bounded balance", SIAM Journal on Computing 2); Adams 1993
("Efficient sets: a balancing act", Journal of Functional Programming 3); Hirai and Yamamoto 2011 ("Balancing
weight-balanced trees", Journal of Functional Programming 21); Lampson, Abadi, Burrows and Wobber 1992
("Authentication in Distributed Systems: Theory and Practice", ACM Transactions on Computer Systems 10); Bell and
LaPadula 1973 ("Secure Computer Systems: Mathematical Foundations", MITRE MTR-2547); Sandhu, Coyne, Feinstein and
Youman 1996 ("Role-Based Access Control Models", IEEE Computer 29); Saltzer and Schroeder 1975 ("The Protection of
Information in Computer Systems", Proceedings of the IEEE 63); Hardy 1988 ("The Confused Deputy: (or why capabilities
might have been invented)", ACM SIGOPS Operating Systems Review 22); Zobel and Moffat 2006 ("Inverted files for text
search engines", ACM Computing Surveys 38); Demaine, López-Ortiz and Munro 2000 ("Adaptive set intersections, unions,
and differences", SODA); Veldhuizen 2014 ("Leapfrog Triejoin: a simple, worst-case optimal join algorithm", ICDT).
They are cited from the texts as known and were not read again for this record; the passages D3, D4 and D5 rest on
(the commutation of a selection with a join and a grouping, the seek method's statement of stability, the rank in an
augmented tree) are to be checked against the texts in the step that builds each.
