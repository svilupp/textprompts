"""Loaded PromptString formatting preserves its authored enum contract."""

import pytest

from textprompts import Prompt
from textprompts.errors import FormatError
from textprompts.prompt_string import PromptString

BODY = "{switch tier}{case free}FREE{else}OTHER{end}"
DECLARED = '---\n[flags.tier]\ntype = "enum"\nvalues = ["free"]\n---\n' + BODY


@pytest.mark.parametrize("from_file", [False, True])
def test_loaded_string_uses_authored_declarations(tmp_path, from_file):
    if from_file:
        path = tmp_path / "prompt.txt"
        path.write_text(DECLARED)
        prompt = Prompt.from_path(path, metadata="allow")
    else:
        prompt = Prompt.from_string(DECLARED, metadata="allow")
    for format_prompt in (prompt.format, prompt.prompt.format):
        assert format_prompt(flags={"tier": "free"}) == "FREE"
        with pytest.raises(FormatError) as error:
            format_prompt(flags={"tier": "trial"})
        assert error.value.code == "E_INVALID_FLAG_VALUE"
    implicit = Prompt.from_string(BODY, metadata="allow")
    assert implicit.prompt.format(flags={"tier": "trial"}) == "OTHER"
    assert PromptString(BODY).format(flags={"tier": "trial"}) == "OTHER"
