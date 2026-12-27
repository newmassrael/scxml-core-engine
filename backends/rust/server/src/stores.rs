// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The store a server keeps everything in, opened once: one SQLite file, in the clear or sealed
//! under the keys of its own key ring, and a handle of it for each machine.

use std::path::Path;
use std::sync::Arc;

use sce_rust_crypto::keyring::Keyring;
use sce_rust_crypto::random::SystemRandom;
use sce_rust_crypto::sealed::{Sealed, SealingKeys};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_crypto::Zeroizing;
use sce_rust_mesh::pool::PoolStores;
use sce_rust_mesh::queues::Queues;
use sce_rust_session_store::{
    AuditStore, CredentialStore, ExchangeStore, JournalStore, KvStore, MembershipStore,
    OutboundCredentialStore, PublishingStore, QueueStore, SqliteStore,
};

use crate::configuration::KEY_BYTES;
use crate::exit::{self, Refusal};
#[cfg(feature = "failpoints")]
use crate::failpoints::{Failpoints, Watched};

/// What a machine's host and the server's doors keep in the store, over one machine's handle: the
/// journal among it, whose entries the host reads for a document that asks for them.
pub(crate) trait MachineStore:
    JournalStore + KvStore + AuditStore + CredentialStore + ExchangeStore + OutboundCredentialStore
{
}

impl<S> MachineStore for S where
    S: JournalStore
        + KvStore
        + AuditStore
        + CredentialStore
        + ExchangeStore
        + OutboundCredentialStore
{
}

/// What the pool of one machine is given of the store.
pub(crate) struct Pooled {
    /// Every part of a pool's store the server's keeps, over the machine's one handle: which of
    /// them the machine needs is the pool's to judge ([`PoolStores`]).
    pub(crate) stores: PoolStores,
    /// The same handle, for the doors that judge the machine's instances by it.
    pub(crate) members: Arc<dyn MembershipStore>,
}

impl Pooled {
    /// What either form of the store keeps, of `handle`.
    fn over<S>(handle: S, queues: &Arc<Queues>) -> Self
    where
        S: JournalStore + QueueStore + PublishingStore + 'static,
    {
        let handle = Arc::new(handle);
        Self {
            stores: PoolStores::of(Arc::clone(&handle))
                .members()
                .values()
                .queues(Arc::clone(queues))
                .journal()
                .into(),
            members: handle,
        }
    }
}

/// The key the store's keys are wrapped under, as every key ring over the store is given it.
type Wrapping = Zeroizing<[u8; KEY_BYTES]>;

/// The server's store.
pub(crate) struct Stores {
    file: SqliteStore,
    /// What every value of a sealed store is sealed under; `None` for one in the clear.
    sealing: Option<SealingKeys>,
    wrapping: Option<Wrapping>,
}

impl Stores {
    /// The store in the file at `path`, made when it is not there. With `sealed`, its sealing keys
    /// are read from the key ring in the file itself, wrapped under `wrapping`; the first server to
    /// open the file draws them, at `now_ms`.
    pub(crate) fn open(
        path: &Path,
        sealed: bool,
        wrapping: Option<Wrapping>,
        now_ms: u64,
    ) -> Result<Self, Refusal> {
        let file = SqliteStore::open(path).map_err(|failure| {
            Refusal::new(
                exit::IO_ERROR,
                format!("the store at {} did not open: {failure}", path.display()),
            )
        })?;
        let sealing = match (sealed, &wrapping) {
            (false, _) => None,
            (true, None) => {
                return Err(Refusal::new(
                    exit::CONFIG,
                    "a sealed store needs a key-encryption key",
                ))
            }
            (true, Some(wrapping)) => Some(
                SealingKeys::from_keyring(
                    &ring(Box::new(file.of_machine("")), wrapping),
                    now_ms,
                    &mut SystemRandom,
                )
                .map_err(|error| {
                    Refusal::new(
                        exit::CONFIG,
                        format!(
                            "the sealing keys of the store at {} were not read under \
                             the key-encryption key: {error}",
                            path.display()
                        ),
                    )
                })?,
            ),
        };
        Ok(Self {
            file,
            sealing,
            wrapping,
        })
    }

    /// The handle of what `machine`'s host keeps, and of what the doors share under the name of no
    /// machine.
    pub(crate) fn of(&self, machine: &str) -> Arc<dyn MachineStore> {
        let file = self.file.of_machine(machine);
        match &self.sealing {
            None => Arc::new(file),
            Some(keys) => Arc::new(Sealed::new(file, keys.clone())),
        }
    }

    /// What the pool of `machine` keeps its sessions in, joined to the store bindings of the server
    /// by `queues`.
    pub(crate) fn pooled(
        &self,
        machine: &str,
        queues: &Arc<Queues>,
        #[cfg(feature = "failpoints")] watched: Option<&Arc<Failpoints>>,
    ) -> Pooled {
        let file = self.file.of_machine(machine);
        match &self.sealing {
            None => {
                #[cfg(feature = "failpoints")]
                if let Some(points) = watched {
                    return Pooled::over(Watched::over(file, points), queues);
                }
                Pooled::over(file, queues)
            }
            Some(keys) => {
                let sealed = Sealed::new(file, keys.clone());
                #[cfg(feature = "failpoints")]
                if let Some(points) = watched {
                    return Pooled::over(Watched::over(sealed, points), queues);
                }
                Pooled::over(sealed, queues)
            }
        }
    }

    /// A key ring over the store, the keys of its rows sealed as every value is; `None` for a
    /// server given no key-encryption key.
    pub(crate) fn keyring(&self) -> Option<Keyring> {
        let wrapping = self.wrapping.as_ref()?;
        let file = self.file.of_machine("");
        Some(match &self.sealing {
            None => ring(Box::new(file), wrapping),
            Some(keys) => ring(Box::new(Sealed::new(file, keys.clone())), wrapping),
        })
    }
}

fn ring(keys: Box<dyn sce_rust_session_store::KeyStore>, wrapping: &Wrapping) -> Keyring {
    Keyring::new(keys, Box::new(KeyEncryptionKey::new(**wrapping)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Scratch;
    use sce_rust_crypto::keyring::Purpose;
    use sce_rust_mesh::pool::StorePart;
    use sce_rust_session_store::{KeyUse, SessionStore, Write};

    const NOW: u64 = 1_700_000_000_000;

    fn wrapping(byte: u8) -> Option<Wrapping> {
        Some(Zeroizing::new([byte; KEY_BYTES]))
    }

    /// What `machine`'s pool keeps its sessions in.
    fn of_pool(stores: &Stores, machine: &str) -> Arc<dyn MembershipStore> {
        stores
            .pooled(
                machine,
                &Queues::new(),
                #[cfg(feature = "failpoints")]
                None,
            )
            .members
    }

    /// One session of `machine` kept under a lease of its own.
    fn keep(store: &dyn SessionStore, key: &str, state: &[u8]) {
        let lease = store
            .acquire(key, "a", 60_000, NOW)
            .expect("a lease nobody holds");
        store
            .write(key, &Write::put(state, None, 0, lease.fence))
            .expect("a first write");
        store.release(key, lease.fence).expect("the lease held");
    }

    /// Two machines of one file keep an equal key apart, and a file opened again holds what was
    /// kept. Red if every machine is given one handle, so that a key of two machines is one session.
    #[test]
    fn each_machine_of_the_file_keeps_its_own_sessions() {
        let scratch = Scratch::new("stores-apart");
        for round in 0..2 {
            let stores = Stores::open(&scratch.path("s.db"), false, None, NOW).expect("a store");
            if round == 0 {
                keep(&*of_pool(&stores, "orders"), "k", b"order");
                keep(&*of_pool(&stores, "stock"), "k", b"units");
            }
            for (machine, state) in [("orders", &b"order"[..]), ("stock", &b"units"[..])] {
                let held = of_pool(&stores, machine).get("k").expect("a read");
                assert_eq!(held.expect("a session").state, state, "{machine}");
            }
        }
    }

    /// A machine's pool is given every part a machine may need, of a store left clear and of a
    /// sealed one. Red if either form leaves one out, and a machine that needs it is then refused
    /// when its server starts.
    #[test]
    fn a_pool_is_given_every_part_of_either_form_of_the_store() {
        let scratch = Scratch::new("stores-parts");
        for (file, sealed) in [("clear.db", false), ("sealed.db", true)] {
            let stores = Stores::open(&scratch.path(file), sealed, wrapping(7), NOW)
                .unwrap_or_else(|refusal| panic!("{file}: {refusal:?}"));
            let pooled = stores.pooled(
                "orders",
                &Queues::new(),
                #[cfg(feature = "failpoints")]
                None,
            );
            for part in StorePart::EVERY {
                assert!(pooled.stores.keeps(part), "{file} is given no {part:?}");
            }
        }
    }

    /// A sealed store opens under its key-encryption key alone, its file holds no value in the
    /// clear, and its key ring keeps a key the store opened again still serves. Red if the ring is
    /// not over the sealed store's own file.
    #[test]
    fn a_sealed_store_opens_under_its_key_alone() {
        let scratch = Scratch::new("stores-sealed");
        let path = scratch.path("s.db");
        let id = {
            let stores = Stores::open(&path, true, wrapping(7), NOW).expect("a sealed store");
            keep(
                &*of_pool(&stores, "orders"),
                "a-key-in-the-clear",
                b"a-state-in-the-clear",
            );
            stores
                .keyring()
                .expect("a key ring")
                .generate(KeyUse::Sign, "a label", "first", NOW, &mut SystemRandom)
                .expect("a key")
        };
        for entry in std::fs::read_dir(scratch.directory()).expect("the scratch directory") {
            let held = std::fs::read(entry.expect("a file").path()).expect("its bytes");
            for clear in [&b"a-key-in-the-clear"[..], &b"a-state-in-the-clear"[..]] {
                assert!(
                    !held.windows(clear.len()).any(|window| window == clear),
                    "the file holds {clear:?}"
                );
            }
        }
        let refused = Stores::open(&path, true, wrapping(8), NOW)
            .err()
            .expect("another key opens nothing");
        assert_eq!(refused.status(), exit::CONFIG);
        let again = Stores::open(&path, true, wrapping(7), NOW).expect("the store again");
        let held = of_pool(&again, "orders")
            .get("a-key-in-the-clear")
            .expect("a read");
        assert_eq!(held.expect("a session").state, b"a-state-in-the-clear");
        again
            .keyring()
            .expect("a key ring")
            .key(&id, Purpose::Sign)
            .expect("the key made before");
        assert_eq!(
            Stores::open(&path, true, None, NOW)
                .err()
                .expect("no key opens nothing")
                .status(),
            exit::CONFIG
        );
    }
}
