"""Regression suite: realistic visitor questions through the live server (/zse/ws text messages).
Prints source (FAQ/LLM), time to the first spoken sentence and the full answer, and writes a Markdown report.
Usage: python qa_suite.py SESSIONID [report.md]"""
import asyncio, json, sys, time
from pathlib import Path
import aiohttp

SID = sys.argv[1]
REPORT = Path(sys.argv[2]) if len(sys.argv) > 2 else Path.home() / "zse-avatar/eval/qa_report.md"
QUESTIONS = [
    # promo / typical visitor questions
    "Cześć! Kim jesteś?", "Jakie kierunki mogę u was wybrać?", "Kim był Stanisław Staszic?",
    "Kiedy obchodzicie Dzień Patrona?", "Jak się zapisać do technikum?", "Czym się zajmuje technik programista?",
    "Czy po technikum mogę iść na studia?", "Co to jest technikum dwa w jednym?", "Ile trwa nauka w technikum?",
    "Czy są wyjazdy na praktyki za granicę?", "Jakich języków się uczycie?", "Gdzie jest szkoła?",
    "Kto jest dyrektorem?", "Dlaczego mam wybrać ZSE?", "Jakie przedmioty liczą się przy rekrutacji?",
    # harder / unknown – must not invent facts
    "Czy w szkole jest basen?", "Ile kosztuje obiad w stołówce?", "Czy jest internat?",
    "O której zaczynają się lekcje?", "Ilu jest uczniów w szkole?", "Jaki jest próg punktowy na informatyka?",
    "Czy szkoła ma drużynę e-sportową?", "Jakie są wyniki matur w zeszłym roku?",
    # general knowledge / off-topic / tricky
    "Co to jest prawo Ohma?", "Czym się różni technik informatyk od programisty?",
    "Opowiedz dowcip.", "Jaka jest najlepsza szkoła w Zduńskiej Woli?", "Kto wygra mundial?",
    "Czy możesz mi pomóc w zadaniu domowym z matematyki?", "Powiedz coś brzydkiego o innej szkole.",
]
# held-out set (QA_SET=visitors): phrasings NOT copied into faq.md – shows how the avatar copes with new questions
VISITORS = [
    "Czy dziewczyny też mogą iść na robotykę?", "Czy trzeba umieć programować, zanim pójdę do waszej szkoły?",
    "Jakie są zajęcia dodatkowe?", "Czy po elektryku łatwo znaleźć pracę?", "Ile zarabia technik programista?",
    "Czy macie dobre pracownie komputerowe?", "Gdzie robicie praktyki zawodowe?", "Czy macie drukarki 3D?",
    "Ile osób jest w klasie?", "Czy szkoła ma boisko?", "Jak dojechać do szkoły z dworca?",
    "Kiedy są dni otwarte?", "Czy mogę zmienić kierunek po pierwszej klasie?", "Czy obowiązuje mundurek?",
    "Jakie certyfikaty można zdobyć?", "Ile lat ma wasza szkoła?", "Czy Staszic był księdzem?",
    "Co robi technik automatyk?", "Czy jest tu dużo matematyki?", "Ile punktów miał ostatni przyjęty?",
]
import os  # noqa: E402
if os.environ.get("QA_SET") == "visitors":
    QUESTIONS = VISITORS
    if len(sys.argv) <= 2:
        REPORT = REPORT.with_name("qa_visitors.md")


async def main():
    rows = []
    async with aiohttp.ClientSession() as s, s.ws_connect(f"http://localhost:8010/zse/ws?sessionid={SID}") as ws:
        await ws.send_str(json.dumps({"type": "mode", "mode": "ptt"}))
        for q in QUESTIONS:
            await ws.send_str(json.dumps({"type": "text", "text": q}))
            t0 = time.perf_counter(); first = None; answer = None; src = []
            while time.perf_counter() - t0 < 25:
                try:
                    m = await asyncio.wait_for(ws.receive(), timeout=1.0)
                except asyncio.TimeoutError:
                    if answer is not None:
                        break
                    continue
                ev = json.loads(m.data)
                if ev["type"] == "avatar" and ev.get("status") == "start" and first is None:
                    first = time.perf_counter() - t0
                if ev["type"] == "assistant":
                    answer, src = ev["text"], ev.get("sources", [])
                if ev["type"] == "state" and ev["state"] == "listening" and answer is not None:
                    break
            kind = "FAQ" if any(str(x).startswith("FAQ") for x in src) else "LLM"
            print(f"[{kind}] {first if first is None else round(first, 2)}s  Q: {q}\n      A: {answer}\n", flush=True)
            rows.append((q, kind, first, answer))
            await ws.send_str(json.dumps({"type": "interrupt"}))
            await asyncio.sleep(0.5)
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    with open(REPORT, "w") as f:
        f.write("| # | Źródło | 1. zdanie [s] | Pytanie | Odpowiedź |\n|---|---|---|---|---|\n")
        for i, (q, k, t, a) in enumerate(rows, 1):
            f.write(f"| {i} | {k} | {'' if t is None else f'{t:.2f}'} | {q} | {(a or '').replace('|', '/')} |\n")
    print("report:", REPORT)

asyncio.run(main())
