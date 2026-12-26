# Własny awatar

Jak zrobić z tego projektu awatara innej szkoły, muzeum albo urzędu. Tekstów i logo ZSE nie wolno użyć ponownie
([NOTICE](../NOTICE.md)), więc punkty 1-3 są obowiązkowe.

Tożsamość jest dziś zapisana w kilku miejscach kodu. Przeniesienie jej do jednego pliku to dobry pierwszy wkład w projekt.

## 1. Wiedza

- `assets/knowledge/faq.md`: gotowe odpowiedzi. Wpis to nagłówek `## klucz`, kilka linii `? pytanie` i odpowiedź czytana
  na głos. Pisz pełnymi zdaniami, liczby słownie. Zostaw wpisy, w których awatar mówi, że jest
  programem, tylko dopasuj ich treść.
  Linia `! od 2027-02-01 tekst` podmienia odpowiedź od podanego dnia, więc stare terminy same znikają.
- `assets/knowledge/chunks.jsonl`: fragmenty dokumentów dla modelu językowego. Tworzy je `tools/knowledge/build.py`: ustaw
  w nim `SITE`, wyczyść `tools/knowledge/docs`, włóż tam własne pliki i uruchom `python tools/knowledge/build.py all`.
  Gdy zmieniasz tylko pliki w `docs`, wystarczy `python tools/knowledge/build.py docs`.

Na próbę wystarczy samo FAQ i dokumenty dodane w programie, w Ustawieniach na stronie Baza wiedzy.

## 2. Imię, powitanie i kontakt

| Plik | Co zmienić |
|---|---|
| `crates/zse-core/src/dialog.rs` | `GREETING`, `INVITATIONS` i nazwa miejsca w poleceniu dla modelu (`system_prompt`) |
| `crates/zse-core/src/polish.rs` | `Rules`: osoby, o których wolno mówić, oficjalne adresy, telefon podawany przy braku informacji; wymowa skrótów |
| `crates/zse-core/src/safety.rs` | stałe odpowiedzi na trudne tematy i `EMAIL_MASK`, czyli co awatar mówi zamiast prywatnego adresu |
| `crates/zse-core/data/safety.json` | słowa, po których rozpoznaje trudny temat, i wyjątki |
| `crates/zse-core/src/hearing.rs` | poprawki nazw własnych, które rozpoznawanie mowy przekręca |
| `desktop/ui/src/Talk.tsx`, `Setup.tsx` | przykładowe pytania i teksty pierwszego uruchomienia |

## 3. Logo i nazwa programu

- `desktop/ui/src/logo.png` i ikony: `cd desktop && ui/node_modules/.bin/tauri icon LOGO.png`.
- `desktop/src-tauri/icons/installer-*.bmp`: grafika instalatora, 164×314 i 150×57 pikseli.
- `desktop/src-tauri/tauri.conf.json`: `productName`, `identifier`, `publisher`.
- `crates/zse-core/src/update.rs`: `REPO`, żeby program szukał aktualizacji w Twoim repozytorium, a nie w tym.

## 4. Postać i głos

Można zostawić Konrada. Nowa postać wymaga portretu i paczki ruchu, opis jest w [MODELE](MODELE.md). Nie używaj zdjęcia
prawdziwej osoby bez jej zgody. Inny głos Piper dodaje się w `assets/catalog.json`.

## 5. Testy

Pytania w `crates/zse-core/tests/data/questions*.json` dotyczą ZSE. Napisz własne: pilnują, żeby awatar nie dawał błędnych
gotowych odpowiedzi. `parity.json` porównuje filtry z pierwszą wersją programu i w innym projekcie można usunąć go razem
z `tests/parity.rs`.

Potem `cargo test --workspace` i `node tools/build/package.mjs`.
