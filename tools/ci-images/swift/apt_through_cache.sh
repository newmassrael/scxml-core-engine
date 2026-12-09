# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
# shellcheck shell=bash
#
# Sourced by every instruction of this image that runs apt-get, which then
# calls `sce_apt_through_cache` before its first apt-get (docs/adr/0215, "A
# cache of the package archives"). The same file stands beside every
# Containerfile that runs apt-get, since a build reads its own directory
# alone; the registry's self-test holds the copies to one another
# (`a-gate-image-fetches-its-packages-through-a-cache-it-may-be-given`).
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
#     origin). The sources the image keeps are not touched.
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

sce_apt_through_cache() {
    local secret=/run/sce-apt/cache parts=/run/sce-apt/sources.list.d url host port source
    mkdir -p /var/log/apt
    [[ -s "$secret" ]] || return 0
    url="$(tr -d '[:space:]' <"$secret")"
    if [[ ! "$url" =~ ^http://([A-Za-z0-9.-]+|\[[0-9A-Fa-f:]+\]):([0-9]{1,5})/?$ ]]; then
        printf 'apt: the secret apt-cache is no http://<host>:<port>; fetching directly\n' >&2
        return 0
    fi
    host="${BASH_REMATCH[1]}"
    port="${BASH_REMATCH[2]}"
    mkdir -p "$parts"
    : >/run/sce-apt/sources.list
    for source in /etc/apt/sources.list /etc/apt/sources.list.d/*.list \
            /etc/apt/sources.list.d/*.sources; do
        [[ -f "$source" ]] || continue
        sed 's#https://#http://#g' "$source" >"$parts/$(basename "$source")"
    done
    printf '%s\n' '#!/bin/bash' \
        "if timeout 3 bash -c 'exec 3<>/dev/tcp/$host/$port' 2>/dev/null; then" \
        "    echo 'http://$host:$port/'" \
        'else' \
        '    echo DIRECT' \
        'fi' >/run/sce-apt/detect
    chmod 0755 /run/sce-apt/detect
    printf '%s\n' \
        'Dir::Etc::SourceList "/run/sce-apt/sources.list";' \
        "Dir::Etc::SourceParts \"$parts\";" \
        'Acquire::http::Proxy-Auto-Detect "/run/sce-apt/detect";' \
        >/run/sce-apt/apt.conf
    export APT_CONFIG=/run/sce-apt/apt.conf
}
