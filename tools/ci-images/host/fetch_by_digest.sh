# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
# shellcheck shell=bash
#
# Sourced by every instruction of this image that fetches something other
# than a package of the archive, which then fetches only through
# `sce_fetch` and `sce_fetch_list` and does nothing else; every other
# instruction but apt's runs with no network (`RUN --network=none`), so
# what the image is built from is what these name (docs/adr/0215, D6, "Inputs
# named by their content"). The same file stands beside every Containerfile
# that fetches, since a build reads its own directory alone; the registry's
# self-test holds the copies to one another and to what they do
# (`a-gate-image-fetches-only-what-it-names-by-digest`,
# `the-fetch-asks-the-cache-first-and-keeps-only-the-named-bytes`).
#
# The instruction mounts this file and a tmpfs at /run/sce-fetch, and the
# build's secret `artifact-cache` at /run/sce-fetch/cache. A build is given
# that secret where a cache of fetched artifacts serves it: `scripts/gate`
# hands it the address bx gives the unit as BX_ARTIFACT_CACHE, never as a
# build argument, which the image's history would keep. The address is
# http(s)://<host>[:<port>][/<path>], and the cache answers
#
#     GET <address>/sha256/<hex>?url=<the origin's URL, percent-encoded>
#
# with the bytes whose SHA-256 is <hex>, fetching them from the URL the first
# time it is asked and keeping them by that digest after, or with an error.
# An input is named by its digest, which does not change, so what the cache
# holds once it holds for good, and the origin is asked only on the first
# fetch any build of the fleet makes (the structure of Bazel's repository
# cache and of the Remote Asset API's FetchBlob).
#
# Whatever answers, through the cache or from the origin, is kept only when
# its SHA-256 is the one named: the cache can spare a fetch and cannot change
# what an image is built from. A cache that is down, gone or wrong costs the
# fetch from the origin and nothing else, so the image is the same bytes with
# it and without it. Nothing of this is in a layer: the address and this file
# are in the tmpfs, and what is fetched is written where the instruction
# names it, in a stage the image does not copy.

# The secret, where a test may put another.
SCE_FETCH_SECRET="${SCE_FETCH_SECRET:-/run/sce-fetch/cache}"

# sce_fetch <sha256> <https URL> <destination>: the bytes of SHA-256
# <sha256>, from the cache when the build was given one and it has them,
# else from <URL>, written at <destination>. 1 when neither gave those bytes,
# with <destination> absent; 2 when the arguments are not these.
sce_fetch() {
    local sha="${1:-}" url="${2:-}" dest="${3:-}" cache part
    if (( $# != 3 )) || [[ ! "$sha" =~ ^[0-9a-f]{64}$ || ! "$url" =~ ^https://[^[:space:]]+$ \
            || -z "$dest" ]]; then
        printf 'sce_fetch: wants <sha256: 64 lower-case hex> <https URL> <destination>, not: %s\n' \
            "$*" >&2
        return 2
    fi
    mkdir -p "$(dirname "$dest")"
    part="$dest.part"
    if cache="$(sce_fetch_cache)"; then
        if sce_fetch_get 2 "$cache/sha256/$sha?url=$(sce_fetch_encode "$url")" "$part" \
                && sce_fetch_holds "$sha" "$part"; then
            mv "$part" "$dest"
            return 0
        fi
        printf 'sce_fetch: the cache did not give %s; fetching %s\n' "$sha" "$url" >&2
    fi
    if sce_fetch_get 8 "$url" "$part" && sce_fetch_holds "$sha" "$part"; then
        mv "$part" "$dest"
        return 0
    fi
    rm -f "$part"
    printf 'sce_fetch: %s gave no bytes of SHA-256 %s\n' "$url" "$sha" >&2
    return 1
}

# sce_fetch_list <list> <directory>: `sce_fetch` of every line
# `<sha256> <https URL>` of <list> (a line that starts with # is a comment)
# into <directory>, each under the last part of its URL. The first that
# fails ends it with its status.
sce_fetch_list() {
    local list="${1:-}" dir="${2:-}" sha url rest
    if (( $# != 2 )) || [[ ! -f "$list" || -z "$dir" ]]; then
        printf 'sce_fetch_list: wants <list> <directory>, not: %s\n' "$*" >&2
        return 2
    fi
    while read -r sha url rest; do
        [[ -z "$sha" || "$sha" == "#"* ]] && continue
        if [[ -n "$rest" || -z "$url" ]]; then
            printf 'sce_fetch_list: %s: a line is <sha256> <URL>, not: %s %s %s\n' \
                "$list" "$sha" "$url" "$rest" >&2
            return 2
        fi
        sce_fetch "$sha" "$url" "$dir/${url##*/}" || return
    done <"$list"
}

# The cache's address, without a closing /, when the build was given a
# usable one; 1 when it was given none or one that is not an address.
sce_fetch_cache() {
    local cache
    [[ -s "$SCE_FETCH_SECRET" ]] || return 1
    cache="$(tr -d '[:space:]' <"$SCE_FETCH_SECRET")"
    if [[ ! "$cache" =~ ^https?://([A-Za-z0-9.-]+|\[[0-9A-Fa-f:]+\])(:[0-9]{1,5})?(/[A-Za-z0-9._~/-]*)?$ ]]; then
        printf 'sce_fetch: the secret artifact-cache is no http(s)://<host>[:<port>][/<path>]; fetching from the origin\n' >&2
        return 1
    fi
    printf '%s\n' "${cache%/}"
}

# sce_fetch_get <tries> <URL> <file>: one fetch, tried again on any failure
# up to <tries> times, and ended when it moves under 1 KiB/s for two minutes,
# so a fetch that stops is a failure and not a build that waits.
sce_fetch_get() {
    curl --fail --silent --show-error --location --retry "$1" --retry-all-errors \
        --connect-timeout 30 --speed-limit 1024 --speed-time 120 --output "$3" "$2"
}

# sce_fetch_holds <sha256> <file>: whether <file> is the bytes of <sha256>.
sce_fetch_holds() {
    local got
    got="$(sha256sum "$2" | cut -d ' ' -f 1)"
    [[ "$got" == "$1" ]] && return 0
    printf 'sce_fetch: got the bytes of SHA-256 %s, not %s\n' "$got" "$1" >&2
    return 1
}

# sce_fetch_encode <text>: <text> percent-encoded as a query value: every byte
# but a letter, a digit and - . _ ~ as %XX.
sce_fetch_encode() {
    local LC_ALL=C text="$1" out="" char i
    for (( i = 0; i < ${#text}; i++ )); do
        char="${text:i:1}"
        case "$char" in
            [A-Za-z0-9._~-]) out+="$char" ;;
            *) printf -v char '%%%02X' "'$char"; out+="$char" ;;
        esac
    done
    printf '%s\n' "$out"
}
