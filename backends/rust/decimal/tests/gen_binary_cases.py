#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The cases of a change of radix of a decimal (docs/adr/0162, D7 and D13).

Prints `binary_cases.txt` beside this file, the cases
`a_decimal_changes_radix_as_the_cases_say.rs` holds the crate to; `--check`
compares the printed text with the file and exits 1 where they differ.

Each case is computed from the exact value, with Python's integers and
`fractions.Fraction`, never through the crate:

- `to_float64 <coefficient> <scale> <bits>`: the binary64 nearest the decimal,
  `float(Fraction(coefficient, 10**scale))`, which rounds correctly, a tie to
  the even one;
- `to_float32 <coefficient> <scale> <bits>`: the binary32 nearest it, rounded
  here from the exact fraction (a binary64 rounded again to binary32 would
  round twice);
- `to_decimal64 <bits> <scale> <precision> <mode> <answer>` and
  `to_decimal32 ...`: the binary number's exact value at the scale, rounded
  once by the mode's carrier (0 ties_to_even, 1 ties_to_away, 2
  toward_positive, 3 toward_negative, 4 toward_zero); the answer is the
  coefficient, `overflow` past the precision, or `precondition` for a NaN or
  an infinity. Each rounding is also asked of Python's `decimal` module, a
  second implementation of the same modes, and the two must agree.
"""

import decimal
import math
import random
import struct
import sys
from fractions import Fraction
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUTPUT = HERE / "binary_cases.txt"
MOST = 10**38 - 1
HALF = Fraction(1, 2)
MODES = (
    decimal.ROUND_HALF_EVEN,
    decimal.ROUND_HALF_UP,
    decimal.ROUND_CEILING,
    decimal.ROUND_FLOOR,
    decimal.ROUND_DOWN,
)


def rounded(x: Fraction, mode: int) -> int:
    """`x` rounded to an integer by the mode whose carrier is `mode`."""
    floor = math.floor(x)
    rest = x - floor
    if mode in (0, 1):
        if rest < HALF:
            return floor
        if rest > HALF:
            return floor + 1
        if mode == 1:
            return floor + 1 if x >= 0 else floor
        return floor if floor % 2 == 0 else floor + 1
    if mode == 2:
        return math.ceil(x)
    if mode == 3:
        return floor
    return floor if x >= 0 else math.ceil(x)


def witnessed(x: Fraction, mode: int) -> int:
    """`rounded(x, mode)`, held to Python's `decimal` module."""
    ours = rounded(x, mode)
    context = decimal.Context(prec=2000, rounding=MODES[mode])
    exact = context.divide(decimal.Decimal(x.numerator), decimal.Decimal(x.denominator))
    theirs = int(exact.quantize(decimal.Decimal(1), rounding=MODES[mode], context=context))
    if ours != theirs:
        raise SystemExit(f"the modes disagree on {x} under {mode}: {ours} and {theirs}")
    return ours


def bits64(value: float) -> str:
    return struct.pack(">d", value).hex()


def float64(bits: str) -> float:
    return struct.unpack(">d", bytes.fromhex(bits))[0]


def float32(bits: str) -> float:
    return struct.unpack(">f", bytes.fromhex(bits))[0]


def nearest_binary32(x: Fraction) -> str:
    """The bits of the binary32 nearest `x`, a tie to the even one."""
    negative = x < 0
    x = abs(x)
    if x == 0:
        return f"{(int(negative) << 31):08x}"
    exponent = x.numerator.bit_length() - x.denominator.bit_length() - 24
    while x / Fraction(2) ** exponent >= 2**24:
        exponent += 1
    while x / Fraction(2) ** exponent < 2**23:
        exponent -= 1
    exponent = max(exponent, -149)
    significand = rounded(x / Fraction(2) ** exponent, 0)
    if significand == 2**24:
        significand //= 2
        exponent += 1
    if exponent > 104:
        raise SystemExit(f"{x} is past every binary32")
    if significand < 2**23:
        word = significand
    else:
        word = ((exponent + 150) << 23) | (significand - 2**23)
    return f"{(int(negative) << 31) | word:08x}"


def to_decimal(value: float, scale: int, precision: int, mode: int) -> str:
    if math.isnan(value) or math.isinf(value):
        return "precondition"
    coefficient = witnessed(Fraction(value) * 10**scale, mode)
    if abs(coefficient) > 10**precision - 1:
        return "overflow"
    return str(coefficient)


def decimals(draw: random.Random):
    fixed = [
        (1, 1), (2, 1), (3, 1), (1, 2), (5, 1), (25, 1), (-25, 1), (0, 0), (0, 5),
        (1, 38), (2, 38), (5, 38), (12, 38), (MOST, 0), (-MOST, 0), (MOST, 38),
        (-MOST, 38), (9007199254740993, 0), (9007199254740995, 0), (9007199254740997, 0),
        (16777217, 0), (16777219, 0), (33554435, 0), (95000000, 6), (123456789, 4),
        (-31415926535897932384626433832795028841, 37), (11754943508222875079687365372222456778, 38),
        (14012984643248170709237295832899161312, 38), (7, 0), (-7, 3),
    ]
    yield from fixed
    for _ in range(200):
        precision = draw.randint(1, 38)
        scale = draw.randint(0, precision)
        yield draw.randint(-(10**precision - 1), 10**precision - 1), scale


def binaries64(draw: random.Random):
    fixed = [
        0.1, 0.2, 0.3, 1 / 3, 2.5, -2.5, 0.5, 1.5, -0.5, 0.125, -0.125, 0.015625, 1e20,
        1e38, 1.7e38, 1e39, 5e-324, -5e-324, 2.2250738585072014e-308, 1.7976931348623157e308,
        math.inf, -math.inf, math.nan, -0.0, 0.0, 123.456, 9007199254740993.0, 0.95, 94.99999999999888,
    ]
    for value in fixed:
        yield bits64(value), True
    for _ in range(60):
        yield f"{draw.getrandbits(64):016x}", False
    for _ in range(40):
        yield bits64(draw.uniform(-1e6, 1e6)), False


def binaries32(draw: random.Random):
    fixed = [0.1, 0.5, 2.5, -2.5, 16777216.0, 3.4028234663852886e38, 1.401298464324817e-45,
             1.1754943508222875e-38, math.inf, -math.inf, math.nan, -0.0]
    for value in fixed:
        yield struct.pack(">f", value).hex()
    for _ in range(60):
        yield f"{draw.getrandbits(32):08x}"


def cases() -> str:
    draw = random.Random(162)
    lines = [
        "# The cases of a change of radix of a decimal (docs/adr/0162, D7, D13).",
        "# Printed by gen_binary_cases.py beside this file; never edited by hand.",
    ]
    for coefficient, scale in decimals(draw):
        exact = Fraction(coefficient, 10**scale)
        lines.append(f"to_float64 {coefficient} {scale} {bits64(float(exact))}")
        lines.append(f"to_float32 {coefficient} {scale} {nearest_binary32(exact)}")
    scales = (0, 1, 2, 5, 17, 20, 38)
    for index, (bits, every_mode) in enumerate(binaries64(draw)):
        value = float64(bits)
        for scale in scales:
            modes = range(5) if every_mode else ((scale + index) % 5,)
            for mode in modes:
                precision = 38 if (scale + mode) % 3 else 3
                answer = to_decimal(value, scale, precision, mode)
                lines.append(f"to_decimal64 {bits} {scale} {precision} {mode} {answer}")
    for bits in binaries32(draw):
        value = float32(bits)
        for scale in scales:
            mode = scale % 5
            answer = to_decimal(value, scale, 38, mode)
            lines.append(f"to_decimal32 {bits} {scale} 38 {mode} {answer}")
    return "\n".join(lines) + "\n"


def main() -> int:
    text = cases()
    if sys.argv[1:] == ["--check"]:
        if OUTPUT.read_text(encoding="utf-8") != text:
            print(f"{OUTPUT} is not what gen_binary_cases.py prints", file=sys.stderr)
            return 1
        return 0
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
