"""YAML scalar resolution must preserve legal on/off identifiers."""

import pytest
import yaml

from textprompts import Prompt
from textprompts.errors import FrontmatterError


@pytest.mark.parametrize("name", ["on", "off", "yes", "no", "ON", "Off"])
@pytest.mark.parametrize("quoted", [False, True])
def test_yaml_boolean_like_flag_names(name, quoted):
    key = f'"{name}"' if quoted else name
    prompt = Prompt.from_string(
        f"---\nflags:\n  {key}:\n    type: boolean\nsettings:\n  enabled: true\n  disabled: false\n---\n"
        f"{{if {name}}}ON{{else}}OFF{{end}}",
        metadata="allow",
        frontmatter_format="yaml",
    )
    assert prompt.format(flags={name: True}) == "ON"
    assert prompt.meta.extras["settings"] == {"enabled": True, "disabled": False}
    assert yaml.safe_load("on: yes") == {True: True}  # no global resolver mutation


@pytest.mark.parametrize("section", ["flags", "variables"])
def test_non_string_schema_keys_raise_typed_error(section):
    with pytest.raises(FrontmatterError) as error:
        Prompt.from_string(f"---\n{section}:\n  123: {{}}\n---\nBody", metadata="allow")
    assert error.value.code == "E_INVALID_IDENTIFIER"
