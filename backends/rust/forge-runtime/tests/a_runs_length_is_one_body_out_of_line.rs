// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0195, decision 8: the length of a lent run, a loop over its
//! slices read by every encode that bounds a run, is one body out of line, so
//! an image holds it once and not at each encode that reads it. Rust states no
//! inlining a test can observe, so the test reads the attribute where the
//! function is declared, as the generator's tests read the attributes it
//! prints.

const LAYOUT: &str = include_str!("../src/table/layout.rs");

/// The lines of `FrameRun`'s own `impl` block.
fn frame_run_impl() -> Vec<&'static str> {
    let start = LAYOUT
        .find("impl<'a> FrameRun<'a> {")
        .expect("layout.rs implements FrameRun");
    let block = &LAYOUT[start..];
    let end = block.find("\n}\n").expect("FrameRun's impl block ends");
    block[..end].lines().collect()
}

#[test]
fn a_runs_length_is_declared_out_of_line() {
    let lines = frame_run_impl();
    let at = lines
        .iter()
        .position(|line| line.trim() == "pub fn len(&self) -> usize {")
        .expect("FrameRun declares len");
    let attributes: Vec<&str> = lines[..at]
        .iter()
        .rev()
        .map(|line| line.trim())
        .take_while(|line| line.starts_with("#[") || line.starts_with("///"))
        .filter(|line| line.starts_with("#["))
        .collect();
    assert_eq!(
        attributes,
        ["#[inline(never)]"],
        "FrameRun::len is one body out of line (docs/adr/0195, decision 8)"
    );
}

#[test]
fn a_runs_length_counts_the_bytes_of_every_slice() {
    use sce_forge_runtime::table::{FrameBytes, FrameRun};
    let first = FrameBytes::new(b"abc");
    let second = FrameBytes::new(b"de");
    let slices = [first, second];
    assert_eq!(FrameRun::new(&slices).len(), 5);
    assert_eq!(FrameRun::empty().len(), 0);
    assert!(FrameRun::empty().is_empty());
}
