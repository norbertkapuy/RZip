# Building and testing RZip

[Hungarian guide](fejlesztes.md) · [User guide](usage.md) · [Publication checklist](PUBLICATION.md)

## Finder integration

[FinderSync.swift](../finder/FinderSync.swift) builds as a sandboxed Finder Sync extension. [scripts/finder.sh](../scripts/finder.sh) copies the host version and minimum OS into its property list and signs the extension before the host is signed. The extension registers the root directory for contextual menus. It reads the selection when a command is invoked.

The extension opens a UUID-named `.rziprequest` with the containing app. The request holds the command and absolute paths as NUL-separated UTF-8 fields. [incoming.rs](../crates/desktop/src/incoming.rs) checks the container path, regular file type and 16 MiB limit, removes the request after reading and validates the fields. An interrupted launch can leave a request in the extension’s temporary directory. Passwords stay in the app. **Extract Here** stages all entries and publishes top-level items with exclusive renames.

After installation, run `pluginkit -m -A -D -v -i io.github.norbertkapuy.RZip.Finder` and check that the active copy is inside Applications. Exercise the [Finder shortcuts](usage.md#finder-shortcuts) separately from the Services command.

## Environment

Use an Apple Silicon Mac with full Xcode 26 or later, Python 3, Rust 1.101.0, rustfmt and Clippy. The reference machine runs macOS 27.3 and Xcode 27.3 on an M3 Max with 16 CPU cores and 48 GiB of RAM. The build targets macOS 12. The minimum target has not been tested on hardware running that release.

Start at the repository root with Cargo on PATH. Only use `source scripts/env.sh` if you have the project-local Rust installation under .tools. Fetch locked dependencies once, or follow the [offline instructions](CAB.md). Leave RUSTFLAGS and CARGO_ENCODED_RUSTFLAGS unset.

```sh
cargo fetch --locked
./scripts/test.sh
./scripts/build.sh
./scripts/verify.sh
```

The build compiles the desktop executable, regenerates the licence inventory from Cargo receipts, runs actool, packages the light and dark icons, bundles localized resources and signs locally. It remaps build paths and checks the executable for local prefixes. Close RZip before replacing dist/RZip.app. A previous matching bundle moves to target/previous.*/previous-bundle. Move legacy bundles with a different identifier aside yourself. No signing key is needed. The installed app uses system frameworks and does not launch external archivers.

## Execution and output

AppKit handles windows, password prompts, [Finder services](https://developer.apple.com/documentation/bundleresources/information-property-list/nsservices) and incoming URLs on the main thread. The engine enumerates inputs, chooses formats and stages work on the destination volume. zipbase handles paths, sizes, cancellation and output creation.

- zipformat supports ZIP64, AES through the zip library and [standard split ZIP](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT). Byte-split .zip.001 input uses a separate reader.
- sevenformat implements adaptive storage, solid blocks and seekable numbered [7z](https://www.7-zip.org/7z.html) volumes.
- rarformat handles [RAR5](https://www.rarlab.com/technote.htm) creation, reading, header protection, volumes and streaming large stored entries.
- tarformat and extraformat cover TAR streams and additional formats listed in the [format matrix](../README.md#formats).

The engine checks destination names and uses RENAME_EXCL to avoid replacement. The volume set is committed one file at a time. On failure it checks identities before attempting rollback. A crash or power loss can leave a partial set.

## Extended verification

The default suite checks formatting, Clippy and active release tests. Install 7zz, xz and zstd. System utilities include zip, bsdtar, xar, gzip and bzip2. The desktop application_roundtrip test covers 12 writable formats including password errors and split ZIP, 7z and RAR. Test Finder and the GUI separately.

Run `./scripts/test.sh --full` with several GiB free, a JDK, the [pinned Zip4j JAR](../crates/zipformat/tests/interop.rs), the [reference 7zz and Junrar fixtures](../reports/rar/README.md) and ms-cabinet 0.1.5 test fixtures. See [test.sh](../scripts/test.sh) for paths and environment overrides. These tools are excluded from the app.

On the reference machine, the following commands overwrite the performance reports with new synthetic measurements, check the generated fixtures twice, exercise permission denial in a temporary directory and cancel three ZIP jobs. The final comparison includes the example executable hash, toolchain, hardware, driver and source hashes. A regular bundle check does not require the measurement host.

```sh
(source scripts/release-env.sh && python3 scripts/benchmark.py --threads 8 --repeats 3 --extended --baseline)
python3 -B scripts/check_samples.py
./scripts/verify.sh --benchmark
```

## Dependencies and licences

The [generated inventory](LICENCES.md) links to the sources of 119 normal and 10 build-only packages for aarch64-apple-darwin. Its feature and package tables follow the [original notices](licences/THIRD_PARTY.txt). Run `python3 scripts/licences.py --check --artifacts target/build.jsonl` after building. The script compares compiler output, Cargo metadata and dependency trees. It inspects native file extensions, linker requests and otool output. It cannot prove the origin of every instruction. See [distribution review](PUBLICATION.md) for RAR and [CAB and Bzip2](CAB.md) for library relinking. Apple SDK and toolchain terms apply separately.
