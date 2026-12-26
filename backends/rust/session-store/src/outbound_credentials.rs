// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The credentials a host presents to the servers its outbound exchanges reach (ADR 0150, D5;
//! docs/SCE_HOST_FEATURES.md, section 5): each named by the deployment, its secrets the host's and
//! never a statechart's.
//!
//! - **What a row holds.** The credential's secrets as the host writes them (what the operator
//!   provisioned, the refresh token it redeems next and the access token it obtained last), which
//!   the store never reads and a sealing store seals (`sce_rust_crypto::sealed`); when that access
//!   token expires; until when a refresh is claimed; and a generation, which every write but a
//!   re-seal moves on.
//! - **A refresh is claimed before it is made** ([`OutboundCredentialStore::write_outbound`]): a
//!   process writes its claim over the generation it read, calls the token endpoint only once the
//!   claim is written, and writes what the endpoint answered over the generation of its claim. Of
//!   two processes that read one generation one claim is written; the other reads the row as it
//!   moved and waits for the token the first writes, so a rotating refresh token is redeemed once
//!   across the processes that share the store.
//! - **The operator provisions** ([`OutboundCredentialStore::provision_outbound`]): a row written
//!   whatever it held, its access token gone and no refresh claimed. A process that provisions at its
//!   start writes only the name the store holds none of
//!   ([`OutboundCredentialStore::provision_outbound_first`]), and changes a row it read by a
//!   conditional write, so it takes nothing back that another process of the store wrote.

use core::fmt;

use crate::Failure;

/// What the store keeps of an outbound credential.
#[derive(Clone, PartialEq, Eq)]
pub struct OutboundCredentialRow {
    /// The name the deployment gives the credential, which a request names it by.
    pub name: String,
    /// The credential's secrets as the host writes them; the store never reads them.
    pub secrets: Vec<u8>,
    /// When the access token the secrets hold expires, in milliseconds since the Unix epoch; 0
    /// when they hold none.
    pub expires_ms: u64,
    /// Until when a process has claimed the refresh of the credential, in milliseconds since the
    /// Unix epoch; 0 when none has.
    pub claimed_until_ms: u64,
    /// The count of the writes made to the row, provisioning included, a re-seal excluded: what a
    /// conditional write is made over.
    pub generation: u64,
}

/// A row's secrets are never written by its `Debug`.
impl fmt::Debug for OutboundCredentialRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OutboundCredentialRow")
            .field("name", &self.name)
            .field("secrets", &"sce-secret")
            .field("expires_ms", &self.expires_ms)
            .field("claimed_until_ms", &self.claimed_until_ms)
            .field("generation", &self.generation)
            .finish()
    }
}

/// What a conditional write sets of a row.
#[derive(Clone, PartialEq, Eq)]
pub struct OutboundWrite {
    /// The secrets to write, or `None` to keep the ones the row holds.
    pub secrets: Option<Vec<u8>>,
    /// When the access token of the row's secrets then expires.
    pub expires_ms: u64,
    /// Until when the refresh is then claimed; 0 for no claim.
    pub claimed_until_ms: u64,
}

/// A write's secrets are never written by its `Debug`.
impl fmt::Debug for OutboundWrite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OutboundWrite")
            .field("secrets", &self.secrets.as_ref().map(|_| "sce-secret"))
            .field("expires_ms", &self.expires_ms)
            .field("claimed_until_ms", &self.claimed_until_ms)
            .finish()
    }
}

/// What a conditional write came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutboundWritten {
    /// The row held the generation the write was made over and is written: its generation now.
    Written { generation: u64 },
    /// The row moved on since it was read, and is left as it is now.
    Moved(OutboundCredentialRow),
    /// The store holds no credential of the name.
    Gone,
}

/// Where a host keeps the credentials of its outbound exchanges (module documentation).
pub trait OutboundCredentialStore: Send + Sync {
    /// Write the credential `name` as the operator provisions it, with `secrets`, whatever the row
    /// held: no access token, no claim, and the next generation, which is answered.
    fn provision_outbound(&self, name: &str, secrets: &[u8]) -> Result<u64, Failure>;

    /// [`Self::provision_outbound`] only where the store holds no credential `name`: the generation
    /// of the row written, or `None` for a name the store holds, whose row is left as it is. One
    /// transaction decides, so of two processes that start at once one provisions, and the other
    /// writes over nothing the first obtained by it since.
    fn provision_outbound_first(&self, name: &str, secrets: &[u8]) -> Result<Option<u64>, Failure>;

    /// The row of the credential `name`, or `None` for a name the store holds none of.
    fn outbound_credential(&self, name: &str) -> Result<Option<OutboundCredentialRow>, Failure>;

    /// Write `write` to the row of `name` only while its generation is `read`, and move its
    /// generation on; one transaction decides.
    fn write_outbound(
        &self,
        name: &str,
        read: u64,
        write: &OutboundWrite,
    ) -> Result<OutboundWritten, Failure>;

    /// Remove the credential `name`: `true` when the store held it.
    fn remove_outbound(&self, name: &str) -> Result<bool, Failure>;

    /// At most `limit` of the rows the store holds, in the order of their names' UTF-8 bytes, each
    /// after `after` when it is given: how a pass over every row reads them a page at a time.
    fn outbound_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OutboundCredentialRow>, Failure>;

    /// Replace the secrets of the row of `name` with `secrets`, only while they are `held`, every
    /// other column kept, its generation among them: `true` when it replaced them. A re-seal pass
    /// writes a row sealed under another key again by it, and a refresh that claimed the row
    /// before the pass still writes over the generation it claimed.
    fn reseal_outbound(&self, name: &str, held: &[u8], secrets: &[u8]) -> Result<bool, Failure>;
}
