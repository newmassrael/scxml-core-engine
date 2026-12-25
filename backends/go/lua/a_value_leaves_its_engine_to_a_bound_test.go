// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// How deep a value leaves the script engine that holds it (docs/adr/0246, D2).
//
// A script nests a value with no text at all: `a = {a}` in a loop, or
// `a.self = a`, which has no end. The engine copies it out by recursion, to one
// bound, that of a JSON text. The Rust, Python, C++ and Kotlin engines are held to
// the same cases.

package scelua

import (
	"fmt"
	"strings"
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
)

// nestedSession is a session holding values nested to the bound and one past it,
// by arrays and by objects, and one that holds itself.
func nestedSession(t *testing.T) *LuaEngine {
	t.Helper()
	e := NewLuaEngine()
	if err := e.CreateSession("s"); err != nil {
		t.Fatalf("CreateSession: %v", err)
	}
	if err := e.ExecuteScript("s", fmt.Sprintf(`
		atTheBound = {} pastIt = {{}} objects = {} pastObjects = {a = {}}
		for i = 2, %d do
			atTheBound = {atTheBound} pastIt = {pastIt}
			objects = {a = objects} pastObjects = {a = pastObjects}
		end
		ring = {} ring.self = ring`, sce.JSONMaxDepth)); err != nil {
		t.Fatalf("a script nests what it likes: %v", err)
	}
	return e
}

func depthOf(value interface{}) int {
	inside := 0
	switch held := value.(type) {
	case []interface{}:
		for _, item := range held {
			inside = max(inside, depthOf(item))
		}
	case map[string]interface{}:
		for _, member := range held {
			inside = max(inside, depthOf(member))
		}
	default:
		return 0
	}
	return inside + 1
}

func TestAValueLeavesItsSessionToTheBoundAndNotPastIt(t *testing.T) {
	e := nestedSession(t)
	reads := map[string]func(name string) (interface{}, error){
		"evaluated": func(name string) (interface{}, error) { return e.EvaluateExpression("s", name) },
		"read":      func(name string) (interface{}, error) { return e.GetVariable("s", name) },
	}
	for how, read := range reads {
		for _, deepest := range []string{"atTheBound", "objects"} {
			value, err := read(deepest)
			if err != nil {
				t.Fatalf("%s, %s: a value at the bound leaves: %v", deepest, how, err)
			}
			if depth := depthOf(value); depth != sce.JSONMaxDepth {
				t.Errorf("%s, %s: %d levels left", deepest, how, depth)
			}
		}
		for _, kept := range []string{"pastIt", "pastObjects", "ring"} {
			value, err := read(kept)
			if err == nil {
				t.Errorf("%s, %s: it left, %d levels deep", kept, how, depthOf(value))
			} else if !strings.Contains(err.Error(), "nests deeper than the 64 levels") {
				t.Errorf("%s, %s: refused for another reason: %v", kept, how, err)
			}
		}
	}
	same, err := e.EvaluateExpression("s", "ring.self == ring")
	if err != nil || same != true {
		t.Fatalf("the session keeps what stays in it, and goes on: %v (%v)", same, err)
	}
}

// A refusal is one a document can meet once per event, so it leaves nothing on
// the stack of the session.
func TestARefusedValueLeavesNothingOnTheStack(t *testing.T) {
	e := nestedSession(t)
	top := e.sessions["s"].l.Top()
	for range 3 {
		if _, err := e.EvaluateExpression("s", "ring"); err == nil {
			t.Fatal("it left")
		}
	}
	if left := e.sessions["s"].l.Top() - top; left != 0 {
		t.Fatalf("%d values left on the stack", left)
	}
}
