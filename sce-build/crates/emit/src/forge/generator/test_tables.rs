// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the units of the tables of a test hold on every backend
//! (docs/SCE_TEST_PROFILE.md §11.6 to §11.8, §12.2): a test configuration's
//! component types, its PTCs, its connections and mappings and the module
//! parameters its components read; a test case's configuration; and a test
//! suite's module parameters, each with its default where it has one, and its
//! test cases in run order, each with its guard and its selection.
//!
//! Which rows there are, in which order, and what is refused is decided once,
//! here; a backend spells the rows in its language (`cpp_test_tables`,
//! `rust_test_tables`), so only the spelling differs between backends.
//!
//! Each unit names only what its own imports are: a configuration the machines
//! of its components, a test case its configuration's unit, a suite its test
//! cases' units. What a unit needs of a document further down is reached
//! through the unit that imports it, so no unit reads past its own imports.
//! The checks of how the documents fit together have run before
//! (`crate::forge::test_profile_assembly`); what is refused here is only what
//! a well-formed set of documents cannot reach, by name.

use super::test_template_walk::{log_type_name, Connectives};
use super::*;
use crate::feature_model::FeatureDeclaration;
use crate::forge::value_type::{ScopedRecord, TypeOf, TypeScope, ValueType};
use crate::presence_condition::PresenceExpr;

/// The refusal of the document `kind` `name`, at `at`, for `why`.
pub fn refused(
    kind: ForgeKind,
    name: &str,
    at: Option<&crate::forge::error::SourceLocation>,
    why: impl std::fmt::Display,
) -> ForgeError {
    GenerateError::unsupported_at(format!("{kind} '{name}': {why}"), at.cloned()).into()
}

/// The import of kind `kind` (its attribute spelling) the document names
/// `alias`.
fn import_of<'i>(
    imports: &'i [ImportContext],
    alias: &str,
    kind: &str,
) -> Option<&'i ImportContext> {
    imports.iter().find(|i| i.alias == alias && i.kind == kind)
}

// ── §11.6: the configuration ───────────────────────────────────

/// A component port a configuration names: the component's name (`mtc` or a
/// PTC's id) and the port's id.
#[derive(Debug, Clone, Copy)]
pub(super) struct EndpointRow<'a> {
    pub(super) component: &'a str,
    pub(super) port: &'a str,
}

/// The rows of the test configuration's tables, in the order its unit writes
/// them.
pub(super) struct ConfigurationRows<'a> {
    /// The MTC's component.
    pub(super) mtc: &'a TestComponentImport,
    /// Each PTC's id and its component, in document order.
    pub(super) ptcs: Vec<(&'a str, &'a TestComponentImport)>,
    /// Each component type once, the MTC's first and then each PTC's in
    /// document order: a type two components share is one type of the
    /// tables.
    pub(super) component_types: Vec<&'a TestComponentImport>,
    /// The ids of the module parameters the component types read, each once,
    /// in the order of their ids.
    pub(super) module_parameters: Vec<&'a str>,
    /// Each `<sce:connect>`, its two endpoints in document order.
    pub(super) connections: Vec<(EndpointRow<'a>, EndpointRow<'a>)>,
    /// Each `<sce:map>`: a component port and the system port it is mapped to.
    pub(super) mappings: Vec<(EndpointRow<'a>, &'a str)>,
}

/// The rows of the test configuration `m`, whose imports are `imports`.
///
/// Refused by name where the MTC or a PTC names no test component the
/// configuration imports, where a `<sce:connect>` does not join exactly two
/// endpoints, and where a `<sce:map>` hands the system adapter a value on a
/// `language` whose tables hold none
/// ([`crate::forge::codegen_matrix::MAP_PARAMETER_BACKENDS`]).
pub(super) fn configuration_rows<'a>(
    m: &'a TestConfigurationModel,
    imports: &'a [ImportContext],
    language: crate::generator::Language,
) -> Result<ConfigurationRows<'a>, ForgeError> {
    let kind = ForgeKind::TestConfiguration;
    let at = m.source_location.as_ref();
    if !crate::forge::codegen_matrix::MAP_PARAMETER_BACKENDS.contains(&language) {
        let handed = m
            .maps
            .iter()
            .find_map(|map| Some((map, map.params.first()?)));
        if let Some((map, param)) = handed {
            return Err(refused(
                kind,
                &m.name,
                at,
                format!(
                    "the <sce:map> of the port '{}' of the component '{}' hands the system \
                     adapter the parameter '{}', which is not generated on {} yet \
                     (docs/adr/0247, D12)",
                    map.port,
                    map.component,
                    param.name,
                    language.canonical_name()
                ),
            ));
        }
    }
    let component_of = |alias: &str| {
        import_of(imports, alias, ForgeKind::TestComponent.as_attr())
            .and_then(|i| i.test_component.as_ref())
            .ok_or_else(|| {
                refused(
                    kind,
                    &m.name,
                    at,
                    format!("'{alias}' names no test component the configuration imports"),
                )
            })
    };
    let mtc = component_of(&m.mtc)?;
    let mut ptcs = Vec::new();
    for ptc in &m.ptcs {
        ptcs.push((ptc.id.as_str(), component_of(&ptc.component)?));
    }
    let mut component_types: Vec<&TestComponentImport> = Vec::new();
    let mut module_parameters: std::collections::BTreeSet<&str> = Default::default();
    for component in std::iter::once(mtc).chain(ptcs.iter().map(|(_, component)| *component)) {
        if component_types
            .iter()
            .any(|ty| ty.machine == component.machine)
        {
            continue;
        }
        module_parameters.extend(component.module_parameters.iter().map(String::as_str));
        component_types.push(component);
    }
    let endpoint = |component: &'a str, port: &'a str| EndpointRow { component, port };
    let mut connections = Vec::new();
    for connect in &m.connects {
        let [a, b] = connect.endpoints.as_slice() else {
            return Err(refused(
                kind,
                &m.name,
                at,
                "a <sce:connect> joins exactly two endpoints",
            ));
        };
        connections.push((
            endpoint(&a.component, &a.port),
            endpoint(&b.component, &b.port),
        ));
    }
    let mappings = m
        .maps
        .iter()
        .map(|map| {
            (
                endpoint(&map.component, &map.port),
                map.system_port.as_str(),
            )
        })
        .collect();
    Ok(ConfigurationRows {
        mtc,
        ptcs,
        component_types,
        module_parameters: module_parameters.into_iter().collect(),
        connections,
        mappings,
    })
}

/// A record a recorded input trace may carry on a system port
/// (docs/SCE_TTCN3_LANE.md §10.2): its type, `record:<alias>` read in the
/// scope of the port type that names it, and the record.
pub struct TraceInputRow<'a> {
    /// The type of the record, as the port type's scope reads it.
    pub record_type: ValueType,
    /// The scope the port type's imports name the record in.
    pub scope: &'a TypeScope,
    /// The record.
    pub(crate) record: &'a ScopedRecord,
}

/// What a `<sce:map>` gives one parameter the type of its system port declares
/// (docs/adr/0247, D12): the parameter's name and type, and where its value is
/// from.
pub(super) struct MapParamRow<'a> {
    pub(super) name: &'a str,
    pub(super) ty: &'a ValueType,
    pub(super) given: &'a TestMapValue,
}

/// What the map of the system port `system_port` of the test configuration
/// `m`, whose imports are `imports`, hands the system adapter, in the map's
/// order.
///
/// Refused by name where the map gives a parameter the type of the port does
/// not declare, which the checks of how the documents fit together have
/// refused before.
pub(super) fn map_param_rows<'a>(
    m: &'a TestConfigurationModel,
    imports: &'a [ImportContext],
    system_port: &str,
) -> Result<Vec<MapParamRow<'a>>, ForgeError> {
    let declared: &[TestMapParameter] = m
        .system_ports
        .iter()
        .find(|port| port.id == system_port)
        .and_then(|port| import_of(imports, &port.port_type, ForgeKind::TestPortType.as_attr()))
        .and_then(|import| import.test_port_type.as_ref())
        .map(|port_type| port_type.map_parameters.as_slice())
        .unwrap_or_default();
    m.maps
        .iter()
        .filter(|map| map.system_port == system_port)
        .flat_map(|map| &map.params)
        .map(|param| {
            let parameter = declared
                .iter()
                .find(|parameter| parameter.id == param.name)
                .ok_or_else(|| {
                    refused(
                        ForgeKind::TestConfiguration,
                        &m.name,
                        m.source_location.as_ref(),
                        format!(
                            "the <sce:map> onto the system port '{system_port}' gives the \
                             parameter '{}', which the type of the port does not declare",
                            param.name
                        ),
                    )
                })?;
            Ok(MapParamRow {
                name: &param.name,
                ty: &parameter.parameter_type,
                given: &param.given,
            })
        })
        .collect()
}

/// A system port of a configuration (docs/SCE_TEST_PROFILE.md §11.6): its id,
/// the records on the `in` list of its type, which a trace may carry on it as
/// inputs, and the records on its `out` list, which a recorder's outputs of a
/// trace may carry, each in document order; and the octets message type on
/// its `in` list, by its bound, which an input carries as its octets or as
/// their canonical form, and on its `out` list, which a recorder's output
/// carries as its octets (docs/adr/0102, amendment of 2026-12-23).
pub(super) struct SystemPortRow<'a> {
    pub(super) id: &'a str,
    pub(super) inputs: Vec<TraceInputRow<'a>>,
    pub(super) outputs: Vec<&'a ScopedRecord>,
    pub(super) octets_in: Option<u32>,
    pub(super) octets_out: Option<u32>,
}

/// Each system port of the test configuration `m` with the records a trace may
/// carry on it, in document order; `port_type_of` answers the test port type
/// the configuration imports under an alias. A codec message type is on the
/// lists as the record view of its codec.
///
/// Refused by name where a system port's type names no test port type the
/// configuration imports, and where its `in` or `out` list names a record
/// the port type's own imports do not.
fn system_port_rows<'a>(
    m: &'a TestConfigurationModel,
    port_type_of: &impl Fn(&str) -> Option<&'a TestPortTypeImport>,
) -> Result<Vec<SystemPortRow<'a>>, ForgeError> {
    let kind = ForgeKind::TestConfiguration;
    let at = m.source_location.as_ref();
    m.system_ports
        .iter()
        .map(|port| {
            let port_type = port_type_of(&port.port_type).ok_or_else(|| {
                refused(
                    kind,
                    &m.name,
                    at,
                    format!(
                        "the system port '{}' is of '{}', which names no test port type the \
                             configuration imports",
                        port.id, port.port_type
                    ),
                )
            })?;
            let record_of = |alias: &str, carries: &str| {
                port_type.scope.records.get(alias).ok_or_else(|| {
                    refused(
                        kind,
                        &m.name,
                        at,
                        format!(
                            "the type '{}' of the system port '{}' {carries} '{alias}', which \
                             names no event schema the port type imports",
                            port.port_type, port.id
                        ),
                    )
                })
            };
            let inputs = port_type
                .inputs
                .iter()
                .map(|alias| {
                    let record = record_of(alias, "takes")?;
                    Ok(TraceInputRow {
                        record_type: ValueType::Record {
                            alias: alias.clone(),
                        },
                        scope: &port_type.scope,
                        record,
                    })
                })
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let outputs = port_type
                .outputs
                .iter()
                .map(|alias| record_of(alias, "sends"))
                .collect::<Result<Vec<_>, ForgeError>>()?;
            Ok(SystemPortRow {
                id: port.id.as_str(),
                inputs,
                outputs,
                octets_in: port_type.octets_in(),
                octets_out: port_type.octets_out(),
            })
        })
        .collect()
}

/// A record a recorded input trace may carry, as the unit of a configuration
/// reads it: the name of its type in the test log ([`log_type_name`]), which
/// names the unit's reader and writer of it, and its row.
pub struct TraceRecord<'a> {
    pub type_name: String,
    pub row: TraceInputRow<'a>,
}

/// One arm of the `input` of a configuration's unit: a system port, the name
/// of a record its type's `in` list names, the record, and whether a trace may
/// give a message of it as its octets (`octets`), which a message of a codec
/// type alone may be given as (docs/adr/0102, section 2.1).
pub struct TraceArm<'a> {
    pub port: &'a str,
    pub type_name: String,
    pub(crate) record: &'a ScopedRecord,
    pub octets: bool,
}

/// One arm of the `input` of a configuration's unit for a system port whose
/// type lists the octets message type on its `in` list (docs/adr/0102,
/// amendment of 2026-12-23): the port, the type's name and its bound.
pub struct TraceOctetsArm<'a> {
    pub port: &'a str,
    pub type_name: String,
    pub max: u32,
}

/// A system port and the name of a record its type's `out` list names: an
/// output a recorder may write of it (docs/adr/0102, section 2.6), as its octets
/// where the record is the view of a codec (`octets`; section 2.1); or the name
/// of the octets message type on that list, whose output is its octets
/// (amendment of 2026-12-23) and which is no record.
pub struct TraceOutputArm<'a> {
    pub port: &'a str,
    pub type_name: String,
    pub(crate) record: Option<&'a ScopedRecord>,
    pub octets: bool,
}

/// What the unit of a configuration writes of the inputs a recorded trace may
/// carry ([`trace_records`]), and the outputs it may hold.
pub struct TraceRecords<'a> {
    /// Each system port's id, in document order.
    pub system_ports: Vec<&'a str>,
    /// An arm of `input` per system port and record its type's `in` list
    /// names, in document order.
    pub arms: Vec<TraceArm<'a>>,
    /// An arm of `input` per system port whose type lists the octets message
    /// type on its `in` list, in document order.
    pub octets: Vec<TraceOctetsArm<'a>>,
    /// An output per system port and record its type's `out` list names, in
    /// document order: the check of a trace reads them, and the C++ unit says
    /// them of its system ports.
    pub outputs: Vec<TraceOutputArm<'a>>,
    /// Each record once, in the order the arms first name it: the unit
    /// declares its reader and its writer once.
    pub records: Vec<TraceRecord<'a>>,
}

/// The inputs a recorded trace may carry on the system ports of the test
/// configuration `m`, whose imports are `imports` (docs/SCE_TTCN3_LANE.md
/// §10.2, §10.5), as every backend's unit of it writes them
/// ([`trace_records_of`], each port type read from the import enrichment).
///
/// A system port that carries the octets message type is refused by name on a
/// `language` that generates no codec door yet
/// ([`crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS`]; docs/adr/0102,
/// amendment of 2026-12-23), whose unit would read it as no type of its port;
/// and so is one that carries a codec message type no door is planned for, since
/// a message of it crosses the system adapter through its door (sections 1.1
/// and 2.2). The table itself refuses neither: the check of a trace generates
/// nothing and reads both.
pub(super) fn trace_records<'a>(
    m: &'a TestConfigurationModel,
    imports: &'a [ImportContext],
    language: crate::generator::Language,
) -> Result<TraceRecords<'a>, ForgeError> {
    let port_type_of = |alias: &str| {
        import_of(imports, alias, ForgeKind::TestPortType.as_attr())
            .and_then(|i| i.test_port_type.as_ref())
    };
    if !crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS.contains(&language) {
        let carried = m.system_ports.iter().find_map(|port| {
            let message = port_type_of(&port.port_type)?.octets.as_ref()?;
            Some((port, message.octets()?))
        });
        if let Some((port, max)) = carried {
            return Err(refused(
                ForgeKind::TestConfiguration,
                &m.name,
                m.source_location.as_ref(),
                format!(
                    "the type '{}' of the system port '{}' carries the octets message type \
                     '{}', which is not generated on {} yet (docs/adr/0102, amendment of \
                     2026-12-23)",
                    port.port_type,
                    port.id,
                    crate::forge::model::octets_type_name(max),
                    language.canonical_name()
                ),
            ));
        }
    }
    let unplanned = m.system_ports.iter().find_map(|port| {
        let port_type = port_type_of(&port.port_type)?;
        let codec = port_type
            .codecs
            .iter()
            .find(|codec| port_type.door(codec).is_none())?;
        Some((port, codec))
    });
    if let Some((port, codec)) = unplanned {
        return Err(refused(
            ForgeKind::TestConfiguration,
            &m.name,
            m.source_location.as_ref(),
            format!(
                "the type '{}' of the system port '{}' carries '{codec}', the record view of a \
                 codec, and a codec message type is not generated here yet (docs/adr/0102, \
                 section 1.1)",
                port.port_type, port.id
            ),
        ));
    }
    trace_records_of(m, port_type_of)
}

/// Whether `record` is the record view of a codec message type, a message of
/// which a trace may hold as its octets (docs/adr/0102, section 2.1).
fn is_codec_message(record: &ScopedRecord) -> bool {
    crate::forge::record_view::is_message_view(&record.identity)
}

/// The inputs a recorded trace may carry on the system ports of the test
/// configuration `m` (docs/SCE_TTCN3_LANE.md §10.2, §10.5): the system ports
/// ([`system_port_rows`]), an arm per port and record, and each record once,
/// by its type in the test log ([`log_type_name`]). `port_type_of` answers the
/// test port type the configuration imports under an alias: the generators
/// read it from the import enrichment ([`trace_records`]), and the check of a
/// trace against its suite from the documents the suite reaches
/// (`sce_gen_ttcn3::ttcn3_export::trace_check`), so both read one table.
///
/// Two records of one name are refused by name, as the types module of the
/// export would hold them under one name, and so is a record of the name of
/// an octets message type the system ports carry.
pub fn trace_records_of<'a>(
    m: &'a TestConfigurationModel,
    port_type_of: impl Fn(&str) -> Option<&'a TestPortTypeImport>,
) -> Result<TraceRecords<'a>, ForgeError> {
    let ports = system_port_rows(m, &port_type_of)?;
    let mut arms = Vec::new();
    let mut records: Vec<TraceRecord<'a>> = Vec::new();
    for port in &ports {
        for input in &port.inputs {
            let type_name = log_type_name(input.record);
            match records.iter().find(|read| read.type_name == type_name) {
                Some(read) if read.row.record.identity != input.record.identity => {
                    return Err(refused(
                        ForgeKind::TestConfiguration,
                        &m.name,
                        m.source_location.as_ref(),
                        format!(
                            "two records its system ports take are named '{type_name}': {} and \
                             {}",
                            read.row.record.identity, input.record.identity
                        ),
                    ));
                }
                Some(_) => {}
                None => records.push(TraceRecord {
                    type_name: type_name.clone(),
                    row: TraceInputRow {
                        record_type: input.record_type.clone(),
                        scope: input.scope,
                        record: input.record,
                    },
                }),
            }
            arms.push(TraceArm {
                port: port.id,
                type_name,
                record: input.record,
                octets: is_codec_message(input.record),
            });
        }
    }
    for port in &ports {
        for max in [port.octets_in, port.octets_out].into_iter().flatten() {
            let octets = crate::forge::model::octets_type_name(max);
            let named_alike = ports
                .iter()
                .flat_map(|port| {
                    let inputs = port.inputs.iter().map(|input| input.record);
                    inputs.chain(port.outputs.iter().copied())
                })
                .find(|record| log_type_name(record) == octets);
            if let Some(record) = named_alike {
                return Err(refused(
                    ForgeKind::TestConfiguration,
                    &m.name,
                    m.source_location.as_ref(),
                    format!(
                        "two types its system ports carry are named '{octets}': {} and the \
                         octets message type of the system port '{}'",
                        record.identity, port.id
                    ),
                ));
            }
        }
    }
    let octets = ports
        .iter()
        .filter_map(|port| {
            let max = port.octets_in?;
            Some(TraceOctetsArm {
                port: port.id,
                type_name: crate::forge::model::octets_type_name(max),
                max,
            })
        })
        .collect();
    let outputs = ports
        .iter()
        .flat_map(|port| {
            let records = port.outputs.iter().copied().map(|record| TraceOutputArm {
                port: port.id,
                type_name: log_type_name(record),
                record: Some(record),
                octets: is_codec_message(record),
            });
            let octets = port.octets_out.map(|max| TraceOutputArm {
                port: port.id,
                type_name: crate::forge::model::octets_type_name(max),
                record: None,
                octets: true,
            });
            records.chain(octets)
        })
        .collect();
    Ok(TraceRecords {
        system_ports: ports.iter().map(|port| port.id).collect(),
        arms,
        octets,
        outputs,
        records,
    })
}

// ── §11.7: the test case ───────────────────────────────────────

/// The import of the configuration the test case `m` runs in; refused by name
/// where its `sce:configuration` names no test configuration it imports.
pub(super) fn test_case_configuration<'i>(
    m: &TestCaseModel,
    imports: &'i [ImportContext],
) -> Result<&'i ImportContext, ForgeError> {
    import_of(
        imports,
        &m.configuration,
        ForgeKind::TestConfiguration.as_attr(),
    )
    .ok_or_else(|| {
        refused(
            ForgeKind::TestCase,
            &m.name,
            m.source_location.as_ref(),
            format!(
                "'{}' names no test configuration the test case imports",
                m.configuration
            ),
        )
    })
}

// ── §11.8: the suite ───────────────────────────────────────────

/// One module parameter of a suite, as its unit writes it.
pub(super) struct ModuleParameterRow<'m> {
    pub(super) id: &'m str,
    /// Its default as the language writes the value its runtime takes, the saved
    /// value of its type, or, where the runtime judges a value by the suite's
    /// table, the canonical one; or none where the suite gives it none: the unit
    /// then holds no value of it, and a run is given one or has none.
    pub(super) value: Option<String>,
    /// What a value of it the runner is given is read by, with a default or with
    /// none: the call of its reader, or, where the runtime judges a value by the
    /// suite's table, its type there.
    pub(super) reader: String,
}

impl ModuleParameterRow<'_> {
    /// Whether the row is written by the module named `module`, so a unit that
    /// holds it imports the module: a language that refuses an import nobody
    /// reads is given one only then. A default is written by the module of the
    /// saved values whatever text it holds, so a text that spells the module's
    /// name never makes an import out of nothing.
    pub(super) fn written_by(&self, module: &str) -> bool {
        let call = format!("{module}.");
        self.reader.contains(&call)
            || self
                .value
                .as_ref()
                .is_some_and(|value| value.contains(&call))
    }

    /// The row as a suite's template reads it, its id the literal `id` of the
    /// language.
    pub(super) fn json(&self, id: String) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "value": self.value,
            "reader": self.reader,
        })
    }
}

/// Each module parameter of the suite `m` in document order, as the language
/// `language` writes it: `saved_default` of its type and its default's
/// literal, and `parameter_reader` of its type.
///
/// Refused by name where either has nothing for one: a type a suite declares no
/// module parameter of, or a literal that is none of its type.
pub(super) fn module_parameter_rows<'m>(
    m: &'m TestSuiteModel,
    language: &str,
    saved_default: impl Fn(&ValueType, &str) -> Option<String>,
    parameter_reader: impl Fn(&ValueType) -> Option<String>,
) -> Result<Vec<ModuleParameterRow<'m>>, ForgeError> {
    let refuse = |why: String| {
        refused(
            ForgeKind::TestSuite,
            &m.name,
            m.source_location.as_ref(),
            why,
        )
    };
    m.module_parameters
        .iter()
        .map(|parameter| -> Result<ModuleParameterRow<'m>, ForgeError> {
            let ty = &parameter.parameter_type;
            let value = parameter
                .value
                .as_ref()
                .map(|literal| {
                    saved_default(ty, literal).ok_or_else(|| {
                        refuse(format!(
                            "the module parameter '{}' of type {ty} has no {language} value for \
                             its default '{literal}'",
                            parameter.id
                        ))
                    })
                })
                .transpose()?;
            let reader = parameter_reader(ty).ok_or_else(|| {
                refuse(format!(
                    "the module parameter '{}' of type {ty} has no {language} reader of its value",
                    parameter.id
                ))
            })?;
            Ok(ModuleParameterRow {
                id: &parameter.id,
                value,
                reader,
            })
        })
        .collect()
}

/// The type of a module parameter as the table of a suite declares it to a
/// runtime that judges every value of the parameter by it (docs/adr/0247, D4),
/// which each backend spells in its language.
pub(super) enum DeclaredType<'i> {
    /// `bool`.
    Bool,
    /// An integer, by the name of its type with a capital (`Uint32`), as a
    /// runtime's enumeration of the integer types names it.
    Integer(&'static str),
    /// `string[N]`, by the most bytes of UTF-8 a value has.
    Text(u32),
    /// `bytes[N]`, by the most octets a value has.
    Bytes(u32),
    /// An enum.
    Enum {
        /// Its name, its document's.
        name: &'i str,
        /// The names of its variants, in the order its document declares them.
        variants: &'i [String],
    },
}

/// The type `ty` of a module parameter as a suite's table declares it, an enum
/// read from the import of `imports` that names it. `None` for a type a suite
/// declares no module parameter of, and for an enum of no import.
pub(super) fn declared_type<'i>(
    ty: &ValueType,
    imports: &'i [ImportContext],
) -> Option<DeclaredType<'i>> {
    match ty {
        TypeOf::Scalar(scalar) => match scalar {
            SceType::Bool => Some(DeclaredType::Bool),
            SceType::Int8 => Some(DeclaredType::Integer("Int8")),
            SceType::Int16 => Some(DeclaredType::Integer("Int16")),
            SceType::Int32 => Some(DeclaredType::Integer("Int32")),
            SceType::Int64 => Some(DeclaredType::Integer("Int64")),
            SceType::Uint8 => Some(DeclaredType::Integer("Uint8")),
            SceType::Uint16 => Some(DeclaredType::Integer("Uint16")),
            SceType::Uint32 => Some(DeclaredType::Integer("Uint32")),
            SceType::Uint64 => Some(DeclaredType::Integer("Uint64")),
            SceType::Enum(reference) => imports
                .iter()
                .find(|import| import.kind == "enum" && import.alias == reference.alias)
                .map(|import| DeclaredType::Enum {
                    name: &import.enum_source_name,
                    variants: &import.enum_variants,
                }),
            SceType::Float32 | SceType::Float64 | SceType::String | SceType::Bytes => None,
        },
        TypeOf::Text { max } => Some(DeclaredType::Text(max.max)),
        TypeOf::Bytes { max } => Some(DeclaredType::Bytes(max.max)),
        TypeOf::Regexp { .. }
        | TypeOf::Optional { .. }
        | TypeOf::Record { .. }
        | TypeOf::Union { .. }
        | TypeOf::List { .. }
        | TypeOf::Map { .. }
        | TypeOf::Set { .. }
        | TypeOf::Decimal(_)
        | TypeOf::JsonObject(_)
        | TypeOf::Inductive { .. } => None,
        TypeOf::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// The features a suite whose imports are `imports` selects its test cases by,
/// in the order its feature model declares them; none where it imports no model.
pub(super) fn suite_features(
    imports: &[ImportContext],
) -> impl Iterator<Item = &FeatureDeclaration> {
    imports
        .iter()
        .flat_map(|import| &import.feature_declarations)
}

/// One `<sce:execute>` of a suite, as its unit writes it.
pub(super) struct ExecuteRow<'i> {
    /// The import of the test case it runs.
    pub(super) test_case: &'i ImportContext,
    /// Its guard, in microseconds of the runtime's clock, if it has one.
    pub(super) guard: Option<i64>,
    /// The most rounds one instant of the test case takes, if it states one
    /// (docs/adr/0242, D7).
    pub(super) max_rounds: Option<u32>,
    /// The selection that runs it in a world of the suite's features, read,
    /// or none for a test case every world runs.
    pub(super) selection: Option<PresenceExpr>,
}

/// Each `<sce:execute>` of the suite `m`, whose imports are `imports`, in run
/// order.
///
/// Refused by name where it names no test case the suite imports, where its
/// guard is past the microseconds the runtime's clock counts to, and where its
/// selection does not read.
pub(super) fn execute_rows<'i>(
    m: &TestSuiteModel,
    imports: &'i [ImportContext],
) -> Result<Vec<ExecuteRow<'i>>, ForgeError> {
    let kind = ForgeKind::TestSuite;
    let at = m.source_location.as_ref();
    m.executes
        .iter()
        .map(|execute| -> Result<ExecuteRow<'i>, ForgeError> {
            let test_case = import_of(imports, &execute.test_case, ForgeKind::TestCase.as_attr())
                .ok_or_else(|| {
                refused(
                    kind,
                    &m.name,
                    at,
                    format!(
                        "'{}' names no test case the suite imports",
                        execute.test_case
                    ),
                )
            })?;
            let guard = execute
                .guard_us
                .map(|us| {
                    i64::try_from(us).map_err(|_| {
                        refused(
                            kind,
                            &m.name,
                            at,
                            format!(
                                "the guard of '{}' is {us} microseconds, past the {} the \
                                 runtime's clock counts to",
                                execute.test_case,
                                i64::MAX
                            ),
                        )
                    })
                })
                .transpose()?;
            let selection = execute
                .requires
                .as_ref()
                .map(|condition| {
                    crate::presence_condition::parse(condition).map_err(|error| {
                        refused(
                            kind,
                            &m.name,
                            at,
                            format!("the selection '{condition}' does not read: {error}"),
                        )
                    })
                })
                .transpose()?;
            Ok(ExecuteRow {
                test_case,
                guard,
                max_rounds: execute.max_rounds,
                selection,
            })
        })
        .collect()
}

/// A selection (ADR 0057's grammar) as the expression that holds in the
/// worlds it selects, in a language whose conjunction is `&&` and whose
/// disjunction is `||`: `enabled` spells the test that a world enables the
/// feature it is given, `all` is a conjunction and `any` a disjunction, each
/// join of two or more parts in parentheses.
pub(super) fn selection_expr(expr: &PresenceExpr, enabled: &dyn Fn(&str) -> String) -> String {
    spelled(expr, enabled, Connectives::C, true)
}

/// [`selection_expr`] with the outermost join left bare: what a language that
/// refuses parentheses around a whole closure body (Rust's `unused_parens`)
/// writes as one. Every join inside it keeps its parentheses.
pub(super) fn selection_body(expr: &PresenceExpr, enabled: &dyn Fn(&str) -> String) -> String {
    selection_body_in(expr, enabled, Connectives::C)
}

/// [`selection_body`] in the words `words` joins by: Python's `and` and `or`
/// ([`Connectives::PYTHON`]), in which a conjunction binds tighter than a
/// disjunction as it does in C's, so the same parentheses keep each join
/// apart.
pub(super) fn selection_body_in(
    expr: &PresenceExpr,
    enabled: &dyn Fn(&str) -> String,
    words: Connectives,
) -> String {
    spelled(expr, enabled, words, false)
}

/// `expr` spelled in `words`, its join in parentheses where `grouped` holds;
/// every part of a join of two or more is grouped, and a join of one part is
/// that part, spelled as the join would be.
fn spelled(
    expr: &PresenceExpr,
    enabled: &dyn Fn(&str) -> String,
    words: Connectives,
    grouped: bool,
) -> String {
    let joined = |parts: &[PresenceExpr], conjunction: bool| {
        if let [only] = parts {
            return spelled(only, enabled, words, grouped);
        }
        let parts: Vec<String> = parts
            .iter()
            .map(|part| spelled(part, enabled, words, true))
            .collect();
        let op = words.joiner(conjunction);
        if grouped {
            format!("({})", parts.join(op))
        } else {
            parts.join(op)
        }
    };
    match expr {
        PresenceExpr::Feature { name, .. } => enabled(name),
        PresenceExpr::All(parts) => joined(parts, true),
        PresenceExpr::Any(parts) => joined(parts, false),
    }
}
