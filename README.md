# Wirtualny ambasador ZSE – lokalny awatar AI („Kuba”)

Interaktywny, mówiący po polsku awatar Zespołu Szkół Elektronicznych im. Stanisława Staszica w Zduńskiej Woli,
przygotowany jako stoisko promocyjne na Dzień Patrona. Wszystko działa lokalnie na jednej karcie NVIDIA (8 GB),
bez płatnych API: rozpoznawanie mowy → baza wiedzy + model językowy → synteza mowy → lip-sync → WebRTC w przeglądarce.

## Szybki start na nowym komputerze

Wymagania: Windows 11 lub Linux, karta NVIDIA ≥ 8 GB VRAM (testowane: RTX 5060 8 GB), aktualny sterownik NVIDIA,
~30 GB wolnego miejsca, dostęp do tego (prywatnego) repozytorium.

### Wariant A – Windows + WSL2 (zalecany, tak działa wersja pokazowa)
1. Zainstaluj sterownik NVIDIA **w Windows** (w WSL nie instaluj sterownika linuksowego).
2. PowerShell (admin): `wsl --install -d Ubuntu-24.04`, uruchom Ubuntu, utwórz użytkownika.
3. W Ubuntu:
   ```bash
   sudo apt update && sudo apt install -y gh git
   gh auth login                                   # konto z dostępem do repo
   gh repo clone konradxmalinowski/zse-avatar ~/zse-avatar
   bash ~/zse-avatar/scripts/setup.sh              # ~20–40 min: pakiety, Ollama, PyTorch, modele, awatar
   ```
4. Skopiuj `windows\Uruchom-awatara.cmd` na Pulpit (np. `cp ~/zse-avatar/windows/Uruchom-awatara.cmd /mnt/c/Users/$USER_WIN/Desktop/`)
   i uruchom dwuklikiem. Pierwszy start ~1–2 min, kolejne ~30 s.

`setup.sh` jest idempotentny – można go uruchomić ponownie po przerwaniu lub po `git pull`.

### Laptop z kartą 6 GB (np. Core Ultra 5 + RTX PRO 500 Blackwell)
`start.sh` sam wykrywa kartę < 7,5 GB i włącza **profil 6 GB**: Whisper large-v3-turbo (szybszy, ~0,7 GB mniej VRAM,
WER 6,8 % zamiast 5,2 %), kontekst modelu językowego 3072, mniejsze paczki lip-sync. Model językowy ładuje się po
starcie aplikacji, więc Ollama dopasowuje się do pozostałej pamięci (w razie potrzeby część warstw idzie na CPU).
Sprawdzone na symulacji (z 8 GB zajęte tyle, że zostało 5,7 GB wolnego): 30 pytań bez błędów, szczyt ~5,4 GB,
odpowiedź modelu ≤ 1,5 s. Przed pokazem:
1. **RAM dla WSL:** skopiuj `windows\wslconfig.example` do `C:\Users\<użytkownik>\.wslconfig`, potem `wsl --shutdown`
   (16 GB RAM → `memory=11GB`; awatar potrzebuje ~8 GB w WSL).
2. **Ekran i przeglądarka na zintegrowanej grafice Intel** (żeby nie zabierały pamięci karty NVIDIA):
   Ustawienia → System → Ekran → Grafika → Chrome/Edge → „Oszczędzanie energii”.
3. **Zasilacz podłączony** i tryb zasilania „Najlepsza wydajność” (na baterii karta zwalnia).
4. Profil można wymusić: `ZSE_PROFILE=6gb` albo wyłączyć: `ZSE_PROFILE=full`.

### Wariant B – Docker (Linux z nvidia-container-toolkit; Windows: Docker Desktop)
Gotowy obraz jest budowany automatycznie przez GitHub Actions po każdej zmianie w `main`
(`ghcr.io/konradxmalinowski/zse-avatar:latest`, oraz `:sha-<commit>` do cofnięcia wersji).
```bash
git clone https://github.com/konradxmalinowski/zse-avatar && cd zse-avatar
echo <token z read:packages> | docker login ghcr.io -u <użytkownik> --password-stdin   # pakiet jest prywatny
echo "GH_TOKEN=<token z dostępem do repo>" > .env        # do pobrania awatara z Release
docker compose pull && docker compose up -d            # pierwszy start pobiera ~8 GB modeli do wolumenów
```
Aktualizacja: `git pull && docker compose pull && docker compose up -d`. Lokalne budowanie: `docker compose build`.
→ http://localhost:8010/ . Obraz awatara idzie po WebRTC (losowe porty UDP), dlatego kontener używa `network_mode: host`.
Na Docker Desktop trzeba włączyć *Settings → Resources → Network → Enable host networking*. Na Windows
**wariant A jest pewniejszy** (sprawdzony, zawiera poprawkę zegara WSL).

## Uruchomienie i obsługa
- Windows: `Uruchom-awatara.cmd` – otwiera okno „Awatar ZSE – serwer” i przeglądarkę. **Zamknięcie okna serwera wyłącza awatara.**
- **Na pokaz: `Uruchom-pokaz.cmd`** – to samo, ale Edge na pełnym ekranie w trybie kiosku (`?kiosk=1`, osobny profil,
  mikrofon bez pytania o zgodę). Wyjście: Alt+F4.
- Gdyby serwer uległ awarii, `start.sh` uruchamia go ponownie po 3 s (strona sama się połączy); działa bez internetu.
- Ubuntu: `bash ~/zse-avatar/start.sh` (Ctrl+C kończy; log: `server.log`), w tle: `start.sh --bg`.
- Strona: **http://localhost:8010/** → „Porozmawiaj ze mną”.

### Jak się rozmawia
- **Przytrzymaj czerwony przycisk (albo spację) i mów, puść po zakończeniu.** Na gwarnej sali to jedyny pewny
  sposób – awatar nie reaguje na rozmowy w tle. Naciśnięcie przycisku natychmiast przerywa awatara.
- Można kliknąć gotowe pytanie (podpowiedzi) albo napisać pytanie w panelu „Rozmowa”.
- Po 2 minutach bez rozmowy strona wraca do ekranu startowego (gotowa dla następnej osoby).

### Opcje adresu strony
| Parametr | Działanie |
|---|---|
| `?kiosk=1` | bez panelu rozmowy – sam awatar, napisy i przycisk (tryb pokazowy na dużym ekranie) |
| `?tryb=auto` | rozmowa bez przycisku (ciągłe nasłuchiwanie) – tylko w cichym pomieszczeniu |
| `?embed=1` | bez górnego paska – do `<iframe allow="microphone; autoplay">` |
| `?reset=180` | czas bezczynności (s) do powrotu na ekran startowy |
| `?badge=…` | tekst odznaki w prawym górnym rogu |

## Jak awatar odpowiada (od najpewniejszego)
1. **FAQ – zweryfikowane odpowiedzi** (`knowledge/faq.md`): pytanie o tym samym znaczeniu (podobieństwo ≥ 0,90)
   → gotowa odpowiedź, natychmiast i bez ryzyka pomyłki. **Tu dopisuj najczęstsze pytania** (po zmianie restart).
2. **Baza wiedzy + model językowy** (strona szkoły, PDF-y, `knowledge/docs/`). Odpowiedź jest sprawdzana:
   każda liczba musi występować w źródłach, „gadanie o materiałach” jest odrzucane → wtedy awatar mówi, że nie ma
   pewnej informacji, i podaje telefon do sekretariatu.
3. Wiedza ogólna z techniki – krótkie wyjaśnienie; tematy niezwiązane – życzliwe przekierowanie.

Test regresyjny 30 pytań: `source env.sh; python tools/qa_suite.py SESJA` (raport `eval/qa_report.md`;
SESJA = ostatni `connected session` z `server.log` przy otwartej stronie).

## Struktura repozytorium
```
app/                 nasz kod, podlinkowany do LiveTalking/
  zse/               dialog (LLM, FAQ, RAG), ASR (Whisper + VAD), WebSocket, konfiguracja, budowa bazy wiedzy
  tts/piper.py       silnik TTS Piper dla LiveTalking
  web/zse/           interfejs (HTML/JS, logo, plakat)
patches/             livetalking.patch + LIVETALKING_COMMIT (zmiany w upstreamie: lip-sync ref, zegar, kodek, kadr)
knowledge/           faq.md, docs/, index/ (gotowy indeks – bez ponownego pobierania strony)
scripts/             setup.sh, link-livetalking.sh, fetch-assets.sh, publish-assets.sh, install-wsl-fixes.sh
system/              usługa zegara WSL, konfiguracja Ollamy
docker/, compose.yaml  obraz aplikacji + Ollama
.github/workflows/   ci.yml (testy przy każdym pushu), docker.yml (budowa i publikacja obrazu w GHCR)
windows/             Uruchom-awatara.cmd
tools/               generowanie portretu/awatara, testy (QA, ASR, TTS, lip-sync)
env.sh, start.sh     środowisko i start
requirements.lock    przypięte wersje Pythona (PyTorch 2.9.1 cu128 instalowany osobno)
assets.sha256        sumy kontrolne dużych plików
```
Nie w gicie (pobierane przez `scripts/fetch-assets.sh` i przy pierwszym starcie): awatar `zse_kuba3` i wagi
`wav2lip.pth` (GitHub Release `assets-v1`), głos Piper (Hugging Face), Whisper large-v3 i mmlw (Hugging Face),
qwen3.5:4b (Ollama). Upstream LiveTalking klonowany na przypiętym commicie.

**Praca nad kodem:** edytuj pliki w `app/` (są dowiązane do `LiveTalking/`). Zmiana w plikach upstreamu →
`(cd LiveTalking && git diff > ../patches/livetalking.patch)`. Nowa wersja awatara → `scripts/publish-assets.sh`
(nowy tag `ASSETS_TAG`) i commit `assets.sha256`.

## Architektura (jeden proces + Ollama)
```
Przeglądarka ──WebRTC VP8 640×718 (obraz+głos awatara)──────────┐
   │ mikrofon: AudioWorklet 16 kHz → WebSocket /zse/ws            │
   ▼                                                               │
LiveTalking (app.py, aiohttp :8010)                                │
 ├─ zse/asr.py     faster-whisper large-v3 int8 (GPU) + Silero VAD + filtry halucynacji/echa
 ├─ zse/faq.py     dopasowanie do zweryfikowanych odpowiedzi (CPU)
 ├─ zse/rag.py     baza wiedzy: mmlw-retrieval-roberta-base (CPU) + numpy
 ├─ zse/dialog.py  Ollama qwen3.5:4b (GPU) + kontrola liczb, odmowy, dzielenie na zdania
 ├─ tts/piper.py   Piper pl_PL-mc_speech-medium (CPU)
 └─ wav2lip 256    lip-sync, awatar zse_kuba3 (GPU) → 25 fps ───────┘
```

## Pomiary (RTX 5060 8 GB)
| | |
|---|---|
| VRAM całość | ~6.5–7.4 GB / 8.1 GB (w tym ~1.5 GB pulpit Windows) |
| Rozpoznanie mowy (3–4 s pytania) | 0.4–0.6 s; WER FLEURS-pl: large-v3 5.2 % (turbo 6.8 %, medium 11.1 %) |
| Odpowiedź z FAQ: puszczenie przycisku → pierwsze słowo | ~1.6 s |
| Odpowiedź z modelu językowego | ~2.5–4 s |
| Przerwanie przyciskiem | < 0.05 s |
| Płynność obrazu | stałe 25 fps |

**Rozumienie mowy** (`tools/eval_asr_intent.py`, raport `eval/asr_intent.md`): 50 pytań × 3 obce głosy, czysto i
w gwarze sali (inne rozmowy + szum). Miara: czy z mowy awatar wybiera tę samą odpowiedź co z wpisanego tekstu.

| | czysto | gwar 10 dB | gwar 5 dB (głośna sala) |
|---|---|---|---|
| large-v3 (PC 8 GB) | 99 % | 95 % | 92 % |
| large-v3-turbo (laptop 6 GB) | 99 % | 91 % | 86 % |

Słownictwo szkolne w podpowiedzi dla Whispera (`WHISPER_PROMPT`) podniosło wynik w głośnej sali z 83 % do 92 %.
Na sali mikrofon trzymać blisko ust (zestaw nagłowny lub mikrofon kierunkowy pomaga najbardziej).

## Poprawka systemowa: zegar WSL
Na komputerze pokazowym zegar WSL oscylował (synchronizacja Hyper-V i NTP walczyły ze sobą): co ~32 s czas cofał się
o ~2,3 s, a obraz i dźwięk zamierały. `scripts/install-wsl-fixes.sh` (wywoływany przez setup.sh w WSL):
źródło zegara `hyperv_clocksource_tsc_page` (`system/zse-clocksource.service`), zamaskowany `systemd-timesyncd`;
dodatkowo tempo obrazu liczone zegarem monotonicznym. Cofnięcie:
`sudo systemctl disable --now zse-clocksource; sudo systemctl unmask systemd-timesyncd; sudo systemctl enable --now systemd-timesyncd`.

## Baza wiedzy
- `knowledge/faq.md` – zweryfikowane odpowiedzi (najwyższy priorytet).
- `knowledge/docs/` – własne dokumenty (PDF, DOCX, TXT, MD); `00_podstawowe_informacje_ZSE.md` – fakty o szkole.
- `knowledge/index/` – gotowy indeks wyszukiwarki (w repo).
- Odświeżenie ze strony szkoły: `source env.sh && cd LiveTalking && python -m zse.kb_build all` (~15 min; surowa
  kopia strony w `knowledge/raw/` – poza gitem) albo `… index` (~3 min); potem restart.
- Wykluczane automatycznie: listy uczniów i inne dane osobowe, przetargi, obwieszczenia, puste formularze,
  treści dla pracowników, regulaminy dawnych projektów unijnych.

## Konfiguracja (zmienne środowiskowe dla start.sh / compose)
`AVATAR_ID` (zse_kuba3), `VOICE` (pl_PL-mc_speech-medium), `LLM_MODEL` (qwen3.5:4b), `WHISPER_MODEL`
(large-v3 | large-v3-turbo), `FAQ_MIN_SIM` (0.90), `RAG_MIN_SCORE` (0.80), `OUT_WIDTH` (640), `VIDEO_CODEC`
(vp8 | h264), `PIPER_LENGTH_SCALE` (1.0), `PORT` (8010), `STUN`, `OLLAMA_URL`.
Powitanie i zasady awatara: `app/zse/config.py` (`GREETING`, `SYSTEM_PROMPT`).

## Awatar „Kuba” (fikcyjna osoba, wygląd wygenerowany)
`tools/gen_portrait.py` (RealVisXL V5) → `tools/inpaint_mouth.py` (neutralne usta) → LivePortrait (ruch głowy, 9 s)
→ `avatars/wav2lip/genavatar.py --img_size 256 --face_det_batch_size 2` → `tools/make_open_mouth_refs.py`
(referencje z rozchylonymi ustami, `ref_imgs/`).

**Lip-sync:** wav2lip kopiuje stan ust z klatki referencyjnej – przy zamkniętych ustach w nagraniu artykulacja była
ledwo widoczna. Od `zse_kuba3` referencją są te same klatki z ustami rozchylonymi przez LivePortrait
(`lip_ratio 0.32`): usta wyraźnie się otwierają, widać zęby, kształty zmieniają się z głoskami; w ciszy awatar
ma naturalnie zamknięte usta (oryginalne klatki). Awatar na pytanie „czy jesteś prawdziwy?” mówi, że jest AI.

## Licencje – do sprawdzenia przed publikacją
| Element | Licencja |
|---|---|
| LiveTalking | Apache 2.0; wymaga znaku LiveTalking w filmach publikowanych na platformach wideo |
| model wav2lip256 | brak jasnej licencji; oryginalny Wav2Lip – tylko niekomercyjnie/badawczo (dlatego repo prywatne) |
| Piper (silnik) | GPL-3.0; głos pl_PL mc_speech – CC0 |
| faster-whisper / Whisper, Silero VAD | MIT |
| qwen3.5 | Apache 2.0 |
| mmlw-retrieval-roberta-base | Apache 2.0 |
| RealVisXL V5 (portret) | CreativeML OpenRAIL++-M |
| LivePortrait | MIT; modele InsightFace – tylko niekomercyjnie (użyte do przygotowania klatek) |
| logo ZSE | własność szkoły |

## Wdrożenie na serwer (przyszłość)
- Mikrofon poza localhost wymaga **HTTPS** – reverse proxy (Caddy/nginx) z certyfikatem, przekazujące WebSocket `/zse/ws`.
- WebRTC przez Internet: serwer TURN (coturn) i `STUN=…`; porty UDP.
- GPU ≥ 12–16 GB pozwoli na większy model językowy – mniej pomyłek w odpowiedziach spoza FAQ.
