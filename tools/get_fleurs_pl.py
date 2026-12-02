"""Download a small Polish ASR test set (Google FLEURS pl_pl test split, CC-BY 4.0) – real human speech."""
import csv, io, tarfile, sys
from pathlib import Path
import requests

N = int(sys.argv[1]) if len(sys.argv) > 1 else 40
OUT = Path.home() / "zse-avatar/eval/fleurs_pl"
OUT.mkdir(parents=True, exist_ok=True)
base = "https://huggingface.co/datasets/google/fleurs/resolve/main/data/pl_pl"
tsv = requests.get(f"{base}/test.tsv", timeout=60).text
rows = list(csv.reader(io.StringIO(tsv), delimiter="\t"))
want = {r[1]: r[2] for r in rows[:N * 2]}      # file name -> raw transcription
print("rows", len(rows))
with requests.get(f"{base}/audio/test.tar.gz", stream=True, timeout=600) as r:
    r.raise_for_status()
    with tarfile.open(fileobj=r.raw, mode="r|gz") as tar:
        got = 0
        for m in tar:
            name = Path(m.name).name
            if name in want and m.isfile():
                (OUT / name).write_bytes(tar.extractfile(m).read())
                got += 1
                if got >= N:
                    break
with open(OUT / "refs.tsv", "w") as f:
    for p in sorted(OUT.glob("*.wav")):
        f.write(f"{p.name}\t{want[p.name]}\n")
print("saved", len(list(OUT.glob('*.wav'))), "files to", OUT)
