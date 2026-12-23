"""What a statechart library is compiled against is read from the interface of `sce_core`.

A CMake consumer links the target and is given its include directories; this suite runs the
compiler itself, so it reads them from the target's own declaration (support.tree_includes). While
it kept a list of its own, the directory of the C engine's procedures was added to the interface
and not to the list, and every library stopped compiling here alone.
"""

from __future__ import annotations

import unittest
from unittest import mock

from tests import support


class TheIncludesAreTheInterfaces(unittest.TestCase):
    def test_each_header_a_machine_names_is_under_one_of_them(self):
        for header in ("static/StaticExecutionEngine.h", "sce/engine/procedures.h", "sce/forge/algorithm.h"):
            found = [d for d in support.tree_includes() if (d / header).is_file()]
            self.assertEqual(1, len(found), f"{header}: {found}")

    def test_a_linked_target_of_no_known_directory_is_an_error(self):
        with mock.patch.dict(support.INTERFACE_TARGETS):
            del support.INTERFACE_TARGETS["sce_forge_runtime"]
            with self.assertRaisesRegex(AssertionError, "sce_forge_runtime"):
                support.tree_includes()


if __name__ == "__main__":
    unittest.main()
