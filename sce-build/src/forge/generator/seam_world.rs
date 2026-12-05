// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The world below a seam as its contracts describe it, read once for the two
//! worlds generated from it (docs/adr/0170, the amendment of order step 3,
//! item 4; docs/adr/0178, D6).
//!
//! A world call is read here as its precondition, the fields of the world
//! state its postcondition names outside `old`, and its postcondition, each
//! translated by `seam_contract` over the call's parameters, its result, the
//! world state after the call (`self.state`) and before it (`old`). Two
//! printers write that one reading: the Kani harness's world
//! (`seam_harness`), which chooses any result and any value of each field
//! named and assumes the postcondition, and the simulated world
//! (`seam_sim_world`), which tries the values of a finite domain, keeps the
//! answers the postcondition admits, and answers the one its host chooses.
//!
//! The units both bring in by `use`, the seam's enumerations among them, are
//! read here too.

use std::collections::{BTreeMap, BTreeSet};

use super::seam_contract::{param_shapes, quoted, Named, Reading, Shape, Translator};
use super::seam_interface::{refused, snake, variant, RustNames, Scope};
use super::*;
use crate::forge::contract::{OLD, RESULT};
use crate::forge::seam::Enumeration;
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
        Ok(())
    }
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
    /// The fields of the world state its postcondition names outside `old`,
    /// by their document names: what the call chooses anew.
    pub(super) chosen: BTreeSet<String>,
    /// Each clause of its postcondition.
    pub(super) ensures: Vec<String>,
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
    let world_names: BTreeSet<&str> = m.world.state.iter().map(|f| f.name.as_str()).collect();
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
        let (chosen, _) = translator.named(&call.ensures, &world_names, &call.params)?;
        calls.push(WorldCall {
            call,
            ident: snake(&call.name),
            params: spelled,
            result: call.result.as_ref().map(|ty| names.slot(l, ty)),
            requires,
            chosen,
            ensures,
        });
    }
    Ok(calls)
}
