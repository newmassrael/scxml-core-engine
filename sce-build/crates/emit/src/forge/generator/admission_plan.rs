// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The admission of each chain of a codec that states which entries it admits,
//! and the admission sets its document names, as a backend that judges a chain
//! in the walk of its read prints them (docs/adr/0229): one reading of the
//! document, the identities whole as [`super::resolve_chain_admission`] reads
//! them, from which each such backend spells its constants. The Rust backend
//! prints the same facts through its scan tables (docs/adr/0199, 0225).

use super::{
    c_feature_macro, codec_field_local_name, resolve_chain_admission, AdmissionSpans, ImportContext,
};
use crate::forge::model::{BitSize, CodecField, CodecModel};
use crate::generator::Language;

/// The admission of one chain of a codec ([`chain_plans`]).
pub(crate) struct ChainPlan<'m, 'i> {
    /// The chain.
    pub(crate) field: &'m CodecField,
    /// The import of the codec the chain's entries are.
    pub(crate) entry: &'i ImportContext,
    /// Where the admission reads an entry, and the identities it knows, whole
    /// and ascending.
    pub(crate) spans: AdmissionSpans,
    /// Each known identity whose body a codec of the document reads
    /// (docs/adr/0199, D4), in the order of [`crate::forge::chain_admission::AdmissionSpans::known`].
    pub(crate) bodies: Vec<KnownBody<'i>>,
    /// Each known identity whose entry the value keeps by name
    /// (`<sce:known keep>`, docs/adr/0180, D6), in the order the document
    /// states them.
    pub(crate) keeps: Vec<KeptIdentity>,
}

/// A known identity whose body a codec reads ([`ChainPlan::bodies`],
/// [`SetBodyPlan`]).
pub(crate) struct KnownBody<'i> {
    /// The identity, whole.
    pub(crate) id: u64,
    /// The import of the codec the body is read by.
    pub(crate) codec: &'i ImportContext,
}

/// A known identity whose entry the value keeps by name ([`ChainPlan::keeps`]).
pub(crate) struct KeptIdentity {
    /// The name the entry is kept by.
    pub(crate) keep: String,
    /// The identity, whole.
    pub(crate) id: u64,
    /// The build feature the identity is known under, `None` where every build
    /// knows it.
    pub(crate) feature: Option<String>,
}

impl ChainPlan<'_, '_> {
    /// The bit of an entry's identifier carrier that marks it mandatory.
    pub(crate) fn mandatory_mask(&self) -> u64 {
        1u64.checked_shl(self.spans.mandatory).unwrap_or(0)
    }

    /// The bits of the carrier the chain reserves a value of, and that value
    /// where it lies (docs/adr/0199, D2); both zero where it reserves none.
    pub(crate) fn reserved_mask_bits(&self) -> (u64, u64) {
        self.spans.reserved.map_or((0, 0), |reserved| {
            (
                crate::forge::codec_constraints::flag_bits(reserved.bit, reserved.width),
                reserved.value.checked_shl(reserved.bit).unwrap_or(0),
            )
        })
    }

    /// Whether the chain's own rule refuses an entry of the value it reserves,
    /// under a set that leaves it to the chain (docs/adr/0199, D2).
    pub(crate) fn refuses_reserved(&self) -> bool {
        self.spans.reserved.is_some_and(|reserved| reserved.refuse)
    }

    /// The byte of an entry its body starts at: the bytes of the identifier
    /// carrier (docs/adr/0199, D4), zero where no body is read.
    pub(crate) fn body_at(&self) -> u32 {
        self.spans.body_at.unwrap_or(0)
    }
}

/// An admission set the document names (docs/adr/0199, D1; [`set_plans`]).
pub(crate) struct SetPlan<'m, 'i> {
    /// The set's name.
    pub(crate) name: &'m str,
    pub(crate) refuse_unknown_mandatory: bool,
    /// Whether it refuses an entry of the value a chain reserves, or reads it:
    /// a set a document names never leaves it to the chain's own rule.
    pub(crate) refuse_reserved: bool,
    pub(crate) refuse_unread_body: bool,
    /// Each body it reads by a codec of its own (amendment of 2026-12-10).
    pub(crate) bodies: Vec<SetBodyPlan<'m, 'i>>,
}

/// A body an admission set reads by a codec of its own ([`SetPlan::bodies`]).
pub(crate) struct SetBodyPlan<'m, 'i> {
    /// The chain of the document that knows the identity.
    pub(crate) chain: &'m str,
    /// The identity, whole, and the codec that reads its body.
    pub(crate) body: KnownBody<'i>,
}

/// The import of the codec `alias` names.
fn codec_import<'i>(imports: &'i [ImportContext], alias: &str) -> Option<&'i ImportContext> {
    imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "codec")
}

/// The admission of the chain `f` of a codec whose imports are `imports`, or
/// `None` where it states none or the validator refuses it.
pub(crate) fn chain_plan<'m, 'i>(
    f: &'m CodecField,
    imports: &'i [ImportContext],
) -> Option<ChainPlan<'m, 'i>> {
    let BitSize::TlvChain {
        admission: Some(admission),
        entry_id: Some(identifier),
        ..
    } = &f.bit_size
    else {
        return None;
    };
    let entry = codec_import(imports, f.tlv_chain_body_alias.as_deref()?)?;
    let spans = resolve_chain_admission(identifier, admission, &entry.codec_fields).ok()?;
    let bodies = spans
        .known
        .iter()
        .filter_map(|known| {
            let codec = codec_import(imports, known.body.as_deref()?)?;
            Some(KnownBody {
                id: known.id,
                codec,
            })
        })
        .collect();
    let keeps = admission
        .known
        .iter()
        .filter_map(|known| {
            Some(KeptIdentity {
                keep: known.keep.clone()?,
                id: spans.whole(known.id, known.mandatory),
                feature: known.feature.clone(),
            })
        })
        .collect();
    Some(ChainPlan {
        field: f,
        entry,
        spans,
        bodies,
        keeps,
    })
}

/// What the walk of a chain that states which entries it admits judges each
/// entry by on a backend whose read carries its admission in its cursor
/// (docs/adr/0229, D2 and D3): the function that answers the chain's rules and
/// the element of an entry that holds its identifier carrier, each spelled for
/// the backend ([`chain_admit`]). The walk declares what it notes across
/// entries before its loop ([`Self::decls`]), marks where each entry starts
/// ([`Self::mark_line`]) and, once the entry is read, hands it to the runtime's
/// one judge ([`Self::judge_lines`]), which judges nothing in an observer's
/// read.
pub(crate) struct ChainAdmit {
    lang: Language,
    /// The function that answers the chain's rules.
    rules: String,
    /// The element of an entry that holds its identifier carrier.
    carrier: String,
    /// Whether a Go entry presents its elements through methods, one printed
    /// from its plan (docs/adr/0081 step 4); a C++ entry always does, a C11
    /// one never.
    accessor: bool,
}

impl ChainAdmit {
    /// The declarations before the walk's loop: the known identities the
    /// chain has read and the place of the next entry, each followed by a
    /// newline and `indent`.
    pub(crate) fn decls(&self, indent: &str) -> String {
        match self.lang {
            Language::C11 => format!("uint64_t _seen = 0u;\n{indent}size_t _place = 0u;\n{indent}"),
            Language::Cpp => {
                format!("std::uint64_t _seen = 0;\n{indent}std::size_t _place = 0;\n{indent}")
            }
            Language::Go => format!("var _seen uint64\n{indent}_place := 0\n{indent}"),
            Language::Kotlin => format!("val _walk = com.sce.forge.runtime.ChainWalk()\n{indent}"),
            Language::Swift => format!("var _walk = ChainWalk()\n{indent}"),
            Language::Python => format!(
                "_walk = {}.ChainWalk()\n{indent}",
                super::python_admission::RUNTIME
            ),
            Language::Rust => unreachable!("Rust judges no chain in its walk ({})", self.rules),
        }
    }

    /// The statement, before an entry is read, that notes where it starts.
    pub(crate) fn mark_line(&self) -> String {
        match self.lang {
            Language::C11 => "const size_t _from = cursor->pos;".to_string(),
            Language::Cpp => "const std::size_t _from = cursor.position();".to_string(),
            Language::Go => "_from := cursor.Position()".to_string(),
            Language::Kotlin => "val _from = cursor.position()".to_string(),
            // A Swift decode reads its frame through a copy of its cursor.
            Language::Swift => "let _from = reader.position".to_string(),
            Language::Python => "_from = cursor.mark()".to_string(),
            Language::Rust => unreachable!("Rust judges no chain in its walk ({})", self.rules),
        }
    }

    /// The identifier carrier of the entry `entry`, as an unsigned 64-bit
    /// integer of the backend.
    fn carrier_of(&self, entry: &str) -> String {
        let carrier = &self.carrier;
        match self.lang {
            Language::C11 => format!("(uint64_t)({entry}.{carrier})"),
            Language::Cpp => format!("static_cast<std::uint64_t>({entry}.{carrier}())"),
            Language::Go => {
                let call = if self.accessor { "()" } else { "" };
                format!("uint64({entry}.{carrier}{call})")
            }
            Language::Kotlin => format!("{entry}.{carrier}.toULong()"),
            Language::Swift => format!("chainIdentifier({entry}.{carrier})"),
            Language::Python => format!("int({entry}.{carrier})"),
            Language::Rust => unreachable!("Rust judges no chain in its walk ({})", self.rules),
        }
    }

    /// The statements, after the entry `entry` is read, that judge it where
    /// the read is a participant's, and refuse the frame with it; `indent`
    /// is the column they sit at, which a statement of several lines needs to
    /// indent the lines after its first.
    pub(crate) fn judge_lines(&self, entry: &str, indent: &str) -> Vec<String> {
        let rules = &self.rules;
        let carrier = self.carrier_of(entry);
        match self.lang {
            Language::C11 => vec![
                format!(
                    "const sce_forge_codec_status_t _admit = sce_forge_cursor_admit(cursor, {rules}(), \
                     {carrier}, _from, _place++, &_seen);"
                ),
                "if (_admit != SCE_FORGE_CODEC_OK) return _admit;".to_string(),
            ],
            Language::Cpp => vec![
                format!(
                    "const std::optional<::SCE::Forge::CodecError> _admit = ::SCE::Forge::cursor_admit(cursor, \
                     {rules}(), {carrier}, _from, _place++, _seen);"
                ),
                "if (_admit.has_value()) return *_admit;".to_string(),
            ],
            // Go increments in a statement of its own.
            Language::Go => vec![
                format!(
                    "if err := codec.CursorAdmit(cursor, {rules}(), {carrier}, _from, _place, &_seen); \
                     err != nil {{\n{indent}\treturn nil, err\n{indent}}}"
                ),
                "_place++".to_string(),
            ],
            // Kotlin's walk notes its place and the identities it has read in
            // the runtime's `ChainWalk`; the walk is the `also` of an inline
            // lambda, so its `return` leaves the decode.
            Language::Kotlin => vec![format!(
                "com.sce.forge.runtime.cursorAdmit(cursor, {rules}, {carrier}, _from, _walk)\
                 ?.let {{ _refusal -> return Decoded.Refused(_refusal) }}"
            )],
            // Swift's walk notes its place and the identities it has read in
            // the runtime's `ChainWalk`, and the judge throws the refusal.
            Language::Swift => vec![format!(
                "try cursorAdmit(reader, Self.{rules}, {carrier}, from: _from, &_walk)"
            )],
            // Python's walk notes its place and the identities it has read in
            // the runtime's `ChainWalk`, and the judge raises the refusal.
            Language::Python => vec![format!(
                "{}.cursor_admit(cursor, {rules}, {carrier}, _from, _walk)",
                super::python_admission::RUNTIME
            )],
            Language::Rust => unreachable!("Rust judges no chain in its walk ({rules})"),
        }
    }
}

/// What the walk of the chain `f` of `m` judges its entries by on the backend
/// of `lang`, or `None` where it states no admission or the backend judges a
/// chain otherwise: the Rust backend judges it in its scan table
/// (docs/adr/0199, 0225), and a backend that prints no admission refuses it.
pub(crate) fn chain_admit(
    m: &CodecModel,
    f: &CodecField,
    imports: &[ImportContext],
    lang: Language,
) -> Option<ChainAdmit> {
    let plan = chain_plan(f, imports)?;
    let rules = match lang {
        Language::C11 => super::c11_admission::rules_fn(&m.name, &f.id),
        Language::Cpp => super::cpp_admission::rules_fn(&f.id),
        Language::Go => super::go_admission::rules_fn(&f.id),
        Language::Kotlin => super::kotlin_admission::rules_val(&f.id),
        Language::Swift => super::swift_admission::rules_member(&f.id),
        Language::Python => super::python_admission::rules_const(&f.id),
        Language::Rust => return None,
    };
    Some(ChainAdmit {
        lang,
        rules,
        carrier: codec_field_local_name(&plan.spans.carrier, lang),
        accessor: super::chain_identifier_masks(m, imports).reads_accessor(&f.id),
    })
}

/// `text` under the build feature `feature` (docs/adr/0199, D3) on a backend
/// that compiles through the C preprocessor, C11 and C++: between the `#if` of
/// its macro and its `#endif`, or as it is where every build holds it.
pub(crate) fn under_c_feature(feature: Option<&str>, text: &str) -> String {
    match feature {
        Some(feature) => format!("#if {}\n{text}#endif\n", c_feature_macro(feature)),
        None => text.to_string(),
    }
}

/// The macro of each build feature an identity a chain of `m` knows is known
/// under (docs/adr/0199, D3), which a C11 or a C++ header defines to 1 where
/// the build does not.
pub(crate) fn feature_macros(m: &CodecModel) -> impl Iterator<Item = String> + '_ {
    m.fields.iter().flat_map(|f| match &f.bit_size {
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } => admission
            .known
            .iter()
            .filter_map(|known| known.feature.as_deref().map(c_feature_macro))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    })
}

/// The admission of each chain of `m` that states one, in wire order.
pub(crate) fn chain_plans<'m, 'i>(
    m: &'m CodecModel,
    imports: &'i [ImportContext],
) -> Vec<ChainPlan<'m, 'i>> {
    m.fields
        .iter()
        .filter_map(|f| chain_plan(f, imports))
        .collect()
}

/// Each admission set the document of `m` names, in the order it names them,
/// each body it reads by a codec of its own resolved against `chains`, the
/// admissions of `m`'s chains ([`chain_plans`]).
pub(crate) fn set_plans<'m, 'i>(
    m: &'m CodecModel,
    imports: &'i [ImportContext],
    chains: &[ChainPlan<'m, 'i>],
) -> Vec<SetPlan<'m, 'i>> {
    m.admission_sets
        .iter()
        .map(|set| SetPlan {
            name: &set.name,
            refuse_unknown_mandatory: set.refuse_unknown_mandatory,
            refuse_reserved: set.refuse_reserved,
            refuse_unread_body: set.refuse_unread_body,
            bodies: set
                .bodies
                .iter()
                .filter_map(|body| {
                    let chain = chains.iter().find(|c| c.field.id == body.chain)?;
                    let BitSize::TlvChain {
                        admission: Some(admission),
                        ..
                    } = &chain.field.bit_size
                    else {
                        return None;
                    };
                    let known = admission.known.iter().find(|k| k.id == body.id)?;
                    Some(SetBodyPlan {
                        chain: &chain.field.id,
                        body: KnownBody {
                            id: chain.spans.whole(known.id, known.mandatory),
                            codec: codec_import(imports, &body.codec)?,
                        },
                    })
                })
                .collect(),
        })
        .collect()
}
