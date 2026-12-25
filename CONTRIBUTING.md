# Jak pomóc

Issues and pull requests in English are welcome.

## Co się przyda najbardziej

- **Testy na sprzęcie, którego nie mam:** twarz na żywo na kartach NVIDIA, AMD i Intel, mikrofony i głośniki w Windows 10 i 11.
- **Próby z ludźmi** w głośnym miejscu. Dotychczasowe wyniki pochodzą z pytań czytanych przez syntezator.
- **Odpowiedzi modelu językowego:** pytania, na które Konrad odpowiada źle, razem z poprawną odpowiedzią i źródłem.
- **Przeniesienie nazwy, powitania i kontaktu do jednego pliku**, żeby łatwiej było zrobić [własnego awatara](docs/WLASNY_AWATAR.md).

## Zgłoszenia

Błąd zgłaszaj przez [formularz](https://github.com/konradxmalinowski/zse-avatar/issues/new/choose) i dołącz raport:
Ustawienia, Diagnostyka, „Zapisz raport”. Nie ma w nim nazwy użytkownika, a treść pytań tylko wtedy, gdy włączono jej
zapisywanie. Przejrzyj go przed wysłaniem. Luki bezpieczeństwa: [SECURITY.md](SECURITY.md).

## Zmiany w kodzie

1. Przy większej zmianie zacznij od zgłoszenia, żeby uzgodnić kierunek.
2. Zrób fork i gałąź od `main`. Przygotowanie środowiska: [docs/BUDOWANIE.md](docs/BUDOWANIE.md),
   budowa programu: [docs/ARCHITEKTURA.md](docs/ARCHITEKTURA.md).
3. Przed wysłaniem uruchom to samo co CI:

   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets --release -- -D warnings
   cargo test --workspace
   cd desktop/ui && npm run build && npm test
   ```

4. W opisie napisz, co się zmienia dla użytkownika i jak to sprawdzono. Do zmian wyglądu dołącz zrzuty w obu motywach.

Kilka zasad:

- Teksty w programie są po polsku, komentarze w kodzie po angielsku.
- Program nie wysyła niczego poza pobieraniem modeli i sprawdzaniem wersji. Zmiana tej zasady nie zostanie przyjęta.
- Filtry treści i sprawdzanie liczb chronią młodszych rozmówców. Ich osłabienie wymaga uzasadnienia i testu.
- Do bazy wiedzy nie trafiają dane uczniów ani prywatne dane kogokolwiek.
- Nowy model lub biblioteka musi mieć licencję pozwalającą na rozpowszechnianie. Dopisz ją do [docs/LICENCJE.md](docs/LICENCJE.md).

Wysyłając zmianę, zgadzasz się na licencję [MIT](LICENSE), a dla `crates/zse-worker` na GPL-3.0-or-later.
Obowiązują [zasady współpracy](CODE_OF_CONDUCT.md).
