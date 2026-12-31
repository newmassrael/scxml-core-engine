# ADR 0223 — A record's field takes a composed value whole from a variable or a call whose type fits it, and an algorithm's parameter holds a list of texts its caller lends where it stands

- Status: Accepted (2026-12-11, at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked).
- Date: 2026-12-11
- Requested by: a downstream consumer, 2026-12-11, indexing releases by the codes each requires: three refusals it
  met writing one machine. (G1) An algorithm's parameter of `list<string[N]>[M]` was refused ("no backend lowers
  its string there yet"). (G2) An `<assign>` to a record's field whose `expr` is a call of an algorithm that
  returns a list was refused ("which is taken whole from a place that holds one"). (G3) A record's field that holds
  a map did not take a map variable whole ("taken whole only by an <assign> to a map variable").
- Scope: the judge of a `sce-static` statechart (`sce-build/src/forge/static_datamodel.rs`), the slots a call
  crosses (`sce-build/src/forge/type_ctx.rs`, `static_imports.rs`), the lowerings
  (`sce-build/src/forge/static_lowering.rs`, `static_js_algorithm.rs`), an algorithm's parameter types
  (`sce-build/src/forge/value_type.rs`, `parser.rs`, `generator.rs`, the conformance templates of Kotlin and
  C11), the C11 runtime's `sce/c/forge/list_view.h`, and the cost analysis (`sce-build/src/forge/cost_term.rs`,
  `intrinsic_registry.rs`).
- Amends: docs/adr/0086, section 6.1 (where a composed value is taken whole) and section 7.3 (the compositions an
  algorithm's slot holds); docs/adr/0108, D5 (where a map an algorithm returns is taken) and D12 rule 6 (a map of
  maps taken whole).
- Related: docs/adr/0086, section 5.1 (`fits`); docs/adr/0065 (every action total); docs/adr/0169, D2 (the budget of
  a macrostep); docs/adr/0082 (the storage a call is handed).

## Context

A record variable is filled a field at a time (SCE Accepted Subset §2.15, "A record variable"), and a field that
holds a composition took its value only from a place that holds one: a payload's field, another record's field, a
loop's item. Two other places hold such a value and were not read: a variable of the field's type (a list, a map,
a set variable), and what a call of an imported algorithm returns, which a variable of the same type already took
whole (docs/adr/0086, section 6.1; docs/adr/0108, D5). A machine that computes a record's list by an algorithm, or
keeps a map and records it in a record, could only copy it element by element through a variable of its own, which
the language has no statement for over a map.

An algorithm's parameter held a list of numbers, `bool`s, records, enum values and unions, and refused a list of
texts by its element. A rule over a list of codes, the case at hand, is written once as an algorithm only if the
list crosses into it.

## Decision

### D1. A record's field takes a composed value whole from a variable or from a call

An `<assign location="r.f" expr="e"/>` to a field `f` of a record variable `r`, `f` holding a list, a map, a set,
a record or a union, takes the value of `e` whole where `e` is

1. a place that holds one, as before: a payload's field, a record's field, a loop's item;
2. the bare name of a variable that holds one, a list, a map or a set variable among them
   (`StaticDatamodel::whole_variable`), its names and indices judged as any expression's are
   (`judge_whole_source`);
3. a call of an imported algorithm, the whole of the `expr`, that returns one
   (`StaticDatamodel::composed_field_from_call`), lent what it takes as any such call is.

The value is taken where its type fits the field's by `fits` (docs/adr/0086, section 5.1): the same element, a
bound at most the field's. No other widening is defined, so none is taken. A value that does not fit is
`scxml/static-datamodel-rule`, naming the field, the callee where there is one, and the first place the value
may not fit; an open bound that cannot be proved is refused as every such copy is. A call that returns a scalar,
an optional value or a list of texts is no composed value here and is judged as before. The judge reads no other
expression as a composed value.

### D2. The lowering writes the field as a variable of its type is written

Each lane writes the field by the statement that writes a variable of the same type, through the record the
machine reaches by the variable's name: `ListPlace` names the place a whole list is written to, a variable or a
field, and every lane's list statement (`StaticTarget::assign_list`, `assign_list_field`, the Rust and C11
overrides that write into the field's storage) and map statement (`returned_map_assign`) takes the place, so the
one lowering serves both. A variable's value is copied by the copy a place's value is copied by (`place_copy`).
The Interpreter's lowering writes the field as it writes the variable.

### D3. The call is made before the field is written

The call runs to its end before the field is touched: a call that fails, by its declared `may-fail`, by its
capacity, or by a `<sce:require>` it does not meet, raises `error.execution` and leaves the field holding what it
held, as a variable that takes a call's value keeps its own (docs/adr/0065: every action is total, the failure a
value of the machine). The record's other fields are not touched either way. `static_whole_field` keeps a grant's
bits across a call that fails and counts the failure.

### D4. A map whose value is a map or a set is taken whole into a variable only

A map whose value is itself a map or a set is held in a type of the lane's own on Rust and C11
(`StaticTarget::types_maps`), and a nested value widened between two bounds is not decided (docs/adr/0108, D12
rule 6). A variable's type is the one the lane names; a field's nested map is held in the type of the record's
schema, which the lane does not name for a copy. So a record's field that holds such a map takes one whole on the
Interpreter and is `generate/unsupported-feature` by name on Rust and C11, naming the field. Every other lane
holds no map and refuses the machine by name as before. A map of numbers, texts, records or lists into a field is
taken on every lane that holds a map.

### D5. A store whole costs each cell it holds at its bound

A store of a composed value whole is `Operation::WholeStore` (`intrinsic_registry.rs`): its cost is the cells the
stored value holds at its bound (`cost_term::cells`), a text a cell a byte, a list each element's, a map each
entry's key and value, a record each field's, beside the store's tick. The macrostep's budget (docs/adr/0169, D2)
counts a copy into a field, a variable and a map alike, so a whole copy is never cheaper than writing its elements
one by one. `a_list_or_a_map_stored_whole_costs_each_cell_it_holds_at_its_bound` holds it.

As amended 2026-12-31 (below), every statement that writes a value whole into another place costs it so.

### D6. An algorithm's parameter holds a list of texts, lent where it stands

`list<string[N]>[M]` is a type an algorithm's **parameter** holds (`WrittenType::parameter_view`), and nothing
else of an algorithm: its return and its locals hold none, since no body builds an element of one, and a list of
byte strings is held by none. Each element is the caller's text, read as a `string` parameter is; an element at an
index and a loop's item are texts of the element's bound. Each lane spells the parameter as its own view of
texts: Rust `&[&str]`, C++ `SCE::Forge::Span<const std::string>`, C11 `sce_forge_text_view_t`
(`{const char *const *data; size_t len}`, each element NUL-terminated, `sce/c/forge/list_view.h`), Go `[]string`,
Kotlin `List<String>`, Python `list[str]`, Swift `[String]`, the Interpreter an array of strings
(`static_js_algorithm::holds_parameter`). `algorithm_code_bits` runs in the numerical conformance harness on
every lane.

A `sce-static` statechart lends one by the name of a list variable (`StaticSlot::TextList`) whose element is the
parameter's own, exactly, and whose bound is at most the parameter's (`StaticScope::text_list_argument`). The
element is not widened by `fits`: the list is lent where it stands, so the algorithm reads buffers of the bound it
declares. A list of another element is `expression/unsupported-construct`, naming the call and the list. Rust
hands the callee the `&str` of each element; C11 writes the address of each buffer into the call's storage
(docs/adr/0082) and hands the view of them, copying no text. The Interpreter hands the array. The other lanes hold
no list of texts in a statechart's variable (SCE Accepted Subset §2.15, "A list of texts") and refuse such a
machine by name where the variable is declared, so they lend none; when a lane gains the variable, its adapter
gains the arm.

### Not in scope

- A list of texts in a payload's field is not lent to an algorithm: a call lends a variable by its name, and a
  payload's list of texts is copied into one first.
- The formal model of a statechart is not changed: a construct it does not model is refused there by name, as
  before.

## Amended 2026-12-31: a value written whole costs its cells whichever statement writes it

D5 says that a copy into a field, a variable and a map is counted alike, and the analysis counted it for an `<assign>`,
a variable's first value and a call's answer alone. A put of a text of 4096 bytes, an append of a record that holds one,
a `<send>` that carries it and an algorithm that returns it cost a tick each: an algorithm that returns the record it is
handed, 262144 bytes at its bound, cost 2.

1. **The rule** (`cost_term::copied`). A statement that writes a value whole into another place costs each cell the
   value holds at its bound, beside its own tick; a number is written in that tick. Besides those of D5 they are:
   - a put, its key and its value, and into a set its key once; an append;
   - a record or a union a body builds, each field from its expression; and one a call answers, which costs its store,
     as a list one answers does;
   - a `return`, the value written where the caller holds it. A caller that stores the answer writes it again and costs
     its own store: a lane that hands the answer through a temporary place does both;
   - a `<param>` of a `<send>` or of a `<donedata>`, a variable a `<send>`'s namelist names, and a `<content>`, since
     the event holds a copy of what it carries;
   - a loop whose body writes the list or the map it walks, which walks a copy of it as it was when the loop began
     (docs/adr/0108, D6 item 3), once for the loop.
2. **A value whose kind the analysis does not read has no bound**, where it cost a tick. A length no declaration bounds
   is a count with no value at the build everywhere else in the analysis (docs/adr/0169, D2 item 5), and what a copy of
   such a value costs is its length. So `<param expr="_event.origin"/>` leaves its macrostep with no value: it is not
   judged by the default budget, and a budget the document declares over it is refused by name.
3. **What is not a copy.** An argument is lent to what is called, and a loop's item is read where it stands
   (docs/adr/0169, the fifth amendment of 2026-12-31, item 3). The texts that say where an event goes, what it is
   called and when it comes due are read, and what the platform keeps of them is the platform's.
4. **What costs more** is in the entry of docs/migration named by this rule. No default budget moves.

## Consequences

- G1, G2 and G3 are met on every lane that holds the value: `static_whole_field` (a call's list and a list variable
  into a field) is replayed on all seven backends and the Interpreter; `static_code_bits` (a list of texts and a map
  lent, the returned list and the map into fields) on Rust, C11 and the Interpreter, and is in the C++ suite's
  `NOT_YET_LOWERED`, as every machine that holds a list of texts or a map is.
- Three refusals no longer fire for these documents: the parameter's "no backend lowers its string there yet", the
  field's "which is taken whole from a place that holds one" for a call or a variable, and the map's "taken whole
  only by an <assign> to a map variable" for a field.
- The macrostep budget of a machine that copies a composed value whole grows by the cells it copies.

## Alternatives rejected

- **Widening a list of texts' element by `fits` when it is lent.** The algorithm would read a buffer of a bound
  other than the one it declares; a copy into the parameter's bound would cost the whole list on every call and
  give C11 no storage to copy into. Lending exactly is the rule a list of records keeps.
- **A copy through a temporary variable written by the document.** It is the element-by-element walk the language
  has no statement for over a map, and leaves the failure of a call to land half a record.
- **Taking a map of maps into a field by a nested copy.** A nested value widened between two bounds is undecided
  (docs/adr/0108, D12 rule 6); D4 refuses it by name until that is decided.

## Verification

- `sce-build/tests/a_records_field_takes_a_composed_value_whole.rs`: every lane generates `static_whole_field`
  and `algorithm_code_bits`; Rust, C11 and the Interpreter lower `static_code_bits` and the others refuse it by
  name; a call or a variable whose bound exceeds the field's is refused, one of a smaller bound is taken; a list of
  texts of another element is refused; a local list of texts is still refused.
- `sce-build/tests/a_macrostep_is_held_to_its_budget.rs`, D5.
- The amendment of 2026-12-31: `sce-build/tests/an_algorithm_is_held_to_its_cost_budget.rs`
  (`a_value_written_into_another_place_costs_each_cell_it_holds`, `a_record_a_call_answers_costs_its_store`,
  `a_text_key_costs_its_bytes_in_a_search_and_a_put_writes_its_entry`,
  `a_walk_whose_body_writes_what_it_walks_costs_a_copy_of_it`) and
  `sce-build/tests/a_macrostep_is_held_to_its_budget.rs` (`a_text_put_into_a_collection_costs_each_byte_it_holds`,
  `a_foreach_whose_body_writes_its_list_costs_a_copy_of_it`, `a_send_costs_each_cell_of_the_values_its_event_carries`,
  `a_value_that_is_not_read_has_no_bound_where_it_is_copied`).
- The scenarios `static_whole_field.json` and `static_code_bits.json`, replayed by each lane's driver.
