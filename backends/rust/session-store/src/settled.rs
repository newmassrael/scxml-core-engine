// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The values of a deployment a store holds its servers to (ADR 0116, the amendment of
//! 2026-12-27).
//!
//! What a store keeps may be of a value the deployment gave: a person is known by the issuer the
//! server was told and the claim it was told to read, so a server that is told another finds
//! nobody it knew and ends nobody it is told of, and says nothing of it. Such a value is
//! *settled*: the first start that brings it keeps it under a name, and a start that brings another
//! is refused ([`MembershipStore::settle`]). Two servers of one store that name a value alike are held to
//! each other the same way, whichever starts first.
//!
//! * **What relies on it.** The machines a value was settled for are kept with it. While the store
//!   holds nothing of theirs (no session, no entry of the journal) and no member acts for a person,
//!   nothing was made under the value, and a start that speaks for every one of those machines may
//!   bring another: an installation mistyped once is corrected without a word more.
//! * **It is changed on purpose or not at all.** A start that names the value the store holds as the
//!   one it replaces ([`Settling::replaces`]) keeps its own in its place, and ends every incarnation
//!   that acts for a person in the same write: each was proved under the old one.
//!
//! A value is text a store compares and gives back, so that a refusal can say both. It is the
//! deployment's and names no person, so a store that seals what it keeps keeps it as it is given.
//!
//! [`MembershipStore::settle`]: crate::MembershipStore::settle

use crate::membership::RevokedMember;

/// A value a start brings ([`MembershipStore::settle`](crate::MembershipStore::settle)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settling<'a> {
    /// The name the store keeps it under, one for every server of the store.
    pub name: &'a str,
    pub value: &'a str,
    /// The machines whose sessions are made under it.
    pub machines: &'a [&'a str],
    /// The value it replaces, when an operator changes it on purpose.
    pub replaces: Option<&'a str>,
}

/// How a store answered the values of a start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settlement {
    /// The store holds each as it was brought. `ended` are the members that acted for a person when
    /// one replaced another, in the order of their entries' UTF-8 bytes, each as
    /// [`MembershipStore::end_revoked`](crate::MembershipStore::end_revoked) answers one.
    Kept { ended: Vec<RevokedMember> },
    /// Nothing was written: the store holds `held` under `name`.
    Refused { name: String, held: String },
}

/// The decision, written once for every store.
pub(crate) mod rules {
    use std::collections::BTreeSet;

    use super::Settling;

    /// A value as a store holds it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct Held {
        pub(crate) value: String,
        /// Every machine it was settled for.
        pub(crate) machines: BTreeSet<String>,
    }

    /// What becomes of a value a start brings.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) enum Settled {
        /// It is kept, and nothing ends.
        Keep,
        /// It is kept in place of the one before, and every incarnation that acts for a person ends.
        Replace,
        /// It is not kept, and nothing of its start is: the store holds `held`.
        Refuse { held: String },
    }

    /// Judge `settling` over what the store holds of its name, where `relied_on` says whether the
    /// store holds anything of a machine of either, or a member that acts for a person.
    pub(crate) fn settle(held: Option<&Held>, settling: &Settling<'_>, relied_on: bool) -> Settled {
        let Some(held) = held.filter(|held| held.value != settling.value) else {
            return Settled::Keep;
        };
        let its_own = held
            .machines
            .iter()
            .all(|machine| settling.machines.contains(&machine.as_str()));
        if its_own && !relied_on {
            Settled::Keep
        } else if settling.replaces == Some(held.value.as_str()) {
            Settled::Replace
        } else {
            Settled::Refuse {
                held: held.value.clone(),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Red if a value is replaced because a server started that never knew the first, or if one
        /// that nothing was made under can never be corrected.
        #[test]
        fn a_value_is_replaced_by_its_own_before_it_is_used_and_by_name_after() {
            let held = Held {
                value: "old".to_string(),
                machines: BTreeSet::from(["a".to_string(), "b".to_string()]),
            };
            let brought = |value, machines, replaces| Settling {
                name: "n",
                value,
                machines,
                replaces,
            };
            let refused = || Settled::Refuse {
                held: "old".to_string(),
            };
            let own: &[&str] = &["a", "b", "c"];
            let some: &[&str] = &["a"];
            for (held, settling, relied_on, settled) in [
                (None, brought("new", some, None), true, Settled::Keep),
                (Some(&held), brought("old", some, None), true, Settled::Keep),
                (
                    Some(&held),
                    brought("old", some, Some("older")),
                    true,
                    Settled::Keep,
                ),
                (Some(&held), brought("new", own, None), false, Settled::Keep),
                (Some(&held), brought("new", own, None), true, refused()),
                (Some(&held), brought("new", some, None), false, refused()),
                (
                    Some(&held),
                    brought("new", some, Some("old")),
                    false,
                    Settled::Replace,
                ),
                (
                    Some(&held),
                    brought("new", own, Some("old")),
                    true,
                    Settled::Replace,
                ),
                (
                    Some(&held),
                    brought("new", own, Some("other")),
                    true,
                    refused(),
                ),
            ] {
                assert_eq!(
                    settle(held, &settling, relied_on),
                    settled,
                    "{settling:?}, relied on: {relied_on}"
                );
            }
        }
    }
}
