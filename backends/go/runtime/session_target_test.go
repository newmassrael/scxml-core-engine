// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"encoding/json"
	"os"
	"testing"
)

const sessionTargetTable = "../../../tests/send_target/session_target_cases.json"

// TestASessionTargetIsReadAsEveryLaneReadsIt holds ClassifyTarget to
// tests/send_target/session_target_cases.json: where a target that names a
// session by its id goes, the table every lane's classifier reads. Red if a
// location is decoded other than as RFC 3986's octets read as UTF-8, if a
// location naming no session is taken for some session, or if a written id is
// decoded.
func TestASessionTargetIsReadAsEveryLaneReadsIt(t *testing.T) {
	text, err := os.ReadFile(sessionTargetTable)
	if err != nil {
		t.Fatalf("read %s: %v", sessionTargetTable, err)
	}
	var table struct {
		Cases []struct {
			Name   string `json:"name"`
			Target string `json:"target"`
			Own    string `json:"own"`
			Kind   string `json:"kind"`
			ID     string `json:"id"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(text, &table); err != nil {
		t.Fatalf("the table is not JSON: %v", err)
	}
	// A floor: an empty table would pass every assertion below.
	if len(table.Cases) < 20 {
		t.Fatalf("the table lost cases: %d", len(table.Cases))
	}
	kinds := map[string]SendTargetKind{
		"self":        TargetSelfExternal,
		"session":     TargetSession,
		"unreachable": TargetUnreachable,
	}
	for _, c := range table.Cases {
		kind, known := kinds[c.Kind]
		if !known {
			t.Fatalf("%s: no kind %q", c.Name, c.Kind)
		}
		want := SendTarget{Kind: kind, ID: c.ID}
		if got := ClassifyTarget(c.Target, c.Own); got != want {
			t.Errorf("%s: ClassifyTarget(%q, %q) = %+v, want %+v", c.Name, c.Target, c.Own, got, want)
		}
	}
}
