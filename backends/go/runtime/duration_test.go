// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A <send> delay is read as one CSS2 time on every engine (ARCHITECTURE.md,
// "Durations (Single Source of Truth)"). The cases live in
// tests/durations/css2_time.json, read here with encoding/json, so this reader
// is measured against the same table as every other engine's.

package sce

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestADelayIsReadAsTheOneCSS2TimeEveryEngineReads(t *testing.T) {
	raw, err := os.ReadFile(filepath.Join("..", "..", "..", "tests", "durations", "css2_time.json"))
	if err != nil {
		t.Fatalf("the shared duration table: %v", err)
	}
	var table struct {
		Cases []struct {
			Name string  `json:"name"`
			Text string  `json:"text"`
			Us   *uint64 `json:"us"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(raw, &table); err != nil {
		t.Fatalf("the table is JSON: %v", err)
	}
	if len(table.Cases) < 20 {
		t.Fatalf("the table lost cases: %d", len(table.Cases))
	}
	for _, c := range table.Cases {
		got, ok := ParseDelayToUs(c.Text)
		switch {
		case c.Us == nil && ok:
			t.Errorf("%s: read %q as %d us, the table says it is not a time", c.Name, c.Text, got)
		case c.Us != nil && !ok:
			t.Errorf("%s: refused %q, the table says %d us", c.Name, c.Text, *c.Us)
		case c.Us != nil && got != *c.Us:
			t.Errorf("%s: read %q as %d us, the table says %d", c.Name, c.Text, got, *c.Us)
		}
	}
}

// A delay below a millisecond is held as its microseconds, and the scheduler's
// clock, which reads microseconds, waits exactly that long; a Duration finer
// than a microsecond waits the next whole one and never none
// (ARCHITECTURE.md, "Durations").
func TestADelayIsWaitedToItsMicrosecond(t *testing.T) {
	us, ok := ParseDelayToUs("0.3ms")
	if !ok || us != 300 {
		t.Fatalf("0.3ms read as %d (%v), want 300", us, ok)
	}
	cases := []struct {
		delay time.Duration
		ticks int64
	}{
		{DelayOfUs(300), 300},
		{DelayOfUs(1500), 1500},
		{DelayOfUs(2000), 2000},
		{time.Nanosecond, 1},
		{1001 * time.Nanosecond, 2},
		{0, 0},
	}
	for _, c := range cases {
		if got := delayTicksUs(c.delay); got != c.ticks {
			t.Errorf("delayTicksUs(%v) = %d, want %d", c.delay, got, c.ticks)
		}
	}
	for _, c := range []struct{ us, ms int64 }{{0, 0}, {1, 1}, {999, 1}, {1000, 1}, {1001, 2}} {
		if got := usToMsCeil(c.us); got != c.ms {
			t.Errorf("usToMsCeil(%d) = %d, want %d", c.us, got, c.ms)
		}
	}
	if got := DelayOfUs(MaxDelayUs); got != time.Duration(1<<63-1) {
		t.Errorf("DelayOfUs(MaxDelayUs) = %v, want the longest Duration", got)
	}
}
