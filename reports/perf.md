# RZip és 7-Zip a helyi Macen

Apple M3 Max, 16 processzormag, 48 GiB memória, macOS 27.3, arm64. A mérés kezdete UTC szerint 2026-12-31T13:21:26.

Az RZip optimalizált Rust-motorja és a 7-Zip (z) 26.06 (arm64) parancssori program szerepel az összevetésben. Az alapmérésben 8 feldolgozószál a beállított keret mindkét programnál. A tényleges párhuzamosság adatonként és eljárásonként változhat.

## Eredmények a 7-Ziphez viszonyítva

A negatív érték rövidebb időt vagy kisebb kimenetet jelöl. Az eltérések ezekre a mesterséges mintákra és a megadott beállításokra érvényesek.

| Formátum | Minta | Írási idő | Archívumméret | Olvasási idő |
|---|---|---:|---:|---:|
| zip | Sok kis fájl | -62.3% | -5.710% | -26.3% |
| zip | Szöveg | -87.1% | +24.602% | -64.9% |
| zip | Vegyes | -77.4% | +0.894% | -44.5% |
| zip | Véletlenszerű | -24.8% | +0.030% | -27.1% |
| 7z | Sok kis fájl | -22.7% | +7.958% | -9.1% |
| 7z | Szöveg | -89.3% | -36.890% | +31.3% |
| 7z | Vegyes | -71.4% | +0.770% | -7.2% |
| 7z | Véletlenszerű | -96.9% | -0.006% | -20.8% |

## További 7z-beállítások külön próbája

A 7-Zip korábbi összehasonlító beállításait megtartottuk. A szöveges mintákon a két kódoló eltérő keresési módot használhat. Mindkét író a véletlenszerű fájlt tömörítés nélkül tárolja. A vegyes mappára az RZip fájlonként dönt a tárolásról, ezért egységes 7-Zip-kapcsolóval ez az eset nem feleltethető meg.

| Minta | RZip (s) | 7-Zip (s) | RZip (bájt) | 7-Zip (bájt) |
|---|---:|---:|---:|---:|
| Sok kis fájl | 0.4144 | 0.2935 | 72849 | 69512 |
| Szöveg | 0.1086 | 0.1286 | 127894 | 125856 |
| Véletlenszerű | 0.0085 | 0.0105 | 8388802 | 8388782 |

- Sok kis fájl — `-t7z -mx4 -m0=LZMA2:d=4m:fb=32:mf=bt4:c=4m:a=1 -ms=256m -mf=off -mmt8`
- Szöveg — `-t7z -mx3 -m0=LZMA2:d=4m:fb=273:mf=hc4:c=16m:a=0 -ms=256m -mf=off -mmt8`
- Véletlenszerű — `-t7z -mx0 -mmt8`

## A 7z-írás hangolásának hatása

Kiindulás a `perf-before.json` mérés 5-ös LZMA2 fokozattal és 8 MiB-os szótárral. A kezdeti mérés első, apró fájlos próbái alatt egy másik ellenőrzés is futott, így az eltérés tájékoztató jellegű.

| Minta | Korábban (s) | Most (s) | Korábban (bájt) | Most (bájt) |
|---|---:|---:|---:|---:|
| Sok kis fájl | 0.8349 | 0.4144 | 70969 | 72849 |
| Szöveg | 1.4485 | 0.1086 | 203190 | 127894 |
| Vegyes | 1.0129 | 0.1621 | 6496371 | 6545827 |
| Véletlenszerű | 1.0726 | 0.0085 | 8389206 | 8388802 |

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
| zip | Sok kis fájl | RZip | 0.0285 | 0.09 | 280.3 | 16.6 | 1754670 |
| zip | Sok kis fájl | 7-Zip | 0.0757 | 0.43 | 105.7 | 138.3 | 1860928 |
| zip | Szöveg | RZip | 0.1439 | 0.13 | 111.2 | 3.6 | 3547801 |
| zip | Szöveg | 7-Zip | 1.1172 | 1.10 | 14.3 | 40.0 | 2847315 |
| zip | Vegyes | RZip | 0.0241 | 0.09 | 498.3 | 25.6 | 7478227 |
| zip | Vegyes | 7-Zip | 0.1065 | 0.53 | 112.7 | 152.0 | 7411954 |
| zip | Véletlenszerű | RZip | 0.1157 | 0.10 | 69.1 | 3.6 | 8391391 |
| zip | Véletlenszerű | 7-Zip | 0.1540 | 0.14 | 52.0 | 41.4 | 8388898 |
| 7z | Sok kis fájl | RZip | 0.4144 | 0.77 | 19.3 | 114.6 | 72849 |
| 7z | Sok kis fájl | 7-Zip | 0.5359 | 0.61 | 14.9 | 98.5 | 67479 |
| 7z | Szöveg | RZip | 0.1086 | 0.10 | 147.4 | 30.5 | 127894 |
| 7z | Szöveg | 7-Zip | 1.0162 | 2.21 | 15.7 | 190.8 | 202652 |
| 7z | Vegyes | RZip | 0.1621 | 0.30 | 74.0 | 73.4 | 6545827 |
| 7z | Vegyes | 7-Zip | 0.5678 | 1.07 | 21.1 | 152.8 | 6495837 |
| 7z | Véletlenszerű | RZip | 0.0085 | 0.00 | 938.1 | 5.6 | 8388802 |
| 7z | Véletlenszerű | 7-Zip | 0.2728 | 0.46 | 29.3 | 97.1 | 8389311 |

## Kibontás

A táblázatban mindkét program ugyanazt a 7-Zippel készített archívumot olvasta. Az RZippel készült archívumok mindkét olvasóval ellenőrzött eredményei is szerepelnek a nyers adatokban.

| Formátum | Minta | Olvasó | Idő (s) | CPU (s) | MiB/s | RSS (MiB) |
|---|---|---|---:|---:|---:|---:|
| zip | Sok kis fájl | RZip | 0.0671 | 0.05 | 119.2 | 3.6 |
| zip | Sok kis fájl | 7-Zip | 0.0910 | 0.08 | 87.9 | 3.7 |
| zip | Szöveg | RZip | 0.0135 | 0.00 | 1180.9 | 4.4 |
| zip | Szöveg | 7-Zip | 0.0386 | 0.02 | 414.2 | 4.4 |
| zip | Vegyes | RZip | 0.0141 | 0.00 | 848.4 | 3.9 |
| zip | Vegyes | 7-Zip | 0.0255 | 0.01 | 470.9 | 4.2 |
| zip | Véletlenszerű | RZip | 0.0076 | 0.00 | 1056.1 | 2.8 |
| zip | Véletlenszerű | 7-Zip | 0.0104 | 0.00 | 770.4 | 3.4 |
| 7z | Sok kis fájl | RZip | 0.0692 | 0.05 | 115.6 | 13.7 |
| 7z | Sok kis fájl | 7-Zip | 0.0762 | 0.07 | 105.0 | 11.7 |
| 7z | Szöveg | RZip | 0.0266 | 0.01 | 602.5 | 13.4 |
| 7z | Szöveg | 7-Zip | 0.0202 | 0.01 | 791.0 | 19.9 |
| 7z | Vegyes | RZip | 0.0207 | 0.01 | 579.9 | 23.0 |
| 7z | Vegyes | 7-Zip | 0.0223 | 0.01 | 538.4 | 22.4 |
| 7z | Véletlenszerű | RZip | 0.0090 | 0.00 | 891.5 | 13.4 |
| 7z | Véletlenszerű | 7-Zip | 0.0113 | 0.00 | 705.8 | 19.9 |

Mind a 96 alapmérési kibontásnál megegyezett az eredeti és a kibontott fájljegyzék, fájlméret és SHA-256 lenyomat.

## Kiegészítő RZip-próbák

A szálvizsgálat a sok kis fájlt ZIP, a vegyes mintát 7z formátumba tömöríti. A jelszó és az 1 MiB-os kötetek hatását a vegyes mintán vizsgáljuk. Ahol kevesebb a feldolgozható blokk, a magasabb szálkorlát hatása kisebb lehet.

| Mód | Formátum | Szálkorlát | Írás (s) | Írás RSS (MiB) | Olvasás (s) | Kimenet (bájt) |
|---|---|---:|---:|---:|---:|---:|
| Sok kis fájl | zip | 1 | 0.0634 | 4.5 | 0.0696 | 1754670 |
| Sok kis fájl | zip | 4 | 0.0322 | 8.9 | 0.0646 | 1754670 |
| Sok kis fájl | zip | 8 | 0.0285 | 16.6 | 0.0691 | 1754670 |
| Sok kis fájl | zip | 12 | 0.0275 | 21.9 | 0.0635 | 1754670 |
| Sok kis fájl | zip | 16 | 0.0292 | 22.3 | 0.0723 | 1754670 |
| Vegyes | zip | 8 | 0.0241 | 25.6 | 0.0114 | 7478227 |
| Jelszó | zip | 8 | 0.1501 | 3.9 | 0.0269 | 7635376 |
| Darabolás | zip | 8 | 0.0276 | 25.3 | 0.0112 | 7478231 |
| Jelszó és darabolás | zip | 8 | 0.1541 | 4.0 | 0.0264 | 7635380 |
| Vegyes | 7z | 1 | 0.2485 | 34.4 | 0.0215 | 6421574 |
| Vegyes | 7z | 4 | 0.1698 | 73.4 | 0.0250 | 6545827 |
| Vegyes | 7z | 8 | 0.1621 | 73.4 | 0.0244 | 6545827 |
| Vegyes | 7z | 12 | 0.1694 | 73.7 | 0.0248 | 6545827 |
| Vegyes | 7z | 16 | 0.1616 | 73.4 | 0.0248 | 6545827 |
| Jelszó | 7z | 8 | 0.1876 | 73.0 | 0.0449 | 6545959 |
| Darabolás | 7z | 8 | 0.1640 | 73.4 | 0.0250 | 6545827 |
| Jelszó és darabolás | 7z | 8 | 0.1988 | 72.3 | 0.0458 | 6545959 |

A megszakítási kérés és a 7z-művelet visszatérése között a vegyes mintán a medián 87.2 ms volt. A kérés a bemenet felmérése után 15 ms-mal érkezett. A kimeneti könyvtár mindegyik próbánál üres maradt.

## Megismétlés

A projekt gyökeréből, a Rust-környezet betöltése után futtatható.

```sh
source scripts/env.sh
source scripts/release-env.sh
python3 scripts/benchmark.py --threads 8 --repeats 3 --extended --baseline
```

A mérőprogram SHA-256 lenyomata `09d5b8304274a391d4661c8ad418fb649424e8aada45f04eebc23953ac8291bc`. A JSON-jelentés az egyedi futásokat és a forrásállapot azonosítóit is tartalmazza.
