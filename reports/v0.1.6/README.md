# RZip 0.1.6 · Benchmark results

## Release build

We ran the [ZIP comparison](../../scripts/zip_helpers.py) on an Apple M3 Max with 16 CPU cores, 48 GiB RAM and macOS 27.3 (26C62). The release-mode Rust harness used Balanced compression without passwords or volume splitting. The [full test run](../release-tests.log) passed 132 tests. The ZIP comparison covered 72 timed operations plus 12 warm-ups. Tool order rotated between rounds. Each extractor received the same Python-generated ZIP for its input. Apple ditto independently extracted each newly created archive outside the timer. We compared paths, sizes and SHA-256 digests.

| Input | Tool | Create (ms) | ZIP (MiB) | Extract (ms) |
| --- | --- | ---: | ---: | ---: |
| 64 mixed files · 128 MiB | **RZip 0.1.6** | 164.9 | 80.01 | 51.8 |
| 64 mixed files · 128 MiB | Keka 1.6.8 CLI | 526.3 | 79.35 | 246.1 |
| 64 mixed files · 128 MiB | BetterZip 6.2.1 · 7za | 491.5 | 79.35 | 195.9 |
| 512 text files · 8 MiB | **RZip 0.1.6** | 25.0 | 2.15 | 77.1 |
| 512 text files · 8 MiB | Keka 1.6.8 CLI | 96.6 | 2.25 | 134.7 |
| 512 text files · 8 MiB | BetterZip 6.2.1 · 7za | 64.9 | 2.25 | 94.3 |

[Raw ZIP results](zip-helpers.jsonl) · [Extended ZIP and 7z comparison](../perf.md) · [Build and test guide](../../docs/development.md)

The engine harness SHA-256 is `09d5b8304274a391d4661c8ad418fb649424e8aada45f04eebc23953ac8291bc`. The [benchmark metadata](../perf.json) records the source, compiler, host and reference-tool identifiers. These measurements include command startup and file I/O. They exclude GUI interactions. The other tables below come from earlier development builds on the same Mac.

## Development measurements

- [7z](../adaptive-7z.jsonl) · [driver](../../scripts/compare_adaptive.py). Balanced compression reduced size on seven of eleven inputs. Eight similar binary files took longer to extract, from 6.70 to 13.37 ms.
- [ZIP and RAR5](../adaptive-zip-rar.jsonl) · [additional small ZIP runs](../adaptive-zip-small.jsonl) · [driver](../../scripts/compare_zip_rar.py). The development changes produced 17 smaller and 14 equal-sized archives across the 31 comparisons. RAR5 Strong reduced eight similar binary files from 16.78 MB to 2.16 MB. Extracting them took 24.50 ms instead of 7.82 ms.
- [Gzip and Zstandard](../adaptive-streams.jsonl) · [XZ and Bzip2](../xz-bzip2.jsonl) · [driver](../../scripts/compare_streams.py). Each series has 480 timed operations and 96 warm-ups, including the preceding development build. Round zero is excluded from medians. The baselines are local binaries from just before each change. These are separate comparisons, not a single head-to-head run against 0.1.5.

### Compressed streams and TAR

Each sample contains 16 MiB. TAR inputs have sixteen 1 MiB files. Standalone inputs concatenate their contents in filename order. The mixed sample alternates identical sensor records with distinct pseudorandom blocks. The text sample repeats one block sixteen times. Each tool extracted a common archive for each input and format. Reference decoders verified the created archives. Every operation passed the content checks.

The following tables give median times in milliseconds after one warm-up and five timed runs. Keka 1.6.8 ran through its CLI using pigz, zstd, xz, pbzip2 and bsdtar. BetterZip 6.2.1 used its bundled 7za, zstd, xz, pbzip2 and GNU tar directly. External TAR jobs included two commands and an intermediate file. RZip used one process. Launch costs matter most on short jobs. Different block sizes, search strategies and compression levels affect both size and speed.

#### Mixed files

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

| Format | RZip bytes | Keka bytes | BetterZip bytes |
| --- | ---: | ---: | ---: |
| XZ | 8,536,976 | 8,541,280 | 8,541,280 |
| TAR.XZ | 8,543,100 | 8,543,332 | 8,541,536 |
| BZ2 | 9,962,921 | 9,963,889 | 9,963,889 |
| TAR.BZ2 | 9,964,852 | 9,946,855 | 9,943,379 |
| GZ | 10,583,423 | 10,538,754 | 10,386,403 |
| TAR.GZ | 10,588,024 | 10,549,357 | 10,354,069 |
| ZST | 10,821,958 | 10,828,148 | 10,828,148 |
| TAR.ZST | 10,830,855 | 9,617,214 | 9,610,564 |

#### Repeated text

| Format | RZip create | Keka create | BetterZip create | RZip extract | Keka extract | BetterZip extract |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| XZ | 130.25 | 2,896.17 | 2,225.01 | 20.20 | 78.04 | 38.30 |
| TAR.XZ | 133.71 | 2,952.50 | 2,211.48 | 21.84 | 117.55 | 54.84 |
| BZ2 | 66.32 | 107.02 | 70.77 | 32.85 | 312.23 | 220.82 |
| TAR.BZ2 | 81.05 | 153.51 | 85.79 | 32.16 | 353.09 | 233.70 |
| GZ | 21.58 | 90.84 | 1,067.78 | 10.98 | 49.41 | 45.23 |
| TAR.GZ | 22.94 | 136.33 | 1,081.21 | 10.99 | 86.18 | 60.84 |
| ZST | 13.34 | 40.96 | 9.95 | 9.07 | 38.11 | 7.47 |
| TAR.ZST | 14.40 | 85.50 | 24.72 | 10.89 | 76.04 | 22.42 |

| Format | RZip bytes | Keka bytes | BetterZip bytes |
| --- | ---: | ---: | ---: |
| XZ | 143,760 | 146,636 | 146,636 |
| TAR.XZ | 149,428 | 146,344 | 146,028 |
| BZ2 | 2,942,563 | 2,959,640 | 2,959,640 |
| TAR.BZ2 | 2,943,774 | 2,970,045 | 2,960,561 |
| GZ | 4,386,959 | 4,287,611 | 3,846,442 |
| TAR.GZ | 4,387,104 | 4,296,119 | 3,838,227 |
| ZST | 304,067 | 531,580 | 531,580 |
| TAR.ZST | 304,355 | 540,988 | 534,902 |

#### Pseudorandom bytes

| Format | RZip create | Keka create | BetterZip create | RZip extract | Keka extract | BetterZip extract |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| XZ | 53.90 | 3,402.58 | 2,432.24 | 9.35 | 56.02 | 23.64 |
| TAR.XZ | 59.00 | 3,466.64 | 2,506.59 | 13.25 | 102.26 | 43.72 |
| BZ2 | 122.27 | 178.52 | 137.56 | 62.87 | 705.49 | 531.51 |
| TAR.BZ2 | 149.33 | 221.20 | 153.45 | 62.75 | 747.23 | 548.80 |
| GZ | 23.09 | 71.42 | 277.95 | 6.72 | 43.44 | 11.44 |
| TAR.GZ | 24.23 | 114.78 | 292.39 | 8.51 | 85.58 | 28.83 |
| ZST | 9.43 | 39.86 | 9.15 | 8.76 | 36.93 | 6.90 |
| TAR.ZST | 10.76 | 90.41 | 24.50 | 9.39 | 76.10 | 22.77 |

| Format | RZip bytes | Keka bytes | BetterZip bytes |
| --- | ---: | ---: | ---: |
| XZ | 16,778,192 | 16,778,116 | 16,778,116 |
| TAR.XZ | 16,786,760 | 16,793,208 | 16,787,532 |
| BZ2 | 16,865,010 | 16,867,882 | 16,867,882 |
| TAR.BZ2 | 16,865,808 | 16,875,008 | 16,870,965 |
| GZ | 16,779,887 | 16,782,365 | 16,784,690 |
| TAR.GZ | 16,781,941 | 16,787,694 | 16,787,136 |
| ZST | 16,777,656 | 16,777,614 | 16,777,614 |
| TAR.ZST | 16,786,405 | 16,792,786 | 16,786,367 |
