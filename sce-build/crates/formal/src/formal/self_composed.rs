// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The self-composition of a machine's model (docs/adr/0151, D7 and D10, and
//! step 4 of its order of work): two copies of the machine that take the same
//! events from outside, whose data differ by what a viewer may not read, so a
//! statement of two runs is an invariant of one model (Barthe, D'Argenio and
//! Rezk, "Secure information flow by self-composition", 2004).
//!
//! `<Module>SelfComposed` extends the machine's module, the first copy, and
//! [`super::view_model::MODULE`], declares a second copy of each variable of
//! the flat module, and instantiates the module over them (`Two`). A step is
//! one copy's `Step`, the other's variables as they are; an event from
//! outside comes to both copies at once when both are settled; and, when both
//! are settled, one copy's data alone changes by a removal that leaves what a
//! statement holds fixed as it is. `viewer` is chosen from `Viewers` at the
//! start, and `sent1` and `sent2` gather the sends out of the session each
//! copy told since the last arrival.
//!
//! Each view with a viewer the machine holds has its plan's operators here
//! ([`super::view_model`]), the specification `ViewSpec_<id>` whose change
//! is `View_<id>_Hidden`, and the invariant `ViewNoninterference_<id>`; the
//! machine has `MachineSpec`, whose change is the removal of any row of a
//! filtered table, and `MachineNoninterference`. A machine with a delayed send,
//! a call of a seam, or a value the environment chooses is refused: each copy
//! would choose its own.

use super::document_model::DocumentModel;
use super::FormalError;

/// What the name of a document's self-composed module adds to its module's
/// name.
pub const SUFFIX: &str = "SelfComposed";

/// The invariant of a statement of the machine (`<sce:noninterference/>`).
pub const MACHINE_INVARIANT: &str = "MachineNoninterference";

/// The specification a statement of the machine is checked under.
pub const MACHINE_SPEC: &str = "MachineSpec";

/// The invariant that neither copy passes a queue's capacity.
pub const NO_OVERFLOW: &str = "SelfComposedNoOverflow";

/// The variables of the flat module, in the order its `vars` holds them.
const FLAT_VARIABLES: [&str; 14] = [
    "active",
    "recorded",
    "datamodel",
    "internalQueue",
    "externalQueue",
    "delayed",
    "currentEvent",
    "phase",
    "told",
    "arrived",
    "outcome",
    "invoking",
    "services",
    "awaited",
];

/// What the invariant of a statement of a view begins with, before the id of
/// the variable that holds the view.
const VIEW_INVARIANT: &str = "ViewNoninterference_";

/// The invariant of a statement of the view the variable `id` holds
/// (`<sce:noninterference view>`).
pub fn view_invariant(id: &str) -> String {
    format!("{VIEW_INVARIANT}{id}")
}

/// The specification the statement whose invariant is `invariant` is checked
/// under: a view's own, or the machine's.
pub fn spec_of(invariant: &str) -> String {
    match invariant.strip_prefix(VIEW_INVARIANT) {
        Some(id) => view_spec(id),
        None => MACHINE_SPEC.to_string(),
    }
}

/// The specification a statement of the view the variable `id` holds is
/// checked under.
pub fn view_spec(id: &str) -> String {
    format!("ViewSpec_{id}")
}

/// A self-composed module: its name and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfComposed {
    pub module: String,
    pub text: String,
}

/// The self-composed module of `model`, the model of `document`, or every
/// reason it has none.
pub fn write(model: &DocumentModel, document: &str) -> Result<SelfComposed, FormalError> {
    let tables = &model.tables;
    let mut refusals = Vec::new();
    if tables.views.is_empty() {
        refusals.push(
            "the machine holds no view with a viewer, so no table is read through a filter of \
             relations and a statement of two runs says nothing (docs/adr/0151, D10)"
                .to_string(),
        );
    }
    if tables.delays {
        refusals.push(
            "a send with a delay, which each copy would see come due at a moment of its own \
             (docs/adr/0151, step 4 of its order)"
                .to_string(),
        );
    }
    if !tables.invokers.is_empty() {
        refusals.push(format!(
            "a call of a seam in {}, whose answer each copy would choose for itself \
             (docs/adr/0151, step 4 of its order)",
            tables.invokers.join(", ")
        ));
    }
    for (id, _) in &tables.chosen {
        refusals.push(format!(
            "the value of `{id}`, which the environment chooses for each copy apart \
             (docs/adr/0151, step 4 of its order)"
        ));
    }
    if !refusals.is_empty() {
        return Err(FormalError::NoTranslation {
            document: document.to_string(),
            refusals,
        });
    }
    let module = format!("{}{SUFFIX}", model.module);
    Ok(SelfComposed {
        text: text(model, &module, document),
        module,
    })
}

/// The text of the self-composed module `module` of `model`.
fn text(model: &DocumentModel, module: &str, document: &str) -> String {
    let machine = &model.module;
    let tables = &model.tables;
    let second: Vec<String> = FLAT_VARIABLES.iter().map(|v| format!("{v}2")).collect();
    let mut text = format!("---- MODULE {module} ----\n");
    for comment in [
        format!("\\* The self-composition of the document {document} (docs/adr/0151, D7"),
        "\\* and D10), written by `sce-codegen model --self-composed`: regenerate it,".to_string(),
        "\\* never edit it. Two copies of the machine take the same events from".to_string(),
        "\\* outside, and when both are settled one copy's data alone changes by a".to_string(),
        "\\* removal that leaves what a statement holds fixed as it is; a statement".to_string(),
        "\\* holds where both are quiet (settled, or ended).".to_string(),
        super::semantics_mark(),
    ] {
        text.push_str(&comment);
        text.push('\n');
    }
    text.push_str(&format!(
        "EXTENDS {machine}, {}\n\nVARIABLES\n    \\* the second copy of each variable of the machine\n    {},\n    \
         \\* the viewer a statement of a view is of, chosen once\n    viewer,\n    \
         \\* the sends out of the session each copy told since the last arrival\n    sent1,\n    sent2\n\n",
        super::view_model::MODULE.0,
        second.join(", ")
    ));
    if tables.views.iter().any(|(_, view)| view.names_texts()) {
        text.push_str(&format!(
            "CONSTANT\n    \\* the texts a viewer may be named by, each by its place\n    {}\n\n",
            super::view_model::VIEWER_TEXTS
        ));
    }
    let substitutions: Vec<String> = FLAT_VARIABLES
        .iter()
        .zip(&second)
        .map(|(first, second)| format!("{first} <- {second}"))
        .collect();
    text.push_str(&format!(
        "\\* The second copy of the machine.\nTwo == INSTANCE {machine} WITH\n    {}\n\n",
        substitutions.join(",\n    ")
    ));
    let first_rest: Vec<&str> = FLAT_VARIABLES
        .iter()
        .copied()
        .filter(|v| *v != "datamodel")
        .collect();
    let second_rest: Vec<&str> = second
        .iter()
        .map(String::as_str)
        .filter(|v| *v != "datamodel2")
        .collect();
    text.push_str(&format!(
        "vars2 == <<{}>>\n\
         scvars == <<vars, vars2, viewer, sent1, sent2>>\n\n",
        second.join(", ")
    ));
    for (id, translated) in &tables.views {
        text.push_str(&format!(
            "\\* The plan of the view the variable {id} holds (docs/adr/0151, D7).\n"
        ));
        text.push_str(&translated.text);
        text.push('\n');
    }
    let mut filtered: Vec<String> = Vec::new();
    let mut published: Vec<String> = tables.published.clone();
    for (_, translated) in &tables.views {
        for variable in &translated.filtered {
            if !filtered.contains(variable) {
                filtered.push(variable.clone());
            }
        }
        for variable in &translated.public {
            if !published.contains(variable) {
                published.push(variable.clone());
            }
        }
    }
    text.push_str(&super::view_model::machine_text(&filtered, &published));
    let send = super::document_model::tla_string(super::document_model::SEND_TAG);
    text.push_str(&format!(
        "\\* The sends out of the session the step that left t told (docs/adr/0214, D4).\n\
         SentBy(t) ==\n    {{VariantGetUnsafe({send}, t.called[i]) :\n        \
         i \\in {{j \\in DOMAIN t.called : VariantTag(t.called[j]) = {send}}}}}\n\n\
         \\* Each copy is quiet: settled, or its session ended.\n\
         Quiet == (Settled \\/ phase = \"end\") /\\ (Two!Settled \\/ phase2 = \"end\")\n\n\
         SCInit == Init /\\ Two!Init /\\ viewer \\in {viewers} /\\ sent1 = {{}} /\\ sent2 = {{}}\n\n\
         \\* A step of the first copy, the second as it is.\n\
         FirstStep ==\n    \
         /\\ Step\n    \
         /\\ sent1' = sent1 \\cup SentBy(told')\n    \
         /\\ UNCHANGED <<vars2, viewer, sent2>>\n\n\
         \\* A step of the second copy, the first as it is.\n\
         SecondStep ==\n    \
         /\\ Two!Step\n    \
         /\\ sent2' = sent2 \\cup SentBy(told2')\n    \
         /\\ UNCHANGED <<vars, viewer, sent1>>\n\n\
         \\* One event from outside comes to both copies at once.\n\
         BothArrive ==\n    \
         /\\ Quiet\n    \
         /\\ \\E e \\in Outside : Arrive(e) /\\ Two!Arrive(e)\n    \
         /\\ sent1' = {{}}\n    \
         /\\ sent2' = {{}}\n    \
         /\\ UNCHANGED viewer\n\n\
         \\* The first copy's data alone becomes one of changed.\n\
         FirstChanged(changed) ==\n    \
         /\\ Quiet\n    \
         /\\ datamodel' \\in changed\n    \
         /\\ UNCHANGED <<{first}, vars2, viewer, sent1, sent2>>\n\n\
         \\* The second copy's data alone becomes one of changed.\n\
         SecondChanged(changed) ==\n    \
         /\\ Quiet\n    \
         /\\ datamodel2' \\in changed\n    \
         /\\ UNCHANGED <<vars, {second}, viewer, sent1, sent2>>\n\n\
         SCNext == FirstStep \\/ SecondStep \\/ BothArrive\n\n\
         \\* Neither copy passes a queue's capacity.\n\
         {NO_OVERFLOW} == NoOverflow /\\ Two!NoOverflow\n\n",
        viewers = super::view_model::VIEWERS,
        first = first_rest.join(", "),
        second = second_rest.join(", "),
    ));
    for (id, translated) in &tables.views {
        let view = format!("View_{id}");
        text.push_str(&format!(
            "\\* docs/adr/0151, D7: the viewer's {read} the same in\n\
             \\* both copies where what it may read of the tables is.\n\
             {spec} ==\n    \
             SCInit /\\ [][SCNext \\/ FirstChanged({view}_Hidden(datamodel, viewer))\n        \
             \\/ SecondChanged({view}_Hidden(datamodel2, viewer))]_scvars\n\n\
             {invariant} ==\n    \
             Quiet /\\ {view}_Vis(datamodel, viewer) = {view}_Vis(datamodel2, viewer)\n        \
             => {same}\n\n",
            same = translated.same(&view, "datamodel", "datamodel2", "viewer"),
            read = if translated.paged {
                format!("pages of the view {id} are")
            } else {
                format!("value of the view {id} is")
            },
            spec = view_spec(id),
            invariant = view_invariant(id),
        ));
    }
    text.push_str(&format!(
        "\\* docs/adr/0151, D10: what the machine publishes, the sends it told since\n\
         \\* the last arrival, and whether it ended are the same in both copies.\n\
         {MACHINE_SPEC} ==\n    \
         SCInit /\\ [][SCNext \\/ FirstChanged(ViewFilteredRemoved(datamodel))\n        \
         \\/ SecondChanged(ViewFilteredRemoved(datamodel2))]_scvars\n\n\
         {MACHINE_INVARIANT} ==\n    \
         Quiet => /\\ ViewPublished(datamodel) = ViewPublished(datamodel2)\n             \
         /\\ sent1 = sent2\n             \
         /\\ (phase = \"end\") = (phase2 = \"end\")\n\n\
         ====\n"
    ));
    text
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::formal::document_model::{self, ModelTables, Options, Reading};

    /// The model of the fixture `name` of `tests/fixtures/formal_properties`,
    /// read with its imports, its events from outside `events`.
    fn modelled(name: &str, events: &[&str]) -> Result<DocumentModel, FormalError> {
        let path = Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/formal_properties")
            .join(name);
        let shown = path.to_string_lossy().into_owned();
        let model = document_model::read_document(&shown, Reading::default())
            .expect("the document is read with its imports");
        let events: Vec<String> = events.iter().map(|event| event.to_string()).collect();
        document_model::write(
            &model,
            &shown,
            Options {
                events: &events,
                ..Options::default()
            },
        )
    }

    /// docs/adr/0151, D7 and D9: the desk holds a view with a viewer, which
    /// the model holds as the operators of its plan rather than refusing,
    /// with the projects read through a filter of relations and the tasks
    /// public. Its self-composition extends the module and View.tla, takes a
    /// second copy of every variable of the flat module, and states the
    /// view's specification and invariant and the machine's. Turns red if
    /// the view is refused, its tables are read as the other kind, a part of
    /// the plan's rule is not written as the constant that takes it out, or
    /// the self-composition loses its second copy, a statement, or what the
    /// machine publishes.
    #[test]
    fn the_desk_is_composed_with_itself_over_its_view() {
        let model = modelled("view_desk.scxml", &["setup"]).expect("the desk's model");
        let views: Vec<&str> = model
            .tables
            .views
            .iter()
            .map(|(id, _)| id.as_str())
            .collect();
        assert_eq!(views, ["desk"]);
        let (_, desk) = &model.tables.views[0];
        assert_eq!(desk.filtered, ["projects"]);
        assert_eq!(desk.public, ["tasks"]);
        for written in [
            "View_desk(d, v) ==",
            "View_desk_Vis(d, v) ==",
            "View_desk_Hidden(d, v) ==",
            "IF FilterFirst\n    THEN ",
            " /\\ JoinOnViewers THEN ",
        ] {
            assert!(
                desk.text.contains(written),
                "missing {written:?} in\n{}",
                desk.text
            );
        }
        assert!(model.tables.published.is_empty());

        let composed = write(&model, "view_desk.scxml").expect("a self-composition");
        assert_eq!(composed.module, format!("{}{SUFFIX}", model.module));
        for written in [
            format!("EXTENDS {}, View\n", model.module),
            format!(
                "Two == INSTANCE {} WITH\n    active <- active2,\n",
                model.module
            ),
            "    services <- services2,\n    awaited <- awaited2\n".to_string(),
            "SCInit == Init /\\ Two!Init /\\ viewer \\in Viewers".to_string(),
            "ViewSpec_desk ==\n".to_string(),
            "ViewNoninterference_desk ==\n".to_string(),
            "MachineSpec ==\n".to_string(),
            "MachineNoninterference ==\n".to_string(),
            "ViewPublished(d) == << d.tasks >>\n".to_string(),
            format!("{NO_OVERFLOW} == NoOverflow /\\ Two!NoOverflow\n"),
        ] {
            assert!(
                composed.text.contains(&written),
                "missing {written:?} in\n{}",
                composed.text
            );
        }
        assert_eq!(spec_of(&view_invariant("desk")), "ViewSpec_desk");
        assert_eq!(spec_of(MACHINE_INVARIANT), MACHINE_SPEC);
    }

    /// docs/adr/0194, D9: a view read by pages is its query with the values of its
    /// parameters in place, and what its statement compares is every page a read
    /// can ask, the values drawn from the rows of both copies. A value the viewer
    /// may not name gives it no row, and which it may name is of what it may read.
    /// Turns red if the selection is written over another operator's rows, if the
    /// seek key holds the viewer or the lookup's column, if a page asks no
    /// relation, or if the statement compares one value.
    #[test]
    fn a_view_read_by_pages_is_compared_page_by_page() {
        let model = modelled("view_pages.scxml", &["setup"]).expect("the desk's model");
        let (id, pages) = &model.tables.views[0];
        assert_eq!(id, "pages");
        assert!(pages.paged);
        assert_eq!(pages.filtered, ["tasks"]);
        let column = "VwName(row, << \"t\", \"row\", \"project\" >>)";
        let access = "View_pages_Access_Derived";
        let project = text_of("project");
        let (person, seat) = (text_of("person"), text_of("seat"));
        for written in [
            format!("Asked(row) == VwHolds(VwEq({column}, a[1]))"),
            "IN IF a = <<>> THEN given ELSE VwWhere(given, Asked)".to_string(),
            "View_pages_SeekKey(row) == << VwName(row, << \"task\" >>) >>\n".to_string(),
            "View_pages_After(row) == VwRecord(<< <<\"task\", VwAt(row, \"task\")>> >>)\n"
                .to_string(),
            format!(
                "View_pages_Named(d, v, a) == VwStands({access}(d), {person}, v, {project}, \
                 a[1], {seat})\n"
            ),
            format!("VwStoodIn({access}(d), {person}, v, {project}, {seat})"),
            format!("IN VwAsked({{{column} : row \\in rows}}, VwInt(0))\n"),
            "View_pages_Bindings(d, e) == {<<a1>> : a1 \\in View_pages_Values1(d, e)}\n"
                .to_string(),
            "\\A limit \\in {0, 1, 1, 2} :".to_string(),
        ] {
            assert!(
                pages.text.contains(&written),
                "missing {written:?} in\n{}",
                pages.text
            );
        }
        assert!(
            !pages.text.contains("View_pages(d, v)"),
            "a view read by pages has no one value:\n{}",
            pages.text
        );
        let composed = write(&model, "view_pages.scxml").expect("a self-composition");
        assert!(
            composed
                .text
                .contains("=> View_pages_Same(datamodel, datamodel2, viewer)\n"),
            "{}",
            composed.text
        );
    }

    /// The model of the fixture `kind_desk.scxml` with each text of `changes` in
    /// it, and in the documents it reads, replaced by what stands beside it.
    fn kinds_with(changes: &[(&str, &str)]) -> Result<DocumentModel, FormalError> {
        let from = Path::new(crate::PACKAGE_DIR).join("tests/fixtures/formal_properties");
        let dir = tempfile::tempdir().expect("a temp dir");
        for name in [
            "kind_desk",
            "kind_desk_access",
            "kind_desk_task",
            "kind_desk_tasks",
            "kind_desk_tuple",
            "view_desk_project",
            "view_desk_row",
        ] {
            let file = format!("{name}.scxml");
            let mut text = std::fs::read_to_string(from.join(&file)).expect("a fixture");
            for (written, instead) in changes {
                text = text.replace(written, instead);
            }
            std::fs::write(dir.path().join(&file), text).expect("a copy");
        }
        let shown = dir.path().join("kind_desk.scxml");
        let shown = shown.to_string_lossy();
        let model = document_model::read_document(&shown, Reading::default())
            .expect("the document is read with its imports");
        document_model::write(
            &model,
            &shown,
            Options {
                events: &["setup".to_string()],
                ..Options::default()
            },
        )
    }

    /// docs/adr/0194, A2: a viewer is told apart by its kind and its identity, so
    /// the model asks a relation of both. A number is a kind and an identity, an
    /// identity that is a text is a place in the texts the module is given, and a
    /// view of one kind whose identities are integers has them for its numbers.
    /// Turns red if a principal's kind is read as another's, if a text is compared
    /// as the integer that numbers it, or if the texts are left undeclared.
    #[test]
    fn a_viewer_of_the_model_is_a_kind_and_an_identity() {
        let declared = "CONSTANT\n    \\* the texts a viewer may be named by, each by its \
                        place\n    ViewerTexts\n\n";
        let (user, license) = (text_of("user"), text_of("license"));
        let person = text_of("person");
        let two = format!("(CASE v % 2 = 0 -> {license} [] v % 2 = 1 -> {user})");
        let by_texts = |place: &str| {
            format!(
                "(IF {place} \\in DOMAIN ViewerTexts THEN VwText(ViewerTexts[{place}]) ELSE \
                 VwAbsent)"
            )
        };
        let integers = [
            ("string[4]", "uint8"),
            ("'7'", "7"),
            ("'a'", "1"),
            ("'b'", "2"),
            ("optional&lt;uint8&gt;", "optional&lt;string[4]&gt;"),
            (
                "id=\"title\" sce:type=\"uint8\"",
                "id=\"title\" sce:type=\"string[4]\"",
            ),
        ];
        let of_a_person = ("of=\"principal\" kinds=\"user license\"", "of=\"person\"");
        let whose = |changes: &[(&str, &str)]| {
            let model = kinds_with(changes).expect("the desk's model");
            let composed = write(&model, "kind_desk.scxml").expect("a self-composition");
            let (_, view) = model.tables.views[0].clone();
            (view, composed.text)
        };
        for (changes, who, numbered) in [
            (
                Vec::new(),
                format!("<<{two}, {}>>", by_texts("(v \\div 2)")),
                (2, true),
            ),
            (
                integers.to_vec(),
                format!("<<{two}, VwInt((v \\div 2))>>"),
                (2, false),
            ),
            (
                vec![of_a_person],
                format!("<<{person}, {}>>", by_texts("v")),
                (1, true),
            ),
        ] {
            let (view, composed) = whose(&changes);
            for written in [
                format!("View_desk_Who(v) == {who}\n"),
                "VwPrincipalStands(der, View_desk_Who(v), ".to_string(),
                "VwPrincipalStoodIn(View_desk_Access_Derived(d), View_desk_Who(v), ".to_string(),
            ] {
                assert!(
                    view.text.contains(&written),
                    "missing {written:?} in\n{}",
                    view.text
                );
            }
            let (kinds, texts) = numbered;
            assert_eq!(
                view.numbered,
                Some(super::super::view_model::Numbered { kinds, texts })
            );
            assert_eq!(composed.contains(declared), texts, "{composed}");
        }
        let mut one = integers.to_vec();
        one.push(of_a_person);
        let (view, composed) = whose(&one);
        assert!(!view.text.contains("View_desk_Who"), "{}", view.text);
        assert!(
            view.text.contains(&format!("VwStands(der, {person}, v, ")),
            "{}",
            view.text
        );
        assert!(!composed.contains("ViewerTexts"), "{composed}");
    }

    /// A text as View.tla holds it.
    fn text_of(text: &str) -> String {
        let points: Vec<String> = text.chars().map(|c| u32::from(c).to_string()).collect();
        format!("VwText(<< {} >>)", points.join(", "))
    }

    /// docs/adr/0151, D10: what a machine publishes is each variable it
    /// declares out, beside each table a view declares public, which the
    /// machine's statement compares across the copies. Turns red if a
    /// variable declared out is left out of what the machine publishes.
    #[test]
    fn the_leak_publishes_its_count() {
        let model = modelled("view_leak.scxml", &["setup", "count"]).expect("the leak's model");
        assert_eq!(model.tables.published, ["seen"]);
        let composed = write(&model, "view_leak.scxml").expect("a self-composition");
        assert!(
            composed
                .text
                .contains("ViewPublished(d) == << d.seen, d.tasks >>\n"),
            "{}",
            composed.text
        );
    }

    /// docs/adr/0151, D7: a plan with no translation into the model refuses
    /// the view by its variable, beside the reason. The view of
    /// projects_desk.scxml reads tasks with a floating field and projects
    /// read at the position their relations were followed to, neither of
    /// which the model holds. Turns red if such a view is held, or refused
    /// as a view with no viewer.
    #[test]
    fn a_view_whose_plan_has_no_translation_is_refused_by_why() {
        match modelled("projects_desk.scxml", &[]) {
            Err(FormalError::NoTranslation { refusals, .. }) => assert!(
                refusals.iter().any(|refusal| refusal.contains(
                    "`desk` holds the value of a view whose plan has no translation into the \
                     model: "
                )),
                "{refusals:?}"
            ),
            other => panic!("a view read at a position must be refused: {other:?}"),
        }
    }

    /// docs/adr/0151, step 4 of its order: a machine with no view with a
    /// viewer, a delayed send, or a call of a seam has no self-composition,
    /// each refused by what it is. Turns red if any of the three is composed.
    #[test]
    fn a_machine_the_copies_would_not_share_is_refused() {
        let model = DocumentModel {
            module: "M".to_string(),
            text: String::new(),
            flat: String::new(),
            timed: String::new(),
            assumptions: String::new(),
            tables: ModelTables {
                delays: true,
                invokers: vec!["calling".to_string()],
                ..ModelTables::default()
            },
        };
        match write(&model, "m.scxml") {
            Err(FormalError::NoTranslation { refusals, .. }) => {
                assert_eq!(refusals.len(), 3, "{refusals:?}");
                assert!(refusals[0].contains("holds no view with a viewer"));
                assert!(refusals[1].contains("a send with a delay"));
                assert!(refusals[2].contains("a call of a seam in calling"));
            }
            other => panic!("the machine must be refused: {other:?}"),
        }
    }
}
