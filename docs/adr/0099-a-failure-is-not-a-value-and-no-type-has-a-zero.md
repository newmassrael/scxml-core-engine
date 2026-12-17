# ADR 0099 — A failure is not a value, and no type has a zero

- Status: Accepted (2026-11-12). Written and accepted under the owner's standing rule (the most long-term correct
  structure, textbook in its foundations, cost ignored; decided, not asked); the owner asked for it to be built the
  same day. "Landing order" lists the steps. (Numbered 0098 when first written, as the next free one after 0097 on
  `origin/main` as fetched on 2026-11-12, 0094 being taken on a branch; renumbered 0099 on 2026-11-14 because ADR
  0098, the value an invoke hands its child, had landed under 0098 earlier the same day.)
- Date: 2026-11-12
- Amends:
  - SCE_FORGE.md section 3.4.1, "The integer arithmetic contract": a failure has no value and nothing stands in for
    it (section 1); the failure-channel table gains its Swift row (section 3) and states what the three
    state-passing backends may write in place of a value (section 2);
  - docs/SCE_ACCEPTED_SUBSET.md section 2.15, the Swift machine's paragraph: a statement that can fail catches a
    thrown failure, and records no `Failure` (section 3.3);
  - ADR 0092 section 7 (the Swift row) and its amendment of 2026-11-07: "a union has no default value" becomes the
    case of a rule over every type (section 1 item 4), and a Swift record may hold a union (section 4);
  - ADR 0092 section 6.1 item 5: a whole union taken from a list's element at an index lowers on every lane
    (section 5).
- Scope: the Swift forge runtime (`backends/swift/forge-runtime`, `Checked.swift`), the Swift lowering of
  expressions, statements, conditions and adapters (`sce-build/src/forge/expr/swift.rs`, `forge/expr.rs`,
  `forge/static_lowering.rs`, `forge/generator.rs`, the Swift templates under `tools/codegen/templates/swift` and
  `tools/codegen/templates/forge/swift`), the Swift record and payload types (`static_lowering.rs`'s record
  definition, `forge/composed_lowering/swift.rs`'s, `event_schema.swift.jinja2`), the
  `ComposedSpelling::record_starts_at_zero` hook (`forge/composed_lowering.rs`) and its refusal, the whole-union
  copy of `static_lowering.rs::whole_union_copy` on every lane, and the committed Swift trees those generate.

## Context

**Two refusals on one lane.** The Swift machine lowering of ADR 0092 (step 4) landed with two constructs refused
by name, where every other lane lowers them:

1. **A record that holds a union field.** A Swift record is generated as `struct R: Equatable, Sendable,
   SceDefault` with `public init() {}` and an initializer on every field (`static_lowering.rs` and
   `composed_lowering/swift.rs`, the record definitions: "Every field has a value at its zero, so the record is
   `SceDefault`"). A union has no value to write there (ADR 0092, amendment of 2026-11-07), so a record that
   holds one is refused through `ComposedSpelling::record_starts_at_zero`, whose own comment names the cause: "a
   Swift record is `SceDefault`, which a checked read of an element not there answers ... A backend that builds a
   record whole only (Rust) has no such record to refuse."
2. **An index read of a list of unions** (`us[i].kind`, or a whole `us[i]`). A Swift machine reads an element
   through `Checked.at(sceFailure, xs, i, fallback: zero)` or `Checked.atDefault(sceFailure, xs, i)`
   (`expr/swift.rs`, the `CheckedOp::Index` arm), which answers the element type's zero for an index outside the
   list. A union has none, so the read is refused (`expr.rs::reject_zeroless_element_reads`).

**Both come from one cause, and it is not the union.** The Swift lane lowers a failure the way C++ and Go do: each
checked operation records the failure in a `Failure` object and answers a value of its type, the statement runs on
to its end, and the generated code checks the record after it (`Checked.swift`'s header; the generated statement
`{ () -> Bool in let sceFailure = Failure(); let sceValue: UInt8 = Checked.at(sceFailure, self.vPicked, 0,
fallback: 0); if sceFailure.failed { ... return true }; self.vFirst = sceValue; return false }()`). That protocol
needs, at every point that can fail, a value of the point's type that nobody wrote, and the runtime grew one
helper per way of naming such a value:

| Where a failure stands | What the Swift lane writes in its place |
|---|---|
| a number, a bool, a string, bytes | `fallback: 0` / `false` / `""` / `[]` (`swift::zero_of`) |
| an optional | `fallback: nil` |
| an enum | `Checked.takeCase`: the first case (`allCases.first`) |
| a record, a list | `Checked.takeDefault`, `Checked.atDefault`: `T()`, which needs `SceDefault` and `init()` on every record |
| a union | nothing: refused |

The record's `init()`, its field initializers (an enum field starts at `allCases[0]`), the `SceDefault` protocol,
`takeCase`, `takeDefault`, `atDefault` and the `fallback:` parameters exist only to feed this protocol. The union is
the first type for which no such value can be named; it is not the first type for which naming one was wrong.

**The language already says there is no zero.** docs/SCE_ACCEPTED_SUBSET.md section 2.15: "Every variable
declares its initial value; no zero, empty string or first variant stands in." SCE_FORGE.md section 3.4.1: an
overflow, a division by zero and an index outside a collection "are not values ... so no backend may produce
one". ADR 0092's amendment applies the first sentence to a union. The Swift lane's fillers contradict the spirit
of both: they are values of the language's types, made by the backend, that stand where the language says there is
no value. They are never observed only because the generated code commits after the check, an ordering
convention of the emitter that no type enforces.

**Swift is the one lane whose language does not support the protocol.** C and Go define a value for every type
(C's zero bytes, Go's zero value; the Go Programming Language Specification, "The zero value"), and C++
value-initializes every type the generator writes (`T{}`; a `std::variant` holds its first alternative). In those
languages a filler is the language's own, written by no one and needing no name, so the state-passing protocol
costs nothing per type. Swift has no zero value: it requires every stored property to be initialized before use
(definite initialization) and gives a type a no-argument initializer only when one is written. In Swift the
protocol has to invent a value per type, and fails at the first type that has none. Swift has, instead, what C,
C++17 without exceptions and Go do not: a failure channel in the expression itself, `throws` and `try`.

## The textbook structure

**A failure is an abrupt completion.** ECMA-262 defines every evaluation's result as a Completion Record, normal
with a value or abrupt (`throw`) with a reason, and every compound step propagates an abrupt completion of its
operand before using it (ECMA-262, section 6.2.4 "The Completion Record Specification Type"; section 5.2.3.4,
the `?` shorthand for ReturnIfAbrupt). The forge expression language is a typed subset of ECMAScript, and W3C SCXML
says what an abrupt completion does to executable content: the element raises `error.execution` and the rest of
its block is not processed (§scxml-4.9), and a condition that cannot be evaluated is false (§scxml-5.9). An abrupt
completion has no value; nothing downstream of it runs.

**Exceptions are an effect, not a value of the result type.** In denotational terms a computation that may fail
denotes in `T + E` (the exception monad, Moggi, "Notions of computation and monads", Information and Computation
93(1), 1991), not in `T`: the failure is the other summand, and `bind` does not apply the continuation to it. A
lowering that answers a `T` for a failure embeds `E` into `T`, which is only defined when `T` is inhabited by a
value the program can name and only sound when no continuation observes it.

**Each language's native channel.** Rust spells `T + E` as `Result<T, E>` and its bind as `?`; Swift as a function
`throws(E) -> T` and its bind as `try` (The Swift Programming Language, "Error Handling"; typed throws,
SE-0413, Swift 6.0); Kotlin and Python as an exception; ECMAScript as `throw`. A Swift `throw` is not stack
unwinding: "the performance characteristics of a throw statement are comparable to those of a return statement"
(The Swift Programming Language, "Error Handling"), and a typed throw carries its error without an existential box
(SE-0413, "Motivation"), which is what Embedded Swift needs. C11, C++17 built without exceptions and Go have no
expression-level non-local exit; their standard encoding of `T + E` is state passing (an error flag beside a value
of `T`, as C's `errno` convention and Go's `(T, error)` with its zero value), sound in those languages because
every type has the language's own value to fill the `T` with.

**One semantics, lowered per language.** ADR 0092 section 7 gives one sum type and lowers it to each language's
own (an `enum`, a sealed interface, a `std::variant`, a tagged struct). A failure is the same kind of choice: one
rule of the language, and on each backend the construct that language has for it.

**Narrowing is over stable paths.** Occurrence typing narrows a name whose value cannot change between the test
and the read (Tobin-Hochstadt and Felleisen, ICFP 2010; Kotlin's smart casts apply to stable values only, The
Kotlin Language Specification, "Smart casts"). `us[i]` is not one: `us` and `i` are separately assignable. The
pattern-matching languages narrow by binding the value to a new name (`case .absolute(let r)`, `if let`), and the
statechart's binder is a `<foreach>` item or a variable a whole union is copied into (ADR 0092 section 6.1 item 5).

## Decision

**A failure is an abrupt completion: it has no value, nothing stands in for it in the language, and no type has a
zero. Each backend lowers abrupt completion to its language's own channel: Rust, Swift, Kotlin, Python and the
Interpreter to the language's effect (`?`, `try`, `throw`, `raise`), with no value at the failure; C11, C++ and Go
to state passing, where the value beside the failure flag is the language's own default of the type, never one the
generator names, and is never committed. Swift moves from state passing to typed throws (`throws(AlgorithmError)`),
its records and payloads lose their zero (`SceDefault`, `init()`, field initializers) and are built only whole, and
the two refusals disappear as consequences, not as special cases. Whole-union copy from a list element lowers on
every lane.**

### 1. The language rule (every backend)

1. **A failure has no value.** An operation of SCE_FORGE.md section 3.4.1 that fails (an overflow, a division by
   zero, a narrowing that does not fit, a capacity exceeded, a precondition, an index outside its collection, a
   may-fail call that fails) completes abruptly. Evaluation is left to right; the first abrupt completion ends the
   evaluation of the expression around it, and no operand after it is evaluated. `a && b` and `a || b` evaluate `b`
   only where `a` decides nothing, and `c ? t : e` only the branch `c` chooses.
2. **What an abrupt completion does is where it stands:** in an algorithm, the algorithm fails with that failure
   (section 3.4.1, unrenamed through calls); in executable content, the element raises `error.execution` and its
   block ends (§scxml-4.9), except a host call's arguments, which raise in the call's place without ending the
   block (as today, docs/SCE_ACCEPTED_SUBSET.md section 2.15); in a condition, the condition is false and
   `error.execution` is raised (§scxml-5.9); in a `<donedata>` `<param>`, the pair is left out (§scxml-5.7.1).
3. **A statement that completes abruptly has no effect.** An `<assign>`, an `<sce:append>`, a record built from
   `<sce:set>`, a `<send>` whose content or `<param>` fails: nothing is written, appended, built or sent.
4. **No type has a zero.** No construct of the language yields a value nobody wrote: not a variable (docs/
   SCE_ACCEPTED_SUBSET.md section 2.15, unchanged), not a record field, not an element read outside its list, not a
   failed call. ADR 0092's amendment ("a union variable has no default value") is this rule applied to a union.
   A schema-declared default of a field added by a revision (ADR 0086 section 10.3) is a value the document writes
   and is not a zero.

This rule is what SCE_FORGE.md section 3.4.1 and the accepted subset already say case by case; this ADR states it
once, and section 3.4.1's paragraph on the contract cites it.

### 2. The two lowering families

| Family | Backends | Abrupt completion is | The value at a failure |
|---|---|---|---|
| Effect | Rust, Swift, Kotlin, Python, Interpreter | the language's own: `Result` + `?`; `throws(AlgorithmError)` + `try`; `AlgorithmFailure` thrown; `AlgorithmFailure` raised; a JavaScript `throw` | none exists |
| State passing | C11, C++, Go | a recorded failure (`sce_failure_`, `AlgorithmFailure&`, `*algorithm.Failure`) checked after each operation that can record one | the language's own default of the type (`{0}`, `T{}`, Go's zero value), never one the generator names |

1. **A backend whose language has an expression-level failure channel uses it.** That is the rule that puts Swift
   in the first family. A state-passing backend is one whose language has none that the backend can use (C11; C++,
   whose forge code uses no exceptions, SCE_FORGE.md section 3.4.1's table; Go, whose `panic` is not a failure
   channel).
2. **The obligation of a state-passing backend.** The value beside a recorded failure is a dead store: the
   generated code computes every value of a statement into locals and commits only when no failure was recorded
   (section 1 item 3), which C++ and Go already do. The value is spelled by the language's value-initialization of
   the type and never by a literal or a case the generator chooses, so no SCE value is invented: a C++ union's
   filler is the `std::variant`'s first alternative because C++ makes it so, and no SCE rule reads it. A C++
   record or union whose type would not be value-initializable is no type the generator writes (each case is a
   struct of its own, ADR 0092 section 7 item 2).
3. **The family is the backend's, not the construct's.** No backend lowers some failures one way and others the
   other way.

### 3. Swift lowers abrupt completion to typed throws

1. **The runtime.** Each checked operation of `Checked` takes no `Failure` and `throws(AlgorithmError)`:
   `add`, `sub`, `mul`, `div`, `rem`, `neg`, `narrow`, `bounded`, `within`, and the element read
   `at<T, I: BinaryInteger>(_ xs: [T], _ i: I) throws(AlgorithmError) -> T`, generic in an unconstrained `T`.
   `found` throws `AlgorithmError` too. `Failure`, `SceDefault` and its conformances, `atDefault`, `take`,
   `takeCase`, `takeDefault` and every `fallback:` parameter are removed.
2. **One spelling of a call that throws.** Every call that can throw is written `(try f(...))`, marked where it
   stands: the parentheses let it stand as any operand, Swift refusing a bare `try` to the right of a binary
   operator. A construct that runs its operand in a closure (an autoclosure of `&&`, `||` and `??`, a closure the
   generator writes) does not take a throwing operand into the standard library's `rethrows`, which may erase the
   error's type: where the operand throws, it is written through the runtime's own short-circuit,
   `Checked.and`, `Checked.or` and `Checked.coalesce`, each `throws(AlgorithmError)` over a
   `() throws(AlgorithmError) -> T` closure, and a closure the generator writes is itself called with `try`. Where
   the operand does not throw, Swift's own operator is written as before, so a `try` never covers nothing.
3. **Algorithms.** A `may-fail` algorithm is `func f(...) throws(AlgorithmError) -> T`; its body records nothing and
   checks nothing after a statement, because no statement runs after a failure. A `<sce:require>` is
   `guard cond else { throw AlgorithmError.precondition }`. An algorithm that does not declare `may-fail` does not
   throw (its operations are proven, section 3.4.1, "Enforced").
4. **Statechart statements.** The machine's dispatcher keeps its contract with every lane (a statement that can
   fail is an expression that answers whether it failed, so the block can end; §scxml-4.9), and Swift spells it
   with no `Failure`:

   ```swift
   if ({ () -> Bool in do { let sceValue: UInt8 = (try Checked.at(self.vPicked, 0)); self.vFirst = sceValue }
         catch { engine.raise(...); return true }; return false }()) {
       break sceBlock  // §scxml-4.9: the error ends the block
   }
   ```

   The value is computed before the write and the write is in the `do` after it, so a failure leaves the variable
   as it was by Swift's own rule, not by the emitter's order. A condition answers its value from the `do` and
   `false` after raising in the `catch`; a host call's arguments are computed into locals in the `do` and the host
   called there, the `catch` raising in the call's place without ending the block; a `<send>`'s and a
   `<donedata>`'s value is computed in a `do` whose `catch` is what the template did where `sceFailure.failed` held.
5. **Adapters.** A machine's adapter of a may-fail algorithm throws what the algorithm throws and is called as any
   throwing call is; it builds the machine's record or union from the algorithm's whole, so it needs no zero either.
6. **The error message** a statement raises is unchanged by this ADR.

### 4. Swift records and payloads are built only whole

1. A Swift record (`static_lowering.rs`'s and `composed_lowering/swift.rs`'s record definitions) and an event
   payload struct (`event_schema.swift.jinja2`) declare their stored properties with no initializer, have no
   `init()` and do not conform to `SceDefault` (which no longer exists). Each has its memberwise initializer, one
   parameter per field in the schema's order, and nothing else constructs one.
2. Every construction is whole: a record variable's `<sce:set>`s become one memberwise call whose arguments are
   computed first, so a failed field builds nothing (section 1 item 3); a payload is read whole by the runtime's
   reader and built by the same call; a saved state's `fromSaved` already builds by it. Swift's definite
   initialization then checks at compile time what ADR 0092 section 6.1 item 5 and section 2.15 require: every
   field written, none left at a value nobody wrote.
3. A record that holds a union field (or a list of unions, or an optional union) is then a struct with a field of
   the union's enum, built by the same call. Nothing about it is refused. The refusal that named it is removed.
4. A field of an existing record is written as today (`r.f = v`, or through `SceOptional.proven` for an optional
   one), after its value is computed.

### 5. Reading a list of unions at an index

1. **On Swift**, `us[i]` is `(try Checked.at(self.vUs, i))`, so `us[i].kind` reads the tag of an element that
   exists and fails `out-of-range` for one that does not, as on every other lane. The refusal of
   `reject_zeroless_element_reads` is removed.
2. **An element at an index is not a narrowing subject**, unchanged (ADR 0092 section 6.1 item 2; ADR 0055
   section 3): `us[i].count` stays `expression/union-read-unproven` on every lane, since `us` or `i` may be
   assigned between the test and the read. The repair the diagnostic names is to bind the element: a `<foreach>`
   item, or a union variable the element is copied into whole and then tested.
3. **The whole copy lowers on every lane.** ADR 0092 section 6.1 item 5 admits `<assign location="u"
   expr="us[i]"/>`; `static_lowering.rs::whole_union_copy` refuses it on every target ("a union read through an
   index has no ... lowering of a whole copy yet"). It is lowered on all eight: the element is read by the lane's
   checked read (section 3.4.1, `out-of-range`), copied into `u`'s type by the copier the other places already use,
   and committed only if the read completed normally.

## Landing order

1. **This ADR and the documents**: SCE_FORGE.md section 3.4.1 (the rule of section 1, the table's Swift row and
   the two families), docs/SCE_ACCEPTED_SUBSET.md section 2.15 (the Swift paragraph), ADR 0092 section 7 and its
   amendment (a pointer to section 1 item 4 here).
2. **Swift, sections 3 and 4 in one change**: the runtime, the expression, algorithm, statement and template
   lowering, the records and payloads, the removal of the old API and of the two refusals, and every committed
   Swift tree regenerated. The runtime's old API has no caller once the generator moves, and the generated trees
   are committed beside the generator, so a change that kept both would hold an API nothing calls; one change
   keeps every commit building. A Swift host that built a payload or a record with `init()` and field writes
   migrates to the memberwise initializer.
3. **Every lane**: the whole-union copy from an index (section 5.3).
4. **Fixtures**: `static_union` gains a record variable whose record holds a union field (built, narrowed, saved and
   restored), an index read of a list of unions in range and out of range (the variable unchanged, the block ended,
   `error.execution` raised), and a whole copy from an index followed by narrowing; its scenario is replayed on all
   eight lanes. A conformance algorithm over `list<union:...>` reads at an index with a case that `"fails":
   "out-of-range"`.

**Where the verdict is read.** `sce-build`'s `swiftc` type checks are skipped where no `swiftc` is installed. The
compile verdict is the Swift packages (`scripts/test_swift_backend.sh`), run where the toolchain `bx.toml` pins
(`[platform.linux.tools.swift]`, Swift 6.4) is installed, and on the CI lane that installs it.

## Decided while landing steps 3 and 4 (2026-11-13)

1. **The element is read by the read every lane already has.** `StaticTarget::element_at` is the checked read of
   an index (`record_at`, which names it for a list of records) on every lane but Rust, whose element owns its parts
   and is read by reference (`at_ref`) and cloned out of the list. The copy is the union copier's, and the write is
   the lane's own receiving write of a value held in a local of the variable's type, so a read outside the list
   writes nothing, raises `error.execution` and ends the block on every lane.
2. **A list itself reached through an index stays refused by name**, as the whole copy and the loop over such a list
   are (ADR 0086 section 7.3): `place_text` spells no element, and the refusal names the construct.
3. **Step 4 lands the index read, its failure and the narrowing of the copy** in `static_union` (the event
   `shapes.picked`), replayed on all eight lanes. Two of its items rest on lowerings this ADR did not land:
   - A record that holds a union is held by a statechart only as `optional<record:R>` written whole by a lift (ADR
     0087 "Landing order" item 8, `ComposedLowering::records`), which Rust and Kotlin lower and the other lanes
     refuse by name. Its fixture follows that item on each lane.
   - An algorithm's slot holds no `list<union:U>` on any lane (ADR 0092, a union inside another type), and the
     conformance manifest has no argument of that type, so the conformance algorithm over one follows that
     extension.

### Still open (2026-11-16)

The three items the decisions above defer are this ADR's open debts, and each waits on a lowering that is not this
ADR's:

1. **A record that holds a union field, on Swift, Python, Go, C++ and C11**, and the non-optional record variable
   holding a union on every lane. Each lane's slice is ADR 0087 "Landing order" item 8 for that lane (its row of
   `ComposedLowering::records`, the saved form of a record that holds a composition, the lift of a value read whole
   and the replay of `static_lift_list.json`), after which `static_union` gains the record variable of step 4 on that
   lane. The non-optional record variable needs what decision 1 of that item's "Decided while landing" defers: a
   statechart that can build such a record where it is declared.
2. **The conformance algorithm over `list<union:...>`**: the algorithm slot of a list of unions on every lane (the
   `value_type.rs` case "a list of unions is held by neither yet", `algorithm_view`), then a manifest argument form
   for such a list in `tests/forge/conformance/fixtures.json` and `numerical_reference.json`, then the fixture of
   step 4 with its `"fails": "out-of-range"` case.
3. **A union read through an index of a list itself reached through an index** (`xs[i].us[j]`, `uss[i][j]`).
   `place_text` spells no element, so the list is refused by name. The lowering is a spelling of the inner list as
   the lane's checked read of the outer element (`element_at`, which nests on Rust, Kotlin, C++, Python, Swift and
   C11 as written) with the field read after it. Go's checked read takes a slice (`scealgorithm.At(&f, xs[:], i)`),
   and a fixed array field of the value it answers is not addressable, so Go needs the element held in a local before
   its field is sliced. The fixture is a second index read in `static_union`, in range and out of range at each level.

### Landed of the open items (2026-11-16)

Item 1, every generated lane's slice of ADR 0087 "Landing order" item 8 and the Interpreter's, item 2 and item 3
have landed; the rest of item 1 stands as written above: `static_union`'s record variable holding a union, which
reads a field of a composed record variable in a guard, and the non-optional record variable.

1. **Each generated lane holds a variable of a record that holds a composition.** The rows of Go, Python, C++, C11
   and Swift in `ComposedLowering::of` hold `records`, beside Rust's and Kotlin's, and each lane replays
   `scenarios/static_lift_list.json` and is off `NOT_YET_LOWERED`. No lane needed a lowering of its own: the
   composed walk each lane already spelled for a union read the record whole through the runtime's whole-value lift
   (`Lifted::Whole`), and wrote and read back the records a union's cases hold, a list held to its lower count, by
   the saved form beside the record's type (`ComposedSpelling::saved_record_ext`). Two things were decided while
   landing it:
   - **The optional value of such a record is declared beside the record**, as a union's is: a lane that declares a
     type per shape of a composition (C11) answers it from `take_declared` once the variable's type is named, and the
     variable is read by the view a union variable is (`StaticTarget::whole_value_view`, which C11's plain data reads
     by value).
   - **A C scenario may read each variable out of the machine's saved text.** The C11 replay compared a variable
     through a reader per field, which walks no record that holds a list of records; a driver that gives the harness
     its machine's saved text (`sce_scenario_driver_t`'s `saved`) has each variable a step states compared, as any
     JSON value, with the value that text holds it as, which is the one spelling of a composed value every lane
     shares and the one the Go and C++ replays already read.

   `static_union`'s record variable whose record holds a union landed 2026-11-16 (`held`: lifted, refused at the
   union's tag inside the record, narrowed by its tag where the record is proven present, saved and restored, on
   the seven lanes and the Interpreter), with the reads of a composed record variable's fields in a guard and an
   assignment it rests on (ADR 0087 "Landing order" item 8, its last bullet). What is left of item 1 is the
   non-optional record variable of decision 1 of that item.

   The non-optional record variable landed 2026-11-17, by ADR 0087 "Decided while landing item 8" decision 10: a
   `record:R` variable of a record that holds a composition is built where it is declared by definite assignment,
   each composed field starting at the one value its type has without a writer (absent, or an empty list of no
   lower count) and a field with none (a union, a record, a list of a lower count above 0) refused by name with
   the repair `optional<record:R>`, so no type is given a zero. `static_union`'s `board` holds it on the seven lanes
   and the Interpreter. Item 1 is closed.

   Superseded by the paragraph above, kept as it was written: what was left of item 1 was `static_union`'s record
   variable whose record holds a union, narrowed after the lift writes
   it, which reads a field of a composed record variable in a guard (ADR 0087 "Landing order" item 8, its last
   bullet, which no lane lowers yet), the non-optional record variable of decision 1 of that item, and the
   Interpreter's row (`ComposedLowering::ECMASCRIPT`), which holds no `records` yet. A record that holds a union
   field is lifted and saved by the walk above on every generated lane already; the fixture that holds one waits on
   the field read, so its variable is narrowed as step 4 asks. The Interpreter's row holds `records` since
   2026-11-16: its lift already read a value whole by the walk (`Lifted::Whole`), its record is the plain object of
   its fields, and it saves no state, so the row flipped and `static_lift_list` left `NOT_YET_LOWERED`, its scenario
   found by the Interpreter's scan of the scenarios.
3. **A union is taken whole through an index of a list itself reached through an index**, on every generated lane.
   The text is read as the place it starts at and each element on the way, with the fields after each that reach the
   next list (`expr::written_elements`), and each index is read by the lane's checked read in turn, the outer first
   (`StaticTarget::element_within`), so an index outside either list fails the copy, writes nothing and ends the
   block. `static_union` picks a shape through a group's list (`shapes.grouped`) and through a row of a list of rows
   (`shapes.rowed`), in range and past the range at each level. Decided while landing it:
   - **The reads nest as written on Go too.** The premise above was wrong: a Go list, a statechart's or a payload's,
     is a slice (`ComposedSpelling::list_type`, `[]T`), and a slice expression takes a slice whether or not it is
     addressable (the Go Programming Language Specification, "Slice expressions": only an array must be), so
     `scealgorithm.At(&f, scealgorithm.At(&f, xs[:], i).us[:], j)` is Go as written, and no local is needed.
   - **Rust reads through the outer reference.** Rust's element read answers a reference (`at_ref`), so a list of
     lists is read through it as it is and a field's list through a borrow of the field
     (`RustTarget::element_within`).
   - **A field of a union on the way is refused by name**: it is a member of no proven case, since an element at an
     index is no narrowing subject (section 5.2); the repair is to copy the element whole and test its tag.
2. **An algorithm holds a list of unions, and the conformance algorithm over one reads at an index** (item 2, landed
   2026-11-16). `algorithm_view` admits `list<union:U>` as a parameter, a buffer local and a return on every lane,
   held in the containers a list of records is (`ListSpelling`, the element the type the union's unit declares).
   `sce:std/time/resolve_date_at` copies the expression at a position whole and hands it to `resolve_date`; the
   manifest writes the argument as `{"list_of": {"union": "<union fixture>"}}`, and its reference cases, a model's in
   `gen_cases.py` beside seven hand cases, fail `out-of-range` past the list. Decided while landing it:
   - **The element at an index is bound before it is read, in an algorithm as in a statechart** (section 5.2). A union
     local takes `init="xs[i]"`, a statement of its own (`AlgorithmStmt::UnionCopied`, beside `UnionVar` as
     `RecordFromCall` is beside `RecordVar`), held by the judge to an element of a list of its own union by the
     document's identity; and an `<sce:foreach>` item over a list of unions is a union the narrowing tests, as a
     parameter is (`algorithm_unions`). `xs[i].kind` and `xs[i].f` are refused inside any expression, naming the two
     bindings. Making the element a narrowing subject was rejected above ("Make `us[i]` a narrowing subject").
   - **The copy is in a `may-fail` body only.** The element is read by the lane's checked read of an index, whose
     `out-of-range` only a body that may fail hands on; an unchecked read in a body that may not fail would trap.
   - **Each lane's checked read takes the element as it is.** Rust reads a union by reference and clones it out
     (`at_ref(..)?.clone()`, a union being no `Copy` type); C11's filler beside a recorded failure is the struct's own
     zero, `(__typeof__(read)){0}`, the tag its first member (section 2.2); Kotlin reads a buffer of unions by the
     `List` overload, not a slot reader; C++, Go, Python, Swift and the Interpreter read it by the read every element
     takes.
   - **A union is appended by the name that holds it**, of the list's own union document, as a record is appended by
     name; Rust hands a clone, as a union handed to a call is.
   - **A list of unions is an argument of the conformance manifest only.** No fixture answers one: no fragment compares
     two values of a union, which no backend compares alike (docs/adr/0086, section 6.1).

### A record copied from an element (2026-12-09)

An algorithm reads every field of an element of a list of records at an index, `xs[i].f` (SCE_FORGE.md section
4.12): a number, a `bool`, a value of an enum, a value that may be absent (tested and read with a default, its
`.value` refused, an element at an index being no narrowing subject, section 5.2) and a text, each as the same field
of a record the body names. The element whole is bound before it is read, by the rule of section 5.2 for a union:

1. **It stands only as the `init` of a record local of the list's own record**, `<sce:var name="e"
   type="record:Pair" init="pairs[i]"/>`, the statement that receives a record from a call (`RecordFromCall`), in a
   `may-fail` body only, for the reason given for a union: the read is the lane's checked read of an index. The judge
   (`expr::judge_record_element_copy`) holds the list's element to the local's schema by its identity, and refuses
   any other element, a body that declares no failure, and any other index read, by name.
2. **Each lane copies the element as it copies a record it holds, which every lane's rule allows.** Rust reads it by
   reference and clones it out (`at_ref(..)?.clone()`), a record holding a text being no `Copy` value; C11 copies
   the struct its checked read yields, the filler beside a recorded failure `(__typeof__(read)){0}`, as a union's;
   Python takes `sce_algorithm.copied` of the payload object, since a record local's fields are written in place and
   a write would otherwise reach the caller's list (a union local is never written, so its copy needs none); C++,
   Go and Swift copy the value they read, Kotlin's data class and the Interpreter's object are written by replacing
   them, so neither lane needs a copy.
3. **Nowhere else.** The element as an operand, an argument of a call, a value appended or a value returned is
   refused (`expression/unsupported-construct`), as a record is everywhere but by its name: a lane lends a record by
   reference only where it is a place, and C11's checked read is a conditional, a value with no address, so a lend of
   the element read at an index has no form there. Binding it first gives every one of those uses a name.

## Consequences

- Swift needs no value nobody wrote, for any type. The two refusals go, and so does the reason any later type
  (a quantity, a nested union, a record that holds one) would have hit the same wall.
- The generated Swift holds no `Failure` per statement, no `fallback:` and no dead filler. A failed operation
  evaluates nothing after it, where state passing evaluated the rest of the expression on fillers.
- Section 1 item 3 is held by the type checker on Swift (a `try` that throws leaves the assignment after it
  unexecuted) instead of by the emitter's order of statements.
- The three `preconditionFailure` paths for a foreign error in `Checked.swift` go: typed throws makes the closed set
  of failures a compile-time fact, as `Result<T, AlgorithmError>` does on Rust.
- A Swift host's code that built a payload or record with `init()` and field writes migrates to the memberwise
  initializer. No wire, saved-state or schema surface changes.
- C11, C++ and Go are unchanged in kind; their filler becomes a stated obligation (section 2.2) instead of a habit.
- Every lane gains the whole-union copy from an index that ADR 0092 admitted and none lowered.

## Alternatives rejected

- **Give a union a zero** (its first case, or a case the document marks `sce:default`). It is the value ADR 0092's
  amendment refused: a shape no author wrote, moving with the enum's order; and it fixes the union while leaving the
  protocol that needs a zero for every type.
- **Answer `T?` from the checked read and unwrap after the check** (`Checked.at(...)!`, or an implicitly
  unwrapped optional in the record). The force unwrap is a trap the emitter's ordering keeps unreached, which is
  the state-passing protocol with a crash where its filler was; an implicitly unwrapped field is a companion state
  the type admits and the language does not (ADR 0055, "never a companion flag that admits impossible states").
- **A `Never`-returning filler** (`fallback: fatalError()`). Generated code that traps, which SCE_FORGE.md
  section 3.4.1 forbids ("never a trap"), reached only if the emitter's order is wrong.
- **A record built field by field from an `init()` whose union field is optional storage.** The same companion
  state as above, inside the record.
- **Untyped `throws`.** The catch then needs a branch for an error that cannot occur, the error is boxed in an
  existential, and the closed set of failures is a convention again. Typed throws (Swift 6.0, which every Swift
  package here declares as its tools version) is the spelling of `Result<T, AlgorithmError>`.
- **One `try` at the head of each statement** instead of one at each call. A `try` does not reach into a closure
  body, so the closures the generator writes would need one of their own whether or not they throw, and a `try`
  over nothing is a warning on every statement that cannot fail.
- **One family for every backend.** Moving Rust, Kotlin and Python to state passing would give them fillers their
  languages do not need; moving C11, C++ and Go to effects would need exceptions in C++ (which its forge code does
  not use), `panic` as control flow in Go, and `setjmp` in C. The language has one rule and each backend its own
  channel, as ADR 0092 section 7 has one sum and each backend its own type.
- **Make `us[i]` a narrowing subject**, invalidated by an assignment to `us` or `i`. The path is unstable by
  construction, and the binding repair already exists in the language; widening the subject set would make the
  narrowing analysis track index expressions for no construct it cannot already express.
- **Keep the two refusals and document them.** A lane that refuses what every other lane builds is a limit dodged,
  and its cause stays to refuse the next type.

## Open questions

None is put to the owner: each fork above was decided by the standing rule, and the rejected branch is recorded
with its reason.

## Amendment of 2026-11-16: a refused decode answers the kind that refused it

Decided under the same standing rule, and not put to the owner.

**Context.** A codec's decode is a partial function from bytes to a value: its codomain is the value or the
reason no value is there. Four backends kept the reason (Rust's `Result<T, CodecError>`, a C11
`sce_forge_codec_status_t`, Go's `(T, error)` over `codec.Err*`, Swift's `throws(CodecError)`). Three did not:

- Kotlin answered `T?`, `null` for every refusal; a bound's refusal was written to a mutable record on the
  cursor (`SceCursor.lastRefusal`), a VLE's overflow to a flag beside it (`lastVleOverflow`), and a CBOR or
  content-line refusal to a global, unsynchronised `Cbor.lastError` / `ContentLine.lastError`, which two
  decodes on two threads overwrite;
- C++ answered `std::optional<T>`, `std::nullopt` for every refusal, with the same cursor record and flag, and
  its CBOR readers kept no reason at all;
- Python raised the typed `CodecError` subclass inside the decode and caught it at the decode's edge into
  `None`.

`null`, `nullopt` and `None` are a value of the result type standing where the language says there is none:
section 1 item 4 of this ADR, and the case it was written against. A caller could not tell a frame cut short
(`NeedMoreBytes`, which it resumes by appending bytes) from one no bytes make whole, and a reject vector of the
conformance oracle could assert only that those three refused, not why. The records beside the sentinel are
the companion state ADR 0055 refuses: a flag that admits an impossible pair (a `null` with no record, a record
left from an earlier decode over the same cursor).

**Decision.** Every backend's decode answers the kind that refused the frame, in its language's own channel for
a computation that can fail, and every runtime declares one vocabulary of those kinds.

1. **One vocabulary, from one source.** The decode-side kinds are `CodecFailure` in
   `sce-build/src/forge/codec_failure.rs`, each with its oracle wire name: `need-more-bytes`,
   `length-out-of-range`, `too-many-elements`, `vle-width-overflow`, `invalid-utf8`, `undeclared-enum-value`,
   `capacity-exceeded`, `variant-arm-not-built`, the five `cbor-*` and the six `line-*`. Each runtime's name of
   a kind is derived from the wire name by its language's rule (`CodecFailure::runtime_name`: PascalCase for a
   Rust, C++, Kotlin or Python declaration, lowerCamelCase for a Swift case, `SCE_FORGE_CODEC_` + upper snake
   case for C11, `Err` + PascalCase with `VLE` and `UTF8` in capitals for Go), and
   `every_runtime_declares_every_failure` reads each runtime's error type and fails on a kind one lacks or
   spells another way. A runtime declares every kind, the ones its decodes never answer included
   (`CapacityExceeded` where containers grow, `VariantArmNotBuilt` where every arm is kept), as gRPC's status
   codes are one table every language's library declares whole: a caller of any lane matches one set.
2. **The channel is the language's.** Rust `Result`, Swift typed throws, Go `error`, C11 status and Python
   exceptions as before, with Python's funnel into `None` removed: `decode` raises the subclass that names the
   refusal (a CBOR or content-line decode restores the cursor first, as it did). C++ answers
   `::SCE::Forge::Decoded<T>`, the C++17 spelling of `std::expected<T, CodecError>` (C++23, P0323) with that
   type's member names, so a move to the standard type is a rename. Kotlin answers `Decoded<T>`, a sealed
   `Ok(value)` / `Refused(error)`, with `valueOr { r -> return r }` as its `?`.
3. **Every reader below the decode answers the same way.** The C++ cursor's `read_vle_*` and every CBOR and
   content-line read answer a `Decoded`; the Kotlin cursor's `readVle*`, `Cbor` and the content-line reader
   and property answer a `Decoded`. `SceCursor::refuse`, `last_refusal`, `last_vle_overflow`,
   `SceCursor.lastRefusal`, `lastVleOverflow`, `Cbor.lastError`, `ContentLine.lastError`,
   `ContentLineReader.failed` and the C++ `Reader::failed` / `error()` and `Property::error()` are removed:
   nothing records a reason beside a value.
4. **Every kind is asserted by name.** `CodecFailure::symbol` is the expression a caller compares a refusal
   with on each lane, and the conformance harness of every lane asserts each reject vector's kind with it. The
   corpus gains the kinds no vector named: `invalid-utf8` (`codec_present_if_string`),
   `undeclared-enum-value` (`codec_group_enum`) and `cbor-too-deep` (`codec_cbor_map`).

**Why a sealed result on Kotlin, where section 2 throws.** Section 2 lowers an algorithm's failure, an abrupt
completion of a computation that was meant to succeed, to Kotlin's exception. A decode's refusal is not that:
it is half of the decode's codomain, the expected outcome of reading untrusted bytes, and on a stream the
commonest one (`NeedMoreBytes` on every partial frame). The Kotlin language's own guidance answers such a
failure with a value the caller is made to handle (the `toIntOrNull` family; R. Elizarov, "Kotlin and
Exceptions", 2020: a domain failure is a sealed result, an exception a logic error), and the codec's encode
already answers its refusal as a value (`CodecError?`), so the two halves of one codec API answer alike. A JVM
exception would also capture a stack trace per partial frame. C++ decides the same way for the same reason
and because its forge code uses no exceptions (section 2).

**Rejected.**

- *Keep the sentinel and record the reason on the cursor, for every kind.* It is the state this amendment
  removes: a reason beside a value, which a caller must remember to read, and which an earlier decode over the
  same cursor leaves standing.
- *Throw on Kotlin* (`CodecException(error)`), as section 2 does for an algorithm: above.
- *A `Decoded` that is a `std::variant<T, CodecError>` handed to the caller*: the caller then names
  `std::get_if<0>` where `std::expected` names `*` and `error()`, and the move to the standard type is a
  rewrite instead of a rename.
- *Declare in each runtime only the kinds its decodes answer*: a caller matching across lanes would meet a
  different set per lane, and the table could not hold every runtime to it.

**Consequences.** Every consumer of a Kotlin, C++ or Python decode changes its call site
(docs/SCE_CODEC_CONSUMER_MIGRATION.md, "A refused decode answers the kind that refused it"). A C++ broadcast
log's `Malformed` read carries the kind (`LengthOutOfRange` for a stored length past the bound, the element
decode's kind otherwise). A Kotlin CBOR text that is not UTF-8 is refused as `InvalidUtf8`, as on Rust, Go,
Python, C11 and C++, where it was `CborMalformed`. No wire, schema or saved-state surface changes.

**Swift.** Swift's decode already throws `CodecError`, whose enum already holds `undeclaredEnumValue` and
`variantArmNotBuilt` (docs/adr/0072, amendment of 2026-11-16); it gains `capacityExceeded` for the one
vocabulary, which no Swift decode throws. A Swift positional decode refuses a closed enum's undeclared carrier as
`undeclaredEnumValue`, and the Swift conformance fragments assert each reject vector's kind by
`CodecFailure::symbol` (`CodecError.<case>`), as they asserted it by the hand-kept table this amendment retires.

## Amendment of 2026-11-25: a throwing call is grouped where its parent needs it

Section 3, item 2 wrote every throwing call `(try f(...))`, parentheses included, so it could stand as any operand
without the generator knowing where it stood. The Swift emitter now builds a tree and one printer decides every
parenthesis from the parent (`sce-build/src/forge/expr/swift_tree.rs`, the textbook unparsing rule the Rust emitter
took first), so the rule is restated in the printer's terms:

- A throwing call is marked `try` where it is evaluated, as before; nothing about which operations throw, the
  `Checked.and` / `Checked.or` / `Checked.coalesce` short-circuits or a `try` on a closure the generator writes
  changes.
- Its parentheses are the parent's decision: grouped where Swift's grammar refuses a bare `try` (the right of a
  binary operator, an operand that is not the whole of its statement, the text a caller splices as one operand), and
  bare where it stands alone, as an argument or as the whole of an expression. `(try Checked.mul((try
  Checked.add(count, step)), 2))` prints `(try Checked.mul(try Checked.add(count, step), 2))`.
- The text API that hands a Swift expression to a caller as text still hands it grouped, so a caller that splices it
  as an operand needs nothing more. `expr::swift::holds_throwing`, which read that text for a `(try `, is gone: the
  static lowering's optional map is handed whether the body of its closure can fail with the body (`Receiving`), and
  marks the `map` with `try` by that, not by the text.

## Amendment of 2026-12-17: a text may be the rest of its frame

A codec field of `sce:type="string"` was read only where a length before it measured it
(`sce:bit-size="length-ref"`). A downstream consumer's frame ends in a text whose extent is the rest of
the bytes its reader is given: a body embedded by `sce:length-from`, which the parent bounds by a size it
writes before it. So a text may now also be `sce:bit-size="tail"`, within its `sce:max-size` as a tail
byte string is; a text of a number of bits or a `vle` is still refused (`validation/attribute-rule-violated`
on `sce:bit-size`).

- **What the decode refuses.** The bytes the frame has left are the text, held to UTF-8 where the decode
  reads them and refused with `InvalidUtf8` where they are not, the kind a text of a stated length is
  refused with (the amendment of 2026-11-16). A frame past the text's bound is refused as a tail byte
  string's is. The encode writes the text's UTF-8 and nothing after it, so the frame ends where the text
  does. It writes the text its value holds as a text of a stated length is written, so it refuses nothing new.
- **Who prints it.** The Rust and the C11 printer print a text to the end of its frame; every other backend
  refuses a codec that holds one by name (`generate/unsupported-feature`, the field named), and a codec or
  a document that imports one with it, until it reads the text as a text. The Rust read settles the verdict
  of `core::str::from_utf8` of the bytes it took; the C11 read refuses them by `sce_forge_is_valid_utf8`
  before it copies them into the text's `char` array, and its encode writes that array as its bytes.
- **What holds it.** `tests/forge/resources/codec_text_tail.scxml` and
  `codec_text_tail_parent.scxml`, the second embedding the first by `sce:length-from`, with their frames
  and reject vectors written by `tests/forge/conformance/binary_model.py`, which refuses a text that is
  no UTF-8 as `invalid-utf8`; `sce-build/tests/a_text_to_the_end_of_its_frame_is_held_to_utf8.rs` holds
  the Rust and the C11 reads, a compiled C11 program over both codecs, and the refusal by name.

This is a step of the series docs/adr/0100 names in its amendment of 2026-12-17.
