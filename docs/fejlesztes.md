# Az RZip helyi újraépítése

A projekt Cargo-munkatér. Az alkalmazás és a tömörítőmotorok Rustban, a Finder Sync bővítmény Swiftben készült. Az AppKit, Foundation és a fájlrendszer hívásai a macOS rendszerfelületeit használják. A Python- és shellfájlok építési, ellenőrzési és mérési eszközök. A futtatott RZip nem indít külső tömörítőt.

## Környezet

A kipróbált célgép Apple M3 Max, 16 processzormag, 48 GiB memória, macOS 27.3 és Xcode 27.3. A célplatform [aarch64-apple-darwin](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html). A tesztelt Rust-verzió 1.101.0. Friss klónban a PATH-on elérhető Cargo használható. A következő két parancs csak akkor érvényes együtt, ha már létezik saját Rust-telepítés a Gitből kizárt `.tools` könyvtárban.

```sh
source scripts/env.sh
./scripts/build.sh
```

Új környezetben a [Rust hivatalos telepítési útmutatója](https://rust-lang.org/tools/install/) alapján a megjelölt eszközlánc, a rustfmt és a Clippy szükséges. A fordító lehet a parancskeresési útvonalon is. A csomagoláshoz macOS, a fejlesztői eszközök, Python 3 és a projektben megőrzött licencszövegek kellenek. A Cargo az első letöltéskor hálózatot használ.

A [Cargo release build](https://doc.rust-lang.org/cargo/commands/cargo-build.html) rögzített verziókkal készül. A build újra előállítja a licencjegyzéket, az Xcode 26 vagy újabb actool eszközével a két megjelenést tartalmazó ikonkatalógust és az ICNS ikont, az Info.plist fájlt tartalmazó csomagot és a helyi ad hoc aláírást. A végleges hely a projekt `dist/RZip.app` útvonala. Újraépítés előtt zárd be a futó példányt. A korábbi helyi példány a `target/previous.*/previous-bundle` útvonalon marad.

## Architektúra

| Hely | Feladat |
| --- | --- |
| [finder](../finder/FinderSync.swift) | A Finder helyi menüje és az RZip almenü. A [csomagoló](../scripts/finder.sh) a főalkalmazás verzióját használja, és először a bővítményt írja alá. |
| `crates/desktop` | Natív ablakok, a Finder NSServices és az URL-ek átvétele, a feladatok indítása és a jelszókérés. Az AppKit a fő szálon fut. |
| `crates/engine` | A bemenet bejárása, formátumválasztás, önálló csomagok készítése és a kész kimenet átadása. |
| `crates/zipbase` | Közös típusok, fájlnév-ellenőrzés, megszakítás, méretellenőrzés, célfájlok létrehozása. |
| `crates/zipformat` | ZIP és ZIP64, a zip könyvtár AES-kezelése, saját Rust-kód a szabványos kötetekhez. |
| `crates/sevenformat` | 7z, közös tömörítési blokkok, adaptív tárolási mód és pozicionálható számozott kötetek. |
| `crates/rarformat` | RAR5 írás és RAR olvasás, fejlécvédelem, kötetkezelés és nagy STORE-bejegyzések folyamatos olvasása. |
| `crates/tarformat` | TAR és önálló tömörítési eljárások. |
| `crates/extraformat` | ISO 9660, CAB, CPIO és XAR olvasása. |

A motor a célmeghajtón, külön munkamappában állítja elő a fájlokat. A célneveket előzetesen ellenőrzi. Az átnevezés a macOS kizárólagos `RENAME_EXCL` műveletével történik. Több kötet átadása egyenként halad. Hiba esetén a már átadott saját részeket a fájlazonosító ellenőrzése után megpróbálja visszavonni. A teljes sorozat közzététele nem egyetlen atomi fájlrendszer-művelet. Áramkimaradás vagy a folyamat kényszerített leállítása után maradhatnak félkész részek.

## Ellenőrzés

A `verify.sh` önmagában az alkalmazáscsomagot vizsgálja. A külön mérőprogram szigorú összehasonlításához ugyanaz a gép, fordító, 7zz és a `--benchmark` kapcsoló szükséges.

A `cargo test --release --locked -p desktop application_roundtrip` a tesztcélban vizsgálja a 12 írható formátumot, ZIP, 7z és RAR esetében jelszóval, hibás jelszóval és több kötettel is. Az alkalmazáscsomag ellenőrzését a `./scripts/verify.sh` végzi. A grafikus felületet külön kell ellenőrizni.

Az alábbi parancsok a helyi munkatérben egymástól külön futtathatók. A teljes próbához több GiB ideiglenes szabad hely szükséges.

```sh
./scripts/test.sh
./scripts/test.sh --full
(source scripts/release-env.sh && python3 scripts/benchmark.py --threads 8 --repeats 3 --extended --baseline)
python3 -B scripts/check_samples.py
./scripts/verify.sh --benchmark
```

- Az alapellenőrzés a formázást, a Clippyt és az alapértelmezetten aktív release-teszteket futtatja. A TAR és a ritkább formátumok mintáit többek között a bsdtar, xar, gzip, bzip2, xz és zstd segédprogramok ellenőrzik.
- A teljes futás a külön jelölt próbákat is elindítja. Kell hozzá a helyi 7zz, zip és JDK, a [Zip4j-teszt](../crates/zipformat/tests/interop.rs) által megadott SHA-256-tal ellenőrzött JAR, a [RAR-tesztekhez](../reports/rar/README.md) rögzített 7zz és Junrar minták, továbbá az ms-cabinet 0.1.5 mintakönyvtára. A referenciaeszközök nincsenek beépítve az appba.
- A mérőprogram a saját ideiglenes munkakönyvtárában generál adatokat. A `--baseline` az első mérés mentett eredményeit is bemutatja. Az ismételt mérés frissíti a `reports/perf.json` és a `reports/perf.md` fájlt.
- A `check_samples.py` a mért programot és a mérési jegyzéket használja. Kétszer újragenerálja a mintákat. Csak saját átmeneti mappáján állítja át az írási jogot a tényleges jogosultsághiány kipróbálásához. Ezenkívül háromszor ellenőrzi a ZIP-írás megszakítását.
- A `verify.sh --benchmark` a helyi teljes fejlesztői környezetben a kész binárist, az erőforrásokat, a kódaláírást, a licenceket és a teljesítményméréshez használt forrásazonosítót ellenőrzi. A függőségi és fordítási jegyzék az aktuális `target/build.jsonl` alapján készül.

## Hivatalos források és projektleírások

A bővítmény a kiválasztott parancsot és az abszolút útvonalakat a saját konténerében létrehozott ideiglenes `.rziprequest` fájlban adja át. Az RZip olvasás után törli a fájlt. A jelszót a főalkalmazás kéri be. A „Kibontás ide” művelet ütközéskor megőrzi a meglévő fájlokat és mappákat. A [helyi menü parancsait](usage.md#finder-shortcuts) és a Szolgáltatások menüt külön kell ellenőrizni.

Az integráció alapja az [Apple NSServices](https://developer.apple.com/documentation/bundleresources/information-property-list/nsservices), az [AppKit](https://developer.apple.com/documentation/appkit), a [macOS Dokumentumok-hozzáférés](https://developer.apple.com/documentation/bundleresources/information-property-list/nsdocumentsfolderusagedescription) és az [Apple Silicon teljesítményútmutató](https://developer.apple.com/documentation/apple-silicon/tuning-your-code-s-performance-for-apple-silicon/).

A többkötetes ZIP a [PKWARE APPNOTE 8. fejezetét](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT) követi. A `.zip.001` bájtdarabolás külön olvasási mód. A [7z formátum](https://www.7-zip.org/7z.html) és a [RAR 5.0 formátumleírása](https://www.rarlab.com/technote.htm) mellett a pontos függőségek forrásai és verziói a [licencjegyzékben](LICENCES.md) találhatók.
