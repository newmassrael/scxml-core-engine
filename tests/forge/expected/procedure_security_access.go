// SCE-MAP: procedure_security_access:1 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="procedure")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// Event-driven state machine using forge.ProcedurePolicy.
// Supports <onentry>/<send>, event-driven <transition>, <assign>, <donedata>.
// Pure decision trees (no events/sends) execute via eventNone transitions.
//
// External dependencies (from sce:payload expressions — must be in scope):
//   computeKey(seed)

package procedure_security_access

import (
	"fmt"
	"github.com/newmassrael/sce-forge-runtime/forge"
)

// ── State and Event constants ───────────────────────────────────

const (
	stateSendTesterPresent = 0
	stateRequestSeed = 1
	stateSendKey = 2
	stateRetry = 3
	stateDone = 4
	stateError = 5
)

const (
	eventNone = 0
	eventErrorExecution = 1
	eventFail = 2
	eventOk = 3
)

// ── Generated procedure policy ──────────────────────────────────

type policy struct {
	vEcuAddr	uint32
	vSeed	[]byte
	vMaxRetries	int32
	vRetryCount	int32
	// <sce:helper> DI closures
	vComputeKey func([]byte) []byte
	serviceHandler   forge.ServiceHandler
	doneData         map[string]string
	pendingEventData string
}

func newPolicy(handler forge.ServiceHandler, vComputeKey func([]byte) []byte, vEcuAddr uint32) *policy {
	if vComputeKey == nil {
		vComputeKey = func(_arg0 []byte) []byte { panic("helper 'computeKey' passed nil to Execute — pass a non-nil func([]byte) []byte argument") }
	}
	return &policy{
		vEcuAddr: vEcuAddr,
		vMaxRetries: 3,
		vRetryCount: 0,
		vComputeKey: vComputeKey,
		serviceHandler: handler,
		doneData:       make(map[string]string),
	}
}

func (p *policy) NoneEvent() int                  { return eventNone }
func (p *policy) InitialState() int               { return stateSendTesterPresent }
func (p *policy) SceSetPendingEventData(d string) { p.pendingEventData = d }
func (p *policy) DoneData() map[string]string     { return p.doneData }

func (p *policy) IsFinal(s int) bool {
	switch s {
	case stateDone:
		return true
	case stateError:
		return true
	}
	return false
}

func (p *policy) FinalStateName(s int) string {
	switch s {
	case stateDone:
		return "done"
	case stateError:
		return "error"
	}
	return ""
}

func (p *policy) ExecuteEntryActions(s int) (int, string) {
	switch s {
	case stateSendTesterPresent:
		if p.serviceHandler != nil {
			addrVal := fmt.Sprint(p.vEcuAddr)
			req := forge.ProcedureServiceRequest{
				Service: "TesterPresent",
				Addr: &addrVal,
			}
			resp := p.serviceHandler(req)
			if resp.Success {
				return eventOk, resp.Data
			}
			return eventFail, resp.Data
		}
	case stateRequestSeed:
		if p.serviceHandler != nil {
			subfuncVal := "0x01"
			req := forge.ProcedureServiceRequest{
				Service: "SecurityAccess",
				Subfunc: &subfuncVal,
			}
			resp := p.serviceHandler(req)
			if resp.Success {
				return eventOk, resp.Data
			}
			return eventFail, resp.Data
		}
	case stateSendKey:
		if p.serviceHandler != nil {
			subfuncVal := "0x02"
			req := forge.ProcedureServiceRequest{
				Service: "SecurityAccess",
				Subfunc: &subfuncVal,
				Payload: p.vComputeKey(p.vSeed),
			}
			resp := p.serviceHandler(req)
			if resp.Success {
				return eventOk, resp.Data
			}
			return eventFail, resp.Data
		}
	case stateDone:
		p.doneData["result"] = "success"
	case stateError:
		p.doneData["result"] = "failure"
	}
	return eventNone, ""
}

func (p *policy) ProcessTransition(s int, ev int) (int, int, bool, bool) {
	switch s {
	case stateSendTesterPresent:
		if ev == eventOk {
			return stateRequestSeed, 0, false, true
		}
		if ev == eventFail {
			return stateError, 1, false, true
		}
	case stateRequestSeed:
		if ev == eventOk {
			return stateSendKey, 0, true, true
		}
		if ev == eventFail {
			return stateRetry, 1, false, true
		}
	case stateSendKey:
		if ev == eventOk {
			return stateDone, 0, false, true
		}
		if ev == eventFail {
			return stateRetry, 1, false, true
		}
	case stateRetry:
		if ev == eventNone {
			if p.vRetryCount < p.vMaxRetries {
				return stateRequestSeed, 0, true, true
			}
		}
		if ev == eventNone {
			if p.vRetryCount >= p.vMaxRetries {
				return stateError, 1, false, true
			}
		}
	}
	return 0, 0, false, false
}

// Returns (raised, ok). When ok is true the loop re-processes the
// source state with the raised event (a bytes-cap violation raises
// eventErrorExecution); ok=false signals normal flow.
func (p *policy) ExecuteTransitionActions(source int, trIndex int) (int, bool) {
	_ = source
	_ = trIndex
	if source == stateRequestSeed {
		if trIndex == 0 {
			{
				scopeTmp := []byte(p.pendingEventData)
				if len(scopeTmp) > 64 {
					return eventErrorExecution, true
				}
				p.vSeed = scopeTmp
			}
		}
	}
	if source == stateRetry {
		if trIndex == 0 {
			p.vRetryCount = p.vRetryCount + 1
		}
	}
	return 0, false
}

// ── Convenience wrapper function ────────────────────────────────

// Execute runs the procedure to completion.
func Execute(handler forge.ServiceHandler, vComputeKey func([]byte) []byte, vEcuAddr uint32) forge.ProcedureRunResult {
	p := newPolicy(handler, vComputeKey, vEcuAddr)
	return forge.RunProcedure(p)
}
