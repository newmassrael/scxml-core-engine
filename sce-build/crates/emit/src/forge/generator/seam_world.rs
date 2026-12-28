// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The world below a seam as its contracts describe it, read once for the two
//! worlds generated from it (docs/adr/0170, the amendment of order step 3,
//! item 4; docs/adr/0178, D6).
//!
//! A world call is read here as its precondition, the fields of the world
//! state its frame lists (docs/adr/0170, the amendment that states the
//! frame), its postcondition, and the values beside its type's domain each
//! value the call chooses is tried at, each translated by `seam_contract`
//! over the call's parameters, its result, the world state after the call
//! (`self.state`) and before it (`old`). Two printers write that one reading:
//! the Kani harness's world (`seam_harness`), which chooses any result and
//! any value of each field its frame lists, keeps every other, and assumes
//! the postcondition, and the simulated world (`seam_sim_world`), which tries
//! the values of a finite domain, keeps the answers the postcondition admits,
//! and answers the one its host chooses.
//!
//! The units both bring in by `use`, the seam's enumerations among them, are
//! read here too.

use std::collections::{BTreeMap, BTreeSet};

use super::seam_contract::{
    applied_in_world, param_shapes, Equated, Named, Reading, Shape, Source, Translator,
};
use super::seam_interface::{refused, snake, variant, RustNames, Scope};
use super::*;
use crate::forge::contract::{OLD, RESULT};
use crate::forge::seam::Enumeration;
use crate::forge::seam_names::quoted;
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// A string as a Rust string literal.
pub(super) fn literal_text(text: &str) -> String {
    format!("{text:?}")
}

/// A condition as an assertion's message: one line, and no brace a format
/// string would read.
pub(super) fn message(text: String) -> String {
    literal_text(&text.replace('{', "{{").replace('}', "}}"))
}

/// The fields of `fields` by their document names.
pub(super) fn shapes(fields: &[SeamField]) -> BTreeMap<String, Named> {
    fields
        .iter()
        .map(|f| {
            (
                f.name.clone(),
                Named::new(snake(&f.name), Shape::of_value(&f.sce_type)),
            )
        })
        .collect()
}

/// The path a generated world brings the unit of an enumeration in by: its
/// module beside the seam's unit, or the path the build names for it.
pub(super) fn enumeration_path(interface: &str, module: &str) -> String {
    match module.strip_prefix("super::") {
        Some(sibling) => match interface.rsplit_once("::") {
            Some((parent, _)) => format!("{parent}::{sibling}"),
            None => sibling.to_string(),
        },
        None => module.to_string(),
    }
}

/// The unit of the import `import`, its module's last name.
pub(super) fn unit_of(import: &ImportContext) -> &str {
    import
        .module
        .rsplit("::")
        .next()
        .unwrap_or(import.module.as_str())
}

/// The units a generated world brings in by `use`, each once, each name
/// taken in the module's scope: the units of the enumerations of the seam and
/// of the seams below it, and the units of the seams below.
#[derive(Default)]
pub(super) struct Units {
    pub(super) lines: Vec<String>,
    paths: BTreeMap<String, String>,
    /// The types of the enumerations whose values the world chooses, each
    /// with its variants (`variants`) and the names the document gives them
    /// (`names`), in declaration order.
    pub(super) enum_any: Vec<serde_json::Value>,
    /// The types of the elements of the lists of a count whose values the
    /// world chooses (docs/adr/0170, the amendment for a value that may be
    /// absent, item 5), each once: a world writes what it chooses a list of
    /// by its element's type, since Rust takes one `impl` of a trait for the
    /// lists of every element and another for the byte strings, the lists of
    /// `u8`, as two that overlap.
    list_any: Vec<ListElement>,
    /// Whether a type of a seam read here is of a value that may be absent,
    /// which a world then chooses too.
    pub(super) optional_any: bool,
}

impl Units {
    /// Bring in the unit of `import`, taken for `what`; a unit brought in
    /// already from the same path is brought in once.
    pub(super) fn bring(
        &mut self,
        module: &mut Scope<'_>,
        interface: &str,
        import: &ImportContext,
        what: String,
    ) -> Result<(), ForgeError> {
        let unit = unit_of(import).to_string();
        let path = enumeration_path(interface, &import.module);
        if self.paths.get(&unit) == Some(&path) {
            return Ok(());
        }
        module.take(&unit, what)?;
        self.lines.push(format!("use {path};"));
        self.paths.insert(unit, path);
        Ok(())
    }

    /// Bring in the unit of each enumeration `m` names, spelled as `l` spells
    /// it, and choose its values: `enums` are its variants.
    pub(super) fn enumerations(
        &mut self,
        module: &mut Scope<'_>,
        interface: &str,
        m: &SeamModel,
        l: &LangCtx,
        imports: &[ImportContext],
        enums: &BTreeMap<String, Enumeration>,
    ) -> Result<(), ForgeError> {
        for alias in m.enum_aliases() {
            let Some(import) = imports
                .iter()
                .find(|import| import.kind == "enum" && import.alias == alias)
            else {
                continue;
            };
            self.bring(
                module,
                interface,
                import,
                format!("the unit of the enumeration `{alias}`"),
            )?;
            let Some(enumeration) = enums.get(alias) else {
                return Err(refused(
                    m,
                    format!("the enumeration `{alias}` cannot be read"),
                ));
            };
            let ty = l.enum_type(alias).to_string();
            if self.enum_any.iter().any(|e| e["ty"] == ty.as_str()) {
                continue;
            }
            self.enum_any.push(serde_json::json!({
                "ty": ty,
                "variants": enumeration
                    .variants
                    .iter()
                    .map(|v| variant(l, alias, v))
                    .collect::<Vec<_>>(),
                "names": enumeration
                    .variants
                    .iter()
                    .map(|v| literal_text(v.as_str()))
                    .collect::<Vec<_>>(),
            }));
        }
        self.composed(m, l);
        Ok(())
    }

    /// Read the lists of a count and the values that may be absent `m`
    /// names: the element of each list into [`Self::list_any`], but a byte,
    /// whose lists are the byte strings a world chooses already.
    fn composed(&mut self, m: &SeamModel, l: &LangCtx) {
        for ty in m.value_types() {
            match ty {
                TypeOf::Optional { .. } => self.optional_any = true,
                TypeOf::List { elem, max } if !crate::forge::seam::fixed(max) => {
                    let element = match elem.as_ref() {
                        TypeOf::Scalar(SceType::Uint8) => continue,
                        TypeOf::Scalar(SceType::Enum(reference)) => {
                            ListElement::Named(l.enum_type(&reference.alias).to_string())
                        }
                        TypeOf::Scalar(scalar) => {
                            ListElement::Named(l.type_name(scalar).into_owned())
                        }
                        TypeOf::Bytes { max } => ListElement::Bytes(u64::from(max.max)),
                        TypeOf::Text { max } | TypeOf::Regexp { max } => {
                            ListElement::Text(u64::from(max.max))
                        }
                        other => {
                            unreachable!("a seam's list holds no `{other}` (forge::seam::admits)")
                        }
                    };
                    if !self.list_any.contains(&element) {
                        self.list_any.push(element);
                    }
                }
                _ => {}
            }
        }
    }

    /// The types of [`Self::list_any`] as a unit names them that reaches the
    /// runtime's bounded types at `portable`, the path of the one runtime it
    /// names: a byte string and a text by their types there, held in place,
    /// whatever alias a seam's unit gives them.
    pub(super) fn list_elements(&self, portable: &str) -> Vec<String> {
        self.list_any
            .iter()
            .map(|element| match element {
                ListElement::Named(name) => name.clone(),
                ListElement::Bytes(bound) => {
                    format!("{portable}::SceBytes<{bound}, {portable}::Inline>")
                }
                ListElement::Text(bound) => {
                    format!("{portable}::SceString<{bound}, {portable}::Inline>")
                }
            })
            .collect()
    }
}

/// The type of the elements of a list of a count a world chooses: one a
/// language or an enumeration's unit names, a byte string of a bound, or a
/// text of one.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ListElement {
    Named(String),
    Bytes(u64),
    Text(u64),
}

/// The world state's fields as a generated world holds them: each field's
/// name, its Rust type and its declared initial value.
pub(super) fn world_state_fields(
    m: &SeamModel,
    l: &LangCtx,
    names: &RustNames,
) -> Vec<serde_json::Value> {
    m.world
        .state
        .iter()
        .map(|f| {
            serde_json::json!({
                "ident": snake(&f.name),
                "ty": names.value(l, &f.sce_type),
                "initial": names.literal(l, &f.initial, &f.sce_type),
            })
        })
        .collect()
}

/// One world call of the seam, as its contracts are read (the module
/// comment).
pub(super) struct WorldCall<'m> {
    /// The call as the document declares it.
    pub(super) call: &'m SeamCall,
    /// Its name as the world's trait spells it.
    pub(super) ident: String,
    /// Its parameters after `&mut self`, as the world's trait spells them.
    pub(super) params: String,
    /// The type of its result, where it answers one.
    pub(super) result: Option<String>,
    /// Each clause of its precondition: `rust`, the condition, and
    /// `message`, what an assertion of it says.
    pub(super) requires: Vec<serde_json::Value>,
    /// The fields of the world state its frame lists, by their document
    /// names: what the call chooses anew, every other keeping its value.
    pub(super) chosen: BTreeSet<String>,
    /// Each clause of its postcondition.
    pub(super) ensures: Vec<String>,
    /// The values each value the call chooses is tried at beside its type's
    /// domain ([`witnesses`]), by `result` and by the document names of the
    /// fields in `chosen`.
    pub(super) witnesses: BTreeMap<String, Vec<String>>,
    /// The values each value the call chooses is tried at beside those: what
    /// the lists of a count among the call's arguments and the world state
    /// before the call hold ([`held`]), as a `Vec` of the value's type, by
    /// `result` and by the document names of the fields in `chosen`; no
    /// entry where no such list holds a value of its type.
    pub(super) held: BTreeMap<String, String>,
    /// Where the call is a function of the world (docs/adr/0170, the
    /// amendment of 2026-12-07), the Kani harness's world's answer to it:
    /// its memo of the function, which the contracts that apply it ask too.
    pub(super) apply: Option<String>,
}

impl WorldCall<'_> {
    /// The call as the Kani harness's world writes it.
    pub(super) fn harness_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ident": self.ident,
            "params": self.params,
            "result": self.result,
            "requires": self.requires,
            "chosen": self.chosen.iter().map(String::as_str).map(snake).collect::<Vec<_>>(),
            "ensures": self.ensures,
            "apply": self.apply,
        })
    }
}

/// Every world call of `m`, read as the module comment says, its enumerations'
/// variants named as `l` names them and its contracts translated by
/// `translator`.
pub(super) fn world_calls<'m>(
    m: &'m SeamModel,
    l: &LangCtx,
    names: &RustNames,
    translator: &Translator<'_>,
) -> Result<Vec<WorldCall<'m>>, ForgeError> {
    let world_fields = shapes(&m.world.state);
    let no_fields = BTreeMap::new();
    let mut calls = Vec::with_capacity(m.world.calls.len());
    for call in &m.world.calls {
        let what = format!("the world call `{}`", call.name);
        let mut scope = Scope::new(m, Language::Rust);
        scope.hold("self", "the world".to_string());
        scope.hold(OLD, "the world state before the call".to_string());
        scope.hold(RESULT, "the call's result".to_string());
        let params = param_shapes(&call.params, &mut scope, &what)?;
        let spelled = names.params(l, &call.params, &mut Scope::new(m, Language::Rust), &what)?;
        let reading = Reading {
            bare: &world_fields,
            bare_now: "self.state",
            bare_then: OLD,
            world: &no_fields,
            world_now: "self.state",
            world_then: OLD,
            below: &no_fields,
            below_now: "",
            below_then: "",
            params,
            result: call.result.as_ref().map(Shape::of),
        };
        let requires = call
            .requires
            .iter()
            .map(|clause| {
                Ok(serde_json::json!({
                    "rust": translator.condition(clause, &reading)?,
                    "message": message(format!("{what} requires `{}`", quoted(clause))),
                }))
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = call
            .ensures
            .iter()
            .map(|clause| translator.condition(clause, &reading))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let chosen = call.frame().bare;
        let mut witnessed = BTreeMap::new();
        let mut in_lists = BTreeMap::new();
        if let Some(SeamType::Value(ty)) = &call.result {
            let equated = translator.equated(&call.ensures, RESULT, &reading)?;
            witnessed.insert(
                RESULT.to_string(),
                witnesses(m, l, names, call, ty, &equated),
            );
            if let Some(values) = held(m, call, ty) {
                in_lists.insert(RESULT.to_string(), values);
            }
        }
        for field in m.world.state.iter().filter(|f| chosen.contains(&f.name)) {
            let equated = translator.equated(&call.ensures, &field.name, &reading)?;
            witnessed.insert(
                field.name.clone(),
                witnesses(m, l, names, call, &field.sce_type, &equated),
            );
            if let Some(values) = held(m, call, &field.sce_type) {
                in_lists.insert(field.name.clone(), values);
            }
        }
        calls.push(WorldCall {
            call,
            ident: snake(&call.name),
            params: spelled,
            result: call.result.as_ref().map(|ty| names.slot(l, ty)),
            requires,
            chosen,
            ensures,
            witnesses: witnessed,
            held: in_lists,
            apply: call.function.then(|| applied_in_world(call)),
        });
    }
    Ok(calls)
}

/// The values a value of the type `ty` that `call` chooses is tried at
/// beside its type's domain, each written as an `Option` of that type, none
/// where it is no value of it: each parameter of the call of that type, then
/// each field of the world state before the call of that type, in the order
/// the document declares them, then each term of `equated`, what the call's
/// postcondition equates the value to, that is not one of those. An integer
/// term is reckoned in the integers and kept where it fits the type, not
/// wrapped, and a byte string where the type's bound holds it. A boolean and
/// an enumeration are tried at every value of theirs already, a fixed array
/// at the arrays of one value and the parameters and fields of its type, a
/// list of a count at its own domain and those parameters and fields, and a
/// value that may be absent at those and at each term of the shape of the
/// value it holds that it, or the value it holds, is equated to, which it
/// holds where the term fits the type of that value.
fn witnesses(
    m: &SeamModel,
    l: &LangCtx,
    names: &RustNames,
    call: &SeamCall,
    ty: &ValueType,
    equated: &[Equated],
) -> Vec<String> {
    let rust = names.value(l, ty);
    let mut out = Vec::new();
    for p in call
        .params
        .iter()
        .filter(|p| p.sce_type.value() == Some(ty))
    {
        once(&mut out, format!("Some({}.clone())", snake(&p.name)));
    }
    for f in m.world.state.iter().filter(|f| &f.sce_type == ty) {
        once(&mut out, format!("Some({OLD}.{}.clone())", snake(&f.name)));
    }
    let shape = Shape::of_value(ty);
    for term in equated {
        let named = match &term.source {
            Some(Source::Param(name)) => call
                .params
                .iter()
                .any(|p| &p.name == name && p.sce_type.value() == Some(ty)),
            Some(Source::Old(name)) => m
                .world
                .state
                .iter()
                .any(|f| &f.name == name && &f.sce_type == ty),
            None => false,
        };
        // A value that may be absent equated to a value of what it holds
        // holds it, where it fits the type of the value it holds.
        if let (Shape::Optional(element), TypeOf::Optional { elem }) = (&shape, ty) {
            if term.shape == **element {
                let held = names.value(l, elem);
                let fitted = match element.as_ref() {
                    Shape::Int => Some(format!("<{held}>::try_from({}).ok()", term.code)),
                    Shape::Bytes => Some(format!("<{held}>::from_slice({}).ok()", term.code)),
                    Shape::Text => Some(format!(
                        "core::str::from_utf8({}).ok().and_then(|text| \
                         <{held}>::from_text(text).ok())",
                        term.code
                    )),
                    _ => None,
                };
                if let Some(fitted) = fitted {
                    once(&mut out, format!("{fitted}.map(Some)"));
                }
            }
            continue;
        }
        if named || term.shape != shape {
            continue;
        }
        match shape {
            Shape::Int => once(&mut out, format!("<{rust}>::try_from({}).ok()", term.code)),
            Shape::Bytes => once(
                &mut out,
                format!("<{rust}>::from_slice({}).ok()", term.code),
            ),
            // A text's term is read as its UTF-8 bytes (`Shape::read`): the
            // text it equates the candidate to is those bytes, where they are
            // a text that fits.
            Shape::Text => once(
                &mut out,
                format!(
                    "core::str::from_utf8({}).ok().and_then(|text| <{rust}>::from_text(text).ok())",
                    term.code
                ),
            ),
            Shape::Bool
            | Shape::Enum
            | Shape::List(_)
            | Shape::Sequence(_)
            | Shape::Optional(_)
            | Shape::Handle
            | Shape::Record(_) => {}
        }
    }
    out
}

/// What the lists of a count among the parameters of `call` and the fields of
/// the world state before it hold, as a `Vec` of the values of `ty` a value of
/// that type the call chooses is tried at: each element of a list of that
/// type's values, in the order the document declares the lists, and, for a
/// value that may be absent, each element of a list of the values it holds,
/// held. `None` where no parameter and no field is such a list. A list is read
/// as the slice of the values it holds, whatever its count, so an answer that
/// is one of the values a caller listed is among those tried.
fn held(m: &SeamModel, call: &SeamCall, ty: &ValueType) -> Option<String> {
    let (element, optional) = match ty {
        TypeOf::Optional { elem } => (elem.as_ref(), true),
        other => (other, false),
    };
    let lists = |of: &ValueType| {
        matches!(of, TypeOf::List { elem, max }
            if !crate::forge::seam::fixed(max) && elem.as_ref() == element)
    };
    let mut slices = Vec::new();
    for p in call
        .params
        .iter()
        .filter(|p| p.sce_type.value().is_some_and(lists))
    {
        slices.push(format!("{}.as_slice()", snake(&p.name)));
    }
    for f in m.world.state.iter().filter(|f| lists(&f.sce_type)) {
        slices.push(format!("{OLD}.{}.as_slice()", snake(&f.name)));
    }
    if slices.is_empty() {
        return None;
    }
    let values = format!("[{}].concat()", slices.join(", "));
    Some(if optional {
        format!("{values}.into_iter().map(Some).collect::<Vec<_>>()")
    } else {
        values
    })
}

/// `code` pushed onto `out` where `out` does not hold it yet.
fn once(out: &mut Vec<String>, code: String) {
    if !out.contains(&code) {
        out.push(code);
    }
}
