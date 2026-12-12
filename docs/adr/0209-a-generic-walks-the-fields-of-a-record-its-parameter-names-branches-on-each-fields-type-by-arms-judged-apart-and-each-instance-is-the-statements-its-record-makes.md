# ADR 0209 — A generic walks the fields of a record its parameter names, branches on each field's type by arms judged apart, and each instance is the statements its record makes

- Status: Accepted (2026-12-08), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked.
- Built: steps 1 to 4 of "Order of work": the class; the declaration (the grammar and the model of the static
  statements, their rules of form, the forms and the check once over them, coherence, the page, and D7 of ADR 0166);
  and the instance (the expansion of a walk and of a build, totality, the rules of D8 and the import graph by
  identity, with a writer, a counter and a reader of a record's bytes generated for Rust and run against a model),
  as "Decided while building" says.
- Requested by: a downstream consumer that moves a protocol stack's logic into SCE documents. Its serialisation
  format writes a record as its fields in declaration order with no framing, each field by the unit of its type
  (a number by its bytes, a text by its length and its bytes, a nested record by the same rule, a sequence by its
  count and its elements), and reads one back in the same order. It instantiates the two generics at its payload
  records from its build script. ADR 0166 gives it a generic over a record type and no way to reach a field.
- Amends, each in the landing that moves it (each amended document gains an "Amended by: ADR 0209" line there):
  - ADR 0166 D2 (the classes gain `product`, D1 here), D4 (a generic that holds a static statement is checked once
    form by form, D5 here), D5 (an instance writes each static statement as the statements its record makes, D6
    here; the argument that the making ends, D8 here) and D7 (a parameter whose fields are walked or built meets
    neither condition of data independence, D1 here);
  - `SCE_FORGE.md` §3.7: the class table and the static statements;
  - `schemas/sce-forge-ext.xsd`: `<sce:fields>`, `<sce:shape>`, `<sce:when>`, `<sce:build>` and `<sce:give>`;
  - `apis/forge-ast.v1.schema.json`: the class `product` and four statements of an algorithm's body (additive, the
    surface being `pre-release`, `SCE_WIRE_CONTRACTS.md`);
  - `docs/SCE_ACCEPTED_SUBSET.md`'s appendix and `SCE_ERROR_CONTRACT.md`: the two codes of D9;
  - `sce-build/src/forge/cross_kind_check.rs`: an import that passes arguments is a document by its instance's
    identity (D8).
- Related: ADR 0086 (the one type grammar), ADR 0092 (a union is narrowed by tests of its tag, a value's shape read
  at run time), ADR 0164 (inductive types, whose recursion is over a value), ADR 0166 (generics), ADR 0192 (a bound
  as an expression of the bound parameters), ADR 0205 (a lane lowers a call only where its table lists it).

## Context

Read from the tree on 2026-12-08.

- ADR 0166 D2 closes the classes at twelve, each a structural predicate the build decides of every type, and ends
  "Nothing else is granted". `record` grants a union's case and the element of a list; `key` grants equality, and
  where its argument is a record the instance writes the comparison as the conjunction of its fields' comparisons
  (`instance.rs`, `compared_by_field`). That conjunction is the one place an instance already writes one piece of
  text per field of a record argument; nothing an author writes can do the same.
- A generic is checked once with its parameters abstract (D4), and each instance is the written document its
  arguments make, a rewrite of the generic's tree that keeps every node on the generic's line, judged again by
  every check a written document is (D5). An instance is refused in one of two sorts: by its own code where the
  refusal is a number or a lane's (`NUMBER_CODES`, `generate/unsupported-feature`), and as
  `type-param/instance-breaks-its-generic` otherwise.
- The elaboration ends because "no generic reaches itself at another argument" (`instance.rs`, the module's own
  words): the documents' import graph is acyclic and `cross_kind_check` keys a document by its file.
- An algorithm reads a record parameter field by field (`r.id`). A record an algorithm names holds entries (a
  fixed-width number, `bool`, an enum, a bounded text), and on Rust a list of numbers, `bool`s or records beside
  them (`SCE_FORGE.md` §4.12, `ALGORITHM_LISTED_RECORD_BACKENDS`); a record that holds a record directly is refused
  by name on every lane. A record's text is compared, copied and lent whole to a `string` parameter of a call, and
  a record local is built by one `<sce:set>` per field of its schema, each exactly once.
- The consumer's generic is `serde_record_write` over a record `R`: for each field in declaration order, by the
  field's type, call that type's unit. The same file states the rule today in a host language as one macro
  expansion per tuple size and one derive per record.

## What the textbooks say

- **A record is a product, and a function over every record is defined by induction on the product's structure.**
  Polytypic programming (Jansson and Jeuring 1997), generic Haskell (Hinze 2000) and the representation types of
  `GHC.Generics` (Magalhaes, Dijkstra, Jeuring and Loh 2010) write one definition per type constructor and derive
  the function at each type from the type's structure; C++'s fold expressions and Zig's `inline for` over
  `@typeInfo` unroll a loop over a product's members at compile time.
- **A branch on the form of a type is intensional type analysis** (`typecase`, Harper and Morrisett 1995). Where
  every type is known when a unit is generated, the branch is decided then and no type lives at run time: the
  specialisation of a staged program on its static input (Jones, Gomard and Sestoft 1993).
- **A function that analyses its type parameter is not parametric** (Reynolds 1983; Wadler 1989), and a language
  that keeps parametricity says so in the type: Haskell's `Generic` and `Typeable` constraints, a Rust trait a
  derive implements. A parameter that carries no such mark promises that the function cannot tell its fields.
- **A function indexed by types is coherent where at most one definition applies to each type.** Type classes
  hold their instances apart by refusing two whose heads unify (Jones 1994; Peyton Jones, Jones and Meijer 1997).
  Which types a universe that documents extend will hold is not known where the function is written, so that
  some definition applies to each type met is judged where the type is: a missing `impl` is an error at the use.
- **Each branch is typed once under what its pattern says of the type**, as a match on a type representation
  refines the type in its branch (Xi, Chen and Chen 2003; Cheney and Hinze 2003). The body is then right at every
  type the pattern admits, which is ADR 0166 D4's check once.
- **A recursion that changes its type argument has no finite set of instances in general** (polymorphic
  recursion, Mycroft 1984). It has one where every recursive use is at a strict part of the argument: structural
  recursion, the guard of a total language.
- **An expansion that copies a body must keep each copy's names apart** (hygiene, Kohlbecker, Friedman, Felleisen
  and Duba 1986).
- **A value of a product is introduced by giving every component once.** A reader of a product in field order is
  a traversal whose effects run in that order and whose result is the product (McBride and Paterson 2008).

## Decision

### D1. The class `product` grants a record's fields

| Class | Holds of | Grants in the generic | Implies |
|---|---|---|---|
| `product` | a record type, an instance of a parametric schema included | `<sce:fields>` over a value of the type and `<sce:build>` of one (D2, D4) | `record` |

The predicate is `record`'s. The class is a second name for it because the grant is of another kind: a generic
over `record` moves a record and cannot tell its fields, and one over `product` computes from them. A parameter
whose value is walked or built meets neither condition of ADR 0166 D7, the walk or the build its witness. The
class is closed with the other twelve, decided by the build of every type, and held in one way.

### D2. `<sce:fields>` writes its body once for each field, in the schema's order

```xml
<sce:fields of="value" item="f" field-type="F">
  <sce:shape of="$F"> ... </sce:shape>
</sce:fields>
```

- `of` names a parameter of the algorithm's signature declared `$R`, `R` a type parameter of the document
  that holds `product`. A local, a field and an expression are not subjects: a walk reads a view.
- The body is statements of the algorithm's body. An instance writes it once per field of the record `R` is
  given, in the order the schema declares its fields, the order every lane's struct and every wire form of the
  record already keep.
- `item` names the field's value, and `field-type` its type. Neither is an expression's to compute with: the
  type name stands only as the `of` of a `<sce:shape>` in the body, and the value is read only inside an arm of
  such a shape, where its type is known (D3). In an instance the value is the read `value.<field>`.
- A field's name reaches no expression and no byte. A refusal names it.
- It is a statement of the body, at any depth of the ordinary statements, and stands in no other static
  statement: a walk inside a walk or inside an arm is refused where it is written
  (`validation/attribute-rule-violated`). Both names are declared once in the document.

A static statement is one an instance decides and no lane meets: `<sce:fields>`, `<sce:shape>`, `<sce:build>`
and `<sce:give>`. They stand only in a document that declares the parameter they read, so a written document
holds none.

### D3. `<sce:shape>` chooses the one arm whose pattern the field's type has

```xml
<sce:shape of="$F">
  <sce:when type="$W">
    <sce:type-param name="W" of="unsigned"/>
    <sce:import kind="algorithm" src="le_byte.scxml" as="byte">
      <sce:type-arg name="W" type="$W"/>
    </sce:import>
    ... statements that read f, a value of $W ...
  </sce:when>
  <sce:when type="bool"> ... </sce:when>
  <sce:when type="string"> ... </sce:when>
  <sce:when type="list&lt;$E&gt;[$B]">
    <sce:type-param name="E" of="product"/>
    <sce:bound-param name="B"/>
    <sce:import kind="algorithm" src="record_size.scxml" as="size">
      <sce:type-arg name="R" type="$E"/>
    </sce:import>
    ...
  </sce:when>
</sce:shape>
```

- `of` names the field type of the walk or the build the shape stands in, the nearest one.
- An arm's first children declare its variables, as a document's first children declare its parameters:
  `<sce:type-param name of>` and `<sce:bound-param name min>`, with ADR 0166 D1's meaning. An arm declares no
  algorithm parameter. Each name is new to the document, and each occurs in the arm's pattern.
- A pattern is a type of the one grammar written over the arm's variables: `$W`, a scalar keyword, `string`,
  `bytes`, `optional<P>`, `list<P>`, a decimal. A bracket is absent, which takes any bound, or a number, or one
  bound variable alone (`[$B]`). A pattern names no document (no `record:`, `union:`, `enum:` alias: an arm is
  chosen by a type's form and its classes, and a document is an argument's to name), no parameter of the
  document, no map and no set (no record's field holds one), no lower count and no bound expression.
- A type has a pattern where they are equal constructor by constructor, a variable standing for the type or the
  number at its place, the same at each of its places; each type a variable stands for holds every class the
  variable declares, and each number is at least its `min`. The variables are then the arm's: its statements and
  its imports name them as a document names its parameters.
- An arm's imports follow its declarations: `<sce:import>` elements of ADR 0166 D3, whose arguments are written
  in the arm's variables and the document's parameters. An instance writes each as an import of its own, at the
  arguments the field makes, once for each document and arguments: the copies that pass one document the same
  arguments share the import ("Decided while building", 13). This is how a field's type becomes a type
  argument: a width is `<sce:type-arg name="W" type="$W"/>`, a bound `<sce:bound-arg name="N" bound="$B"/>`, a
  nested record the same generic at `$E`.
- Inside an arm the walk's `item` is a value of the pattern's type, a view as a parameter is.
- **Coherence, judged where the generic is read.** Two arms of one shape overlap where some type has both
  patterns. It is decided by the patterns alone: a variable's classes give the set of type forms it can stand for
  (`unsigned` the four unsigned widths, `product` a record, no class every form), two patterns of one constructor
  overlap where their parts do, a bound overlaps another unless both are numbers and differ. Overlapping arms are
  `type-param/shape-arms-overlap`, naming both. There is no order among arms and no arm of last resort: either
  would let a new arm change which body an existing type takes.
- **Totality, judged at each instance.** A field whose type has no arm's pattern is
  `type-param/field-shape-unmatched`, naming the record, the field, its type and the generic, with a
  `reached-from` site at the import that made the instance. It cannot be judged earlier: the types a record may
  hold are open, and the generic is right about every type its arms name.

### D4. `<sce:build>` makes a record by giving each field once, in the schema's order

```xml
<sce:build name="made" type="$R" field-type="F">
  <sce:shape of="$F">
    <sce:when type="$W"> ... <sce:give expr="word"/> </sce:when>
    <sce:when type="bool"> <sce:require cond="b &lt; 2"/> <sce:give expr="b === 1"/> </sce:when>
  </sce:shape>
</sce:build>
<sce:return expr="made"/>
```

- `type` is `$R`, `R` of `product`. The body is one `<sce:shape>` over the build's field type and nothing
  else; each arm's own statements hold exactly one `<sce:give expr>`, at the arm's top level, and `<sce:give>`
  stands nowhere else. So every field is given exactly once on every path that reaches the end of its arm, by the
  shape of the statement and not by an analysis of paths.
- An instance writes, for each field in the schema's order, the arm's statements with the give written as a
  local of the field's type initialised from `expr`, and after the last field the record local `name`, one
  `<sce:set>` per field from those locals. The effects of the arms run in field order, and a failure in one (a
  `<sce:require>`, a call that fails) is the algorithm's failure, as anywhere in a `may-fail` body.
- After the build `name` is a value of `$R`, read as a record local is. Inside it `name` is not read.

### D5. A generic that holds a static statement is checked once, form by form

The check once of ADR 0166 D4 judges a document whose every type is a parameter's or written. A walk's body is a
family of bodies, one per arm, each under what its pattern says. The check of such a generic is the check of
its forms, documents derived from it by blanking and never written to disk, each read and judged as a generic is:

- the **skeleton**: every static statement's tags blanked, every shape blanked whole, so the statements a walk
  holds beside its shape are judged once;
- one **form per arm**: the arm's statements in place, every other arm and every other shape blanked; the arm's
  declarations written among the document's and its imports among the document's; the walk's `item` a parameter
  of the signature of the pattern's type; a `<sce:give expr>` a local of the pattern's type initialised from
  `expr`; and a build's `name` a parameter of the signature of `$R`.

Each form keeps every node on its row, so a refusal of a form names the generic's line. A form is a part of a
document: `type-param/parameter-unused` is judged of the whole generic, a parameter named by any form being
used. Everything else is the form's own judgement: the classes of D4, the numeric members, the arguments its
imports pass (`check_imports`), the base language's rules. What the base language refuses of a parameter of the
pattern's type where a document is read it refuses in the form: a local of `$E` of `product` is not initialised
whole, exactly as in a generic that names `$E` outright. What a lane refuses of a record's field where it lowers
one (a text field indexed or copied into a local, `SCE_FORGE.md` §4.12) is not a rule of the read: it is refused
where the instance's unit is generated, by the name it has in a written document (D6, "Decided while building").

### D6. An instance is the statements its record makes

Where an instance is written (ADR 0166 D5) each static statement is replaced, on its row, by its expansion: for
each field of the record in order, the body's statements with

- the shape replaced by the statements of the arm the field's type has (D3), or the refusal of D3;
- the arm's variables written as the types and numbers they stand for, by the rewriting D5 of ADR 0166 already
  does for a parameter (a type, `_x.types.$W.bits`, `_x.limits.$B`, a bound expression);
- the walk's `item` written as the read of the field;
- each local and each loop's item and key a copy declares renamed apart from every other copy's, under a prefix
  the generic's text does not hold, and each import of an arm written once under an alias of the instance's own,
  which the copies that pass it the same arguments share;
- each document the field's type names (a nested record, an enum) imported by the instance under an alias of its
  own, from the document's identity, read from the schema's directory as the schema reads it.

The instance holds no static statement, and is judged again as a written document. A refusal there is sorted as
ADR 0166 D5 sorts it. So the lanes are not asked a new question: the expansion is statements each lane lowers or
refuses by the name it already has. On the day of this record a record whose field is a list is held by a Rust
algorithm alone, and one whose field is a record by none; an instance at such a record is refused in those
words, and gains each lane as the base language does.

### D7. The read and the write are two generics of one shape

Nothing joins a writer to its reader but that both walk the schema's order. A round-trip law over the pair is
the consumer's to state as a law of its documents (ADR 0169); this record adds no obligation.

### D8. Recursion ends because it is structural, and an instance is a document by its identity

An arm's import may name any generic, the document that holds the arm among them: that is how a nested record
is walked. The arm's imports are not the document's (the generic's own import graph stays as acyclic as it
was), and an instance holds each as an import of its own. For the making of instances to end:

1. **A recursion is direct and structural.** An arm's import of the document that holds it passes each type
   parameter either one parameter or one arm variable, bare (`type="$E"`), or a type that names none, and each
   bound parameter one bound parameter or one bound variable alone, or a number. An argument that wraps a name
   (`list<$E>`, an alias imported at `$E`, `$N + 1`) is refused where the instance is made
   (`validation/attribute-rule-violated`). An arm variable stands for a strict part of the record walked, so the
   arguments of every instance reached are parts of the first one's or types the generic writes, and they are
   finitely many.
2. **No other cycle passes through an arm.** A generic whose arm imports another document that reaches it again,
   through imports of documents or of arms, is `validation/cross-kind-circular-dependency` where the instance
   is made. Mutual recursion between two walks is not held (Not in scope).
3. **An instance is one document.** `cross_kind_check` keys a document by its file, which is right while no
   generic reaches itself. An import that passes arguments is the instance they make, and the walk of the import
   graph takes each import an instance adds, the one it holds of its own generic among them, by the identity of
   the document it names: at another identity it is another document and no cycle, at the same identity it is the
   cycle it always was. Every other way a file comes back is refused as before.

A record's schema cannot hold itself (its imports are acyclic), so a strict part is strictly shallower. A type
that holds itself is ADR 0164's, an inductive type: it is no record, holds no `product`, and a walk over one is
refused as any argument outside its class is (`type-param/argument-outside-class`).

### D9. Diagnostic codes

- `type-param/shape-arms-overlap` (new): two arms of one `<sce:shape>` whose patterns some type has both of.
  Stage `validation`, at the second arm, the first a related site. No fix: which arm to narrow is the author's.
- `type-param/field-shape-unmatched` (new): an instance whose record holds a field no arm takes. Stage
  `validation`, at the shape, in the generic's file. No fix: the generic's author adds an arm or the importer
  changes the record. It is a refusal of the instance kept as it is (ADR 0166 D5's sorts gain it beside the
  numbers): the generic is not at fault.
- `validation/attribute-rule-violated` (existing): each rule of form in D2, D3, D4 and D8.
- `type-param/unknown-parameter`, `type-param/class-not-held`, `type-param/argument-outside-class` and every
  other code of ADR 0166 (existing): a form's refusals.

### D10. Lanes

The judgement is one, before any lane: the forms where the generic is read, the expansion where an instance is
made. No lane gains a lowering and none a table row, since no lane meets a static statement
(`GENERIC_GENERATES_NOTHING`). The first instances the tree generates are Rust's, at a record that holds entries
and lists.

## Considered and rejected

1. **Grant the walk under `record`.** Every generic over `record` written so far would be able to tell its
   argument's fields, and D7 of ADR 0166 could no longer read a parameter's independence off its classes'
   grants. A class costs one row.
2. **One element for the walk and the branch** (`<sce:fields>` holding `<sce:when>` arms directly). A walk has
   statements that run for every field whatever its type (a count, a separator), and a build is a second
   statement that branches the same way. The branch is its own statement.
3. **Arms tried in order, the first that fits taken, with an arm of last resort.** It is total by construction.
   A new arm written above another silently takes types from it, and an arm of last resort gives a body to a
   type its author never saw, which the consumer's format must refuse.
4. **A rule per constructor fixed by the language** (as a CBOR codec has one deterministic form per type). The
   consumer's format is not the language's, and the next consumer's is a third.
5. **Flatten a nested record into the walk** as the only way to reach its fields. It cannot bound a list of
   records, whose count is a value. Recursion at the element's type does both.
6. **No check where the generic is read, each instance judged alone** (templates before concepts). A generic
   wrong at a type no instance yet names ships; ADR 0166 D4 exists to refuse that.
7. **A branch on any type parameter** (`<sce:shape of="$T">` at the top of a body). It is the same judgement and
   nothing asks for it; the field type of a walk is the one place a generic meets a type it cannot name. It can
   be added without changing D3.
8. **A measure over the import stack** (the multiset of the arguments' depths strictly falling). It decides more
   recursions and it runs where the graph is walked, after the set of units is already being enumerated, so a
   recursion that grows would not end before it is judged. D8's rule is read off the generic's text.
9. **A marker on the import an instance writes for a recursion.** An instance is a written document, and a
   marker a document may write is one an author may write.
10. **An `inout` byte buffer handed down the recursion.** ADR 0108 D6 holds `inout` to maps and sets and to
    bodies that cannot fail. A unit that returns its bytes, or one byte of them, needs neither.

## Consequences

- A serialisation format over records is two generic documents, and a record gains a field without either
  changing.
- The class list is thirteen. `TypeClass` is closed by an exhaustive match in every reader.
- A generic's parse reads its forms: one more parse per arm, each cached as a parse is (ADR 0189).
- An instance of a generic that walks is as large as its record: one copy of an arm per field.
- `cross_kind_check` tells two instances of one generic apart where one imports the other.
- A refusal inside an expansion names the row of the static statement, not a row of its own: the expansion
  stands on one row so every other node keeps the generic's line.

## Not in scope

- Mutual recursion between two generics that walk (D8, 2).
- A walk of two values of one type together, field beside field.
- An arm for the enums alone: no class holds of exactly the enums, and `scalar` overlaps the numbers' arms.
- A record that holds a record directly, a text built from bytes, and a record that holds a list as a local or a
  return: the base language's, refused by name today (`SCE_FORGE.md` §4.12). The expansion is ready for each.
- The command line's `--type-arg` naming a record's document: a root generic at a record is reached by an import
  today.
- A branch on a type parameter outside a walk (Considered and rejected, 7).

## Order of work

1. This record.
2. The class `product`: `TypeClass`, what it implies, its misfit, the forge-AST's enum, `SCE_FORGE.md` §3.7's row.
3. The declaration: the grammar and the model of the four statements, their rules of form, the forms and the
   check once over them, coherence (`type-param/shape-arms-overlap`), the page a document is rendered to and read
   back from, D7 of ADR 0166. Until step 4 an instance of a generic that holds a static statement was refused by
   name (`generate/unsupported-feature`, citing step 4).
4. The instance: the expansion of a walk and of a build, totality (`type-param/field-shape-unmatched`), the
   recursion rules of D8 and the import graph by identity; a writer and a reader over a fixture record generated
   for Rust and run against a model of their bytes.

## Decided while building

Step 3, the declaration:

1. **A shape stands in no arm.** D3 says a shape stands in the body of a walk; a shape inside an arm of another
   shape of the same walk would branch twice on one field's type, which a narrower pattern says in one arm. It is
   refused where it is written (`validation/attribute-rule-violated`), as a walk in an arm is.
2. **Arms are scopes apart.** An arm's variables are held to that arm: a use of one in another arm, or outside
   every arm, is `type-param/unknown-parameter`, the code a use of an undeclared parameter has. A variable's name
   is new to the document all the same (D3), so no two arms declare one name and no refusal has to say which arm's
   it means.
3. **The names a walk and a build declare are the document's.** `item`, `field-type` and a build's `name` are
   each declared once in the document: `item` and `name` among every name the document gives a value (a
   parameter of the signature, a constant, an algorithm parameter, an alias, a local, a loop's item and key),
   `field-type` among its type and bound parameters and its arms' variables. Two walks of one document name their
   items apart.
4. **An arm's import is its source, its kind, its alias, its member and its arguments.** Its arguments resolve
   against the document's imports and the arm's own. An alias the document's own import has is refused
   (`validation/duplicate-id`): an instance holds each of an arm's imports beside the document's. An arm's import
   holds no `<sce:variant-dispatch>` and no `<sce:flag-bind>`, which bind the flags of a codec.
5. **The forms are kept with the parse.** The parse of a generic that holds a static statement keeps the parse of
   each form (`Parameters::forms`, written nowhere), and `check_imports` judges each form's imports where the
   generic's are read. The generic's own residual is then empty: every operation is in some form. A document
   whose static statements leave no form to read is checked as it is written, so none goes unchecked.
6. **Where a hoisted declaration is reported.** A form writes an arm's declarations and imports after the
   document's last declaration, on that declaration's row, and blanks them where the arm writes them. A refusal
   of the declaration itself (a class no rule knows) is the arm's reader's, raised before any form is read, on the
   arm's own row; a refusal the check once raises of a hoisted import names the row of the document's last
   declaration.
7. **The item of a list or an optional pattern is a view of any length.** A parameter states an outermost bound
   of a text or a byte string only (`SCE_FORGE.md` §4.12). In the form of an arm whose pattern states the bound
   of a list, or of what an optional value holds, the item is a parameter of the pattern with that bound left out:
   the bound chooses the arm and names its variable (`_x.limits.$B`), and the item is read as a parameter reads
   its argument. Amended 2026-12-12, after ADR 0169 D2.4 made every parameter of a text, a byte string or a
   collection state the most its argument holds (`algorithm/param-unbounded`): that rule holds the signature a
   call is held to, judged where the generic itself is read, and a form does not judge it. The item is passed by
   no call; it stands for a field whose bound the record's schema states, and each instance is judged at it.
8. **A form is read under a mark of the parse, not of the document.** `type-param/parameter-unused` is judged of
   the whole generic, so a form's read does not judge it; the mark is the reader's state while it reads a form
   and no attribute of a document, since a mark a document may write is one an author may write (Considered and
   rejected, 9). The cache of parses (ADR 0189) keys a form's parse apart from a document's.
9. **The page.** A document's rendering holds each statement by a head and its body nested under it:
   `fields <item> in <of> field-type <F>:`, `shape $<F>:`, `when <pattern>:` (the arm's variables as
   `type-param` and `bound-param` lines, then its imports as `import <alias>: <kind> <src>` with `member`,
   `type-arg`, `bound-arg` and `algorithm-arg` lines nested, then its statements),
   `build <name>: <type> field-type <F>:` and `give <expr>`, and reads back as the same model.
10. **The forge-AST.** A static statement is one more statement of an algorithm's body (`stmt: "static"`), told
    apart by `static` (`fields`, `shape`, `build`, `give`); an arm carries its pattern, its variables, its
    imports and its statements. No lane reads one: an analysis of a body passes over a static statement, whose
    statements the forms judge, and a lowering that is handed one refuses in words, since a generic generates
    nothing and an instance holds none.
11. **What the check once does not hold.** The rules a lane holds of a record's field where it lowers one are
    the instance's unit's (D5 as corrected above). On the day of this record: a record's text field is measured,
    appended, compared and lent whole, and a record that holds a list is a parameter and no local, so a reader
    that builds a record is instantiated at records of numbers and `bool`s, and the fixture writer walks a text
    and a list of records it cannot yet read back. Both gain what the base language gains, with no change here.

Step 4, the instance:

12. **The record's schema is read where the instance is made.** The argument of a parameter a walk reads or a
    build gives is a record (`record:Alias`), and its document an event schema, read as the importer's import of
    it reads it, an instance of a parametric schema included; any other argument is
    `type-param/argument-outside-class` at the import. Each document a field's type names is one the schema
    imports, and the instance imports it as it imports an argument's document: from its identity, under an alias
    of its own, the aliases numbered in the order of the identities over the arguments' documents and the
    fields' together, one import for each identity whichever of them names it. So the text of an instance is the
    identities', whatever aliases the importer and the schema wrote.
13. **An arm's import is the instance's, written once.** D3 first gave every copy an import of its own. A unit
    names each unit it imports once, and a record of two fields of one type would import one instance twice
    under two aliases. The instance writes one import for each distinct kind, source identity, member and
    arguments (the arguments in the instance's names, each sort in the order of its parameters' names, a bound as
    its number in this build), under the alias `walkN_i<k>`, and every copy that passes those arguments names it
    by that alias. An import whose arguments name another import of its arm is written after it.
14. **The names of a copy.** A copy's prefix is `walkN_<h>_<k>_`: `walkN_` the first such prefix the generic's
    text does not hold, `h` the place of the walk or the build among the document's, `k` the field's place in
    the schema. Under it stand the locals and the loops' items and keys the body declares outside every arm and
    those the chosen arm declares. A name is rewritten where a statement holds names of the body (`expr`, `init`,
    `cond`, `key`, `target`, `in`, `args`, `outcome`), token by token as the expression language reads them,
    an identifier no `.` comes before; the walk's item is written as the read `<of>.<field>`, and an arm's alias
    as the instance's. A give is the local `<prefix>given<N>` of the field's type in the instance's names, and
    after the last field of a build its record is a local built by one `<sce:set>` for each field, the form a
    written document builds a record by.
15. **A bracket and a field's bound.** A pattern's absent bracket takes a field of any bound. A number takes a
    field that states that number, and `[$B]` one that states any, `B` standing for its number in this build:
    each only where the field states no lower count and no open bound, since a bound argument is a number and
    carries neither. A field that states one of them takes an absent bracket or no arm.
16. **What an arm's import of its own generic passes a bound parameter.** D8's first rule spoke of types. A bound
    is held the same way: one bound parameter or one bound variable of the arm alone, or a number. An expression
    of them (`$N + 1`) makes an instance at every number, and is refused with the type that wraps a name. A type
    argument that names an alias the arm imports at a parameter or a variable is such a wrap.
17. **Where the rules of D8 are held.** The first two are held where an instance is made, of every arm of the
    generic whichever arms the record takes: a parse reads no import (ADR 0189), the instance's making is the
    first place the generic's file is known beside its text, and a generic generates nothing but its instances,
    so no use of it passes unjudged. The second reads each document on the way as it is written and follows the
    imports of documents and of arms alike, naming the documents on the way. The third is judged after the
    instance is read: each import it holds of its own generic is identified, and one of the instance's own
    identity refuses it as the cycle of itself, at the arm's import, before any walk of its imports reads it
    again.
18. **The import graph by identity.** A document on the walk's way carries its file and its identity. An import a
    document wrote that reaches a file on the way is a cycle, as it was, whatever it passes. An import an
    instance adds (its arguments' documents, its record's fields' documents, and its arms' imports of its own
    generic: `InstanceOf::added`) is taken by the identity of the document it reads: a cycle where that identity
    is on the way, another document where only its file is. A document is walked once for each identity. An
    arm's import of another generic is taken by its file, which the second rule of D8 makes right. The parse of
    an instance carries what makes it one (`ParsedForge::instance`, written nowhere), so a root generic generated
    at its arguments stands on the way under its identity.
19. **The typing a copy is written under.** A comparison of a key's values is written field by field under the
    typing the check once judged the statement under (ADR 0166, D2): the skeleton's for a statement outside
    every arm, and the arm's form's inside one, so a variable of the arm that stands for a record is compared as
    a parameter given one is.
20. **One predicate says which refusals an instance keeps.** A field no arm takes is refused before the
    instance's text is written, by its own code. `instance::keeps` names it with the numbers and the lanes'
    refusals of ADR 0166 D5, and the property test of that record's C1 reads the same predicate, so the two
    cannot say different things of one code.

## Open questions

1. Whether a refusal inside an expansion should carry a related site naming the field whose copy it is in.
2. A class that holds of exactly the enums, for an arm that writes one by its number.
