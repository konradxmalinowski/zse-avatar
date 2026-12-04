"""Lip-motion amplitude of a recorded avatar clip: mean abs frame-to-frame change in the mouth region
(lower third of the face box from the avatar's coords.pkl), during speech vs. silence.
Usage: python lip_metric.py recording.mp4 avatar_id [speech_start_s speech_end_s]"""
import os, pickle, sys
from pathlib import Path
import cv2, numpy as np

video, avatar = sys.argv[1], sys.argv[2]
t0, t1 = (float(sys.argv[3]), float(sys.argv[4])) if len(sys.argv) > 4 else (1.0, 7.0)
coords = pickle.load(open(Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[1])) / f"LiveTalking/data/avatars/{avatar}/coords.pkl", "rb"))
y1, y2, x1, x2 = np.median(np.array(coords), axis=0).astype(int)
my1, my2 = y1 + int((y2 - y1) * 0.62), y2
mx1, mx2 = x1 + int((x2 - x1) * 0.2), x2 - int((x2 - x1) * 0.2)
cap = cv2.VideoCapture(video)
# output frames may be downscaled (OUT_WIDTH) from the 832 px wide avatar frames, so scale the mouth box
fw = cap.get(cv2.CAP_PROP_FRAME_WIDTH) or 832
k = fw / 832.0
my1, my2, mx1, mx2 = (int(v * k) for v in (my1, my2, mx1, mx2))
fps = cap.get(cv2.CAP_PROP_FPS) or 25
prev, diffs = None, []
i = 0
while True:
    ok, f = cap.read()
    if not ok:
        break
    t = i / fps
    i += 1
    if not (t0 <= t <= t1):
        continue
    m = cv2.cvtColor(f[my1:my2, mx1:mx2], cv2.COLOR_BGR2GRAY).astype(np.float32)
    if prev is not None:
        diffs.append(np.abs(m - prev).mean())
    prev = m
d = np.array(diffs)
print(f"{video.split('/')[-1]} [{avatar}] mouth box {mx2-mx1}x{my2-my1}: mean {d.mean():.2f}  p90 {np.percentile(d,90):.2f}")
