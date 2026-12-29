#!/bin/sh
# macOS: builds libusb from its official source release into build/libusb-mac
# (git-ignored), for SDL3's controller drivers that talk to USB directly:
#   - Xbox One / Series controllers over USB (Microsoft's and other makers', e.g.
#     PowerA): they are not HID devices and macOS has no driver for them, so
#     neither the GameController framework nor IOKit HID sees them;
#   - Switch 2 controllers (Pro Controller, Joy-Con 2, GameCube) over USB: SDL
#     sends them their start-up over USB.
# Bluetooth controllers don't use it (GameController framework / HIDAPI).
#
#   tools/build-libusb-mac.sh        (tools/build-unix.sh runs it on macOS)
#
# Result: build/libusb-mac/include/libusb-1.0/libusb.h and
# build/libusb-mac/lib/libusb-1.0.dylib (install name
# @rpath/libusb-1.0.0.dylib), plus build/libusb-mac/COPYING (LGPL-2.1).
# SDL's CMake finds it through CMAKE_INCLUDE_PATH / CMAKE_LIBRARY_PATH (set by
# build-unix.sh) and loads libusb-1.0.dylib at run time from next to revs-run
# (revs-run carries an @executable_path rpath): copy it there with the exe.
# Needs only the Command Line Tools (cc, make); no Homebrew.
set -e

LIBUSB_VERSION=1.0.30
LIBUSB_SHA256=fea36f34f9156400209595e300840767ab1a385ede1dc7ee893015aea9c6dbaf

cd "$(dirname "$0")/.."
OUT=$(pwd)/build/libusb-mac
if [ -f "$OUT/lib/libusb-1.0.dylib" ] && [ -f "$OUT/include/libusb-1.0/libusb.h" ] && [ -f "$OUT/COPYING" ]; then
    exit 0
fi

SRC=$(pwd)/build/libusb-mac-src
rm -rf "$SRC" "$OUT"
mkdir -p "$SRC"
TAR="$SRC/libusb-$LIBUSB_VERSION.tar.bz2"
echo "Downloading libusb $LIBUSB_VERSION"
curl -fsSL -o "$TAR" "https://github.com/libusb/libusb/releases/download/v$LIBUSB_VERSION/libusb-$LIBUSB_VERSION.tar.bz2"
got=$(shasum -a 256 "$TAR" | cut -d' ' -f1)
if [ "$got" != "$LIBUSB_SHA256" ]; then
    rm -f "$TAR"
    echo "libusb-$LIBUSB_VERSION.tar.bz2: unexpected SHA-256" >&2
    exit 1
fi
tar -xjf "$TAR" -C "$SRC"
(
    cd "$SRC/libusb-$LIBUSB_VERSION"
    # The oldest macOS Rust targets by default, so the dylib loads wherever revs-run does.
    # (CFLAGS from outside, package-unix.sh, would leave out configure's own -O2.)
    # (Exported: make needs it as well as configure.)
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
    CFLAGS="-O2 ${CFLAGS:-}" \
        ./configure --prefix="$OUT" --disable-static --disable-dependency-tracking >configure.log 2>&1 \
        || { tail -n 30 configure.log >&2; exit 1; }
    make -j"$(sysctl -n hw.ncpu)" >make.log 2>&1 || { tail -n 30 make.log >&2; exit 1; }
    make install >install.log 2>&1 || { tail -n 30 install.log >&2; exit 1; }
    cp COPYING "$OUT/COPYING"
)
# Install name relative to the exe's rpath, not this build folder.
install_name_tool -id @rpath/libusb-1.0.0.dylib "$OUT/lib/libusb-1.0.0.dylib"
rm -rf "$SRC"
echo "Built libusb $LIBUSB_VERSION into build/libusb-mac"
