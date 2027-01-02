# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Each scenario of the properties judge's turnstile, replayed by the Python
lane (docs/adr/0115, D15 and the converse of D8).

A scenario is the run TLC gave of a violation or a witness, with the events its
environment put on the external queue; this test gives the machine those events,
on the engine's virtual clock, with its trace port on, and holds the run the port
is told to the recorded run ``<name>.python.json`` beside the scenario, byte for
byte. ``sce_build::formal::replay`` judges each recorded run to be the
scenario's, step for step (``sce-build/tests/a_scenario_is_the_run_of_every_lane.rs``),
as it judges the Rust and the C11 lanes'. The Python twin of the Rust lane's
``a_scenario_of_the_turnstile_is_its_run`` and of the C11 lane's
``c11_a_scenario_of_the_turnstile_is_its_run``.

What gives the machine its inputs and holds its run is ``scenario_replay.py``
beside this file.

The machine is the formal fixture's (the python-integration tree's directory
``integration/formal_turnstile``); the scenarios are written by
``sce-codegen formal properties --scenarios
sce-build/tests/fixtures/formal_properties/scenarios``, and the paths the model
gives as the turnstile's tests (docs/adr/0156, D16), replayed the same way, by
``sce-codegen formal paths --suite
sce-build/tests/fixtures/formal_properties/paths``. Recording the lane's runs
again, after a change that moves a run on purpose:
  UPDATE_EXPECT=1 python -m pytest backends/python/tests/trace_port/test_a_scenario_of_the_turnstile_is_its_run.py

Fixture: ``sce-build/tests/fixtures/formal_properties/turnstile.scxml``
"""
from __future__ import annotations

import importlib
import sys
from pathlib import Path
from types import ModuleType

from scenario_replay import FIXTURES, each_scenario_is_its_run

_TESTS = Path(__file__).resolve().parents[1]


def _turnstile() -> ModuleType:
    """The generated machine of the turnstile, imported as the generated
    modules beside it import one another."""
    directory = _TESTS / "integration" / "formal_turnstile"
    source = directory / "turnstile_sm.py"
    assert source.is_file(), (
        f"{source} is not there: generate it with `scripts/materialize.sh python-integration`"
    )
    if str(directory) not in sys.path:
        sys.path.insert(0, str(directory))
    return importlib.import_module("turnstile_sm")


def test_each_scenario_of_the_turnstile_is_its_run_on_the_python_lane() -> None:
    each_scenario_is_its_run(
        _turnstile(), FIXTURES / "scenarios", "sce-codegen formal properties --scenarios"
    )


def test_each_path_of_the_turnstile_is_its_run_on_the_python_lane() -> None:
    """Each path of the turnstile's suite, the model's own test of it
    (docs/adr/0156, D16), is its run on the Python lane."""
    each_scenario_is_its_run(_turnstile(), FIXTURES / "paths", "sce-codegen formal paths --suite")
