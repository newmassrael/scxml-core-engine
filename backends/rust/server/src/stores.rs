// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The store a server keeps everything in, opened once: one SQLite file, in the clear or sealed
//! under the keys of its own key ring, and a handle of it for each machine.

use std::path::Path;
use std::sync::Arc;

use sce_rust_crypto::blobs::{Blobs, HandleKey, Leases};
use sce_rust_crypto::keyring::Keyring;
use sce_rust_crypto::random::SystemRandom;
use sce_rust_crypto::sealed::{Sealed, SealingKeys};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_crypto::Zeroizing;
use sce_rust_host_features::HostBlobs;
use sce_rust_mesh::https::principal::AddressKey;
use sce_rust_mesh::pool::PoolStores;
use sce_rust_mesh::queues::Queues;
use sce_rust_runtime::saved_state::BlobPlaces;
use sce_rust_session_store::{
    AuditStore, BlobStore, CredentialStore, ExchangeStore, Failure, JournalStore, KvStore,
    MembershipStore, OutboundCredentialStore, PublishingStore, QueueStore, RevokedMember,
    Settlement, Settling, SqliteStore,
};

use crate::configuration::KEY_BYTES;
use crate::exit::{self, Refusal};
#[cfg(feature = "failpoints")]
use crate::failpoints::{Failpoints, Watched};

/// What a machine's host and the server's doors keep in the store, over one machine's handle: the
/// journal among it, whose entries the host reads for a document that asks for them, and the blobs
/// its operations make and read.
pub(crate) trait MachineStore:
    JournalStore
    + KvStore
    + AuditStore
    + CredentialStore
    + ExchangeStore
    + OutboundCredentialStore
    + BlobStore
{
}

impl<S> MachineStore for S where
    S: JournalStore
        + KvStore
        + AuditStore
        + CredentialStore
        + ExchangeStore
        + OutboundCredentialStore
        + BlobStore
{
}

/// What the pool of one machine is given of the store.
pub(crate) struct Pooled {
    /// Every part of a pool's store the server's keeps, over the machine's one handle: which of
    /// them the machine needs is the pool's to judge ([`PoolStores`]).
    pub(crate) stores: PoolStores,
    /// The same handle, for the doors that judge the machine's instances by it.
    pub(crate) members: Arc<dyn MembershipStore>,
    /// The same handle and what makes the handles of its blobs, for the doors whose clients upload
    /// and download them; `None` for a machine that holds references to none.
    pub(crate) blobs: Option<(Arc<dyn BlobStore>, HandleKey)>,
}

impl Pooled {
    /// What either form of the store keeps, of `handle`.
    fn over<S>(handle: S, queues: &Arc<Queues>, handles: Option<HandleKey>) -> Self
    where
        S: JournalStore + QueueStore + PublishingStore + BlobStore + 'static,
    {
        let handle = Arc::new(handle);
        let kept = PoolStores::of(Arc::clone(&handle))
            .members()
            .values()
            .queues(Arc::clone(queues))
            .journal();
        let kept = match &handles {
            Some(handles) => kept.blobs(Arc::new(handles.clone())),
            None => kept,
        };
        Self {
            stores: kept.into(),
            blobs: handles.map(|handles| (Arc::clone(&handle) as Arc<dyn BlobStore>, handles)),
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

    /// Hold every server over the store to the values `settling` brings, all of them or none
    /// ([`MembershipStore::settle`]). Asked of no machine's handle: a value is settled for as many
    /// machines as it names.
    pub(crate) fn settle(&self, settling: &[Settling<'_>]) -> Result<Settlement, Failure> {
        let file = self.file.of_machine("");
        match &self.sealing {
            None => file.settle(settling),
            Some(keys) => Sealed::new(file, keys.clone()).settle(settling),
        }
    }

    /// What the address of an instance says a person by, under the secret the store keeps, and the
    /// members the first one ended ([`AddressKey::keep`]). Asked of no machine's handle: an address
    /// a session of one machine gives another in what it sends is read by one key.
    pub(crate) fn address_key(&self) -> Result<(AddressKey, Vec<RevokedMember>), Failure> {
        let file = self.file.of_machine("");
        match &self.sealing {
            None => AddressKey::keep(&file, &mut SystemRandom),
            Some(keys) => AddressKey::keep(&Sealed::new(file, keys.clone()), &mut SystemRandom),
        }
    }

    /// What makes the handles of the blobs the store keeps (docs/adr/0153, D3), the key drawn into
    /// the key ring at `now_ms` where it holds none. A server given no key-encryption key has no ring
    /// to keep one in, and serves no machine that holds references to blobs.
    fn blob_handles(&self, machine: &str, now_ms: u64) -> Result<HandleKey, Refusal> {
        let ring = self.keyring().ok_or_else(|| {
            Refusal::new(
                exit::CONFIG,
                format!(
                    "{machine} holds references to blobs, whose handles are made under a key of the \
                     key ring: the server needs a key-encryption key"
                ),
            )
        })?;
        HandleKey::from_keyring(&ring, now_ms, &mut SystemRandom).map_err(|error| {
            Refusal::new(
                exit::CONFIG,
                format!("the key of the handles of blobs was not read: {error}"),
            )
        })
    }

    /// The blobs the host of `machine` makes and reads for its sessions, read at `now_ms`, each by
    /// the handle the machine's pool gives it. What an operation uploads is kept for `upload_ms`
    /// past the last chunk of it that came, unless the operation ends before.
    pub(crate) fn host_blobs(
        &self,
        machine: &str,
        upload_ms: u64,
        now_ms: u64,
    ) -> Result<Arc<HostBlobs>, Refusal> {
        let leases = Leases {
            upload_ms,
            // Of a client's grant, which a door gives and no host does.
            grant_ms: 0,
        };
        let store: Arc<dyn BlobStore> = self.of(machine);
        let handles = self.blob_handles(machine, now_ms)?;
        Ok(Arc::new(Blobs::new(store, handles, leases)))
    }

    /// What the pool of `machine`, whose sessions hold references to blobs at `places`, keeps its
    /// sessions in at `now_ms`, joined to the store bindings of the server by `queues`.
    pub(crate) fn pooled(
        &self,
        machine: &str,
        places: &BlobPlaces,
        queues: &Arc<Queues>,
        now_ms: u64,
        #[cfg(feature = "failpoints")] watched: Option<&Arc<Failpoints>>,
    ) -> Result<Pooled, Refusal> {
        let handles = places
            .any()
            .then(|| self.blob_handles(machine, now_ms))
            .transpose()?;
        let file = self.file.of_machine(machine);
        Ok(match &self.sealing {
            None => {
                #[cfg(feature = "failpoints")]
                if let Some(points) = watched {
                    return Ok(Pooled::over(Watched::over(file, points), queues, handles));
                }
                Pooled::over(file, queues, handles)
            }
            Some(keys) => {
                let sealed = Sealed::new(file, keys.clone());
                #[cfg(feature = "failpoints")]
                if let Some(points) = watched {
                    return Ok(Pooled::over(Watched::over(sealed, points), queues, handles));
                }
                Pooled::over(sealed, queues, handles)
            }
        })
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
    use sce_rust_runtime::saved_state::BlobPlace;
    use sce_rust_session_store::blob::{BlobHandles as _, Holder, HolderKind};
    use sce_rust_session_store::{
        Changes, Fact, FactData, Journal, KeyUse, Person, SessionStore, Terms, Write,
    };

    const NOW: u64 = 1_700_000_000_000;

    fn wrapping(byte: u8) -> Option<Wrapping> {
        Some(Zeroizing::new([byte; KEY_BYTES]))
    }

    /// Where a machine whose one variable is a reference to a blob holds it.
    const PICTURED: BlobPlaces = BlobPlaces {
        variables: &[BlobPlace {
            of: "picture",
            path: &[],
        }],
        events: &[],
        requests: &[],
        children: &[],
    };

    /// What the pool of `machine`, which holds references to blobs at `places`, is given.
    fn pooled(stores: &Stores, machine: &str, places: &BlobPlaces) -> Result<Pooled, Refusal> {
        stores.pooled(
            machine,
            places,
            &Queues::new(),
            NOW,
            #[cfg(feature = "failpoints")]
            None,
        )
    }

    /// What `machine`'s pool keeps its sessions in.
    fn of_pool(stores: &Stores, machine: &str) -> Arc<dyn MembershipStore> {
        pooled(stores, machine, &BlobPlaces::NONE)
            .unwrap_or_else(|refusal| panic!("{machine}: {refusal:?}"))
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

    /// A session of the machine "orders" that said one fact, and is removed again.
    fn say_and_end(store: &dyn SessionStore) {
        let lease = store
            .acquire("k", "a", 60_000, NOW)
            .expect("a lease nobody holds");
        let facts = [Fact {
            schema: "said",
            revision: 1,
            data: FactData::Bytes(b"one"),
            valid_ms: None,
            actor: None,
            read: &[],
            blobs: &[],
        }];
        let said = Write {
            journal: Some(Journal {
                machine: "orders",
                facts: &facts,
            }),
            ..Write::put(b"order", None, 0, lease.fence)
        };
        let written = store.write("k", &said).expect("a write that says a fact");
        store
            .write("k", &Write::delete(written.version, lease.fence))
            .expect("the session is removed");
        store.release("k", lease.fence).expect("the lease held");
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
            let pooled = pooled(&stores, "orders", &PICTURED)
                .unwrap_or_else(|refusal| panic!("{file}: {refusal:?}"));
            for part in StorePart::EVERY {
                assert!(pooled.stores.keeps(part), "{file} is given no {part:?}");
            }
        }
    }

    /// docs/adr/0153, D3: a machine that holds references to blobs is served by a server whose key
    /// ring keeps the key their handles are made under, and refused by one that holds no ring; one
    /// that holds none is served by either, and draws no key. Red if a pool is made whose handles
    /// another start of the server does not make, or if every server needs a ring.
    #[test]
    fn a_machine_that_holds_blobs_needs_a_key_ring() {
        let scratch = Scratch::new("stores-blobs");
        let stores = Stores::open(&scratch.path("clear.db"), false, None, NOW)
            .unwrap_or_else(|refusal| panic!("{refusal:?}"));
        let refused = pooled(&stores, "albums", &PICTURED).err().expect("no ring");
        assert_eq!(refused.status(), exit::CONFIG);
        let served = pooled(&stores, "orders", &BlobPlaces::NONE).expect("needs no ring");
        assert!(!served.stores.keeps(StorePart::Blobs));
        assert!(served.blobs.is_none());

        let holder = Holder {
            kind: HolderKind::Session,
            id: "s1",
        };
        let handle = |stores: &Stores| {
            stores
                .blob_handles("albums", NOW)
                .unwrap_or_else(|refusal| panic!("{refusal:?}"))
                .handle(holder, &[7; 32])
        };
        let ringed = |file: &str| {
            Stores::open(&scratch.path(file), false, wrapping(7), NOW)
                .unwrap_or_else(|refusal| panic!("{refusal:?}"))
        };
        assert_eq!(handle(&ringed("ring.db")), handle(&ringed("ring.db")));
        assert_ne!(handle(&ringed("ring.db")), handle(&ringed("other.db")));
    }

    /// docs/adr/0116, the amendment of 2026-12-27: a store of either form is held to a value once a
    /// machine it is settled for said a fact, whose session is gone, and to none before. Red if a
    /// sealed store is asked past what seals it: its journal is kept under a digest of the machine's
    /// name, so the fact is not found and every start may bring another value.
    #[test]
    fn a_store_of_either_form_is_held_to_the_value_a_fact_was_said_under() {
        let scratch = Scratch::new("stores-settled");
        for (file, sealed) in [("clear.db", false), ("sealed.db", true)] {
            let stores = Stores::open(&scratch.path(file), sealed, wrapping(7), NOW)
                .unwrap_or_else(|refusal| panic!("{file}: {refusal:?}"));
            let bring = |value| {
                stores
                    .settle(&[Settling {
                        name: "a-value",
                        value,
                        machines: &["orders"],
                        changes: Changes::OnPurpose { replaces: None },
                    }])
                    .unwrap_or_else(|failure| panic!("{file}: {failure}"))
            };
            let kept = Settlement::Kept { ended: Vec::new() };
            assert_eq!(bring("first"), kept, "{file}");
            assert_eq!(bring("second"), kept, "{file} holds no fact yet");
            say_and_end(&*of_pool(&stores, "orders"));
            assert_eq!(
                bring("third"),
                Settlement::Refused {
                    name: "a-value".to_string(),
                    held: "second".to_string(),
                },
                "{file}"
            );
            assert_eq!(bring("second"), kept, "{file}");
        }
    }

    /// docs/adr/0116, the amendment of 2026-12-28: the first start draws the secret the addresses
    /// are made under and ends who stood before, and each later one, another process's too, makes
    /// the same tag and ends nobody. Red if a start draws one of its own: no address a session kept
    /// reaches whom it was given for once the server started again.
    #[test]
    fn every_start_over_a_store_makes_the_tags_of_the_first() {
        let alice = Person {
            issuer: "https://id.example".to_string(),
            subject: "alice".to_string(),
            proved_ms: NOW,
            method: "pwd".to_string(),
        };
        let scratch = Scratch::new("stores-addresses");
        for (file, sealed) in [("clear.db", false), ("sealed.db", true)] {
            let start = || {
                Stores::open(&scratch.path(file), sealed, wrapping(7), NOW)
                    .unwrap_or_else(|refusal| panic!("{file}: {refusal:?}"))
            };
            let stores = start();
            let members = of_pool(&stores, "orders");
            let terms = Terms {
                lease_ms: 60_000,
                provisional_ms: 60_000,
                max_members: 1,
                proof_required: false,
            };
            let offered = members
                .offer("phone/a1", "n1", terms.provisional_ms, NOW)
                .expect("a join");
            members
                .admit("phone/a1", offered.incarnation, 1, terms, NOW)
                .expect("a confirmation");
            let (first, ended) = stores.address_key().expect("a key");
            assert_eq!(ended.len(), 1, "{file}: who stood before");
            let (again, ended) = start().address_key().expect("a key");
            assert_eq!(ended.len(), 0, "{file}: a later start ends nobody");
            assert_eq!(
                first.tag("phone", "a1", &alice),
                again.tag("phone", "a1", &alice),
                "{file}"
            );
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
