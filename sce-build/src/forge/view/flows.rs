// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The certification of what leaves a machine (docs/adr/0151, D10): no value
//! that leaves a machine depends on a row of a filtered table, a variable bound
//! to a table a view with a viewer reads through `<sce:visible>`, explicitly
//! (it was computed from one) or implicitly (it was computed, written or sent
//! under a guard, a branch, a loop or a failure that read one).
//!
//! It is certification (Denning and Denning 1977) read as a type system
//! (Volpano, Smith and Irvine 1996). A label is a set of filtered tables, and
//! the least labels that satisfy the rules are the least solution of monotone
//! constraints over a finite lattice of sets. Each constraint says that what
//! one point holds flows into another, so the least label of a point is the
//! set of filtered tables from which a chain of flows reaches it. The
//! certification builds the graph of those flows ([`Flows`]), and refuses the
//! first point where a value leaves the machine that a filtered table reaches,
//! with the chain it found (`view/filtered-table-flows-out`).
//!
//! The points of the graph:
//!
//! - **a variable**, read whole: a field or an element of it is the variable;
//! - **a field of an event's data**, by the descriptor it is read or written
//!   under, joined to every field of the same name, or the whole data, under a
//!   descriptor some event name matches with it. A field whose value flows into
//!   a filtered table anywhere in the document is labelled with that table: a
//!   content kept in a filtered table is as secret where it arrives as where it
//!   is kept;
//! - **an internal event**, by its name: a `<raise>`, a `<send>` to
//!   `#_internal`, `error.execution` and the done event of each state. An
//!   external event's arrival and name are public;
//! - **a state's activity**, which `In()` reads and a history records, and
//!   **what a history records**;
//! - **whether a transition is enabled**, from its source state's activity, the
//!   internal events it matches and its guard, and **whether it is taken**, from
//!   its own enabling and that of every transition on an event it may share,
//!   which may be chosen in its place;
//! - **each point where a value leaves the machine**: a variable declared
//!   `sce:direction="out"`, a variable bound to a table a view declares public,
//!   a send of any type but to `#_internal` (its event, target, delay, data
//!   and whether it is sent at all), a cancel, a send over a link and the end of
//!   a handle, an invocation's start and parameters, and the end of the machine
//!   at a final state with its done data.
//!
//! A piece of executable content runs at the label of the transition that
//! runs it, or of the state whose entry, exit, initial or history default it is,
//! joined with every `<if>` condition and `<foreach>` array that chose to run
//! it and with whatever an earlier statement of its block read, since a
//! statement that fails ends the block and raises `error.execution`.
//!
//! The certification is conservative where D10 lets it be: every expression
//! may fail; an algorithm's call labels what it returns and each map it writes
//! with every argument it is given, whichever its body reads; and a statement
//! it reads no meaning of, a `<script>`, a native action, a test component's
//! statement or an `<invoke>`'s `<finalize>`, is refused by name in a machine
//! that holds a filtered table.

use std::collections::{BTreeMap, VecDeque};

use super::held::{site_named, Shown};
use super::page_call;
use crate::event_descriptor::{attribute_matches, EventDescriptor};
use crate::forge::error::{ForgeError, GenerateError, Located, SourceLocation, ValidationError};
use crate::forge::expr::{ExprKind, TypedExpr, WrittenStep};
use crate::model::{
    Action, BlockContent, BlockRole, ContentBlock, ContentSite, DoneDataContent, HeldView, Invoke,
    MeshRpcTarget, SCXMLModel,
};

/// The descriptor of a read of `_event` where no transition's event names
/// it, and the name of an internal event its sender computes: every event.
const ANY: &str = "*";

/// The internal event a failed statement raises.
const ERROR_EXECUTION: &str = "error.execution";

/// Refuse `model` where a value that leaves it depends on a row of a filtered
/// table, naming where it leaves, the table and the chain of flows between
/// them (`view/filtered-table-flows-out`); and where it holds a filtered table
/// and a statement the certification reads no meaning of. A machine that holds
/// no filtered table is certified as it is.
pub fn certify(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let filtered = filtered_tables(model);
    let viewed: Vec<&HeldView> = model
        .views
        .iter()
        .filter(|held| {
            held.resolved
                .as_ref()
                .is_some_and(|view| !view.has_one_value())
        })
        .collect();
    if filtered.is_empty() && viewed.is_empty() {
        return Ok(());
    }
    let mut flows = Flows::new(model);
    flows.name_transitions();
    flows.data();
    flows.views();
    flows.content();
    flows.control();
    // The value of a view with a viewer is one per viewer kept, read through a
    // hold (D9), and that of a view with parameters one per binding of them,
    // read as pages (docs/adr/0194, D6), so its point is the source of no flow:
    // a page the machine reads flows out of the view's tables. The judge refuses
    // the expressions that read one where they stand, and this any flow out of
    // one that no expression it judged gives.
    for held in viewed {
        let point = flows.var(&held.id);
        let read = flows.out[point].first();
        if let Some((edge, why)) = read.and_then(|edge| Some((edge, page_call::valueless(held)?))) {
            let at = held.source_location.as_ref();
            return Err(Located::new(
                ValidationError::ViewReadMismatch {
                    variable: held.id.clone(),
                    view: held.view.clone(),
                    read: held.id.clone(),
                    reason: format!(
                        "{why}; it flows into {} ({})",
                        flows.describe(edge.to),
                        edge.how
                    ),
                }
                .into(),
                diag_label,
                at.and_then(|at| at.line),
                at.and_then(|at| at.col),
            ));
        }
    }
    if filtered.is_empty() {
        return Ok(());
    }
    if let Some((what, at)) = flows.refused.take() {
        let at = at.as_ref();
        return Err(Located::new(
            GenerateError::unsupported_at(
                format!(
                    "{what}: the certification of what leaves a machine that holds a filtered \
                     table reads no meaning of it, so it cannot say that no value it moves \
                     depends on a row a viewer may not read (docs/adr/0151, D10)"
                ),
                at.cloned(),
            )
            .into(),
            diag_label,
            at.and_then(|at| at.line),
            at.and_then(|at| at.col),
        ));
    }
    flows.join_fields();
    let tables: Vec<usize> = filtered
        .iter()
        .map(|variable| flows.point(Point::Var(variable.clone())))
        .collect();
    flows.label_fields(&tables);
    match flows.first_leak(&tables) {
        None => Ok(()),
        Some(leak) => {
            let at = flows.leaves[leak.leave].at.as_ref();
            Err(Located::new(
                ValidationError::ViewFilteredTableFlowsOut {
                    leaves: flows.leaves[leak.leave].what.clone(),
                    table: leak.table,
                    chain: leak.chain,
                }
                .into(),
                diag_label,
                at.and_then(|at| at.line),
                at.and_then(|at| at.col),
            ))
        }
    }
}

/// Each variable of `model` bound to a table a view it holds shows through a
/// filter of relations, once, in the order the views and their tables are
/// declared.
fn filtered_tables(model: &SCXMLModel) -> Vec<String> {
    let mut filtered: Vec<String> = Vec::new();
    for view in model.views.iter().filter_map(|held| held.resolved.as_ref()) {
        for table in &view.tables {
            if table.shown == Shown::Filtered && !filtered.contains(&table.variable) {
                filtered.push(table.variable.clone());
            }
        }
    }
    filtered
}

/// A point of the graph of flows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Point {
    /// A variable, read and written whole.
    Var(String),
    /// A field of the data of an event under a descriptor; the empty field is
    /// the whole data.
    Field { event: String, field: String },
    /// That an internal event of this name was raised.
    Event(String),
    /// A state's activity.
    Active(String),
    /// What a history records.
    Recorded(String),
    /// Whether the transition of this index of this state is enabled.
    Enabled(String, usize),
    /// Whether the transition of this index of this state is taken.
    Taken(String, usize),
    /// A point where a value leaves the machine, by its place in
    /// [`Flows::leaves`].
    Leaves(usize),
}

/// A point where a value leaves the machine.
struct Leave {
    what: String,
    at: Option<SourceLocation>,
}

/// A flow out of a point: where to, and how, as the refusal names it.
struct Edge {
    to: usize,
    how: String,
}

/// A point the content runs under, and why it does.
#[derive(Clone)]
struct Pc {
    point: usize,
    why: String,
}

/// What a block of content is read under: where it stands, and the
/// descriptors its `_event` is read by.
struct Ctx {
    site: String,
    events: Vec<String>,
}

/// The first point where a value leaves that a filtered table reaches.
struct Leak {
    leave: usize,
    table: String,
    chain: String,
}

/// The graph of flows of one machine.
struct Flows<'m> {
    model: &'m SCXMLModel,
    points: Vec<Point>,
    index: BTreeMap<Point, usize>,
    out: Vec<Vec<Edge>>,
    leaves: Vec<Leave>,
    /// Each transition, by its state and index, as a refusal names it.
    names: BTreeMap<(String, usize), String>,
    /// The first statement the certification reads no meaning of.
    refused: Option<(String, Option<SourceLocation>)>,
}

impl<'m> Flows<'m> {
    fn new(model: &'m SCXMLModel) -> Self {
        Flows {
            model,
            points: Vec::new(),
            index: BTreeMap::new(),
            out: Vec::new(),
            leaves: Vec::new(),
            names: BTreeMap::new(),
            refused: None,
        }
    }

    fn point(&mut self, point: Point) -> usize {
        if let Some(&at) = self.index.get(&point) {
            return at;
        }
        let at = self.points.len();
        self.points.push(point.clone());
        self.index.insert(point, at);
        self.out.push(Vec::new());
        at
    }

    fn var(&mut self, name: &str) -> usize {
        self.point(Point::Var(name.to_string()))
    }

    fn flow(&mut self, from: usize, to: usize, how: String) {
        if from != to {
            self.out[from].push(Edge { to, how });
        }
    }

    /// `what` writes `to` from `reads`, run under `pc`.
    fn write(&mut self, to: usize, reads: &[usize], pc: &[Pc], what: &str) {
        for &read in reads {
            self.flow(read, to, format!("explicit: {what}"));
        }
        for under in pc {
            self.flow(
                under.point,
                to,
                format!("implicit: {what}, under {}", under.why),
            );
        }
    }

    /// A point where a value leaves the machine.
    fn leave(&mut self, what: String, at: Option<SourceLocation>) -> usize {
        let place = self.leaves.len();
        self.leaves.push(Leave { what, at });
        self.point(Point::Leaves(place))
    }

    fn refuse(&mut self, what: String, at: Option<SourceLocation>) {
        if self.refused.is_none() {
            self.refused = Some((what, at));
        }
    }

    /// How a refusal names `point`.
    fn describe(&self, point: usize) -> String {
        match &self.points[point] {
            Point::Var(name) => format!("'{name}'"),
            Point::Field { event, field } if field.is_empty() => {
                format!("the data of the event '{event}'")
            }
            Point::Field { event, field } => format!("_event.data.{field} of the event '{event}'"),
            Point::Event(name) if name == ANY => {
                "an internal event whose name is computed".to_string()
            }
            Point::Event(name) => format!("the internal event '{name}'"),
            Point::Active(state) => format!("the activity of state '{state}'"),
            Point::Recorded(history) => format!("what <history> '{history}' records"),
            Point::Enabled(state, index) => {
                format!("whether {} is enabled", self.named(state, *index))
            }
            Point::Taken(state, index) => format!("whether {} is taken", self.named(state, *index)),
            Point::Leaves(place) => self.leaves[*place].what.clone(),
        }
    }

    fn named(&self, state: &str, index: usize) -> String {
        self.names
            .get(&(state.to_string(), index))
            .cloned()
            .unwrap_or_else(|| format!("transition {index} of state '{state}'"))
    }

    /// The point content runs under, and why.
    fn pc(&mut self, point: Point) -> Pc {
        let point = self.point(point);
        Pc {
            point,
            why: self.describe(point),
        }
    }

    fn name_transitions(&mut self) {
        let model = self.model;
        for (id, state) in &model.states {
            for (index, transition) in state.transitions.iter().enumerate() {
                let block = ContentBlock {
                    state: id,
                    site: ContentSite::Transition(index),
                    content: BlockContent::Transition(transition),
                };
                self.names.insert((id.clone(), index), site_named(&block));
            }
        }
    }

    // ── What an expression reads ───────────────────────────────────────

    /// The points the expression `text` reads, with `_event` read by
    /// `events`. A text the expression reader does not take, which the build
    /// has judged already, is read as every name it spells.
    fn reads(&mut self, text: &str, events: &[String]) -> Vec<usize> {
        let text = text.trim();
        if text.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        match crate::forge::expr::parse_to_ast(text) {
            Ok(ast) => self.read(&ast, events, &mut out),
            Err(_) => self.read_spelled(text, events, &mut out),
        }
        out
    }

    fn read(&mut self, node: &TypedExpr, events: &[String], out: &mut Vec<usize>) {
        if let Some(path) = crate::forge::expr::place_path(node) {
            self.read_path(&path, events, out);
            self.read_indices(node, events, out);
            return;
        }
        if let ExprKind::Call { callee, args, .. } = &node.kind {
            // A page of a view is computed of the tables the view reads.
            if let Some(held) = page_call::page_of(callee, &self.model.views) {
                for table in held.resolved.iter().flat_map(|view| &view.tables) {
                    out.push(self.var(&table.variable));
                }
                for arg in args {
                    self.read(arg, events, out);
                }
                return;
            }
            match &callee.kind {
                ExprKind::Ident(name) if name == "In" => match args.first().map(|arg| &arg.kind) {
                    Some(ExprKind::StringLit { value }) if args.len() == 1 => {
                        out.push(self.point(Point::Active(value.clone())));
                    }
                    _ => {
                        let states: Vec<String> = self.model.states.keys().cloned().collect();
                        for state in states {
                            out.push(self.point(Point::Active(state)));
                        }
                        for arg in args {
                            self.read(arg, events, out);
                        }
                    }
                },
                // A function's name is no value: what it computes is read
                // from its arguments.
                ExprKind::Ident(_) => {
                    for arg in args {
                        self.read(arg, events, out);
                    }
                }
                _ => {
                    self.read(callee, events, out);
                    for arg in args {
                        self.read(arg, events, out);
                    }
                }
            }
            return;
        }
        for child in node.children() {
            self.read(child, events, out);
        }
    }

    /// The indices read on the way along the place `node` reads.
    fn read_indices(&mut self, node: &TypedExpr, events: &[String], out: &mut Vec<usize>) {
        match &node.kind {
            ExprKind::Member { object, .. } => self.read_indices(object, events, out),
            ExprKind::Index { object, index } => {
                self.read_indices(object, events, out);
                self.read(index, events, out);
            }
            _ => {}
        }
    }

    /// The point the place `path` reads: a field of the event's data, its
    /// whole data, or a variable. What else `_event` holds, its name and where
    /// it came from, is public for an external event and the label of its
    /// arrival for an internal one, which the transition that reads it runs
    /// under.
    fn read_path(&mut self, path: &str, events: &[String], out: &mut Vec<usize>) {
        let root_end = path.find(['.', '[']).unwrap_or(path.len());
        let (root, rest) = path.split_at(root_end);
        if root != "_event" {
            out.push(self.var(root));
            return;
        }
        let field = if rest.is_empty() {
            Some(String::new())
        } else {
            rest.strip_prefix(".data").and_then(|after| {
                if after.is_empty() || after.starts_with('[') {
                    Some(String::new())
                } else {
                    after.strip_prefix('.').map(|after| {
                        let end = after.find(['.', '[']).unwrap_or(after.len());
                        after[..end].to_string()
                    })
                }
            })
        };
        if let Some(field) = field {
            for event in events {
                out.push(self.point(Point::Field {
                    event: event.clone(),
                    field: field.clone(),
                }));
            }
        }
    }

    /// Every name `text` spells, read as a variable, the whole data of the
    /// event where it spells `_event`, and every state's activity where it
    /// spells `In`.
    fn read_spelled(&mut self, text: &str, events: &[String], out: &mut Vec<usize>) {
        let names: Vec<&str> = text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|name| name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_'))
            .collect();
        for name in names {
            match name {
                "_event" => self.read_path("_event", events, out),
                "In" => {
                    let states: Vec<String> = self.model.states.keys().cloned().collect();
                    for state in states {
                        out.push(self.point(Point::Active(state)));
                    }
                }
                _ => out.push(self.var(name)),
            }
        }
    }

    /// The variable the place `location` writes, and what its indices read.
    fn place(&mut self, location: &str, events: &[String]) -> Option<(usize, Vec<usize>)> {
        let location = location.trim();
        if location.is_empty() {
            return None;
        }
        let mut reads = Vec::new();
        let root = match crate::forge::expr::written_steps(location) {
            Some((root, steps)) => {
                for step in steps {
                    if let WrittenStep::Index(index) = step {
                        reads.extend(self.reads(&index, events));
                    }
                }
                root
            }
            None => location
                .split(['.', '['])
                .next()
                .unwrap_or(location)
                .trim()
                .to_string(),
        };
        Some((self.var(&root), reads))
    }

    // ── The data, the views and the states ─────────────────────────────

    fn data(&mut self) {
        let model = self.model;
        let variables = model.variables.iter().chain(
            model
                .states
                .values()
                .flat_map(|state| state.datamodel.iter()),
        );
        for variable in variables {
            let to = self.var(&variable.id);
            let any = [ANY.to_string()];
            let mut reads = self.reads(&variable.expr, &any);
            for field in &variable.record_fields {
                reads.extend(self.reads(&field.expr, &any));
            }
            self.write(
                to,
                &reads,
                &[],
                &format!("the initial value of '{}'", variable.id),
            );
            if variable.is_published() {
                let leave = self.leave(
                    format!(
                        "the variable '{}', declared sce:direction=\"out\"",
                        variable.id
                    ),
                    variable.source_location.clone(),
                );
                self.flow(to, leave, "explicit: the snapshot carries it".to_string());
            }
        }
    }

    fn views(&mut self) {
        let model = self.model;
        for held in &model.views {
            let Some(view) = &held.resolved else {
                continue;
            };
            let value = self.var(&held.id);
            for table in &view.tables {
                let from = self.var(&table.variable);
                self.flow(
                    from,
                    value,
                    format!(
                        "explicit: the view held in '{}' is computed from it",
                        held.id
                    ),
                );
                if table.shown == Shown::Public {
                    let at = held
                        .bindings
                        .iter()
                        .find(|binding| binding.expr.trim() == table.variable)
                        .and_then(|binding| binding.source_location.clone())
                        .or_else(|| held.source_location.clone());
                    let leave = self.leave(
                        format!(
                            "the variable '{}', bound to the table '{}' the view '{}' declares \
                             public",
                            table.variable, table.table, held.view
                        ),
                        at,
                    );
                    self.flow(
                        from,
                        leave,
                        "explicit: every viewer is shown its rows".to_string(),
                    );
                }
            }
        }
    }

    /// The parent of the state or history `id`, `None` at the top.
    fn parent_of(&self, id: &str) -> Option<&'m str> {
        let model = self.model;
        match model.states.get(id) {
            Some(state) => state.parent.as_deref(),
            None => model
                .history_states
                .get(id)
                .map(|history| history.parent.as_str()),
        }
    }

    /// Whether `id` is a state or history below `ancestor`.
    fn is_below(&self, id: &str, ancestor: &str) -> bool {
        let mut at = self.parent_of(id);
        while let Some(parent) = at {
            if parent == ancestor {
                return true;
            }
            at = self.parent_of(parent);
        }
        false
    }

    /// Every state below `ancestor`, or every state where it is the top.
    fn below(&self, ancestor: Option<&str>) -> Vec<String> {
        self.model
            .states
            .keys()
            .filter(|id| ancestor.is_none_or(|ancestor| self.is_below(id, ancestor)))
            .cloned()
            .collect()
    }

    /// The states a transition of `source` to `targets` may exit or enter:
    /// every state below its domain, the nearest state that holds the source
    /// and every target and is no parallel state, the source itself for an
    /// internal transition to states below it, or the top. `None` for a
    /// transition with no target, which moves no state.
    fn moved(&self, source: &str, targets: &[String], internal: bool) -> Option<Vec<String>> {
        if targets.is_empty() {
            return None;
        }
        let model = self.model;
        let compound = |id: &str| {
            model
                .states
                .get(id)
                .is_some_and(|state| !state.is_parallel && !state.children.is_empty())
        };
        if internal
            && compound(source)
            && targets.iter().all(|target| self.is_below(target, source))
        {
            return Some(self.below(Some(source)));
        }
        let mut at = self.parent_of(source);
        while let Some(ancestor) = at {
            let holds = model
                .states
                .get(ancestor)
                .is_some_and(|state| !state.is_parallel)
                && targets.iter().all(|target| self.is_below(target, ancestor));
            if holds {
                return Some(self.below(Some(ancestor)));
            }
            at = self.parent_of(ancestor);
        }
        Some(self.below(None))
    }

    // ── The content ────────────────────────────────────────────────────

    fn content(&mut self) {
        let model = self.model;
        for block in model.content_blocks_in_document_order() {
            let site = site_named(&block);
            let pc = match block.site {
                ContentSite::Transition(index) => {
                    self.pc(Point::Taken(block.state.to_string(), index))
                }
                ContentSite::Entry(_)
                | ContentSite::Exit(_)
                | ContentSite::Initial
                | ContentSite::HistoryDefault(_) => self.pc(Point::Active(block.state.to_string())),
            };
            let events = match block.transition() {
                Some(transition) if !transition.event.trim().is_empty() => transition
                    .event
                    .split_whitespace()
                    .map(str::to_string)
                    .collect(),
                _ => vec![ANY.to_string()],
            };
            self.block(block.actions(), &[pc], &Ctx { site, events });
        }
    }

    /// The statements `actions` run under `pc`, each under what the ones
    /// before it read, since a statement that fails ends the block. Returns
    /// what a failure of any of them depends on, which ends the block that
    /// holds them too.
    fn block(&mut self, actions: &[Action], pc: &[Pc], ctx: &Ctx) -> Vec<Pc> {
        let mut pc = pc.to_vec();
        let mut failures: Vec<Pc> = Vec::new();
        for action in actions {
            let failed = self.action(action, &pc, ctx);
            if failed.is_empty() {
                continue;
            }
            let error = self.point(Point::Event(ERROR_EXECUTION.to_string()));
            for under in &pc {
                self.flow(
                    under.point,
                    error,
                    format!(
                        "implicit: a statement that fails raises it, under {}",
                        under.why
                    ),
                );
            }
            for fails in failed {
                self.flow(fails.point, error, format!("implicit: {}", fails.why));
                if !pc.iter().any(|under| under.point == fails.point) {
                    pc.push(fails.clone());
                }
                if !failures.iter().any(|under| under.point == fails.point) {
                    failures.push(fails);
                }
            }
        }
        failures
    }

    /// `reads` as what a failure of `statement` depends on.
    fn failing(statement: &str, reads: Vec<usize>) -> Vec<Pc> {
        reads
            .into_iter()
            .map(|point| Pc {
                point,
                why: format!("whether {statement} failed, which ends its block"),
            })
            .collect()
    }

    /// The flows of one statement run under `pc`, and what a failure of it
    /// depends on.
    fn action(&mut self, action: &Action, pc: &[Pc], ctx: &Ctx) -> Vec<Pc> {
        let site = ctx.site.as_str();
        let events = ctx.events.as_slice();
        match action.action_type.as_str() {
            "assign" => {
                let statement = format!("the <assign> to '{}' in {site}", action.location.trim());
                let mut reads = self.reads(&action.expr, events);
                if let Some((to, indices)) = self.place(&action.location, events) {
                    reads.extend(indices);
                    self.write(to, &reads, pc, &statement);
                }
                Self::failing(&statement, reads)
            }
            "raise" => {
                let statement = format!("the <raise> of '{}' in {site}", action.event.trim());
                let to = self.point(Point::Event(action.event.trim().to_string()));
                self.write(to, &[], pc, &statement);
                Vec::new()
            }
            "send" => self.send(action, pc, ctx),
            crate::forge::link_send::ACTION_TYPE => {
                let statement = format!("the send over a link in {site}");
                let mut reads = self.send_reads(action, events);
                reads.extend(self.reads(&action.expr, events));
                let leave = self.leave(statement.clone(), action.source_location.clone());
                self.write(leave, &reads, pc, &statement);
                Self::failing(&statement, reads)
            }
            "cancel" => {
                let named = if action.sendid.trim().is_empty() {
                    action.sendidexpr.trim()
                } else {
                    action.sendid.trim()
                };
                let statement = format!("the <cancel> of '{named}' in {site}");
                let reads = self.reads(&action.sendidexpr, events);
                let leave = self.leave(statement.clone(), action.source_location.clone());
                self.write(leave, &reads, pc, &statement);
                Self::failing(&statement, reads)
            }
            crate::forge::link_close::ACTION_TYPE => {
                let statement = format!("the close of a link in {site}");
                let reads = self.reads(&action.location, events);
                let leave = self.leave(statement.clone(), action.source_location.clone());
                self.write(leave, &reads, pc, &statement);
                Self::failing(&statement, reads)
            }
            "sce_handle_end" => {
                let statement = format!(
                    "the end of the handle '{}' in {site}",
                    action.location.trim()
                );
                let reads = self.reads(&action.location, events);
                let leave = self.leave(statement.clone(), action.source_location.clone());
                self.write(leave, &reads, pc, &statement);
                Self::failing(&statement, reads)
            }
            "log" => {
                let statement = format!("the <log> in {site}");
                let reads = self.reads(&action.expr, events);
                Self::failing(&statement, reads)
            }
            "if" => self.branches(action, pc, ctx),
            "foreach" => {
                let statement = format!("the <foreach> over '{}' in {site}", action.array.trim());
                let array = self.reads(&action.array, events);
                for name in [&action.item, &action.index, &action.key] {
                    if let Some((to, _)) = self.place(name, events) {
                        self.write(to, &array, pc, &statement);
                    }
                }
                let mut body = pc.to_vec();
                body.extend(array.iter().map(|&point| Pc {
                    point,
                    why: format!("the array of {statement}"),
                }));
                let nested = self.block(&action.actions, &body, ctx);
                let mut failures = Self::failing(&statement, array);
                failures.extend(nested);
                failures
            }
            "sce_put" | "sce_remove" | "sce_clear" | "sce_append" => self.table(action, pc, ctx),
            "sce_call" => {
                let statement = format!("the <sce:call> of '{}' in {site}", action.expr.trim());
                let reads = self.reads(&action.expr, events);
                let written = std::iter::once(action.location.as_str())
                    .chain(action.in_place_arguments.iter().map(String::as_str));
                for location in written {
                    if let Some((to, mut indices)) = self.place(location, events) {
                        indices.extend(reads.iter().copied());
                        self.write(to, &indices, pc, &statement);
                    }
                }
                Self::failing(&statement, reads)
            }
            "sce_lift" | "sce_print" | "sce_render" => {
                let statement = format!(
                    "the <sce:{}> into '{}' in {site}",
                    action.action_type.trim_start_matches("sce_"),
                    action.location.trim()
                );
                let mut reads = self.reads(&action.lift_text, events);
                reads.extend(self.reads(&action.expr, events));
                for set in &action.render_sets {
                    reads.extend(self.reads(&set.expr, events));
                }
                for location in [
                    &action.location,
                    &action.lift_refusal,
                    &action.print_refusal,
                ] {
                    if let Some((to, mut indices)) = self.place(location, events) {
                        indices.extend(reads.iter().copied());
                        self.write(to, &indices, pc, &statement);
                    }
                }
                Self::failing(&statement, reads)
            }
            _ if crate::forge::graph::Search::of(action).is_some() => self.graph(action, pc, ctx),
            other => {
                self.refuse(
                    format!("the statement '{other}' in {site}"),
                    action.source_location.clone(),
                );
                Vec::new()
            }
        }
    }

    /// What a send reads: its event, target, type and delay, the request it
    /// answers, what it observes, each parameter, each name of its namelist and
    /// its content.
    fn send_reads(&mut self, action: &Action, events: &[String]) -> Vec<usize> {
        let mut reads = Vec::new();
        for text in [
            &action.eventexpr,
            &action.targetexpr,
            &action.typeexpr,
            &action.delayexpr,
            &action.contentexpr,
            &action.answers,
            &action.observed_origin,
            &action.observed_version,
        ] {
            reads.extend(self.reads(text, events));
        }
        for param in &action.params {
            reads.extend(self.reads(&param.expr, events));
            reads.extend(self.reads(&param.location, events));
        }
        for name in action.namelist.split_whitespace() {
            reads.extend(self.reads(name, events));
        }
        reads
    }

    fn send(&mut self, action: &Action, pc: &[Pc], ctx: &Ctx) -> Vec<Pc> {
        let site = ctx.site.as_str();
        let events = ctx.events.as_slice();
        let name = if action.eventexpr.trim().is_empty() {
            action.event.trim().to_string()
        } else {
            ANY.to_string()
        };
        let shown = if action.eventexpr.trim().is_empty() {
            name.clone()
        } else {
            action.eventexpr.trim().to_string()
        };
        let statement = format!("the <send> of '{shown}' in {site}");
        let reads = self.send_reads(action, events);
        let internal = action.target.trim() == "#_internal" && action.targetexpr.trim().is_empty();
        if internal {
            // A send to the session's own internal queue raises the event, as a
            // <raise> does, with its data.
            let event_reads = self.reads(&action.eventexpr, events);
            let to = self.point(Point::Event(name.clone()));
            self.write(to, &event_reads, pc, &statement);
            for param in &action.params {
                let mut value = self.reads(&param.expr, events);
                value.extend(self.reads(&param.location, events));
                let to = self.point(Point::Field {
                    event: name.clone(),
                    field: param.name.trim().to_string(),
                });
                self.write(to, &value, pc, &statement);
            }
            for field in action.namelist.split_whitespace() {
                let value = self.reads(field, events);
                let to = self.point(Point::Field {
                    event: name.clone(),
                    field: field.to_string(),
                });
                self.write(to, &value, pc, &statement);
            }
            let content = self.reads(&action.contentexpr, events);
            if !content.is_empty() {
                let to = self.point(Point::Field {
                    event: name.clone(),
                    field: String::new(),
                });
                self.write(to, &content, pc, &statement);
            }
        } else {
            let leave = self.leave(statement.clone(), action.source_location.clone());
            self.write(leave, &reads, pc, &statement);
        }
        if let Some((to, indices)) = self.place(&action.idlocation, events) {
            self.write(to, &indices, pc, &statement);
        }
        Self::failing(&statement, reads)
    }

    /// An `<if>`: each branch runs under its own condition and every one
    /// before it.
    fn branches(&mut self, action: &Action, pc: &[Pc], ctx: &Ctx) -> Vec<Pc> {
        let site = ctx.site.as_str();
        let events = ctx.events.as_slice();
        let statement = format!("the <if> in {site}");
        let mut under = pc.to_vec();
        let mut read_all = Vec::new();
        let mut failures = Vec::new();
        for block in action.nested_blocks() {
            let cond = match block.role {
                BlockRole::Body => continue,
                BlockRole::Then => Some(action.cond.as_str()),
                BlockRole::ElseIf => block.cond,
                BlockRole::Else => None,
            };
            if let Some(cond) = cond {
                let reads = self.reads(cond, events);
                under.extend(reads.iter().map(|&point| Pc {
                    point,
                    why: format!("a condition of {statement}"),
                }));
                read_all.extend(reads);
            }
            failures.extend(self.block(block.actions, &under, ctx));
        }
        let mut failed = Self::failing(&statement, read_all);
        failed.extend(failures);
        failed
    }

    /// A put, a remove, a clear or an append: the table it writes takes the
    /// key and the value, and its outcome, where it names one, the table and
    /// the key, since whether the table was full or held the key is what it
    /// says (ADR 0108 D4). One that names no outcome raises its failure, which
    /// depends on the table.
    fn table(&mut self, action: &Action, pc: &[Pc], ctx: &Ctx) -> Vec<Pc> {
        let site = ctx.site.as_str();
        let events = ctx.events.as_slice();
        let element = action.action_type.trim_start_matches("sce_");
        let statement = format!(
            "the <sce:{element}> of '{}' in {site}",
            action.location.trim()
        );
        let Some((table, mut reads)) = self.place(&action.location, events) else {
            return Vec::new();
        };
        reads.extend(self.reads(&action.key, events));
        reads.extend(self.reads(&action.expr, events));
        self.write(table, &reads, pc, &statement);
        if let Some((outcome, mut indices)) = self.place(&action.outcome, events) {
            indices.push(table);
            indices.extend(reads.iter().copied());
            self.write(outcome, &indices, pc, &statement);
        }
        let fills = matches!(action.action_type.as_str(), "sce_put" | "sce_append");
        if fills && action.outcome.trim().is_empty() {
            reads.push(table);
        }
        Self::failing(&statement, reads)
    }

    /// A statement over a graph reads the tables and the expressions of its
    /// graph and its roots, and writes each result it names.
    fn graph(&mut self, action: &Action, pc: &[Pc], ctx: &Ctx) -> Vec<Pc> {
        let site = ctx.site.as_str();
        let events = ctx.events.as_slice();
        let statement = format!(
            "the <sce:{}> in {site}",
            action
                .action_type
                .trim_start_matches("sce_")
                .replace('_', "-")
        );
        let mut reads = Vec::new();
        if let Some(over) = action.graph_statement.as_ref() {
            reads.extend(self.reads(&over.roots, events));
            let model = self.model;
            if let Some(graph) = model.graphs.iter().find(|graph| graph.id == over.graph) {
                for text in [
                    &graph.nodes,
                    &graph.edges,
                    &graph.tail,
                    &graph.head,
                    &graph.weight,
                ] {
                    reads.extend(self.reads(text, events));
                }
            }
        }
        for (_, _, location) in crate::forge::graph::written_places(action) {
            if let Some((to, mut indices)) = self.place(location, events) {
                indices.extend(reads.iter().copied());
                self.write(to, &indices, pc, &statement);
            }
        }
        Self::failing(&statement, reads)
    }

    // ── The control ────────────────────────────────────────────────────

    fn control(&mut self) {
        let model = self.model;
        let any = [ANY.to_string()];
        // The done event of each state that holds others, raised where a
        // state below it reaches a final state.
        for (id, state) in &model.states {
            if state.children.is_empty() {
                continue;
            }
            let done = self.point(Point::Event(format!("done.state.{id}")));
            for below in self.below(Some(id.as_str())) {
                let from = self.point(Point::Active(below));
                self.flow(
                    from,
                    done,
                    format!("implicit: a state below '{id}' that reaches a final state raises it"),
                );
            }
        }
        // What a history records, when its parent is exited.
        for (id, history) in &model.history_states {
            let recorded = self.point(Point::Recorded(id.clone()));
            for below in self.below(Some(history.parent.as_str())) {
                let from = self.point(Point::Active(below));
                self.flow(
                    from,
                    recorded,
                    format!("implicit: <history> '{id}' records it when its parent is exited"),
                );
            }
        }
        // The done data of each final state, and the end of the machine.
        for (id, state) in &model.states {
            if !state.is_final {
                continue;
            }
            let pc = self.pc(Point::Active(id.clone()));
            let mut pairs: Vec<(String, Vec<usize>)> = Vec::new();
            if let Some(donedata) = &state.donedata {
                for param in &donedata.params {
                    let mut value = self.reads(param.expr.as_deref().unwrap_or(""), &any);
                    value.extend(self.reads(param.location.as_deref().unwrap_or(""), &any));
                    pairs.push((param.name.trim().to_string(), value));
                }
                if let DoneDataContent::Expression(expr) = &donedata.content {
                    let value = self.reads(expr, &any);
                    pairs.push((String::new(), value));
                }
            }
            match &state.parent {
                Some(parent) => {
                    let statement = format!("the <donedata> of the final state '{id}'");
                    for (field, value) in pairs {
                        let to = self.point(Point::Field {
                            event: format!("done.state.{parent}"),
                            field,
                        });
                        self.write(to, &value, std::slice::from_ref(&pc), &statement);
                    }
                }
                None => {
                    let statement = format!(
                        "the end of the machine at its final state '{id}', with its done data"
                    );
                    let leave = self.leave(statement.clone(), state.source_location.clone());
                    let value: Vec<usize> =
                        pairs.into_iter().flat_map(|(_, value)| value).collect();
                    self.write(leave, &value, std::slice::from_ref(&pc), &statement);
                }
            }
        }
        // Each invocation's start and what it hands the session it starts.
        for (id, state) in &model.states {
            for invoke in &state.invokes {
                self.invoke(id, invoke);
            }
        }
        self.transitions();
    }

    fn invoke(&mut self, state: &str, invoke: &Invoke) {
        let any = [ANY.to_string()];
        let base = invoke.base();
        let statement = format!(
            "the <invoke> '{}' of state '{state}', which starts a session",
            base.invoke_id
        );
        let pc = self.pc(Point::Active(state.to_string()));
        let mut reads = Vec::new();
        for param in &base.params {
            reads.extend(self.reads(&param.expr, &any));
            reads.extend(self.reads(&param.location, &any));
        }
        let (texts, namelist, autoforward): (Vec<&str>, &str, bool) = match invoke {
            Invoke::Scxml(info) => {
                if info.finalizes() {
                    self.refuse(
                        format!("the <finalize> of {statement}"),
                        base.source_location.clone(),
                    );
                }
                (Vec::new(), info.namelist.as_str(), info.common.autoforward)
            }
            Invoke::Hybrid(info) => (
                vec![info.srcexpr.as_str(), info.contentexpr.as_str()],
                info.namelist.as_str(),
                info.common.autoforward,
            ),
            Invoke::MeshRpc(info) => match &info.target {
                MeshRpcTarget::SrcExpr { srcexpr } => (vec![srcexpr.as_str()], "", false),
                MeshRpcTarget::Src { .. } => (Vec::new(), "", false),
            },
            Invoke::Unsupported(info) => (
                vec![info.srcexpr.as_str(), info.contentexpr.as_str()],
                info.namelist.as_str(),
                false,
            ),
        };
        for text in texts {
            reads.extend(self.reads(text, &any));
        }
        for name in namelist.split_whitespace() {
            reads.extend(self.reads(name, &any));
        }
        if autoforward {
            // Every external event, and its data, is handed on.
            reads.push(self.point(Point::Field {
                event: ANY.to_string(),
                field: String::new(),
            }));
        }
        let leave = self.leave(statement.clone(), base.source_location.clone());
        self.write(leave, &reads, std::slice::from_ref(&pc), &statement);
        if let Some((to, indices)) = self.place(&base.idlocation, &any) {
            self.write(to, &indices, std::slice::from_ref(&pc), &statement);
        }
    }

    /// Whether each transition is enabled and taken, and what it moves.
    fn transitions(&mut self) {
        let model = self.model;
        let internal_events: Vec<(usize, String)> = self
            .points
            .iter()
            .enumerate()
            .filter_map(|(at, point)| match point {
                Point::Event(name) => Some((at, name.clone())),
                _ => None,
            })
            .collect();
        let error = self.point(Point::Event(ERROR_EXECUTION.to_string()));
        let mut all: Vec<(String, usize, &'m str)> = Vec::new();
        for (id, state) in &model.states {
            for (index, transition) in state.transitions.iter().enumerate() {
                all.push((id.clone(), index, transition.event.as_str()));
                let name = self.named(id, index);
                let enabled = self.point(Point::Enabled(id.clone(), index));
                let taken = self.point(Point::Taken(id.clone(), index));
                let active = self.point(Point::Active(id.clone()));
                self.flow(
                    active,
                    enabled,
                    "implicit: a transition is enabled only while its source state is active"
                        .to_string(),
                );
                let events: Vec<String> = if transition.event.trim().is_empty() {
                    vec![ANY.to_string()]
                } else {
                    transition
                        .event
                        .split_whitespace()
                        .map(str::to_string)
                        .collect()
                };
                let guard = self.reads(&transition.cond, &events);
                for &read in &guard {
                    self.flow(
                        read,
                        enabled,
                        format!("explicit: the guard of {name} reads it"),
                    );
                    self.flow(
                        read,
                        error,
                        format!("implicit: a failure of the guard of {name} raises it"),
                    );
                }
                if !transition.event.trim().is_empty() {
                    for (at, event) in &internal_events {
                        if event == ANY || attribute_matches(&transition.event, event) {
                            self.flow(*at, enabled, format!("implicit: {name} is taken on it"));
                        }
                    }
                }
                self.flow(
                    enabled,
                    taken,
                    format!("implicit: {name} is taken where it is enabled"),
                );
                let internal = transition.transition_type.trim() == "internal";
                if let Some(moved) = self.moved(id, &transition.targets, internal) {
                    for state in moved {
                        let to = self.point(Point::Active(state));
                        self.flow(taken, to, format!("implicit: {name} enters or exits it"));
                    }
                }
                for target in &transition.targets {
                    let Some(history) = model.history_states.get(target) else {
                        continue;
                    };
                    let recorded = self.point(Point::Recorded(target.clone()));
                    for state in self.below(Some(history.parent.as_str())) {
                        let to = self.point(Point::Active(state));
                        self.flow(
                            recorded,
                            to,
                            format!(
                                "implicit: {name} enters the states <history> '{target}' records"
                            ),
                        );
                    }
                }
            }
        }
        // A transition is taken only where none that may be chosen in its
        // place, on an event both may take, is enabled and chosen first.
        for (state, index, event) in &all {
            let taken = self.point(Point::Taken(state.clone(), *index));
            let name = self.named(state, *index);
            for (other_state, other_index, other_event) in &all {
                if (other_state, other_index) == (state, index)
                    || !share_an_event(event, other_event)
                {
                    continue;
                }
                let enabled = self.point(Point::Enabled(other_state.clone(), *other_index));
                self.flow(
                    enabled,
                    taken,
                    format!(
                        "implicit: {name} is taken only where {}, which may be chosen in its \
                         place, is not",
                        self.named(other_state, *other_index)
                    ),
                );
            }
        }
    }

    // ── The labels ─────────────────────────────────────────────────────

    /// Join each field to every field of the same name, and to the whole
    /// data, under a descriptor some event name matches with its own.
    fn join_fields(&mut self) {
        let fields: Vec<(usize, String, String)> = self
            .points
            .iter()
            .enumerate()
            .filter_map(|(at, point)| match point {
                Point::Field { event, field } => Some((at, event.clone(), field.clone())),
                _ => None,
            })
            .collect();
        for (at, event, field) in &fields {
            for (other, other_event, other_field) in &fields {
                let same = field == other_field || field.is_empty() || other_field.is_empty();
                if at != other
                    && same
                    && EventDescriptor::parse(event).overlaps(&EventDescriptor::parse(other_event))
                {
                    self.flow(
                        *at,
                        *other,
                        format!("explicit: an event '{event}' and '{other_event}' both match carries it"),
                    );
                }
            }
        }
    }

    /// Every point `from` reaches.
    fn reach(&self, from: usize) -> Vec<bool> {
        let mut seen = vec![false; self.points.len()];
        let mut queue = VecDeque::from([from]);
        seen[from] = true;
        while let Some(at) = queue.pop_front() {
            for edge in &self.out[at] {
                if !seen[edge.to] {
                    seen[edge.to] = true;
                    queue.push_back(edge.to);
                }
            }
        }
        seen
    }

    /// Label each field of an event's data whose value flows into a filtered
    /// table with that table, until no label grows.
    fn label_fields(&mut self, tables: &[usize]) {
        loop {
            let fields: Vec<usize> = self
                .points
                .iter()
                .enumerate()
                .filter(|(_, point)| matches!(point, Point::Field { .. }))
                .map(|(at, _)| at)
                .collect();
            let mut grew = false;
            for field in fields {
                let reached = self.reach(field);
                for &table in tables {
                    let labelled = self.out[table].iter().any(|edge| edge.to == field);
                    if reached[table] && !labelled {
                        let how = format!(
                            "explicit: its content is kept in the filtered table {}, and is as \
                             secret where it arrives as where it is kept",
                            self.describe(table)
                        );
                        self.flow(table, field, how);
                        grew = true;
                    }
                }
            }
            if !grew {
                return;
            }
        }
    }

    /// The first point where a value leaves, in the order they were met, that
    /// a filtered table reaches, with the shortest chain from one. A point where
    /// a value leaves is no table, so the chain holds at least one flow: a table
    /// bound as a public one reaches its binding by the flow that shows every
    /// viewer its rows.
    fn first_leak(&self, tables: &[usize]) -> Option<Leak> {
        let mut came: Vec<Option<(usize, usize)>> = vec![None; self.points.len()];
        let mut seen = vec![false; self.points.len()];
        let mut queue = VecDeque::new();
        for &table in tables {
            if !seen[table] {
                seen[table] = true;
                queue.push_back(table);
            }
        }
        while let Some(at) = queue.pop_front() {
            for (edge_at, edge) in self.out[at].iter().enumerate() {
                if !seen[edge.to] {
                    seen[edge.to] = true;
                    came[edge.to] = Some((at, edge_at));
                    queue.push_back(edge.to);
                }
            }
        }
        let leave = (0..self.leaves.len()).find(|&place| {
            self.index
                .get(&Point::Leaves(place))
                .is_some_and(|&at| seen[at])
        })?;
        let mut steps: Vec<(usize, usize)> = Vec::new();
        let mut at = self.index[&Point::Leaves(leave)];
        while let Some((from, edge_at)) = came[at] {
            steps.push((from, edge_at));
            at = from;
        }
        steps.reverse();
        let table = match &self.points[at] {
            Point::Var(name) => name.clone(),
            _ => self.describe(at),
        };
        let mut chain = self.describe(at);
        for (from, edge_at) in steps {
            let edge = &self.out[from][edge_at];
            chain.push_str(&format!(" -> {} ({})", self.describe(edge.to), edge.how));
        }
        Some(Leak {
            leave,
            table,
            chain,
        })
    }
}

/// Whether two transitions' `event` attributes may take one event: both take
/// none, or a descriptor of one overlaps a descriptor of the other.
fn share_an_event(one: &str, other: &str) -> bool {
    match (one.trim().is_empty(), other.trim().is_empty()) {
        (true, true) => true,
        (false, false) => crate::event_descriptor::descriptors(one)
            .any(|a| crate::event_descriptor::descriptors(other).any(|b| a.overlaps(&b))),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        Ctx {
            site: "the <onentry> of state 's'".to_string(),
            events: vec!["desk.project".to_string()],
        }
    }

    /// A statement the certification reads no meaning of is refused by name,
    /// where it stands. Red if the last arm of `Flows::action` reads it as
    /// moving nothing.
    #[test]
    fn a_statement_it_reads_no_meaning_of_is_refused_by_name() {
        let model = SCXMLModel::default();
        let mut flows = Flows::new(&model);
        let script = Action {
            action_type: "script".to_string(),
            ..Action::default()
        };
        flows.block(std::slice::from_ref(&script), &[], &ctx());
        let (what, _) = flows.refused.expect("a script is refused");
        assert_eq!(what, "the statement 'script' in the <onentry> of state 's'");
    }

    /// An `<invoke>` whose `<finalize>` does anything is refused by name, a
    /// body whose script is empty included: one that raises has no script,
    /// and is a body all the same. Red if the invoke is read by the script text
    /// of its `<finalize>` alone.
    #[test]
    fn an_invoke_whose_finalize_raises_is_refused_by_name() {
        let model = SCXMLModel::default();
        let mut flows = Flows::new(&model);
        let mut info = crate::model::ScxmlInvokeInfo {
            finalize_actions: vec![Action {
                action_type: "raise".to_string(),
                event: "back".to_string(),
                ..Action::default()
            }],
            ..crate::model::ScxmlInvokeInfo::default()
        };
        info.common.base.invoke_id = "kid".to_string();
        flows.invoke("s", &Invoke::Scxml(info));
        let (what, _) = flows.refused.expect("the finalize is refused");
        assert_eq!(
            what,
            "the <finalize> of the <invoke> 'kid' of state 's', which starts a session"
        );
    }

    /// A read of the event's data is a read of the field under each
    /// descriptor the transition takes, the whole data where it names none,
    /// and nothing for what else `_event` holds. Red if a field is read as
    /// the variable `_event`.
    #[test]
    fn a_read_of_the_event_is_a_read_of_its_fields() {
        let model = SCXMLModel::default();
        let mut flows = Flows::new(&model);
        let events = ctx().events;
        let title = flows.reads("_event.data.title", &events);
        let whole = flows.reads("_event.data", &events);
        let name = flows.reads("_event.name", &events);
        assert_eq!(
            title
                .iter()
                .map(|&at| flows.describe(at))
                .collect::<Vec<_>>(),
            ["_event.data.title of the event 'desk.project'"]
        );
        assert_eq!(
            whole
                .iter()
                .map(|&at| flows.describe(at))
                .collect::<Vec<_>>(),
            ["the data of the event 'desk.project'"]
        );
        assert!(name.is_empty(), "the event's name is public: {name:?}");
    }

    /// A statement that fails ends its block, so what the ones after it write
    /// depends on what it read. Red if `Flows::block` runs each statement
    /// under the block's own label alone.
    #[test]
    fn a_failure_ends_its_block() {
        let model = SCXMLModel::default();
        let mut flows = Flows::new(&model);
        let put = Action {
            action_type: "sce_put".to_string(),
            location: "projects".to_string(),
            key: "1".to_string(),
            expr: "project".to_string(),
            ..Action::default()
        };
        let assign = Action {
            action_type: "assign".to_string(),
            location: "seen".to_string(),
            expr: "1".to_string(),
            ..Action::default()
        };
        flows.block(&[put, assign], &[], &ctx());
        let projects = flows.var("projects");
        let seen = flows.var("seen");
        assert!(
            flows.reach(projects)[seen],
            "a full put of 'projects' ends the block before 'seen' is written"
        );
    }

    /// Two transitions may take one event where both take none, or a
    /// descriptor of one overlaps one of the other's.
    #[test]
    fn transitions_share_an_event_by_their_descriptors() {
        assert!(share_an_event("", ""));
        assert!(share_an_event("desk", "desk.project"));
        assert!(share_an_event("*", "count"));
        assert!(!share_an_event("desk.project", "desk.task"));
        assert!(!share_an_event("", "count"));
    }
}
