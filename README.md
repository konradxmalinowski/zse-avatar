# ZSE Avatar

[![CI](https://github.com/konradxmalinowski/zse-avatar/actions/workflows/ci.yml/badge.svg)](https://github.com/konradxmalinowski/zse-avatar/actions/workflows/ci.yml)
[![Licencja: MIT](https://img.shields.io/badge/licencja-MIT-426b58)](LICENSE)

[English](README.en.md) | [Posłuchaj Konrada na stronie projektu](https://konradxmalinowski.github.io/zse-avatar/)

Konrad jest wirtualnym ambasadorem Zespołu Szkół Elektronicznych w Zduńskiej Woli. Pytasz głosem albo pisząc, a on
odpowiada po polsku, z mimiką i ruchem głowy. To zwykły program na Windows i Linux. Cała rozmowa odbywa się na jednym
komputerze: bez płatnych usług, bez karty graficznej, a po pobraniu modeli także bez internetu.

![Okno rozmowy: Konrad odpowiada na pytanie o kierunki](docs/img/rozmowa.jpg)

## Instalacja

**Windows 10 i 11:** pobierz `ZSE-Avatar_…-setup.exe` z [wydań](https://github.com/konradxmalinowski/zse-avatar/releases)
i uruchom. Uprawnienia administratora nie są potrzebne.

**Ubuntu 22.04 i nowsze, Debian 12:** zainstaluj paczkę `.deb` albo uruchom `.AppImage`.

Pierwsze uruchomienie sprawdza komputer, proponuje modele i pobiera je (od 0,7 do 7 GB). Wystarczy 4 GB pamięci na gotowe
odpowiedzi, 8 GB z modelem językowym. Szczegóły: [instalacja](docs/INSTALACJA.md), [wymagania](docs/WYMAGANIA.md).
Jeśli na liście wydań nie ma jeszcze wersji 2, zbuduj program ze źródeł.

## Jak odpowiada

1. **Parakeet** zamienia mowę na tekst.
2. Jeśli pytanie pasuje do jednej z ponad 180 gotowych odpowiedzi (szkoła, rekrutacja, egzaminy, podstawy techniki), Konrad mówi właśnie ją. Dźwięk słychać po 0,2-0,9 s.
3. W pozostałych sprawach **Qwen3.5** układa odpowiedź z fragmentów dokumentów szkoły.
4. Każde zdanie jest sprawdzane przed wypowiedzeniem. Liczba, której nie ma w źródłach, i nazwisko spoza listy publicznej
   nie przejdą. Trudne tematy dostają stałą odpowiedź z numerem 116 111.
5. **Piper** tworzy głos, a **LivePortrait** twarz, 25 klatek na sekundę.

Wypowiedź można przerwać w każdej chwili. Własne dokumenty i odpowiedzi dodaje się w programie. Na stoisko jest pełny
ekran (F11 albo `--kiosk`) i zapraszanie przechodzących.

Czego nie udało się jeszcze sprawdzić, piszę otwarcie w [pomiarach](docs/POMIARY.md). Najważniejsze: rozmowa z żywymi
ludźmi w głośnej sali. Twarz liczona na żywo jest na razie za wolna nawet na RTX 5060, więc program używa paczki ruchu.

## Budowanie ze źródeł

Potrzebne są Rust, Node 22, clang i CMake ([biblioteki systemowe](docs/BUDOWANIE.md)).

```bash
git clone https://github.com/konradxmalinowski/zse-avatar
cd zse-avatar
node tools/build/package.mjs        # instalatory w target/release/bundle
cargo test --workspace
```

| Folder | Co w nim jest |
|---|---|
| `crates/zse-core` | rozmowa, wiedza, filtry, modele, plan zasobów, aktualizacje |
| `crates/zse-worker` | osobne procesy: rozpoznawanie mowy, głos, twarz |
| `crates/zse-audio`, `crates/zse-ipc` | dźwięk i komunikacja między procesami |
| `desktop` | okno: Tauri 2 i React |
| `assets` | postacie, baza wiedzy, lista modeli |
| `site` | strona projektu |

## Własny awatar

Kod można przerobić na awatara innej szkoły, muzeum albo urzędu. [Instrukcja](docs/WLASNY_AWATAR.md) wymienia wszystko,
co trzeba podmienić.

## Jak pomóc

Najbardziej przydadzą się testy na różnych kartach graficznych i mikrofonach oraz próby z ludźmi w głośnej sali. Zacznij od
[CONTRIBUTING.md](CONTRIBUTING.md). Błędy i pomysły zgłaszaj w
[Issues](https://github.com/konradxmalinowski/zse-avatar/issues/new/choose), a luki bezpieczeństwa tak, jak opisuje
[SECURITY.md](SECURITY.md).

## Dokumentacja

[Konfiguracja](docs/KONFIGURACJA.md), [modele](docs/MODELE.md), [aktualizacje](docs/AKTUALIZACJE.md),
[problemy](docs/PROBLEMY.md), [architektura](docs/ARCHITEKTURA.md), [pomiary](docs/POMIARY.md),
[budowanie i wydania](docs/BUDOWANIE.md), [licencje](docs/LICENCJE.md), [lista zmian](CHANGELOG.md).

## Licencja

Kod jest na licencji [MIT](LICENSE). Wyjątki opisuje [NOTICE.md](NOTICE.md): skompilowany `zse-worker` ma GPL-3.0,
a teksty i logo szkoły należą do ZSE i nie wolno ich używać gdzie indziej. Konrad jest postacią fikcyjną o wygenerowanym
wyglądzie i na pytanie mówi, że jest sztuczną inteligencją.
