#![doc = "SCE-MAP: crossfile_procedure_codec:3 :: _forge_body"]
// SCE-MAP: crossfile_procedure_codec:3 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="procedure")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// Event-driven state machine using ProcedurePolicy trait.
// Supports <onentry>/<send>, event-driven <transition>, <assign>, <donedata>.
// Pure decision trees (no events/sends) execute via Event::None transitions.
//
// External dependencies (from sce:payload expressions — must be in scope):
//   frame.encode()

use super::codec_simple_frame::CodecSimpleFrame;

use std::collections::BTreeMap;
use sce_forge_runtime::procedure::{
    ProcedurePolicy, ProcedureRunResult, ProcedureServiceRequest, ProcedureServiceResponse,
    run_procedure,
};

// ── State and Event enums ───────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// pub API: procedures expose State/Event enums and the policy struct as
// downstream library types (SCE_FORGE.md §8 procedure). Generated code
// keeps them pub so embedders can inspect transitions; the conformance
// harness only ever observes the run_procedure() entrypoint, leaving the
// other items dead from the test binary's perspective.
#[allow(dead_code)]
pub enum State {
    SendRequest = 0,
    Decode = 1,
    Done = 2,
    Error = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// pub API: procedures expose State/Event enums and the policy struct as
// downstream library types (SCE_FORGE.md §8 procedure). Generated code
// keeps them pub so embedders can inspect transitions; the conformance
// harness only ever observes the run_procedure() entrypoint, leaving the
// other items dead from the test binary's perspective.
#[allow(dead_code)]
pub enum Event {
    None = 0,
    ErrorExecution = 1,
    Fail = 2,
    Ok = 3,
}

// ── Generated procedure policy ──────────────────────────────────

/// The service handler a procedure sends its requests through.
type BoxedServiceHandler = Box<dyn Fn(&ProcedureServiceRequest) -> ProcedureServiceResponse>;

// pub API: procedures expose State/Event enums and the policy struct as
// downstream library types (SCE_FORGE.md §8 procedure). Generated code
// keeps them pub so embedders can inspect transitions; the conformance
// harness only ever observes the run_procedure() entrypoint, leaving the
// other items dead from the test binary's perspective.
#[allow(dead_code)]
pub struct CrossfileProcedureCodec {
    v_ecu_addr: u32,
    v_response: Vec<u8>,
    // Imported kinds (cross-file composition)
    v_frame: CodecSimpleFrame,
    service_handler: Option<BoxedServiceHandler>,
    done_data: BTreeMap<String, String>,
    pending_event_data: String,
}

// pub API: procedures expose State/Event enums and the policy struct as
// downstream library types (SCE_FORGE.md §8 procedure). Generated code
// keeps them pub so embedders can inspect transitions; the conformance
// harness only ever observes the run_procedure() entrypoint, leaving the
// other items dead from the test binary's perspective.
#[allow(dead_code)]
impl CrossfileProcedureCodec {
    pub fn new() -> Self {
        Self {
            v_ecu_addr: 0,
            v_response: Vec::new(),
            v_frame: CodecSimpleFrame::new(),
            service_handler: None,
            done_data: BTreeMap::new(),
            pending_event_data: String::new(),
        }
    }

    pub fn set_service_handler(
        &mut self,
        handler: impl Fn(&ProcedureServiceRequest) -> ProcedureServiceResponse + 'static,
    ) {
        self.service_handler = Some(Box::new(handler));
    }

    pub fn set_ecu_addr(&mut self, value: u32) {
        self.v_ecu_addr = value;
    }

    /// The `frame` the document imports, which the procedure holds.
    #[allow(non_snake_case)]
    pub fn frame(&mut self) -> &mut CodecSimpleFrame {
        &mut self.v_frame
    }

    pub fn run_to_completion(&mut self) -> ProcedureRunResult {
        run_procedure(self)
    }
}

impl Default for CrossfileProcedureCodec {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(
    clippy::assign_op_pattern,
    clippy::bool_comparison,
    clippy::comparison_to_empty,
    clippy::manual_range_contains
)]
impl ProcedurePolicy for CrossfileProcedureCodec {
    type State = State;
    type Event = Event;

    fn none_event() -> Event { Event::None }
    fn initial_state(&self) -> State { State::SendRequest }
    fn is_final(state: State) -> bool {
        matches!(state, State::Done | State::Error)
    }
    fn final_state_name(state: State) -> &'static str {
        match state {
            State::Done => "done",
            State::Error => "error",
            _ => "",
        }
    }

    fn sce_set_pending_event_data(&mut self, data: String) {
        self.pending_event_data = data;
    }

    fn done_data(&self) -> &BTreeMap<String, String> {
        &self.done_data
    }

    fn execute_entry_actions(&mut self, state: State) -> (Event, String) {
        if state == State::SendRequest {
            if let Some(ref handler) = self.service_handler {
                let req = ProcedureServiceRequest {
                    service: "Diag".to_string(),
                    subfunc: None,
                    addr: Some((self.v_ecu_addr).to_string()),
                    payload: Some(self.v_frame.encode_to_vec()),
                };
                let resp = handler(&req);
                let event = if resp.success { Event::Ok } else { Event::Fail };
                return (event, resp.data);
            }
        }
        if state == State::Done {
            self.done_data.insert("result".to_string(), "success".to_string());
        }
        if state == State::Error {
            self.done_data.insert("result".to_string(), "failure".to_string());
        }
        (Event::None, String::new())
    }

    fn process_transition(&self, state: State, event: Event) -> Option<(State, usize, bool)> {
        if state == State::SendRequest && event == Event::Ok {
            return Some((State::Decode, 0, true));
        }
        if state == State::SendRequest && event == Event::Fail {
            return Some((State::Error, 1, false));
        }
        if state == State::Decode && event == Event::None {
            return Some((State::Done, 0, false));
        }
        None
    }

    fn execute_transition_actions(&mut self, source: State, tr_index: usize) -> Option<Event> {
        // Returns None for normal flow; Some(Event) when an assign-time
        // bytes-cap check raises an internal event that the shared
        // run_procedure() loop re-pumps through process_transition.
        let _ = (source, tr_index);  // pacify unused-warning for empty bodies
        if source == State::SendRequest && tr_index == 0 {
            {
                let _scope_tmp = self.pending_event_data.as_bytes().to_vec();
                if _scope_tmp.len() > 256 {
                    return Some(Event::ErrorExecution);
                }
                self.v_response = _scope_tmp;
            }
        }
        None
    }
}

// ── Convenience wrapper function ────────────────────────────────

// pub API: procedures expose State/Event enums and the policy struct as
// downstream library types (SCE_FORGE.md §8 procedure). Generated code
// keeps them pub so embedders can inspect transitions; the conformance
// harness only ever observes the run_procedure() entrypoint, leaving the
// other items dead from the test binary's perspective.
#[allow(dead_code)]
pub fn execute(
    handler: impl Fn(&ProcedureServiceRequest) -> ProcedureServiceResponse + 'static,
    v_ecu_addr: u32,
) -> ProcedureRunResult {
    let mut sm = CrossfileProcedureCodec::new();
    sm.set_service_handler(handler);
    sm.set_ecu_addr(v_ecu_addr);
    sm.run_to_completion()
}
