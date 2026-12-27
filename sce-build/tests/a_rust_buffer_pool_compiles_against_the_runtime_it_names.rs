// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A generated Rust buffer pool compiled with `rustc` and `clippy-driver`
//! against the runtime it names: a lent slot's name is SCE's one generational
//! index, `sce_forge_runtime::portable::SlotIndex` (docs/adr/0154 D2, docs/adr/0111 D4,
//! both as amended 2026-12-05), so the pool is no longer a file that compiles
//! alone, and these runs carry the flags that find the runtime crates
//! (`common::rust_runtime`).

use crate::common;

use sce_build::generator::Language;
use sce_build::{compile_forge_from_string, DocumentLabel};
use std::path::Path;
use std::process::Command;

/// The emitted Rust buffer-pool module must compile *and its own tests must
/// pass*: byte assertions alone do not prove the phantom-typed `Slot<S>` API is
/// well-formed, and compiling alone does not prove it behaves.
///
/// Drives the generator output through `rustc --test` and runs the resulting
/// binary. The template emits a `mod generated_tests` walking both DMA arms
/// end to end, and the retirement of a slot whose generation would wrap; a test
/// that ships in every pool and runs in none is the same shape as a gate that
/// never fires.
#[test]
fn buffer_pool_rust_emitted_module_compiles_and_its_tests_pass() {
    // The owner's pool with cache maintenance, whose own storage keeps one
    // state per slot beside a lending pool of plain cells, and a shared pool,
    // whose own storage keeps a book of atomic words (docs/adr/0111 D4). Each
    // with the least count of the generated tests it has, counted off the
    // template's `mod generated_tests`.
    let documents = [
        (
            "rx_pool_sram1",
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="rx_pool_sram1" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:dma-channel>DW0_CH3</sce:dma-channel>
  <sce:cache-policy>maintain</sce:cache-policy>
</scxml>"##,
            27usize,
        ),
        (
            "tx_pool_shared",
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="tx_pool_shared" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
  <sce:sharing>shared</sce:sharing>
</scxml>"##,
            33,
        ),
    ];
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let runtime = common::rust_runtime::rustc_flags(scratch.path());
    for (name, scxml, least) in documents {
        let label = DocumentLabel {
            identifier: name,
            diagnostic_label: "generated_pool.scxml",
        };
        let out = compile_forge_from_string(scxml, label, Language::Rust)
            .expect("forge rust codegen must succeed for a well-formed buffer-pool");
        let (_, body) = &out.files[0];

        let src = scratch.path().join(format!("{name}.rs"));
        // `cache-policy: maintain` declares the two cache-maintenance externs,
        // so a *linked* binary needs them to resolve. On target they come from
        // `sce_intrinsics_runtime`; here host no-ops are enough, the same stubs
        // the C11 driver test provides. Appended rather than emitted: the
        // generated module must not carry host stubs to target. In a submodule:
        // the generated file already declares these names in its `extern`
        // block, and it is the exported C symbol that resolves the link, not
        // the Rust path.
        let harness_src = format!(
            "{body}\n\
             mod host_cache_stubs {{\n\
             #[no_mangle]\n\
             pub extern \"C\" fn sce_dcache_clean_by_addr(_s: *const core::ffi::c_void, _n: usize) {{}}\n\
             #[no_mangle]\n\
             pub extern \"C\" fn sce_dcache_invalidate_by_addr(_s: *mut core::ffi::c_void, _n: usize) {{}}\n\
             }}\n"
        );
        std::fs::write(&src, &harness_src).expect("write generated source");

        let harness = scratch.path().join(format!("{name}_tests"));
        let compiled = Command::new("rustc")
            .arg("--edition=2021")
            .arg("--test")
            .arg("-o")
            .arg(&harness)
            .arg(&src)
            .args(&runtime)
            .arg("--cap-lints")
            .arg("allow")
            .output()
            .expect("rustc must be on PATH for the build environment");

        assert!(
            compiled.status.success(),
            "{name}: generated Rust source must compile under rustc.\nstdout:\n{}\nstderr:\n{}\n--- source ---\n{}",
            String::from_utf8_lossy(&compiled.stdout),
            String::from_utf8_lossy(&compiled.stderr),
            body,
        );

        let ran = Command::new(&harness)
            .output()
            .expect("the compiled test harness must be runnable");
        let stdout = String::from_utf8_lossy(&ran.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&ran.stderr).into_owned();

        assert!(
            ran.status.success(),
            "{name}: the generated module's own tests must pass.\nstdout:\n{stdout}\nstderr:\n{stderr}\n--- source ---\n{body}",
        );
        // A harness that compiled but collected nothing would report success
        // with `0 passed`, which is the silent shape this test exists to rule
        // out. The lower bound is counted off the template's current
        // `mod generated_tests`.
        let ran_count = stdout
            .lines()
            .find_map(|l| l.strip_prefix("test result: ok. "))
            .and_then(|rest| rest.split(' ').next())
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or_else(|| panic!("could not read the test count from:\n{stdout}"));
        assert!(
            ran_count >= least,
            "{name}: only {ran_count} generated tests ran; the emitted `mod generated_tests` \
             has lost cases or stopped being collected.\n{stdout}",
        );
        assert!(
            stdout.contains("a_slot_whose_generation_would_wrap_is_retired_and_never_lent_again ... ok"),
            "{name}: the retirement of a slot whose generation would wrap ran in no pool.\n{stdout}",
        );
    }
}

/// The emitted Rust buffer pool is total outside `#[cfg(test)]` under the
/// panic-free lint set a consumer denies on the crate that holds it: no
/// indexing or slicing, no unchecked arithmetic, and no `unwrap`, `expect`,
/// `panic!`, `unreachable!`, `todo!` or `unimplemented!`. The pool sits on
/// the DMA path, where a panic is a stopped device, and the slot tables are
/// reached through an index type with no value out of range rather than
/// through a bounds check.
///
/// Run over the shapes that render different code: the plain pool, the
/// reassembly variant (its bitmap width is a const expression), a
/// `cache-policy: maintain` pool (its cache calls reach a slot's bytes on the
/// arm and completion edges) and a shared pool (its book is atomic words). Not
/// under `--test`, so the lints judge exactly the code a consumer ships; the
/// generated tests may index. `-D warnings` besides, so the pool's own default
/// lints stay clean as well.
///
/// A probe that indexes an array is run with the same flags first and must be
/// refused: on a toolchain where the lints judged nothing, every pool would
/// pass.
#[test]
fn buffer_pool_rust_emitted_module_is_clean_under_the_panic_free_lints() {
    use sce_build::rust_lint_policy::PANIC_FREE_LINTS;
    let Some(clippy) = sce_build::toolchain::locate("clippy-driver") else {
        sce_build::toolchain::skipped(
            "buffer_pool_rust_emitted_module_is_clean_under_the_panic_free_lints: \
             clippy-driver not on PATH",
        );
        return;
    };

    let scratch = tempfile::tempdir().expect("a scratch directory");
    let runtime = common::rust_runtime::rustc_flags(scratch.path());
    let lint = |crate_name: &str, src: &Path| {
        let mut command = Command::new(&clippy);
        command
            .args(["--edition", "2021", "--crate-type", "rlib"])
            .args(["--crate-name", crate_name, "-D", "warnings"])
            .args(&runtime);
        for name in PANIC_FREE_LINTS {
            command.args(["-D", name]);
        }
        command
            .arg("--out-dir")
            .arg(scratch.path())
            .arg(src)
            .output()
            .expect("run clippy-driver")
    };

    let probe = scratch.path().join("probe.rs");
    std::fs::write(
        &probe,
        "pub fn at(table: &[u8; 4], i: usize) -> u8 {\n    table[i]\n}\n",
    )
    .expect("write the probe");
    let refused = lint("probe", &probe);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success()
            && (said.contains("indexing_slicing") || said.contains("indexing-slicing")),
        "clippy-driver let an array index through under -D clippy::indexing_slicing, \
         so a clean pool below would prove nothing.\nstderr:\n{said}",
    );

    let document = |name: &str, fields: &str| {
        format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="{name}" version="1.0">
{fields}
</scxml>"##
        )
    };
    let pools = [
        (
            "pool_plain",
            document(
                "pool_plain",
                "  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>",
            ),
        ),
        (
            "pool_reassembly",
            document(
                "pool_reassembly",
                "  <sce:variant>reassembly</sce:variant>
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>4096</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>32</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
  <sce:max-fragments-per-message>16</sce:max-fragments-per-message>
  <sce:reassembly-timeout-ms>500</sce:reassembly-timeout-ms>
  <sce:per-peer-quota>2</sce:per-peer-quota>",
            ),
        ),
        (
            "pool_maintain",
            document(
                "pool_maintain",
                "  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:dma-channel>DW0_CH3</sce:dma-channel>
  <sce:cache-policy>maintain</sce:cache-policy>",
            ),
        ),
        // docs/adr/0111 D4: a shared pool's book is atomic words, a different
        // body for every transition.
        (
            "pool_shared",
            document(
                "pool_shared",
                "  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>maintain</sce:cache-policy>
  <sce:sharing>shared</sce:sharing>",
            ),
        ),
    ];
    for (name, scxml) in pools {
        let label = DocumentLabel {
            identifier: name,
            diagnostic_label: "panic_free_pool.scxml",
        };
        let out = compile_forge_from_string(&scxml, label, Language::Rust)
            .unwrap_or_else(|e| panic!("{name}: forge rust codegen must succeed: {e:?}"));
        let filename = format!("{name}.rs");
        let body = out
            .files
            .iter()
            .find(|(n, _)| *n == filename)
            .map(|(_, b)| b.as_str())
            .unwrap_or_else(|| panic!("{name}: the Rust pool must emit {filename}"));
        let src = scratch.path().join(&filename);
        std::fs::write(&src, body).expect("write generated source");
        let linted = lint(name, &src);
        assert!(
            linted.status.success(),
            "{name}: the generated pool must be clean under -D warnings and the \
             panic-free lints {PANIC_FREE_LINTS:?}.\nstderr:\n{}\n--- source ---\n{body}",
            String::from_utf8_lossy(&linted.stderr),
        );
    }
}
