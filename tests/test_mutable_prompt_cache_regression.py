"""Prompt formatting follows the current mutable body."""

import pytest

from textprompts import Prompt
from textprompts.errors import FormatError, ParseError
from textprompts.prompt_string import PromptString


@pytest.mark.parametrize("loaded", [True, False])
def test_body_reassignment_invalidates_cached_ast(loaded):
    prompt = (
        Prompt.from_string("OLD {old}")
        if loaded
        else Prompt(path=None, meta=None, prompt=PromptString("OLD {old}"))
    )
    assert prompt.format(old="one") == "OLD one"
    prompt.prompt = PromptString("NEW {new}")
    assert str(prompt) == "NEW {new}"
    with pytest.raises(FormatError) as error:
        prompt.format(old="one")
    assert error.value.code == "E_MISSING_VARIABLE"
    assert prompt.format(new="two") == "NEW two"
    prompt.prompt = PromptString("{if enabled}YES{else}NO{end}")
    assert prompt.format(flags={"enabled": True}) == "YES"
    prompt.prompt = PromptString("{if enabled}broken")
    with pytest.raises(ParseError):
        prompt.format(flags={"enabled": True})
