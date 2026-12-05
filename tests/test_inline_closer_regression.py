"""Inline separators and closers must share the opener's physical line."""

import pytest

from textprompts import Prompt
from textprompts.errors import ParseError


@pytest.mark.parametrize(
    "body",
    [
        "Start {if show}a\n{last}{end}",
        "Start {if show}a\n{last}{else}b{end}",
        "Start {if show}a\n{if inner}X{end}{end}",
        "Start {switch tier}{case free}a\n{last}{end}",
        "Start {switch tier}{case free}a\n{last}{else}b{end}",
        "Start {switch tier}{case free}a\n{last}{case pro}b{end}",
    ],
)
def test_inline_keyword_line_is_checked_against_opener(body):
    with pytest.raises(ParseError) as error:
        Prompt.from_string(body)
    assert error.value.code == "E_MIXED_FORM"
    assert error.value.line == 2
    prompt = Prompt.from_string(body.replace("\n", ""))
    assert prompt.format(
        last="Z", flags={"show": True, "inner": True, "tier": "free"}
    ).startswith("Start ")
