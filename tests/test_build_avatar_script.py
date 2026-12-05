import os
import re
import shutil
import subprocess
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "build-avatar.sh"
BASH = shutil.which("bash")

pytestmark = pytest.mark.skipif(BASH is None, reason="bash not available")


def _run(*args, **env):
    return subprocess.run([BASH, str(SCRIPT), *args], capture_output=True, text=True, timeout=60,
                          env={**os.environ, **env})


def _status(result):
    return dict(line.split("=", 1) for line in result.stdout.splitlines() if line.startswith("ZSE_"))


def test_should_pass_bash_syntax_check():
    assert subprocess.run([BASH, "-n", str(SCRIPT)], capture_output=True).returncode == 0


def test_should_print_usage_with_all_three_commands_without_arguments():
    result = _run()
    assert result.returncode == 2
    for command in ("setup", "portraits", "build"):
        assert f"build-avatar.sh {command}" in result.stdout


def test_build_should_fail_in_polish_when_the_portrait_is_missing():
    result = _run("build", "/nonexistent/portrait.png")
    assert result.returncode == 1
    assert result.stderr.startswith("BŁĄD:")


def test_should_pin_liveportrait_to_a_full_commit_hash():
    text = SCRIPT.read_text(encoding="utf-8")
    assert re.search(r"^LP_COMMIT=[0-9a-f]{40}$", text, re.M)


def test_should_install_the_same_torch_build_as_setup_sh():
    text = SCRIPT.read_text(encoding="utf-8")
    setup = (SCRIPT.parent / "setup.sh").read_text(encoding="utf-8")
    pins = "torch==2.9.1 torchaudio==2.9.1 torchvision==0.24.1 --index-url https://download.pytorch.org/whl/cu128"
    assert pins in text and pins in setup


def test_should_not_let_liveportrait_requirements_replace_torch_or_onnxruntime():
    text = SCRIPT.read_text(encoding="utf-8")
    assert "(torch|torchvision|torchaudio|onnxruntime)" in text
    assert "-c \"$venv/zse-constraints.txt\"" in text


def test_default_driving_example_should_be_named_in_one_variable():
    assert re.search(r"^LP_DEFAULT_DRIVING=d19\.mp4$", SCRIPT.read_text(encoding="utf-8"), re.M)


def test_should_define_the_exit_codes_of_the_contract():
    text = SCRIPT.read_text(encoding="utf-8")
    assert re.search(r"^EX_FACE=3$", text, re.M) and re.search(r"^EX_SETUP=4$", text, re.M)


def test_build_should_exit_4_when_liveportrait_is_not_set_up(tmp_path):
    portrait = tmp_path / "portrait_1000.png"
    portrait.write_bytes(b"x")
    result = _run("build", str(portrait), LT_DIR=str(tmp_path / "lt"))
    assert result.returncode == 4
    assert result.stderr.startswith("BŁĄD:") and "setup" in result.stderr


def test_build_auto_should_exit_4_when_not_set_up(tmp_path):
    assert _run("build", "auto", LT_DIR=str(tmp_path / "lt"), OUT_DIR=str(tmp_path)).returncode == 4


def test_status_should_report_nothing_built_in_an_empty_checkout(tmp_path):
    result = _run("status", LT_DIR=str(tmp_path / "lt"), OUT_DIR=str(tmp_path / "src"))
    assert result.returncode == 0
    assert _status(result) == {"ZSE_LP_READY": "0", "ZSE_PORTRAITS": "0", "ZSE_AVATAR_BUILT": ""}


def test_status_should_count_portraits_but_not_mouth_variants_and_see_a_finished_avatar(tmp_path):
    src = tmp_path / "src"
    (src / "portraits_zse_android1").mkdir(parents=True)
    for name in ("portrait_1000.png", "portrait_1001.png", "portrait_1000_mouth_0.png"):
        (src / "portraits_zse_android1" / name).write_bytes(b"x")
    # older portraits of another avatar (the human zse_kuba3) next to it are not android candidates
    for name in ("portrait_1002.png", "poster_zse_android1.jpg"):
        (src / name).write_bytes(b"x")
    avatar = tmp_path / "lt" / "data" / "avatars" / "zse_android1"
    (avatar / "ref_imgs").mkdir(parents=True)
    (avatar / "coords.pkl").write_bytes(b"x")
    (avatar / "poster.jpg").write_bytes(b"x")
    (avatar / "ref_imgs" / "00000000.png").write_bytes(b"x")
    result = _run("status", LT_DIR=str(tmp_path / "lt"), OUT_DIR=str(src))
    assert _status(result) == {"ZSE_LP_READY": "0", "ZSE_PORTRAITS": "2", "ZSE_AVATAR_BUILT": "zse_android1"}


def test_status_should_not_call_an_avatar_built_without_its_poster(tmp_path):
    avatar = tmp_path / "lt" / "data" / "avatars" / "zse_android1"
    (avatar / "ref_imgs").mkdir(parents=True)
    (avatar / "coords.pkl").write_bytes(b"x")
    (avatar / "ref_imgs" / "00000000.png").write_bytes(b"x")
    assert _status(_run("status", LT_DIR=str(tmp_path / "lt"), OUT_DIR=str(tmp_path)))["ZSE_AVATAR_BUILT"] == ""


def test_should_not_tell_the_user_to_copy_the_poster_into_the_tracked_web_folder():
    text = SCRIPT.read_text(encoding="utf-8")
    assert "cp $OUT/poster" not in text
    assert 'cp "$OUT/poster_$AV.jpg" "$AVDIR/poster.jpg"' in text
    assert "ZSE_PORTRAITS_DIR=$(wslpath -w" in text
