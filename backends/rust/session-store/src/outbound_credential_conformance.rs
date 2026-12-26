// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`OutboundCredentialStore`] is held to (ADR 0150, D5).
//!
//! The contract is the documentation of [`OutboundCredentialStore`]; these functions are that
//! documentation as histories with the answers a store must give. The two stores of this crate run
//! them (`tests/every_outbound_credential_store_keeps_one_contract.rs`), a sealing store runs them
//! over both, and a store written elsewhere runs the same functions from its own `#[test]`s, as
//! with [`crate::conformance`].
//!
//! * [`a_provisioned_credential_is_read_back`]: a provisioning writes the secrets, no access
//!   token and no claim, at a generation above every one the store gave, whatever the row held.
//! * [`a_first_provisioning_is_made_only_where_none_is`]: a provisioning of a name the store
//!   holds none of writes it, and one of a name it holds leaves the row as it is, whichever
//!   handle wrote it.
//! * [`a_write_is_made_only_over_the_generation_it_read`]: a conditional write is made over the
//!   generation it names, moves it on, and keeps the secrets it is not given; one over another
//!   generation answers the row as it is, and one of no row answers so.
//! * [`of_two_writes_over_one_generation_one_is_made`]: two handles that read one generation
//!   claim the row, and one claim is written; the other is answered the row the first wrote.
//! * [`a_credential_removed_and_provisioned_again_takes_a_new_generation`]: a generation the
//!   row had before its removal is not given again.
//! * [`the_credentials_are_listed_a_page_at_a_time`]: every row, in the order of its name's
//!   bytes, a page at a time.
//! * [`secrets_are_replaced_only_from_the_bytes_they_hold`]: a re-seal replaces the secrets,
//!   keeps every other column, the generation among them, and only over the bytes it read.
//! * [`a_moment_past_the_latest_is_kept_as_the_latest`]: an expiry or a claim later than
//!   [`LATEST_MOMENT`] is kept as it.
//!
//! Each function needs a harness whose store holds nothing when it starts.

use crate::outbound_credentials::{
    OutboundCredentialRow, OutboundCredentialStore, OutboundWrite, OutboundWritten,
};
use crate::LATEST_MOMENT;

/// What gives the functions of this module their store.
pub trait OutboundCredentialHarness {
    type Store: OutboundCredentialStore;

    /// Another handle on the one store this harness holds: it sees everything every other handle
    /// wrote. For a store in a database, a connection of its own, as a second process would have.
    fn handle(&self) -> Self::Store;
}

/// The row `store` holds of `name`.
fn row(store: &impl OutboundCredentialStore, name: &str) -> Option<OutboundCredentialRow> {
    store
        .outbound_credential(name)
        .expect("reading a credential")
}

/// A write of a claim until `claimed_until_ms`, keeping the secrets and stating the expiry
/// `expires_ms`.
fn claim(expires_ms: u64, claimed_until_ms: u64) -> OutboundWrite {
    OutboundWrite {
        secrets: None,
        expires_ms,
        claimed_until_ms,
    }
}

/// The generation a write answered it was made at.
fn written(answer: OutboundWritten) -> u64 {
    match answer {
        OutboundWritten::Written { generation } => generation,
        other => panic!("the write was not made: {other:?}"),
    }
}

/// A provisioning writes the secrets, no access token and no claim, at a generation above every
/// one the store gave, whatever the row held.
pub fn a_provisioned_credential_is_read_back(harness: &impl OutboundCredentialHarness) {
    let store = harness.handle();
    assert_eq!(row(&store, "api"), None, "nothing before a provisioning");
    let first = store
        .provision_outbound("api", b"client secret")
        .expect("a provisioning");
    assert_eq!(
        row(&store, "api"),
        Some(OutboundCredentialRow {
            name: "api".to_string(),
            secrets: b"client secret".to_vec(),
            expires_ms: 0,
            claimed_until_ms: 0,
            generation: first,
        })
    );
    let refreshed = written(
        store
            .write_outbound(
                "api",
                first,
                &OutboundWrite {
                    secrets: Some(b"with a token".to_vec()),
                    expires_ms: 9_000,
                    claimed_until_ms: 0,
                },
            )
            .expect("a write"),
    );
    let again = store
        .provision_outbound("api", b"another secret")
        .expect("a provisioning again");
    assert!(
        again > refreshed && refreshed > first,
        "each write is at a generation above the last"
    );
    assert_eq!(
        row(&store, "api"),
        Some(OutboundCredentialRow {
            name: "api".to_string(),
            secrets: b"another secret".to_vec(),
            expires_ms: 0,
            claimed_until_ms: 0,
            generation: again,
        }),
        "a provisioning leaves no access token and no claim"
    );
    assert_eq!(row(&store, "other"), None);
}

/// A provisioning of a name the store holds none of writes it, and one of a name it holds leaves the
/// row as it is: what a process that starts over the store another refreshed the credential in is
/// answered, with the token that refresh obtained left where it is.
pub fn a_first_provisioning_is_made_only_where_none_is(harness: &impl OutboundCredentialHarness) {
    let first = harness.handle();
    let second = harness.handle();
    let provisioned = first
        .provision_outbound_first("api", b"refresh token")
        .expect("a provisioning of a name nobody holds")
        .expect("the store held none");
    let read = row(&second, "api").expect("the row the other handle reads");
    assert_eq!(read.secrets, b"refresh token");
    assert_eq!(
        (read.generation, read.expires_ms, read.claimed_until_ms),
        (provisioned, 0, 0)
    );
    let refreshed = written(
        first
            .write_outbound(
                "api",
                provisioned,
                &OutboundWrite {
                    secrets: Some(b"rotated".to_vec()),
                    expires_ms: 9_000,
                    claimed_until_ms: 0,
                },
            )
            .expect("the write of a refresh"),
    );
    assert_eq!(
        second
            .provision_outbound_first("api", b"refresh token")
            .expect("a provisioning of a name it holds"),
        None
    );
    assert_eq!(
        row(&first, "api"),
        Some(OutboundCredentialRow {
            name: "api".to_string(),
            secrets: b"rotated".to_vec(),
            expires_ms: 9_000,
            claimed_until_ms: 0,
            generation: refreshed,
        }),
        "the row is left as the refresh wrote it"
    );
    assert!(first.remove_outbound("api").expect("a removal"));
    let again = second
        .provision_outbound_first("api", b"another")
        .expect("a provisioning after the removal")
        .expect("the store holds none");
    assert!(again > refreshed, "a generation is never given twice");
}

/// A conditional write is made over the generation it names and moves it on, keeping the secrets
/// it is not given; one over another generation answers the row as it is.
pub fn a_write_is_made_only_over_the_generation_it_read(harness: &impl OutboundCredentialHarness) {
    let store = harness.handle();
    let provisioned = store
        .provision_outbound("api", b"refresh token")
        .expect("a provisioning");
    let claimed = written(
        store
            .write_outbound("api", provisioned, &claim(0, 60_000))
            .expect("a claim"),
    );
    assert!(claimed > provisioned);
    let held = row(&store, "api").expect("the row");
    assert_eq!(
        held.secrets, b"refresh token",
        "a write of no secrets keeps them"
    );
    assert_eq!(held.claimed_until_ms, 60_000);
    assert_eq!(held.generation, claimed);
    assert_eq!(
        store
            .write_outbound("api", provisioned, &claim(0, 90_000))
            .expect("a write over a generation gone"),
        OutboundWritten::Moved(held.clone()),
        "a write over another generation is answered the row and writes nothing"
    );
    let refreshed = written(
        store
            .write_outbound(
                "api",
                claimed,
                &OutboundWrite {
                    secrets: Some(b"rotated".to_vec()),
                    expires_ms: 3_600_000,
                    claimed_until_ms: 0,
                },
            )
            .expect("the write of the refresh"),
    );
    assert_eq!(
        row(&store, "api"),
        Some(OutboundCredentialRow {
            name: "api".to_string(),
            secrets: b"rotated".to_vec(),
            expires_ms: 3_600_000,
            claimed_until_ms: 0,
            generation: refreshed,
        })
    );
    assert_eq!(
        store
            .write_outbound("none", 1, &claim(0, 1))
            .expect("a write of no row"),
        OutboundWritten::Gone
    );
    assert_eq!(row(&store, "none"), None, "a write makes no row");
}

/// Two handles that read one generation claim the row, and one claim is written; the other is
/// answered the row the first wrote.
pub fn of_two_writes_over_one_generation_one_is_made(harness: &impl OutboundCredentialHarness) {
    let first = harness.handle();
    let second = harness.handle();
    let generation = first
        .provision_outbound("api", b"refresh token")
        .expect("a provisioning");
    assert_eq!(
        row(&second, "api").map(|row| row.generation),
        Some(generation),
        "both read one generation"
    );
    let claimed = written(
        first
            .write_outbound("api", generation, &claim(0, 60_000))
            .expect("the first claim"),
    );
    match second
        .write_outbound("api", generation, &claim(0, 61_000))
        .expect("the second claim")
    {
        OutboundWritten::Moved(row) => {
            assert_eq!(row.generation, claimed);
            assert_eq!(row.claimed_until_ms, 60_000, "the first claim's");
        }
        other => panic!("the second claim was answered {other:?}"),
    }
}

/// A generation the row had before its removal is not given again.
pub fn a_credential_removed_and_provisioned_again_takes_a_new_generation(
    harness: &impl OutboundCredentialHarness,
) {
    let store = harness.handle();
    let first = store
        .provision_outbound("api", b"secret")
        .expect("a provisioning");
    assert!(store.remove_outbound("api").expect("a removal"));
    assert!(!store.remove_outbound("api").expect("a removal of none"));
    assert_eq!(row(&store, "api"), None);
    assert_eq!(
        store
            .write_outbound("api", first, &claim(0, 1))
            .expect("a write of a removed row"),
        OutboundWritten::Gone
    );
    let again = store
        .provision_outbound("api", b"secret")
        .expect("a provisioning again");
    assert!(again > first, "a generation is never given twice");
    assert!(matches!(
        store
            .write_outbound("api", first, &claim(0, 1))
            .expect("a write over the removed row's generation"),
        OutboundWritten::Moved(_)
    ));
}

/// Every row, in the order of its name's bytes, a page at a time.
pub fn the_credentials_are_listed_a_page_at_a_time(harness: &impl OutboundCredentialHarness) {
    let store = harness.handle();
    for name in ["mail", "Zeta", "api", "api-2", "billing"] {
        store
            .provision_outbound(name, name.as_bytes())
            .expect("a provisioning");
    }
    let mut listed = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = store
            .outbound_after(after.as_deref(), 2)
            .expect("a page of credentials");
        assert!(page.len() <= 2, "a page holds at most its limit");
        let Some(last) = page.last() else {
            break;
        };
        after = Some(last.name.clone());
        listed.extend(page);
    }
    assert_eq!(
        listed
            .iter()
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        ["Zeta", "api", "api-2", "billing", "mail"],
        "by the bytes of the name, an upper case letter first"
    );
    assert!(listed.iter().all(|row| row.secrets == row.name.as_bytes()));
}

/// A re-seal replaces the secrets and keeps every other column, the generation among them, and only
/// over the bytes it read.
pub fn secrets_are_replaced_only_from_the_bytes_they_hold(
    harness: &impl OutboundCredentialHarness,
) {
    let store = harness.handle();
    let provisioned = store
        .provision_outbound("api", b"held")
        .expect("a provisioning");
    let claimed = written(
        store
            .write_outbound("api", provisioned, &claim(5_000, 60_000))
            .expect("a claim"),
    );
    assert!(!store
        .reseal_outbound("api", b"other", b"new")
        .expect("a replacement over other bytes"));
    assert_eq!(row(&store, "api").expect("the row").secrets, b"held");
    assert!(store
        .reseal_outbound("api", b"held", b"new")
        .expect("a replacement over the bytes it read"));
    assert_eq!(
        row(&store, "api"),
        Some(OutboundCredentialRow {
            name: "api".to_string(),
            secrets: b"new".to_vec(),
            expires_ms: 5_000,
            claimed_until_ms: 60_000,
            generation: claimed,
        }),
        "a re-seal moves no generation, so the claim's write is still made"
    );
    assert!(!store
        .reseal_outbound("none", b"new", b"newer")
        .expect("a replacement of no row"));
}

/// An expiry or a claim later than [`LATEST_MOMENT`] is kept as it.
pub fn a_moment_past_the_latest_is_kept_as_the_latest(harness: &impl OutboundCredentialHarness) {
    let store = harness.handle();
    let provisioned = store
        .provision_outbound("api", b"secret")
        .expect("a provisioning");
    written(
        store
            .write_outbound("api", provisioned, &claim(u64::MAX, u64::MAX))
            .expect("a write past the latest moment"),
    );
    let held = row(&store, "api").expect("the row");
    assert_eq!(held.expires_ms, LATEST_MOMENT);
    assert_eq!(held.claimed_until_ms, LATEST_MOMENT);
}
