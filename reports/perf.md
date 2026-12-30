# RZip és 7-Zip a helyi Macen

Apple M3 Max, 16 processzormag, 48 GiB memória, macOS 27.3, arm64. A mérés kezdete UTC szerint 2026-12-30T21:53:08.

Az RZip optimalizált Rust-motorja és a 7-Zip (z) 26.06 (arm64) parancssori program szerepel az összevetésben. Az alapmérésben 8 feldolgozószál a beállított keret mindkét programnál. A tényleges párhuzamosság adatonként és eljárásonként változhat.

## Eredmények a 7-Ziphez viszonyítva

A negatív érték rövidebb időt vagy kisebb kimenetet jelöl. Az eltérések ezekre a mesterséges mintákra és a megadott beállításokra érvényesek.

| Formátum | Minta | Írási idő | Archívumméret | Olvasási idő |
|---|---|---:|---:|---:|
| zip | Sok kis fájl | -65.2% | +4.526% | -23.0% |
| zip | Szöveg | -87.2% | +24.602% | -66.6% |
| zip | Vegyes | -70.9% | +3.006% | -54.4% |
| zip | Véletlenszerű | -24.3% | +0.030% | -29.1% |
| 7z | Sok kis fájl | -22.9% | +7.422% | -16.8% |
| 7z | Szöveg | -85.9% | -36.890% | +35.2% |
| 7z | Vegyes | -72.0% | +0.770% | -7.4% |
| 7z | Véletlenszerű | -97.1% | -0.006% | -26.2% |

## További 7z-beállítások külön próbája

A 7-Zip korábbi összehasonlító beállításait megtartottuk. A szöveges mintákon a két kódoló eltérő keresési módot használhat. Mindkét író a véletlenszerű fájlt tömörítés nélkül tárolja. A vegyes mappára az RZip fájlonként dönt a tárolásról, ezért egységes 7-Zip-kapcsolóval ez az eset nem feleltethető meg.

| Minta | RZip (s) | 7-Zip (s) | RZip (bájt) | 7-Zip (bájt) |
|---|---:|---:|---:|---:|
| Sok kis fájl | 0.3982 | 0.2826 | 72472 | 69498 |
| Szöveg | 0.1304 | 0.1183 | 127893 | 125855 |
| Véletlenszerű | 0.0076 | 0.0093 | 8388801 | 8388782 |

- Sok kis fájl — `-t7z -mx4 -m0=LZMA2:d=4m:fb=32:mf=bt4:c=4m:a=1 -ms=256m -mf=off -mmt8`
- Szöveg — `-t7z -mx3 -m0=LZMA2:d=4m:fb=273:mf=hc4:c=16m:a=0 -ms=256m -mf=off -mmt8`
- Véletlenszerű — `-t7z -mx0 -mmt8`

## A 7z-írás hangolásának hatása

Kiindulás a `perf-before.json` mérés 5-ös LZMA2 fokozattal és 8 MiB-os szótárral. A kezdeti mérés első, apró fájlos próbái alatt egy másik ellenőrzés is futott, így az eltérés tájékoztató jellegű.

| Minta | Korábban (s) | Most (s) | Korábban (bájt) | Most (bájt) |
|---|---:|---:|---:|---:|
| Sok kis fájl | 0.8349 | 0.3982 | 70969 | 72472 |
| Szöveg | 1.4485 | 0.1304 | 203190 | 127893 |
| Vegyes | 1.0129 | 0.1506 | 6496371 | 6545824 |
| Véletlenszerű | 1.0726 | 0.0076 | 8389206 | 8388801 |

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

Az RZip Kiegyensúlyozott profilját a következő 7-Zip-beállításokkal vetettük össze. Az RZip 7z-írója a bemenethez igazítja a kódolást. Ha a fájl három vizsgált részlete sem tömöríthető, az RZip tömörítés nélkül tárolhatja a fájlt. A véletlenszerű minta eredményében ez az eljárás is szerepet játszik. A kontroll fix LZMA2-beállítást kapott. Az idő és a kimeneti méret így együtt értékelhető.

- `-tzip -mm=Deflate -mx=6 -mmt8`
- `-t7z -mx5 -m0=LZMA2:d=8m:fb=32:mf=bt4:c=8m -ms=256m -mf=off -mmt8`

## Tömörítés

| Formátum | Minta | Író | Idő (s) | CPU (s) | MiB/s | RSS (MiB) | Kimenet (bájt) |
|---|---|---|---:|---:|---:|---:|---:|
| zip | Sok kis fájl | RZip | 0.0252 | 0.10 | 317.8 | 11.8 | 1945157 |
| zip | Sok kis fájl | 7-Zip | 0.0724 | 0.43 | 110.5 | 138.3 | 1860928 |
| zip | Szöveg | RZip | 0.1398 | 0.13 | 114.5 | 3.6 | 3547801 |
| zip | Szöveg | 7-Zip | 1.0889 | 1.07 | 14.7 | 40.0 | 2847315 |
| zip | Vegyes | RZip | 0.0299 | 0.13 | 401.9 | 20.9 | 7634776 |
| zip | Vegyes | 7-Zip | 0.1028 | 0.53 | 116.7 | 151.9 | 7411954 |
| zip | Véletlenszerű | RZip | 0.1110 | 0.10 | 72.1 | 3.6 | 8391391 |
| zip | Véletlenszerű | 7-Zip | 0.1467 | 0.13 | 54.5 | 41.3 | 8388898 |
| 7z | Sok kis fájl | RZip | 0.3982 | 0.75 | 20.1 | 114.6 | 72472 |
| 7z | Sok kis fájl | 7-Zip | 0.5166 | 0.58 | 15.5 | 98.5 | 67465 |
| 7z | Szöveg | RZip | 0.1304 | 0.12 | 122.7 | 30.5 | 127893 |
| 7z | Szöveg | 7-Zip | 0.9248 | 2.02 | 17.3 | 190.8 | 202652 |
| 7z | Vegyes | RZip | 0.1506 | 0.28 | 79.7 | 73.6 | 6545824 |
| 7z | Vegyes | 7-Zip | 0.5376 | 1.01 | 22.3 | 152.8 | 6495837 |
| 7z | Véletlenszerű | RZip | 0.0076 | 0.00 | 1052.7 | 5.6 | 8388801 |
| 7z | Véletlenszerű | 7-Zip | 0.2623 | 0.42 | 30.5 | 97.2 | 8389311 |

## Kibontás

A táblázatban mindkét program ugyanazt a 7-Zippel készített archívumot olvasta. Az RZippel készült archívumok mindkét olvasóval ellenőrzött eredményei is szerepelnek a nyers adatokban.

| Formátum | Minta | Olvasó | Idő (s) | CPU (s) | MiB/s | RSS (MiB) |
|---|---|---|---:|---:|---:|---:|
| zip | Sok kis fájl | RZip | 0.0733 | 0.06 | 109.2 | 3.5 |
| zip | Sok kis fájl | 7-Zip | 0.0951 | 0.08 | 84.1 | 3.7 |
| zip | Szöveg | RZip | 0.0126 | 0.00 | 1266.3 | 4.3 |
| zip | Szöveg | 7-Zip | 0.0378 | 0.02 | 423.0 | 4.4 |
| zip | Vegyes | RZip | 0.0102 | 0.00 | 1173.4 | 3.8 |
| zip | Vegyes | 7-Zip | 0.0224 | 0.01 | 535.6 | 4.2 |
| zip | Véletlenszerű | RZip | 0.0064 | 0.00 | 1252.7 | 2.8 |
| zip | Véletlenszerű | 7-Zip | 0.0090 | 0.00 | 888.6 | 3.5 |
| 7z | Sok kis fájl | RZip | 0.0600 | 0.04 | 133.3 | 13.8 |
| 7z | Sok kis fájl | 7-Zip | 0.0722 | 0.05 | 110.8 | 11.7 |
| 7z | Szöveg | RZip | 0.0249 | 0.01 | 642.5 | 13.4 |
| 7z | Szöveg | 7-Zip | 0.0184 | 0.01 | 868.8 | 19.9 |
| 7z | Vegyes | RZip | 0.0188 | 0.01 | 638.2 | 22.9 |
| 7z | Vegyes | 7-Zip | 0.0203 | 0.01 | 591.0 | 22.4 |
| 7z | Véletlenszerű | RZip | 0.0078 | 0.00 | 1026.7 | 13.3 |
| 7z | Véletlenszerű | 7-Zip | 0.0106 | 0.00 | 757.4 | 19.9 |

Mind a 96 alapmérési kibontásnál megegyezett az eredeti és a kibontott fájljegyzék, fájlméret és SHA-256 lenyomat.

## Kiegészítő RZip-próbák

A szálvizsgálat a sok kis fájlt ZIP, a vegyes mintát 7z formátumba tömöríti. A jelszó és az 1 MiB-os kötetek hatását a vegyes mintán vizsgáljuk. Ahol kevesebb a feldolgozható blokk, a magasabb szálkorlát hatása kisebb lehet.

| Mód | Formátum | Szálkorlát | Írás (s) | Írás RSS (MiB) | Olvasás (s) | Kimenet (bájt) |
|---|---|---:|---:|---:|---:|---:|
| Sok kis fájl | zip | 1 | 0.0725 | 4.5 | 0.0687 | 1945157 |
| Sok kis fájl | zip | 4 | 0.0296 | 7.2 | 0.0669 | 1945157 |
| Sok kis fájl | zip | 8 | 0.0252 | 11.8 | 0.0694 | 1945157 |
| Sok kis fájl | zip | 12 | 0.0257 | 14.0 | 0.0686 | 1945157 |
| Sok kis fájl | zip | 16 | 0.0254 | 15.2 | 0.0646 | 1945157 |
| Vegyes | zip | 8 | 0.0299 | 20.9 | 0.0101 | 7634776 |
| Jelszó | zip | 8 | 0.1461 | 3.9 | 0.0246 | 7635376 |
| Darabolás | zip | 8 | 0.0334 | 21.1 | 0.0099 | 7634780 |
| Jelszó és darabolás | zip | 8 | 0.1495 | 4.0 | 0.0249 | 7635380 |
| Vegyes | 7z | 1 | 0.2390 | 34.4 | 0.0203 | 6421571 |
| Vegyes | 7z | 4 | 0.1525 | 73.6 | 0.0232 | 6545824 |
| Vegyes | 7z | 8 | 0.1506 | 73.6 | 0.0231 | 6545824 |
| Vegyes | 7z | 12 | 0.1800 | 72.8 | 0.0258 | 6545824 |
| Vegyes | 7z | 16 | 0.1499 | 73.3 | 0.0233 | 6545824 |
| Jelszó | 7z | 8 | 0.1731 | 72.2 | 0.0429 | 6545943 |
| Darabolás | 7z | 8 | 0.1516 | 73.4 | 0.0234 | 6545824 |
| Jelszó és darabolás | 7z | 8 | 0.1739 | 72.3 | 0.0424 | 6545943 |

A megszakítási kérés és a 7z-művelet visszatérése között a vegyes mintán a medián 88.8 ms volt. A kérés a bemenet felmérése után 15 ms-mal érkezett. A kimeneti könyvtár mindegyik próbánál üres maradt.

## Megismétlés

A projekt gyökeréből, a Rust-környezet betöltése után futtatható.

```sh
source scripts/env.sh
source scripts/release-env.sh
python3 scripts/benchmark.py --threads 8 --repeats 3 --extended --baseline
```

A mérőprogram SHA-256 lenyomata `40ce17633ea79b38bdd085142e456a21c910e46294a9738e5d476f5a1a3bf7d4`. A JSON-jelentés az egyedi futásokat és a forrásállapot azonosítóit is tartalmazza.
