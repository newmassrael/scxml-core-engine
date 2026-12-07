//! A variant read as its dispatch (docs/adr/0202): which codecs are read so, and the name each
//! backend gives the method an arm's body is handed to.
//!
//! One answer for every backend, so that a codec has a dispatch on each backend that prints one or
//! on none, and its methods are the same arms under one spelling per language.

use crate::filters;
use crate::forge::model::CodecModel;
use crate::generator::Language;

use super::ImportContext;

/// Whether the read of codec `m` is its dispatch (docs/adr/0202): `m` is one variant that
/// dispatches on a peeked byte, holds no field of its own and takes no input, and every arm's
/// body, the catch-all's among them, is read with no input either. Such a frame is the body of
/// one arm and nothing else: the byte its tag is read from is the body's own header. So a method
/// of the arm can be handed what was read whole, and nothing of the frame is left for a value of
/// every arm to hold. A codec whose read holds anything beside the arm (a field, an input it
/// hands an arm) is read by its decode alone. ADR 0130's records are read from frames of the
/// same shape.
pub(crate) fn reads_by_dispatch(m: &CodecModel, imports: &[ImportContext]) -> bool {
    let Some(variant) = &m.variant else {
        return false;
    };
    if variant.peek_byte.is_none() || !m.fields.is_empty() || !m.flag_inputs.is_empty() {
        return false;
    }
    variant
        .arms
        .iter()
        .chain(variant.default_arm.iter())
        .all(|arm| {
            imports
                .iter()
                .find(|imp| imp.alias == arm.body_alias)
                .is_some_and(|imp| {
                    imp.kind == "codec"
                        && imp.codec_flag_inputs.is_empty()
                        && !imp.codec_variant_is_caller_tag
                })
        })
}

/// The method of a dispatch that the arm whose body is imported as `alias` is handed to, in the
/// spelling of `lang`: `visit` and the arm's name, so no arm's method is the catch-all's
/// (`other`) or that of an arm a build leaves out (`unbuilt`), whatever the arm is named.
pub(crate) fn visit_method(alias: &str, lang: Language) -> String {
    match lang {
        Language::Rust | Language::Python | Language::C11 | Language::Cpp => {
            format!("visit_{}", filters::to_snake_case(alias.to_string()))
        }
        Language::Go => format!("Visit{}", filters::to_pascal_case(alias.to_string())),
        Language::Kotlin | Language::Swift => {
            format!("visit{}", filters::to_pascal_case(alias.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arms_method_is_named_by_its_alias_in_each_languages_spelling() {
        let alias = "codec_zenoh_push";
        assert_eq!(
            visit_method(alias, Language::Rust),
            "visit_codec_zenoh_push"
        );
        assert_eq!(
            visit_method(alias, Language::Python),
            "visit_codec_zenoh_push"
        );
        assert_eq!(visit_method(alias, Language::C11), "visit_codec_zenoh_push");
        assert_eq!(visit_method(alias, Language::Cpp), "visit_codec_zenoh_push");
        assert_eq!(visit_method(alias, Language::Go), "VisitCodecZenohPush");
        assert_eq!(visit_method(alias, Language::Kotlin), "visitCodecZenohPush");
        assert_eq!(visit_method(alias, Language::Swift), "visitCodecZenohPush");
    }

    #[test]
    fn no_arm_is_named_as_the_catch_all_or_an_arm_left_out() {
        for alias in ["other", "unbuilt"] {
            for lang in [
                Language::Rust,
                Language::Cpp,
                Language::Kotlin,
                Language::Go,
                Language::Python,
                Language::C11,
                Language::Swift,
            ] {
                let method = visit_method(alias, lang);
                assert_ne!(method, "other", "{lang:?}");
                assert_ne!(method, "Other", "{lang:?}");
                assert_ne!(method, "unbuilt", "{lang:?}");
            }
        }
    }
}
