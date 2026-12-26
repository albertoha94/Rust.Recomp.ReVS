"""Makes the Windows release zip for RecompLauncher (and for anyone who wants
to set it up by hand). It holds no game code or assets: the game is
recompiled on the player's PC from their own .ipa by revs-prepare.

    py tools/release/package.py --version=0.1.0 --clang=<trimmed llvm-mingw> --dylibs=<touchHLE_dylibs>
        --realesrgan=<Real-ESRGAN folder> [--out=dist]

Expects the release builds:
    cargo build --release -p revs-analyze -p revs-prepare
    cargo build --release -p revs-run --features dll --target-dir target/dll
with libusb unpacked into build/libusb (see .cargo/config.toml; its
libusb-1.0.dll goes next to revs-run.exe, checked by SHA-256).
--clang is the output of tools/release/trim-llvm-mingw.py. --realesrgan is the
unzipped portable realesrgan-ncnn-vulkan Windows release (from
https://github.com/xinntao/Real-ESRGAN/releases): only the exe, its OpenMP DLL
and the two models setup uses are copied, checked by SHA-256.

Writes dist/Rust.Recomp.ReVS-v<version>-windows-x64.zip (files at the top, with
recomplauncher.json next to the programs) and prints its SHA-256.
"""
import argparse
import hashlib
import json
import os
import shutil
import sys
import zipfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
NAME = "Rust.Recomp.ReVS"
DYLIBS = ["libgcc_s.1.dylib", "libstdc++.6.0.9.dylib", "libsqlite3.dylib",
          "COPYING.libgcc", "COPYING.libstdcxx", "COPYING.libsqlite3"]
DYLIB_SHA256 = {
    "libgcc_s.1.dylib": "d758fbf1ac952532955d62866bd02df55315c0599f64bdd978ff941fccbdcf83",
    "libstdc++.6.0.9.dylib": "22bb45b80a1e590ca6f2e0bd07581084ac56b347b0c6005b05ca5551ef27142a",
    "libsqlite3.dylib": "d3795f741db6ade461fa07edf13962858fcebc75c738c4c32634c390c93131b6",
}
# libusb 1.0.30 (LGPL-2.1), loaded by SDL3 for the Switch 2 controllers.
LIBUSB = {
    "libusb-1.0.dll": ("VS2022/MS64/dll/libusb-1.0.dll", "7cbf37e76dae9c840c7e8dbf7348ee8897dcc86c8ba45e46ada60b89411569f7"),
    "COPYING.libusb": ("COPYING", "5df07007198989c622f5d41de8d703e7bef3d0e79d62e24332ee739a452af62a"),
}
# Real-ESRGAN: what setup runs (tools/revs-run/src/esrgan.rs) and nothing else.
REALESRGAN_SHA256 = {
    "realesrgan-ncnn-vulkan.exe": "07e49f7cbb4ede01ae4dd4c399d3a7e5846e3d2085c3128eff881e55cb7b1a0c",
    "vcomp140.dll": "8f72ef2e483465444b2059fc6744d6cb22cd8d8a27f6fa56befd2a42dcd0f78b",
    "models/realesrgan-x4plus.bin": "713ee713b0353afaa27976f0563a64a5043bd70b9bd8936c2e26e25ebcdbcddf",
    "models/realesrgan-x4plus.param": "35330ececcea33b6c397a72548e788d5d53becee4734c50b7fada36e89f10a86",
    "models/realesrgan-x4plus-anime.bin": "fe01c269cfd10cdef8e018ab66ebe750cf79c7af4d1f9c16c737e1295229bacc",
    "models/realesrgan-x4plus-anime.param": "2b8fb6e0ae4d2d85704ca08c119a2f5ea40add4f2ecd512eb7f4cd44b6127ed4",
}

REALESRGAN_LICENSE = """Real-ESRGAN in this folder
==========================

realesrgan-ncnn-vulkan.exe and models/ come unchanged from the Real-ESRGAN
portable Windows release (https://github.com/xinntao/Real-ESRGAN/releases).
Rust.Recomp.ReVS's setup runs it to upscale the game's images on your PC.

- Real-ESRGAN and its models (realesrgan-x4plus, realesrgan-x4plus-anime):
  BSD 3-Clause, Copyright (c) 2021, Xintao Wang.
  https://github.com/xinntao/Real-ESRGAN
- realesrgan-ncnn-vulkan: MIT, Copyright (c) 2021 Xintao Wang.
  https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan
- ncnn (built into the exe): BSD 3-Clause, Copyright (C) 2017 THL A29 Limited,
  a Tencent company. https://github.com/Tencent/ncnn
- vcomp140.dll: Microsoft's OpenMP runtime (Visual C++ Redistributable).

BSD 3-Clause License

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""

THIRD_PARTY = """Third-party software in this release
=====================================

Rust.Recomp.ReVS itself: MIT (LICENSE). Source: https://github.com/albertoha94/Rust.Recomp.ReVS

No part of Resident Evil: The Mercenaries VS. is included. The game belongs to
Capcom; the setup step recompiles it on your PC from your own copy.

clang/        LLVM clang and lld from llvm-mingw (https://github.com/mstorsjo/llvm-mingw),
              Apache-2.0 with LLVM exceptions (clang/LICENSE.TXT), with the MinGW-w64
              headers and runtime libraries (clang/licenses-mingw-w64/).
dylibs/       ARM builds of libgcc, libstdc++ (GPL-3.0 with the GCC Runtime Library
              Exception) and SQLite (public domain), from touchHLE's touchHLE_dylibs
              (https://github.com/touchHLE/touchHLE); licences in dylibs/COPYING.*.
revs-run.exe  includes:
              - touchHLE's OpenGL ES layer and GameKit session code (MPL-2.0; source:
                tools/revs-run/src/gles/ and tools/revs-run/src/gamekit.rs in this
                project's repository, and https://github.com/touchHLE/touchHLE)
              - SDL3 (zlib licence, https://libsdl.org) through the sdl3 crate (MIT)
              - Imagination Technologies' PVRTC decoder (MIT, vendor/PVRTDecompress)
              - symphonia (MPL-2.0, https://github.com/pdeljanov/Symphonia)
              - the languages' names in the Language menu and the letters of the
                Chinese texts, pictures drawn with Noto Serif (Copyright 2015 Google
                Inc.) and Noto Sans CJK (Copyright 2014, 2015, 2018 Adobe for the
                names, 2014-2016 Adobe for the letters), SIL Open Font License 1.1
                (https://openfontlicense.org); the fonts themselves are not included
              - other Rust crates listed in Cargo.lock in the repository, under their own
                licences (MIT and/or Apache-2.0)
libusb-1.0.dll  libusb 1.0.30 (LGPL-2.1, COPYING.libusb), unchanged from the official
              release (https://github.com/libusb/libusb/releases/tag/v1.0.30, where its
              source is); SDL3 loads it to start Switch 2 controllers over USB.
              Replace it with any compatible libusb-1.0.dll build if you wish.
realesrgan/   Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT) and ncnn
              (BSD-3-Clause), run by the setup to upscale the game's images; details
              and licence texts in realesrgan/LICENSE.txt.
"""


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def write_manifest(path, version):
    """recomplauncher.json of a release: one file for every system's package
    (package-unix.sh uses this too), @VERSION@ filled in."""
    with open(os.path.join(REPO, "tools", "release", "recomplauncher.json"), encoding="utf-8") as f:
        text = f.read().replace("@VERSION@", version)
    json.loads(text)  # still valid JSON
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", required=True)
    ap.add_argument("--clang", required=True)
    ap.add_argument("--dylibs", required=True)
    ap.add_argument("--realesrgan", required=True)
    ap.add_argument("--out", default=os.path.join(REPO, "dist"))
    a = ap.parse_args()
    version = a.version.lstrip("v")

    stage = os.path.join(a.out, f"{NAME}-v{version}")
    shutil.rmtree(stage, ignore_errors=True)
    os.makedirs(stage)
    exes = {
        "revs-run.exe": os.path.join(REPO, "target", "dll", "release", "revs-run.exe"),
        "revs-prepare.exe": os.path.join(REPO, "target", "release", "revs-prepare.exe"),
        "revs-analyze.exe": os.path.join(REPO, "target", "release", "revs-analyze.exe"),
    }
    for name, path in exes.items():
        if not os.path.isfile(path):
            sys.exit(f"{path} missing: build it first (see this script's header)")
        shutil.copy2(path, os.path.join(stage, name))
    # A revs-run that has the game linked in must never go out: the release one
    # is the small `dll` build (the developer build is about 20 MB bigger).
    if os.path.getsize(exes["revs-run.exe"]) > 12 << 20:
        sys.exit("revs-run.exe looks like a developer build with the game linked in: use --features dll")
    # SDL configured before libusb was unpacked is built without its driver.
    with open(exes["revs-run.exe"], "rb") as f:
        if b"libusb-1.0.dll" not in f.read():
            sys.exit("revs-run.exe: SDL was built without libusb (unpack it into build/libusb, then: cargo clean --release -p sdl3-sys --target-dir target/dll)")
    for name, (rel, want) in LIBUSB.items():
        src = os.path.join(REPO, "build", "libusb", rel)
        if not os.path.isfile(src) or sha256(src) != want:
            sys.exit(f"{src}: missing or unexpected SHA-256 (libusb 1.0.30 unpacked into build/libusb expected)")
        shutil.copy2(src, os.path.join(stage, name))

    os.makedirs(os.path.join(stage, "runtime"))
    for f in ["rc_runtime.c", "rc_cpu.h"]:
        shutil.copy2(os.path.join(REPO, "tools", "revs-check", "runtime", f), os.path.join(stage, "runtime", f))
    os.makedirs(os.path.join(stage, "dylibs"))
    for f in DYLIBS:
        src = os.path.join(a.dylibs, f)
        if f in DYLIB_SHA256 and sha256(src) != DYLIB_SHA256[f]:
            sys.exit(f"{src}: unexpected SHA-256")
        shutil.copy2(src, os.path.join(stage, "dylibs", f))
    if not os.path.isfile(os.path.join(a.clang, "bin", "clang.exe")):
        sys.exit(f"{a.clang}: not a trimmed llvm-mingw (run trim-llvm-mingw.py)")
    shutil.copytree(a.clang, os.path.join(stage, "clang"))
    os.makedirs(os.path.join(stage, "realesrgan", "models"))
    for f, want in REALESRGAN_SHA256.items():
        src = os.path.join(a.realesrgan, f)
        if not os.path.isfile(src) or sha256(src) != want:
            sys.exit(f"{src}: missing or unexpected SHA-256 (the portable Real-ESRGAN Windows release expected)")
        shutil.copy2(src, os.path.join(stage, "realesrgan", f))
    with open(os.path.join(stage, "realesrgan", "LICENSE.txt"), "w", newline="\r\n") as f:
        f.write(REALESRGAN_LICENSE)

    for f in ["LICENSE", "README.md"]:
        shutil.copy2(os.path.join(REPO, f), os.path.join(stage, f))
    with open(os.path.join(stage, "THIRD-PARTY.txt"), "w", newline="\r\n") as f:
        f.write(THIRD_PARTY)
    write_manifest(os.path.join(stage, "recomplauncher.json"), version)

    # Nothing made from a game may be in here.
    for d, _, files in os.walk(stage):
        for f in files:
            if os.path.relpath(os.path.join(d, f), os.path.join(stage, "realesrgan")).replace(os.sep, "/") in REALESRGAN_SHA256:
                continue  # Real-ESRGAN's models (.bin), checked above
            low = f.lower()
            if low.endswith((".ipa", ".bin", ".mcms", ".h2z", ".png", ".bmp")) or low.startswith("rc_funcs") or low == "rc_game.dll":
                sys.exit(f"refusing to package {os.path.join(d, f)}")

    zip_path = os.path.join(a.out, f"{NAME}-v{version}-windows-x64.zip")
    if os.path.exists(zip_path):
        os.remove(zip_path)
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for d, _, files in os.walk(stage):
            for f in sorted(files):
                full = os.path.join(d, f)
                z.write(full, os.path.relpath(full, stage).replace(os.sep, "/"))
    print(f"{zip_path}: {os.path.getsize(zip_path) / 1048576:.0f} MB, SHA-256 {sha256(zip_path)}")


if __name__ == "__main__":
    main()
