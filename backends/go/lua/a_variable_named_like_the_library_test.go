// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A datamodel variable is a Lua global of the session under its id, and JSON,
// tostring and rawset are ids. The shared runtime holds Lua's library and JSON
// in _sce_engine when the session is made, and no variable's id begins with
// "_" (docs/adr/0213, step 5c); the engine and the runtime's reads go through
// it. The Rust and Python engines are held to the same cases.

package scelua

import (
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
)

func shadowedSession(t *testing.T, e *LuaEngine, session string) {
	t.Helper()
	if err := e.CreateSession(session); err != nil {
		t.Fatalf("CreateSession: %v", err)
	}
	if err := e.ExecuteScript(session, "xs = {1, 2}"); err != nil {
		t.Fatalf("an array is set: %v", err)
	}
	// rawset last: the write of a new global went through it.
	for _, name := range []string{"JSON", "tostring", "rawset"} {
		if err := e.SetVariable(session, name, "#"+name); err != nil {
			t.Fatalf("SetVariable %s: %v", name, err)
		}
	}
}

func TestTheEngineSaysWhereItHoldsTheLibrary(t *testing.T) {
	if got := sce.LanguageObject(NewLuaEngine(), "JSON"); got != "_sce_engine.JSON" {
		t.Fatalf("JSON is read as %q", got)
	}
}

func TestAStructuredReadDoesNotReadAVariableNamedJSON(t *testing.T) {
	e := NewLuaEngine()
	shadowedSession(t, e, "s")
	got, ok := sce.ReadDatamodelJSON(e, "s", "xs")
	if !ok || got != "[1,2]" {
		t.Fatalf("ReadDatamodelJSON read %q (%v)", got, ok)
	}
	// The control: the bare name is the variable, so the read above does not
	// reach the table by it.
	if _, err := e.EvaluateExpression("s", "JSON.stringify(xs)"); err == nil {
		t.Fatal("the variable named JSON does not stand where the table's name is")
	}
}

func TestANewGlobalIsWrittenWithRawsetTaken(t *testing.T) {
	e := NewLuaEngine()
	shadowedSession(t, e, "s")
	if err := e.ExecuteScript("s", "later = 4"); err != nil {
		t.Fatalf("a new global's write read the variable named rawset: %v", err)
	}
	got, err := e.EvaluateExpression("s", "_sce_engine.tostring(later)")
	if err != nil || got != "4" {
		t.Fatalf("later reads %v (%v)", got, err)
	}
}
