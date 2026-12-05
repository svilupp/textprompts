"""Python method receivers must not reserve a valid template name."""

from textprompts import Prompt
from textprompts.prompt_string import PromptString


def test_self_is_a_variable_on_both_format_entrypoints():
    prompt = Prompt.from_string("{self}|{person}")
    assert prompt.format(self="SELF", person="PERSON") == "SELF|PERSON"
    assert prompt.prompt.format(self="SELF", person="PERSON") == "SELF|PERSON"
    assert PromptString("{self}").format(self="SELF") == "SELF"
