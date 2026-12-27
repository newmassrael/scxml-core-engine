// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the codecs a codec imports say of it, read down the chain of its imports:
//! whether a value of it borrows, whether its decode may read to the end or its
//! source be refused, what inputs it takes, the arms of its variant and its size.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

/// Whether a codec's generated Rust struct holds any borrowed (`&'a`)
/// reference and therefore needs a `<'a>` lifetime parameter.
///
/// A codec is borrowed iff it has a scalar `Bytes` / `String` field
/// (decoded as a zero-copy `&'a [u8]` / `&'a str` view per the
/// `SceCursor::peek_slice -> &'a [u8]` borrow contract) OR it embeds /
/// repeats / tlv-chains / variant-dispatches a body codec that is
/// itself transitively borrowed (the body's lifetime infects the
/// parent through `Vec<Body<'a>>` / `Body<'a>` field types).
///
/// Resolves each referenced import alias to its parsed codec model and
/// recurses, under the `visited`-set cycle guard of
/// [`with_resolved_import_codec`]. A cycle leaf contributes
/// `false` (its own scalar fields are still inspected directly by the
/// frame that opened the cycle). Borrowed-ness is exact, never an
/// over-approximation: an unused lifetime parameter is a hard compile
/// error (E0392), so the inference must not claim `<'a>` for a codec
/// that holds no borrow.
///
/// A CBOR codec has no positional field for the scalar rule to read: it holds its
/// strings and byte strings as entries. What this answers for one is whether it
/// has an owned mirror, `{Codec}Owned`, which is what a container that stores the
/// element names in place of the view
/// ([`crate::forge::cbor_codec::rust_owned_mirror`]: a map that borrows a string or a
/// byte string, each of which carries its bound in its type, docs/adr/0101
/// section 1.3, so the mirror holds it in its profile's container for the
/// entry's tag).
pub fn codec_is_borrowed_recursive(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    // SSOT predicate (`CodecModel::is_borrowed_with`) over the file-graph
    // resolver: each embed/repeat/tlv/variant body alias is resolved by
    // re-parsing the import and recursing. The scalar-field rule and the
    // body traversal live on the model so codegen-time
    // (`generator.rs::codec_self_borrowed`) and this enrichment-time walk
    // can never diverge.
    cm.is_borrowed_with(|alias| {
        with_resolved_import_codec(alias, imports, base_dir, visited, |inner| {
            Some(codec_is_borrowed_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    }) || crate::forge::cbor_codec::rust_owned_mirror(cm)
}

/// Whether the encode of a codec can refuse a value (docs/adr/0065 §2): a
/// refusal of its own ([`crate::forge::codec_totality`]) or of a codec it holds. A
/// parent's `encode_to_vec` has an error to return exactly when this holds.
pub fn codec_source_can_refuse_recursive(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    !crate::forge::codec_totality::analyse(
        cm,
        &mut UnresolvedImports {
            imports,
            base_dir,
            visited,
        },
    )
    .is_total()
}

/// Whether some value of a codec reads to the end of its frame
/// ([`crate::forge::codec_end::may_read_to_end`], docs/adr/0102, amendment of
/// 2026-12-22), its imports read from its document as
/// [`codec_source_can_refuse_recursive`] reads them.
pub fn codec_may_read_to_end_recursive(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> bool {
    crate::forge::codec_end::may_read_to_end(
        cm,
        &mut UnresolvedImports {
            imports,
            base_dir,
            visited,
        },
    )
}

/// The flag-inputs of `cm` its value says (ADR 0065 §6 R4a), its imports read
/// from its document as [`codec_source_can_refuse_recursive`] reads them.
fn codec_says_inputs_recursive(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> Vec<String> {
    crate::forge::codec_roles::classify_with(
        cm,
        &mut UnresolvedImports {
            imports,
            base_dir,
            visited,
        },
    )
    .inputs
    .into_keys()
    .collect()
}

/// [`codec_says_inputs_recursive`], split: the inputs `cm`'s value always says,
/// and those it says in some of its values only (docs/adr/0065 §6 R4e).
pub fn codec_says_inputs_by_extent(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> (Vec<String>, Vec<String>) {
    let (partly, always): (Vec<_>, Vec<_>) = crate::forge::codec_roles::classify_with(
        cm,
        &mut UnresolvedImports {
            imports,
            base_dir,
            visited,
        },
    )
    .inputs
    .into_iter()
    .partition(|(_, source)| source.is_partial());
    (
        always.into_iter().map(|(input, _)| input).collect(),
        partly.into_iter().map(|(input, _)| input).collect(),
    )
}

/// The roles of the elements of `cm` (docs/adr/0065 §2), each codec it holds
/// read from its document as [`codec_says_inputs_recursive`] reads it: the roles
/// its encode is printed by, so a flag bound to an input a body says, or the
/// flag a body's arm is chosen by, is derived here as it is there. What a
/// record view holds of a codec (docs/adr/0102, amendment of 2026-12-22).
pub fn codec_roles_of_document(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
) -> crate::forge::codec_roles::CodecRoles {
    crate::forge::codec_roles::classify_with(
        cm,
        &mut UnresolvedImports {
            imports,
            base_dir,
            visited: &mut HashSet::new(),
        },
    )
}

/// `cm`'s variant arms whose body codec presents nothing, no field and no
/// variant of its own, each with the name of that codec's document: what a
/// parent's gate on a chain of `cm` needs to tell an entry that holds nothing
/// but its identifier (`codec_roles::named_entry_is_bare`, docs/adr/0065 §6
/// R6), and what a printer makes that entry of.
pub fn codec_empty_arms(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> Vec<crate::forge::import_context::EmptyArm> {
    let Some(variant) = &cm.variant else {
        return Vec::new();
    };
    variant
        .arms
        .iter()
        .filter_map(|arm| {
            with_resolved_import_codec(&arm.body_alias, imports, base_dir, visited, |body| {
                (body.model.fields.is_empty() && body.model.variant.is_none()).then(|| {
                    crate::forge::import_context::EmptyArm {
                        value: arm.value,
                        document_name: body.model.name.clone(),
                    }
                })
            })
        })
        .collect()
}

/// Each arm of the variant of `cm`, the default arm among them, with the name of
/// the document of its body (docs/adr/0100 §1.2): the codec an arm of a codec
/// that imports `cm` holds where its tag names that arm, and whether that body
/// presents nothing, which the encoding of a chain's known identity is judged
/// by (docs/adr/0199, amendment of 2026-12-10). An arm whose body cannot be
/// read is left out.
pub fn codec_arm_documents(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> Vec<crate::forge::import_context::ArmDocument> {
    let Some(variant) = &cm.variant else {
        return Vec::new();
    };
    variant
        .arms
        .iter()
        .map(|arm| (Some(arm.value), &arm.body_alias))
        .chain(
            variant
                .default_arm
                .iter()
                .map(|arm| (None, &arm.body_alias)),
        )
        .filter_map(|(value, alias)| {
            // docs/adr/0180, amendment of 2026-12-18: the inputs of the arm's
            // body `cm` hands on from its own.
            let binds: Vec<(String, String)> = imports
                .iter()
                .find(|i| &i.alias == alias)
                .map(|i| {
                    i.flag_binds
                        .iter()
                        .filter_map(|bind| match &bind.source {
                            crate::forge::model::FlagBindSource::Input { name } => {
                                Some((bind.input.clone(), name.clone()))
                            }
                            crate::forge::model::FlagBindSource::Carrier { .. } => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            with_resolved_import_codec(alias, imports, base_dir, visited, |body| {
                let said = if binds.is_empty() {
                    Vec::new()
                } else {
                    codec_says_inputs_recursive(
                        body.model,
                        body.imports,
                        body.base_dir,
                        body.visited,
                    )
                };
                Some(crate::forge::import_context::ArmDocument {
                    value,
                    document_name: body.model.name.clone(),
                    presents_nothing: body.model.fields.is_empty() && body.model.variant.is_none(),
                    forwarded: binds
                        .iter()
                        .map(
                            |(input, from)| crate::forge::import_context::ForwardedInput {
                                said: said.contains(input),
                                input: input.clone(),
                                from: from.clone(),
                            },
                        )
                        .collect(),
                })
            })
        })
        .collect()
}

/// The imports of a codec read from its document: each codec import resolved
/// and judged in turn, each enum, event-schema and union import read as the one
/// type grammar reads it.
pub struct UnresolvedImports<'a> {
    pub imports: &'a [crate::forge::model::ForgeImport],
    pub base_dir: &'a Path,
    pub visited: &'a mut HashSet<PathBuf>,
}

impl crate::forge::codec_roles::InputImports for UnresolvedImports<'_> {
    fn declared(&mut self, alias: &str) -> Option<crate::forge::codec_roles::ImportDeclares> {
        self.imports.iter().find(|i| i.alias == alias).map(|i| {
            crate::forge::codec_roles::ImportDeclares::of(&i.flag_binds, i.embed_dispatch.as_ref())
        })
    }

    fn says_input(&mut self, alias: &str, input: &str) -> bool {
        with_resolved_import_codec(alias, self.imports, self.base_dir, self.visited, |inner| {
            Some(
                codec_says_inputs_recursive(
                    inner.model,
                    inner.imports,
                    inner.base_dir,
                    inner.visited,
                )
                .iter()
                .any(|said| said == input),
            )
        })
        .unwrap_or(false)
    }

    fn says_input_partly(&mut self, alias: &str, input: &str) -> bool {
        with_resolved_import_codec(alias, self.imports, self.base_dir, self.visited, |inner| {
            let (_, partly) = codec_says_inputs_by_extent(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            );
            Some(partly.iter().any(|said| said == input))
        })
        .unwrap_or(false)
    }

    fn entry_shape(&mut self, alias: &str) -> Option<crate::forge::codec_roles::EntryShape> {
        with_resolved_import_codec(alias, self.imports, self.base_dir, self.visited, |inner| {
            Some(crate::forge::codec_roles::EntryShape {
                fields: inner.model.fields.clone(),
                variant: inner.model.variant.clone(),
                empty_arm_tags: codec_empty_arms(
                    inner.model,
                    inner.imports,
                    inner.base_dir,
                    inner.visited,
                )
                .into_iter()
                .map(|arm| arm.value)
                .collect(),
                arms: codec_arm_documents(
                    inner.model,
                    inner.imports,
                    inner.base_dir,
                    inner.visited,
                ),
            })
        })
    }
}

impl crate::forge::codec_end::EndImports for UnresolvedImports<'_> {
    fn codec_may_read_to_end(&mut self, alias: &str) -> bool {
        with_resolved_import_codec(alias, self.imports, self.base_dir, self.visited, |inner| {
            Some(codec_may_read_to_end_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    }
}

impl crate::forge::codec_totality::Imports for UnresolvedImports<'_> {
    fn codec_may_fail(&mut self, alias: &str) -> bool {
        with_resolved_import_codec(alias, self.imports, self.base_dir, self.visited, |inner| {
            Some(codec_source_can_refuse_recursive(
                inner.model,
                inner.imports,
                inner.base_dir,
                inner.visited,
            ))
        })
        .unwrap_or(false)
    }

    fn codec_largest_encoded_bytes(
        &mut self,
        alias: &str,
    ) -> Option<Result<u64, crate::forge::codec_size::Unbounded>> {
        with_resolved_import_codec(alias, self.imports, self.base_dir, self.visited, |inner| {
            Some(crate::forge::codec_size::largest_encoded_bytes(
                &sized_codec(inner.model, inner.imports, inner.base_dir, inner.visited),
            ))
        })
    }

    fn type_scope(&mut self) -> crate::forge::value_type::TypeScope {
        crate::forge::import_source::type_scope(self.imports, self.base_dir)
    }
}

/// One import alias resolved to its parsed codec model, handed to a
/// transitive-property walker.
pub struct ResolvedImportCodec<'a> {
    /// The imported file's parsed codec model.
    pub model: &'a crate::forge::model::CodecModel,
    /// That file's own imports, for the next level of recursion.
    pub imports: &'a [crate::forge::model::ForgeImport],
    /// Directory the inner imports resolve against.
    pub base_dir: &'a Path,
    /// Canonical path of the file being visited — a walker that needs to
    /// start a *second*, independent traversal (e.g. the borrowed gate in
    /// `codec_as_borrowed_fallible_recursive`) seeds its fresh `visited` set
    /// with this so the new walk keeps the same cycle guard.
    pub visit_key: &'a Path,
    /// The in-progress cycle guard for the current traversal.
    pub visited: &'a mut HashSet<PathBuf>,
}

/// Resolve one import alias to its codec model and hand it to `walk`.
///
/// SSOT for the file-graph half of every transitive codec property
/// (worst-case size, borrowed-ness, `as_borrowed` fallibility, owned storage
/// genericity): the alias lookup, the re-parse, the kind check and the
/// `visited` cycle guard live here once, so a new property only supplies its
/// recursion step. `None` (missing file / parse error / kind mismatch /
/// cycle) is the conservative skip every caller collapses to the property's
/// identity value. ⚠ The worst-case size walk kept its own copy of all four
/// steps until 2026-09-21.
pub fn with_resolved_import_codec<T>(
    alias: &str,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
    walk: impl FnOnce(ResolvedImportCodec<'_>) -> Option<T>,
) -> Option<T> {
    let imp = imports.iter().find(|i| i.alias == alias)?;
    let imp_path = crate::forge::stdlib::resolve(base_dir, &imp.src);
    // The joined path, not the canonical one, keys the cycle guard: it is
    // how every import reader resolves a path, and it does not need the
    // file to exist.
    let visit_key = imp_path.clone();
    if !visited.insert(visit_key.clone()) {
        return None;
    }
    let result = (|| -> Option<T> {
        let parsed = crate::forge::import_source::parse_quietly(base_dir, imp)?;
        let inner_cm = match parsed.document {
            crate::forge::model::ForgeDocument::Codec(c) => c,
            _ => return None,
        };
        let inner_base = imp_path.parent()?.to_path_buf();
        walk(ResolvedImportCodec {
            model: &inner_cm,
            imports: &parsed.imports,
            base_dir: &inner_base,
            visit_key: &visit_key,
            visited,
        })
    })();
    visited.remove(&visit_key);
    result
}

/// A codec with each of its imports resolved for the size bound of
/// [`crate::forge::codec_size`] (ADR 0062, section 4): a codec import to the codec it
/// names, itself resolved, and an enum import to the length of the longest text
/// of its variants. The alias lookup, the re-parse, the kind check and the cycle
/// guard are [`with_resolved_import_codec`]'s; an import that cannot be read, is
/// another kind or closes a cycle is left out, and the bound refuses a codec that
/// needs it.
///
/// Each codec is as its document states it, sized by no deployment: what the
/// largest frame of the language reads ([`crate::forge::codec_size::Measure::LANGUAGE`]).
pub fn sized_codec(
    cm: &crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
) -> crate::forge::codec_size::SizedCodec {
    sized_codec_held(cm.clone(), imports, base_dir, visited, None)
}

/// [`sized_codec`] of `model`, each codec it holds having taken from
/// `capacities` what the deployment says its storing forms hold
/// (docs/adr/0077 §7): what the largest frame a node writes and accepts reads
/// ([`crate::forge::codec_size::Measure::WRITTEN`], `RECEIVED`). `model` is handed
/// over as its caller holds it, its own capacities taken or not; `None` leaves
/// every codec at its bounds, as a tree that serves every deployment is sized
/// ([`crate::language::Language::tree_holds_capacities`]).
pub fn sized_codec_held(
    model: crate::forge::model::CodecModel,
    imports: &[crate::forge::model::ForgeImport],
    base_dir: &Path,
    visited: &mut HashSet<PathBuf>,
    capacities: Option<&crate::forge::model::CodecCapacities>,
) -> crate::forge::codec_size::SizedCodec {
    use crate::forge::codec_size::{SizedCodec, SizedImport};

    let mut resolved = std::collections::BTreeMap::new();
    for import in imports {
        let entry = match import.kind {
            crate::forge::model::ForgeKind::Codec => {
                with_resolved_import_codec(&import.alias, imports, base_dir, visited, |inner| {
                    // A capacity the codec cannot take is refused where the
                    // codec itself is generated; here the codec is then sized
                    // at its bounds, which no capacity is past.
                    let held = match capacities {
                        Some(capacities) => {
                            let mut taken = inner.model.clone();
                            match taken.take_capacities(capacities) {
                                Ok(()) => taken,
                                Err(_) => inner.model.clone(),
                            }
                        }
                        None => inner.model.clone(),
                    };
                    Some(SizedImport::Codec(Box::new(sized_codec_held(
                        held,
                        inner.imports,
                        inner.base_dir,
                        inner.visited,
                        capacities,
                    ))))
                })
            }
            crate::forge::model::ForgeKind::Enum => {
                crate::forge::import_source::parse_quietly(base_dir, import)
                    .and_then(|parsed| match parsed.document {
                        crate::forge::model::ForgeDocument::Enum(model) => Some(model),
                        _ => None,
                    })
                    .map(|model| SizedImport::Enum {
                        longest_text: model
                            .variants
                            .iter()
                            .map(|variant| variant.wire_text().len() as u64)
                            .max()
                            .unwrap_or(0),
                    })
            }
            _ => None,
        };
        if let Some(entry) = entry {
            resolved.insert(import.alias.clone(), entry);
        }
    }
    SizedCodec {
        model,
        imports: resolved,
        declared: imports.to_vec(),
        // The records a CBOR list holds, each in the scope of its own document.
        scope: crate::forge::import_source::type_scope(imports, base_dir),
    }
}
