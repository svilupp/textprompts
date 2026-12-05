"""Each switch must cover its declared enum independently."""

from itertools import product

import pytest

from textprompts import Prompt
from textprompts.errors import SemanticError

HEADER = """---
title = "Coverage"
description = "Coverage"
version = "1"
[flags.tier]
type = "enum"
values = ["free", "pro"]
description = "Plan"
---
"""


def test_each_switch_is_exhaustive():
    variants = []
    for cases, fallback in product(
        (("free",), ("pro",), ("free", "pro")), (False, True)
    ):
        body = "{switch tier}" + "".join(
            "{case " + case + "}" + case.upper() for case in cases
        )
        variants.append(
            (
                body + ("{else}OTHER" if fallback else "") + "{end}",
                fallback or len(cases) == 2,
            )
        )
    for (left, left_valid), (right, right_valid) in product(variants, repeat=2):
        content = HEADER + left + "|" + right
        if left_valid and right_valid:
            prompt = Prompt.from_string(content, metadata="strict")
            for tier in ("free", "pro"):
                assert all(prompt.format(flags={"tier": tier}).split("|"))
        else:
            with pytest.raises(SemanticError) as error:
                Prompt.from_string(content, metadata="strict")
            assert error.value.code == "E_NON_EXHAUSTIVE_SWITCH"
