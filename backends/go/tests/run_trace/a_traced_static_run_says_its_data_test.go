// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//go:build sce_trace_port

// What the trace port of a sce-static machine says of the data at each step
// (docs/adr/0156, D17), on the Go lane. The twin of the Rust lane's
// the_trace_port_says_the_datamodel_and_the_calls_of_each_step
// (backends/rust/tests/tests/static_datamodel.rs) and of the C11 lane's
// c11_integration_traced_static_run, on the same document and the same events,
// so the lanes are held to one text of each step. It holds:
//
//   - each step's variables, in the form a saved state writes them, an absent
//     optional as null;
//   - each step's calls, each act by its name with its arguments in that form,
//     told once and of the step that made it;
//   - every call still reaches the host, with the arguments the machine
//     computed, and a cleared port gives the machine its host back.
//
// Fixture: sce-build/tests/fixtures/static_datamodel/static_host_call.scxml
package run_trace

import (
	"fmt"
	"reflect"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/optional"
	sce "github.com/newmassrael/sce-go-runtime"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_host_call"
)

// handedHost keeps what the machine handed its host, as `(value...)` text.
type handedHost struct{ calls []string }

func (h *handedHost) ShowAttempts(count uint32, exhausted bool) {
	h.calls = append(h.calls, fmt.Sprintf("%d,%t", count, exhausted))
}

func (h *handedHost) ShowDue(day optional.Of[int32], urgent optional.Of[bool]) {
	text := func(present string, ok bool) string {
		if !ok {
			return "none"
		}
		return present
	}
	d, dayPresent := day.Get()
	u, urgentPresent := urgent.Get()
	h.calls = append(h.calls, text(fmt.Sprintf("%d", d), dayPresent)+","+text(fmt.Sprintf("%t", u), urgentPresent))
}

// Each step of a traced run of static_host_call says the variables it left and
// the calls of the host it made, and the host is handed every call. Turns red
// if a step says no datamodel or another form of it, a call is told twice, of
// another step or not at all, an argument is told in another form, or the host
// the machine calls in place of its own does not hand a call on.
func TestATracedStaticRunSaysItsData(t *testing.T) {
	host := &handedHost{}
	policy := static_host_call.NewStaticHostCallPolicy(host)
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[static_host_call.StaticHostCallState, static_host_call.StaticHostCallEvent](&policy)
	trace := &sce.RunTrace{}
	engine.SetTracePort(trace.Push)
	if err := engine.Initialize(); err != nil {
		t.Fatalf("the machine did not start: %v", err)
	}
	for _, event := range []string{"plan", "retry"} {
		engine.RaiseExternalByName(event, "")
		engine.Step()
	}

	want := []string{
		`{"kind": "start", "entered": ["idle"], "configuration": ["idle"], ` +
			`"datamodel": {"attempts":0,"due":null,"urgent":null}, ` +
			`"called": [{"name": "showAttempts", "arguments": {"count":0,"exhausted":false}}]}`,
		`{"kind": "external", "event": "plan", "data": null, "fired": [{"source": "idle", "index": 1}], ` +
			`"exited": [], "entered": [], "configuration": ["idle"], ` +
			`"datamodel": {"attempts":0,"due":7,"urgent":null}, ` +
			`"called": [{"name": "showDue", "arguments": {"day":7,"urgent":null}}]}`,
		`{"kind": "external", "event": "retry", "data": null, "fired": [{"source": "idle", "index": 0}], ` +
			`"exited": ["idle"], "entered": ["idle"], "configuration": ["idle"], ` +
			`"datamodel": {"attempts":1,"due":7,"urgent":null}, ` +
			`"called": [{"name": "showAttempts", "arguments": {"count":1,"exhausted":false}}]}`,
	}
	var told []string
	for _, step := range trace.Steps() {
		told = append(told, step.JSON())
	}
	if !reflect.DeepEqual(told, want) {
		t.Fatalf("the port was told\n%v\nwant\n%v", told, want)
	}
	handed := []string{"0,false", "7,none", "1,false"}
	if !reflect.DeepEqual(host.calls, handed) {
		t.Fatalf("the host was handed %v, want %v", host.calls, handed)
	}

	// A cleared port gives the machine its host back: the host is still handed
	// each call, and no step is told.
	engine.SetTracePort(nil)
	engine.RaiseExternalByName("escalate", "")
	engine.Step()
	if got := len(trace.Steps()); got != len(want) {
		t.Fatalf("a cleared port was told %d steps more", got-len(want))
	}
	handed = append(handed, "7,true")
	if !reflect.DeepEqual(host.calls, handed) {
		t.Fatalf("with the port cleared the host was handed %v, want %v", host.calls, handed)
	}
}
