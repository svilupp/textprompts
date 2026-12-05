"""Saving preserves authored declarations without promoting inferred flags."""

from itertools import product

import pytest

from textprompts import Prompt, save_prompt
from textprompts.errors import FormatError
from textprompts.models import FlagDecl, PromptMeta
from textprompts.prompt_string import PromptString


def outcome(prompt, value):
    try:
        return prompt.format(flags={"tier": value})
    except FormatError as error:
        return error.code


@pytest.mark.parametrize(
    "authored,fallback,value,format",
    list(product((False, True), (False, True), ("free", "trial"), ("toml", "yaml"))),
)
def test_bounded_round_trip_contract(tmp_path, authored, fallback, value, format):
    header = (
        '---\n[flags.tier]\ntype = "enum"\nvalues = ["free"]\ndescription = "Plan"\ncustom = "kept"\n[variables.person]\ndescription = "Name"\n---\n'
        if authored
        else ""
    )
    body = (
        "{switch tier}{case free}case"
        + ("{else}fallback" if fallback else "")
        + "{end}"
    )
    prompt = Prompt.from_string(header + body, metadata="allow")
    before = outcome(prompt, value)
    path = tmp_path / "saved.txt"
    save_prompt(path, prompt, format=format)
    reloaded = Prompt.from_path(path, metadata="allow")
    assert outcome(reloaded, value) == before
    assert ("tier" in reloaded._validation_meta.flags) == authored
    assert "tier" in prompt.meta.flags
    assert "tier" in reloaded.meta.flags
    if authored:
        assert reloaded.meta.flags["tier"] == prompt.meta.flags["tier"]
        assert reloaded.meta.variables == prompt.meta.variables


@pytest.mark.parametrize("format", ["toml", "yaml"])
def test_manual_authored_schema_and_inferred_boolean(tmp_path, format):
    path = tmp_path / "saved.txt"
    manual = Prompt(
        path=None,
        meta=PromptMeta(flags={"tier": FlagDecl(kind="enum", values=("free",))}),
        prompt=PromptString("{switch tier}{case free}case{else}fallback{end}"),
    )
    save_prompt(path, manual, format=format)
    assert (
        outcome(Prompt.from_path(path, metadata="allow"), "trial")
        == "E_INVALID_FLAG_VALUE"
    )
    implicit = Prompt.from_string("{if enabled}YES{end}", metadata="allow")
    save_prompt(path, implicit, format=format)
    reloaded = Prompt.from_path(path, metadata="allow")
    assert reloaded.format(flags={"enabled": True}) == "YES"
    assert "enabled" in reloaded.meta.flags
    assert not reloaded._validation_meta.flags
