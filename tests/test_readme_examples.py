"""Keep the published formatting examples executable."""

from pathlib import Path


def test_readme_formatting_examples(capsys):
    readme = (Path(__file__).resolve().parents[1] / "README.md").read_text()
    for heading, expected in (
        ("### Safe String Formatting", "E_MISSING_VARIABLE"),
        ("### `PromptString`", "Hello {name}, you are {role}"),
    ):
        section = readme.split(heading, 1)[1]
        example = section.split("```python\n", 1)[1].split("\n```", 1)[0]
        exec(compile(example, "README.md", "exec"), {})
        assert expected in capsys.readouterr().out
