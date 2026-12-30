# 3Zip és 7-Zip a helyi Macen

Apple M3 Max, 16 processzormag, 48 GiB memória, macOS 27.3, arm64. A mérés kezdete UTC szerint 2026-12-30T19:55:30.

A 3Zip optimalizált Rust-motorja és a 7-Zip (z) 26.06 (arm64) parancssori program szerepel az összevetésben. Az alapmérésben 8 feldolgozószál a beállított keret mindkét programnál. A tényleges párhuzamosság adatonként és eljárásonként változhat.

## Eredmények a 7-Ziphez viszonyítva

A negatív érték rövidebb időt vagy kisebb kimenetet jelöl. Az eltérések ezekre a mesterséges mintákra és a megadott beállításokra érvényesek.

| Formátum | Minta | Írási idő | Archívumméret | Olvasási idő |
|---|---|---:|---:|---:|
| zip | Sok kis fájl | -59.5% | +4.526% | -24.0% |
| zip | Szöveg | -86.3% | +24.602% | -41.3% |
| zip | Vegyes | -69.3% | +3.006% | -30.4% |
| zip | Véletlenszerű | -25.1% | +0.030% | -27.5% |
| 7z | Sok kis fájl | -24.5% | +7.480% | -16.7% |
| 7z | Szöveg | -86.7% | -36.889% | +24.5% |
| 7z | Vegyes | -69.2% | +0.769% | +44.4% |
| 7z | Véletlenszerű | -96.8% | -0.006% | -19.9% |

## Hasonló 7z-beállítások külön próbája

A 7-Zipnél is a 3Zip által kiválasztott szótármérethez, keresési módhoz és blokkmérethez közelítő beállításokat használtunk. Mindkét író a véletlenszerű fájlt tömörítés nélkül tárolja. A vegyes mappára a 3Zip fájlonként dönt a tárolásról, ezért egységes 7-Zip-kapcsolóval ez az eset nem feleltethető meg.

| Minta | 3Zip (s) | 7-Zip (s) | 3Zip (bájt) | 7-Zip (bájt) |
|---|---:|---:|---:|---:|
| Sok kis fájl | 0.4217 | 0.3038 | 72523 | 69509 |
| Szöveg | 0.1508 | 0.1606 | 127896 | 125856 |
| Véletlenszerű | 0.0091 | 0.0125 | 8388802 | 8388782 |

- Sok kis fájl — `-t7z -mx4 -m0=LZMA2:d=4m:fb=32:mf=bt4:c=4m:a=1 -ms=256m -mf=off -mmt8`
- Szöveg — `-t7z -mx3 -m0=LZMA2:d=4m:fb=273:mf=hc4:c=16m:a=0 -ms=256m -mf=off -mmt8`
- Véletlenszerű — `-t7z -mx0 -mmt8`

## A 7z-írás hangolásának hatása

Kiindulás a `perf-before.json` mérés 5-ös LZMA2 fokozattal és 8 MiB-os szótárral. A kezdeti mérés első, apró fájlos próbái alatt egy másik ellenőrzés is futott, így az eltérés tájékoztató jellegű.

| Minta | Korábban (s) | Most (s) | Korábban (bájt) | Most (bájt) |
|---|---:|---:|---:|---:|
| Sok kis fájl | 0.8349 | 0.4217 | 70969 | 72523 |
| Szöveg | 1.4485 | 0.1508 | 203190 | 127896 |
| Vegyes | 1.0129 | 0.1953 | 6496371 | 6545821 |
| Véletlenszerű | 1.0726 | 0.0091 | 8389206 | 8388802 |

## Minták

| Tartalom | Fájlok | Bemenet (MiB) |
|---|---:|---:|
| Sok kis fájl | 512 | 8.00 |
| Szöveg | 1 | 16.00 |
| Vegyes | 12 | 12.00 |
| Véletlenszerű | 1 | 8.00 |

A véletlenszerű állomány nehezen tömöríthető bemenetet modellez. A mérés azonos meghajtón, generált mintákkal, a rendszer gyorsítótárának ürítése nélkül futott. A lemezes gyorsítótár, a rendszerterhelés és az indulási idő különösen a rövid próbák eredményét befolyásolja.

## Mérési mód

Az értékek 3 ismétlés mediánjai. Az eltelt idő a folyamatindítást és a lemezműveleteket is tartalmazza. A SHA-256, méret és relatív útvonal ellenőrzése külön, a mérési időn kívül történik. A CPU-idő a felhasználói és a rendszeridő összege, századmásodperces felbontással. Az RSS a folyamat csúcsmemóriája a macOS `/usr/bin/time -lp` mérése szerint. Az átvitel a kitömörített bájtok számából adódik. A grafikus ablak és a fizikai adathordozó tartós írási ideje külön nem szerepel.

A 3Zip Kiegyensúlyozott profilját a következő 7-Zip-beállításokkal vetettük össze. A 3Zip 7z-írója a bemenethez igazítja a kódolást. Ha a fájl három vizsgált részlete sem tömöríthető, a 3Zip tömörítés nélkül tárolja a fájlt. A véletlenszerű minta eredményében ez az eljárás is szerepet játszik. A kontroll fix LZMA2-beállítást kapott. Az idő és a kimeneti méret így együtt értékelhető.

- `-tzip -mm=Deflate -mx=6 -mmt8`
- `-t7z -mx5 -m0=LZMA2:d=8m:fb=32:mf=bt4:c=8m -ms=256m -mf=off -mmt8`

## Tömörítés

| Formátum | Minta | Író | Idő (s) | CPU (s) | MiB/s | RSS (MiB) | Kimenet (bájt) |
|---|---|---|---:|---:|---:|---:|---:|
| zip | Sok kis fájl | 3Zip | 0.0313 | 0.10 | 256.0 | 13.0 | 1945157 |
| zip | Sok kis fájl | 7-Zip | 0.0772 | 0.44 | 103.6 | 138.3 | 1860928 |
| zip | Szöveg | 3Zip | 0.1570 | 0.14 | 101.9 | 3.6 | 3547801 |
| zip | Szöveg | 7-Zip | 1.1493 | 1.13 | 13.9 | 40.0 | 2847315 |
| zip | Vegyes | 3Zip | 0.0342 | 0.13 | 350.9 | 21.6 | 7634776 |
| zip | Vegyes | 7-Zip | 0.1115 | 0.54 | 107.6 | 151.8 | 7411954 |
| zip | Véletlenszerű | 3Zip | 0.1145 | 0.10 | 69.9 | 3.6 | 8391391 |
| zip | Véletlenszerű | 7-Zip | 0.1529 | 0.14 | 52.3 | 41.3 | 8388898 |
| 7z | Sok kis fájl | 3Zip | 0.4217 | 0.79 | 19.0 | 114.5 | 72523 |
| 7z | Sok kis fájl | 7-Zip | 0.5583 | 0.64 | 14.3 | 98.5 | 67476 |
| 7z | Szöveg | 3Zip | 0.1508 | 0.13 | 106.1 | 30.3 | 127896 |
| 7z | Szöveg | 7-Zip | 1.1371 | 2.45 | 14.1 | 191.1 | 202652 |
| 7z | Vegyes | 3Zip | 0.1953 | 0.36 | 61.5 | 73.2 | 6545821 |
| 7z | Vegyes | 7-Zip | 0.6331 | 1.15 | 19.0 | 153.1 | 6495836 |
| 7z | Véletlenszerű | 3Zip | 0.0091 | 0.00 | 877.4 | 5.5 | 8388802 |
| 7z | Véletlenszerű | 7-Zip | 0.2891 | 0.51 | 27.7 | 97.1 | 8389311 |

## Kibontás

A táblázatban mindkét program ugyanazt a 7-Zippel készített archívumot olvasta. A 3Zippel készült archívumok mindkét olvasóval ellenőrzött eredményei is szerepelnek a nyers adatokban.

| Formátum | Minta | Olvasó | Idő (s) | CPU (s) | MiB/s | RSS (MiB) |
|---|---|---|---:|---:|---:|---:|
| zip | Sok kis fájl | 3Zip | 0.0750 | 0.06 | 106.7 | 3.3 |
| zip | Sok kis fájl | 7-Zip | 0.0987 | 0.08 | 81.0 | 3.8 |
| zip | Szöveg | 3Zip | 0.0230 | 0.01 | 695.9 | 2.8 |
| zip | Szöveg | 7-Zip | 0.0391 | 0.02 | 408.7 | 4.4 |
| zip | Vegyes | 3Zip | 0.0189 | 0.00 | 636.4 | 3.1 |
| zip | Vegyes | 7-Zip | 0.0271 | 0.01 | 442.7 | 4.2 |
| zip | Véletlenszerű | 3Zip | 0.0077 | 0.00 | 1040.5 | 2.9 |
| zip | Véletlenszerű | 7-Zip | 0.0106 | 0.00 | 754.3 | 3.4 |
| 7z | Sok kis fájl | 3Zip | 0.0745 | 0.06 | 107.4 | 13.5 |
| 7z | Sok kis fájl | 7-Zip | 0.0894 | 0.07 | 89.5 | 11.7 |
| 7z | Szöveg | 3Zip | 0.0289 | 0.01 | 553.6 | 13.4 |
| 7z | Szöveg | 7-Zip | 0.0232 | 0.01 | 689.2 | 19.9 |
| 7z | Vegyes | 3Zip | 0.0342 | 0.02 | 351.0 | 13.4 |
| 7z | Vegyes | 7-Zip | 0.0237 | 0.01 | 506.8 | 22.4 |
| 7z | Véletlenszerű | 3Zip | 0.0112 | 0.00 | 715.1 | 13.3 |
| 7z | Véletlenszerű | 7-Zip | 0.0140 | 0.00 | 572.5 | 19.9 |

Mind a 96 alapmérési kibontásnál megegyezett az eredeti és a kibontott fájljegyzék, fájlméret és SHA-256 lenyomat.

## Kiegészítő 3Zip-próbák

A szálvizsgálat a sok kis fájlt ZIP, a vegyes mintát 7z formátumba tömöríti. A jelszó és az 1 MiB-os kötetek hatását a vegyes mintán vizsgáljuk. Ahol kevesebb a feldolgozható blokk, a magasabb szálkorlát hatása kisebb lehet.

| Mód | Formátum | Szálkorlát | Írás (s) | Írás RSS (MiB) | Olvasás (s) | Kimenet (bájt) |
|---|---|---:|---:|---:|---:|---:|
| Sok kis fájl | zip | 1 | 0.0806 | 4.9 | 0.0790 | 1945157 |
| Sok kis fájl | zip | 4 | 0.0322 | 8.0 | 0.0854 | 1945157 |
| Sok kis fájl | zip | 8 | 0.0313 | 13.0 | 0.0726 | 1945157 |
| Sok kis fájl | zip | 12 | 0.0272 | 14.8 | 0.0839 | 1945157 |
| Sok kis fájl | zip | 16 | 0.0272 | 16.7 | 0.0670 | 1945157 |
| Vegyes | zip | 8 | 0.0342 | 21.6 | 0.0220 | 7634776 |
| Jelszó | zip | 8 | 0.1552 | 4.1 | 0.0273 | 7635376 |
| Darabolás | zip | 8 | 0.0350 | 20.4 | 0.0185 | 7634780 |
| Jelszó és darabolás | zip | 8 | 0.1543 | 4.0 | 0.0263 | 7635380 |
| Vegyes | 7z | 1 | 0.3414 | 34.9 | 0.0231 | 6421568 |
| Vegyes | 7z | 4 | 0.1950 | 72.2 | 0.0268 | 6545821 |
| Vegyes | 7z | 8 | 0.1953 | 73.2 | 0.0262 | 6545821 |
| Vegyes | 7z | 12 | 0.1962 | 71.9 | 0.0272 | 6545821 |
| Vegyes | 7z | 16 | 0.1945 | 72.2 | 0.0284 | 6545821 |
| Jelszó | 7z | 8 | 0.2244 | 70.5 | 0.0475 | 6545943 |
| Darabolás | 7z | 8 | 0.1974 | 71.9 | 0.0285 | 6545821 |
| Jelszó és darabolás | 7z | 8 | 0.2189 | 70.8 | 0.0491 | 6545943 |

A megszakítási kérés és a 7z-művelet visszatérése között a vegyes mintán a medián 90.2 ms volt. A kérés a bemenet felmérése után 15 ms-mal érkezett. A kimeneti könyvtár mindegyik próbánál üres maradt.

## Megismétlés

A projekt gyökeréből, a Rust-környezet betöltése után futtatható.

```sh
source scripts/env.sh
python3 scripts/benchmark.py --threads 8 --repeats 3 --extended --baseline
```

A mérőprogram SHA-256 lenyomata `afcad9b2389dceacc5c2a4fa54b763e37e51d55234cc418d43f9181424c26259`. A JSON-jelentés az egyedi futásokat és a forrásállapot azonosítóit is tartalmazza.
