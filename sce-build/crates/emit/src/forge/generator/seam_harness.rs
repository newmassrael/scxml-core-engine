// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Kani harness of one implementation of a seam (docs/adr/0170, D3 and D4,
//! and the amendment of order step 3, items 1 and 3 to 7), generated from the
//! seam's document by `forge/rust/seam_harness.rs.jinja2`.
//!
//! The harness is a child module of the body's own file, so it names the
//! body's fields; the judge (`formal::seams`) stages it beside a copy of that
//! file and never writes the work tree. It proves the body a data refinement of
//! the seam (Hoare, "Proof of correctness of data representations", 1972):
//!
//! - obligation 1, `init`: from the world's declared initial state and any
//!   arguments under the precondition, a success establishes `inv` and
//!   `abs(c) = initial`, a failure is a declared one, and the postcondition and
//!   the frame of the world hold either way;
//! - obligation 2, one harness per operation: from any state `inv` admits, any
//!   world state and any arguments under the precondition, the operation keeps
//!   `inv`, its postcondition holds of `abs` before and after, and every field
//!   of the abstract state and of the world its frame does not list is
//!   unchanged (docs/adr/0170, the amendment that states the frame).
//!
//! The world is generated from the world's contracts: a call asserts its
//! precondition, the body's obligation, chooses its result and the fields its
//! frame lists as any values, and assumes the postcondition, which is
//! all the body may know of it (Abadi and Lamport, "Conjoining
//! specifications", 1995). A byte string is any length up to its bound and any
//! value of each byte, and a handle any value of a type the harness defines.
//!
//! Its contracts are translated into Rust by `seam_contract`, which the
//! caller a statechart calls a seam through shares, and its world calls are
//! read by `seam_world`, which the simulated world of the seam
//! (`seam_sim_world`, docs/adr/0178, D6) shares.

use std::collections::{BTreeMap, BTreeSet};

use super::seam_contract::{apply_method, param_shapes, quoted, Named, Reading, Shape, Translator};
use super::seam_interface::{
    by_reference, byte_bounds, refused, snake, text_bounds, variant, RustNames, Scope,
};
use super::seam_world::{
    literal_text, message, shapes, unit_of, world_calls, world_state_fields, Units,
};
use super::*;
use crate::forge::contract::{path_named, OLD, RESULT};
use crate::forge::seam::{successes, Below, Enumeration, ResultRecord, CALL_HANDLE, WORLD};
use crate::forge::seam_names::ByteBound;
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// The module the harness is, appended to the staged copy of the body's file
/// (docs/adr/0170, the amendment of order step 3, item 1).
pub const HARNESS_MODULE: &str = "sce_seam_proof";

/// The fields of the body's type, as the rule reads them from the expanded
/// program: what the harness writes a value of the type with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyFields {
    /// `struct T { a: .., b: .. }`, its fields by name.
    Named(Vec<String>),
    /// `struct T(.., ..)`, its number of fields.
    Tuple(usize),
    /// `struct T;`.
    Unit,
}

/// The implementation a harness is written for (docs/adr/0170, the amendment
/// of order step 3, item 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessTarget {
    /// The path of the module the seam's Rust unit is, from the crate's root
    /// (`crate::generated::link_tx`); its siblings are the units of the seam's
    /// enumerations.
    pub interface: String,
    /// The implementing type as the body's module writes it, `W` naming the
    /// world where it is generic over it.
    pub body: String,
    /// The body's fields.
    pub fields: BodyFields,
    /// The largest constant bound of a loop of the body, as the rule reads it.
    pub body_loop_bound: u64,
}

/// The names the harness itself takes at the level of its module.
const MODULE_NAMES: &[(&str, &str)] = &[
    ("Any", "the harness's trait of any value"),
    ("HarnessWorld", "the harness's world"),
    ("HarnessWorldState", "the harness's world state"),
    ("W", "the harness's name of its world"),
    ("Body", "the harness's name of the body"),
    ("any_body", "the harness's body of any fields"),
    ("init", "the harness of the init"),
    ("HarnessBelow", "the harness's state of the seams below"),
    (
        "HarnessFunctions",
        "the harness's answers of the functions of the world",
    ),
    ("any_clock", "the harness's clock of the seams below"),
];

/// The local the harness of an operation that waits holds the handle of its
/// call in (docs/adr/0243, D1).
const HARNESS_CALL: &str = "sce_call";

/// The local the harness of an operation that pulls holds the page it lends
/// the body in (docs/adr/0243, D2).
const HARNESS_PAGE: &str = "sce_page";

/// The names a harness function takes for its own locals, beside a contract's
/// parameters.
const LOCAL_NAMES: &[(&str, &str)] = &[
    (HARNESS_CALL, "the harness's handle of the call's identity"),
    (HARNESS_PAGE, "the page the harness lends the body"),
    ("world", "the harness's world"),
    ("world_before", "the harness's world before the call"),
    ("body", "the harness's body"),
    ("before", "the harness's abstract state before the call"),
    ("after", "the harness's abstract state after the call"),
    ("result", "the harness's result"),
    ("old", "the harness's world state before the call"),
    (
        "below_before",
        "the harness's state of the seams below before the call",
    ),
    (
        "below_after",
        "the harness's state of the seams below after the call",
    ),
];
/// A scope of a harness function, its locals held.
fn function_scope(m: &SeamModel) -> Scope<'_> {
    let mut scope = Scope::new(m, Language::Rust);
    for (name, what) in LOCAL_NAMES {
        scope.hold(name, what.to_string());
    }
    scope
}

/// The arguments of a call after its world: a byte string, a text and a list
/// of a count by reference, as the seam's unit takes them
/// (`seam_interface::by_reference`), every other value as it is.
fn arguments(params: &[SeamParam]) -> String {
    params
        .iter()
        .map(|p| {
            if by_reference(&p.sce_type) {
                format!(", &{}", snake(&p.name))
            } else {
                format!(", {}", snake(&p.name))
            }
        })
        .collect()
}

/// The Rust path of the field at `path`, each name of it as a field is
/// spelled.
fn ident_path(path: &str) -> String {
    path.split('.').map(snake).collect::<Vec<_>>().join(".")
}

/// `name` behind `at`, or `name` alone where `at` is empty.
fn behind(at: &str, name: &str) -> String {
    if at.is_empty() {
        name.to_string()
    } else {
        format!("{at}.{name}")
    }
}

/// Each field of `fields`, into `into` by its path behind `at`.
fn insert_fields(fields: &[SeamField], at: &str, into: &mut BTreeMap<String, Named>) {
    for f in fields {
        let path = behind(at, &f.name);
        into.insert(
            path.clone(),
            Named::new(ident_path(&path), Shape::of_value(&f.sce_type)),
        );
    }
}

/// The fields of the seam `one` below, by their paths behind `at`: its
/// abstract state's as `<at>.<field>` and its world state's as
/// `<at>.world.<field>`, and so on below it (docs/adr/0170, the amendment for
/// the first seam written above another, item 2).
fn below_fields(one: &Below, at: &str, into: &mut BTreeMap<String, Named>) {
    insert_fields(&one.model().state, at, into);
    below_world_fields(one, &behind(at, WORLD), into);
}

/// The world state of the seam `one` below, by its paths behind `at`: its
/// world state's fields, and the fields of each seam below it.
fn below_world_fields(one: &Below, at: &str, into: &mut BTreeMap<String, Named>) {
    insert_fields(&one.model().world.state, at, into);
    for nested in one.below() {
        below_fields(nested, &behind(at, &nested.alias), into);
    }
}

/// The assertions of the frame condition over the seams below: each field of
/// `fields` that no path of `named` covers is after the call as it was
/// before. Only the operations below change their state, and the frame above
/// lists what they may have changed.
fn below_frame(
    fields: &BTreeMap<String, Named>,
    named: &BTreeSet<String>,
    what: &str,
) -> Vec<serde_json::Value> {
    fields
        .iter()
        .filter(|(path, _)| !path_named(named, path))
        .map(|(path, field)| {
            serde_json::json!({
                "rust": format!("below_after.{0} == below_before.{0}", field.ident()),
                "message": message(format!("{what} leaves `world.{path}` as it was")),
            })
        })
        .collect()
}

/// The types the harness holds the seam below at `path` by (`[link]`,
/// `[link, phy]`): its state, its world state, and the world its checked
/// caller is built over.
struct BelowTypes {
    data: String,
    world: String,
    unused: String,
}

impl BelowTypes {
    fn at(path: &[&str]) -> Self {
        let stem: String = path
            .iter()
            .map(|alias| filters::to_pascal_case((*alias).to_string()))
            .collect();
        Self {
            data: format!("Below{stem}"),
            world: format!("Below{stem}World"),
            unused: format!("Below{stem}Unused"),
        }
    }
}

/// What the harness writes of the seams below (docs/adr/0170, the amendment
/// for the first seam written above another, item 2): the state of each, at
/// any depth, and, of each the world above holds, its checked caller over a
/// stub that answers each operation within its contract.
#[derive(Default)]
struct BelowParts {
    stubs: Vec<serde_json::Value>,
    callers: Vec<serde_json::Value>,
}

/// Write the stub of the seam `one` below, at `path` from the seam above,
/// and of each seam below it, into `parts`; `import` is its import in the
/// seam above it. The stub holds the seam's abstract state and its world
/// state, starts from them as its init leaves them, and, where the world above
/// holds its checked caller, answers each operation as the contract module
/// below admits: it asserts the precondition, chooses the result and the
/// fields the operation's frame lists, and assumes the postcondition.
fn below_stub(
    one: &Below,
    path: &[&str],
    import: &ImportContext,
    target: &HarnessTarget,
    module: &mut Scope<'_>,
    units: &mut Units,
    parts: &mut BelowParts,
) -> Result<(), ForgeError> {
    let m = one.model();
    let l = LangCtx::new(Language::Rust, &one.imports);
    let unit = unit_of(import).to_string();
    let names = RustNames::in_unit(m, &unit);
    let at = path.join(".");
    let seam_what = format!("the seam below `{at}`");
    units.bring(
        module,
        &target.interface,
        import,
        format!("the unit of {seam_what}"),
    )?;
    units.enumerations(module, &target.interface, m, &l, &one.imports, &one.enums)?;
    let enum_aliases: BTreeSet<String> = one.enums.keys().cloned().collect();
    let translator = Translator::new(m, &l, &enum_aliases);
    let types = BelowTypes::at(path);
    module.take(&types.data, format!("the harness's state of {seam_what}"))?;
    module.take(
        &types.world,
        format!("the harness's world state of {seam_what}"),
    )?;

    // Its abstract state, and its world beside it.
    let mut data_scope = Scope::new(m, Language::Rust);
    data_scope.hold(WORLD, "the world state of the seam below".to_string());
    let mut data_fields = Vec::with_capacity(m.state.len());
    for f in &m.state {
        let ident = snake(&f.name);
        data_scope.take(&ident, format!("the field `{}` of {seam_what}", f.name))?;
        data_fields.push(serde_json::json!({
            "ident": ident,
            "ty": names.value(&l, &f.sce_type),
            "initial": names.literal(&l, &f.initial, &f.sce_type),
        }));
    }
    // Its world state: its fields, and the state of each seam below it.
    let mut world_scope = Scope::new(m, Language::Rust);
    let mut world_fields = Vec::new();
    for f in &m.world.state {
        let ident = snake(&f.name);
        world_scope.take(
            &ident,
            format!("the world field `{}` of {seam_what}", f.name),
        )?;
        world_fields.push(serde_json::json!({
            "ident": ident,
            "ty": names.value(&l, &f.sce_type),
            "initial": names.literal(&l, &f.initial, &f.sce_type),
        }));
    }
    let mut accessors = Vec::with_capacity(one.below().len());
    for nested in one.below() {
        let ident = snake(&nested.alias);
        world_scope.take(
            &ident,
            format!("the seam below {seam_what}, `{}`", nested.alias),
        )?;
        let Some(nested_import) = one
            .imports
            .iter()
            .find(|i| i.kind == "seam" && i.alias == nested.alias)
        else {
            return Err(refused(
                m,
                format!("the seam below imported as `{}` was not read", nested.alias),
            ));
        };
        let mut nested_path = path.to_vec();
        nested_path.push(&nested.alias);
        let nested_types = BelowTypes::at(&nested_path);
        world_fields.push(serde_json::json!({
            "ident": ident,
            "ty": nested_types.data,
            "initial": format!("{}::initial()", nested_types.data),
        }));
        let (calls, _) = super::seam_interface::seam_caller_names(&nested_import.document_name);
        accessors.push(serde_json::json!({
            "ident": ident,
            "calls": format!("{}::{calls}", unit_of(nested_import)),
        }));
        below_stub(
            nested,
            &nested_path,
            nested_import,
            target,
            module,
            units,
            parts,
        )?;
    }

    let mut world_paths = BTreeMap::new();
    below_world_fields(one, "", &mut world_paths);
    let no_fields = BTreeMap::new();

    // The state it starts from: its init's success from its world's initial
    // state, the fields that init names chosen within its postcondition.
    let init = match &m.init {
        None => None,
        Some(init) => {
            let what = format!("the init of {seam_what}");
            let mut scope = Scope::new(m, Language::Rust);
            for (local, role) in [
                ("below", "the state of the seam below"),
                ("world_before", "its world state before its init"),
                (RESULT, "its init's result"),
            ] {
                scope.hold(local, role.to_string());
            }
            let params = param_shapes(&init.params, &mut scope, &what)?;
            let Some(alias) = init.result.enum_alias() else {
                return Err(refused(m, format!("{what}'s result is no enumeration")));
            };
            let Some(success) = one
                .enums
                .get(alias)
                .and_then(|enumeration| successes(init, enumeration).first().copied())
            else {
                return Err(refused(m, format!("{what}'s result leaves no success")));
            };
            let reading = Reading {
                bare: &no_fields,
                bare_now: "",
                bare_then: "",
                world: &world_paths,
                world_now: "below.world",
                world_then: "world_before",
                below: &no_fields,
                below_now: "",
                below_then: "",
                params,
                result: Some(Shape::Enum),
            };
            let conditions = |clauses: &[ContractClause]| {
                clauses
                    .iter()
                    .map(|clause| translator.condition(clause, &reading))
                    .collect::<Result<Vec<_>, ForgeError>>()
            };
            let named_world = init.frame().world;
            Some(serde_json::json!({
                "params": init_params(&names, &l, &init.params),
                "requires": conditions(&init.requires)?,
                "chosen": named_world
                    .iter()
                    .map(String::as_str)
                    .map(ident_path)
                    .collect::<Vec<_>>(),
                "result": names.slot(&l, &init.result),
                "success": variant(&l, alias, success),
                "ensures": conditions(&init.ensures)?,
            }))
        }
    };
    parts.stubs.push(serde_json::json!({
        "seam": m.name,
        "path": at,
        "data": types.data,
        "world": types.world,
        "data_fields": data_fields,
        "world_fields": world_fields,
        "init": init,
    }));
    if path.len() > 1 {
        return Ok(());
    }

    // The checked caller the world above holds: the stub's world, which no
    // operation of the stub calls, and the stub's answer to each operation.
    module.take(
        &types.unused,
        format!("the harness's world of the checked caller of {seam_what}"),
    )?;
    let mut world_calls = Vec::with_capacity(m.world.calls.len());
    for call in &m.world.calls {
        let what = format!("the world call `{}` of {seam_what}", call.name);
        let mut scope = Scope::new(m, Language::Rust);
        scope.hold("self", "the world".to_string());
        world_calls.push(serde_json::json!({
            "ident": snake(&call.name),
            "params": names.params(&l, &call.params, &mut scope, &what)?,
            "result": call.result.as_ref().map(|ty| names.slot(&l, ty)),
        }));
    }
    let stub_init = match &m.init {
        None => None,
        Some(init) => {
            let mut scope = Scope::new(m, Language::Rust);
            scope.hold(WORLD, "the world".to_string());
            Some(serde_json::json!({
                "params": names.params(&l, &init.params, &mut scope, &format!("the init of {seam_what}"))?,
                "outcome": names.slot(&l, &init.result),
            }))
        }
    };
    let abstract_fields = shapes(&m.state);
    let mut operations = Vec::with_capacity(m.operations.len());
    for op in &m.operations {
        let what = format!("the operation `{}` of {seam_what}", op.name);
        let mut scope = Scope::new(m, Language::Rust);
        for (local, role) in [
            ("self", "the state of the seam below"),
            (WORLD, "its world"),
            (OLD, "its state before the call"),
            (RESULT, "the call's result"),
        ] {
            scope.hold(local, role.to_string());
        }
        // A record an operation below answers is chosen by no stub yet: its
        // choice is of each field, which the stub's `Any` does not make.
        if op
            .result
            .as_ref()
            .and_then(SeamType::record_alias)
            .is_some()
        {
            return Err(refused(
                m,
                format!(
                    "{what} answers a record, which the harness of a seam above it does not \
                     choose (docs/adr/0170, the amendment in order step 5)"
                ),
            ));
        }
        let params = param_shapes(&op.params, &mut scope, &what)?;
        let mut spelled_scope = Scope::new(m, Language::Rust);
        spelled_scope.hold("self", "the state of the seam below".to_string());
        spelled_scope.hold(WORLD, "its world".to_string());
        let spelled = names.params(&l, &op.params, &mut spelled_scope, &what)?;
        let pre = Reading {
            bare: &abstract_fields,
            bare_now: "self",
            bare_then: "self",
            world: &world_paths,
            world_now: "self.world",
            world_then: "self.world",
            below: &no_fields,
            below_now: "",
            below_then: "",
            params: params.clone(),
            result: None,
        };
        let post = Reading {
            bare: &abstract_fields,
            bare_now: "self",
            bare_then: OLD,
            world: &world_paths,
            world_now: "self.world",
            world_then: "old.world",
            below: &no_fields,
            below_now: "",
            below_then: "",
            params,
            result: op.result.as_ref().map(Shape::of),
        };
        let requires = op
            .requires
            .iter()
            .map(|clause| {
                Ok(serde_json::json!({
                    "rust": translator.condition(clause, &pre)?,
                    "message": message(format!("{what} requires `{}`", quoted(clause))),
                }))
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = op
            .ensures
            .iter()
            .map(|clause| translator.condition(clause, &post))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let SeamFrame {
            bare: named_state,
            world: named_world,
        } = op.frame();
        let chosen: Vec<String> = named_state
            .iter()
            .map(String::as_str)
            .map(snake)
            .chain(
                named_world
                    .iter()
                    .map(|p| format!("{WORLD}.{}", ident_path(p))),
            )
            .collect();
        operations.push(serde_json::json!({
            "ident": snake(&op.name),
            "params": spelled,
            "result": op.result.as_ref().map(|ty| names.slot(&l, ty)),
            "requires": requires,
            "chosen": chosen,
            "ensures": ensures,
        }));
    }
    parts.callers.push(serde_json::json!({
        "seam": m.name,
        "accessor": snake(path[0]),
        "data": types.data,
        "unused": types.unused,
        "world_trait": names.qualified(&names.world_trait()),
        "operations_trait": names.qualified(&names.operations_trait()),
        "caller": names.qualified(&names.caller_type()),
        "calls": names.qualified(&names.calls_trait()),
        "handles": m.world.handles.iter().map(|h| names.handle(&h.name)).collect::<Vec<_>>(),
        "world_calls": world_calls,
        "accessors": accessors,
        "init": stub_init,
        "operations": operations,
    }));
    Ok(())
}

/// Whether the seam `m`, or a seam of `below` or below one of them, writes a type
/// `bounds` reads a bound of: a byte string (`byte_bounds`) or a text
/// (`text_bounds`). Only then does the harness choose one, and name the forge
/// runtime's type of it: a body holds none the seam does not write (clause 1 of the
/// rule). The unit of a seam of no bounded type names that runtime nowhere, so the
/// crate of its body need not depend on it, and the harness is a part of that crate.
fn writes_any(m: &SeamModel, below: &[Below], bounds: fn(&SeamModel) -> Vec<ByteBound>) -> bool {
    !bounds(m).is_empty()
        || below
            .iter()
            .any(|one| writes_any(one.model(), one.below(), bounds))
}

/// The bounds of the byte strings and the lengths of the fixed arrays the
/// seams of `below`, and the seams below them, hold.
fn below_lengths(below: &[Below]) -> Vec<u32> {
    below
        .iter()
        .flat_map(|one| {
            let mut all: Vec<u32> = one
                .model()
                .value_types()
                .into_iter()
                .flat_map(lengths)
                .collect();
            all.extend(below_lengths(one.below()));
            all
        })
        .collect()
}

/// The Rust harness of `target`, an implementation of the seam `m` (the
/// module comment).
pub(super) fn render_seam_harness_rust(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
    enums: &BTreeMap<String, Enumeration>,
    target: &HarnessTarget,
    below: &[Below],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m).with_records(imports);
    let world_trait = names.world_trait();
    let operations_trait = names.operations_trait();
    let state_type = names.state_type();
    let abstraction_trait = names.abstraction_trait();
    let enum_aliases: BTreeSet<String> = enums.keys().cloned().collect();
    // A contract of the init or of an operation applies a function of the
    // world at the harness's world, `world` (docs/adr/0170, the amendment of
    // 2026-12-07).
    let translator = Translator::new(m, &l, &enum_aliases).applying_functions_at("world");

    // The module's names: the seam's unit's, brought in whole, the units of its
    // enumerations, and the harness's own.
    let mut module = Scope::new(m, Language::Rust);
    for name in [
        &operations_trait,
        &world_trait,
        &state_type,
        &abstraction_trait,
    ] {
        module.take(name, format!("`{name}` of the seam's unit"))?;
    }
    for bound in byte_bounds(m) {
        module.take(
            &names.bytes(&bound),
            format!("the type of a `bytes[{}]`", bound.written()),
        )?;
    }
    for bound in text_bounds(m) {
        module.take(
            &names.text(&bound),
            format!("the type of a `string[{}]`", bound.written()),
        )?;
    }
    for (name, what) in MODULE_NAMES {
        module.take(name, what.to_string())?;
    }
    let mut units = Units::default();
    units.enumerations(&mut module, &target.interface, m, &l, imports, enums)?;
    // And the unit of each enumeration a field of a record an operation
    // answers is of, whose variants the covers name (the amendment in order
    // step 5).
    for alias in record_enumerations(m, names.records()) {
        if let Some(import) = imports
            .iter()
            .find(|import| import.kind == "enum" && import.alias == alias)
        {
            units.bring(
                &mut module,
                &target.interface,
                import,
                format!("the unit of the enumeration `{alias}`"),
            )?;
        }
    }

    // The handles, each a type of the harness's own.
    let mut handles = Vec::with_capacity(m.world.handles.len());
    for handle in &m.world.handles {
        let assoc = names.handle(&handle.name);
        let ident = format!("{assoc}Handle");
        module.take(
            &ident,
            format!("the harness's type of the handle `{}`", handle.name),
        )?;
        handles.push(serde_json::json!({
            "name": handle.name,
            "assoc": assoc,
            "ident": ident,
        }));
    }

    // The seams below, each held by the world as its checked caller over a
    // stub that answers each operation within its contract (docs/adr/0170,
    // the amendment for the first seam written above another, item 2).
    let mut parts = BelowParts::default();
    let mut world_scope = Scope::new(m, Language::Rust);
    world_scope.hold("state", "the harness's world state".to_string());
    let mut below_paths = BTreeMap::new();
    for one in below {
        let Some(import) = imports
            .iter()
            .find(|import| import.kind == "seam" && import.alias == one.alias)
        else {
            return Err(refused(
                m,
                format!("the seam below imported as `{}` was not read", one.alias),
            ));
        };
        world_scope.take(
            &snake(&one.alias),
            format!("the seam below `{}`", one.alias),
        )?;
        below_stub(
            one,
            &[one.alias.as_str()],
            import,
            target,
            &mut module,
            &mut units,
            &mut parts,
        )?;
        below_fields(one, &one.alias, &mut below_paths);
    }

    // The functions of the world, each answered by a memo of the harness's
    // world beside its calls (docs/adr/0170, the amendment of 2026-12-07).
    let functions = harness_functions(m, &l, &names)?;

    // The world, read as the simulated world reads it (`seam_world`).
    let world_fields = shapes(&m.world.state);
    let abstract_fields = shapes(&m.state);
    let world_state_fields = world_state_fields(m, &l, &names);
    let no_fields = BTreeMap::new();
    let calls: Vec<serde_json::Value> = world_calls(m, &l, &names, &translator)?
        .iter()
        .map(|call| call.harness_json())
        .collect();

    // The body.
    let body_fields: Vec<String> = match &target.fields {
        BodyFields::Named(fields) => fields.iter().map(|f| format!("{f}: Any::any()")).collect(),
        BodyFields::Tuple(count) => (0..*count).map(|i| format!("{i}: Any::any()")).collect(),
        BodyFields::Unit => Vec::new(),
    };
    let body_literal = if body_fields.is_empty() {
        "Body {}".to_string()
    } else {
        format!("Body {{ {} }}", body_fields.join(", "))
    };

    // The init.
    let init = match &m.init {
        None => None,
        Some(init) => {
            let what = "the init".to_string();
            let mut scope = function_scope(m);
            let params = param_shapes(&init.params, &mut scope, &what)?;
            let Some(alias) = init.result.enum_alias() else {
                return Err(refused(
                    m,
                    "the init's result is no enumeration".to_string(),
                ));
            };
            let Some(enumeration) = enums.get(alias) else {
                return Err(refused(
                    m,
                    format!("the enumeration `{alias}` cannot be read"),
                ));
            };
            let Some(success) = successes(init, enumeration).first().copied() else {
                return Err(refused(
                    m,
                    "the init's result leaves no success".to_string(),
                ));
            };
            // The seams below are read before the init where it is assumed,
            // and after it where it is asserted.
            let pre = Reading {
                bare: &no_fields,
                bare_now: "",
                bare_then: "",
                world: &world_fields,
                world_now: "world.state",
                world_then: "world_before",
                below: &below_paths,
                below_now: "below_before",
                below_then: "below_before",
                params: params.clone(),
                result: Some(Shape::Enum),
            };
            let post = Reading {
                bare: &no_fields,
                bare_now: "",
                bare_then: "",
                world: &world_fields,
                world_now: "world.state",
                world_then: "world_before",
                below: &below_paths,
                below_now: "below_after",
                below_then: "below_before",
                params,
                result: Some(Shape::Enum),
            };
            let requires = init
                .requires
                .iter()
                .map(|clause| translator.condition(clause, &pre))
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let ensures = init
                .ensures
                .iter()
                .map(|clause| {
                    Ok(serde_json::json!({
                        "rust": translator.condition(clause, &post)?,
                        "message": message(format!("the init ensures `{}`", quoted(clause))),
                    }))
                })
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let named_world = init.frame().world;
            let failures: Vec<String> = init
                .fails
                .iter()
                .map(|f| variant(&l, alias, &f.outcome))
                .collect();
            // A failure is one the init declares; an init that declares none
            // fails with none.
            let declared = if failures.is_empty() {
                "false".to_string()
            } else {
                format!("matches!(result, {})", failures.join(" | "))
            };
            let mut world_frame = frame(
                &m.world.state,
                &named_world,
                "world.state",
                "world_before",
                "the init",
            );
            world_frame.extend(below_frame(&below_paths, &named_world, "the init"));
            Some(serde_json::json!({
                "params": init_params(&names, &l, &init.params),
                "arguments": arguments(&init.params),
                "requires": requires,
                "success": variant(&l, alias, success),
                "declared": declared,
                "ensures": ensures,
                "world_frame": world_frame,
            }))
        }
    };

    // The operations.
    let mut operations = Vec::with_capacity(m.operations.len());
    for op in &m.operations {
        let ident = snake(&op.name);
        let what = format!("the operation `{}`", op.name);
        let harness = format!("operation_{ident}");
        module.take(&harness, format!("the harness of {what}"))?;
        let mut scope = function_scope(m);
        let params = param_shapes(&op.params, &mut scope, &what)?;
        let result_shape = op
            .result
            .as_ref()
            .map(|ty| Shape::of_result(ty, names.records(), Language::Rust));
        let pre = Reading {
            bare: &abstract_fields,
            bare_now: "before",
            bare_then: "before",
            world: &world_fields,
            world_now: "world.state",
            world_then: "world_before",
            below: &below_paths,
            below_now: "below_before",
            below_then: "below_before",
            params: params.clone(),
            result: None,
        };
        let post = Reading {
            bare: &abstract_fields,
            bare_now: "after",
            bare_then: "before",
            world: &world_fields,
            world_now: "world.state",
            world_then: "world_before",
            below: &below_paths,
            below_now: "below_after",
            below_then: "below_before",
            params,
            result: result_shape,
        };
        let requires = op
            .requires
            .iter()
            .map(|clause| translator.condition(clause, &pre))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = op
            .ensures
            .iter()
            .map(|clause| {
                Ok(serde_json::json!({
                    "rust": translator.condition(clause, &post)?,
                    "message": message(format!("{what} ensures `{}`", quoted(clause))),
                }))
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let SeamFrame {
            bare: named_state,
            world: named_world,
        } = op.frame();
        let mut unchanged = frame(&m.state, &named_state, "after", "before", &what);
        unchanged.extend(frame(
            &m.world.state,
            &named_world,
            "world.state",
            "world_before",
            &what,
        ));
        unchanged.extend(below_frame(&below_paths, &named_world, &what));
        // Each variant of an enumerated result is covered (the amendment of
        // order step 3, item 6), and of each enumerated field of a record it
        // answers (the amendment in order step 5).
        let record = op
            .result
            .as_ref()
            .and_then(SeamType::record_alias)
            .and_then(|alias| names.records().get(alias));
        let covers: Vec<serde_json::Value> =
            match (op.result.as_ref().and_then(SeamType::enum_alias), record) {
                (Some(alias), _) => enums
                    .get(alias)
                    .map(|enumeration| {
                        enumeration
                            .variants
                            .iter()
                            .map(|v| {
                                serde_json::json!({
                                    "condition": format!("result == {}", variant(&l, alias, v)),
                                    "message": literal_text(&format!("{} answers `{v}`", op.name)),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                (None, Some(record)) => record
                    .fields
                    .iter()
                    .flat_map(|(field, ty)| {
                        let ident = event_schema_field_ident(field, Language::Rust);
                        let variants = enum_alias_of(ty)
                            .and_then(|alias| Some((alias, enums.get(alias)?)))
                            .map(|(alias, enumeration)| {
                                enumeration
                                    .variants
                                    .iter()
                                    .map(|v| (variant(&l, alias, v), v.clone()))
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        variants.into_iter().map(move |(named, v)| {
                            serde_json::json!({
                                "condition": format!("result.{ident} == {named}"),
                                "message": literal_text(&format!(
                                    "{} answers `{field}` `{v}`",
                                    op.name
                                )),
                            })
                        })
                    })
                    .collect(),
                (None, None) => Vec::new(),
            };
        // An operation that waits is handed any handle of its call's identity
        // (docs/adr/0243, D1), which its body only moves.
        let mut params = init_params(&names, &l, &op.params);
        let mut handed = String::new();
        if op.waits {
            params.insert(
                0,
                serde_json::json!({
                    "ident": HARNESS_CALL,
                    "ty": format!("{}Handle", names.handle(CALL_HANDLE)),
                }),
            );
            handed.push_str(&format!(", {HARNESS_CALL}"));
        }
        // An operation that pulls is lent an empty page (docs/adr/0243, D2),
        // as its caller lends it.
        let page = op.pull.as_ref().map(|_| {
            serde_json::json!({
                "ident": HARNESS_PAGE,
                "ty": names.pull_page(&op.name),
            })
        });
        if page.is_some() {
            handed.push_str(&format!(", &mut {HARNESS_PAGE}"));
        }
        handed.push_str(&arguments(&op.params));
        operations.push(serde_json::json!({
            "name": op.name,
            "ident": ident,
            "harness": harness,
            "params": params,
            "arguments": handed,
            "page": page,
            "has_result": op.result.is_some(),
            "requires": requires,
            "reached": literal_text(&format!("{} reached", op.name)),
            "invariant": message(format!("{what} keeps the invariant")),
            "ensures": ensures,
            "unchanged": unchanged,
            "covers": covers,
        }));
    }

    // The unwinding bound (the amendment of order step 3, item 7), the
    // fields of the records the operations answer among the values compared
    // (the amendment of 2026-12-07).
    let record_lengths = names
        .records()
        .values()
        .flat_map(|record| record.fields.iter().map(|(_, ty)| ty))
        .flat_map(lengths);
    let seam_bound = m
        .value_types()
        .into_iter()
        .flat_map(lengths)
        .chain(record_lengths)
        .chain(below_lengths(below))
        .max()
        .unwrap_or(0);
    let unwind = u64::from(seam_bound).max(target.body_loop_bound) + 1;

    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert("interface".into(), target.interface.clone().into());
    ctx.insert("enum_uses".into(), serde_json::json!(units.lines));
    ctx.insert("enum_any".into(), serde_json::json!(units.enum_any));
    ctx.insert(
        "list_any".into(),
        serde_json::json!(units.list_elements("::sce_forge_runtime::portable")),
    );
    ctx.insert("any_bytes".into(), writes_any(m, below, byte_bounds).into());
    ctx.insert("any_text".into(), writes_any(m, below, text_bounds).into());
    ctx.insert("stubs".into(), serde_json::json!(parts.stubs));
    ctx.insert("callers".into(), serde_json::json!(parts.callers));
    ctx.insert("handles".into(), serde_json::json!(handles));
    // The world makes the handle of a call's identity where an operation
    // waits: any value, as every handle the harness's world gives.
    ctx.insert(
        "call_handle".into(),
        serde_json::json!(m.waits().then(|| serde_json::json!({
            "method": snake(CALL_HANDLE),
            "ty": format!("{}Handle", names.handle(CALL_HANDLE)),
        }))),
    );
    ctx.insert("world_trait".into(), world_trait.into());
    ctx.insert(
        "world_state_fields".into(),
        serde_json::json!(world_state_fields),
    );
    ctx.insert("calls".into(), serde_json::json!(calls));
    ctx.insert("functions".into(), serde_json::json!(functions));
    ctx.insert("operations_trait".into(), operations_trait.into());
    ctx.insert("abstraction_trait".into(), abstraction_trait.into());
    ctx.insert("has_state".into(), (!m.state.is_empty()).into());
    ctx.insert("state_type".into(), state_type.into());
    ctx.insert("body_type".into(), target.body.clone().into());
    ctx.insert("body_literal".into(), body_literal.into());
    ctx.insert("init".into(), serde_json::json!(init));
    ctx.insert("operations".into(), serde_json::json!(operations));
    ctx.insert("unwind".into(), unwind.into());
    l.render(env, "seam_harness", ctx)
}

/// The functions of the world of `m` as the harness's world answers them
/// (docs/adr/0170, the amendment of 2026-12-07), each a memo of the answers it
/// gave, by the arguments it gave them for: an application to arguments it
/// has answered answers as it did, and one to others chooses any value of the
/// result's type, the random oracle of a model checker sampled lazily. Each
/// argument is held as a contract reads it: a byte string and a text as their
/// bytes, an integer as `i128`, a `bool` as it is. Each memo's method is taken
/// beside the world's calls.
fn harness_functions(
    m: &SeamModel,
    l: &LangCtx,
    names: &RustNames,
) -> Result<Vec<serde_json::Value>, ForgeError> {
    let mut methods = Scope::new(m, Language::Rust);
    for call in m.world.calls.iter().filter(|call| !call.function) {
        methods.hold(
            &snake(&call.name),
            format!("the world call `{}`", call.name),
        );
    }
    let mut functions = Vec::new();
    for function in m.functions() {
        let method = apply_method(&function.name);
        methods.take(
            &method,
            format!(
                "the harness's answer of the function `{}` of the world",
                function.name
            ),
        )?;
        let Some(SeamType::Value(answer)) = &function.result else {
            return Err(refused(
                m,
                format!(
                    "the function `{}` of the world answers no value",
                    function.name
                ),
            ));
        };
        let mut params = String::new();
        let mut key_type = String::from("(");
        let mut key = String::from("(");
        for (at, param) in function.params.iter().enumerate() {
            let arg = format!("arg{at}");
            let (ty, held, value) = match param.sce_type.value() {
                Some(TypeOf::Bytes { .. } | TypeOf::Text { .. } | TypeOf::Regexp { .. }) => {
                    ("&[u8]", "Vec<u8>", format!("{arg}.to_vec()"))
                }
                Some(TypeOf::Scalar(SceType::Bool)) => ("bool", "bool", arg.clone()),
                _ => ("i128", "i128", arg.clone()),
            };
            params.push_str(&format!(", {arg}: {ty}"));
            key_type.push_str(&format!("{held}, "));
            key.push_str(&format!("{value}, "));
        }
        key_type.push(')');
        key.push(')');
        functions.push(serde_json::json!({
            "name": function.name,
            "ident": snake(&function.name),
            "method": method,
            "params": params,
            "key_type": key_type,
            "key": key,
            "result": names.value(l, answer),
        }));
    }
    Ok(functions)
}

/// The parameters of the init or an operation as the harness holds them: each
/// a local of its value's type.
fn init_params(names: &RustNames, l: &LangCtx, params: &[SeamParam]) -> Vec<serde_json::Value> {
    params
        .iter()
        .map(|p| {
            serde_json::json!({
                "ident": snake(&p.name),
                "ty": names.slot(l, &p.sce_type),
            })
        })
        .collect()
}

/// The assertions of the frame condition: each field of `fields` that the
/// frame `named` does not list is `then` after the call as it was before.
fn frame(
    fields: &[SeamField],
    named: &BTreeSet<String>,
    now: &str,
    then: &str,
    what: &str,
) -> Vec<serde_json::Value> {
    fields
        .iter()
        .filter(|f| !named.contains(&f.name))
        .map(|f| {
            let ident = snake(&f.name);
            serde_json::json!({
                "rust": format!("{now}.{ident} == {then}.{ident}"),
                "message": message(format!("{what} leaves `{}` as it was", f.name)),
            })
        })
        .collect()
}

/// The enumerations the fields of the records the operations of `m` answer
/// are of, each once, as `records` reads them.
fn record_enumerations<'r>(
    m: &SeamModel,
    records: &'r BTreeMap<String, ResultRecord>,
) -> Vec<&'r str> {
    let mut aliases: Vec<&str> = Vec::new();
    for record in m
        .operations
        .iter()
        .filter_map(|op| op.result.as_ref()?.record_alias())
        .filter_map(|alias| records.get(alias))
    {
        for alias in record.fields.iter().filter_map(|(_, ty)| enum_alias_of(ty)) {
            if !aliases.contains(&alias) {
                aliases.push(alias);
            }
        }
    }
    aliases
}

/// The alias of the enumeration a value of `ty` is of, when it is one.
fn enum_alias_of(ty: &ValueType) -> Option<&str> {
    match ty {
        TypeOf::Scalar(SceType::Enum(reference)) => Some(&reference.alias),
        _ => None,
    }
}

/// The bounds of the byte strings and the texts and the lengths of the fixed
/// arrays a value of `ty` holds: each a loop of that length in what copies or
/// compares it. A fixed array whose elements core compares as bytes (the
/// fixed-width integers, `bool` and fixed arrays of them, `BytewiseEq`) is
/// compared whole by `raw_eq`, which Kani unrolls as a loop over its bytes,
/// so its length counts its bytes (the amendment in order step 5); one of
/// other elements is compared element by element, a loop of its length. A
/// list of a count is counted at its bound as the fixed array of that length
/// is, since the slice of the values it holds is compared as an array is; a
/// value that may be absent holds the loops of the value it holds.
fn lengths(ty: &ValueType) -> Vec<u32> {
    match ty {
        TypeOf::Bytes { max } | TypeOf::Text { max } | TypeOf::Regexp { max } => vec![max.max],
        TypeOf::List { elem, max } => {
            let mut all = lengths(elem);
            all.push(max.max.saturating_mul(bytewise_width(elem).unwrap_or(1)));
            all
        }
        TypeOf::Optional { elem } => lengths(elem),
        _ => Vec::new(),
    }
}

/// The width in bytes of a value of `ty` core compares as bytes: a
/// fixed-width integer, a `bool`, or a fixed array of them; `None` for a
/// value it compares otherwise (an enumeration, a float, a byte string).
fn bytewise_width(ty: &ValueType) -> Option<u32> {
    match ty {
        TypeOf::Scalar(SceType::Bool) => Some(1),
        TypeOf::Scalar(scalar) => scalar.int_bit_width().map(|bits| bits / 8),
        TypeOf::List { elem, max } => max.max.checked_mul(bytewise_width(elem)?),
        _ => None,
    }
}
