# ZSE Avatar

Konrad, wirtualny ambasador Zespołu Szkół Elektronicznych im. Stanisława Staszica w Zduńskiej Woli. Program na Windows
i Linux: pytasz głosem albo pisząc, a on odpowiada po polsku, z mimiką i ruchem głowy żywego człowieka. Całość działa
na jednym komputerze, bez płatnych usług, a po pobraniu modeli także bez internetu.

![Okno rozmowy](docs/img/rozmowa.jpg)

## Instalacja

**Windows 10 i 11.** Pobierz `ZSE-Avatar_…-setup.exe` z [wydań](https://github.com/konradxmalinowski/zse-avatar/releases)
i uruchom. Uprawnienia administratora nie są potrzebne. Przy pierwszym starcie program sprawdza komputer, dobiera modele
i pobiera je sam (od 0,7 do 7 GB, zależnie od sprzętu).

**Ubuntu 22.04 lub nowsze, Debian 12.** Zainstaluj paczkę `.deb` albo uruchom `.AppImage`.

Nie trzeba instalować Pythona, WSL, Ollamy, CUDA ani niczego innego. Szczegóły: [docs/INSTALACJA.md](docs/INSTALACJA.md).

## Co potrafi

- Rozmowa głosowa z przyciskiem (pewna w gwarze) albo bez rąk. Konradowi można przerwać w każdej chwili.
- 45 sprawdzonych odpowiedzi szkoły i ok. 1800 fragmentów ze strony i dokumentów ZSE. Własne dokumenty i odpowiedzi
  dodaje się w programie.
- Model językowy odpowiada na resztę pytań. Każde zdanie jest sprawdzane przed wypowiedzeniem: liczba, której nie ma
  w źródłach, i nazwisko spoza listy publicznej nie przejdą. Trudne tematy dostają stałą odpowiedź z numerem 116 111.
- Twarz liczona siecią neuronową: na żywo na karcie graficznej (Windows) albo z paczki ruchu, która daje płynny obraz
  na każdym procesorze.
- Profile wydajności, limity pamięci i procesora, podgląd obciążenia, diagnostyka, aktualizacje z możliwością powrotu.
- Pełny ekran na stoisko (F11 albo `--kiosk`), zapraszanie przechodzących, anonimowe statystyki.

## Dokumentacja

| | |
|---|---|
| [Instalacja](docs/INSTALACJA.md) | instalacja, pierwsze uruchomienie, usuwanie, praca bez internetu |
| [Wymagania](docs/WYMAGANIA.md) | jaki komputer do czego wystarcza |
| [Konfiguracja](docs/KONFIGURACJA.md) | ustawienia, profile, stoisko, baza wiedzy |
| [Modele](docs/MODELE.md) | co jest pobierane, skąd i dokąd |
| [Aktualizacje](docs/AKTUALIZACJE.md) | nowe wersje, powrót do poprzedniej, przejście ze starej wersji WSL |
| [Problemy](docs/PROBLEMY.md) | gdy coś nie działa |
| [Architektura](docs/ARCHITEKTURA.md) | jak to jest zbudowane i dlaczego tak |
| [Pomiary](docs/POMIARY.md) | szybkość, pamięć, rozpoznawanie mowy, co zostało sprawdzone, a co nie |
| [Budowanie i wydania](docs/BUDOWANIE.md) | dla programistów |
| [Licencje](docs/LICENCJE.md) | program, modele, postać, treści szkoły |

Kod: MIT. Program pomocniczy `zse-worker`: GPL-3.0. Konrad jest postacią fikcyjną o wygenerowanym wyglądzie i na pytanie
mówi, że jest sztuczną inteligencją.
