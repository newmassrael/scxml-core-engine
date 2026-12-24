# embed/ Public-Header Manifest

`embed/MANIFEST.json` records the public C++ API surface of the SCE
embed package — classes, struct layouts, free functions, enum members,
and typedefs declared inside `embed/include/**/*.h`. It exists so
downstream projects that vendor the embed package can diff the old
manifest against a fresh one at sync time and see exactly which public
symbols changed.

## Pipeline

```
sce/include/**/*.h                       (canonical source)
       │
       ▼
scripts/package_embed.sh                 (regenerates embed/)
       │
       ├── copy headers (scripts/embed_manifest.py) + sources
       └── run scripts/emit_embed_manifest.sh
              │
              ├── clang++-19 -Xclang -ast-dump=json … per header
              ├── scripts/_embed_manifest_filter.py   (JSON → per-symbol lines)
              ├── write embed/MANIFEST.json          (sorted, deterministic)
              └── write embed/MANIFEST.inputs        (what it was made from)
```

`scripts/embed_manifest.py` is the one place that says what the manifest is
made of: the headers the package carries (`sce/include/*.h`, each directory
`SCE_BASE_INCLUDE_DIRS` names in `sce/sce_base_sources.cmake`, the Forge C++
runtime's headers, and those of the C runtime's one engine), the third-party
dependencies whose trees the emitter reads (each the tree
`third_party/dependencies.json` names, populated into the store by
`cmake/SCEThirdParty.cmake`, docs/adr/0176), and the tools. `package_embed.sh`
has it copy the headers, and the emitter takes the headers to parse and clang's
flags from it, so the files copied, the files parsed and the files the stamp
records are one list.

The headers are parsed as many at once as the run may use cores
(`scripts/lib/sce_build_jobs.sh`: what bx granted the action; `JOBS`
overrides it). The filter reads a dump one declaration at a time and parses only
those that name a packaged header, so a header takes under half a gigabyte,
where the largest took 3 GB while its dump was loaded whole.

The manifest and its stamp live inside the otherwise-gitignored `embed/` tree
and are un-ignored by `.gitignore`, so that consumers receive the manifest with
the vendored copy and so CI can drift-guard both against the checked-in
versions.

## Regenerating

Both files are committed generated output, regenerated with every other
committed tree (`bx --actions`, every step of
`scripts/regen_all_committed_trees.sh` on the build machines) or by their step
alone:

```bash
bx --action regen-embed-manifest   # the embed-manifest step, on a build machine
git add embed/MANIFEST.json embed/MANIFEST.inputs
```

The step packages into a scratch directory and works there. The label fields
(`embed_version`, `clang_version`) change with every emit, so where the rest of
the manifest is unchanged the committed bytes are kept. The emitter needs
`clang++-19`, which every build machine has.

**A scan that would read nothing new is not run.** The landing queue runs this
step on every candidate that reaches the generator, and most leave every public
header as it was. So the step first asks `scripts/embed_manifest.py unmoved`,
which answers from the stamp, embed/MANIFEST.inputs:

| Line of the stamp | What it records |
|---|---|
| `<object id> <path>` | Each header, and each tool, by its content. |
| `<archive SHA-256> third_party/dependencies.json#<name>` | Each dependency clang reads. |
| `manifest <SHA-256>` | The manifest those gave, label fields aside. |
| `scan <SHA-256> <clang>` | For each clang that gave it, all that clang read. |

The last is what no file of the repository says: the command the clang driver
runs (its version, its target, every directory it searches, what a configuration
file or `CPATH` added), the preprocessed text of every header, the bytes of
every system header that text came from, and the Python of the tools. To compare
it, clang preprocesses each header and parses none, which takes seconds. Where
the inputs, the committed manifest and the scan are all as recorded, the step
keeps the committed files and prints why:

```
embed/MANIFEST.json kept without a scan: none of its 240 inputs moved, and what
Ubuntu clang version 19.1.7 (...) reads here is what a recorded scan of them read
```

Anything else is a scan, and the step prints what moved: an input, a clang no
scan is recorded for, a system header, a manifest that is not the stamp's, or a
stamp that is missing or cannot be read. A second clang that gives the same
manifest is added to the stamp, so machines that carry different ones do not
scan in turns; an input that moves starts the list again.

`SCE_EMBED_MANIFEST_SCAN=1` has the step scan whatever the stamp says, and
leave the committed files as they are where the scan agrees with them. Nothing
that judges the manifest takes its stamp's word: `regen-reproduces` sets it,
and the drift guards below emit the manifest themselves.

## Schema

```jsonc
{
  "schema": "sce-embed-manifest.v1",
  "embed_version": "<git describe>",
  "clang_version": "<clang --version first line>",
  "symbol_count": 189,
  "non_self_contained_headers": [
    "core/EventQueueManager.h"       // produced diagnostics during scan
  ],
  "symbols": [
    {
      "kind": "function",
      "name": "SCE::GuardUtils::isConditionExpression",
      "header": "GuardUtils.h",
      "signature": "bool SCE::GuardUtils::isConditionExpression(const std::string &)"
    },
    {
      "kind": "class",
      "name": "SCE::SCXMLEngine",
      "header": "SCXMLEngine.h",
      "members": [
        "method void SCE::SCXMLEngine::start()",
        "method void SCE::SCXMLEngine::stop()"
      ]
    },
    {
      "kind": "enum",
      "name": "SCE::EventPriority",
      "header": "SCXMLTypes.h",
      "values": ["INTERNAL", "EXTERNAL"]
    },
    {
      "kind": "typedef",
      "name": "SCE::EventId",
      "header": "SCXMLTypes.h",
      "type": "std::string"
    }
  ]
}
```

### Field semantics

- `symbols`: sorted by the compact JSON representation of each entry, so
  two manifests produced from the same input compare byte-identical.
- `non_self_contained_headers`: headers whose standalone parse produced
  clang diagnostics (typically missing transitive includes). Symbols are
  still emitted best-effort from the partial AST; class `members` for
  these entries may be incomplete. Fix the underlying include so the
  header drops off this list.
- `clang_version`: included so a manifest diff that only reflects a
  toolchain bump is distinguishable from a real API change.

## Consumer workflow — diff on vendor sync

```bash
# Keep the previous manifest alongside the refresh
cp third_party/sce/embed/MANIFEST.json /tmp/sce-manifest-before.json

# Re-vendor (or re-run scripts/package_embed.sh against the SCE source tree)
./vendor-sce.sh

# See what changed
diff -u /tmp/sce-manifest-before.json third_party/sce/embed/MANIFEST.json
```

For structural queries without `jq`, Python works:

```bash
python3 -c '
import json, sys
a = json.load(open("/tmp/sce-manifest-before.json"))
b = json.load(open("third_party/sce/embed/MANIFEST.json"))
names = lambda m: {s["name"] for s in m["symbols"]}
print("removed:", sorted(names(a) - names(b)))
print("added:",   sorted(names(b) - names(a)))
'
```

This is intentionally a textual diff tool, not an ABI-analysis tool.
The manifest does **not** classify changes as breaking / non-breaking,
does **not** enforce semver, and does **not** version-negotiate with
the consumer. Humans read the diff and decide.

## SCE-side drift guard

Two questions, asked at different costs:

- **Was the manifest emitted from the inputs it is committed with?**
  `embed/MANIFEST.inputs` lists the git object id and path of each file, and
  of each dependency the SHA-256 of the archive its record entry names, which
  is what its tree is made from: no other edit of the record moves the stamp.
  `scripts/embed_manifest.py check` compares a snapshot's inputs and its
  manifest with the stamp in it, with no clang and in well under a second, and
  names each that differs; a stamp it cannot read is refused too. The pre-commit hook asks it of
  the index (`check --staged`), so the commit that edits a public header
  carries the regenerated manifest or is refused; the gate
  `embed-manifest-stamp` asks it of the checked-out tree at the push and in
  CI (`check --tree`), the backstop for a commit made with the hook skipped.
  Until this check the drift was found after the push, and five of eight
  manifest commits in October and November 2026 were repairs made after the
  fact.
- **Is the manifest's content right?** `scripts/verify_embed_manifest.sh`
  packages, re-emits and compares against `embed/MANIFEST.json`, label fields
  aside; any mismatch exits non-zero with the diff. It runs in the CI lane
  `embed-vendor`, and `regen-reproduces` asks the same of the regeneration.

The stamp answers the first from the files' content alone, so a header edit,
even to a comment, asks for a regeneration; a regeneration that changes nothing
but the stamp keeps the manifest's bytes. It does not ask which clang scanned
last: that is the second question's, and a scan answers it.

## Limitations

- Only what clang sees is captured; macro-defined APIs (e.g. symbols
  declared inside `#if BUILD_FOO` blocks) are scoped to the build
  configuration used at emit time (`-std=c++17`, no `-D` flags).
- Optional-dependency headers are excluded from the scan:
  `SpdlogBackend.h` (needs `spdlog/`) and `EmscriptenFetchClient.h`
  (Emscripten-only). Their API drift must be reviewed manually.
- Template members report as `template ClassTemplateDecl <name>` rather
  than per-instantiation; this is by design so unused specialisations do
  not inflate the manifest.
