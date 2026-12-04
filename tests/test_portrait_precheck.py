import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import avatar_check as AC  # noqa: E402
import portrait_precheck as PP  # noqa: E402

W, H = 832, 1088
GOOD = [316, 330, 516, 600, 0.99]    # 200 x 270 face, centred


def test_should_accept_one_clear_centred_face():
    score, reason = PP.score_detections([GOOD], W, H)
    assert reason is None and score > 0.5


def test_should_reject_a_portrait_without_a_face():
    assert PP.score_detections([], W, H)[1] == "detektor nie znalazł twarzy"
    assert PP.score_detections([[1, 1, 100, 100, 0.2]], W, H)[0] is None


def test_should_reject_several_faces():
    score, reason = PP.score_detections([GOOD, [10, 10, 110, 130, 0.9]], W, H)
    assert score is None and "2 twarzy" in reason


def test_should_reject_a_face_that_is_too_small_or_too_large():
    assert PP.score_detections([[400, 400, 440, 450, 0.99]], W, H)[0] is None
    assert PP.score_detections([[100, 50, 700, 900, 0.99]], W, H)[0] is None


def test_should_reject_a_face_far_from_the_centre():
    assert PP.score_detections([[0, 330, 200, 600, 0.99]], W, H)[1] == "twarz nie jest na środku kadru"


def test_should_reject_a_narrow_face_as_not_frontal():
    assert PP.score_detections([[390, 330, 440, 600, 0.99]], W, H)[1] == "twarz nie jest widoczna z przodu"


def test_should_rank_a_more_confident_and_better_framed_face_first():
    better, _ = PP.score_detections([GOOD], W, H)
    worse, _ = PP.score_detections([[316, 330, 516, 600, 0.6]], W, H)
    assert better > worse


def test_check_should_flag_frames_where_genavatar_fell_back_to_the_whole_image():
    boxes = [(200, 500, 250, 550)] * 20 + [(0, H, 0, W)] * 3
    problems = AC.check_coords(boxes, 23, W, H)
    assert any("nie znalazł twarzy w 3 klatkach" in p for p in problems)
