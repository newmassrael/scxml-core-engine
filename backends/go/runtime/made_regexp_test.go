// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"errors"
	"testing"

	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
)

// A text made a regular expression at run time (regexp(t), docs/adr/0149, D3):
// the text where it is an I-Regexp within the bound of states, and otherwise the
// failure of the name every lane gives it, which the machine raises as
// error.execution.
func TestATextIsMadeARegexpOnlyWhereItIsOne(t *testing.T) {
	if got, err := MadeRegexp("a+(b|c)", 1024); err != nil || got != "a+(b|c)" {
		t.Errorf("a regular expression within its states: %q, %v", got, err)
	}
	if got, err := MadeRegexp("abc", 4); err != nil || got != "abc" {
		t.Errorf("a regular expression of exactly its states: %q, %v", got, err)
	}
	if _, err := MadeRegexp("(a", 1024); !errors.Is(err, scealgorithm.InvalidRegexp) ||
		err.Error() != "invalid-regexp" {
		t.Errorf("a text that is no I-Regexp: %v", err)
	}
	if _, err := MadeRegexp("abcd", 4); !errors.Is(err, scealgorithm.RegexpTooLarge) ||
		err.Error() != "regexp-too-large" {
		t.Errorf("a regular expression past its states: %v", err)
	}
}
