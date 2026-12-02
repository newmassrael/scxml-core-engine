<!-- SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial -->
<!-- SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael -->

# The seam tools fixture

docs/adr/0170 has a generated harness prove the body of a seam against its contract: Kani for a Rust body, CBMC for a
C11 one (D4), after a rule reads the body as the pinned tools read it (D5). Its order of work asks, before step 3
writes any harness, that a fixture confirm on the pinned Kani 0.68 and CBMC 6.11 each feature D4 and D5 use, and that
the record be amended where one is not as it describes. This is that fixture.

It is a miniature of the seam `link_tx` (stdlib/link/link_tx.scxml): an operation `tx` that copies a frame of at most
four bytes through a loop of constant bound and hands it to the world, whose `transmit` answers `sent` or
`dropped`, and in Rust an operation `lend` that passes on, with `?`, the buffer the world lends. The harnesses are
the ones D4 generates, written by hand.

- `rust/`: the body and its Kani harnesses (`src/lib.rs`), a crate of its own outside the workspace.
- `c/`: the body (`link_tx.c`, `link_tx.h`) and its CBMC harness (`link_tx_harness.c`).

No gate, workflow or test runs it: each command below is run by hand, once on the pinned tools, and what it printed
is compared with what is written under it. Every row that does not hold is an amendment of docs/adr/0170, named in
the row.

## The tools

The places `sce-codegen formal install` puts the pins of `sce-build/src/formal/toolchain.json`, and the nightly the
Kani bundle was built against, which `scripts/install_rust.sh --declared nightly-2026-08-21` installs. Every command
is run from the repository's root, in one shell that has set:

```sh
KANI="$HOME/.local/kani/0.68.0"
KANI_RUST="$HOME/.local/rust/nightly-2026-08-21"
CBMC="$HOME/.local/cbmc/6.11.0"
FIXTURE="$PWD/tests/formal/seam_tools"
OUT="$(mktemp -d)"
```

```sh
"$KANI/bin/kani" --version
"$CBMC/usr/bin/cbmc" --version
"$KANI_RUST/bin/rustc" --version
```

Prints `kani 0.68.0`, a line that begins `6.11.0`, and a line that begins `rustc 1.` and names a `-nightly`
release. Another version is not the pinned tool, and nothing below is a confirmation of it.

## Kani

Each harness is run alone, from the crate:

```sh
cd "$FIXTURE/rust"
"$KANI/bin/cargo-kani" --harness tx_holds_its_postcondition
"$KANI/bin/cargo-kani" --harness an_unwinding_one_short_fails
"$KANI/bin/cargo-kani" --harness a_handle_is_any_value
"$KANI/bin/cargo-kani" --harness lend_reaches_both_answers_of_the_world
"$KANI/bin/cargo-kani" --harness a_cover_nothing_reaches
cd -
```

| Harness | Must print | Confirms (docs/adr/0170) | Where it does not hold |
| --- | --- | --- | --- |
| `tx_holds_its_postcondition` | `** 0 of` ... `failed`, `** 2 of 2 cover properties satisfied`, `VERIFICATION:- SUCCESSFUL` | D4: a world of `kani::any` results, `kani::assume` of the precondition, the postcondition asserted, `kani::cover!` per outcome, `#[kani::unwind]` at the bound plus one | D4's Rust harness, in the feature that failed |
| `an_unwinding_one_short_fails` | `Failed Checks: unwinding assertion loop 0`, `VERIFICATION:- FAILED` | D4: unwinding assertions are on under `#[kani::unwind]`, so a bound one short is a refusal and not a silent cut | D4's bound "the largest constant loop bound of the body plus one" and how its sufficiency is checked |
| `a_handle_is_any_value` | `** 2 of 2 cover properties satisfied`, `VERIFICATION:- SUCCESSFUL` | D4: a handle type derives `kani::Arbitrary` under `cfg(kani)`, and `kani::any` reaches every value of it | D4's handles, and the interface D2 generates for them |
| `lend_reaches_both_answers_of_the_world` | `** 2 of 2 cover properties satisfied`, `VERIFICATION:- SUCCESSFUL` | D4 and D5: `Option` of a derived handle is `kani::any`, and both arms of a `?` on a world call are reached | D5's reading of `?` |
| `a_cover_nothing_reaches` | a check whose description names `cover` with `Status: UNSATISFIABLE`, `** 0 of 1 cover properties satisfied`, and still `VERIFICATION:- SUCCESSFUL` | D4: an outcome never covered is told apart from a covered one by the cover's status, which the judge reads, since the verdict does not fail on it | D4's "an operation or outcome never covered is a refusal": if the verdict fails on an unsatisfiable cover, the judge reads the verdict |

Each run ends `Complete - 1 successfully verified harnesses, 0 failures, 1 total.`, but for
`an_unwinding_one_short_fails`, which ends `Complete - 0 successfully verified harnesses, 1 failures, 1 total.`

## The program the rule reads, in Rust

D5 reads a Rust body after macro expansion, with the pinned toolchain's `-Zunpretty=expanded`, "so no macro hides a
loop, a `static` or a branch, and `?` is read as the `match` it is". The body of `tx` copies the frame through the
macro `copy_each!`, and `lend` holds a `?`.

```sh
(cd "$FIXTURE/rust" && PATH="$KANI_RUST/bin:$PATH" cargo rustc --lib --profile=check --target-dir "$OUT/target" -- -Zunpretty=expanded) > "$OUT/expanded.rs"
(cd "$FIXTURE/rust" && PATH="$KANI_RUST/bin:$PATH" cargo rustc --lib --profile=check --target-dir "$OUT/target" -- -Zunpretty=hir) > "$OUT/hir.rs"
grep -c kani "$OUT/expanded.rs"
```

| What | Must hold | Confirms | Where it does not hold |
| --- | --- | --- | --- |
| `$OUT/expanded.rs`, the body of `tx` | holds `for i in 0..MAX_FRAME` where the source writes `copy_each!(staged, frame)`, and no `copy_each!` | D5: no macro hides a loop from the rule | D5's reading after macro expansion |
| `grep -c kani` | prints `0`: without `cfg(kani)` neither the derivations nor the harnesses are compiled | D2 and D4: what `cfg(kani)` adds is absent from every other build | D2's derivation under `cfg(kani)` |
| `$OUT/expanded.rs`, the body of `lend` | holds `world.borrow()?` as written: expansion lowers no `?` | that `?` is read as a `match` by the rule, not by the expansion | where the expansion lowers `?`, nothing; where it does not, D5's "`?` is read as the `match` it is" names the rule as what reads it so |
| `$OUT/hir.rs`, the body of `lend` | holds a `match` on the `branch` lang item applied to `world.borrow()` | that the pinned toolchain gives the `match` a `?` is, where the rule reads the HIR | whether D5 reads the HIR (`-Zunpretty=hir`) in place of the expansion |

## CBMC

The harness's properties, with every check D4 names:

```sh
"$CBMC/bin/cbmc" "$FIXTURE/c/link_tx.c" "$FIXTURE/c/link_tx_harness.c" --function link_tx_harness \
    --unwind 5 --unwinding-assertions --bounds-check --pointer-check --pointer-overflow-check \
    --signed-overflow-check --conversion-check --undefined-shift-check --memory-leak-check
```

Must print `VERIFICATION SUCCESSFUL`, with every flag accepted. CBMC 6 checks bounds, pointers, signed overflow and
unwinding by default; naming them is what D4 writes, and a flag the release refuses is an amendment of D4's list.
`__CPROVER_cover` is no property of this run (CBMC reads it under `--cover cover` alone); if a cover is listed here as
a failed property instead, D4's C11 harness runs its covers apart from its properties.

The covers:

```sh
"$CBMC/bin/cbmc" "$FIXTURE/c/link_tx.c" "$FIXTURE/c/link_tx_harness.c" --function link_tx_harness \
    --unwind 5 --cover cover
```

Must print each cover of `link_tx_harness` as `SATISFIED`, and `** 2 of 2 covered (100.0%)`. This confirms D4's
`__CPROVER_cover`, read in a run of its own.

A body that runs past its frame:

```sh
"$CBMC/bin/cbmc" "$FIXTURE/c/link_tx.c" "$FIXTURE/c/link_tx_harness.c" --function link_tx_harness \
    -D SCE_SEAM_TOOLS_OVERRUN --unwind 6 --unwinding-assertions --bounds-check --pointer-check
```

Must print a property of `link_tx_tx` that names the upper bound of the array `staged` as `FAILURE`, and
`VERIFICATION FAILED`. This confirms D4's `--bounds-check`: an out-of-bounds index is a refusal.

A bound one short:

```sh
"$CBMC/bin/cbmc" "$FIXTURE/c/link_tx.c" "$FIXTURE/c/link_tx_harness.c" --function link_tx_harness \
    --unwind 4 --unwinding-assertions
"$CBMC/bin/cbmc" "$FIXTURE/c/link_tx.c" "$FIXTURE/c/link_tx_harness.c" --function link_tx_harness \
    --unwindset link_tx_tx.0:5,link_tx_harness.0:5,link_tx_harness.1:5,link_tx_world_transmit.0:5 \
    --unwind 1 --unwinding-assertions
```

The first must print `unwinding assertion loop 0` of `link_tx_tx` as `FAILURE` and `VERIFICATION FAILED`; the second,
each loop bounded by its id, `VERIFICATION SUCCESSFUL`. This confirms D4's `--unwind` with `--unwinding-assertions`,
and that a loop's bound can be given by the id the loop analysis below names.

## The program the rule reads, in C11

D5 reads a C11 body "as the goto program of the pinned CBMC (`goto-cc`, then `goto-instrument`'s JSON output of the
goto functions and its loop analysis)", and refuses "a loop of the goto program whose bound the loop analysis of the
pinned CBMC does not find constant".

```sh
PATH="$CBMC/usr/bin:$PATH" goto-cc "$FIXTURE/c/link_tx.c" "$FIXTURE/c/link_tx_harness.c" -o "$OUT/link_tx.goto"
PATH="$CBMC/usr/bin:$PATH" goto-instrument --show-goto-functions --json-ui "$OUT/link_tx.goto" > "$OUT/functions.json"
PATH="$CBMC/usr/bin:$PATH" goto-instrument --show-loops "$OUT/link_tx.goto"
PATH="$CBMC/usr/bin:$PATH" goto-instrument --show-loops --json-ui "$OUT/link_tx.goto" > "$OUT/loops.json"
PATH="$CBMC/usr/bin:$PATH" goto-instrument --help
```

| What | Must hold | Confirms | Where it does not hold |
| --- | --- | --- | --- |
| `$OUT/functions.json` | is JSON; among its functions is one named `link_tx_tx`, its body available, with the list of its instructions | D5: the goto functions as JSON | D5's reading of a C11 body |
| `--show-loops` | names `Loop link_tx_tx.0:`, with the file `link_tx.c` and the line of its `for` | D5: the loop analysis names each loop of the body by an id | D5's loop analysis |
| `$OUT/loops.json` | is JSON and names the loop `link_tx_tx.0` with its place | D5: the loop analysis as JSON | D5's reading of a C11 body |
| `--help` | is read for an analysis that reports a loop's bound | D5's "the loop analysis ... does not find constant" | where none reports a bound, D5 item 2 is amended: the bound of a C11 loop is the constant the generated `--unwindset` gives its id, and its unwinding assertion, which fails on a loop it does not bound, is what refuses one of no constant bound |

## After the run

Every row that held is recorded as confirmed in the amendment of docs/adr/0170 that closes order step 2, with the
date and the versions the first commands printed; every row that did not is an amendment of the decision it names,
made before step 3 writes a harness on it.
