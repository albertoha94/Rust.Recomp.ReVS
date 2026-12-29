#!/bin/sh
# Makes the macOS and Linux (Steam Deck) release packages, like package.py
# does the Windows zip. They hold no game code or assets: revs-run is built
# with `--features dll` and the game is recompiled on the player's computer
# from their own .ipa by revs-prepare (the package's first-start launcher,
# tools/release/unix/launcher.sh, runs it).
#
#   tools/release/package-unix.sh <version> [--appimage]
#
# Run it from a checkout on the machine the package is for:
#   macOS (Apple Silicon, Xcode Command Line Tools, Rust, CMake):
#     dist/Rust.Recomp.ReVS-v<version>-macos-arm64.dmg
#       "RE Mercenaries VS.app" (ad-hoc signed) and "Read me first.txt".
#     dist/Rust.Recomp.ReVS-v<version>-macos-arm64.zip
#       for RecompLauncher: the same app with recomplauncher.json beside it.
#   Linux x86_64 (Rust, CMake, a C/C++ compiler and SDL3's build needs, libusb-1.0
#   headers too, see docs/DEVELOPMENT.md; for the Steam Deck: in an Ubuntu 24.04 distrobox):
#     dist/Rust.Recomp.ReVS-v<version>-linux-x86_64.AppImage
#       with recomplauncher.json at its root, Zig inside (SteamOS has no C compiler) and the static type2
#       AppImage runtime (no FUSE 2 needed). appimagetool needs the `file`
#       command: where it is missing (the distrobox), the script stops after
#       laying out the files; run it again with --appimage where `file` is
#       (the SteamOS host) to make the AppImage from them.
# Third-party parts are downloaded into build/release-deps (git-ignored) at
# fixed versions and checked by SHA-256. Everything else comes from the
# checkout: build/ folders full of generated game code are never read, and the
# package is checked for anything made from a game before it is made.
set -e

if [ $# -lt 1 ] || [ $# -gt 2 ] || { [ $# -eq 2 ] && [ "$2" != --appimage ]; }; then
    echo "usage: $0 <version> [--appimage]" >&2
    exit 1
fi
VER=${1#v}
APPIMAGE_ONLY=${2:+1}
cd "$(dirname "$0")/../.."
REPO=$(pwd)
NAME=Rust.Recomp.ReVS
APP_NAME="RE Mercenaries VS"
case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) MAC=1 ;;
    Linux-x86_64) MAC= ;;
    *) echo "macOS on Apple Silicon or Linux x86_64 only" >&2; exit 1 ;;
esac
if [ -n "$MAC" ] && [ -n "$APPIMAGE_ONLY" ]; then
    echo "--appimage: Linux only" >&2
    exit 1
fi
STAGE=$REPO/dist/stage-unix
if [ -n "$MAC" ]; then
    APP=$STAGE/dmg/$APP_NAME.app
    R=$APP/Contents/Resources/revs
else
    APPDIR=$STAGE/AppDir
    R=$APPDIR/revs
fi

sha256() {
    (sha256sum "$1" 2>/dev/null || shasum -a 256 "$1") | cut -d' ' -f1
}

DEPS=$REPO/build/release-deps
mkdir -p "$DEPS"
# fetch <url> <sha256> <file in build/release-deps>
fetch() {
    if [ ! -f "$DEPS/$3" ] || [ "$(sha256 "$DEPS/$3")" != "$2" ]; then
        echo "Downloading $1"
        curl -fsSL -o "$DEPS/$3.part" "$1"
        mv "$DEPS/$3.part" "$DEPS/$3"
    fi
    if [ "$(sha256 "$DEPS/$3")" != "$2" ]; then
        rm -f "$DEPS/$3"
        echo "$3: unexpected SHA-256" >&2
        exit 1
    fi
}
# check <file> <sha256>
check() {
    if [ ! -f "$1" ] || [ "$(sha256 "$1")" != "$2" ]; then
        echo "$1: missing or unexpected SHA-256" >&2
        exit 1
    fi
}

# touchHLE's open-source ARM libraries (libgcc, libstdc++, SQLite), as in package.py / build-unix.sh.
TOUCHHLE_COMMIT=e7790a835399a4de7335b61b2cb85ad129527637
TOUCHHLE=https://raw.githubusercontent.com/touchHLE/touchHLE/$TOUCHHLE_COMMIT/touchHLE_dylibs
fetch "$TOUCHHLE/libgcc_s.1.dylib" d758fbf1ac952532955d62866bd02df55315c0599f64bdd978ff941fccbdcf83 libgcc_s.1.dylib
fetch "$TOUCHHLE/libstdc++.6.0.9.dylib" 22bb45b80a1e590ca6f2e0bd07581084ac56b347b0c6005b05ca5551ef27142a libstdc++.6.0.9.dylib
fetch "$TOUCHHLE/libsqlite3.dylib" d3795f741db6ade461fa07edf13962858fcebc75c738c4c32634c390c93131b6 libsqlite3.dylib
fetch "$TOUCHHLE/COPYING.libgcc" 231f7edcc7352d7734a96eef0b8030f77982678c516876fcb81e25b32d68564c COPYING.libgcc
fetch "$TOUCHHLE/COPYING.libstdcxx" 231f7edcc7352d7734a96eef0b8030f77982678c516876fcb81e25b32d68564c COPYING.libstdcxx
fetch "$TOUCHHLE/COPYING.libsqlite3" 9f2f6a13fc880c9ae10cb3a67f028a5e76d028759dc41eee593165400bfd1661 COPYING.libsqlite3

# Real-ESRGAN, the same release as the Windows zip (v0.2.5.0), its portable
# macOS / Ubuntu build. The models are the same files as in the Windows one.
ESRGAN=https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0
if [ -n "$MAC" ]; then
    fetch "$ESRGAN/realesrgan-ncnn-vulkan-20220424-macos.zip" e0ad05580abfeb25f8d8fb55aaf7bedf552c375b5b4d9bd3c8d59764d2cc333a realesrgan-macos.zip
    ESRGAN_ZIP=realesrgan-macos.zip
    ESRGAN_EXE_SHA=c1c35d92079085de96b9d547fd7e4464bc8a2e9ccf28d7b8c712d72ade91b7cc
else
    fetch "$ESRGAN/realesrgan-ncnn-vulkan-20220424-ubuntu.zip" e5aa6eb131234b87c0c51f82b89390f5e3e642b7b70f2b9bbe95b6a285a40c96 realesrgan-ubuntu.zip
    ESRGAN_ZIP=realesrgan-ubuntu.zip
    ESRGAN_EXE_SHA=22c2296a39b40cc43ac92615c827ab6d4b60b7142e8cee59f718e3f8e2cdbda9
    # Zig 0.17.1 (MIT): its `zig cc` compiles the game on the Deck.
    ZIG_VERSION=0.17.1
    fetch "https://ziglang.org/download/$ZIG_VERSION/zig-x86_64-linux-$ZIG_VERSION.tar.xz" \
        3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a zig.tar.xz
    # appimagetool 1.9.1 and the static type2 runtime 20251108 (both MIT).
    fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
        ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 appimagetool-x86_64.AppImage
    fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
        2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d runtime-x86_64
fi
# --appimage: the files are laid out already (dist/stage-unix): straight to the checks.
if [ -z "$APPIMAGE_ONLY" ]; then
rm -rf "$DEPS/realesrgan"
mkdir -p "$DEPS/realesrgan"
(cd "$DEPS/realesrgan" && unzip -q "../$ESRGAN_ZIP")
check "$DEPS/realesrgan/realesrgan-ncnn-vulkan" "$ESRGAN_EXE_SHA"
check "$DEPS/realesrgan/models/realesrgan-x4plus.bin" 713ee713b0353afaa27976f0563a64a5043bd70b9bd8936c2e26e25ebcdbcddf
check "$DEPS/realesrgan/models/realesrgan-x4plus.param" 35330ececcea33b6c397a72548e788d5d53becee4734c50b7fada36e89f10a86
check "$DEPS/realesrgan/models/realesrgan-x4plus-anime.bin" fe01c269cfd10cdef8e018ab66ebe750cf79c7af4d1f9c16c737e1295229bacc
check "$DEPS/realesrgan/models/realesrgan-x4plus-anime.param" 2b8fb6e0ae4d2d85704ca08c119a2f5ea40add4f2ecd512eb7f4cd44b6127ed4

# --- build (no game code) -----------------------------------------------------

export CMAKE_GENERATOR="Unix Makefiles"
# Panic messages and SDL's asserts name source files by their full path: without the
# home folder's name (the builder's) in it. (gnu17: as in .cargo/config.toml, which
# these variables take the place of.)
MAP=-ffile-prefix-map=$HOME=/build
export RUSTFLAGS="--remap-path-prefix=$HOME=/build" CFLAGS="$MAP" CXXFLAGS="$MAP"
export CFLAGS_x86_64_unknown_linux_gnu="-std=gnu17 $MAP"
DLL_TARGET=$REPO/target/dll
if [ -n "$MAC" ]; then
    # The oldest macOS the app is for (LSMinimumSystemVersion below, recomplauncher.json).
    # Without it the C parts (SDL, libusb) are built for the macOS of the SDK here.
    export MACOSX_DEPLOYMENT_TARGET=11.0
    # libusb (Xbox One / Series and Switch 2 controllers over USB) and SDL with
    # the fixes in tools/sdl3-patches, as tools/build-unix.sh does.
    sh tools/build-libusb-mac.sh
    export CMAKE_INCLUDE_PATH="$REPO/build/libusb-mac/include"
    export CMAKE_LIBRARY_PATH="$REPO/build/libusb-mac/lib"
    if sh tools/sdl3-src-mac.sh | grep "Patched SDL"; then
        cargo clean --release -p sdl3-sys --target-dir "$DLL_TARGET" 2>/dev/null || true
    fi
fi
build_run() {
    if [ -z "$MAC" ]; then
        cargo build --release -p revs-run --features dll --target-dir "$DLL_TARGET"
        return
    fi
    # (Cargo writes the patched source into Cargo.lock: the committed one is put back.)
    cp Cargo.lock build/Cargo.lock.saved
    if cargo build --release -p revs-run --features dll --target-dir "$DLL_TARGET" \
        --config "patch.crates-io.sdl3-src.path=\"$REPO/build/sdl3-src-mac\""; then
        ok=1
    else
        ok=
    fi
    cp build/Cargo.lock.saved Cargo.lock
    [ -n "$ok" ]
}
cargo build --release -p revs-analyze -p revs-prepare
T=${CARGO_TARGET_DIR:-target}/release
build_run
RUN=$DLL_TARGET/release/revs-run
if [ -n "$MAC" ]; then
    USB=libusb-1.0.dylib
else
    USB=libusb-1.0.so
fi
if ! grep -q "$USB" "$RUN"; then
    # SDL configured before libusb was there doesn't notice it: rebuild it once.
    echo "Rebuilding SDL with libusb"
    cargo clean --release -p sdl3-sys --target-dir "$DLL_TARGET"
    build_run
    if ! grep -q "$USB" "$RUN"; then
        echo "revs-run: SDL was built without libusb (install libusb-1.0 headers: libusb-1.0-0-dev)" >&2
        exit 1
    fi
fi
# Every C part must be for that macOS too: one left from a build without it isn't.
if [ -n "$MAC" ]; then
    for f in $(find "$DLL_TARGET/release/build" -name libSDL3.a) build/libusb-mac/lib/libusb-1.0.0.dylib; do
        if otool -l "$f" | awk '$1 == "minos" { print $2 }' | grep -qvx "$MACOSX_DEPLOYMENT_TARGET"; then
            echo "$f: built for a newer macOS than $MACOSX_DEPLOYMENT_TARGET (delete $DLL_TARGET and build/libusb-mac, then run this again)" >&2
            exit 1
        fi
    done
fi
# A revs-run with the game linked in must never go out: the release one is the
# small `dll` build (as package.py checks).
if [ "$(wc -c < "$RUN")" -gt $((12 << 20)) ]; then
    echo "$RUN looks like a developer build with the game linked in: use --features dll" >&2
    exit 1
fi

# --- the release files (as in the Windows zip) --------------------------------

PREP_VER=$(sed -n 's/^version = "\(.*\)"/\1/p' tools/revs-prepare/Cargo.toml | head -n 1)
if [ "$PREP_VER" != "$VER" ]; then
    echo "note: revs-prepare's version is $PREP_VER, the package's $VER" >&2
fi
rm -rf "$STAGE"
mkdir -p "$R/runtime" "$R/dylibs" "$R/realesrgan/models"
cp "$RUN" "$T/revs-prepare" "$T/revs-analyze" "$R/"
if [ -n "$MAC" ]; then
    # SDL loads it from next to revs-run (@executable_path rpath). LGPL-2.1.
    cp build/libusb-mac/lib/libusb-1.0.0.dylib "$R/libusb-1.0.dylib"
    cp build/libusb-mac/COPYING "$R/COPYING.libusb"
    cp tools/release/unix/progress-mac.js "$R/"
fi
cp tools/revs-check/runtime/rc_runtime.c tools/revs-check/runtime/rc_cpu.h "$R/runtime/"
for f in libgcc_s.1.dylib libstdc++.6.0.9.dylib libsqlite3.dylib COPYING.libgcc COPYING.libstdcxx COPYING.libsqlite3; do
    cp "$DEPS/$f" "$R/dylibs/"
done
cp "$DEPS/realesrgan/realesrgan-ncnn-vulkan" "$R/realesrgan/"
chmod +x "$R/realesrgan/realesrgan-ncnn-vulkan"
for f in realesrgan-x4plus.bin realesrgan-x4plus.param realesrgan-x4plus-anime.bin realesrgan-x4plus-anime.param; do
    cp "$DEPS/realesrgan/models/$f" "$R/realesrgan/models/"
done
# The same text as the Windows zip's realesrgan/LICENSE.txt, naming this build.
python3 - "$R/realesrgan/LICENSE.txt" "$MAC" <<'EOF'
import os, re, sys
sys.path.insert(0, os.path.join(os.getcwd(), "tools", "release"))
import package
text = package.REALESRGAN_LICENSE
mac = sys.argv[2] == "1"
text = text.replace("realesrgan-ncnn-vulkan.exe and models/", "realesrgan-ncnn-vulkan and models/")
text = text.replace("portable Windows release", "portable macOS release" if mac else "portable Ubuntu (Linux) release")
text = text.replace("- vcomp140.dll: Microsoft's OpenMP runtime (Visual C++ Redistributable).\n", "")
text = text.replace("ncnn (built into the exe)", "ncnn (built into the program)")
open(sys.argv[1], "w", newline="\n").write(text)
EOF
cp LICENSE README.md "$R/"
# What rc_game.version says after a setup with this package: the launcher script compares them.
"$T/revs-prepare" --build-id > "$R/VERSION"
# RecompLauncher's file: at the AppImage's root, next to the app in the macOS zip.
if [ -n "$MAC" ]; then
    mkdir -p "$STAGE/zip"
    MANIFEST=$STAGE/zip/recomplauncher.json
else
    MANIFEST=$APPDIR/recomplauncher.json
fi
python3 - "$MANIFEST" "$VER" <<'EOF'
import os, sys
sys.path.insert(0, os.path.join(os.getcwd(), "tools", "release"))
import package
package.write_manifest(sys.argv[1], sys.argv[2])
EOF

if [ -n "$MAC" ]; then
    USB_TEXT="libusb-1.0.dylib  libusb 1.0.30 (LGPL-2.1, COPYING.libusb), built unchanged from its official
              source release (https://github.com/libusb/libusb/releases/tag/v1.0.30);
              SDL3 loads it for Xbox One / Series and Switch 2 controllers over USB.
              Replace it with any compatible libusb-1.0.dylib build if you wish."
    SDL_TEXT="SDL3 (zlib licence, https://libsdl.org), with the small fixes in
                tools/sdl3-patches of this project's repository, through the sdl3 crate (MIT)"
    CC_TEXT="The setup compiles the game with your Mac's own C compiler (Apple's Command Line Tools)."
    ESRGAN_TEXT="realesrgan/   Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT) and ncnn
              (BSD-3-Clause), the portable macOS build, run by the setup to upscale the
              game's images; details and licence texts in realesrgan/LICENSE.txt."
    WHERE="Inside RE Mercenaries VS.app/Contents/Resources/revs/:"
else
    USB_TEXT="libusb        not included: SDL3 opens the system's libusb-1.0 (LGPL-2.1) for Switch 2
              controllers over USB when it is installed."
    SDL_TEXT="SDL3 (zlib licence, https://libsdl.org) through the sdl3 crate (MIT)"
    CC_TEXT="zig/          Zig $ZIG_VERSION (MIT, zig/LICENSE; https://ziglang.org), unchanged: the setup
              compiles the game with its \`zig cc\`. It carries C library headers and
              sources under their own licences (glibc: LGPL-2.1, musl: MIT, and others;
              see zig/lib/libc).
AppImage      the AppImage type2 runtime (MIT, https://github.com/AppImage/type2-runtime),
              which includes squashfuse (BSD-2-Clause) and libfuse 3 (LGPL-2.1)."
    ESRGAN_TEXT="realesrgan/   Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT) and ncnn
              (BSD-3-Clause), the portable Ubuntu build, run by the setup to upscale the
              game's images; details and licence texts in realesrgan/LICENSE.txt."
    WHERE="Inside the AppImage (\`--appimage-extract\` shows them), in revs/ and zig/:"
fi
cat > "$R/THIRD-PARTY.txt" <<EOF
Third-party software in this release
=====================================

Rust.Recomp.ReVS itself: MIT (LICENSE). Source: https://github.com/albertoha94/Rust.Recomp.ReVS

No part of Resident Evil: The Mercenaries VS. is included. The game belongs to Capcom; the setup step recompiles it on your computer from your own copy.

$WHERE

dylibs/       ARM builds of libgcc, libstdc++ (GPL-3.0 with the GCC Runtime Library
              Exception) and SQLite (public domain), from touchHLE's touchHLE_dylibs
              (https://github.com/touchHLE/touchHLE); licences in dylibs/COPYING.*.
revs-run       includes:
              - touchHLE's OpenGL ES layer and GameKit session code (MPL-2.0; source:
                tools/revs-run/src/gles/ and tools/revs-run/src/gamekit.rs in this
                project's repository, and https://github.com/touchHLE/touchHLE)
              - $SDL_TEXT
              - Imagination Technologies' PVRTC decoder (MIT, vendor/PVRTDecompress)
              - symphonia (MPL-2.0, https://github.com/pdeljanov/Symphonia)
              - the languages' names in the Language menu and the letters of the
                Chinese texts, pictures drawn with Noto Serif (Copyright 2015 Google
                Inc.) and Noto Sans CJK (Copyright 2014, 2015, 2018 Adobe for the
                names, 2014-2016 Adobe for the letters), SIL Open Font License 1.1
                (https://openfontlicense.org); the fonts themselves are not included
              - other Rust crates listed in Cargo.lock in the repository, under their own
                licences (MIT and/or Apache-2.0)
$USB_TEXT
$ESRGAN_TEXT
$CC_TEXT
EOF

# The first-start launcher.
if [ -n "$MAC" ]; then
    mkdir -p "$APP/Contents/MacOS"
    cp tools/release/unix/launcher.sh "$APP/Contents/MacOS/revs-launcher"
    chmod +x "$APP/Contents/MacOS/revs-launcher"
    cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>$APP_NAME</string>
	<key>CFBundleExecutable</key>
	<string>revs-launcher</string>
	<key>CFBundleIdentifier</key>
	<string>io.github.albertoha94.rust-recomp-revs</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>$APP_NAME</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$VER</string>
	<key>CFBundleVersion</key>
	<string>$VER</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.action-games</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
EOF
else
    cp tools/release/unix/launcher.sh "$APPDIR/AppRun"
    chmod +x "$APPDIR/AppRun"
    mkdir -p "$APPDIR/zig"
    tar -xJf "$DEPS/zig.tar.xz" -C "$APPDIR/zig" --strip-components=1
    cat > "$APPDIR/zig/zig-cc" <<'EOF'
#!/bin/sh
# revs-prepare's C compiler (--cc): Zig's clang for this computer.
exec "$(dirname "$0")/zig" cc -fno-sanitize=undefined "$@"
EOF
    chmod +x "$APPDIR/zig/zig-cc"
    cp tools/release/unix/icon.svg "$APPDIR/rust-recomp-revs.svg"
    cat > "$APPDIR/rust-recomp-revs.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Resident Evil: The Mercenaries VS.
Comment=Rust.Recomp.ReVS: the iOS game recompiled from your own copy
Exec=AppRun
Icon=rust-recomp-revs
Categories=Game;ActionGame;
Terminal=false
EOF
fi

fi # APPIMAGE_ONLY
if [ ! -x "$R/revs-run" ]; then
    echo "$STAGE: no laid-out files (run it without --appimage first)" >&2
    exit 1
fi

# --- nothing made from a game -------------------------------------------------

bad=$(find "$STAGE" -type f \( -iname '*.ipa' -o -iname '*.bin' -o -iname '*.mcms' -o -iname '*.mcts' -o -iname '*.h2z' \
    -o -iname '*.png' -o -iname '*.bmp' -o -iname 'rc_funcs*' -o -iname 'rc_game*' -o -iname 'librc_game*' \
    -o -iname 'functions.json' -o -iname 'images.json' \) ! -path '*/realesrgan/models/realesrgan-x4plus*.bin')
if [ -n "$bad" ]; then
    echo "refusing to package:" >&2
    echo "$bad" >&2
    exit 1
fi

# Nor the name of the builder's home folder.
bad=$(grep -rlF -e "$HOME" "$STAGE" || true)
if [ -n "$bad" ]; then
    echo "refusing to package, $HOME is named in:" >&2
    echo "$bad" >&2
    exit 1
fi

# --- the package ----------------------------------------------------------------

mkdir -p dist
if [ -n "$MAC" ]; then
    # Ad-hoc signed (no Developer ID): every program, then the app.
    for f in revs-run revs-prepare revs-analyze libusb-1.0.dylib realesrgan/realesrgan-ncnn-vulkan; do
        codesign -f -s - "$R/$f"
    done
    codesign -f -s - "$APP"
    codesign --verify --deep --strict "$APP"
    cp tools/release/unix/read-me-first-macos.txt "$STAGE/dmg/Read me first.txt"
    ln -s /Applications "$STAGE/dmg/Applications"
    OUT=dist/$NAME-v$VER-macos-arm64.dmg
    rm -f "$OUT"
    hdiutil create -quiet -volname "$APP_NAME" -srcfolder "$STAGE/dmg" -fs HFS+ -format UDZO -ov "$OUT"
    # The zip: links, permissions and the signature as they are, no ._ files.
    ZIP=dist/$NAME-v$VER-macos-arm64.zip
    rm -f "$ZIP"
    mv "$APP" "$STAGE/zip/"
    ditto -c -k --norsrc --noextattr "$STAGE/zip" "$ZIP"
    mkdir "$STAGE/unzipped"
    ditto -x -k "$ZIP" "$STAGE/unzipped"
    codesign --verify --deep --strict "$STAGE/unzipped/$APP_NAME.app"
    echo "$REPO/$ZIP: $(($(wc -c < "$ZIP") / 1048576)) MB, SHA-256 $(sha256 "$ZIP")"
else
    if ! command -v file >/dev/null 2>&1; then
        echo "The files are laid out in $STAGE. appimagetool needs the \`file\` command, missing here:"
        echo "run \`sh tools/release/package-unix.sh $VER --appimage\` where it is (e.g. on the SteamOS host)."
        exit 0
    fi
    OUT=dist/$NAME-v$VER-linux-x86_64.AppImage
    rm -f "$OUT"
    chmod +x "$DEPS/appimagetool-x86_64.AppImage"
    # Unpacked and run (no FUSE needed where this is built).
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$DEPS/appimagetool-x86_64.AppImage" --no-appstream \
        --runtime-file "$DEPS/runtime-x86_64" "$APPDIR" "$OUT"
fi
rm -rf "$STAGE"
echo "$REPO/$OUT: $(($(wc -c < "$OUT") / 1048576)) MB, SHA-256 $(sha256 "$OUT")"
