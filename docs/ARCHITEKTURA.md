# Architektura

```
zse-avatar            okno: Tauri 2, interfejs React
 ├ zse-core           rozmowa, wiedza, filtry, modele, plan zasobów, nadzór procesów, aktualizacje
 ├ zse-audio          mikrofon i głośniki (cpal)
 │
 ├─ potok ─ zse-worker asr     mowa → tekst       Parakeet, ONNX Runtime, procesor
 ├─ potok ─ zse-worker vad     czy ktoś mówi      Silero
 ├─ potok ─ zse-worker tts     tekst → głos + dokładny czas każdej głoski     Piper
 ├─ potok ─ zse-worker face    25 obrazów na sekundę                          LivePortrait
 └─ 127.0.0.1 ─ llama-server   model językowy     llama.cpp: Vulkan albo procesor
```

Każdy silnik jest osobnym procesem. Awaria jednego nie zamyka okna, a nadzorca uruchamia go ponownie (po pięciu awariach
w dwie minuty przestaje i pokazuje przyczynę). Procesy rozmawiają przez standardowe wejście i wyjście
(`crates/zse-ipc`): nagłówek JSON i dane binarne, bez otwierania portów. Wyjątkiem jest `llama-server`, który słucha
tylko na `127.0.0.1`, na losowym porcie i z kluczem wymyślonym na czas jednego uruchomienia.

Procesy nie zostają po programie, pilnują tego trzy niezależne mechanizmy: zamknięte wejście kończy proces, w Windows
wszystkie należą do obiektu zadania zamykanego razem z programem, w Linuksie jądro zabija je przez `PR_SET_PDEATHSIG`.

## Droga pytania

1. Mikrofon, 16 kHz. Przycisk wyznacza początek i koniec, a w trybie swobodnym robi to wykrywanie mowy.
2. Rozpoznanie tekstu, odsianie szumu i echa własnego głosu.
3. `dialog.rs`, w kolejności zaufania:
   - filtr treści (temat zablokowany nigdy nie trafia do modelu),
   - gotowa odpowiedź z FAQ, gdy pytanie jest podobne do jednego wpisu i wyraźnie mniej do pozostałych,
   - model językowy z fragmentami bazy wiedzy w losowo oznaczonym bloku danych.
4. Każde zdanie modelu jest sprawdzane, gdy tylko się skończy: liczby muszą mieć źródło, nazwiska muszą być na liście
   publicznej, adresy e-mail są maskowane. Dopiero wtedy trafia do głosu. Kolejne zdanie powstaje, gdy słychać poprzednie.
5. Pytania są numerowane. Nowe unieważnia wszystko, co należało do starego, więc odpowiedzi się nie nakładają.

## Twarz

Jeden portret wystarcza. LivePortrait przedstawia twarz jako 21 punktów w przestrzeni i z nich maluje obraz. Program
steruje punktami: żuchwą, szerokością ust, uśmiechem, powiekami, wzrokiem, brwiami i obrotem głowy (`face/lp.rs`).

- **Usta** wynikają z czasu trwania głosek, który podaje sam model głosu. Sąsiednie głoski na siebie wpływają, a m, b
  i p zawsze domykają wargi (`face/life.rs`).
- **Głowa** porusza się po trajektoriach zmierzonych na nagraniach ludzi, łączonych losowo bez skoków.
- **Oczy** mrugają co 2-6 sekund, wzrok robi krótkie skoki, podczas namysłu ucieka na bok. Brwi podążają za akcentem.

Dwa sposoby rysowania używają tego samego modelu:

- **na żywo:** każda klatka liczona na karcie graficznej, ruch bez powtórzeń,
- **paczka ruchu:** 825 klatek w pięciu ujęciach (słucha, myśli, mówi…) i 18 kształtów dolnej połowy twarzy dla co
  piątej klatki, policzone wcześniej. Procesor tylko je składa, ok. 5 ms na klatkę. Ujęcia łączą się tam, gdzie
  pozy są najbardziej podobne.

## Dlaczego tak

| Rozważane | Decyzja |
|---|---|
| Wav2Lip, LiveTalking (stara wersja) | odrzucone: porusza samymi ustami w zapętlonym filmie, 8 GB VRAM, CUDA, niejasna licencja |
| AVTR-1 (2026) | bardzo dobra jakość, ale wymaga CUDA i TensorRT, a część składników jest tylko niekomercyjna |
| Ditto | ruch z dźwięku w stylu LivePortrait, Apache 2.0; cięższy, wart sprawdzenia jako następny krok |
| Model 3D z riggingiem | łatwy do uruchomienia, ale widać, że to grafika, nie człowiek |
| **LivePortrait + własne sterowanie** | **wybrane:** fotorealizm, licencja MIT, ONNX bez CUDA i możliwość policzenia obrazów wcześniej |
| Whisper large-v3 | potrzebuje karty; Parakeet na procesorze daje podobną trafność i zwalnia 3 GB VRAM |
| Ollama | osobna usługa do zainstalowania; llama.cpp to jeden folder uruchamiany przez program |
| Model wektorowy do wyszukiwania (mmlw) | nie jest publikowany w formacie, który dałoby się pobrać bez Pythona; polski stemmer z trigramami jest natychmiastowy i nie dał błędnych gotowych odpowiedzi w testach |
| Electron | Tauri używa przeglądarki systemowej, instalator jest o ok. 100 MB mniejszy, a rdzeń i tak jest w Rust |
