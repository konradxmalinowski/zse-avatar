# Wymagania

| Komputer | Co dostajesz w profilu automatycznym |
|---|---|
| 4 GB RAM, dowolny procesor 64-bit z AVX2 | Rozmowa głosowa, pełna mimika z paczki ruchu, tylko sprawdzone odpowiedzi szkoły |
| 8 GB RAM, 4 rdzenie | To samo i model Qwen3.5 2B na procesorze (odpowiedzi spoza FAQ po kilku sekundach) |
| 12-16 GB RAM, 6 rdzeni | Model Qwen3.5 4B na procesorze |
| Karta od 6 GB (NVIDIA, AMD, Intel Arc) | Model 4B na karcie |
| Karta od 8 GB, Windows | Model 4B i render twarzy na żywo jednocześnie |
| Karta od 12 GB, profil Wysoki | Model 9B |

Miejsce na dysku: 0,3 GB na program i od 0,8 GB (bez modelu językowego) do 7 GB na modele.

**System:** Windows 10 lub 11 x64, Ubuntu 22.04 lub nowszy, Debian 12.

**Karty graficzne.** Model językowy używa Vulkana, render twarzy DirectX 12 (DirectML). Oba działają niezależnie od
producenta karty i nie potrzebują CUDA, wystarczy zwykły sterownik. Zintegrowana grafika nie ma własnej pamięci, więc
program traktuje taki komputer jak bez karty.

**Render twarzy na żywo jest dostępny tylko w Windows.** W Linuksie twarz pochodzi z paczki ruchu. Gdy karta w Windows
nie nadąża (poniżej 20 klatek na sekundę przez cztery sekundy), program sam przechodzi na paczkę i to zapamiętuje.

**Mikrofon.** W hałaśliwej sali najwięcej daje mikrofon blisko ust: zestaw nagłowny albo kierunkowy.
