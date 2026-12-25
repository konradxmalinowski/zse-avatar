# Modele

Instalator zawiera program, bazę wiedzy i dwa wyglądy Konrada. Resztę program pobiera przy pierwszym uruchomieniu albo ze strony
Modele AI w Ustawieniach. Lista z adresami, rozmiarami i sumami SHA-256 jest w [`assets/catalog.json`](../assets/catalog.json).

| Element | Do czego | Pobranie | Skąd | Licencja |
|---|---|---|---|---|
| Parakeet TDT 0.6b v3 (int8) | rozpoznawanie mowy | 466 MB | GitHub, sherpa-onnx | CC BY 4.0 |
| Silero VAD | wykrywanie mowy w trybie swobodnym | 1 MB | GitHub, sherpa-onnx | MIT |
| Piper mc_speech, darkman, gosia | głosy | po 64 MB | GitHub, sherpa-onnx | CC0 |
| llama.cpp b13706 | uruchamia model językowy | 28 MB | GitHub | MIT |
| Qwen3.5 2B / 4B / 9B (Q4_K_M) | odpowiedzi spoza FAQ | 1,2 / 2,8 / 5,3 GB | Hugging Face | Apache 2.0 |
| LivePortrait (ONNX) | render twarzy na żywo, Windows | 323 MB | GitHub, facefusion | MIT |

Folder: `%LOCALAPPDATA%\ZSE Avatar Data\models` albo `~/.local/share/zse-avatar/models`. Każdy element ma podfolder
z plikiem `installed.json`, zapisywanym na końcu. Folder bez niego jest traktowany jak niezainstalowany.

## Zmiana modelu w projekcie

Dodaj albo zmień wpis w `assets/catalog.json` (adresy muszą prowadzić do identycznych plików, suma jest obowiązkowa).
Nowy model językowy potrzebuje jeszcze zapotrzebowania na pamięć w `crates/zse-core/src/plan.rs`. Każdy głos Piper
w układzie archiwum sherpa-onnx działa bez zmian w kodzie. Inny model rozpoznawania mowy to nowa implementacja
w `crates/zse-worker/src/asr.rs`; reszta programu widzi tylko komunikat „nagranie, tekst”.

## Nowa postać

1. Portret `assets/characters/<nazwa>/portrait.jpg` i `character.json` (kwadrat wokół głowy i dolna część twarzy).
   `python tools/characters/widen.py` dorabia `wide.jpg`: ścianę i ramiona po bokach, żeby postać wypełniała okno.
2. Workflow „Paczka ruchu awatara” liczy ok. 3800 obrazów na 20 maszynach (ok. 40 minut) i zapisuje
   plik `motion.zsepack` na gałęzi, na której go uruchomiono (nigdy na `main`).
3. Dopisz postać do listy w `desktop/ui/src/characters.ts`.
