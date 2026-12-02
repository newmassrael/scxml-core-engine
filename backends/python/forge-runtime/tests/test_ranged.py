# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""An integer a host answers an input of a range in is a value of the class of
that range (docs/adr/0172, D1a): made only within it, so no number past the
range reaches the machine."""

import unittest

from sce_forge_runtime.ranged import Ranged


class _Lease(Ranged):
    LEAST = 1000
    MOST = 3_600_000


class _Small(Ranged):
    LEAST = -5
    MOST = 5


class ARangedIntegerHoldsOnlyItsRange(unittest.TestCase):
    def test_a_number_within_the_range_is_made_and_read_back(self) -> None:
        for value in (1000, 30_000, 3_600_000):
            with self.subTest(value=value):
                held = _Lease(value)
                self.assertIsInstance(held, int)
                self.assertEqual(held, value)
                self.assertEqual(held.get(), value)
                self.assertIs(type(held.get()), int)
                self.assertEqual(_Lease.new(value), value)

    def test_a_number_outside_the_range_is_no_value_of_the_class(self) -> None:
        for value in (0, 999, 3_600_001, (1 << 64) - 1):
            with self.subTest(value=value):
                with self.assertRaises(ValueError):
                    _Lease(value)
                self.assertIsNone(_Lease.new(value))

    def test_a_range_about_zero_holds_its_negative_numbers(self) -> None:
        for value in (-5, -1, 0, 5):
            with self.subTest(value=value):
                self.assertEqual(_Small(value), value)
                self.assertEqual(_Small.new(value), value)

    def test_a_number_past_either_end_of_a_range_about_zero_is_refused(self) -> None:
        for value in (-6, 6):
            with self.subTest(value=value):
                with self.assertRaises(ValueError):
                    _Small(value)
                self.assertIsNone(_Small.new(value))

    def test_what_new_makes_is_a_value_of_the_class(self) -> None:
        self.assertIsInstance(_Lease.new(1000), _Lease)

    def test_a_number_of_another_kind_is_refused(self) -> None:
        with self.assertRaises(TypeError):
            _Lease(1000.0)  # type: ignore[arg-type]
        with self.assertRaises(TypeError):
            _Lease.new("1000")  # type: ignore[arg-type]

    def test_the_base_class_holds_any_unsigned_64_bit_number(self) -> None:
        self.assertEqual(Ranged(0), 0)
        self.assertEqual(Ranged((1 << 64) - 1), (1 << 64) - 1)
        with self.assertRaises(ValueError):
            Ranged(-1)
        with self.assertRaises(ValueError):
            Ranged(1 << 64)


if __name__ == "__main__":
    unittest.main()
