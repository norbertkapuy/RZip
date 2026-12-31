# RZip changelog

## 0.1.6 · Adaptive compression · Build 8

- ZIP selects a Deflate encoder by content. The streaming path remains available for encrypted entries and ZIP64.
- 7z Balanced adapts to repeated files, numeric records and structured binary data. RAR5 can share a dictionary across similar files and handles empty entries more reliably.
- Gzip can compress in parallel while producing a single member. Zstandard keeps shared history for repeated data and can process independent frames in parallel.
- XZ Balanced chooses a block size based on the input. Bzip2 supports parallel compression and extraction. These improvements also apply to compressed TAR files.
- The relink kit now includes both the CAB and Bzip2 libraries.

[Measurements and limitations](reports/v0.1.6/README.md) · [Installation](README.md#installation)

## 0.1.5 · Archive performance · Build 7

- **ZIP** extracts eligible Deflate entries with a faster Rust decoder. On large entries, decoding can overlap with checksum verification and writing.
- **7z** groups compatible text files in Balanced mode for better compression and speeds up extraction of selected single-block LZMA2 archives.
- **RAR5** samples files before compression, avoids unnecessary filters on text and reuses a buffer for stored data.
- **TAR** reduces buffering when writing uncompressed archives.

[Benchmark tables](README.md#performance-on-apple-silicon) · [Test conditions and raw results](reports/v0.1.5/README.md) · [Installation](README.md#installation)

## 0.1.4 · First official release · Build 6

RZip brings offline file compression and extraction to Apple Silicon Macs running macOS 12 or later.

- Create ZIP, 7z, RAR5 and TAR archives from files and folders. Choose Fast, Balanced or Strong compression where supported.
- Use [Finder shortcuts](docs/usage.md#finder-shortcuts) to create a ZIP or 7z in one click, or drag files onto the RZip window or Dock icon.
- Protect ZIP, 7z and RAR archives with a password. Encrypted 7z and RAR5 archives also hide filenames.
- Split large files across multiple volumes or create independent archives that open separately.
- Browse an archive and extract selected files and folders or unpack everything.
- Choose English or Hungarian and save your preferred format, compression level and split settings.
- Check for signed updates manually or enable daily checks and installation on quit.

[Installation](README.md#installation) · [Supported formats](README.md#formats) · [User guide](docs/usage.md)
