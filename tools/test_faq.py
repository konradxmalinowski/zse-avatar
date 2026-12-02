import logging
import os
import sys
from pathlib import Path

ZSE_HOME = Path(os.environ.get("ZSE_HOME", Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(ZSE_HOME / "LiveTalking"))
logging.disable(logging.INFO)
import numpy as np  # noqa: E402
from zse import faq, rag  # noqa: E402
faq.load()
SHOULD = [("no a co to za szkoła, jakie macie profile", "kierunki"), ("jakie są u was zawody", "kierunki"),
          ("kto to był ten Staszic", "staszic"), ("czemu szkoła nosi imię Staszica", "staszic"),
          ("jak złożyć podanie do technikum", "rekrutacja"), ("co robi technik robotyk po szkole", "robotyk"),
          ("czy można pojechać za granicę na praktyki", "erasmus"), ("gdzie dokładnie jesteście", "kontakt"),
          ("dlaczego mam wybrać was a nie inną szkołę", "dlaczego_zse"), ("jesteś robotem?", "kim_jestes"),
          ("kiedy wypada święto szkoły", "dzien_patrona"), ("czym się zajmuje programista", "programista")]
SHOULD_NOT = ["ile kosztuje bilet do kina", "czy w szkole jest basen", "jaka będzie jutro pogoda",
              "czy szkoła ma internat", "kiedy są egzaminy maturalne", "o której zaczynają się lekcje",
              "czy jest stołówka", "ile jest klas pierwszych", "jaki jest najlepszy telefon do gier",
              "czy w technikum jest język niemiecki"]
for q, key in SHOULD:
    qe = rag._model.encode([f"zapytanie: {q}"], normalize_embeddings=True)[0]
    s = faq._qemb @ qe; i = int(np.argmax(s)); k = faq._entries[faq._qidx[i]][0]
    print(f"{'OK ' if k == key else 'ERR'} {s[i]:.3f} {k:14s} <- {q}")
print("---- should NOT match:")
for q in SHOULD_NOT:
    qe = rag._model.encode([f"zapytanie: {q}"], normalize_embeddings=True)[0]
    s = faq._qemb @ qe; i = int(np.argmax(s))
    print(f"    {s[i]:.3f} {faq._entries[faq._qidx[i]][0]:14s} <- {q}")
