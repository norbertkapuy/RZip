<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/Images.xcassets/WelcomeIcon.imageset/Dark.png">
    <img src="assets/Images.xcassets/WelcomeIcon.imageset/Light.png" width="112" height="112" alt="RZip app icon">
  </picture>
  <h1>RZip</h1>
  <p><strong>Fast file compression for macOS, built in Rust</strong><br><a href="#performance-on-apple-silicon">128 MiB in 165 ms</a> on an M3 Max in our 64-file ZIP test.</p>
  <p>
    <a href="https://github.com/norbertkapuy/RZip/releases/tag/v0.1.6"><img src="docs/badges/version.svg" alt="Release v0.1.6"></a>
    <img src="docs/badges/platform.svg" alt="macOS on Apple Silicon">
    <a href="LICENSE"><img src="docs/badges/license.svg" alt="Code licensed under Apache 2.0"></a>
  </p>
  <p><strong><a href="https://github.com/norbertkapuy/RZip/releases/download/v0.1.6/RZip-0.1.6-arm64.dmg">Download RZip for Mac · DMG</a></strong></p>
  <p><a href="#performance-on-apple-silicon">Benchmarks</a> · <a href="#installation">Installation</a> · <a href="docs/usage.md">User guide</a> · <a href="#formats">Formats</a> · <a href="CHANGELOG.md">Changelog</a> · <a href="#build-and-run">Build from source</a></p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/welcome-dark.png">
    <img src="docs/screenshots/welcome-light.png" width="560" alt="RZip window with a drop area and buttons to create or open an archive">
  </picture>
</div>

Create ZIP, 7z and RAR archives directly from Finder. Drop a folder onto the Dock icon or open an archive to extract just the files you need. All archive operations run locally on your Mac.

## Performance on Apple Silicon

### ZIP · RZip, Keka and BetterZip

RZip 0.1.6 chooses a Deflate encoder based on file content. Encrypted entries and ZIP64 archives still support streaming.

We tested the RZip 0.1.6 Rust engine in Balanced mode on an M3 Max running macOS 27.3. Each row shows the median of six timed runs after a warm-up. All three tools extracted the same ZIP for each input.

| Input | Tool | Create (ms) | ZIP (MiB) | Extract (ms) |
| --- | --- | ---: | ---: | ---: |
| 64 mixed files · 128 MiB | **RZip 0.1.6** | 164.9 | 80.01 | 51.8 |
| 64 mixed files · 128 MiB | Keka 1.6.8 CLI | 526.3 | 79.35 | 246.1 |
| 64 mixed files · 128 MiB | BetterZip 6.2.1 · 7za | 491.5 | 79.35 | 195.9 |
| 512 text files · 8 MiB | **RZip 0.1.6** | 25.0 | 2.15 | 77.1 |
| 512 text files · 8 MiB | Keka 1.6.8 CLI | 96.6 | 2.25 | 134.7 |
| 512 text files · 8 MiB | BetterZip 6.2.1 · 7za | 64.9 | 2.25 | 94.3 |

The timer includes process startup and file I/O. Keka ran through its CLI. BetterZip used its bundled 7za helper. We checked the restored contents after every run. Results vary with the hardware, input and compression settings.

### 7z and RAR5 · eight versions of a binary file

If you keep several versions of a file, **7z Balanced** and **RAR5 Strong** can compress the data they share. In this test, both produced archives about 87% smaller than before. Creation was faster, but extraction took longer.

| Mode | Archive (MB) | Create (ms) | Extract (ms) |
| --- | ---: | ---: | ---: |
| 7z Balanced | 16.78 → 2.12 | 8.70 → 7.12 | 6.70 → 13.37 |
| RAR5 Strong | 16.78 → 2.16 | 192.97 → 87.60 | 7.82 → 24.50 |

Each arrow compares the development builds immediately before and after that format’s optimization for 0.1.6. Results depend on how much the files have in common. If you often extract individual files from a RAR archive, try **Balanced** instead of **Strong**.

### XZ, Bzip2, Gzip and Zstandard · 16 MiB of mixed data

Gzip can now compress in parallel while writing a single gzip member. Zstandard can reuse earlier data when patterns repeat and decode independent frames in parallel. XZ Balanced adjusts block size to the input. Bzip2 can use multiple cores for both compression and extraction. These changes also apply to compressed TAR archives.

We measured these formats during development of 0.1.6. Each cell gives the median of five runs in milliseconds. Lower is faster.

| Format | RZip create | Keka create | BetterZip create | RZip extract | Keka extract | BetterZip extract |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| XZ | 227.41 | 2,771.18 | 1,999.35 | 27.12 | 82.93 | 43.43 |
| TAR.XZ | 225.44 | 2,829.05 | 2,071.84 | 24.41 | 116.70 | 56.47 |
| BZ2 | 98.80 | 124.29 | 92.29 | 47.82 | 504.17 | 369.71 |
| TAR.BZ2 | 122.41 | 165.97 | 99.80 | 45.03 | 549.56 | 389.72 |
| GZ | 22.37 | 79.54 | 669.48 | 8.87 | 47.21 | 29.37 |
| TAR.GZ | 23.74 | 132.22 | 694.23 | 9.30 | 84.69 | 44.51 |
| ZST | 15.44 | 56.73 | 21.78 | 11.86 | 44.98 | 12.79 |
| TAR.ZST | 16.50 | 100.53 | 36.74 | 10.66 | 79.85 | 31.06 |

On this input, BetterZip’s helpers created BZ2 and TAR.BZ2 faster. The RZip engine extracted all eight formats faster. For compressed TAR, the external commands used an intermediate TAR file and two launches. RZip streamed the TAR data in one process. For TAR.ZST, RZip wrote 10.83 MB versus 9.62 MB for Keka and 9.61 MB for BetterZip.

[Methods, sizes and raw data](reports/v0.1.6/README.md) · [ZIP and 7z controls](reports/perf.md) · [Previous measurements](reports/v0.1.5/README.md)

<details>
<summary>RZip 0.1.5 results, including the Apple and 7-Zip comparisons</summary>

### ZIP · RZip vs Keka, BetterZip, 7-Zip and Apple

| Input | Tool | Create (ms) | ZIP (MiB) | Extract (ms) |
| --- | --- | ---: | ---: | ---: |
| 64 mixed files · 128 MiB | **RZip 0.1.5** | 240.2 | 81.38 | 52.4 |
| 64 mixed files · 128 MiB | Keka 1.6.8 CLI | 499.4 | 79.35 | 239.0 |
| 64 mixed files · 128 MiB | BetterZip 6.2.1 · 7za | 437.4 | 79.35 | 193.0 |
| 64 mixed files · 128 MiB | **RZip 0.1.5** (Apple / 7-Zip test) | 239.4 | 81.38 | 49.9 |
| 64 mixed files · 128 MiB | 7-Zip 26.06 | 445.7 | 79.35 | 202.9 |
| 64 mixed files · 128 MiB | Apple ditto | 2,536.8 | 80.52 | 78.0 |
| 64 mixed files · 128 MiB | Apple Archive Utility | 3,258.2 | 80.52 | 754.2 |
| 512 text files · 8 MiB | **RZip 0.1.5** | 25.5 | 2.37 | 90.7 |
| 512 text files · 8 MiB | Keka 1.6.8 CLI | 89.8 | 2.25 | 128.3 |
| 512 text files · 8 MiB | BetterZip 6.2.1 · 7za | 58.2 | 2.25 | 103.5 |
| 512 text files · 8 MiB | **RZip 0.1.5** (Apple / 7-Zip test) | 22.5 | 2.37 | 74.2 |
| 512 text files · 8 MiB | 7-Zip 26.06 | 56.6 | 2.25 | 95.9 |
| 512 text files · 8 MiB | Apple ditto | 299.8 | 2.46 | 153.3 |
| 512 text files · 8 MiB | Apple Archive Utility | 800.7 | 2.49 | 690.5 |

The mixed folder pairs sensor records with random data in each file. The small files are 16 KiB each. For each input, the first three rows compare RZip with Keka’s CLI and BetterZip’s bundled 7za over six runs. The next four rows show the original four-run comparison with 7-Zip and Apple. We measured RZip in both sessions. Only Archive Utility includes a full desktop launch and shutdown.

### 7z · compression against Keka and extraction against BetterZip’s 7za

RZip produced a slightly smaller archive on all four inputs. It extracted Keka’s archives faster than BetterZip’s bundled 7za in **46 of 48 runs**. The size difference was just 215 bytes on the distinct CSVs.

| Input | RZip create (ms) | Keka create (ms) | RZip bytes | Keka bytes | RZip extract (ms) | BetterZip 7za extract (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mixed files · 16 MiB | **140.4** | 1,390.3 | **8,531,647** | 8,538,517 | **26.48** | 28.23 |
| Repeated text · 16 MiB | **155.9** | 2,352.4 | **144,178** | 145,792 | **21.05** | 24.74 |
| Random bytes · 16 MiB | **9.5** | 640.1 | **16,777,665** | 16,778,609 | **10.49** | 13.75 |
| Distinct CSVs · 4 MiB | **555.6** | 663.2 | **605,849** | 606,064 | **32.90** | 34.47 |

Keka 1.6.8 ran its 7zz command at level 5. We called 7za 26.05 from BetterZip 6.2.1 directly. Each input had three creation runs and twelve extraction runs per tool. RZip groups eligible text files into a shared compression block. This saved space on the distinct CSVs but took more time than our earlier development build.

### RAR5 and TAR · time saved when packing 16 MiB

| Format | Data | RZip create (ms) | Earlier build (ms) | Time saved | RZip extract (ms) | Keka extract (ms) | BetterZip GNU tar (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| RAR5 | Mixed files | **387.29** | 553.26 | 30.0% | **35.84** | 60.25 | — |
| RAR5 | Repeated text | **723.12** | 1,048.70 | 31.0% | **63.22** | 76.13 | — |
| RAR5 | Random bytes | **22.25** | 170.30 | 86.9% | **9.34** | 44.49 | — |
| TAR | Mixed files | **7.65** | 8.38 | 8.8% | **8.38** | 40.70 | 15.53 |
| TAR | Repeated text | **7.70** | 8.30 | 7.2% | **8.62** | 40.21 | 19.74 |
| TAR | Random bytes | **8.74** | 9.51 | 8.0% | **8.68** | 40.61 | 19.63 |

The earlier build is an internal baseline from before the RAR and TAR changes. RZip can skip compression for data that appears incompressible. Plain TAR groups files without compressing them. Each row uses four runs. Keka’s CLI includes launcher overhead. We ran BetterZip’s GNU tar helper directly. A dash means no comparable measurement.

[0.1.5 methodology and raw data](reports/v0.1.5/README.md)

</details>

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

**RZip 0.1.6** requires an Apple Silicon Mac running macOS 12 or later.

1. Download the [RZip 0.1.6 disk image](https://github.com/norbertkapuy/RZip/releases/download/v0.1.6/RZip-0.1.6-arm64.dmg).
2. In Terminal, run `shasum -a 256 RZip-0.1.6-arm64.dmg` in the download folder. Compare the result with the DMG entry in [SHA256SUMS](https://github.com/norbertkapuy/RZip/releases/download/v0.1.6/SHA256SUMS). Continue only if they match.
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

For CAB and Bzip2 library modifications use the [relink guide](docs/CAB.md). The first build fetches the pinned Sparkle distribution. The commands below build this checkout.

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

CAB decoding uses ms-compress under GNU LGPL 2.1. Bzip2 uses bzip2-turbo under [GNU LGPL 2.1 or later](docs/licences/bzip2-turbo/COPYING) with MIT adapters. Both libraries are statically linked. See the [license text](docs/licences/ms-compress/src/LICENSE-LGPL-2.1) and [source and relinking guide](docs/CAB.md). Each binary distribution must include equivalent access to the matching relink archive for both libraries. In the macOS app choose **RZip → Licenses and Source Code…** to locate the notices and rebuild instructions.

Third-party components retain their own terms. See the [dependency inventory](docs/LICENCES.md), [third-party notices](docs/licences/THIRD_PARTY.txt) and [icon provenance](assets/ImageGen.md). Review the [publication checklist](docs/PUBLICATION.md) before distributing a build.
