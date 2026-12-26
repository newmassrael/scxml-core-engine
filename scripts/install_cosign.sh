#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Install the cosign release that signs the gate images and checks them, from
# the binary sigstore publishes, checked against the SHA-256 its release lists.
#
#     scripts/install_cosign.sh
#
# The release is COSIGN_VERSION below, the one place it is written. The builder
# of the gate images signs and attests with it (.github/workflows/gate-images.yml),
# and a reader of an image verifies with it (`verified` in
# tools/git-hooks/gate_image.py); a signature is read by the release that wrote
# it or a later one, so the two move together, in one commit.
#
# The binary goes to COSIGN_ROOT/bin/cosign (default
# ~/.local/share/cosign/<release>); a workflow names a COSIGN_ROOT of its own
# and puts its bin/ on PATH.
#
# What it needs and does not install: curl and sha256sum, and access to
# github.com.
set -euo pipefail

COSIGN_VERSION=3.1.6

# The SHA-256 of each binary this script may install, as cosign_checksums.txt
# of the release lists it
# (https://github.com/sigstore/cosign/releases/download/v<release>/cosign_checksums.txt;
# taken 2026-12-09). A binary with no line here is refused by name rather than
# downloaded unchecked: moving COSIGN_VERSION moves these lines, taken the same
# way, in the same commit.
COSIGN_BINARY_SHA256=(
    "cosign-linux-amd64 318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6"
    "cosign-linux-arm64 bbb2ebc765f483cf9fac42da8763dddc2b55b350ee12ea0c44a520a6d6d52334"
)

COSIGN_ROOT="${COSIGN_ROOT:-$HOME/.local/share/cosign/$COSIGN_VERSION}"
BIN="$COSIGN_ROOT/bin/cosign"

# Whether the binary at $BIN runs and names the release.
installed() {
    [[ -x "$BIN" ]] && "$BIN" version 2>/dev/null \
        | grep -E "^GitVersion:[[:space:]]+v${COSIGN_VERSION//./\\.}$" >/dev/null
}

if installed; then
    echo "cosign $COSIGN_VERSION is already installed at $BIN"
    exit 0
fi

case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) file="cosign-linux-amd64" ;;
    Linux-aarch64) file="cosign-linux-arm64" ;;
    *)
        echo "install_cosign: no cosign binary is known for $(uname -s) $(uname -m)" >&2
        exit 1
        ;;
esac
sum=""
for entry in "${COSIGN_BINARY_SHA256[@]}"; do
    if [[ "${entry%% *}" == "$file" ]]; then
        sum="${entry#* }"
    fi
done
if [[ -z "$sum" ]]; then
    echo "install_cosign: no SHA-256 is recorded for $file; add its line to COSIGN_BINARY_SHA256" >&2
    exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# `--retry` alone gives up on a connection the host resets.
curl --proto =https --tlsv1.2 -fsSL --retry 3 --retry-all-errors \
    "https://github.com/sigstore/cosign/releases/download/v$COSIGN_VERSION/$file" -o "$work/cosign"
if ! printf '%s  %s\n' "$sum" "$work/cosign" | sha256sum --check --status; then
    echo "install_cosign: $file does not have the recorded SHA-256 $sum" >&2
    exit 1
fi
mkdir -p "$COSIGN_ROOT/bin"
install -m 0755 "$work/cosign" "$BIN"

if ! installed; then
    echo "install_cosign: $BIN does not report cosign v$COSIGN_VERSION" >&2
    exit 1
fi
echo "cosign $COSIGN_VERSION installed at $BIN"
