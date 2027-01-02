// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//go:build sce_trace_port

// Each scenario of the properties judge's turnstile, replayed by the Go lane
// (docs/adr/0115, D15 and the converse of D8). A scenario is the run TLC gave of
// a violation or a witness, with the events its environment put on the external
// queue; this test gives the machine those events, on a manual clock, with its
// trace port on, and holds the run the port is told to the recorded run
// `<name>.go.json` beside the scenario, byte for byte. `sce_build::formal::replay`
// judges each recorded run to be the scenario's, step for step
// (sce-build/tests/a_scenario_is_the_run_of_every_lane.rs), as it judges the Rust
// and the C11 lanes'. The twin of the Rust lane's
// a_scenario_of_the_turnstile_is_its_run and of the C11 lane's
// c11_a_scenario_of_the_turnstile_is_its_run.
//
// The harness gives an input once the machine has taken every step it can,
// which is after the step the input names unless the model's environment put it
// on the queue in the middle of a macrostep. A macrostep that also sends to its
// own external queue after that point would take the two in another order here;
// the judge then finds the runs part, which is a defect of this harness to
// settle, and not a verdict about the document. A delayed send comes due by the
// clock moving to the next deadline, which is the earliest: a scenario in which
// the model's time makes a later one due first is one no clock replays, and the
// judge finds that too.
// That move makes every send of the deadline due at once, where the model may
// make them due one at a time with steps between: a `due` input that finds no
// send pending was given by the move before it, and gives nothing. Sends of one
// deadline the model makes due around another event are a run no clock replays
// either.
//
// The machine is the formal fixture's (the go-integration tree's directory
// integration/formal_turnstile); the scenarios are written by
// `sce-codegen formal properties --scenarios
// sce-build/tests/fixtures/formal_properties/scenarios`, and the paths the model
// gives as the turnstile's tests (docs/adr/0156, D16), replayed the same way, by
// `sce-codegen formal paths --suite
// sce-build/tests/fixtures/formal_properties/paths`. Recording the lane's runs
// again, after a change that moves a run on purpose, from backends/go/tests:
//
//	UPDATE_EXPECT=1 go test -tags sce_trace_port ./run_trace/ -run 'TestEach(Scenario|Path)OfTheTurnstileIsItsRun' -count=1
//
// Fixture: sce-build/tests/fixtures/formal_properties/turnstile.scxml
package run_trace

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"sort"
	"strings"
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
	scegotest "github.com/newmassrael/sce-go-tests/harness"
	turnstile "github.com/newmassrael/sce-go-tests/integration/formal_turnstile"
)

// scenarioSuffix is what a scenario's file is named by after its name
// (sce_build::formal::replay::SCENARIO_SUFFIX).
const scenarioSuffix = ".scenario.json"

// scenarioInput is one event the environment put on the external queue during
// a scenario: `arrive`, from outside, or `due`, a delayed send come due, with
// the count of steps of the run that were over when it came, from 1, and the
// data its event carries (docs/adr/0156, D17), one value in the saved form, or
// null for none. An input that came to a child session from outside the
// machine's tree names the child (docs/adr/0261, D5).
type scenarioInput struct {
	Kind   string          `json:"kind"`
	Invoke json.RawMessage `json:"invoke"`
	After  *int            `json:"after"`
	Event  string          `json:"event"`
	Data   json.RawMessage `json:"data"`
}

// child is the path of the child the input came to, the ids of the invokes that
// started it joined by `/`, and empty for an input that came to the machine.
func (input scenarioInput) child() (string, error) {
	if input.Invoke == nil {
		return "", nil
	}
	var path *string
	if err := json.Unmarshal(input.Invoke, &path); err != nil {
		return "", err
	}
	if path == nil || slices.Contains(strings.Split(*path, "/"), "") {
		return "", fmt.Errorf("`invoke` is %s, which names no child", input.Invoke)
	}
	if input.Kind != "arrive" {
		return "", fmt.Errorf("an input of the kind %q names a child", input.Kind)
	}
	return *path, nil
}

// delivered is the JSON the delivery of the input's event carries: its data,
// or none for an event that carries none.
func (input scenarioInput) delivered() string {
	if string(input.Data) == "null" {
		return ""
	}
	return string(input.Data)
}

// scenarioDocument is a scenario as the run trace form writes it, which
// sce_build::run_trace reads of reference: the steps and the cycle are read
// there and stepped over here, and a member the form does not have is refused.
type scenarioDocument struct {
	Version int               `json:"version"`
	Lane    string            `json:"lane"`
	Steps   []json.RawMessage `json:"steps"`
	Inputs  []scenarioInput   `json:"inputs"`
	Cycle   *int              `json:"cycle"`
}

// fixtureDir is a directory of scenarios and of each lane's run of them, from
// this package's directory: the turnstile's scenarios, a property's, and paths,
// its suite of paths, and the placard's child_scenarios.
func fixtureDir(name string) string {
	return filepath.Join("..", "..", "..", "..", "sce-build", "tests", "fixtures", "formal_properties", name)
}

// scenarioNames is each scenario in dir, by its name, in the order of the
// names; writer names the command that writes them.
func scenarioNames(t *testing.T, dir, writer string) []string {
	t.Helper()
	entries, err := os.ReadDir(dir)
	if err != nil {
		t.Fatalf("%s cannot be read (%v): write the scenarios with `%s`", dir, err, writer)
	}
	var names []string
	for _, entry := range entries {
		if name, ok := strings.CutSuffix(entry.Name(), scenarioSuffix); ok && name != "" {
			names = append(names, name)
		}
	}
	sort.Strings(names)
	return names
}

// readInputs is the inputs of the scenario at path. An input with a member the
// form does not have, or without one it has, is refused rather than replayed in
// part.
func readInputs(path string) ([]scenarioInput, error) {
	text, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.DisallowUnknownFields()
	var document scenarioDocument
	if err := decoder.Decode(&document); err != nil {
		return nil, err
	}
	for at, input := range document.Inputs {
		if input.Kind != "arrive" && input.Kind != "due" {
			return nil, fmt.Errorf("inputs[%d] is of the kind %q, which the form does not have", at, input.Kind)
		}
		if input.After == nil || *input.After < 1 || input.Event == "" {
			return nil, fmt.Errorf("inputs[%d] has no `after` from 1 or no `event`", at)
		}
		if input.Data == nil {
			return nil, fmt.Errorf("inputs[%d] has no `data`", at)
		}
		if _, err := input.child(); err != nil {
			return nil, fmt.Errorf("inputs[%d]: %w", at, err)
		}
	}
	return document.Inputs, nil
}

// replayTurnstile is the run of the turnstile given inputs.
func replayTurnstile(inputs []scenarioInput) (*sce.RunTrace, error) {
	policy := turnstile.NewTurnstilePolicy()
	policy.SessionID = sce.GenerateSessionID()
	policy.ScriptEngine = scegotest.NewLuaEngine()
	return replayOn[turnstile.TurnstileState, turnstile.TurnstileEvent](&policy, inputs)
}

// settleRounds is how many rounds a machine is given after an event, before its
// run is read: a child session takes what its parent sent it in one round and
// what it answers may reach the parent in the next. Five is what the lane's
// scenario replays give a machine, and a round that finds nothing to do takes no
// step.
const settleRounds = 5

// replayOn is the run the trace port is told when the machine of policy is given
// inputs, each one that names a child by way of the child's router
// (docs/adr/0261, D5), or why they are not replayed.
func replayOn[S comparable, E comparable](policy sce.StatePolicy[S, E], inputs []scenarioInput) (*sce.RunTrace, error) {
	trace := &sce.RunTrace{}
	children := scenarioChildren{}
	engine := sce.NewEngine[S, E](policy)
	// Before the start: the entry configuration's <onentry> may arm a delayed
	// send, and it may start a child.
	engine.SetClock(sce.NewManualClock(0))
	engine.SetTracePort(trace.Push)
	engine.RegisterChildMeshRouters(func(invokeID, _ string) sce.ChildMeshRouter {
		return children.open(invokeID)
	})
	if err := engine.Initialize(); err != nil {
		return nil, fmt.Errorf("the machine did not start: %w", err)
	}
	for _, input := range inputs {
		if told := len(trace.Steps()); told < *input.After {
			return nil, fmt.Errorf("the machine took %d steps, and the model %d before `%s` came",
				told, *input.After, input.Event)
		}
		if input.Kind == "arrive" {
			// docs/adr/0156, D17: the event carries the data the scenario gives
			// it, the JSON its delivery reads; one that carries none is given
			// none.
			path, err := input.child()
			if err != nil {
				return nil, err
			}
			if path == "" {
				engine.RaiseExternalByName(input.Event, input.delivered())
			} else if !children.deliver(path, input.Event, input.delivered()) {
				return nil, fmt.Errorf("no child of `%s` is running to be sent `%s`", path, input.Event)
			}
			for round := 0; round < settleRounds; round++ {
				engine.Tick()
			}
			continue
		}
		// None pending: the send came due with an earlier one of its deadline,
		// and the steps compared say whether it did.
		if wait, ok := engine.TimeUntilNextScheduled(); ok {
			engine.AdvanceTimeMs(wait.Milliseconds())
		}
	}
	return trace, nil
}

// holdsToTheRecordedScenarioRun holds trace to the recorded run at path, or
// records it again when UPDATE_EXPECT is set.
func holdsToTheRecordedScenarioRun(t *testing.T, path string, trace *sce.RunTrace) {
	t.Helper()
	text := trace.JSON()
	if _, set := os.LookupEnv("UPDATE_EXPECT"); set {
		if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
			t.Fatalf("%s is not writable: %v", path, err)
		}
		return
	}
	recorded, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("%s cannot be read (%v): record it with `UPDATE_EXPECT=1 go test -tags sce_trace_port "+
			"./run_trace/ -run 'TestEach(Scenario|Path)Of'` in backends/go/tests", path, err)
	}
	if string(recorded) != text {
		t.Fatalf("the run of %s is not the recorded one the replay judge reads.\nThe run:\n%s", path, text)
	}
}

// eachScenarioIsItsRun replays each scenario in dir: the machine replay drives,
// given the scenario's inputs, tells its trace port the run recorded beside it.
// writer names how the scenarios are written.
func eachScenarioIsItsRun(t *testing.T, dir, writer string, replay func([]scenarioInput) (*sce.RunTrace, error)) {
	t.Helper()
	names := scenarioNames(t, dir, writer)
	if len(names) == 0 {
		t.Fatalf("%s holds no scenario: write them with `%s`", dir, writer)
	}
	for _, name := range names {
		inputs, err := readInputs(filepath.Join(dir, name+scenarioSuffix))
		if err != nil {
			t.Fatalf("the inputs of the scenario %s are not read: %v", name, err)
		}
		trace, err := replay(inputs)
		if err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		holdsToTheRecordedScenarioRun(t, filepath.Join(dir, name+".go.json"), trace)
	}
}

// Each scenario of the turnstile is its run on the Go lane.
func TestEachScenarioOfTheTurnstileIsItsRun(t *testing.T) {
	eachScenarioIsItsRun(t, fixtureDir("scenarios"), "sce-codegen formal properties --scenarios", replayTurnstile)
}

// Each path of the turnstile's suite, the model's own test of it
// (docs/adr/0156, D16), is its run on the Go lane.
func TestEachPathOfTheTurnstileIsItsRun(t *testing.T) {
	eachScenarioIsItsRun(t, fixtureDir("paths"), "sce-codegen formal paths --suite", replayTurnstile)
}
