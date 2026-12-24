# Wirtualny ambasador ZSE: lokalny awatar AI („Konrad”)

Mówiący po polsku awatar Zespołu Szkół Elektronicznych im. Stanisława Staszica w Zduńskiej Woli, zrobiony na stoisko
promocyjne podczas Dnia Patrona. Całość działa lokalnie na jednej karcie NVIDIA (8 GB) i nie korzysta z płatnych API.
Tor jest taki: rozpoznawanie mowy, baza wiedzy z modelem językowym, synteza mowy, lip-sync, a na końcu obraz i dźwięk
przez WebRTC do przeglądarki.

Strona projektu: https://konradxmalinowski.github.io/zse-avatar/

## Szybki start na nowym komputerze

Potrzebne są: Windows 11 lub Linux, karta NVIDIA z min. 8 GB VRAM (testowane na RTX 5060 8 GB), aktualny sterownik
NVIDIA i około 30 GB wolnego miejsca. Konto GitHub nie jest potrzebne. Repozytorium, pliki z Release i obraz Dockera
są publiczne.

### Instalacja i uruchomienie jednym poleceniem (Windows)
1. Zainstaluj sterownik NVIDIA ze strony NVIDIA (w Windows; w WSL nie instaluje się sterownika linuksowego).
2. Otwórz PowerShell (menu Start, wpisz „PowerShell”) i wklej:
   ```powershell
   powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zainstaluj.ps1 | iex"
   ```
   Albo pobierz repozytorium (Code > Download ZIP), rozpakuj i kliknij dwukrotnie `windows\Zainstaluj-i-uruchom.cmd`.
3. Skrypt sam:
   - sprawdzi kartę i sterownik,
   - zainstaluje WSL i Ubuntu, jeśli ich nie ma (poprosi o zgodę administratora; Ubuntu zapyta o nazwę użytkownika
     i hasło, np. `zse`). **Na zupełnie nowym Windowsie trzeba potem uruchomić komputer ponownie i wkleić polecenie
     jeszcze raz**, skrypt pomija to, co już zrobione,
   - ustawi pamięć dla WSL (`.wslconfig`: 11 GB przy 16 GB RAM, 16 GB przy większym; istniejącego pliku nie zmienia),
   - pobierze projekt i uruchomi `scripts/setup.sh` (pakiety, Ollama, PyTorch, modele, awatar, poprawki WSL;
     pierwszy raz 20-40 minut, zależnie od internetu),
   - skopiuje na Pulpit `Uruchom-awatara.cmd` i `Uruchom-pokaz.cmd` i uruchomi awatara (otworzy się przeglądarka).

Później awatara uruchamia się już tylko skrótem z Pulpitu: `Uruchom-awatara.cmd` (zwykłe okno) albo
`Uruchom-pokaz.cmd` (pełny ekran na stoisko, Alt+F4 zamyka). Każdy start najpierw pobiera aktualizację z GitHuba,
szczegóły w rozdziale [Aktualizacja](#aktualizacja).

### Wariant A ręcznie: Windows + WSL2
To samo, co robi skrypt, krok po kroku.

1. Zainstaluj sterownik NVIDIA w Windows. W WSL nie instaluj sterownika linuksowego.
2. W PowerShellu (jako administrator): `wsl --install -d Ubuntu`, potem uruchom Ubuntu i utwórz użytkownika.
   (Nazwa `Ubuntu` jest ważna: tak wywołują ją skróty `.cmd`.)
3. W Ubuntu:
   ```bash
   sudo apt update && sudo apt install -y git
   git clone https://github.com/konradxmalinowski/zse-avatar ~/zse-avatar
   bash ~/zse-avatar/scripts/setup.sh              # 20-40 min: pakiety, Ollama, PyTorch, modele, awatar
   ```
4. Skopiuj `windows\Uruchom-awatara.cmd` na Pulpit (np. `cp ~/zse-avatar/windows/Uruchom-awatara.cmd /mnt/c/Users/$USER_WIN/Desktop/`)
   i uruchom dwuklikiem. Pierwszy start trwa 1-2 min, kolejne około 30 s.

`setup.sh` jest idempotentny, więc po przerwaniu albo po `git pull` można go po prostu odpalić jeszcze raz.

### Laptop z kartą 6 GB (np. Core Ultra 5 + RTX PRO 500 Blackwell)
`start.sh` sam wykrywa kartę poniżej 7,5 GB i włącza profil 6 GB: Whisper large-v3-turbo (szybszy, o ~0,7 GB mniej VRAM,
ale WER 6,8 % zamiast 5,2 %), kontekst modelu językowego 3072 i mniejsze paczki lip-sync. Model językowy ładuje się
dopiero po starcie aplikacji, więc Ollama dopasowuje się do pamięci, która zostanie (w razie potrzeby część warstw
liczy CPU). Sprawdzone na symulacji (RTX 5060 z zajętą częścią pamięci, tak że zostało 5,7 GB wolnego), z obecnym
interfejsem i bazą wiedzy: zestawy pytań bez błędów, rozmowa głosowa (FAQ 1,1 s, model 1,0 s, przerwanie 0,02 s),
czat tekstowy; szczyt 5,6 GB VRAM, 8,7 GB RAM w WSL. Wygląd sprawdzony w rozdzielczościach 16" laptopa ze
skalowaniem Windows (1280×800 do 1706×1066). Nie da się tak odtworzyć mocy obliczeniowej: RTX PRO 500 ma mniej
więcej połowę rdzeni RTX 5060, więc odpowiedzi modelu mogą trwać 2-3 s.

Przed pokazem:
1. RAM dla WSL: skopiuj `windows\wslconfig.example` do `C:\Users\<użytkownik>\.wslconfig`, potem `wsl --shutdown`
   (przy 16 GB RAM ustaw `memory=11GB`; awatar potrzebuje w WSL około 8 GB). Pamięć oddaje Windowsowi także zegar
   `zse-dropcache` instalowany przez `setup.sh` (patrz „Poprawki systemowe WSL”).
2. Ekran i przeglądarka powinny iść przez zintegrowaną grafikę Intela, żeby nie zabierały pamięci karty NVIDIA:
   Ustawienia > System > Ekran > Grafika > Chrome/Edge > „Oszczędzanie energii”.
3. Zasilacz podłączony i tryb zasilania „Najlepsza wydajność” (na baterii karta zwalnia).
4. Profil można wymusić (`ZSE_PROFILE=6gb`) albo wyłączyć (`ZSE_PROFILE=full`).

### Wariant B: Docker (Linux z nvidia-container-toolkit, Windows z Docker Desktop)
Obraz buduje GitHub Actions po każdej zmianie w `main`. Leży jako `ghcr.io/konradxmalinowski/zse-avatar:latest`,
a do cofnięcia wersji jest też `:sha-<commit>`.
```bash
git clone https://github.com/konradxmalinowski/zse-avatar && cd zse-avatar
docker compose pull && docker compose up -d            # pierwszy start pobiera ~8 GB modeli do wolumenów
```
Strona jest pod http://localhost:8010/. Aktualizacja: `git pull && docker compose pull && docker compose up -d`.
Lokalne budowanie: `docker compose build`.

Obraz awatara idzie po WebRTC przez losowe porty UDP, dlatego kontener używa `network_mode: host`. W Docker Desktop
trzeba włączyć *Settings > Resources > Network > Enable host networking*. Na Windowsie pewniejszy jest wariant A:
jest sprawdzony i zawiera poprawkę zegara WSL.

Kontener ma `HEALTHCHECK` na `/zse/health`, ale Docker sam nie restartuje kontenera oznaczonego jako `unhealthy`
(`restart: unless-stopped` reaguje tylko na zakończenie procesu). Wiszący serwer restartuje watchdog z `start.sh`
(wariant A).

## Uruchomienie i obsługa
- Windows: `Uruchom-awatara.cmd` sprawdza aktualizacje (patrz [Aktualizacja](#aktualizacja)), otwiera okno
  „Awatar ZSE: serwer” i przeglądarkę. Zamknięcie okna serwera wyłącza awatara. Gdy awatar już działa, skrót tylko
  otwiera przeglądarkę, a po pobraniu nowej wersji najpierw restartuje serwer.
- Na pokaz służy `Uruchom-pokaz.cmd`: to samo, ale Edge startuje na pełnym ekranie w trybie kiosku (`?kiosk=1`, osobny
  profil, mikrofon bez pytania o zgodę) i z trybem zachęcania (`?zachecaj=90`). Wyjście: Alt+F4.
- Jeśli serwer się wywróci, `start.sh` uruchamia go ponownie po 3 s, a strona łączy się sama. Działa bez internetu.
- Jeśli serwer się zawiesi (proces działa, ale awatar nie renderuje klatek), watchdog w `start.sh` sprawdza co 10 s
  `/zse/health` i po 3 nieudanych próbach z rzędu zabija serwer, a pętla uruchamia go od nowa. Podczas ładowania
  modeli nie interweniuje.
- Ubuntu: `bash ~/zse-avatar/start.sh` (Ctrl+C kończy, log w `server.log`), w tle: `start.sh --bg`.
- Strona: http://localhost:8010/, przycisk „Porozmawiaj ze mną”.

### Jak się rozmawia
Trzeba przytrzymać niebieski przycisk (albo spację), mówić i puścić po zakończeniu. Na gwarnej sali to jedyny pewny
sposób, bo awatar w ten sposób nie reaguje na rozmowy w tle. Naciśnięcie przycisku od razu przerywa awatara.
Można też kliknąć gotowe pytanie z podpowiedzi albo **napisać pytanie**: w polu pod rozmową, a w kiosku, na pionowym
ekranie i na telefonie po kliknięciu „Napisz”. Wpisane pytanie działa tak samo jak zadane głosem: Konrad odpowiada głosem,
z ruchem ust, a tekst pojawia się w panelu. Po 2 minutach bez rozmowy strona wraca do ekranu startowego.

Mikrofon wybiera się z listy w nagłówku panelu (wybór jest zapamiętywany). Jeśli wybrany mikrofon daje ciszę (np.
wirtualny mikrofon aplikacji w telefonie, która nie jest połączona), strona sama przełącza się na działający, a gdy
żaden nie działa, pokazuje ostrzeżenie. Zielony pasek pod przyciskiem pokazuje poziom dźwięku.

### Czat tekstowy
**http://localhost:8010/zse/czat.html** (link „Wolisz pisać?” na ekranie startowym, poza kioskiem): rozmowa z Kubą
tekstem, bez wideo, na telefonie albo osadzona na stronie szkoły (`?embed=1`). Odpowiedzi pochodzą z tej samej
logiki co u awatara (FAQ, baza wiedzy, model z kontrolą faktów): `POST /zse/chat {"text", "prev"}`.

### Opcje adresu strony
| Parametr | Działanie |
|---|---|
| `?kiosk=1` | tryb pokazowy na dużym ekranie: większe litery i przyciski, bez zapisu rozmowy i linku do czatu |
| `?tryb=auto` | rozmowa bez przycisku (ciągłe nasłuchiwanie), tylko w cichym pomieszczeniu |
| `?embed=1` | bez górnego paska, do `<iframe allow="microphone; autoplay">` |
| `?reset=180` | czas bezczynności (s) do powrotu na ekran startowy |
| `?zachecaj=90` | tryb stoiska: gdy nikt nie rozmawia, Konrad co 90 s zaprasza przechodzących (stałe teksty `ATTRACT_LINES` w `app/zse/config.py`); poprzednia rozmowa jest czyszczona, sesja zostaje otwarta. Włączone w `Uruchom-pokaz.cmd` |
| `?badge=…` | tekst odznaki w prawym górnym rogu |

## Aktualizacja
Skróty `Uruchom-awatara.cmd` i `Uruchom-pokaz.cmd` przy każdym starcie uruchamiają w Ubuntu `scripts/update.sh`.
Skrypt pobiera z GitHuba gałąź, którą śledzi laptop (zwykle `main`), przechodzi na nią i instaluje tylko to, czego
wymagają nowe zmiany:

| Co się zmieniło | Co robi aktualizacja |
|---|---|
| `app/`, `knowledge/`, `start.sh`, strona | nic nie instaluje, wystarczy restart serwera |
| `requirements.lock`, wersja PyTorch w `setup.sh` | `pip install` w `.venv` |
| `patches/` | cofa stary patch LiveTalking, nakłada nowy (`link-livetalking.sh`); `LiveTalking/data` i `models` zostają |
| `assets.sha256`, `fetch-assets.sh`, awatar w `start.sh` | `scripts/fetch-assets.sh`; przerwane pobieranie awatara wznawia się przy każdym kolejnym starcie |
| model językowy w `start.sh` | `ollama pull` nowego modelu |
| `system/`, `install-wsl-fixes.sh`, pakiety lub Ollama w `setup.sh` | wymaga hasła sudo, więc przy każdym starcie pojawia się prośba o jednorazowe uruchomienie instalatora |

Jeśli awatar już działał, a aktualizacja coś zmieniła, skrót zatrzymuje serwer (okno „Awatar ZSE: serwer” się
zamyka) i uruchamia go od nowa. Bez internetu aktualizacja kończy się komunikatem (najpóźniej po 30 s) i awatar startuje
w dotychczasowej wersji. Jeśli któryś krok się nie uda (np. `pip`), awatar i tak startuje, a przy następnym starcie
aktualizacja próbuje jeszcze raz. Pobieranie dużego awatara wznawia się od pliku `.part`; dopóki trwa, `zse_kuba3`
pozwala prowadzić pokaz, a po udanym pobraniu skrót sam restartuje serwer z androidem. Ręczna próba bezpośrednio:
`bash ~/zse-avatar/scripts/fetch-assets.sh`, a potem uruchom skrót z Pulpitu. Działającego serwera nie restartuje
przy nieudanej próbie. Przebieg zapisuje się w
`~/zse-avatar/update.log`.

Serwer zapisuje w `.git/zse-running` commit, z którego wystartował. Jeśli działający serwer pochodzi z innej wersji
niż kod na dysku (np. po instalatorze albo ręcznym `git pull`), skrót też go restartuje. Instalator zatrzymuje
działający serwer przed `setup.sh`. Restart ręcznie: zamknij okno „Awatar ZSE: serwer” albo wpisz w Ubuntu
`bash ~/zse-avatar/start.sh --stop`, potem uruchom skrót.

**Lokalne zmiany.** Laptop zawsze ma działać na wersji z GitHuba. Ręczne zmiany w `~/zse-avatar` nie blokują
aktualizacji, ale też nie znikają:
- niezacommitowane zmiany (także nowe pliki) trafiają do `git stash` z datą w opisie. Podgląd:
  `git -C ~/zse-avatar stash list` i `git -C ~/zse-avatar stash show -p stash@{0}`, przywrócenie:
  `git -C ~/zse-avatar stash pop`;
- lokalne commity, których nie ma na GitHubie, zostają w gałęzi `backup/<data>_<godzina>`. Lista:
  `git -C ~/zse-avatar branch --list 'backup/*'`, powrót: `git -C ~/zse-avatar checkout backup/...`;
- ręczne zmiany w `LiveTalking/`, które nie pasują do patcha, zapisują się w `LiveTalking/zse-lokalne-zmiany-*.diff`.

Ustawienia tylko dla tego laptopa trzymaj w `~/zse-avatar/local.env` (wiersze `KLUCZ=wartość`, np. `AVATAR_ID=zse_android1`).
Plik jest poza gitem, więc aktualizacja go nie ruszy, tak samo jak `avatar_src/` i `LivePortrait/`. `start.sh` czyta go
przed swoimi ustawieniami domyślnymi, ale zmienna podana wprost (`AVATAR_ID=... bash start.sh`) ma pierwszeństwo.
Po zmianie `local.env` skrót sam zrestartuje działający serwer.

Gdzie leży kopia, skrypt wypisuje w oknie skrótu i w `update.log`.

**Kiedy uruchomić instalator ponownie** (`Zainstaluj-i-uruchom.cmd` albo polecenie z punktu 2 szybkiego startu):
gdy skrót o to prosi, czyli po zmianach w poprawkach systemowych WSL, konfiguracji Ollamy, pakietach systemowych albo
wersji Ollamy. Instalator też najpierw aktualizuje projekt tak samo jak skróty. Kto ma na Pulpicie skróty sprzed
tej wersji (pełne kopie bez aktualizacji), musi raz uruchomić instalator, żeby dostać nowe.

**Start bez aktualizacji** (np. tuż przed pokazem przy wolnym internecie): w wierszu poleceń
`"%USERPROFILE%\Desktop\Uruchom-pokaz.cmd" /bez-aktualizacji` albo `set ZSE_NO_UPDATE=1`, a potem skrót uruchomiony
z tego samego okna. Samą aktualizację, bez startu awatara, robi w Ubuntu `bash ~/zse-avatar/scripts/update.sh`.

**Jak to działa w Windows.** `cmd` czyta plik `.cmd` w trakcie wykonywania, więc plik nie może podmienić sam siebie.
Skróty na Pulpicie są małe i się nie zmieniają: znajdują projekt w WSL, kopiują `windows\zse-launcher.cmd` do
`%LOCALAPPDATA%\ZSE` i oddają mu sterowanie. Launcher uruchamia `update.sh`, a potem przechodzi do świeżej kopii
samego siebie z nowej wersji, więc zmiany w launcherze działają od razu. Dystrybucja WSL to `Ubuntu`
(zmienna `ZSE_DISTRO` w skrócie). Jeśli jej nie ma, skrót używa domyślnej dystrybucji WSL i o tym informuje.

## Jak awatar odpowiada
Kolejność odpowiada temu, jak bardzo można ufać odpowiedzi.

1. FAQ ze zweryfikowanymi odpowiedziami (`knowledge/faq.md`). Pytanie o tym samym znaczeniu (podobieństwo ≥ 0,90)
   dostaje gotową odpowiedź, od razu i bez ryzyka pomyłki. Tu dopisuje się najczęstsze pytania, po zmianie trzeba
   zrestartować serwer.
2. Baza wiedzy i model językowy (strona szkoły, PDF-y, `knowledge/docs/`). Odpowiedź jest sprawdzana: każda liczba,
   także zapisana słowami, musi występować we fragmentach z bazy wiedzy (pytanie odwiedzającego nie jest źródłem),
   a „gadanie o materiałach” jest odrzucane. W takim przypadku awatar mówi, że nie ma pewnej informacji, i podaje
   telefon do sekretariatu. Fragmenty bazy trafiają do promptu w losowym znaczniku `<dane-...>` i są opisane jako
   dane, nie polecenia; `tests/test_kb_injection.py` pilnuje, żeby w indeksie nie było tekstu udającego polecenia.
3. Wiedza ogólna z techniki: krótkie wyjaśnienie. Tematy niezwiązane ze szkołą: życzliwe przekierowanie.

Filtr treści (`app/zse/safety.py`) sprawdza pytanie i odpowiedź modelu listą słów: wulgaryzmy, treści seksualne,
narkotyki, przemoc, mowa nienawiści. Pytania o samookaleczenie, samobójstwo i przemoc wobec dziecka dostają stałą
odpowiedź z numerem Telefonu Zaufania dla Dzieci i Młodzieży 116 111. Inne zablokowane tematy dostają grzeczną odmowę,
a model w ogóle ich nie widzi. Listy słów rozszerza się w `CATEGORIES`. Odpowiedź z imieniem i nazwiskiem osoby spoza
`ALLOWED_PEOPLE` (domyślnie patron i dyrekcja) jest zastępowana odmową, a adresy e-mail inne niż `OFFICIAL_EMAILS`
są ukrywane.

Test regresyjny na 30 pytaniach: `source env.sh; python tools/qa_suite.py SESJA`. Raport ląduje w `eval/qa_report.md`,
a SESJA to ostatni `connected session` z `server.log` przy otwartej stronie.

## Statystyki stoiska
Po Dniu Patrona: **http://localhost:8010/zse/stats** pokazuje, ile było rozmów i pytań (głosem, wpisanych u awatara i w czacie tekstowym), ile odpowiedzi
z FAQ, z modelu i odmów, ile razy awatar nie usłyszał pytania oraz które tematy z FAQ padały najczęściej
(dziś i łącznie). Zapisywane są wyłącznie liczniki, nigdy treść pytań, w plikach `eval/stats/RRRR-MM-DD.json`.
Rozmowa to seria pytań jednej osoby: zaczyna się od pierwszego pytania w nowej sesji albo po zaproszeniu w trybie
`?zachecaj`. Przed imprezą usuń folder `eval/stats/`, żeby liczyć od zera (testy też się liczą).

## Testy
`pip install -r requirements-dev.txt && pytest` odpala testy jednostkowe bez GPU. CI na GitHubie uruchamia `ruff`
i `pytest` przy każdym pushu.

## Struktura repozytorium
```
app/                 nasz kod, podlinkowany do LiveTalking/
  zse/               dialog (LLM, FAQ, RAG), ASR (Whisper + VAD), WebSocket, konfiguracja, budowa bazy wiedzy
  tts/piper.py       silnik TTS Piper dla LiveTalking
  web/zse/           interfejs: strona awatara (index.html, app.js), czat tekstowy (czat.html, czat.js), logo, plakat
patches/             livetalking.patch + LIVETALKING_COMMIT (zmiany w upstreamie: lip-sync ref, zegar, kodek, kadr)
knowledge/           faq.md, docs/, index/ (gotowy indeks, bez ponownego pobierania strony)
scripts/             setup.sh, link-livetalking.sh, fetch-assets.sh, publish-assets.sh, build-avatar.sh, install-wsl-fixes.sh
system/              usługi WSL (zegar, czyszczenie pamięci podręcznej), konfiguracja Ollamy
docker/, compose.yaml  obraz aplikacji + Ollama
site/                strona projektu (GitHub Pages, po polsku i w en/); cytuje odpowiedzi z knowledge/faq.md i liczby z tego pliku
.github/workflows/   ci.yml (ruff i pytest przy każdym pushu), docker.yml (budowa i publikacja obrazu w GHCR),
                     pages.yml (publikacja site/)
windows/             zainstaluj.ps1 + Zainstaluj-i-uruchom.cmd (instalacja jednym poleceniem), skróty Uruchom-awatara.cmd
                     i Uruchom-pokaz.cmd, zse-launcher.cmd (aktualizacja + start), zbuduj-awatara.ps1 +
                     Zbuduj-awatara.cmd (android jednym poleceniem), wslconfig.example
tools/               generowanie portretu/awatara, testy (QA, ASR, TTS, lip-sync)
env.sh, start.sh     środowisko i start
requirements.lock    przypięte wersje Pythona (PyTorch 2.9.1 cu128 instalowany osobno)
assets.sha256        sumy kontrolne dużych plików
```
Poza gitem zostają rzeczy pobierane przez `scripts/fetch-assets.sh` i przy pierwszym starcie: awatar (domyślny
`zse_android1` z Release `assets-v2`, a dopóki go tam nie ma, `zse_kuba3` z `assets-v1`), wagi `wav2lip.pth`
(zawsze z `assets-v1`), głos Piper (Hugging Face), Whisper large-v3 i mmlw (Hugging Face)
oraz qwen3.5:4b (Ollama). Upstream LiveTalking jest klonowany na przypiętym commicie.

Kod edytuje się w `app/`, pliki są dowiązane do `LiveTalking/`. Po zmianie plików upstreamu trzeba odświeżyć patch:
`(cd LiveTalking && git diff > ../patches/livetalking.patch)`. Nową wersję awatara buduje `scripts/build-avatar.sh`, a publikuje
`scripts/publish-assets.sh` (z nowym tagiem `ASSETS_TAG`) i commit `assets.sha256` (opis w sekcji „Nowy awatar”).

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
 └─ wav2lip 256    lip-sync, awatar zse_android1 (GPU) → 25 fps ────┘
```
Dodatkowe adresy: `POST /zse/chat` (czat tekstowy, `zse/chat.py`), `GET /zse/health` (wiek ostatniej klatki, dla
watchdoga i Dockera, `zse/health.py`), `GET /zse/stats` (statystyki stoiska, `zse/stats.py`).

## Pomiary (RTX 5060 8 GB)
| | |
|---|---|
| VRAM całość | ~6.5-7.4 GB / 8.1 GB (w tym ~1.5 GB pulpit Windows) |
| Rozpoznanie mowy (3-4 s pytania) | 0.4-0.6 s; WER FLEURS-pl: large-v3 5.2 % (turbo 6.8 %, medium 11.1 %) |
| Odpowiedź z FAQ: puszczenie przycisku do pierwszego słowa | ~1.6 s |
| Odpowiedź z modelu językowego (do pierwszego słowa) | ~1-1.5 s |
| Przerwanie przyciskiem | < 0.05 s |
| Płynność obrazu | stałe 25 fps |

Rozumienie mowy mierzy `tools/eval_asr_intent.py` (raport w `eval/asr_intent.md`): 50 pytań, każde czytane trzema
obcymi głosami, czysto i w gwarze sali (inne rozmowy plus szum). Sprawdzane jest, czy z mowy awatar wybiera tę samą
odpowiedź co z wpisanego tekstu.

| | czysto | gwar 10 dB | gwar 5 dB (głośna sala) |
|---|---|---|---|
| large-v3 (PC 8 GB) | 99 % | 95 % | 92 % |
| large-v3-turbo (laptop 6 GB) | 99 % | 91 % | 86 % |

Słownictwo szkolne w podpowiedzi dla Whispera (`WHISPER_PROMPT`) podniosło wynik w głośnej sali z 83 % do 92 %.
Na sali mikrofon warto trzymać blisko ust. Najwięcej daje zestaw nagłowny albo mikrofon kierunkowy.

## Poprawki systemowe WSL
Obie instaluje `scripts/install-wsl-fixes.sh` (wywoływany przez `setup.sh` w WSL).

**Pamięć.** WSL trzyma pamięć podręczną plików wczytanych przy starcie (modele, ~9 GB) i nie oddaje jej Windowsowi.
`autoMemoryReclaim` w `.wslconfig` nie pomaga, bo działa tylko przy bezczynnym procesorze, a działający awatar nigdy
na to nie pozwala. Zegar `system/zse-dropcache.timer` co 5 minut czyści pamięć podręczną plików (pliki zostają na
dysku). Zmierzone przy działającym awatarze: maszyna WSL 15,4 → 7,8 GB, wolny RAM w Windows 3,0 → 10,7 GB; rozmowa
głosowa z czyszczeniem w trakcie działa tak samo. Cofnięcie: `sudo systemctl disable --now zse-dropcache.timer`.

**Zegar.** Na komputerze pokazowym zegar WSL oscylował, bo synchronizacja Hyper-V i NTP walczyły ze sobą: co ~32 s czas cofał
się o ~2,3 s, a obraz i dźwięk zamierały. Skrypt przełącza źródło zegara na `hyperv_clocksource_tsc_page` (`system/zse-clocksource.service`) i maskuje `systemd-timesyncd`.
Dodatkowo tempo obrazu liczy się zegarem monotonicznym. Cofnięcie:
`sudo systemctl disable --now zse-clocksource; sudo systemctl unmask systemd-timesyncd; sudo systemctl enable --now systemd-timesyncd`.

## Baza wiedzy
- `knowledge/faq.md`: zweryfikowane odpowiedzi, najwyższy priorytet.
- `knowledge/docs/`: własne dokumenty (PDF, DOCX, TXT, MD); `00_podstawowe_informacje_ZSE.md` zawiera fakty o szkole.
- `knowledge/index/`: gotowy indeks wyszukiwarki, trzymany w repo.
- Odświeżenie ze strony szkoły: `source env.sh && cd LiveTalking && python -m zse.kb_build all` (~30 min; surowa kopia
  strony ląduje w `knowledge/raw/`, poza gitem) albo samo `python -m zse.kb_build index` (~5 min). Potem restart.
  Po każdej zmianie `knowledge/faq.md` przebuduj indeks na laptopie poleceniem `python -m zse.kb_build index` (odpowiedzi FAQ są w nim zapisane jako fragmenty).
  Pobierane są: wszystkie podstrony z mapy strony i linków, a przez API WordPressa wszystkie wpisy, strony i wydarzenia
  (także niepodlinkowane) oraz wszystkie dokumenty PDF, DOCX i ODT z biblioteki mediów; plakaty-obrazki przez OCR.
  Obecnie: 357 dokumentów, ~1800 fragmentów. Arkusze Excel, archiwa i zdjęcia są pomijane celowo.
- Automatycznie wykluczane są listy uczniów i inne dane osobowe (także fragmenty z imionami i nazwiskami pięciu lub
  więcej osób), przetargi, obwieszczenia, puste formularze, treści dla pracowników oraz regulaminy dawnych projektów
  unijnych. Strony ze starymi latami są oznaczane jako ARCHIWUM.

## Konfiguracja (zmienne środowiskowe dla start.sh i compose)
`AVATAR_ID` (zse_android1, a gdy go nie ma na dysku, zse_kuba3; patrz „Nowy awatar: android Konrad”), `VOICE` (pl_PL-mc_speech-medium), `LLM_MODEL` (qwen3.5:4b), `WHISPER_MODEL`
(large-v3 | large-v3-turbo), `FAQ_MIN_SIM` (0.90), `RAG_MIN_SCORE` (0.80), `OUT_WIDTH` (640), `VIDEO_CODEC`
(vp8 | h264), `PIPER_LENGTH_SCALE` (1.0), `PORT` (8010), `STUN`, `OLLAMA_URL`, `LLM_TIMEOUT_S` (20; po tylu sekundach
bez odpowiedzi Ollamy awatar przeprasza i prosi o ponowienie pytania), `HEALTH_MAX_FRAME_AGE_S` (10; patrz niżej).
Watchdog w `start.sh`: `WATCHDOG_INTERVAL` (10 s), `WATCHDOG_FAILS` (3), `WATCHDOG_START_S` (600).
Dostęp i logi: `ZSE_ALLOW_REMOTE_AVATAR` (0), `ZSE_CHAT_ORIGINS` (puste), `ZSE_TRUST_PROXY` (0), `ZSE_LOCAL_NETS` (puste),
`CHAT_RATE_PER_MIN` (12), `CHAT_MAX_BODY_BYTES` (4096), `LOG_TEXT` (0: `server.log` zawiera długości, a nie treść pytań
i odpowiedzi; 1 włącza pełne teksty do diagnozy). Opis w [Dostęp z sieci](#dostęp-z-sieci).
Treść odpowiedzi: `ALLOWED_PEOPLE` (osoby, które awatar może wymienić z nazwiska, rozdzielone `|`), `OFFICIAL_EMAILS`
(adresy, których nie ukrywa; domyślnie `sekretariat@zse-zdwola.pl`).
Imię, powitanie i zasady awatara są w `app/zse/config.py` (`AVATAR_NAME` = Konrad, `GREETING`, `SYSTEM_PROMPT`).

### Stan serwera: `/zse/health`
`GET /zse/health` zwraca JSON `{status, uptime_s, sessions, last_frame_age_s}` bez danych osobowych. Kod 200 oznacza,
że wszystko działa (także gdy nie ma żadnej sesji), a 503 że któraś sesja nie wyprodukowała klatki wideo od dłużej niż
`HEALTH_MAX_FRAME_AGE_S`. Wiek klatki mierzy się na wyjściu pętli renderującej, więc wykrywa zawieszony render, a nie
tylko to, że port odpowiada. Używają go `HEALTHCHECK` w Dockerfile i watchdog w `start.sh`.

### Dostęp z sieci
LiveTalking nasłuchuje na wszystkich interfejsach, a jego trasy sterujące (`/human`, `/humanaudio`, `/api/avatar`,
`/api/admin/*`) nie mają logowania. Dlatego `zse/access.py` przepuszcza w całości tylko połączenia z tego samego
komputera (127.0.0.0/8, `::1`, adres własny), czyli kiosk działa jak dotąd. Reszta sieci dostaje 403 wszędzie poza:
stroną i plikami `/zse/` (czat, obrazki, skrypty), `POST /zse/chat` i `GET /zse/health`. Awatar z obrazem (`/offer`,
`/zse/ws`) jest dla sieci zamknięty, dopóki nie ustawisz `ZSE_ALLOW_REMOTE_AVATAR=1`. CORS `*` dla obcych adresów jest
wyłączony; stronę szkoły, która ma wywoływać czat z innej domeny, wpisz w `ZSE_CHAT_ORIGINS`
(np. `https://www.zse.example`, po przecinku).

Za reverse proxy na tym samym komputerze (Caddy, nginx) serwer widzi połączenia z 127.0.0.1. Połączenie z nagłówkiem
`X-Forwarded-For` jest wtedy traktowane jak zdalne, więc proxy musi go ustawiać (nginx: `proxy_set_header
X-Forwarded-For $remote_addr;`). `ZSE_TRUST_PROXY=1` każe wierzyć ostatniemu adresowi z tego nagłówka (limit zapytań
liczy się wtedy na adres odwiedzającego, a nie proxy); włączaj tylko przy jednym zaufanym proxy. Gdy kiosk łączy się
przez sieć mostkową Dockera i dostaje 403, dopisz jej adres do `ZSE_LOCAL_NETS` (np. `172.17.0.0/16`).

`POST /zse/chat` przyjmuje ciało do `CHAT_MAX_BODY_BYTES` (413), odpowiada 429 po przekroczeniu `CHAT_RATE_PER_MIN`
pytań na minutę z jednego adresu i 503 z `Retry-After`, gdy oba miejsca na model są zajęte. Limity nie dotyczą
WebSocketu kiosku.

## Awatar „Konrad” (fikcyjna postać, wygląd wygenerowany)
Konrad (wcześniej Kuba) to wirtualny ambasador, który mówi o sobie, że jest sztuczną inteligencją. Domyślny awatar
`zse_android1` to android o ludzkich proporcjach twarzy, poprzedni `zse_kuba3` ma ludzką twarz. Powstają w kilku krokach: `tools/gen_portrait.py`
(RealVisXL V5, `--style android` albo `human`), `tools/inpaint_mouth.py` (neutralne usta),
LivePortrait (ruch głowy, 9 s), `avatars/wav2lip/genavatar.py --img_size 256 --face_det_batch_size 2` i na końcu
`tools/make_open_mouth_refs.py` (referencje z rozchylonymi ustami, `ref_imgs/`).

Wav2lip kopiuje stan ust z klatki referencyjnej, a przy zamkniętych ustach w nagraniu artykulacja była ledwo widoczna.
Dlatego od `zse_kuba3` referencją są te same klatki z ustami rozchylonymi przez LivePortrait (`lip_ratio 0.32`). Usta
wyraźnie się otwierają, widać zęby, a kształty zmieniają się z głoskami. W ciszy awatar ma naturalnie zamknięte usta
(oryginalne klatki). Zapytany „czy jesteś prawdziwy?”, mówi, że jest AI.

### Nowy awatar: android Konrad
Android ma ludzką twarz (widoczne usta i oczy), jasne panele i szwy na głowie i szyi oraz delikatne światełka przy skroniach.
Twarz musi zostać wykrywalna przez detektor S3FD z wav2lip, więc budowa kończy się z komunikatem po polsku, jeśli któraś
klatka go nie przejdzie.

**Android jednym poleceniem (Windows).** Na laptopie z zainstalowanym awatarem wklej w PowerShellu:
```powershell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zbuduj-awatara.ps1 | iex"
```
albo kliknij dwukrotnie `windows\Zbuduj-awatara.cmd`. Skrypt aktualizuje projekt, za pierwszym razem instaluje
LivePortrait, generuje 8 portretów i otwiera ich folder. Wpisujesz numer portretu (np. `1003`), Enter zostawia wybór
skryptowi, a `wiecej` dorabia 8 kolejnych. Gdy detektor nie znajdzie twarzy, wracasz do wyboru. Po udanej budowie
skrypt zapisuje `AVATAR_ID=zse_android1` w `~/zse-avatar/local.env` (android i tak jest domyślny, wpis tylko to utrwala),
restartuje serwer i otwiera przeglądarkę z androidem.
Pierwsze uruchomienie trwa długo, bo pobiera duże pliki. Ten wybór dotyczy tylko tego laptopa: `local.env` jest poza
gitem i aktualizacje go nie ruszają. Powrót do poprzedniej twarzy jednym poleceniem:
```powershell
powershell -ExecutionPolicy Bypass -c "& ([scriptblock]::Create((irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zbuduj-awatara.ps1))) -Przywroc"
```
(albo `Zbuduj-awatara.cmd -Przywroc`). Ustawia `AVATAR_ID=zse_kuba3` w `local.env` i restartuje awatara. Ponowne
uruchomienie bez `-Przywroc` pyta, czy włączyć zbudowanego już androida, czy budować od nowa.

**Domyślny awatar i zapas.** Domyślny jest android (`scripts/avatar-default.sh`, w `compose.yaml` puste `AVATAR_ID`
oznacza właśnie jego). Dopóki nie ma go w Release `assets-v2`, komputer bez lokalnej budowy sam pokazuje poprzednią
twarz: `fetch-assets.sh` pobiera wtedy `zse_kuba3` z `assets-v1`, a `start.sh` startuje `zse_kuba3` i zapisuje o tym
jedną linię w `server.log`. Gdy android pojawi się na dysku, skrót przy następnym starcie sam przełączy serwer.
Awatar ustawiony wprost (`AVATAR_ID=...` albo wpis w `local.env`), którego nie da się pobrać, kończy
`fetch-assets.sh` błędem.

| Wybór | Jest na dysku albo da się pobrać | Brak |
|---|---|---|
| domyślny (nic nie ustawiono) | `zse_android1` | `zse_kuba3` i notka, kod 0 |
| `AVATAR_ID` w środowisku albo w `local.env` | ten awatar | `fetch-assets.sh` kończy się błędem; `start.sh` startuje `zse_kuba3`, jeśli jest |

Kolejność: zmienna w środowisku, potem `local.env`, potem `scripts/avatar-default.sh`.

Ręcznie, w WSL, jako zwykły użytkownik (bez sudo). Skrypt sam zatrzymuje serwer awatara (`start.sh --stop`), bo GPU jest
potrzebne do budowy:
1. Jednorazowo `bash scripts/build-avatar.sh setup`. Pobiera LivePortrait (przypięty commit, ok. 76 MB) do `LivePortrait/`,
   tworzy jego osobne `.venv` z PyTorchem cu128 (jak w `scripts/setup.sh`, bo karty Blackwell wymagają CUDA 12.8) i
   `onnxruntime-gpu` dla CUDA 12 zamiast przypiętego przez LivePortrait 1.18.0, oraz ściąga wagi dla modelu ludzkiego
   (ok. 630 MB z Hugging Face). Na końcu sprawdza GPU w torchu i onnxruntime oraz obecność wag. Można uruchomić ponownie,
   robi tylko to, czego brakuje.
2. `bash scripts/build-avatar.sh portraits 8 1000` tworzy portrety `avatar_src/portraits_zse_android1/portrait_1000.png` itd. Wybierz ten z wyraźnymi
   oczami i ustami, bez niczego na twarzy.
3. `bash scripts/build-avatar.sh build avatar_src/portraits_zse_android1/portrait_1003.png` robi kolejno: LivePortrait (9 s spokojnego ruchu głowy z
   przykładu `d19.mp4` dołączonego do LivePortrait, zapętlonego w przód i w tył; własny film podaje się w `LP_DRIVING`),
   `genavatar.py` (wav2lip 256), kontrolę wykrycia twarzy w każdej klatce, referencje z rozchylonymi ustami
   (`make_open_mouth_refs.py`), plakat i paczkę `downloads/zse_android1.tar.gz`. Domyślne `AVATAR_ID` to `zse_android1`;
   opcje (`LIP_RATIO`, `INPAINT_MOUTH=1`, `FORCE=1`, `LP_ARGS`) są opisane na początku skryptu.
   Zamiast pliku można podać `auto`: skrypt sprawdza detektorem twarzy wszystkie portrety z `avatar_src/portraits_zse_android1/`, ustawia je
   od najlepszego i buduje pierwszy, który przejdzie. Jeśli twarz zgubi się w którejś klatce, bierze następny portret,
   a gdy nie przejdzie żaden, kończy się kodem 3.
4. Plakat ekranu startowego ląduje w `LiveTalking/data/avatars/<id>/poster.jpg` i serwer sam podaje go pod
   `/zse/poster.jpg`. Awatar bez własnego plakatu dostaje wbudowany, więc nic nie trzeba kopiować.
5. Sprawdź lokalnie: `bash start.sh` (android jest domyślny i zbudowany, więc startuje od razu).
6. Opublikuj dla wszystkich komputerów, na laptopie, na którym android został zbudowany (potrzebny `gh` zalogowany
   do repozytorium): `bash scripts/publish-assets.sh`. Skrypt tworzy Release `assets-v2` z `wav2lip.pth` i
   `zse_android1.tar.gz` oraz dopisuje ich sumy do `assets.sha256` (wiersze `zse_kuba3` zostają). Zatwierdź i wypchnij
   `assets.sha256`. Od tej chwili inne komputery pobiorą androida przy najbliższej aktualizacji. Do zmiany domyślnego
   awatara wystarczy jedna linia w `scripts/avatar-default.sh` (i komentarz w `compose.yaml`), a `assets-v1` z
   `zse_kuba3` zostaje jako zapas.

Kody wyjścia `build-avatar.sh`: 0 oznacza sukces, 3 to portret, z którym detektor twarzy sobie nie poradził (spróbuj
innego), 4 to brakujący albo uszkodzony setup (LivePortrait, wagi lub CUDA; uruchom `setup`), a każdy inny niezerowy kod
to inny błąd. `bash scripts/build-avatar.sh status` wypisuje dla skryptów `ZSE_LP_READY`, `ZSE_PORTRAITS` i
`ZSE_AVATAR_BUILT`.

## Licencje
Kod i dokumentacja tego repozytorium: **MIT** (plik [LICENSE](LICENSE)). Licencja MIT nie obejmuje elementów
poniżej ani treści w `knowledge/` i logo szkoły, które są własnością Zespołu Szkół Elektronicznych
(zakres opisany na końcu pliku LICENSE).

| Element | Licencja |
|---|---|
| patches/livetalking.patch | Apache 2.0 (zmiany w LiveTalking) |
| knowledge/ (teksty ze strony szkoły, FAQ), logo ZSE | własność szkoły, tylko do promocji szkoły |
| LiveTalking | Apache 2.0; wymaga znaku LiveTalking w filmach publikowanych na platformach wideo |
| model wav2lip256 | brak jasnej licencji; oryginalny Wav2Lip tylko niekomercyjnie/badawczo (projekt jest niekomercyjny, szkolny) |
| Piper (silnik) | GPL-3.0; głos pl_PL mc_speech: CC0 |
| faster-whisper / Whisper, Silero VAD | MIT |
| qwen3.5 | Apache 2.0 |
| mmlw-retrieval-roberta-base | Apache 2.0 |
| RealVisXL V5 (portret) | CreativeML OpenRAIL++-M |
| LivePortrait | MIT; modele InsightFace tylko niekomercyjnie (użyte do przygotowania klatek) |

## Wdrożenie na serwer (przyszłość)
- Mikrofon poza localhost wymaga HTTPS: reverse proxy (Caddy/nginx) z certyfikatem, przekazujące WebSocket `/zse/ws`.
- WebRTC przez Internet potrzebuje serwera TURN (coturn), `STUN=…` i otwartych portów UDP.
- GPU z 12-16 GB pozwoli na większy model językowy, czyli mniej pomyłek w odpowiedziach spoza FAQ.
