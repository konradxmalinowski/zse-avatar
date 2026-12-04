import re
import sys
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1] / "tools"
sys.path.insert(0, str(TOOLS))

import avatar_check as AC  # noqa: E402
import gen_portrait as GP  # noqa: E402
import inpaint_mouth as IM  # noqa: E402


def _tokens(text):
    return len(re.findall(r"\w+|[^\w\s]", text))


class TestPortraitStyles:
    def test_should_default_to_android_and_keep_human_for_reproducibility(self):
        assert GP.parse_args([]).style == "android"
        assert GP.parse_args(["--style", "human"]).style == "human"
        assert set(GP.STYLES) == {"android", "human"}

    def test_should_keep_n_images_and_seed(self):
        args = GP.parse_args(["-n", "3", "--seed", "42"])
        assert (args.n_images, args.seed) == (3, 42)

    def test_should_reject_unknown_style_and_zero_images(self):
        with pytest.raises(SystemExit):
            GP.parse_args(["--style", "robot"])
        with pytest.raises(SystemExit):
            GP.parse_args(["-n", "0"])

    def test_output_dir_should_come_from_the_repo_not_the_home_directory(self):
        assert GP.parse_args([]).out == GP.REPO / "avatar_src"

    def test_android_prompt_should_describe_a_face_the_detector_can_find(self):
        prompt = GP.STYLES["android"]["prompt"]
        for word in ("android", "human face", "closed lips", "eyes looking at camera", "panel seams"):
            assert word in prompt

    def test_android_negative_should_block_masks_and_open_mouths(self):
        neg = GP.STYLES["android"]["negative"]
        for word in ("open mouth", "mask", "helmet", "visor", "faceless", "metal jaw", "extra eyes", "text", "watermark"):
            assert word in neg

    def test_android_prompt_should_fit_the_77_token_clip_window(self):
        # word and punctuation count is a lower bound of the CLIP token count, keep a margin
        assert _tokens(GP.STYLES["android"]["prompt"]) <= 70
        assert _tokens(GP.STYLES["android"]["negative"]) <= 70

    def test_styles_should_not_contain_en_or_em_dash(self):
        for style in GP.STYLES.values():
            assert not any(d in v for v in style.values() for d in (chr(0x2013), chr(0x2014)))


class TestInpaintMouth:
    def test_mouth_box_should_sit_in_the_lower_part_of_the_face_box(self):
        x1, y1, x2, y2 = IM.mouth_box((100, 300, 50, 250))
        assert (x1, y1, x2, y2) == (94, 224, 206, 280)

    def test_should_require_exactly_one_face_box_source(self):
        with pytest.raises(SystemExit):
            IM.parse_args(["--src", "a.png"])
        with pytest.raises(SystemExit):
            IM.parse_args(["--src", "a.png", "--box", "1,2,3,4", "--coords-avatar", "x"])
        assert IM.parse_args(["--src", "a.png", "--box", "1,2,3,4"]).box == "1,2,3,4"


def _boxes(n, box=(200, 500, 250, 550)):
    return [box] * n


class TestCheckCoords:
    def test_should_accept_stable_boxes(self):
        assert AC.check_coords(_boxes(225), 225, 832, 1088) == []

    def test_should_report_frame_count_mismatch(self):
        assert any("nie zgadza" in p for p in AC.check_coords(_boxes(10), 12, 832, 1088))

    def test_should_report_no_faces(self):
        assert "brak wykrytych twarzy" in AC.check_coords([], 0, 832, 1088)

    def test_should_report_degenerate_or_out_of_frame_boxes(self):
        boxes = _boxes(10) + [(0, 0, 0, 0), (200, 2000, 250, 550)]
        problems = AC.check_coords(boxes, 12, 832, 1088)
        assert any("2 klatkach" in p for p in problems)

    def test_should_report_a_face_that_is_too_small_for_the_frame(self):
        problems = AC.check_coords(_boxes(5, (500, 540, 400, 440)), 5, 832, 1088)
        assert any("wysokości kadru" in p for p in problems)

    def test_should_report_a_detector_that_jumps_between_frames(self):
        boxes = _boxes(20) + [(600, 900, 50, 350)] * 3
        problems = AC.check_coords(boxes, 23, 832, 1088)
        assert any("skacze w 3 klatkach" in p for p in problems)


class TestPosterAndMouth:
    def test_poster_should_match_the_live_video_crop_of_the_current_avatar(self):
        assert AC.poster_geometry(832, 1088) == (934, 640, 718)

    def test_poster_should_not_scale_up_small_frames(self):
        assert AC.poster_geometry(512, 700) == (700, 512, 700)

    def test_mouth_delta_should_be_zero_for_identical_faces_and_positive_for_a_changed_mouth(self):
        np = pytest.importorskip("numpy")
        face = np.zeros((256, 256), np.uint8)
        opened = face.copy()
        opened[200:230, 90:170] = 120
        assert AC.mouth_delta(face, face) == 0.0
        assert AC.mouth_delta(face, opened) > 3.0

    def test_mouth_delta_should_ignore_changes_above_the_mouth(self):
        np = pytest.importorskip("numpy")
        face = np.zeros((256, 256), np.uint8)
        eyes = face.copy()
        eyes[80:100, 60:200] = 255
        assert AC.mouth_delta(face, eyes) == 0.0
