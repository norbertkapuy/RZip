# ZIP performance on Apple Silicon

RZip 0.1.4 · Apple M3 Max · macOS 27.3 · 30 December 2026

RZip created ZIPs in 22–80% less time than 7-Zip across these four inputs. The biggest difference came from the repeated CSV, where RZip also produced an 18.1% larger archive. On the mixed folder, RZip saved 230 ms at a cost of 2.03 MiB.

For extraction, ditto finished first on three inputs. On the 512-file set, 7-Zip and RZip finished within 1 ms of each other. All 256 measured operations and 32 warm-ups passed the content checks.

## Create a ZIP (median milliseconds)

| Input | RZip | 7-Zip | ditto | Archive Utility |
| --- | ---: | ---: | ---: | ---: |
| 64 mixed files (128 MiB) | 292.0 | 522.2 | 2779.2 | 3527.9 |
| 512 text files (8 MiB) | 40.2 | 76.4 | 372.8 | 1004.4 |
| One CSV (64 MiB) | 889.4 | 4367.3 | 1588.8 | 2173.0 |
| Random bytes (32 MiB) | 478.4 | 616.1 | 562.7 | 1150.7 |

## ZIP size (MiB)

| Input | RZip | 7-Zip | ditto | Archive Utility |
| --- | ---: | ---: | ---: | ---: |
| 64 mixed files (128 MiB) | 81.38 | 79.35 | 80.52 | 80.52 |
| 512 text files (8 MiB) | 2.37 | 2.25 | 2.46 | 2.49 |
| One CSV (64 MiB) | 17.25 | 14.61 | 16.36 | 16.36 |
| Random bytes (32 MiB) | 32.01 | 32.00 | 32.01 | 32.01 |

## Extract a common ZIP (median milliseconds)

| Input | RZip | 7-Zip | ditto | Archive Utility |
| --- | ---: | ---: | ---: | ---: |
| 64 mixed files (128 MiB) | 185.6 | 238.2 | 132.6 | 824.0 |
| 512 text files (8 MiB) | 129.3 | 128.5 | 186.1 | 782.7 |
| One CSV (64 MiB) | 130.5 | 237.5 | 75.8 | 810.5 |
| Random bytes (32 MiB) | 40.7 | 39.5 | 21.2 | 849.6 |

## How to read the numbers

Each time is the median of eight runs after one warm-up per tool, input and operation. The order rotates so each tool runs first twice. Lower times are better. Divide the other tool’s median by RZip’s median to get the speed ratio. Archive sizes use binary units (1 MiB = 1,048,576 bytes).

The clock starts before spawning the process and stops when it exits. RZip uses the [release-mode engine harness](../crates/engine/examples/meres.rs), without its desktop window. 7-Zip and Apple’s ditto run as command-line tools. Archive Utility launches as a new app instance each time, so its numbers include macOS launch and shutdown overhead. This matters most on small inputs. Use ditto for a second Apple comparison with command-line startup costs. Neither Apple measurement times Finder’s context menu.

### Inputs and checks

- **Mixed** — each of 64 files contains the same 1 MiB of sensor records followed by 1 MiB of distinct pseudorandom bytes.
- **Small** — 512 overlapping 16 KiB slices of the records, all in one directory.
- **Single** — one CSV containing 64 copies of the 1 MiB record block.
- **Random** — one 32 MiB file of deterministic SHAKE-256 output.

For creation, each tool reads the same folder. After timing, ditto expands every ZIP. For extraction, every tool receives a fresh copy of the same Python-generated Deflate level 6 ZIP for that input. The script compares the restored Data tree with the input by relative path, size and SHA-256 outside the timed interval. It does not compare permissions or extended attributes. Apple tools can include extra metadata in the ZIP.

These synthetic, warm-cache tests cover unencrypted ZIP files on one Mac. They do not predict performance on other hardware, encrypted archives, 7z or RAR. The tools use their own threading policies and encoders. Matching compression level numbers does not guarantee matching output sizes.

### Test environment and reproduction

Measured on 30 December 2026 on an Apple M3 Max (16 CPU cores, 48 GiB), macOS 27.3 (26C62), arm64. RZip 0.1.4 [source](https://github.com/norbertkapuy/RZip/tree/v0.1.4) with Rust 1.101.0, 7-Zip 26.06 arm64, Archive Utility 10.15, system ditto and Python 3.9.6.

RZip uses Balanced (Deflate level 6, up to eight workers on this Mac). 7-Zip uses `-tzip -mm=Deflate -mx=6`. The Apple tools use their default ZIP compression settings. The script requests ZIP for each Archive Utility launch without changing saved preferences.

With the Rust toolchain installed and `7zz` on PATH, run from the project root. Archive Utility must save results beside the input and leave originals in place. The test repeatedly opens Archive Utility and may reveal results in Finder. Close unrelated workloads before running.

```sh
cargo build --locked --release --example meres
python3 scripts/mac_zip.py > mac-zip.jsonl
```

[Benchmark script](../scripts/mac_zip.py) · [Raw results](mac-zip.jsonl) (round 0 is the warm-up)
