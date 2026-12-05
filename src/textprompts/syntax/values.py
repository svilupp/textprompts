"""Portable variable spelling matching JavaScript String for JSON values."""

from __future__ import annotations

import math
from collections.abc import Mapping
from typing import Any


def _number_string(value: int | float) -> str:
    # JSON numbers use the reference port's IEEE-754 binary64 representation.
    try:
        number = float(value)
    except OverflowError:
        return "-Infinity" if value < 0 else "Infinity"
    if math.isnan(number):
        return "NaN"
    if math.isinf(number):
        return "-Infinity" if number < 0 else "Infinity"
    if number == 0:
        return "0"
    sign = "-" if number < 0 else ""
    mantissa, _, exponent = repr(abs(number)).partition("e")
    raw = mantissa.replace(".", "")
    leading = len(raw) - len(raw.lstrip("0"))
    point = len(mantissa.split(".")[0]) + int(exponent or "0") - leading
    digits = raw.lstrip("0").rstrip("0")
    if 0 < point <= 21:
        if point >= len(digits):
            return sign + digits + "0" * (point - len(digits))
        return sign + digits[:point] + "." + digits[point:]
    if -6 < point <= 0:
        return sign + "0." + "0" * -point + digits
    fraction = "." + digits[1:] if len(digits) > 1 else ""
    return sign + digits[0] + fraction + "e" + f"{point - 1:+d}"


def variable_string(value: Any) -> str:
    """Convert JSON values using the v2 TypeScript reference spelling.

    Array null elements become empty fields; nested arrays use the same
    comma join recursively. Objects use the plain-object String spelling.
    Native values outside the JSON subset retain Python's str behavior.
    """
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return _number_string(value)
    if isinstance(value, list):
        return ",".join("" if item is None else variable_string(item) for item in value)
    if isinstance(value, Mapping):
        return "[object Object]"
    return str(value)
