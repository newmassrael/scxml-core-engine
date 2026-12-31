// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The Verus half of the judge of a seams manifest (docs/adr/0170, D4, and
//! the amendment in order step 7): an implementation of a pure seam, one of
//! no abstract state, no init and no world, verified by the pinned Verus
//! against the specification the generator writes of the seam's contracts
//! (`forge::generator::VerusTarget`), beside its Kani harness, whose
//! obligation 2 alone applies to it.
//!
//! - The blocks of the operations are read from the body's file as written
//!   ([`operations`]) and written into the specification, so what Verus
//!   proves is the text the crate compiles. A block that names `self`, `Self`
//!   or the world's parameter is refused: an operation of a pure seam is a
//!   function of its arguments, and the specification gives it nothing else.
//! - SPECIFIED: Verus verifies the specification with no error and no
//!   warning, at least one function of each operation, and nothing of it is
//!   taken on trust (the rule of `formal proofs`, [`super::proofs`]).
//! - Each mutant the completeness condition admits is refused by Verus as by
//!   Kani: each proof is shown able to fail.
//!
//! A specification that verified is kept in the discharge cache under
//! [`Discharger::Verus`], keyed by the specification, which holds the blocks,
//! and the seam's documents; a refusal is never kept.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{FnArg, ImplItem, Item};

use super::discharge::{self, Conclusion, Discharger, Key, KeyInputs, Record};
use super::proofs;
use super::seam_rule::{self, Body};
use super::seams::Implementation;
use super::toolchain::{self, VerusPin};
use super::tools::Tools;
use super::{FormalError, WorkDir};
use crate::forge::generator::{SeamRustNames, VerusOperation};

/// The version of this reader of a body's file and of Verus's output, a part
/// of the key a discharge is kept under: what it reads changes with it.
pub const READER: &str = "1";

/// The file the specification is staged as, the crate root Verus reads.
pub const SPECIFICATION_FILE: &str = "sce_seam_specification.rs";

/// The words a block of a pure seam may not name: the body's own state and
/// type. The world's parameter is named by each operation's signature.
const NOT_ARGUMENTS: &[&str] = &["self", "Self"];

/// The pinned Verus, admitted among the tools it is one of, and its pin.
#[derive(Debug, Clone)]
pub struct Verus {
    pub tool: PathBuf,
    pub tools: Tools,
    pub pin: VerusPin,
}

impl Verus {
    /// The pinned Verus and the Rust release it runs on, found among `tools`, or
    /// `formal/tool-unavailable`.
    pub fn admitted(tools: &Tools) -> Result<Self, FormalError> {
        let pin = toolchain::pinned().verus;
        let tool = toolchain::admitted_verus(tools, &pin)?;
        Ok(Self {
            tool,
            tools: tools.clone(),
            pin,
        })
    }
}

/// Each operation of the body `body` of a pure seam whose Rust unit `names`
/// spells, read from its file as written, `source`, by the name of its
/// method: the patterns it binds its parameters by after its receiver and its
/// world, and its block. Every refusal is one line, `<file>: <type>: the
/// specification: <what>`.
pub fn operations(
    source: &str,
    body: &Body<'_>,
    names: &SeamRustNames,
) -> Result<BTreeMap<String, VerusOperation>, Vec<String>> {
    let refusal = |what: String| {
        format!(
            "{}: {}: the specification: {what}",
            body.file, body.type_spelling
        )
    };
    let file = syn::parse_file(source).map_err(|e| {
        vec![refusal(format!(
            "the body's file is no text the specification reads: {e}"
        ))]
    })?;
    let ident = body.ident();
    let Some(implementation) = file.items.iter().find_map(|item| match item {
        Item::Impl(i)
            if i.trait_
                .as_ref()
                .and_then(|(_, path, _)| path.segments.last())
                .is_some_and(|s| s.ident == names.operations_trait.as_str())
                && seam_rule::type_ident(&i.self_ty).as_deref() == Some(ident) =>
        {
            Some(i)
        }
        _ => None,
    }) else {
        return Err(vec![refusal(format!(
            "the body's file holds no `impl {}<W> for {ident}`",
            names.operations_trait
        ))]);
    };
    let mut found = BTreeMap::new();
    let mut refusals = Vec::new();
    for item in &implementation.items {
        let ImplItem::Fn(method) = item else {
            continue;
        };
        let operation = method.sig.ident.to_string();
        let block = method.block.to_token_stream();
        let world = seam_rule::world_parameter(&method.sig);
        let named: Vec<String> = NOT_ARGUMENTS
            .iter()
            .map(|word| word.to_string())
            .chain(world)
            .filter(|name| seam_rule::names_ident(block.clone(), name))
            .map(|name| format!("`{name}`"))
            .collect();
        if !named.is_empty() {
            refusals.push(refusal(format!(
                "the operation `{operation}` names {}, and an operation of a pure seam is a \
                 function of its arguments alone",
                named.join(" and ")
            )));
            continue;
        }
        let patterns: Vec<String> = method
            .sig
            .inputs
            .iter()
            .filter_map(|input| match input {
                FnArg::Typed(typed) => Some(typed.pat.to_token_stream().to_string()),
                FnArg::Receiver(_) => None,
            })
            .skip(1)
            .collect();
        found.insert(
            operation,
            VerusOperation {
                patterns,
                block: block.to_string(),
            },
        );
    }
    if refusals.is_empty() {
        Ok(found)
    } else {
        Err(refusals)
    }
}

/// What is wrong with a run of the specification of `operations` operations,
/// which must verify, or None: Verus printed its results, found no error,
/// warned of nothing, verified at least one function of each operation, and
/// ended with 0.
pub fn specified(output: &str, status: i32, operations: usize) -> Option<String> {
    let Some((verified, errors)) = proofs::results(output) else {
        return Some("Verus judged nothing: the specification does not compile".to_string());
    };
    if errors != 0 || status != 0 {
        return Some(format!("{errors} error(s)"));
    }
    if verified < operations as u64 {
        return Some(format!(
            "{verified} verified, fewer than its {operations} operation(s)"
        ));
    }
    if proofs::warned(output) {
        return Some("a warning".to_string());
    }
    None
}

/// The lines of `specification` that would make Verus take something on
/// trust: none of a specification the generator writes, unless a block of
/// the body holds one.
pub fn taken_on_trust(specification: &str) -> Vec<String> {
    proofs::taken_on_trust(SPECIFICATION_FILE, specification)
}

/// Run the Verus of `verus` on `specification`, staged as the crate root of a
/// directory of its own; answer its exit status and everything it printed.
pub fn verify(verus: &Verus, specification: &str) -> Result<(i32, String), FormalError> {
    let dir = WorkDir::new("verus-seam")?;
    let root = dir.path().join(SPECIFICATION_FILE);
    std::fs::write(&root, specification).map_err(|e| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot write {}: {e}", root.display()),
    })?;
    proofs::run_verus(&verus.tool, &root, &verus.tools.surroundings(dir.path())?)
}

/// The key of a discharge of `implementation` by Verus: the pinned Verus and
/// the Rust release it runs on, this reader, the implementation as declared,
/// a Rust body of the crate at `krate` implemented by `ty`, the limits it is
/// built with where it names any, the seam's documents, and the
/// specification, which holds every block it verifies.
pub fn key_of(
    pin: &VerusPin,
    implementation: &Implementation,
    krate: &str,
    ty: &str,
    reading: &crate::SeamReading,
    specification: &str,
) -> Key {
    let mut inputs = KeyInputs::of(Discharger::Verus)
        .field("tool.version", pin.version.as_bytes())
        .field("tool.sha256", pin.sha256.as_bytes())
        .field("tool.toolchain", pin.toolchain.as_bytes())
        .field("reader", READER.as_bytes())
        .field("lane", implementation.lane.name().as_bytes())
        .field("crate", krate.as_bytes())
        .field("type", ty.as_bytes())
        .field("file", implementation.file.as_bytes())
        .field("interface", implementation.interface.as_bytes())
        .field("specification", specification.as_bytes());
    if !implementation.limits.is_empty() {
        inputs = inputs.field("limits", implementation.limits.canonical().as_bytes());
    }
    for (name, text) in &reading.documents {
        inputs = inputs.field(&format!("document {name}"), text.as_bytes());
    }
    inputs.key()
}

/// The record of a discharge, written by the judge of the generator whose
/// sources have the digest `generator`: the operations the specification
/// verified, and the functions Verus counted.
pub fn record_of(
    generator: &str,
    key: &Key,
    pin: &VerusPin,
    label: &str,
    operations: &[String],
    output: &str,
) -> Record {
    let verified = proofs::results(output).map_or(0, |(verified, _)| verified);
    Conclusion {
        key,
        discharger: Discharger::Verus,
        subject: label,
        tool: discharge::Tool {
            name: "verus".to_string(),
            version: pin.version.clone(),
            sha256: pin.sha256.clone(),
        },
        counts: BTreeMap::from([
            ("operations".to_string(), operations.len() as u64),
            ("verified".to_string(), verified),
        ]),
        output: output.as_bytes(),
        result: serde_json::json!({ "operations": operations }),
    }
    .written_by(generator)
}

/// Where the `run`th specification of `implementation`, a Rust body
/// implemented by `ty`, and Verus's output of it are kept under `logs` (0 for
/// the body as it stands, `n` for its `n`th mutant): `<file>.<type>[-n].rs`
/// and `.log`.
pub fn kept_paths(
    logs: &Path,
    implementation: &Implementation,
    ty: &str,
    run: usize,
) -> (PathBuf, PathBuf) {
    let name: String = ty
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let stem = match run {
        0 => format!("{}.{name}", implementation.file),
        n => format!("{}.{name}-{n}", implementation.file),
    };
    (
        logs.join(format!("{stem}.rs")),
        logs.join(format!("{stem}.log")),
    )
}

#[cfg(test)]
mod tests {
    use super::super::seams::Lane;
    use super::*;

    fn names() -> SeamRustNames {
        SeamRustNames {
            operations_trait: "Measure".into(),
            world_trait: "MeasureWorld".into(),
            abstraction_trait: "MeasureAbstraction".into(),
            operations: vec!["span".into(), "total".into()],
            world_calls: Vec::new(),
            handles: Vec::new(),
            byte_strings: Vec::new(),
            texts: Vec::new(),
            enumerations: Vec::new(),
            below: Vec::new(),
        }
    }

    fn body() -> Body<'static> {
        Body {
            file: "measure_bodies.rs",
            module: &[],
            type_spelling: "Ruler",
        }
    }

    const RULER: &str = "pub struct Ruler;\n\
        impl<W: MeasureWorld> Measure<W> for Ruler {\n\
            fn span(&mut self, _world: &mut W, low: u16, high: u16) -> u16 { high - low }\n\
            fn total(&mut self, _world: &mut W, a: u8, _b: u8) -> u16 { a as u16 }\n\
        }\n\
        #[cfg(kani)]\nimpl MeasureAbstraction for Ruler {}\n";

    /// Turns red if a block is read from another impl than the seam's, or
    /// loses the patterns its parameters are bound by after the world.
    #[test]
    fn each_operation_is_read_with_its_patterns_and_its_block() {
        let read = operations(RULER, &body(), &names()).expect("read");
        assert_eq!(
            read.keys().collect::<Vec<_>>(),
            ["span", "total"],
            "one entry per method"
        );
        assert_eq!(read["span"].patterns, ["low", "high"]);
        assert_eq!(read["total"].patterns, ["a", "_b"]);
        assert_eq!(read["span"].block, "{ high - low }");
    }

    /// Turns red if a block that reads the body's state, its type or its
    /// world is admitted as a function of its arguments.
    #[test]
    fn a_block_that_reads_more_than_its_arguments_is_refused() {
        for (block, named) in [
            ("{ self.low }", "`self`"),
            ("{ Self::LOW }", "`Self`"),
            ("{ let _ = &_world; high - low }", "`_world`"),
        ] {
            let source = RULER.replace("{ high - low }", block);
            let refused = operations(&source, &body(), &names()).expect_err(block);
            assert_eq!(refused.len(), 1, "{refused:?}");
            assert!(
                refused[0].starts_with("measure_bodies.rs: Ruler: the specification: ")
                    && refused[0].contains(&format!("`span` names {named}")),
                "{refused:?}"
            );
        }
    }

    /// Turns red if a file with no impl of the seam's trait for the type is
    /// read as one with no operation.
    #[test]
    fn a_file_without_the_impl_is_refused() {
        let refused = operations("pub struct Ruler;\n", &body(), &names()).expect_err("no impl");
        assert!(
            refused[0].contains("holds no `impl Measure<W> for Ruler`"),
            "{refused:?}"
        );
    }

    /// Turns red if a run with an error, a warning, fewer functions than
    /// operations, no line of results or an exit other than 0 is read as
    /// verified.
    #[test]
    fn a_specification_is_judged_by_its_results() {
        let clean = "verification results:: 4 verified, 0 errors";
        assert_eq!(specified(clean, 0, 2), None);
        assert_eq!(specified(clean, 0, 4), None);
        assert!(
            specified(clean, 0, 5).is_some(),
            "fewer than its operations"
        );
        assert!(specified("verification results:: 4 verified, 1 errors", 1, 2).is_some());
        assert!(specified(clean, 1, 2).is_some(), "an exit other than 0");
        assert!(specified(&format!("warning: unused\n{clean}"), 0, 2).is_some());
        assert!(specified("error[E0425]: cannot find value", 1, 2).is_some());
    }

    /// Turns red if the key leaves out the specification, which holds the
    /// blocks Verus proves, or the pin of Verus, or if one input gives two
    /// keys.
    #[test]
    fn the_key_covers_the_specification_and_the_pin() {
        let pin = VerusPin {
            version: "0.2026.11.02.8bf68ee".to_string(),
            toolchain: "1.99.1".to_string(),
            url: "https://example.invalid/verus.zip".to_string(),
            sha256: "0".repeat(64),
        };
        let implementation = Implementation {
            seam: "documents/measure.scxml".to_string(),
            lane: Lane::Rust {
                krate: "bodies".to_string(),
                ty: "Ruler".to_string(),
            },
            file: "bodies/src/measure_bodies.rs".to_string(),
            interface: "crate::generated::measure".to_string(),
            mutants: Vec::new(),
            limits: crate::limits::Limits::none(),
            weight: 1,
        };
        let reading = crate::SeamReading {
            names: names(),
            pure: true,
            documents: vec![(
                "documents/measure.scxml".to_string(),
                "<scxml/>".to_string(),
            )],
        };
        let key = |pin: &VerusPin, specification: &str| {
            key_of(
                pin,
                &implementation,
                "bodies",
                "Ruler",
                &reading,
                specification,
            )
        };
        assert_eq!(key(&pin, "a"), key(&pin, "a"));
        assert_ne!(key(&pin, "a"), key(&pin, "b"), "the specification is input");
        let moved = VerusPin {
            version: "0.2026.12.01.0000000".to_string(),
            ..pin.clone()
        };
        assert_ne!(key(&pin, "a"), key(&moved, "a"), "the pin is input");
    }
}
