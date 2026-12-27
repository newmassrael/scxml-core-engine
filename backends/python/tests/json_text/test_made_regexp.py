# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A text made a regular expression at run time (``regexp(t)``, docs/adr/0149,
D3): the text where it is an I-Regexp within the bound of states, and otherwise
the failure of the name every lane gives it, by the check a decode of a field of
the type runs, which the machine hands the forge runtime as it does here."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "forge-runtime"))

import sce_forge_runtime.algorithm as sce_algorithm  # noqa: E402 -- path inserted above
import sce_runtime.iregexp as sce_iregexp  # noqa: E402


def made(text, states):
    return sce_algorithm.regexp(text, lambda sce_text: sce_iregexp.regexp_why(sce_text, states))


def test_a_text_that_is_a_regexp_within_its_states_is_made_one():
    assert made("a+(b|c)", 1024) == "a+(b|c)"
    assert made("abc", 4) == "abc"


@pytest.mark.parametrize(
    ("text", "states", "error"),
    [
        ("(a", 1024, sce_algorithm.AlgorithmError.INVALID_REGEXP),
        ("abcd", 4, sce_algorithm.AlgorithmError.REGEXP_TOO_LARGE),
    ],
)
def test_a_text_that_is_no_regexp_of_its_states_fails_by_why(text, states, error):
    with pytest.raises(sce_algorithm.AlgorithmFailure) as failure:
        made(text, states)
    assert failure.value.error is error


def test_a_regexp_failure_is_named_as_every_lane_names_it():
    assert sce_algorithm.AlgorithmError.INVALID_REGEXP.contract_name == "invalid-regexp"
    assert sce_algorithm.AlgorithmError.REGEXP_TOO_LARGE.contract_name == "regexp-too-large"
