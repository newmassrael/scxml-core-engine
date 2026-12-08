// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A byte string an algorithm returns without declaring `may-fail` is
//! infallible (SCE_FORGE.md §4.12, byte-buffer-build): the build proves every
//! append of the body keeps the buffer within its bound, from the guards that
//! reach it, and writes the algorithm with no failure to hand on where a
//! backend bounds its buffers (Rust, C11). An append it cannot prove so is
//! refused on every backend and in the Interpreter, by name, before any code
//! is written; the signature is never widened to a failure it does not state.
//!
//! The proof is of the buffer's whole bound. Rust's body, `<symbol>_into`,
//! writes the room its caller hands it, which an `<sce:append>` of a call may
//! make smaller than that bound (docs/adr/0210, D4 and D8), so it keeps the
//! capacity failure of the room; `<symbol>`, which hands it the whole
//! destination, is where the proof holds and answers nothing.
//!
//! * `frame_padded`: three header bytes, then a pad while the frame is
//!   shorter than 8, a guard on the length.
//! * `frame_copied`: a byte, a message copied while fewer than 7 are taken,
//!   then a pad to 8, a counter that moves with the length.
//! * `frame_overpadded`: three header bytes and six pads counted by a
//!   counter, a ninth byte reachable, refused.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// The documents whose every append is proven.
const PROVEN: [&str; 2] = ["frame_padded", "frame_copied"];

/// What the refusal of `frame_overpadded` says of its append.
const REFUSED_APPEND: &str =
    "the append of `pad` to `out` is not proven to keep it within its 8 bytes (it can reach 9 bytes)";

/// The fixture `name`, under `sce-build/tests/fixtures/append_capacity`.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/append_capacity")
        .join(format!("{name}.scxml"))
}

/// What `language` generates for the fixture `name`. Go is handed the module
/// path its imports are under, which every other backend ignores.
fn generated(name: &str, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    sce_build::compile_forge_file(&fixture(name), language, &[], &options)
}

/// Every file `language` generates for the fixture `name`, joined, with no
/// whitespace.
fn compact_unit(name: &str, language: Language) -> String {
    let output = generated(name, language).unwrap_or_else(|e| {
        panic!(
            "{name} does not generate on {}: {}",
            language.canonical_name(),
            e.error
        )
    });
    output
        .files
        .iter()
        .flat_map(|(_, text)| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Rust writes a proven frame into the caller's `SceBytes<8>` and answers
/// nothing: `<symbol>` states no `Result`, and reads what its body answers
/// over the whole destination through the runtime's `proven::appended`,
/// which stops only where the proof is broken. The body, `<symbol>_into`,
/// keeps the capacity failure of the room it is handed, each append handing
/// it on, since a caller may hand it less than the 8 bytes the proof is of.
#[test]
fn rust_writes_a_proven_frame_answering_nothing() {
    for name in PROVEN {
        let code = compact_unit(name, Language::Rust);
        for held in [
            format!(
                "out:&mutSceBytes<8,SceStorage>){{\
                 sce_forge_runtime::algorithm::proven::appended({name}_into("
            ),
            "&mutout.destination()))}".to_string(),
            "out:&mut::sce_forge_runtime::portable::Destination<'_,u8,SCE_ROOM,SceStorage>)\
             ->Result<(),CapacityExceeded>{"
                .to_string(),
            "out.push(b0)?;".to_string(),
            "out.push(pad)?;".to_string(),
            "returnOk(());".to_string(),
        ] {
            assert!(code.contains(&held), "{name}: no `{held}` in:\n{code}");
        }
        assert_eq!(
            code.matches("->Result<").count(),
            1,
            "{name}: the body alone states a failure, of its room:\n{code}"
        );
        assert!(
            !code.contains("proven::appended(out."),
            "{name}: an append of the body is read as proven of a room no proof bounds:\n{code}"
        );
    }
}

/// C11 writes a proven frame into the caller's `<symbol>_bytes_t` and
/// returns `void`: the branch past the capacity is one the proof leaves
/// unreached, `SCE_UNREACHED()`, never a `false` the caller would read.
#[test]
fn c11_writes_a_proven_frame_returning_void() {
    for name in PROVEN {
        let code = compact_unit(name, Language::C11);
        for held in [
            format!("staticinlinevoid{name}("),
            "#include\"sce/portability.h\"".to_string(),
            "else{SCE_UNREACHED();}".to_string(),
        ] {
            assert!(code.contains(&held), "{name}: no `{held}` in:\n{code}");
        }
        for absent in [
            format!("staticinlinebool{name}("),
            "returnfalse;".to_string(),
            "returntrue;".to_string(),
        ] {
            assert!(!code.contains(&absent), "{name}: `{absent}` in:\n{code}");
        }
    }
}

/// The backends whose buffer grows keep their own shape: every one writes a
/// proven frame.
#[test]
fn every_backend_writes_a_proven_frame() {
    for name in PROVEN {
        for &language in Language::ALL {
            if let Err(refusal) = generated(name, language) {
                panic!(
                    "{name} is refused on {}: {}",
                    language.canonical_name(),
                    refusal.error
                );
            }
        }
    }
}

/// An append that can pass the bound is refused on every backend, by
/// `algorithm/append-past-capacity`, naming the append, the buffer, its bound
/// and the length it can reach.
#[test]
fn every_backend_refuses_an_append_that_can_pass_its_bound() {
    for &language in Language::ALL {
        let refusal = match generated("frame_overpadded", language) {
            Ok(_) => panic!(
                "frame_overpadded generated on {}",
                language.canonical_name()
            ),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::AlgorithmAppendPastCapacity),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(
            why.contains(REFUSED_APPEND),
            "{}: {why}",
            language.canonical_name()
        );
    }
}

/// The Interpreter lowers the documents a backend writes and refuses the one
/// they refuse, for the same reason.
#[test]
fn the_interpreter_judges_the_appends_as_every_backend_does() {
    for name in PROVEN {
        let path = fixture(name);
        lower_algorithm_document(path.to_str().expect("a utf-8 path"))
            .unwrap_or_else(|e| panic!("the Interpreter refused {name}: {}", e.error));
    }
    let path = fixture("frame_overpadded");
    let refusal = match lower_algorithm_document(path.to_str().expect("a utf-8 path")) {
        Ok(_) => panic!("the Interpreter lowered frame_overpadded"),
        Err(refusal) => refusal,
    };
    let record = refusal.error.to_diagnostics().remove(0);
    let why = refusal.error.to_string();
    assert!(
        matches!(record.code, DiagnosticCode::AlgorithmAppendPastCapacity),
        "{:?}: {why}",
        record.code
    );
    assert!(why.contains(REFUSED_APPEND), "{why}");
}
