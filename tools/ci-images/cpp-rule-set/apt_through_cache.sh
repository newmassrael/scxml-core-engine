# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
# shellcheck shell=bash
#
# Sourced by every instruction of this image that runs apt, which then calls
# `sce_apt_through_cache`, runs apt-get only through `sce_apt` (docs/adr/0215,
# D6), and, when it installs, runs `sce_apt_settle` last. The same file stands beside every Containerfile that
# runs apt, since a build reads its own directory alone; the registry's
# self-test holds the copies to one another and to what they do
# (`a-gate-image-fetches-its-packages-through-failures-and-a-cache`).
#
# The instruction mounts this file, a tmpfs at /run/sce-apt and at /var/log,
# and the build's secret `apt-cache` at /run/sce-apt/cache. A build is given
# that secret where a cache of the package archives serves it: `scripts/gate`
# hands it the address bx gives the unit as BX_APT_CACHE (http://<host>:<port>),
# never as a build argument, which the image's history would keep. With the
# secret, apt in that instruction alone fetches through the cache:
#
#   - It reads the image's package sources as written, with https:// turned
#     into http:// in a copy under /run/sce-apt, so the cache can hold what it
#     fetches; the cache fetches the origin over https (its Remap of the
#     origin). A source that is a list of mirrors in /etc/apt/mirrors
#     (`mirror+file:`, apt-transport-mirror(1)) is read the same way: the
#     list is copied with https:// turned into http:// under
#     /run/sce-apt/mirrors, readable by the user apt fetches as, and the
#     copied source names that copy. The sources and the lists the image
#     keeps are not touched.
#   - Acquire::http::Proxy-Auto-Detect names the cache while it accepts a
#     connection and DIRECT when it does not, as squid-deb-proxy-client does,
#     so a cache that is down makes a fetch slower and no build fail; DIRECT
#     to an origin that serves https alone follows its redirect there.
#
# Without the secret it does nothing but make the log directory apt writes
# to, and apt fetches the image's sources directly.
#
# Nothing of this is in a layer: the address, the copied sources and the
# configuration are in the tmpfs, and the logs apt and dpkg write, which name
# the time of the build, are in the one over /var/log; the package lists and
# the fetched packages are the instruction's cache mounts. What is installed
# is what the archive's signed index names, through the cache or not: apt
# checks the signature of InRelease with the keyring the source names and
# every index and package against the SHA-256 that index gives, so the cache,
# or the plain http between it and apt, can delay a fetch and cannot change
# what it delivers.

# SCE_APT_RUN, SCE_APT_ETC and SCE_APT_LOG name /run/sce-apt, /etc/apt and
# /var/log/apt elsewhere, for the registry's self-test, which runs this as a
# user over directories of its own
# (`the-cache-reads-the-sources-and-the-mirror-lists-as-written`).
sce_apt_through_cache() {
    local run="${SCE_APT_RUN:-/run/sce-apt}" etc="${SCE_APT_ETC:-/etc/apt}"
    local secret parts mirrors url host port source list
    secret="$run/cache"
    parts="$run/sources.list.d"
    mirrors="$run/mirrors"
    mkdir -p "${SCE_APT_LOG:-/var/log/apt}"
    [[ -s "$secret" ]] || return 0
    url="$(tr -d '[:space:]' <"$secret")"
    if [[ ! "$url" =~ ^http://([A-Za-z0-9.-]+|\[[0-9A-Fa-f:]+\]):([0-9]{1,5})/?$ ]]; then
        printf 'apt: the secret apt-cache is no http://<host>:<port>; fetching directly\n' >&2
        return 0
    fi
    host="${BASH_REMATCH[1]}"
    port="${BASH_REMATCH[2]}"
    mkdir -p "$parts" "$mirrors"
    # The mirror method reads a list as the user apt fetches as (_apt).
    chmod go+rx "$run" "$mirrors"
    : >"$run/sources.list"
    for list in "$etc"/mirrors/*.list; do
        [[ -f "$list" ]] || continue
        sed 's#https://#http://#g' "$list" >"$mirrors/$(basename "$list")"
    done
    for source in "$etc/sources.list" "$etc"/sources.list.d/*.list \
            "$etc"/sources.list.d/*.sources; do
        [[ -f "$source" ]] || continue
        sed -e 's#https://#http://#g' -e "s#mirror+file:$etc/mirrors/#mirror+file:$mirrors/#g" \
            "$source" >"$parts/$(basename "$source")"
    done
    printf '%s\n' '#!/bin/bash' \
        "if timeout 3 bash -c 'exec 3<>/dev/tcp/$host/$port' 2>/dev/null; then" \
        "    echo 'http://$host:$port/'" \
        'else' \
        '    echo DIRECT' \
        'fi' >"$run/detect"
    chmod 0755 "$run/detect"
    printf '%s\n' \
        "Dir::Etc::SourceList \"$run/sources.list\";" \
        "Dir::Etc::SourceParts \"$parts\";" \
        "Acquire::http::Proxy-Auto-Detect \"$run/detect\";" \
        >"$run/apt.conf"
    export APT_CONFIG="$run/apt.conf"
}

# ── A watch over every apt-get ─────────────────────────────────────────
#
# apt 2.x waits forever when one of several index files it fetches from one
# server fails with a transient answer (a 5xx) after the others arrived: the
# item is queued again to be fetched after a delay, and the queue, ordered by
# that time, is never handed to the method (LP#2003851; fixed in apt 3.1.3, not
# in the apt of Ubuntu 24.04 or of the snapshot these images read). Measured
# on the first `apt-get update` of a build through the cache: noble-security's
# InRelease answered 500 after the other pockets had arrived, and apt-get ran
# on, every method idle and its http socket in CLOSE-WAIT, for 26 minutes
# until it was stopped. Two answers, one beside the other:
#
#   - Acquire::Retries::Delay "false" in /etc/apt/apt.conf.d/80-retries: apt
#     tries a failed fetch again at once, which does not reach the defect
#     (comment 12 of the report: `Acquire::Retries::Delay=false` or
#     `Acquire::Retries=0` avoids it). The waiting between tries is this
#     watch's.
#   - `sce_apt` below runs every apt-get a build runs under `timeout`, so a
#     run that stops making progress for any reason is ended, and runs it
#     again after a wait that doubles. Only what fetches is watched: an
#     install fetches its packages first (`--download-only`, watched), then
#     installs them from the packages fetched (`--no-download`, not watched),
#     so the watch never ends dpkg half way through an install. A fetch that
#     is ended keeps what it fetched in the cache mounts of the package lists
#     and of /var/cache/apt, so the next try fetches the rest.
#
# How long one try is given, from what it fetches and the slowest rate taken
# for progress, 0.5 MB/s (the snapshot of 2026-11-26, measured 2026-12-10):
#
#   update    the signed indexes of the three pockets with their four
#             components, about 35 MB (Packages.xz 26.4 MB, Translation-en.xz
#             8.7 MB): 70 s at that rate, and `SCE_APT_UPDATE_SECONDS` gives
#             300.
#   download  the host image's packages with what they depend on beside the
#             base image, about 530 MB (389 packages; the Swift image's,
#             about 206 MB): 1,060 s at that rate, and
#             `SCE_APT_DOWNLOAD_SECONDS` gives 1,800.
#
# A try that is ended keeps what it fetched, so a bound short of the whole
# costs a try and not the build. Five tries with waits of 60, 120, 240 and
# 480 s are at most 2.75 hours for the host image's packages, inside the 330
# minutes the builder's job is given.
#
# The watch is taken away when the apt the images run carries the fix of
# LP#2003851 (3.1.3, or an update of the release's apt with it): then
# Acquire::Retries::Delay goes back to its default and apt-get is run as it
# is (docs/adr/0215, D6).
SCE_APT_TRIES="${SCE_APT_TRIES:-5}"
SCE_APT_UPDATE_SECONDS="${SCE_APT_UPDATE_SECONDS:-300}"
SCE_APT_DOWNLOAD_SECONDS="${SCE_APT_DOWNLOAD_SECONDS:-1800}"
SCE_APT_BACKOFF_SECONDS="${SCE_APT_BACKOFF_SECONDS:-60}"

# sce_apt <the arguments of apt-get>: `update`, watched; or `install`, its
# packages fetched watched and then installed from what was fetched, with no
# fetch and no watch. Any other command is refused (2): it is not known to be
# one a watch may end and run again.
sce_apt() {
    local -a args=("$@")
    local command="" i=0
    while (( i < ${#args[@]} )); do
        case "${args[i]}" in
            -o | -c | -t | --option | --config-file | --target-release)
                i=$(( i + 2 ))
                ;;
            -*)
                i=$(( i + 1 ))
                ;;
            *)
                command="${args[i]}"
                break
                ;;
        esac
    done
    case "$command" in
        update)
            sce_apt_watched "$SCE_APT_UPDATE_SECONDS" "${args[@]}"
            ;;
        install)
            sce_apt_watched "$SCE_APT_DOWNLOAD_SECONDS" "${args[@]}" --download-only || return
            apt-get "${args[@]}" --no-download
            ;;
        *)
            printf 'sce_apt: apt-get %s is neither update nor install\n' "${command:-with no command}" >&2
            return 2
            ;;
    esac
}

# sce_apt_watched <seconds> <the arguments of apt-get>: apt-get, ended when it
# runs past <seconds>, and run again after a wait that doubles, up to
# `SCE_APT_TRIES` tries; the status of the last.
sce_apt_watched() {
    local seconds="$1" try status=0 wait="$SCE_APT_BACKOFF_SECONDS"
    shift
    for (( try = 1; try <= SCE_APT_TRIES; try++ )); do
        if timeout --kill-after=60 "$seconds" apt-get "$@"; then
            return 0
        else
            status=$?
        fi
        if (( try < SCE_APT_TRIES )); then
            printf 'apt: apt-get %s ended %d (124: still running after %d s); try %d in %d s\n' \
                "$*" "$status" "$seconds" "$(( try + 1 ))" "$wait" >&2
            sleep "$wait"
            wait=$(( wait * 2 ))
        fi
    done
    printf 'apt: apt-get %s ended %d on each of %d tries\n' "$*" "$status" "$SCE_APT_TRIES" >&2
    return "$status"
}

# ── What an install leaves of the machine and the moment ──────────────
#
# Some packages' scripts write, as they install, files that record the
# machine and the moment of the build rather than what was installed, and
# each made two builds of one context two images (issues 2, 3 and 4 of the
# repository; docs/adr/0215, the third amendment of 2026-12-18).
# `sce_apt_settle`, which every instruction that installs runs after its last
# install, leaves each in a state of the packages alone:
#
#   /etc/machine-id, /var/lib/dbus/machine-id
#             the random id systemd's and dbus's scripts write where there is
#             none. Each one an install wrote is given SCE_APT_MACHINE_ID, the
#             MD5 of the words `sce-gate-image`. Docker gives a container no
#             id of its own, so every container of an image shared the build's
#             id anyway; and the empty file machine-id(5) asks of an image
#             would end a program libdbus runs in, which reads the id and
#             aborts on an empty one ("failed to read machine uuid").
#   /var/cache/ldconfig/aux-cache
#             ldconfig's record of the libraries it read, by their inode and
#             change time on the machine that built: removed. ldconfig reads
#             the libraries without it and writes it again when it runs.
#   /var/cache/fontconfig/*
#             fc-cache's caches, which hold the times of the font directories
#             as the build wrote them. `rewrite-timestamp` moves those times
#             in the layer, so every image held caches fontconfig found stale:
#             removed, and fontconfig reads the fonts themselves.
#
# SCE_APT_ROOT names the root elsewhere, for the registry's self-test, which
# runs this as a user over a directory of its own
# (`a-gate-image-keeps-no-state-of-its-build`).
SCE_APT_MACHINE_ID="694e6e4fba65e43e419131ae93c1aec8"

sce_apt_settle() {
    local root="${SCE_APT_ROOT:-}" id
    for id in "$root/etc/machine-id" "$root/var/lib/dbus/machine-id"; do
        if [[ -s "$id" ]]; then
            printf '%s\n' "$SCE_APT_MACHINE_ID" >"$id"
        fi
    done
    rm -f "$root/var/cache/ldconfig/aux-cache"
    rm -rf "$root"/var/cache/fontconfig/*
}
