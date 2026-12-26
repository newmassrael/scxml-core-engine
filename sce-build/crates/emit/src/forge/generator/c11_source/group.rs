// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The gate groups of a printed C11 codec (docs/adr/0065 §6 R4b, R4c).
//!
//! A group is the elements one gate, or a disjunction of gates, decides
//! together. A C11 value holds it as one member, named as every printer names
//! it (`group_accessor`): a tagged struct, `{codec}_{group}_t`, of the kind of
//! the arm it holds and a union of a struct for each arm, each holding the
//! members present while the gates hold the arm's values, or the one arm's
//! struct where the group has one; the optional value of it where the gates
//! allow no arm. It is the shape the value already holds its variant in, and a
//! value holds no member of the group but in the arm that holds it, so no
//! value says a member is there that its gates leave out.
//!
//! An arm holds a number or an enum as its type, a byte string or a text in
//! the runtime's buffer of its bound (`sce_static_bytes_<N>_t`, the buffer a
//! value holds one a gate decides in), a body as its codec's struct, and a list
//! as the runtime's list of its entries (`{entry}_list_<N>_t`), and the two
//! lists of one count an arm holds together (docs/adr/0065 §6 R5) as one
//! member, `{codec}_{group}_{first}_{second}_t`, the two lists side by side,
//! as the Rust and the C++ value hold them as one `Aligned`. A source
//! presents the group as the value holds it where every member is a number or
//! an enum; where some member is not, as `{codec}_{group}_ref_t`, the same
//! kind and arms, each member presented as an element of its type is (a view,
//! the pair of a body's source, a list over a walk), so a source presents a
//! body or a list where it is held, with no copy (docs/adr/0081 §2).
//!
//! The encode derives every gate of the group from the arm the source
//! presents, and binds each member to the optional value an element a gate
//! decides is read into, absent where the arm holds none, so each statement
//! that reads a member reads it as it reads a gated element. The decode reads
//! a number into a local of its own, as it reads a number the encode derives,
//! and sets it in the arm once every field is read; it reads a byte string, a
//! text, a body or a list in place, into the arm the gates it read select,
//! which it opens before the first of them, as the value holds no copy of one
//! anywhere else.

use super::super::rust_source::{aligned_name, chain_optional_in, group_accessor, group_arm_name};
use super::super::*;
use super::{
    body_prefix, derived_local, field_reader, guarded, input_name, length_outside, walk_stem,
    BoundedList, BoundedView, HeldEntries, LawText, NamedPlace,
};
use crate::forge::codec_roles::{GateGroup, GateVar};
use crate::forge::encode_plan::{Bound, EncodePlan, Value};
use std::collections::BTreeMap;

/// What a member of a group holds, as the C11 printer holds and presents it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// A number or an enum: held and presented as its type, and read by the
    /// decode into a local of its own.
    Number,
    /// A byte string or a text: held in the runtime's buffer of its bound,
    /// presented as its view, and read by the decode in place.
    Bytes,
    /// A body: held as its codec's struct, presented as the pair of its
    /// source, and read by the decode in place.
    Body,
    /// A list: held as the runtime's list of its entries, presented as the
    /// list of its bound over a walk, and read by the decode in place.
    List,
}

impl Kind {
    /// What `value`, a member of a group, holds.
    fn of(value: &Value<'_>) -> Self {
        match value {
            Value::Scalar(_) => Kind::Number,
            Value::Bytes(_) | Value::Text(_) => Kind::Bytes,
            Value::Body { .. } => Kind::Body,
            Value::List { .. } => Kind::List,
        }
    }
}

/// A gate group of a codec as the C11 printer names it.
pub(super) struct Group<'g> {
    /// The group.
    pub(super) group: &'g GateGroup,
    /// The member of the value's struct that holds it, the function of a
    /// source's table that presents it, and the stem of the encode's local
    /// it is read into.
    pub(super) name: String,
    /// The prefix of the symbols it declares, `{snake}_{name}`.
    stem: String,
    /// Its tagged struct, or its one arm's struct.
    ty: String,
    /// The type a value holds it as: [`Self::ty`], or its optional value where
    /// the gates allow no arm.
    pub(super) held: String,
    /// The tagged struct, or the one arm's struct, a source presents it as:
    /// [`Self::ty`] where every member is a number or an enum.
    presented_ty: String,
    /// The type a source presents it as: [`Self::presented_ty`], or its
    /// optional value where the gates allow no arm.
    pub(super) presented: String,
    /// What each member holds, by its id.
    kinds: BTreeMap<String, Kind>,
    /// Each arm, in the group's order.
    arms: Vec<ArmName>,
}

/// One arm of a [`Group`].
struct ArmName {
    /// Its member of the tagged struct's union.
    member: String,
    /// Its constant of the group's kind type.
    kind: String,
    /// Its struct.
    ty: String,
    /// Its struct as a source presents it.
    presented: String,
}

/// The groups of `plan`, a codec whose symbols are named after `snake`.
pub(super) fn groups<'p>(plan: &'p EncodePlan<'_>, snake: &str) -> Vec<Group<'p>> {
    plan.groups()
        .iter()
        .map(|g| Group::of(plan, snake, g))
        .collect()
}

/// The members of the groups of `plan` the decode reads in place, by id, each
/// with the pointer it reads it through: the place in the arm the decode
/// opened ([`Group::opened`]).
pub(super) fn in_place(plan: &EncodePlan<'_>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for group in plan.groups() {
        for id in group.fields() {
            // The chain whose memberships are gates is read whole before the
            // arm it selects is known ([`chain_locals`]).
            if group.chain() == Some(id) {
                continue;
            }
            if Kind::of(&plan.value(field_of(plan, id))) != Kind::Number {
                out.insert(id.to_string(), pointer(id));
            }
        }
    }
    out
}

/// The chain of each group of its memberships of `plan` (docs/adr/0065 §6 R6),
/// by id, each with the local the decode reads it into: the arm that holds it
/// is the one its entries select, known once it is read, so the decode reads
/// it whole into the local and sets the arm from it ([`Group::chain_read`]).
pub(super) fn chain_locals(plan: &EncodePlan<'_>) -> BTreeMap<String, String> {
    plan.groups()
        .iter()
        .filter_map(GateGroup::chain)
        .map(|id| (id.to_string(), chain_local(id)))
        .collect()
}

/// The local the decode reads the chain `id` of a group of its memberships
/// into ([`chain_locals`]).
fn chain_local(id: &str) -> String {
    format!("_k_{}", filters::to_snake_case(id.to_string()))
}

/// The function that makes the entry of the kind `key` of the chain `chain`
/// of the codec `snake`, an entry whose identifier is all it is (docs/adr/0065
/// §6 R6a): what the encode writes at the place a value holds for it.
pub(super) fn named_entry_fn(snake: &str, chain: &str, key: u64) -> String {
    format!(
        "{snake}_{}_named_0x{key:x}",
        filters::to_snake_case(chain.to_string())
    )
}

/// The local the encode reads the place of the named entry of the chain `id`
/// into, where an arm holds it (docs/adr/0065 §6 R6a): the optional value of
/// a `uint64_t`, absent where the arm the value holds holds the chain whole.
pub(super) fn place_local(id: &str) -> String {
    format!("_place_{}", filters::to_snake_case(id.to_string()))
}

/// How an arm of a group of a chain's memberships holds the chain
/// (docs/adr/0065 §6 R6a, R6b).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ChainForm {
    /// The other entries and the place of the first entry of the kind among
    /// them, where the one gate on a bare entry holds (R6a): the entry's
    /// identifier is all it is, so the encode writes it at its place.
    Placed(u64),
    /// The chain whole, holding an entry of each kind the arm sets and of
    /// none it clears (R6b).
    Whole,
    /// The chain whole as [`ChainForm::Whole`], or none: the chain is gated
    /// itself, and the arm holds no kind of entry, which an absent chain holds
    /// none of either.
    Optional,
}

/// The pointer the decode reads the member `id` in place through.
fn pointer(id: &str) -> String {
    format!("_g_{}", filters::to_snake_case(id.to_string()))
}

/// The field of `plan` a group holds as `id`.
fn field_of<'m>(plan: &EncodePlan<'m>, id: &str) -> &'m CodecField {
    plan.model
        .fields
        .iter()
        .find(|f| f.id == id)
        .expect("a member of a group is a field of the codec")
}

impl<'g> Group<'g> {
    /// `group`, a group of the codec `snake` whose plan is `plan`.
    fn of(plan: &EncodePlan<'_>, snake: &str, group: &'g GateGroup) -> Self {
        let name = group_accessor(group);
        let ty = format!("{snake}_{name}_t");
        let optional = group.absent.is_some();
        let kinds: BTreeMap<String, Kind> = group
            .fields()
            .into_iter()
            .map(|id| (id.to_string(), Kind::of(&plan.value(field_of(plan, id)))))
            .collect();
        let by_ref = kinds.values().any(|kind| *kind != Kind::Number);
        let presented_ty = if by_ref {
            format!("{snake}_{name}_ref_t")
        } else {
            ty.clone()
        };
        let (held, presented) = if optional {
            let presented = if by_ref {
                format!("{snake}_{name}_ref_optional_t")
            } else {
                format!("{snake}_{name}_optional_t")
            };
            (format!("{snake}_{name}_optional_t"), presented)
        } else {
            (ty.clone(), presented_ty.clone())
        };
        let arms = group
            .arms
            .iter()
            .map(|arm| {
                let member = filters::to_snake_case(group_arm_name(group, arm));
                let (arm_ty, arm_presented) = if group.is_sum() {
                    let arm_ty = format!("{snake}_{name}_{member}_t");
                    let arm_presented = if by_ref {
                        format!("{snake}_{name}_{member}_ref_t")
                    } else {
                        arm_ty.clone()
                    };
                    (arm_ty, arm_presented)
                } else {
                    (ty.clone(), presented_ty.clone())
                };
                ArmName {
                    kind: format!("{snake}_{name}_{member}").to_uppercase(),
                    ty: arm_ty,
                    presented: arm_presented,
                    member,
                }
            })
            .collect();
        Group {
            group,
            stem: format!("{snake}_{name}"),
            name,
            ty,
            held,
            presented_ty,
            presented,
            kinds,
            arms,
        }
    }

    /// Whether a source presents the group other than as the value holds
    /// it: some member is not a number or an enum.
    fn by_ref(&self) -> bool {
        self.presented_ty != self.ty
    }

    /// What the member `id` holds.
    fn kind(&self, id: &str) -> Kind {
        *self.kinds.get(id).expect("a member of a group has a kind")
    }

    /// The group's struct inside `held`, an expression of [`Self::held`] or
    /// of [`Self::presented`]: the value of the optional one, where the gates
    /// allow no arm.
    fn base(&self, held: &str) -> String {
        if self.group.absent.is_some() {
            format!("{held}.value")
        } else {
            held.to_string()
        }
    }

    /// Whether `held`, an expression of [`Self::held`] or of
    /// [`Self::presented`], holds arm `i`, or `None` where it holds that arm
    /// in every value.
    fn arm_test(&self, i: usize, held: &str) -> Option<String> {
        let base = self.base(held);
        let kind = self
            .group
            .is_sum()
            .then(|| format!("{base}.kind == {}", self.arms[i].kind));
        match (self.group.absent.is_some(), kind) {
            (true, Some(kind)) => Some(format!("{held}.present && {kind}")),
            (true, None) => Some(format!("{held}.present")),
            (false, kind) => kind,
        }
    }

    /// Where `id` is one of the two lists of one count arm `i` holds together
    /// (docs/adr/0065 §6 R5): the member of the arm that holds the two, named
    /// as every printer names it ([`aligned_name`]), and the side of it that
    /// holds `id`, `first` or `second`.
    fn paired(&self, i: usize, id: &str) -> Option<(String, &'static str)> {
        let arm = &self.group.arms[i];
        let (first, _) = self.group.aligned.as_ref()?;
        let snake = |id: &str| filters::to_snake_case(id.to_string());
        if let Some(second) = self.group.second_of(arm, id) {
            return Some((aligned_name(&snake(id), &snake(second)), "first"));
        }
        self.group
            .is_second_in(arm, id)
            .then(|| (aligned_name(&snake(first), &snake(id)), "second"))
    }

    /// The type of the two lists of one count arm `i` holds as one member, the
    /// first `first` and the second `second`: as the value holds them, or,
    /// where `presented`, as a source presents them.
    fn pair_type(&self, first: &str, second: &str, presented: bool) -> String {
        let pair = aligned_name(
            &filters::to_snake_case(first.to_string()),
            &filters::to_snake_case(second.to_string()),
        );
        let stem = &self.stem;
        if presented {
            format!("{stem}_{pair}_ref_t")
        } else {
            format!("{stem}_{pair}_t")
        }
    }

    /// The two lists of one count some arm holds together, the first and the
    /// second, when one does (docs/adr/0065 §6 R5).
    fn pair(&self) -> Option<(&str, &str)> {
        let (first, second) = self.group.aligned.as_ref()?;
        self.group
            .arms
            .iter()
            .any(|arm| self.group.second_of(arm, first).is_some())
            .then_some((first.as_str(), second.as_str()))
    }

    /// Whether `id` is the chain whose memberships are gates of the group
    /// (docs/adr/0065 §6 R6).
    fn is_chain(&self, id: &str) -> bool {
        self.group.chain() == Some(id)
    }

    /// How arm `i` holds the chain whose memberships are gates of the group,
    /// where they are: the arm's kinds as `GateGroup::kinds_in` answers them,
    /// as every printer holds it (`rust_source::chain_arm_type`).
    pub(super) fn chain_form(&self, plan: &EncodePlan<'_>, i: usize) -> Option<ChainForm> {
        let chain = self.group.chain()?;
        let arm = &self.group.arms[i];
        let (held, _) = self.group.kinds_in(arm);
        Some(if self.group.member_is_bare() && !held.is_empty() {
            ChainForm::Placed(held[0])
        } else if chain_optional_in(self.group, field_of(plan, chain), arm) {
            ChainForm::Optional
        } else {
            ChainForm::Whole
        })
    }

    /// The prefix of the symbols of the group's chain `chain` every arm
    /// shares: `{stem}_{chain}`.
    fn chain_stem(&self, chain: &str) -> String {
        format!(
            "{}_{}",
            self.stem,
            filters::to_snake_case(chain.to_string())
        )
    }

    /// The prefix of the symbols of the chain `chain` as arm `i` holds it
    /// whole, refined by the arm's kinds: `{stem}_{arm}_{chain}`.
    fn chain_arm_stem(&self, i: usize, chain: &str) -> String {
        format!(
            "{}_{}_{}",
            self.stem,
            self.arms[i].member,
            filters::to_snake_case(chain.to_string())
        )
    }

    /// The list a source presents the other entries of a placed chain
    /// `chain` as (docs/adr/0065 §6 R6a): a list of the chain's entries, none
    /// to one fewer than the chain's most, the named entry being the other.
    fn rest_list(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
        snake: &str,
        chain: &str,
    ) -> BoundedList {
        let field = field_of(plan, chain);
        let mut list = BoundedList::of(plan, l, snake, field, &plan.value(field));
        list.base = format!("{}_rest_list", self.chain_stem(chain));
        list.bound = Bound {
            least: 0,
            most: list.bound.most.map(|most| most.saturating_sub(1)),
            ..list.bound
        };
        list
    }

    /// The type the value holds the member `id` of arm `i` in: the chain as
    /// the arm holds it ([`Self::chain_form`]), and any other member as its
    /// type is held ([`Self::held_type`]).
    fn member_held_type(&self, plan: &EncodePlan<'_>, l: &LangCtx, i: usize, id: &str) -> String {
        match self.chain_form(plan, i).filter(|_| self.is_chain(id)) {
            Some(ChainForm::Placed(_)) => format!("{}_placed_t", self.chain_stem(id)),
            Some(ChainForm::Optional) => format!("{}_optional_t", self.chain_stem(id)),
            Some(ChainForm::Whole) | None => self.held_type(plan, l, id),
        }
    }

    /// The type a source presents the member `id` of arm `i` as: the chain
    /// as the arm holds it, each made by a function that holds it to what the
    /// arm says of it, and any other member as an element of its type is
    /// presented ([`Self::presented_type`]).
    fn member_presented_type(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
        snake: &str,
        i: usize,
        id: &str,
    ) -> String {
        match self.chain_form(plan, i).filter(|_| self.is_chain(id)) {
            Some(ChainForm::Placed(_)) => format!("{}_placed_ref_t", self.chain_stem(id)),
            Some(ChainForm::Whole) => format!("{}_ref_t", self.chain_arm_stem(i, id)),
            Some(ChainForm::Optional) => format!("{}_ref_optional_t", self.chain_arm_stem(i, id)),
            None => self.presented_type(plan, l, snake, id),
        }
    }

    /// The member `id` of arm `i` inside `held`, an expression of
    /// [`Self::held`] or of [`Self::presented`] that holds that arm: both
    /// lay their arms out alike. One of two lists of one count is a side of
    /// the member that holds the two ([`Self::paired`]).
    fn member_of(&self, i: usize, id: &str, held: &str) -> String {
        let base = self.base(held);
        let id = match self.paired(i, id) {
            Some((pair, side)) => format!("{pair}.{side}"),
            None => filters::to_snake_case(id.to_string()),
        };
        if self.group.is_sum() {
            format!("{base}.arm.{}.{id}", self.arms[i].member)
        } else {
            format!("{base}.{id}")
        }
    }

    /// The type the value holds the member `id` in, in the arm that holds
    /// it.
    fn held_type(&self, plan: &EncodePlan<'_>, l: &LangCtx, id: &str) -> String {
        let field = field_of(plan, id);
        let fields = &plan.model.fields;
        match plan.value(field) {
            Value::Scalar(ty) => l.type_name(ty).into_owned(),
            Value::Bytes(_) | Value::Text(_) => {
                crate::forge::static_lowering::c_bytes_storage_type(c11_held_bytes(field, fields))
            }
            Value::Body { codec } => format!("{}_t", body_prefix(plan, codec)),
            Value::List { codec, .. } => crate::forge::static_lowering::c11_list_type(
                &format!("{}_t", body_prefix(plan, codec)),
                c11_held_entries(field, fields),
            ),
        }
    }

    /// The type a source presents the member `id` as, in the arm that holds
    /// it: an element of its type is presented so.
    fn presented_type(&self, plan: &EncodePlan<'_>, l: &LangCtx, snake: &str, id: &str) -> String {
        let field = field_of(plan, id);
        let value = plan.value(field);
        match &value {
            Value::Scalar(ty) => l.type_name(ty).into_owned(),
            Value::Bytes(_) | Value::Text(_) => BoundedView::of(l, snake, field, &value).ty(),
            Value::Body { codec } => format!("{}_source_ref_t", body_prefix(plan, codec)),
            Value::List { .. } => BoundedList::of(plan, l, snake, field, &value).ty(),
        }
    }

    /// The optional value of [`Self::presented_type`], which the encode binds
    /// the member `id` to: `{prefix}_some(..)` and `{prefix}_none()` make one,
    /// `{prefix}` the type less its `_t`.
    pub(super) fn member_optional(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
        snake: &str,
        id: &str,
    ) -> String {
        let field = field_of(plan, id);
        let value = plan.value(field);
        match &value {
            Value::Scalar(ty) => l.c11_codec_optional(ty, None).type_name,
            Value::Bytes(_) | Value::Text(_) => BoundedView::of(l, snake, field, &value).optional(),
            Value::Body { codec } => format!("{}_source_ref_optional_t", body_prefix(plan, codec)),
            Value::List { .. } => BoundedList::of(plan, l, snake, field, &value).optional(),
        }
    }

    /// The typedefs of the group, before the value's struct: the list type
    /// of each list it holds, the kind of its arms, a struct for each arm,
    /// the tagged struct, and the optional value of it where the gates allow
    /// no arm. Each member is held in the arm that holds it, always there
    /// in that arm.
    pub(super) fn declare(&self, plan: &EncodePlan<'_>, l: &LangCtx, snake: &str) -> String {
        let (name, ty) = (&self.name, &self.ty);
        let mut out = String::new();
        // The runtime's list of each list's entries, declared once whoever
        // holds one of its shape.
        for id in self.group.fields() {
            let field = field_of(plan, id);
            if let Value::List { codec, .. } = plan.value(field) {
                let entry = format!("{}_t", body_prefix(plan, codec));
                let capacity = c11_held_entries(field, &plan.model.fields);
                out.push_str(&crate::forge::static_lowering::c11_list_def(
                    &entry,
                    capacity,
                    &format!("A list of at most {capacity} entries of {entry}."),
                ));
                out.push_str("\n\n");
            }
        }
        // The two lists of one count an arm holds together, side by side.
        if let Some((first, second)) = self.pair() {
            out.push_str(&format!(
                "/* The `{first}` and `{second}` lists of the `{name}` group of {snake}_t,\n \
                 * of one count, which the frame writes once for both (docs/adr/0065 §6\n \
                 * R5). A value whose two lists differ in count is no value of\n \
                 * {snake}_t: its check refuses it. */\n\
                 typedef struct {{\n    {} first;\n    {} second;\n}} {};\n\n",
                self.held_type(plan, l, first),
                self.held_type(plan, l, second),
                self.pair_type(first, second, false)
            ));
        }
        // The chain whose memberships are gates: the optional value of its
        // list, which the decode reads a gated chain into and an arm that may
        // hold none holds it as, and the others and the place of the named
        // entry where the one gate on a bare entry holds (docs/adr/0065 §6 R6).
        if let Some(chain) = self.group.chain() {
            let list = self.held_type(plan, l, chain);
            let stem = self.chain_stem(chain);
            let forms: Vec<ChainForm> = (0..self.arms.len())
                .filter_map(|i| self.chain_form(plan, i))
                .collect();
            if field_of(plan, chain).present_if.is_some() || forms.contains(&ChainForm::Optional) {
                out.push_str(&format!(
                    "/* The `{chain}` chain of the `{name}` group of {snake}_t, absent where\n \
                     * its gate leaves it out. */\n\
                     SCE_OPTIONAL_DECLARE_NAMED({stem}_optional, {list})\n\n"
                ));
            }
            if let Some(ChainForm::Placed(key)) =
                forms.iter().find(|f| matches!(f, ChainForm::Placed(_)))
            {
                out.push_str(&format!(
                    "/* The `{chain}` chain of the `{name}` group of {snake}_t where it holds\n \
                     * the entry of the kind 0x{key:X}, whose identifier is all it is\n \
                     * (docs/adr/0065 §6 R6a): the other entries, and the place of the first\n \
                     * entry of the kind among them, no entry before it being of the kind. */\n\
                     typedef struct {{\n    {list} rest;\n    size_t place;\n}} {stem}_placed_t;\n\n"
                ));
            }
        }
        let fields = |i: usize| -> String {
            self.arm_fields(i, false, |id| self.member_held_type(plan, l, i, id))
        };
        self.declare_arms(&mut out, snake, ty, |arm| &arm.ty, fields);
        if self.group.absent.is_some() {
            out.push_str(&format!(
                "/* The `{name}` group of {snake}_t, absent where the gates allow no arm. */\n\
                 SCE_OPTIONAL_DECLARE_NAMED({snake}_{name}_optional, {ty})\n\n"
            ));
        }
        out
    }

    /// The typedefs a source presents the group by, after the value's
    /// struct: the view of each byte string and text and the list of each
    /// list it holds, with their optional values, which the encode binds a
    /// member to; and, where a source presents the group other than as the
    /// value holds it, a struct for each arm, the tagged struct and the
    /// optional value of it where the gates allow no arm.
    pub(super) fn declare_presented(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
        snake: &str,
    ) -> String {
        let value_ty = format!("{snake}_t");
        let mut out = String::new();
        for id in self.group.fields() {
            let field = field_of(plan, id);
            let value = plan.value(field);
            match &value {
                Value::Bytes(_) | Value::Text(_) => {
                    let view = BoundedView::of(l, snake, field, &value);
                    out.push_str(&view.declare(id, &value_ty));
                    out.push_str(&view.declare_optional());
                }
                // A list a group holds is held to no law
                // (`c11_source::positional_forms`).
                Value::List { .. } => {
                    let list = BoundedList::of(plan, l, snake, field, &value);
                    out.push_str(&list.declare(id, &value_ty, &LawText::default()));
                    out.push_str(&list.declare_optional());
                }
                Value::Scalar(_) | Value::Body { .. } => {}
            }
        }
        // The two lists of one count a source presents together, made by one
        // function that compares their counts, so every pair holds one count
        // and the encode over a source writes the count once, refusing nothing
        // of it, as the Rust and the C++ `Aligned::new` make one.
        if let Some((first, second)) = self.pair() {
            let (ty, a, b) = (
                self.pair_type(first, second, true),
                self.presented_type(plan, l, snake, first),
                self.presented_type(plan, l, snake, second),
            );
            let make = format!("{}_make", ty.trim_end_matches("_ref_t"));
            let name = &self.name;
            out.push_str(&format!(
                "/* The `{first}` and `{second}` lists of the `{name}` group a source of\n \
                 * {value_ty} presents, of one count (docs/adr/0065 §6 R5). A pair is made by\n \
                 * {make}, which refuses two lists of different counts, so every pair\n \
                 * holds one count and the encode over a source writes it once, refusing\n \
                 * nothing of it. */\n\
                 typedef struct {{\n    {a} first;\n    {b} second;\n}} {ty};\n\n\
                 /* Make `*out` the pair of `first` and `second`: SCE_FORGE_CODEC_OK, or\n \
                 * SCE_FORGE_CODEC_INCONSISTENT_SOURCE where their counts differ, `*out`\n \
                 * then as it was. */\n\
                 static inline sce_forge_codec_status_t {make}({ty} *out, {a} first, {b} second) {{\n    \
                 if (first.count != second.count) {{\n        \
                 return SCE_FORGE_CODEC_INCONSISTENT_SOURCE;\n    }}\n    \
                 out->first = first;\n    out->second = second;\n    \
                 return SCE_FORGE_CODEC_OK;\n\
                 }}\n\n"
            ));
        }
        // The chain whose memberships are gates, as each arm holds it, each
        // made by a function that holds it to what the arm says of its kinds,
        // so the arm the value holds and the chain the encode writes agree
        // (docs/adr/0065 §6 R6), as the Rust and the C++ `Placed::new` and
        // `Chain::new` make one.
        if let Some(chain) = self.group.chain() {
            let field = field_of(plan, chain);
            let list = BoundedList::of(plan, l, snake, field, &plan.value(field));
            let list_ty = list.ty();
            for i in 0..self.arms.len() {
                match self.chain_form(plan, i) {
                    Some(ChainForm::Placed(key)) => {
                        let rest = self.rest_list(plan, l, snake, chain);
                        out.push_str(&rest.declare(chain, &value_ty, &LawText::default()));
                        out.push_str(&self.placed_ref(
                            plan,
                            chain,
                            key,
                            &rest.ty(),
                            &list_ty,
                            &value_ty,
                        ));
                    }
                    Some(ChainForm::Whole) => {
                        out.push_str(&self.chain_ref(plan, i, chain, &list_ty, &value_ty));
                    }
                    Some(ChainForm::Optional) => {
                        out.push_str(&self.chain_ref(plan, i, chain, &list_ty, &value_ty));
                        let stem = self.chain_arm_stem(i, chain);
                        out.push_str(&format!(
                            "/* The `{chain}` chain of {stem}_ref_t, absent where its gate leaves\n \
                             * it out. */\n\
                             SCE_OPTIONAL_DECLARE_NAMED({stem}_ref_optional, {stem}_ref_t)\n\n"
                        ));
                    }
                    None => {}
                }
            }
        }
        if !self.by_ref() {
            return out;
        }
        let fields = |i: usize| -> String {
            self.arm_fields(i, true, |id| {
                self.member_presented_type(plan, l, snake, i, id)
            })
        };
        let ty = self.presented_ty.clone();
        self.declare_arms(&mut out, snake, &ty, |arm| &arm.presented, fields);
        if self.group.absent.is_some() {
            let name = &self.name;
            out.push_str(&format!(
                "/* The `{name}` group a source of {snake}_t presents, absent where the\n \
                 * gates allow no arm. */\n\
                 SCE_OPTIONAL_DECLARE_NAMED({snake}_{name}_ref_optional, {ty})\n\n"
            ));
        }
        out
    }

    /// The members of arm `i`, each a line of its struct of the type `ty`
    /// answers for its id, and two lists of one count one line of the type of
    /// the two ([`Self::pair_type`]), as a source presents them where
    /// `presented`.
    fn arm_fields(&self, i: usize, presented: bool, ty: impl Fn(&str) -> String) -> String {
        let arm = &self.group.arms[i];
        if arm.fields.is_empty() {
            return "    /* A C struct declares at least one member; the arm holds\n     \
                    * none. */\n    char _reserved;\n"
                .to_string();
        }
        arm.fields
            .iter()
            .filter(|id| !self.group.is_second_in(arm, id))
            .map(|id| match self.group.second_of(arm, id) {
                Some(second) => format!(
                    "    {} {};\n",
                    self.pair_type(id, second, presented),
                    aligned_name(
                        &filters::to_snake_case(id.clone()),
                        &filters::to_snake_case(second.to_string())
                    )
                ),
                None => format!("    {} {};\n", ty(id), filters::to_snake_case(id.clone())),
            })
            .collect()
    }

    /// Into `out`, the kind of the arms where the group has several, the
    /// struct of each arm, named as `arm_ty` answers and holding the lines
    /// `fields` answers, and the tagged struct `ty`; or the one arm's struct
    /// `ty`. The kind is declared once, for the value's struct, and a source's
    /// struct reads it there.
    fn declare_arms(
        &self,
        out: &mut String,
        snake: &str,
        ty: &str,
        arm_ty: impl Fn(&ArmName) -> &String,
        fields: impl Fn(usize) -> String,
    ) {
        let name = &self.name;
        let presented = ty != self.ty;
        let whose = if presented {
            format!("a source of {snake}_t presents")
        } else {
            format!("of {snake}_t")
        };
        let when = |i: usize| -> String {
            self.group
                .gates
                .iter()
                .zip(&self.group.arms[i].values)
                .map(|(gate, value)| {
                    if *value {
                        format!("`{gate}` holds")
                    } else {
                        format!("`{gate}` does not hold")
                    }
                })
                .collect::<Vec<_>>()
                .join(" and ")
        };
        if self.group.is_sum() {
            if !presented {
                let kinds: String = self
                    .arms
                    .iter()
                    .map(|arm| format!("    {},\n", arm.kind))
                    .collect();
                out.push_str(&format!(
                    "/* The arms of the `{name}` group of {snake}_t (docs/adr/0065 §6 R4). */\n\
                     typedef enum {{\n{kinds}}} {snake}_{name}_kind_t;\n\n"
                ));
            }
            let mut union = String::new();
            for (i, arm) in self.arms.iter().enumerate() {
                let arm_ty = arm_ty(arm);
                out.push_str(&format!(
                    "/* The `{name}` group {whose} where {}: the members present\n \
                     * then. */\n\
                     typedef struct {{\n{}}} {arm_ty};\n\n",
                    when(i),
                    fields(i),
                ));
                union.push_str(&format!("        {arm_ty} {};\n", arm.member));
            }
            out.push_str(&format!(
                "/* The `{name}` group {whose}: the arm the value holds, which `kind`\n \
                 * names, each the members present while the gates hold its values\n \
                 * (docs/adr/0065 §6 R4). */\n\
                 typedef struct {{\n    {snake}_{name}_kind_t kind;\n    union {{\n{union}    \
                 }} arm;\n}} {ty};\n\n"
            ));
        } else {
            out.push_str(&format!(
                "/* The `{name}` group {whose} where {}: the members present then\n \
                 * (docs/adr/0065 §6 R4). */\n\
                 typedef struct {{\n{}}} {ty};\n\n",
                when(0),
                fields(0)
            ));
        }
    }

    /// The type a source presents the chain `chain` as where the one gate on
    /// the bare entry of the kind `key` holds (docs/adr/0065 §6 R6a), the
    /// others presented as `rest`, its maker, and the function that presents
    /// the others as the list of the chain's entries, `list`, the encode walks.
    fn placed_ref(
        &self,
        plan: &EncodePlan<'_>,
        chain: &str,
        key: u64,
        rest: &str,
        list: &str,
        value_ty: &str,
    ) -> String {
        let stem = self.chain_stem(chain);
        let of_kind = super::entry_kind(plan, field_of(plan, chain), "rest.entry", "at");
        format!(
            "/* The `{chain}` chain a source of {value_ty} presents where it holds the\n \
             * entry of the kind 0x{key:X}, whose identifier is all it is (docs/adr/0065\n \
             * §6 R6a): the other entries, and the place of the first entry of the kind\n \
             * among them. It is made by {stem}_placed_make, which refuses a place past\n \
             * the others and an entry of the kind before it, so the encode writes the\n \
             * named entry at its place and refuses nothing of it. */\n\
             typedef struct {{\n    {rest} rest;\n    size_t place;\n}} {stem}_placed_ref_t;\n\n\
             /* Make `*out` the others `rest` with the named entry at `place` among\n \
             * them: SCE_FORGE_CODEC_OK, or SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where\n \
             * `place` is past the others or an entry before it is of the kind, `*out`\n \
             * then as it was. */\n\
             static inline sce_forge_codec_status_t {stem}_placed_make(\
             {stem}_placed_ref_t *out, {rest} rest, size_t place) {{\n    \
             size_t i = 0;\n    \
             if (place > rest.count) {{\n        \
             return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;\n    }}\n    \
             for (const void *at = rest.walk->begin(rest.ctx); at != NULL && i < place; \
             at = rest.walk->next(rest.ctx, at)) {{\n        \
             if ({of_kind} == 0x{key:X}ull) {{\n            \
             return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;\n        }}\n        \
             ++i;\n    }}\n    \
             out->rest = rest;\n    out->place = place;\n    \
             return SCE_FORGE_CODEC_OK;\n\
             }}\n\n\
             /* The others of a placed `{chain}` as the list of the chain's entries\n \
             * the encode walks: the same walk, context, entries and count. */\n\
             static inline {list} {stem}_rest_as_list({rest} rest) {{\n    \
             {list} list;\n    \
             memset(&list, 0, sizeof list);\n    \
             list.walk = rest.walk;\n    list.ctx = rest.ctx;\n    \
             list.entry = rest.entry;\n    list.count = rest.count;\n    \
             return list;\n\
             }}\n\n"
        )
    }

    /// The type a source presents the chain `chain` as where arm `i` holds it
    /// whole (docs/adr/0065 §6 R6b), the list of its entries `list` refined by
    /// the arm's kinds, and its maker, which refuses a chain that lacks an
    /// entry of a kind the arm sets or holds one of a kind it clears.
    fn chain_ref(
        &self,
        plan: &EncodePlan<'_>,
        i: usize,
        chain: &str,
        list: &str,
        value_ty: &str,
    ) -> String {
        let stem = self.chain_arm_stem(i, chain);
        let (holds, lacks) = self.group.kinds_in(&self.group.arms[i]);
        let of_kind = super::entry_kind(plan, field_of(plan, chain), "list.entry", "at");
        let kinds = |keys: &[u64]| -> String {
            keys.iter()
                .map(|key| format!("0x{key:X}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut said = Vec::new();
        if !holds.is_empty() {
            said.push(format!("an entry of each kind of {}", kinds(&holds)));
        }
        if !lacks.is_empty() {
            said.push(format!("none of {}", kinds(&lacks)));
        }
        let mut locals = String::new();
        let mut notes = String::new();
        let mut wrong = Vec::new();
        for key in holds.iter().chain(&lacks) {
            locals.push_str(&format!("    bool has_0x{key:x} = false;\n"));
            notes.push_str(&format!(
                "        if (kind == 0x{key:X}ull) {{\n            has_0x{key:x} = true;\n        }}\n"
            ));
        }
        wrong.extend(holds.iter().map(|key| format!("!has_0x{key:x}")));
        wrong.extend(lacks.iter().map(|key| format!("has_0x{key:x}")));
        let walk = if notes.is_empty() {
            String::new()
        } else {
            format!(
                "{locals}    for (const void *at = list.walk->begin(list.ctx); at != NULL; \
                 at = list.walk->next(list.ctx, at)) {{\n        \
                 const uint64_t kind = {of_kind};\n\
                 {notes}    }}\n    \
                 if ({}) {{\n        \
                 return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;\n    }}\n",
                wrong.join(" || ")
            )
        };
        let name = &self.name;
        format!(
            "/* The `{chain}` chain a source of {value_ty} presents in the `{}` arm of\n \
             * its `{name}` group: the chain whole, holding {} (docs/adr/0065 §6 R6b).\n \
             * It is made by {stem}_make, which refuses a chain that does not, so the\n \
             * arm and the chain the encode writes agree. */\n\
             typedef struct {{\n    {list} list;\n}} {stem}_ref_t;\n\n\
             /* Make `*out` the chain `list`: SCE_FORGE_CODEC_OK, or\n \
             * SCE_FORGE_CODEC_PRESENT_IF_MISMATCH where its kinds are not the arm's,\n \
             * `*out` then as it was. */\n\
             static inline sce_forge_codec_status_t {stem}_make({stem}_ref_t *out, {list} list) {{\n\
             {walk}    out->list = list;\n    \
             return SCE_FORGE_CODEC_OK;\n\
             }}\n\n",
            self.arms[i].member,
            said.join(" and ")
        )
    }

    /// The function of the value's table that presents the group, after the
    /// value's struct: the group as the struct holds it, or, where a source
    /// presents it otherwise, each member of the arm the struct holds
    /// presented where it is held, a view of a buffer, the pair of a body's
    /// source over the body, and a list over a walk of the list the arm holds,
    /// whose begin and next come first.
    pub(super) fn reader(&self, plan: &EncodePlan<'_>, l: &LangCtx, snake: &str) -> String {
        let name = &self.name;
        let value = format!("{snake}_t");
        if !self.by_ref() {
            return format!(
                "/* The `{name}` group of the {value} at `ctx`. */\n\
                 static inline {held} {reader}(const void *ctx) {{\n    \
                 return ((const {value} *)ctx)->{name};\n\
                 }}\n\n",
                held = self.held,
                reader = field_reader(snake, name)
            );
        }
        let held = format!("self->{name}");
        let mut walks = String::new();
        let mut statics = String::new();
        let mut arms = String::new();
        for (i, arm) in self.group.arms.iter().enumerate() {
            let mut set = String::new();
            for id in &arm.fields {
                let from = self.member_of(i, id, &held);
                let to = self.member_of(i, id, "ref");
                let field = field_of(plan, id);
                let member = plan.value(field);
                match &member {
                    Value::Scalar(_) => set.push_str(&format!("    {to} = {from};\n")),
                    Value::Bytes(_) | Value::Text(_) => {
                        let view = BoundedView::of(l, snake, field, &member);
                        let data = if view.text {
                            format!("(const char *){from}.data")
                        } else {
                            format!("{from}.data")
                        };
                        set.push_str(&format!(
                            "    {to}.data = {data};\n    {to}.len = {from}.len;\n"
                        ));
                    }
                    Value::Body { codec } => set.push_str(&format!(
                        "    {to}.table = {}_value_source();\n    {to}.ctx = &{from};\n",
                        body_prefix(plan, codec)
                    )),
                    Value::List { codec, .. } => {
                        let entry = body_prefix(plan, codec);
                        let walk = self.walk(snake, i, id);
                        let label = filters::to_snake_case(id.clone());
                        // The chain whose memberships are gates as the arm
                        // holds it: its others, walked, and its place; the
                        // chain whole; or that where it is present.
                        let form = self.chain_form(plan, i).filter(|_| self.is_chain(id));
                        let (from, to, present) = match form {
                            Some(ChainForm::Placed(_)) => {
                                set.push_str(&format!("    {to}.place = {from}.place;\n"));
                                (format!("{from}.rest"), format!("{to}.rest"), None)
                            }
                            Some(ChainForm::Whole) => (from, format!("{to}.list"), None),
                            Some(ChainForm::Optional) => (
                                format!("{from}.value"),
                                format!("{to}.value.list"),
                                Some((format!("{from}.present"), format!("{to}.present"))),
                            ),
                            None => (from, to, None),
                        };
                        walks.push_str(&format!(
                            "/* The first entry of the `{label}` of the `{name}` group of the\n \
                             * {value} at `ctx`, or NULL where it holds none. */\n\
                             static inline const void *{walk}_begin(const void *ctx) {{\n    \
                             const {value} *self = (const {value} *)ctx;\n    \
                             return {from}.len > 0u ? (const void *)&{from}.data[0] : NULL;\n\
                             }}\n\n\
                             /* The entry after `entry` of the `{label}` of the `{name}` group of\n \
                             * the {value} at `ctx`, or NULL where `entry` is its last. */\n\
                             static inline const void *{walk}_next(const void *ctx, \
                             const void *entry) {{\n    \
                             const {value} *self = (const {value} *)ctx;\n    \
                             const {entry}_t *at = (const {entry}_t *)entry + 1;\n    \
                             return at < {from}.data + {from}.len ? (const void *)at : NULL;\n\
                             }}\n\n"
                        ));
                        statics.push_str(&format!(
                            "    static const sce_forge_walk_t {walk}_walk = {{\n        \
                             {walk}_begin,\n        {walk}_next,\n    }};\n"
                        ));
                        let made = format!(
                            "    {to}.walk = &{walk}_walk;\n    {to}.ctx = ctx;\n    \
                             {to}.entry = {entry}_value_source();\n    {to}.count = {from}.len;\n"
                        );
                        set.push_str(&match present {
                            Some((held, presented)) => {
                                guarded(&held, &format!("    {presented} = true;\n{made}"))
                            }
                            None => made,
                        });
                    }
                }
            }
            if set.is_empty() {
                continue;
            }
            arms.push_str(&match self.arm_test(i, &held) {
                Some(test) => guarded(&test, &set),
                None => set,
            });
        }
        let mut open = String::new();
        if self.group.absent.is_some() {
            open.push_str(&format!(
                "    if (!{held}.present) {{\n        return ref;\n    }}\n    ref.present = true;\n"
            ));
        }
        if self.group.is_sum() {
            open.push_str(&format!(
                "    {}.kind = {}.kind;\n",
                self.base("ref"),
                self.base(&held)
            ));
        }
        format!(
            "{walks}/* The `{name}` group of the {value} at `ctx`, each member presented\n \
             * where the value holds it. */\n\
             static inline {presented} {reader}(const void *ctx) {{\n\
             {statics}    const {value} *self = (const {value} *)ctx;\n    \
             {presented} ref;\n    \
             memset(&ref, 0, sizeof ref);\n\
             {open}{arms}    return ref;\n\
             }}\n\n",
            presented = self.presented,
            reader = field_reader(snake, name)
        )
    }

    /// The stem of the walk of the list `id` of arm `i`, over the value
    /// ([`walk_stem`]).
    fn walk(&self, snake: &str, i: usize, id: &str) -> String {
        let id = filters::to_snake_case(id.to_string());
        if self.group.is_sum() {
            walk_stem(
                snake,
                &format!("{}_{}_{id}", self.name, self.arms[i].member),
            )
        } else {
            walk_stem(snake, &format!("{}_{id}", self.name))
        }
    }

    /// What the encode binds the member `id` to, off `held`, the group as a
    /// source presents it: the optional value of what it presents
    /// ([`Self::member_optional`]), present where the arm `held` holds holds
    /// `id` and absent where it holds none.
    pub(super) fn member_read(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
        snake: &str,
        id: &str,
        held: &str,
    ) -> String {
        let optional = self.member_optional(plan, l, snake, id);
        let prefix = optional.trim_end_matches("_t");
        let mut read = format!("{prefix}_none()");
        for (i, arm) in self.group.arms.iter().enumerate().rev() {
            if !arm.fields.iter().any(|f| f == id) {
                continue;
            }
            let member = self.member_of(i, id, held);
            // The chain whose memberships are gates is walked as the list of
            // its entries, the named entry's place read apart ([`Self::place_read`]).
            let some = match self.chain_form(plan, i).filter(|_| self.is_chain(id)) {
                Some(ChainForm::Placed(_)) => format!(
                    "{prefix}_some({}_rest_as_list({member}.rest))",
                    self.chain_stem(id)
                ),
                Some(ChainForm::Whole) => format!("{prefix}_some({member}.list)"),
                Some(ChainForm::Optional) => format!(
                    "({member}.present ? {prefix}_some({member}.value.list) : {prefix}_none())"
                ),
                None => format!("{prefix}_some({member})"),
            };
            read = match self.arm_test(i, held) {
                Some(test) => format!("({test} ? {some} : {read})"),
                None => some,
            };
        }
        read
    }

    /// Where an arm of the group holds the others of its chain and the place of
    /// the named entry among them (docs/adr/0065 §6 R6a), what the encode
    /// reads that place as off `held`, the group as a source presents it: the
    /// optional value of a `uint64_t`, present where the value holds that arm.
    pub(super) fn place_read(&self, plan: &EncodePlan<'_>, held: &str) -> Option<String> {
        let chain = self.group.chain()?;
        let i = (0..self.arms.len())
            .find(|&i| matches!(self.chain_form(plan, i), Some(ChainForm::Placed(_))))?;
        let some = format!(
            "sce_optional_uint64_some((uint64_t){}.place)",
            self.member_of(i, chain, held)
        );
        Some(match self.arm_test(i, held) {
            Some(test) => format!("({test} ? {some} : sce_optional_uint64_none())"),
            None => some,
        })
    }

    /// Whether the gate at `gate` among the group's holds where a source
    /// presents `held`, the group as it presents it: the value holds an arm
    /// that sets it, or no arm where the gates the value then has set it. A C
    /// expression of `bool`'s value.
    pub(super) fn gate_value(&self, gate: usize, held: &str) -> String {
        let mut tests: Vec<String> = Vec::new();
        for (i, arm) in self.group.arms.iter().enumerate() {
            if !arm.values[gate] {
                continue;
            }
            tests.push(self.arm_test(i, held).unwrap_or_else(|| "1".to_string()));
        }
        if self
            .group
            .absent
            .as_ref()
            .is_some_and(|absent| absent[gate])
        {
            tests.push(format!("!{held}.present"));
        }
        // An arm's test may be a conjunction (`present && kind == ...`):
        // each is parenthesised where it is joined, so the disjunction states
        // its grouping rather than leaning on `&&` binding tighter, which
        // `-Wparentheses` asks of every such mix.
        match tests.as_slice() {
            [] => "0".to_string(),
            [only] => format!("({only})"),
            _ => format!(
                "({})",
                tests
                    .iter()
                    .map(|test| format!("({test})"))
                    .collect::<Vec<_>>()
                    .join(" || ")
            ),
        }
    }

    /// The statements of the value's check that hold each member of the arm
    /// the value holds to what its type holds: a byte string or a text within
    /// its view's bound and the buffer's, a text UTF-8, a list within its
    /// bound and the list's and each entry a value of its codec, and a body a
    /// value of its codec, each by the check the element of its type has
    /// (docs/adr/0081 §2). Empty where every member is a number or an enum.
    pub(super) fn check(&self, plan: &EncodePlan<'_>, l: &LangCtx, snake: &str) -> String {
        let held = format!("self->{}", self.name);
        let mut out = String::new();
        for (i, arm) in self.group.arms.iter().enumerate() {
            let mut checks = String::new();
            for id in &arm.fields {
                let at = self.member_of(i, id, &held);
                let field = field_of(plan, id);
                let member = plan.value(field);
                match &member {
                    Value::Scalar(_) => {}
                    Value::Bytes(_) | Value::Text(_) => {
                        let view = BoundedView::of(l, snake, field, &member);
                        let capacity = u64::from(c11_held_bytes(field, &plan.model.fields));
                        let most = view.bound.most.map_or(capacity, |most| most.min(capacity));
                        if let Some(outside) =
                            length_outside(&format!("{at}.len"), view.bound.least, Some(most))
                        {
                            checks.push_str(&format!(
                                "    if ({outside}) {{\n        \
                                 return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;\n    }}\n"
                            ));
                        }
                        if view.text {
                            checks.push_str(&format!(
                                "    if (!sce_forge_is_valid_utf8({at}.data, {at}.len)) {{\n        \
                                 return SCE_FORGE_CODEC_INVALID_UTF8;\n    }}\n"
                            ));
                        }
                    }
                    Value::Body { codec } => checks.push_str(&format!(
                        "    SCE_FORGE_TRY_WRITE({}_check_value(&{at}));\n",
                        body_prefix(plan, codec)
                    )),
                    Value::List { .. } if self.is_chain(id) => {
                        checks.push_str(&self.chain_checks(plan, l, snake, i, id, &at));
                    }
                    Value::List { codec, .. } => {
                        let list = BoundedList::of(plan, l, snake, field, &member);
                        let capacity = u64::from(c11_held_entries(field, &plan.model.fields));
                        let most = list.bound.most.map_or(capacity, |most| most.min(capacity));
                        checks.push_str(&format!(
                            "    if (!sce_forge_length_within_bound({at}.len, {most})) {{\n        \
                             return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;\n    }}\n"
                        ));
                        if list.bound.least > 0 {
                            checks.push_str(&format!(
                                "    if ({at}.len < {}u) {{\n        \
                                 return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;\n    }}\n",
                                list.bound.least
                            ));
                        }
                        checks.push_str(&format!(
                            "    for (size_t _i = 0; _i < {at}.len; ++_i) {{\n        \
                             SCE_FORGE_TRY_WRITE({}_check_value(&{at}.data[_i]));\n    }}\n",
                            body_prefix(plan, codec)
                        ));
                    }
                }
            }
            // Two lists of one count hold one count: the frame writes it once.
            let pair = self.pair().and_then(|(first, _)| {
                self.group
                    .second_of(arm, first)
                    .map(|second| (first, second))
            });
            if let Some((first, second)) = pair {
                checks.push_str(&format!(
                    "    if ({}.len != {}.len) {{\n        \
                     return SCE_FORGE_CODEC_INCONSISTENT_SOURCE;\n    }}\n",
                    self.member_of(i, first, &held),
                    self.member_of(i, second, &held)
                ));
            }
            if checks.is_empty() {
                continue;
            }
            out.push_str(&match self.arm_test(i, &held) {
                Some(test) => guarded(&test, &checks),
                None => checks,
            });
        }
        out
    }

    /// The statements of the value's check that hold the chain `id` whose
    /// memberships are gates, as arm `i` holds it at `member`, to what the arm
    /// says of it (docs/adr/0065 §6 R6): its count within its bound, the
    /// others of a placed chain within one fewer, and each entry a value of its
    /// codec; the place of the named entry within the others and no entry
    /// before it of the kind; and an entry of each kind the arm sets and none
    /// of a kind it clears. A value that holds otherwise is no value of the
    /// codec, refused as a decode refuses a frame whose chain disagrees with
    /// what it gates.
    fn chain_checks(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
        snake: &str,
        i: usize,
        id: &str,
        member: &str,
    ) -> String {
        let field = field_of(plan, id);
        let Value::List { codec, bound, .. } = plan.value(field) else {
            unreachable!("the chain whose memberships are gates is a list")
        };
        let entry = body_prefix(plan, codec);
        let capacity = u64::from(c11_held_entries(field, &plan.model.fields));
        let kind_of = |at: &str| {
            super::entry_kind(
                plan,
                field,
                &format!("{entry}_value_source()"),
                &format!("&{at}.data[_i]"),
            )
        };
        let mismatch = "        return SCE_FORGE_CODEC_PRESENT_IF_MISMATCH;\n";
        let bounded = |at: &str, bound: Bound| -> String {
            let most = bound.most.map_or(capacity, |most| most.min(capacity));
            let mut out = format!(
                "    if (!sce_forge_length_within_bound({at}.len, {most})) {{\n        \
                 return SCE_FORGE_CODEC_TOO_MANY_ELEMENTS;\n    }}\n"
            );
            if bound.least > 0 {
                out.push_str(&format!(
                    "    if ({at}.len < {}u) {{\n        \
                     return SCE_FORGE_CODEC_LENGTH_OUT_OF_RANGE;\n    }}\n",
                    bound.least
                ));
            }
            out.push_str(&format!(
                "    for (size_t _i = 0; _i < {at}.len; ++_i) {{\n        \
                 SCE_FORGE_TRY_WRITE({entry}_check_value(&{at}.data[_i]));\n    }}\n"
            ));
            out
        };
        let kinds = |at: &str| -> String {
            let (holds, lacks) = self.group.kinds_in(&self.group.arms[i]);
            if holds.is_empty() && lacks.is_empty() {
                return String::new();
            }
            let mut out = String::new();
            let mut notes = String::new();
            for key in holds.iter().chain(&lacks) {
                out.push_str(&format!("    bool _has_0x{key:x} = false;\n"));
                notes.push_str(&format!(
                    "        if ({} == 0x{key:X}ull) {{\n            _has_0x{key:x} = true;\n        }}\n",
                    kind_of(at)
                ));
            }
            let wrong: Vec<String> = holds
                .iter()
                .map(|key| format!("!_has_0x{key:x}"))
                .chain(lacks.iter().map(|key| format!("_has_0x{key:x}")))
                .collect();
            out.push_str(&format!(
                "    for (size_t _i = 0; _i < {at}.len; ++_i) {{\n{notes}    }}\n    \
                 if ({}) {{\n{mismatch}    }}\n",
                wrong.join(" || ")
            ));
            out
        };
        match self.chain_form(plan, i) {
            Some(ChainForm::Placed(key)) => {
                let rest = format!("{member}.rest");
                let mut out = bounded(&rest, self.rest_list(plan, l, snake, id).bound);
                out.push_str(&format!(
                    "    if ({member}.place > {rest}.len) {{\n{mismatch}    }}\n    \
                     for (size_t _i = 0; _i < {member}.place; ++_i) {{\n        \
                     if ({} == 0x{key:X}ull) {{\n    {mismatch}        }}\n    }}\n",
                    kind_of(&rest)
                ));
                out
            }
            Some(ChainForm::Whole) => format!("{}{}", bounded(member, bound), kinds(member)),
            Some(ChainForm::Optional) => {
                let value = format!("{member}.value");
                guarded(
                    &format!("{member}.present"),
                    &format!("{}{}", bounded(&value, bound), kinds(&value)),
                )
            }
            None => unreachable!("a group of a chain's memberships holds the chain in each arm"),
        }
    }

    /// Where the decode reads some member of the group in place, the field
    /// before whose decode it opens the group and the statements that open
    /// it: the group zeroed, the arm the gates it read select set, and a
    /// pointer to each member read in place set to its place in that arm, or
    /// left null where the arm holds none, whose own gate then leaves it
    /// unread. Every gate of the group is a flag of a carrier the decode has
    /// read, or an input it is handed, before the first member a gate decides
    /// (docs/adr/0065 §6 R4b, R4c). Each statement after the first is
    /// indented as the decode's own; the template indents the first.
    pub(super) fn opened(&self, plan: &EncodePlan<'_>, l: &LangCtx) -> Option<(String, String)> {
        // A group of a chain's memberships is opened once the chain is read
        // ([`Self::chain_read`]).
        if self.group.chain().is_some() {
            return None;
        }
        let first = plan.model.fields.iter().find(|f| {
            self.kinds
                .get(&f.id)
                .is_some_and(|kind| *kind != Kind::Number)
        })?;
        let name = &self.name;
        let held = format!("out->{name}");
        let mut out = format!(
            "/* The `{name}` group the gates the decode read select (docs/adr/0065\n     \
             * §6 R4), opened before the members it reads in place. */\n    \
             memset(&{held}, 0, sizeof {held});\n"
        );
        for id in self.group.fields() {
            if self.kind(id) != Kind::Number {
                out.push_str(&format!(
                    "    {} *{} = NULL;\n",
                    self.held_type(plan, l, id),
                    pointer(id)
                ));
            }
        }
        out.push_str(&self.select(plan, |i| {
            let mut set = self.arm_set(i, &held);
            for id in &self.group.arms[i].fields {
                if self.kind(id) != Kind::Number {
                    set.push_str(&format!(
                        "        {} = &{};\n",
                        pointer(id),
                        self.member_of(i, id, &held)
                    ));
                }
            }
            set
        }));
        Some((first.id.clone(), out.trim_end().to_string()))
    }

    /// Where the group's gates are memberships of a chain (docs/adr/0065 §6
    /// R6), the chain, the statements before its decode and those after it.
    /// The arm that holds the chain is the one its entries select, so the
    /// decode reads it whole into a local of its own ([`chain_locals`]) and
    /// opens the group once it is read: the group zeroed, the arm the kinds the
    /// decode noted select set, the chain set in it as the arm holds it, and a
    /// pointer to each other member read in place set to its place there, or
    /// left null where the arm holds none. Each statement after the first is
    /// indented as the decode's own; the template indents the first.
    pub(super) fn chain_read(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
    ) -> Option<(String, String, String)> {
        let chain = self.group.chain()?;
        let name = &self.name;
        let held = format!("out->{name}");
        let local = chain_local(chain);
        let gated = field_of(plan, chain).present_if.is_some();
        let (local_ty, read) = if gated {
            (
                format!("{}_optional_t", self.chain_stem(chain)),
                format!("{local}.value"),
            )
        } else {
            (self.held_type(plan, l, chain), local.clone())
        };
        let mut before = format!(
            "/* The `{chain}` chain, read whole before the `{name}` group it decides\n     \
             * is opened in the arm its entries select (docs/adr/0065 §6 R6). */\n    \
             {local_ty} {local};\n    \
             memset(&{local}, 0, sizeof {local});\n    \
             memset(&{held}, 0, sizeof {held});\n"
        );
        let in_place: Vec<&str> = self
            .group
            .fields()
            .into_iter()
            .filter(|id| !self.is_chain(id) && self.kind(id) != Kind::Number)
            .collect();
        for id in &in_place {
            before.push_str(&format!(
                "    {} *{} = NULL;\n",
                self.held_type(plan, l, id),
                pointer(id)
            ));
        }
        let after = self.select(plan, |i| {
            let mut set = self.arm_set(i, &held);
            set.push_str(&self.chain_set(plan, i, chain, &held, &local, &read));
            for id in &self.group.arms[i].fields {
                if in_place.contains(&id.as_str()) {
                    set.push_str(&format!(
                        "        {} = &{};\n",
                        pointer(id),
                        self.member_of(i, id, &held)
                    ));
                }
            }
            set
        });
        let after = format!(
            "/* The `{name}` group in the arm the kinds of the `{chain}` chain the\n     \
             * decode noted select (docs/adr/0065 §6 R6). */\n{after}"
        );
        Some((
            chain.to_string(),
            before.trim_end().to_string(),
            after.trim_start().trim_end().to_string(),
        ))
    }

    /// The statements that set the chain `chain` in arm `i` of the group the
    /// decode opened at `held` from `local`, the local the decode read it
    /// into, whose list is `read`: as the arm holds it ([`Self::chain_form`]),
    /// the others and the place of the first entry of the named kind among
    /// them, the list whole, or the optional value whole.
    fn chain_set(
        &self,
        plan: &EncodePlan<'_>,
        i: usize,
        chain: &str,
        held: &str,
        local: &str,
        read: &str,
    ) -> String {
        let at = self.member_of(i, chain, held);
        match self.chain_form(plan, i) {
            Some(ChainForm::Placed(key)) => {
                let field = field_of(plan, chain);
                let Value::List { codec, .. } = plan.value(field) else {
                    unreachable!("the chain whose memberships are gates is a list")
                };
                let kind = super::entry_kind(
                    plan,
                    field,
                    &format!("{}_value_source()", body_prefix(plan, codec)),
                    &format!("&{read}.data[_place]"),
                );
                format!(
                    "        {{\n            \
                     size_t _place = 0;\n            \
                     while (_place < {read}.len && {kind} != 0x{key:X}ull) {{\n                \
                     ++_place;\n            }}\n            \
                     {at}.place = _place;\n            \
                     for (size_t _i = 0; _i < {read}.len; ++_i) {{\n                \
                     if (_i != _place) {{\n                    \
                     {at}.rest.data[{at}.rest.len] = {read}.data[_i];\n                    \
                     {at}.rest.len++;\n                }}\n            }}\n        \
                     }}\n"
                )
            }
            Some(ChainForm::Whole) => format!("        {at} = {read};\n"),
            Some(ChainForm::Optional) => format!("        {at} = {local};\n"),
            None => String::new(),
        }
    }

    /// The statements that make the value's group of what the decode of the
    /// codec `plan` read, once every field is read. Where the decode read no
    /// member in place: the arm the gates it read select, each flag tested on
    /// the carrier the decode read it into and each input as the decode is
    /// handed it, no arm where they select none, and each member set from the
    /// local the decode read it into ([`derived_local`]). Where it read some
    /// in place, it opened the arm before them ([`Self::opened`]), and each
    /// number is set in the arm it opened; empty where the group holds no
    /// number.
    pub(super) fn decoded(&self, plan: &EncodePlan<'_>) -> String {
        let name = &self.name;
        let held = format!("out->{name}");
        let numbers = |i: usize, indent: &str| -> String {
            self.group.arms[i]
                .fields
                .iter()
                .filter(|id| self.kind(id) == Kind::Number)
                .map(|id| {
                    format!(
                        "{indent}{} = {};\n",
                        self.member_of(i, id, &held),
                        derived_local(id)
                    )
                })
                .collect()
        };
        if self.kinds.values().any(|kind| *kind != Kind::Number) {
            let mut sets = String::new();
            for i in 0..self.group.arms.len() {
                let set = numbers(i, "        ");
                if set.is_empty() {
                    continue;
                }
                sets.push_str(&match self.arm_test(i, &held) {
                    Some(test) => format!("    if ({test}) {{\n{set}    }}\n"),
                    None => numbers(i, "    "),
                });
            }
            if sets.is_empty() {
                return String::new();
            }
            return format!(
                "/* The numbers of the `{name}` group, read into locals, set in the arm\n     \
                 * the decode opened (docs/adr/0065 §6 R4). */\n{sets}"
            );
        }
        let mut out = format!(
            "/* The `{name}` group the gates the decode read select (docs/adr/0065\n     \
             * §6 R4). */\n    \
             memset(&{held}, 0, sizeof {held});\n"
        );
        out.push_str(&self.select(plan, |i| {
            let mut set = self.arm_set(i, &held);
            set.push_str(&numbers(i, "        "));
            set
        }));
        out
    }

    /// The statements that say the decode's value of the group, `held`, holds
    /// arm `i`: present where the gates allow no arm, and its kind where the
    /// group has several.
    fn arm_set(&self, i: usize, held: &str) -> String {
        let mut set = String::new();
        if self.group.absent.is_some() {
            set.push_str(&format!("        {held}.present = true;\n"));
        }
        if self.group.is_sum() {
            set.push_str(&format!(
                "        {}.kind = {};\n",
                self.base(held),
                self.arms[i].kind
            ));
        }
        set
    }

    /// The arm the gates the decode of `plan` read select, each arm's
    /// statements those `set` answers for its place: an `if` for each arm the
    /// gates may not select, the statements alone of the last where they
    /// select one always, and nothing where they select none.
    ///
    /// The arms stand side by side, the one selected leaving them. An `else
    /// if` stands within the `if` before it, a level of nesting for each arm
    /// that a compiler has to read (docs/adr/0245), and a group has an arm for
    /// each way its gates may stand.
    fn select(&self, plan: &EncodePlan<'_>, set: impl Fn(usize) -> String) -> String {
        let last = self.arms.len() - 1;
        // Whether the gates select the last arm where they select no other.
        let always = self.group.absent.is_none();
        let several = last > 0;
        let mut out = String::from(if several { "    do {\n" } else { "" });
        for (i, arm) in self.group.arms.iter().enumerate() {
            let set = set(i);
            if i == last && always {
                out.push_str(&if several {
                    set
                } else {
                    format!("    {{\n{set}    }}\n")
                });
            } else {
                let leaves = if several { "        break;\n" } else { "" };
                out.push_str(&format!(
                    "    if ({}) {{\n{set}{leaves}    }}\n",
                    self.decoded_test(plan, &arm.values)
                ));
            }
        }
        if several {
            out.push_str("    } while (0);\n");
        }
        out
    }

    /// Whether the gates of the group, as the decode read them, hold `values`.
    fn decoded_test(&self, plan: &EncodePlan<'_>, values: &[bool]) -> String {
        self.group
            .gates
            .iter()
            .zip(values)
            .map(|(gate, value)| {
                let compare = if *value { "!=" } else { "==" };
                match gate {
                    GateVar::Flag { carrier, flag } => {
                        let bit = plan
                            .model
                            .fields
                            .iter()
                            .find(|f| &f.id == carrier)
                            .and_then(|f| f.flags.iter().find(|d| &d.name == flag))
                            .map(|d| d.bit)
                            .expect("the parser found the flag a gate reads");
                        format!(
                            "((((uint64_t){} >> {bit}) & 1u) {compare} 0)",
                            super::decoded_number(plan, carrier)
                        )
                    }
                    GateVar::Input(name) => format!("({} {compare} 0)", input_name(name)),
                    // Whether the chain the decode read held an entry of the
                    // kind, which it noted of every entry it read.
                    GateVar::Member { chain, key, .. } => {
                        let has = super::super::chain_has_local(
                            chain,
                            *key,
                            crate::generator::Language::C11,
                        );
                        if *value {
                            format!("({has})")
                        } else {
                            format!("(!{has})")
                        }
                    }
                }
            })
            .collect::<Vec<_>>()
            .join(" && ")
    }

    /// The arm of the group a byte case's source states, by its place among
    /// the group's arms, or `None` for no arm: the statements that set it on
    /// `value` at the member path `at`, its presence and its kind, and the
    /// checks that hold `decoded` to it, labelled `label`. Each member of the
    /// arm is set at [`Self::member_path`].
    pub(super) fn stated(
        &self,
        at: &str,
        arm: Option<usize>,
        label: &str,
        (value, decoded): (&str, &str),
    ) -> (Vec<String>, Vec<(String, String)>) {
        let held = format!("{at}{}", self.name);
        let mut statements = Vec::new();
        let mut checks = Vec::new();
        let Some(i) = arm else {
            checks.push((label.to_string(), format!("!{decoded}.{held}.present")));
            return (statements, checks);
        };
        let base = self.base(&held);
        if self.group.absent.is_some() {
            statements.push(format!("{value}.{held}.present = true;"));
            checks.push((label.to_string(), format!("{decoded}.{held}.present")));
        }
        if self.group.is_sum() {
            statements.push(format!("{value}.{base}.kind = {};", self.arms[i].kind));
            checks.push((
                format!("{label} arm"),
                format!("{decoded}.{base}.kind == {value}.{base}.kind"),
            ));
        }
        (statements, checks)
    }

    /// The entries of the chain `id` in each arm of the group that holds it, off
    /// a value `self` points to ([`super::held_entries`]): a chain whose
    /// memberships are gates of the group as the arm holds it
    /// ([`Self::chain_form`]), and any other as its list.
    pub(super) fn held_entries(
        &self,
        plan: &EncodePlan<'_>,
        l: &LangCtx,
        imports: &[ImportContext],
        id: &str,
    ) -> Vec<HeldEntries> {
        let held = format!("self->{}", self.name);
        self.group
            .arms
            .iter()
            .enumerate()
            .filter(|(_, arm)| arm.fields.iter().any(|field| field == id))
            .map(|(i, _)| {
                let arm = self.arm_test(i, &held);
                let at = self.member_of(i, id, &held);
                match self.chain_form(plan, i).filter(|_| self.is_chain(id)) {
                    Some(ChainForm::Placed(key)) => HeldEntries {
                        test: arm,
                        len: format!("{at}.rest.len"),
                        data: format!("{at}.rest.data"),
                        named: Some(NamedPlace {
                            place: format!("{at}.place"),
                            entry: super::named_entry_initializer(plan, l, imports, id, key),
                        }),
                    },
                    Some(ChainForm::Optional) => HeldEntries {
                        test: Some(match arm {
                            Some(arm) => format!("{arm} && {at}.present"),
                            None => format!("{at}.present"),
                        }),
                        len: format!("{at}.value.len"),
                        data: format!("{at}.value.data"),
                        named: None,
                    },
                    Some(ChainForm::Whole) | None => HeldEntries {
                        test: arm,
                        len: format!("{at}.len"),
                        data: format!("{at}.data"),
                        named: None,
                    },
                }
            })
            .collect()
    }

    /// The member path of the member `id` of arm `i` of the group held at
    /// the member path `at` of a value.
    pub(super) fn member_path(&self, i: usize, id: &str, at: &str) -> String {
        self.member_of(i, id, &format!("{at}{}", self.name))
    }
}
