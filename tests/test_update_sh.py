"""scripts/update.sh against a throwaway clone with a local bare repo as origin (no WSL, no network)."""
import os
import shutil
import subprocess
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[1]
UPDATE = REPO / "scripts" / "update.sh"


def _bash_ok():
    if not shutil.which("git") or not shutil.which("timeout"):
        return False
    # associative arrays: bash 4+, not the bash 3.2 that ships with macOS
    return subprocess.run(["bash", "-c", "declare -A x=([a]=1)"], capture_output=True).returncode == 0


def test_update_sh_syntax():
    subprocess.run(["bash", "-n", str(UPDATE)], check=True)


pytestmark_functional = pytest.mark.skipif(not _bash_ok(), reason="needs git, timeout and bash 4+")

GIT_ENV = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@x", "GIT_COMMITTER_NAME": "t",
           "GIT_COMMITTER_EMAIL": "t@x", "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}


def git(cwd, *args):
    env = {**os.environ, **GIT_ENV}
    return subprocess.run(["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True).stdout.strip()


@pytest.fixture
def kiosk(tmp_path):
    seed = tmp_path / "seed"
    (seed / "scripts").mkdir(parents=True)
    (seed / "app").mkdir()
    shutil.copy(UPDATE, seed / "scripts" / "update.sh")
    (seed / "app" / "x.py").write_text("x = 1\n")
    (seed / ".gitignore").write_text("*.log\n")
    git(seed, "init", "-q", "-b", "main")
    git(seed, "add", "-A")
    git(seed, "commit", "-qm", "seed")
    origin = tmp_path / "origin.git"
    git(tmp_path, "clone", "-q", "--bare", str(seed), str(origin))
    dev, k = tmp_path / "dev", tmp_path / "kiosk"
    git(tmp_path, "clone", "-q", str(origin), str(dev))
    git(tmp_path, "clone", "-q", str(origin), str(k))
    run(k, "--mark-installed")
    return k, dev


def run(k, *args, **env):
    # no identity in the kiosk clone: stashing must still work
    full = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", **env}
    full.pop("GIT_AUTHOR_NAME", None)
    p = subprocess.run(["bash", str(k / "scripts" / "update.sh"), *args], cwd="/", env=full,
                       capture_output=True, text=True)
    return p.returncode, p.stdout.strip().splitlines()[-1], p.stdout


def push(dev, path, text, msg):
    git(dev, "pull", "-q")
    with open(dev / path, "a") as f:
        f.write(text)
    git(dev, "commit", "-qam", msg)
    git(dev, "push", "-q")


@pytestmark_functional
def test_nochange_then_app_update(kiosk):
    k, dev = kiosk
    assert run(k)[:2] == (0, "ZSE_UPDATE=NOCHANGE")
    push(dev, "app/x.py", "y = 2\n", "app")
    assert run(k)[:2] == (10, "ZSE_UPDATE=UPDATED")
    assert "y = 2" in (k / "app" / "x.py").read_text()
    assert run(k)[0] == 0


@pytestmark_functional
def test_local_changes_are_stashed_and_commits_backed_up(kiosk):
    k, dev = kiosk
    (k / "app" / "x.py").write_text("edited\n")
    (k / "notes.txt").write_text("n\n")
    git(k, "-c", "user.name=k", "-c", "user.email=k@x", "commit", "-qam", "local")
    (k / "app" / "x.py").write_text("edited again\n")
    local = git(k, "rev-parse", "HEAD")
    push(dev, "app/x.py", "z = 3\n", "upstream")

    rc, last, out = run(k)
    assert (rc, last) == (10, "ZSE_UPDATE=UPDATED")
    assert git(k, "rev-parse", "HEAD") == git(k, "rev-parse", "origin/main")
    assert git(k, "status", "--porcelain") == ""
    assert "zse-update" in git(k, "stash", "list")
    assert git(k, "show", "stash@{0}^3:notes.txt") == "n"
    backups = git(k, "branch", "--list", "backup/*", "--format=%(refname:short)").split()
    assert len(backups) == 1 and git(k, "rev-parse", backups[0]) == local


@pytestmark_functional
def test_offline_and_skip(kiosk):
    k, dev = kiosk
    push(dev, "app/x.py", "w = 4\n", "pending")
    assert run(k, ZSE_NO_UPDATE="1")[:2] == (13, "ZSE_UPDATE=SKIPPED")
    git(k, "remote", "set-url", "origin", str(k.parent / "missing.git"))
    assert run(k)[:2] == (11, "ZSE_UPDATE=OFFLINE")
    assert "w = 4" not in (k / "app" / "x.py").read_text()


FAKE_FETCH = """#!/bin/bash
# fake fetch-assets.sh: exit 3 + pending marker while $FETCH_FAIL exists, else clears the marker
m="$(cd "$(dirname "$0")/.." && pwd)/.git/zse-assets-pending"
if [ -f "$FETCH_FAIL" ]; then echo zse_android1 > "$m"; exit 3; fi
rm -f "$m"
"""


@pytestmark_functional
def test_interrupted_avatar_download_is_retried_on_every_start(kiosk, tmp_path):
    k, dev = kiosk
    flag = tmp_path / "fetch-fail"
    flag.touch()
    git(dev, "pull", "-q")
    (dev / "scripts" / "fetch-assets.sh").write_text(FAKE_FETCH)
    git(dev, "add", "-A")
    git(dev, "commit", "-qm", "fetch-assets")
    git(dev, "push", "-q")
    marker = k / ".git" / "zse-assets-pending"

    rc, last, out = run(k, FETCH_FAIL=str(flag))
    assert (rc, last) == (10, "ZSE_UPDATE=UPDATED"), out    # code moved, show starts with the fallback
    assert marker.exists()
    run(k, "--mark-installed")                                 # the installer must not drop the pending state
    assert marker.exists()
    rc, last, out = run(k, FETCH_FAIL=str(flag))
    assert (rc, last) == (0, "ZSE_UPDATE=NOCHANGE") and "wznawiam" in out
    flag.unlink()
    rc, last, out = run(k, FETCH_FAIL=str(flag))
    assert (rc, last) == (10, "ZSE_UPDATE=UPDATED"), out      # download finished: restart into the android
    assert not marker.exists()
    assert run(k, FETCH_FAIL=str(flag))[:2] == (0, "ZSE_UPDATE=NOCHANGE")
