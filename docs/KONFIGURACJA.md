# Konfiguracja

Wszystko ustawia się w programie i działa od razu. Ustawienia są w pliku `settings.json` (`%APPDATA%\ZSE Avatar`, w
Linuksie `~/.config/zse-avatar`). Uszkodzony plik program odkłada na bok i startuje z domyślnymi.

## Stoisko

- **Pełny ekran:** F11, przycisk „Pełny ekran” albo start z `--kiosk` (dopisz do skrótu za cudzysłowem).
- **Zapraszanie przechodzących:** Ustawienia, Rozmowa. Konrad co jakiś czas się odzywa, gdy nikt nie rozmawia.
- **Czyszczenie rozmowy:** po ustalonej ciszy ekran wraca do początku, a awatar zapomina poprzednie pytanie.
- **Zwalnianie pamięci:** po 20 minutach bez rozmowy model językowy opuszcza pamięć. Z włączonym zapraszaniem zostaje.
- **Statystyki:** Diagnostyka. Zapisywane są liczniki, nigdy treść pytań. Przed imprezą można je wyzerować.

## Sposób mówienia

Domyślnie trzeba przytrzymać przycisk albo spację. W gwarze to jedyny pewny sposób. Tryb swobodny sam wykrywa początek
i koniec wypowiedzi, nadaje się do cichego pokoju. Własny głos z głośników awatar rozpoznaje i pomija.

## Profile i limity

Widok Zasoby. Profil Automatyczny dobiera modele do sprzętu i mówi zwykłymi zdaniami, co wybrał i dlaczego. W profilu
Własnym ustawiasz:

- **RAM:** limit dla wszystkich procesów awatara razem. Program dobiera do niego modele, a gdy zużycie mimo to go
  przekroczy, robi to, co wybrano w „Brak pamięci”: mniejszy model, wyłączenie modelu albo samo ostrzeżenie.
- **Pamięć karty:** ile może zająć model językowy i twarz. Reszta modelu trafia do zwykłej pamięci.
- **Procesor:** w Windows twardy limit pilnowany przez system, w Linuksie ograniczenie do części rdzeni.
- **Wątki** i **priorytet** procesów.

## Baza wiedzy

- **Sprawdzone odpowiedzi:** kilka sposobów zadania pytania i odpowiedź czytana na głos. Pisz pełnymi zdaniami, liczby
  słownie. Zmiana wpisu dołączonego do programu tworzy własną wersję, usunięcie jej przywraca oryginał.
- **Dokumenty:** PDF, DOCX, ODT, TXT, MD. Fragmenty z listami osób są pomijane. Skany bez tekstu program odrzuca
  z wyjaśnieniem.
- **Sprawdź pytanie:** pokazuje, czy na pytanie jest gotowa odpowiedź, czy zajmie się nim model i na podstawie czego.

Odświeżenie wiedzy ze strony szkoły dla wszystkich użytkowników robi opiekun projektu, patrz [BUDOWANIE](BUDOWANIE.md).

## Zmienne środowiskowe

`ZSE_DATA_DIR` przenosi wszystkie dane programu do jednego folderu, na przykład na pendrive.
