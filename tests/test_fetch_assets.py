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
# fake curl: serves $FAKE_REL/<tag>/<name> with -o, -C - (resume) and -w '%{http_code}'; a missing file is a 404
# (exit 22); $FAKE_REL/drop_<name> holding N cuts the first request after byte N and every later one at once
# (exit 56, like a reset) until the file is removed
out= url= resume= fmt=
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out=$2; shift 2 ;; -w) fmt=$2; shift 2 ;; -C) resume=1; shift 2 ;;
    --retry|--retry-delay|--connect-timeout|--speed-limit|--speed-time) shift 2 ;;
    -*) shift ;; *) url=$1; shift ;;
  esac
done
code() { [ -z "$fmt" ] || printf '%s' "$1"; }
tag=$(basename "$(dirname "$url")"); name=$(basename "$url"); src="$FAKE_REL/$tag/$name"
have=0; [ -n "$resume" ] && [ -f "$out" ] && have=$(wc -c <"$out" | tr -d ' ')
echo "$url from=$have" >> "$FAKE_REL/curl.log"
[ -f "$src" ] || { code 404; exit 22; }
total=$(wc -c <"$src" | tr -d ' ')
if [ "$have" -gt 0 ] && [ "$have" -ge "$total" ]; then code 416; exit 22; fi
end=$total rc=0
if [ -f "$FAKE_REL/drop_$name" ]; then
  [ "$(cat "$FAKE_REL/drop_$name")" = dead ] && exit 56
  end=$(cat "$FAKE_REL/drop_$name"); echo dead > "$FAKE_REL/drop_$name"; rc=56
fi
[ -n "$resume" ] || : > "$out"
tail -c +$((have + 1)) "$src" | head -c $((end - have)) >> "$out"
code 200
exit $rc
"""


def _avatar_tgz(name):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        data = os.urandom(4096)     # incompressible, so the archive is big enough to cut in half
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
        e.update(PATH=f"{bindir}:{e['PATH']}", FAKE_REL=str(rel), FETCH_RETRY_DELAY="0", **extra)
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


ALL = ("wav2lip.pth", "zse_kuba3.tar.gz", "zse_android1.tar.gz")


def _pending(home):
    return home / "downloads" / ".assets-pending"


def test_not_published_falls_back_without_a_pending_marker(env):
    home, rel, avatars, write_sums, run = env
    write_sums("wav2lip.pth", "zse_kuba3.tar.gz")
    r = run()
    assert r.returncode == 0, r.stderr
    assert "nie jest jeszcze opublikowany" in r.stdout
    assert not _pending(home).exists()


def test_interrupted_download_falls_back_with_exit_3_and_resumes_on_the_next_run(env):
    home, rel, avatars, write_sums, run = env
    write_sums(*ALL)
    size = (rel / "assets-v2" / "zse_android1.tar.gz").stat().st_size
    (rel / "drop_zse_android1.tar.gz").write_text(str(size // 2))
    r = run()
    assert r.returncode == 3, r.stderr
    assert "przerwane" in r.stdout and "nie jest jeszcze opublikowany" not in r.stdout
    assert (avatars / "zse_kuba3" / "ref_imgs").is_dir()
    assert not (avatars / "zse_android1").exists()
    assert _pending(home).read_text().strip() == "zse_android1"
    assert (home / "downloads" / "zse_android1.tar.gz.part").stat().st_size == size // 2
    assert _curl_log(rel).count("assets-v2/zse_android1.tar.gz") == 6     # one attempt plus five retries

    (rel / "drop_zse_android1.tar.gz").unlink()     # network back
    r = run()
    assert r.returncode == 0, r.stderr
    assert f"assets-v2/zse_android1.tar.gz from={size // 2}" in _curl_log(rel)
    assert (avatars / "zse_android1" / "ref_imgs").is_dir()
    assert not _pending(home).exists()
    assert not (home / "downloads" / "zse_android1.tar.gz.part").exists()


def test_checksum_mismatch_deletes_the_partial_file_and_exits_3(env):
    home, rel, avatars, write_sums, run = env
    write_sums(*ALL)
    (rel / "assets-v2" / "zse_android1.tar.gz").write_bytes(b"something else entirely")
    r = run()
    assert r.returncode == 3, r.stderr
    assert "zla suma" in r.stderr
    assert not (home / "downloads" / "zse_android1.tar.gz.part").exists()
    assert _pending(home).exists()


def test_complete_but_corrupt_partial_file_is_replaced_on_the_next_run(env):
    # "-C -" on a file of full length answers 416; the checksum then decides, a bad file is deleted
    home, rel, avatars, write_sums, run = env
    write_sums(*ALL)
    size = (rel / "assets-v2" / "zse_android1.tar.gz").stat().st_size
    (home / "downloads").mkdir()
    (home / "downloads" / "zse_android1.tar.gz.part").write_bytes(b"x" * size)
    assert run().returncode == 3
    assert not (home / "downloads" / "zse_android1.tar.gz.part").exists()
    r = run()
    assert r.returncode == 0, r.stderr
    assert (avatars / "zse_android1" / "ref_imgs").is_dir()


def test_success_removes_an_old_pending_marker(env):
    home, rel, avatars, write_sums, run = env
    write_sums(*ALL)
    (home / "downloads").mkdir()
    _pending(home).write_text("zse_android1\n")
    assert run().returncode == 0
    assert not _pending(home).exists()


def test_marker_lives_in_git_dir_of_a_checkout(env):
    home, rel, avatars, write_sums, run = env
    write_sums(*ALL)
    (home / ".git").mkdir()
    (rel / "drop_zse_android1.tar.gz").write_text("10")
    assert run().returncode == 3
    assert (home / ".git" / "zse-assets-pending").read_text().strip() == "zse_android1"


def test_explicit_avatar_with_interrupted_download_fails(env):
    home, rel, avatars, write_sums, run = env
    write_sums(*ALL)
    (rel / "drop_zse_android1.tar.gz").write_text("10")
    r = run(AVATAR_ID="zse_android1")
    assert r.returncode == 1
    assert not (avatars / "zse_kuba3").exists()
