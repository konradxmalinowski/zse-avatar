# Budowanie i wydania

Potrzebne: Rust stable, Node 22, clang z libclang, CMake. W Linuksie także
`libwebkit2gtk-4.1-dev libasound2-dev librsvg2-dev patchelf`, w Windows Visual Studio Build Tools (C++).

```bash
node tools/build/package.mjs               # instalatory w target/release/bundle
node tools/build/package.mjs --no-bundle   # sam program
```

Skrypt buduje interfejs, `zse-worker`, pobiera ONNX Runtime (z sumą kontrolną) i składa paczki.

## Praca nad kodem

W Windows przed samym `cargo build` ustaw `$env:CL = '/FI"' + (Resolve-Path tools\build\msvc.h) + '"'` (skrypt powyżej
robi to sam). Bez tego nowsze Visual Studio odrzuca nagłówki espeak-ng.

```bash
cargo build --release -p zse-worker && node tools/build/fetch.mjs
(cd desktop && ui/node_modules/.bin/tauri dev)                       # okno z podmianą na żywo
cargo test --workspace && (cd desktop/ui && npm test)
cargo run --release -p zse-core --bin zse-tool -- talk "Jakie kierunki?"   # cała rozmowa bez okna
```

`zse-tool` potrafi też `hw` (co wykryto i co zaplanowano), `install`, `faq` i `qa`. Testy wymagające prawdziwych modeli
pomijają się, gdy brakuje zmiennych `ZSE_WORKER`, `ZSE_ORT_LIB`, `ZSE_MODELS`, `ZSE_LLAMA_DIR`, `ZSE_TINY_GGUF`.

## GitHub Actions

| Workflow | Kiedy | Co robi |
|---|---|---|
| CI | każdy push i PR | formatowanie, clippy, testy w Linuksie i Windows, audyt zależności, próba na „starym komputerze” |
| Instalatory | push do `main` | buduje paczki, a potem instaluje je na czystych systemach, rozmawia, zabija, aktualizuje i usuwa |
| Wydanie | tag `vX.Y.Z` | sprawdza zgodność wersji, powtarza powyższe i tworzy **szkic** wydania |
| Paczka ruchu awatara | ręcznie | liczy obrazy nowej postaci |

## Nowe wydanie

1. Zmień wersję w `Cargo.toml`, `desktop/src-tauri/tauri.conf.json` i `desktop/ui/package.json`, dopisz sekcję
   w `CHANGELOG.md`, uruchom `cargo check` (odświeży `Cargo.lock`).
2. Po zielonym CI: `git tag vX.Y.Z && git push origin vX.Y.Z`.
3. Sprawdź szkic na GitHubie i kliknij Publish. Dopiero wtedy programy użytkowników zobaczą nową wersję.

Nazwy plików mają znaczenie: aktualizacja szuka `…-setup.exe`, `.deb`, `.AppImage` i `SHA256SUMS` w wydaniu z tagiem
`vX.Y.Z`. Wydania wstępne (pre-release) i wydania z zasobami są pomijane.

## Strona projektu

Pliki w `site/`, bez etapu budowania; publikuje je workflow po zmianie na `main`. Filmy z odpowiedziami robi
`python tools/site/record.py target/release/zse-worker FOLDER_MODELI`.

## Baza wiedzy

Gotowe odpowiedzi: `assets/knowledge/faq.md`. Treści ze strony szkoły: `python tools/knowledge/build.py all`, potem
`cargo test -p zse-core`, który sprawdza trafność odpowiedzi i brak tekstu udającego polecenia dla modelu.
