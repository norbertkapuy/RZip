<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/Images.xcassets/WelcomeIcon.imageset/Dark.png">
    <img src="assets/Images.xcassets/WelcomeIcon.imageset/Light.png" width="112" height="112" alt="RZip app icon">
  </picture>
  <h1>RZip</h1>
  <p><strong>Fast ZIP compression for macOS, built in Rust</strong><br><a href="#zip-performance-on-apple-silicon">128 MiB in 292 ms</a> on an M3 Max in our 64-file ZIP test.</p>
  <p>
    <a href="https://github.com/norbertkapuy/RZip/releases/tag/v0.1.4"><img src="docs/badges/version.svg" alt="Release v0.1.4"></a>
    <img src="docs/badges/platform.svg" alt="macOS on Apple Silicon">
    <a href="LICENSE"><img src="docs/badges/license.svg" alt="Code licensed under Apache 2.0"></a>
  </p>
  <p><strong><a href="https://github.com/norbertkapuy/RZip/releases/download/v0.1.4/RZip-0.1.4-arm64.dmg">Download RZip for Mac · DMG</a></strong></p>
  <p><a href="#zip-performance-on-apple-silicon">Benchmarks</a> · <a href="#installation">Installation</a> · <a href="docs/usage.md">User guide</a> · <a href="#formats">Formats</a> · <a href="CHANGELOG.md">Changelog</a> · <a href="#build-and-run">Build from source</a></p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/welcome-dark.png">
    <img src="docs/screenshots/welcome-light.png" width="560" alt="RZip window with a drop area and buttons to create or open an archive">
  </picture>
</div>

Create ZIP, 7z and RAR archives directly from Finder. Drop a folder onto the Dock icon or open an archive to extract just the files you need. All archive operations run locally on your Mac.

## ZIP performance on Apple Silicon

**RZip took 292 ms to compress 128 MiB across 64 files** on an M3 Max. That’s 44% less time than 7-Zip and 89.5% less than Apple’s `ditto`. The resulting ZIP was 2.6% larger than 7-Zip’s.

| Tool | Create ZIP | ZIP size | Extract shared ZIP |
| --- | ---: | ---: | ---: |
| **RZip 0.1.4** | 292 ms | 81.38 MiB | 186 ms |
| 7-Zip 26.06 | 522 ms | 79.35 MiB | 238 ms |
| Apple ditto | 2,779 ms | 80.52 MiB | 133 ms |
| Apple Archive Utility | 3,528 ms | 80.52 MiB | 824 ms |

These are medians of eight runs on macOS 27.3 using synthetic sensor records and random bytes. Archive Utility took 12.1× as long to create the ZIP, including app launch and shutdown. We timed RZip’s Rust engine, 7-Zip and ditto from the command line. All four extracted the same ZIP, with ditto finishing first on this input.

RZip’s [ZIP writer](crates/zipformat/src/lib.rs) uses Rayon and zlib-rs to compress eligible files concurrently, then writes them in order. A single large file takes a different path. See the [full benchmark](reports/mac-zip.md) for all four workloads, file integrity checks, raw timings and reproduction steps.

## Compress files and folders

1. Select files or folders in Finder, right-click and choose **Compress with RZip…**. In RZip, press **⌘N** to start a new archive.
2. Choose a format, enter a name without the extension and check where the archive will be saved.
3. Expand **More Options** to choose a compression level. Use **Fast** when time matters, **Strong** to prioritize a smaller file or **Balanced** for everyday use.
4. Click **Compress**, then **Show in Finder** to locate the archive.

For a quick ZIP or 7z, right-click the selection and choose **RZip → Compress to ZIP** or **Compress to 7Z**. RZip saves a single archive beside the first selected item using your preferred compression level, without a password.

### Protect files and filenames

Choose **RZip → Compress with Password…** in Finder. Choose ZIP, 7z or RAR and enter the password twice. If the filenames are sensitive too, choose **7z** or **RAR**. RZip encrypts the file list in both formats. A password-protected ZIP can still reveal filenames.

### Split a large archive

Turn on **Split archive** for ZIP, 7z or RAR and set a part size. For example, if an upload limit is 100 MB per file, choose **100 MB** and pick the mode that fits what you’re sending.

- **Multiple volumes** can spread one large file across several parts. Send every part together. To extract the archive, keep all parts in one folder and open the file listed below.
- Choose **Independent archives** to create separate packages such as `Photos_001.zip` and `Photos_002.zip`. Recipients can open each package separately. Every file must fit in one package after compression.

| Volume set | Open this file |
| --- | --- |
| ZIP | Final `.zip` |
| 7z | First `.7z.001` |
| RAR | First numbered `.part…rar` |

## Extract files

Open an archive with **⌘O** or choose **Open With → RZip** in Finder. Expand **Contents**, check the files or folders you want and click **Extract Selected**. RZip keeps their folder structure. Choose **Extract All** for the entire archive.

To unpack everything directly from Finder, right-click the archive and choose **RZip → Extract Here** to place the contents beside it, or **Extract to Folder…** to create a new folder in a location you choose.

If the [Finder shortcuts](docs/usage.md#finder-shortcuts) are missing, enable the RZip extension or use **Services → Compress with RZip…**. Finder’s built-in **Compress** command still uses macOS.

## Installation

**RZip 0.1.4 is the first official release.** It requires an Apple Silicon Mac running macOS 12 or later.

1. Download the [RZip 0.1.4 disk image](https://github.com/norbertkapuy/RZip/releases/download/v0.1.4/RZip-0.1.4-arm64.dmg).
2. In Terminal, run `shasum -a 256 RZip-0.1.4-arm64.dmg` in the download folder. Compare the result with the DMG entry in [SHA256SUMS](https://github.com/norbertkapuy/RZip/releases/download/v0.1.4/SHA256SUMS). Continue only if they match.
3. Open the disk image, drag **RZip** to **Applications**, then eject the disk image.
4. Open **RZip** from **Applications**. You can now drop files onto the window or [set up Finder shortcuts](docs/usage.md#finder-shortcuts).

RZip is signed ad hoc and has no Apple notarization. If macOS blocks the first launch because it cannot verify the developer, confirm that you trust the source and have verified the checksum before using [System Settings → Privacy & Security → Open Anyway](https://support.apple.com/en-us/102445). Stop if macOS reports damage or malware.

### Check for updates

Choose **RZip → Check for Updates…** to look for new versions. Checks are manual by default. In **Settings → Updates**, you can enable daily checks or install updates when you quit RZip.

## Settings

English is the default language. Choose **RZip → Settings…** (⌘,) to switch to Hungarian or set the default format, compression level, split mode and part size. Select **Save** to change the interface language immediately. Archive defaults take effect when you start a new archive.

## Formats

| Family | Create | Extract | Password support |
| --- | --- | --- | --- |
| ZIP / ZIP64 | Yes | Yes | AES-256 write, AES and legacy ZipCrypto read |
| 7z | Yes | Yes | Yes, including encrypted file lists |
| RAR | RAR5 | RAR4 and RAR5, with limitations | Yes, including RAR5 header encryption |
| TAR, TAR.GZ / TGZ, TAR.BZ2, TAR.XZ, TAR.ZST | Yes | Yes | No |
| GZ, BZ2, XZ, ZST | Single file | Yes | No |
| ISO 9660, CAB, CPIO, XAR | No | Yes | No |

RZip does not save archive passwords in preferences. See the [compatibility report](reports/kompatibilitas.md) for supported combinations and exceptions.

## Limits

- Use regular files and directories. Links, special files and conflicting paths are rejected. Extraction does not fully restore permissions, ownership or extended attributes. Use a dedicated backup tool for system and app restores.
- The minimum part size is 65,536 bytes. Part sizes use decimal units (1 MB = 1,000,000 bytes).
- Split ZIP creation may need roughly twice the archive size in temporary storage. A set supports up to 65,535 volumes. A forced shutdown can leave a partial set because volumes are moved individually.
- Resource limits apply to archive indexes, decoders and buffered entries. See the [limits guide](docs/usage.md), [ZIP notes](reports/ZIP.md) and [RAR notes](reports/rar/README.md).

## Build and run

For CAB modifications use the [relink guide](docs/CAB.md). The first build fetches the pinned Sparkle distribution. The commands below build this checkout.

Use an Apple Silicon Mac with Xcode 26 or newer (including actool and swiftc), Python 3 and Rust installed through [rustup](https://rust-lang.org/tools/install/). Use Rust 1.101.0. Cargo downloads dependencies on the first build.

```sh
git clone https://github.com/norbertkapuy/RZip.git
cd RZip
rustup toolchain install 1.101.0 --component rustfmt --component clippy
export RUSTUP_TOOLCHAIN=1.101.0
./scripts/build.sh
open dist/RZip.app
```

The build compiles the Swift Finder extension, uses Cargo.lock, generates the icon and dependency notices, signs the bundle ad hoc and checks its architecture and linked libraries. Close the app before rebuilding. The script moves an existing RZip bundle to a backup directory under target/.

The build targets macOS 12 or later. Testing on macOS 27.3 does not establish compatibility with every earlier version. See the [developer guide](docs/development.md) and [distribution review](docs/PUBLICATION.md).

## Architecture

```mermaid
flowchart TD
    A[Finder, Dock and AppKit] --> B[desktop]
    S[Finder Sync extension] --> B
    B --> C[engine]
    C --> D[zipformat]
    C --> E[sevenformat]
    C --> F[rarformat]
    C --> G[tarformat]
    C --> H[extraformat]
    C --> I[zipbase]
```

[Finder Sync](finder/FinderSync.swift) sends the selected paths and command to RZip. [desktop](crates/desktop) handles native windows, Finder services and password prompts. [engine](crates/engine) walks input trees, selects a format and stages results on the destination volume. The format crates implement the archive operations. [zipbase](crates/zipbase) supplies shared path, size and cancellation checks.

## Contributing and support

This repository contains source snapshots maintained by the author. External pull requests are closed. See the [maintenance policy](CONTRIBUTING.md). Follow [SECURITY.md](SECURITY.md) for sensitive reports.

## Licensing

Original RZip code, build scripts and original documentation are licensed under the [Apache License 2.0](LICENSE). The icon and artwork are excluded. See [NOTICE](NOTICE).

**CAB decoding uses the statically linked ms-compress library under GNU LGPL 2.1.** See the [license text](docs/licences/ms-compress/src/LICENSE-LGPL-2.1) and [source and relinking guide](docs/CAB.md). Each binary distribution must include equivalent access to the matching CAB relink archive. In the macOS app choose **RZip → Licenses and Source Code…** to locate the notices and rebuild instructions.

Third-party components retain their own terms. See the [dependency inventory](docs/LICENCES.md), [third-party notices](docs/licences/THIRD_PARTY.txt) and [icon provenance](assets/ImageGen.md). Review the [publication checklist](docs/PUBLICATION.md) before distributing a build.
