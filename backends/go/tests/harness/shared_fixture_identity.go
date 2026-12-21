// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package harness

import (
	sce "github.com/newmassrael/sce-go-runtime"
)

// FixtureIncarnation is the incarnation every shared saved-state fixture gives
// its root (docs/adr/0150, D6), the bytes 0 to 15, written
// `000102030405060708090a0b0c0d0e0f`: a test that saves a machine and compares
// the text with a fixture gives its root this incarnation beside the id
// `fixture-root`, as every backend's suite does.
var FixtureIncarnation = sce.Incarnation{0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15}
