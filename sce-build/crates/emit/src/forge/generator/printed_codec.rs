// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a reader in another document knows of a codec a backend prints from
//! its plan (docs/adr/0081 step 4), one shape for every backend whose value is
//! read through accessors and made by one constructor: what the constructor
//! takes, in its order, how each element of it is made of what an expression
//! gives, and each number the encode derives into a field, which the value
//! holds no field for (§3) and which the backend answers by a function or a
//! method of its own.
//!
//! A printer builds it from the plan, spelling each accessor and each answer
//! as its value presents them (`cpp_source::printed_codec`,
//! `go_source::printed_codec`); a procedure, a validator and an algorithm that
//! hold a value of the codec read it and make it again through it, each
//! backend spelling the read and the call by its own rule
//! (`cpp_source::cpp_read`, `go_source::go_read` and their rebuilds). What
//! is the same on every backend, which field a reader may name, which
//! assignment is a rebuild and which is refused, and the order of the
//! constructor's arguments, is decided here once.

pub use crate::forge::printed_form::PrintedCodec;
pub(crate) use crate::forge::printed_form::{
    DerivedNumber, PrintedMade, PrintedPart, PrintedRebuild, Reading,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A codec whose value presents an integer `kind`, a byte string `blob`
    /// a gate decides, a text `name`, a body `inner` and a group `opts`, in
    /// that order, and whose encode derives `len`, answered to a reader, and
    /// `size`, answered to none; `stated` is a length the value presents and
    /// the encode answers too. The accessors are spelled as Go spells them.
    fn codec() -> PrintedCodec {
        let element = |id: &str, made: PrintedMade| PrintedPart::Element {
            id: id.to_string(),
            accessor: crate::filters::to_pascal_case(id.to_string()),
            made,
        };
        PrintedCodec {
            parts: vec![
                element("kind", PrintedMade::AsGiven),
                element(
                    "blob",
                    PrintedMade::Bounded {
                        text: false,
                        optional: true,
                    },
                ),
                element(
                    "name",
                    PrintedMade::Bounded {
                        text: true,
                        optional: false,
                    },
                ),
                element(
                    "inner",
                    PrintedMade::Unmade {
                        why: "the body of a codec it holds",
                    },
                ),
                element("stated", PrintedMade::AsGiven),
                PrintedPart::Whole {
                    accessor: "FlagsOpts".to_string(),
                },
            ],
            numbers: vec![
                DerivedNumber {
                    id: "len".to_string(),
                    by: "WireLen".to_string(),
                    answered: true,
                },
                DerivedNumber {
                    id: "size".to_string(),
                    by: "WireSize".to_string(),
                    answered: false,
                },
                DerivedNumber {
                    id: "stated".to_string(),
                    by: "WireStated".to_string(),
                    answered: true,
                },
            ],
        }
    }

    /// A reader names an element and an answered number, and neither a
    /// number no reader is answered nor a member of a group; a length the
    /// value states is read as the frame carries it.
    ///
    /// Turns red where `PrintedCodec::reading` reads an element before a
    /// number of its id, or offers a number whose `answered` is false.
    #[test]
    fn a_reader_names_what_the_value_presents_and_what_it_is_answered() {
        let printed = codec();
        assert!(printed.reads("kind") && printed.reads("len"));
        assert!(!printed.reads("size"), "no reader is answered `size`");
        assert!(!printed.reads("opt_a"), "a member of a group is read whole");
        assert_eq!(
            printed.reading("stated"),
            Some(Reading::Number("WireStated"))
        );
        assert_eq!(
            crate::forge::generator::go_source::go_read(&printed, "p.f", "stated").as_deref(),
            Some("p.f.WireStated()")
        );
        assert_eq!(
            crate::forge::generator::go_source::go_read(&printed, "p.f", "size"),
            None
        );
    }

    /// Go reads a byte string or a text as what its bounded value holds, the
    /// optional type of it where a gate decides it; C++ reads a number by the
    /// function of the codec's namespace and an element by its accessor.
    ///
    /// Turns red where `go_source::go_read` reads a bounded element by its
    /// method alone, or where `cpp_source::cpp_read` reads a number off the
    /// value.
    #[test]
    fn each_backend_spells_the_read_by_its_own_rule() {
        let printed = codec();
        assert_eq!(
            crate::forge::generator::go_source::go_read(&printed, "p.f", "blob").as_deref(),
            Some("codec.OptionalBytes(p.f.Blob())")
        );
        assert_eq!(
            crate::forge::generator::go_source::go_read(&printed, "p.f", "name").as_deref(),
            Some("p.f.Name().String()")
        );
        assert_eq!(
            crate::forge::generator::go_source::go_read(&printed, "p.f", "kind").as_deref(),
            Some("p.f.Kind()")
        );
        assert_eq!(
            crate::forge::generator::cpp_source::cpp_read(&printed, "f_", "::Ns", "len").as_deref(),
            Some("::Ns::WireLen(f_)")
        );
        assert_eq!(
            crate::forge::generator::cpp_source::cpp_read(&printed, "f_", "::Ns", "kind")
                .as_deref(),
            Some("f_.Kind()")
        );
    }

    /// A rebuild hands the constructor every part in its order, the assigned
    /// element where it stands, a bounded one as the local the backend makes
    /// it in, and a group whole.
    ///
    /// Turns red where `PrintedCodec::rebuilt_by` drops a whole part, reorders
    /// the parts, or hands a bounded element as the expression gives it.
    #[test]
    fn a_rebuild_hands_the_constructor_each_part_in_its_order() {
        let printed = codec();
        let rebuilt = printed
            .rebuilt_by("h", "Make", "kind", "v", |_, _, _| unreachable!())
            .expect("an integer is assigned");
        assert_eq!(
            rebuilt.value,
            "Make(v, h.Blob(), h.Name(), h.Inner(), h.Stated(), h.FlagsOpts())"
        );
        assert_eq!(rebuilt.made, None);
        let rebuilt = crate::forge::generator::go_source::go_rebuilt(
            &printed,
            "h",
            "pkg.MakeT",
            Some("pkg"),
            "T",
            "blob",
            "v",
        )
        .expect("a byte string is assigned");
        assert_eq!(
            rebuilt.value,
            "pkg.MakeT(h.Kind(), sceMade, h.Name(), h.Inner(), h.Stated(), h.FlagsOpts())"
        );
        assert_eq!(
            rebuilt.made,
            Some((
                "codec.MakeOptionalBytes[pkg.TBlobBound](sceValue)".to_string(),
                "v".to_string()
            ))
        );
    }

    /// A rebuild is refused, naming why, for a number the encode derives, a
    /// member of a group and a body, which no expression gives.
    ///
    /// Turns red where `PrintedCodec::rebuilt_by` hands a body as the
    /// expression gives it, or names a derived number as a member of a group.
    #[test]
    fn a_rebuild_of_what_the_value_does_not_present_is_refused_by_why() {
        let printed = codec();
        let refused = |element: &str| {
            printed
                .rebuilt_by("h", "Make", element, "v", |_, _, _| unreachable!())
                .expect_err("the assign is refused")
        };
        assert!(refused("len").contains("the encode derives `len`"));
        assert!(refused("size").contains("the encode derives `size`"));
        assert!(refused("opt_a").contains("member of a group"));
        assert!(refused("inner").contains("the body of a codec it holds"));
    }
}
