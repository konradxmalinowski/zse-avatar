# Instalacja

## Windows 10 i 11 (64-bit)

1. Pobierz `ZSE-Avatar_…_x64-setup.exe` z [wydań](https://github.com/konradxmalinowski/zse-avatar/releases) i uruchom.
   Instalator nie ma płatnego podpisu cyfrowego, dlatego Windows może pokazać „System Windows ochronił ten komputer”.
   Wybierz „Więcej informacji”, potem „Uruchom mimo to”. Czy plik jest oryginalny, sprawdzisz sumą z pliku `SHA256SUMS`:
   `Get-FileHash ZSE-Avatar_…-setup.exe`.
2. Program instaluje się dla bieżącego użytkownika, bez uprawnień administratora, i tworzy skrót na pulpicie.
3. Pierwsze uruchomienie prowadzi przez konfigurację: co wykryto w komputerze, który model językowy wybrać, pobieranie
   i próba wszystkich składników. Pobieranie można wstrzymać i wznowić.

To samo jednym poleceniem w PowerShellu:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/konradxmalinowski/zse-avatar/main/windows/zainstaluj.ps1 | iex"
```

## Ubuntu 22.04+, Debian 12

```bash
sudo apt install ./ZSE-Avatar_…_amd64.deb
```

albo bez instalacji: `chmod +x ZSE-Avatar_…_amd64.AppImage && ./ZSE-Avatar_…_amd64.AppImage`.

## Pobieranie modeli

- Przerwane pobieranie wznawia się od miejsca, w którym stanęło, także po zamknięciu programu.
- Każdy plik jest sprawdzany sumą SHA-256. Uszkodzony jest usuwany i pobierany od nowa.
- Program sprawdza wolne miejsce przed pobraniem, nie w połowie.
- Gdy nie uda się pobrać samego modelu językowego, można zacząć bez niego. Awatar odpowiada wtedy sprawdzonymi
  odpowiedziami, a model dociągniesz później w Ustawieniach, na stronie Modele AI.

## Komputer bez internetu

Zainstaluj program i skopiuj folder `models` z komputera, na którym awatar już działa (adres folderu jest w Ustawieniach,
na dole strony Modele AI). W Windows to `%LOCALAPPDATA%\ZSE Avatar Data\models`, w Linuksie `~/.local/share/zse-avatar/models`.

## Usuwanie

Windows: Ustawienia, Aplikacje, ZSE Avatar, Odinstaluj. Program zapyta, czy usunąć też modele, ustawienia i własne
dokumenty. Linux: `sudo apt remove zse-avatar`; dane zostają w `~/.config/zse-avatar` i `~/.local/share/zse-avatar`.
