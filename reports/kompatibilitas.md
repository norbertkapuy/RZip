# 3Zip – Formátumok kompatibilitási jegyzőkönyve

A [helyi release-futtatás](release-tests.log) 105 próbája sikerült, ebből 34 a [közös motor tesztje](../crates/engine/tests/matrix.rs). A környezet macOS arm64, Rust 1.101.0. Az alábbi eredmények a megjelölt mintákra és a Rust-modulokra vonatkoznak. A külső programok csak az összehasonlítást szolgálták.

Az **→** az író vagy a mintaforrás felől az olvasó felé mutat. A **↔** mindkét irányban elvégzett próbát jelöl. A formátumnév a teszt forrására mutat.

| Formátum | Minta és beállítás | Író → olvasó | Elvárt eredmény | Tényleges eredmény |
|---|---|---|---|---|
| [ZIP](../crates/zipformat/tests/interop.rs) | Három Unicode-nevű fájl, AES-256, 128 KiB-os részek | 3Zip ↔ Zip4j 2.12.0 | Azonos adatok, minden kötet a határon belül | Mindhárom fájl és a méretkorlát mindkét irányban megfelelt. |
| [7z](../crates/sevenformat/tests/codec.rs) | Az Adatok mappa üres és bináris elemekkel, jelszóval és anélkül, egyben és 64 KiB-os részekben | 3Zip ↔ 7zz | Azonos fájlok és mappák | Mind a négy változat mindkét irányban egyezett. |
| [RAR](../crates/rarformat/tests/roundtrip.rs) | RAR5 egyben és 64 KiB-os kötetekben, jelszóval és anélkül. Kilenc külső RAR4/5-minta | 3Zip → 7zz. Junrar-minták → 3Zip és 7zz | A forrással, illetve a másik olvasóval egyező bájtok | A négy saját változat és a külső minták 28 bejegyzése egyezett. WinRAR- és RARLAB-próba nem történt. |
| [TAR](../crates/tarformat/tests/interop.rs) | Öt bejegyzés, hosszú és ékezetes név, üres mappa, tömörítés nélkül | 3Zip ↔ bsdtar | Azonos tartalom és mappaszerkezet | A teljes visszaállítás és a kiválasztott tervlap kibontása sikerült. |
| [TAR.GZ / TGZ](../crates/tarformat/tests/interop.rs) | Öt bejegyzés, gzip, mindkét kiterjesztés | 3Zip ↔ bsdtar + gzip | Mindkét névvel helyes lista és tartalom | Mindkét kiterjesztésnél egyezett a lista és a tartalom. |
| [TAR.BZ2](../crates/tarformat/tests/interop.rs) | Öt bejegyzés, bzip2 | 3Zip ↔ bsdtar + bzip2 | Helyes fa és részleges kibontás | A fa egyezett, kijelöléskor csak a tervlap került ki. |
| [TAR.XZ](../crates/tarformat/tests/interop.rs) | Öt bejegyzés, xz | 3Zip ↔ bsdtar + xz | Helyes fa és részleges kibontás | A fa egyezett, kijelöléskor csak a tervlap került ki. |
| [TAR.ZST](../crates/tarformat/tests/interop.rs) | Öt bejegyzés, zstd | 3Zip ↔ bsdtar + zstd | Helyes fa és részleges kibontás | A fa egyezett, kijelöléskor csak a tervlap került ki. |
| [GZ](../crates/tarformat/tests/interop.rs) | Szöveg és bináris adatok, üres fájl, két összefűzött tag | 3Zip ↔ gzip | Bájtpontos kimenet, mindkét tag megmarad | A fájlok és az összefűzött bemenet kimenete egyezett. |
| [BZ2](../crates/tarformat/tests/interop.rs) | Szöveg és bináris adatok, üres fájl, két összefűzött tag | 3Zip ↔ bzip2 | Bájtpontos kimenet, mindkét tag megmarad | A fájlok és az összefűzött bemenet kimenete egyezett. |
| [XZ](../crates/tarformat/tests/interop.rs) | Szöveg és bináris adatok, üres fájl, két összefűzött tag | 3Zip ↔ xz | Bájtpontos kimenet, mindkét tag megmarad | A fájlok és az összefűzött bemenet kimenete egyezett. |
| [ZST](../crates/tarformat/tests/interop.rs) | Szöveg és bináris adatok, üres fájl, két összefűzött keret | 3Zip ↔ zstd | Bájtpontos kimenet, mindkét keret megmarad | A fájlok és az összefűzött bemenet kimenete egyezett. |
| [ISO 9660](../crates/extraformat/tests/archives.rs) | Lemezkép, 610 000 bájtos adat, szöveg és üres fájl | bsdtar → 3Zip | Helyes lista, teljes és kijelölt kibontás | A három fájl egyezett, a kijelölés működött. |
| [CAB](../crates/extraformat/tests/archives.rs) | MSZIP, LZX, Quantum és többkötetes sorozat | libmspack- és MakeCAB-minták → 3Zip és 7zz | Azonos kimenet a két olvasóval | A három vegyesen tömörített és a hat többkötetes bejegyzés egyezett. |
| [CPIO](../crates/extraformat/tests/archives.rs) | Három fájl, newc és odc fejlécek | bsdtar → 3Zip | Helyes lista, teljes és kijelölt kibontás | Mindkét változatnál egyezett a tartalom és a kijelölés. |
| [XAR](../crates/extraformat/tests/archives.rs) | Háromfájlos csomag és natív macOS-minta, sérült fejléc is | bsdtar és macOS xar → 3Zip | Egyező tartalom, hibajelzés sérülésnél | Az ép mintákat kibontotta, a hibásat elutasította. |

## Az eredmények határai

- Az utolsó négy formátumhoz az első változat csak olvasást kínál. Az írás ezeknél nem volt tesztcél.
- Az [osztott és önálló csomagok 12 kombinációja](../crates/engine/tests/matrix.rs) 128 KiB-os korláttal, jelszóval és anélkül teljesült. Az önálló csomagokat egymástól elkülönítve a 3Zip bontotta vissza. Ezekhez nincs külön külső olvasóval végzett teljes mátrix.
- A [ZIP64-próbák](../crates/zipformat/tests/codec.rs) mellett a közös motor 65 536 üres fájllal és egy 4 GiB + 1 bájtos fájllal is sikeresen lefutott. A [RAR részletes eredményei](rar/README.md) külön tartalmazzák a független mintákat és a korlátokat.
