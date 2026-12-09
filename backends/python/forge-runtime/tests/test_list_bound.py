# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An append to an algorithm's list is held to the list's bound (SCE_FORGE.md
§4.12): the element is taken while the list holds fewer than its bound, and at
the bound the append fails capacity-exceeded with nothing appended, though a
Python list could grow."""

import pytest

from sce_forge_runtime import algorithm


def test_an_append_is_taken_up_to_the_bound_and_refused_past_it():
    items = []
    algorithm.append(items, 2, 7)
    algorithm.append(items, 2, 8)
    assert items == [7, 8]
    with pytest.raises(algorithm.AlgorithmFailure) as failure:
        algorithm.append(items, 2, 9)
    assert failure.value.error is algorithm.AlgorithmError.CAPACITY_EXCEEDED
    assert items == [7, 8]
