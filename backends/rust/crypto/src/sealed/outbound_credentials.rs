// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The credentials outbound exchanges present (ADR 0150, D5) sealed (ADR 0109, D8).
//!
//! - A credential is kept under the entry of its name ([`Sealed::digest_of`]), so its name is not
//!   in the clear on the medium.
//! - Its secrets are the record of the payload `[name, secrets]`, a CBOR array of the name's text
//!   and the secrets' bytes, sealed for the store [`STORE_OUTBOUND_CREDENTIALS`] and the entry, so
//!   secrets moved to another row do not open, nor ones changed by a byte. When its access token
//!   expires, until when a refresh is claimed and its generation are the wrapped store's, as it
//!   needs them to make a conditional write: none is a secret.
//! - The wrapped store orders its rows by their entries, which say nothing of the names' order, so
//!   a listing (`outbound_after`) opens every row the store holds and orders the names they hold:
//!   its cost grows with the store, which holds the few credentials a deployment names. A re-seal
//!   pass reads the wrapped store's own listing.

use std::collections::BTreeMap;

use sce_forge_runtime::cbor::{read_bytes, read_text, write_array_head, write_bytes, write_text};
use sce_rust_session_store::{
    Failure, OutboundCredentialRow, OutboundCredentialStore, OutboundWrite, OutboundWritten,
};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, Reseal, Resealed, SealError, Sealed};
use crate::cose::put;

/// The name the secrets of an `OutboundCredentialStore` are sealed for.
pub const STORE_OUTBOUND_CREDENTIALS: &str = "outbound_credentials";

/// How many rows one page of a pass over the wrapped store lists.
const PAGE: usize = 256;

/// The payload of the secrets `secrets` of the credential `name`.
fn payload(name: &str, secrets: &[u8]) -> Zeroizing<Vec<u8>> {
    encoded(name.len() + secrets.len() + 19, |w| {
        put(write_array_head(w, 2));
        put(write_text(w, name));
        put(write_bytes(w, secrets));
    })
}

/// The name and the secrets a payload holds, the secrets in memory that is wiped when it is
/// dropped.
fn secrets_of(plaintext: &[u8]) -> Result<(String, Zeroizing<Vec<u8>>), SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 2)?;
        let name = read_text(c, None)?.to_string();
        let secrets = Zeroizing::new(read_bytes(c, None)?.to_vec());
        Ok((name, secrets))
    })
}

impl<S> Sealed<S> {
    /// The secrets the record `record` of the credential `name`, kept under the entry `entry`,
    /// holds; refused when it was sealed for another name.
    fn open_secrets(
        &self,
        name: &str,
        entry: &str,
        record: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, Failure> {
        let plaintext = self.open(STORE_OUTBOUND_CREDENTIALS, entry.as_bytes(), record)?;
        let (held, secrets) = secrets_of(&plaintext)?;
        if held != name {
            return Err(SealError::Refused.into());
        }
        Ok(secrets)
    }

    /// The record of the secrets `secrets` of the credential `name`, kept under the entry
    /// `entry`.
    fn seal_secrets(&self, name: &str, entry: &str, secrets: &[u8]) -> Result<Vec<u8>, Failure> {
        self.seal(
            STORE_OUTBOUND_CREDENTIALS,
            entry.as_bytes(),
            &payload(name, secrets),
        )
    }

    /// The row the wrapped store keeps under `entry`, opened as the row of `name`.
    fn opened_row(
        &self,
        name: &str,
        entry: &str,
        row: OutboundCredentialRow,
    ) -> Result<OutboundCredentialRow, Failure> {
        Ok(OutboundCredentialRow {
            name: name.to_string(),
            secrets: self.open_secrets(name, entry, &row.secrets)?.to_vec(),
            ..row
        })
    }
}

impl<S: OutboundCredentialStore> Sealed<S> {
    /// Every row the wrapped store holds, opened, by its name.
    fn opened_rows(&self) -> Result<BTreeMap<String, OutboundCredentialRow>, Failure> {
        let mut rows = BTreeMap::new();
        let mut after: Option<String> = None;
        loop {
            let page = self.inner.outbound_after(after.as_deref(), PAGE)?;
            let Some(last) = page.last() else {
                break;
            };
            let last = last.name.clone();
            for row in page {
                let plaintext = self.open(
                    STORE_OUTBOUND_CREDENTIALS,
                    row.name.as_bytes(),
                    &row.secrets,
                )?;
                let (name, secrets) = secrets_of(&plaintext)?;
                if self.digest_of(&name) != row.name {
                    return Err(SealError::Refused.into());
                }
                rows.insert(
                    name.clone(),
                    OutboundCredentialRow {
                        name,
                        secrets: secrets.to_vec(),
                        ..row
                    },
                );
            }
            after = Some(last);
        }
        Ok(rows)
    }

    /// Write the secrets of every credential sealed under a key other than the active one again
    /// under the active one, each by the wrapped store's replacement from the bytes the pass read,
    /// every other column kept, its generation among them, so a refresh that claimed the row
    /// before the pass still writes. One another process changed in between is left for a later
    /// pass; one that does not open is counted and left.
    pub fn reseal_outbound_credentials(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        let mut after: Option<String> = None;
        loop {
            let page = self.inner.outbound_after(after.as_deref(), PAGE)?;
            let Some(last) = page.last() else {
                break;
            };
            let last = last.name.clone();
            for row in page {
                match self.reseal_record(
                    STORE_OUTBOUND_CREDENTIALS,
                    row.name.as_bytes(),
                    &row.secrets,
                )? {
                    Reseal::Current => {}
                    Reseal::Refused => resealed.refused += 1,
                    Reseal::Record(record) => {
                        resealed.count(self.inner.reseal_outbound(
                            &row.name,
                            &row.secrets,
                            &record,
                        )?);
                    }
                }
            }
            after = Some(last);
        }
        Ok(resealed)
    }
}

impl<S: OutboundCredentialStore> OutboundCredentialStore for Sealed<S> {
    fn provision_outbound(&self, name: &str, secrets: &[u8]) -> Result<u64, Failure> {
        let entry = self.digest_of(name);
        let sealed = self.seal_secrets(name, &entry, secrets)?;
        self.inner.provision_outbound(&entry, &sealed)
    }

    fn provision_outbound_first(&self, name: &str, secrets: &[u8]) -> Result<Option<u64>, Failure> {
        let entry = self.digest_of(name);
        let sealed = self.seal_secrets(name, &entry, secrets)?;
        self.inner.provision_outbound_first(&entry, &sealed)
    }

    fn outbound_credential(&self, name: &str) -> Result<Option<OutboundCredentialRow>, Failure> {
        let entry = self.digest_of(name);
        self.inner
            .outbound_credential(&entry)?
            .map(|row| self.opened_row(name, &entry, row))
            .transpose()
    }

    fn write_outbound(
        &self,
        name: &str,
        read: u64,
        write: &OutboundWrite,
    ) -> Result<OutboundWritten, Failure> {
        let entry = self.digest_of(name);
        let sealed = OutboundWrite {
            secrets: write
                .secrets
                .as_deref()
                .map(|secrets| self.seal_secrets(name, &entry, secrets))
                .transpose()?,
            expires_ms: write.expires_ms,
            claimed_until_ms: write.claimed_until_ms,
        };
        Ok(match self.inner.write_outbound(&entry, read, &sealed)? {
            OutboundWritten::Moved(row) => {
                OutboundWritten::Moved(self.opened_row(name, &entry, row)?)
            }
            written => written,
        })
    }

    fn remove_outbound(&self, name: &str) -> Result<bool, Failure> {
        self.inner.remove_outbound(&self.digest_of(name))
    }

    fn outbound_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OutboundCredentialRow>, Failure> {
        Ok(self
            .opened_rows()?
            .into_values()
            .filter(|row| after.is_none_or(|after| row.name.as_str() > after))
            .take(limit)
            .collect())
    }

    fn reseal_outbound(&self, name: &str, held: &[u8], secrets: &[u8]) -> Result<bool, Failure> {
        let entry = self.digest_of(name);
        let Some(row) = self.inner.outbound_credential(&entry)? else {
            return Ok(false);
        };
        if self.open_secrets(name, &entry, &row.secrets)?.as_slice() != held {
            return Ok(false);
        }
        let replacement = self.seal_secrets(name, &entry, secrets)?;
        self.inner
            .reseal_outbound(&entry, &row.secrets, &replacement)
    }
}
