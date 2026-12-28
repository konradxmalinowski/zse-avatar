# Pomiary i stan sprawdzenia

Tabele: 25 grudnia 2026, wersja 2.0.0. Pomiary z kartą graficzną są w osobnej części niżej. Maszyny do tabel: Linux z 2 rdzeniami i maszyny GitHuba (Windows, Linux) z 4 wątkami, wszystkie bez karty graficznej.
To mniej niż w typowym laptopie, więc czasy na zwykłym komputerze powinny być krótsze.

## Od końca pytania do dźwięku

| | Stara wersja (RTX 5060, 8 GB VRAM) | Nowa (2 rdzenie, bez karty) |
|---|---|---|
| Rozpoznanie mowy | ok. 0,5 s | 0,05-0,28 s |
| Odpowiedź z FAQ | ok. 0,1 s | poniżej 0,02 s |
| Głos | ok. 0,3 s | 0,1-0,4 s |
| **Razem, odpowiedź z FAQ** | **ok. 1,6 s** | **0,2-0,9 s** |
| Obraz | 25 kl./s, ok. 3 GB VRAM | 25 kl./s, 0 VRAM, ok. 5 ms procesora na klatkę |
| Przerwanie wypowiedzi | do kilkuset ms | poniżej 1 ms do ciszy w odtwarzaczu |

Kolumna „stara” pochodzi z dokumentacji poprzedniej wersji, nie z ponownego pomiaru.

## Pamięć

| Proces | RAM |
|---|---|
| Rozpoznawanie mowy | ok. 0,75 GB |
| Głos | 0,2-0,3 GB |
| Twarz z paczki | 0,1 GB |
| Wykrywanie mowy | 0,03 GB |
| Okno i rdzeń | ok. 0,4 GB |
| Model językowy 2B / 4B / 9B | ok. 1,9 / 3,6 / 6,4 GB (z obliczeń na podstawie rozmiaru, nie z pomiaru) |

Tryb stoiska, praca ciągła (Linux): rdzeń 185 MB bez zmian przez 24 minuty, okno rośnie do ok. 275 MB i tam zostaje.
Z zaproszeniem co 20 sekund rdzeń zatrzymuje się na ok. 220 MB. Całego dnia pracy nie sprawdzono.

## Rozpoznawanie mowy w hałasie

50 pytań czytanych dwoma głosami (100 nagrań), z domieszką gwaru. Liczy się, czy padła ta sama odpowiedź co na pytanie wpisane z klawiatury.

| | Cicho | Gwar 10 dB | Gwar 5 dB |
|---|---|---|---|
| Nowa: Parakeet int8, procesor | 99% | 97% | 90% |
| Stara: Whisper large-v3, karta | 99% | 95% | 92% |
| Stara: Whisper turbo, karta | 99% | 91% | 86% |

Pytania mówił syntezator, nie ludzie, więc wyniki są optymistyczne. Liczby starej wersji pochodzą z jej raportu
(te same pytania, trzy głosy). Sam gwar bez pytania w 27 z 30 prób daje jakiś tekst. Dlatego domyślny jest przycisk.
Powtórzenie: `python tools/eval_speech.py`.

## Trafność gotowych odpowiedzi

334 pytania testowe, w tym 38 bez gotowej odpowiedzi. Konrad mówi od razu właściwą odpowiedź na 277 z 296, reszta idzie do
modelu. **Błędnych gotowych odpowiedzi: 0.** Pilnuje tego test w CI. Część sformułowań z tych zestawów trafiła potem do FAQ,
więc wynik jest optymistyczny.

Uczciwszy obraz daje próba na 73 pytaniach ułożonych już po napisaniu odpowiedzi, zanim cokolwiek do nich dopasowano. Bez modelu
językowego stara baza (45 odpowiedzi) trafiała w 1 z nich, nowa w 42.

Daty (ferie, matury, egzaminy) mają w `faq.md` termin ważności. Po nim awatar mówi odpowiedź ogólną zamiast starej daty.

## Co zostało sprawdzone

| Obszar | Jak |
|---|---|
| Filtry treści, liczby, nazwiska | 1190 tekstów porównanych z poprzednią wersją, zgodność pełna |
| Cała rozmowa głosowa | prawdziwe modele, Linux i Windows, na czystych systemach w CI |
| Instalacja, ponowna instalacja, usunięcie | Windows Server 2022 i 2025, Ubuntu 22.04 i 24.04, Debian 12, w CI |
| Awaria procesu i całego programu | zabicie procesu: wraca sam; zabicie programu: nic nie zostaje |
| Pobieranie | przerwanie, wznowienie, zła suma, brak miejsca, brak sieci |
| Aktualizacje | lokalny serwer udający GitHuba: pobranie, zła suma, powrót, nieudana aktualizacja |
| Model językowy | prawdziwy `llama-server` z malutkim modelem testowym: start, strumień, przerwanie, uszkodzony plik |
| Okno | testy jednostkowe i przejście wszystkich widoków z klikaniem w wirtualnym ekranie |

## Na komputerze z kartą (28 grudnia 2026)

Windows 11, Ryzen 5 7600X, 32 GB RAM, RTX 5060 8 GB, Qwen3.5 9B na karcie.

- **Odpowiedzi modelu:** 20 pytań spoza FAQ i podchwytliwych (`zse-tool qa`). Pierwsze zdanie zwykle po 0,8-1,4 s, raz po 5,7 s,
  bez czasu głosu. W tej próbie bez zmyślonych liczb i nazwisk. Model nadal bywa ogólnikowy i czasem dopowiada coś o szkole.
- **Render twarzy na żywo:** 8 klatek na sekundę przy 96% obciążenia karty, za mało. Program po kilku sekundach przechodzi na
  paczkę ruchu (25 klatek) i zapamiętuje pomiar. Większość czasu zajmują sploty trójwymiarowe w DirectML.

## Czego nie dało się sprawdzić

- **Dźwięk w Windows.** Maszyny CI nie mają karty dźwiękowej. Mikrofon i głośniki sprawdzono w Linuksie na urządzeniach
  wirtualnych.
- **Windows 10 i 11 w wersji domowej.** Testy idą na wersjach serwerowych o tym samym jądrze.
- **Aktualizacja z prawdziwego wydania.** Możliwa dopiero, gdy na GitHubie będą dwa wydania.
- **Rozpoznawanie mowy żywych ludzi** w prawdziwej, głośnej sali.
