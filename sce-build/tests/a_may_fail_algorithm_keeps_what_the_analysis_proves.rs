// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm that declares `may-fail` checks only what the interval
//! analysis cannot prove (SCE_FORGE.md §3.4.1): an integer operation, an index
//! read or a narrowing store it proves keeps the form it has in a body that
//! declares no failure, and `may-fail` changes only what the others answer.
//! A Rust index read is the one exception: it is the checked read whether or
//! not it is proven, so a broken proof is the caller's `out-of-range` and
//! never a stop of the program.
//!
//! `proven_and_checked` walks its input under `i < n`, reading `data[i]` and
//! stepping `i + 1`, and stores `i & 255` in a `uint8`: all proven. It adds
//! two `uint32` values, reads `data[bonus]` with nothing guarding `bonus`, and
//! stores a `uint32` in a `uint8`: none proven, each checked.

use std::path::Path;

use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// What `language` generates for the fixture. Go is handed the module path
/// its imports are under, which every other backend ignores.
fn generated(language: Language) -> GeneratedOutput {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/may_fail_proofs/proven_and_checked.scxml");
    sce_build::compile_forge_file(&path, language, &[], &options).unwrap_or_else(|e| {
        panic!(
            "proven_and_checked does not generate on {}: {}",
            language.canonical_name(),
            e.error
        )
    })
}

/// Every file `language` generates for the fixture, joined, with no
/// whitespace.
fn compact_unit(language: Language) -> String {
    generated(language)
        .files
        .iter()
        .flat_map(|(_, text)| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// `code` holds each of `held` and none of `absent`.
fn holds(code: &str, held: &[&str], absent: &[&str]) {
    for text in held {
        assert!(code.contains(text), "no `{text}` in:\n{code}");
    }
    for text in absent {
        assert!(!code.contains(text), "`{text}` in:\n{code}");
    }
}

/// Rust prints each proven arithmetic operation through the forge runtime's
/// `algorithm::proven`, as a body that declares no failure does, and hands on
/// with `?` the failure of each one it could not prove. Every index read, the
/// proven `data[i]` with the unproven `data[bonus]`, is the checked read: the
/// proven read stops the program where its proof is broken, and this body has
/// a failure to hand that on as instead.
#[test]
fn rust_prints_the_proven_arithmetic_proven_and_checks_every_read() {
    let code = compact_unit(Language::Rust);
    holds(
        &code,
        &[
            "sce_forge_runtime::algorithm::checked::at(&data,iasi128)?",
            "sce_forge_runtime::algorithm::proven::u32::add(i,1)",
            "sce_forge_runtime::algorithm::checked::u32::add(sum,bonus)?",
            "sce_forge_runtime::algorithm::checked::at(&data,bonusasi128)?",
            "sce_forge_runtime::algorithm::checked::u8::narrow(nasi128)?",
        ],
        &[
            "sce_forge_runtime::algorithm::proven::at(",
            "sce_forge_runtime::algorithm::proven::at_ref(",
            "sce_forge_runtime::algorithm::checked::u32::add(i,1)?",
        ],
    );
    assert_eq!(
        code.matches("sce_forge_runtime::algorithm::checked::u8::narrow(")
            .count(),
        1,
        "`i & 255` is proven to fit its `uint8` and is stored unchecked:\n{code}"
    );
}

/// C11 prints each proven operation as its operator and its index, as a body
/// that declares no failure does, and records the failure of each one it
/// could not prove.
#[test]
fn c11_prints_the_proven_operations_as_written_and_checks_the_rest() {
    let code = compact_unit(Language::C11);
    holds(
        &code,
        &[
            "data.data[i]",
            "i=i+1;",
            "sce_forge_checked_add_u32(&sce_failure_,sum,bonus)",
            "sce_forge_checked_index_from_u(&sce_failure_,bonus,data.len)",
            "sce_forge_checked_narrow_u8_from_u(&sce_failure_,n)",
        ],
        &[
            "sce_forge_checked_index_from_u(&sce_failure_,i,",
            "sce_forge_checked_add_u32(&sce_failure_,i,1)",
        ],
    );
    assert_eq!(
        code.matches("sce_forge_checked_narrow_").count(),
        1,
        "`i & 255` is proven to fit its `uint8` and is stored unchecked:\n{code}"
    );
}

/// C++ converts the proven store of a `uint32` into a `uint8` by the place's
/// type, as Rust converts it, since a list-initialization refuses the narrowing
/// an implicit conversion makes, and narrows the store it could not prove
/// through the runtime's checked narrowing, which answers the place's type.
///
/// Turns red where `expr::cpp_coerce` leaves a narrowing integer implicit.
#[test]
fn cpp_converts_the_proven_narrowing_store_and_checks_the_rest() {
    let code = compact_unit(Language::Cpp);
    holds(
        &code,
        &[
            "static_cast<std::uint8_t>(i&",
            "SCE::Forge::Checked::narrow<std::uint8_t,std::uint32_t>(sce_failure_,n)",
        ],
        &["static_cast<std::uint8_t>(n)"],
    );
}

/// Python reads and adds a proven operation as a body that declares no
/// failure does, and goes through `sce_algorithm` for each one it could not
/// prove.
#[test]
fn python_computes_the_proven_operations_as_written_and_checks_the_rest() {
    let code = compact_unit(Language::Python);
    holds(
        &code,
        &[
            "sce_algorithm.U32.add(sum,bonus)",
            "sce_algorithm.at(data,bonus)",
            "sce_algorithm.U8.narrow(n)",
        ],
        &["sce_algorithm.at(data,i)", "sce_algorithm.U32.add(i,1)"],
    );
}

/// Every backend writes the algorithm, the proven operations among its
/// checked ones.
#[test]
fn every_backend_writes_a_body_of_proven_and_checked_operations() {
    for &language in Language::ALL {
        let output = generated(language);
        assert!(
            !output.files.is_empty(),
            "{} writes no file",
            language.canonical_name()
        );
    }
}
