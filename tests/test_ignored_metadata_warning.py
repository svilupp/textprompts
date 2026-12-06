import warnings

import pytest

from textprompts import config, load_prompt


@pytest.mark.parametrize(
    "source",
    [
        "plain text\n",
        "--- heading\ntext\n---\n",
        "---\nNo closing delimiter\n",
        '---\ntitle = "a---b"\n',
        "---\ntext\n--- trailing text\n",
        "---\ntext\n ---\n",
    ],
)
def test_ignore_does_not_warn_without_a_delimiter_pair(tmp_path, monkeypatch, source):
    monkeypatch.setattr(config, "_WARN_ON_IGNORED_META", True)
    file = tmp_path / "prompt.txt"
    file.write_text(source, encoding="utf-8")
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        assert load_prompt(file, metadata="ignore").format() == source


@pytest.mark.parametrize(
    "source,normalized",
    [
        ('---\ntitle = "a---b"\n---\n\nBody\n', '---\ntitle = "a---b"\n---\n\nBody\n'),
        ("\ufeff---\r\n---\r\nBody", "---\n---\nBody"),
        ("---\nmalformed: [\n---", "---\nmalformed: [\n---"),
    ],
)
def test_ignore_warns_for_a_delimiter_pair(tmp_path, monkeypatch, source, normalized):
    monkeypatch.setattr(config, "_WARN_ON_IGNORED_META", True)
    file = tmp_path / "prompt.txt"
    file.write_bytes(source.encode("utf-8"))
    with pytest.warns(UserWarning, match="Metadata detected but ignored") as report:
        assert load_prompt(file, metadata="ignore").format() == normalized
    assert len(report) == 1
