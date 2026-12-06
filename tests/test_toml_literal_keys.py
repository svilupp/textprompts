from pathlib import Path
from typing import Literal

import pytest

from textprompts import Prompt, PromptMeta, PromptString, load_prompt, save_prompt
from textprompts.models import FlagDecl, VariableDecl


@pytest.mark.parametrize("format", ["toml", "yaml"])
def test_literal_extra_keys_round_trip(
    tmp_path: Path, format: Literal["toml", "yaml"]
) -> None:
    keys = ["team.name", "space key", 'quote"key', "slash\\key", "", "café", "bare_key"]
    extras = {key: {"nested.key": {"space key": "Support"}} for key in keys}
    prompt = Prompt(
        path=tmp_path / "input.txt",
        meta=PromptMeta(
            title="Literal keys",
            extras=extras,
            flags={"enabled": FlagDecl(kind="boolean", extras=extras)},
            variables={"name": VariableDecl(extras=extras)},
        ),
        prompt=PromptString("{name}{if enabled}yes{end}"),
    )
    path = tmp_path / "saved.txt"
    save_prompt(path, prompt, format=format)
    loaded = load_prompt(path, meta="allow")
    assert loaded.meta is not None
    assert loaded.meta.extras == extras
    assert loaded.meta.flags["enabled"].extras == extras
    assert loaded.meta.variables["name"].extras == extras
    assert loaded.format(name="Ada", flags={"enabled": True}) == "Adayes"


def test_toml_control_characters_round_trip(tmp_path: Path) -> None:
    escaped = r"\u0000\b\t\n\f\r\u000b\u001f\u007f"
    prompt = Prompt.from_string(
        f'---\nlabel = "{escaped}"\n---\nBody', metadata="allow"
    )
    path = tmp_path / "controls.toml"
    save_prompt(path, prompt, format="toml")

    loaded = load_prompt(path, metadata="allow", frontmatter_format="toml")
    assert loaded.meta.extras["label"] == "\0\b\t\n\f\r\v\x1f\x7f"
