"""Public Python formatting follows the existing TypeScript JSON spelling."""

import pytest

from textprompts import Prompt
from textprompts.prompt_string import PromptString


@pytest.mark.parametrize(
    "value,expected",
    [
        (None, "null"),
        (True, "true"),
        (False, "false"),
        ([True, None, [1.0, 2], {}], "true,,1,2,[object Object]"),
        ({"nested": [1, 2]}, "[object Object]"),
        (1.0, "1"),
        (-0.0, "0"),
        (1e-6, "0.000001"),
        (1e-7, "1e-7"),
        (1e20, "100000000000000000000"),
        (1e21, "1e+21"),
        (9007199254740993, "9007199254740992"),
    ],
)
def test_both_format_entrypoints_use_portable_spelling(value, expected):
    assert (
        Prompt.from_string("{value}", metadata="allow").format(value=value) == expected
    )
    assert PromptString("{value}").format(value=value) == expected
