# Mnemosyne adoption tooling

Glue for adopting [Mnemosyne](https://github.com/newmassrael/mnemosyne) as the
ledger for SCE's W3C SCXML citations (the `§scxml-...` anchors used across the
codebase and comments). This directory is **adoption tooling, not part of the
SCE engine**, and is deliberately kept out of `src/` and the engine crates.

## Why this lives here (and not in an engine crate)

SCE's engine is deterministic and offline: `cargo build` / `ctest` must produce
the same result without touching the network. The tools here either (a) parse a
**vendored** spec snapshot (fully deterministic), or (b) run only inside a
**separate CI drift-check job** that must never gate the normal build/test.

The placement rule we follow: the `deterministic-only` boundary is about the
*engine/build/test reproducibility* and about keeping LLM/AI code out of tree —
not about forbidding a non-AI, self-contained spec-fetch utility. So these live
in `tools/mnemosyne-adoption/`, physically separated from the engine, with the
network-touching step isolated to a dedicated CI job.

## Contents

| Path | Role |
|------|------|
| `spec-snapshot/scxml-REC-20150901.html` | Vendored W3C SCXML Recommendation snapshot (offline input) |
| `spec-snapshot/PROVENANCE.json` | URL + revision + `fetched_sha256` + date for the snapshot |
| `scxml_toc_to_manifest.py` | **A1**: vendored spec HTML -> Mnemosyne bulk-section-create manifest + anchor map (h2..h6) |
| `check_spec_drift.py` | **B1**: snapshot integrity (offline) + upstream re-fetch (online) drift check |
| `migrate_citations.py` | **R3**: rewrite prose `W3C SCXML <n>.<m>` citations in source comments to the `§scxml-<id>` form |
| `sce_mesh_md_to_manifest.py` | **C**: SCE_MESH.md markdown headings -> Mnemosyne manifest for the `mesh` design-ledger namespace |
| `sce_wire_rfc_to_manifest.py` | **C**: Wire RFC milestone waves (W0..W5) -> Mnemosyne manifest for the `wire` design-ledger namespace |
| `ledger_source_lockstep.py` | **C (check)**: each design ledger holds the sections of its document; the gate `ledger-source-lockstep` |
| `apply_source_headings.py` | **C (edit path)**: carry what a document gained or reworded into the store, by the CLI |
| `spec-snapshot/tosa/` | Vendored TOSA specification v1.1.0 (Arm), its `PROVENANCE.json` and its licence (`LICENSE.txt`) |
| `tosa_toc_to_manifest.py` | TOSA snapshot -> anchor map, manifest with excerpts, and the derived coverage classification of the `tosa` ledger |

## A1 — TOC to manifest

```bash
python3 tools/mnemosyne-adoption/scxml_toc_to_manifest.py \
    --manifest out/scxml-manifest.json \
    --anchor-map out/scxml-anchor-map.json
```

Standard library only (`html.parser.HTMLParser` for parsing); deterministic
(same vendored HTML in -> byte-identical JSON out). Emits two artifacts (both
regenerable, neither committed):

- **manifest** — `[{section_id, parent_doc, title, parent_section?}]`, the input
  shape for `import-sections`. Skeleton only: `normative_excerpt` is projected
  from the EPUB later (see "EPUB-as-content-SSOT" below).
- **anchor map** — `{section_id: {anchor_url, source_revision}}`, preserving the
  spec `#anchor` (lost from the section id) and feeding medium-forge as the
  `id -> anchor` map for EPUB section location + text extraction.

### Section-id naming policy

This is SCE's own policy (its SSOT is the converter module). Ids in the manifest
are **bare** (no § sigil) — `import-sections` stores `section_id` literally, so a
sigil would be stored as part of the id (`§§scxml-1` when later cited). The § is
the *citation* form added in code comments, not part of the stored id.

| Spec heading | stored id (manifest) | cited as | Rule |
|--------------|----------------------|----------|------|
| `5.10 System Variables` | `scxml-5.10` | `§scxml-5.10` | numeric: keep dots |
| `6.2.6 Message Content` | `scxml-6.2.6` | `§scxml-6.2.6` | numeric |
| `A.1 Conforming Documents` | `scxml-A-1` | `§scxml-A-1` | lettered: dots -> hyphens |
| `B.2.11 <foreach>` | `scxml-B-2-11` | `§scxml-B-2-11` | lettered |
| `D Algorithm ...` | `scxml-D` | `§scxml-D` | appendix root |
| `procedure interpret(...)` (`#interpret`) | `scxml-D-interpret` | `§scxml-D-interpret` | unnumbered appendix-D helper -> letter + spec anchor |

The policy is designed so every id is citation-safe under Mnemosyne's code
citation extractor (which keeps a `.` in a citation token only when flanked by
ASCII digits, so `§39.implementations` splits as section `39` + prose suffix).
That grammar is **owned by Mnemosyne, not mirrored here**. Rather than re-encode
the rule (a second source of truth that could drift), the policy's compatibility
is proven by the closed-loop integration test, which feeds representative ids
through the real `mnemosyne-cli validate-code-refs`.

### Tests

```bash
python3 -m unittest discover -s tools/mnemosyne-adoption/tests
```

Unit tests cover the naming policy, parenting, title extraction, and a
self-consistency invariant over the full snapshot, with no Mnemosyne dependency.
The closed-loop test (skipped when `mnemosyne-cli` is not on PATH) delegates
citation-safety to Mnemosyne's extractor.

## B1 — snapshot drift (`.github/workflows/spec-snapshot-drift.yml`)

`check_spec_drift.py --mode integrity` (offline) checks the snapshot's sha256
against `PROVENANCE.fetched_sha256` and runs as a push/PR gate. `--mode upstream`
(online) re-fetches the URL and compares; it runs only on schedule / manual
dispatch, so an upstream change or network failure never breaks the engine
build. The `fetched_sha256` format (`^[0-9a-f]{64}$`) is the value Mnemosyne's
`B2` rev-diff scan consumes.

## EPUB-as-content-SSOT — normative excerpts (Mnemosyne R401-R407)

The per-section `normative_excerpt.text` is a **derived cache projected from a
committed EPUB**, not hand-authored. The EPUB is the human-readable rendering of
the spec revision and the provenance anchor; `text_sha256` lets the store
re-validate every excerpt offline. SCE owns only the section-id naming (A1); the
generic HTML->EPUB conversion is Mnemosyne's general-purpose `medium-forge`
(spec-agnostic, **not vendored here** — used at author-time from the Mnemosyne
checkout). The old SCE-specific extractor + `set-section-normative-excerpt` apply
driver were retired once `medium-forge --text-scope heading` (R407) generalized
the same heading-delimited extraction.

```bash
# 1. anchor map (id -> anchor_url) from the SCE-specific A1 converter
python3 tools/mnemosyne-adoption/scxml_toc_to_manifest.py \
    --anchor-map out/scxml-anchor-map.json

# 2. EPUB + v2 anchor map (per-section text + text_sha256) from medium-forge.
#    --text-scope heading = each section's direct body up to the next heading
#    (h1..h6), heading excluded — matches the SCE section granularity so sub-div
#    ids (e.g. the Appendix-D h4 helpers, the B.2.8.1 h5) do not collapse.
python3 <mnemosyne>/tools/medium-forge/convert.py \
    --html tools/mnemosyne-adoption/spec-snapshot/scxml-REC-20150901.html \
    --anchor-map out/scxml-anchor-map.json --out out/ \
    --content-xpath "//div[@class='div1']" --text-scope heading \
    --revision REC-scxml-20150901 --source-url https://www.w3.org/TR/scxml/ \
    --title SCXML

# 3. project text + text_sha256 into the store (preserves authored
#    anchor_url + source_revision); then pin the EPUB and gate offline drift
cd docs/spec/scxml
mnemosyne-cli import-epub-excerpts --anchors ../../../out/anchors.json
mnemosyne-cli validate-content-drift          # re-hashes every excerpt + the pinned EPUB
```

The committed EPUB is pinned in `mnemosyne.toml` (`[workspace.spec_source]`
`epub_path` + `epub_sha256`, `[content_drift] severity = "reject"`). For the
vendored snapshot this yields 192 excerpts over 197 sections (5 pure-container
headings carry no direct body). A new section whose id appears in the anchor map
but not yet in the store is created first via `import-sections` (the manifest
entry carries the full `normative_excerpt` so `sha256(text) == text_sha256` is
verified at import).

## R3 — migrate code citations to `§scxml-<id>`

Once the ledger exists (A1 skeleton + R2 excerpts), SCE's code still cites the
spec in prose form (`// W3C SCXML 6.2: ...`). R3 migrates that prose to the
`§scxml-<id>` form so Mnemosyne's `set_equality_validator` (validate-code-refs)
can check every citation against the ledger and reject hallucinated ones.

```bash
# dry-run: print the plan (default), then apply
python3 tools/mnemosyne-adoption/migrate_citations.py sce/include/events sce/src/events
python3 tools/mnemosyne-adoption/migrate_citations.py sce/include/events sce/src/events --apply
```

This is **not** a `sed`. Three rules keep it safe:

- **Only real section labels migrate.** Numeric (`6.2`, `5.10.1`) and lettered
  appendix (`C.2`, `B.2`) labels are rewritten; word-led mentions
  (`W3C SCXML BasicHTTPEventProcessor`, `... specification`) are prose and left
  alone. Normalization reuses A1's `label_to_leaf` (the SSOT), so numeric keeps
  dots and lettered turns dots into hyphens.
- **Only ledger-present ids migrate.** A label whose normalized id is not a
  section — the spec *version* `1.0`, or a typo'd/hallucinated number — is left
  as prose and **reported**. That report is the human-review surface for the
  cutover: versions stay prose, genuine citation errors get fixed at the source.
- **Only comments are edited.** A per-file comment scanner (`//`, `/* */`, and
  Rust nested block comments) means string- and char-literal text is never
  touched, so no runtime string can change.

**The form gate runs at the commit, too.** CI's form gate (`--check --from-toml`)
sweeps every directory a workspace enrols. The commit hook
(`scripts/gates/ledger-citations.sh --staged`) judges the staged files with
`--only-enrolled`, which keeps the paths given that lie inside the enrolment
(read from each workspace's `mnemosyne.toml` by the same `paths_from_toml`) and
nothing else: a staged file outside the enrolment is not the gate's to judge, and
one inside it is judged at the commit that introduces it. Until 2026-10-02 the
commit stage ran the existence half only, so a free-text `W3C SCXML 3.12.1` in an
enrolled comment passed the hook and the push gates and was caught by CI. A new
cite in an enrolled file is therefore written as the token (`§scxml-3.12.1`) and
its file bound to that section with the Mnemosyne `add_section_binding` primitive;
the existence half and the binding axes then judge it as before.

### Writing *about* a citation: the code-span channel

A citation wrapped in exactly one backtick — `` `W3C SCXML Appendix D.2` ``,
`` `§wire-W<n>` `` — is a **mention**, not a claim, and no gate judges it. Two
backticks, or a trailing backtick alone, do not exempt.

This exists because prose that explains a citation rule has to spell the shape
it is explaining. Without a channel the only remaining answer is to exempt the
explaining file by path, and a path exemption hides every real citation in it
too. The rule is the pinned validator's own code-span rule, applied to both the
prose and the `§`-token forms so they cannot drift apart.

Use it for placeholders (`` `§scxml-<n>` ``), for documentation of the citation
forms themselves, and for a sentence that names a wrong number in order to
correct it. Do **not** use it to silence a citation you actually mean — that is
the fabricated-number case the gates exist to catch.

### Scope of the existence check

`--check-ledger` reads **every tracked file**, whatever its extension: a
fabricated section number is a false claim about the spec wherever it is
written, and a `.js` comment or a `.toml` header is no exception. Files whose
bytes are not UTF-8 are skipped at the read, and the run reports how many of
each it saw, so a scan set that shrinks cannot come back as a silent "OK".

This is deliberately wider than what `--apply` may rewrite, which stays
confined to extensions with a comment grammar the migrator can tokenize.
Reading and rewriting are different questions; answering both with one list is
what let seven fabricated citations live in `web/` while the gate that named
that tree reported it clean.

A slash chain (`W3C SCXML 3.8/3.9`, meaning sections 3.8 and 3.9) becomes
`§scxml-3.8 / §scxml-3.9` — each member rewritten and rejoined with `" / "` so
the extractor sees two distinct ids. The whole chain stays prose if any member
is absent from the ledger. `W3C SCXML I/O` is never matched (`I` is not a
section label).

Note on namespaces: SCE code also cites its own design specs
(`§W5` Wire RFC, `§16.7` SCE Mesh). Those are different namespaces. Each
workspace declares `section_namespace = "<ns>"`, so `validate-code-refs` checks
only that workspace's own `§<ns>-...` cites and skips foreign ones by the token
itself (Mnemosyne R376) — which lets a module mixing `§scxml-` and `§mesh-` cites
be gated by both ledgers. The design ledgers below own the `mesh` (SCE_MESH.md)
and `wire` (Wire RFC) namespaces.

The rollout is **one directory at a time**: migrate a directory, add it to
`paths` in `docs/spec/scxml/mnemosyne.toml`'s `[plugins.set_equality_validator]`,
and confirm `validate-code-refs` is green. `severity_missing = "reject"` is the
hallucination gate (strict from the start — the migrator only emits ledger ids);
`severity_binding = "warn"` keeps the Path B Spec↔Code binding axis advisory
until a later round registers `Section.implementations`. The closed-loop test
(skipped without `mnemosyne-cli`) proves migrate -> validate is green and that a
hallucinated `§scxml-9.99` fails the reject gate.

## C — SCE Mesh design-ledger workspace (`mesh` namespace)

`docs/spec/scxml` mirrors an **external** standard (the W3C SCXML Recommendation).
SCE code also cites SCE's **own** design document, `SCE_MESH.md` (`§16.7`,
`§9.6.2`), which the scxml ledger cannot resolve. The `mesh` namespace gives
those cites their own ledger under `docs/sce-ledger/mesh`.

```bash
python3 tools/mnemosyne-adoption/sce_mesh_md_to_manifest.py --manifest out/mesh-manifest.json
(cd docs/sce-ledger/mesh && mnemosyne-cli import-sections --manifest ../../../out/mesh-manifest.json)
```

This is how the ledger was first made. For a ledger in use the import is refused, and
`apply_source_headings.py` below does it.

### Editing the document afterwards

A heading added, reworded or moved in the document is carried into the store in the
same commit:

```bash
python3 tools/mnemosyne-adoption/ledger_source_lockstep.py                      # report
python3 tools/mnemosyne-adoption/apply_source_headings.py --apply --cli <cli>   # carry
```

`<cli>` is the revision-pinned `mnemosyne-cli`, so that no other revision writes a store
than the one that validates it. `scripts/install_mnemosyne_cli.sh` puts it at
`~/.local/share/mnemosyne-rev/<revision>/bin/mnemosyne-cli`, where `<revision>` is the
first eight digits of `MNEMOSYNE_REV` in `.github/workflows/spec-citations.yml`.

`import-sections` only **creates**. It takes a manifest whole or not at all, and refuses
one that names an existing section with `already exists with DIVERGENT content`, which any
section a binding was added to is. So the tool imports a manifest of the new sections
alone, and sets each field that changed (`title`, `parent_doc`, `parent_section`) with
the matching `set-section-<field>` command. A heading that was removed is reported and
left, since code may cite its section.

Without this the two drift silently, because the store is all the validators read:
`mesh-8.3` sat in the store as `Realization Status (2026-04-13)` while `SCE_MESH.md` had
read `Realization Status` for long enough that no round remembered dropping the date, and
chapter 23 stood in the document without a section in the store. The gate
`ledger-source-lockstep` holds the two together, at the commit, the submission and the
landing. The table of the ledgers and of the fields is in `ledger_source_lockstep.py`, and
the repair imports it, so the check and the repair cannot disagree about it.

The converter is the markdown sibling of A1. Differences that follow from the
source being an internal markdown doc rather than a vendored HTML standard:

- **Markdown ATX headings**, not HTML. `## N.` / `### N.M` / `#### N.M.K` map to
  `mesh-<n>`; the numeric labels keep their dots, matching A1's numeric policy
  (`§mesh-16.7`). Un-numbered headings (`### Problem`, `### Rationale`) carry no
  number, so no `§mesh-<n>` cite can target them — they are skipped.
- **Fenced code blocks are skipped**, so a `#### 99.`-shaped line inside a
  ```` ``` ```` block is never mistaken for a heading.
- **No external upstream**: `SCE_MESH.md` is tracked in this repo, so there is no
  vendored snapshot, no `[workspace.spec_source]`, and no drift CI. The manifest
  is skeleton only (no `normative_excerpt`): the ledger exists to make `§mesh-<n>`
  cites resolve for the gate, not to store a vendored quote.

`docs/sce-ledger/mesh/mnemosyne.toml` declares `section_namespace = "mesh"`. The
mesh citations are migrated from bare `§<n>` to `§mesh-<n>` with
`migrate_citations.py --namespace mesh` (the bare-sigil path, guarded by ledger
membership, a cross-namespace ambiguity check against the scxml ledger, and a
foreign-standard marker — see "R3" above). The mesh/common/static modules, which
mix W3C and SCE-internal cites, are then gated here for their `§mesh-` cites
while their `§scxml-` cites stay gated by the scxml workspace.

## C — Wire RFC design-ledger workspace (`wire` namespace)

The Wire RFC (`docs/sce-ledger/wire/rfc-sce-diagnostic-wire-unification.md`) defines a
commit-series of milestone waves W0..W5 (plus the half-wave W4.5). SCE code in
`parsing/` and `runtime/` cites them as `§W<n>` ("RFC §W4", "§W5 D5"); the `wire`
namespace gives those cites their own ledger under `docs/sce-ledger/wire`.

```bash
python3 tools/mnemosyne-adoption/sce_wire_rfc_to_manifest.py --manifest out/wire-manifest.json
(cd docs/sce-ledger/wire && mnemosyne-cli import-sections --manifest ../../../out/wire-manifest.json)
```

`sce_wire_rfc_to_manifest.py` extracts the `### W<n>` wave headings (skipping the
retained "RFC (legacy section header ...)" duplicate of each), keeping the wave
label verbatim (`W4.5 -> wire-W4.5`; the dot is digit-flanked so the extractor
reads it whole). Migration uses `migrate_citations.py --namespace wire`: wire
labels (`W<n>`) are unique, so no cross-namespace guard is needed, and a hyphen
range like `§W3-5` (waves W3 through W5) is refused by the glued-suffix guard
rather than corrupted into one id. The parsing/runtime modules are then gated
here for their `§wire-` cites alongside their `§scxml-` cites in the scxml gate.

### A note on `[commit_ledger]`

All three SCE workspaces set `[commit_ledger] severity = "warn"`. Mnemosyne's
commit↔ledger drift gate (R293/R301) scans recent commit subjects for `(R<n>)`
round labels and expects a matching `Round <n>` changelog entry. SCE's `(R<n>)`
are **adoption-round counters**, not Mnemosyne changelog rounds, so the gate is
advisory here (the drift line still prints; it just does not gate the exit code).
Mnemosyne R377 also path-scopes the scan to each workspace's subtree so a sibling
workspace's labels no longer bleed in.

## D — TOSA specification mirror (`tosa` namespace)

`docs/spec/tosa` mirrors Arm's TOSA specification, release v1.1.0, as
`docs/spec/scxml` mirrors the W3C Recommendation: it is the contract a
`tensor-graph` document means (ADR 0177 D2, D3), and code that implements an
operator cites its section as `§tosa-<id>` and is bound to it.

The snapshot sits in `spec-snapshot/tosa/` with its `PROVENANCE.json` and the
TOSA Specification License (`LICENSE.txt`), which the licence requires with any
copy; the EPUB carries the licence preamble too. Three steps rebuild the
workspace inputs, all from the vendored HTML:

```bash
# 1. anchor map (id -> anchor_url) and the coverage classification
python3 tools/mnemosyne-adoption/tosa_toc_to_manifest.py \
    --anchor-map out/tosa-anchor-map.json --coverage out/tosa-coverage.json

# 2. EPUB + epub-anchor-map/v2. Asciidoctor nests sections in div.sect1..sect4;
#    the content root keeps the licence preamble in the EPUB.
python3 <mnemosyne>/tools/medium-forge/convert.py \
    --html tools/mnemosyne-adoption/spec-snapshot/tosa/tosa-1.1.0.html \
    --anchor-map out/tosa-anchor-map.json --out out/ \
    --content-xpath "//div[@id='content']" --section-classes sect1,sect2,sect3,sect4 \
    --text-scope heading --revision v1.1.0 \
    --source-url https://arm.github.io/tosa-specification/releases/v1.1.0/ \
    --title "TOSA 1.1.0 specification"

# 3. manifest with each section's normative_excerpt, the import, and the
#    classification carried through set-section-coverage-expectation
python3 tools/mnemosyne-adoption/tosa_toc_to_manifest.py \
    --epub-anchors out/anchors.json --manifest out/tosa-manifest.json
(cd docs/spec/tosa && mnemosyne-cli import-sections --manifest ../../../out/tosa-manifest.json)
python3 tools/mnemosyne-adoption/tosa_toc_to_manifest.py --apply-coverage --cli <pinned mnemosyne-cli>
```

Ids follow the converter's policy: a numbered heading keeps its label
(`2.13.2. RESCALE` -> `tosa-2.13.2`), and one of TOSA's unnumbered h5 headings
is its enclosing section plus its anchor
(`tosa-1.11.2-integer-precision-requirements`). Twenty-one headings carry no
body of their own (chapter and group headings), so 212 of the 233 sections
carry an excerpt. Two excerpts are identical because the specification repeats
the same test-data generator for CONV2D and TRANSPOSE_CONV2D (5.3.1 and 5.3.6);
medium-forge flags the pair, and each is still the faithful text of its section.

**The classification is derived, not curated by hand where the specification
decides it.** An operator section is normative when a row of its supported
data types needs nothing but PRO-INT and the admitted extensions; an extension
is admitted when its status is Complete and PRO-INT is among its compatible
profiles, which yields exactly EXT-INT16, EXT-INT4 and EXT-DOUBLEROUND, the set
ADR 0177 D2 names. The remaining headings (introduction, pseudocode helpers,
appendices) are classified in the converter's `CURATED` table with a reason
each, and a heading neither rule nor that table decides fails the converter,
so a new release cannot slip a section in unclassified.

The workspace enrols no code yet: `paths` is empty and the Rust trees are
declared out (Mnemosyne R783 asks that every Rust source be one or the other).
The reference evaluator of ADR 0177's order of work, step 3, is the first tree
to enrol. `severity_coverage` is `warn` because D4 makes a missing
implementation the expected state of the work until all of PRO-INT is
implemented; it moves to `reject` in the commit that reaches that end state.
Until then a `§tosa-` token anywhere in the tree is still held to an existing
section by the ledger-existence sweep (`migrate_citations.py . --check-ledger`).

## CI enforcement (`.github/workflows/spec-citations.yml`)

The citation gate runs in CI on every change to `sce/**` or a workspace, across
all three namespaces. Because `mnemosyne-cli` is an external Rust binary (a
separate repo, intentionally not vendored), the job installs it at a pinned
Mnemosyne revision via `cargo install --git ... --rev <sha> --locked` and caches
it by that rev — the consumer CI pattern from Mnemosyne's SCHEMA_GUIDE. It then
runs `validate-workspace` + `validate-code-refs` in each workspace (so a
hallucinated §<ns>-<id> citation fails the build), plus `validate-content-drift`
on the scxml workspace (so a tampered `normative_excerpt` or a swapped EPUB fails
offline against the pinned `epub_sha256`). The store is the sole SSOT
(Mnemosyne R400 retired the GENERATED.md render path, so there is no round-trip
view to drift). Bump `MNEMOSYNE_REV` deliberately, re-validating every
workspace locally against the new rev first; the closed-loop tooling tests
(which self-skip without the CLI) cover the migrators' grammar contract.

### Installing the pinned CLI locally — not into `~/.cargo/bin`

Install to a **revision-keyed root**, never the shared `~/.cargo/bin` slot:

```bash
REV=$(sed -n 's/^[[:space:]]*MNEMOSYNE_REV:[[:space:]]*\([0-9a-f]\{40\}\).*/\1/p' \
    .github/workflows/spec-citations.yml)
cargo install --git https://github.com/newmassrael/mnemosyne --rev "$REV" --locked \
    --root "$HOME/.local/share/mnemosyne-rev/${REV:0:8}" mnemosyne-cli
```

`~/.cargo/bin` is a shared slot: any later `cargo install` silently overwrites
it, and a revision whose store schema differs from the pinned one turns local
validation into a result CI does not reproduce — in either direction. A newer
revision can *write* a store the pinned CI binary can no longer open (the failure
surfaces in CI as an unrelated-looking `missing field` parse error, naming no
revision), and it can also *reject* workspaces CI validates clean. Both were
observed on 2026-07-29, when the slot was overwritten out of band.

`pre-push` Stage 8 enforces this: it reads `MNEMOSYNE_REV` from the workflow
(single SSOT — a CI bump carries to the hook with no second edit), resolves the
revision-keyed path above, asserts `mnemosyne-cli --version` reports that
revision, and aborts with the install command otherwise. Point it elsewhere with
`MNEMOSYNE_BIN=/path/to/mnemosyne-cli` — that overrides the *location*, never the
revision assertion.

Any MCP server configured against these workspaces must be pinned the same way,
for the same reason: MCP write tools (`add_section_binding` /
`remove_section_binding`) migrate the store to the writing binary's schema, so an
unpinned MCP is one write away from a store the pinned CI binary cannot read.

### `[tool] pin` — the enforcement half

Each `mnemosyne.toml` declares `[tool] pin`, and a binary carrying a different
revision stamp refuses to act on the workspace. The workflow's `MNEMOSYNE_REV`
remains the SSOT for *procurement*; the pin is what makes a mismatch fail loudly
instead of validating under another revision's judgement. **Bump both together,
and install before declaring** — a pin naming a revision no build carries stops
every gate.

Mnemosyne resolves a pinned build at `${MN_ROOT:-$HOME/.local/mn}/<pin>/bin/` and
switches to it automatically, so export `MN_ROOT` to match the layout above:

```bash
export MN_ROOT="$HOME/.local/share/mnemosyne-rev"
```

### A revision is installed, not a binary

`scripts/install_mnemosyne_cli.sh` fills a revision root with **every** name in
`MNEMOSYNE_PIN_BINARIES` (`scripts/lib/mnemosyne_pin.sh`), in one
`cargo install`. That list is the only place a consumer of the revision is
named, and `sce-repository-tests/tests/the_pin_is_read_from_one_place.rs` holds it to one
declaration and the revision to one shell reader.

The reason is measured. Until 2026-09-14 the script installed `mnemosyne-cli`
alone, so a root could satisfy every check here while lacking
`mnemosyne-mcp` — and the MCP servers configured against these workspaces then
execed toward a binary that was not there. Their refusal reached the client as
`CONNECTION_CLOSED`: no revision, no install line, nothing to act on, where the
CLI's identical failure names both. A half-filled root is now unreachable
rather than merely detectable.

### The MCP client names a script, never a revision

Point an MCP client's `command` at `scripts/mnemosyne_mcp.sh` and pass the
workspace in `args`:

```json
{
  "command": "/path/to/scxml-core-engine/scripts/mnemosyne_mcp.sh",
  "args": ["--workspace", "/path/to/scxml-core-engine/docs/spec/scxml"]
}
```

A client configuration lives outside this repository, so a revision-keyed path
written there is a **third copy of the pin** — the one no gate can read and no
bump updates. Three servers sat two revisions behind for exactly that reason.
The launcher resolves the revision from `MNEMOSYNE_REV` at start-up, so a bump
carries to the MCP with no second edit, and it writes its refusals to
`${XDG_STATE_HOME:-~/.local/state}/sce-mnemosyne-mcp/launch.log` because an
stdio server's stderr does not reach the client.

So a pin bump is: bump `MNEMOSYNE_REV`, bump every `[tool] pin` value, run
the install script here and once on each build host. The MCP needs no edit.

The pin string is that directory's name, so it must match what `pre-push` derives
(`${REV:0:8}`, an 8-character short revision). Procurement is never automatic: an
absent pinned build is refused with the install line, not fetched.

Two measured limits, so neither reads as a surprise later:

- **The pin cannot catch an older binary.** `mnemosyne.toml` is parsed with
  `deny_unknown_fields`, and `scan_exclusions` / `[tool]` post-date older
  revisions, so such a binary dies in config parsing *before* the pin is read —
  with a TOML error naming no revision. The pin protects against revisions newer
  than the key it lives beside; `pre-push` Stage 8's `--version` assertion is what
  covers the rest.
- **`MNEMOSYNE_PIN_SKIP=1` bypasses the refusal.** Do not set it in CI or the
  hook — a result produced under an unpinned revision is not attributable to the
  pin, which is the whole point of declaring one.
