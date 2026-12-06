"""scripts/fetch-assets.sh: default avatar with fallback, explicit avatar fails loudly. Fake curl, no network."""
import hashlib
import io
import os
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[1]

pytestmark = pytest.mark.skipif(not (shutil.which("bash") and shutil.which("sha256sum") and shutil.which("tar")),
                                reason="needs bash, sha256sum and tar")

FAKE_CURL = """#!/bin/bash
# fake curl: -o FILE URL; serves $FAKE_REL/<tag>/<name>, 404 (exit 22) when missing
out= url=
while [ $# -gt 0 ]; do case "$1" in -o) out=$2; shift 2 ;; -*) shift ;; *) url=$1; shift ;; esac; done
echo "$url" >> "$FAKE_REL/curl.log"
tag=$(basename "$(dirname "$url")"); name=$(basename "$url")
[ -f "$FAKE_REL/$tag/$name" ] || exit 22
cp "$FAKE_REL/$tag/$name" "$out"
"""


def _avatar_tgz(name):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        data = b"frame"
        info = tarfile.TarInfo(f"{name}/ref_imgs/0.png")
        info.size = len(data)
        t.addfile(info, io.BytesIO(data))
    return buf.getvalue()


@pytest.fixture
def env(tmp_path):
    home = tmp_path / "zse"
    (home / "scripts").mkdir(parents=True)
    for f in ("fetch-assets.sh", "avatar-default.sh"):
        shutil.copy(REPO / "scripts" / f, home / "scripts" / f)
    voices = home / "models" / "piper"
    voices.mkdir(parents=True)
    for f in ("pl_PL-mc_speech-medium.onnx", "pl_PL-mc_speech-medium.onnx.json"):
        (voices / f).write_bytes(b"voice")
    rel = tmp_path / "rel"
    files = {"assets-v1": {"wav2lip.pth": b"weights", "zse_kuba3.tar.gz": _avatar_tgz("zse_kuba3")},
             "assets-v2": {"zse_android1.tar.gz": _avatar_tgz("zse_android1")}}
    sums = {}
    for tag, items in files.items():
        (rel / tag).mkdir(parents=True)
        for name, data in items.items():
            (rel / tag / name).write_bytes(data)
            sums[name] = hashlib.sha256(data).hexdigest()
    bindir = tmp_path / "bin"
    bindir.mkdir()
    (bindir / "curl").write_text(FAKE_CURL)
    (bindir / "curl").chmod(0o755)

    def write_sums(*names):
        lines = [f"{sums[n]}  {n}" for n in names]
        lines.append(f"{hashlib.sha256(b'voice').hexdigest()}  pl_PL-mc_speech-medium.onnx")
        (home / "assets.sha256").write_text("\n".join(lines) + "\n")

    def run(**extra):
        e = {k: v for k, v in os.environ.items() if k not in ("AVATAR_ID", "ASSETS_TAG")}
        e.update(PATH=f"{bindir}:{e['PATH']}", FAKE_REL=str(rel), **extra)
        return subprocess.run(["bash", str(home / "scripts" / "fetch-assets.sh")], env=e,
                              capture_output=True, text=True)

    avatars = home / "LiveTalking" / "data" / "avatars"
    return home, rel, avatars, write_sums, run


def _curl_log(rel):
    p = rel / "curl.log"
    return p.read_text() if p.exists() else ""


def test_default_not_published_falls_back_to_kuba3(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz")
    r = run()
    assert r.returncode == 0, r.stderr
    assert "UWAGA" in r.stdout and "zse_kuba3" in r.stdout
    assert (avatars / "zse_kuba3" / "ref_imgs").is_dir()
    assert not (avatars / "zse_android1").exists()
    assert "assets-v1/wav2lip.pth" in _curl_log(rel)


def test_default_with_checksum_but_404_falls_back(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz", "zse_android1.tar.gz")
    shutil.rmtree(rel / "assets-v2")
    r = run()
    assert r.returncode == 0, r.stderr
    assert (avatars / "zse_kuba3" / "ref_imgs").is_dir()
    assert not (home / "downloads" / "zse_android1.tar.gz").exists()


def test_explicit_avatar_that_cannot_be_obtained_fails(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz")
    r = run(AVATAR_ID="zse_android1")
    assert r.returncode == 1
    assert "BLAD" in r.stderr
    assert not (avatars / "zse_kuba3").exists()


def test_published_default_is_fetched_and_wav2lip_still_from_v1(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz", "zse_android1.tar.gz")
    r = run()
    assert r.returncode == 0, r.stderr
    assert (avatars / "zse_android1" / "ref_imgs").is_dir()
    log = _curl_log(rel)
    assert "assets-v2/zse_android1.tar.gz" in log and "assets-v1/wav2lip.pth" in log
    assert "assets-v2/wav2lip.pth" not in log


def test_locally_built_default_is_not_downloaded(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz")
    (avatars / "zse_android1" / "ref_imgs").mkdir(parents=True)
    r = run()
    assert r.returncode == 0, r.stderr
    assert "tar.gz" not in _curl_log(rel)
    assert "UWAGA" not in r.stdout


def test_stale_local_android_without_marker_is_replaced_by_the_published_one(env):
    # a zse_android1 built by an older build-avatar.sh (no marker) must not hide the published avatar
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz", "zse_android1.tar.gz")
    (avatars / "zse_android1" / "ref_imgs").mkdir(parents=True)
    (avatars / "zse_android1" / "ref_imgs" / "old.png").write_bytes(b"old")
    r = run()
    assert r.returncode == 0, r.stderr
    assert "assets-v2/zse_android1.tar.gz" in _curl_log(rel)
    assert (avatars / "zse_android1" / "ref_imgs" / "0.png").exists()
    assert not (avatars / "zse_android1" / "ref_imgs" / "old.png").exists()
    old = [d for d in avatars.iterdir() if d.name.startswith("zse_android1.old-")]
    assert len(old) == 1 and (old[0] / "ref_imgs" / "old.png").exists()
    assert (avatars / "zse_android1" / ".release-sha256").read_text().strip().endswith("  zse_android1.tar.gz")


def test_avatar_from_the_current_release_is_not_downloaded_again(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz", "zse_android1.tar.gz")
    assert run().returncode == 0
    (rel / "curl.log").unlink()
    r = run()
    assert r.returncode == 0, r.stderr
    assert "tar.gz" not in _curl_log(rel)


def test_local_build_marker_keeps_the_avatar_even_when_published(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz", "zse_android1.tar.gz")
    (avatars / "zse_android1" / "ref_imgs").mkdir(parents=True)
    (avatars / "zse_android1" / ".local-build").write_text("x")
    r = run()
    assert r.returncode == 0, r.stderr
    assert "tar.gz" not in _curl_log(rel)


def test_stale_avatar_is_kept_when_the_download_fails(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz", "zse_android1.tar.gz")
    (rel / "assets-v2" / "zse_android1.tar.gz").unlink()     # offline / 404
    (avatars / "zse_android1" / "ref_imgs").mkdir(parents=True)
    r = run()
    assert r.returncode == 0, r.stderr
    assert (avatars / "zse_android1" / "ref_imgs").is_dir()
    assert not [d for d in avatars.iterdir() if ".old-" in d.name]
