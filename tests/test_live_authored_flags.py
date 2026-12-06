"""Both public renderers and persistence use live authored declarations."""

from itertools import product

import pytest

from textprompts import Prompt, save_prompt
from textprompts.errors import FormatError

BODY = "{switch tier}{case free}FREE{else}OTHER{end}"
HEADER = '---\n[flags.tier]\ntype = "enum"\nvalues = ["free"]\n---\n'


def outcome(renderer, value):
    try:
        return renderer(flags={"tier": value})
    except FormatError as error:
        return error.code


@pytest.mark.parametrize(
    "authored,edit,copy,format",
    list(
        product(
            (False, True),
            ("unchanged", "describe", "delete"),
            (False, True),
            ("toml", "yaml"),
        )
    ),
)
def test_live_declarations_match_saved_declarations(
    tmp_path, authored, edit, copy, format
):
    original = Prompt.from_string((HEADER if authored else "") + BODY)
    prompt = original.model_copy(deep=True) if copy else original
    if edit == "describe":
        prompt.meta.flags["tier"].description = "Plan"
    elif edit == "delete":
        del prompt.meta.flags["tier"]
    declared = edit == "describe" or (authored and edit != "delete")
    expected = ["FREE", "E_INVALID_FLAG_VALUE" if declared else "OTHER"]
    for renderer in (prompt.format, prompt.prompt.format):
        assert [outcome(renderer, value) for value in ("free", "trial")] == expected
    path = tmp_path / "saved.txt"
    save_prompt(path, prompt, format=format)
    reloaded = Prompt.from_path(path)
    for renderer in (reloaded.format, reloaded.prompt.format):
        assert [outcome(renderer, value) for value in ("free", "trial")] == expected
    assert ("flags" in path.read_text()) == declared
    if copy:
        assert original.meta.flags["tier"].description is None
