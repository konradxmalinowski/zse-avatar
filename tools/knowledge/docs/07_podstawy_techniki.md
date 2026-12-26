# Podstawy elektroniki, elektryki i informatyki

Opracowanie własne: wiedza podręcznikowa, z której awatar korzysta, gdy pytanie nie ma gotowej odpowiedzi.

## Wielkości elektryczne, jednostki i wzory
Napięcie U w woltach (V), natężenie I w amperach (A), opór R w omach, moc P w watach (W), pojemność C w faradach (F), indukcyjność L w henrach (H), częstotliwość f w hercach (Hz), ładunek w kulombach.
Prawo Ohma: I = U / R. Moc: P = U razy I. Energia: moc razy czas, 1 kilowatogodzina to 1000 watów przez godzinę.
Przykład: czajnik o mocy 2300 W przy 230 V pobiera 10 A.
Połączenie szeregowe: opory się dodają, prąd jest wszędzie ten sam. Połączenie równoległe: napięcie jest to samo, prądy się dodają, a opór całkowity jest mniejszy od najmniejszego.

## Dobór rezystora do diody LED
Od napięcia zasilania odejmuje się napięcie diody i dzieli przez prąd. Dla zasilania 5 V, czerwonej diody o napięciu 2 V i prądu 0,01 A wychodzi 300 omów, więc bierze się rezystor 330 omów.
Dłuższa nóżka diody LED to anoda, czyli plus.

## Instalacja elektryczna w domu
W Polsce sieć ma 230 V między fazą a przewodem neutralnym, 400 V między fazami i częstotliwość 50 Hz.
Przewód ochronny jest żółto-zielony, neutralny niebieski, fazowy najczęściej brązowy, czarny lub szary.
Wyłącznik nadprądowy chroni przewody przed przeciążeniem i zwarciem. Wyłącznik różnicowoprądowy o prądzie 30 mA chroni ludzi przed porażeniem. Prace przy instalacji wykonuje osoba z uprawnieniami, po wyłączeniu napięcia.

## Półprzewodniki i układy cyfrowe
Najważniejszy półprzewodnik to krzem. Złącze półprzewodników typu p i n tworzy diodę. Tranzystor bipolarny jest sterowany prądem bazy, a polowy (MOSFET) napięciem bramki.
Bramki logiczne: AND, OR, NOT, NAND, NOR, XOR. XOR daje jedynkę, gdy wejścia są różne. Przerzutnik zapamiętuje jeden bit.
Przetwornik analogowo-cyfrowy zamienia napięcie na liczbę, a cyfrowo-analogowy odwrotnie.

## Sieci komputerowe
Model OSI ma 7 warstw: fizyczną, łącza danych, sieciową, transportową, sesji, prezentacji i aplikacji.
Adres IPv4 ma 32 bity, a IPv6 128 bitów. Adresy prywatne zaczynają się na przykład od 192.168 albo 10.
TCP sprawdza, czy dane dotarły, a UDP wysyła je szybciej, ale bez potwierdzania. DHCP nadaje adresy automatycznie, DNS zamienia nazwy na adresy. Strony działają przez HTTP, a szyfrowane przez HTTPS.

## Programowanie: podstawowe pojęcia
Zmienna przechowuje wartość. Warunek (if) wybiera drogę programu, pętla (for, while) powtarza polecenia, funkcja to nazwany kawałek kodu do wielokrotnego użycia, a tablica lub lista trzyma wiele wartości.
W programowaniu obiektowym klasa jest wzorem, a obiekt konkretnym egzemplarzem.
Kompilator tłumaczy cały program przed uruchomieniem (C++), a interpreter wykonuje go na bieżąco (Python). Złożoność algorytmu mówi, jak rośnie czas działania przy większej ilości danych.
Frontend to część aplikacji widoczna dla użytkownika, a backend działa na serwerze.

## Automatyka i robotyka: podstawowe pojęcia
Sterownik PLC pracuje cyklicznie: odczytuje wejścia, wykonuje program, ustawia wyjścia. Popularny język programowania sterowników to schemat drabinkowy.
Regulator PID składa się z części proporcjonalnej, całkującej i różniczkującej.
Typowy robot przemysłowy ma 6 osi. Falownik zmienia częstotliwość prądu i w ten sposób reguluje prędkość silnika. Siłowniki pneumatyczne działają na sprężone powietrze.
System SCADA pokazuje operatorowi stan całej instalacji i zbiera dane.
