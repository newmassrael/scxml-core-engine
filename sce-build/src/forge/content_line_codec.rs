// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A `sce:encoding="content-line"` codec (SCE_FORGE.md §4.6.4, docs/adr/0010):
// which backend generates one, what each refuses by name, and how long one may
// be.
//
// A content-line codec is one RFC 5545 component: `BEGIN:<component>`, the
// declared properties as folded content lines, `END:<component>`. Its unit is
// rendered by `forge::content_line_unit`.
//
// A backend generates it in its own commit, as the CBOR codec was
// (`forge::cbor_codec`): a codec that compiled and wrote an empty component
// would be a wrong output, and a missing one is refused by name until then.

use std::num::NonZeroU128;

use crate::forge::model::{CodecModel, ContentLineEntry, LineHeld, Measured, SceType};
use crate::forge::term::Term;
use crate::language::Language;

/// Whether `lang` generates a content-line codec — the one answer the
/// generator's refusal and the conformance harness's schedule both read, so a
/// fixture is run exactly where the generator admits it.
pub fn lowers(lang: Language) -> bool {
    match lang {
        Language::Rust
        | Language::Kotlin
        | Language::Cpp
        | Language::Go
        | Language::Python
        | Language::C11
        | Language::Swift => true,
    }
}

/// Why `lang` does not generate the content-line codec `m`, or `None` when it
/// does. Every backend generates the line record of a repeated property that
/// declares a parameter, the list of values a `sce:separator` makes of a line
/// (docs/adr/0014) and an entry that is an enum, written and read by the text of
/// its variants (docs/adr/0015), each against the same conformance vectors, so
/// none of those shapes is a ground for refusing one.
///
/// Beyond the language: C11 holds every text and list in an array the size of
/// what it holds, the deployment's capacity or the bound (docs/adr/0077 §7), so
/// a container with neither has no C11 storage — every other backend's text
/// and list grow.
pub fn refusal(lang: Language, m: &CodecModel) -> Option<String> {
    if !lowers(lang) {
        return Some(format!(
            "codec '{}' is sce:encoding=\"content-line\", which has no {lang:?} generation yet",
            m.name
        ));
    }
    if lang == Language::C11 {
        let lines = m.content_line.as_ref()?;
        if let Some(slot) = lines
            .slots()
            .into_iter()
            .find(|s| lines.entries[s.entry].storage(s.held).is_none())
        {
            return Some(format!(
                "codec '{}': content-line entry '{}' declares no {} and the deployment gives \
                 '{}' no capacity, and C11 holds what an entry holds in a fixed array of its \
                 capacity",
                m.name,
                lines.entries[slot.entry].id,
                slot.held.declaration(),
                slot.id
            ));
        }
    }
    None
}

/// A bound as the language's reader and writer take it: the number, or the
/// runtime's name for no bound where the protocol states none (docs/adr/0077
/// §7). C11 takes a bound beside a capacity, both spelled by
/// `forge::content_line_unit::c11_held_keys`.
pub fn bound_literal(lang: Language, bound: Option<u32>) -> String {
    match bound {
        Some(n) => n.to_string(),
        None => match lang {
            Language::Go => "codec.Unbounded",
            Language::Cpp => "::SCE::Forge::ContentLine::kUnbounded",
            Language::Kotlin => "ContentLine.UNBOUNDED",
            Language::Python => "content_line.UNBOUNDED",
            Language::Rust => "usize::MAX",
            Language::Swift => "ContentLine.unbounded",
            Language::C11 => {
                unreachable!("a backend that holds no unbounded text renders no literal for one")
            }
        }
        .to_string(),
    }
}

/// The most bytes an entry's value, or a parameter's, takes on a line, before
/// escapes and folds, as a term of the limit its bound names (docs/adr/0118,
/// D2). A string is held to its `sce:max-size`; an enum is written as the
/// text of a variant, so the longest of its texts (docs/adr/0015) — without it
/// a codec whose enum has a long text would be handed a buffer too small for
/// it, which `…_MAX_BYTES` promises never happens.
///
/// `longest_text` answers, for the alias of an enum the codec imports, the
/// length in bytes of the longest text of its variants. `None` for a string
/// with nothing to measure it at ([`measure`]).
fn value_width(
    longest_text: &dyn Fn(&str) -> u64,
    entry: &ContentLineEntry,
    measured: Measured,
) -> Option<Term> {
    match entry.present_type() {
        SceType::Enum(r) => Some(Term::constant(u128::from(longest_text(&r.alias)))),
        _ => measure(entry, LineHeld::Text, measured),
    }
}

/// What `held` of `entry` is measured at, as a term of the limit its bound
/// names: its bound, or what this node holds of it (docs/adr/0077 §7). `None`
/// where there is nothing to measure it at.
fn measure(entry: &ContentLineEntry, held: LineHeld, measured: Measured) -> Option<Term> {
    match measured {
        Measured::Bound => entry.bound_term(held),
        Measured::Held => entry.storage_term(held),
    }
}

/// A cut is counted for each 70 octets of a logical line, and once more
/// ([`max_encoded_bytes_with`]).
const FOLD_OCTETS: NonZeroU128 = NonZeroU128::new(70).expect("70 is not 0");

/// The most bytes `m` encodes to, folds and escapes included: a bound a C11
/// caller sizes an `encode_to_buf` buffer by. Every entry present at its
/// largest — a TEXT with every character escaped, a list full — and every
/// logical line cut as often as a cut can fall (a line carries at least 71
/// payload octets between cuts, the widest unit being four).
///
/// The texts of an enum do not depend on the language a codec is rendered for
/// (an enum document gives each variant one wire text), so the bound is taken
/// over `longest_text`, the lookup of the longest text of an imported enum, and
/// not over a language's import table. The C11 renderer and the build-wide
/// pass that judges a broadcast log's element
/// ([`crate::forge::codec_size`]) both read this one function.
///
/// Measured at the bound, it is the largest frame of the language; held, the
/// largest this node writes, which a C11 caller sizes a buffer by. `None` where
/// an entry has nothing to measure it at: at the bound, one the protocol bounds
/// by nothing ([`ContentLineEntry::unbounded`]), and held, one the deployment
/// gives no capacity besides; a caller that needs a number refuses the codec by
/// that entry. It is the value of [`max_encoded_term_with`] at this build's
/// limits, held at 2^64 - 1 past it.
pub fn max_encoded_bytes_with(
    m: &CodecModel,
    longest_text: &dyn Fn(&str) -> u64,
    measured: Measured,
) -> Option<u64> {
    max_encoded_term_with(m, longest_text, measured)
        .map(|term| crate::forge::codec_size::frame_bytes(&term))
}

/// [`max_encoded_bytes_with`] as a term of the limits the entries' bounds name
/// (docs/adr/0118, D2): a capacity the deployment gives is its number, and a
/// bound that names a limit is that limit.
pub(crate) fn max_encoded_term_with(
    m: &CodecModel,
    longest_text: &dyn Fn(&str) -> u64,
    measured: Measured,
) -> Option<Term> {
    let Some(model) = m.content_line.as_ref() else {
        return Some(Term::zero());
    };
    let component = model.component.len() as u128;
    // `BEGIN:` + component + CRLF, `END:` + component + CRLF.
    let mut total = Term::constant(2 * component + 6 + 4 + 4);
    for entry in model.entries.iter().filter(|e| e.param.is_none()) {
        let mut logical = Term::constant(entry.property.len() as u128);
        for param in model
            .entries
            .iter()
            .filter(|p| p.param.is_some() && p.property.eq_ignore_ascii_case(&entry.property))
        {
            // `;` + name + `=` + the quotes + the value.
            let name = param.param.as_deref().map_or(0, str::len) as u128;
            logical = logical
                .plus(&Term::constant(1 + name + 1 + 2))
                .plus(&value_width(longest_text, param, measured)?);
        }
        // `:` and the value.
        let value = match entry.present_type() {
            // An enum's text is letters, digits and hyphens: nothing is escaped.
            SceType::Enum(_) => {
                Term::constant(1).plus(&value_width(longest_text, entry, measured)?)
            }
            SceType::String => {
                // A line that holds a list carries every value at its largest and
                // a separator between each (docs/adr/0014); the separator is not
                // escaped, so it counts as one octet. With the colon, `v` values
                // of `w` octets each and `v - 1` separators are `v * (w + 1)`.
                let values = if entry.separator.is_some() {
                    measure(entry, LineHeld::Values, measured)?
                } else {
                    Term::constant(1)
                };
                let escaped = value_width(longest_text, entry, measured)?
                    .times(&Term::constant(if entry.text { 2 } else { 1 }));
                values.times(&escaped.plus(&Term::constant(1)))
            }
            SceType::Bool => Term::constant(1 + 5),
            _ => Term::constant(1 + 20),
        };
        logical = logical.plus(&value);
        // CRLF, and a cut (CRLF and a space) once for each 70 octets of the
        // logical line and once more: `floor(logical / 70) + 1`, which is
        // `ceil((logical + 1) / 70)`.
        let cuts = logical.plus(&Term::constant(1)).ceil_div(FOLD_OCTETS);
        let physical = logical
            .plus(&Term::constant(2))
            .plus(&Term::constant(3).times(&cuts));
        let lines = if entry.repeated {
            measure(entry, LineHeld::Lines, measured)?
        } else {
            Term::constant(1)
        };
        total = total.plus(&physical.times(&lines));
    }
    Some(total)
}

/// The runtime's codec module, as a generated Rust codec spells it.
pub const RUST_RUNTIME: &str = "::sce_forge_runtime::codec";

/// What a storage profile holds of a content-line codec (docs/adr/0077 §7): a
/// tag for each text and each list, as the storage macro takes them
/// ([`crate::forge::storage_fields::rust_storage_field`]), each held by `Inline` at
/// its bound, and the tags of the texts, which a decode builds into.
pub struct RustStorage {
    pub fields: Vec<serde_json::Value>,
    /// The tag of each text, the type a decode asks to be a `SceStr`.
    pub text_tags: Vec<String>,
}

/// The tags of the content-line codec `m` ([`RustStorage`]), one for each
/// container its storing form holds
/// ([`crate::forge::model::ContentLineModel::slots`]), each held at
/// the deployment's capacity or the bound: a text's `sce:max-size`, a list of
/// lines' `sce:max-count`, a line of values' `sce:max-values`.
pub fn rust_storage(m: &CodecModel) -> RustStorage {
    use crate::forge::model::LineHeld;
    use crate::forge::storage_fields::{rust_storage_field, rust_storage_tag};
    let mut storage = RustStorage {
        fields: Vec::new(),
        text_tags: Vec::new(),
    };
    let Some(model) = m.content_line.as_ref() else {
        return storage;
    };
    for slot in model.slots() {
        let held = model.entries[slot.entry].storage(slot.held);
        let kind = if slot.held == LineHeld::Text {
            storage.text_tags.push(rust_storage_tag(&m.name, &slot.id));
            "Str"
        } else {
            "List"
        };
        storage
            .fields
            .push(rust_storage_field(&m.name, &slot.id, kind, held));
    }
    storage
}
