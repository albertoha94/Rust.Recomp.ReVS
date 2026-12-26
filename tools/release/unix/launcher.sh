#!/bin/sh
# First-start launcher of the macOS app and the Linux AppImage (the app's
# executable / the AppImage's AppRun). The package holds no game: the first
# time, this asks for the player's own .ipa, has revs-prepare recompile it and
# upscale its images (several minutes), then starts the game. After that it
# goes straight to the game (after an update of the package setup runs again,
# from the copy it kept).
#
# Data (not inside the package, which is read-only):
#   macOS: ~/Library/Application Support/Rust.Recomp.ReVS/
#   Linux: ${XDG_DATA_HOME:-~/.local/share}/Rust.Recomp.ReVS/
#     game/   revs-prepare --out (the recompiled game, upscaled images, prepare.log)
#     home/   revs-run --home (saves, and the settings chosen in the game)
#
# RecompLauncher starts this program too (recomplauncher.json), with arguments
# a double click never has, and shows everything itself. Nothing is asked then,
# no window is made, and the output and exit code are those of the program that runs:
#   --out=<folder> [--ipa=<file>]   its setup step: revs-prepare
#   <folder> [--home=<folder> ...]  Play: revs-run
# With its Easy Setup skipped there are no arguments, only RECOMPLAUNCHER_DATA:
# then this works as for a double click, inside the launcher's own folders.
# Environment:
#   REVS_DATA=<folder>  use this data folder instead
#   REVS_IPA=<file>     the .ipa to set up from (no file picker)
#   REVS_HIDDEN=1      no dialogs at all (progress and errors go to stderr), for scripted
#                      test runs (revs-run has its own --hidden)
# Arguments are passed on to revs-run (--windowed, --scale=N, --mute, ...).

HERE=$(cd "$(dirname "$0")" && pwd)
if [ -n "$APPDIR" ] && [ -x "$APPDIR/revs/revs-run" ]; then
    BIN=$APPDIR/revs
elif [ -x "$HERE/revs/revs-run" ]; then
    BIN=$HERE/revs
else
    BIN=$(cd "$HERE/../Resources/revs" 2>/dev/null && pwd)
fi
TITLE="Resident Evil: The Mercenaries VS."

if [ "$(uname -s)" = Darwin ]; then
    MAC=1
    DATA="$HOME/Library/Application Support/Rust.Recomp.ReVS"
    LIB=librc_game.dylib
else
    MAC=
    DATA=${XDG_DATA_HOME:-$HOME/.local/share}/Rust.Recomp.ReVS
    LIB=librc_game.so
fi
DATA=${REVS_DATA:-${RECOMPLAUNCHER_DATA:-$DATA}}
GAME=$DATA/game
# The launcher's data folder is {install}/recompdata and Easy Setup's game is in
# {install}/game: the same one here.
if [ -z "$REVS_DATA" ] && [ "${RECOMPLAUNCHER_DATA##*/}" = recompdata ]; then
    GAME=${RECOMPLAUNCHER_DATA%/*}/game
fi
STATE=$DATA/.setup
VERSION=$(cat "$BIN/VERSION" 2>/dev/null)

# --- dialogs -----------------------------------------------------------------

# AppleScript text: backslashes and quotes escaped.
as_text() {
    printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g'
}

# Linux: zenity, or kdialog (KDE), or nothing.
linux_ui() {
    if command -v zenity >/dev/null 2>&1; then
        echo zenity
    elif command -v kdialog >/dev/null 2>&1; then
        echo kdialog
    fi
}

say_error() {
    echo "$TITLE: $1" >&2
    [ -n "$REVS_HIDDEN" ] && return
    if [ -n "$MAC" ]; then
        osascript -e "display dialog \"$(as_text "$1")\" with title \"$(as_text "$TITLE")\" buttons {\"OK\"} default button \"OK\" with icon stop" >/dev/null 2>&1
    else
        case $(linux_ui) in
            zenity) zenity --error --title="$TITLE" --no-markup --text="$1" 2>/dev/null ;;
            kdialog) kdialog --title "$TITLE" --error "$1" 2>/dev/null ;;
        esac
    fi
}

# Prints the chosen .ipa, or nothing (cancelled / no dialog possible).
pick_ipa() {
    if [ -n "$REVS_IPA" ]; then
        printf '%s\n' "$REVS_IPA"
        return
    fi
    [ -n "$REVS_HIDDEN" ] && return
    text="Choose your copy of the iOS game: Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa (version 1.10.10, unedited). Setup then recompiles it and upscales its images: this takes several minutes, once (about 15 on a Steam Deck), and the game starts by itself."
    if [ -n "$MAC" ]; then
        osascript -e "POSIX path of (choose file with prompt \"$(as_text "$text")\" of type {\"ipa\", \"com.apple.itunes.ipa\", \"public.zip-archive\"})" 2>/dev/null
    else
        from=$HOME
        [ -d "$HOME/Downloads" ] && from=$HOME/Downloads
        case $(linux_ui) in
            zenity)
                zenity --info --title="$TITLE" --no-markup --text="$text" 2>/dev/null || return
                zenity --file-selection --title="$TITLE: your .ipa" --filename="$from/" --file-filter="iOS app (*.ipa) | *.ipa *.IPA" 2>/dev/null ;;
            kdialog)
                kdialog --title "$TITLE" --msgbox "$text" 2>/dev/null || return
                kdialog --title "$TITLE: your .ipa" --getopenfilename "$from" "*.ipa *.IPA|iOS app (*.ipa)" 2>/dev/null ;;
            *) echo "$TITLE: run it with REVS_IPA=<your .ipa> the first time (no zenity or kdialog found)" >&2 ;;
        esac
    fi
}

# Progress window while setup runs; reads "progress <0..1> <text>" lines on stdin.
# Writes $STATE/wrong-input (the reason) when the .ipa isn't the supported game.
progress_ui() {
    # A closed progress window must not stop the setup: keep reading.
    trap '' PIPE
    shown=
    while IFS= read -r line; do
        case $line in
            "progress "*)
                rest=${line#progress }
                f=${rest%% *}
                text=${rest#* }
                if [ -n "$REVS_HIDDEN" ]; then
                    echo "setup: $line" >&2
                    continue
                fi
                # "Already built" alone: no window at all.
                if [ -z "$shown" ] && [ "$f" = "1.000" ]; then
                    continue
                fi
                shown=1
                pct=$(awk -v f="$f" 'BEGIN { printf "%d", f * 100 }')
                if [ -n "$MAC" ]; then
                    printf '%s\t%s\n' "$pct" "$text" > "$STATE/progress.tmp" && mv "$STATE/progress.tmp" "$STATE/progress"
                else
                    printf '%s\n# %s (%s%%)\n' "$pct" "$text" "$pct"
                fi
                ;;
            "wrong-input ipa "*)
                printf '%s\n' "${line#wrong-input ipa }" > "$STATE/wrong-input"
                ;;
        esac
    done
}

# The window itself: zenity / kdialog on Linux, a small Cocoa window (JXA) on macOS.
progress_window() {
    if [ -n "$REVS_HIDDEN" ]; then
        cat >/dev/null
        return
    fi
    if [ -n "$MAC" ]; then
        cat >/dev/null
        return
    fi
    case $(linux_ui) in
        zenity)
            zenity --progress --title="$TITLE" --text="Setting up the game" --percentage=0 --auto-close --no-cancel --width=480 2>/dev/null
            ;;
        kdialog)
            ref=$(kdialog --title "$TITLE" --progressbar "Setting up the game" 100 2>/dev/null)
            svc=${ref%% *}
            obj=${ref#* }
            while IFS= read -r l; do
                case $l in
                    "# "*) qdbus "$svc" "$obj" setLabelText "${l#\# }" >/dev/null 2>&1 ;;
                    *) qdbus "$svc" "$obj" Set "" value "$l" >/dev/null 2>&1 ;;
                esac
            done
            qdbus "$svc" "$obj" close >/dev/null 2>&1
            ;;
        *) cat >/dev/null ;;
    esac
}

# macOS: the progress window runs beside the setup, reading $STATE/progress.
mac_window_start() {
    [ -n "$MAC" ] && [ -z "$REVS_HIDDEN" ] || return
    rm -f "$STATE/progress" "$STATE/done"
    REVS_PROGRESS_DIR=$STATE REVS_TITLE=$TITLE osascript -l JavaScript "$BIN/progress-mac.js" >/dev/null 2>"$STATE/progress-window.log" &
    WINDOW_PID=$!
}

mac_window_stop() {
    [ -n "$WINDOW_PID" ] || return
    : > "$STATE/done"
    sleep 1
    kill "$WINDOW_PID" 2>/dev/null
    WINDOW_PID=
}

# --- compiler ----------------------------------------------------------------

CC_ARG=
if [ -n "$MAC" ]; then
    # Xcode's Command Line Tools give cc. Ask xcode-select first: calling cc
    # without them only pops up Apple's installer with no word from us.
    need_cc() {
        xcode-select -p >/dev/null 2>&1 && [ -x "$(xcode-select -p)/usr/bin/clang" ] || [ -x /Library/Developer/CommandLineTools/usr/bin/clang ] \
            || xcrun --find clang >/dev/null 2>&1
    }
else
    # Bundled Zig (zig cc) in the AppImage; else the system's cc.
    if [ -x "$BIN/../zig/zig-cc" ]; then
        CC_ARG=--cc=$(cd "$BIN/../zig" && pwd)/zig-cc
        export ZIG_GLOBAL_CACHE_DIR="$DATA/zig-cache"
        export ZIG_LOCAL_CACHE_DIR="$DATA/zig-cache"
    fi
    need_cc() {
        [ -n "$CC_ARG" ] || command -v "${CC:-cc}" >/dev/null 2>&1
    }
fi

# Zig starts itself again for each file, by the path Linux gives for the running
# program. In a mounted AppImage that path can turn into "zig (deleted)" and the
# compile fails, so a copy outside it does the work: in the cache folder, which
# is deleted with it. $1: the game folder, $2: the .ipa given, if any. Nothing
# is copied when revs-prepare has nothing to compile.
zig_outside() {
    [ -n "$CC_ARG" ] || return
    if [ -f "$1/$LIB" ] && [ "$(cat "$1/rc_game.version" 2>/dev/null)" = "$VERSION" ] && [ -f "$1/recomp/images.json" ]; then
        if [ -z "$2" ] || [ ! -f "$1/game.ipa" ] || cmp -s "$2" "$1/game.ipa"; then
            return
        fi
    fi
    rm -rf "$ZIG_LOCAL_CACHE_DIR/zig"
    if mkdir -p "$ZIG_LOCAL_CACHE_DIR" && cp -R "$BIN/../zig" "$ZIG_LOCAL_CACHE_DIR/zig"; then
        CC_ARG=--cc=$(cd "$ZIG_LOCAL_CACHE_DIR/zig" && pwd)/zig-cc
    else
        # No room, most likely: the one in the AppImage may still do.
        rm -rf "$ZIG_LOCAL_CACHE_DIR/zig"
    fi
}

# --- started by RecompLauncher ------------------------------------------------

# Its setup step.
launcher_prepare() {
    out=
    ipa=
    for a in "$@"; do
        case $a in --out=*) out=${a#--out=} ;; --ipa=*) ipa=${a#--ipa=} ;; esac
    done
    # A game this same release built needs no compiler: it is kept.
    if [ "$(cat "$out/rc_game.version" 2>/dev/null)" != "$VERSION" ] && ! need_cc; then
        # The launcher shows the last lines: one that says what to do.
        if [ -n "$MAC" ]; then
            echo "Setup needs Apple's Command Line Tools. Open Terminal and run \"xcode-select --install\". Once they are installed, set the game up again."
        else
            echo "Setup needs a C compiler (cc) and none was found."
        fi
        exit 1
    fi
    if [ -z "$CC_ARG" ]; then
        exec "$BIN/revs-prepare" "$@"
    fi
    # Zig's cache (about 240 MB) is only scratch: in the launcher's temp folder,
    # which it empties, else next to the game and deleted here.
    if [ -n "$RECOMPLAUNCHER" ] && [ -n "$TMPDIR" ]; then
        export ZIG_GLOBAL_CACHE_DIR="$TMPDIR/zig-cache" ZIG_LOCAL_CACHE_DIR="$TMPDIR/zig-cache"
        zig_outside "$out" "$ipa"
        exec "$BIN/revs-prepare" "$@" "$CC_ARG"
    fi
    export ZIG_GLOBAL_CACHE_DIR="$out/zig-cache" ZIG_LOCAL_CACHE_DIR="$out/zig-cache"
    zig_outside "$out" "$ipa"
    "$BIN/revs-prepare" "$@" "$CC_ARG"
    status=$?
    rm -rf "$out/zig-cache"
    exit $status
}

for a in "$@"; do
    case $a in --out=*) launcher_prepare "$@" ;; esac
done
case $1 in
    "" | -*) ;;
    *) exec "$BIN/revs-run" "$@" ;;
esac

# --- setup -------------------------------------------------------------------

mkdir -p "$GAME" "$STATE" "$DATA/home" || { say_error "Can't create $DATA"; exit 1; }

# The files setup leaves for the game to read. Without one of them the game only
# says to run setup again, so that is done here: revs-prepare puts back what is
# missing, from the player's copy (asked for again if that is what is gone).
files_there() {
    for f in game.ipa recomp/images.json dylibs/libgcc_s.1.dylib dylibs/libstdc++.6.0.9.dylib dylibs/libsqlite3.dylib; do
        [ -f "$GAME/$f" ] || return 1
    done
}

# Setup runs unless this package already finished it.
if files_there && [ -f "$GAME/$LIB" ] && [ "$(cat "$GAME/rc_game.version" 2>/dev/null)" = "$VERSION" ] && [ -f "$GAME/textures/upscaled.txt" ]; then
    :
else
    if ! need_cc; then
        if [ -n "$MAC" ]; then
            say_error "Setup needs Apple's Command Line Tools (the C compiler). Open Terminal, run:

xcode-select --install

then start the game again once they are installed."
        else
            say_error "Setup needs a C compiler (cc) and none was found."
        fi
        exit 1
    fi
    # One setup at a time: its window may be closed while it goes on.
    # (By name too: after a crash the number may be another program's.)
    if [ -f "$STATE/running" ] && ps -p "$(cat "$STATE/running")" -o args= 2>/dev/null | grep -q -e AppRun -e revs-launcher; then
        say_error "Setup is already running. The game starts by itself when it is done."
        exit 1
    fi
    echo $$ > "$STATE/running"
    trap 'rm -f "$STATE/running"' EXIT
    while :; do
        IPA_ARG=
        if [ ! -f "$GAME/game.ipa" ]; then
            ipa=$(pick_ipa)
            [ -n "$ipa" ] || exit 0
            IPA_ARG=--ipa=$ipa
        fi
        rm -f "$STATE/wrong-input" "$STATE/status"
        mac_window_start
        zig_outside "$GAME" "${IPA_ARG#--ipa=}"
        { "$BIN/revs-prepare" "--out=$GAME" ${IPA_ARG:+"$IPA_ARG"} ${CC_ARG:+"$CC_ARG"} 2>"$STATE/prepare.err"; echo $? > "$STATE/status"; } \
            | progress_ui | progress_window
        mac_window_stop
        status=$(cat "$STATE/status" 2>/dev/null)
        # Zig and its cache (about 400 MB) are only for the compile.
        [ -z "$CC_ARG" ] || rm -rf "$DATA/zig-cache"
        if [ "$status" = 0 ]; then
            break
        fi
        if [ -f "$STATE/wrong-input" ]; then
            say_error "$(cat "$STATE/wrong-input")

Choose your unedited Resident Evil: The Mercenaries VS. 1.10.10 .ipa (Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa)."
            # The given file won't get better: no second try with it.
            [ -z "$REVS_HIDDEN$REVS_IPA" ] || exit 1
            continue
        fi
        where=
        [ -f "$GAME/prepare.log" ] && where="

The full log is in:
$GAME/prepare.log"
        why=$(head -n 20 "$STATE/prepare.err" 2>/dev/null | sed '1s/^setup failed/Setup failed/')
        say_error "${why:-Setup stopped before it was done. Start the game again to go on with it.}$where"
        exit 1
    done
    # (The game takes this process over, so EXIT won't come.)
    rm -f "$STATE/running"
fi

cd "$DATA" || exit 1
exec "$BIN/revs-run" "$GAME" "--home=$DATA/home" "$@"
