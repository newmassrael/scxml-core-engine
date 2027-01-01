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

use sce_rust_crypto::blobs::{BlobError, Blobs, Declared, HandleKey, Leases};
use sce_rust_crypto::sealed::Sealed;
use sce_rust_mesh::checkpoint;
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_session_store::blob::{GrantPlace, Holder, HolderKind};
use sce_rust_session_store::{Address, BlobStore, SqliteStore};

use crate::sealed::SealedFile;
use crate::wire::{hex, Speaker};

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

/// Every reference within `value` that names something, whatever holds it.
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
        _ => {}
    }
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
        Value::Object(vec![
            ("handle".to_string(), Value::Text(given.handle)),
            ("size".to_string(), Value::Text(given.size.to_string())),
            ("sha256".to_string(), Value::Text(hex(&given.sha256))),
            (
                "media_type".to_string(),
                Value::Text("image/png".to_string()),
            ),
            ("name".to_string(), Value::Text("photo.png".to_string())),
        ])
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

    /// Red if a reference below a list or a record is passed over, or one that names nothing is
    /// counted.
    #[test]
    fn a_state_names_its_photos_wherever_they_stand() {
        let photo = |handle: &str, sha256: &str| {
            format!(r#"{{"handle":"{handle}","size":"1","sha256":"{sha256}","name":""}}"#)
        };
        let value = json::parse(&format!(
            r#"[{{"photo":{}}},{},{}]"#,
            photo("h1", "aa"),
            photo("h2", "bb"),
            photo("", "")
        ))
        .expect("a value");
        let mut found = BTreeSet::new();
        named_in(&value, &mut found);
        let handles: Vec<&str> = found.iter().map(|named| named.handle.as_str()).collect();
        assert_eq!(handles, ["h1", "h2"]);
        let data = format!(r#"{{"album":"a","photo":{}}}"#, photo("h1", "aa"));
        assert_eq!(Named::in_data(&data).expect("a photo").sha256, "aa");
    }
}
