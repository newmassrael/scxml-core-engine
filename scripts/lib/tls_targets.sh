#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The TLS crates built for one target (docs/adr/0079, the amendments of
# 2026-12-18), sourced by the two gates that build them after scripts/gates/lib.sh:
# `tls-targets`, on the hosted runners whose platforms the fleet does not have,
# and `tls-musl`, in the host image. One list of what is built and one setup of
# each target's C compiler, so that the two gates cannot come to build different
# things.
#
# What a target asks of its host is a C compiler for it: AWS-LC, the cryptography
# of the default provider, is C and assembly that `aws-lc-sys` compiles with the
# `cc` crate, with no CMake, bindgen or Go. The Mesh's build script runs the
# generator on the host (docs/adr/0097), which links the host's libxml2 and makes
# its bindings with libclang; that is the host's, whatever the target, and a host
# without it cannot run the gate.
#
# What is built, each for the target with the lock file's versions:
#   sce-rust-tls         rustls on the default provider, which compiles AWS-LC;
#   sce-rust-mesh        the module `tls` and the WebSocket and HTTPS bindings that
#                        run on it (rustls-platform-verifier, tokio-rustls);
#   sce-rust-relay       the client side of the relay's WebSocket binding;
#   sce-rust-host-http   the transport of a server's HTTP operation;
# and what links them: on a device (Android, iOS) the library of the C ABI an
# application links (sce-rust-peer-capi, a cdylib and a staticlib), on a server
# (macOS, Windows, Linux with musl) the relay's program (`sce-relay`).

# The API level the Android build compiles and links against: the lowest the
# Android application of this repository supports (`minSdk` of
# backends/kotlin/android-app/build.gradle.kts).
SCE_TLS_ANDROID_API=24

# The release of iOS and of macOS the Apple builds state they run on: the lowest
# the Swift packages of this repository support (`platforms` of
# backends/swift/*/Package.swift). Each is named to both compilers of the build,
# rustc and the C compiler the `cc` crate runs, which take it from
# IPHONEOS_DEPLOYMENT_TARGET and MACOSX_DEPLOYMENT_TARGET. Without it they
# disagree: rustc builds and links for its own floor (iOS 10.0, macOS 11.0) and
# `cc` compiles AWS-LC for the floor of the Xcode SDK it finds. The objects then
# call what that SDK's release first has (`___chkstk_darwin`, from iOS 13), and
# a link for iOS 10.0 does not find it.
SCE_TLS_IOS_RELEASE=18.0
SCE_TLS_MACOS_RELEASE=15.0

# Every target the gates build, and which of the two gates builds it.
SCE_TLS_HOSTED_TARGETS="aarch64-linux-android aarch64-apple-ios aarch64-apple-darwin x86_64-pc-windows-msvc"
SCE_TLS_IMAGE_TARGETS="x86_64-unknown-linux-musl"

# Make the host ready to build for target `$1`: its C compiler, archiver and
# linker named to cargo and to the `cc` crate, the host's libxml2 found, and the
# target's standard library present. A part that is missing ends the gate as
# "could not run" and names it.
sce_tls_targets_prepare() {
    local target="$1" host ndk prebuilt bin clang xcode
    host="$(uname -s)"
    case "$target" in
        aarch64-linux-android)
            ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
            [[ -n "$ndk" && -d "$ndk" ]] ||
                sce_gate_cannot_run "the Android build needs the NDK, which ANDROID_NDK_HOME or ANDROID_NDK_ROOT names (got '$ndk')"
            case "$host" in
                Darwin) prebuilt=darwin-x86_64 ;;
                Linux) prebuilt=linux-x86_64 ;;
                *) sce_gate_cannot_run "the NDK has no prebuilt toolchain for this host ($host)" ;;
            esac
            bin="$ndk/toolchains/llvm/prebuilt/$prebuilt/bin"
            clang="$bin/aarch64-linux-android${SCE_TLS_ANDROID_API}-clang"
            [[ -x "$clang" ]] || sce_gate_cannot_run "the NDK at $ndk has no $clang"
            export ANDROID_NDK_ROOT="$ndk"
            export CC_aarch64_linux_android="$clang"
            export AR_aarch64_linux_android="$bin/llvm-ar"
            export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$clang"
            printf '  [%s] the NDK: %s\n' "$SCE_GATE_SLUG" \
                "$(sed -n 's/^Pkg.Revision *= *//p' "$ndk/source.properties" 2>/dev/null || echo "$ndk")"
            ;;
        aarch64-apple-ios | aarch64-apple-darwin)
            [[ "$host" == Darwin ]] ||
                sce_gate_cannot_run "$target is built with Xcode, on a macOS host; this host is $host"
            command -v xcrun >/dev/null 2>&1 || sce_gate_cannot_run "no xcrun on PATH: Xcode is not installed"
            xcode="$(xcodebuild -version 2>/dev/null)" || xcode="(xcodebuild -version failed)"
            printf '  [%s] Xcode: %s\n' "$SCE_GATE_SLUG" "${xcode%%$'\n'*}"
            case "$target" in
                *-apple-ios) export IPHONEOS_DEPLOYMENT_TARGET="$SCE_TLS_IOS_RELEASE" ;;
                *) export MACOSX_DEPLOYMENT_TARGET="$SCE_TLS_MACOS_RELEASE" ;;
            esac
            ;;
        x86_64-pc-windows-msvc)
            case "$host" in
                MINGW* | MSYS* | CYGWIN*) ;;
                *) sce_gate_cannot_run "$target is built with MSVC, on a Windows host under Git Bash; this host is $host" ;;
            esac
            sce_gate_msvc_vcpkg "${SCE_VCPKG_TRIPLET:-x64-windows}"
            ;;
        x86_64-unknown-linux-musl)
            [[ "$host" == Linux ]] ||
                sce_gate_cannot_run "$target is built on a Linux host; this host is $host"
            # The host's gcc reads glibc's headers, and AWS-LC compiled with them names
            # functions musl does not have; musl-gcc reads musl's (docs/SCE_RELAY_DEPLOY.md,
            # section 1).
            command -v musl-gcc >/dev/null 2>&1 ||
                sce_gate_cannot_run "no musl-gcc on PATH (the musl-tools package of the host image)"
            export CC_x86_64_unknown_linux_musl=musl-gcc
            ;;
        *)
            sce_gate_cannot_run "no setup for target '$target'; the TLS gates build $SCE_TLS_HOSTED_TARGETS $SCE_TLS_IMAGE_TARGETS"
            ;;
    esac
    # libxml2 for the generator the Mesh's build script runs: through vcpkg on
    # Windows (above), through pkg-config everywhere else.
    case "$host" in
        MINGW* | MSYS* | CYGWIN*) ;;
        *)
            pkg-config --exists libxml-2.0 ||
                sce_gate_cannot_run "pkg-config finds no libxml-2.0 on this host, which the generator the Mesh's build script runs links"
            ;;
    esac
    sce_gate_require_rust_target "$target"
}

# Build the TLS crates for target `$1`, after making the host ready for it. Each
# build is a part of the gate (`sce_gate_part`), with `SCE_TLS_TARGET` the
# target.
sce_tls_targets_build() {
    SCE_TLS_TARGET="$1"
    sce_tls_targets_prepare "$SCE_TLS_TARGET"

    sce_gate_parts tls mesh relay_client host_http
    case "$SCE_TLS_TARGET" in
        *-linux-android | *-apple-ios) sce_gate_parts peer_capi ;;
        *) sce_gate_parts relay_program ;;
    esac
}

part_tls() {
    sce_gate_step "rustls on the default provider, for $SCE_TLS_TARGET"
    sce_gate_tested -- cargo build --locked --target "$SCE_TLS_TARGET" -p sce-rust-tls \
        || sce_gate_fail "sce-rust-tls for $SCE_TLS_TARGET"
}
part_mesh() {
    sce_gate_step "the Mesh's TLS and its WebSocket and HTTPS bindings, for $SCE_TLS_TARGET"
    sce_gate_tested -- cargo build --locked --target "$SCE_TLS_TARGET" -p sce-rust-mesh --features tls,wss,https \
        || sce_gate_fail "sce-rust-mesh with tls, wss and https for $SCE_TLS_TARGET"
}
part_relay_client() {
    sce_gate_step "the relay's WebSocket client, for $SCE_TLS_TARGET"
    sce_gate_tested -- cargo build --locked --target "$SCE_TLS_TARGET" -p sce-rust-relay --features wss \
        || sce_gate_fail "sce-rust-relay with wss for $SCE_TLS_TARGET"
}
part_host_http() {
    sce_gate_step "the server's HTTP transport, for $SCE_TLS_TARGET"
    sce_gate_tested -- cargo build --locked --target "$SCE_TLS_TARGET" -p sce-rust-host-http \
        || sce_gate_fail "sce-rust-host-http for $SCE_TLS_TARGET"
}
part_peer_capi() {
    sce_gate_step "the C ABI library a device's application links, for $SCE_TLS_TARGET"
    sce_gate_tested -- cargo build --locked --target "$SCE_TLS_TARGET" -p sce-rust-peer-capi \
        || sce_gate_fail "sce-rust-peer-capi for $SCE_TLS_TARGET"
}
part_relay_program() {
    sce_gate_step "the relay's program, linked, for $SCE_TLS_TARGET"
    sce_gate_tested -- cargo build --locked --target "$SCE_TLS_TARGET" -p sce-rust-relay-server --bin sce-relay \
        || sce_gate_fail "sce-relay for $SCE_TLS_TARGET"
}
