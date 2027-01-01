// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a scenario knows of the machines that hand photos on (tests/server/deployments/album, whose
//! documents are tests/server/documents/album.scxml and frame.scxml), and the photos themselves: the
//! blobs of the sealed store those machines are served from, written and read beside them
//! (docs/adr/0153).
//!
//! An instance asks an album for one act on a photo ([`ACT`]), or to be told of one ([`LOOK`]). It
//! names the photo by the handle it was given for its upload, which [`Photos::upload`] makes as the
//! client's own route does.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sce_rust_crypto::blobs::{BlobError, Blobs, Declared, HandleKey, Leases, Reference};
use sce_rust_crypto::sealed::Sealed;
use sce_rust_crypto::secret_file;
use sce_rust_mesh::checkpoint;
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::record_cbor;
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_session_store::blob::{journal_entry, GrantPlace, Holder, HolderKind};
use sce_rust_session_store::{
    Address, BlobStore, JournalStore, Queue, QueueStore, SessionStore, SqliteStore,
};

use crate::scratch::Scratch;
use crate::sealed::SealedFile;
use crate::servers::album::program::frame_mesh_peers::MACHINE as FRAME_MACHINE;
use crate::wire::{self, hex, unhex, Speaker};

/// The machines, as the deployment names them.
pub const ALBUMS: &str = "albums";
pub const FRAMES: &str = "frames";

/// The request for an act of an album, and its answer, which names no photo.
pub const ACT: &str = "service.request.album";
pub const ACTED: &str = "service.response.album";
/// The request to be told of a photo, and its answer, which names it.
pub const LOOK: &str = "service.request.look";
pub const LOOKED: &str = "service.response.look";
/// What the act `remind` sends a second later.
pub const REMINDED: &str = "reminded.photo";
/// The value an album publishes, of its photo `show` gives it.
pub const COVER: &str = "cover";

/// The id of the key the server signs what it tells an instance of `viewer` with, its seed, and the
/// file beside the configuration that holds it.
pub const DOOR: &str = "album-door";
pub const DOOR_SEED: [u8; 32] = [0x51; 32];
const DOOR_FILE: &str = "door.key";

/// Write that key in `scratch`, and answer the member of the server's configuration that names it
/// ([`crate::process::ServerOptions::members`]).
pub fn door_in(scratch: &Scratch) -> (&'static str, String) {
    secret_file::create(&scratch.path().join(DOOR_FILE), DOOR_FILE, &DOOR_SEED)
        .unwrap_or_else(|error| panic!("{error}"));
    let keys = format!(r#"{{"signing": {{"{DOOR}": {{"file": "{DOOR_FILE}"}}}}}}"#);
    ("keys", keys)
}

/// The most bytes a photo of the documents holds.
const PHOTO_BYTES: u64 = 1_000;

/// An instance that asks an album over the durable binding.
pub const PHONE: Speaker = Speaker {
    machine: "phone",
    instance: Some("a1"),
};

/// The name the server knows the instance `speaker` by.
pub fn name_of(speaker: Speaker) -> String {
    match speaker.instance {
        Some(instance) => format!("{}/{instance}", speaker.machine),
        None => speaker.machine.to_string(),
    }
}

/// The data of [`ACT`]: `act` of `album`, with a photo, the frame it is for and a text.
pub fn act_data(
    album: &str,
    act: &str,
    photo: Option<&Value>,
    frame: &str,
    handle: &str,
) -> String {
    json::write(&Value::Object(vec![
        ("album".to_string(), Value::Text(album.to_string())),
        ("act".to_string(), Value::Text(act.to_string())),
        ("photo".to_string(), photo.cloned().unwrap_or(Value::Null)),
        ("frame".to_string(), Value::Text(frame.to_string())),
        ("handle".to_string(), Value::Text(handle.to_string())),
    ]))
}

/// The data of [`LOOK`].
pub fn look_data(album: &str, photo: &Value) -> String {
    json::write(&Value::Object(vec![
        ("album".to_string(), Value::Text(album.to_string())),
        ("photo".to_string(), photo.clone()),
    ]))
}

/// A reference to a blob as a state or an event holds it: the handle it is asked for by, and the
/// address it says, in hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Named {
    pub handle: String,
    pub sha256: String,
}

impl Named {
    /// The reference `value` is, or `None` for a value that is none.
    pub fn of(value: &Value) -> Option<Named> {
        match (value.member("handle"), value.member("sha256")) {
            (Some(Value::Text(handle)), Some(Value::Text(sha256))) => Some(Named {
                handle: handle.clone(),
                sha256: sha256.clone(),
            }),
            _ => None,
        }
    }

    /// The reference the member `photo` of the payload `data` is.
    pub fn in_data(data: &str) -> Option<Named> {
        Named::of(json::parse(data).ok()?.member("photo")?)
    }
}

/// The blob a client was granted for its upload, as it hands it to a machine.
pub fn photo_of(given: &Reference) -> Value {
    Value::Object(vec![
        ("handle".to_string(), Value::Text(given.handle.clone())),
        ("size".to_string(), Value::Text(given.size.to_string())),
        ("sha256".to_string(), Value::Text(hex(&given.sha256))),
        (
            "media_type".to_string(),
            Value::Text("image/png".to_string()),
        ),
        ("name".to_string(), Value::Text("photo.png".to_string())),
    ])
}

/// Every reference within `value` that names something, whatever holds it, a text that is JSON or
/// the digits of an envelope among it.
fn named_in(value: &Value, found: &mut BTreeSet<Named>) {
    if let Some(named) = Named::of(value) {
        if !named.sha256.is_empty() {
            found.insert(named);
        }
        return;
    }
    match value {
        Value::Array(items) => items.iter().for_each(|item| named_in(item, found)),
        Value::Object(members) => members.iter().for_each(|(_, value)| named_in(value, found)),
        Value::Text(text) => {
            let data = match unhex(text).and_then(wire::read) {
                Some(envelope) => envelope.data,
                None => text.clone(),
            };
            if let (true, Ok(data)) = (data.starts_with('{'), json::parse(&data)) {
                named_in(&data, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// What holds a blob, as a scenario works it out from what the store keeps: the kind of holder, and
/// which one where the scenario can name it.
pub type Holding = (HolderKind, String);

/// The blobs a store keeps, by their digests, each with what holds it.
pub type Held = BTreeMap<String, BTreeSet<Holding>>;

/// The references the answers `checkpoint` keeps for requests that come again name.
fn replies_in(checkpoint: &Value, found: &mut BTreeSet<Named>) {
    match checkpoint {
        Value::Array(items) => items.iter().for_each(|item| replies_in(item, found)),
        Value::Object(members) => {
            for (name, value) in members {
                if name == "reply" {
                    named_in(value, found);
                } else {
                    replies_in(value, found);
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Text(_) => {}
    }
}

/// The record of a fact of an album's journal, as the frames that follow it read one.
fn noted_record() -> &'static str {
    let sessions = FRAME_MACHINE.sessions.as_ref();
    let [noted] = sessions.expect("the frames are pooled").follows.entries else {
        panic!("the frames follow one event");
    };
    noted.record
}

/// The references the variables of `state` hold, by the name of each.
pub fn held_by(state: &SavedState) -> BTreeMap<String, BTreeSet<Named>> {
    state
        .variables
        .iter()
        .filter_map(|(name, value)| {
            let mut found = BTreeSet::new();
            named_in(value, &mut found);
            (!found.is_empty()).then(|| (name.clone(), found))
        })
        .collect()
}

/// The photos of a sealed store, opened beside the machines that are served from it.
pub struct Photos {
    store: SealedFile,
    handles: HandleKey,
}

impl Photos {
    /// Those of the store at `path`, made when it is not there.
    pub fn open(path: &Path) -> Result<Photos, String> {
        let store = SealedFile::open(path)?;
        let handles = store.handles()?;
        Ok(Photos { store, handles })
    }

    /// The handle of the machine `machine` on the store.
    pub fn of(&self, machine: &str) -> Sealed<SqliteStore> {
        self.store.of(machine)
    }

    /// What makes the handles of the store's blobs.
    pub fn handles(&self) -> &HandleKey {
        &self.handles
    }

    fn blobs(&self, grant_ms: u64) -> Blobs<Sealed<SqliteStore>> {
        let leases = Leases {
            upload_ms: 60_000,
            grant_ms,
        };
        Blobs::new(self.of(""), self.handles.clone(), leases)
    }

    /// Upload `bytes` for the client `client`, who has them for `grant_ms` from `now_ms`, and answer
    /// the reference it is given, as it hands it to a machine.
    pub fn upload(&self, client: &str, bytes: &[u8], grant_ms: u64, now_ms: u64) -> Value {
        let blobs = self.blobs(grant_ms);
        let holder = Holder {
            kind: HolderKind::Client,
            id: client,
        };
        let given = blobs
            .upload(holder, PHOTO_BYTES, now_ms)
            .and_then(|mut upload| {
                upload.write(bytes, now_ms)?;
                upload.finish(Declared::default(), None, now_ms)
            })
            .unwrap_or_else(|error| panic!("a photo of {client} is not taken: {error}"));
        photo_of(&given)
    }

    /// The bytes the holder `holder` reads by `handle` at `now_ms`.
    pub fn read(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Vec<u8>, BlobError> {
        let blobs = self.blobs(0);
        let mut reader = blobs.open(holder, handle, now_ms)?;
        let mut bytes = Vec::new();
        while let Some(chunk) = reader.next_chunk()? {
            bytes.extend(chunk);
        }
        Ok(bytes)
    }

    /// The client `client` lets go of every blob it has.
    pub fn let_go(&self, client: &str) {
        let holder = Holder {
            kind: HolderKind::Client,
            id: client,
        };
        self.blobs(0)
            .release_all(holder)
            .unwrap_or_else(|error| panic!("{client} lets go of nothing: {error}"));
    }

    /// Delete what nobody holds at `now_ms`.
    pub fn sweep(&self, now_ms: u64) {
        while self
            .blobs(0)
            .sweep(now_ms, 64)
            .unwrap_or_else(|error| panic!("the blobs are not swept: {error}"))
        {}
    }

    /// Every grant of the store, by the address of the blob it is of.
    pub fn grants(&self) -> BTreeMap<Address, BTreeSet<GrantPlace>> {
        let store = self.of("");
        let mut grants: BTreeMap<Address, BTreeSet<GrantPlace>> = BTreeMap::new();
        let mut after: Option<GrantPlace> = None;
        loop {
            let page = store
                .blob_grants_after(after.as_ref(), 64)
                .unwrap_or_else(|failure| panic!("the grants do not read: {failure}"));
            let Some(last) = page.last() else {
                return grants;
            };
            after = Some(last.place.clone());
            for row in page {
                grants.entry(row.address).or_default().insert(row.place);
            }
        }
    }

    /// How many blobs the store keeps, whoever holds them.
    pub fn count(&self) -> usize {
        let store = self.of("");
        let (mut count, mut after) = (0, None);
        loop {
            let page = store
                .blobs_after(after, 64)
                .unwrap_or_else(|failure| panic!("the blobs do not read: {failure}"));
            let Some(last) = page.last() else {
                return count;
            };
            after = Some(last.blob);
            count += page.len();
        }
    }

    /// Whether nothing is on its way in the store: no envelope waits in the queue to the frames, and
    /// none of `albums` has a send that waits or a child. A store that cannot be read has something
    /// on its way as far as this says.
    pub fn at_rest(&self, albums: &[String]) -> bool {
        let store = self.of(ALBUMS);
        let queue = Queue {
            sender: ALBUMS,
            receiver: FRAMES,
        };
        store.queue_depth(queue).is_ok_and(|depth| depth == 0)
            && albums.iter().all(|key| {
                checkpoint::load(&store, key).is_ok_and(|album| {
                    album.is_none_or(|album| {
                        let state = album.checkpoint.state;
                        state.pending.is_empty() && state.invokes.ids().is_empty()
                    })
                })
            })
    }

    /// What holds each blob that something the store keeps names: read from the checkpoints of the
    /// albums `albums` and the frames `frames`, the outbox of `client` and the journal, and not
    /// from the store's own account of it ([`Self::held`]). A reference anywhere a store at rest
    /// keeps none is an error.
    pub fn named(
        &self,
        albums: &[String],
        frames: &[String],
        client: &str,
    ) -> Result<Held, String> {
        let mut held = Held::new();
        let mut hold = |named: Named, kind: HolderKind, holder: &str| {
            let holders = held.entry(named.sha256).or_default();
            holders.insert((kind, holder.to_string()));
        };
        let sessions = albums.iter().map(|key| (ALBUMS, key));
        for (machine, key) in sessions.chain(frames.iter().map(|key| (FRAMES, key))) {
            let loaded = checkpoint::load(&self.of(machine), key);
            let Some(loaded) = loaded.map_err(|error| error.to_string())? else {
                continue;
            };
            let mut checkpoint = loaded.checkpoint;
            let session = checkpoint.state.session_id.clone();
            for (variable, photos) in held_by(&checkpoint.state) {
                for named in photos {
                    if variable == COVER {
                        hold(named.clone(), HolderKind::ChangelogRow, "");
                    }
                    hold(named, HolderKind::Session, &session);
                }
            }
            checkpoint.state.variables.clear();
            let rest = json::parse(&checkpoint.to_json()).map_err(|error| error.to_string())?;
            let mut records = BTreeSet::new();
            replies_in(&rest, &mut records);
            let mut elsewhere = BTreeSet::new();
            named_in(&rest, &mut elsewhere);
            if records != elsewhere {
                return Err(format!(
                    "{machine} {key} names photos where a session at rest names none: {elsewhere:?}"
                ));
            }
            for named in records {
                hold(named, HolderKind::Completion, &session);
            }
        }
        let store = self.of(ALBUMS);
        let outbox = store.outbox(client).map_err(|error| error.to_string())?;
        for entry in outbox.into_iter().flat_map(|outbox| outbox.entries) {
            let envelope = wire::read(entry.envelope).ok_or("an entry is no envelope")?;
            if let Some(named) = Named::in_data(&envelope.data) {
                hold(named, HolderKind::OutboxEnvelope, "");
            }
        }
        let mut after = 0;
        loop {
            let page = store.after(after, 512).map_err(|error| error.to_string())?;
            let Some(last) = page.entries.last() else {
                return Ok(held);
            };
            after = last.position;
            for entry in page.entries {
                let fact = record_cbor::decode(&entry.data, noted_record())
                    .map_err(|refusal| format!("the entry at {}: {refusal:?}", entry.position))?;
                if let Some(named) = Named::in_data(&fact) {
                    hold(
                        named,
                        HolderKind::JournalEntry,
                        &journal_entry(entry.position),
                    );
                }
            }
        }
    }

    /// What holds each blob, as the store's grants say it: each holder by its name, but one the
    /// store named for itself and the journal does not number.
    pub fn held(&self) -> Held {
        let grants = self.grants().into_iter();
        grants
            .map(|(address, places)| {
                let places = places.into_iter().map(|place| match place.kind {
                    HolderKind::OutboxEnvelope | HolderKind::ChangelogRow => {
                        (place.kind, String::new())
                    }
                    kind => (kind, place.holder),
                });
                (hex(&address), places.collect())
            })
            .collect()
    }

    /// What the store keeps of the session `key` of `machine`, or `None` for no such session.
    pub fn state(&self, machine: &str, key: &str) -> Option<SavedState> {
        checkpoint::load(&self.of(machine), key)
            .unwrap_or_else(|error| panic!("{machine} {key} does not read: {error}"))
            .map(|loaded| loaded.checkpoint.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red if a reference below a list, a record or a text of JSON is passed over, or one that
    /// names nothing is counted.
    #[test]
    fn a_state_names_its_photos_wherever_they_stand() {
        let photo = |handle: &str, sha256: &str| {
            format!(r#"{{"handle":"{handle}","size":"1","sha256":"{sha256}","name":""}}"#)
        };
        let value = json::parse(&format!(
            r#"[{{"photo":{}}},{},{},{}]"#,
            photo("h1", "aa"),
            photo("h2", "bb"),
            photo("", ""),
            json::quote(&look_data(
                "a",
                &json::parse(&photo("h3", "cc")).expect("a photo")
            ))
        ))
        .expect("a value");
        let mut found = BTreeSet::new();
        named_in(&value, &mut found);
        let handles: Vec<&str> = found.iter().map(|named| named.handle.as_str()).collect();
        assert_eq!(handles, ["h1", "h2", "h3"]);
        let data = format!(r#"{{"album":"a","photo":{}}}"#, photo("h1", "aa"));
        assert_eq!(Named::in_data(&data).expect("a photo").sha256, "aa");
    }
}
