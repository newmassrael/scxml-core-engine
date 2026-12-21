# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The identity every shared saved-state fixture gives its root
(docs/adr/0150, D6): the id ``fixture-root`` and the incarnation of the bytes 0 to
15, written ``000102030405060708090a0b0c0d0e0f``. A test that saves a machine and
compares the text with a fixture creates its root under both, as every backend's
suite does.
"""

FIXTURE_ROOT = "fixture-root"
FIXTURE_INCARNATION = bytes(range(16))
FIXTURE_INCARNATION_TEXT = "000102030405060708090a0b0c0d0e0f"
