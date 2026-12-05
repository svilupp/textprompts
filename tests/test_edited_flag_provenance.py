"""Metadata authored after loading must survive save/reload."""

import pytest

from textprompts import Prompt, save_prompt
from textprompts.errors import FormatError
from textprompts.models import FlagDecl

BODY = "{switch tier}{case free}FREE{else}OTHER{end}{if enabled}YES{end}"


@pytest.mark.parametrize("format", ["toml", "yaml"])
@pytest.mark.parametrize("edit", ["replace", "values", "description", "extras"])
def test_new_and_edited_declarations_are_authored(tmp_path, format, edit):
    prompt = Prompt.from_string(BODY, metadata="allow")
    prompt.meta.flags["new_flag"] = FlagDecl(kind="boolean", description="Added")
    if edit == "replace":
        prompt.meta.flags["tier"] = FlagDecl(
            kind="enum", values=("free", "trial"), description="Replaced"
        )
    elif edit == "values":
        prompt.meta.flags["tier"].values = ("free", "trial")
    elif edit == "description":
        prompt.meta.flags["tier"].description = "Edited"
    else:
        prompt.meta.flags["tier"].extras["owner"] = "Edited"
    path = tmp_path / "saved.txt"
    save_prompt(path, prompt, format=format)
    reloaded = Prompt.from_path(path, metadata="allow")
    assert set(reloaded._validation_meta.flags) == {"tier", "new_flag"}
    assert reloaded.meta.flags["tier"] == prompt.meta.flags["tier"]
    assert reloaded.meta.flags["new_flag"] == prompt.meta.flags["new_flag"]
    assert "enabled" in reloaded.meta.flags
    assert reloaded.format(flags={"tier": "free", "enabled": True}) == "FREEYES"
    with pytest.raises(FormatError) as error:
        reloaded.format(flags={"tier": "other", "enabled": True})
    assert error.value.code == "E_INVALID_FLAG_VALUE"
    assert set(prompt.meta.flags["tier"].model_dump()) == {
        "kind",
        "values",
        "description",
        "extras",
    }


@pytest.mark.parametrize("format", ["toml", "yaml"])
def test_unchanged_inference_and_authored_deletions(tmp_path, format):
    prompt = Prompt.from_string(
        '---\n[flags.unused]\ntype = "boolean"\n---\n' + BODY, metadata="allow"
    )
    del prompt.meta.flags["unused"]
    path = tmp_path / "saved.txt"
    save_prompt(path, prompt, format=format)
    reloaded = Prompt.from_path(path, metadata="allow")
    assert not reloaded._validation_meta.flags
    assert reloaded.format(flags={"tier": "trial", "enabled": True}) == "OTHERYES"


@pytest.mark.parametrize("format", ["toml", "yaml"])
@pytest.mark.parametrize(
    "action", ["alias", "rename", "transfer", "replace_other_inferred"]
)
def test_provenance_is_scoped_to_prompt_name_and_record(tmp_path, format, action):
    source = Prompt.from_string("{if original}YES{end}", metadata="allow")
    declaration = source.meta.flags["original"]
    if action in {"alias", "rename"}:
        target = source
        target.meta.flags["new_name"] = source.meta.flags["original"]
        if action == "rename":
            del target.meta.flags["original"]
        authored_name = "new_name"
    elif action == "transfer":
        target = Prompt.from_string("Body", metadata="allow")
        target.meta.flags["original"] = source.meta.flags["original"]
        authored_name = "original"
    else:
        target = Prompt.from_string("{if original}TARGET{end}", metadata="allow")
        target.meta.flags["original"] = source.meta.flags["original"]
        authored_name = "original"
    path = tmp_path / "saved.txt"
    save_prompt(path, target, format=format)
    reloaded = Prompt.from_path(path, metadata="allow")
    assert set(reloaded._validation_meta.flags) == {authored_name}
    assert reloaded.meta.flags[authored_name] == declaration
