"""Run the Python side of the Rust save/reopen compatibility test."""

import json
import sys
from pathlib import Path
from typing import Any

from textprompts import FormatError, Prompt, TextPromptsError, load_prompt, save_prompt


def observe(prompt: Prompt, inputs: list[dict[str, Any]]) -> dict[str, Any]:
    meta = prompt.meta
    assert meta is not None
    outcomes = []
    for values in inputs:
        try:
            outcomes.append(["ok", prompt.format(**values)])
        except FormatError as error:
            outcomes.append(["error", "format", error.code])
    return {
        "body": str(prompt),
        "meta": meta.model_dump(mode="json"),
        "outcomes": outcomes,
    }


def inspect(request: dict[str, Any]) -> dict[str, Any]:
    prompt = load_prompt(request["path"], metadata="allow")
    if request["edit_tier"]:
        assert prompt.meta is not None
        prompt.meta.flags["tier"].description = "Edited plan"
        prompt.meta.flags["tier"].extras["review"] = "explicitly authored"
    before = observe(prompt, request["inputs"])
    saved = None
    reopened = None
    if request["save"]:
        try:
            save_prompt(request["save"], prompt, format=request["format"])
            saved = {"ok": True}
            if request["edit_tier"]:
                reopened = observe(
                    load_prompt(request["save"], metadata="allow"), request["inputs"]
                )
        except TextPromptsError as error:
            saved = {
                "ok": False,
                "name": type(error).__name__,
                "message": str(error),
            }
    return {
        "view": before,
        "save": saved,
        "reopened": reopened,
    }


requests = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
print(json.dumps([inspect(request) for request in requests]))
