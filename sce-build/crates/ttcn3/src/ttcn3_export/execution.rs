// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a suite runs, as the definitions of the behaviour module that
//! complete it (docs/SCE_TEST_PROFILE.md §9.2 E14, E15, §9.5).
//!
//! - **E14.** Each test case the suite executes is
//!   `testcase t() runs on M system C { … }`: it runs on the component type
//!   of its configuration's MTC, its `system` is the configuration's system
//!   component type, and its body maps each MTC port the configuration maps,
//!   in document order, then calls the MTC's function (-1 §26.1). Each
//!   configuration a test case runs in is that system component type,
//!   `type component C { port P p; … }`, its system ports in document order
//!   (-1 §6.2.10), named by the configuration's unit name and written once
//!   however many test cases run in it. A map or a connect that names a PTC
//!   is applied where the PTC is created (E11), not here.
//! - **E15.** Each feature of the suite's feature model is a module
//!   parameter `modulepar boolean PICS_<NAME>;` with no default (-1 §8.2.1):
//!   which features a run enables is its caller's to say, as the world is a
//!   native runner's input. The control part executes each test case in the
//!   suite's order, `execute(t(), g)` with its guard `g` in seconds, inside
//!   `if (…) { … }` where the suite selects it by features, the selection
//!   written over those module parameters (-1 §26.1, §26.2; ADR 0091 §2).
//!
//! Every view carries the construct it was translated from and its rule
//! ([`Source`]), as the views of E4 to E13 do.

use serde::Serialize;

use super::behaviour::{
    configurations, function_name, seconds, ComponentTypeView, Configuration, ConnectionView,
    ModuleParameterView, PortView, Source,
};
use super::names::{Declared, Namespace, Row, Scope};
use super::reach::{Reach, Reached};
use super::types::{Site, TypeExpr};
use super::ReadSuite;
use crate::feature_model::{upper_spelling, FeatureModel};
use crate::forge::error::{ForgeError, Located};
use crate::forge::model::{
    ForgeDocument, ForgeKind, TestConfigurationModel, TestExecute, TestSuiteModel,
};
use crate::presence_condition::PresenceCondition;

/// The name of the module parameter of the feature `feature` (E15):
/// `PICS_<NAME>`, `<NAME>` the feature's name upper-cased with each hyphen an
/// underscore, the spelling ADR 0057 §2 and §6 give a feature on every backend
/// that writes it in upper case. A feature's name has no upper-case letter and
/// no underscore, so two features never share one.
pub fn feature_parameter(feature: &str) -> String {
    format!("PICS_{}", upper_spelling(feature))
}

/// A test case (E14).
#[derive(Debug, Clone, Serialize)]
pub struct TestCaseView {
    /// The test case's unit name.
    pub name: String,
    /// The component type of the configuration's MTC, which it runs on.
    pub component: String,
    /// The configuration's system component type, its `system`.
    pub system: String,
    /// Each `map` of the configuration whose component is the MTC, in
    /// document order.
    pub maps: Vec<ConnectionView>,
    /// The MTC's function in the configuration, which it calls.
    pub function: String,
    /// What the test case is to show, the document's words to a person, where
    /// it has some.
    pub description: Option<String>,
    pub source: Source,
}

/// One `execute` of the control part (E15).
#[derive(Debug, Clone, Serialize)]
pub struct ExecuteView {
    /// The test case it runs, by its unit name.
    pub test_case: String,
    /// The guard, the exact decimal of its seconds, where it has one.
    pub guard: Option<String>,
    /// The selection, as the condition over the features' module parameters
    /// that holds in the worlds it selects, where it has one.
    pub condition: Option<String>,
    pub source: Source,
}

/// The control part (E15): each test case the suite executes, in its order.
#[derive(Debug, Clone, Serialize)]
pub struct ControlView {
    pub executes: Vec<ExecuteView>,
    pub source: Source,
}

/// What the suite runs: the module parameters of its features, the system
/// component types of its configurations in the order of their names, its
/// test cases and its control part, both in its order.
#[derive(Debug, Clone, Serialize)]
pub struct Execution {
    pub features: Vec<ModuleParameterView>,
    pub system_types: Vec<ComponentTypeView>,
    pub test_cases: Vec<TestCaseView>,
    pub control: ControlView,
}

/// One `<sce:execute>`, the test case it runs and that test case's
/// configuration.
struct Executed<'a> {
    execute: &'a TestExecute,
    case: &'a Reached,
    configuration: &'a Configuration<'a>,
}

/// What the suite `suite`, read as `read`, runs, `features` its feature model
/// where it imports one, every name written entered in `names`.
pub(super) fn execution(
    read: &ReadSuite,
    suite: &TestSuiteModel,
    features: Option<&Reached>,
    names: &mut Namespace,
) -> Result<Execution, Located<ForgeError>> {
    let (at, reach) = (&read.at, &read.reach);
    let site = |node: &str, line: Option<u32>| Site {
        origin: at.at(line),
        subject: format!("test-suite '{}': {node}", suite.name),
    };
    let model = features.and_then(|document| match &document.parsed.document {
        ForgeDocument::FeatureModel(model) => Some((document, model)),
        _ => None,
    });

    let mut parameters = Vec::new();
    if let Some((document, model)) = model {
        let mut declared: Vec<&str> = model.features.iter().map(|f| f.name.as_str()).collect();
        declared.sort_unstable();
        for feature in declared {
            let name = feature_parameter(feature);
            names.definition(
                &name,
                Declared::made("the feature's module parameter", document.origin()),
            )?;
            parameters.push(ModuleParameterView {
                name,
                ty: TypeExpr::Boolean,
                value: None,
                description: None,
                source: Source::new(
                    "E15",
                    &document.label,
                    format!("sce:feature '{feature}'"),
                    None,
                ),
            });
        }
    }

    let configurations = configurations(reach)?;
    let mut executed = Vec::new();
    for execute in &suite.executes {
        let case = executed_case(read, suite, execute)?;
        let configuration = run_in(case, reach, &configurations)?;
        executed.push(Executed {
            execute,
            case,
            configuration,
        });
    }

    let mut system_types = Vec::new();
    for configuration in configurations.iter().filter(|c| {
        executed
            .iter()
            .any(|e| e.configuration.document.identity == c.document.identity)
    }) {
        system_types.push(system_type(configuration, reach, names)?);
    }

    let mut test_cases = Vec::new();
    for e in &executed {
        names.definition(
            &e.case.name,
            Declared::read("the test case", e.case.origin()),
        )?;
        let configuration = e.configuration;
        // The MTC's id in a configuration is the word TTCN-3 names it by.
        let mtc = TestConfigurationModel::MTC;
        let maps = configuration.maps_of(mtc, mtc);
        test_cases.push(TestCaseView {
            name: e.case.name.clone(),
            component: configuration.mtc.name.clone(),
            system: configuration.name.clone(),
            maps,
            function: function_name(configuration.mtc, configuration),
            description: description_of(e.case),
            source: e.case.source("E14"),
        });
    }

    let resolved = model.map(|(_, model)| (model.name.as_str(), model.feature_model()));
    let mut executes = Vec::new();
    for e in &executed {
        let node = format!("sce:execute '{}'", e.execute.test_case);
        let site = site(&node, e.execute.source_line);
        let condition = e
            .execute
            .requires
            .as_deref()
            .map(|text| {
                selection(
                    text,
                    resolved.as_ref().map(|(name, model)| (*name, model)),
                    &site,
                )
            })
            .transpose()?;
        executes.push(ExecuteView {
            test_case: e.case.name.clone(),
            guard: e.execute.guard_us.map(seconds),
            condition,
            source: Source::new(
                "E15",
                &at.label,
                node,
                site.row(
                    &read.loaded.positions,
                    e.execute.source_line,
                    e.execute.source_col,
                )?
                .as_ref(),
            ),
        });
    }
    Ok(Execution {
        features: parameters,
        system_types,
        test_cases,
        control: ControlView {
            executes,
            source: Source::new("E15", &at.label, "scxml".to_string(), at.row().as_ref()),
        },
    })
}

/// The test case the `<sce:execute>` `execute` of the suite `suite`, read as
/// `read`, runs: the document the suite imports as a test case under the alias
/// it names, among the documents the suite reaches.
pub(super) fn executed_case<'r>(
    read: &'r ReadSuite,
    suite: &TestSuiteModel,
    execute: &TestExecute,
) -> Result<&'r Reached, Located<ForgeError>> {
    read.parsed
        .imports
        .iter()
        .find(|i| i.alias == execute.test_case && i.kind == ForgeKind::TestCase)
        .and_then(|import| read.reach.imported(&read.dir, import))
        .ok_or_else(|| {
            Site {
                origin: read.at.at(execute.source_line),
                subject: format!(
                    "test-suite '{}': sce:execute '{}'",
                    suite.name, execute.test_case
                ),
            }
            .refuse(format!(
                "'{}' names no test case the suite reaches",
                execute.test_case
            ))
        })
}

/// What the test case `case` is to show, as its document says it to a person.
fn description_of(case: &Reached) -> Option<String> {
    match &case.parsed.document {
        ForgeDocument::TestCase(model) => model.description.clone(),
        _ => None,
    }
}

/// The configuration the test case `case` runs in, among `configurations`.
pub(super) fn run_in<'c, 'r>(
    case: &Reached,
    reach: &Reach,
    configurations: &'c [Configuration<'r>],
) -> Result<&'c Configuration<'r>, Located<ForgeError>> {
    let ForgeDocument::TestCase(model) = &case.parsed.document else {
        return Err(Site {
            origin: case.origin(),
            subject: format!(
                "{} '{}'",
                case.parsed.document.kind(),
                case.parsed.document.name()
            ),
        }
        .refuse("it is no test case"));
    };
    case.parsed
        .imports
        .iter()
        .find(|i| i.alias == model.configuration && i.kind == ForgeKind::TestConfiguration)
        .and_then(|import| reach.imported(&case.dir, import))
        .and_then(|document| {
            configurations
                .iter()
                .find(|c| c.document.identity == document.identity)
        })
        .ok_or_else(|| {
            Site {
                origin: case.origin(),
                subject: format!("test-case '{}'", model.name),
            }
            .refuse(format!(
                "'{}' names no configuration the suite reaches",
                model.configuration
            ))
        })
}

/// The system component type of `configuration` (E14): a port of each of
/// its system ports, in document order, every name entered in `names`.
fn system_type(
    configuration: &Configuration<'_>,
    reach: &Reach,
    names: &mut Namespace,
) -> Result<ComponentTypeView, Located<ForgeError>> {
    let document = configuration.document;
    names.definition(
        &configuration.name,
        Declared::read("the system component type", document.origin()),
    )?;
    let mut scope = Scope::default();
    let mut ports = Vec::new();
    for port in &configuration.model.system_ports {
        let origin = document.origin().at(port.source_line);
        names.local(
            &[],
            &mut scope,
            &port.id,
            Declared::read("the system port", origin.clone()),
        )?;
        let node = format!("sce:system-port '{}'", port.id);
        let port_type = document
            .parsed
            .imports
            .iter()
            .find(|i| i.alias == port.port_type && i.kind == ForgeKind::TestPortType)
            .and_then(|import| reach.imported(&document.dir, import))
            .ok_or_else(|| {
                Site {
                    origin,
                    subject: format!("test-configuration '{}': {node}", configuration.model.name),
                }
                .refuse(format!(
                    "'{}' names no port type the suite reaches",
                    port.port_type
                ))
            })?;
        ports.push(PortView {
            name: port.id.clone(),
            port_type: port_type.name.clone(),
            source: Source::new(
                "E14",
                &document.label,
                node,
                port.source_line
                    .map(|line| Row { line, file: None })
                    .as_ref(),
            ),
        });
    }
    Ok(ComponentTypeView {
        name: configuration.name.clone(),
        ports,
        timers: Vec::new(),
        variables: Vec::new(),
        source: document.source("E14"),
    })
}

/// The selection `text` of an `<sce:execute>` (ADR 0057's grammar) as the
/// condition of its `if`: each feature its module parameter, written by the
/// spelling every backend writes a selection by. `features` is the suite's
/// feature model, by its name, where it imports one; `site` the execute.
///
/// Refused by name where the selection does not read or names a feature the
/// model does not declare, which `check` refuses first (§11.8).
fn selection(
    text: &str,
    features: Option<(&str, &FeatureModel)>,
    site: &Site,
) -> Result<String, Located<ForgeError>> {
    let expr = crate::presence_condition::parse(text)
        .map_err(|e| site.refuse(format!("the selection '{text}' does not read: {e}")))?;
    let (name, model) = features.ok_or_else(|| {
        site.refuse(format!(
            "the selection '{text}' names features, and the suite imports no feature model"
        ))
    })?;
    PresenceCondition::resolve(&expr, model).map_err(|undeclared| {
        site.refuse(format!(
            "the selection '{text}' names '{}', which the feature model '{name}' does not \
             declare",
            undeclared.name
        ))
    })?;
    Ok(crate::forge::generator::ttcn3_selection(
        &expr,
        &feature_parameter,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::names::Origin;
    use super::*;
    use crate::model::AuthoredPositions;
    use std::path::Path;

    /// A feature's module parameter is its name upper-cased, each hyphen an
    /// underscore, after `PICS_`: the spelling of the feature's C macro after
    /// its own prefix.
    #[test]
    fn a_features_module_parameter_is_its_name_in_upper_case() {
        assert_eq!(feature_parameter("job-timeout"), "PICS_JOB_TIMEOUT");
        assert_eq!(feature_parameter("ptcs"), "PICS_PTCS");
        assert_eq!(feature_parameter("v2-tls13"), "PICS_V2_TLS13");
        assert_eq!(
            feature_parameter("session-unicast")["PICS_".len()..],
            crate::feature_model::macro_spelling("session-unicast")["SCE_FEATURE_".len()..]
        );
    }

    /// A row that leads to none its author wrote is refused by the element it
    /// is of, never written as the nearest one, and a file is named only
    /// where the row is in another than the document.
    #[test]
    fn a_row_that_leads_to_none_its_author_wrote_is_refused() {
        let dir = Path::new(crate::PACKAGE_DIR).join("tests/fixtures/input_closure");
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).expect("a fixture");
        let label = dir.join("included_fragment.scxml").display().to_string();
        let document = read("included_fragment.scxml");
        let (expanded, map, _) =
            crate::parser::expand_preprocessors(&document, &label, Some(&dir), &[])
                .expect("its include is expanded");
        let positions = AuthoredPositions::new(label.as_str(), expanded.as_str(), map);
        // The row and the column the one `tag` of `text` starts at.
        let at = |text: &str, tag: &str| {
            let before = &text[..text.find(tag).expect("the tag")];
            let row = before.matches('\n').count() + 1;
            let col = before
                .rsplit('\n')
                .next()
                .map_or(0, |held| held.chars().count())
                + 1;
            (
                u32::try_from(row).expect("a row"),
                u32::try_from(col).expect("a column"),
            )
        };
        let site = Site {
            origin: Origin {
                kind: ForgeKind::TestSuite,
                document: "probe_suite".to_string(),
                label,
                line: Some(1),
            },
            subject: "test-suite 'probe_suite': sce:execute 'ProbeCase'".to_string(),
        };
        let row = |line, col| site.row(&positions, line, col);

        // After the include, the document's own row; inside it, the file's.
        let (line, col) = at(&expanded, "<final");
        assert_eq!(
            row(Some(line), Some(col)).expect("a row"),
            Some(Row {
                line: at(&document, "<final").0,
                file: None
            })
        );
        let (line, col) = at(&expanded, "<transition");
        let included = row(Some(line), Some(col)).expect("a row").expect("a row");
        assert_eq!(included.line, at(&read("fragment.xml"), "<transition").0);
        assert!(
            included
                .file
                .as_deref()
                .is_some_and(|file| file.ends_with("fragment.xml")),
            "{included:?}"
        );
        assert_eq!(row(None, None).expect("no row"), None);

        for (line, col) in [(line, None), (line, Some(col + 1)), (9999, Some(1))] {
            let refusal = row(Some(line), col).expect_err("no row its author wrote");
            let said = refusal.to_string();
            assert!(said.contains("sce:execute 'ProbeCase'"), "{said}");
            assert!(said.contains(&format!("row {line} ")), "{said}");
        }
    }

    /// A selection is written over the features' module parameters: a
    /// conjunction `and`, a disjunction `or`, a join inside another in
    /// parentheses and the outermost bare, since the `if` holds it.
    #[test]
    fn a_selection_is_written_over_the_features_module_parameters() {
        let model = FeatureModel::new(&[
            crate::feature_model::FeatureDeclaration {
                name: "ptcs".to_string(),
                requires: Vec::new(),
            },
            crate::feature_model::FeatureDeclaration {
                name: "removal".to_string(),
                requires: vec!["ptcs".to_string()],
            },
            crate::feature_model::FeatureDeclaration {
                name: "job-guard".to_string(),
                requires: Vec::new(),
            },
        ])
        .expect("a model");
        let site = Site {
            origin: Origin {
                kind: ForgeKind::TestSuite,
                document: "probe_suite".to_string(),
                label: "probe_suite.scxml".to_string(),
                line: Some(1),
            },
            subject: "test-suite 'probe_suite'".to_string(),
        };
        let written = |text: &str| {
            selection(text, Some(("probe_features", &model)), &site).expect("a selection")
        };
        assert_eq!(written("ptcs"), "PICS_PTCS");
        assert_eq!(written("all(ptcs, removal)"), "PICS_PTCS and PICS_REMOVAL");
        assert_eq!(
            written("any(job-guard, removal)"),
            "PICS_JOB_GUARD or PICS_REMOVAL"
        );
        assert_eq!(
            written("all(job-guard, any(ptcs, removal))"),
            "PICS_JOB_GUARD and (PICS_PTCS or PICS_REMOVAL)"
        );
        assert_eq!(
            written("any(all(ptcs, removal), job-guard)"),
            "(PICS_PTCS and PICS_REMOVAL) or PICS_JOB_GUARD"
        );
        assert!(selection("other", Some(("probe_features", &model)), &site).is_err());
        assert!(selection("ptcs", None, &site).is_err());
    }
}
