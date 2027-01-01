// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The target of the static lowering that writes a test component's behaviour
//! as the program of a suite image (docs/adr/0242, D3): every expression as an
//! [`Instr`](crate::forge::expr::program_tree::Instr) and every statement as a
//! [`Stmt`](crate::forge::expr::program_tree::Stmt), in their text forms.
//!
//! The walk composes these texts as it composes the code of any other target, so
//! what it refuses for a target that holds no such construct it refuses here by
//! the construct's own name. A construct no instruction is written for yet is a
//! method this target leaves at its default.

use super::{
    Callee, Crossing, HeldPlace, ReceivedMessage, StaticCallee, StaticTarget, TurnSamplePlaces,
};
use crate::forge::expr::program_tree::quoted_text;
use crate::forge::expr::ExprTarget;
use crate::forge::model::{EntrySchema, EnumModel, SceType};
use crate::forge::types::InferredType;
use crate::test_component::redirect::RedirectStep;
use crate::test_component::snapshot::{SnapshotBranch, TemplateRef};
use crate::test_component::TestStatement;

/// The target of a suite image's program.
pub struct ProgramTarget;

impl StaticTarget for ProgramTarget {
    fn name(&self) -> &'static str {
        "suite image"
    }
    fn expr_target(&self) -> ExprTarget {
        ExprTarget::Program
    }
    fn callee(&self, _callee: &StaticCallee) -> Option<Callee> {
        None
    }
    fn turn_sample(&self) -> TurnSamplePlaces {
        TurnSamplePlaces {
            instant: "sceTurnInstant",
            inputs: "sceTurnInputs",
        }
    }
    fn field_name(&self, id: &str) -> String {
        id.to_string()
    }
    fn field_ref(&self, name: &str) -> String {
        format!("(field {})", quoted_text(name))
    }
    fn in_function(&self) -> &'static str {
        "sceIn"
    }
    fn scalar_type(&self, ty: &SceType) -> String {
        ty.as_attr().to_string()
    }
    fn scalar_view(&self, _ty: &SceType) -> Option<String> {
        None
    }
    fn record_type(&self, _machine: &str, alias: &str) -> String {
        alias.to_string()
    }
    // A record's type is a row of the image's type table, made from the model.
    fn record_def(
        &self,
        _ty: &str,
        _alias: &str,
        _schema: &EntrySchema,
        _enum_types: &std::collections::BTreeMap<String, String>,
    ) -> String {
        String::new()
    }
    fn record_field(&self, id: &str) -> String {
        id.to_string()
    }
    fn record_value(&self, _ty: &str, fields: &[(String, String)]) -> String {
        let members: Vec<String> = fields
            .iter()
            .map(|(field, value)| format!(" ({} {value})", quoted_text(field)))
            .collect();
        format!("(record{})", members.concat())
    }
    fn enum_type(&self, _machine: &str, alias: &str) -> Option<String> {
        Some(alias.to_string())
    }
    // The image holds one type for an enum, so a value crosses as it is.
    fn enum_crossing(
        &self,
        _ty: &str,
        _model: &EnumModel,
        value: &str,
        _crossing: Crossing,
    ) -> Option<String> {
        Some(value.to_string())
    }
    fn enum_number_symbols(&self, ty: &str, _model: &EnumModel) -> (String, String) {
        (format!("sceToNumber_{ty}"), format!("sceFromNumber_{ty}"))
    }
    fn list_type(&self, elem: &SceType) -> String {
        format!("list_{}", elem.as_attr())
    }
    fn list_view(&self, _elem: &SceType, _capacity: Option<u32>) -> Option<String> {
        None
    }
    fn record_list_type(&self, record: &str) -> String {
        format!("list_{record}")
    }
    fn record_list_view(&self, _record: &str, _capacity: Option<u32>) -> Option<String> {
        None
    }
    // A list the machine walks is read once, as the instruction that reads it,
    // and the loop's variables are the names the body's expressions read.
    fn holds_one_form(&self) -> bool {
        true
    }
    fn walked_place_read(&self, path: &str) -> Option<String> {
        let payload = crate::forge::event_schema_check::EVENT_DATA_PATH;
        let (mut read, rest) = match path.strip_prefix(payload) {
            Some(rest) if rest.is_empty() || rest.starts_with('.') => {
                ("(payload)".to_string(), rest)
            }
            _ => {
                let (root, rest) = path.split_at(path.find('.').unwrap_or(path.len()));
                (format!("(name {})", quoted_text(root)), rest)
            }
        };
        for field in rest.split('.').filter(|field| !field.is_empty()) {
            read = format!("(member {read} {})", quoted_text(field));
        }
        Some(read)
    }
    fn foreach_loop(
        &self,
        list: &str,
        item: &str,
        index: Option<&str>,
    ) -> Option<(String, String)> {
        let index = index
            .map(|index| format!(" {}", quoted_text(index)))
            .unwrap_or_default();
        Some((
            format!("(foreach {} {list}{index})", quoted_text(item)),
            String::new(),
        ))
    }
    fn list_empty(&self) -> String {
        "(empty)".to_string()
    }
    fn bounded_string(&self, value: &str, capacity: u32) -> String {
        format!("(bounded {capacity} {value})")
    }
    fn bounded_bytes(&self, value: &str, capacity: u32) -> String {
        format!("(bounded {capacity} {value})")
    }
    fn taken_list(&self, value: &str, _capacity: u32) -> String {
        value.to_string()
    }
    fn assign(&self, target: &str, value: &str) -> String {
        format!("(assign {target} {value})")
    }
    fn fresh_send_id(&self) -> String {
        "(call (name \"sceFreshSendId\"))".to_string()
    }
    fn assign_field(&self, target: &str, field: &str, value: &str) -> String {
        format!("(assign (member {target} {}) {value})", quoted_text(field))
    }
    fn assign_present_field(&self, target: &str, field: &str, value: &str) -> Option<String> {
        Some(self.assign_field(target, field, value))
    }
    fn write_whole(&self, place: HeldPlace<'_>, value: &str) -> Option<String> {
        Some(match place {
            HeldPlace::Place(place) => self.assign(place, value),
            HeldPlace::Field { record, field } => self.assign_field(record, field, value),
            HeldPlace::PresentField { record, field } => self.assign_field(record, field, value),
        })
    }
    fn lowers_optional(&self) -> bool {
        true
    }
    fn lowers_optional_record(&self) -> bool {
        true
    }
    // An optional value is the value itself where present and null where
    // absent, so nothing is lifted and nothing declared.
    fn optional_type(&self, present: &str) -> Option<String> {
        Some(format!("optional_{present}"))
    }
    fn optional_none(&self, _present: &str) -> Option<String> {
        Some("(null)".to_string())
    }
    fn optional_some(&self, _present: &str, value: &str) -> Option<String> {
        Some(value.to_string())
    }
    fn received_part(&self, path: &[RedirectStep]) -> Option<String> {
        Some(
            path.iter()
                .fold("(payload)".to_string(), |of, step| match step {
                    // A case of a union is named as a field is: the record the case
                    // holds is the union value's `value` member.
                    RedirectStep::Field(name) => format!("(member {of} {})", quoted_text(name)),
                    RedirectStep::Element(index) => format!("(index {of} (int u64 {index}))"),
                }),
        )
    }
    fn log(&self, label: &str, value: &str, _ty: InferredType) -> String {
        format!("(log {} {value})", quoted_text(label))
    }
    fn test_log(&self, label: &str, value: Option<&str>, _ty: InferredType) -> Option<String> {
        Some(match value {
            None => format!("(log {})", quoted_text(label)),
            Some(value) => format!("(log {} {value})", quoted_text(label)),
        })
    }
    fn test_statement(&self, statement: &TestStatement, reason: Option<&str>) -> Option<String> {
        Some(match statement {
            TestStatement::Setverdict { verdict, .. } => match reason {
                None => format!("(setverdict {})", verdict.as_attr()),
                Some(reason) => format!("(setverdict {} {reason})", verdict.as_attr()),
            },
            TestStatement::StartTimer {
                timer, duration, ..
            } => match duration {
                None => format!("(start-timer {})", quoted_text(timer)),
                Some(duration) => {
                    let micros = crate::forge::test_profile::duration_us(duration.trim()).ok()?;
                    format!("(start-timer {} (micros {micros}))", quoted_text(timer))
                }
            },
            TestStatement::StopTimer { timer } => {
                format!("(stop-timer {})", quoted_text(timer))
            }
            TestStatement::DynamicError { why } => {
                format!("(dynamic-error {})", quoted_text(why))
            }
        })
    }
    fn test_start_timer_seconds(
        &self,
        timer: &str,
        numerator: &str,
        denominator: &str,
    ) -> Option<String> {
        Some(format!(
            "(start-timer {} (seconds {numerator} {denominator}))",
            quoted_text(timer)
        ))
    }
    fn test_int64_literal(&self, value: u64) -> String {
        format!("(int i64 {value})")
    }
    fn test_message(&self, message: &TemplateRef, args: &[String]) -> Option<String> {
        let args: Vec<String> = args.iter().map(|arg| format!(" {arg}")).collect();
        Some(format!(
            "(message {} {}{})",
            quoted_text(&message.unit),
            quoted_text(&message.event),
            args.concat()
        ))
    }
    // The branch itself is data of the transition; its match is the template's
    // values read from the variables bound to its parameters, after the `cond`.
    fn snapshot_match(&self, _branch: &SnapshotBranch, args: &[String]) -> Option<String> {
        let args: Vec<String> = args.iter().map(|arg| format!(" {arg}")).collect();
        Some(format!("(match{})", args.concat()))
    }
    fn cond_then_match(&self, cond: &str, _cond_fails: bool, matched: &str) -> String {
        format!("(then {cond} {matched})")
    }
    fn take_branch(
        &self,
        _machine: &str,
        _branch: &SnapshotBranch,
        payload: Option<&ReceivedMessage<'_>>,
        stores: &[String],
    ) -> Option<String> {
        let mut statements = stores.join(" ");
        if payload.is_some() {
            statements.push_str(" (bind-message)");
        }
        Some(statements)
    }
    fn test_template_import(&self, _unit: &str) -> Option<String> {
        Some(String::new())
    }
    fn append(
        &self,
        target: &str,
        capacity: u32,
        value: &str,
        _value_can_fail: bool,
        overflow: &str,
        failed: &str,
    ) -> String {
        format!("(append {capacity} {target} {value} (seq {overflow} {failed}))")
    }
    fn clear(&self, target: &str) -> String {
        format!("(clear {target})")
    }
    fn raise_execution_error(&self, _machine: &str, reason: &str, message: &str) -> String {
        format!("(raise {} {})", quoted_text(reason), quoted_text(message))
    }
    fn receiving_statement(&self, statement: &str, failed: &str) -> String {
        format!("(receiving (seq {statement}) (seq {failed}))")
    }
    fn receiving_call(&self, statement: &str, failed: &str) -> String {
        self.receiving_statement(statement, failed)
    }
    fn receiving_condition(&self, value: &str, failed: &str, flag: &str) -> String {
        format!("(guarded {value} (seq {failed} {flag}))")
    }
    fn condition_failed_flag(&self, if_ordinal: u32) -> String {
        format!("(condition-failed {if_ordinal})")
    }
    fn payload_accessor(&self, _event: &str) -> String {
        "(payload)".to_string()
    }
    fn payload_guard(&self, _machine: &str, _event: &str, lowered: &str) -> String {
        lowered.to_string()
    }
    fn wire_value(&self, _ty: InferredType, value: &str) -> String {
        value.to_string()
    }
}
