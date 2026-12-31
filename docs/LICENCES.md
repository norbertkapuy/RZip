# RZip – Külső függőségek és licencek

A `desktop` kiadási fordítás 129 külső csomagverziót használ az `aarch64-apple-darwin` célplatformon. A jegyzék a tényleges Cargo-fordításról készült. A felhasználási és terjesztési jogok megítéléséhez külön vizsgálat szükséges.

Az [eredeti szövegek és forrásmegjelölések](licences/THIRD_PARTY.txt) azonos fájltartalom esetén közös példányban szerepelnek. Minden szöveg előtt megtalálható a hozzá tartozó csomag, a fájlnév vagy az eredeti cím és a forrásfájl SHA-256 lenyomata. Az alábbi táblázatokban a csomag neve az adott verzió forrására mutat.

## Kiemelt feltételek

- **RAR.** A `rar-rs` saját kódjának licence BSD-2-Clause. Az [eredetnyilatkozat](licences/rar-rs/NOTICE) szerint a szerzők nem vettek át kódot a RARLAB UnRAR-megvalósításából. A [külső kódrészek jegyzéke](licences/rar-rs/THIRD_PARTY_LICENSES.md) a rars projektből átvett részeknél külön Apache-2.0 feltételeket rögzít. A rars eredeti szerzőjének [beszámolója](https://bitplane.net/log/2026/05/rars/) és a [RARLAB licencének 10. pontja](https://www.rarlab.com/license.htm) miatt az eredetre vonatkozó kérdést a csomag metaadata önmagában nem dönti el. Az RZiphez nem csomagolunk RARLAB-programot.
- **ISO, CPIO, XAR.** A hivepack csomagszintű licencmezője az opcionális UnRAR modult is felsorolja. A [modulonkénti leírás](https://docs.rs/crate/hivepack/0.14.0/source/LICENSE.md) külön kezeli a részeket. A vizsgált fordításban a `hivepack/rar` funkció ki van kapcsolva.
- **Bzip2.** A bzip2-turbo 0.2.5 kódolója és dekódolója [LGPL-2.1-or-later](licences/bzip2-turbo/COPYING) licencű. A csomag tartalmazza a [7-Zip forrásmegjelölését](licences/bzip2-turbo/LICENSE-7ZIP) és az [adapterek MIT-licencét](licences/bzip2-turbo/LICENSE-BZIP2-MIT). A könyvtár a [helyi újralinkelési útmutató](CAB.md) alapján cserélhető.
- **CAB.** Az [ms-cabinet](licences/ms-cabinet/LICENSE) saját kódja MIT-licencű. Az ms-compress Rustban megvalósított [LZX-dekóderére](licences/ms-compress/src/LZX-NOTICE.md) az LGPL-2.1-or-later, [Quantum-dekóderére](licences/ms-compress/src/QUANTUM-NOTICE.md) az LGPL-2.1-only vonatkozik. A [GNU LGPL 2.1](licences/ms-compress/src/LICENSE-LGPL-2.1) 5–6. szakaszához kapcsolódó [forráscsomag és újralinkelési útmutató](CAB.md) a kiadással együtt biztosítandó.
- **macOS.** Az [objc2 licencjegyzete](licences/upstream/objc2-LICENSE.md) az Apple SDK használatára is kitér. A platform rendszerkönyvtárai, az Xcode és a Rust eszközlánc külön állnak a Cargo-csomagok jegyzékétől.

## Rustban megvalósított archívumkezelés

A vizsgált függőségi fában és a dinamikusan kapcsolt könyvtárak között nem találtunk C/C++-alapú tömörítőmotort. A `libbz2-rs-sys` Rustban készült. A 7z és az XZ gyorsításához használt `lzma-turbo` Rust-kódja az `asm` funkcióval architektúrafüggő assembly rutinokat is tartalmaz. Az archívumkezelő könyvtárak alábbi funkciólistáját a fordítás ténylegesen engedélyezett beállításai adják.

| Csomag | Engedélyezett funkciók |
| --- | --- |
| bzip2 0.6.1 | default |
| bzip2-turbo 0.2.5 | compress, default |
| crc-turbo 2.0.0 | alloc, std |
| deflate64 0.1.12 | default |
| flate2 1.2.0 | any_impl, any_zlib, default, miniz_oxide, runtime_detection, rust_backend, zlib-rs |
| hivepack 0.14.0 | bzip2, cpio, crypto, deflate, iso, xar, xz |
| libbz2-rs-sys 0.2.8 | rust-allocator |
| lz4_flex 0.14.2 | alloc, checked-decode, default, frame, safe-decode, safe-encode, std |
| lzma-rust2 0.26.1 | encoder, optimization, sha2, std, xz |
| lzma-rust2 0.27.0 | encoder, optimization, std |
| lzma-turbo 0.12.6 | asm, crc, enc, filters, native-crypto, std, xz |
| miniz_oxide 0.9.1 | default, simd, simd-adler32, with-alloc |
| ms-cabinet 0.1.5 | lzx, mszip, quantum |
| ms-compress 0.2.1 | deflate, lzx, quantum |
| ppmd-rust 1.6.0 | default |
| rar-rs 0.25.0 | default, parallel |
| sevenz-rust2 0.30.0 | aes256, bzip2, compress, deflate, lz4, ppmd |
| sevenz-turbo 0.31.10 | compress |
| sirocco 0.4.3 | alloc, default, std |
| tar 0.4.47 | – |
| zflate 1.2.0 | – |
| zip 9.10.1 | _bzip2_any, _deflate-any, aes-crypto, bitstream-io, bzip2, deflate-flate2, deflate-flate2-zlib-rs, deflate64, legacy-zip, lzma, time, xz, zeroize |
| zlib-rs 0.6.10 | rust-allocator, std |
| zstandard 0.1.9 | default |

**Közvetlenül kapcsolt könyvtárak és a fordítószkriptek kapcsolási kérései**

- `/System/Library/Frameworks/AppKit.framework/Versions/C/AppKit`
- `/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation`
- `/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation`
- `/usr/lib/libSystem.B.dylib`
- `/usr/lib/libiconv.2.dylib`
- `/usr/lib/libobjc.A.dylib`

## Az ellenőrzés hatóköre

A `scripts/licences.py` a sikeres `cargo build --release -p desktop --bin desktop` JSON-kimenetét veti össze a [Cargo csomagadataival](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html) és a [függőségi fával](https://doc.rust-lang.org/cargo/commands/cargo-tree.html). A normál ág a fordítási függőségek és az eljárásmakrók nélküli részgráf. A csak fejlesztéshez vagy más platformhoz szükséges csomagok kimaradnak. A saját projektcsomagok különálló források.

A vizsgálat a csomagnevekre, az engedélyezett funkciókra, a szokásos natív forrás- és könyvtárkiterjesztésekre, a Cargo kapcsolási kéréseire és az `otool -L` eredményére terjed ki. A fordító a fel nem használt kódot elhagyhatja. Az eredmény korlátozott műszaki ellenőrzés, és nem bizonyítja minden egyes gépi utasítás eredetét.

A meglévő helyi csomaggyorsítótárral a projekt gyökeréből a `source scripts/env.sh`, majd a `python3 scripts/licences.py` parancs állítja elő a jegyzéket. A `--check` kapcsoló a dokumentumok módosítása nélkül ellenőrzi az egyezést.

## Normál függőségek (119)

| Csomag és forrás | Verzió | A csomag licencmezője |
| --- | --- | --- |
| [adler2](https://docs.rs/crate/adler2/2.0.1/source/) | 2.0.1 | `0BSD OR MIT OR Apache-2.0` |
| [adler32furious](https://docs.rs/crate/adler32furious/0.1.2/source/) | 0.1.2 | `MIT OR Apache-2.0` |
| [aead](https://docs.rs/crate/aead/0.6.1/source/) | 0.6.1 | `MIT OR Apache-2.0` |
| [aes](https://docs.rs/crate/aes/0.9.4/source/) | 0.9.4 | `MIT OR Apache-2.0` |
| [anyhow](https://docs.rs/crate/anyhow/1.0.105/source/) | 1.0.105 | `MIT OR Apache-2.0` |
| [arrayvec](https://docs.rs/crate/arrayvec/0.7.9/source/) | 0.7.9 | `MIT OR Apache-2.0` |
| [bitflags](https://docs.rs/crate/bitflags/2.13.3/source/) | 2.13.3 | `MIT OR Apache-2.0` |
| [bitstream-io](https://docs.rs/crate/bitstream-io/4.11.0/source/) | 4.11.0 | `MIT/Apache-2.0` |
| [blake2s_simd](https://docs.rs/crate/blake2s_simd/1.0.5/source/) | 1.0.5 | `MIT` |
| [block-buffer](https://docs.rs/crate/block-buffer/0.12.3/source/) | 0.12.3 | `MIT OR Apache-2.0` |
| [block-padding](https://docs.rs/crate/block-padding/0.4.2/source/) | 0.4.2 | `MIT OR Apache-2.0` |
| [bzip2](https://docs.rs/crate/bzip2/0.6.1/source/) | 0.6.1 | `MIT OR Apache-2.0` |
| [bzip2-turbo](https://docs.rs/crate/bzip2-turbo/0.2.5/source/) | 0.2.5 | `LGPL-2.1-or-later AND MIT` |
| [cbc](https://docs.rs/crate/cbc/0.2.1/source/) | 0.2.1 | `MIT OR Apache-2.0` |
| [cfg-if](https://docs.rs/crate/cfg-if/1.0.5/source/) | 1.0.5 | `MIT OR Apache-2.0` |
| [chacha20](https://docs.rs/crate/chacha20/0.10.2/source/) | 0.10.2 | `MIT OR Apache-2.0` |
| [chacha20poly1305](https://docs.rs/crate/chacha20poly1305/0.11.0/source/) | 0.11.0 | `Apache-2.0 OR MIT` |
| [cipher](https://docs.rs/crate/cipher/0.5.3/source/) | 0.5.3 | `MIT OR Apache-2.0` |
| [cmov](https://docs.rs/crate/cmov/0.5.4/source/) | 0.5.4 | `Apache-2.0 OR MIT` |
| [const-oid](https://docs.rs/crate/const-oid/0.10.3/source/) | 0.10.3 | `Apache-2.0 OR MIT` |
| [constant_time_eq](https://docs.rs/crate/constant_time_eq/0.4.2/source/) | 0.4.2 | `CC0-1.0 OR MIT-0 OR Apache-2.0` |
| [constant_time_eq](https://docs.rs/crate/constant_time_eq/0.6.2/source/) | 0.6.2 | `CC0-1.0 OR MIT-0 OR Apache-2.0` |
| [cpubits](https://docs.rs/crate/cpubits/0.1.1/source/) | 0.1.1 | `MIT OR Apache-2.0` |
| [cpufeatures](https://docs.rs/crate/cpufeatures/0.3.2/source/) | 0.3.2 | `MIT OR Apache-2.0` |
| [crc-turbo](https://docs.rs/crate/crc-turbo/2.0.0/source/) | 2.0.0 | `(MIT OR Apache-2.0) AND Zlib` |
| [crc32fast](https://docs.rs/crate/crc32fast/1.5.6/source/) | 1.5.6 | `MIT OR Apache-2.0` |
| [crossbeam-deque](https://docs.rs/crate/crossbeam-deque/0.8.8/source/) | 0.8.8 | `MIT OR Apache-2.0` |
| [crossbeam-epoch](https://docs.rs/crate/crossbeam-epoch/0.9.21/source/) | 0.9.21 | `MIT OR Apache-2.0` |
| [crossbeam-utils](https://docs.rs/crate/crossbeam-utils/0.8.23/source/) | 0.8.23 | `MIT OR Apache-2.0` |
| [crypto-common](https://docs.rs/crate/crypto-common/0.2.2/source/) | 0.2.2 | `MIT OR Apache-2.0` |
| [ctutils](https://docs.rs/crate/ctutils/0.4.9/source/) | 0.4.9 | `Apache-2.0 OR MIT` |
| [curve25519-dalek](https://docs.rs/crate/curve25519-dalek/5.1.1/source/) | 5.1.1 | `BSD-3-Clause` |
| [deflate64](https://docs.rs/crate/deflate64/0.1.12/source/) | 0.1.12 | `MIT` |
| [deranged](https://docs.rs/crate/deranged/0.5.9/source/) | 0.5.9 | `MIT OR Apache-2.0` |
| [digest](https://docs.rs/crate/digest/0.11.3/source/) | 0.11.3 | `MIT OR Apache-2.0` |
| [ed25519](https://docs.rs/crate/ed25519/3.0.0/source/) | 3.0.0 | `Apache-2.0 OR MIT` |
| [ed25519-dalek](https://docs.rs/crate/ed25519-dalek/3.0.0/source/) | 3.0.0 | `BSD-3-Clause` |
| [either](https://docs.rs/crate/either/1.19.0/source/) | 1.19.0 | `MIT OR Apache-2.0` |
| [equivalent](https://docs.rs/crate/equivalent/1.0.3/source/) | 1.0.3 | `Apache-2.0 OR MIT` |
| [errno](https://docs.rs/crate/errno/0.3.15/source/) | 0.3.15 | `MIT OR Apache-2.0` |
| [fastrand](https://docs.rs/crate/fastrand/2.5.0/source/) | 2.5.0 | `Apache-2.0 OR MIT` |
| [filetime](https://docs.rs/crate/filetime/0.2.30/source/) | 0.2.30 | `MIT/Apache-2.0` |
| [flate2](https://docs.rs/crate/flate2/1.2.0/source/) | 1.2.0 | `MIT OR Apache-2.0` |
| [fs2](https://docs.rs/crate/fs2/0.4.3/source/) | 0.4.3 | `MIT/Apache-2.0` |
| [getrandom](https://docs.rs/crate/getrandom/0.4.4/source/) | 0.4.4 | `MIT OR Apache-2.0` |
| [hashbrown](https://docs.rs/crate/hashbrown/0.17.2/source/) | 0.17.2 | `MIT OR Apache-2.0` |
| [hivepack](https://docs.rs/crate/hivepack/0.14.0/source/) | 0.14.0 | `MIT AND BSD-2-Clause AND BSD-3-Clause AND Zlib AND 0BSD AND bzip2-1.0.6 AND Unicode-3.0 AND UnRAR` |
| [hkdf](https://docs.rs/crate/hkdf/0.13.0/source/) | 0.13.0 | `MIT OR Apache-2.0` |
| [hmac](https://docs.rs/crate/hmac/0.13.0/source/) | 0.13.0 | `MIT OR Apache-2.0` |
| [hpke](https://docs.rs/crate/hpke/0.15.3/source/) | 0.15.3 | `MIT/Apache-2.0` |
| [hybrid-array](https://docs.rs/crate/hybrid-array/0.4.16/source/) | 0.4.16 | `MIT OR Apache-2.0` |
| [indexmap](https://docs.rs/crate/indexmap/2.15.0/source/) | 2.15.0 | `Apache-2.0 OR MIT` |
| [inout](https://docs.rs/crate/inout/0.2.6/source/) | 0.2.6 | `MIT OR Apache-2.0` |
| [keccak](https://docs.rs/crate/keccak/0.2.4/source/) | 0.2.4 | `Apache-2.0 OR MIT` |
| [kem](https://docs.rs/crate/kem/0.3.0/source/) | 0.3.0 | `Apache-2.0 OR MIT` |
| [libbz2-rs-sys](https://docs.rs/crate/libbz2-rs-sys/0.2.8/source/) | 0.2.8 | `bzip2-1.0.6` |
| [libc](https://docs.rs/crate/libc/0.2.192/source/) | 0.2.192 | `MIT OR Apache-2.0` |
| [lz4_flex](https://docs.rs/crate/lz4_flex/0.14.2/source/) | 0.14.2 | `MIT` |
| [lzma-rust2](https://docs.rs/crate/lzma-rust2/0.26.1/source/) | 0.26.1 | `Apache-2.0` |
| [lzma-rust2](https://docs.rs/crate/lzma-rust2/0.27.0/source/) | 0.27.0 | `Apache-2.0` |
| [lzma-turbo](https://docs.rs/crate/lzma-turbo/0.12.6/source/) | 0.12.6 | `Apache-2.0` |
| [md-5](https://docs.rs/crate/md-5/0.11.0/source/) | 0.11.0 | `MIT OR Apache-2.0` |
| [memchr](https://docs.rs/crate/memchr/2.8.4/source/) | 2.8.4 | `Unlicense OR MIT` |
| [miniz_oxide](https://docs.rs/crate/miniz_oxide/0.9.1/source/) | 0.9.1 | `MIT OR Zlib OR Apache-2.0` |
| [ml-dsa](https://docs.rs/crate/ml-dsa/0.1.3/source/) | 0.1.3 | `Apache-2.0 OR MIT` |
| [ml-kem](https://docs.rs/crate/ml-kem/0.3.8/source/) | 0.3.8 | `Apache-2.0 OR MIT` |
| [module-lattice](https://docs.rs/crate/module-lattice/0.2.7/source/) | 0.2.7 | `Apache-2.0 OR MIT` |
| [ms-cabinet](https://docs.rs/crate/ms-cabinet/0.1.5/source/) | 0.1.5 | `MIT` |
| [ms-compress](https://docs.rs/crate/ms-compress/0.2.1/source/) | 0.2.1 | `LGPL-2.1-only AND LGPL-2.1-or-later AND Zlib AND Apache-2.0 AND MIT` |
| [nix](https://docs.rs/crate/nix/0.32.0/source/) | 0.32.0 | `MIT` |
| [no_std_io2](https://docs.rs/crate/no_std_io2/0.9.4/source/) | 0.9.4 | `Apache-2.0 OR MIT` |
| [num-conv](https://docs.rs/crate/num-conv/0.2.2/source/) | 0.2.2 | `MIT OR Apache-2.0` |
| [num-traits](https://docs.rs/crate/num-traits/0.2.19/source/) | 0.2.19 | `MIT OR Apache-2.0` |
| [objc2](https://docs.rs/crate/objc2/0.6.5/source/) | 0.6.5 | `MIT` |
| [objc2-core-foundation](https://docs.rs/crate/objc2-core-foundation/0.3.2/source/) | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` |
| [objc2-encode](https://docs.rs/crate/objc2-encode/4.1.0/source/) | 4.1.0 | `MIT` |
| [objc2-foundation](https://docs.rs/crate/objc2-foundation/0.3.2/source/) | 0.3.2 | `MIT` |
| [once_cell](https://docs.rs/crate/once_cell/1.21.4/source/) | 1.21.4 | `MIT OR Apache-2.0` |
| [pbkdf2](https://docs.rs/crate/pbkdf2/0.13.0/source/) | 0.13.0 | `MIT OR Apache-2.0` |
| [poly1305](https://docs.rs/crate/poly1305/0.9.1/source/) | 0.9.1 | `Apache-2.0 OR MIT` |
| [powerfmt](https://docs.rs/crate/powerfmt/0.2.1/source/) | 0.2.1 | `MIT OR Apache-2.0` |
| [ppmd-rust](https://docs.rs/crate/ppmd-rust/1.6.0/source/) | 1.6.0 | `CC0-1.0 OR MIT-0` |
| [rand](https://docs.rs/crate/rand/0.10.5/source/) | 0.10.5 | `MIT OR Apache-2.0` |
| [rand_core](https://docs.rs/crate/rand_core/0.10.1/source/) | 0.10.1 | `MIT OR Apache-2.0` |
| [rar-rs](https://docs.rs/crate/rar-rs/0.25.0/source/) | 0.25.0 | `BSD-2-Clause` |
| [rayon](https://docs.rs/crate/rayon/1.12.0/source/) | 1.12.0 | `MIT OR Apache-2.0` |
| [rayon-core](https://docs.rs/crate/rayon-core/1.13.0/source/) | 1.13.0 | `MIT OR Apache-2.0` |
| [rustix](https://docs.rs/crate/rustix/1.1.7/source/) | 1.1.7 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [salsa20](https://docs.rs/crate/salsa20/0.11.0/source/) | 0.11.0 | `MIT OR Apache-2.0` |
| [scrypt](https://docs.rs/crate/scrypt/0.12.0/source/) | 0.12.0 | `MIT OR Apache-2.0` |
| [sevenz-rust2](https://docs.rs/crate/sevenz-rust2/0.30.0/source/) | 0.30.0 | `Apache-2.0` |
| [sevenz-turbo](https://docs.rs/crate/sevenz-turbo/0.31.10/source/) | 0.31.10 | `Apache-2.0` |
| [sha1](https://docs.rs/crate/sha1/0.11.0/source/) | 0.11.0 | `MIT OR Apache-2.0` |
| [sha2](https://docs.rs/crate/sha2/0.11.3/source/) | 0.11.3 | `MIT OR Apache-2.0` |
| [sha3](https://docs.rs/crate/sha3/0.12.0/source/) | 0.12.0 | `MIT OR Apache-2.0` |
| [shake](https://docs.rs/crate/shake/0.1.0/source/) | 0.1.0 | `MIT OR Apache-2.0` |
| [signature](https://docs.rs/crate/signature/3.0.0/source/) | 3.0.0 | `Apache-2.0 OR MIT` |
| [simd-adler32](https://docs.rs/crate/simd-adler32/0.3.10/source/) | 0.3.10 | `MIT` |
| [sirocco](https://docs.rs/crate/sirocco/0.4.3/source/) | 0.4.3 | `MIT OR Apache-2.0` |
| [sponge-cursor](https://docs.rs/crate/sponge-cursor/0.1.0/source/) | 0.1.0 | `MIT OR Apache-2.0` |
| [subtle](https://docs.rs/crate/subtle/2.6.1/source/) | 2.6.1 | `BSD-3-Clause` |
| [tar](https://docs.rs/crate/tar/0.4.47/source/) | 0.4.47 | `MIT OR Apache-2.0` |
| [tempfile](https://docs.rs/crate/tempfile/3.27.0/source/) | 3.27.0 | `MIT OR Apache-2.0` |
| [time](https://docs.rs/crate/time/0.3.55/source/) | 0.3.55 | `MIT OR Apache-2.0` |
| [time-core](https://docs.rs/crate/time-core/0.1.9/source/) | 0.1.9 | `MIT OR Apache-2.0` |
| [tinyvec](https://docs.rs/crate/tinyvec/1.13.3/source/) | 1.13.3 | `Zlib OR Apache-2.0 OR MIT` |
| [turboshake](https://docs.rs/crate/turboshake/0.7.1/source/) | 0.7.1 | `MIT OR Apache-2.0` |
| [twox-hash](https://docs.rs/crate/twox-hash/2.1.5/source/) | 2.1.5 | `MIT` |
| [typed-path](https://docs.rs/crate/typed-path/0.13.0/source/) | 0.13.0 | `MIT OR Apache-2.0` |
| [typenum](https://docs.rs/crate/typenum/1.20.1/source/) | 1.20.1 | `MIT OR Apache-2.0` |
| [unicode-normalization](https://docs.rs/crate/unicode-normalization/0.1.26/source/) | 0.1.26 | `(MIT OR Apache-2.0) AND Unicode-3.0` |
| [universal-hash](https://docs.rs/crate/universal-hash/0.6.1/source/) | 0.6.1 | `MIT OR Apache-2.0` |
| [x-wing](https://docs.rs/crate/x-wing/0.1.1/source/) | 0.1.1 | `Apache-2.0 OR MIT` |
| [x25519-dalek](https://docs.rs/crate/x25519-dalek/3.0.0/source/) | 3.0.0 | `BSD-3-Clause` |
| [zeroize](https://docs.rs/crate/zeroize/1.9.2/source/) | 1.9.2 | `Apache-2.0 OR MIT` |
| [zflate](https://docs.rs/crate/zflate/1.2.0/source/) | 1.2.0 | `MIT` |
| [zip](https://docs.rs/crate/zip/9.10.1/source/) | 9.10.1 | `MIT` |
| [zlib-rs](https://docs.rs/crate/zlib-rs/0.6.10/source/) | 0.6.10 | `Zlib` |
| [zstandard](https://docs.rs/crate/zstandard/0.1.9/source/) | 0.1.9 | `MIT OR Apache-2.0` |

## Csak a fordításhoz szükséges csomagok és makrók (10)

| Csomag és forrás | Verzió | A csomag licencmezője |
| --- | --- | --- |
| [autocfg](https://docs.rs/crate/autocfg/1.5.2/source/) | 1.5.2 | `Apache-2.0 OR MIT` |
| [cfg_aliases](https://docs.rs/crate/cfg_aliases/0.2.2/source/) | 0.2.2 | `MIT` |
| [proc-macro2](https://docs.rs/crate/proc-macro2/1.0.113/source/) | 1.0.113 | `MIT OR Apache-2.0` |
| [quote](https://docs.rs/crate/quote/1.0.47/source/) | 1.0.47 | `MIT OR Apache-2.0` |
| [rustc_version](https://docs.rs/crate/rustc_version/0.4.1/source/) | 0.4.1 | `MIT OR Apache-2.0` |
| [rustversion](https://docs.rs/crate/rustversion/1.0.23/source/) | 1.0.23 | `MIT OR Apache-2.0` |
| [semver](https://docs.rs/crate/semver/1.0.28/source/) | 1.0.28 | `MIT OR Apache-2.0` |
| [syn](https://docs.rs/crate/syn/2.0.119/source/) | 2.0.119 | `MIT OR Apache-2.0` |
| [unicode-ident](https://docs.rs/crate/unicode-ident/1.0.27/source/) | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` |
| [zeroize_derive](https://docs.rs/crate/zeroize_derive/1.5.0/source/) | 1.5.0 | `Apache-2.0 OR MIT` |
