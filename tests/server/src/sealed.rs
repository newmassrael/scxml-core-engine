// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A sealed store as a scenario meets it: the key its server wraps its keys under, written where the
//! configuration names it, and what opens the store the server kept, to read it back.

use std::path::Path;

use sce_rust_crypto::blobs::HandleKey;
use sce_rust_crypto::keyring::Keyring;
use sce_rust_crypto::random::SystemRandom;
use sce_rust_crypto::sealed::{Sealed, SealingKeys};
use sce_rust_crypto::secret_file;
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_session_store::SqliteStore;

use crate::clock::wall_ms;
use crate::scratch::Scratch;

/// The key the keys of a scenario's server are wrapped under.
const WRAPPING: [u8; 32] = [0x4b; 32];
/// The file that holds it, beside the configuration that names it.
const WRAPPING_FILE: &str = "wrapping.key";

/// Write the key in `scratch`, and answer the member of the server's configuration that names it
/// ([`crate::process::ServerOptions::members`]).
pub fn wrapped_in(scratch: &Scratch) -> (&'static str, String) {
    secret_file::create(
        &scratch.path().join(WRAPPING_FILE),
        WRAPPING_FILE,
        &WRAPPING,
    )
    .unwrap_or_else(|error| panic!("{error}"));
    (
        "key_encryption_key",
        format!(r#"{{"file": "{WRAPPING_FILE}"}}"#),
    )
}

/// The store a server kept sealed, opened by the key [`wrapped_in`] wrote for it.
pub struct SealedFile {
    file: SqliteStore,
    keys: SealingKeys,
}

impl SealedFile {
    /// The store at `path`, which a server opened before.
    pub fn open(path: &Path) -> Result<SealedFile, String> {
        let file = SqliteStore::open(path).map_err(|failure| failure.to_string())?;
        let ring = Keyring::new(
            Box::new(file.of_machine("")),
            Box::new(KeyEncryptionKey::new(WRAPPING)),
        );
        let keys = SealingKeys::from_keyring(&ring, wall_ms(), &mut SystemRandom)
            .map_err(|error| error.to_string())?;
        Ok(SealedFile { file, keys })
    }

    /// What makes the handles of the blobs the store keeps, as a server of it makes them
    /// (docs/adr/0153, D3), drawn when it holds none.
    pub fn handles(&self) -> Result<HandleKey, String> {
        let ring = Keyring::new(
            Box::new(self.of("")),
            Box::new(KeyEncryptionKey::new(WRAPPING)),
        );
        HandleKey::from_keyring(&ring, wall_ms(), &mut SystemRandom)
            .map_err(|error| error.to_string())
    }

    /// The handle of the machine `machine` on it.
    pub fn of(&self, machine: &str) -> Sealed<SqliteStore> {
        Sealed::new(self.file.of_machine(machine), self.keys.clone())
    }
}
