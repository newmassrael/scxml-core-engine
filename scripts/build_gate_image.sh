#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Build the image of a gate from its build context: the one recipe of every
# build of a gate image (docs/adr/0215). The builder publishes what it builds
# with it (.github/workflows/gate-images.yml), the weekly rebuild compares what
# it builds with it against the published image
# (.github/workflows/gate-images-reproduce.yml), and the runner builds with it,
# where it judges, an image no one has published yet (`gate_image_build` in
# scripts/gate). Three outputs, one build:
#
#     scripts/build_gate_image.sh --publish <repository> --buildkit <image> \
#         --sbom-generator <image> --jobs <n> <containerfile>
#     scripts/build_gate_image.sh --rebuild --buildkit <image> --jobs <n> <containerfile>
#     scripts/build_gate_image.sh --load <address> --jobs <n> <containerfile>
#
# What two builds of one context share, whichever the output, is fixed here:
# the directory that holds the Containerfile is the context and nothing else
# of the tree reaches the build; BUILD_JOBS, a build argument the image's
# history keeps, is the one given (`gate_image.py build-parameters`, or what
# a provenance names); SOURCE_DATE_EPOCH is every time in the image, and
# `rewrite-timestamp` lowers every later time of the layers' files to it; the
# media types are OCI's. The epoch is the context's own, the one
# `ARG SOURCE_DATE_EPOCH=<seconds>` its Containerfile declares, read by
# `gate_image.py epoch` beside this script, and no caller gives one: an image
# is addressed by its context, so two commits of one context build one image,
# whatever their times (docs/adr/0215, the third amendment of 2026-12-18).
# The context pins what it reads (base images by digest, packages from a dated
# snapshot, every other input by its SHA-256), so the inputs of two builds of
# one context are one. The BuildKit that lays out the bytes is the last part:
#
#   --publish <repository>  pushed to the repository by its digest alone, with
#                           its provenance (mode=max) and an SBOM beside it as
#                           attestations, on the BuildKit --buildkit names. No
#                           tag names it: the builder writes the address last.
#   --rebuild               built on the BuildKit --buildkit names (the one a
#                           provenance names) and kept there, with no
#                           attestation, to be compared with the linux/amd64
#                           image of the published index.
#   --load <address>        loaded into this machine's docker under the
#                           address, with no attestation, and never pushed.
#                           It is built on the BuildKit the machine gives: a
#                           build machine of the fleet routes a run's builds to
#                           a BuildKit of its own at a version the fleet pins,
#                           and refuses a builder a run creates or chooses (bx
#                           RFC 0014, 4.3), so --load takes no --buildkit. Its
#                           bytes are the published image's when that BuildKit
#                           lays out what the pinned one does; the weekly
#                           rebuild is what checks that the recipe gives the
#                           published bytes.
#
# The output `type=docker` is what `--load` is short for, written out so it
# takes the same options as the others.
#
# BX_APT_CACHE and BX_ARTIFACT_CACHE, when set, are the caches of the package
# archives and of fetched artifacts that bx gives a unit (docs/adr/0215 D6).
# Each is handed to the build as a secret (`apt-cache`, `artifact-cache`),
# never as a build argument, which the image's history would keep; the
# instructions that fetch read it from a mount, and the image's bytes are the
# same with it and without it. The hosted builder is given neither.
#
# A build that fails is tried again on the same BuildKit, which goes on from
# the steps it finished, three tries in all, after a pause that grows: the
# snapshot archive answers 500, 502 and 503 when it is loaded.
#
# Prints one line on stdout, `digest=sha256:<hex>`, the digest the build
# named (`containerimage.digest`): the image's index or manifest for
# --publish and --rebuild, where it is required; for --load whatever the
# machine's docker names, printed when it names one. The build's log goes to
# stderr. Ends 0 when it built, 1 when the build failed three times or named
# no digest, 2 for arguments it does not take.
set -euo pipefail

usage() {
    printf '%s\n' "usage: build_gate_image.sh (--publish <repository> --buildkit <image> --sbom-generator <image>" \
        "       | --rebuild --buildkit <image> | --load <address>)" \
        "       --jobs <n> <containerfile>" >&2
    exit 2
}

mode="" name="" buildkit="" sbom="" jobs="" containerfile=""
while (( $# )); do
    case "$1" in
        --publish | --load)
            [[ -z "$mode" && $# -ge 2 ]] || usage
            mode="${1#--}"
            name="$2"
            shift 2
            ;;
        --rebuild)
            [[ -z "$mode" ]] || usage
            mode=rebuild
            shift
            ;;
        --buildkit | --sbom-generator | --jobs)
            [[ $# -ge 2 ]] || usage
            case "$1" in
                --buildkit) buildkit="$2" ;;
                --sbom-generator) sbom="$2" ;;
                --jobs) jobs="$2" ;;
            esac
            shift 2
            ;;
        -*) usage ;;
        *)
            [[ -z "$containerfile" ]] || usage
            containerfile="$1"
            shift
            ;;
    esac
done
[[ -n "$mode" && -n "$containerfile" ]] || usage
if [[ ! "$jobs" =~ ^[1-9][0-9]*$ ]]; then
    printf 'build_gate_image: --jobs is a count above 0 (%q)\n' "$jobs" >&2
    exit 2
fi
if [[ ! -f "$containerfile" ]]; then
    printf 'build_gate_image: there is no Containerfile at %s\n' "$containerfile" >&2
    exit 2
fi
# The epoch the context declares, read by the reader of addresses beside this
# script: the builder's, from main, over the commit's Containerfile.
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if ! epoch="$(python3 -I "$here/../tools/git-hooks/gate_image.py" epoch "$containerfile")" \
        || [[ ! "$epoch" =~ ^[0-9]+$ ]]; then
    printf 'build_gate_image: %s declares no one SOURCE_DATE_EPOCH (%q)\n' \
        "$containerfile" "${epoch:-}" >&2
    exit 2
fi
case "$mode" in
    publish) [[ -n "$name" && -n "$buildkit" && -n "$sbom" ]] || usage ;;
    rebuild) [[ -n "$buildkit" && -z "$sbom" ]] || usage ;;
    load) [[ -n "$name" && -z "$buildkit" && -z "$sbom" ]] || usage ;;
esac

# The output, and the attestations beside it, by the mode.
declare -a output
case "$mode" in
    publish)
        output=(--provenance=mode=max --attest "type=sbom,generator=$sbom"
                --output "type=image,name=$name,push-by-digest=true,push=true,oci-mediatypes=true,rewrite-timestamp=true")
        ;;
    rebuild)
        output=(--provenance=false --sbom=false
                --output "type=image,name=sce-gate-rebuild,push=false,oci-mediatypes=true,rewrite-timestamp=true")
        ;;
    load)
        output=(--provenance=false --sbom=false
                --output "type=docker,name=$name,oci-mediatypes=true,rewrite-timestamp=true")
        ;;
esac

# The BuildKit --buildkit names, in a builder of its own that keeps what it
# built for as long as it runs: made once, and taken again by a later build
# of the same job.
declare -a builder=()
if [[ -n "$buildkit" ]]; then
    builder_name="sce-gate-$(printf '%s' "$buildkit" | sha256sum | cut -c1-12)"
    if ! docker buildx inspect "$builder_name" >/dev/null 2>&1; then
        docker buildx create --name "$builder_name" --driver docker-container \
            --driver-opt "image=$buildkit" --bootstrap >&2
    fi
    builder=(--builder "$builder_name")
fi

declare -a apt_cache=() artifact_cache=()
if [[ -n "${BX_APT_CACHE:-}" ]]; then
    apt_cache=(--secret "id=apt-cache,env=BX_APT_CACHE")
fi
if [[ -n "${BX_ARTIFACT_CACHE:-}" ]]; then
    artifact_cache=(--secret "id=artifact-cache,env=BX_ARTIFACT_CACHE")
fi

metadata="$(mktemp)"
trap 'rm -f "$metadata"' EXIT
context="$(dirname "$containerfile")"
for attempt in 1 2 3; do
    if SOURCE_DATE_EPOCH="$epoch" docker buildx build ${builder[@]+"${builder[@]}"} \
            --file "$containerfile" --build-arg "BUILD_JOBS=$jobs" --progress=plain \
            ${apt_cache[@]+"${apt_cache[@]}"} ${artifact_cache[@]+"${artifact_cache[@]}"} \
            "${output[@]}" --metadata-file "$metadata" "$context" >&2; then
        break
    fi
    if (( attempt == 3 )); then
        printf 'build_gate_image: the build of %s failed three times\n' "$containerfile" >&2
        exit 1
    fi
    printf 'build_gate_image: try %d of the build of %s failed; it goes on from the steps it finished\n' \
        "$attempt" "$containerfile" >&2
    sleep $(( 120 * attempt ))
done

digest="$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1])).get("containerimage.digest", ""))' \
    "$metadata")"
if [[ "$digest" =~ ^sha256:[0-9a-f]{64}$ ]]; then
    printf 'digest=%s\n' "$digest"
elif [[ "$mode" != load ]]; then
    printf 'build_gate_image: the build of %s named no digest (%q)\n' "$containerfile" "$digest" >&2
    exit 1
fi
