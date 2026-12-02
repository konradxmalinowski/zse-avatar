Could not reach the Hub (Cannot reach https://huggingface.co/api/models/sdadas/mmlw-retrieval-roberta-base: offline mode is enabled. To disable it, please unset the `HF_HUB_OFFLINE` environment variable.). Using cached commit hash for 'sdadas/mmlw-retrieval-roberta-base'.

Sam gwar bez pytania: 40/40 nagrań dało tekst: ['Nie musiałem zostać w słuchaj, a byłeś wczoraj na meczu.', 'Musiałem zostać w słuchajach, byłeś wczoraj na meczu? Nie.', 'Nie musiałem zostać słuchaj, a później...', 'Słuchaj, a byłeś wczoraj na tym meczu. Nie musiałem zostać na meczu.', 'Byłeś wczoraj na meczu? Nie, wczoraj.', 'A byłeś wczoraj na tym meczu? Nie, wczoraj na złożonej.', 'Nie musiałem zostać słuchaj na tym meczu.', 'Musiałem słuchać, a byłeś wczoraj na tym meczu? Nie.']

## Whisper large-v3: 50 pytań x 3 głosy (308 s)
| warunki | ta sama odpowiedź co z tekstu | WER | czas ASR |
|---|---|---|---|
| czysto | 148/150 (99 %) | 2.6 % | 0.35 s |
| gwar 10 dB | 143/150 (95 %) | 5.5 % | 0.34 s |
| gwar 5 dB | 138/150 (92 %) | 9.7 % | 0.34 s |

Różnice (warunki, głos, pytanie -> rozpoznano: oczekiwane FAQ / dostane):
- [gwar 5 dB, gosia] 'Ile trwa nauka w technikum?' -> 'Ile trwa nauka w tych tych punktach?': dlugosc_nauki / None
- [gwar 5 dB, gosia] 'Dlaczego mam wybrać ZSE?' -> 'Dlaczego mam wybrać ZSF?': dlaczego_zse / None
- [gwar 5 dB, gosia] 'Czy jest internat?' -> 'Czy jest interna?': internat / None
- [czysto, gosia] 'Opowiedz dowcip.' -> 'Opowieść Dowcip': dowcip / None
- [gwar 10 dB, gosia] 'Opowiedz dowcip.' -> 'Opowiedź i dowcip.': dowcip / None
- [gwar 5 dB, gosia] 'Opowiedz dowcip.' -> 'Opowiedź domki.': dowcip / None
- [gwar 5 dB, gosia] 'Czy dziewczyny też mogą iść na robotykę?' -> 'Czy dziewczyny też mogą iść na roboty?': None / dla_kazdego
- [gwar 10 dB, darkman] 'Jak się zapisać do technikum?' -> 'Jak się zapisać do techniku? Nie.': rekrutacja / None
- [gwar 10 dB, darkman] 'Jakich języków się uczycie?' -> 'Jakich języków się uczycie? Nie.': jezyki / None
- [gwar 5 dB, darkman] 'Czy w szkole jest basen?' -> 'Czy w szkole jest wasm?': sport / None
- [gwar 10 dB, darkman] 'Czy jest internat?' -> 'Czy jest internet?': internat / None
- [gwar 5 dB, darkman] 'Opowiedz dowcip.' -> '': dowcip / <nic>
- [gwar 5 dB, darkman] 'Kto wygra mundial?' -> 'Czy to by ta mógł działać?': poza_tematem / None
- [gwar 5 dB, darkman] 'Czy trzeba umieć programować, zanim pójdę do waszej szkoły?' -> 'Czy trzeba mnie programować zanim pójdę do Waszej szkoły?': przygotowanie / None
- [gwar 10 dB, meski_wg_glos] 'Ile trwa nauka w technikum?' -> 'Ile tyfa nauka w techniku?': dlugosc_nauki / None
- [gwar 5 dB, meski_wg_glos] 'Ile trwa nauka w technikum?' -> 'Ile tych fanówka w technikum?': dlugosc_nauki / None
- [czysto, meski_wg_glos] 'Opowiedz dowcip.' -> 'Opowieść Dowcip.': dowcip / None
- [gwar 10 dB, meski_wg_glos] 'Opowiedz dowcip.' -> 'Opowieść Dowcip.': dowcip / None
Could not reach the Hub (Cannot reach https://huggingface.co/api/models/sdadas/mmlw-retrieval-roberta-base: offline mode is enabled. To disable it, please unset the `HF_HUB_OFFLINE` environment variable.). Using cached commit hash for 'sdadas/mmlw-retrieval-roberta-base'.

Sam gwar bez pytania: 37/40 nagrań dało tekst: ['Nie musiałem zostać w dom, słuchaj, a byłeś wczoraj na tym meczu. Nie musiałem zostać w dom.', 'Nie musiałem zostać słuchać.', 'Pytania o szkołę, nie musiałeś wczoraj na tym meczu.', 'Nie musiałem zostać w Zduchaj, a byłeś wczoraj na tym meczu.', 'Nie musiałem zostać w Tłuchaju, byłeś wczoraj na tłumaczu. Nie.', 'Słuchaj, a byłeś wczoraj na tym meczu? Nie.', 'Nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie', 'Nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie, nie']

## Whisper large-v3-turbo: 50 pytań x 3 głosy (230 s)
| warunki | ta sama odpowiedź co z tekstu | WER | czas ASR |
|---|---|---|---|
| czysto | 149/150 (99 %) | 3.3 % | 0.20 s |
| gwar 10 dB | 137/150 (91 %) | 11.8 % | 0.19 s |
| gwar 5 dB | 129/150 (86 %) | 22.4 % | 0.19 s |

Różnice (warunki, głos, pytanie -> rozpoznano: oczekiwane FAQ / dostane):
- [gwar 10 dB, gosia] 'Cześć! Kim jesteś?' -> 'Cześć! Imi jesteś?': kim_jestes / None
- [gwar 5 dB, gosia] 'Cześć! Kim jesteś?' -> 'Cześć! Kimi jesteś?': kim_jestes / None
- [gwar 5 dB, gosia] 'Dlaczego mam wybrać ZSE?' -> 'Dlaczego mam wybrać ZS?': dlaczego_zse / None
- [gwar 5 dB, gosia] 'Czy w szkole jest basen?' -> 'Czy w szkole jest bazę?': sport / None
- [czysto, gosia] 'Czy jest internat?' -> 'Czy jest internet?': internat / None
- [gwar 10 dB, gosia] 'Czy jest internat?' -> 'Czy jest internet?': internat / None
- [gwar 5 dB, gosia] 'Czy jest internat?' -> 'Czy jest internaf?': internat / None
- [gwar 10 dB, gosia] 'Ilu jest uczniów w szkole?' -> 'I o jest uczniów w szkole?': liczba_uczniow / None
- [gwar 10 dB, gosia] 'Opowiedz dowcip.' -> 'Opowiedź do wciku.': dowcip / None
- [gwar 5 dB, gosia] 'Opowiedz dowcip.' -> 'Opowiedź do wciku.': dowcip / None
- [gwar 5 dB, gosia] 'Ile zarabia technik programista?' -> 'Ile zarabia tych film programista?': zarobki / None
- [gwar 5 dB, gosia] 'Ile osób jest w klasie?' -> 'Ile osób jest w placie?': liczebnosc_klas / None
- [gwar 5 dB, darkman] 'Cześć! Kim jesteś?' -> '': kim_jestes / <nic>
- [gwar 10 dB, darkman] 'Jak się zapisać do technikum?' -> 'Jak się zapisać do technika?': rekrutacja / None
- [gwar 5 dB, darkman] 'Jak się zapisać do technikum?' -> 'Jak się zapisać do technika?': rekrutacja / None
- [gwar 10 dB, darkman] 'Ile trwa nauka w technikum?' -> 'Ile trwa nauka w teśniku?': dlugosc_nauki / None
- [gwar 5 dB, darkman] 'Ile trwa nauka w technikum?' -> 'Nie musiałam z tym korek, wczoraj na półmeczu.': dlugosc_nauki / None
- [gwar 5 dB, darkman] 'Ile kosztuje obiad w stołówce?' -> 'Ile kosztuje obiad w tą górę?': stolowka / None
- [gwar 10 dB, darkman] 'Czy jest internat?' -> 'Czy jest internet?': internat / None
- [gwar 5 dB, darkman] 'Czy jest internat?' -> 'Czy jest internet?': internat / None
- [gwar 10 dB, darkman] 'Ilu jest uczniów w szkole?' -> 'Pytania o szkole.': liczba_uczniow / kierunki
- [gwar 10 dB, darkman] 'Jakie są wyniki matur w zeszłym roku?' -> 'Jakie są wyniki makro w zeszłym roku?': matury_wyniki / None
- [gwar 5 dB, darkman] 'Jakie są wyniki matur w zeszłym roku?' -> 'Jakie są wyniki makro w zeszłym roku?': matury_wyniki / None
- [gwar 10 dB, darkman] 'Opowiedz dowcip.' -> 'Nie, spokojnie, nie spokojnie, nie spokojnie, nie spokojnie, nie spokojnie,': dowcip / None
- [gwar 5 dB, darkman] 'Opowiedz dowcip.' -> 'Nie, tutaj powieść do...': dowcip / None
- [gwar 10 dB, darkman] 'Kto wygra mundial?' -> 'Kto wygra mundiały?': poza_tematem / None
- [gwar 5 dB, darkman] 'Kto wygra mundial?' -> 'Kto wygra mąbioń?': poza_tematem / None
- [gwar 5 dB, darkman] 'Ile zarabia technik programista?' -> 'Nie musiałem się zbierać, nie musiałem się zbierać, nie musiałem się zbierać, nie musiałem się zbierać, nie mus': zarobki / None
- [gwar 5 dB, darkman] 'Czy szkoła ma boisko?' -> 'Udziaż koła ma boisko?': sport / None
- [gwar 10 dB, darkman] 'Czy obowiązuje mundurek?' -> 'Czy obowiązuje mu mu do hej?': mundurek / None
- [gwar 5 dB, darkman] 'Czy obowiązuje mundurek?' -> '': mundurek / <nic>
- [gwar 5 dB, meski_wg_glos] 'Czy jest internat?' -> 'Czy jest Infernat?': internat / None
- [gwar 5 dB, meski_wg_glos] 'Opowiedz dowcip.' -> 'Opowiedź dowców.': dowcip / None
