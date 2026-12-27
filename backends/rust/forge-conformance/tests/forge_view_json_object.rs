// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! JSON objects of no schema in a maintained view (docs/adr/0163, "Amendment
//! (2026-12-27)"), compiled and run.
//!
//! `build.rs` Step 11 generates two views of `sce-build/tests/fixtures/view/` whose
//! tables hold records that carry such objects: `asset_list`, a selection in order,
//! and `asset_owners`, a left join, a group and a nest. After every change the value
//! the circuit keeps has the bytes of the value the reference evaluator computes from
//! the whole tables. A row whose object says another thing, in any member, is a
//! changed row of the view, and one whose object is spelled another way is not.
//!
//! `asset_desk` is a machine that keeps such records in a map and holds
//! `asset_list` of it: the objects reach the view's value through an event, the map
//! and the circuit, and again after the machine was saved and restored.

#![cfg(feature = "alloc")]

mod view_modules {
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset {
        include!(concat!(env!("OUT_DIR"), "/view/asset.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_owner {
        include!(concat!(env!("OUT_DIR"), "/view/asset_owner.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_line {
        include!(concat!(env!("OUT_DIR"), "/view/asset_line.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_lines {
        include!(concat!(env!("OUT_DIR"), "/view/asset_lines.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_group {
        include!(concat!(env!("OUT_DIR"), "/view/asset_group.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_put {
        include!(concat!(env!("OUT_DIR"), "/view/asset_put.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_removed {
        include!(concat!(env!("OUT_DIR"), "/view/asset_removed.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_list {
        include!(concat!(env!("OUT_DIR"), "/view/asset_list.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    pub mod asset_owners {
        include!(concat!(env!("OUT_DIR"), "/view/asset_owners.rs"));
    }
    #[allow(clippy::all, unused_imports, dead_code)]
    mod machine {
        use super::{asset, asset_line, asset_list, asset_put, asset_removed};
        include!(concat!(env!("OUT_DIR"), "/view/asset_desk_machine.rs"));
    }
    pub use machine::asset_desk_sm;
}

use std::collections::BTreeMap;
use std::mem::MaybeUninit;
use std::path::Path;

use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::DocumentLabel;
use sce_forge_runtime::json_object::{JsonObject, Workspace};
use sce_forge_runtime::view_maintenance::Atom;
use sce_portable_bytes::{Heap, ListStorage, SceString};
use sce_rust_runtime::json::{self, Value as Json};
use sce_rust_runtime::saved_state::{PersistentPolicy, SavedState, StateRefusal};
use sce_rust_runtime::{Engine, SceClock};
use sce_view_reference::{evaluate, Input, Plan, Value};

use view_modules::asset::AssetPayload;
use view_modules::asset_desk_sm::AssetDeskPolicy as Policy;
use view_modules::asset_group::AssetGroupPayload;
use view_modules::asset_line::AssetLinePayload;
use view_modules::asset_list::{AssetList, AssetListValue};
use view_modules::asset_owner::AssetOwnerPayload;
use view_modules::asset_owners::{AssetOwners, AssetOwnersValue};

/// The seeds the random changes are drawn from.
const SEEDS: [u64; 3] = [
    0x0163_5EED_0000_0001,
    0x0163_5EED_0000_0002,
    0x0163_5EED_0000_0003,
];

/// A splitmix64 sequence (Steele, Lea and Flood 2014).
struct Draw(u64);

impl Draw {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}

/// The fixture view `name`, planned as the build plans it and lowered into the
/// reference evaluator's form.
fn reference_plan(name: &str) -> Plan {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sce-build/tests/fixtures/view")
        .join(format!("{name}.scxml"));
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: name,
        diagnostic_label: &document,
    };
    let parsed = parse_forge_with_imports(&text, label)
        .unwrap_or_else(|e| panic!("{name} reads: {e:?}"))
        .expect("a view is a forge document");
    let dir = path.parent().expect("a fixture is in a directory");
    let plan = view::plan(&parsed, dir, &document)
        .unwrap_or_else(|e| panic!("{name} is planned: {e:?}"))
        .expect("a view has a plan");
    view::reference::plan(&plan).unwrap_or_else(|e| panic!("{name} is lowered: {e}"))
}

/// The object `spelled` says, in the type a place declares.
fn object<const B: usize, const D: usize, const K: usize>(
    spelled: &str,
) -> JsonObject<B, D, K, Heap> {
    JsonObject::read_in(spelled, Workspace::<256, 4, 8>::new().room())
        .unwrap_or_else(|refusal| panic!("{spelled}: {refusal:?}"))
}

fn text<const N: usize>(value: &str) -> SceString<N, Heap> {
    SceString::from_text(value).expect("a text within its bound")
}

/// The text of an object in the value form: what the type's own value says, so the
/// spelling a test wrote is never compared.
fn said<const B: usize, const D: usize, const K: usize, S: ListStorage>(
    held: &JsonObject<B, D, K, S>,
) -> Value {
    Value::Text(held.as_str().to_string())
}

fn field(name: &str, value: Value) -> (String, Value) {
    (name.to_string(), value)
}

/// An asset as the tests hold it: its objects as a caller spells them.
#[derive(Debug, Clone, PartialEq)]
struct Asset {
    owner: u64,
    name: String,
    extra: String,
    note: Option<String>,
}

impl Asset {
    fn payload(&self) -> AssetPayload<Heap> {
        AssetPayload {
            owner: self.owner,
            name: text(&self.name),
            extra: object(&self.extra),
            note: self.note.as_deref().map(object),
        }
    }

    fn value(&self) -> Value {
        let payload = self.payload();
        Value::Record(vec![
            field("owner", Value::Int(i128::from(self.owner))),
            field("name", Value::Text(self.name.clone())),
            field("extra", said(&payload.extra)),
            field("note", payload.note.as_ref().map_or(Value::Absent, said)),
        ])
    }
}

/// An owner: its name and its object.
type Owner = (String, String);

fn owner_payload(owner: &Owner) -> AssetOwnerPayload<Heap> {
    AssetOwnerPayload {
        name: text(&owner.0),
        extra: object(&owner.1),
    }
}

fn owner_value(owner: &Owner) -> Value {
    Value::Record(vec![
        field("name", Value::Text(owner.0.clone())),
        field("extra", said(&owner_payload(owner).extra)),
    ])
}

/// The rows of a map table in the value form.
fn table<T>(rows: &BTreeMap<u64, T>, row: impl Fn(&T) -> Value) -> Vec<Value> {
    rows.iter()
        .map(|(key, held)| {
            Value::Record(vec![
                field("key", Value::Int(i128::from(*key))),
                field("row", row(held)),
            ])
        })
        .collect()
}

/// The value a view with no viewer has of these tables.
fn reference_value(plan: &Plan, tables: &[(&str, Vec<Value>)]) -> Value {
    let mut input = Input::default();
    for (name, rows) in tables {
        input.tables.insert(name.to_string(), rows.clone());
    }
    evaluate(plan, &input)
        .expect("the reference answers the view")
        .into_iter()
        .next()
        .expect("a view with no viewer has one value")
}

fn view_value(rows: Vec<Value>, total: i128) -> Value {
    Value::Record(vec![
        field("rows", Value::List(rows)),
        field("total", Value::Int(total)),
    ])
}

fn line_value(line: &AssetLinePayload<Heap>) -> Value {
    Value::Record(vec![
        field("asset", Value::Int(i128::from(line.asset))),
        field("name", Value::Text(line.name.as_str().to_string())),
        field("extra", said(&line.extra)),
        field("note", line.note.as_ref().map_or(Value::Absent, said)),
    ])
}

fn list_value(value: &AssetListValue<Heap>) -> Value {
    view_value(
        value.rows.as_slice().iter().map(line_value).collect(),
        i128::from(value.total),
    )
}

fn group_value(group: &AssetGroupPayload<Heap>) -> Value {
    Value::Record(vec![
        field("owner", Value::Int(i128::from(group.owner))),
        field("extra", group.extra.as_ref().map_or(Value::Absent, said)),
        field(
            "assets",
            view_value(
                group
                    .assets
                    .rows
                    .as_slice()
                    .iter()
                    .map(line_value)
                    .collect(),
                i128::from(group.assets.total),
            ),
        ),
    ])
}

fn owners_value(value: &AssetOwnersValue<Heap>) -> Value {
    view_value(
        value.rows.as_slice().iter().map(group_value).collect(),
        i128::from(value.total),
    )
}

fn assert_same(maintained: &Value, reference: &Value, when: &str) {
    assert_eq!(
        maintained.cbor(),
        reference.cbor(),
        "{when}: the maintained value\n{maintained:?}\nis not the reference's\n{reference:?}"
    );
}

/// An object, spelled with its members in one of two orders and its number in one of
/// two spellings: of the few values it may say, many rows hold one.
fn random_object(draw: &mut Draw) -> String {
    let n = draw.below(3);
    let number = if draw.below(2) == 0 {
        format!("{n}")
    } else {
        format!("{n}.0")
    };
    if draw.below(2) == 0 {
        format!(r#"{{"n":{number},"x":null}}"#)
    } else {
        format!(r#"{{ "x": null, "n": {number} }}"#)
    }
}

fn random_asset(draw: &mut Draw) -> Asset {
    Asset {
        owner: draw.below(5),
        name: format!("asset {}", draw.below(12)),
        extra: random_object(draw),
        note: (draw.below(3) != 0).then(|| random_object(draw)),
    }
}

/// After every change of an asset or an owner, both views the circuits keep are the
/// ones the reference computes.
#[test]
fn a_view_that_carries_json_objects_equals_its_reference_after_every_change() {
    const CHANGES: usize = 300;
    let list_plan = reference_plan("asset_list");
    let owners_plan = reference_plan("asset_owners");
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut list = AssetList::new();
        let mut owners = AssetOwners::new();
        let mut assets: BTreeMap<u64, Asset> = BTreeMap::new();
        let mut people: BTreeMap<u64, Owner> = BTreeMap::new();
        for step in 0..CHANGES {
            let what = if draw.below(5) == 0 {
                let key = draw.below(5);
                let new = (draw.below(3) != 0)
                    .then(|| (format!("owner {key}"), random_object(&mut draw)));
                let old = people.get(&key).map(owner_payload);
                owners.owners(&key, old.as_ref(), new.as_ref().map(owner_payload).as_ref());
                match new {
                    Some(owner) => people.insert(key, owner),
                    None => people.remove(&key),
                };
                format!("owner {key}")
            } else {
                let key = draw.below(24);
                let new = (draw.below(4) != 0).then(|| random_asset(&mut draw));
                let old = assets.get(&key).map(Asset::payload);
                let put = new.as_ref().map(Asset::payload);
                list.assets(&key, old.as_ref(), put.as_ref());
                owners.assets(&key, old.as_ref(), put.as_ref());
                match new {
                    Some(asset) => assets.insert(key, asset),
                    None => assets.remove(&key),
                };
                format!("asset {key}")
            };
            let when = format!("seed {seed:#x}, change {step}: {what}");
            let rows = table(&assets, Asset::value);
            assert_same(
                &list_value(&list.value::<Heap>()),
                &reference_value(&list_plan, &[("assets", rows.clone())]),
                &format!("{when}, the list"),
            );
            assert_same(
                &owners_value(&owners.value::<Heap>()),
                &reference_value(
                    &owners_plan,
                    &[("assets", rows), ("owners", table(&people, owner_value))],
                ),
                &format!("{when}, the owners"),
            );
        }
    }
}

/// A row whose object says another thing is a changed row, whichever member changed:
/// the view takes the old row out and puts the new one in. One whose object is the
/// same value in another spelling is the row it was.
#[test]
fn a_row_is_a_changed_row_of_the_view_when_any_member_of_its_object_changed() {
    let asset = |extra: &str| Asset {
        owner: 1,
        name: "a".to_string(),
        extra: extra.to_string(),
        note: Some("{}".to_string()),
    };
    let mut circuit = AssetList::new();
    let first = asset(r#"{"state":"open","seen":1}"#).payload();
    circuit.assets(&7, None, Some(&first));
    let spelled = asset(r#"{ "seen": 1.0, "state": "open" }"#).payload();
    let changes = circuit.assets(&7, Some(&first), Some(&spelled));
    assert!(changes.is_empty(), "the same value: {changes:?}");
    let moved = asset(r#"{"state":"open","seen":2}"#).payload();
    let changes = circuit.assets(&7, Some(&spelled), Some(&moved));
    let row = |extra: &str| {
        Atom::record([
            Atom::Integer(7),
            Atom::text("a"),
            Atom::text(extra),
            Atom::text("{}"),
        ])
    };
    assert_eq!(
        changes
            .into_iter()
            .map(|change| (change.old, change.new))
            .collect::<Vec<_>>(),
        [(
            Some(row(r#"{"seen":1,"state":"open"}"#)),
            Some(row(r#"{"seen":2,"state":"open"}"#)),
        )]
    );
}

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(Policy::new_in_place(slot))
}

fn save(engine: &Engine<Policy>) -> SavedState {
    <Policy as PersistentPolicy>::save_at(engine, 0)
        .unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"))
}

fn put(engine: &mut Engine<Policy>, key: u64, name: &str, extra: &str, note: &str) {
    engine.raise_external_by_name(
        "asset.put",
        &format!(
            r#"{{"key":{key},"asset":{{"owner":1,"name":"{name}","extra":{extra},"note":{note}}}}}"#
        ),
    );
    engine.step();
}

/// The texts of the objects the rows of the view hold, in its order, and the two counts
/// the machine makes by `member()`: from its map, and from the view's value.
fn shown(saved: &SavedState) -> (Vec<String>, String, String) {
    let listed = saved.variable("listed").expect("the view is saved");
    let Some(Json::Array(rows)) = listed.member("rows") else {
        panic!("the rows are saved as an array: {listed:?}");
    };
    let extras = rows
        .iter()
        .map(|row| json::write(row.member("extra").expect("a row holds its object")))
        .collect();
    let count = |name: &str| json::write(saved.variable(name).expect("a count is saved"));
    (extras, count("open"), count("shown"))
}

/// A machine puts records that carry objects into a map, reads a member of each there and
/// in the value of the view it holds, and does so again after it was saved and restored.
#[test]
fn a_machine_holds_a_view_of_a_map_whose_records_carry_json_objects() {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    put(&mut engine, 1, "b", r#"{"state":"open","n":1.0}"#, "{}");
    put(
        &mut engine,
        2,
        "a",
        r#"{"state":"closed","at":{"y":[1,2],"x":null}}"#,
        "{}",
    );
    put(&mut engine, 3, "c", r#"{"state":"open"}"#, "null");
    let expected = (
        vec![
            r#"{"at":{"x":null,"y":[1,2]},"state":"closed"}"#.to_string(),
            r#"{"n":1,"state":"open"}"#.to_string(),
        ],
        "2".to_string(),
        "1".to_string(),
    );
    let saved = save(&engine);
    assert_eq!(shown(&saved), expected);

    let text = saved.to_json();
    drop(engine);
    let read = SavedState::from_json(&text)
        .unwrap_or_else(|refusal| panic!("the saved text reads back: {refusal}"));
    let mut restored =
        <Policy as PersistentPolicy>::restore_boxed(built, &read, SceClock::Manual(0), 0)
            .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"));
    assert_eq!(save(&restored).to_json(), text);
    // The object of the asset put at 2 says another thing in a member the counts do not
    // read, and the one at 1 leaves.
    put(&mut restored, 2, "a", r#"{"state":"open","at":2}"#, "{}");
    restored.raise_external_by_name("asset.removed", r#"{"key":1}"#);
    restored.step();
    assert_eq!(
        shown(&save(&restored)),
        (
            vec![r#"{"at":2,"state":"open"}"#.to_string()],
            "2".to_string(),
            "1".to_string()
        )
    );
}
