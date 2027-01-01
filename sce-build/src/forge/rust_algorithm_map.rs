// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How a Rust algorithm holds a map or a set (docs/adr/0108, D5, D6 and D8):
//! in the runtime's `BoundedMap<K, V, N>` and `BoundedSet<K, N>`, named
//! through the forge runtime's re-export of the leaf crate an algorithm names
//! its other bounded types by (`sce_forge_runtime::portable`), which is the
//! type a machine's variable of the same
//! parts is ([`crate::forge::static_lowering::StaticTarget::map_type`]): a
//! record and a value of an enum in the type its unit declares, a text in
//! `SceString<N>` and a byte string in `SceBytes<N>`, and every other part in
//! the type a value of its type is held in (D6 item 4).
//!
//! * A **parameter** states no bound of its own: its map is the caller's,
//!   whatever bound the caller's variable states and in whatever storage the
//!   caller keeps it (`Inline`, `Heap`, `Linear`, or a run its host lends,
//!   `Lent` or `LentIndexed`: D4 "Storage", docs/adr/0154), so the function is
//!   generic over both (`const N0: usize`, `S0: MapStorage`) and takes the map
//!   lent, `&` to be read (D6 item 1) and `&mut` where it is declared `inout`
//!   (D6 item 2). A text or a byte string key or value is held to the bound the
//!   parameter's type states inside it, or, where it states none, to the
//!   caller's, a bound the function is generic over too (`K0` for the key's,
//!   `V0` for the value's). Nothing is copied into or out of the map.
//! * The **local a body returns** is the caller's destination, as a returned
//!   list is (docs/adr/0082): a parameter of its own name after the declared
//!   ones, `&mut` the map of the local's bound in the caller's storage (`SR`),
//!   emptied where the local is declared, and the return says only that it was
//!   written. A map return declares `may-fail` (D5), so its `Result` carries
//!   the failure.
//! * Any **other local** is the body's own, built empty under a seed drawn,
//!   by its number among such locals, from the seed of a map the algorithm was
//!   lent or the destination it writes (the runtime's `derived_seed`): the
//!   caller's entropy, as each map of a machine draws its seed from the
//!   machine's (D8). An algorithm that is lent no map and returns none, and
//!   builds a map or calls an algorithm that takes a seed, takes the seed as
//!   a parameter of its own after the declared ones, `sce_map_seed`
//!   ([`crate::forge::model::AlgorithmModel::takes_map_seed`]), which its
//!   caller hands it, and draws each local's from that. An algorithm that
//!   calls one hands it a seed drawn from its own, after its locals'. Such a
//!   local is kept in the owned storage of the map its seed is drawn from
//!   (`<S0 as MapStorage>::Owned`, docs/adr/0154, D3): the map's own storage
//!   where it holds its slots, so an algorithm lent an inline map builds its
//!   own maps inline and allocates nothing, and the storage that holds them in
//!   the value with the same lookup where its host lends them, a run being lent
//!   to one map. One that takes its caller's seed is lent no storage to follow,
//!   and its locals are held in the value (`Inline`), as every working
//!   collection of a unit that names no storage is (docs/adr/0086, section 16.3).
//!
//! Each map an algorithm is lent or writes into is a variable of its caller,
//! kept in the storage the caller chose for it as it chose its bound, so the
//! function is generic over each map's storage apart, as it is over each
//! bound: a caller may lend an inline map beside one that grows.
//!
//! A map or a set whose type names the order it is walked in (docs/adr/0207,
//! D1 and D6) names it after its storage, as a machine's does. The order of a
//! map a caller lends, or of the destination it hands, is the caller's: the
//! function is generic over it as it is over the bound and the storage
//! (`O0: MapOrder<K>`, [`RUST_ALGORITHM_OUTPUT_ORDER`] for the destination's),
//! since the build held the caller's map to the slot's comparison document
//! and a Rust type names a comparison where it is declared, a machine's in
//! the machine's file. The order of a local the body builds is the unit's
//! own, a unit type declared before the function whose comparison calls the
//! algorithm the document imports under the alias
//! ([`crate::forge::map_order::RustOrder`]). The unit declares that type for
//! every order its maps name, a lent map's among them, so a caller that is no
//! statechart has a type to build the map it lends in.
//!
//! `<sce:put>` and `<sce:remove>` are the map's own `put` and `remove`, whose
//! answer the statement writes into its `outcome` as the variant of the same
//! name of the standard enum; a put that names none fails `capacity-exceeded`
//! on a full map, which only a body that declares `may-fail` may write. A
//! `<sce:foreach>` walks the map's positions, over the map itself where
//! nothing in its body writes the map and over a copy taken where the loop
//! begins where something does (D6 item 3), the copy in the map's owned
//! storage (`to_owned_storage`, docs/adr/0154, D3), which a map in storage its
//! host lends has, and `Clone` does not.

use std::collections::HashMap;

use crate::forge::composed_lowering::RUST_STORAGE;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::map_order::RustOrder;
use crate::forge::model::{AlgorithmBinding, AlgorithmModel, AlgorithmValueType, SceType};
use crate::forge::value_type::{MapLookup, MapOrder};

/// How a key or a value of a map that is no text and no byte string is
/// spelled as a Rust type, or `None` for a part no Rust algorithm's map holds
/// ([`RustAlgorithmMaps::of`]).
pub type PartSpelling<'a> = &'a dyn Fn(&AlgorithmValueType) -> Result<Option<String>, ForgeError>;

/// The leaf crate a Rust algorithm's map type and its outcomes are named in,
/// through the forge runtime's re-export: a unit names no crate but the runtime
/// (docs/adr/0053, amendment of 2026-12-07).
pub(crate) const RUST_ALGORITHM_MAP_CRATE: &str = "::sce_forge_runtime::portable";

/// The module whose functions a Rust algorithm's reads of a map call
/// ([`crate::forge::types::AlgorithmMapReads::Rust`]).
pub const RUST_ALGORITHM_MAP_READS: &str = "::sce_forge_runtime::portable::map";

/// The storage the destination of a map return is kept in, which the function
/// is generic over ([`RustAlgorithmMaps::destination`]): the caller's.
pub(crate) const RUST_ALGORITHM_OUTPUT_STORAGE: &str = "SR";

/// The order the destination of a map return is walked in where its type
/// names one, which the function is generic over
/// ([`RustAlgorithmMaps::destination`]): the caller's.
pub(crate) const RUST_ALGORITHM_OUTPUT_ORDER: &str = "OR";

/// An algorithm the body's document imports, as an order that names it reads
/// it (docs/adr/0207, D6): the alias it is imported under, the function a
/// call of it calls, and whether it takes its caller's seed
/// ([`AlgorithmModel::takes_map_seed`]).
#[derive(Debug, Clone, Copy)]
pub struct OrderCallee<'a> {
    pub alias: &'a str,
    pub call: &'a str,
    pub takes_seed: bool,
}

/// The parameter an algorithm that takes its caller's seed takes it in
/// ([`RustAlgorithmMaps::seed_parameter`]). Under the generator's own prefix,
/// which no author's name spells (`rust_local_spelling`).
pub(crate) const RUST_ALGORITHM_SEED_PARAM: &str = "sce_map_seed";

/// How a map or a set the body holds came to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapRole {
    /// A parameter, the caller's map lent: `&` it, or `&mut` it where it is
    /// written in place.
    Lent { inout: bool },
    /// The local the body returns, the caller's destination.
    Output,
    /// Any other local, built empty under the seed numbered `ordinal`.
    Working { ordinal: u32 },
}

/// Which bounded type a text or a byte string part of a map is held in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundedPart {
    /// `SceString<N>`.
    Text,
    /// `SceBytes<N>`.
    Bytes,
}

impl BoundedPart {
    /// The part `ty` is, where it is a text or a byte string: what a key or a
    /// value put into a map of it is built as.
    pub fn of(ty: &AlgorithmValueType) -> Option<Self> {
        match ty {
            AlgorithmValueType::Text { .. } | AlgorithmValueType::Regexp { .. } => Some(Self::Text),
            AlgorithmValueType::Bytes { .. } => Some(Self::Bytes),
            AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Record { .. }
            | AlgorithmValueType::Union { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. }
            | AlgorithmValueType::Decimal(_) => None,
            AlgorithmValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    }

    /// The type it is held in, of the bound `bound`.
    fn ty(self, bound: &str) -> String {
        match self {
            Self::Text => format!("{RUST_ALGORITHM_MAP_CRATE}::SceString<{bound}, {RUST_STORAGE}>"),
            Self::Bytes => format!("{RUST_ALGORITHM_MAP_CRATE}::SceBytes<{bound}, {RUST_STORAGE}>"),
        }
    }

    /// A value of it built from `from`, held in the same type of a bound the
    /// build proves no greater (a walk's item or key, a record's text field):
    /// the widening is a build error where it does not fit.
    pub fn widened(self, bound: &str, from: &str) -> String {
        match self {
            Self::Text => {
                format!("{RUST_ALGORITHM_MAP_CRATE}::SceString::<{bound}, {RUST_STORAGE}>::widened(&{from})")
            }
            Self::Bytes => {
                format!("{RUST_ALGORITHM_MAP_CRATE}::SceBytes::<{bound}, {RUST_STORAGE}>::widened(&{from})")
            }
        }
    }

    /// A value of it built from `from`, a text or a byte string whose length
    /// the build does not know, in a body that declares `may-fail`: one past
    /// the bound fails `capacity-exceeded`, as an append past a buffer's does.
    pub fn checked(self, bound: &str, from: &str) -> String {
        let built = match self {
            Self::Text => {
                format!(
                    "{RUST_ALGORITHM_MAP_CRATE}::SceString::<{bound}, {RUST_STORAGE}>::from_text(&({from}))"
                )
            }
            Self::Bytes => {
                format!(
                    "{RUST_ALGORITHM_MAP_CRATE}::SceBytes::<{bound}, {RUST_STORAGE}>::from_slice(&({from}))"
                )
            }
        };
        format!(
            "{built}.map_err(|_| sce_forge_runtime::algorithm::AlgorithmError::CapacityExceeded)?"
        )
    }
}

/// A text built from the string literal whose text is `literal`, held in a
/// `SceString` of the bound `bound`: the literal's length is judged against
/// the bound at build time, so one that does not fit is a build error.
pub fn literal_text(bound: &str, literal: &str) -> String {
    let spelled = format!("{literal:?}");
    format!(
        "{RUST_ALGORITHM_MAP_CRATE}::SceString::<{bound}, {RUST_STORAGE}>::proven::<{{ {spelled}.len() }}>({spelled})"
    )
}

/// One map or set the body holds.
#[derive(Debug, Clone)]
pub struct HeldMap {
    /// Its type, its bound in it.
    pub ty: String,
    /// Its key's declared type.
    pub key: AlgorithmValueType,
    /// Its value's declared type; `None` for a set.
    pub value: Option<AlgorithmValueType>,
    /// The bound its key is held to, a number or the name of one the function
    /// takes, where the key is a text or a byte string.
    pub key_bound: Option<String>,
    /// ... and its value's.
    pub value_bound: Option<String>,
    pub role: MapRole,
}

/// Every map and set a Rust algorithm holds, by the name it is declared
/// under, and what its signature gains for them.
#[derive(Debug, Clone, Default)]
pub struct RustAlgorithmMaps {
    pub held: HashMap<String, HeldMap>,
    /// The bounds the function takes from its caller: `const N<i>: usize` for
    /// the map of the parameter at position `i`, `K<i>` and `V<i>` for its
    /// key's and its value's where they are texts or byte strings that state
    /// none, and the storage of each map it is lent, `S<i>: MapStorage`, and of
    /// the destination it writes, [`RUST_ALGORITHM_OUTPUT_STORAGE`]; and, for a
    /// map whose type names its order, the order of the caller's map,
    /// `O<i>: MapOrder<K>`, and of the destination,
    /// [`RUST_ALGORITHM_OUTPUT_ORDER`].
    bounds: Vec<String>,
    /// What the unit declares for each order its maps name, by the unit type
    /// that names it, in the order the maps are declared ([`Self::order_defs`]).
    orders: Vec<(String, String)>,
    /// The local the body returns, by its declared name.
    pub output: Option<String>,
    /// What a working local's seed is drawn from: the first map parameter, or
    /// the destination, as the body spells it.
    seed_source: Option<String>,
    /// The map a working local's storage follows: the storage it is kept in,
    /// `S<i>` of the first map parameter or the destination's, and the lookup
    /// its type names ([`working_storage`]). `None` where the seed is the
    /// caller's.
    followed: Option<(String, MapLookup)>,
    /// Whether the function takes its caller's seed ([`RUST_ALGORITHM_SEED_PARAM`]).
    seed_param: bool,
    /// Each imported algorithm the body calls that takes its caller's seed, by
    /// its alias, with the seed the body hands it.
    pub call_seeds: HashMap<String, String>,
    /// Each local of an enum, by name, with its alias: what an `outcome` names.
    enum_locals: HashMap<String, String>,
}

impl RustAlgorithmMaps {
    /// The maps `m` holds. `part` spells a key or a value of a map that is no
    /// text and no byte string as a Rust type, or answers `None` for a part no
    /// Rust algorithm's map holds; `local` spells a name as the body does;
    /// `takes_seed` is whether the algorithm takes its caller's seed
    /// ([`AlgorithmModel::takes_map_seed`]), and `seeded` are the aliases of
    /// the imported algorithms the body may call that take one; `comparisons`
    /// are the algorithms the document imports, which an order names one of.
    /// Refused by name: a part `part` does not spell, a map local whose text
    /// or byte string states no bound, and an order whose comparison takes its
    /// caller's seed.
    pub fn of(
        m: &AlgorithmModel,
        part: PartSpelling<'_>,
        local: &dyn Fn(&str) -> String,
        takes_seed: bool,
        seeded: &[&str],
        comparisons: &[OrderCallee<'_>],
    ) -> Result<Self, ForgeError> {
        let mut maps = Self::default();
        let refused = |detail: String| -> ForgeError {
            GenerateError::unsupported(format!(
                "algorithm '{}' {detail}, which Rust does not lower in an algorithm ({})",
                m.name,
                crate::forge::value_type::MAP_LANDING
            ))
            .into()
        };
        for (index, param) in m.signature.params.iter().enumerate() {
            if param.sce_type.map_key().is_none() {
                continue;
            }
            let bound = match param.sce_type.stated_outer_bound() {
                Some(bound) => bound.max.to_string(),
                None => {
                    let bound = format!("N{index}");
                    maps.bounds.push(format!("const {bound}: usize"));
                    bound
                }
            };
            let storage = format!("S{index}");
            // The order of a map the caller lends is the caller's.
            let order = ordered(&param.sce_type).map(|_| format!("O{index}"));
            let spelled = MapSpelling::of(
                &param.sce_type,
                (bound.as_str(), storage.as_str(), order.as_deref()),
                part,
                Some(index),
            )?
            .ok_or_else(|| {
                refused(format!(
                    "holds `{}` of {}, a map whose key or value no algorithm's map holds",
                    param.name,
                    param.sce_type.as_attr()
                ))
            })?;
            maps.bounds.extend(spelled.generics.iter().cloned());
            maps.bounds
                .push(storage_bound(&storage, lookup(&param.sce_type)));
            if let Some(order) = &order {
                maps.bounds.push(order_bound(order, &spelled.key));
                maps.declare_order(
                    m,
                    (param.name.as_str(), &param.sce_type),
                    &spelled.key,
                    comparisons,
                )?;
            }
            maps.insert(
                &param.name,
                &param.sce_type,
                spelled,
                MapRole::Lent {
                    inout: param.written_in_place(),
                },
            );
            if maps.seed_source.is_none() {
                maps.seed_source = Some(local(&param.name));
                maps.followed = Some((storage, lookup(&param.sce_type)));
            }
        }
        let locals: Vec<(&str, &AlgorithmValueType)> = m
            .body_bindings()
            .into_iter()
            .filter_map(|binding| match binding {
                AlgorithmBinding::Local { name, sce_type } => Some((name, sce_type)),
                AlgorithmBinding::ForeachItem { .. }
                | AlgorithmBinding::ForeachKey { .. }
                | AlgorithmBinding::RecordLocal { .. }
                | AlgorithmBinding::UnionLocal { .. } => None,
            })
            .collect();
        for &(name, ty) in &locals {
            if let Some(SceType::Enum(reference)) = ty.scalar() {
                maps.enum_locals
                    .insert(name.to_string(), reference.alias.clone());
            }
        }
        let map_locals: Vec<(&str, &AlgorithmValueType)> = locals
            .into_iter()
            .filter(|(_, ty)| ty.map_key().is_some())
            .collect();
        // The local a map return returns, by its name at every return, which the
        // judge held them to.
        maps.output = crate::forge::algorithm_types::map_output(m).map(str::to_string);
        // A working local follows the owned storage of the map its seed is
        // drawn from: the first map lent, or else the destination.
        if maps.followed.is_none() {
            maps.followed = map_locals
                .iter()
                .find(|(name, _)| maps.output.as_deref() == Some(*name))
                .map(|(_, ty)| (RUST_ALGORITHM_OUTPUT_STORAGE.to_string(), lookup(ty)));
        }
        let mut ordinal = 0u32;
        for &(name, ty) in &map_locals {
            let bound = ty
                .stated_outer_bound()
                .map(|bound| bound.max)
                .ok_or_else(|| {
                    GenerateError::InvalidConfig(format!(
                        "algorithm '{}' local '{name}' of {} states no bound — the parser \
                         requires one on every map local",
                        m.name,
                        ty.as_attr()
                    ))
                })?;
            let role = if maps.output.as_deref() == Some(name) {
                MapRole::Output
            } else {
                let role = MapRole::Working { ordinal };
                ordinal += 1;
                role
            };
            let storage = match role {
                MapRole::Output => {
                    maps.bounds
                        .push(storage_bound(RUST_ALGORITHM_OUTPUT_STORAGE, lookup(ty)));
                    Some(RUST_ALGORITHM_OUTPUT_STORAGE.to_string())
                }
                // A working map no lent map or destination gives a storage is
                // held in the value, as every working collection of an algorithm
                // with no destination is (docs/adr/0086, section 16.3).
                MapRole::Working { .. } => {
                    Some(working_storage(maps.followed.as_ref(), lookup(ty)))
                }
                MapRole::Lent { .. } => None,
            };
            // The order of the destination is the caller's, and the order of a
            // map the body builds the unit's own.
            let order = ordered(ty).map(|alias| match role {
                MapRole::Output => RUST_ALGORITHM_OUTPUT_ORDER.to_string(),
                MapRole::Working { .. } | MapRole::Lent { .. } => order_type(&m.name, alias),
            });
            // A local holds its entries, so a text or a byte string in it states
            // its bound, which no caller gives it.
            let spelled = MapSpelling::of(
                ty,
                (
                    bound.to_string().as_str(),
                    storage.as_deref().unwrap_or(RUST_ALGORITHM_OUTPUT_STORAGE),
                    order.as_deref(),
                ),
                part,
                None,
            )?
            .ok_or_else(|| {
                refused(format!(
                    "holds the local `{name}` of {}, a map whose key or value no algorithm's \
                     map holds, or whose text or byte string states no bound",
                    ty.as_attr()
                ))
            })?;
            if let Some(order) = &order {
                if role == MapRole::Output {
                    maps.bounds.push(order_bound(order, &spelled.key));
                }
                maps.declare_order(m, (name, ty), &spelled.key, comparisons)?;
            }
            maps.insert(name, ty, spelled, role);
        }
        if maps.seed_source.is_none() {
            maps.seed_source = maps.output.as_deref().map(local);
        }
        // D8: a body with no map to draw a seed from takes its caller's, by the
        // one rule every caller judges it by, so a statechart or an algorithm
        // that calls it hands it one; it hands each algorithm it calls that
        // takes one a seed drawn from its own after its locals'. The rule gives
        // every body that calls such an algorithm a seed of its own.
        maps.seed_param = takes_seed;
        for (offset, alias) in (0u32..).zip(seeded) {
            let seed = maps.seed(ordinal + offset).ok_or_else(|| -> ForgeError {
                GenerateError::InvalidConfig(format!(
                    "algorithm '{}' calls `{alias}`, which takes its caller's seed, and has none \
                     of its own to hand it, which the rule of D8 rules out",
                    m.name
                ))
                .into()
            })?;
            maps.call_seeds.insert((*alias).to_string(), seed);
        }
        Ok(maps)
    }

    fn insert(&mut self, name: &str, ty: &AlgorithmValueType, spelled: MapSpelling, role: MapRole) {
        let (key, value) = match ty {
            AlgorithmValueType::Map { key, value, .. } => {
                ((**key).clone(), Some((**value).clone()))
            }
            AlgorithmValueType::Set { key, .. } => ((**key).clone(), None),
            AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Record { .. }
            | AlgorithmValueType::Union { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. } => return,
            AlgorithmValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        };
        self.held.insert(
            name.to_string(),
            HeldMap {
                ty: spelled.ty,
                key,
                value,
                key_bound: spelled.key_bound,
                value_bound: spelled.value_bound,
                role,
            },
        );
    }

    /// Declares the unit's own type of the order the map `name` of type `ty`
    /// names, which holds its key in `key` (docs/adr/0207, D1 and D6): once
    /// however many of the body's maps name the order, its comparison a call
    /// of the algorithm the document imports under the order's alias, one of
    /// `comparisons`. Refused by name for a comparison that takes more of its
    /// caller than its two keys, the seed of a map it builds (docs/adr/0108,
    /// D8), which a map, calling its comparison where it puts a key, has none
    /// to hand: what a machine refuses of the same comparison.
    fn declare_order(
        &mut self,
        m: &AlgorithmModel,
        (name, ty): (&str, &AlgorithmValueType),
        key: &str,
        comparisons: &[OrderCallee<'_>],
    ) -> Result<(), ForgeError> {
        let (Some(alias), Some(key_type)) = (ordered(ty), ty.map_key()) else {
            return Ok(());
        };
        let order = order_type(&m.name, alias);
        if self.orders.iter().any(|(declared, _)| *declared == order) {
            return Ok(());
        }
        let landing = crate::forge::value_type::MAP_ORDER_LANDING;
        let unwalked = || -> ForgeError {
            GenerateError::unsupported(format!(
                "algorithm '{}' holds `{name}` of {}, whose order `{alias}` has no Rust \
                 lowering in an algorithm ({landing})",
                m.name,
                ty.as_attr()
            ))
            .into()
        };
        let comparison = comparisons
            .iter()
            .find(|comparison| comparison.alias == alias)
            .ok_or_else(&unwalked)?;
        if comparison.takes_seed {
            return Err(GenerateError::unsupported(format!(
                "algorithm '{}' holds `{name}` of {}, whose order `{alias}` builds a map of \
                 its own under the seed its caller hands it (docs/adr/0108, D8), and has no \
                 Rust lowering as a comparison, which a map calls with its two keys alone \
                 ({landing})",
                m.name,
                ty.as_attr()
            ))
            .into());
        }
        let (key, generics) = order_key(key_type, key);
        let spelled = RustOrder {
            runtime: RUST_ALGORITHM_MAP_CRATE,
            name: &order,
            alias,
            call: comparison.call,
            key: &key,
            key_type,
            generics: &generics,
        };
        let of_key = spelled.of_key().ok_or_else(unwalked)?;
        let declared = format!("{}\n\n{of_key}\n\n", spelled.def());
        self.orders.push((order, declared));
        Ok(())
    }

    /// What the unit declares before its function for the orders its maps
    /// name ([`Self::declare_order`]), each followed by a blank line; nothing
    /// for a body whose maps name none.
    pub fn order_defs(&self) -> String {
        self.orders
            .iter()
            .map(|(_, declared)| declared.as_str())
            .collect()
    }

    /// The seed numbered `ordinal` the body draws: from its caller's where it
    /// takes one, and otherwise from the map it is lent or writes; `None` for a
    /// body that has neither.
    fn seed(&self, ordinal: u32) -> Option<String> {
        if self.seed_param {
            return Some(format!("{RUST_ALGORITHM_SEED_PARAM}.derive({ordinal})"));
        }
        let source = self.seed_source.as_deref()?;
        Some(format!("{source}.derived_seed({ordinal})"))
    }

    /// The map or set declared as `name`, if the body holds one so.
    pub fn held(&self, name: &str) -> Option<&HeldMap> {
        self.held.get(name)
    }

    /// Whether the body holds a map or a set declared as `name`.
    pub fn holds(&self, name: &str) -> bool {
        self.held.contains_key(name)
    }

    /// The bounds the function takes from its callers, `<const N0: usize>`, or
    /// nothing for a function lent no map that states none.
    pub fn generics(&self) -> String {
        if self.bounds.is_empty() {
            String::new()
        } else {
            format!("<{}>", self.bounds.join(", "))
        }
    }

    /// The type of the parameter `name`, a map lent: `&` the map, or `&mut`
    /// it where the algorithm writes it in place. `None` for any other
    /// parameter.
    pub fn param_type(&self, name: &str) -> Option<String> {
        match self.held.get(name)? {
            HeldMap {
                ty,
                role: MapRole::Lent { inout: true },
                ..
            } => Some(format!("&mut {ty}")),
            HeldMap {
                ty,
                role: MapRole::Lent { inout: false },
                ..
            } => Some(format!("&{ty}")),
            HeldMap {
                role: MapRole::Output | MapRole::Working { .. },
                ..
            } => None,
        }
    }

    /// The parameter the caller's seed is handed in, after the declared ones
    /// and before any destination; `None` for an algorithm that takes none.
    pub fn seed_parameter(&self) -> Option<String> {
        self.seed_param
            .then(|| format!("{RUST_ALGORITHM_SEED_PARAM}: {RUST_ALGORITHM_MAP_CRATE}::MapSeed"))
    }

    /// The seed the body hands each call of an imported algorithm that takes
    /// its caller's, by the algorithm's alias.
    pub fn call_seeds(&self) -> &HashMap<String, String> {
        &self.call_seeds
    }

    /// The parameter the caller's destination is, after the declared ones, as
    /// `local` spells the local the body returns; `None` for an algorithm
    /// that returns no map.
    pub fn destination(&self, local: &dyn Fn(&str) -> String) -> Option<String> {
        let name = self.output.as_deref()?;
        let held = self.held.get(name)?;
        Some(format!("{}: &mut {}", local(name), held.ty))
    }

    /// The alias of the enum the local `name` holds a value of: what a
    /// statement's `outcome` names.
    pub fn outcome_alias(&self, name: &str) -> Option<&str> {
        self.enum_locals.get(name).map(String::as_str)
    }

    /// Each name an expression reads a map the body is lent through, to its
    /// spelling there: the map behind the reference the parameter or the
    /// destination is, so a read borrows the map itself (`&(*m)`), as it does
    /// a local.
    pub fn renames(&self, local: &dyn Fn(&str) -> String) -> Vec<(String, String)> {
        self.held
            .iter()
            .filter(|(_, held)| matches!(held.role, MapRole::Lent { .. } | MapRole::Output))
            .map(|(name, _)| (name.clone(), format!("*{}", local(name))))
            .collect()
    }

    /// The declaration of the local `name`, spelled `local`, at `pad`: the
    /// caller's destination emptied, or a working local built empty under its
    /// seed, `mutable` where a statement writes it. `None` for a name that is
    /// no map local.
    pub fn declare(&self, pad: &str, name: &str, local: &str, mutable: bool) -> Option<String> {
        let held = self.held.get(name)?;
        match held.role {
            MapRole::Output => Some(format!("{pad}{local}.clear();\n")),
            MapRole::Working { ordinal } => {
                let seed = self.seed(ordinal)?;
                let binding = if mutable { "let mut" } else { "let" };
                Some(format!(
                    "{pad}{binding} {local}: {} = {RUST_ALGORITHM_MAP_CRATE}::FromSeed::from_seed(\
                     {seed});\n",
                    held.ty
                ))
            }
            MapRole::Lent { .. } => None,
        }
    }
}

/// The type of a map or a set, and the bounds of its text and byte string
/// parts.
struct MapSpelling {
    ty: String,
    /// The type the map holds its key in.
    key: String,
    key_bound: Option<String>,
    value_bound: Option<String>,
    /// The bounds the function takes for those parts, a parameter's that states
    /// none.
    generics: Vec<String>,
}

impl MapSpelling {
    /// The map or set `ty` of the bound `bound`, kept in the storage the
    /// function names `storage` (docs/adr/0086, section 16.3: no map's type
    /// leaves its storage unnamed) and walked in the order it names `order`,
    /// written after the storage, or in the order its keys were put where it
    /// names none, the runtime's default (docs/adr/0207, D1);
    /// each part spelled by `part`, a text or a byte string by the bound it
    /// states or, for the parameter at `param`, the caller's; `Ok(None)` for a
    /// part spelled by neither.
    fn of(
        ty: &AlgorithmValueType,
        (bound, storage, order): (&str, &str, Option<&str>),
        part: PartSpelling<'_>,
        param: Option<usize>,
    ) -> Result<Option<Self>, ForgeError> {
        let stored = match order {
            Some(order) => format!(", {storage}, {order}"),
            None => format!(", {storage}"),
        };
        let mut generics = Vec::new();
        let mut spell = |held: &AlgorithmValueType,
                         side: &str|
         -> Result<Option<(String, Option<String>)>, ForgeError> {
            let Some(bounded) = BoundedPart::of(held) else {
                return Ok(part(held)?.map(|spelled| (spelled, None)));
            };
            let stated = match held {
                AlgorithmValueType::Text { max }
                | AlgorithmValueType::Regexp { max }
                | AlgorithmValueType::Bytes { max } => max.as_ref().map(|max| max.max.to_string()),
                AlgorithmValueType::Scalar(_)
                | AlgorithmValueType::Record { .. }
                | AlgorithmValueType::Union { .. }
                | AlgorithmValueType::List { .. }
                | AlgorithmValueType::Map { .. }
                | AlgorithmValueType::Set { .. }
                | AlgorithmValueType::Optional { .. }
                | AlgorithmValueType::JsonObject(_)
                | AlgorithmValueType::Inductive { .. }
                | AlgorithmValueType::Decimal(_) => None,
                AlgorithmValueType::Param { .. } => {
                    unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
                }
            };
            let bound = match (stated, param) {
                (Some(stated), _) => stated,
                (None, Some(index)) => {
                    let name = format!("{side}{index}");
                    generics.push(format!("const {name}: usize"));
                    name
                }
                (None, None) => return Ok(None),
            };
            Ok(Some((bounded.ty(&bound), Some(bound))))
        };
        Ok(match ty {
            AlgorithmValueType::Map { key, value, .. } => {
                match (spell(key, "K")?, spell(value, "V")?) {
                    (Some((key, key_bound)), Some((value, value_bound))) => Some(Self {
                        ty: format!(
                            "{RUST_ALGORITHM_MAP_CRATE}::BoundedMap<{key}, {value}, {bound}{stored}>"
                        ),
                        key,
                        key_bound,
                        value_bound,
                        generics,
                    }),
                    _ => None,
                }
            }
            AlgorithmValueType::Set { key, .. } => spell(key, "K")?.map(|(key, key_bound)| Self {
                ty: format!("{RUST_ALGORITHM_MAP_CRATE}::BoundedSet<{key}, {bound}{stored}>"),
                key,
                key_bound,
                value_bound: None,
                generics,
            }),
            AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Record { .. }
            | AlgorithmValueType::Union { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. } => None,
            AlgorithmValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        })
    }
}

/// The bound a function states on the storage it is generic over, named
/// `storage`: one of the runtime's (D4 "Storage"), and, of a map whose type
/// names the sorted lookup, one that searches its keys in order
/// (docs/adr/0263, D4), so no caller hands it a map whose search the type's
/// cost does not bound.
fn storage_bound(storage: &str, lookup: MapLookup) -> String {
    let bound = match lookup {
        MapLookup::Hashed => "MapStorage",
        MapLookup::Sorted => "SearchedByKey",
    };
    format!("{storage}: {RUST_ALGORITHM_MAP_CRATE}::{bound}")
}

/// The lookup the type `ty` of a map or a set names (docs/adr/0263, D1); the
/// hashed one for a type that is neither.
fn lookup(ty: &AlgorithmValueType) -> MapLookup {
    ty.map_lookup().unwrap_or_default()
}

/// The storage a working map or set of the lookup `of` is built in: the owned
/// storage of the map its seed is drawn from, `followed` (its storage's name
/// and its type's lookup), or the value's own where the seed is the caller's;
/// searched as its own type says, whatever the followed one's does.
fn working_storage(followed: Option<&(String, MapLookup)>, of: MapLookup) -> String {
    let inline = || format!("{RUST_ALGORITHM_MAP_CRATE}::Inline");
    match (followed, of) {
        (None, MapLookup::Hashed) => inline(),
        (None, MapLookup::Sorted) => {
            format!("{RUST_ALGORITHM_MAP_CRATE}::Sorted<{}>", inline())
        }
        (Some((storage, MapLookup::Hashed)), MapLookup::Hashed) => owned_storage(storage),
        (Some((storage, _)), MapLookup::Sorted) => {
            format!("<{storage} as {RUST_ALGORITHM_MAP_CRATE}::MapStorage>::ByKey")
        }
        (Some((storage, MapLookup::Sorted)), MapLookup::Hashed) => owned_storage(&format!(
            "<{storage} as {RUST_ALGORITHM_MAP_CRATE}::MapStorage>::Plain"
        )),
    }
}

/// The alias of the comparison the type `ty` of a map or a set names as its
/// order (docs/adr/0207, D1); `None` for one walked in the order its keys
/// were put, and for a type that is neither.
fn ordered(ty: &AlgorithmValueType) -> Option<&str> {
    ty.map_order().and_then(MapOrder::comparison)
}

/// The unit type an algorithm named `algorithm` declares for the order its
/// maps name by `alias` ([`RustAlgorithmMaps::declare_order`]): the
/// algorithm's name before the alias's, as a machine names its own by the
/// machine's, so no two units that meet in one scope declare one name.
fn order_type(algorithm: &str, alias: &str) -> String {
    format!(
        "{}{}Order",
        crate::letter_case::to_pascal_case(algorithm.to_string()),
        crate::letter_case::to_pascal_case(alias.to_string())
    )
}

/// The bound a function states on the order it is generic over, named
/// `order`, of a map that holds its key in `key`: an order of that key
/// (the runtime's `MapOrder`).
fn order_bound(order: &str, key: &str) -> String {
    format!("{order}: {RUST_ALGORITHM_MAP_CRATE}::MapOrder<{key}>")
}

/// The type of key the unit's own order of a map keyed by `key_type`, which
/// it holds in `key`, is declared over, and what that declaration is generic
/// over: a text or a byte string of any bound, in any storage, since the
/// comparison is lent the text and no part of its holder; a key whose type
/// names the storage of a collection in it, in any storage; any other key as
/// it is held. The storage is the name every unit spells it by
/// ([`RUST_STORAGE`]), which the function declares for itself and a
/// declaration before it does not see.
fn order_key(key_type: &AlgorithmValueType, key: &str) -> (String, String) {
    let storage = format!("{RUST_STORAGE}: {RUST_ALGORITHM_MAP_CRATE}::ListStorage");
    match BoundedPart::of(key_type) {
        Some(bounded) => (bounded.ty("N"), format!("<const N: usize, {storage}>")),
        None if key.contains(RUST_STORAGE) => (key.to_string(), format!("<{storage}>")),
        None => (key.to_string(), String::new()),
    }
}

/// The storage a map the function builds beside one kept in `storage` is kept
/// in, and a copy of it: `storage`'s owned storage (docs/adr/0154, D3), itself
/// where the map holds its slots and, where its host lends them, the one that
/// holds them in the value, since a run is lent to one map.
fn owned_storage(storage: &str) -> String {
    format!("<{storage} as {RUST_ALGORITHM_MAP_CRATE}::MapStorage>::Owned")
}

/// What a statement of a map writes into its `outcome`: the place, and the
/// document enum's spelling of each variant of the runtime's answer, in the
/// runtime's order ([`crate::forge::static_lowering::MapOutcomes`]).
pub struct Outcome<'a> {
    pub place: &'a str,
    pub variants: &'a [String],
}

/// `<place> = match <call> { … };`: the runtime's answer, one of `outcomes`,
/// written as the variant of the same name of the document's enum.
fn written_outcome(
    pad: &str,
    call: &str,
    outcomes: &crate::forge::static_lowering::MapOutcomes,
    outcome: &Outcome<'_>,
) -> String {
    let runtime = outcomes.rust;
    let arms: Vec<String> = outcomes
        .variants
        .iter()
        .zip(outcome.variants)
        .map(|(variant, spelled)| {
            format!(
                "{RUST_ALGORITHM_MAP_CRATE}::{runtime}::{} => {spelled}",
                crate::letter_case::to_pascal_case((*variant).to_string())
            )
        })
        .collect();
    format!(
        "{pad}{} = match {call} {{ {} }};\n",
        outcome.place,
        arms.join(", ")
    )
}

/// `<sce:put>` of `key`, and `value` for a map, into the map spelled `map`:
/// the outcome written where the statement names one, and otherwise
/// `full` statement (the return of `capacity-exceeded`) run where the map is
/// full. Through the local `through` that holds what a search of the map at
/// the key made once before found, where there is one (docs/adr/0161, D3), the
/// put searches nothing itself.
pub fn put(
    pad: &str,
    map: &str,
    key: &str,
    value: Option<&str>,
    through: Option<&str>,
    outcome: Option<&Outcome<'_>>,
    full: &str,
) -> String {
    let call = match (through, value) {
        (Some(found), Some(value)) => format!("{map}.put_found(&mut {found}, {key}, {value})"),
        (Some(found), None) => format!("{map}.put_found(&mut {found}, {key})"),
        (None, Some(value)) => format!("{map}.put({key}, {value})"),
        (None, None) => format!("{map}.put({key})"),
    };
    match outcome {
        Some(outcome) => written_outcome(
            pad,
            &call,
            &crate::forge::static_lowering::PUT_OUTCOMES,
            outcome,
        ),
        None => format!(
            "{pad}if {call} == {RUST_ALGORITHM_MAP_CRATE}::PutOutcome::Full {{\n\
             {pad}    {full}\n\
             {pad}}}\n"
        ),
    }
}

/// The search of the map spelled `map` for the key `probe` (spelled as the
/// probe a remove looks a key up by), made once into the local `local`
/// before the statement that first makes it (docs/adr/0161, D3); `mut` where
/// a put goes through it.
pub fn find(pad: &str, local: &str, written: bool, map: &str, probe: &str) -> String {
    let binding = if written { "let mut" } else { "let" };
    format!(
        "{pad}{binding} {local} = {map}.find(&{probe});
"
    )
}

/// `<sce:remove>` of `key` from the map spelled `map`: the outcome written
/// where the statement names one; a key that is absent leaves the map as it
/// was.
pub fn remove(pad: &str, map: &str, key: &str, outcome: Option<&Outcome<'_>>) -> String {
    let call = format!("{map}.remove(&{key})");
    match outcome {
        Some(outcome) => written_outcome(
            pad,
            &call,
            &crate::forge::static_lowering::REMOVE_OUTCOMES,
            outcome,
        ),
        None => format!("{pad}let _ = {call};\n"),
    }
}

/// `<sce:clear>` of the map spelled `map`.
pub fn clear(pad: &str, map: &str) -> String {
    format!("{pad}{map}.clear();\n")
}

/// The walk of a map or a set `held`, spelled `map`, at `pad`, a loop of its
/// own numbered `depth` (D6 item 3): what opens it, the body to be lowered
/// two levels in, and what closes it. Over a copy taken where it begins where
/// `copies`, its body writing the map, kept in the map's owned storage
/// (`to_owned_storage`, docs/adr/0154, D3) so a map whose host lends its slots
/// is walked as any other, and over the map itself otherwise, which nothing in
/// the body changes. Each turn binds `item` (each value of a
/// map, each key of a set) and `key` (each key of a map): a number and a
/// truth value by copy, any other part by a clone of it, so no turn holds a
/// borrow of the map.
pub struct Walk<'a> {
    pub held: &'a HeldMap,
    pub map: &'a str,
    pub item: &'a str,
    pub key: Option<&'a str>,
    pub copies: bool,
    pub depth: usize,
}

impl Walk<'_> {
    /// What opens the walk at `pad`, and what closes it.
    pub fn spelled(&self, pad: &str) -> (String, String) {
        let depth = self.depth;
        let (cursor, at) = (format!("sce_cursor_{depth}"), format!("sce_at_{depth}"));
        let (walked, copy) = if self.copies {
            let walked = format!("sce_walk_{depth}");
            let copy = format!("{pad}    let {walked} = {}.to_owned_storage();\n", self.map);
            (walked, copy)
        } else {
            (self.map.to_string(), String::new())
        };
        let read = |part: &AlgorithmValueType, accessor: &str| {
            if copied(part) {
                format!("*{walked}.{accessor}({at})")
            } else {
                format!("{walked}.{accessor}({at}).clone()")
            }
        };
        let item = match &self.held.value {
            Some(value) => read(value, "value_at"),
            None => read(&self.held.key, "key_at"),
        };
        let mut bindings = vec![format!("let {} = {item};", self.item)];
        let mut bound = vec![format!("&{}", self.item)];
        if let Some(key) = self.key {
            bindings.push(format!("let {key} = {};", read(&self.held.key, "key_at")));
            bound.push(format!("&{key}"));
        }
        bindings.push(format!("let _ = ({},);", bound.join(", ")));
        let inner = format!("{pad}        ");
        let open = format!(
            "{pad}{{\n\
             {copy}\
             {pad}    let mut {cursor} = {walked}.first();\n\
             {pad}    while let Some({at}) = {cursor} {{\n\
             {inner}{cursor} = {walked}.next_after({at});\n\
             {inner}{}\n",
            bindings.join(&format!("\n{inner}"))
        );
        let close = format!("{pad}    }}\n{pad}}}\n");
        (open, close)
    }
}

/// Whether a key or a value of type `part` is bound by copy where a walk
/// reads it: a number and a truth value. An entry of a graph's `edges` is
/// handed to its expressions the same way.
pub fn copied(part: &AlgorithmValueType) -> bool {
    matches!(
        part,
        AlgorithmValueType::Scalar(scalar)
            if !matches!(scalar, SceType::Enum(_) | SceType::String | SceType::Bytes)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(value: Option<AlgorithmValueType>) -> HeldMap {
        HeldMap {
            ty: "::sce_forge_runtime::portable::BoundedMap<u32, u64, N0, S0>".to_string(),
            key: AlgorithmValueType::Scalar(SceType::Uint32),
            value,
            key_bound: None,
            value_bound: None,
            role: MapRole::Lent { inout: true },
        }
    }

    /// docs/adr/0108, D6 item 3: a walk whose body does not write its map
    /// walks the map itself, and one whose body does walks a copy taken where
    /// it begins; a number is bound by copy.
    #[test]
    fn a_walk_copies_the_map_only_where_its_body_writes_it() {
        let map = held(Some(AlgorithmValueType::Scalar(SceType::Uint64)));
        let walk = Walk {
            held: &map,
            map: "resets",
            item: "v",
            key: Some("k"),
            copies: false,
            depth: 1,
        };
        let (open, close) = walk.spelled("    ");
        assert!(!open.contains("clone()"), "{open}");
        assert!(
            open.contains("let mut sce_cursor_1 = resets.first();"),
            "{open}"
        );
        assert!(
            open.contains("let v = *resets.value_at(sce_at_1);"),
            "{open}"
        );
        assert!(open.contains("let k = *resets.key_at(sce_at_1);"), "{open}");
        assert_eq!(close, "        }\n    }\n");
        let copied = Walk {
            copies: true,
            ..walk
        };
        let (open, _) = copied.spelled("    ");
        assert!(
            open.contains("let sce_walk_1 = resets.to_owned_storage();"),
            "{open}"
        );
        assert!(
            open.contains("let v = *sce_walk_1.value_at(sce_at_1);"),
            "{open}"
        );
    }

    /// docs/adr/0108, D3 and D4: a put and a remove write the runtime's
    /// answer into the outcome as the document enum's variant of the same
    /// name, and a put that names none returns the failure of a full map.
    #[test]
    fn a_put_writes_its_outcome_or_fails_on_a_full_map() {
        let variants = [
            "E::Inserted".to_string(),
            "E::Replaced".to_string(),
            "E::Full".to_string(),
        ];
        let outcome = Outcome {
            place: "stored",
            variants: &variants,
        };
        assert_eq!(
            put(
                "",
                "m",
                "k",
                Some("v"),
                None,
                Some(&outcome),
                "return Err(e);"
            ),
            "stored = match m.put(k, v) { ::sce_forge_runtime::portable::PutOutcome::Inserted => \
             E::Inserted, ::sce_forge_runtime::portable::PutOutcome::Replaced => E::Replaced, \
             ::sce_forge_runtime::portable::PutOutcome::Full => E::Full };\n"
        );
        assert_eq!(
            put("", "m", "k", None, None, None, "return Err(e);"),
            "if m.put(k) == ::sce_forge_runtime::portable::PutOutcome::Full {\n    return Err(e);\n}\n"
        );
        assert_eq!(remove("", "m", "k", None), "let _ = m.remove(&k);\n");
    }

    /// docs/adr/0161, D3: a search made once binds what it found, `mut` where a
    /// put goes through it, and a put through it searches nothing itself.
    #[test]
    fn a_put_through_a_search_made_once_searches_nothing() {
        assert_eq!(
            find("", "sce_found_0", true, "m", "k"),
            "let mut sce_found_0 = m.find(&k);\n"
        );
        assert_eq!(
            find("", "sce_found_1", false, "m", "k"),
            "let sce_found_1 = m.find(&k);\n"
        );
        assert_eq!(
            put("", "m", "k", Some("v"), Some("sce_found_0"), None, "return Err(e);"),
            "if m.put_found(&mut sce_found_0, k, v) == ::sce_forge_runtime::portable::PutOutcome::Full {\n    \
             return Err(e);\n}\n"
        );
    }

    /// docs/adr/0108, D1, D4 "Storage" and D5: a text or a byte string part of
    /// a parameter's map is held to the bound its type states, or, where it
    /// states none, to one the function takes from its caller; a local's states
    /// its own, and one that does not is no map a local holds. A map is kept in
    /// the storage the function names, or in the default where it names none.
    #[test]
    fn a_text_part_is_held_to_its_stated_bound_or_the_callers() {
        let scalar = |_: &AlgorithmValueType| -> Result<Option<String>, ForgeError> {
            Ok(Some("u32".to_string()))
        };
        let read = |text: &str| AlgorithmValueType::algorithm_from_attr(text).expect("a type");
        let stated = MapSpelling::of(
            &read("map<string[8], uint32>"),
            ("N0", "S0", None),
            &scalar,
            Some(0),
        )
        .expect("spelled")
        .expect("held");
        assert_eq!(
            stated.ty,
            "::sce_forge_runtime::portable::BoundedMap<::sce_forge_runtime::portable::SceString<8, SceStorage>, u32, N0, S0>"
        );
        assert_eq!(stated.key_bound.as_deref(), Some("8"));
        assert!(stated.generics.is_empty());
        let callers = MapSpelling::of(
            &read("map<uint32, bytes>"),
            ("N2", "S2", None),
            &scalar,
            Some(2),
        )
        .expect("spelled")
        .expect("held");
        assert_eq!(
            callers.ty,
            "::sce_forge_runtime::portable::BoundedMap<u32, ::sce_forge_runtime::portable::SceBytes<V2, SceStorage>, N2, S2>"
        );
        assert_eq!(callers.generics, ["const V2: usize"]);
        let local = MapSpelling::of(
            &read("set<uint32>[4]"),
            ("4", "::sce_forge_runtime::portable::Inline", None),
            &scalar,
            None,
        )
        .expect("spelled")
        .expect("held");
        assert_eq!(
            local.ty,
            "::sce_forge_runtime::portable::BoundedSet<u32, 4, ::sce_forge_runtime::portable::Inline>"
        );
        assert!(MapSpelling::of(
            &read("set<string>[4]"),
            ("4", "::sce_forge_runtime::portable::Inline", None),
            &scalar,
            None
        )
        .expect("spelled")
        .is_none());
        assert_eq!(
            storage_bound("SR", MapLookup::Hashed),
            "SR: ::sce_forge_runtime::portable::MapStorage"
        );
        // docs/adr/0263, D4: a map of the sorted lookup is lent in a storage
        // that searches its keys in order, and one built beside a lent map is
        // searched as its own type says.
        assert_eq!(
            storage_bound("S0", MapLookup::Sorted),
            "S0: ::sce_forge_runtime::portable::SearchedByKey"
        );
        let sorted = ("S0".to_string(), MapLookup::Sorted);
        let hashed = ("S0".to_string(), MapLookup::Hashed);
        for (followed, of, storage) in [
            (
                None,
                MapLookup::Sorted,
                "::sce_forge_runtime::portable::Sorted<::sce_forge_runtime::portable::Inline>",
            ),
            (
                Some(&hashed),
                MapLookup::Sorted,
                "<S0 as ::sce_forge_runtime::portable::MapStorage>::ByKey",
            ),
            (
                Some(&sorted),
                MapLookup::Sorted,
                "<S0 as ::sce_forge_runtime::portable::MapStorage>::ByKey",
            ),
            (
                Some(&sorted),
                MapLookup::Hashed,
                "<<S0 as ::sce_forge_runtime::portable::MapStorage>::Plain as \
                 ::sce_forge_runtime::portable::MapStorage>::Owned",
            ),
        ] {
            assert_eq!(working_storage(followed, of), storage);
        }
        // docs/adr/0154, D3: a map the function builds is kept in the owned
        // storage of the one it follows, which a lent map has.
        assert_eq!(
            owned_storage("S0"),
            "<S0 as ::sce_forge_runtime::portable::MapStorage>::Owned"
        );
        assert_eq!(
            literal_text("K0", "ab"),
            "::sce_forge_runtime::portable::SceString::<K0, SceStorage>::proven::<{ \"ab\".len() }>(\"ab\")"
        );
    }

    /// The algorithm of the fixture `file` of the static data model's
    /// directory, as the parser reads it.
    fn fixture(file: &str) -> AlgorithmModel {
        let dir = std::path::Path::new(crate::PACKAGE_DIR).join("tests/fixtures/static_datamodel");
        let text = std::fs::read_to_string(dir.join(file)).expect("read the algorithm");
        let stem = file.trim_end_matches(".scxml");
        let parsed = crate::forge::parser::parse_forge_with_imports(
            &text,
            crate::document_source::DocumentLabel::symmetric(stem),
        )
        .unwrap_or_else(|e| panic!("{file} does not parse: {e:?}"))
        .expect("an algorithm document");
        match parsed.document {
            crate::forge::model::ForgeDocument::Algorithm(algorithm) => algorithm,
            _ => panic!("{file} is not an algorithm"),
        }
    }

    /// The maps of the fixture `file`, its numbers spelled as Rust spells
    /// them and its comparisons the two the fixtures import.
    fn fixture_maps(file: &str, seeded_order: bool) -> Result<RustAlgorithmMaps, ForgeError> {
        let part = |part: &AlgorithmValueType| -> Result<Option<String>, ForgeError> {
            Ok(match part.scalar() {
                Some(SceType::Uint32) => Some("u32".to_string()),
                Some(SceType::Int32) => Some("i32".to_string()),
                _ => None,
            })
        };
        let local = |name: &str| name.to_string();
        let comparisons = [
            OrderCallee {
                alias: "After",
                call: "id_after::id_after",
                takes_seed: seeded_order,
            },
            OrderCallee {
                alias: "Before",
                call: "id_before::id_before",
                takes_seed: false,
            },
        ];
        RustAlgorithmMaps::of(&fixture(file), &part, &local, false, &[], &comparisons)
    }

    /// docs/adr/0207, D1: a map or a set whose type names its order names it
    /// after its storage, and one that names none is spelled as it was.
    #[test]
    fn an_ordered_map_names_its_order_after_its_storage() {
        let scalar = |_: &AlgorithmValueType| -> Result<Option<String>, ForgeError> {
            Ok(Some("u32".to_string()))
        };
        let read = |text: &str| AlgorithmValueType::algorithm_from_attr(text).expect("a type");
        let lent = MapSpelling::of(
            &read("map<uint32, uint32, order:After>"),
            ("N0", "S0", Some("O0")),
            &scalar,
            Some(0),
        )
        .expect("spelled")
        .expect("held");
        assert_eq!(
            lent.ty,
            "::sce_forge_runtime::portable::BoundedMap<u32, u32, N0, S0, O0>"
        );
        assert_eq!(lent.key, "u32");
        let built = MapSpelling::of(
            &read("set<uint32, order:After>[4]"),
            (
                "4",
                "::sce_forge_runtime::portable::Inline",
                Some("TopAfterOrder"),
            ),
            &scalar,
            None,
        )
        .expect("spelled")
        .expect("held");
        assert_eq!(
            built.ty,
            "::sce_forge_runtime::portable::BoundedSet<u32, 4, ::sce_forge_runtime::portable::Inline, TopAfterOrder>"
        );
        assert_eq!(
            order_bound("O0", "u32"),
            "O0: ::sce_forge_runtime::portable::MapOrder<u32>"
        );
        assert_eq!(order_type("rank_entry", "After"), "RankEntryAfterOrder");
    }

    /// docs/adr/0207, D6: the order of a map the caller lends is the
    /// caller's, a type parameter held to an order of the map's key, and the
    /// unit declares its own type of the order, whose comparison calls the
    /// algorithm the document imports under the alias.
    #[test]
    fn a_lent_ordered_map_is_walked_in_its_callers_order() {
        let maps = fixture_maps("algorithm_rank_entry.scxml", false).expect("held");
        assert_eq!(
            maps.generics(),
            "<const N0: usize, S0: ::sce_forge_runtime::portable::MapStorage, \
             O0: ::sce_forge_runtime::portable::MapOrder<u32>>"
        );
        assert_eq!(
            maps.param_type("ranked").as_deref(),
            Some("&mut ::sce_forge_runtime::portable::BoundedMap<u32, i32, N0, S0, O0>")
        );
        assert_eq!(
            maps.order_defs(),
            "/// docs/adr/0207, D1: the order `After` a map's type names, the comparison \
             `id_after::id_after`.\n\
             #[allow(dead_code)]\n\
             pub struct RankEntryAfterOrder;\n\n\
             /// docs/adr/0207, D2: a key of `u32` is walked before another where `After` \
             answers so, asked by a put of an absent key alone (D4).\n\
             impl ::sce_forge_runtime::portable::MapOrder<u32> for RankEntryAfterOrder {\n    \
             #[inline]\n    \
             fn before(a: &u32, b: &u32) -> bool {\n        \
             id_after::id_after(*a, *b)\n    }\n}\n\n"
        );
    }

    /// docs/adr/0207, D6: the destination of a map return is walked in the
    /// caller's order too, a parameter of its own beside the lent map's, and
    /// each order the body's maps name is declared once.
    #[test]
    fn a_returned_ordered_map_is_built_in_its_callers_order() {
        let maps = fixture_maps("algorithm_ranked_above.scxml", false).expect("held");
        assert_eq!(
            maps.generics(),
            "<const N0: usize, S0: ::sce_forge_runtime::portable::MapStorage, \
             O0: ::sce_forge_runtime::portable::MapOrder<u32>, SR: ::sce_forge_runtime::portable::MapStorage, \
             OR: ::sce_forge_runtime::portable::MapOrder<u32>>"
        );
        assert_eq!(
            maps.param_type("ranked").as_deref(),
            Some("&::sce_forge_runtime::portable::BoundedMap<u32, i32, N0, S0, O0>")
        );
        let local = |name: &str| name.to_string();
        assert_eq!(
            maps.destination(&local).as_deref(),
            Some("kept: &mut ::sce_forge_runtime::portable::BoundedMap<u32, i32, 2, SR, OR>")
        );
        let declared = maps.order_defs();
        for order in [
            "pub struct RankedAboveAfterOrder;",
            "impl ::sce_forge_runtime::portable::MapOrder<u32> for RankedAboveAfterOrder {",
            "id_after::id_after(*a, *b)",
            "pub struct RankedAboveBeforeOrder;",
            "impl ::sce_forge_runtime::portable::MapOrder<u32> for RankedAboveBeforeOrder {",
            "id_before::id_before(*a, *b)",
        ] {
            assert_eq!(
                declared.matches(order).count(),
                1,
                "`{order}` in {declared}"
            );
        }
    }

    /// docs/adr/0207, D6: a map the body builds is walked in the unit's own
    /// type of the order, and a map of the put order beside it is spelled as
    /// it was, with no order among the function's parameters.
    #[test]
    fn a_working_ordered_map_is_walked_in_the_units_own_order() {
        let maps = fixture_maps("algorithm_highest_id.scxml", false).expect("held");
        assert_eq!(
            maps.generics(),
            "<const N0: usize, S0: ::sce_forge_runtime::portable::MapStorage>"
        );
        assert_eq!(
            maps.param_type("amounts").as_deref(),
            Some("&::sce_forge_runtime::portable::BoundedMap<u32, i32, N0, S0>")
        );
        assert_eq!(
            maps.declare("    ", "ids", "ids", true).as_deref(),
            Some(
                "    let mut ids: ::sce_forge_runtime::portable::BoundedSet<u32, 5, \
                 <S0 as ::sce_forge_runtime::portable::MapStorage>::Owned, HighestIdAfterOrder> = \
                 ::sce_forge_runtime::portable::FromSeed::from_seed(amounts.derived_seed(0));\n"
            )
        );
        assert!(
            maps.order_defs().contains(
                "impl ::sce_forge_runtime::portable::MapOrder<u32> for HighestIdAfterOrder {"
            ),
            "{}",
            maps.order_defs()
        );
    }

    /// docs/adr/0108, D8 and docs/adr/0207, D8: a comparison that takes its
    /// caller's seed is no comparison a map calls with its two keys alone,
    /// and the algorithm that names it as an order is refused by name.
    #[test]
    fn an_order_whose_comparison_takes_a_seed_is_refused_by_name() {
        let refusal = fixture_maps("algorithm_highest_id.scxml", true)
            .expect_err("a seeded comparison orders no map")
            .to_string();
        assert!(
            refusal.contains("holds `ids` of set<uint32, order:After>[5]")
                && refusal.contains("builds a map of its own under the seed its caller hands it")
                && refusal.contains("(docs/adr/0207, D8)"),
            "{refusal}"
        );
    }

    /// The unit's own order of a text or a byte string is declared over every
    /// bound and storage of it, since the comparison is lent the text alone;
    /// a key that names a storage is declared over every storage, and any
    /// other key as it is held.
    #[test]
    fn the_units_own_order_is_declared_over_what_its_key_leaves_open() {
        let read = |text: &str| AlgorithmValueType::algorithm_from_attr(text).expect("a type");
        let storage = "SceStorage: ::sce_forge_runtime::portable::ListStorage";
        assert_eq!(
            order_key(
                &read("string[8]"),
                "::sce_forge_runtime::portable::SceString<8, SceStorage>"
            ),
            (
                "::sce_forge_runtime::portable::SceString<N, SceStorage>".to_string(),
                format!("<const N: usize, {storage}>")
            )
        );
        assert_eq!(
            order_key(&read("record:Entry"), "entry::Entry<SceStorage>"),
            (
                "entry::Entry<SceStorage>".to_string(),
                format!("<{storage}>")
            )
        );
        assert_eq!(
            order_key(&read("uint32"), "u32"),
            ("u32".to_string(), String::new())
        );
    }
}
