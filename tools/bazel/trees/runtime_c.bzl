# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The C11 runtime's generated headers (docs/adr/0237, step b), as
# tools/codegen/trees/runtime-c.toml declares them. It was the first tree under
# Bazel because every name it writes is its document's name and nothing else
# (`<stem>.h`, docs/adr/0237 Q3), and because its documents import only the
# standard library the generator carries: no child a run synthesizes, no header
# named by a transition function, no index and no formatter between the
# generator and the committed file.
#
# A declaration is JSON, which Starlark decodes here and the parity test
# (sce-build/tests/the_bazel_trial_declares_what_the_generator_writes.rs) reads
# as it is, so both read one text: a raw string, whose backslashes are JSON's.
# `{src}` is the document's path, `{out}` the generator's output directory,
# `{stem}` the document's name without `.scxml` and `{pascal}` that name with each
# of its words capitalized and joined.

RUNTIME_C = json.decode(r"""
{
    "tree": "runtime-c",
    "committed": true,
    "generations": [
        {
            "documents": ["stdlib/engine/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "c", "--output-dir", "{out}"],
            "place": "backends/c/runtime/include/sce/generated",
            "outputs": ["{stem}.h"]
        },
        {
            "documents": ["stdlib/clock/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "c", "--output-dir", "{out}"],
            "place": "backends/c/runtime/seams/generated",
            "outputs": ["{stem}.h"]
        },
        {
            "documents": ["stdlib/link/*.scxml"],
            "arguments": ["generate", "{src}", "--language", "c", "--output-dir", "{out}"],
            "place": "backends/c/runtime/seams/generated",
            "outputs": ["{stem}.h"]
        },
        {
            "documents": ["stdlib/collection/slot_index.scxml"],
            "arguments": ["generate", "{src}", "--language", "c", "--output-dir", "{out}"],
            "place": "backends/c/runtime/seams/generated",
            "outputs": ["{stem}.h"]
        },
        {
            "documents": ["stdlib/seam/init_outcome.scxml"],
            "arguments": ["generate", "{src}", "--language", "c", "--output-dir", "{out}"],
            "place": "backends/c/runtime/seams/generated",
            "outputs": ["{stem}.h"]
        }
    ]
}
""")
