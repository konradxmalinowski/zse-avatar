# Aktualizacje

Przy starcie program pyta GitHuba o nowe wydania (można to wyłączyć) i pokazuje numer w Ustawieniach przy pozycji O programie. Niczego
nie instaluje bez zgody.

1. **Pobierz.** Instalator nowej wersji jest sprawdzany z sumą w `SHA256SUMS` wydania. Program zachowuje też instalator
   obecnej wersji, żeby było do czego wrócić.
2. **Zainstaluj i uruchom ponownie.** Ustawienia, baza wiedzy, statystyki i modele leżą poza folderem programu i zostają.
3. Po restarcie program sprawdza, czy rzeczywiście działa nowa wersja. Jeśli nie, mówi o tym, a stara działa dalej.

**Powrót:** Ustawienia, O programie, „Przywróć wersję …”. Nie wymaga internetu. Ustawienia zapisane przez nowszą wersję stara
odczyta w takim zakresie, w jakim je rozumie.

W Linuksie paczka `.deb` pyta o hasło administratora (`pkexec`), AppImage podmienia swój plik i zostawia poprzedni obok
z końcówką `.previous`.

## Przejście ze starej wersji (WSL, przeglądarka)

Pierwsza wersja awatara działała w Ubuntu pod Windowsem. Nowy program jest od niej niezależny, można mieć obie.

- Stary komputer po aktualizacji z gałęzi `main` **nie przestaje działać**: skrypt cofa go na ostatnią starą wersję
  i podaje adres nowej.
- Zainstaluj nowy program jak na nowym komputerze. Własne wpisy z `knowledge/faq.md` przenieś w Ustawieniach, na stronie Baza wiedzy.
- Gdy wszystko działa, stare pliki usuniesz poleceniem `wsl --unregister Ubuntu`. **Kasuje ono całe Ubuntu**, więc
  tylko wtedy, gdy nie używasz go do niczego innego. Zostaną skróty `Uruchom-awatara.cmd` i `Uruchom-pokaz.cmd` na
  pulpicie i folder `%LOCALAPPDATA%\ZSE`.
