# ADR 0234 — A number a machine for every build holds that differs across its builds is one constant expression over the features, written once

- Status: Proposed (2026-12-16), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored. The acceptance below was fixed before anything was measured.
- Amends: ADR 0057 §9 (the merge writes a member that differs across the variants under each variant's selector; a
  member that differs only in the integers the Rust reader marks is now written once) and §10 (the core of the merge
  gains the fold; a dialect may write it).
- Keeps: ADR 0057 §6's square, `select_c(gen_B(D)) ≅ gen_B(π_c(D))` for every configuration `c`, and the dense tables
  of a Rust machine (ADR 0064). One generated file still serves every configuration: emitting one world per build is
  rejected.
- Related: ADR 0057 §9 (the merge is checked build by build, not argued), ADR 0201 (a codec's build with and without a
  feature, merged as §9 merges).
- Requested by: a downstream consumer, 2026-12-16, from its session statechart, which gates elements by six features.

## Context

ADR 0057 §9 writes one Rust machine for every build of a product line by generating each distinct variant, reading
the sources as Rust, and merging them: a member every variant writes alike is written once, a member some write is
written under the selector of those that write it, and members that differ only inside one list they share are merged
inside it. What differs anywhere else is written as alternatives, one member for each version under its own selector.

The tables of a machine are dense (ADR 0064): a row names a state, a transition, an event or a cell by its position in
the build's own order. An element under a condition moves the number of every element after it. So a row that names a
later element holds a different number in each world of the conditions before it, and the merge writes that row once
for each number, each under a selector:

- the consumer's Rust output is 15,242 lines, its `DocumentTables` 1,714 kB and its form constants 795 kB;
- its selectors grew from 550 to 1,784, one for each value of each such row;
- the alternatives of one row multiply with the combinations of the conditions before it, so the output grows with the
  number of worlds, exponential in the number of features, where the document grows with the number of elements.

Nothing about the numbers is wrong: each build compiles the tables its variant generates alone, which is what §9's
check holds every output to. The cost is the size of the text and of what a reader must read to see one row.

## The textbook structure

A member written as alternatives is a *choice* (Erwig and Walkingshaw, "The Choice Calculus", TOSEM 21(1), 2011):
`⟨v₁, …, vₙ⟩`, one version for each variant. Where the versions are one term but for integers, the choice can be
pushed down to the integers ("choice distribution"), and a choice of integers is a function of the configuration,
`n : Variants → ℕ`. Such a function has a closed form over the conditions, and the one a compiler can evaluate in a
constant is a sum of products of indicators.

The variants of a product line are partially ordered by what they hold: `v ≤ w` when every distinct condition of the
document that holds in `v` holds in `w` (ADR 0057 §1: conditions are monotone and derivation keeps every element of a
smaller variant). Over a finite poset every function has exactly one expansion over the indicators of its principal
up-sets, found by Möbius inversion (Rota, "On the Foundations of Combinatorial Theory I: Theory of Möbius Functions",
Z. Wahrscheinlichkeitstheorie 2, 1964):

```text
n(w) = Σ_{v ≤ w} d(v),        d(w) = n(w) − Σ_{v < w} d(v)
```

The zeta matrix of the poset, `ζ(v, w) = [v ≤ w]`, is unitriangular in any order that extends `≤`, so `d` exists, is
unique and is integral whatever the values are: the fold never fails for want of a solution. Each term `d(v)` is added
in exactly the builds whose variant is at or above `v`, and that set of builds has a selector §9 already writes, the
selector of the up-set `{w : v ≤ w}` within the variants that read the member.

For the dense numbers of a table the expansion is the count the reader expects. A row's number is a base plus the
slots each element before it occupies, `n = n₀ + Σₑ sₑ·[pc*(e)]`, so where the conditions of those elements are
independent `d` is `n₀` at the least variant and `sₑ` at the least variant that holds `e`, and zero elsewhere: one term
for each condition before the row, its coefficient the slots that condition's elements occupy. Where conditions
overlap (an event two gated transitions name exists under `a ∨ b`) the expansion is inclusion and exclusion, `[a] +
[b] − [a ∧ b]`, which is the same theorem.

The output is then linear in the gated elements: a row is written once, and the expression in it has at most one
term for each condition that moves it.

## Decisions

### D1. The Rust reader marks the numbers a fold may write

The reader marks an integer literal written in decimal (its digits and then its suffix, no `_`, no other base) that
stands where Rust takes any expression of its type and no operator binds it: an argument of a call or a method call,
an element of an array or a tuple, a field's value in a struct expression, the value of a `let`, a `const` or a
`static`, an enum variant's discriminant, and the length of an array type or an array repeat. Nowhere else: not in a
pattern, where no expression stands; not in a generic argument, where one needs braces; not inside a macro's tokens,
which `syn` does not read; not as an operand, where a sum would need parentheses.

A marked number is a token like any other for the comparison of §9 (two members with different numbers are different
members), and carries a second identity, its *skeleton*, in which every marked number is one hole of its suffix. Two
members share a skeleton exactly when they are one term but for marked numbers (hash-consing, as §10's members are
compared).

### D2. Members alike but for numbers are aligned, and written once

The alignment of §9 is kept: members alike are aligned by the longest common subsequence of their tokens. Between two
aligned members a member of the next version is put beside one of the same skeleton, as it is put beside one it
differs from only inside a list they share; and the two relations combine, a member that differs from another inside
one list and in numbers outside it being put beside it too.

A slot whose members share a skeleton is written once, as the member of the version that stands for the most variants
with each number in which they differ replaced by the expression of D3. A slot whose members differ inside one list
and in numbers outside it is written as that list merged and those numbers replaced. The member is selected as any
member is, by the selector of the variants that write it.

### D3. The expression is the Möbius expansion over the variants, spelled with `cfg!`

The core of the merge computes `d` over the variants that read the member, in an order that extends `≤` (a variant
after every variant below it), drops the zero terms, adds the term of a variant every one of them is above to the
constant, and spells each other term's predicate as the selector of its up-set within those variants. The order is
handed to the merge by the generation (`Variants::below`, the valuations of the distinct conditions compared), so the
core knows no product line.

The Rust dialect writes

```rust
TransitionId(40 + if cfg!(feature = "a") { 1 } else { 0 } + if cfg!(feature = "b") { 2 } else { 0 })
```

- `if cfg!(P) { c } else { 0 }` and not `cfg!(P) as u16`: the merge reads tokens and knows no types, and an unsuffixed
  literal takes the type of its place, so the `if` is right for a `u16` of a table, a `usize` of a length and the
  representation of an enum alike, where a cast would have to name the type. Both are constant expressions; `if` in
  a constant is Rust 1.46, below every MSRV of the workspace.
- The constant is written first and carries the number's suffix; a constant of zero is left out (Clippy's
  `identity_op`), and the first term then carries the suffix.
- Every addition is written before any subtraction. Every partial sum of the additions is at most the build's value
  plus the subtractions still to come, and every partial sum of the subtractions is at least the build's value, which
  is not negative, so no partial sum leaves the type of an unsigned number.

A dialect writes a number only where its reader marks one; `Dialect::number` answers `None` by default, and the C,
C++ and Swift readers mark none, so their output does not change (D6).

### D4. The check reads the expression as a build reads it

§9's check resolves the output for each build the product line tells apart and compares it, token for token, with
what that build's variant generates alone. Its resolver now also evaluates an expression of D3's shape whose every
`cfg!` names only the product line's features, and writes the integer it has in the build, with its suffix; an
expression of any other shape, and a `cfg!` of anything else, are left as written. The predicates of those `cfg!` are
among the ones whose valuation tells two builds apart, so the check resolves the output for each valuation they give.

The check is still the judge: a fold that is wrong for any build refuses the generation
(`codegen/feature-lifting-mismatch`), exactly as a wrong selector does.

### D5. Where it applies

The merge of a statechart's machine for every build (`emit_lifted_artifacts`, `generate` and `check` without
`--features`) folds numbers. The merge of a codec's two builds (ADR 0201, `rust_merge_feature_builds`) does not: it
is two variants of one feature, whose alternatives are two, and its outputs are held by goldens this decision does not
move. A later decision may fold there too by handing the merge the order of its two builds.

### D6. The other lanes

- **C11 and C++** (ADR 0057 §10, the preprocessor dialect) write the alternatives of a differing row each under
  `#if`, as before. They owe the same fold: a C constant expression cannot read `defined(...)` outside a directive, so
  the dialect would write each feature once as a macro of value 0 or 1 in the header the build reads
  (`#if defined(SCE_FEATURE_A)` / `#define SCE_FEATURE_A_ON 1` / `#else` / `... 0` / `#endif`) and a number as
  `(40 + SCE_FEATURE_A_ON + 2 * SCE_FEATURE_B_ON)` with products for a term of several conditions, and its resolver
  would evaluate that shape.
- **Swift** writes the alternatives under `#if`. Swift has no expression that reads a compilation condition, so it
  owes a constant of each feature, `#if SCE_FEATURE_A let sceFeatureA = 1 #else let sceFeatureA = 0 #endif`, read by
  the expression, and a resolver of that shape.
- **Go, Kotlin, Python and the Interpreter** derive one variant with `--features` (ADR 0057 §6) and write no
  alternative; they owe nothing.

## Consequences

- A row of a table whose numbers differ across builds is one row in the output, its numbers each one expression with
  a term for each condition that moves it. The output for every build grows with the elements a document gates, not
  with the combinations of its features.
- A number a reader looks up is read as its expression: the base it has where no feature is on, and what each
  feature adds.
- No committed generated tree is a Rust machine for every build; `backends/rust/feature-conformance` generates its
  machines at build time. The Swift feature-conformance sources do not move (D6).
- `sce-build/tests/feature_selection.rs` held the number of a gated state written once for each value it has; it now
  holds it written once.

## Acceptance

Fixed before measurement:

1. **Every build compiles its own tables.** `tests/product_line/ledger.scxml` gates nine elements by four features of
   which none requires another, so it has sixteen builds and sixteen distinct variants. For each build, its machine
   for every build compiled by rustc in that build has, as `{:#?}` prints them, the `DocumentTables` of the machine
   that build generates alone (`backends/rust/feature-conformance`,
   `every_build_compiles_the_tables_its_own_machine_holds`). The machine a build generates alone is what the output
   for every build compiled to in that build before this decision, since §9's check held each build's resolved text to
   it token for token, so this is the old printing against the new in every world.
2. **The output is linear in the gated elements.** The machine for every build of the same document is at most as
   many lines as the machine of the build with every feature on, which holds every element, and four lines for each
   condition the document writes
   (`the_output_for_every_build_is_its_largest_variant_and_a_few_lines_for_each_condition`).
3. **The other dialects do not move.** Every existing test of the merge in the C, C++ and Swift dialects, and the
   committed Swift feature-conformance sources, are unchanged.

## Measurement

To be recorded when the acceptance has been run: the lines and bytes of the machine for every build of
`tests/product_line/ledger.scxml` before and after, beside those of its largest variant.

## Alternatives considered

- **One world per build** (generate with `--features` for each build a consumer makes): rejected by ADR 0057 §6, one
  generated file serves every configuration, and it moves the cost to the consumer's build.
- **Lifting each template site that writes a number** (each site computes the number per variant and writes the sum):
  the design §9 rejected for every value the templates compute, for the same reason; the fold is one rule in the
  merge, checked build by build like the rest of it.
- **Solve for coefficients over the conditions alone** (`n = c₀ + Σⱼ cⱼ·[condⱼ]` by elimination): not every function
  of the variants is affine in the conditions (an event named under `a` and under `b` is present under `a ∨ b`), and
  where the conditions are linearly dependent the solution is not unique. The Möbius expansion always exists, is
  unique, and is the affine one wherever the conditions are independent.
- **`cfg!(P) as u16`**: names the type, which the merge does not know (D3).
- **A `const fn` of the runtime that maps a `bool` to its count**: one per integer type, or a trait a constant cannot
  call on the MSRV (ADR 0231 D2); `if` needs neither.
