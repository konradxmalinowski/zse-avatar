# Zmiany

## 2.0.1

- Model językowy rozgrzewa się podczas ładowania, więc pierwsze pytanie nie czeka na przygotowanie karty graficznej
  (na RTX 5060 zdarzyło się 21 s, teraz ok. 1 s).
- Mniej błędów w odmianie słów w odpowiedziach modelu i mniej dopowiedzeń o szkole przy pytaniach z wiedzy ogólnej.
- Nowe gotowe odpowiedzi: firmy przyjmujące na praktyki i pytania zadane po angielsku.
- Zdania w rodzaju „w dostępnych mi informacjach” są zastępowane zwykłą odmową z numerem sekretariatu.
- Pomiar karty graficznej nie przepada, gdy Windows zmieni kolejność kart. Po tej aktualizacji program zmierzy ją raz od nowa.
- Linux: poprawka bezpieczeństwa biblioteki zbus (RUSTSEC-2026-0724).

## 2.0.0

Awatar jest teraz zwykłym programem na Windows i Linux.

- Instalacja jednym plikiem, bez WSL, Ubuntu, Pythona, Ollamy, CUDA i przeglądarki.
- Nowa twarz: mimika całej twarzy, ruch głowy, mruganie, wzrok i brwi zamiast samych ust. Render na żywo na karcie
  graficznej w Windows albo paczka ruchu, płynna na każdym procesorze.
- Dwa wyglądy Konrada: android (domyślny) i uczeń w marynarce.
- Karta graficzna przestała być konieczna. Działa każda: NVIDIA, AMD, Intel.
- Ponad 180 gotowych odpowiedzi zamiast 45: życie szkoły, rekrutacja i punkty, terminy i zasady egzaminów, wyniki, miasto oraz
  podstawy elektroniki, elektryki, informatyki i robotyki. Odpowiedzi z datami same się przedawniają.
- Pierwsze słowo odpowiedzi z FAQ po 0,2-0,9 s, także bez karty (wcześniej ok. 1,6 s na RTX 5060).
- Odpowiedzi modelu są wypowiadane zdanie po zdaniu, każde po sprawdzeniu.
- Nowy interfejs: Konrad wypełnia całe okno, sterowanie mieści się w jednym pasku, a zapis rozmowy jest opcjonalny.
  Motyw jasny i ciemny, tryb bez interfejsu (F9), konfiguracja krok po kroku ze sprawdzeniem wszystkich składników.
- Pliki dla współtwórców, instrukcja robienia własnego awatara i jasny podział licencji.
- Własne dokumenty i odpowiedzi dodawane w programie.
- Profile wydajności, limity zasobów, podgląd obciążenia, diagnostyka z raportem.
- Aktualizacje z poziomu programu i powrót do poprzedniej wersji.
- Komputery ze starą wersją działają dalej, dopóki ktoś nie zainstaluje nowej.

Usunięte: czat dla innych urządzeń w sieci szkolnej (program niczego nie wystawia do sieci) i wersja Docker.
