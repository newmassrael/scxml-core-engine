# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A callee no path may call is found below a root, the panic entry points among them.

The stack walk passes a panic over, since no machine runs on past one, so it cannot say
whether a path holds one. A list's walk by value whose drop indexed its slots put a
bounds-check panic in every owned projection of a codec's list (docs/adr/0180, D2), which only
a walk that looks for the callee itself sees. These cases hold `--refuse-callee` to that, over
disassembly written out by hand in the form `objdump -d -r -C` prints.
"""

import contextlib
import io
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from worst_case_stack import DEFAULT_IGNORED_CALLEES, Analysis, main, parse  # noqa: E402

# `probe::project` collects a list whose walk's drop indexes its slots, and unwraps; the drop
# tail-jumps to the bounds-check panic. `probe::clean` only unwraps, and the unwrap's own panic
# path reads a slice on its way. `probe::through_pointer` calls through a register.
DISASSEMBLY = """
00000000 <probe::project>:
       0:	push	{r7, lr}
       2:	bl	0 <runtime::collect>
			2: R_ARM_THM_CALL	runtime::collect
       6:	bl	0 <core::result::unwrap_failed>
			6: R_ARM_THM_CALL	core::result::unwrap_failed

00000000 <runtime::collect>:
       0:	push	{r4, lr}
       2:	bl	0 <<list::IntoIter as core::ops::drop::Drop>::drop>
			2: R_ARM_THM_CALL	<list::IntoIter as core::ops::drop::Drop>::drop

00000000 <<list::IntoIter as core::ops::drop::Drop>::drop>:
       0:	push	{r7, lr}
       2:	b.w	0 <core::panicking::panic_bounds_check>
			2: R_ARM_THM_JUMP24	core::panicking::panic_bounds_check

00000000 <probe::clean>:
       0:	push	{r7, lr}
       2:	bl	0 <core::result::unwrap_failed>
			2: R_ARM_THM_CALL	core::result::unwrap_failed

00000000 <core::result::unwrap_failed>:
       0:	push	{r7, lr}
       2:	bl	0 <core::slice::index::slice_end_index_len_fail>
			2: R_ARM_THM_CALL	core::slice::index::slice_end_index_len_fail

00000000 <probe::through_pointer>:
       0:	push	{r7, lr}
       2:	blx	r3
""".splitlines()

BOUNDS = r"^core::panicking::panic_bounds_check"
SLICE = r"^core::slice::index::\w*fail"
DROP = "<list::IntoIter as core::ops::drop::Drop>::drop"


def analysis(indirect=None, dispatch=()):
    return Analysis(parse(DISASSEMBLY), {}, DEFAULT_IGNORED_CALLEES, {}, indirect, dispatch)


class RefusedCallees(unittest.TestCase):
    def test_a_bounds_check_below_a_root_is_found_with_its_caller(self):
        found, unfollowed = analysis().refused_calls(["probe::project"], [BOUNDS, SLICE])
        self.assertEqual(found, [("probe::project", DROP, "core::panicking::panic_bounds_check")])
        self.assertEqual(unfollowed, [])

    def test_a_root_that_reaches_only_a_panic_it_ignores_is_clear(self):
        found, unfollowed = analysis().refused_calls(["probe::clean"], [BOUNDS])
        self.assertEqual((found, unfollowed), ([], []))

    def test_a_bounds_check_on_a_panics_own_path_is_the_panics(self):
        found, _ = analysis().refused_calls(["probe::clean", "probe::project"], [SLICE])
        self.assertEqual(found, [])

    def test_an_indirect_call_nothing_states_cannot_be_read(self):
        found, unfollowed = analysis().refused_calls(["probe::through_pointer"], [BOUNDS])
        self.assertEqual(found, [])
        self.assertEqual(unfollowed, [("probe::through_pointer", "probe::through_pointer")])

    def test_an_indirect_call_the_host_allowance_covers_is_the_hosts(self):
        found, unfollowed = analysis(indirect=0).refused_calls(["probe::through_pointer"], [BOUNDS])
        self.assertEqual((found, unfollowed), ([], []))

    def test_a_stated_trait_object_call_is_followed_to_the_check(self):
        stated = analysis(dispatch=[("probe::through_pointer", r"IntoIter as core::ops::drop::Drop")])
        found, unfollowed = stated.refused_calls(["probe::through_pointer"], [BOUNDS])
        self.assertEqual(
            found, [("probe::through_pointer", DROP, "core::panicking::panic_bounds_check")]
        )
        self.assertEqual(unfollowed, [])


class RefusedCalleeExit(unittest.TestCase):
    def run_main(self, *arguments):
        with tempfile.TemporaryDirectory() as room:
            path = os.path.join(room, "disassembly")
            with open(path, "w", encoding="utf-8") as out:
                out.write("\n".join(DISASSEMBLY) + "\n")
            with contextlib.redirect_stdout(io.StringIO()), \
                    contextlib.redirect_stderr(io.StringIO()) as said:
                code = main([path, "--min-functions", "1", *arguments])
        return code, said.getvalue()

    def test_a_refused_call_fails_the_run_naming_its_caller(self):
        code, said = self.run_main("--root", "probe::project", "--refuse-callee", BOUNDS)
        self.assertEqual(code, 4)
        self.assertIn(DROP, said)

    def test_a_path_with_no_refused_call_runs_on_to_its_stack(self):
        code, _ = self.run_main("--root", "probe::clean", "--refuse-callee", BOUNDS)
        self.assertEqual(code, 0)

    def test_without_a_refused_callee_the_bounds_check_is_passed_over(self):
        code, _ = self.run_main("--root", "probe::project")
        self.assertEqual(code, 0)


if __name__ == "__main__":
    unittest.main()
