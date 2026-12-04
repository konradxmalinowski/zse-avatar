"""Checks and poster for a freshly built avatar (used by scripts/build-avatar.sh, needs cv2 only for the CLI).
  python avatar_check.py check  AVATAR_DIR            face box found and stable in every frame (exit 1 with a Polish message if not)
  python avatar_check.py refs   AVATAR_DIR [--min-delta 3]   mouth of ref_imgs differs from the original frames
  python avatar_check.py poster AVATAR_DIR OUT.jpg [--frame 0]   start-screen poster, same crop as the live video"""
import argparse
import pickle
import sys
from pathlib import Path

MIN_FACE_FRAC = 0.12     # face box height / image height
MAX_FACE_FRAC = 0.70
MAX_SHIFT = 0.25         # box centre jump from the median, in box widths
MAX_SIZE_CHANGE = 0.35   # box size change from the median
OUT_WIDTH = 640          # patches/livetalking.patch: OUT_WIDTH
OUT_KEEP = 0.86          # patches/livetalking.patch: OUT_KEEP (empty bottom of the frame is cropped)


def check_coords(coords, n_frames, img_w, img_h):
    """Problems (Polish messages) with the per-frame face boxes (y1, y2, x1, x2) written by genavatar."""
    problems = []
    if len(coords) != n_frames:
        problems.append(f"liczba ramek twarzy ({len(coords)}) nie zgadza się z liczbą klatek ({n_frames})")
    if not len(coords):
        return problems + ["brak wykrytych twarzy"]
    boxes = [[float(v) for v in c] for c in coords]
    bad = [i for i, (y1, y2, x1, x2) in enumerate(boxes)
           if y2 <= y1 or x2 <= x1 or y1 < 0 or x1 < 0 or y2 > img_h or x2 > img_w]
    if bad:
        problems.append(f"detektor nie znalazł poprawnej twarzy w {len(bad)} klatkach (pierwsze: {bad[:5]})")
        return problems
    # genavatar falls back to the whole frame when S3FD finds nothing, so it never fails by itself
    whole = [i for i, (y1, y2, x1, x2) in enumerate(boxes) if (y2 - y1) >= 0.9 * img_h and (x2 - x1) >= 0.9 * img_w]
    if whole:
        problems.append(f"detektor nie znalazł twarzy w {len(whole)} klatkach (pierwsze: {whole[:5]})")
    hs = sorted(y2 - y1 for y1, y2, _, _ in boxes)
    ws = sorted(x2 - x1 for _, _, x1, x2 in boxes)
    mh, mw = hs[len(hs) // 2], ws[len(ws) // 2]
    if not MIN_FACE_FRAC <= mh / img_h <= MAX_FACE_FRAC:
        problems.append(f"twarz zajmuje {mh / img_h:.0%} wysokości kadru (oczekiwane {MIN_FACE_FRAC:.0%}-{MAX_FACE_FRAC:.0%}), "
                        "detektor mógł złapać fragment postaci zamiast twarzy")
    cys = sorted((y1 + y2) / 2 for y1, y2, _, _ in boxes)
    cxs = sorted((x1 + x2) / 2 for _, _, x1, x2 in boxes)
    my, mx = cys[len(cys) // 2], cxs[len(cxs) // 2]
    jumps = [i for i, (y1, y2, x1, x2) in enumerate(boxes)
             if abs((x1 + x2) / 2 - mx) > MAX_SHIFT * mw or abs((y1 + y2) / 2 - my) > MAX_SHIFT * mh
             or abs((x2 - x1) - mw) > MAX_SIZE_CHANGE * mw or abs((y2 - y1) - mh) > MAX_SIZE_CHANGE * mh]
    if jumps:
        problems.append(f"ramka twarzy skacze w {len(jumps)} klatkach (pierwsze: {jumps[:5]}), detektor gubi twarz")
    return problems


def poster_geometry(w, h, keep=OUT_KEEP, out_w=OUT_WIDTH):
    """(crop_height, out_width, out_height) of the live video for a w x h avatar frame."""
    if w <= out_w:
        return h, w, h
    hk = int(h * keep) // 2 * 2
    return hk, out_w, int(hk * out_w / w) // 2 * 2


def mouth_delta(orig_face, ref_face):
    """Mean absolute grey-level difference over the mouth area (lower 38 %) of two same-sized face crops."""
    import numpy as np
    a, b = np.asarray(orig_face, np.float32), np.asarray(ref_face, np.float32)
    if a.shape != b.shape:
        raise ValueError("face crops differ in size")
    top = int(a.shape[0] * 0.62)
    return float(np.abs(a[top:] - b[top:]).mean())


def _frames(directory):
    return sorted(directory.glob("*.png"), key=lambda p: int(p.stem))


def _cmd_check(args):
    import cv2
    d = Path(args.avatar_dir)
    coords = pickle.load(open(d / "coords.pkl", "rb"))
    full, faces = _frames(d / "full_imgs"), _frames(d / "face_imgs")
    problems = []
    if len(full) != len(faces):
        problems.append(f"full_imgs ({len(full)}) i face_imgs ({len(faces)}) mają różną liczbę klatek")
    if not full:
        problems.append("brak klatek w full_imgs")
    else:
        h, w = cv2.imread(str(full[0])).shape[:2]
        problems += check_coords(coords, len(full), w, h)
    if problems:
        print("BŁĄD: detektor twarzy nie radzi sobie z tym awatarem:", file=sys.stderr)
        for p in problems:
            print(f"  - {p}", file=sys.stderr)
        print("Wybierz inny portret (twarz o ludzkich proporcjach, widoczne oczy i usta, nic na twarzy) "
              "i uruchom build-avatar.sh ponownie.", file=sys.stderr)
        return 1
    print(f"ok: twarz wykryta w {len(coords)} klatkach, ramka stabilna")
    return 0


def _cmd_refs(args):
    import cv2
    d = Path(args.avatar_dir)
    faces, refs = _frames(d / "face_imgs"), _frames(d / "ref_imgs")
    if not refs or len(refs) != len(faces):
        print(f"BŁĄD: ref_imgs ({len(refs)}) i face_imgs ({len(faces)}) mają różną liczbę klatek", file=sys.stderr)
        return 1
    step = max(1, len(faces) // 20)
    deltas = [mouth_delta(cv2.imread(str(a), 0), cv2.imread(str(b), 0)) for a, b in zip(faces[::step], refs[::step])]
    mean = sum(deltas) / len(deltas)
    print(f"różnica ust (referencja vs oryginał): średnia {mean:.1f}, min {min(deltas):.1f}, max {max(deltas):.1f}")
    if mean < args.min_delta:
        print(f"UWAGA: usta w ref_imgs prawie nie różnią się od oryginału (< {args.min_delta}). LivePortrait mógł nie "
              "otworzyć ust androida. Obejrzyj ref_imgs, w razie potrzeby zwiększ lip_ratio (LIP_RATIO=0.4).", file=sys.stderr)
        return 2
    return 0


def _cmd_poster(args):
    import cv2
    d = Path(args.avatar_dir)
    full = _frames(d / "full_imgs")
    img = cv2.imread(str(full[args.frame]))
    h, w = img.shape[:2]
    hk, ow, oh = poster_geometry(w, h)
    out = cv2.resize(img[:hk], (ow, oh), interpolation=cv2.INTER_AREA)
    cv2.imwrite(args.out, out, [cv2.IMWRITE_JPEG_QUALITY, 90])
    print(f"poster {ow}x{oh}: {args.out}")
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, fn in (("check", _cmd_check), ("refs", _cmd_refs), ("poster", _cmd_poster)):
        p = sub.add_parser(name)
        p.add_argument("avatar_dir")
        p.set_defaults(fn=fn)
        if name == "refs":
            p.add_argument("--min-delta", type=float, default=3.0)
        if name == "poster":
            p.add_argument("out")
            p.add_argument("--frame", type=int, default=0)
    args = ap.parse_args(argv)
    return args.fn(args)


if __name__ == "__main__":
    sys.exit(main())
