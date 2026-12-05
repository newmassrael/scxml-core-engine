// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The CBMC harness of a C11 implementation of a seam is written from the
//! seam's contracts (docs/adr/0170, D3 and D4, and the amendment of order
//! step 4).
//!
//! # What is held
//!
//! - The harness is one translation unit that includes the seam's header and
//!   the body's file, each by its absolute path, and refuses a path it cannot
//!   include so.
//! - Each world call is defined as its contract describes it, under the
//!   signature the seam's header declares.
//! - Its functions are the init's, where the seam has an init, then each
//!   operation's, each named by what its verdict names it and with the covers
//!   CBMC numbers in the order the function holds them.
//! - Every loop is unwound to one more than the longest byte string or fixed
//!   array the seam holds.
//! - A seam above another is refused, since its world holds the checked caller
//!   of the seam below, which the C11 interface does not have.
//! - A seam that holds a text is refused, since the harness makes no value of
//!   a text.

use std::path::{Path, PathBuf};

use sce_build::forge::generator::{C11Harness, C11HarnessTarget};
use sce_build::{seam_c11_harness_file, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A body at `/work/<body>` that compiles against `/work/<header>`.
fn target(header: &str, body: &str) -> C11HarnessTarget {
    C11HarnessTarget {
        interface: PathBuf::from("/work").join(header),
        body: PathBuf::from("/work").join(body),
    }
}

/// The harness of `target` for the seam at `path`, or the refusal.
fn harness(path: &Path, target: &C11HarnessTarget) -> Result<C11Harness, String> {
    seam_c11_harness_file(path, &[], &ForgeCompileOptions::default(), target)
        .map_err(|e| e.error.to_string())
        .map(|written| written.expect("the document is a seam"))
}

/// Each function of `harness` by its name and what its verdict names it.
fn functions(harness: &C11Harness) -> Vec<(&str, &str)> {
    harness
        .functions
        .iter()
        .map(|f| (f.function.as_str(), f.what.as_str()))
        .collect()
}

/// Assert that `text` holds each of `lines`.
fn holds(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(text.contains(line), "missing `{line}` in:\n{text}");
    }
}

/// Turns red if the harness of `link_tx` stops including the header and the
/// body by their paths, defines the world call under another signature than
/// the header's, names its functions or their covers otherwise, or unwinds a
/// loop to another bound than one past the frame of 64 bytes.
#[test]
fn the_harness_of_link_tx_proves_its_init_and_its_operation() {
    let written = harness(
        &repo_root().join("stdlib/link/link_tx.scxml"),
        &target("link_tx.h", "link_tx_copying.c"),
    )
    .expect("link_tx has a harness");
    holds(
        &written.text,
        &[
            "#include \"/work/link_tx.h\"",
            "#include \"/work/link_tx_copying.c\"",
            "struct link_tx_world {",
            "link_tx_world_transmit(link_tx_world_t *world, const link_tx_bytes_frame_max_t *bytes) {",
            "void sce_seam_proof_init(void) {",
            "void sce_seam_proof_operation_tx(void) {",
            "__CPROVER_assume(link_tx_invariant(&body));",
        ],
    );
    assert_eq!(
        functions(&written),
        [
            ("sce_seam_proof_init", "init"),
            ("sce_seam_proof_operation_tx", "step tx"),
        ]
    );
    assert_eq!(
        written.functions[0].covers,
        ["init reached", "init succeeds"]
    );
    assert_eq!(
        written.functions[1].covers,
        ["tx reached", "tx answers `sent`", "tx answers `dropped`"]
    );
    assert_eq!(written.unwind, 65);
}

/// Turns red if a seam of no init is given a harness of its init, a world call
/// of no result or of an integer result is defined otherwise than its header
/// declares it, or a seam of no byte string or array is unwound past one.
#[test]
fn the_harness_of_the_clock_proves_its_one_operation() {
    let written = harness(
        &repo_root().join("stdlib/clock/monotonic_clock.scxml"),
        &target("monotonic_clock.h", "monotonic_clock.c"),
    )
    .expect("the clock has a harness");
    holds(
        &written.text,
        &[
            "void monotonic_clock_world_sample(monotonic_clock_world_t *world) {",
            "uint32_t monotonic_clock_world_read_seconds(monotonic_clock_world_t *world) {",
            "void sce_seam_proof_operation_now_ms(void) {",
        ],
    );
    assert!(
        !written.text.contains("sce_seam_proof_init"),
        "a seam of no init has no harness of one:\n{}",
        written.text
    );
    assert_eq!(
        functions(&written),
        [("sce_seam_proof_operation_now_ms", "step now_ms")]
    );
    assert_eq!(written.functions[0].covers, ["now_ms reached"]);
    assert_eq!(written.unwind, 1);
}

/// Turns red if the harness includes a file by a path it cannot name as a
/// quoted absolute path.
#[test]
fn a_file_the_harness_cannot_include_by_its_absolute_path_is_refused() {
    let relative = C11HarnessTarget {
        interface: PathBuf::from("link_tx.h"),
        body: PathBuf::from("/work/link_tx_copying.c"),
    };
    let refusal = harness(&repo_root().join("stdlib/link/link_tx.scxml"), &relative)
        .expect_err("a relative header is refused");
    assert!(refusal.contains("by its absolute path"), "{refusal}");
}

/// Turns red if a body of a seam above another is given a C11 harness, whose
/// world would need the checked caller of the seam below.
#[test]
fn a_seam_above_another_is_refused_in_c11() {
    let refusal = harness(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/transport.scxml"),
        &target("transport.h", "transport.c"),
    )
    .expect_err("a seam above another has no C11 harness");
    assert!(refusal.contains("C11"), "{refusal}");
}

/// Turns red if a body of a seam whose operations take or answer a text is
/// given a C11 harness, which makes no value of a text.
#[test]
fn a_seam_that_holds_a_text_is_refused_in_c11() {
    let refusal = harness(
        &repo_root().join("backends/rust/seam-conformance/documents/label.scxml"),
        &target("label.h", "label.c"),
    )
    .expect_err("a seam that holds a text has no C11 harness");
    assert!(refusal.contains("holds a text"), "{refusal}");
    assert!(refusal.contains("proved in Rust"), "{refusal}");
}
