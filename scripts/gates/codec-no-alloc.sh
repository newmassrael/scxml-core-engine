#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: sce-forge-codec-no-alloc.yml
#
# The complement of `codec-clippy`: the same generated codecs compiled
# `--no-default-features`, proving the borrowed zero-copy path is reachable on
# a heap-free MCU target. Scalar codecs carry `&'a [u8]` / `&'a str` views and
# list-bearing ones use `BoundedList<T, N, Inline>`, so every `Vec` / `String` /
# `encode_to_vec` site has to stay inside the runtime's `with_alloc!`, which
# gives nothing where the runtime is built without `alloc`, for this to hold
# (docs/adr/0053, amendment of 2026-12-07).
#
# Same reason it needed a local mirror as its sibling: the codec goldens are
# not workspace members, so no other gate compiles them at all. The round that
# motivated the check was a downstream codec crate failing
# `--no-default-features` — a consumer finding the defect first.
#
# The same script compiles a machine that declares graphs over its tables
# (docs/adr/0165), generated with `--no-std`, against the engine built with no
# feature: a statement over a graph reaches no allocator either.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

./scripts/check_noalloc_codec.sh \
    || sce_gate_fail "generated codecs, or the machine that declares graphs, no longer compile without alloc — an alloc-only item escaped with_alloc!"
