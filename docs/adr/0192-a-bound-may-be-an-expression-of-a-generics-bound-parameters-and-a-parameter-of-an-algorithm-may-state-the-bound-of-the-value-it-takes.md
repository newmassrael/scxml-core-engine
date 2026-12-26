# ADR 0192 — A bound may be an expression of a generic's bound parameters, and a parameter of an algorithm may state the bound of the value it takes

- Status: Accepted (2026-12-05), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked. Amended 2026-12-26 (after D3: a local's bound is held).
- Date: 2026-12-05
- Amends:
  - ADR 0166 D2, whose bound parameter is written `[$N]` and `[J..$N]` alone: a bound may also be an expression of
    bound parameters (D1);
  - ADR 0086 §1 (the one type grammar), whose bound is a number or a named limit: the same expression stands there (D1);
  - SCE_FORGE.md §4.12, where an algorithm's parameter is a view that states no bound: a parameter may state one (D3).
- Extends: ADR 0186 D3, which names this record as the second of the two things its generics need (its item 2).
- Scope: `sce-build/src/forge/value_type.rs` (the bound and its reading), `sce-build/src/forge/check_once.rs` (D2),
  the elaboration of ADR 0166 D5 (D4), the check of an algorithm's call (D3), `schemas/sce-forge-ext.xsd`'s type
  pattern, and the forge-AST.
- Related: mass-licensing claim 23 (base64url and hex text of a byte string of any length).

## Context

ADR 0186 writes the base64url and the hex text of a byte string by two standard algorithms of one input bound,
`base64url_32` and `hex_32`, and names the general form: one generic document over the input's bound `N`, whose
return states the text's bound as a function of `N`, `ceil(4N / 3)` and `2N`. Two things stand in its way, and
ADR 0186 D3 lists them: no instance of a generic is generated (ADR 0166 step 4), and no bound is a function of
another. This record decides the second.

Read from the tree on 2026-12-05:

- **A bound is a number, a named limit, or a bound parameter.** `Bound` holds `max`, a `limit` name (ADR 0050),
  a lower count `min` and a `param` (ADR 0166 D2); `[$N]` and `[J..$N]` are the only spellings of a parameter, and
  `fits` admits a value into a place of a parameter's bound only from the same parameter.
- **An algorithm's parameter states no bound.** A `bytes` or `string` parameter is a view of its argument
  (SCE_FORGE.md §4.12); the argument may be of any bound, and the body learns the length by `len`. So
  `base64url_32` can only say what it does with 32 bytes in its name and its return, and a longer argument meets the
  return's capacity failure at run time.
- The consumer's case: a COSE_Sign1 object of a few hundred bytes, written as base64url in an HTTP header, and the
  same text read back into bytes when a signed key is checked.

## What the textbooks say

- **Index terms.** A type indexed by a number, whose index is a term of a small arithmetic language over index
  variables, is Dependent ML's (Xi and Pfenning, "Dependent types in practical programming", POPL 1999): the index
  language is kept apart from the term language, and is chosen so that what the checker must decide of it stays
  decidable. C++ writes the same in a non-type template argument (`std::array<char, 2 * N>`); Rust's stable const
  generics do not (`generic_const_exprs` is unstable), which is why ADR 0166 D6 elaborates every instance into
  concrete types rather than lowering to a lane's generics.
- **What must be decided of an index term** is only what the checker asks of it. The checker of ADR 0166 D4 judges a
  generic once for every argument; where it would have to decide `e1 <= e2` for every value of the variables, an
  index language with multiplication of two variables makes that undecidable (Hilbert's tenth problem, Matiyasevich
  1970), and linear arithmetic with division by constants is decidable but needs a Presburger procedure (Cooper 1972).
  A checker that compares terms only up to a normal form is sound, and asks the author to write one term where two
  must agree.
- **Monotonicity.** A bound is the most a value may hold. A function of the input's bound that can fall as the input
  grows would make a larger input fit a smaller text, which is never the meaning of a derived bound; sums, products
  and division by a positive constant of naturals are non-decreasing, and subtraction is not.

## Decision

### D1. A bound may be an expression of the document's bound parameters

- **The grammar.** Inside a bound's brackets, where a number, a limit or `$N` stands today, a document with bound
  parameters may write an expression:

  ```text
  bound-expr = term { "+" term }
  term       = factor { ( "*" | "/" ) factor }
  factor     = natural | "$" name | "(" bound-expr ")"
  ```

  `natural` is a decimal number; `$name` a bound parameter the document declares (`type-param/unknown-parameter`
  otherwise); `/` is division rounded down, and its right operand is a positive natural, never a parameter or an
  expression of one. Every expression names at least one parameter: one that names none is a number and is written
  as one (`bound-expr/constant`). A lower count stays a number or a single parameter (`[J..$N]`, ADR 0166 D2).
- **What is left out, and why.** No subtraction, so every expression is non-decreasing in each parameter and
  `ceil` is written as `(a * $N + (b - 1)) / b`, the form a reader of a bound recognises; no limit name inside an
  expression, since a limit is one number per build (ADR 0050) and a document that needs it passes it as the bound
  argument of a parameter; no division by a parameter, which would make the bound fall as the parameter grows.
- **Where it stands.** In every type a generic writes: a parameter's (D3), a return's, a local's, a field's of a
  generic record, and the `bound` of an `<sce:bound-arg>` the generic writes on its own imports, so a generic hands a
  derived bound on to the generic it uses. A document with no bound parameters writes none (`bound-expr/no-parameter`).
- **Its value.** An instance evaluates each expression at its arguments (ADR 0166 D5) in 64-bit unsigned arithmetic;
  a value above the largest bound a type holds, `u32::MAX`, refuses the instance as a number (ADR 0166 D5, the first
  of its three refusals), naming the expression, the arguments and the import.

### D2. The check once compares two expressions by their normal form

ADR 0166 D4 judges a generic once, for every argument its classes admit. Where its rules compare two bounds (a value
assigned into a place, a returned value against the return, an argument against a parameter of D3), the comparison of
two expressions is decided as follows, and nothing else is decided of them:

- each expression is put into a normal form: a sum of products of a natural and of parameters, sorted, with each
  division kept as a node of its normalised numerator and its divisor;
- a value fits a place when the two normal forms are equal, or when the place's is the value's plus a natural, or when
  the value's is a number at most the place's least value (its value with every parameter at its `min`);
- anything else is `bound-expr/not-comparable`, which names both expressions and asks for one to be written where
  both stand. The check is sound, since equal normal forms are equal functions and a non-decreasing function is least
  at the least arguments; it is incomplete, and is widened only by a later record with a decision procedure.

### D3. A parameter of an algorithm may state the bound of the value it takes

- `<sce:param name="data" type="bytes[$N]"/>`, or `type="bytes[64]"` in a document with no parameters: a parameter that
  writes a bound takes only a value that fits it. The argument is held to it where the call is written, as a value is
  held to a place (`fits`), so a statechart's `bytes[300]` variable passed to `bytes[$N]` at `N = 256` is refused at
  the call, and the instance's body may take `len(data) <= N` as a fact (the range analysis reads it, as it reads a
  local's bound).
- A parameter is still a view (SCE_FORGE.md §4.12): stating a bound changes what a caller may pass, not how the value is
  passed. A parameter that writes no bound keeps today's meaning, a view of any bound.

### Amendment of 2026-12-26: the bound of a local is held where a value is put in it

D3 lets a body take the bound of a parameter as a fact because the call holds the argument to it, and names the bound of
a local as a fact already read so. Nothing held that one: a local of `string[16]` took by its `init` or by an assignment
a text of any length, on every backend, and `len(held)` was then proven to fit a `uint8` it left. A bound the proofs
read and nobody holds is a wrong proof. So:

- **The rule.** A value put whole into a local of `string[N]`, `optional<string[N]>` or `optional<bytes[N]>` is proven
  within `N` bytes; or the algorithm declares `may-fail` and a longer one fails `capacity-exceeded` right after the
  store, on every backend and in the Interpreter; or the document is refused by name, `algorithm/value-past-bound`,
  which says the value, the local, the bound, the most the value can hold and the two ways out.
- **What proves it** is what already bounds a text where a statechart stores one (`sce-build/src/forge/text_bound.rs`),
  and the facts of the range analysis about a length, so a guard `len(tag) <= 16` proves a parameter of any bound. The
  bound of an optional local is read at its present value, which the analysis did not read before.
- **An optional value an algorithm returns** (`optional<string[N]>`, `optional<bytes[N]>`) is read by its callers at `N`
  and held by no backend, so it is proven within the bound or refused, whether or not the algorithm declares `may-fail`;
  one that cannot prove it returns a local of the type, which is held.
- **What else states a bound** was asked the same question. A `bytes[N]`, a `string[N]` that states no `init` and a
  `list<T>[N]` are buffers filled by appends, each held as SCE_FORGE.md §4.12 says, and a list taken whole from a call
  is judged by the bound the call's return states. A `regexp[N]` is held where it is made. A text field of a record is
  written from a literal or from a text whose bound fits. None of them is changed here. A plain `string[N]` an algorithm
  returns is held by Rust and C11, which write it into their caller's storage (docs/adr/0184, D1); the backends whose
  texts grow hand it back as it is, which this amendment leaves to that record.
- **Who is refused.** Read on 2026-12-26: of the 3,148 documents the tree tracks, with 943 locals, none.

### D4. An instance substitutes the expression and judges the number

ADR 0166 D5's elaboration, which substitutes each `[$N]` by its bound, substitutes each expression by its value at the
instance's arguments. The instance is then a written document of numbers, judged again by every check, as D5 says.

### D5. The two generics of ADR 0186 D3, and the reverse

With D1 to D4 and ADR 0166 steps 4 and 5, `sce:std/text/base64url` and `sce:std/text/hex` are written as ADR 0186 D3
names them:

```xml
<sce:bound-param name="N"/>
<sce:signature>
  <sce:param name="data" type="bytes[$N]"/>
  <sce:return type="string[(4 * $N + 2) / 3]"/>
</sce:signature>
```

and `string[2 * $N]` for hex, each body the body of its document of 32 with the local of the text typed as the return.
The documents of 32 are then the instances at `N = 32` and are removed, as ADR 0186 D3 says. The reverse is a document
of its own, `sce:std/text/base64url_bytes`, generic over the text's bound `M`: its parameter is `string[$M]`, its
return `bytes[(3 * $M) / 4]` and `may-fail="true"`, which it fails for a text that is no unpadded base64url: a
character outside the alphabet, a length of 1 modulo 4, or a last character whose unused low bits are not zero (RFC
4648 section 3.5, which a canonical decoder refuses).

## Considered and rejected

- **A Presburger procedure in the check once.** It would accept more generics, and no generic today needs more than
  equal normal forms; it waits for one that does.
- **A bound argument the caller computes** (`<sce:bound-param name="M"/>` for the text, the importer writing
  `M = 344` beside `N = 256`). ADR 0186 rejected it: it turns a fact the build knows into a failure the caller meets
  when it computes wrong.
- **Subtraction with a floor at zero.** It is the one operator that makes a bound fall as its input grows, and no case
  needs it.

## Consequences

- The type grammar's bound gains an expression on every reader of it: the reader, the XSD's type pattern, the
  forge-AST's bound, and `fits`. A document with no bound parameters is unchanged.
- An instance is all numbers (ADR 0166 D6), so no backend and no lane sees an expression.

## Order of work

1. This record.
2. ADR 0166 step 4 (the elaboration), with `[$N]` alone, as that record orders it.
3. D1, D2 and D4: the expression in the bound, its normal form, its value at an instance;
   `sce-build/tests/a_bound_is_an_expression_of_a_generics_bound_parameters.rs`.
4. D3: a parameter that states its bound;
   `sce-build/tests/a_parameter_states_the_bound_of_the_value_it_takes.rs`.
5. ADR 0166 step 5 (generation of an instance) on Rust.
6. D5: the three generics, their cases from an independent model (RFC 4648 section 10's vectors, and texts the decoder
   refuses), and the documents of 32 removed.
