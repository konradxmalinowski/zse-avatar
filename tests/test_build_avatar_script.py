import re
import shutil
import subprocess
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "build-avatar.sh"
BASH = shutil.which("bash")

pytestmark = pytest.mark.skipif(BASH is None, reason="bash not available")


def _run(*args):
    return subprocess.run([BASH, str(SCRIPT), *args], capture_output=True, text=True, timeout=60)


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
