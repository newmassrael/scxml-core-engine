// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! For whom an envelope to an instance of an open machine was meant (docs/adr/0116, the amendment
//! of 2026-12-28): where the instances of a machine act for persons (`members.person`), the name of
//! an instance is the same for everyone who ever signs in there, so the address of one says for
//! whom it was given, and what is sent to it is given to nobody else.
//!
//! The address is read where a send is written ([`crate::router::Router::send`]), and whom it named
//! goes with the envelope to the place that keeps it for the instance: the store's outbox or the
//! mailbox in memory. That place judges it against who stands there.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use sce_rust_runtime::helpers::send::{address_of_instance, GivenFor};
use sce_rust_runtime::MESH_ORIGIN_SCHEME;
pub use sce_rust_session_store::{Addressee, Behind, PersonTag};

/// An envelope and whom it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Addressed {
    pub bytes: Vec<u8>,
    pub addressed: Addressee,
}

/// Why an envelope is given up whose address was given for someone other than who acts at the
/// instance now. It does not say who does.
pub(crate) const GIVEN_FOR_ANOTHER: &str =
    "the address was given for someone who does not act at the instance now";

/// Why an envelope is given up whose address names an instance and not for whom it was given: one
/// kept from a build before addresses said it, or one a document made of an instance's name.
pub(crate) const GIVEN_FOR_UNSAID: &str =
    "the address does not say for whom it was given, so it reaches nobody at the instance";

/// Why a request ends that the store kept for nobody: it answers no more of an envelope than that it
/// did not take it.
pub(crate) const NOT_KEPT: &str =
    "whoever this was sent to does not act at the instance now, and it was kept for nobody";

/// Why an envelope to `addressed` is refused where `behind` is who stands at its instance, when it
/// is: `None` where the one it is for stands there. Nobody is known to stand there while `behind` is
/// `None`.
pub(crate) fn refusal(addressed: Addressee, behind: Option<Behind>) -> Option<&'static str> {
    (!addressed.reaches(behind)).then_some(match addressed {
        Addressee::Unsaid => GIVEN_FOR_UNSAID,
        Addressee::Incarnation | Addressee::Behind(_) => GIVEN_FOR_ANOTHER,
    })
}

/// Whom an address given for `given` names, at a machine whose instances act for persons.
pub(crate) fn addressee(given: GivenFor) -> Addressee {
    match given {
        GivenFor::Unsaid => Addressee::Unsaid,
        GivenFor::Nobody => Addressee::Behind(Behind::Nobody),
        GivenFor::Person(tag) => Addressee::Behind(Behind::Person(PersonTag(tag))),
    }
}

/// For whom an address of an instance is given at which `behind` stands: it does not say where
/// that is not known.
fn given_for(behind: Option<Behind>) -> GivenFor {
    match behind {
        None => GivenFor::Unsaid,
        Some(Behind::Nobody) => GivenFor::Nobody,
        Some(Behind::Person(PersonTag(tag))) => GivenFor::Person(tag),
    }
}

/// The sender a machine is told an event of the instance `name` came from, at which `behind`
/// stands: its `_event.origin` past `mesh://`, whose address is good for them alone.
pub(crate) fn sender_of_instance(name: &str, behind: Option<Behind>) -> String {
    let address = address_of_instance(name, given_for(behind));
    address
        .strip_prefix(MESH_ORIGIN_SCHEME)
        .unwrap_or(&address)
        .to_string()
}

/// Whether `source`, the origin of an event past its `mesh://`, is an address of the peer `peer`,
/// whoever it was given for.
pub(crate) fn is_of(source: &str, peer: &str) -> bool {
    source
        .strip_prefix(peer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(';'))
}

/// What a checkpoint holds of whom an envelope is for, where the instances of its peer act for
/// `persons` or not. Nothing for an address that does not say, and nothing where they act for none and
/// every envelope is for the incarnation it was written for, so the checkpoint of such a machine is
/// what it was.
pub(crate) fn kept(persons: bool, addressed: Addressee) -> Option<Addressee> {
    match addressed {
        Addressee::Unsaid => None,
        Addressee::Incarnation => persons.then_some(Addressee::Incarnation),
        Addressee::Behind(_) => Some(addressed),
    }
}

/// Whom an envelope is for of which a checkpoint holds `kept`. Where the instances act for `persons`
/// and it holds nothing, a build of before wrote it or its address did not say: nobody knows whom it
/// was meant for.
pub(crate) fn held(persons: bool, kept: Option<Addressee>) -> Addressee {
    match kept {
        Some(addressed) => addressed,
        None if persons => Addressee::Unsaid,
        None => Addressee::Incarnation,
    }
}

/// The text a checkpoint writes of `addressed`; `None` for one that does not say, of which it writes
/// nothing.
pub(crate) fn said(addressed: Addressee) -> Option<String> {
    match addressed {
        Addressee::Unsaid => None,
        Addressee::Incarnation => Some(THE_INCARNATION.to_string()),
        Addressee::Behind(behind) => given_for(Some(behind)).said(),
    }
}

/// The addressee `said` spells in a checkpoint ([`said`]), or `None` where it spells none.
pub(crate) fn of_said(said: &str) -> Option<Addressee> {
    match said {
        THE_INCARNATION => Some(Addressee::Incarnation),
        given => GivenFor::of(given).map(addressee),
    }
}

/// How a checkpoint writes that an envelope is for the incarnation it was written for and names
/// nobody: one the router itself made, or an answer of the pool. No tag is as long.
const THE_INCARNATION: &str = "incarnation";

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: Behind = Behind::Person(PersonTag([7; PersonTag::BYTES]));
    const BOB: Behind = Behind::Person(PersonTag([8; PersonTag::BYTES]));

    /// An envelope reaches the one its address was given for and nobody else, and one whose address
    /// does not say reaches nobody. Red if `refusal` takes an addressee at an instance nobody is
    /// known to stand at, or one that does not say.
    #[test]
    fn an_envelope_is_refused_wherever_the_one_it_is_for_does_not_stand() {
        for (addressed, behind, refused) in [
            (Addressee::Incarnation, None, None),
            (Addressee::Incarnation, Some(ALICE), None),
            (Addressee::Unsaid, None, Some(GIVEN_FOR_UNSAID)),
            (
                Addressee::Unsaid,
                Some(Behind::Nobody),
                Some(GIVEN_FOR_UNSAID),
            ),
            (Addressee::Behind(ALICE), Some(ALICE), None),
            (Addressee::Behind(ALICE), Some(BOB), Some(GIVEN_FOR_ANOTHER)),
            (
                Addressee::Behind(ALICE),
                Some(Behind::Nobody),
                Some(GIVEN_FOR_ANOTHER),
            ),
            (Addressee::Behind(ALICE), None, Some(GIVEN_FOR_ANOTHER)),
            (
                Addressee::Behind(Behind::Nobody),
                Some(Behind::Nobody),
                None,
            ),
            (
                Addressee::Behind(Behind::Nobody),
                Some(BOB),
                Some(GIVEN_FOR_ANOTHER),
            ),
        ] {
            assert_eq!(
                refusal(addressed, behind),
                refused,
                "{addressed:?} at {behind:?}"
            );
        }
    }

    /// The origin of an instance's event is an address of it, whoever stands there, and of no other
    /// peer. Red if an instance whose id begins with another's is taken for it.
    #[test]
    fn an_origin_is_the_peers_whoever_it_was_given_for() {
        for behind in [None, Some(Behind::Nobody), Some(ALICE)] {
            let source = sender_of_instance("phone/a1", behind);
            assert!(is_of(&source, "phone/a1"), "{source}");
            assert!(!is_of(&source, "phone/a"), "{source}");
            assert!(!is_of(&source, "phone"), "{source}");
        }
        assert!(is_of("ecu", "ecu"));
    }

    /// What a checkpoint keeps of whom an envelope is for comes back as it, and where it keeps nothing
    /// the machine's instances decide: who it was meant for is not known where they act for persons, and
    /// is nobody's to ask where they do not. Red if an envelope of a build of before is taken for the
    /// incarnation's.
    #[test]
    fn an_envelope_kept_without_whom_it_is_for_is_for_nobody_where_persons_sign_in() {
        for persons in [true, false] {
            for addressed in [Addressee::Incarnation, Addressee::Behind(ALICE)] {
                assert_eq!(held(persons, kept(persons, addressed)), addressed);
            }
        }
        assert_eq!(kept(true, Addressee::Unsaid), None);
        assert_eq!(kept(false, Addressee::Incarnation), None);
        assert_eq!(held(true, None), Addressee::Unsaid);
    }

    /// What a checkpoint writes of an addressee is read as the same one, and one that does not say
    /// writes nothing. Red if two addressees are written alike.
    #[test]
    fn what_a_checkpoint_writes_of_an_addressee_is_read_as_it() {
        for addressed in [
            Addressee::Incarnation,
            Addressee::Behind(Behind::Nobody),
            Addressee::Behind(ALICE),
        ] {
            let written = said(addressed).expect("it says for whom");
            assert_eq!(of_said(&written), Some(addressed), "{written}");
        }
        assert_eq!(said(Addressee::Unsaid), None);
        for no_one in ["", "Nobody", "BwcHBwcHBwcHBwcHBwcHBx", "someone"] {
            assert_eq!(of_said(no_one), None, "{no_one}");
        }
    }
}
