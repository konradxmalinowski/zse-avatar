"""Cheap pre-check of portraits with the S3FD detector shipped in LiveTalking's wav2lip (the one genavatar uses).
  python portrait_precheck.py rank portrait_1000.png portrait_1001.png ...
Prints "OK <score> <path>" best first and "SKIP <path> <reason>" for portraits without one clear frontal face.
Exit 5 when the detector cannot be loaded (the caller then keeps the original order)."""
import os
import sys
from pathlib import Path

MIN_SCORE = 0.5          # S3FD confidence of the face
MIN_FACE_FRAC = 0.15     # face box height / image height
MAX_FACE_FRAC = 0.60
MAX_OFFSET = 0.20        # box centre from the image centre, in image widths
MIN_ASPECT, MAX_ASPECT = 0.60, 1.10   # box width / height, a turned head is narrower


def score_detections(detections, img_w, img_h):
    """(score, None) for a usable portrait or (None, Polish reason). Detections: [x1, y1, x2, y2, confidence]."""
    faces = [d for d in detections if d[4] >= MIN_SCORE]
    if not faces:
        return None, "detektor nie znalazł twarzy"
    if len(faces) > 1:
        return None, f"na portrecie jest {len(faces)} twarzy"
    x1, y1, x2, y2, conf = faces[0]
    w, h = x2 - x1, y2 - y1
    if w <= 0 or h <= 0:
        return None, "pusta ramka twarzy"
    if not MIN_FACE_FRAC <= h / img_h <= MAX_FACE_FRAC:
        return None, f"twarz zajmuje {h / img_h:.0%} wysokości kadru"
    offset = abs((x1 + x2) / 2 - img_w / 2) / img_w
    if offset > MAX_OFFSET:
        return None, "twarz nie jest na środku kadru"
    if not MIN_ASPECT <= w / h <= MAX_ASPECT:
        return None, "twarz nie jest widoczna z przodu"
    # confidence first, then a face centred and about a third of the frame tall
    return float(conf) - offset - abs(h / img_h - 0.33), None


def _detector():
    lt = Path(os.environ.get("LT_DIR", Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[1])) / "LiveTalking"))
    sys.path.insert(0, str(lt))
    import torch
    from avatars.wav2lip.face_detection.detection.sfd.sfd_detector import SFDDetector
    return SFDDetector("cuda" if torch.cuda.is_available() else "cpu")


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if len(argv) < 2 or argv[0] != "rank":
        print(__doc__, file=sys.stderr)
        return 2
    try:
        detector = _detector()
        import cv2
    except Exception as e:   # no LiveTalking, no weights, no cv2: pre-check is optional
        print(f"detektor S3FD niedostępny: {e}", file=sys.stderr)
        return 5
    ranked = []
    for path in argv[1:]:
        img = cv2.imread(path)
        if img is None:
            print(f"SKIP {path} | nie można odczytać pliku")
            continue
        h, w = img.shape[:2]
        detections = detector.detect_from_batch(img[None, ..., ::-1].copy())[0]
        score, reason = score_detections([list(map(float, d)) for d in detections], w, h)
        if score is None:
            print(f"SKIP {path} | {reason}")
        else:
            ranked.append((score, path))
    for score, path in sorted(ranked, key=lambda t: -t[0]):
        print(f"OK {score:.4f} {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
