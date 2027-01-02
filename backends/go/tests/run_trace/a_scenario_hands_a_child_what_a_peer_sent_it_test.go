// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//go:build sce_trace_port

// An input of a scenario that names a child (docs/adr/0261, D5), replayed by the
// Go lane on the placard of the properties judge's fixtures, whose child is the
// standard record list: the event reaches the child through the router the
// machine's host gave it, and the child tells its parent, as the model the judge
// composes has it. The twin of the Rust lane's test of the same name.
//
// The machine is the go-static-datamodel tree's package
// integration/static_datamodel/placard.
//
// Fixture: sce-build/tests/fixtures/formal_properties/placard.scxml
package run_trace

import (
	"encoding/json"
	"strings"
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/placard"
)

// scenarioChildren is the router of each running child of a replayed machine, by
// the path of the ids of the invokes that started it, joined by `/`.
type scenarioChildren map[string]*scenarioChild

// open is the router of the child of path, which runs from here on.
func (c scenarioChildren) open(path string) sce.ChildMeshRouter {
	child := &scenarioChild{path: path, children: c}
	c[path] = child
	return child
}

// deliver hands event, with data as its `_event.data`, to the running child of
// path; false when none runs.
func (c scenarioChildren) deliver(path, event, data string) bool {
	child, ok := c[path]
	if !ok {
		return false
	}
	child.waiting = append(child.waiting, sce.MeshCall{
		Kind:     sce.MeshCallRaise,
		Name:     event,
		Metadata: sce.EventMetadata{Data: data, EventType: sce.EventTypeExternal},
	})
	return true
}

// scenarioChild is the router of one child: it hands over what waits for the
// child, and what the child sends reaches nobody, as the model's sends to a peer
// leave it.
type scenarioChild struct {
	path     string
	children scenarioChildren
	waiting  []sce.MeshCall
}

func (r *scenarioChild) Send(sce.HostSendRequest) []sce.HostSendResponse { return nil }

func (r *scenarioChild) Invoke(sce.HostInvokeEvent) *sce.HostInvokeResponse { return nil }

func (r *scenarioChild) TakeCalls() []sce.MeshCall {
	calls := r.waiting
	r.waiting = nil
	return calls
}

func (r *scenarioChild) Detach() {
	if r.children[r.path] == r {
		delete(r.children, r.path)
	}
}

func (r *scenarioChild) ChildRouter(invokeID, _ string) sce.ChildMeshRouter {
	return r.children.open(r.path + "/" + invokeID)
}

// replayPlacard is the run of the placard given inputs.
func replayPlacard(inputs []scenarioInput) (*sce.RunTrace, error) {
	policy := placard.NewPlacardPolicy()
	policy.SessionID = sce.GenerateSessionID()
	return replayOn[placard.PlacardState, placard.PlacardEvent](&policy, inputs)
}

// Each scenario whose input names the placard's child is its run on the Go lane.
// Turns red if the lane's child tells its parent another event or other data than
// the model's copy does, or the input is handed to the machine.
func TestEachScenarioOfThePlacardsChildIsItsRun(t *testing.T) {
	eachScenarioIsItsRun(t, fixtureDir("child_scenarios"), "the placard's two documents and by hand", replayPlacard)
}

// A scenario whose input names a child the machine does not run is not replayed
// in part.
func TestAnEventForAChildThatDoesNotRunIsRefused(t *testing.T) {
	after := 1
	_, err := replayPlacard([]scenarioInput{{
		Kind: "arrive", Invoke: json.RawMessage(`"lists"`), After: &after, Event: "record_list.close",
		Data: json.RawMessage("null"),
	}})
	if err == nil || !strings.Contains(err.Error(), "no child of `lists` is running") {
		t.Fatalf("the replay answered %v, and no child of `lists` runs", err)
	}
}

// An input's `invoke` names a child of an event from outside, each id of its path
// written.
func TestAnInvokeThatNamesNoChildIsRefused(t *testing.T) {
	for _, input := range []scenarioInput{
		{Kind: "arrive", Invoke: json.RawMessage("null")},
		{Kind: "arrive", Invoke: json.RawMessage(`""`)},
		{Kind: "arrive", Invoke: json.RawMessage(`"peer//inner"`)},
		{Kind: "arrive", Invoke: json.RawMessage("1")},
		{Kind: "due", Invoke: json.RawMessage(`"list"`)},
	} {
		if path, err := input.child(); err == nil {
			t.Errorf("`invoke` %s of a %q input was read as %q", input.Invoke, input.Kind, path)
		}
	}
}
