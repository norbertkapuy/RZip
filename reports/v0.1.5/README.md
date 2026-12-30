# RZip 0.1.5 · Apple Silicon benchmarks

[Results in the README](../../README.md#performance-on-apple-silicon) · [ZIP](zip.jsonl) · [7z](7z.jsonl) · [RAR5](rar.jsonl) · [TAR](tar.jsonl)

We measured the release-mode [Rust engine](../../crates/engine/examples/meres.rs) on 30 December 2026 on an Apple M3 Max with 16 CPU cores and 48 GiB of RAM, running macOS 27.3 (26C62), arm64. The environment used Rust 1.101.0, Python 3.9.6 and 7-Zip 26.06. RZip used Balanced compression without passwords or volume splitting.

## What the timer includes

Each run starts before spawning the command and ends when the process exits. Each tool gets a fresh destination. The order rotates and the filesystem cache stays warm. Round zero warms up each combination of tool, input and operation. The tables use the median of the remaining runs. Time saved is 100 × (1 − RZip time / comparison time), computed before rounding. Archive sizes include headers. A MiB is 1,048,576 bytes.

All 400 timed operations and 79 warm-ups passed the content checks. Outside the timer, the scripts compare the restored Data folder with the input by relative path, byte count and SHA-256. They do not compare permissions, extended attributes or timestamps. Differences of a few milliseconds can vary with system load. The results describe these commands on one Mac. Only Archive Utility includes a full desktop app launch and shutdown. Keka includes its CLI startup. BetterZip timings use individual helpers and exclude the GUI.

| Format | Generated input | Shared archive for extraction | Verification after creation | Runs per tool after warm-up |
| --- | --- | --- | --- | --- |
| ZIP | 64 × 2 MiB or 512 × 16 KiB | Python Deflate level 6 | Apple ditto | 4 create, 4 extract |
| 7z | 16 × 1 MiB or 8 × 512 KiB | Keka 7zz 26.03, level 5 | 7zz 26.06, plus BetterZip 7za for RZip output | 3 create, 12 extract |
| RAR5 | 16 × 1 MiB | Earlier Rust engine | Keka unrar | 4 create, 4 extract |
| TAR | 16 × 1 MiB | 7zz 26.06 | 7zz 26.06 | 4 create, 4 extract |

For ZIP, each mixed file combines 1 MiB of repeated sensor records with 1 MiB of distinct pseudorandom bytes. Small files are overlapping slices of those records. 7-Zip uses Deflate level 6. Archive Utility 10.15 and ditto use their default ZIP settings. The 0.1.5 driver waits directly for process exit. The [0.1.4 measurements](../mac-zip.md) used a timed wait that could add polling latency. Comparing those two sets of timings would overstate some gains.

For the other formats, the mixed folder alternates eight identical text files and eight distinct pseudorandom files. The text test repeats the same records sixteen times. The random test contains sixteen different files. The 7z CSV test uses eight distinct files. In that test RZip reduced the earlier build’s median size from 775,742 to 605,849 bytes, with creation time rising from 376 to 556 ms. On the mixed folder it rose from 123 to 140 ms. The [solid text writer](../../crates/sevenformat/src/text.rs) applies to eligible inputs up to 32 MiB. The [accelerated reader](../../crates/sevenformat/src/solid.rs) applies to selected single-block LZMA2 archives. Other inputs can use different paths.

The JSON labels are `RZip` or `candidate` for 0.1.5, `helper` for BetterZip 6.2.1’s 7za 26.05 or GNU tar, and `before` for the development engine before the 7z, RAR and TAR changes. No external RAR writer was used. Keka 1.6.8 was timed for RAR extraction only. The RAR5 and TAR tables show all measured RZip inputs. Additional TAR creation times are in the raw data.

## Reproduce the comparison

Run from the repository root on macOS with 7zz on PATH. The scripts assume Keka and BetterZip are in Applications and accept alternative paths. Archive Utility must leave originals intact and save beside the input. Its test opens new application instances. Set SCRATCH to an empty folder writable by Keka. Use a copy of the earlier engine harness for BEFORE. The original development binary is identified below. To exercise the current tools alone, set BEFORE to the current harness and disregard its duplicate rows. That substitution also regenerates the RAR input with the new engine.

```sh
(source scripts/release-env.sh && cargo build --locked --release --example meres)
python3 scripts/mac_zip.py --cases mixed small --rounds 4 > zip.jsonl
python3 scripts/compare_7z.py "$BEFORE" "$SCRATCH" > 7z.jsonl
python3 scripts/compare_formats.py "$BEFORE" "$SCRATCH" --formats rar --tools before candidate Keka > rar.jsonl
python3 scripts/compare_formats.py "$BEFORE" "$SCRATCH" --formats tar --tools before candidate Keka helper > tar.jsonl
```

| Measured executable | SHA-256 |
| --- | --- |
| RZip 0.1.5 engine harness | `40ce17633ea79b38bdd085142e456a21c910e46294a9738e5d476f5a1a3bf7d4` |
| Earlier development harness | `5e79357d20d0738ec910f3961b610a4c09248e716264f2a2bd3bb749e40b0ec5` |
| BetterZip 7za | `3df5d40133eb31435ed8cd2b02df3cbf9f290f0938f446be30f954859e520fab` |
| Keka launcher | `51c730ac9b3d385434fff9e96d0881a458d1fb9513970fffe61b874068085d27` |

## Additional ZIP comparison with Keka and BetterZip

[Raw measurements](zip-helpers.jsonl) · [Driver](../../scripts/zip_helpers.py)

This separate session adds 72 timed operations and 12 warm-ups to the original 400 measurements and 79 warm-ups. All passed the same content checks. RZip ran again alongside Keka 1.6.8’s 7zz CLI and BetterZip 6.2.1’s bundled 7za. Both comparison commands used ZIP Deflate level 6. Each tool ran first twice per operation and input. For each input all three read the same Python-generated ZIP, identified by SHA-256. Creation times include writing the archive. Apple ditto verified the outputs outside the timer.

With the engine harness and SCRATCH prepared as above, run `python3 scripts/zip_helpers.py "$SCRATCH" > zip-helpers.jsonl`.
