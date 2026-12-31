# Az RZip beépített RAR-kezelésének ellenőrzése

A 2026. december 31-i helyi fejlesztői változat `rarformat` moduljának 11 ellenőrzése sikerült, a 4 külön aktiválható próba is lefutott. A [ZIP és RAR mérések](../v0.1.6/README.md) tartalmazzák az új tömörítés eredményeit. A teszt a Rust-modult vizsgálta a közös `zipbase` fájlkezeléssel. A grafikus felület, a teljes alkalmazáscsomag és a Windows alatti WinRAR ellenőrzése külön feladat.

| Vizsgálat | Eredmény |
| --- | --- |
| Saját RAR5 létrehozása | A sima és jelszavas minták egy- és háromkötetes változatát a hivatalos macOS-es 7-Zip 26.06 ellenőrizte. Mind a négy esetben mindhárom fájl bájtról bájtra egyezett az eredetivel. |
| Fejlécvédelem és kötethatár | A jelszavas változat fájllistája hiányzó vagy hibás jelszóval nem nyílt meg. Az osztott sorozatok legnagyobb lezárt kötete 65 536 bájt volt a megadott 65 536 bájtos korlát mellett. |
| Független bemenet | A Junrar gyűjtemény 9 archívumát összesen 11 fájl alkotja. A 28 kibontott bejegyzés egyezett a hivatalos 7-Zip kimenetével. A próbák között RAR4, RAR5, közös blokkban tömörített, jelszavas, rejtett fájlneves és többkötetes fájlok is szerepelnek. |
| Hibakezelés | Sikeres ellenőrzés hiányzó középső vagy utolsó kötettel, sérült adatrésszel, elutasított hivatkozással, megszakítással, hibás jelszóval és ütköző kimeneti névvel. |
| Egyetlen fájl kiválasztása | A teljes sorozat utolsó részéről indítva is csak a kijelölt fájl került a célmappába. |
| Közös szótár | A szövegek és külön tárolt fájlok teljes és kijelölt kibontása egyezett. A módosított tömörített adatot az olvasó elutasította. A hasonló bináris változatoknál a Balanced külön tárolt, a Strong közös szótárt használt. |
| Üres fájlok | A macOS bsdtar és a RAR-képes 7zz is helyesen olvasta az üres fájlokat és mappákat tartalmazó normál és közös szótáras RAR5-mintát. Az üres fájl adatméretét a jelszó nélküli, egykötetes kimeneten az író külön jelzi. |
| Nagy, tömörítetlen RAR5-bejegyzés | Az ismert tartalmú 128 MiB-os próba mérete és CRC-je egyezett. A különálló tesztfolyamat legnagyobb rezidens memóriaigénye egy mérésben 4 997 120 bájt volt. |

## Hatókör és korlátok

A RAR5-írás, valamint az ellenőrzött RAR4- és RAR5-változatok olvasása a [rar-rs 0.25.0](https://docs.rs/crate/rar-rs/0.25.0) Rust-kódjával működik. A csomag saját kódjának licence BSD-2-Clause, az átvett részekre a [NOTICE](https://github.com/yjdyamv/rar-rs/blob/0d4a955b5d37adaae38872e3dec8f9da0fafe22a/NOTICE) és a [külső licencek jegyzéke](https://github.com/yjdyamv/rar-rs/blob/0d4a955b5d37adaae38872e3dec8f9da0fafe22a/THIRD_PARTY_LICENSES.md) irányadó. A fejlesztői nyilatkozat alapján a csomag nem tartalmaz RARLAB-kódot. Ez a próba nem rendez terjesztési jogokat.

A [RAR5 formátumleírása](https://www.rarlab.com/technote.htm) szerint kezelt, titkosítás nélküli, önálló, CRC32-vel védett STORE bejegyzéseket 128 KiB-tól a modul 256 KiB-os pufferrel másolja. A többi bejegyzésnél a könyvtár a tömörített adatot memóriába olvashatja. Ezért a pufferelt bemenet korlátja bejegyzésenként 8 GiB, a szótáré 1 GiB. Régebbi, közös blokkban tömörített RAR esetében a kibontott méret is korlátozott, fájlonként 4 GiB. A teljes archívumra nincs 8 GiB-os korlát. A nagy fájlos mérés kizárólag a megjelölt STORE-esetre érvényes.

Külső bináris csak az összehasonlításhoz kellett. A helyi Homebrew 7-Zip nem tartalmazta a szükséges RAR-dekódolókat. A [gyártói arm64-es programcsomag](https://github.com/ip7z/7zip/releases/download/26.06/7z2606-mac.tar.xz) SHA-256 lenyomata a kiadás adataival egyezett, `b6f17920b4240940461dac8ef4009891881ac44d2a5ead625ede2ec8472185dd`. A WinRAR-ral és a RARLAB saját macOS-es eszközével nem történt próba.

## Ismétlés

A projekt gyökeréből, a helyi fejlesztői környezetben futtatható. A [mintajegyzék](fixtures.json) a [Junrar rögzített változatának](https://github.com/junrar/junrar/tree/51ea7dc09262bd56cd191159acddea31bee65c5b/src/test/resources/com/github/junrar) megadott fájljaihoz a forráscímeket és az SHA-256 lenyomatokat is tartalmazza. A tesztadatok és az ellenőrző eszköz nem kerülnek az alkalmazásba.

```sh
source scripts/env.sh
export THREEZIP_JUNRAR="$PWD/.tools/rar/fixtures"
export THREEZIP_7ZZ="$PWD/.tools/rar/ref7z/7zz"
shasum -a 256 -c reports/rar/SHA256SUMS
cargo clippy -p rarformat --all-targets --no-deps -- -D warnings
cargo test --release -p rarformat --test roundtrip -- --include-ignored --nocapture --test-threads=1
```

A [tesztnapló](release-tests.txt) és a [memóriamérés](stream-memory.txt) a helyi macOS 27.3 arm64 rendszerre és a Rust 1.101.0 fordítóra vonatkozik. A külön memóriapróba az elkészült `roundtrip` tesztfutatható állományt indította az `/usr/bin/time -l` eszközzel, `--ignored --exact large_store_stream` argumentumokkal.
