// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The name of a file the generator writes Go into.
//!
//! Go reads a file's NAME as a build constraint. `go/build` (`goodOSArchFile`)
//! cuts the name at its first `.`, ignores everything before its first `_`,
//! drops one trailing `_test`, and then reads the last `_`-separated token: a
//! file whose name ends in `_<GOOS>`, `_<GOARCH>` or `_<GOOS>_<GOARCH>` is built
//! only for that target. The go tool also reads every file whose name ends in
//! `_test.go` as a test of the package, which `go build` leaves out.
//!
//! A generated file is named after its document, and the document's author
//! never chose the name to say anything to Go: a codec called
//! `codec_variant_dispatch_at_arm` was written to `codec_variant_dispatch_at_arm.go`,
//! which Go builds only for 32-bit ARM, so on every other target the package had
//! no file and its importers failed with "build constraints exclude all Go
//! files". Nothing warns: `go build ./...` passes over the empty package.
//!
//! So every Go file name the generator derives from a document's name is made
//! here, by [`go_file_name`], and nowhere else.
//!
//! The go tool also skips every file whose name begins with `_` or `.`
//! (`go/build`'s `matchFile`), on every target: a document named `_draft`
//! (or `.draft`, or `-draft`, which snake-casing writes as `_draft`) was a
//! file no build read. That beginning is shifted as the ending is
//! ([`GO_LEADING_SHIFT`]).
//!
//! The tokens are Go's own tables, `KnownOS` and `KnownArch` of
//! `src/internal/syslist/syslist.go`, read from Go 1.24.2 ([`GO_SYSLIST_VERSION`];
//! Go 1.25.10 holds the same two tables). Go never removes an entry ("Do not
//! remove from this list, as it is used for filename matching"), and keeps names
//! of targets it has dropped (`nacl`) or never shipped (`armbe`, `sparc`), so the
//! list is the complete one and not the targets one release builds for. A test
//! holds the tables to the toolchain that is installed.

/// The Go release [`GO_KNOWN_OS`] and [`GO_KNOWN_ARCH`] were read from.
pub const GO_SYSLIST_VERSION: &str = "go1.24.2";

/// Every GOOS Go reads as a file-name constraint: `KnownOS` of Go's
/// `src/internal/syslist/syslist.go`, in its order.
pub const GO_KNOWN_OS: &[&str] = &[
    "aix",
    "android",
    "darwin",
    "dragonfly",
    "freebsd",
    "hurd",
    "illumos",
    "ios",
    "js",
    "linux",
    "nacl",
    "netbsd",
    "openbsd",
    "plan9",
    "solaris",
    "wasip1",
    "windows",
    "zos",
];

/// Every GOARCH Go reads as a file-name constraint: `KnownArch` of Go's
/// `src/internal/syslist/syslist.go`, in its order.
pub const GO_KNOWN_ARCH: &[&str] = &[
    "386",
    "amd64",
    "amd64p32",
    "arm",
    "armbe",
    "arm64",
    "arm64be",
    "loong64",
    "mips",
    "mipsle",
    "mips64",
    "mips64le",
    "mips64p32",
    "mips64p32le",
    "ppc",
    "ppc64",
    "ppc64le",
    "riscv",
    "riscv64",
    "s390",
    "s390x",
    "sparc",
    "sparc64",
    "wasm",
];

/// What [`go_file_name`] writes before a stem whose file the go tool would
/// skip. A digit: no name a document is written under in another backend (a
/// Rust module, a Kotlin class, a C identifier) begins with one, so the stems
/// the shift moves without need, those that begin `0_`, are names no document
/// is given.
pub const GO_LEADING_SHIFT: char = '0';

/// What ends the stem of a Go test file: `go test` builds `<stem>_test.go` with
/// the package's tests, and `go build` leaves it out.
pub const GO_TEST_SUFFIX: &str = "_test";

/// Whether Go reads `file_name` as built only for some targets: `go/build`'s
/// `goodOSArchFile`, which answers false on a target the name does not name.
///
/// `goodOSArchFile` also reads a `_<GOOS>_<GOARCH>` pair, but a pair ends in a
/// GOARCH, so a name it constrains always ends in a token this reads.
pub fn go_reads_a_target_constraint(file_name: &str) -> bool {
    let head = file_name
        .split_once('.')
        .map_or(file_name, |(head, _)| head);
    let Some(first) = head.find('_') else {
        // `linux.go` constrains nothing: since Go 1.4 a constraint needs a
        // non-empty part before it.
        return false;
    };
    let mut tokens: Vec<&str> = head[first..].split('_').collect();
    if tokens.last() == Some(&"test") {
        tokens.pop();
    }
    tokens
        .last()
        .is_some_and(|token| GO_KNOWN_OS.contains(token) || GO_KNOWN_ARCH.contains(token))
}

/// Whether the go tool skips `file_name` on every target: `go/build`'s
/// `matchFile` leaves out a file whose name begins with `_` or `.` before it
/// reads anything else of it.
pub fn go_ignores_the_file(file_name: &str) -> bool {
    file_name.starts_with(['_', '.'])
}

/// Whether the go tool reads `file_name` as a test of its package.
pub fn go_reads_a_test_file(file_name: &str) -> bool {
    file_name.ends_with(&format!("{GO_TEST_SUFFIX}.go"))
}

/// The Go file `<stem><suffix>.go`, spelled so Go builds it on every target and
/// reads it as a test exactly when `suffix` is [`GO_TEST_SUFFIX`].
///
/// `stem` is a name the generator spelled (a document's name snake-cased, which
/// writes `.` as `_`), and `suffix` is the generator's own (`_sm`,
/// `_unsupported`, [`GO_TEST_SUFFIX`], or none for a forge document's file).
///
/// A name Go would read otherwise gets one more `_` after the stem, which leaves
/// Go an empty last token: `codec_at_arm` is `codec_at_arm_.go`, its test
/// `codec_at_arm__test.go`, and `decode_test` is `decode_test_.go`. Every other
/// name is `<stem><suffix>.go` as it was, and a suffix that ends in a token of
/// the generator's own (`_sm`) shields any stem.
///
/// The escape is a SHIFT decided by the stem without its trailing underscores,
/// as [`crate::forge::local_spelling::go_local_spelling`]'s is: an author's own
/// `codec_at_arm_` is `codec_at_arm__.go`, so no two stems meet in one name.
///
/// A name the go tool would skip, one that begins with `_` or `.` (or a stem
/// that is empty, which leaves the suffix to begin the name), gets one
/// [`GO_LEADING_SHIFT`] before the stem first: `_draft` is `0_draft.go`. That
/// shift too is decided by the stem without its leading [`GO_LEADING_SHIFT`]s,
/// so an author's own `0_draft` is `00_draft.go` and the two never meet; and
/// the ending is then judged on the shifted stem, so `_arm` is `0_arm_.go`.
pub fn go_file_name(stem: &str, suffix: &str) -> String {
    let shifted = go_leading_shift(stem);
    let stem = shifted.as_str();
    let named = |stem: &str| format!("{stem}{suffix}.go");
    let as_meant = |name: &str| {
        !go_reads_a_target_constraint(name)
            && go_reads_a_test_file(name) == (suffix == GO_TEST_SUFFIX)
    };
    if as_meant(&named(stem.trim_end_matches('_'))) {
        named(stem)
    } else {
        named(&format!("{stem}_"))
    }
}

/// `stem` with one more [`GO_LEADING_SHIFT`] before it when, without its
/// leading ones, it is empty or begins as a name the go tool skips.
fn go_leading_shift(stem: &str) -> String {
    let rest = stem.trim_start_matches(GO_LEADING_SHIFT);
    if rest.is_empty() || go_ignores_the_file(rest) {
        format!("{GO_LEADING_SHIFT}{stem}")
    } else {
        stem.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Every token Go reads, and `test`, which makes a file a test.
    fn tokens() -> Vec<&'static str> {
        let mut tokens: Vec<&'static str> = GO_KNOWN_OS.to_vec();
        tokens.extend_from_slice(GO_KNOWN_ARCH);
        tokens.push("test");
        tokens
    }

    #[test]
    fn the_tables_hold_each_token_once_and_no_token_in_both() {
        let os: BTreeSet<&str> = GO_KNOWN_OS.iter().copied().collect();
        let arch: BTreeSet<&str> = GO_KNOWN_ARCH.iter().copied().collect();
        assert_eq!(os.len(), GO_KNOWN_OS.len(), "GO_KNOWN_OS repeats a token");
        assert_eq!(
            arch.len(),
            GO_KNOWN_ARCH.len(),
            "GO_KNOWN_ARCH repeats a token"
        );
        assert!(os.is_disjoint(&arch), "a token is both a GOOS and a GOARCH");
    }

    /// The readings `goodOSArchFile` gives, one per rule it applies.
    #[test]
    fn a_name_is_read_as_go_reads_it() {
        assert!(go_reads_a_target_constraint(
            "codec_variant_dispatch_at_arm.go"
        ));
        assert!(go_reads_a_target_constraint("x_linux.go"));
        assert!(go_reads_a_target_constraint("x_linux_amd64.go"));
        assert!(go_reads_a_target_constraint("x_arm_test.go"));
        assert!(go_reads_a_target_constraint("x_386.go"));
        assert!(go_reads_a_target_constraint("_arm.go"));
        // The part before the first `_` is never read.
        assert!(!go_reads_a_target_constraint("arm.go"));
        assert!(!go_reads_a_target_constraint("linux_x.go"));
        // `unix` is a build tag and no file-name constraint.
        assert!(!go_reads_a_target_constraint("x_unix.go"));
        assert!(!go_reads_a_target_constraint("x_arm_.go"));
        assert!(!go_reads_a_target_constraint("x_arm__test.go"));
        assert!(!go_reads_a_target_constraint("x_test.go"));
        assert!(go_reads_a_test_file("x_test.go"));
        assert!(!go_reads_a_test_file("x_test_.go"));
        assert!(go_ignores_the_file("_x.go"));
        assert!(go_ignores_the_file(".x.go"));
        assert!(go_ignores_the_file("_sm.go"));
        assert!(!go_ignores_the_file("x_.go"));
        assert!(!go_ignores_the_file("0_x.go"));
    }

    #[test]
    fn a_name_go_reads_as_meant_is_unchanged() {
        assert_eq!(
            go_file_name("codec_variant_dispatch", ""),
            "codec_variant_dispatch.go"
        );
        assert_eq!(
            go_file_name("algorithm_crc16", GO_TEST_SUFFIX),
            "algorithm_crc16_test.go"
        );
        assert_eq!(
            go_file_name("queue_scq", "_unsupported"),
            "queue_scq_unsupported.go"
        );
        assert_eq!(go_file_name("machine_arm", "_sm"), "machine_arm_sm.go");
        assert_eq!(go_file_name("arm", ""), "arm.go");
        assert_eq!(
            go_file_name("decode_test", GO_TEST_SUFFIX),
            "decode_test_test.go"
        );
    }

    #[test]
    fn a_name_go_would_read_otherwise_is_shifted() {
        assert_eq!(
            go_file_name("codec_variant_dispatch_at_arm", ""),
            "codec_variant_dispatch_at_arm_.go"
        );
        assert_eq!(
            go_file_name("codec_at_arm", GO_TEST_SUFFIX),
            "codec_at_arm__test.go"
        );
        assert_eq!(go_file_name("decode_test", ""), "decode_test_.go");
        assert_eq!(go_file_name("codec_at_arm_", ""), "codec_at_arm__.go");
    }

    /// Turns red where `go_file_name` leaves a stem's beginning as it is: the
    /// go tool skips `_draft.go` on every target.
    #[test]
    fn a_name_the_go_tool_would_skip_is_shifted_at_its_start() {
        assert_eq!(go_file_name("_draft", ""), "0_draft.go");
        assert_eq!(go_file_name(".draft", ""), "0.draft.go");
        assert_eq!(go_file_name("_draft", "_sm"), "0_draft_sm.go");
        assert_eq!(go_file_name("_draft", GO_TEST_SUFFIX), "0_draft_test.go");
        // An empty stem leaves the suffix to begin the name.
        assert_eq!(go_file_name("", "_sm"), "0_sm.go");
        assert_eq!(go_file_name("", ""), "0.go");
        // The author's own `0_draft` is moved once more, so it meets nothing.
        assert_eq!(go_file_name("0_draft", ""), "00_draft.go");
        assert_eq!(go_file_name("0", ""), "00.go");
        // A stem that begins `0` and then reads as Go builds it is kept.
        assert_eq!(go_file_name("0x", ""), "0x.go");
        // Both ends at once: the ending is judged on the shifted stem.
        assert_eq!(go_file_name("_arm", ""), "0_arm_.go");
        assert_eq!(go_file_name("_test", ""), "0_test_.go");
    }

    /// Every stem whose file the go tool would skip, beside the stems the
    /// shift moves without need, with every suffix the generator writes, is a
    /// name the go tool reads on every target, as a test exactly when it is
    /// one; and no two stems meet in one name.
    #[test]
    fn every_beginning_the_go_tool_skips_is_kept_off_the_start_of_a_name() {
        let suffixes = [
            "",
            GO_TEST_SUFFIX,
            "_sm",
            "_unsupported",
            "_transition_function",
        ];
        let mut stems: Vec<String> = Vec::new();
        for start in ["", "_", ".", "__", "0", "0_", "0.", "00_", "0x_", "x_"] {
            for rest in ["", "draft", "arm", "draft_linux", "test", "_"] {
                stems.push(format!("{start}{rest}"));
            }
        }
        stems.sort();
        stems.dedup();
        for suffix in suffixes {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for stem in &stems {
                let name = go_file_name(stem, suffix);
                assert!(
                    !go_ignores_the_file(&name),
                    "{stem:?} with {suffix:?} is {name}, which the go tool skips"
                );
                assert!(
                    !go_reads_a_target_constraint(&name),
                    "{stem:?} with {suffix:?} is {name}, which Go builds on some targets only"
                );
                assert_eq!(
                    go_reads_a_test_file(&name),
                    suffix == GO_TEST_SUFFIX,
                    "{stem:?} with {suffix:?} is {name}"
                );
                assert!(seen.insert(name.clone()), "two stems are both {name}");
            }
        }
    }

    /// Every stem that ends in a token Go reads, with every suffix the generator
    /// writes, is a name Go builds everywhere and reads as a test exactly when
    /// it is one; and no two stems meet in one name.
    #[test]
    fn every_token_go_reads_is_kept_off_the_end_of_a_name() {
        let suffixes = [
            "",
            GO_TEST_SUFFIX,
            "_sm",
            "_unsupported",
            "_transition_function",
        ];
        for suffix in suffixes {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for token in tokens() {
                for stem in [
                    format!("doc_{token}"),
                    format!("doc_{token}_"),
                    format!("doc_linux_{token}"),
                    format!("doc{token}"),
                ] {
                    let name = go_file_name(&stem, suffix);
                    assert!(
                        !go_reads_a_target_constraint(&name),
                        "{stem} with {suffix:?} is {name}, which Go builds on some targets only"
                    );
                    assert_eq!(
                        go_reads_a_test_file(&name),
                        suffix == GO_TEST_SUFFIX,
                        "{stem} with {suffix:?} is {name}"
                    );
                    assert!(seen.insert(name.clone()), "two stems are both {name}");
                }
            }
        }
    }
}
