# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An input of a scenario that names a child (docs/adr/0261, D5), replayed by the
Python lane on the placard of the properties judge's fixtures, whose child is the
standard record list: the event reaches the child through the router the
machine's host gave it, and the child tells its parent, as the model the judge
composes has it. The Python twin of the Rust lane's test of the same name.

The machine is the python-static-datamodel tree's module ``placard_sm``.

Fixture: ``sce-build/tests/fixtures/formal_properties/placard.scxml``
"""
from __future__ import annotations

import importlib
import json
import sys
from pathlib import Path
from types import ModuleType

import pytest

from scenario_replay import FIXTURES, Input, each_scenario_is_its_run, read_inputs, replay

# The tests directory, so the generated machines are importable by the name they
# have there.
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))


def _placard() -> ModuleType:
    """The generated machine of the placard, a module of the package of the
    sce-static machines."""
    return importlib.import_module("integration.static_datamodel.generated.placard_sm")


def test_each_scenario_of_the_placards_child_is_its_run_on_the_python_lane() -> None:
    """Turns red if the lane's child tells its parent another event or other data
    than the model's copy does, or the input is handed to the machine."""
    each_scenario_is_its_run(
        _placard(), FIXTURES / "child_scenarios", "the placard's two documents and by hand"
    )


def test_an_event_for_a_child_that_does_not_run_is_refused_on_the_python_lane() -> None:
    """A scenario whose input names a child the machine does not run is not
    replayed in part."""
    with pytest.raises(AssertionError, match="no child of `lists` is running"):
        replay(_placard(), "lists", [Input("arrive", 1, "record_list.close", None, "lists")])


@pytest.mark.parametrize(
    ("kind", "child"),
    [("arrive", None), ("arrive", ""), ("arrive", "peer//inner"), ("arrive", 1), ("due", "list")],
)
def test_an_invoke_that_names_no_child_is_refused_on_the_python_lane(kind, child) -> None:
    """An input's ``invoke`` names a child of an event from outside, each id of
    its path written."""
    given = {"kind": kind, "invoke": child, "after": 1, "event": "go", "data": None}
    with pytest.raises(AssertionError, match="names the child"):
        read_inputs("a name", json.dumps({"inputs": [given]}))


def test_the_child_an_input_names_is_read_on_the_python_lane() -> None:
    given = {"kind": "arrive", "invoke": "peer/inner", "after": 1, "event": "go", "data": None}
    assert read_inputs("a name", json.dumps({"inputs": [given]})) == [
        Input("arrive", 1, "go", None, "peer/inner")
    ]
