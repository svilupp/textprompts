"""Replacing a Python body preserves its prompt's metadata contract."""

import pytest

from textprompts import Prompt, PromptString, save_prompt
from textprompts.errors import FormatError, SemanticError
from textprompts.models import FlagDecl, PromptMeta

HEADER = '---\ntitle="T"\ndescription="D"\nversion="1"\n[flags.tier]\ntype="enum"\nvalues=["free", "pro"]\ndescription="Plan"\n---\n'
BODY = "{switch tier}{case free}FREE{else}OTHER{end}"


@pytest.mark.parametrize("copy", [False, True])
@pytest.mark.parametrize("format", ["toml", "yaml"])
def test_replacement_binds_both_renderers_and_survives_reload(tmp_path, copy, format):
    prompt = Prompt.from_string(HEADER + BODY, metadata="strict")
    if copy:
        prompt = prompt.model_copy(deep=True)
    prompt.prompt = PromptString("NEW " + BODY)
    for target in (prompt, prompt.prompt):
        assert target.format(flags={"tier": "free"}) == "NEW FREE"
        with pytest.raises(FormatError) as error:
            target.format(flags={"tier": "trial"})
        assert error.value.code == "E_INVALID_FLAG_VALUE"
    path = tmp_path / "saved.txt"
    save_prompt(path, prompt, format=format)
    reloaded = Prompt.from_path(path, metadata="strict")
    for target in (reloaded, reloaded.prompt):
        assert target.format(flags={"tier": "free"}) == "NEW FREE"
        with pytest.raises(FormatError) as error:
            target.format(flags={"tier": "trial"})
        assert error.value.code == "E_INVALID_FLAG_VALUE"


@pytest.mark.parametrize(
    "body,code,flags",
    [
        ("{if other}YES{end}", "E_UNDECLARED_FLAG", {"other": True}),
        ("{if tier}YES{end}", "E_FLAG_USED_AS_BOTH_IF_AND_SWITCH", {"tier": True}),
        (
            "{switch tier}{case trial}TRIAL{else}OTHER{end}",
            "E_INVALID_CASE_VALUE",
            {"tier": "trial"},
        ),
        (
            "{switch tier}{case free}FREE{end}",
            "E_NON_EXHAUSTIVE_SWITCH",
            {"tier": "free"},
        ),
    ],
)
def test_replacements_apply_the_same_reconciliation_as_strict_loading(
    tmp_path, body, code, flags
):
    with pytest.raises(SemanticError) as fresh:
        Prompt.from_string(HEADER + body, metadata="strict")
    assert fresh.value.code == code
    prompt = Prompt.from_string(HEADER + BODY, metadata="strict")
    prompt.prompt = PromptString(body)
    for target in (prompt, prompt.prompt):
        with pytest.raises(SemanticError) as error:
            target.format(flags=flags)
        assert error.value.code == code
    path = tmp_path / "saved.txt"
    save_prompt(path, prompt)
    with pytest.raises(SemanticError) as reloaded:
        Prompt.from_path(path, metadata="strict")
    assert reloaded.value.code == code


def test_public_constructor_and_string_assignment_bind_the_body():
    prompt = Prompt(
        path=None,
        meta=PromptMeta(flags={"tier": FlagDecl(kind="enum", values=("free",))}),
        prompt=BODY,
    )
    for replacement in (None, "NEW " + BODY, PromptString("NEW " + BODY)):
        if replacement is not None:
            prompt.prompt = replacement
        for target in (prompt, prompt.prompt):
            with pytest.raises(FormatError) as error:
                target.format(flags={"tier": "trial"})
            assert error.value.code == "E_INVALID_FLAG_VALUE"
    prompt.meta = PromptMeta()
    assert prompt.prompt.format(flags={"tier": "trial"}) == "NEW OTHER"
    prompt.meta = None
    assert prompt.prompt.format(flags={"tier": "trial"}) == "NEW OTHER"


@pytest.mark.parametrize("deep", [False, True])
@pytest.mark.parametrize("use_update", [False, True])
def test_copy_with_replaced_metadata_isolates_both_formatters(deep, use_update):
    original = Prompt.from_string(HEADER + BODY, metadata="strict")
    edited_meta = original.meta.model_copy(deep=True)
    edited_meta.flags["tier"].values += ("trial",)
    if use_update:
        copied = original.model_copy(update={"meta": edited_meta}, deep=deep)
    else:
        copied = original.model_copy(deep=deep)
        copied.meta = edited_meta

    for target in (original, original.prompt):
        with pytest.raises(FormatError) as error:
            target.format(flags={"tier": "trial"})
        assert error.value.code == "E_INVALID_FLAG_VALUE"
    for target in (copied, copied.prompt):
        assert target.format(flags={"tier": "trial"}) == "OTHER"


@pytest.mark.parametrize("deep", [False, True])
@pytest.mark.parametrize("as_prompt_string", [False, True])
def test_copy_with_replaced_body_binds_both_formatters(deep, as_prompt_string):
    original = Prompt.from_string(HEADER + BODY, metadata="strict")
    body = "NEW " + BODY
    if as_prompt_string:
        body = PromptString(body)
    changed = original.model_copy(update={"prompt": body}, deep=deep)

    for target in (changed, changed.prompt):
        assert target.format(flags={"tier": "free"}) == "NEW FREE"
        with pytest.raises(FormatError) as error:
            target.format(flags={"tier": "trial"})
        assert error.value.code == "E_INVALID_FLAG_VALUE"
    assert original.prompt.format(flags={"tier": "free"}) == "FREE"
