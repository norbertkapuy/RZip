# A ZIP-kezelés műszaki döntése és próbái

A 3Zip 0.1.0 a [zip 9.10.1](https://docs.rs/zip/9.10.1/zip/) és a zlib-rs Rust-kódolóját használja. Az osztott ZIP kezelését saját [kötetkezelő](../crates/zipformat/src/volumes.rs) végzi a [PKWARE APPNOTE](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT) 8. fejezete szerint. Ezzel közvetlenül ellenőrizhetők a lemezszámok, a kötetenkénti eltolások és a fejlécméretek. Az eredetileg vizsgált fstool nem része a kiadási függőségeknek. Az AES-kezelést a zip könyvtár adja. A [függőségi jegyzék](../docs/LICENCES.md) a ténylegesen bekapcsolt funkciókat is tartalmazza.

| Minta és irány | Elfogadási feltétel | Eredmény |
| --- | --- | --- |
| 3Zip → 7-Zip, jelszóval és anélkül, egyben és 65 536 bájtos kötetekben | Mind a négy változat átmegy a külső integritáspróbán | 4/4 |
| 7-Zip → 3Zip, AES-256, egyben és .zip.001 sorozatban | A kibontott fájlok bájtra egyeznek | 2/2 |
| Info-ZIP → 3Zip, 64 KiB, régi jelszóvédelem | A kötetekből minden bejegyzés helyreáll | Sikeres |
| 3Zip ↔ Zip4j 2.12.0, 128 KiB, AES-256, Unicode-nevek és jelszó | A másik olvasó mindhárom fájlt hibátlanul visszaállítja, a védelmet és a köteteket is ellenőrzi | Mindkét irány sikeres |
| 3Zip → 3Zip és 7-Zip, ZIP64 | 65 536 bejegyzés és külön egy 4 GiB feletti fájl feldolgozható | Mindkét határeset sikeres |
| Sérült adat, hiányzó középső kötet, hibás jelszó, tiltott útvonal vagy link | A hibát jelzi és a kész cél nem jön létre | Sikeres |

A [formátumtesztek](../crates/zipformat/tests/codec.rs), a [Zip4j-kontroll](../crates/zipformat/tests/interop.rs) és a [teljes futás naplója](release-tests.log) együtt rögzítik a mintákat és az ellenőrzés módját. Az önálló darabokat és a kötetek ütközését a [közös tesztsor](../crates/engine/tests/matrix.rs) is vizsgálja.

A szabványos kimenet utolsó fájlja .zip, az előzmények .z01, .z02 és így tovább. A .zip.001 sorozat egyszerű bájtdarabolású bemeneti változat. Az író legfeljebb 65 535 kötetet és kötetenként 4 294 967 295 bájtot enged meg. A központi jegyzék korlátja 192 MiB. A kötetek kialakítása közben az átmeneti helyigény megközelítheti a kész archívum kétszeresét. A jelszó a ZIP-fájlneveket nem rejti el.
