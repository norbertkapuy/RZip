<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/Images.xcassets/WelcomeIcon.imageset/Dark.png">
    <img src="assets/Images.xcassets/WelcomeIcon.imageset/Light.png" width="112" height="112" alt="RZip app icon">
  </picture>
  <h1>RZip</h1>
  <p>Create, split and extract archives in Finder. Your files stay on your Mac.</p>
  <p>
    <a href="https://github.com/norbertkapuy/RZip/releases/tag/v0.1.4"><img src="docs/badges/version.svg" alt="Release v0.1.4"></a>
    <img src="docs/badges/platform.svg" alt="macOS on Apple Silicon">
    <a href="LICENSE"><img src="docs/badges/license.svg" alt="Code licensed under Apache 2.0"></a>
  </p>
  <p><strong><a href="https://github.com/norbertkapuy/RZip/releases/download/v0.1.4/RZip-0.1.4-arm64.dmg">Download RZip for Mac · DMG</a></strong></p>
  <p><a href="#installation">Installation</a> · <a href="docs/usage.md">User guide</a> · <a href="#formats">Formats</a> · <a href="CHANGELOG.md">Changelog</a> · <a href="#build-and-run">Build from source</a></p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/welcome-dark.png">
    <img src="docs/screenshots/welcome-light.png" width="560" alt="RZip window with a drop area and buttons to create or open an archive">
  </picture>
</div>

RZip is a native macOS app with English and Hungarian menus. Drop a folder onto the Dock icon to compress it, or open an archive and choose which files to extract. The installed app works offline without Rust or an external archiver.

## Installation

Upgrading from 0.1.0 or earlier? Recheck your preferences and Finder services after installation. The app identifier changed in build 3.

1. On an **Apple Silicon Mac running macOS 12 or later**, download the [DMG](https://github.com/norbertkapuy/RZip/releases/download/v0.1.4/RZip-0.1.4-arm64.dmg). Compare the output of `shasum -a 256 RZip-0.1.4-arm64.dmg` in the download folder with [SHA256SUMS](https://github.com/norbertkapuy/RZip/releases/download/v0.1.4/SHA256SUMS).
2. Open the disk image, drag **RZip** to **Applications**, eject the image and open RZip from Applications.
3. RZip uses an ad hoc signature without Apple notarization. If macOS blocks an unidentified developer, check the source and checksum before using [System Settings → Privacy & Security → Open Anyway](https://support.apple.com/en-us/102445). Stop if macOS reports damage or malware.

If you have 0.1.3, choose **RZip → Check for Updates…** to move to the new update channel. For 0.1.2 or earlier, install the DMG manually. Use **Settings → Updates** for daily checks or installation on quit. Checks are manual by default.

## Right-click in Finder

Select files or folders and choose **Compress with RZip…** to review the format, name and destination. For a one-click archive, choose **RZip → Compress to ZIP** or **Compress to 7Z**. These shortcuts save beside the selection without a password. For sensitive files choose **RZip → Compress with Password…**.

Right-click one archive and choose **RZip → Extract Here** to put its contents alongside it, or **Extract to Folder…** to create a separate folder in a location you choose. Finder’s built-in **Compress** still uses macOS.

If the menu is missing, [enable the Finder extension](docs/usage.md#finder-shortcuts) or choose **Services → Compress with RZip…**.

## First archive

1. Press **⌘N** and select a folder, or right-click a selection in Finder and choose **Compress with RZip…**.
2. Choose ZIP, enter a name without the extension and check the destination. Click **Compress**.
3. Press **⌘O** and open the result. Expand **Contents** to select entries or use **Extract All** to extract everything into a new folder.

See the [user guide](docs/usage.md) for password protection, splitting, selective extraction and settings.

### Sending large files

Choose **multiple volumes** when one file must span several parts. Keep the entire set together and open the entry point below. Choose **independent archives** when recipients should be able to extract each package separately. In that mode each file must fit into one package after compression.

| Volume set | Open this file |
| --- | --- |
| ZIP | Final `.zip` |
| 7z | First `.7z.001` |
| RAR | First numbered `.part…rar` |

The minimum part size is 65,536 bytes. The interface uses decimal units (1 MB = 1,000,000 bytes).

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

Password-protected ZIP files can still expose filenames. RZip does not save archive passwords in preferences. See the [compatibility report](reports/kompatibilitas.md) for supported combinations and exceptions.

## Limits

- Use regular files and directories. Links, special files and conflicting paths are rejected. Extraction does not fully restore permissions, ownership or extended attributes. Use a dedicated backup tool for system and app restores.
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
    F[Finder Sync extension] --> B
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
