// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//go:build sce_trace_port

// The Go lane's runs of the scenarios of the sce-static fixtures that
// docs/formal has a model of (StaticOverflow, StaticWrappingCounter,
// StaticHostCall, docs/adr/0156, D17), each step's data with them, held to the
// recorded runs docs/formal/traces.json declares, byte for byte, as the W3C
// runs of a_run_is_a_behaviour_of_its_model_test.go are. The twin of the Rust
// lane's a_run_of_the_*_scenario_is_the_recorded_run_of_its_model.
//
// A machine is given the events its scenario names, each raised and the
// machine stepped to the end of its macrostep, as the scenario replays of
// backends/go/tests/integration/static_datamodel give them; those replays hold
// what the scenario expects of each step, and this holds the run. A scenario
// step that does more than give an event (restore the machine, move its time,
// carry data) is refused here, since the run would not be the scenario's.
package run_trace

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_host_call"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_overflow"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_wrapping_counter"
)

// scenarioEvents is the events the scenario `name` of the sce-static fixtures
// gives its machine, in order.
func scenarioEvents(t *testing.T, name string) []string {
	t.Helper()
	path := filepath.Join("..", "..", "..", "..", "sce-build", "tests", "fixtures", "static_datamodel",
		"scenarios", name+".json")
	text, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("scenario %s is not readable: %v", name, err)
	}
	var scenario struct {
		Steps []map[string]json.RawMessage `json:"steps"`
	}
	if err := json.Unmarshal(text, &scenario); err != nil {
		t.Fatalf("scenario %s is not JSON: %v", name, err)
	}
	var events []string
	for at, step := range scenario.Steps {
		for key := range step {
			if key != "note" && key != "event" && key != "expect" {
				t.Fatalf("step %d of %s says %q, which this driver does not give: its run "+
					"would not be the scenario's", at, name, key)
			}
		}
		raw, ok := step["event"]
		if !ok {
			continue
		}
		var event string
		if err := json.Unmarshal(raw, &event); err != nil {
			t.Fatalf("step %d of %s names no event: %v", at, name, err)
		}
		events = append(events, event)
	}
	return events
}

// scenarioRun is the trace port's account of policy's machine given the events
// of the scenario `name`.
func scenarioRun[S comparable, E comparable](t *testing.T, policy sce.StatePolicy[S, E], name string) *sce.RunTrace {
	t.Helper()
	trace := &sce.RunTrace{}
	engine := sce.NewEngine[S, E](policy)
	engine.SetTracePort(trace.Push)
	if err := engine.Initialize(); err != nil {
		t.Fatalf("the machine did not start: %v", err)
	}
	for _, event := range scenarioEvents(t, name) {
		engine.RaiseExternalByName(event, "")
		engine.Step()
	}
	return trace
}

// The scenario of static_overflow, whose second `up` fails and is refused, is
// the recorded run of docs/formal/StaticOverflow.tla.
func TestARunOfTheOverflowScenarioIsTheRecordedRunOfItsModel(t *testing.T) {
	policy := static_overflow.NewStaticOverflowPolicy()
	policy.SessionID = sce.GenerateSessionID()
	trace := scenarioRun[static_overflow.StaticOverflowState, static_overflow.StaticOverflowEvent](
		t, &policy, "static_overflow")
	holdsToTheRecordedRun(t, "StaticOverflow", trace)
}

// The scenario of static_wrapping_counter, which wraps, saturates and ends, is
// the recorded run of docs/formal/StaticWrappingCounter.tla.
func TestARunOfTheWrappingScenarioIsTheRecordedRunOfItsModel(t *testing.T) {
	policy := static_wrapping_counter.NewStaticWrappingCounterPolicy()
	policy.SessionID = sce.GenerateSessionID()
	trace := scenarioRun[static_wrapping_counter.StaticWrappingCounterState, static_wrapping_counter.StaticWrappingCounterEvent](
		t, &policy, "static_wrapping_counter")
	holdsToTheRecordedRun(t, "StaticWrappingCounter", trace)
}

// The scenario of static_host_call, each call of its host told with its
// arguments, is the recorded run of docs/formal/StaticHostCall.tla.
func TestARunOfTheHostCallScenarioIsTheRecordedRunOfItsModel(t *testing.T) {
	policy := static_host_call.NewStaticHostCallPolicy(&handedHost{})
	policy.SessionID = sce.GenerateSessionID()
	trace := scenarioRun[static_host_call.StaticHostCallState, static_host_call.StaticHostCallEvent](
		t, &policy, "static_host_call")
	holdsToTheRecordedRun(t, "StaticHostCall", trace)
}
