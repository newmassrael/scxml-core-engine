// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The calls of seams in a document's model (docs/adr/0170, the amendment in
//! order step 8): the tables `Invokers` and `ServicesStart` and the operator
//! `Invoke` a document gives Appendix D beside `Guard` and `Execute`, and
//! `Services`, every state the seams it calls may be in, which its type
//! invariant holds `services` to (docs/adr/0156, D4).
//!
//! Each `<invoke type="sce:seam">` is a call of the operation it names, read
//! as the action of the seam's contract module ([`CallReader`]): its
//! arguments are computed as every `sce-static` expression is, each held to
//! its parameter's type, and a call takes any outcome the operation's
//! contract allows from the state the seam is in. The seam is the chart's
//! environment (Abadi and Lamport, "Conjoining specifications", TOPLAS 1995):
//! its preconditions are the chart's obligation (`kept`), and its
//! postconditions hold of an outcome under the part `SeamsKeepContracts`,
//! the seam's guarantee and a constant of the document's assumptions module,
//! which a run takes out to show what the chart's properties rest on. A
//! postcondition the call checks at run time holds of every outcome it
//! answers, and its breach is answered as the runtime answers it
//! (`error.seam.contract`).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::filters::to_pascal_case;
use crate::forge::error::ForgeError;
use crate::forge::model::SceType;
use crate::forge::payload_record::{self, Side, NOT_A_RECORD};
use crate::forge::seam::Enumeration;
use crate::forge::seam_call::{
    read_standard, ImportedSeam, SeamCallInvoke, CONTRACT_EVENT, RESULT_FIELD, TIMEOUT_EVENT,
};
use crate::forge::standard_host::{
    standard_seam, StandardSeam, ERROR_FIELD, OUTCOME_FIELD, REFUSAL_CODE,
};
use crate::forge::value_type::ValueType;
use crate::host_processor_analyzer::HOST_INVOKE_DEADLINE_PARAM;
use crate::model::{Invoke, Param, UnsupportedInvokeInfo};

use super::super::seam_model::{CallClause, CallContract, CallPlaces, CallReader};
use super::super::static_terms::{self, Computation, Printed, Printer};
use super::{
    case_text, event_tag, expression_refusal, fitted, is_tla_identifier, of_one_form, record_type,
    tla_string, Construct, Held, Role, TlaForm, Writer, NO_ORIGIN,
};

/// The part that the seams a document calls keep their contracts: each
/// outcome of a call keeps the operation's postconditions where the chart
/// kept its preconditions (docs/adr/0170, the amendment in order step 8,
/// item 3). A constant of the document's model where it calls a seam.
pub const SEAMS_KEEP_CONTRACTS: &str = "SeamsKeepContracts";

/// The type of `services` where no seam the document calls holds a state:
/// the function of no field (docs/adr/0170, the amendment in order step 8,
/// item 5).
pub(super) const NO_SERVICES: &str = "Str -> Int";

/// Why the texts of the data of an event a call of a seam answers on are not
/// known: the seam computes them.
const ANSWERED_DATA: &str = "which a call of a seam answers";

/// The tag of each outcome of a call: its result answered, a breach of a
/// postcondition it checks, and a result later than it is due.
const DONE: &str = "done";
const BREACH: &str = "contract";
const LATE: &str = "timeout";

/// What the alias of the standard seam a host feature is the call of begins
/// with, before the seam's name (`host_mac`): the field of `services` the
/// seam's state is held in, shared by every invocation of a feature the seam
/// states, so a function of its world answers them alike (docs/adr/0170, the
/// amendment of 2026-12-09).
const HOST_ALIAS_PREFIX: &str = "host_";

/// What the field of `services` that holds the graph of the reading of a
/// payload as the record of a schema is named, before the alias the document
/// imports the schema by (`host_payload_Note`): one graph for every
/// invocation that reads a payload as that record, since the reading is a
/// function of the bytes (docs/adr/0170, the amendment of 2026-12-09, item 9).
const PAYLOAD_GRAPH_PREFIX: &str = "host_payload_";

/// The field of an outcome of a host feature's call that holds what the
/// bytes of its result read as, where the call reads them as a record.
const DECODED_FIELD: &str = "decoded";

/// A call of a seam the document makes: the state that makes it, its id, the
/// `<param>`s it writes and what it calls, and the host feature it stands
/// for where it is a host-run invocation of one a standard seam states.
struct Site<'m> {
    state: &'m str,
    id: &'m str,
    params: &'m [Param],
    call: Cow<'m, SeamCallInvoke>,
    host: Option<HostCall>,
}

/// A host-run invocation read as the call of the standard seam that states
/// its feature (docs/adr/0170, the amendment of 2026-12-09): the feature, the
/// variants of the outcome the seam's record answers, in the order the
/// enumeration declares them, once the seam is read, and the record it reads
/// the bytes of its result as, where it names one.
struct HostCall {
    standard: &'static StandardSeam,
    variants: Vec<String>,
    decode: Option<PayloadDecode>,
}

/// The record a host feature's call reads the bytes its result answers as
/// (`sce:payload`, docs/SCE_HOST_FEATURES.md, section 10): the alias the
/// document imports the record's schema by, the field of the result the
/// bytes are, and the truth field of the result that says they are there.
pub(super) struct PayloadDecode {
    pub(super) schema: String,
    field: &'static str,
    answered: &'static str,
}

/// What a host feature's call reads the bytes of its result as, as its
/// operators write it ([`Writer::payload_reading`]).
struct PayloadReading {
    /// The field of `services` that holds the graph of the reading
    /// ([`PAYLOAD_GRAPH_PREFIX`]).
    graph: String,
    /// The field of the result the bytes are.
    field: &'static str,
    /// What holds of an outcome whose bytes are read: the outcome is the
    /// feature's success and the truth field holds.
    read: String,
    /// What holds of an outcome whose bytes read as no record.
    failed: String,
    /// The type of a reading, an optional record, and the set of the
    /// readings an outcome chooses from: no record, or one the exploration
    /// names.
    ty: String,
    set: String,
    /// The type of a pair of the graph, and the domain of the bytes.
    pair: String,
    key: String,
    /// The zero of each other field of the host's result, by name, which the
    /// failure `not_a_record` answers.
    zeros: BTreeMap<String, String>,
}

/// The graph of the reading of payloads as the record of one schema, as
/// `services` holds it: the type of a pair, the domain of the bytes of each
/// call that reads one, and the readings.
struct PayloadGraph {
    pair: String,
    keys: BTreeSet<String>,
    readings: String,
}

/// What the host-run invocation `info` reads the bytes its result answers
/// as ([`PayloadDecode`]): none where it names no record, or names one its
/// host is handed the bytes of in its request.
pub(super) fn payload_read(info: &UnsupportedInvokeInfo) -> Option<PayloadDecode> {
    if info.payload_schema.is_empty() {
        return None;
    }
    let op = payload_record::operation(&info.invoke_type)?;
    match (op.side, op.answered) {
        (Side::Result, Some(answered)) => Some(PayloadDecode {
            schema: info.payload_schema.clone(),
            field: op.field,
            answered,
        }),
        _ => None,
    }
}

/// The operation of a standard seam a host feature's invocation is the call
/// of, as the call reads it: its parameters, each in the type a call carries
/// it in, the fields of the record it answers, and the variants of that
/// record's outcome, in the order the enumeration declares them.
struct HostOperation {
    params: Vec<(String, ValueType)>,
    fields: Vec<(String, ValueType)>,
    variants: Vec<String>,
}

/// The operation of the standard seam `seam` that `standard` names
/// ([`HostOperation`]), or why the call cannot read it: the seam declares no
/// such operation, a parameter is a handle, or the operation answers no record
/// whose outcome is an enumeration of the seam.
fn host_operation(seam: &ImportedSeam, standard: &StandardSeam) -> Result<HostOperation, String> {
    let Some(op) = seam
        .seam
        .operations
        .iter()
        .find(|op| op.name == standard.operation)
    else {
        return Err(format!(
            "the standard seam `{}` declares no operation `{}`",
            standard.seam, standard.operation
        ));
    };
    let mut params = Vec::with_capacity(op.params.len());
    for param in &op.params {
        let Some(ty) = param.sce_type.value() else {
            return Err(format!(
                "the parameter `{}` of `{}` of the standard seam `{}` is a handle, which \
                 no host is given",
                param.name, standard.operation, standard.seam
            ));
        };
        params.push((param.name.clone(), ty.clone()));
    }
    let record = op
        .result
        .as_ref()
        .and_then(|result| result.record_alias())
        .and_then(|alias| seam.records.get(alias));
    let variants = record.and_then(|record| {
        record.fields.iter().find_map(|(name, ty)| match ty {
            ValueType::Scalar(SceType::Enum(reference)) if name == OUTCOME_FIELD => {
                seam.enums.get(&reference.alias).map(|held| {
                    held.model
                        .variants
                        .iter()
                        .map(|variant| variant.name.clone())
                        .collect::<Vec<String>>()
                })
            }
            _ => None,
        })
    });
    let (Some(record), Some(variants)) = (record, variants) else {
        return Err(format!(
            "`{}` of the standard seam `{}` answers no record of an outcome `{OUTCOME_FIELD}` \
             the seam enumerates",
            standard.operation, standard.seam
        ));
    };
    Ok(HostOperation {
        params,
        fields: record.fields.clone(),
        variants,
    })
}

/// The standard seam whose operation the host-run invocation `info` is the
/// call of (docs/adr/0170, the amendment of 2026-12-09), or why the model reads
/// it as the call of none: no standard seam states its feature, or it writes
/// what the call does not carry. A record the host is handed the bytes of in
/// its request (`sce:payload` on a signing or a seal) is no parameter of the
/// seam, which is given bytes, while one the host reads its result's bytes as
/// is read by the call (item 9, [`payload_read`]); a deadline
/// (`_sce_deadline_ms`) is the engine's and ends a start with
/// `error.invoke.<id>`, an end no call of a seam has; and the other attributes
/// give the host what no parameter of the operation is.
pub(super) fn host_seam(info: &UnsupportedInvokeInfo) -> Result<&'static StandardSeam, String> {
    let Some(standard) = standard_seam(&info.invoke_type) else {
        return Err("no standard seam states the feature".to_string());
    };
    if !info.payload_schema.is_empty() && payload_read(info).is_none() {
        return Err(format!(
            "it names sce:payload, the record whose bytes the host is handed in its request, \
             and the seam `{}` is given bytes",
            standard.seam
        ));
    }
    if info
        .base
        .params
        .iter()
        .any(|param| param.name == HOST_INVOKE_DEADLINE_PARAM)
    {
        return Err(format!(
            "it gives `{HOST_INVOKE_DEADLINE_PARAM}`, the engine's deadline, which ends a start \
             as error.invoke.<id>, an end no call of a seam has"
        ));
    }
    for (written, attribute) in [
        (&info.src, "src"),
        (&info.srcexpr, "srcexpr"),
        (&info.namelist, "namelist"),
        (&info.content, "<content>"),
        (&info.contentexpr, "<content expr>"),
        (&info.base.idlocation, "idlocation"),
    ] {
        if !written.trim().is_empty() {
            return Err(format!(
                "it writes {attribute}, which no parameter of `{}` of the seam `{}` is",
                standard.operation, standard.seam
            ));
        }
    }
    Ok(standard)
}

/// A seam the document calls, as its calls read it: its reader, the prefix
/// of the operators the reader defines, the type of its record in
/// `services` where it holds a state or the graph of a function of its
/// world, the parts of that record an outcome of a call leaves (`state`,
/// `world`) with the type of the record of them, and whether it holds the
/// graph of a function.
struct Called<'r> {
    reader: CallReader<'r>,
    prefix: String,
    record: Option<String>,
    parts: Vec<&'static str>,
    moves: Option<String>,
    memo: bool,
}

/// One call as its operators are written ([`call_text`]).
struct CallText<'a> {
    /// What each operator of the call is named after (`DocInvoke1`).
    base: &'a str,
    /// The comment that heads the call's operators.
    head: String,
    /// The alias of the seam's import, where it holds a state or the graph
    /// of a function.
    stateful: Option<&'a str>,
    /// The type of the record of the arguments, where the operation has a
    /// parameter, and the arguments: a value, or an answer of `Checked.tla`.
    args: Option<(String, Printed)>,
    /// The parts of the seam's record an outcome leaves (`state`, `world`),
    /// and the type and the set of the record of them, where it has one.
    parts: &'a [&'static str],
    after: Option<(String, String)>,
    /// Whether the seam holds the graph of a function of its world, which an
    /// outcome's applications of it extend.
    memo: bool,
    /// The type of the result.
    result_type: String,
    contract: CallContract,
    /// Each tag of an outcome of the call, with the event it answers on the
    /// external queue, none where the machine declares no such event.
    tags: Vec<(&'static str, Option<String>)>,
    /// The event a breach of a precondition the call checks answers.
    breach: Option<String>,
    /// What a computation of an argument that fails raises.
    errors: String,
    /// The outcome of a host feature's call that is its refusal, where the
    /// call is one ([`HostRefusal`]).
    refusal: Option<HostRefusal>,
    /// What a host feature's call reads the bytes of its result as, where it
    /// reads them as a record ([`PayloadReading`]).
    reading: Option<&'a PayloadReading>,
    /// The state that makes the call, as the model names it, where the
    /// operation waits (docs/adr/0243, D1): the events of an outcome are then
    /// its completion, held with that state, and not put on the queue at the
    /// start.
    waits: Option<String>,
}

/// The outcome of a host feature's call that is its refusal
/// (docs/SCE_HOST_FEATURES.md, section 1): `test`, which holds of it, raises
/// `raises` on the internal queue and puts no completion on the external one,
/// as the engine raises error.execution where the host would not start the
/// operation.
struct HostRefusal {
    test: String,
    raises: String,
}

impl<'m> Writer<'m> {
    /// The calls of seams the document makes, in document order: each
    /// `<invoke type="sce:seam">` of each state of the tables' order, and each
    /// host-run invocation of a feature a standard seam states ([`host_seam`]).
    fn seam_sites(&self) -> Vec<Site<'m>> {
        let model = self.model;
        let mut sites = Vec::new();
        for id in &self.values.order {
            let Some((state, held)) = model.states.get_key_value(id) else {
                continue;
            };
            for invoke in &held.invokes {
                let Invoke::Unsupported(info) = invoke else {
                    continue;
                };
                let (call, host) = match info.seam_call.as_deref() {
                    Some(call) => (Cow::Borrowed(call), None),
                    // A host feature a standard seam states is the call of
                    // the seam's operation, completed where the seam is read
                    // (`Self::host_seams`); one that is not was refused
                    // ([`Writer::whole_document`]).
                    None => match host_seam(info) {
                        Ok(standard) => (
                            Cow::Owned(SeamCallInvoke {
                                operation: standard.operation.to_string(),
                                ..SeamCallInvoke::default()
                            }),
                            Some(HostCall {
                                standard,
                                variants: Vec::new(),
                                decode: payload_read(info),
                            }),
                        ),
                        Err(_) => continue,
                    },
                };
                sites.push(Site {
                    state: state.as_str(),
                    id: info.base.invoke_id.as_str(),
                    params: &info.base.params,
                    call,
                    host,
                });
            }
        }
        sites
    }

    /// The standard seams the host-run invocations among `sites` are the
    /// calls of, each read once and held under [`HOST_ALIAS_PREFIX`] and its
    /// name, and each such site completed from the seam's operation: its
    /// parameters, the fields of the record it answers and the variants of
    /// that record's outcome. A site whose seam cannot be read, whose alias a
    /// seam the document imports holds, or whose operation answers no record
    /// of an outcome is refused and dropped.
    fn host_seams(&mut self, sites: &mut Vec<Site<'m>>) -> BTreeMap<String, ImportedSeam> {
        let model = self.model;
        let mut read: BTreeMap<String, Option<ImportedSeam>> = BTreeMap::new();
        let mut kept = Vec::with_capacity(sites.len());
        for mut site in std::mem::take(sites) {
            let Some(standard) = site.host.as_ref().map(|host| host.standard) else {
                kept.push(site);
                continue;
            };
            let name = standard
                .seam
                .rsplit('/')
                .next()
                .unwrap_or(standard.seam)
                .trim_end_matches(".scxml");
            let alias = format!("{HOST_ALIAS_PREFIX}{name}");
            let place = format!("the <invoke> `{}` of state `{}`", site.id, site.state);
            if model.imported_seams.contains_key(&alias) {
                self.refuse(
                    place,
                    Construct::SeamCall(format!(
                        "the document imports a seam as `{alias}`, the name the model holds \
                         the standard seam `{}` under",
                        standard.seam
                    )),
                );
                continue;
            }
            let seam = read.entry(alias.clone()).or_insert_with(|| {
                match read_standard(standard.seam, &alias, standard.seam) {
                    Ok(seam) => Some(seam),
                    Err(error) => {
                        self.refuse(
                            format!("the seam `{}`", standard.seam),
                            Construct::SeamCall(error.to_string()),
                        );
                        None
                    }
                }
            });
            let Some(seam) = seam.as_ref() else {
                // The seam's own refusal names it.
                continue;
            };
            match host_operation(seam, standard) {
                Ok(operation) => {
                    let call = site.call.to_mut();
                    call.alias = alias;
                    call.seam = seam.seam.name.clone();
                    call.params = operation.params;
                    call.result_fields = operation.fields;
                    if let Some(host) = site.host.as_mut() {
                        host.variants = operation.variants;
                    }
                    kept.push(site);
                }
                Err(why) => self.refuse(place, Construct::SeamCall(why)),
            }
        }
        *sites = kept;
        read.into_iter()
            .filter_map(|(alias, seam)| seam.map(|seam| (alias, seam)))
            .collect()
    }

    /// The data of the completion of the host feature's call `call`: the
    /// host's result, whose `error` is the empty text where the outcome is
    /// the feature's success and the outcome's name where it is any other
    /// (docs/SCE_HOST_FEATURES.md, section 1), and whose every other field is
    /// the record's. Where the call reads its result's bytes as a record
    /// (`reading`), the field of the bytes holds the reading, and bytes read
    /// as no record make the completion the failure `not_a_record`, its
    /// `error` the code and every other field at its zero
    /// (docs/SCE_HOST_FEATURES.md, section 10).
    fn host_completion(
        &mut self,
        call: &SeamCallInvoke,
        host: &HostCall,
        reading: Option<&PayloadReading>,
    ) -> String {
        let mut arms = Vec::with_capacity(host.variants.len());
        for variant in &host.variants {
            let code = if variant == host.standard.success {
                ""
            } else {
                variant.as_str()
            };
            arms.push(format!(
                "o.result.{OUTCOME_FIELD} = {} -> {}",
                tla_string(variant),
                static_terms::code_points(code)
            ));
            if !code.is_empty() {
                self.texts.insert(code.to_string());
            }
        }
        let outcome = format!("(CASE {})", arms.join(" [] "));
        let error = match reading {
            Some(reading) => {
                self.texts.insert(NOT_A_RECORD.to_string());
                format!(
                    "IF {} THEN {} ELSE {outcome}",
                    reading.failed,
                    static_terms::code_points(NOT_A_RECORD)
                )
            }
            None => outcome,
        };
        let mut fields = vec![format!("{ERROR_FIELD} |-> {error}")];
        for (name, _) in call
            .result_fields
            .iter()
            .filter(|(name, _)| name != OUTCOME_FIELD)
        {
            let answered = format!("o.result.{name}");
            let value = match reading {
                Some(reading) if name.as_str() == reading.field => format!("o.{DECODED_FIELD}"),
                Some(reading) => match reading.zeros.get(name) {
                    Some(zero) => format!("IF {} THEN {zero} ELSE {answered}", reading.failed),
                    None => answered,
                },
                None => answered,
            };
            fields.push(format!("{name} |-> {value}"));
        }
        format!("[{}]", fields.join(", "))
    }

    /// What the call `call` of the host feature `host` reads the bytes its
    /// result answers as (docs/adr/0170, the amendment of 2026-12-09, item
    /// 9): the record of the schema `sce:payload` names, by a function of the
    /// bytes the model holds the graph of under [`PAYLOAD_GRAPH_PREFIX`] and
    /// the schema's alias, as a seam holds a function of its world
    /// ([`CallReader`]): fixed at its first reading of each bytes and shared
    /// by every call that reads that record. A reading is no record, or one of
    /// the records the exploration names for the schema (`<sce:decoded
    /// schema>`), each of the kind the completion `done_event` carries; the
    /// bytes are explored as the seam explores them (`reader`). None, the
    /// call refused by name, where the exploration names no record of the
    /// schema, the completion carries no optional record or no field of the
    /// result, or the graph's name is no TLA+ identifier or a seam's the
    /// document imports.
    fn payload_reading(
        &mut self,
        place: &str,
        done_event: &str,
        call: &SeamCallInvoke,
        host: &HostCall,
        reader: &mut CallReader<'_>,
    ) -> Option<PayloadReading> {
        let decode = host.decode.as_ref()?;
        let graph = format!("{PAYLOAD_GRAPH_PREFIX}{}", decode.schema);
        if !is_tla_identifier(&graph) || self.model.imported_seams.contains_key(&graph) {
            self.refuse(
                place,
                Construct::SeamCall(format!(
                    "the model holds what a payload reads as `{}` under `{graph}`, which is \
                     no TLA+ identifier or the name of a seam the document imports",
                    decode.schema
                )),
            );
            return None;
        }
        let completion: Vec<(String, Held)> = self
            .statics
            .as_ref()
            .and_then(|statics| statics.payloads.get(done_event))
            .and_then(|payload| payload.as_ref().ok())
            .cloned()
            .unwrap_or_default();
        let record = completion.iter().find_map(|(name, held)| match held {
            Held::Optional(inner) if name.as_str() == decode.field => Some((**inner).clone()),
            _ => None,
        });
        let Some(record) = record else {
            self.refuse(
                place,
                Construct::SeamCall(format!(
                    "its completion `{done_event}` carries no optional record `{}` in \
                     `{}`",
                    decode.schema, decode.field
                )),
            );
            return None;
        };
        let decoded = self.given.decoded;
        let Some(given) = decoded.iter().find(|given| given.name == decode.schema) else {
            self.refuse(place, Construct::PayloadRecords(decode.schema.clone()));
            return None;
        };
        let what = format!("the records a payload reads as `{}`", decode.schema);
        let terms = self.explored_terms(&record, given, &what);
        self.values
            .bounds
            .push(format!("{what} the exploration names ({})", terms.len()));
        let mut zeros = BTreeMap::new();
        for (name, _) in &call.result_fields {
            if name == OUTCOME_FIELD || name.as_str() == decode.field {
                continue;
            }
            let Some((_, held)) = completion.iter().find(|(field, _)| field == name) else {
                self.refuse(
                    place,
                    Construct::SeamCall(format!(
                        "its completion `{done_event}` carries no field `{name}` of the \
                         host's result"
                    )),
                );
                return None;
            };
            zeros.insert(name.clone(), held.start());
        }
        let (key_type, key) = match reader.result_field(&call.operation, decode.field) {
            Ok(field) => field,
            Err(why) => {
                self.refuse(place, Construct::SeamCall(why.to_string()));
                return None;
            }
        };
        let readings: Vec<String> = std::iter::once("Absent".to_string())
            .chain(terms.iter().map(|term| format!("Present({term})")))
            .collect();
        let read = format!(
            "o.result.{OUTCOME_FIELD} = {} /\\ o.result.{}",
            tla_string(host.standard.success),
            decode.answered
        );
        let ty = Held::Optional(Box::new(record)).snowcat();
        Some(PayloadReading {
            graph,
            field: decode.field,
            failed: format!("({read}) /\\ o.{DECODED_FIELD} = Absent"),
            read,
            pair: format!("<<{key_type}, {ty}>>"),
            ty,
            set: format!("{{{}}}", readings.join(", ")),
            key,
            zeros,
        })
    }

    /// The tables `Invokers`, `ServicesStart` and `Services` and the
    /// operator `Invoke`, each named after `prefix`, typed where the
    /// module's role writes types, with what they read: the definitions the
    /// translations of the seams' contracts read, and each call's operators.
    /// The constants they read are the assumptions module's: the tables note
    /// whether the calls explore integers (`seam_integers`).
    /// The type of `services` is kept for the module's aliases. A document
    /// that calls no seam, and an observer, which invokes nothing
    /// ([`Self::whole_document`]), give the forms of no call.
    pub(super) fn seam_calls(&mut self, prefix: &str) -> String {
        let typed = self.role == Role::Machine;
        let mut sites = if typed { self.seam_sites() } else { Vec::new() };
        if sites.is_empty() {
            let mut text = String::from("\\* The document calls no seam.\n");
            text.push_str(&definition(
                typed,
                "Set(Str)",
                &format!("{prefix}Invokers"),
                &self.invokers_set(&[]),
            ));
            text.push_str(&definition(
                typed,
                "Set($services)",
                &format!("{prefix}ServicesStart"),
                "{[v \\in {} |-> 0]}",
            ));
            text.push_str(&definition(
                typed,
                "Set($services)",
                &format!("{prefix}Services"),
                "{[v \\in {} |-> 0]}",
            ));
            // docs/adr/0214, the amendment of 2026-12-09, S20: a state that
            // starts a child the model composes answers nothing of its own;
            // the composition starts the child.
            let answers = if self.children.is_empty() {
                "{}"
            } else {
                "{NoAnswer(sv)}"
            };
            text.push_str(&definition(
                typed,
                "(Str, $data, $event, $fconf, $services) => Set($fanswer)",
                &format!("{prefix}Invoke(state, data, event, conf, sv)"),
                answers,
            ));
            return text;
        }
        let model = self.model;
        // The seams a host feature's invocation is the call of, by the alias
        // the model holds each under, beside those the document imports.
        let hosted = self.host_seams(&mut sites);
        let seam_of = |alias: &str| {
            model
                .imported_seams
                .get(alias)
                .or_else(|| hosted.get(alias))
        };
        // The enumerations of each seam called, by the aliases the seam reads
        // them by, which its reader borrows.
        let mut vocabularies: BTreeMap<&str, BTreeMap<String, Enumeration>> = BTreeMap::new();
        for site in &sites {
            if let Some(imported) = seam_of(site.call.alias.as_str()) {
                vocabularies
                    .entry(imported.alias.as_str())
                    .or_insert_with(|| {
                        imported
                            .enums
                            .iter()
                            .map(|(alias, held)| {
                                (alias.clone(), Enumeration::of(held.model.clone()))
                            })
                            .collect()
                    });
            }
        }
        let mut called: BTreeMap<&str, Called<'_>> = BTreeMap::new();
        for (alias, enums) in &vocabularies {
            let Some(imported) = seam_of(alias) else {
                continue;
            };
            let seam_prefix = format!("{prefix}Seam{}", to_pascal_case(alias.to_string()));
            match CallReader::new(&imported.seam, enums, &imported.records, &seam_prefix) {
                Ok(reader) => {
                    let memo = reader.has_functions();
                    let typed = if reader.has_state() || reader.has_world() || memo {
                        reader.record_type().and_then(|record| {
                            reader.move_type().map(|moves| (Some(record), moves))
                        })
                    } else {
                        Ok((None, None))
                    };
                    let (record, moves) = match typed {
                        Ok(typed) => typed,
                        Err(why) => {
                            self.refuse(
                                format!("the seam `{alias}`"),
                                Construct::SeamCall(why.to_string()),
                            );
                            continue;
                        }
                    };
                    let parts = [("state", reader.has_state()), ("world", reader.has_world())]
                        .into_iter()
                        .filter_map(|(part, held)| held.then_some(part))
                        .collect();
                    called.insert(
                        *alias,
                        Called {
                            reader,
                            prefix: seam_prefix,
                            record,
                            parts,
                            moves,
                            memo,
                        },
                    );
                }
                Err(why) => self.refuse(
                    format!("the seam `{alias}`"),
                    Construct::SeamCall(why.to_string()),
                ),
            }
        }
        let mut operators = String::new();
        let mut after_arms: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut invokers: Vec<String> = Vec::new();
        let mut graphs: BTreeMap<String, PayloadGraph> = BTreeMap::new();
        let mut awaiting: Vec<String> = Vec::new();
        for (k, site) in sites.iter().enumerate() {
            if site.call.waits {
                awaiting.push(site.id.to_string());
            }
            let base = format!("{prefix}Invoke{}", k + 1);
            if let Some(text) = self.site_text(site, &base, &mut called, &mut graphs) {
                operators.push_str(&text);
            }
            after_arms.entry(site.state).or_default().push(base);
            if !invokers.iter().any(|state| state == site.state) {
                invokers.push(site.state.to_string());
            }
        }

        let mut seams = String::new();
        let mut services = Vec::new();
        let mut starts = Vec::new();
        let mut every = Vec::new();
        for (alias, seam) in &mut called {
            // A standard seam a host feature's invocation is the call of is no
            // import of the document's (`Self::host_seams`).
            let named = if model.imported_seams.contains_key(*alias) {
                "imported"
            } else {
                "held for the host features it states"
            };
            seams.push_str(&format!(
                "\\* The seam `{}`, {named} as `{alias}`: what its contract reads.\n",
                seam.reader.name()
            ));
            // Its states and the states it starts in are read first: what
            // they define is among the definitions written before them.
            let held = match &seam.record {
                Some(record) => match held_sets(&mut seam.reader, seam.memo) {
                    Ok((states, start, moves)) => Some((record.clone(), states, start, moves)),
                    Err(why) => {
                        self.refuse(
                            format!("the seam `{alias}`"),
                            Construct::SeamCall(why.to_string()),
                        );
                        continue;
                    }
                },
                None => None,
            };
            for (ty, written) in seam.reader.definitions() {
                seams.push_str(&format!("\\* @type: {ty};\n{written}\n\n"));
            }
            let Some((record, states, start, moves)) = held else {
                continue;
            };
            seams.push_str(&format!(
                "\\* Its states, and the states it starts in.\n\
                 \\* @type: Set({record});\n{prefix}States == {states}\n\n\
                 \\* @type: Set({record});\n{prefix}Starts == {start}\n\n",
                prefix = seam.prefix
            ));
            if let (Some(set), Some(ty)) = (moves, &seam.moves) {
                seams.push_str(&format!(
                    "\\* The records of its abstract state and its world state an outcome of a\n\
                     \\* call leaves, beside the graphs of its functions.\n\
                     \\* @type: Set({ty});\n{prefix}Moves == {set}\n\n",
                    prefix = seam.prefix
                ));
            }
            services.push(format!("{alias}: {record}"));
            starts.push(format!("{alias}: {}Starts", seam.prefix));
            every.push(format!("{alias}: {}States", seam.prefix));
        }
        // The graph of each reading of payloads as a record: empty as the
        // session starts, and any set of pairs of bytes and a reading that
        // holds one reading of each bytes.
        for (graph, held) in &graphs {
            let keys: Vec<&str> = held.keys.iter().map(String::as_str).collect();
            services.push(format!("{graph}: Set({})", held.pair));
            starts.push(format!("{graph}: {{{{}}}}"));
            every.push(format!(
                "{graph}: {{g \\in SUBSET (({}) \\X {}) : \\A x, y \\in g : x[1] = y[1] => \
                 x[2] = y[2]}}",
                keys.join(" \\cup "),
                held.readings
            ));
        }
        // The constants the calls read, SeamsKeepContracts and the integers
        // they explore, are the assumptions module's (docs/adr/0156, D4).
        self.values.seam_integers = called.values().any(|seam| seam.reader.explores_integers());
        self.values.seam_bytes = called.values().any(|seam| seam.reader.explores_bytes());
        let mut text = seams;
        text.push_str(&operators);
        self.services = if services.is_empty() {
            NO_SERVICES.to_string()
        } else {
            format!("{{{}}}", services.join(", "))
        };
        let answers = "Set($fanswer)";
        let mut arms: Vec<(String, String)> = Vec::new();
        for state in &invokers {
            let mut chained = "acc".to_string();
            for base in after_arms.get(state.as_str()).into_iter().flatten() {
                chained = format!("{base}After({chained}, data, event, conf)");
            }
            arms.push((format!("state = {}", tla_string(state)), chained));
        }
        arms.push(("OTHER".to_string(), "acc".to_string()));
        text.push_str(
            "\\* The calls of the state `state`, in document order, each from the answers\n\
             \\* of the calls before it (AppendixD.tla's Invoked).\n",
        );
        text.push_str(&definition(
            typed,
            &format!("(Str, {answers}, $data, $event, $fconf) => {answers}"),
            &format!("{prefix}InvokeAfter(state, acc, data, event, conf)"),
            &case_text(&arms),
        ));
        text.push_str(&definition(
            typed,
            "Set(Str)",
            &format!("{prefix}Invokers"),
            &self.invokers_set(&invokers),
        ));
        let start = if starts.is_empty() {
            "{[v \\in {} |-> 0]}".to_string()
        } else {
            format!("[{}]", starts.join(", "))
        };
        text.push_str(&definition(
            typed,
            "Set($services)",
            &format!("{prefix}ServicesStart"),
            &start,
        ));
        let every = if every.is_empty() {
            "{[v \\in {} |-> 0]}".to_string()
        } else {
            format!("[{}]", every.join(", "))
        };
        text.push_str(
            "\\* Every state the seams the document calls may be in, which the type\n\
             \\* invariant holds services to.\n",
        );
        text.push_str(&definition(
            typed,
            "Set($services)",
            &format!("{prefix}Services"),
            &every,
        ));
        text.push_str(&definition(
            typed,
            &format!("(Str, $data, $event, $fconf, $services) => {answers}"),
            &format!("{prefix}Invoke(state, data, event, conf, sv)"),
            &format!("{prefix}InvokeAfter(state, {{NoAnswer(sv)}}, data, event, conf)"),
        ));
        self.values.invokers = invokers;
        self.values.awaiting = awaiting;
        text
    }

    /// The set `Invokers` holds: each state of `seams`, which call a seam,
    /// and each state that starts a child the model composes (docs/adr/0214,
    /// the amendment of 2026-12-09, S20), in the tables' order.
    fn invokers_set(&self, seams: &[String]) -> String {
        let quoted: Vec<String> = self
            .values
            .order
            .iter()
            .filter(|state| {
                seams.contains(state) || self.children.iter().any(|child| child.state == **state)
            })
            .map(|state| tla_string(state))
            .collect();
        format!("{{{}}}", quoted.join(", "))
    }

    /// The operators of the call `site`, each named after `base`, or none
    /// where a part of it is refused.
    fn site_text(
        &mut self,
        site: &Site<'m>,
        base: &str,
        called: &mut BTreeMap<&str, Called<'_>>,
        graphs: &mut BTreeMap<String, PayloadGraph>,
    ) -> Option<String> {
        let model = self.model;
        let place = format!("the <invoke> `{}` of state `{}`", site.id, site.state);
        let call: &SeamCallInvoke = &site.call;
        // docs/adr/0243, D6: whether such a call starts is whether the session
        // took an entry of the journal, which no variable of the model holds.
        if let Some(journal) = &call.made_for {
            self.refuse(
                place.as_str(),
                Construct::SeamCall(format!(
                    "it is made for the entry of the journal `{journal}` the session took last \
                     (`sce:for`), and the model holds no position of a journal, so it cannot say \
                     whether the call starts"
                )),
            );
            return None;
        }
        let Some(seam) = called.get_mut(call.alias.as_str()) else {
            // The seam's own refusal names it.
            return None;
        };
        let scope = &model.imported_type_scope;
        let mut values: Vec<(String, Computation)> = Vec::with_capacity(call.params.len());
        let mut types: Vec<String> = Vec::with_capacity(call.params.len());
        let mut whole = true;
        // The cursor of a pull is the platform's, put in the request where the
        // call starts (docs/adr/0243, D2): no `<param>` gives it, and the model
        // of the call holds no value of it (`CallReader::call`).
        let pulls = call.observes.is_some();
        for (name, ty) in call
            .params
            .iter()
            .filter(|(name, _)| !(pulls && name == crate::forge::seam::PULL_CURSOR))
        {
            let Some(param) = site.params.iter().find(|param| param.name == *name) else {
                self.refuse(
                    place.as_str(),
                    Construct::SeamCall(format!("the parameter `{name}` is given no value")),
                );
                whole = false;
                continue;
            };
            let Some(held) = modelled(static_terms::held(ty, scope)) else {
                self.refuse(
                    place.as_str(),
                    Construct::SeamCall(format!(
                        "the parameter `{name}` is of a type the model holds no value of"
                    )),
                );
                whole = false;
                continue;
            };
            let text = if param.expr.trim().is_empty() {
                param.location.as_str()
            } else {
                param.expr.as_str()
            };
            // A list is given by the name of the list variable that holds it
            // whole, which no expression reads as a value, of a kind that
            // fits the parameter's (`crate::forge::seam_call::named_argument`):
            // its elements alike and its bound no larger (docs/adr/0086,
            // section 5.1), so the call takes the variable's value as it is.
            // Validation refuses any other argument where the call is
            // written; the model refuses one of a document it reads unread.
            if let Held::List { bound, .. } = &held {
                let named = text.trim();
                let fits = self
                    .statics
                    .as_ref()
                    .and_then(|statics| statics.held.get(named))
                    .is_some_and(|kind| {
                        matches!(kind, Held::List { bound: of, .. } if of <= bound)
                            && of_one_form(kind, &held)
                    });
                if fits {
                    types.push(format!("{name}: {}", held.snowcat()));
                    values.push((name.clone(), Computation::Data(named.to_string())));
                } else {
                    self.refuse(
                        place.as_str(),
                        expression_refusal(
                            text,
                            format!(
                                "gives the parameter `{name}` no list variable that fits its {}",
                                held.word()
                            ),
                        ),
                    );
                    whole = false;
                }
                continue;
            }
            let Some(got) = self.computed(&place, text, None, held.inferred()) else {
                whole = false;
                continue;
            };
            match fitted(&held, &got) {
                Some(value) => {
                    types.push(format!("{name}: {}", held.snowcat()));
                    values.push((name.clone(), value));
                }
                None => {
                    self.refuse(
                        place.as_str(),
                        expression_refusal(
                            text,
                            format!(
                                "gives the parameter `{name}` a value that is no {}",
                                held.word()
                            ),
                        ),
                    );
                    whole = false;
                }
            }
        }
        // A result is a value the model holds, or the record of the fields of
        // the record the operation answers, which the completion carries one
        // by one (docs/adr/0170, the amendment of 2026-12-07). The record a
        // host feature's seam answers is read in the seam's own scope, since
        // the statechart imports none of its enumerations: the completion
        // carries the record of the host's result, which the outcome is
        // written into (`Self::host_completion`).
        let result_type = match (&site.host, &call.result_type) {
            (Some(_), _) => match seam.reader.result_type(&call.operation) {
                Ok(ty) => Some(ty),
                Err(why) => {
                    self.refuse(place.as_str(), Construct::SeamCall(why.to_string()));
                    return None;
                }
            },
            (None, Some(ty)) => modelled(static_terms::held(ty, scope)).map(|held| held.snowcat()),
            (None, None) if !call.result_fields.is_empty() => call
                .result_fields
                .iter()
                .map(|(name, ty)| {
                    modelled(static_terms::held(ty, scope))
                        .filter(|_| is_tla_identifier(name))
                        .map(|held| (name.clone(), held))
                })
                .collect::<Option<Vec<_>>>()
                .map(|fields| record_type(&fields)),
            (None, None) => None,
        };
        let Some(result_type) = result_type else {
            self.refuse(
                place.as_str(),
                Construct::SeamCall("its result is of a type the model holds no value of".into()),
            );
            return None;
        };
        let done_event = format!("done.invoke.{}", site.id);
        // The fields the completion carries: `result`, or each field of the
        // record the operation answers, which is then the completion's data;
        // of a host feature's, the host's result, `error` in place of the
        // outcome.
        let mut carries: Vec<&str> = match (&site.host, &call.result_type) {
            (Some(_), _) => std::iter::once(ERROR_FIELD)
                .chain(
                    call.result_fields
                        .iter()
                        .map(|(name, _)| name.as_str())
                        .filter(|name| *name != OUTCOME_FIELD),
                )
                .collect(),
            (None, Some(_)) => vec![RESULT_FIELD],
            (None, None) => call
                .result_fields
                .iter()
                .map(|(name, _)| name.as_str())
                .collect(),
        };
        carries.sort_unstable();
        let mut reading = None;
        let done = if model.events.contains(&done_event) {
            // Why the completion carries no such record, where a field of its
            // schema has no form.
            let payload = self
                .statics
                .as_ref()
                .and_then(|statics| statics.payloads.get(&done_event));
            let uncarried = match payload {
                Some(Ok(fields)) => {
                    let mut named: Vec<&str> =
                        fields.iter().map(|(field, _)| field.as_str()).collect();
                    named.sort_unstable();
                    (named != carries).then(String::new)
                }
                Some(Err(left_out)) => Some(format!(
                    ", whose field {}",
                    static_terms::left_out_field(left_out)
                )),
                None => Some(String::new()),
            };
            if let Some(field) = uncarried {
                self.refuse(
                    place.as_str(),
                    Construct::SeamCall(format!(
                        "its completion `{done_event}` carries no record of its result the \
                         model holds{field}"
                    )),
                );
                return None;
            }
            self.named_event(&place, &done_event);
            // A completion that carries what the bytes of the host's result
            // read as (item 9 of the amendment of 2026-12-09).
            if let Some(host) = site.host.as_ref().filter(|host| host.decode.is_some()) {
                reading = Some(self.payload_reading(
                    &place,
                    &done_event,
                    call,
                    host,
                    &mut seam.reader,
                )?);
            }
            let data = match (&site.host, &call.result_type) {
                (Some(host), _) => self.host_completion(call, host, reading.as_ref()),
                (None, Some(_)) => format!("[{RESULT_FIELD} |-> o.result]"),
                (None, None) => "o.result".to_string(),
            };
            // docs/adr/0214, the amendment of 2026-12-09, S14: an answer of
            // the platform's carries no origin.
            Some(format!(
                "Variant({}, {})",
                tla_string(&event_tag(&done_event)),
                self.carriage.value(&data, NO_ORIGIN)
            ))
        } else {
            None
        };
        // A host runs the feature with no checked caller: no clause of the
        // contract is checked at the call, and no breach is an outcome.
        let contract_event = match site.host {
            Some(_) => None,
            None => self.declared_event(&place, CONTRACT_EVENT),
        };
        if !whole {
            return None;
        }
        let args = if values.is_empty() {
            None
        } else {
            let printed: Vec<Printed> = values
                .iter()
                .map(|(_, value)| self.print(value, "data"))
                .collect();
            let names: Vec<&String> = values.iter().map(|(name, _)| name).collect();
            let record = Printer::new(&self.prefix, &mut self.fresh).sequence(printed, |written| {
                let fields: Vec<String> = names
                    .iter()
                    .zip(written)
                    .map(|(name, value)| format!("{name} |-> {value}"))
                    .collect();
                Printed::value(format!("[{}]", fields.join(", ")))
            });
            Some((format!("{{{}}}", types.join(", ")), record))
        };
        let before = format!("sv.{}", call.alias);
        let places = CallPlaces {
            args: "p",
            before: &before,
            after: "o.after",
            result: "o.result",
            applied: "o.applied",
        };
        let mut contract = match seam.reader.call(&call.operation, places) {
            Ok(contract) => contract,
            Err(why) => {
                self.refuse(place.as_str(), Construct::SeamCall(why.to_string()));
                return None;
            }
        };
        // A host feature's call is the seam's contract read as the host's
        // promise: each precondition the chart's obligation and each
        // postcondition the guarantee, none checked where the call is made.
        if site.host.is_some() {
            for clause in contract
                .requires
                .iter_mut()
                .chain(contract.ensures.iter_mut())
            {
                clause.checked = false;
            }
        }
        let mut tags = vec![(DONE, done)];
        if contract.ensures.iter().any(|clause| clause.checked) {
            tags.push((BREACH, contract_event.clone()));
        }
        if call.within_us.is_some() {
            tags.push((LATE, self.declared_event(&place, TIMEOUT_EVENT)));
        }
        let errors = self.errors();
        // The refusal of a host feature (docs/SCE_HOST_FEATURES.md, section
        // 1) is the outcome of its name: the engine raises error.execution
        // and the host delivers no completion.
        let refusal = site
            .host
            .as_ref()
            .filter(|host| host.variants.iter().any(|variant| variant == REFUSAL_CODE))
            .map(|_| HostRefusal {
                test: format!("o.result.{OUTCOME_FIELD} = {}", tla_string(REFUSAL_CODE)),
                raises: errors.clone(),
            });
        let head = match &site.host {
            Some(host) => format!(
                "\\* The invocation `{}` of the host feature `{}` in the state `{}`, the call\n\
                 \\* of `{}` of the standard seam `{}` (docs/adr/0170, the amendment of\n\
                 \\* 2026-12-09): every outcome the seam's contract allows.\n",
                site.id, host.standard.invoke_type, site.state, call.operation, host.standard.seam
            ),
            None if pulls => format!(
                "\\* The call `{}` of `{}.{}` in the state `{}`, which pulls into the observed\n\
                 \\* stream `{}` (docs/adr/0243, D2): every outcome of the operation, its\n\
                 \\* completion held with the state; the page it appends is the stream's.\n",
                site.id,
                call.alias,
                call.operation,
                site.state,
                call.observes.as_deref().unwrap_or_default()
            ),
            None if call.waits => format!(
                "\\* The call `{}` of `{}.{}` in the state `{}`, which waits (docs/adr/0243,\n\
                 \\* D1): every outcome of the operation, its completion held with the state.\n",
                site.id, call.alias, call.operation, site.state
            ),
            None => format!(
                "\\* The call `{}` of `{}.{}` in the state `{}` (docs/adr/0170, the\n\
                 \\* amendment in order step 8, items 2 and 3): every outcome of the operation.\n",
                site.id, call.alias, call.operation, site.state
            ),
        };
        let stateful = seam.record.as_ref().map(|_| call.alias.as_str());
        // An outcome leaves the abstract state and the world state: the
        // seam's states where it holds no graph of a function, and otherwise
        // the records of those parts alone, the graphs extended apart.
        let after = seam.moves.as_ref().map(|ty| {
            let set = if seam.memo { "Moves" } else { "States" };
            (ty.clone(), format!("{}{set}", seam.prefix))
        });
        if let Some(reading) = &reading {
            graphs
                .entry(reading.graph.clone())
                .or_insert_with(|| PayloadGraph {
                    pair: reading.pair.clone(),
                    keys: BTreeSet::new(),
                    readings: reading.set.clone(),
                })
                .keys
                .insert(reading.key.clone());
        }
        Some(call_text(&CallText {
            base,
            head,
            stateful,
            parts: &seam.parts,
            after,
            memo: seam.memo,
            args,
            result_type,
            contract,
            tags,
            breach: contract_event,
            errors,
            refusal,
            reading: reading.as_ref(),
            waits: call.waits.then(|| tla_string(site.state)),
        }))
    }

    /// The event `name` as the external queue holds it where the machine
    /// declares it, its name put among the names of the table; none where it
    /// does not, as the runtime drops an event the machine does not declare.
    fn declared_event(&mut self, place: &str, name: &str) -> Option<String> {
        if self.model.events.contains(name) {
            self.named_event(place, name);
            // The data of an answer is the seam's: the tables of the normal
            // forms know no text of it.
            self.forms.foreign.insert(name.to_string(), ANSWERED_DATA);
            Some(self.carriage.event(name))
        } else {
            None
        }
    }
}

/// The kind a parameter or a result of a seam's call is of, where a call's
/// model holds a value of it: none for a type the model holds no form of, for
/// a map or a set, and for a list of a collection or a collection inside a
/// record, which no call of a seam explores a value of. A list of a count of
/// a value that holds none is the argument the chart gives by the list
/// variable's name, which no outcome explores (docs/adr/0212, the order of
/// work, step 6).
fn modelled(held: Result<Held, static_terms::Unheld>) -> Option<Held> {
    held.ok().filter(|held| match held {
        Held::List { elem, .. } => elem.collection().is_none(),
        other => other.collection().is_none(),
    })
}

/// The sets of the states of the seam `reader` reads and of the states it
/// starts in, and, where it holds the graph of a function of its world
/// (`memo`), of the records of its abstract state and world state an outcome
/// of a call leaves, none where it has neither.
fn held_sets(
    reader: &mut CallReader<'_>,
    memo: bool,
) -> Result<(String, String, Option<String>), ForgeError> {
    let states = reader.states()?;
    let start = reader.starts()?;
    let moves = if memo { reader.moves()? } else { None };
    Ok((states, start, moves))
}

/// `name` defined as `value` after its type where `typed` says so.
fn definition(typed: bool, ty: &str, name: &str, value: &str) -> String {
    let annotation = if typed {
        format!("\\* @type: {ty};\n")
    } else {
        String::new()
    };
    let space = if value.starts_with('\n') { "" } else { " " };
    format!("{annotation}{name} =={space}{value}\n\n")
}

/// `clauses`, each in parentheses, as one conjunction, `TRUE` of none.
fn conjunction<'c>(clauses: impl IntoIterator<Item = &'c str>) -> String {
    let parts: Vec<String> = clauses
        .into_iter()
        .map(|text| format!("({text})"))
        .collect();
    if parts.is_empty() {
        "TRUE".to_string()
    } else {
        parts.join(" /\\ ")
    }
}

/// The texts of `clauses` the call checks, where `checked` says so, or does
/// not.
fn checked_texts(clauses: &[CallClause], checked: bool) -> Vec<&str> {
    clauses
        .iter()
        .filter(|clause| clause.checked == checked)
        .map(|clause| clause.text.as_str())
        .collect()
}

/// An operator's body of the conjuncts `lines`: one on the definition's own
/// line, several each on a line of its own, `TRUE` of none.
fn conjuncts(lines: &[String]) -> String {
    match lines {
        [] => "TRUE".to_string(),
        [one] => one.clone(),
        many => many
            .iter()
            .map(|line| format!("\n    /\\ {line}"))
            .collect(),
    }
}

/// The operators of one call: its outcomes, the preconditions it does not
/// check and those it does, what an outcome keeps, the answer of an outcome,
/// the answers of the call from the answers of the calls before it, and the
/// call with its arguments computed.
fn call_text(call: &CallText<'_>) -> String {
    let base = call.base;
    let (p, p_type) = match &call.args {
        Some((ty, _)) => (", p", format!(", {ty}")),
        None => ("", String::new()),
    };
    let tags: Vec<String> = call.tags.iter().map(|(tag, _)| tla_string(tag)).collect();
    let mut outcome_fields = vec![
        "tag: Str".to_string(),
        format!("result: {}", call.result_type),
    ];
    let mut outcome_sets = vec![
        format!("tag: {{{}}}", tags.join(", ")),
        format!("result: {}", call.contract.results),
    ];
    if let Some((ty, set)) = &call.after {
        outcome_fields.push(format!("after: {ty}"));
        outcome_sets.push(format!("after: {set}"));
    }
    // The answer of each application of a function of the world the
    // postconditions make, chosen with the outcome.
    let applications = &call.contract.applications;
    if !applications.is_empty() {
        let typed: Vec<String> = applications
            .iter()
            .enumerate()
            .map(|(k, applied)| format!("a{}: {}", k + 1, applied.ty))
            .collect();
        let sets: Vec<String> = applications
            .iter()
            .enumerate()
            .map(|(k, applied)| format!("a{}: {}", k + 1, applied.domain))
            .collect();
        outcome_fields.push(format!("applied: {{{}}}", typed.join(", ")));
        outcome_sets.push(format!("applied: [{}]", sets.join(", ")));
    }
    // What the bytes of a host's result read as, chosen with the outcome.
    if let Some(reading) = call.reading {
        outcome_fields.push(format!("{DECODED_FIELD}: {}", reading.ty));
        outcome_sets.push(format!("{DECODED_FIELD}: {}", reading.set));
    }
    let outcome = format!("{{{}}}", outcome_fields.join(", "));
    let mut text = call.head.clone();
    text.push_str(&definition(
        true,
        &format!("Set({outcome})"),
        &format!("{base}Outcomes"),
        &format!("[{}]", outcome_sets.join(", ")),
    ));

    let requires = &call.contract.requires;
    text.push_str("\\* Its preconditions the call does not check: the chart's obligation.\n");
    text.push_str(&definition(
        true,
        &format!("($services{p_type}) => Bool"),
        &format!("{base}Kept(sv{p})"),
        &conjunction(checked_texts(requires, false)),
    ));
    let checks = !checked_texts(requires, true).is_empty();
    if checks {
        text.push_str(
            "\\* Its preconditions the call checks, and refuses where one does not hold.\n",
        );
        text.push_str(&definition(
            true,
            &format!("($services{p_type}) => Bool"),
            &format!("{base}Checked(sv{p})"),
            &conjunction(checked_texts(requires, true)),
        ));
    }

    let ensures = &call.contract.ensures;
    let mut guaranteed: Vec<&str> = call.contract.frame.iter().map(String::as_str).collect();
    guaranteed.extend(ensures.iter().map(|clause| clause.text.as_str()));
    let mut ran = Vec::new();
    // A function of the world answers alike for equal arguments: an
    // application agrees with each answer the graph holds and with each other
    // application of the same function in the call, whether or not the seam
    // keeps its contracts.
    if let Some(alias) = call.stateful {
        for (k, applied) in applications.iter().enumerate() {
            ran.push(format!(
                "\\A q \\in sv.{alias}.functions.{} : q[1] = {} => q[2] = o.applied.a{}",
                applied.function,
                applied.args,
                k + 1
            ));
            for (j, other) in applications
                .iter()
                .enumerate()
                .skip(k + 1)
                .filter(|(_, other)| other.function == applied.function)
            {
                ran.push(format!(
                    "{} = {} => o.applied.a{} = o.applied.a{}",
                    applied.args,
                    other.args,
                    k + 1,
                    j + 1
                ));
            }
        }
    }
    // The reading of bytes is a function of them: an outcome whose bytes
    // are read agrees with each reading the graph holds of the same bytes,
    // and one whose bytes are not reads none.
    if let Some(reading) = call.reading {
        ran.push(format!(
            "({}) => \\A q \\in sv.{} : q[1] = o.result.{} => q[2] = o.{DECODED_FIELD}",
            reading.read, reading.graph, reading.field
        ));
        ran.push(format!("~({}) => o.{DECODED_FIELD} = Absent", reading.read));
    }
    if !guaranteed.is_empty() {
        ran.push(format!(
            "({SEAMS_KEEP_CONTRACTS} /\\ {base}Kept(sv{p})) => {}",
            conjunction(guaranteed)
        ));
    }
    let answered_checks = checked_texts(ensures, true);
    if !answered_checks.is_empty() {
        let held = conjunction(answered_checks);
        for (tag, _) in &call.tags {
            match *tag {
                DONE => ran.push(format!("o.tag = {} => {held}", tla_string(DONE))),
                BREACH => ran.push(format!("o.tag = {} => ~({held})", tla_string(BREACH))),
                _ => {}
            }
        }
    }
    text.push_str(
        "\\* An outcome the seam may give: within the frame each operation declares and\n\
         \\* keeping them under the seam's guarantee where the chart kept the\n\
         \\* preconditions; keeping those the call checks where it answers the result,\n\
         \\* and breaking one where it answers their breach.\n",
    );
    text.push_str(&definition(
        true,
        &format!("($services{p_type}, {outcome}) => Bool"),
        &format!("{base}Ran(sv{p}, o)"),
        &conjuncts(&ran),
    ));

    let event_of = |event: &Option<String>| match event {
        Some(event) => format!("<<{event}>>"),
        None => "<<>>".to_string(),
    };
    let extq = match call.tags.as_slice() {
        [(_, event)] => event_of(event),
        many => {
            let mut arms: Vec<String> = Vec::with_capacity(many.len());
            let last = many.len() - 1;
            for (at, (tag, event)) in many.iter().enumerate() {
                let test = if at == last {
                    "OTHER".to_string()
                } else {
                    format!("o.tag = {}", tla_string(tag))
                };
                arms.push(format!("{test} -> {}", event_of(event)));
            }
            format!("(CASE {})", arms.join("\n                  [] "))
        }
    };
    let mut updates: Vec<String> = match call.stateful {
        Some(alias) if !call.memo => vec![format!("!.{alias} = o.after")],
        // The parts the outcome leaves, and each graph extended by the
        // answers of the applications of its function.
        Some(alias) => {
            let mut updates: Vec<String> = call
                .parts
                .iter()
                .map(|part| format!("!.{alias}.{part} = o.after.{part}"))
                .collect();
            let mut extended: Vec<&str> = Vec::new();
            for applied in applications {
                if extended.contains(&applied.function.as_str()) {
                    continue;
                }
                extended.push(&applied.function);
                let pairs: Vec<String> = applications
                    .iter()
                    .enumerate()
                    .filter(|(_, other)| other.function == applied.function)
                    .map(|(k, other)| format!("<<{}, o.applied.a{}>>", other.args, k + 1))
                    .collect();
                updates.push(format!(
                    "!.{alias}.functions.{} = @ \\cup {{{}}}",
                    applied.function,
                    pairs.join(", ")
                ));
            }
            updates
        }
        None => Vec::new(),
    };
    // The graph of the reading extended by the reading of the bytes, where
    // the outcome reads them.
    if let Some(reading) = call.reading {
        updates.push(format!(
            "!.{} = IF {} THEN @ \\cup {{<<o.result.{}, o.{DECODED_FIELD}>>}} ELSE @",
            reading.graph, reading.read, reading.field
        ));
    }
    let services = if updates.is_empty() {
        "sv".to_string()
    } else {
        format!("[sv EXCEPT {}]", updates.join(", "))
    };
    let (intq, extq) = match &call.refusal {
        Some(refusal) => (
            format!("IF {} THEN {} ELSE <<>>", refusal.test, refusal.raises),
            format!("IF {} THEN <<>> ELSE {extq}", refusal.test),
        ),
        None => ("<<>>".to_string(), extq),
    };
    // The events of an outcome of a call that waits are its completion, held
    // with the state that made the call until a step of the environment puts
    // it on the external queue (AppendixD.tla's Complete); the seam is left
    // in the state the outcome leaves it in at the start.
    let (extq, wait) = match &call.waits {
        Some(state) => (
            "<<>>".to_string(),
            format!("<<[state |-> {state},\n                events |-> {extq}]>>"),
        ),
        None => (extq, "<<>>".to_string()),
    };
    text.push_str(if call.waits.is_some() {
        "\\* The answer of an outcome: its event held as the completion of the call,\n\
         \\* as the runtime delivers it after the start, and the seam in the state the\n\
         \\* outcome leaves it in.\n"
    } else {
        "\\* The answer of an outcome: its event on the external queue, as the runtime\n\
         \\* delivers it, and the seam in the state the outcome leaves it in.\n"
    });
    text.push_str(&definition(
        true,
        &format!("($services{p_type}, {outcome}) => $fanswer"),
        &format!("{base}Answer(sv{p}, o)"),
        &format!(
            "\n    [intq |-> {intq},\n     extq |-> {extq},\n     wait |-> {wait},\n     \
             services |-> {services},\n     kept |-> {base}Kept(sv{p}),\n     cut |-> FALSE]"
        ),
    ));

    let checked = |of: &str| {
        if checks {
            format!("{base}Checked({of}.services{p}) /\\ ")
        } else {
            String::new()
        }
    };
    let mut called = format!(
        "\n    {{AnswerAfter(q[1], {base}Answer(q[1].services{p}, q[2])) :\n        \
         q \\in {{r \\in acc \\X {base}Outcomes : {}{base}Ran(r[1].services{p}, r[2])}}}}",
        checked("r[1]")
    );
    if checks {
        called.push_str(&format!(
            "\n    \\cup {{AnswerAfter(a, [intq |-> <<>>, extq |-> {}, wait |-> <<>>,\n                         \
             services |-> a.services, kept |-> FALSE, cut |-> FALSE]) :\n        \
             a \\in {{b \\in acc : ~{base}Checked(b.services{p})}}}}",
            event_of(&call.breach)
        ));
    }
    text.push_str(
        "\\* The answers of the call from the answers acc of the calls before it: an\n\
         \\* outcome of each, or the refusal of a precondition the call checks.\n",
    );
    text.push_str(&definition(
        true,
        &format!("(Set($fanswer){p_type}) => Set($fanswer)"),
        &format!("{base}Called(acc{p})"),
        &called,
    ));

    let body = match &call.args {
        None => format!("{base}Called(acc)"),
        Some((_, args)) if !args.answer => format!("{base}Called(acc, {})", args.text),
        Some((_, args)) => {
            let name = format!("{base}Args");
            format!(
                "\n    LET {name} == {}\n    \
                 IN  IF IsOk({name}) THEN {base}Called(acc, ValueOf({name}))\n        \
                 ELSE {{AnswerAfter(a, [intq |-> IF IsFail({name}) THEN {} ELSE <<>>,\n                                \
                 extq |-> <<>>, wait |-> <<>>, services |-> a.services,\n                                \
                 kept |-> TRUE,\n                                \
                 cut |-> IsBeyond({name})]) : a \\in acc}}",
                args.text, call.errors
            )
        }
    };
    text.push_str(
        "\\* The call with its arguments computed: one that fails raises its error\n\
         \\* and calls nothing.\n",
    );
    text.push_str(&definition(
        true,
        "(Set($fanswer), $data, $event, $fconf) => Set($fanswer)",
        &format!("{base}After(acc, data, event, conf)"),
        &body,
    ));
    text
}
