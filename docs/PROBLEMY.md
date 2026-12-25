# Gdy coś nie działa

Zacznij od Ustawień, strona Diagnostyka: pokazuje, który składnik ma kłopot i dlaczego. „Zapisz raport” tworzy plik tekstowy ze
sprzętem, ustawieniami i logiem, bez nazwy użytkownika. Treść pytań jest w nim tylko wtedy, gdy włączysz „Zapisuj treść
pytań”.

**„Nic nie usłyszałem”.** Przytrzymaj przycisk przez całe pytanie. Kreski w polu rozmowy powinny się ruszać. Jeśli stoją,
wybierz inny mikrofon w Ustawieniach, na stronie Głos. Częsty winowajca to wirtualny mikrofon aplikacji z telefonu. Windows: Ustawienia,
Prywatność, Mikrofon, „Zezwalaj aplikacjom klasycznym”.

**Nie słychać głosu.** Ustawienia, Głos: wybierz głośniki i kliknij „Odtwórz powitanie”. Po odłączeniu urządzenia
program sam przechodzi na domyślne.

**Awatar mówi, że nie ma informacji.** Sprawdź pytanie w Bazie wiedzy. Jeśli nie ma do niego fragmentów, dodaj dokument
albo gotową odpowiedź. Odpowiedź modelu mogła też zostać odrzucona, bo zawierała liczbę, której nie ma w źródłach.

**Odpowiedzi spoza FAQ są powolne.** Model językowy działa na procesorze. Na stronie Wydajność zobaczysz, czy wykryto kartę.
Zaktualizuj jej sterownik (potrzebny Vulkan) albo wybierz model 2B.

**Model językowy ma stan „błąd”.** Zwykle brakuje pamięci karty lub RAM. Program sam próbuje wtedy na procesorze. Zamknij
inne programy, wybierz mniejszy model albo profil Oszczędny.

**Obraz przeszedł na paczkę ruchu.** Karta nie nadążała z renderem na żywo. Po zamknięciu gier i innych programów użyj
„Sprawdź jeszcze raz” w Ustawieniach, na stronie Awatar.

**Pobieranie się nie udaje.** Sieć szkolna może blokować `huggingface.co` (modele językowe) lub `github.com`. Pobierz
modele w innej sieci i skopiuj folder, patrz [INSTALACJA](INSTALACJA.md). Program korzysta z ustawień proxy z `HTTPS_PROXY`.

**Okno się nie otwiera (Windows).** Program potrzebuje WebView2. Instalator go doinstalowuje, ale bez internetu nie może.
Zainstaluj „Evergreen Standalone Installer” ze strony Microsoftu.

**Log** jest w `%LOCALAPPDATA%\ZSE Avatar Data\logs`, w Linuksie w `~/.local/share/zse-avatar/logs`.
