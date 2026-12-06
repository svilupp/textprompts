"""Each implicit switch must accept the supplied value independently."""

from itertools import product

import pytest

from textprompts import Prompt, PromptString
from textprompts.errors import FormatError

SHAPES = [
    (cases, fallback)
    for cases in (("free",), ("pro",), ("free", "pro"))
    for fallback in (False, True)
]


def switch(cases, fallback):
    return (
        "{switch tier}"
        + "".join("{case " + case + "}" + case for case in cases)
        + ("{else}OTHER" if fallback else "")
        + "{end}"
    )


@pytest.mark.parametrize(
    "left,right,value", list(product(SHAPES, SHAPES, ("free", "pro", "trial")))
)
def test_occurrences_agree_with_independent_evaluation(left, right, value):
    body = switch(*left) + "|" + switch(*right)
    prompt = Prompt.from_string(body)
    acceptable = all(value in cases or fallback for cases, fallback in (left, right))
    for renderer in (prompt.format, prompt.prompt.format, PromptString(body).format):
        if acceptable:
            expected = "|".join(
                value if value in cases else "OTHER" for cases, _ in (left, right)
            )
            assert renderer(flags={"tier": value}) == expected
        else:
            with pytest.raises(FormatError) as error:
                renderer(flags={"tier": value})
            assert error.value.code == "E_INVALID_FLAG_VALUE"


def test_inactive_occurrence_still_requires_a_matching_case():
    prompt = Prompt.from_string(
        "{if active}{switch tier}{case pro}PRO{end}{end}|{switch tier}{case free}FREE{else}OTHER{end}"
    )
    with pytest.raises(FormatError) as error:
        prompt.format(flags={"active": False, "tier": "free"})
    assert error.value.code == "E_INVALID_FLAG_VALUE"
