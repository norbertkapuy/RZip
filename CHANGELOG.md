# RZip changelog

## 0.1.4 · Build 6

- Get signed Sparkle updates and downloads from the main RZip repository. Version 0.1.3 can update directly to this build.

## 0.1.3 · Build 5

- Check for signed updates from RZip-Releases. Optionally check daily or install on quit.
- Download the CAB relink kit separately from the public disk image.

## 0.1.2 · Build 4

- Open the archive settings directly from Finder or create ZIP and 7z archives in one click.
- Start a password-protected archive with both password fields ready.
- Extract beside the archive without replacing existing items, or choose a destination for a new subfolder.
- Keep the existing Services command. See [Finder shortcuts](docs/usage.md#finder-shortcuts) for setup and troubleshooting.

## 0.1.1 · Build 3

- Remap local build paths and reject private directory prefixes in the distributed executable.
- Use `io.github.norbertkapuy.RZip` and declare macOS 12 as the deployment target. Settings and service permissions may need to be selected again.
- Verify the app separately from the benchmark executable. Add Apple Silicon CI, dependency checks and English build instructions.

## 0.1.0 · Build 2

- Create archives from Finder, the Dock or the RZip window.
- Browse an archive and extract selected items or the entire contents.
- Split large archives across volumes or create independent packages.
- Protect ZIP, 7z and RAR archives with passwords. See the [format table](README.md#formats) for differences in filename protection and compatibility.
- Switch between English and Hungarian and save compression and split preferences.
