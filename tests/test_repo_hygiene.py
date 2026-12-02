import subprocess
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[1]
DASHES = {"\u2013": "U+2013", "\u2014": "U+2014"}
SKIP_PREFIXES = ("knowledge/index/", "patches/")


def _project_files():
    try:
        out = subprocess.run(
            ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
            cwd=REPO, check=True, capture_output=True,
        ).stdout
    except (OSError, subprocess.CalledProcessError):
        pytest.skip("not a git checkout")
    for name in out.decode("utf-8").split("\0"):
        if not name or name.startswith(SKIP_PREFIXES):
            continue
        path = REPO / name
        if path.is_file() and not path.is_symlink():
            yield name, path


def test_project_text_files_should_not_contain_en_or_em_dash():
    offenders = []
    for name, path in _project_files():
        data = path.read_bytes()
        if b"\0" in data:
            continue
        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError:
            continue
        for lineno, line in enumerate(text.splitlines(), 1):
            for char, label in DASHES.items():
                if char in line:
                    offenders.append(f"{name}:{lineno} {label}")
    assert not offenders, "long dashes found:\n" + "\n".join(offenders)
