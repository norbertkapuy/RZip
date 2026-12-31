# CAB and Bzip2 library modification and relinking

RZip links ms-cabinet 0.1.5 (MIT) and ms-compress 0.2.1 (LZX under LGPL-2.1-or-later, Quantum under LGPL-2.1-only). Bzip2 compression and extraction use bzip2-turbo 0.2.5 (LGPL-2.1-or-later with MIT adapters). You may modify the libraries and application for your own use and reverse engineer it to debug those modifications.

Download the matching relink archive and DMG from https://github.com/norbertkapuy/RZip/releases and verify SHA256SUMS. The archive contains the library sources, compiled link inputs and relink script. Use an Apple Silicon Mac with Xcode command line tools, Python 3 and Rust 1.101.0. In the extracted directory, edit ms-compress/src or bzip2-turbo/src as desired, mark changes and dates, and run:

    python3 relink.py

Copy RZip.app from the disk image to this directory before running the following commands. Work on this copy only.

    cp RZip RZip.app/Contents/MacOS/RZip
    codesign --force --sign - --timestamp=none RZip.app
    codesign --verify --deep --strict RZip.app

Keep automatic updates disabled in a modified copy to preserve your changes. The LGPL text and notices are under ms-compress/src, in bzip2-turbo and in the application resources.
