"""Whitespace between inline tags must not turn them into block keywords."""

import pytest

from textprompts import Prompt


@pytest.mark.parametrize("gap", [" ", "\t", "  \t"])
def test_inline_whitespace_keeps_neighboring_tags(gap):
    prompt = Prompt.from_string(
        "{first}" + gap + "{if show}" + gap + "{last}" + gap + "{end}"
    )
    assert (
        prompt.format(first="A", last="B", flags={"show": True})
        == "A" + gap * 2 + "B" + gap
    )
    assert prompt.format(first="A", last="B", flags={"show": False}) == "A" + gap
    assert (
        Prompt.from_string("{if show}\nYES\n{end}").format(flags={"show": True})
        == "YES\n"
    )
