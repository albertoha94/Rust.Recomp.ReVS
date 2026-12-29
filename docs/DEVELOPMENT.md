# Development notes

How the port works, for development. For building and playing, see `README.md`.

- **Feature reference:** the touchHLE patches this port replaces (game patches v11-v17 and the touchHLE controller
  features), rebuilt as port code; see `docs/FEATURES.md`.
- An unpacked `.ipa` that touchHLE has patched is **not** original. Don't use it as input.

## Releases

A release must never hold game code, so the runner is split in two:

- `revs-run --features dll` (built in CI) has no game code. At start it loads `rc_game.dll` (`librc_game.so` on
  Linux) from the build folder (`src/game.rs`); the C and the runner meet through a tiny interface:
  `rc_dll_init` hands the DLL the runner's `rc_import` / `rc_miss` / `rc_trace`, and the runner takes
  `rc_lookup`, `rc_trap` and the coverage table (`rc_cov_ptr`). `rc_cpu_size` and the ABI number catch a DLL made
  for another runner. Developer builds (no feature) still link the C in, as before.
- `revs-prepare` (`tools/revs-prepare`) is the setup step: copies the `.ipa` into `--out` (`game.ipa`), runs the
  bundled `revs-analyze` (functions for the game and the three libraries, `recompile`), rewrites `images.json` with
  paths relative to `--out` (the runner resolves relative paths against the build folder), compiles the C with the
  bundled clang (`-O2 -ffp-contract=off -DRC_NATIVE -DRC_DLL`, 8 at a time) and links `rc_game.dll`. It prints
  `progress <0..1> <text>` lines for RecompLauncher and logs to `<out>/prepare.log`. Without `--ipa` it
  finds the file itself (below). It writes `rc_game.version` next to the DLL; run again by the same release with the same `.ipa`,
  it keeps the DLL and only does the images. Last, it runs `revs-run <out> --prepare-textures` (`src/esrgan.rs`):
  every 2D and 3D image from the `.ipa` to `textures/dump` (`mcts.rs`), the ones in `tools/textures.txt` 4x with
  the bundled Real-ESRGAN into `textures/load` (the models and names of `tools/upscale-textures.ps1`; small ones
  first; no console window), `textures/upscaled.txt` written, `dump` deleted. The manifest's `prepare.done` lists
  `upscaled.txt`, so RecompLauncher runs setup again until it exists. If Real-ESRGAN fails on the first image (no
  Vulkan), the marker says `real-esrgan: off` and the built-in upscaler does the 2D images at run time.
- **Setup by hand (issue #2):** `revs-prepare` without `--ipa` picks the `.ipa` in `src/find.rs`: a file given as a
  plain argument (Windows passes a dropped file so), else the kept `game.ipa`, else the first `*.ipa` in `--out` or
  next to the program that passes `ipa::check_game`. This happens before anything of an earlier setup is removed. A
  kept `game.ipa` that fails the check stops setup, with a message: it may be the player's own file, so it is only
  replaced when a file is given with `--ipa` or dropped. The copy is made as `game.ipa.tmp` and renamed, so a copy cut
  short never looks finished. `revs-run` without a folder uses `game` next to it if setup made the game there
  (`main.rs` `default_folder`; `dll` builds only), else `build` as before.
- **Double-clicked programs** (`revs-analyze/src/console.rs` `hold_window`): both wait for Enter before the window
  closes (setup always, `revs-run` when it can't start), only without any `--option`, with input, output and errors all
  on a real terminal, and when that window is theirs alone (Windows: the only process on a console that isn't hidden;
  Linux: leader of the terminal's session, not over SSH; macOS: never, Terminal keeps its window). A launcher must
  therefore go on passing at least one `--option`. On Linux a double-click may give no terminal at all: the message is
  then only in `game/prepare.log`.
- `tools/release/trim-llvm-mingw.py` cuts llvm-mingw down to clang, lld and the 17 headers / 13 libraries a probe
  build of the runtime uses (133 MB, 50 MB zipped). `tools/release/package.py --realesrgan=<folder>` copies
  `realesrgan-ncnn-vulkan.exe`, `vcomp140.dll` and the two models setup uses (`x4plus`, `x4plus-anime`; checked by
  SHA-256) into `realesrgan/` with their licences (`realesrgan/LICENSE.txt`). It makes
  `Rust.Recomp.ReVS-v<version>-windows-x64.zip` and refuses a developer `revs-run` or anything made from a game.
  `tools/release/recomplauncher.json` is the launcher manifest (`@VERSION@` filled in).
- **macOS and Linux (Steam Deck) packages** (after Rust.Recomp.RE4's): `tools/release/package-unix.sh <version>`, run on
  the machine the package is for. Linux: an AppImage with Zig 0.17.1 inside (SteamOS has no C compiler; `zig cc` is
  given to revs-prepare as `--cc`), the static type2 runtime (no FUSE 2 needed); in a distrobox without `file` it stops
  after laying the files out, and `--appimage` on the host finishes it. macOS: a `.dmg` and a zip for RecompLauncher
  with an ad-hoc signed app; the player's Command Line Tools compile the game. Third-party parts go to
  `build/release-deps` at fixed versions, checked by SHA-256. `tools/release/unix/launcher.sh` is the app's program /
  the AppImage's `AppRun`: it asks for the `.ipa` (zenity, kdialog or osascript), shows setup's progress in a window
  and any error in a dialog, then starts `revs-run`. Data: `~/.local/share/Rust.Recomp.ReVS` or
  `~/Library/Application Support/Rust.Recomp.ReVS` (`game/`, `home/`). Setup runs again when `rc_game.version` isn't
  what `revs-prepare --build-id` printed when the package was made. With RecompLauncher's arguments it only passes
  them on. Tests: `REVS_DATA`, `REVS_IPA`, `REVS_HIDDEN=1` (no dialogs), see the script. Zig is copied out of the
  AppImage first: started from the mount, its own path can turn into "zig (deleted)" and a compile fails.
- `.github/workflows/release.yml` makes the Windows zip and a GitHub pre-release on a `v*` tag (not the other packages: upload those by hand).
- **The icon** (revs-analyze `icon.rs`): the game's is the .ipa's `iTunesArtwork` (a 512 x 512 JPEG at the top of
  the .ipa; the app's own `resVS_L.png` is 114 px). Every build sets it as the window's icon at start (window.rs
  `set_icon`, 64 px, from the player's .ipa: no game file is kept). A developer build also embeds it in the exe
  (build.rs `exe_icon`: the .ipa `build/image.json` names, an RT_GROUP_ICON of 16-256 px in a `.res` the MSVC
  linker takes). The release (`--features dll`) is built without it: its exe keeps the default icon. The AppImage
  has the port's own drawing (`unix/icon.svg`), the macOS app none. `jpeg-decoder` (no default features) decodes it; it is in
  the release's runner too, for the window icon.

Checked by hand (2026-11-22): the zip unpacked into a new folder, setup with only Windows' own folders on PATH
(35 s on 20 threads), menus and a Training match (walk, aim, fire), and setup again without `--ipa`.

## Status

| Phase | | |
|---|---|---|
| 0 | Repo + function map | done |
| 1 | Analysis: jump tables, vtables, ObjC methods, call graph | done |
| 1b | Indirect-call targets, SjLj landing pads per function, C++ classes | done |
| 2 | ARM/Thumb → C recompiler, checked function by function against touchHLE | in progress: ARM, Thumb, VFP, NEON done; rare cases left |
| 3 | Native layer for the 371 imported OS functions (clean native, SDL) | in progress: menus, sound, saves and touch work; a Training match starts (characters not skinned yet) |
| 4 | Native boot: menu → match → saves → Local Match → other platforms | in progress: saves, controller, Local Match, Linux build work; macOS to check |
| 5 | Readable C++, system by system (timing first, for true 60 fps) | |


## Tools

Rust workspace; build with `cargo build --release`.

### Linux and macOS

`tools/build-unix.sh <game.ipa> [dylibs folder]` runs the whole pipeline below (function maps for the
game and the three libraries, `recompile`, `cargo build`) and leaves `target/release/revs-run`; run it with
`target/release/revs-run build`. Generated files go to `build/` as on Windows. The analyzer writes the same C on
every system (checked: byte-identical on Windows and Linux).

Needs Rust (rustup), CMake and a C compiler; SDL3 is built from source (bundled).
- **Linux (Debian / Ubuntu):** `build-essential cmake pkg-config` and SDL's headers: `libasound2-dev libpulse-dev
  libpipewire-0.3-dev libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxfixes-dev libxi-dev libxss-dev libxtst-dev
  libxkbcommon-dev libwayland-dev libdecor-0-dev libdrm-dev libgbm-dev libgl1-mesa-dev libgles2-mesa-dev libegl1-mesa-dev
  libdbus-1-dev libibus-1.0-dev libudev-dev libusb-1.0-0-dev` (the last one for the Switch 2 Pro Controller).
- **macOS:** the Xcode command line tools (`xcode-select --install`) and CMake (`brew install cmake`).

Differences from Windows: `--watchdog` still stops a stuck run and names the last OS call, but host code offsets
print as 0 (the thread sampler is Windows-only); the guest's 4 GiB is one `mmap` (`MAP_NORESERVE`). The repo's
`.cargo/config.toml` sets `CMAKE_POLICY_VERSION_MINIMUM=3.5` (CMake 4 refuses old projects' minimum) and C17 for
Linux targets (GCC 15 defaults to C23, which older C sources predate); the script sets
`CMAKE_GENERATOR="Unix Makefiles"` over the file's Visual Studio generator. The generated C is compiled with
`-ffp-contract=off` on gcc / clang: the game's VFP multiplies and adds round separately, and fusing them on ARM
hosts (Apple Silicon) would change results and let a Local Match drift between a Mac and a PC.

```
target\release\revs-analyze functions <game.ipa | unpacked Payload folder> [out_dir]
```

Reads the executable (first Mach-O slice; all project addresses refer to it) and writes to `out_dir` (default
`build/`):
- `functions.json`: every function start (from the symbol table, `bl`/`blx` targets and ARM prologues) with size,
  ARM/Thumb, name, demangled name, subsystem, and where the start came from.
  It also holds the call graph: direct calls, tail calls, OS imports called, caller count, indirect
  calls/jumps, switch count, whether the address is stored anywhere, and SjLj landing pads (extra entry
  points the exception unwinder jumps to).
- `imports.json`: each stub / pointer slot and the OS symbol it reaches.
- `objc_methods.json`: every Objective-C method (name, address, mode).
- `vtables.json`: every C++ vtable (`__ZTV` symbols) with its slots, per base class.
- `switches.json`: every jump table (ARM `add pc`/`ldr pc`, Thumb `tbb`/`tbh`/`mov pc`) with its case targets.
- `code_pointers.json`: words that point into code (data, vtables, pc-relative loads) and what they hit.
- `classes.json`: every C++ class from its typeinfo, with its bases and vtable.
- `indirect_calls.json`: every call/jump through a register: `virtual` (vtable slot, with the number of
  functions that can sit there), `field` (function pointer in a struct), `game_via_slot` / `import`
  (through a pointer slot, with the target), `global`, `computed`, or `unknown`.

It prints a summary: counts and code size per subsystem, call-graph totals, and consistency checks
(switch cases outside their function, call/target mode mismatches, tail calls into mid-function), which
should all be 0. HUD (`GM_CtrlLyt_`) is separate from the rest of the
match code. Library groups (`lib:c++`, `lib:openssl`, `lib:zlib`) and `drop:*` show what won't be recompiled or
will be replaced; see `docs/FEATURES.md`.

### Recompiler

```
target\release\revs-analyze recompile <game.ipa> [build_dir] [leaf|all]
```

Needs `functions.json` and `switches.json` from `functions` in `build_dir`. Turns each game function into one C
function `rc_f_<addr>(Cpu*)` that works on the guest registers and the guest's 4 GiB memory, the same layout
touchHLE uses. A whole function is translated or rejected (with a reason). Writes to `build_dir/recomp/`:
- `rc_funcs_NNN.c`, `rc_table.c`: the C (generated from your `.ipa`, never commit it).
- `translated.json`, `failed.json`: what was translated, and why the rest wasn't.

`leaf` (default) keeps only functions that call nothing; `all` keeps every translated function, with calls going
straight to the other translated C (and a trap for anything not translated). It prints coverage and the reasons for
rejected functions. VFP (floating point) follows the ARM rules with touchHLE's FPSCR (0: round to nearest,
denormals kept, NaNs propagated). NEON: only `vadd`/`vsub`/`vmul.f32` on d registers, which is all the game uses;
they follow NEON's fixed rules (flush denormals to zero, default NaN). Thumb (16- and 32-bit): most instructions are
re-encoded as their ARM twin and share the ARM translation; pc-relative forms, IT blocks (translated as one unit),
`cbz`/`cbnz`, `tbb`/`tbh`, `mov pc` branch tables (`addw`/`adr` base, `b.w` entries, from `switches.json`) and
Thumb immediates have their own code. Thumb functions are also listed in
`translated_thumb.json`.

```
cargo build --release -p revs-check
target\release\revs-check <game.ipa> [build_dir] [inputs_per_function] [only: addr | list.json]
```

Compiles the generated C into the checker and links touchHLE's dynarmic (the ARM CPU touchHLE runs the game on;
build touchHLE in release first, or set `TOUCHHLE_DYNARMIC_OUT`). For each function and each random input, it runs
the original code on dynarmic and then the C, from the same registers and memory, and compares registers, flags and
every memory page either one wrote (Windows write watch). Written pages are put back between runs, so no run sees
another's writes. VFP registers and FPSCR are compared too; Thumb functions start in Thumb state. dynarmic may only fetch code from the game's `__text`;
a run that reaches an OS import stub, or jumps into data, stops there and that input isn't compared. Failures go to
`build_dir/recomp/check_failures.txt`, passing functions to `check_passed.json`. `REVS_TRACE=1` prints each
function. When both sides stop at the same OS import stub, the state there is compared (everything up to the call
and its arguments).

#### Real inputs (recordings)

Random inputs leave many functions unchecked (loops, wild pointers). A recording gives real ones:

```
py tools\record\make_record_ipa.py <game.ipa> <touchHLE-fixed BioVS_en executable>
powershell -File tools\record\record.ps1 -Name match -Seconds 180
target\release\revs-check <game.ipa> build 4 --replay=build\record_match.bin
```

- `make_record_ipa.py` builds `build/record_game.ipa`: your `.ipa` with the early touchHLE-fixed executable
  (the unedited game doesn't boot in touchHLE). The checker still runs the original code from your `.ipa`.
- `record.ps1` runs a patched touchHLE (`-TouchHLE <checkout>`, default `touchHLE-src` next to this repository;
  `src/revs_record.rs`, only active with
  `REVS_RECORD` set) on the sandbox save of player 9. It puts a `bkpt` on every translated function (the 2-byte
  Thumb one on Thumb functions, from `translated_thumb.json`); on a hit it
  writes the pages changed since the last sample, then the CPU state, and continues. Replaying the file rebuilds the
  exact memory at every sample. Up to 4 samples per function; stops after `-Seconds` or `-MaxMB`.
- `--replay=` uses those samples instead of random inputs (`inputs_per_function` = most samples per function).
- Recordings hold game memory: they stay in `build/`.

### Native runner (Phase 3)

The game links libstdc++, libgcc and SQLite. They come from touchHLE's open-source ARM builds
(`build\dylibs`, downloaded by the build scripts; not game content) and are recompiled with the game. Map each library once
(`--base=` moves a library built for address 0, applying its rebase table), then recompile everything together:

```
set D=build\dylibs
target\release\revs-analyze functions %D%\libgcc_s.1.dylib build\lib\libgcc --base=0x700000
target\release\revs-analyze functions %D%\libstdc++.6.0.9.dylib build\lib\libstdc++ --base=0x800000
target\release\revs-analyze functions %D%\libsqlite3.dylib build\lib\libsqlite3
target\release\revs-analyze recompile <game.ipa> build all --lib=build\lib\libgcc --lib=build\lib\libstdc++ --lib=build\lib\libsqlite3
cargo build --release -p revs-run
target\release\revs-run build [--strict] [--watchdog=N]
```

`recompile` writes one set of C files and one function table for all images. `translated.json` stays game-only (the
checker and recorder use it), `translated_libs.json` lists the library functions, and `images.json` lists what the
runner loads and where.

Runs the recompiled game without an ARM emulator. Its build compiles the same generated C as the checker, in native
mode. It loads every image from `images.json` into a 4 GiB guest block, links them like dyld (each import goes to a
library export by name, else to a native OS function, else OS data goes to a zeroed host block), then runs the static
initialisers (libraries first) and `main`. It lists every OS function they call, in first-use order, with whether it
has a native version yet (`src/os.rs`). Without a native version a call returns 0;
with `--strict` it stops there. The generated C calls OS functions through `rc_import` and unknown addresses through
`rc_miss`, which each host provides (the checker's versions stop the run, as before).

Objective-C (`src/objc.rs`) works on the game's own ObjC2 metadata in guest memory. Each Apple class the game links
against (`_OBJC_CLASS_$_UIView`, ...) gets a real 32-bit class object in the runtime area (0xD0000000), so the
game's classes sit on top of it unchanged. Selectors are made unique by name. `objc_msgSend` looks up the class
chain: the game's methods and categories first, then the native methods. `UIApplicationMain` reads `NSMainNibFile`
from the .ipa's Info.plist and loads that nib (NIBArchive) like UIKit: objects get `initWithCoder:` from a native
decoder, and outlets are connected by setter or ivar. Then it sends the delegate's launch message. Any message with
no implementation is listed as `-[Class selector]` in first-use order and returns nil.

Some libgcc helpers (integer division, soft-float) are hand-written ARM that isn't translated. They run natively
(`os::OVERRIDE`), also when libgcc calls them itself. Untranslated functions' stubs go through `rc_miss` for this.
Files and sound (Phase 3.5). `src/fs.rs` gives the game an iOS sandbox: `HOME/BioVS_en.app` is the bundle, read
straight from your .ipa (read-only, nothing extracted), and `HOME/Documents`, `Library`, `tmp` are the port's own
folder (`--home=DIR`, default `build/home`; never a touchHLE save). POSIX calls and stdio share one descriptor table
(`FILE` is Darwin's layout, descriptor at +14). `src/nsfile.rs` has NSBundle, NSFileManager, NSFileHandle, NSData,
the NSString path methods, `NSSearchPathForDirectoriesInDomains`, and fills the OS data constants the game reads
(NSString keys, `__stderrp`, `CGAffineTransformIdentity`). `src/audio.rs` feeds an SDL3 audio stream (44.1 kHz stereo)
from the run loop: sound effects come from the game's own RemoteIO render callback (two buffers at the hardware rate,
like touchHLE does for this engine), music from AVAudioPlayer with the MP3 decoded by symphonia. `--mute` keeps the
sound running but silent (for test runs).

Touch (`src/touch.rs`): the left mouse button is one finger. A click is turned back into the game's portrait points
by undoing the rotation the frame is drawn with, hit-tested from the key window, and sent as
`touchesBegan/Moved/Ended:withEvent:` with a UITouch in an NSSet (NSSet, NSEnumerator and fast enumeration are
native). `--tap=F:x,y` presses at presented frame F and releases 3 frames later, at (x, y) in landscape game points
(480 x 320), for scripted test runs.

Graphics and UIKit (Phase 3.4). `src/window.rs` opens an SDL3 window (the sdl3 crate, SDL built from
source) with a desktop OpenGL 2.1 compatibility context. `src/gles/` is touchHLE's OpenGL ES 1.1 layer on top of it
(`gles1_on_gl2.rs`, `gles_generic.rs`, `util.rs`, copied unchanged apart from paths, MPL-2.0 headers kept), with the
PVRTC decoder from `vendor/PVRTDecompress` (MIT). `src/gfx.rs` connects the game's GL imports to it, gives the
iPod touch GL strings, and presents: the 320x480 renderbuffer is drawn into the 960x640 window, rotated for the
`UIInterfaceOrientation` in Info.plist. `src/uikit.rs` has the UIKit/Foundation classes the game uses at start
(UIView/UIWindow/UIViewController from the nib, CAEAGLLayer, EAGLContext, NSTimer, NSRunLoop,
NSNotificationCenter, NSNumber, NSDictionary, ...) and the run loop: after launch it fires due timers (the game's
`-[Bio4AppView onTick]`) until the window closes.

The matrix-palette (skinning) calls touchHLE can't do are skipped, the same calls RE_VS v7-v9 NOP for touchHLE.

```
target\release\revs-run build --frames=60 --screenshot=build\frame.bmp --watchdog=60
```

`--frames=N` stops after N presented frames, `--screenshot=` saves the last one (game output: it stays in `build/`).
`--watchdog=N` stops a run after N seconds and says where it is: the last OS calls, the host code the main thread is
in (named with the linker map), the UI log and the timers.

At the end of a run the reason it ended is printed again as the last line (`end of run: ...`), so it is never
scrolled away. A timer the game re-arms every tick is logged once.

First match (2026-11-16). Starting Single Player > Training stopped twice at untranslated code:
- 0x18698 used `uxtb16`. The recompiler now does the packed extends `sxtb16` / `uxtb16` (and the
  `sxtab16` / `uxtab16` add forms, lane by lane), ARM and Thumb.
- 0x2e7f20 and 0x2e0b68 are functions only reached through pointers: leaf float helpers in tables near
  0x382300, and qsort comparators held in a literal pool. `functions` now also accepts a pointer as a start
  when the code before it ends (maybe followed by its literal pool) and the target is an unconditional
  instruction (`code::leaf_boundary`); pool words additionally need a real return before, no branch to the
  target inside its function, no landing pad, no `nop` (`code::literal_leaf_boundary`). 28 new starts, 12,035
  of 12,035 game functions translated; checker 13,438 pass, 0 differ.
- `gettimeofday`, `localtime_r` and `gmtime_r` are native (UTC).
The match then runs (Docks, scoreboard, HUD). Characters draw wrong: the skinning (matrix palette) arrays are
still skipped.

Debug switches (environment variables): `REVS_PROFILE=N` with `--watchdog` adds N samples of where the main thread
is (host offsets; name them with the linker map, `rc_f_<addr>` is a game function). `REVS_GLDEBUG=1` prints one
line per distinct `glDrawElements` (vertex pointer, index count) with the bounding box of the vertices it uses and
where its centre lands on screen. For the checker, `REVS_TICKS=N` raises the step limit per run (default 50,000);
long loops such as `_mceBoneDeformer_transPoints` need about 20,000,000 to finish on real samples.
`REVS_TRACE_FN=0xADDR,...` prints each call of those game functions (frame, r0-r3, return address; first 2,000
lines; `REVS_TRACE_FROM=F` starts at presented frame F, `REVS_TRACE_VEC=1` adds the 3 floats each argument
points to). `REVS_GLERR=1` prints each game GL call that raises a GL error (the error stays pending for the
game). `REVS_TEXLOG=1` prints every texture upload (GL name, mip level, format, size) and every glTexParameter
(the game uploads level 0 only, no mipmaps, and re-sets the filters on every draw: LINEAR on 3D textures, NEAREST
on most 2D images. Mipmaps with 16x anisotropic filtering were tried on the 3D textures and dropped: at the port's
render scale, which already supersamples, they made no visible difference). `REVS_WATCH=EXPR,...` prints a guest value whenever it changes (checked after each frame; `0xADDR`,
`*0xADDR+0xOFF` through a pointer, `b:` for a byte). Runner flags: `--key=F1-F2:NAME` holds a key (SDL name, e.g.
`W`, `Space`, `Return`, `Left Shift`) from frame F1 to F2 through the controller/keyboard mapping;
`--hold=F1-F2:x,y` keeps a second finger down from frame F1 to F2 (`>x2,y2` drags it there, for
the virtual stick; `--tap` is the first finger, so the two can overlap); `--shots=F1,F2,...` also saves those frames next to `--screenshot` as
`<stem>_F.bmp`; `--coverage=FILE` writes the game functions that ran (`--coverage-from=F`: only from presented
frame F on); `--dump=F:FILE` writes guest memory (image below 0x400000 and the used heap) after frame F, as
`REVSDMP1` then regions (u32 start, u32 length, bytes).

Skinning is done on the CPU by the game (`_mceBoneDeformer_transPoints` & co., checked on the match recording:
19 pass, 0 differ); `_hwalDrawMP_ES1` (the GL matrix-palette path) is never called, so the skipped palette calls
don't matter. In the first Training match Chris's body draw is not issued (his head piece and knife are), and the
timer and pause button were missing, unlike touchHLE: the match never started.

Match start fixed (2026-11-16): the game's clock was wrong. `GM_CtrlParam` keeps the match time in ms from
`net::GetMicroTime` (`mach_absolute_time` divided with `__udivdi3`). libgcc's `__udivdi3` calls libgcc's own
`__udivsi3` directly, and that hand-written ARM translates wrong, so the clock read about 49 days (sometimes
going backwards). The Training events wait on the clock (`_Check_Cond_TimeElapsed` / `_TimeLeft`), so the
event that calls `EnableInput(1)` never fired: no touch buttons, start message or timer. `__udivdi3`,
`__divdi3`, `__umoddi3` and `__moddi3` are now native. The match now starts like in touchHLE (Hunnigan's
message, virtual pad and action buttons, timer, pause). Menus run at real speed now, so automated taps need
new frames: title 400, Single Player 560, Training 700, OK 1000, lobby OK 1400 (match from about 1460).

Chris's body fixed (2026-11-16): our frame present (drawing the renderbuffer to the window) ran
`glPopAttrib`, and the desktop driver gives `GL_INVALID_OPERATION` for it every frame. Nothing read that
error, so it was still pending when the game created a texture: `_hwalCreateTexture_ES1` checks
`glGetError` right after `glGenTextures` and gives up on any error. Chris's 512 x 512 body texture is the
first one the match creates, so `__mceTexture_createGLTexture` failed, the element setup returned an error
and `__mceGraphics3D_drawMesh` skipped the mesh (his head piece and weapons had textures from the menus).
Present now leaves no GL error (it clears its own and keeps one the game left for the game's next
`glGetError`). Chris is drawn whole, like in touchHLE.

Play-test (2026-11-16, Training, scripted input): the stick moves and turns Chris, the gun button aims (laser
sight) and a second tap fires (ammo 50 -> 49), the knife button works, the top button opens the inventory
(Equip / Give / Combine / Discard), pause opens the Quit dialog and Cancel returns. Left idle, a whole match
plays: enemies attack, Chris dies and respawns, the COM players score and get time bonuses, the timer runs out,
MISSION OVER, then Total Results. Not seen as port bugs: the game probes for `3d_*.h2z` files the .ipa does not
have.

Networking (2026-11-20), offline like touchHLE with network access off (`tools/revs-run/src/net.rs`): the
game's online check (Capcom "Cloudia") gets real `SCNetworkReachability` refs whose flags are 0 / false (not
reachable), callbacks and run-loop scheduling are refused, `CFArrayCreateMutable` makes an `NSMutableArray`
(the `CFArray*` calls work on it), `inet_pton` / `inet_aton` parse IPv4, `select` reports nothing ready, and
`socket` / `connect` fail (OpenSSL's `RAND_query_egd_bytes` then skips its entropy-daemon socket; returning 0
would have given it stdin). The Training run now calls no missing OS function.

All game functions translated (2026-11-20): the last six (Cloudia `connectionDidFinish:` and `getRequest`, OpenSSL
`EVP_CipherInit_ex`, `asn1_template_clear`, `GENERAL_NAME_cmp`, `X509_policy_check`) jump through Thumb `mov pc`
branch tables. The analyzer already found most tables; it now also takes a 16-bit `adr` as the table base (two
more tables, 309 in all), and the Thumb translator turns `mov pc` into a `switch` on (register - table) / 4.
`recompile` now translates 12,035 of 12,035 game functions. revs-check (200 random inputs each): 4 pass,
0 differ; `connectionDidFinish:` and `X509_policy_check` never returned on dynarmic with random inputs (not
compared). None of the six runs in the recordings or in Training (online and certificate code).

Saves (Phase 4 milestone 3, 2026-11-20): the port reads and writes the same save as touchHLE (the game writes it
itself: `Documents/savevs7.dat` + `cloudiaDatabase.db`; touchHLE's preferences plist is an empty dictionary).
Checked on a copy of a touchHLE save: it loads (player name, Auto Help setting), a full Training match writes it
(only the byte changed in the menus differs) and it loads again. To bring a touchHLE save over once:
`revs-run --import-save=<touchHLE_sandbox/jp.co.capcom.biovsus>` (or its `Documents` folder; `tools/revs-run/src/import.rs`)
copies it into the port's home (`--home`, default `build/home`) and then starts the game. The source is only read;
a save already in the home is kept as `Documents.before-import-<unix time>` (Preferences likewise). The two
programs never share one save folder.

Controller and keyboard, step 1 (2026-11-20; `tools/revs-run/src/input.rs`): touch input is multi-finger now (16
fingers, each its own UITouch; the mouse is finger 0). An Xbox-style controller (SDL gamepad, also when
plugged in later) and the keyboard press fingers on the game's touch screen with the user's touchHLE layout.
The layout follows the game's state: gameplay while `GM_CtrlLayout`+0x8c (input on, 0x395598) is set and
`GM_CtrlParam`+0x1da (paused, 0x392462) is clear; menus otherwise (also the pause dialog and MISSION OVER).

| Gameplay | Controller | Keyboard | Touch (landscape points) |
|---|---|---|---|
| move / turn | left stick | W A S D (not with Shift) | stick, centre 73,247, radius 50 |
| knife | right stick press | F | 405,280 |
| inventory | X | Tab | 371,138 |
| pause | Start | Esc | 156,18 |

Aim, fire, interact and reload are not touches since gameplay update stage 1 (2026-11-25; `player.rs`,
`input.rs` `gameplay_actions`). The HUD's buttons are read by `GM_CtrlLyt_Input` (a static object at 0x39299c):
its handlers (`_HdlInput_GunBtn` 0x6beb0, `_KnifBtn`, `_EveBtn`, `_PostBtn`, `_ScopeBtn`, `_Pad`) OR a bit into
+0x24 on a press and +0x28 while held; `Clear_Press` empties them, and the player's states read them
(`_State_Move` 0x148fac reads +0x24 directly). The port ORs the same bits in at the start of the player's step
(`GM_CtrlMain_Player::Main_Mission` 0x14d86c, hooked; earlier the HUD's frame clears them first):

| Bit | HUD source | What the player does |
|---|---|---|
| 0x80 | gun button | aim; while aiming, fire |
| 0x10 | "Post" (shown while aiming; the attaché case and quick equip send it too) | lower the gun |
| 0x20 | event button | interact |
| 0x100 | knife button | knife |
| 0x200 | scope button | scope |
| 0x1 / 0x2 / 0x4 / 0x8 | stick press (direction) | |
| 0x3000 | stick tap | reload (`Set_AC_Reload`, `_State_StandReload`); `_State_Move` tests 0x1000 |
| 0x4000 / 0x8000 / 0x10000 / 0x20000 | stick double flick, directions 1-4 | 0x8000: turn around; 0x4000: Wesker's dash (state 37, `_State_Dash`; tested only when the character check is 2); 0x10000 / 0x20000: dodge left / right while aiming (`_State_AtkAimM` 0x1482f8 tests all four; nothing seen standing) |

The player's state comes from `GM_CtrlMain_Player::_Change_State(this, state)` (0x13b5c8, hooked): 0 move,
1 raise the gun (`_State_AtkAimS`), 2 aim (`_State_AtkAimM`), 6 fire (`_State_AtkMain`), 3 lower
(`_State_AtkAimE`), 8 reload (`_State_StandReload`), 9 / 11 hit (`_State_Damage` / `_State_Down`), 28 a movement
(`_State_MvtPlay`, the turn), 13-18 weapon switches (drawing the knife ends in state 2 with the knife ready).
REVS_PLAYERLOG=1 prints the states, the handlers and the bits sent. Keyboard and mouse: right mouse sends 0x80
when not aiming, else 0x10; left mouse sends 0x80 only in states 2 / 6 (held: 0x80 in +0x28 too), and in a match
touches nothing; E 0x20; R 0x3000. Controller: LT down 0x80, up 0x10; RT like the left mouse; A 0x20; Y 0x3000.
Checked by script in Training: left click ignored before aiming, right click aims, two left clicks fire two
shots, right click lowers the gun, left click ignored again, R reloads, Tab opens and Esc closes the inventory,
E sends 0x20, F draws the knife. The controller side is not tested (no scripted pad); E with something to
interact with is checked in stage 4.

Stage 2 (2026-11-25): the D-pad and Shift + W / S / A / D send the double flicks (forward 0x4000, back 0x8000,
left 0x10000, right 0x20000; `player::FLICK_*`) on a press. The D-pad no longer walks, and W A S D don't walk
while either Shift is down. Checked by script in Training: aiming with Chris, Shift+A dodges left and Shift+D
right (state 28, then back to aiming), Shift+S turns around; with Wesker (character screen: P1 portrait, right
arrow twice), Shift+W dashes (state 37) standing and after a right click. The D-pad is not tested (no scripted
pad).

Stage 3 (2026-11-25), weapon swap: LB / wheel up takes out the previous main weapon, wheel down the next (RB too, until the quick inventory of 2026-12-23)
(`player::swap`, `Input::Wheel`; `--key=F1-F2:Wheel Up` / `Wheel Down` script one notch). `GM_CtrlParam` (0x392288)
is also the player's attaché case (`BioVS_GameAttacheCase`): 10 `Bio4_ItemNode` slots of 0x2c bytes from +4 (prev,
next, item, count), +0x1c4 the slot of the gun in hand and +0x1c8 the knife's (`GetEqpWeapon` 0x10f828). An item
(0x14-byte entry) has +0xc the type (0 weapon) and +0xd the weapon kind; grenades have +0xe 1. Main weapons: type 0,
+0xe 0, not the knife slot, i.e. Chris handgun / shotgun, Jill handgun / machine gun, Wesker handgun / magnum /
shotgun (case order). The quick-equip ring (`GM_CtrlLyt_QuickEqp::Frame`) equips with
`GM_CtrlMain_Player::Equip(player, slot)` (0x13b454), which only stores the slot in player +0x15c when that is -2
(none waiting) and the player isn't dying; the port writes +0x15c the same way at `Main_Mission`, in states 0 and
2 only. The player then runs state 32 (`_State_Obj_Equip`). Checked by script with Wesker: wheel down three times
cycles handgun, magnum, shotgun, handgun (HUD icon and count follow); wheel up goes back; while aiming the swap
works and ends with the gun down. With grenades in hand, either direction takes out the first main weapon (the
starting handgun; checked with Chris). Chris and Jill checked by the user. LB / RB not tested (no scripted pad).

Stage 4 (2026-11-25), interact prompt (`lyt.rs` `event_prompt`, `actions::prompt`): the touch buttons stay
invisible (alpha 0, "Icon Transparency"), but while the action message window (`MesWinAct`, the grey bar with
"Examine", "Take"...; 232 x 33 at 124,125) is up, the event button's picture (`ActBtn_Event` > `Img`; the game sets
its sheet area for the action, `Set_EveBtn`) gets alpha 255 and no tint (the game greys it: +0xac 6b6b6bff; its
`Effect` glow is ffffffff) and is drawn 40 x 40 right under the bar (its disc is about 32; under the lowest shown
piece of the lowest shown message window: `MesWinAct` for one-line prompts, `MesWinItm` for "Pick up ...?" with
the item's picture, 232 x 101 at 124,91, found from a log taken in play), centred together with
the port's E key cap / (A) disc on its right (actions bar style scaled to 30 points, `Ui::scaled`; by the scheme in
use). Up only while the step has an event (`main::event_now`, the byte `GM_MisConduct::Draw` reads) as well as the
window and the button shown: `MesWinAct` stays visible after an interaction, which left the key on screen.
Otherwise the icon goes back to its place, alpha 0. `REVS_LYT=2` now prints each part's alpha (+0x4c);
`REVS_FORCE_EVENT=N:F` forces the event until frame F only. Checked by script with `REVS_FORCE_EVENT=1:1620`
(Examine: "!" and E, then nothing) and by the user in play (Open). The controller look is not tested.

Stage 5 (2026-11-25), inventory (`input.rs` `inventory_focus`, `inventory_acts`; `player.rs`): the grid
(`BtnIconItem`, by row) is the case's items without the knife, in slot order; `GM_CtrlLyt_AC::SelectItem(this, n)`
(0x953ac, hooked) gets that grid index (-1 none). The selection box: on opening, the item in hand
(`player::equipped_grid_index`, from case +0x1c4: the game's "E"); when an item is selected (its commands come on)
the first command on except Discard (before, the "top button" rule took it to the next item, and two Enters could
discard); when the commands go off, back to the item it was on. W A S D move it too. The actions bar shows Select,
Back and the commands on: Equip, or Use for an item that isn't a weapon (item type +0xc not 0), Give, Combine,
Discard, with Y / RB / X / LB or 1-4 (`Act::Equip`... ; RB / LB as single pills). Checked by script: with the
shotgun in hand the box opens on it; Enter selects it and only Discard is on (the box stays off it); D D S walks
handgun, shotgun, grenades, spray; selecting the spray shows "Use" (off at full health), the box goes to Combine and
the bar shows 3 Combine, 4 Discard. Esc closes the inventory (the game's back). The controller look is not tested.

(The keys and the controller's page changed 2026-12-26: "The leaderboard and the new key map" below.)

Stage 6 (2026-11-25), controls picture (`controls.rs`): in a match F1 / View turns on and off a panel (first 400 x 256 at
40,26) showing the scheme in use (notice.rs): "Keyboard and mouse" (a few keys of a keyboard, the used ones lit, and
a mouse with both buttons and the wheel lit) or "Controller" (a controller outline, its buttons lit), then two
columns with every gameplay action and its key caps / buttons in the actions bar's style (`actions::keycap`,
`pad_prompt`, now `pub(crate)`). All port shapes, no game pictures. It fades in and out in 0.2 s and crossfades when
the scheme changes while it is up (one opacity per scheme; the plate takes the larger); `Ui::faded` multiplies a
shape's opacity. It hides when gameplay ends (pause, inventory, menus). Checked by script: F1 shows the keyboard
picture, F1 again hides it, the opacity steps from 0 to 1 over 0.2 s (logged), and with the scheme forced to the
controller (a temporary switch, removed) the two pictures crossfade into the controller one. A real controller is
not tested.

Stage 6 revision (2026-11-25): a help icon sits left of the pause button (`BtnPause`, [133, -4, 46, 46], centre
156,19, a disc about 34 points across) during gameplay: the game's own "?" (the menus' `BtnHelp` picture, src
[192, 0, 64, 64] on the action icon sheet `10cd8e16b58af475`, 512 x 512, which also holds the HUD's event button
pictures, so it is uploaded in matches too). textures.rs keeps that sheet's GL name (`icon_tex`, like the menu font)
and `Ui::Icon` draws a part of it; the cell is drawn 45 points wide centred on 118,19 (its disc fills 50 of 64
texels), as big as the pause disc. Under each disc, centred at y 45, the key / button that does the same: F1 / View
under "?", Esc / Menu under pause (only while the game shows `BtnPause`; the controller overlay's "ST" badge for
pause is gone). (Until 0.4 a left click on it toggled the picture and the OS cursor was shown in gameplay; now the
cursor is hidden and held in play, see "0.4: pointer, selection box, MISSION OVER" below.) The panel is now 400 x 282 at 40,30 with 19-point rows, so the left column fits
8 rows. Texts: Shift + S "180 Turn", Shift + W "Dash (Wesker only)", Shift + WASD "While aiming - Dodge" (any direction), right
mouse "Aim (Toggle On/Off)", left mouse "While aiming - Fire", "Interact / Pick up", "Pause" (until 0.4 "(Single Player Only)");
mouse rows show a small mouse with that button lit. Controller: an Xbox-style outline (13 points per half,
mirrored, smoothed with Catmull-Rom; its rim is the outline pushed out along each corner's normal, `grow`), bumpers
and triggers, left stick top left, D-pad and right stick below, face buttons in their colours, guide, View and
Menu; its rows are centred in an 18-point slot so they line up, with stick caps (L / R), the D-pad with the used
arm lit, and a View icon (two windows from rectangles, so it fades). Left column: L Move, D-pad down / up / all four, LT Aim (Hold), R Knife, View Controls, Menu Pause; right: LB, RB, RT, A, Y, X. The controller overlay's
badges on the HUD's touch buttons (LS, LT, A, X, RS, ST) are gone in gameplay; the picture and the prompts under
the help and pause icons show the buttons (menus and the inventory keep theirs). Checked by script: both pictures and the icon (controller with the scheme
forced by a temporary switch, removed); the mouse click on the icon is not scripted (no positional click).

| Menus (pause dialog too) | Controller | Keyboard | Touch |
|---|---|---|---|
| selection box, jumps between the game's buttons | D-pad | arrows, W A S D | - |
| pointer (a triangle; over a button it takes the selection box there) | left or right stick | - (mouse) | - |
| press the selected button (no button on screen: touch at the pointer) | A | Enter, Space | its centre / pointer |
| help ("?", `BtnHelp`), while held | Select (View) | F2 | its centre |
| slide-to-confirm bar (focused) | A | Enter, Space | swipe across the bar |
| back (hidden back button, else a dialog's Cancel) | B | Esc, Backspace | BtnBack / BtnNo centre |
| OK / Cancel (bottom centre) | Start | (Enter on it) | `BtnOK` centre, else 240,300 |
| side buttons | Y / LB / LT / RB / RT | 1 / 2 / 3 / 4 / 5 | 39,141 / 39,211 / 441,141 / 441,211 / 441,281 |
| swipe | X | X | 147,228 -> 353,228 |

| Inventory | Controller | Keyboard | Touch |
|---|---|---|---|
| focus over the item grid and the four commands | D-pad | arrows, W A S D | - |
| press the focused button | A | Enter, Space | its centre |
| Equip (Use) / Give / Combine / Discard | RT / RB / X / LB | 1 / 2 / 3 / 4 | BtnSel1-4 centre (when enabled) |
| close | B, Y | Esc, Backspace, Tab | BtnBack |

Checked with scripted keys: walking and aiming at once (two fingers), firing, inventory, pause, pointer, Cancel.

Controller and keyboard, step 2 (2026-11-20; `tools/revs-run/src/lyt.rs`, `input.rs`, `gfx.rs`): the port reads the
game's own layout objects instead of pixel probes. `LYT_CmpProduct::Draw` (0x3456c) gets each visible screen's root
layout every frame (children are drawn inside it); `rc_trace` calls `lyt::on_draw` for it (the function is marked
in `rc_cov` like a REVS_TRACE_FN entry). The walk lists the buttons on screen (visible with all parents; a part's
+0x08 node / node+0x30 name, +0x0c children, +0x18 count, +0x3c x,y,w,h, +0x50 enabled, +0x51 visible; button
class = vtable slot 12 `doMsgProc`: Button 0x42b4c, PushButton 0x59f64, ActionButton 0x470bc, SliderButton
0x45f14) and the root names. `REVS_LYT=1` prints both every 30 frames.
- Screens: gameplay = input on, not paused, and a scoreboard root (`Sub_lytScore1-4`) on screen (quitting from
  the pause dialog leaves input on); inventory = that plus the attache-case root `Sub_lytAC`; menus otherwise.
- Backtrack: every `BtnBack` stays (B presses it) but its pictures (its children) get visible = 0 just before
  drawing, so the ↺ sprite is never shown; a mouse press on it is ignored, the pointer's A can't press it and
  the D-pad focus skips it (the original game files are unchanged).
- Menu changes (touchHLE v11-v17 rebuilt, `lyt.rs` / `tweaks.rs`; the game files are unchanged). The screen's own
  update or render function is hooked only to note its layout root; just before that root is drawn the port
  removes parts (enabled = visible = 0 and both touch rectangles off screen, so no touch, click or controller
  press reaches them) or moves them:
  - title menu: the video button (`BtnMovie`, overlay `ImgAnimBtn`) removed;
  - Options: "Get More" (`BtnSel3`) removed, "Language" (`BtnSel4`) moved up into its place;
  - Controls > Other Settings: the "Icon Layout" arrows removed, so the layout the controller mapping uses stays
    as saved; "Icon Transparency" and "Shake Sensitivity" stay 0 (setters store 0, both bytes cleared every
    frame, old saves included). Transparency 0 means the game's own on-screen touch buttons are not drawn.
  - Spanish: "Monojugador" reads "Un jugador" (menu button, help, How to Play), fixed in the loaded text the
    first time each string is read (same length; `cargo test -p revs-run tweaks`).
- Focus: D-pad / arrows step to the nearest enabled button ahead (distance ahead + 2 x sideways), repeat after
  0.4 s then every 0.15 s. (2026-11-24: see "Menu pointer and selection box" below.)
- Overlay (since 0.6 the bar's drawn buttons, `actions::badge`): coloured badges (A green, B red, X blue, Y yellow, others grey) at each mapped point (none in gameplay since
  gameplay stage 6): Equip/Give/Combine/Discard and the back button in the inventory, Cancel in menus (the hidden back
  button's B is on the actions bar since UI stage 2).
  Shown while the controller is the scheme in use (`REVS_OVERLAY=1` forces it for screenshots). (Until
  2026-11-24 holding View toggled it; View is now help.)
Checked with scripted keys (`--key`, REVS_OVERLAY=1): main menu focus and hidden back button, inventory open /
focus / select / close, pause dialog Cancel, slide-to-quit, back from Single Player to the main menu. Not
checked by script: real mouse presses on the hidden back button, controller buttons (same code paths as keys).

Menu pointer and selection box, header (UI stage 1, 2026-11-24; `input.rs`, `notice.rs`, `gfx.rs`, `window.rs`):
- Selection box: always on a button in menus (inventory too). When the set of selectable buttons changes (a new
  screen or dialog) it starts on the top one (then the leftmost); since 0.4 on OK where there are page arrows. Drawn in the game's teal: a dark line, a soft
  glow, a bright edge and corner brackets (`draw_selection`).
- Pointer: always shown in menus, a triangle pointing up and left (18 points) in the menu teal, bright at the
  tip, with a bright inner edge and a dark outline (`draw_pointer`); the system
  cursor is hidden there (since 0.4 in gameplay too). The mouse moves it (SDL motion events with no button held arrive
  as `Input::Hover`), and so do both sticks. When it moves over a selectable button the selection box goes there;
  A / Enter always press the selected button, so there is one target.
- Help: Select (View) or F2 holds a finger on `BtnHelp` while down. The View hold that toggled the overlay is gone.
- Control scheme (`notice.rs`): keyboard / mouse or controller, whichever sent the last input (sticks past the
  dead zone, triggers past half way); scripted keys count as the keyboard. A switch shows "Control scheme
  changed." top left and the scheme's icon top right, each on a see-through dark plate (50 %) with a teal
  underline: 0.3 s fade in, shown to 2.5 s, 0.5 s fade out. At start only the icon shows (whichever scheme),
  fading in from the first frame, until 2.5 s after the first input. An icon flashes (opacity 25-100 %, 2.5
  times a second) for its first 2 s, again with each message. The icons follow the usual pictograms, in teal
  shades only: one shape (a gradient from the bright edge teal to a deeper one) with the details cut out in dark
  teal. Controller: the outline and the bumper band are polygons traced from a 980-unit reference (`PAD_BODY`,
  `PAD_BAND` in `notice.rs`; `gfx.rs` `Ui::Poly`, filled by ear clipping in `triangulate`), with the guide
  button, two crosses, two dots, four face buttons and a ring cut out. Keyboard: a rounded body with 3 rows of 9
  keys, then 2 keys, a space bar and 2 keys. A controller unplugged (`Input::PadPlugged(false)`)
  shows "Control disconnected"; with none left the scheme goes back to the keyboard. The text is in the game's
  font (UI stage 2, below).
- Test runs: the pointer now follows any real mouse motion over the window, so keep the mouse away from a
  window being scripted.

Game font and actions bar (UI stage 2, 2026-11-24; `font.rs`, `actions.rs`, `textures.rs`, `gfx.rs`, `lyt.rs`):
- The game's menu font is an `rcx::font::ImageFont`: 0x14 char height, 0x30 / 0x34 cell width / height,
  0x38 / 0x3c image width / height, 0x444 / 0x448 the glyph table (8 bytes, sorted by code: u16 code, u8 x
  offset in the cell, u8 width, u16 column, u16 row). The menu font: cell 26 x 25, image 512 x 250 (a 512 x 256
  GL texture), 176 glyphs. A glyph is the sheet area (column x 26 + x offset, row x 25, width, 25).
- `ImageFont::FindGlyph` (0x2acbc, r0 = the font) is hooked: the first lookup in a 512-wide font reads the
  table from memory (`REVS_FONTDUMP=1` prints it). `textures.rs` notes the GL name of the sheet's upload
  (hash 367663e40dd6ed64, "menu font"; forgotten when deleted or overwritten). `Ui::Label` draws text with
  that texture (any replacement in `textures/load` too, since UVs are relative), with a soft dark shadow; until
  both are known it falls back to the 5 x 7 font. Nothing of the font is stored.
- The Chinese font (both Chinese languages): cell 18 x 19, image 512 x 950, 1379 glyphs, as two 512 x 512 textures
  (1bf4a893a5c6de2e from row 0, 0322a99c508b1037 from row 494). Sizes are given for the European font; `CHINESE_SIZES`
  turns them into the Chinese letters' (25 is 19, the game's own size). The game uploads a half when it first draws a
  letter from it; `font::pump` uploads a missing half with the game's `__mceTexture_createGLTexture` (0x310334) and sets
  its filter. The rows below the last letters (494-511 of a half) are whatever was in memory, so a half's hash changes each
  time the font is loaded: `pump` takes the GL name from the game's texture (+0x4c, its first word) instead (2026-12-23;
  before, the port's words were missing after changing to Chinese a second time). Its Latin letters are a third wider
  than the European font's: check English texts of the port in Chinese
  too (the corner message shrinks to `CORNER_W`).
- The port's own words (`lang.rs`: `Word`, `pick`) are in the game's five languages: the actions bar and the Match screen.
  A unit test checks that each language has the word and that the game's font has its letters (the list in the test comes
  from the font's table). The controls picture (2026-12-24) and the messages (2026-12-25) are translated too.
- Actions bar (`actions.rs`): bottom left in menus (not in a match or the inventory), on the header's plate.
  Select (A / Enter) when something is selectable, Back (B / Esc) when there is a back button or Cancel, Quit
  instead on the main menu, Help (View / F2) when there is a "?" button, OK (Menu; controller only) when there is
  `BtnOK`. Controller prompts are teal rings (letters, the View and Menu symbols), keyboard prompts teal
  keycaps; it switches with the control scheme.
- Buttons under the bar move up just above it (`lyt.rs` `clear_bar`, before every layout draw: the picture,
  the screen rectangle and both touch areas; lower-half buttons only). OK goes from y 277 to 252 on the
  screens that have it. In the lobby the area kept clear is the bar with Color on it even when Color isn't shown
  (input.rs): a guest's bar is shorter until their portrait is selected, and their OK jumped up then. Start presses `BtnOK` where it is (it used to tap the fixed point 240, 300). Shift+Enter is gone
  (2026-11-24, the user: redundant): on the keyboard, Enter presses OK when it is selected.
  The hidden back button no longer gets a B badge: the bar shows it.

Layout moves (UI stage 3, 2026-11-24; `lyt.rs` `edit_screens`, before every layout draw):
- Help (`BtnHelp`, 64 x 64, was at 7,109): top at y 40, just under the screens' black title bar, with its touch
  areas. The selection box's starting button (`input.rs` `top`) skips it unless it is the only button.
- Online Match (`BtnOnline`, main menu): disabled (+0x50 = 0) and both touch areas off screen, so no click, key
  or pad press reaches it and the selection box skips it (it starts on Local Match). The main menu has no
  greyed picture of it (Create Session greys "Team" by showing a `NotSel2` part instead), so the port draws a
  62 % dark plate over the bar and its text.
- Match scoreboard (`Sub_lytScore1`-`4`, one layout per player, 20 points apart, rows 4-23 inside each): moved
  down 17 points (first layout at y 17, P1's row from y 21), just under the header's message plate (y 4-19).
  (Moved to the bottom left first; the user wanted it at the top left, only out of the message's way.)
  The port tells a match by the layout's name (`in_match`), not its place, so nothing else changes.

Title and main menu logo (UI stage 5, 2026-11-25; `textures.rs`, `lyt.rs`):
- Title screen "Tap" (`ImgTouch`, 170 x 51 at 155,245, on sheet `c22e2e728f17f5a5` at 340,375) reads "Press any
  key", in its style: a mint serif (Palatino Linotype), wide letter spacing, a soft teal glow
  (`tools/revs-run/assets/title_press.png`, 4x, made by `tools/make-title-press.ps1`; text only). The "Tap" sheet
  has no room, so the picture goes into an empty area of the title sheet (`1f7cd367695d3dc5`, at 2,398, under
  the copyright line; box-filtered to the sheet's scale), and `title_press` points the part at it: the sheet
  reference at +0x90 copied from the copyright part (each part's own; the logo, "Tap" and the copyright line
  differ), the image area (+0x98..+0xa4) and the size, centred on where "Tap" was. The game still fades it in
  and out (the part's alpha, +0x4c, counts 0..255).
- Main menu logo (`ImgEyecatch`, sheet `d5188017d419205b` at 0,0,180,35) is a small copy of the title logo
  (`ImgTitle`, sheet `bb3d6a2652dffc9d` at 0,0,404,85), blurry when enlarged. When both sheets are uploaded
  (either order; the logo sheet comes first) the port redraws the menu logo from the title's: visible box
  (5,1,168,33) from visible box (0,3,403,79), each texel the alpha-weighted area average of the title texels it
  covers, at each sheet's own scale (4x with replacement files), then `TexSubImage2D` into the logo sheet
  (mipmaps follow). The title logo's corner is kept in memory only.

**Since 0.3.2 no port window can join a session, except the split-screen children:** flow.rs `instead` sends every
other window's jump to the Local Match menu (Create / Join Session) to Create Session, in `--player=N` windows and on
other computers too. What follows about two windows, Linux against Windows and touchHLE is how it was up to 0.2.2
(checked then); the protocol is still what the split-screen children use, and the options are still there. The port
is designed around one PC (user, 2026-12-16).

Local Match (Phase 4 milestone 4, 2026-11-20; `tools/revs-run/src/gamekit.rs`): the port has its own `GKSession`
(adapted from the touchHLE fork's `gk_session.rs`, MPL-2.0) with the same wire protocol, so port windows can play
each other and touchHLE. Discovery: UDP on ports 41794-41801, `touchHLE-GKSession-1<TAB>session<TAB>peer<TAB>mode<TAB>tcpport<TAB>name`
announced to this computer, the LAN broadcast address and each `--gk-peer=HOST`; data: TCP frames
(a split-screen's session, since 2026-12-25: `session/revs-split-<pid>-<n>`, this computer only: its players 2-4 used to join
any session they heard first, also another computer's; `gamekit.rs` `net_id`. So touchHLE and older versions can't join a
split-screen's match; a host in one window is announced as before)
`[u32 LE length][u8 type][payload]` (Hello 1, Accept 2, Deny 3, Data 4, Bye 5; port-only: Colors 6). Delegate calls
(`session:peer:didChangeState:`, connection requests, failures) and the data handler run from the run loop.
The game's own C++ wrapper (`gkcpp::GKSessionCPPWrapper`) needed two more Foundation methods: `-[NSString
longLongValue]` (peer IDs become 64-bit numbers; without it every peer was 0, listed as "unknown", and joining
failed) and `+[NSMutableArray array]` / `addObject:` (the peer list for `sendData:toPeers:`). The "Local Matches
require Bluetooth" screen is only a notice; its OK leads to Create / Join Session (since 0.4 it is skipped, flow.rs).

| Option | |
|---|---|
| `--player=N` | one window per player: its own save folder `build/home_pN` (N > 1; first a copy of `build/home`'s save), "PLAYER N" in the title, controller N only |
| `--controller=N` | only controller N (1 = first connected) drives this window; 0 = all. Without `--player` / `--controller`: all |
| `--gk-peer=HOST` | also announce to HOST (another computer whose broadcasts don't arrive) |

Controllers keep working in a window without focus (`SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS`), so two pads drive
two windows on one computer. Checked with two scripted windows (`--player=1` hosts with 2 COM players, `--player=2`
joins): the guest finds the session, connects, both lobbies show both players, the guest's OK reaches the host,
the host's OK starts the match and both play the same Docks match (same scores, timer, "COM 1 defeated COM 2"
message); closing the guest puts the host's P2 back to "Waiting". Not checked yet: two real controllers, a match to
the end, play against touchHLE or another computer.

Linux and macOS (Phase 4 milestone 5, 2026-11-20): checked on Ubuntu 26.04 (WSL2, Mesa, GCC 15) with
`tools/build-unix.sh` from a fresh copy without `build/`: menus, a Training match (stick drag walks Chris) and a
Local Match against a Windows window (Windows hosts, Linux joins with `--gk-peer`; WSL2 is behind NAT, so each
side names the other) with the same scores on both screens. Screenshots now read the back buffer before the swap
(`gfx.rs`): the front buffer after a swap is undefined, and Mesa on Wayland returned garbage. Not checked: macOS,
controllers and sound on Linux (WSL has neither controller nor checked audio), a native Linux desktop.

Smoother picture (Phase 4, 2026-11-21): the game runs 20 steps a second and draws once per step. By default
the port draws 60 frames a second: after each step, two in-between frames (`interp.rs`) with the camera, every
model's position and its animation frame blended between the last two steps, so the picture is one step (50 ms)
behind. Only what is drawn changes; the game's speed is the same.

| Option | |
|---|---|
| `--fps=60` | default: two in-between frames per step |
| `--fps=40` | one in-between frame per step |
| `--fps=20` | the original: one frame per step, nothing blended |

The game does a little step logic while drawing: `GM_MisConduct::Draw` uses up the step's event (Climb Up, Raise
Up...) when it sets the action button and message window. In-between frames get the step's event back and skip
those setters (`STEP_ONLY` in `main.rs`), so they draw the same HUD and the prompt works. Things placed from an
already blended holder (held weapons, the laser dot) are drawn as they come, not blended again. Checked in
Training and a two-window Local Match, and played by hand (prompts, weapons, message window). Test overrides:
`REVS_EXTRA_RENDER=N` (in-between frames), `REVS_INTERP=0/1/2` (off / delay / predict: no added delay, a little
overshoot when something stops or turns), `REVS_FORCE_EVENT=N` (every step sees event N, e.g. 1 = "Examine";
`N:F` until frame F).

Full screen (2026-11-21; how it is done on Windows changed in 0.4, see "0.4: full screen"): the game starts full screen (borderless, at the desktop's resolution) and **Alt+Enter**
switches between full screen and a window; the window can also be resized. The picture keeps its 3:2 shape, with
black bars on a screen of another shape, and mouse clicks are mapped through the same rectangle (`window::fit`).
Alt+Enter is not passed to the game as Enter. `--windowed` starts in a window (since 2026-12-26 the window's state is
remembered: "Recomp settings"); test runs (`--frames`) and Local
Match windows (`--player`) always start in a window.

Sharper picture (2026-11-21): the game draws into a framebuffer several times its own 480 x 320 (as touchHLE's
`--scale-hack`), which `present()` then fits to the screen. The game still sees its own size: `glViewport` and
`glScissor` are scaled up and the renderbuffer size it reads back is scaled down (`gfx.rs`). 3D edges come out
clean; text and HUD images are the game's own small images, so they gain less. `--scale=N` (1-8) sets it;
`--scale=1` is the original look. By default it is picked from the desktop size: the full-screen picture height
over 320, rounded up (1080p: 4, 1440p: 5, 4K: 7). Test overrides: `REVS_RENDER_SCALE=N`, `REVS_WINDOW=WxH`
(start with another window size).

Cleaner buttons and text (2026-11-21): the game's 2D images (buttons, icons, fonts, HUD) were drawn for a 480 x 320
phone and look rough when enlarged. The port can load cleaner, bigger versions from `build/textures/load/`
(`textures.rs`): each texture the game uploads is named by a hash of its data, and a PNG of any size whose name
starts with that hash is uploaded instead. Replaced textures are always filtered LINEAR (the game asks for NEAREST on
many 2D images). These images are made from your own game: they stay in the git-ignored `build/` and are never
shared or committed. To make them:

1. `revs-run.exe build --dump-textures` and visit the screens you want: the images (8-bit palette and RGBA, 2D and
   3D) are saved to `build/textures/dump/<hash>_<w>x<h>.png`, and the PVRTC ones (3D only: characters, stages,
   decoded to RGBA first) as `<hash>_<w>x<h>_pvrtc.png`; both load back the same way, by hash. Each is saved with
   the colour under transparent pixels filled in from their neighbours so an upscaler leaves no fringes.
   `revs-run.exe build --extract-textures` saves every 3D texture straight from the .ipa the same way (characters,
   enemies, all three stages, weapons, props), with no playing, plus `index.txt` naming each one's archive file and
   slot (`src/mcts.rs`).
2. `tools/upscale-textures.ps1 [-Tool <folder>]` upscales the images listed in `tools/textures.txt` 4x with
   [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) (`realesrgan-ncnn-vulkan`, not part of this repository):
   `ui` with the anime model, `photo` with the general one, `font` with the general one plus a sharpened alpha
   edge when the port loads it (`*.font.png`). Images not in the list (3D, effects, and the few 2D ones that looked
   worse upscaled) are left alone. Images seen for the first time need a line in the list. `sharp` (the 40-pixel
   character portraits) uses no AI, which invents detail on faces that small: the port enlarges the original 4x
   itself (bicubic and a mild sharpen) when it loads `*.sharp.png`.

Built-in upscaling (2026-11-23): release players have no `textures/load` (the images come from the game, so they
can't ship), so the port enlarges the images in `tools/textures.txt` itself when the game uploads them and there is
no file for them (`textures.rs`, list compiled in with `include_str!`; hashes only). After the upload it reads the
texture back as RGBA (`glGetTexImage`) and enlarges it 4x:
- `ui`, `photo`, `font`: `edge_upscale`, the idea of AMD FSR 1's EASU for still images, written here: each output
  pixel is a Lanczos-2 blend (FSR's polynomial form) of the 4 x 4 nearest texels, the kernel stretched along the
  local edge (structure tensor of a luma + alpha signal, bilinear from the 4 nearest texels) and narrowed across it,
  then held within the 2 x 2 nearest texels (no halos). In premultiplied alpha, so transparent edges get no fringe.
  Then `sharpen`: a 5 x 5 unsharp mask held within each pixel's 3 x 3 range (0.7 for `ui` and `font`, 0.35 for
  `photo`). `font` then gets a soft alpha step (0.2..0.55; the AI files' 0.35..0.65 eats holes into the game's thin,
  partly transparent glyphs).
- `sharp`: the same bicubic + mild sharpen as `*.sharp.png`.
Threads split the rows: about 0.18 s for a 512 x 512 image, 2.3 s for all 20, spread over the screens where they
first appear. Every enlarged or replaced image is uploaded with mipmaps (`GL_GENERATE_MIPMAP`) and kept trilinear,
since a 4x image is drawn smaller than its own size at usual resolutions. The game reuses GL texture names (3D
models get names of deleted 2D images), so a name leaves the "enlarged" set on `glDeleteTextures` and on any new
upload, which also turns its mipmap filtering back off: a 3D texture left with a mipmap filter and no mipmaps is
incomplete and draws white (first build of this, characters in a match). `--upscale=off` turns the built-in path
off. To compare it with the AI files on the user's own dumps:
`REVS_PREVIEW_DUMP=build/textures/dump REVS_PREVIEW_LOAD=build/textures/load REVS_PREVIEW_OUT=<folder> cargo test
--release -p revs-run --features dll --target-dir target/dll -- --ignored upscale_preview` (crops: original, built-in,
AI file).

Main menu and title (2026-11-21): B / Esc / Backspace on the main menu (Online Match / Local Match / Single Player,
no dialog open) closes the game instead of going back to the title screen (`input.rs`). Since 2026-12-21 they ask
"Quit game?" first (see "Quit question" below). The title screen's bottom
line reads "(c) CAPCOM 2011 . Recomp by albertoha94": the port copies the game's own copyright line into an empty
band of the title sheet, adds the credit text after it (`tools/revs-run/assets/title_credit.png`, made by
`tools/make-title-credit.ps1`), and points that layout part at the longer line, centred (`textures.rs`, `lyt.rs`).
Capcom's notice stays.

Outfit colours (2026-11-24): 10 colours per character, painted by the port when the game uploads a character's
outfit texture (PVRTC, 512 x 512; or its 4x file from `textures/load`). Recipes are numbers only, in
`tools/colors.json` (compiled in with `include_str!`): the colour order, a swatch per colour for the menus, and per
character the outfit hash, the starting colour (shown as the original texture) and its parts.
- Recolouring (`recolor.rs`): each part is a mask (sheet rectangles, polygons and ellipses, minus excluded shapes,
  kept to pixels within its HSV limits, then a speck pass, fill passes and a soft 3 x 3 edge), a gray base (level
  or gamma, optionally blurred) and an HLS colourize per colour (hue, saturation, lightness, scaled by the
  character's `sat_scale`). `"original"` keeps the texture, `"gray"` is the gray base. The masks are worked out once
  per character and size (cached; about 150-200 ms the first time, about 12 ms after). It is a port of the Python
  tool the recipes were tuned with (f64 throughout, so both give the same pixels within 1 level).
  `REVS_RECOLOR=in.png,CHARACTER,COLOUR,out.png cargo test --release -p revs-run -- --ignored recolor_file`
  recolours one image.
- Which player an upload belongs to: the match creates your character (`GM_CtrlMain_Data::Create_ChPL` 0x11f054),
  then the others (`Create_ChRPC`, each calling `BioVS_Protocol::GetRPCPlayerNo` 0x75acc, return address 0x11f27c,
  whose result is the player number). Each passes its character's texture data to
  `GM_Element_MdlTbl::Entry_ErpTex` 0x163ebc (return addresses 0x11f208 and 0x11f4e0); the outfit upload later reads
  its pixels from inside that data (0xc4 in). Hooks note each data address with its player, and an upload is matched
  by its pixel address (`gfx.rs` passes it as `UPLOAD_SRC`). Upload order can't be used: in a Local Match the other
  human's outfit is often uploaded only once their character appears (seen at about 60 s into a match). Your own
  number is read from the protocol object (`+0x11e8`) there and on `GetEntryNameUncode` 0x77494, which the lobby
  calls every frame.
- Choices: yours per character, saved in `<home>/port_colors.txt` ("Chris Red" per line); a colour picked on
  character select or on the Match screen for a COM, for that character; else (COM) the starting colour, or
  the next one in the order that no person and no COM before it has (0.4; see "Colours" under "8 players"). `--colors=P1:Red,P3:Teal` forces
  colours for tests.
- Menus (`colorui.rs`): the lobby is told by its portrait buttons `BtnChara1P`..`4P`, each character by its
  portrait's area on the sheet (42 x 28, x / 42 = character; the button's other pictures are skipped); character
  select by `ImgChara` (x / 158 = character) with `BtnPrev` / `BtnNext`. The port draws the lobby balls and the
  selectors themselves (`gfx.rs` `Ui`), after the game's picture.
- Colour balls (UI stage 4, 2026-11-24; `colorui.rs` `ball`): a dark outline, a teal rim (the game's frame teal), then
  the colour in layers lit from the top left (45 % at the foot, full, a lifted highlight and a white glint). On the
  top right corner of each portrait picture (the picture's own rectangle from `lyt.rs`: buttons are taller), 5.5
  points. LB / RB (Q / E) with the selection box on a lobby portrait step that player's colour (`lobby_step`,
  through `recolor::pick`); their menu touch points are not pressed then. The actions bar shows "LB RB Color" there.
- Records: rows of `ImgIconChara1`..`5` (40 x 26; sheet x / 40 = character). (The results' rows are the port's own and have
  their balls: "Results" above.) Coin Shoot's stage pages (records, no P pictures): `records.rs`
  hooks `BioVS_UserData::SetSingleModeRanking` (0x9da44: this, stage 0..2, score, character) to note the colour
  worn when a record is saved (`<home>/port_records.txt`: "stage score character colour"), and
  `GetSingleModeRanking_Score` (0x9db64) for the stage the page reads. The table: per stage 10 words at
  `this + 0xba0 + stage * 40`, 5 scores then 5 characters (low byte, signed, -1 none). A row's ball is the latest
  note with that stage, score and character, else the character's own colour; a row whose portrait is another
  character is skipped. Noting a new record is not tested by script (it needs a top-5 Coin Shoot score). A press on the bar is claimed in `touch.rs` (`finger_at` and `mouse`, where every input ends): the
  game never sees it, nor that finger's moves and release, and a claimed finger counts as down so a held A presses
  once. Pressing a lobby portrait (not claimed) makes character select edit that player. The bar joins the D-pad
  focus list as `PortColor`; left / right on it change the colour.
- The character select picture: all three characters are on one sheet (`e58389e3b234fda7`). Each character's
  `art` recipe in `colors.json` covers its area, with the same colours; `amin` keeps the transparent background out
  (the dump fills the colour under it from its neighbours, which would look like dark cloth). When the sheet is
  uploaded (after any enlarging) the port keeps its pixels (`textures.rs` `keep_art`); on character select
  `show_art` paints the character on show in its player's colour and puts it back with `glTexSubImage2D` (about
  5-130 ms per change, the game's GL state left as it was), and the original again off that screen.
- Local Match: each window sends its colours to the others in a port-only frame, `Colors` (type 6), on a change
  and once a second: `colors1<TAB>player<TAB>Chris=1,Jill=0,...<TAB>2:0=7,...` (its player number, its own colour
  per character as indexes, and the colours it picked for other players, `player:character=colour`, such as COMs
  on the host). The receiver keeps the sender's own colours as that player's and applies a pick when it changes.
  touchHLE ignores frame types it doesn't know, so mixed games still work (the touchHLE side just shows no colours).
  In that lobby only your own portrait is a live button (none once everyone is ready); the others' are hidden buttons (`lyt.rs` keeps them as
  `hidden_buttons`) whose pictures the game still draws, which is where their dots go.

Version 0.2.2 fixes (2026-11-27):
- Keyboard in menus: W A S D move the selection box like the arrows, Space presses like Enter (a player report said
  the keyboard did nothing: most likely WASD / Space on the title and main menu). The report now has an `input:` part:
  key and controller button presses counted, the first 60 with frame and layout, and the window gaining or losing the
  keyboard focus. Keys and buttons already down when the layout changes press nothing until released (Esc closing
  the inventory opened the pause dialog; B closing it would reopen it).
- Scripted controller for test runs: `--key=F1-F2:Pad:a` (SDL button names: `a`, `b`, `x`, `y`, `back`, `start`,
  `leftshoulder`, `dpup`, ...) and `--key=F1-F2:Axis:leftx=0.8` (`leftx`, `lefty`, `rightx`, `righty`,
  `lefttrigger`, `righttrigger`; held at that value, back to 0 at F2).
- Controller aim speed: `LYT_Cmp_VirtualPad::_Set_InputPoint` (0x45164) clamps the finger to +0xb8 = 45 game points
  from the centre (+0xa8/+0xac; released past +0xc0 = 190) and, per axis, calls the input "strong" (2, fast aim turn)
  only at +0xb4 - 1 = 44 points or more on that axis, else "weak" (1, slow). Keys put the finger right on an axis at
  49 points: always fast. A stick at 0.8, or 15 degrees off an axis, gave 40-43: always slow. `input.rs`
  `stick_shape`: moving, the tilt is scaled so 0.75 is the full radius; aiming, each axis on its own: under 0.3 nothing
  (axial dead zone), from 0.75 full, in between up to 0.85 of the radius (a slow turn for fine aim). Seen with
  REVS_PLAYERLOG (`pad point` lines): 0.8 with 0.25 vertical drift now gives (122, 247) = full, 0.5 gives 91.
- LT aims on / off like the right mouse button (it was held).
- Aiming with nothing in hand: after the last grenade is thrown the gun slot (`GM_CtrlParam` +0x1c4) is 0, and the
  aim bit then sent the player into a broken aim. Aim now plays the game's error sound instead
  (`Bio4_Sound::PlaySE(0x391d90, 6, 100)`, `SND_VS_SE_CAUTION`, as the inventory does for a refused command; the
  sound names are printed by the game at start: `REVS_GAMEOUT_LINES=100000` shows all of the game's output).
- Quick heal, Q / B (controller: X reloads, Y opens the inventory, B heals): at the player's step, standing or
  aiming, `BioVS_GameAttacheCase::UseItem(case, GM_CtrlMain*, node, 0)` (0x111f84, what the inventory's Use button
  calls) on the first of: First Aid Spray, G+R herb, G+G herb, green herb. Item params (`Bio4_ItemParam`, 0x14 bytes:
  +0 index, +2 id, +0xc type, +0xd sub): healing items are type 2, ids 0x28-0x34; the ones the game uses are 0x28 green
  (heals 600), 0x2a red (heals nothing alone), 0x2c G+R (full), 0x2f G+G (1300), 0x31 First Aid Spray (full), from
  `Bio4_ItemInfo::GetHealing` (info at 0x390c88: +0x3c table of 4-byte entries by sub, +2 the amount, -1 full) and
  the icons. Health (`GM_CtrlMain_Player::Heal`): character = player +0 -> +0x140, health u16 at +0x22c, most at
  (+0x2dc -> +4) + (+0x24c) * 30 + 4 (2000 for Chris). At full health, or with no healing item: the error sound and
  nothing used. Checked in Training: REVS_SETHP=1280:500, X: spray used, health 2000; X again: error sound.
  Research switches (player.rs `research`): REVS_POKE, REVS_SETHP, REVS_CASELOG, REVS_DYING (sets only the dying flag).
  Not while dying (down, waiting for a partner): quick heal used items there. Dying is
  `GM_ObjP_ChState::Check_isDying` (0xfa2b8), a byte at +0x97 of the character's state block (character +0x22c,
  which starts with health), i.e. character +0x2c3; quick heal then plays the error sound.
- Colour variants after the first match: from the second match on the game uploads the outfits from another buffer
  (0x45e3d3f0... while `Entry_ErpTex` got 0x44fb7ebc...), so no player was found and every outfit stayed stock. When
  the address isn't found the n-th outfit upload of the match is now the n-th character created (the order seen).
  Checked: Training, Quit, Training again with `--colors=P1:Red,P2:Teal,P3:Yellow`: all three kept. REVS_COLORLOG=1
  prints each outfit upload's address and the characters' data.
- The inventory closes with the button that opened it, Tab / Y, as with Esc / B (not while still held from opening
  it). Equip / Use moved from Y to RT on the controller.
- Menu selection box jumping to the top button (a player's video: the box went back to Training / Local Match while
  the pointer rested on Coin Shoot / Single Player): the screen's button list is gathered from each layout draw since
  the last presented frame. A layout is drawn once per game step, so a frame held each button 3 times at 60 fps, 2 at
  40, 1 at 20, and a varying number when frames take longer. The list's signature (its names, sorted) then changed
  from one pass to the next, which reads as "a new screen opened": the box went to the top button, and back under the
  pointer only when it moved. Each layout is now walked once per presented frame (`lyt.rs` `current_walked`), and the
  signature drops repeated names.
- Upscaling in releases (RecompLauncher players saw the game's own small icons and 3D textures): the AI files were a
  developer-only step (`tools/upscale-textures.ps1`). Setup now does it with a bundled Real-ESRGAN (see Releases
  above). `--extract-textures` also reads the 2D images now: they are `MCT_` files of their own in `Acv_Tex.bin` (83),
  laid out like the 3D ones but with the data running to the end, and also plain RGBA8 / RGB8 (4 or 3 bytes a pixel,
  `glTexImage2D` format 0x1908 / 0x1907). 19 of the 20 listed 2D images are there; the menu font
  (367663e40dd6ed64) is made at run time: the first time it is uploaded without a file, `esrgan::later` upscales it
  in a background thread (it loads from the next start; the built-in upscaler draws it meanwhile).
- Red edges on the menu font (0.2.2 to 0.4.3, found 2026-12-23): the sheet's see-through pixels are pure red
  (255, 0, 0). Real-ESRGAN's program enlarges colour and alpha apart, so an image needs `textures::bleed` first; the
  images from the .ipa and `--dump-textures` had it, `esrgan::later` did not. Every path to Real-ESRGAN must fill the
  hidden pixels (`fill_hidden`). Compared with their sources, the other 73 images have the right edge colours. Setup
  keeps the files it finds in `load/`, so an update doesn't redo the red one: at start `esrgan::redo_red_font` does, in
  the background, clean from the next start. It first upscales the old way again and only replaces the file if that
  gives the same picture (8 of 255 allowed for another graphics card), so a player's own picture stays.
- Every language as sharp as English (2026-12-23): `tools/textures.txt` listed only the English versions of the sheets with
  words. In `Acv_Tex.bin` five sheets exist per language, laid out alike: `2d_cmn_01` (mission text), `_02` (HUD digits,
  labels), `_03` (HUD numbers, OK), `_06` (menu buttons) and `_07` (ranks), with `_en`, `_fr`, `_sp`, `_ch1` (Simplified) and
  `_ch2` (Traditional); without an ending it is Japanese, which this version never uploads. All 20 are listed now. The
  other `_en` / `_ch` files (`2d_bg_0N`, `2d_cmn_04`, `_05`, `2d_title`) are the same picture under two names, and
  `2d_keybord_*` is left alone in English too.
  - The `font` kind's step on alpha makes the glow of "New record" / "Lose" on `_02` solid and drops the faint `00'00"00`.
    The new sheets keep those parts soft (`textures.rs` `soft_parts`); the English one is as it always was.
  - **Updates:** setup makes the images `load/` has no file for, whatever that file's kind and ending (a player's own
    `<hash>_anything.png` counts). A player who only copies the new files over gets the built-in upscaler at once and
    `esrgan::later` for the next start: one image at a time (`TURN`), only in player 1's game.
- The Chinese font (`zhfont.rs`): 16-texel letters turn to blobs with any upscaler, so the port draws its own at 4x
  in the game's cells. `tools/make-chinese-letters.py` makes `assets/chinese_letters.dat` from Noto Sans CJK Regular,
  thickened by 0.22 texels a side, at 12.8 texels, and Noto Serif Condensed Bold for the ASCII letters. (The best fit
  to the game's own letters is 13.4 and 0.29; a little less, as the game draws only the 13 texels of a letter's
  advance.) Codes and cells come from the game's glyph table (`REVS_FONTDUMP=1`), which it reads before it uploads
  the sheet. 1376 letters (three cells are empty in the game too), 339 with a Traditional form of their own, picked
  by the language in use at the upload; from one Chinese language to the other the game keeps the uploaded font, so
  the port draws the halves again (`textures.rs` `letters_for`). The halves are known by a hash of their rows with
  letters only (494 and 456): the rows below differ at each load. A file for `1bf4a893a5c6de2e` / `0322a99c508b1037`
  in `load/` still wins, and `--upscale=off` shows the game's own.
  Letters the font lacks and the port's words need (the names of colours, 2026-12-25: 黄黃棕橙灰紫青黑粉) are in
  `assets/chinese_extra.dat` (`tools/make-chinese-extra.py`, Noto Sans JP) and go in the sheet's empty row 50 (the
  game's last is 49; the row has room for 28); without the port's sheet those names stay in English (`colorui.rs` `colour_name`).

Version 0.3.2, Rocket Launcher fix (2026-11-29):
- Rocket Launcher aim: firing (left mouse / RT) and lowering (right mouse / LT) did nothing once it was aimed. The
  player's states run from `Main_Mission`'s switch (0x14d940, the state at player +0x2a): 0 `_State_Move`,
  1 `_AtkAimS`, 2 `_AtkAimM`, 3 `_AtkAimE`, 4 `_AtkAimScope`, 5 `_AtkAimMove`, 6 `_AtkMain`, 7 `_AtkReload`,
  8 `_StandReload`, 9 `_Damage`, 10 `_HoldDamage`, 11 `_Down`, 12 `_Respawn`, 13-18 the `_Wep_` switches, 19
  `_Wep_EqpRemove`, 20-27 ladders / fly down / door / intrude, 28 `_MvtPlay`, 29 none, 30-36 kick bonus / fixed item
  / equip / trap / partner help, 37 `_Dash`, 38 `_DashAttack`. `_State_AtkAimM` goes to 4 on entry when player
  +0x94 is set (the scoped weapon) and to 5 on the move; 4 and 5 go to 6 on the gun bit 0x80 and test 0x10 (lower)
  in 0x143550 / 0x143400 like state 2. `player::aiming` / `can_fire` knew only 1, 2, 6, so in state 4 the port sent
  0x80 for the right button (aim again) instead of 0x10, and nothing for the left. Both now include 4 and 5. Found
  by reading the recompiled switch; not checked in a match by script (no scripted way to give the Rocket Launcher).

Version 0.3.2, split-screen Local Match (2026-11-28; first planned as 0.3.0):
- One process per player (`split.rs`): the game has one guest memory and one `Host` per process, and Local Match
  already runs between port processes, so split-screen keeps that and makes it look like one game. Player 1's
  process owns the only window, the controllers and the sound. Players 2-N are copies of the same exe started with
  `<build> --child=N --player=N --home=<player 1's home>_pN --split-frame=NAME:WxH --scale=S --sfx-only --gk-auto=join`
  (plus player 1's `--fps` / `--upscale`); each logs to `build/split_pN.log`. A child has a hidden 64 x 64 window,
  opens no controllers, and quits when its stdin closes.
- Frames: player 1 makes a named shared memory block per child (Windows `CreateFileMappingW`, Unix `shm_open`;
  `revs-split-<pid>-<generation>-<player>`): a 64-byte header (magic "REVS", width, height, `seq`) and two BGRA
  frame slots, rows bottom-up. The child's `present` draws into an off-screen framebuffer (RGBA8 renderbuffer) the
  size of its part of the window, `glReadPixels` into slot `seq % 2`, then bumps `seq`; it doesn't swap. Player 1's
  `present` draws its own picture in its part, then each child's newest frame (`draw_split`: uploaded only when `seq`
  changed) and the green dividers (scissor + clear). A part with no frame shows "Player N is joining..." or "Player N
  disconnected".
- Layout (`cells`): the grid (2 x 1, 1 x 2, 2 x 2) whose 3:2 pictures come out largest, packed edge to edge with a
  divider of about 4 pixels at 1080p (`h / 270`), the group centred: black only on its outer edges. On 16:9, 2
  players sit side by side, 3-4 in a 2 x 2 grid. Mouse and touch points map through player 1's part
  (`window::picture`).
- Input: player 1's window routes each controller event to its owner (`split::owner`): the controller that joined
  as player N on the join screen, or with `--split=N` by connection order (fewer pads than players: they go to the
  last players). Other players' events go to their child's stdin as text lines, `b NAME 0|1` and `a NAME VALUE`
  (SDL names); a child's `poll_events` reads them from a thread's queue. Keyboard and mouse are always player 1's.
- A controller that drops out during the session (0.4; `split::pad_lost`, `adopt`): the port releases everything it
  held (`Input::PadLost`, the line `lost` to a child; input.rs `release_pad`) and that player's part shows
  "Controller disconnected. Press (A) to continue" (the button drawn, as the lost controller has it) under the timer (notice.rs `pad_lost`; the "?" icon covers the top left) until a controller takes the place. A press of
  A on a controller nobody owns gives it the lowest place without one (`Input::PadBack`, `back`); that press goes to
  nobody's game. Player 1 can go on with a key or mouse button instead (`keyboard_takes_over`); a controller's A then
  takes their place back, after the players who have nothing to play with. The other parts hear nothing, and a spare
  controller pulled out says nothing. Without a join screen (`--split=N`) the owners are worked out from the
  connection order when the first one drops. In a single window it is "Control disconnected" as before, and the
  controller's held input is released there too. On the join screen it still leaves its place (`pad_removed`).
  Tests: `REVS_PADS`.
- **The join screen below is gone since 0.4**: people join on the Match screen (see "One Match button").
- Join screen: player 1 (not a child, one player), on the Local Match menu (BtnSel1-3 + BtnOption, no BtnOK) with 2
  or more controllers (since the first test by hand: on Create Session, with the keyboard as a player; see below). While it is up, presses go to it (releases still reach the game, so nothing stays held) and
  autonav waits. A joins the controller as the next player, B leaves (player 1's B, or Esc / Backspace, closes it
  until the main menu), Start or Enter starts with everyone joined (`set_players`, autonav Assist). Back on the main
  menu (BtnOffline) after Local Match, or on Create Session / the Local Match menu after the split-screen's lobby
  showed (the lobby was left; not while a lobby's buttons show), `end()`: the children's stdin is closed, they are reaped over the next passes
  (stopped after 3 s), the shared memory generation moves on, and player 1 has the whole window.
- Menus by themselves (`autonav.rs`): screens are told by their buttons (`lyt::buttons`). Children: title → Local
  Match → Join Session → the first session row (230, 82) once a peer is available, player N waiting 100 frames per
  player before it (the host's game takes one join at a time; two at once dropped one), retried if dropped. Player 1
  (Assist): on Create Session, BtnSel2 opens Number of Players and the choice is `4 - N` COM players (None / 1 COM /
  2 COM); OK stays theirs. `--gk-auto=host` does the whole host side for tests.
- Lobby places: the game's Local Match is for 2 people. `BioVS_LocalConnect::Connect` calls
  `BioVS_Protocol::SetGamePlayers` (0x75d8c, return address 0xac784) with a value from the table at 0x31f3cc indexed
  by the Number of Players choice: 2 COM → 4 places, 1 COM → 3, None → 2. A third person joining is sent "entry
  full" (message 0x18, from `PrtSetup_PeerInfo::OnRecieve`, when the first `GetGamePlayers()` places are taken).
  In split-screen the hook makes it the number of players, 4 at most (`eight::players`, never fewer than the people).
  The COMs come after all people (`eight::at` `JOIN_COM_SLOT`; the game had COM 1-2 at places 2-3, before a 3rd
  person). A match started with a
  place still empty is ended by the host's game as soon as the stage loads ("connection lost"), so player 1's lobby
  OK is held (`split::blocks`, through touch.rs's claimed presses) and covered by "Waiting for players" (the Match
  screen's own "Waiting for P2" in free for all) until every
  split-screen player is connected. (`SetPlayerCnt`, 0xa9fc0, is something else.)
- Names: `BioVS_UserData::GetMyProf_Name` (0x9d1e8): the profile name is a C string at UserData +0x412 (at most 10
  characters; UserData is static at 0x38f56c, `JoinPlayerCnt` at +0x410). For player N > 1 (split-screen or
  `--player=N` windows) a hook at its entry adds "-N" (shortened to fit), so it is saved with that player's save.
- A guest is connected to the host only, so it couldn't name or colour the other guests: `displayNameForPeer:`
  returned nil ("unknown" in the lobby, blank on the results). The host's lobby message (type 0x10, 612 bytes: a
  10-byte header, then a 150-byte record per place: peer ID at +2, place at +0xa, name at +0x1c) has every name,
  but the game asks GameKit. Two port-only additions: a `Names` frame (type 7, "peer ID \0 name \0 ...", each
  window's connected peers, sent once a second and at once when a peer is let in), used by `displayNameForPeer:`
  for peers it doesn't know itself; and colours passed on in the `Colors` frame, `colors1<TAB>r<player><TAB>...`
  for colours a window heard from that player's own window (never passed on again, so an old colour can't come
  back; older versions skip "r1" as not a number). A player with no saved colour for a character gets the first one
  the people before them don't wear, so split-screen players don't all wear the default.
- Lobby colour balls only on taken places: an empty place keeps its hidden portrait button, but its "P1".."P4"
  picture (`Img<N>P`) isn't drawn.
- Checked by script (simulated controllers): the join screen, 3 players from it to the lobby (1 COM), leaving back
  to the main menu (one screen, children closed); 4 players (`--split=4`) through a full Docks match to Total
  Results with every name and colour right in all four parts; 2-4 joining one after another. Not checked: real
  controllers, 1440p / 4K full screen.
- Laser sight colour (`laser.rs`): each player's `GM_CtrlMain_Player` makes one `GM_CtrlSub_LaserSite` (ctor
  0x1599e8). The beam is an `ERP_Prim` at LaserSite +0xa4; `_Make_LaserSite` sets its colour once
  (`ERP_Prim::Set_PolColor(0xff202060)` → `_mceAppearance_setColor(app, 1, ...)`: R, G, B, A floats at appearance
  +0xac..+0xb8, the appearance at prim +8). A hook on `ERP_Prim::Draw` (0x1a3b8) called from `LaserSite::Draw`
  (return address 0x15a33c) writes the chosen colour (the game's alpha kept) before each draw. A window only makes a
  LaserSite for its own player (COM players have none, the others' beams aren't drawn), so the choice is the
  window's own, saved in `<home>/port_laser.txt`, never sent. Its selector is `PortLaser` on character select, right of
  the OK (`PortColor` is left of it; colorui.rs, "Selectors" below), shown only when character select is for your own
  player. The page number ("1 / 3", beside the name since 2026-12-24: `selector::counter`) is drawn by colorui.rs from the character: the
  game's counter (`InfoPageNow`, `MessSlash`, `InfoPageMax`, a panel and its backing, y 262 to 284) sat on the
  raised OK (252 to 296), and its digits are dark grey (unreadable moved off the OK), so lyt.rs `page_counter`
  hides it.

After the first test by hand (2026-12-03):
- Laser colour from the second match on: `_mceAppearance_setColor` (0x2eab28) writes the floats and sets the
  appearance's "changed" byte (+0x390); the engine copies the colour into its drawing state only when that byte is
  set. The port wrote only the floats: the first match's beam took them (its state was made after), later matches
  kept the red. The hook now sets +0x390 too.
- The dot: `LaserSite::Draw` draws the beam (0x15a338, when a global flag at +0x2f is 0), then, if the LaserSite's
  +0 byte is set (something was hit), the dot model at +0x14 with `GM_Element_Model::Direct_Draw` (return address
  0x15a324). Its texture is red, so a colour can't be multiplied in: from that Direct_Draw to the next
  `drawFigure` / `ERP_Prim::Draw` / layout draw / Render, `glBindTexture` binds a copy recoloured once per texture
  and colour (strongest channel → the colour's brightness, weakest kept as white: the white core stays).
- Range: `LaserSite::Entry(float)` (0x159764) sets the range (+0x124 hit distance, +0x128 limit); the player's gives
  20000 (0x148ca8). `Set_LaserParam` makes the beam `min(hit, limit)` long and the dot shows only on a hit, so a beam
  aimed at a far player stopped short. The hook gives 100000.
- Name entry: a key's touch area (`BtnChara1`..`26`, 58 x 94) reaches far above its picture (44 x 35), so the
  selection box sat across two rows; such keys are taken as their picture (`input::fit_keys`). The bottom row's
  pictures (123 / Space) are drawn at y 258, over the Z row (244-279): not changed.
- Split-screen: the join screen opens on Create Session (after the Local Match menu), not on the menu itself, with
  one controller or more: Enter joins the keyboard, always as player 1 (owner `u32::MAX` at index 0; controllers
  after it), Enter again starts, Esc takes it out (Esc without it closes the screen). A child's picture and sound
  wait until it is in the lobby (header word 4, `split::child_ready` from autonav); before, "Player N is
  joining...". Children run `--sfx-only` (the AudioUnit sound effects, no AVAudioPlayer music) instead of
  `--mute`. After a match (HUD seen, then the results), every split-screen player's autonav slides `SlBtnYes` on
  the rematch question; REVS_AUTOREADY test runs also press the results' OK.
  After a round a guest asks `BioVS_Matching::IsNetwork` (0x1a1dfc: reachability flags == 0x10002, reachable +
  local address) and shows "Wi-Fi Connection Error" when it fails. It is hooked (net.rs) and answers 1 while a
  GameKit peer is connected. Answering through `SCNetworkReachabilityGetFlags` instead was wrong: Game Center
  (`BioVS_GCLite`) reads the same flags, tried to send the guest's score and stopped on "Upload failed".

After the second test by hand (2026-12-03):
- The join screen opens after Create Session's OK, in the lobby. `SetGamePlayers` (0x75d8c, from
  `BioVS_LocalConnect::Connect`) stores the places at `BioVS_Protocol` +0x154c; the game asks 2 + COM. The hook gives
  the number of players (4 at most) and opens the join screen for 4 - COM players (Start waits for all of them). A join screen from
  `--split=N` never opens; there autonav still sets the COM players.
- The keyboard is player 1 from the start when `notice::scheme` is Keyboard as the screen opens.
- `split::removed` (lyt.rs walk): player 1's `BtnBng2P`..`4P` (kick, "BANG") are disabled with their pictures
  hidden, and left out of the buttons. In the lobby children have no back button for B (`input::back_button`);
  their B goes to their enabled `BtnCncl{n}P`, which takes back OK (it is not a leave button).
- Lobby colour balls: an empty place keeps its "P2" label (`Img2P`), so the test is its signal icon
  (`ImgIconAntn2P`), which every player and COM has.
- Player 1 skips the Local Match menu. Create Session's title reads "Local Match": `Get_Game` text 100 is read as 89
  (`tweaks::text_id`). Join Session found no session on one PC and stuck there; Profile shows the Local Match
  records: for a Records screen later.
- The join screen opens again on the next Create Session (unless OK was pressed and the session is still being
  made).
- `split::blocks`: presses on the lobby's `BtnName1P`..`4P` (they open a profile) are dropped; focus still lands.
- Test runs: with a real controller plugged in, `--tap` / `--hold` fingers are lifted by the controller code (they
  share its finger ids); drive menus with keys (`--key=..:Down`, `Return`) instead.
- Test runs: a real controller plugged in makes the scheme Controller until a key is pressed; `--key=150-153:Left
  Shift` makes it Keyboard before the join screen (it opens before frame 500 with `--gk-auto=host`).

After the third test by hand (2026-12-03):
- Menu jumps (flow.rs): a button's action ends in `BioVS_GameTaskManager::JumpNext(id)` (0x83aa0, called from
  0x81dc8; the current id at this +0x18). The hook changes the id for player 1: the Local Match menu (-10, or -280
  backing out of Create Session or leaving a lobby) becomes Create Session (-283), and from Create Session the main
  menu (-4). For everyone, the rematch question (-497, an overlay on the results) becomes its Yes (65535: back to
  the session's lobby), so it never shows. The earlier tap-through (`autonav::skip_local_menu`) flashed the menu.
  REVS_JUMPLOG=1 prints every jump.
- The join screen opens with no controller too (keyboard only: the keyboard is player 1 and waits for another). It
  needs every place the COM players leave, 2 at least. Only player 1 starts (A / Start on its controller, Enter for
  the keyboard; an early press plays `SND_VS_SE_CAUTION`). Player 1's B / Esc (or anyone's before a player joined)
  leaves: `split::leaving`, and autonav taps the lobby's BtnBack, then slides the leave dialog's (-288) `SlBtnYes`,
  whose action disconnects and jumps -280, i.e. Create Session. The join screen stays drawn ("Leaving the
  session...") until Create Session shows. "Play on one screen" is gone.
- Sounds (`Bio4_Sound::PlaySE(0x391d90, id, 100, -1)`, at autonav's next pass): a player joining (A, or Enter for
  the keyboard) plays `SND_VS_SE_SWITCH` (9); one leaving (B, or its controller pulled out) `SND_VS_SE_CAUTION` (6),
  as does player 1 trying to start before everyone is in. Plugging in or pulling out an unjoined controller is silent. The menus'
  ids: 5 `ICONPUSH` (cursor), 3 `KETTEI` (decide), 2 `KETTEISUB` (back), 4 `KETTEIBIG`, 1 `START`, 9 `SWITCH`.
- Hints on the join screen use the action bar's prompts (`actions::hints`): (A) / [Enter] Join, (B) / [Esc] Back;
  with everyone in, "Everyone ready. Player 1 must press Enter (A) to continue." and Continue.
- Lobby: player 1's focus starts on the map (`BtnSel`) on entering it.
- `--sound-test` (soundtest.rs): F9 / F10 / F11 step through and play the `SND_VS_SE_*` interface sounds (0-16, 41,
  43, 44), named on a panel at the top, to pick the join screen's sounds by ear.
- Fast join (the default since 2026-12-24; until 0.4.3 only with `--fast-join`, which the launcher gave and a plain start
  didn't; `--slow-join` turns it off, passed on to the children: the launcher setting `fast_join` Off; flow.rs `boot_turbo`, until
  the jump to Join Session's search, -303; nothing is on the network before it): the copy's game steps run back to back (uikit.rs: the `onTick` timer is due
  at once, no in-between frames), and `CMN_Timer::GetMilliSeconds()` returns 60000 when called from
  `Bio4_CTTask_CompanyAttract`'s `_Frame_Company` / `_Frame_Mascot` / `_Frame_HI` (task 3: company logo, mascot,
  "HI"; real-time waits), `Bio4_CTTask_DataLoad::_Frame_Loading` or `Bio4_DispCtrl::Sync` (the ~1 s fades). The
  title shows at ~0.9 s instead of ~9 (steps alone: 8.75 s). Task 3's first step loads (0.4 s): it opens
  `Acv_Tex.bin` (28 MB, the biggest file in the .ipa) ~30 times, and fs.rs unzipped it each time (0.054 s, 2 s in
  all) when files over 16 MB weren't kept; all bundle files are kept now (the .ipa is ~60 MB). REVS_JUMPLOG prints
  the game step count with each jump; one long step there means loading.
  A child then taps the title every 8 frames from the moment task 61 runs, and waits 6 frames on a screen instead
  of 20 until connected (in the lobby the short wait let the OK be tapped twice, un-readying). Join Session's
  search (-303) at 1.6 s instead of 19 (6.0 s with the turbo ending at the title, 3.5 s with Acv_Tex.bin unzipped
  each time). The search itself shows "Searching..." for ~120 steps (6 s) even with player 1's session found at
  once; while a peer is available (`gamekit::available_peers`) and until its list (-306), the turbo is on there
  too: list at 2.0 s, lobby at 2.7 s (was ~9 s). Connecting happens after the list, at normal speed.
  `REVS_SPLIT_AFTER=S` (tests, `--split=N`) starts players 2-N S seconds in, so they join a session already up.
  The menus can't be skipped. Their ids are steps of the title task's script (task 61; tasks 3 and 48 are the
  start-up and logos, and a jump to a menu id from them is refused and retried forever), and `JumpNext` from
  outside the script is undone; a button's own jump can be changed. Changing the title's jump (-4) or the main
  menu's Local Match jump (-10) to the search (-303) got player 2 to the lobby (~3 s sooner), but it was dropped
  as the match loaded (it received the match's data and sent none; player 1 put a COM player in its place). The
  menus' handlers set the match up: `BioVS_Hdl_Ttl_TMenu::OnInit` `SetNetworkAreaFlag(false)`, its `OnAction`
  `BioVS_CommonData::SetVSMode(2)` and the team format, `BioVS_Hdl_LocalTop::OnInit` the host wallpaper...; doing
  only the network flag was not enough. Skipping the search's own ~100 frames (`JumpNext(manager, -306)` from
  outside) never connected when player 1's session came later. GameKit announces 4 times a second (was 1).
  3 players with `--gk-auto=host` (title skipped then): player 2 in the lobby at 24.2 s, player 3 at 28.4 s.
- Help windows opened by the game itself: with player 2's save (home_p2, older than player 1's) a screen's
  first visit opens its Help window (`BtnAH` and a second `BtnBack` on top): the Local Match menu (-282), the
  session list (-307) and the lobby, where it hid the OK. Players 2-4 got stuck behind them (with or without
  the fast join). autonav taps the Help window's BtnBack whenever `BtnAH` shows for a joining player (before
  "in the lobby, done"); after that the player closes it with their controller.

| Switch | |
|---|---|
| `--split=N` | split-screen with N players (2-4) at start, no join screen; with `--gk-auto=host` the host side runs by itself |
| `REVS_FAKE_PADS=N` | N controllers counted as connected; on the join screen keys 1-N are controller 1-N's A |
| `REVS_PADS=F:N:EVENT;...` | from presented frame F simulated controller N (1-`REVS_FAKE_PADS`; a higher number: one plugged in later) sends EVENT through the real events' path: `a+` / `a-` (a button down / up, SDL names), `leftx=0.9` (an axis), `drop` (unplugged) |
| `REVS_PLUG_PAD=KIND[,KIND...]` | (since SDL3) SDL's own virtual controllers (`xbox`, `ps5`, `ps4`, `switch`, `switch2`, `deck`, `steam`: the one Steam puts in the Deck's place, `other`), plugged in two seconds after the start as real ones are, and no real one is used. `REVS_PADS` then drives number N through SDL, its mapping and labels: the names are PLACES there (`a` the bottom button, a Switch controller's B). Also `finger=X,Y` / `finger-`, `press+` / `press-` (the Deck's right trackpad), and with any number `key NAME+` / `key NAME-`, `click X,Y+` / `click X,Y-`, `move X,Y` (what Steam types and does with the mouse) and `tap X,Y+` / `tap X,Y-` (the touchscreen), through SDL, in window pixels |
| `REVS_DEVICE=xbox` / `ps5` / `switch` / `deck` | every controller is of this kind (pads.rs) |
| `REVS_KBM_TRACE=1` | each key, click and controller press with where it came from, and the keys and clicks left out (steam_kbm.rs) |
| `REVS_AUTOREADY=1` | autonav goes on in the lobby: OK whenever it shows (guests ready; the host starts 180 frames after every split-screen player is connected), and on the results after a match |
| `REVS_TEAM=1` / `2` | autonav picks Team / Free For All first: the host's Create Session (BtnSel1, then BtnSel`N`), Training's team screen (`2` = Team) |
| `REVS_EIGHT_SCORES=1` | 8 players: every `_AddScore` (whose handler, points, acting player, caller) and every bot score a guest passed to the host |
| `REVS_BTNLOG=1` / `2` | each new screen's buttons; `2` also every button's pictures and every image, every 50 frames |
| `REVS_GKLOG=1` / `2` | every GKSession data message (first 48 bytes; `2`: all of it); a repeated identical send is one line |
| `REVS_WINDOW=WxH` | the window's size (split-screen layouts at a given size) |
| `REVS_LASER=Green` | this laser colour, not saved (tests); `REVS_LASERLOG=1` logs each match's beam and the dot's texture copies |

## 0.4: pointer, selection box, MISSION OVER

- **Pointer** (window.rs `hold_pointer`, `show_cursor`; decided at the end of `input::pump`): in gameplay the system's
  pointer is hidden and held in the window (since the mouse aim SDL's relative mode, at the window's centre; before,
  `SDL_SetWindowMouseGrab`: Windows' `ClipCursor` on the client area),
  aiming or not. Anything else lets it go in the same pass: the pause dialog, the inventory, MISSION OVER, the results,
  the window losing the focus (SDL drops the clip then too), closing. In split-screen it is held only while player 1
  plays with the keyboard (`split::keyboard_plays`); otherwise only hidden over the window. Each change prints
  `pointer: held (..)` / `let go (..)`. A window that is never shown (`--hidden`, a split child) never touches the
  desktop's pointer: it only prints, with `[hidden window: not done]`. `--key=F1-F2:Focus Lost` makes a scripted run
  behave as if the window had lost the focus. The "?" icon stays as a picture over its F1 / View prompt.
- **Screens** (input.rs): `Screen::Over` is the match picture (a scoreboard root) with the game's input off, not
  paused and no dialog (`BtnOK` / `BtnYes` / `BtnNo` / `SlBtnYes`): before "Mission start" and from MISSION OVER until
  the picture goes. Nothing is drawn (box, pointer, actions bar) and presses do nothing. The HUD's own buttons
  (`hud`: `BtnPause`, the weapon icon, `ActBtn_*`) are never selectable in menus: while the pause dialog opened the box
  sat on the pause button for 2 frames.
- **OK first** (`paged`): screens with `BtnPrev`, `BtnNext` and `BtnOK` (Total Results, Player Kills, character select,
  stage select) open with the box on OK. Turning a page keeps it on the arrow (the results: the page number), so
  repeated presses go on turning. On the results (a paged screen after a match) every button goes for the fade
  between two pages (about 9 steps), so the arrow is remembered (`page_arrow`) until the match, the lobby or another
  screen; a page without it puts the box on OK (`page_start`). A / Enter and Start do nothing during that fade, nor
  for the first second after the results open (`RESULTS_HOLD`; not again on each page). autonav taps by touch, so the hold
  doesn't stop test runs.
- **Training's setup** (the Match screen in one window) has the lobby's colours since 2026-12-24: LB / RB on every row,
  the colour bar on a COM's character select (colorui.rs `Screen::Setup`, `set_edit`: the row).

- **Box and bar with their screen** (gfx.rs `Overlay`, lyt.rs `take_drawn`): input.rs works from the buttons of the
  last *complete* frame, up to 2 game steps (0.1 s) older than the picture being presented. So after the inventory or
  the pause dialog closed, the box, pointer, badges and actions bar stayed on 2 pictures of the match, and the "?" icon
  on the inventory's first one. `present` now knows the root layouts drawn into its own picture: the inventory's parts
  show only with `Sub_lytAC` on it (enabled), a menu's only if the scoreboard isn't there or was already there when
  they were made (a dialog over the match), gameplay's "?" icon and prompts only with the scoreboard and no inventory.
  In-between frames go the same way. Between two menus the box can still be 2 steps late.
- **Back arrow flash**: a press on `BtnBack` turns its pictures on again; a layout already walked this frame was not
  looked at again, so the hidden arrow showed for one step. `on_draw` now hides it at every draw.
- **Bluetooth notice** (flow.rs `BLUETOOTH_NOTICE`, -9): the first Local Match of a save. The main menu's
  `TestCondition` (0x91350) asks `BioVS_UserData::IsSelectedLocalMatch` (+0xd, `savevs7.dat` offset 27), and if not set
  it sets and saves it, then takes the jump to the notice. The port sends that jump where the notice's OK goes.
- **Unknown options** are printed at the start ("unknown option, ignored"): zsh passes `$KEYS` as one argument, so a
  loop-made list of `--key=` options reached the port as one that starts with a space, and was ignored in silence.
  That was the Mac test's "Enter and clicks do nothing on the results". In zsh use `${=KEYS}`, or an `sh` script.

## 0.4: help window, focus pause, safe answers, menus by mouse and stick (2026-12-17)

The game designer's six small items before 0.4 (`out/plans/design-review-2026-12-16.md`, section A).

- **Computer players' colours** (eight.rs `PL_SET_CH`): `GM_CtrlMain_Player::Set_ChEntry` gets your character in r2
  (game number: 9 for Wesker); both callers pass r3 = 0, and the port read r3. So every window took its own player for
  Chris, and players 5-8 avoided Chris's saved colour instead of yours: in the user's playtest P1 Wesker and P5 Jill were
  both Red. Seen with `REVS_TWINLOG=1` (`colors: your character N`, `twins: ... characters [...]`).
- **Help windows** (input.rs `help_window`, `auto_help`): the window with "Auto Help Off" (`BtnAH`) toggles one flag,
  `BioVS_UserData` +0xb (`SetAutoHelp` 0x9d044 from `BioVS_Hdl_Help::OnAction`; byte 28 of `savevs7.dat`: 1 on a new
  save, 0 after the button), so the old box on it made Enter switch off every later help window. A Help window the game
  opens by itself (none of ours or the mouse's presses on "?" in the last 2 s) now has no box: A / Enter press its
  back button (the actions bar says "Close"), any direction puts the box on the button. One opened with F2 / View or "?"
  works as before.
- **Focus pause** (until 2026-12-24; now pause8.rs `focus_lost` alone too, below): the window losing the focus during play (gameplay or the
  inventory) in Single Player taps the back button (the inventory closes) and then the pause button, every 0.3 s for at
  most 10 s, until the pause dialog is up. Nothing before "Mission start", from MISSION OVER on, with the dialog up, in
  split-screen (there it is the pause for everyone, below) or a Local Match. A match that starts while the window has no focus is not paused.
  Prints `focus lost in play: pausing` / `paused`. Hidden runs count as focused: test with `--key=F1-F2:Focus Lost`.
- **Safe answer first** (input.rs `safe_start`): the pause dialog ("End the mission...?": `PAUSED` set and play within the
  last 30 frames; its screen has no scoreboard behind it), "Quit Training?" (Training's setup within the last 30 frames:
  it isn't drawn under its dialog) and "Delete all saved data?" (the main menu within the last 30 frames) open with the box
  on Cancel (`BtnNo`). The user's exception to "the first option". Reset Data deletes as soon as Yes is chosen: the game
  asks nothing else and goes back to the title. So does player 1's "You will leave your current game session. Continue?"
  (Back in the Local Match lobby): known by its jump (flow.rs `leave_question`, id -288, the dialog opening within 40
  steps), because the lobby stays the current id under it. Its Yes ends the session for everyone at once. Players 2-4
  have no Back in the lobby, so they never get their own question. Rematch, pick up and the online questions start as before.
- **Menus** (input.rs): the right mouse button goes back like Esc (not on the main menu; held since the screen before it
  does nothing until released, `right_stale`, which also keeps a right click that closed the inventory from aiming). The
  pointer is drawn only after the mouse moves or clicks (or the right stick moves it) and goes at the next key, button or
  left-stick tilt (`pointer_shown`). The left stick moves the selection box like the D-pad, with its repeat (`stick_dir`:
  tilt 0.5, diagonals near 45 degrees); only the right stick moves the pointer.
- **Launcher** (`tools/release/recomplauncher.json`): Screen (as set in the game / Window: `--windowed` / Full screen:
  `--fullscreen`), Frames per second (as set in the game / 40 / 20 / 60: `--fps`), Picture sharpness (Automatic / 1x / 2x / 4x:
  `--scale`), Overall volume (`--volume`, a slider: passed once it was moved). The launcher keeps a choice by its number: new
  ones go at the end, and the first one gives no option.
  `--fps` reaches split-screen parts already; a `--scale` asked for now caps theirs too (`gfx::SCALE_ASKED`).
- Test aids: `REVS_CHAR=N[,N2...]` (autonav: Training's setup, or the host's lobby with `--gk-auto=host`: your portrait,
  Next N times from the character shown, OK; one number per match), `--key=F:Move:X,Y` (the mouse moves there).

## 0.4: full screen that can be recorded

Windows' "desktop" full screen of SDL (a GL window that covers the screen exactly) was shown by the driver directly,
past Windows' compositor, so recorders got almost no new pictures. Measured on 2026-12-15 (RTX 3060 Ti, 1920x1080,
Windows 11) with a moving bar drawn over the title and repeated `CopyFromScreen` grabs: 38 grabs in 2.3 s gave 1
picture; with a borderless window one pixel taller than the screen (its top row above it), 33 grabs in 1.9 s gave 33.
So on Windows `toggle_fullscreen` (the start too) makes that window; the same cause and fix as the RE4 port. A maximized window is restored first and
maximized again on the way back (SDL3 doesn't size a maximized one). The
drawable size the rest of the port sees leaves the extra row out, and the mouse's points are moved down by it
(`picture`). Linux and macOS keep SDL's full screen. Test runs with `--frames` always start in a window.

**Snipping Tool stayed under it (user, 2026-12-20):** "The game seems to be on top so I could not get anything shown"
(Snipping Tool, full screen). RE4 and RE:D have the same window but are on SDL3, which gives a borderless window the
style `WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX` (the frame is hidden in `WM_NCCALCSIZE`): its hint
`SDL_BORDERLESS_WINDOWED_STYLE` is on by default. SDL2 (2.26.4 here) has the same hint off by default and made a bare
`WS_POPUP`, the kind of window Windows takes for a full screen program. `window.rs` now sets the hint. Read back on a
hidden window (temporary code, 2026-12-20): full screen without the hint style 0x86020000 / ex 0x10, with it 0x86ca0000 /
ex 0x110 (SDL3, since 2026-12-26, has it on by itself); in both the window is (0,-1)-(1920,1080) and its client area the whole of it (1920 x 1081: no title bar or
edges drawn); Alt+Enter gives the framed 960 x 640 window back and full screen again the same style. Whether Snipping
Tool, Game Bar and OBS now show over it was not tried here (no visible runs): the user tries it.

## Far windows with moving stripes: 24-bit depth (2026-12-22)

The user: "when I aim at the far windows of the castle, they seem to jitter". The dark "planks" over them were stripes of the wall:
the game asks for a 16-bit depth buffer (`CreateEGLHandle` 0x284ec, 0x81a5) with near 1 and far 2000 (`GM_CtrlMain_Camera::Set_Start`
0x118b70), draws with `GL_LEQUAL` and never uses a polygon offset. `gfx.rs` `depth_format` makes it 24 bits, for every stage, menu, split-screen
part and render scale (the same cause and fix as RE4's church windows). The game's data is fine: with 24 bits nothing is left to fight.
The iPhone's PowerVR chip works depth out per tile more finely than the buffer asked for, which would hide it there (not checked on a device).

Checked on one frozen moment with a scripted camera, the depth buffer switched between the pictures (temporary code): 192 views
on the 3 stages, 26 with stripes at 16 bits (15 in the castle), and 24 bits equal to 32 bits float in every pixel. The stripes
don't depend on the render scale (1, 2, 4, 8) or on the blending between steps.

## Language page (2026-12-23)

Decisions: DESIGN-CONTROLS.md, "Language". `langpage.rs` (the page), `lang.rs` (which language), `syslang.rs` (the
computer's).

- **The game's page** (`Bio4_CTTask_LanguageSetting`: Init 0x55f34, Frame 0x55d88, Term 0x56564, OnChange 0x55b9c, OnOK
  0x55d70). `this`: +8 state (0 opening, 1 open, 2 leaving), +0xc step, +0x10 the language marked, +0x14 the one marked at
  first, +0x1c..+0x30 the six buttons by language. Layout `OptionLanguage`: `GrpEn` (four buttons) shown, `GrpCh` (`BtnCh1`,
  `BtnCh2`, a second `BtnDef`) hidden. OnChange knows all six; Init hooks up four. The port's Init runs the game's, shows
  both groups, gives the two Chinese buttons a handler of the same class (guest memory at STATICS + 0xc00, its count
  kept high so the game never frees it), and moves the buttons. As it leaves, the game shows every button of a group
  again: the second `BtnDef` is also moved off the page.
- The buttons are `LYT_Cmp_ToggleButton` (0xa8 bytes: **no** touch areas at +0xb0 / +0xc4 as other buttons have). lyt.rs lists
  them only on this page.
- **The names** are a picture of the port's (`assets/language_names.png`), drawn over the buttons as solid as they are in
  that picture (`on_draw`), since the game's fonts lack some of the letters.
- **The language**: `BioVS_UserData` + 1, in the save at 0x10 of `savevs7.dat`: 0 Default, 1 English, 2 French, 3 Spanish,
  4 Simplified, 5 Traditional Chinese. For 0 the game asks `GetDeviceLanguage` (0x59580), answered with the computer's
  language. `lang::in_use` (the text system's +0x8c, 0x38f568) is the language of the texts really loaded: the port's words
  follow that one, so they never ask the font for letters it doesn't have.
- **Marks over the players** ("1P" / "P1"): the row is `GetLanguage`'s answer to `SetMarker` (`lang::marks`). Default giving
  English keeps row 0, so the marks look as before; so does a converted save, until another language is chosen.
- **Saves from before this version** with 0 get 1, once: `port_language.txt` in the save folder says it was done. Split
  players' saves aren't converted; their windows get player 1's language with `--language=N` (made by split.rs, only with
  `--child`).
- **Reset Data** loaded the default language at once, under its own question: from Chinese the question had empty boxes
  while it faded. The two loads now wait for the next `JumpNext`; the game draws the
  question once more in that step, so it is left out there. (One black picture follows, as in 0.4.3 and in every language: not looked into.)
- **The computer's language**, read once at the start and printed (`language: Default -> 4 (zh-Hans-CN, from Windows)`):
  Windows `GetUserPreferredUILanguages`, macOS `CFLocaleCopyPreferredLanguages`, Linux `LANGUAGE`, then `HOST_LC_ALL`, `LC_ALL`,
  `LC_MESSAGES`, `LANG` without `C` / `POSIX` (Steam starts games with `LC_ALL=C` and keeps the real one in `HOST_LC_ALL`), and in
  Game Mode Steam's own language from `registry.vdf`. The first language in the list that the game has wins; none: English.
- Run on a real Mac (Default -> Spanish) and a Deck (English only), 2026-12-25.

## Pickups fill your stacks (2026-12-22)

The user: with a full stack and one with room, another grenade "creates another 'new' grenade item, it should instead add up". The
original does that: `BioVS_GameAttacheCase::Regist` 0x110e40 always takes the first free slot, for every item; only the
inventory's Combine puts stacks together. `stack.rs` answers at `GM_CtrlParam::Set_AC_GetItem` 0x154e20 (your own pickups only: from the
ground 0x13d22c, from an item box 0x145478): stacks of the same item with room are filled first, in case order, and the rest goes on to `Regist`.
Which items stack, and up to how many, is the game's combine table (`Bio4_ItemInfo` 0x390c88 +0x68 / +0x6c, both items the same: how 0
= the ammo's most, +0x2c; 2 = the most at +6; how 1, two green herbs, makes another item and is left alone).

- Full case: from the ground the stacks take what fits and the rest stays there (its count is lowered; items on the ground belong to
  each window alone), with the game's error sound. An item box is taken whole or not at all, as in the original.
- Stacks that were split before aren't merged. Give, start sets, Combine and COMs don't come this way. Reload takes from the smallest
  stack first and goes on to the next (`Reload` 0x1107a0), as before.

## A press of E that picked nothing up (2026-12-26)

Now and then E (A) at an item did nothing and a second press took it. The game looks at the action button in one place,
`GM_CtrlMain_Player::_Check_ObjTouch` 0x14399c, which only `_State_Move` (state 0) runs, and the button's bit lasts one step. So a press
was lost when the player was staggered (state 9, up to 26 steps), reloading (7, 8, up to 34), changing weapons (32, 11-15), had the gun
up or on its way down (1-3), or was hit in the very step of the press: the "Pick up ...?" prompt was still on screen then.
By its code, a touch on the original's button is lost the same way (not tried on a device).

- **Kept press** (`player.rs` `Press`): a press the game didn't look at (`CHECK_TOUCH`, hooked, sees the bit) is kept, for an item on the
  ground alone, until the player can act again (stagger, reload, swap) and 1 s more; that second also runs while the gun is up or the
  player walks. In state 0, once the step's prompt is that of an item (event 0), the game gets the bit again. A press the game looked
  at is over, item or not. Doors, traps, melee, ladders, going down: forgotten.
- **Quick taps** (`input.rs` `tapped_keys`, `tapped_pad`): E, Q, R (A, B, X, LB) pressed and let go between two passes of the run loop (a tap
  under 50 ms at 20 pictures a second, or a pass that took long) were never seen; in play they count now.

Missed presses, scripted, an item at the player's feet at a random moment (old build, new build):

| Presses | Setting | Old | New |
|---|---|---|---|
| E, standing | 4 players, stage 0, 60 fps | 5 of 100 | 0 of 100 (1.5 s kept, no waiting rule yet) |
| E during a reload, swap or aiming | 4 players, stage 0, 60 fps | 37 of 60 | 0 of 60 |
| A during a reload, swap or aiming | 8 players, stage 1, 20 fps | 33 of 60 | 2 of 60 |
| E tapped for 30 ms | 8 players, stage 1, 20 fps | 18 of 100 | 0 of 100 |
| E, walking | 8 players, stage 1, 60 fps | 15 and 6 of 100 | 2 and 0 of 100 |
| E held 0.9 s, busy as above | 8 players, stage 2, 20 fps | 33 of 60 | 5 of 60 |
| A, standing | 4 players, stage 2, 20 fps | 16 of 100 | 3 of 100 |

What is left is the game's rule: lying down (state 11), the gun kept up, a ledge to jump down right there (it comes first), or running out of
the item's reach in the step of the press (seen once on the old build; the prompt on screen is a step old).
Doors, ladders and other prompts pressed while busy are lost as before. Real keyboards and controllers, Mac, Deck, split screen and online: not tried.

## Mouse aim (2026-12-21)

With the weapon raised the aim turns as far as the mouse moved (`aim.rs`, from the RE4 port; what was decided:
`docs/DESIGN-CONTROLS.md`). The virtual stick isn't used: it turns at a speed, with a top speed.

- **Counts.** `input.rs` adds up `Input::MouseDelta` while player 1 plays with the keyboard and mouse, in play, with the
  focus. `aim::step`, at the start of every player step (`GM_CtrlMain_Player::Main_Mission`), uses all of them in states 2
  (aim), 4 (scope), 5 (lock-on) and 6 (fire) and throws them away in any other. 0.04 degrees a count, times the chosen speed's part
  of Normal ([player +0xbc + 4n]: 150, 225, 450, 900, 1350), times the scope's field of view / 45 (always 45 here).
- **What turns.** Yaw: object +0xa4 through `GM_ObjBase::Set_TurnY` 0xf8d60, then `ERP_CalcMtx::Set_Translate` 0x17ac4 (Set_TurnY
  leaves the matrix without its place; that is +0x94, not +0x88: see "The camera during a shot"). Pitch: handler +0x150 (0-65536), the pose set with
  `GM_Ctrl_ObjScript::Set_BlendEntryAct` 0x112a54. Scope: its camera's +0 / +4 (up and down stop at 15984), and the body and
  its pitch with it: the game sets those two from the scope only in the scope state, so after a turn and a shot in the same step
  the view went back to the old direction for the whole recoil. The drawing camera, its mover and the
  weapon's place turn in the same step, else the camera trails by about 10 steps.
- **Shots.** The shooter's part decides what is hit, along the weapon's line, and that line is the last drawn picture's. So
  `aim::fire` (hook on `_Cmd_Ch_AtkWep` 0x116668) turns it by what no picture has shown yet: this step's turn, and at 40 / 60 fps
  the rest of the last one (`interp::unseen`). Up and down the arms also carry the line's start (up to 700 units for 30 degrees), moved
  along a measured path (`START_HEIGHT`, `START_AHEAD`). Through the scope the shot takes the drawing camera's look direction (+0x28), turned in `step`.
  Units: the line's muzzle and start go with the object's position (+0x88); the weapon's place and the camera with its matrix
  (+0x34), 256 times bigger; the drawn matrices of interp.rs are the position / 256.
- **The camera during a shot** (fixed 2026-12-22; the user: "when i am shooting enemies the camera wobbles weirdly"). Aiming, the camera
  hangs on the weapon's own place. At a shot the game keeps the weapon's place less the body matrix's (player +0xe8) and hangs the camera on
  the body's matrix until the shot is over (`_Set_AimingCamIsAction` 0x13bae8). A character's matrix is put at +0x94 (`GM_Obj_ChBase::Set_Transform`
  0xef384): the position +0x88 less +0x3b4 (1000). The mouse aim put it back at +0x88 (as `Main_StaTurn` does), so in the steps the mouse moved
  the body counted as 1000 higher: the camera's height went up or down by up to 3.9 drawn units (eye height 17.7) and back at every shot in
  which the hand started or stopped. Angles and hits were right all along. Measured by script at 20, 40 and 60 fps with irregular hand moves
  and with the first two weapons of the three characters: height swings of 7.5 before, 0.2-0.9 after (what the raised weapon itself does).
- **Fast turns at 40 / 60 fps** (`interp.rs`). A turn over about 25 degrees in a step counts as a cut, and a blend of matrix values
  fails near half a turn. `aim.rs` reports the mouse's turn (`turned`): it is taken away before the cut test and the blend, for the
  camera and the player's body, and put back in part. A real cut still fails the test.
- **Lock-on** (the option "Auto-aim function", on by default; state 5). It starts in the aim state (0x1487ec) when the laser ([player +4]) +0x10 says
  "another character than before". `step` clears that flag while the mouse has the aim (`MOUSE_AIMS`: from its first move until W A S D or the stick aims) and for 10 steps after its last move; moving during a lock-on ends it with
  `_Change_State(player, 2)`. Not changed: the laser check runs for every picture, so at 40 / 60 fps the in-between pictures clear
  the flag before the game's step reads it, and lock-on starts far less often than at 20 fps.
- **The pointer.** `hold_pointer` uses SDL's relative mode (raw counts, no Windows acceleration, the pointer held at the window's centre
  only with the focus). It is program-wide: never called for a hidden window or a split-screen child. Let go, the pointer
  is put at the centre of player 1's part, and the event of that jump is dropped. The first move after it was taken is dropped too.
- **Control scheme.** Moving the mouse in play never changes it (`nudge`); buttons, wheel and keys do.
- Other players' parts get the yaw as a full float at once (over 5.6 to 22.5 degrees, by distance) or within 5 steps, and show it without
  a spin; the pitch comes as a 7-bit pose blend.
- Test: `--key=F1-F2:MouseMove:DX,DY` and `REVS_AIMLOG=1`. Checked by script (2026-12-21): 1000 counts = 40.00 degrees at 20, 40 and
  60 fps, windowed and 1920x1080, 1, 2 and 4 parts; a turn and a shot in the same step hit with every gun (up to 12000 units, also a
  moving target, also players 3 and 4), rockets and grenades fly where aimed; the keyboard and a controller give the
  angles of 0.4.3. Not checked: a real mouse (speed, capture and release, second monitor).

## Loading a match (2026-12-23)

From OK on the Match screen to the match. Timed by the log (`REVS_BTNLOG=1`: OK's tap to the first
`Sub_lytHealthBar`), `REVS_STEPLOG=60` shows the long steps.

| Part (alone, 8 players) | Time | Who |
|---|---|---|
| "Beginning mission", its fade | 1.4 s | the game's own pace |
| Loading screen at full light (`BioVS_Hdl_LocLoad`) | 0.6 s | the game: about 1 s at least (`_Frame_Loading` state 1, its timer) |
| Its fade-out (`Bio4_DispCtrl::SetFadeOut`, 500 ms, called at 0x54aec) | 0.6 s | the game |
| Black: `_SendGameStart` until everyone is ready, then task 25 | 0.6 s | the game |
| Black: the match's first drawn step, images to GL | 0.4-0.7 s | one step, the picture stands still |

- **Players 5-8 were waited for (since 0.4.2; a match alone with more than 4 players): 10 s in every match.**
  `Bio4_CTTask_DataLoad::_SendGameStart` (0x5332c) starts the match when `BioVS_Protocol::IsReady()` (0x75b18) says that
  every player up to the count at +0x154c is in and has 4 in the words at +0x14fc, or after 200 steps. The words of
  players 5-8 stay 1: they are the computer's and nobody reports them. `eight.rs` `is_ready` answers for players 2-4
  only. In Local Match the count stays the game's 4, so it never waited there; people who still load are waited for as
  before.
- **The enlarged images were read in the match's first step** (1.3 to 3 s with the picture standing still; a stage's is
  4096 x 4096). `texload.rs` reads them on up to 4 threads from the loading screen's first frame, with the outfits'
  colour pixels (`recolor.rs` `prepare_outfit`); `textures.rs` takes them at the upload. The lists there (stage,
  outfits, always) come from what each stage's first step uploaded: a wrong or missing entry only costs time. What is
  left 8 s after the last use is let go.
- `png_read` unfilters each row where it lands, whole pixels at once: 4096 x 4096 in 0.27 s instead of 0.5, and without
  a second 64 MB buffer.

### The players' list from OK to the match (loadscr.rs, 2026-12-23)

Spec `out/plans/loading-list.md`, pictures `out/mocks/loading-list/`. The Match screen's title, stage and rows stay in
their places until the match is ready. The game's three screens on the way (the dimmed Match screen with "Beginning
mission", `BioVS_Hdl_LocLoad` with its own list, black) run and are drawn as before, but `present` shows a page of the port's
instead:

- **The page** is the Match screen's own picture: matchscr.rs `draw` draws the layout, copies the picture (`copy_page`) and
  only then draws OK and its own parts. At OK the rows are drawn on that copy once (`bake`, as they look when nothing
  can be pressed: `Look::leaving`), because the match's loading lets go of the menus' sheets. The last picture with the controls
  fades out over it (0.15 s). Drawn each time on top: "Beginning mission" (text 135) on OK's plate, then the line and
  "Loading..." (text 0) in the places of the game's `ProgBer2`, `ProgBer` and `Mess`.
- **It begins** at the jump to "Beginning mission" (-273 alone, -301 player 1's, -322 the others'; the loading
  screens are -274, -302, -321). The split lobby fades its list 4 steps before that jump: it begins at that fade (player
  1: `starting()`, the others: ready), and ends after 2 s if no match follows.
- **It ends** at the first picture with the scoreboard on it: 0.3 s to black, then the match (its first 2 s are its "BEGIN
  MISSION" anyway). At once: any other jump, a button that can be pressed on the loading screen (a dialog: a player lost), 60 s.
- **The line** is the game's, up to 90 %: the game's own is full about a second before the match can start. Full at the end.
- **Not longer:** the loading's own fade to black (`SetFadeOut` 500 ms, return address 0x54af0) isn't seen any more and is made
  1 ms; that is more than the 0.3 s fade at the end.
- Coin Shoot has no Match screen and keeps the game's loading screen (rows8.rs).
- Test: `REVS_LOAD_SHOTS=N` with `--screenshot` saves the N pictures after OK. Log lines "loading list: ...".

## Quit question (2026-12-21)

B / Esc / Backspace on the main menu ask "Quit game?" instead of closing the game (spec `out/plans/quit-question.md`, mock
`out/mocks/quit-question/`, the user's decisions in `docs/DESIGN-CONTROLS.md`).

- **One question, two uses** (`pauseui.rs`): `Look::Ask(Asks)` is either the split pause's "End the match for everyone?"
  (`Asks::End`) or "Quit game?" (`Asks::Quit`, opened by `ask_quit`). Same window, Yes slide bar, Cancel, keys, fades and
  sounds; the dim is `dim()`: black 0.75 over the main menu (the game's own dialogs' 25 % brightness), 0.5 over a match as
  before. `update` returns true once the Yes knob is across; input.rs then sets `window.quit` (exit code 0).
- **Opening** (input.rs, the B branch): `main_menu()` with no help open, a new press only (`b_held`). A split-screen child
  does nothing there (prints "B on the main menu: nothing (a split-screen child)"). Right click still does nothing on the
  main menu.
- **While it is up** `covers()` is true, so `paused()` takes the keys: Up / Down, Enter / Space / A, Esc / Backspace / B /
  right click cancel. For this question F2 / View and Start do nothing, and the main menu's box and screen signature are
  kept, so Cancel puts the box back where it was. Once the knob slides nothing but the window's X stops it. A new B while it
  fades out opens it again from where the fade is.
- **The window's X / Alt+F4 / Cmd+Q** (SDL quit) close at once as before, also with the question up and in a match.
- **Two fixes found on the way:** (1) the window and the Yes bar's strip are on `Sheet::Windows` (2d_cmn_00), which the
  game hasn't uploaded on the main menu, so they weren't drawn: `textures::want_windows` loads the port's own copy from
  Acv_Tex.bin on the main menu (as `want_faces`), and `sheet()` falls back to it. (2) Enter / A on Cancel also pressed
  Local Match a moment later: `a_follow` (A with no box: press at the pointer, and follow it) was still on since the title's
  Return, and the still-held A pressed at the pointer once the question was gone. `paused()` now clears `a_follow` / `a_at`
  (the pause for everyone too).
- Log lines: `quit question: open at T s`, `faded in at`, `yes at`, `knob across at T s, closing the game`, `cancel`,
  `yes (dragged), closing the game`.
- Checked by script (2026-12-21, hidden, Windows): the spec's 14 checks; the fade (0.15 s) and the knob (0.25 s) are the
  same at 20, 30 and 60 fps; the split pause's question works and looks as before. Esc / B don't leave the title screen at
  all, so "leaving the title with Esc held" was checked as Esc pressed during the change to the main menu and held across
  it. Not checked: a real controller, sounds, macOS (Cmd+Q) and the Deck (Steam > Exit game).

## Selectors (2026-12-24)

Every value one steps through looks and works like the two on the game's Control Settings page: a strip with the name, under
it the value between two arrow buttons. Spec `out/plans/selectors.md`, mocks `out/mocks/selectors/` (variant A).

- **`selector.rs`** is the element: `ui(&Selector)` gives its parts (arrows from the plates' sheet, strips from the windows'
  sheet, both the game's own as loaded; any width from about 110), `hit` what a press lands on, `light` / `lift` / `lit` the
  arrow shown pressed (while held, 0.1 s at least). `live: false` is one that can't be changed: no arrows, never the box.
- **Who uses it:** matchscr.rs (Match Type, Players), colorui.rs (Color, Laser Sight), results.rs (the page number, without a
  name; "Results" below). `matchscr::change_sound` plays the
  game's sound for a changed value (9) once a pass; nothing changed, no sound.
- **Input** (input.rs): `selector_at`, `is_selector`, `step_value`, `game_button` are the one place that knows them all. LB / RB
  (Q / E) step; held, only values in order go on (Players, the aim speeds). Both held: nothing. The box moves by
  `matchscr::step` and `colorui::step_box`. Only the mouse's and A's finger press selectors (`touch::presses`): the hidden
  `BtnBack` of character select (39,281), where B's finger goes, is on Color, and the trigger's fixed point (441,281) on Laser
  Sight.
- **The stage's plate** on the Match screen is 192 wide instead of 250: `matchscr::narrow_stage` moves the game's own parts at
  every draw (button, touch areas, plates, picture, name, and `GrpStage` for the other parts of a split-screen).
- **Control Settings** (`ctlpage.rs`): the page stays the game's (`Bio4_CTTask_ControllerSettingA::Render` 0xf7f8; its two
  `LYT_Cmp_Counter` at +0x10, +0x14). In the button list each pair of arrows (`Inc`, `Dec`) is one selector (`PortAimGun`,
  `PortAimKnife`). A step sends the game's button its own events (`LYT_CmpProduct::postEvent` 0x33838: 0 down, 1 up on it), so
  the game changes, saves and sounds. The arrow at an end is grey (picture colour +0xac = 0x6b6b6bff) and sends nothing. A button's
  pictures are at +0x90 (`Wait`) and +0x94 (`Press`). The game writes the save on the page's OK, as before.
- **Sliders and switches** (`setpages.rs`, 2026-12-24): Sound (`SldBGM`, `SldSE`: 0 to 10), Auto-aim, Auto Help and Profile
  Display (`Swt`), Other Settings' "Inverted Controls" (`SwtFlip`). The game has them for a finger only; now lyt.rs lists them
  (`Kind::Level`, `Kind::Switch`), so they take the box: left / right, Q / E, LB / RB and the wheel change them, Enter / A is one
  step up or flips the switch. A slider is set with `SetVal` (0x44aa4) and sent a drag's events (0, 2 or 3, 1); a switch gets a tap
  through its own `doMsgProc` (0x44728). Left / right move the knob; the word it leaves free is the choice. Up / down visit every row (`next_row`). Icon Transparency and
  Shake Sensitivity never take the box: the port keeps both at 0. They must not go through `clear_bar`: +0xb4 and +0xc8 are not
  touch areas there. A slider's +0xb0 (its finger) isn't set until the first touch: never test it.
- **Auto-aim's text** (2026-12-25): its box (`Mess`) is 240 points wide and cut both ends of the longest lines off;
  `lyt.rs` `wide_message` makes it 320 (the window behind it is 360).
- **The last English-only texts** (2026-12-25): notice.rs's messages are `Word`s (English until the game's font is there),
  and "Press any key" has a picture per language (`title_press*.png`, all from `tools/make-title-press.ps1`). The title's
  sheet comes before the game has loaded its texts, so `textures.rs` `press_language` changes the picture on it later.
- **Checked** (hidden runs, Windows): keyboard, mouse and scripted controller on every selector; one sound per change; both ends;
  Team; colours others wear; a computer player; Coin Shoot; split-screen 2 to 4; all five languages with the three stage names;
  1280x800; the page from OK to the match. Not checked: a real controller, a real mouse, Mac, Deck.

## Results (2026-12-24)

After a match of the Match screen (alone or with others): Total Results (page 1) and Player Kills (page 3) in the Match
screen's rows, and the page number as a selector on all six pages. Spec `out/plans/results-rows.md` (its section 0 is what the
user approved), mocks `out/mocks/results-rows/`. Coin Shoot's results are the game's own (`VS_MODE` 0x391654: 4 Training, 2
Local Match; else nothing is touched).

- **`results.rs`** draws after the game's layout, into its picture, as rows8.rs and matchscr.rs do. The game's page is only left
  out of its drawing (`Sub_lytRsltInfo1` / `3`, `BtnPrev`, `BtnNext`, `BtnHelp`, the number's parts at y 262-265); it is drawn
  once unseen while its sheets aren't loaded. The rows are `matchscr::person_ui` / `row_ui`, 27 points higher than there.
- **Between two pages** there is a picture without any of the six visible: the number is drawn there too, or the game's old one
  flashes. It stays while a page fades, as the game's does; only when the results open and, after OK, close, it fades with
  the page (`FADES`, told by the game's buttons' `Press` part).
- **Whose row:** the 4 records at `BioVS_CommonData` + 0x404 (player at +0x14); players 5-8 from the moved scores, `bot_name`,
  `bot_char`. Who was a computer player: `matchscr::is_com`, as the Match screen last showed it. Balls are part of the rows
  (colorui.rs draws none while `results::shown`).
- **Team:** A left, B right; the higher score first. Who won: the sum of everybody's
  scores (`winners`). Equal: neither (the game calls A the winner, `ImgIconTeam1P`). The game's WIN is at (336, 80, 47, 29) of the OK marks'
  sheet (`Sheet::Marks`), LOSE at (150, 74, 47, 29) of the labels' (`Sheet::Labels`), in every language. Player Kills has your
  partner too, as in the game.
- **Buttons** (`fix`): `PortPage` and OK where they are drawn. The game's arrows and "?" stay in the list without a size (their
  middle is still right, for F2 / View); a click on their old places does nothing (`press`).
- **Turning a page** is always a press on the game's own arrow: Q / E and LB / RB on their touch points as before; a press on the
  page number is moved there (`touch_at`: left arrow back, the rest on); the wheel and left / right tap it (`turn`,
  `input::tap`). While a page fades the game has no buttons, so nothing is counted twice.

## How to Play (2026-12-24)

Options > How to Play is the port's own page (`howto.rs`): 13 topics on the left, the chosen one's page on the right, 36 pages.
Spec `out/plans/how-to-play.md` (layout A), texts `out/plans/how-to-play-texts.md`, mocks `out/mocks/how-to-play/`.

- **The game's part:** the list (`BioVS_Hdl_SelHowTo`: OnInit 0xc68d0, OnFrame 0xc62d0, OnAction 0xc6d64) stays the screen that is open.
  At each draw of its layout the part `SelHTblView` is hidden (+0x51) and the port draws its page after it, into the game's
  picture; title, background and the hidden `BtnBack` are the game's. Its pages (`BioVS_Hdl_HowTo`, 0x18a728) can't be opened any more.
- **Input:** `howto::fix` gives the topics as buttons (`PortHowTo1`..`13`) in lyt.rs's list, so box and pointer work as elsewhere.
  input.rs has the few extra rules (up / down with `howto::step`, left / right, LB / RB, A, the wheel: `howto::turn`), touch.rs gives
  every press but the back button's to `howto::press`. Sounds: 9 for the box, 7 for a page (the game's own for its pages).
  Back: `langpage::back_to` keeps the button Options starts on (also the Language page's).
- **Texts:** `howto_text.rs`, `{Name}` = a key or button of the scheme in use (`howto::key`). `lay` breaks the lines: at spaces, in Chinese
  between any two letters but not before a full stop or comma; the French space before ":" is `\u{a0}`, which doesn't break.
- **Pictures:** cells of the game's own sheet `2d_howto_01.mct` (`a76b2623545ba3d7`), read from the player's copy (`Sheet::Help`,
  `want_help`, from Options on). The five new ones are put together at run time, nothing is shipped: quick inventory (item cells
  and the port's box), Players (four cells), Match Type & Colors (the real selectors), Pause (the real menu, small), Revenge (two cells).
- **Setup:** the sheet is in `tools/textures.txt`, so `--prepare-textures` upscales it; a folder that lacks it gets it from the
  update's setup or, with Real-ESRGAN there, in the background from the page itself (`esrgan::later`), sharp from the next start.
- **F1 / View picture** (`controls.rs`): `Prompt` (`width`, `draw`) and the rows' names (`names`) are shared with the page's two lists of keys, in five
  languages. The controller page has "While aiming - Aim" (left stick) too. Its titles in Chinese are both "Controls": the
  game's font lacks letters of "mouse" and "controller".
- **What the game does** (read in its code; healing and the gauge also seen in matches): time bonus objects +30 s, a kill by physical attack +3 s (`_AddTime` 0x12b298); the Destruction Bonus at
  every 10th enemy, from a table of ten (`OnDefeatCreature` 0x12ffb4); a coin's points grow with the coins destroyed by anyone, up to 100
  (`OnDestroyCoin` 0x12e6c0); the action button while a door opens throws it open (`_State_Obj_DoorOpen` 0x14abe0, bit 0x20); healing reaches a
  partner in touch (`Heal` 0x13c450). Nothing but a respawn refills
  the dying gauge (character +0x22c+0x98, 2000 = full): `_SelfHeal` (0x13b34c, leaves 1 health), a partner's revive and `Heal` leave it
  (seen in matches: 1475 before and after a spray, 1980 after a partner's revive). Page 6.3 says otherwise: wording to be decided.
- **Checked** on Windows, hidden: every page in five languages with keyboard and controller texts, all inputs, one sound each, back to Options with the box
  in place, scheme change while open; split-screen (Options can't be reached while it runs: going back closes it first); F1 / View in
  five languages; setup on a folder without the sheet. Read in the code only: +30 s, +3 s, Destruction Bonus, coins, the door.

## The leaderboard and the new key map (2026-12-26)

`leaderboard.rs`, `kills.rs`; approved mocks `out/mocks/0.6/leaderboard-profile`, `out/mocks/0.6/settings-controllers` (13a).

- **Keys**: F1 / View held: the leaderboard, in a match only. F2: help everywhere (in a match the controls picture); View stays Help in
  menus; a controller opens the picture with "Controls" on the pause menu. Coin Shoot has no leaderboard: F1 / View do nothing there
  and it keeps the game's own score.
- The game's score rows (gfx.rs `SCOREBOARD`) are **not drawn** (main.rs `lyt::DRAW` returns early for that
  root, `hides`), but they stay in the scene: the port knows play by them.
- **Your place** (`place_ui`): the game's own rank picture on the row's plate, a mark for 2 s when it changes, your menace gauge
  under it; Team: the shield and 1st / 2nd by the teams' totals. None before anybody has points. Ties share a place, the next
  place is skipped (`ranked`, also the results').
- **The leaderboard**: places, faces, names, scores, kills, gauges; Team: a column each side, made for up to 4 a side. The
  quick inventory and it are never up together: the one held first stays, the other needs a new press.
- Some of the sheets it draws with aren't in memory in a match: textures.rs `want_board` loads the port's copies of those that
  aren't there (and paints players 5-8's labels and places on them, `add_art`).
- **Kills**: the game counts a kill only in the window where the killer is played (checked: three guests' windows counted none of
  the computer players' kills). `kills.rs` sends them round: `Frame::Kills` = 15; a guest to the host: its player, its number (u16),
  which count it is of (u32), 7 bytes; the host to all: 0xff and all 8 (u16), 17 bytes; on a change and once a second. A lost
  person's place goes on with the computer player's kills (the host's own count) on top; a person who comes back with a new
  count goes on top of both. While a window doesn't know them all, the column isn't there.
- **Controls picture**: the keyboard's list has 9 rows of 17 points. The controller's page is data (`Device`: the drawing, the face
  letters, groups of signs with their lines and dots); the drawing's shapes are `controls_art.rs`, made by
  `tools/make-controls-art.py` from the RE4 port's. Another controller = another `Device` and another line in the script's
  `PICTURES`. A test checks that no line, sign or name touches another group's, in every language.
- How to Play: 7.3's last line, the new page 7.4 (its picture is the leaderboard itself, small: `sample`), Basic Controls.

| Test switch | |
|---|---|
| `REVS_BOARDLOG=1` | every second: scores, menace, kills, which sheets are there; each change of place; the results' own kills page beside `kills::table` |
| `REVS_BOARD_SCORES=F:S1,S2,..[;F:..]`, `REVS_BOARD_MENACE=` the same | from frame F the players' scores / gauges are these (this window's memory only) |

## The Profile (2026-12-26)

`stats.rs` (counting), `profile.rs` (screen); spec `out/plans/leaderboard-teams-profile.md` C, mocks `out/mocks/0.6/leaderboard-profile`
(`profile.png`, `MEASURES.md`).

- **What counts**: a match that opens its results (`BioVS_Hdl_GameResult1::OnInit` 0x175adc), all at once. Any other jump away from a match
  being played adds 1 to `early`. A program that is closed or crashes adds nothing. Coin Shoot keeps its own records.
- **Where the numbers come from**: scores and kills as the results show them; best combo +0x20 and revenge +0xc0 of the results'
  `_tagBioVS_ScoreInfo` (`BioVS_CommonData` +0x468, your player's; the pages' `OnInit` 0x178448, 0x17baa8 read them), enemies +0x3c, 4 bytes
  a kind (page 4, 0x179df8); bosses are the kinds 6-8, the Creatures menace points call (2-4: the other enemies, `mis_data`). +0x4 to +0x1c
  are points, "Death Penalty" too, not counts. Deaths: `OnDeath` 0x12fc0c with your player's handler (a computer player's comes with its own).
  (`OnKilledBossCreture` comes in every window, with the player who summoned it.) Rescued from a trap (Team): the answer to the helper's
  call (`BioVS_PrtAnsHelpFromTrap` 0x8e15c, byte 2: freed), then `GM_CtrlMain_Player::HelpFromTrap` 0x13c28c, which runs for the helper only
  (not `OnRescueAlly`: a computer player's help calls it too). A computer partner answers inside the call itself, in the helper's step 0;
  a person's answer comes in step 1: both count, as for the game. Healed (Team, not yourself): `OnHealAlly` 0x12f864 from `Heal`. Given:
  `OnPassItem` 0x12fa0c.
- For victims 5-8 `eight.rs` runs `OnKillPlayer` inside its own hook, so its entry is seen twice: `stats::on_kill` counts the outer call only
  (`eight::in_kill`; fixed 2026-12-27, before it a kill of P5-P8 counted twice in `people` and `weapons`, not in `kills`).
- **Weapons**: the game doesn't keep them. A player: `BioVS_PrtDamage::OnRecieve` (0x79720) calls `OnKillPlayer` from 0x79c90, its message at its
  frame's +0x80: byte 1 bits 3-4 the kind (0 physical, 1 gun, 2 knife, 3 blast; bit 7: a blast too), byte 2 bit 0 flash, byte 4 the gun (item number).
  A creature: `OnDefeatCreature` (0x12ffb4) comes inside the damage function, just before the hit's own `OnHitWeapon` / `Knife` / `Bomb` /
  `Flash` / `Grapple`. Grenades and mines are one kind ("Explosive").
  The page "Attack Breakdown" counts hits and leaves out one on a player who is already down (byte 2 bit 1), so a kill can stand under
  "Physical Attacks" with no such hit on the page.
  A player who is down and runs out of time sends the same message with nothing in it but the kill (`_FrameDying` 0x140120, `GM_Ai_CtrlRpc`
  0x1718a0: `01 02 00 00`): the kill then goes to what you hit that player with last (`OnHit` 0x12f558, called from `OnRecieve`).
- **Ended early**: the pause's "End match" runs the match's own end, so its results step comes too: `pause8::ended()` tells it apart. A match
  whose window is closed, or that crashes, is not counted at all.
- **`port_stats.txt`** (save folder; each split-screen window its own): version, `since`, then "name number" by character, stage and weapon name;
  unknown names stay. Written beside (`.new`) and renamed; a file that can't be read becomes `port_stats.broken1.txt`; one that can't be
  opened is not written at all that time. `import_save` does not copy it.
- **The game's "My Profile"** (online and split-screen only) is copied once into `old.*`: Overview's page 2, if it had any match.
- **The screen** is How to Play's (jump -241) with `profile::up()`: howto.rs asks profile.rs for everything. flow.rs `profile_jump`: the main
  menu's `BtnReset` goes there, Back to the main menu, "Reset Data" (a press on the hidden back button) to the game's question, its Cancel back.
  The question is an overlay, and the game knows that from the task's own next id (`BioVS_CTTask` +0x18), not from the jump: that is set to
  5 too. With only the jump changed the question opened by accident (a second jump, id 1), and once the game stood still instead.
- **Reset Data** (`BioVS_UserData::Clear` with all flags, called from `BioVS_Hdl_Ttop_DataReset`: the game makes the same call at every
  start, before it loads the save) starts the numbers again from that day, and deletes players 2-4's file.
- The game counts conditions for its medals but never gives one, so there is no page for them.

| Test switch | |
|---|---|
| `REVS_STATLOG=1` | each kill and creature with its weapon, the results' numbers, what is counted |

## Quick inventory (2026-12-23)

Hold RB / Space: the game's quick-equip list (`GM_CtrlLyt_QuickEqp`), `quick.rs`. The port draws it and asks the game's own
functions; the game's list never opens. Reasons: the game uses the item 5 steps late, can't show dark items, and with
fingers a cancelled pick could still count.

- **Read** at every player step (`Main_Mission`, 20 a second): slots 1-9 of the case (0 is the knife) without the gun in
  hand. Picture: `GetItemIconId` 0x20b68, 10 to a row of 50 texels on `e55ddbf3ace5449c`. Digits: `IsItemCountable` 0x24314. Name:
  `GetItemName` 0x243c8 (UTF-16, language in use). `Bio4_ItemInfo` is the static object 0x390c88.
- **Can be used:** weapons and types 3 / 4 while the player is up; ammo if `IsCombineItem` 0x111868 says so for the gun in
  hand; healing if health (case +0x20c) is under its most (+0x20e), `IsHealingItem` 0x110cd4, and the match's event (`GM_CtrlMain` +0x60)
  doesn't forbid it. Checked again when it is used.
- **Used** at the next player step: `Equip` 0x13b454 with trigger bit 0x10; bits 0x3000 (reload); `UseItem` 0x111f84. Reload and
  healing wait up to a second while the gun goes up or a shot ends; hit or climbing: the error sound, nothing used.
- **Input** (`input.rs` `quick_inventory`, before the HUD's buttons): `hush` makes everything held stale at every pass while it
  is open, so nothing fires, aims or heals afterwards; the mouse's counts go to the list, not to `aim.rs`. A lost focus or
  controller is looked at before "let go", because both also let the key go. Every screen but gameplay drops it.
- **Cursor:** opened with Space, the menus' pointer is drawn on the list at `List::point` (user, 2026-12-24); it starts on the
  weapon circle and can't leave the list. The system's stays hidden and held.
- **Picking** is pure code with unit tests (`next`, `turn`, `under`, `List::step`).
- **Falling:** the game still says "alive" for some steps at 0 health, so health is looked at too (`quick.rs` `seen.up`).
- **Checked** (hidden runs, Windows): Chris, Jill, Wesker; equip and reload standing, aiming and through the rocket launcher's
  scope; every healing item; Proximity Bomb; dying; pause by another player; split-screen 2 and 4, a Team match; all five
  languages; 1280x800. Not checked: a real controller, a real mouse, Mac, Deck.
- `REVS_QUICKLOG=1` prints openings (with the whole list), the box's moves, closings and uses.

## 8 players (0.4.2)

A match can have 2-8 players (the Players control on Training's setup, kept in `<home>/port_players.txt`, line 1;
`--players=N` for one run; 4 is the game's own). The game
keeps its per-player data in blocks of 4 with the next field right after, and many messages carry a player in 2 bits.
The port moves the blocks to room for 8 with code patches made at `recompile`, and does the rest in runtime hooks.
Matches with 4 players behave as before.

### How it works

- **Code patches** (`tools/revs-analyze/src/patches.rs`, list in `eight.rs` `patches()`): 926, always applied,
  whatever the player count. Each changes one instruction's C line and must match exactly once, or `recompile`
  stops. Kinds: `Const` (a constant: offset, size, bound), `Ea` (a number added to the address an instruction reads
  or writes), `At` (the runner's `rc_at` is called before the instruction and may change registers), `Field` (a
  2-bit player read, `& 0x3`, goes through the runner's `rc_field`; `wide` makes the mask 0x7), `Players` (a
  constant that is the player count becomes `rc_players(c) - less`, read when it runs). So one build serves every
  count: the number is read at run time and can change between matches (`eight::players()`; 4 when the game code has no patches, see
  `LAYOUT_MARK`). Game code from an older setup has the wrong ABI and refuses to load ("set up the game again").
- **Protocol records**: `BioVS_Protocol`'s per-player records (0x98 bytes), words and names (16 bytes) move to the end
  of a larger network delegate (0x45a0 -> 0x4b10 bytes), with room for 8. Players 4-7's event handlers, and the score
  and menace arrays, live in fixed guest memory at `STATICS` (0x680000, between the game image and libgcc); the
  runner points the game's pointer slots there and clears 4-7 when the game clears player 3.
- **Boxes** (`GM_CtrlMain_ObjBox`, `Get_UseBoxId`): players 0-7, Ganados 8-10, one more character 11, fixtures
  12-55, bullets 56-65 (room for 70; the game had 46). The ObjBox tables start after a guard word set to 0
  (`OBJBOX_GUARD`), so the game's reads at box -1 find "no object". Box numbers the game keeps as plain numbers
  ("box 1-3", fixture index + 8, the handlers' +0x24 / bullets' +0x10) are moved by `BOX_RANGES`.
- **Fixtures and traps**: the fixture table grows from 28 to 44 (`FIXTURES`). The stage keeps 0-11, and each player
  gets 4 trap places at the end (players 1-4 at 28-43, 5-8 at 12-27). A mine keeps its owner in its state (players
  1-4 only), so players 5-8's mines run as owner 0 (the host) and the runner answers the true owner by the mine's
  place (`MINE_*` `At` patches, `GetOwner`). The mines of the event item (`Happening_Mine::Begin`) go to the same places of the
  player who used it: `FIX_ENTRY_FROM_TRAP` has its call too, or those of players 5-8 are player 1's. Computer players use
  such an item by themselves when they have one (`GM_Instruct_Item_Use`).
- **Melee** (melee8.rs): the prompt on a player who is down tries the other players' handlers 0, 1 and 2 one by one
  (`GM_CtrlMain_Player::_Check_ObjTouch`). At the test of the last one the runner goes through handlers 3-6 too
  (down, in sight, in your character's reach: the game's own two tests) and puts the one found in its place, so the
  prompt, the attack and the hit are the game's. Your melee on a staggered Ganado goes at box Ganado + 8
  (`BOX_RANGES`).
- **Creatures** (`_AddMenacePoint` 0x12f0fc): each player's (each team's) menace points bring a Creature at 5000, with
  +2000 points; the sum took players 1-4 only, so COM 4-7 never got there. The runner adds theirs (`MENACE_SUM`).
- **Creature places** (enemies.rs): a call reaches the other windows as `GM_CtrlMain_Enemy::SummonBoss(ctrl, i)`, `i` the
  caller's number among the window's other players. The enemy object has 3 places (state at +0x38 + 0x1c * place),
  each tied to one of its 3 enemies, so a call by players 5-8 (3-6) was dropped or wrote past them and no Creature
  came. The runner gives it a free place, else one whose Creature is in the field (it grows stronger), and
  `GetRPCPlayerNo`, when `_SummonBoss` asks about a place, answers who called.
- **Plagas** (`Equip::Init(13, 7, 10)`, 0x1535e8): what comes out of an enemy's head is an object per box, and the game
  makes 7 (4 players, 3 enemies: boxes 4-6). With the enemies at boxes 8-10 the first plaga to come out was past the
  end of the list: `GM_ObjBase::Entry` called 0 and the game closed, whatever the player count (0.4 only: the original
  has the right number). 11 are made now (`PLAGAS_OLD`). Chance decides who carries one, so most matches had none.
- **Who killed you** (the character's +0x4fc): a player (0-7), or a Ganado's box (8-10). When the time of a player who
  is down runs out, a `PrtDamage` is sent on its own to whoever downed them: the attacker is noted where it is packed
  (`MSG_DAMAGE_ATTACKER_PACKS`, msg8.rs `own_attacker`), as its 2 bits can't hold players 5-8. The same when
  a computer player finishes off player 1 while down.
- **Grenades and other blasts**: whose a grenade is comes from two tables with 4 players (`PeerToOwner` 0xec938,
  `OwnerToPeer` 0xec920): player 5's were nobody's, 6-8's players 1-3's; eight.rs answers for 5-8. A blast is sent
  as the window's own player with its owner + 1 in 3 bits (player 8's lost): the owner is noted at `Set_RangeDamage`
  (msg8.rs `blast_owner`) and used where the Damage it answers with is read; between windows it is the tag's third byte.
- **Who a blast's kill belongs to** (fixed 2026-12-28): the receiver (`BioVS_PrtAttackRange::OnRecieve`) takes the owner from
  the 3 bits for the Damage, but keeps the message's sender as who hit you last (+0x500, 0x18b338). The host sends its computer
  players' blasts as player 1, so when a person in another window went down and their time ran out, player 1 got the kill,
  the points and the Profile entry. The owner in the 3 bits is used now (`named_owner`; the tag's for players 5-8). Bits 0
  or a number past the match's players: the sender, as before. A flash (kind 3) is never kept as who hit you.
- **Grenades on the floor** (fixed 2026-12-22; the user: "when it reaches the floor it seems to keep on sliding"). A grenade that
  touches something asks whether it is the stage (box 7, now 11: `_MainMove_Gren` 0xecba8) and then takes the ground's slope from the
  stage's object (box 7's place in the ObjBox table, read directly: 0xecbd4); on a floor the handler (`_Main_Move_Gren` 0xfb9dc) divides its speed by 1.5 every step. Both were missed when the boxes moved (with only
  the compare right, the slope read is garbage: it slides on all the same, and a flash grenade no longer goes off on contact), so since 0.4 every grenade slid on at 800 a step until it blew up, with any number of players. Found by a sweep of all
  compares of a hit box (+0x148) and all direct reads of the ObjBox tables: in `GM_Obj_ChBase::_Main_Move` two more are unmoved (0xef748 == 7 the stage, 0xef770 <= 6 a
  character), not changed yet.
- **Hits between a guest and the host's bots** (Local Match, split-screen): a guest sends its Attack or Damage for a
  computer player inside a `BioVS_PrtAiData` (type 2: the player in a whole byte, the length, then the message, whose
  own players still have 2 bits). The tag tells about the message inside (msg8.rs `inside`); before, a guest's hits
  on players 5-8 named 1-4 and did nothing, and a guest hit by player 7 or 8 also gave the points and the kill to
  player 3 or 4. A guest already sends the points it counts for a bot (`Frame::Score`), so the host skips the same
  points when its bot reads that Damage (`reading_guest_damage`). In a split-screen this is different, see the next point.
- **A computer player's hits in a split-screen** (fixed 2026-12-28). The game counts a computer player's hit on another window's
  player twice: in that window as it takes the Attack (`Set_AimDamage` 0xf17d8, only the computer's: gun and knife hits, kills, the bar)
  and in player 1's as it reads the Damage sent back (`BioVS_PrtDamage::OnRecieve` 0x79720: everything). So P2-P4 got
  gun and knife hits, kills and the bar twice; for P5-P8 player 1's window left out all it read there, and melee hits, blasts and
  the bonus of a full bar were lost. Now player 1's window counts, and the others leave a computer player's points and bar to it (`left_to_first`,
  `ADD_SCORE`, `ADD_MENACE`). `split::counts_in_one`: only in a split-screen, whose windows are all this program.
  In a Local Match with other PCs, which may have older copies, both stay as they were.
  The original pays a computer player differently by whom it hits: the window's own player (`Set_AimDamage`) gun and knife
  never with the weak point's factor and nothing for melee or a blast; anybody else (the Damage) twice for a weak point (bit 5 of byte 1), 400 / 800 for melee,
  500 for a grenade. The same forced hit gave 200 and 400. (Gun and knife points also depend on the weapon and on `IsStealth`, twice.)
  For a gun or knife hit on player 2-4 the weak point is taken out (`msg8::without_weak_point`), so a hit on you and one on them pay the same;
  melee pays as the Damage says. Computer players among themselves: as in the original.
- **Player 8's grenades and mines**: a blast's owner is packed as number + 1 in 3 bits, so 8 is 0 and the Damage another window sends back names
  player 1, who got the points and the kill. Its tag knows (`Frame::p8s_blast`); split-screen only as well.
- **Bots 5-8's models**: `GM_CtrlMain_Data` has no free slots, so the bots get a second one (`eight.rs`
  `load_bots`): the game's constructor, then the game's own `Create_ChRPC(bot data, 3..6)` right after its
  `Create_ChRPC(.., 2)`. It mirrors the game's `Term_Extra` and is ended and made again each match. `Get_ChUseMdl`
  gives boxes 4-7 the bot data's tables.
- **The Match screen** (matchscr.rs), on Training's setup: the game's list (`Sub_lytCMPLInfo`) isn't
  drawn and the port draws its rows right after the game's layout, into the game's picture (gfx.rs `draw_in_game`), so
  fades and dialogs cover them. The game's buttons stay and work: a press on a row goes to the game's button for it,
  rows 5-8 to row 4's (`TRA_CHARS` keeps COM 4-7's characters). lyt.rs `buttons` lists them where they are drawn.
  The number changes at run time: `set_players`, then the setup's own `initDelegate` (0x1990ec, every COM: its loop has
  the `Players` patch) and `updateState` (0x198854, COM 1-3 again with their right characters), as its `OnInit` does.
  Until 2026-12-21 only `updateState` was called: with the number raised past the one the screen had opened with (4 -> 8),
  the new players 5-8 had no record, so the match had their score rows but not them, and loaded Chris for each; the next
  time the screen opened they were there.
  Then `SetGamePlayers` (0x75d8c) with the new number: the match's own count of players (`GetGamePlayers`) is otherwise
  set only when Local Match is entered (`ConnectTraining`, 0xac1b8). Until 2026-12-21 a number lowered after that (or 8
  switched to Team) left it above the characters on the stage, and `GM_CtrlMain::_CheckPCObjects` (0x15131c), which
  wants every player's character at each step, stopped all of them: T pose, no controls, while the clock, the HUD and
  the inventory went on. In a log, `0 animation frames blended` is the mark of such a match. Raised, the count
  stayed too low (a mine looks only at that many players). What is
  made once (the network handlers, the label and rank pictures) is therefore always made for 8. The game uploads its
  label sheet when it first draws from it: its list is drawn once with the colour mask off. The faces are the port's
  own copy of `2d_mychara_00.mct` (textures.rs `want_faces`), loaded on the main menu. Local Match bots get
  the host's records (the game's random pick in `initJoinRPC`).
- **The Match screen in the Local Match lobby** (matchscr.rs `in_lobby`): P1-P4's names, characters and OK
  marks are read from the game's list, P5-P8 from the host's records. The game tells its guests nothing of P5-P8 before
  the match, so player 1's window sends them, with the number, which places are COMs and each person's device
  (`Frame::Lobby`, type 12, on a change and every second); guests send their device. A COM is a place whose peer ID is
  the negative of its number. Only your own row (for player 1 also
  the stage and the COMs' rows) can be selected; `step_over` takes the box past the rest. Player 1's foot shows OK or "Waiting for P2, P3"; a ready guest's
  shows the waiting line with the game's `BtnCnclNP`, drawn and pressed there. The game's own check before OK
  (`IsAllOK`, 0xaa74c) reads player 2's mark only, so the port also asks for everyone else's, and takes clicks on the
  plate over the game's hidden OK. The title is "Match" instead of the session's name. `initJoinRPC` runs again after the stage screen and on OK and drew new random characters each time: the
  COMs keep the ones from the Match screen (eight.rs `LOBBY_CHARS`).
  A COM's row opens character select: the game only opens it for your own portrait (`LocSetUp_H::OnAction` 0xa5f94
  compares it with `GetMyIdx`), so the press goes to player 1's button, `PRESSED_COM` keeps whose it was, and the three
  calls of `BioVS_Hdl_SelectChar` that read and set your character (0xc2854, 0xc3294, 0xc32dc) get that COM's in
  `LOBBY_CHARS` instead (`lobby_com_select`). The colour bar there and LB / RB on the row are the COM's too
  (colorui.rs `set_edit`, matchscr.rs `colour_row`); the laser bar isn't shown.
- **The number in the Local Match lobby** (matchscr.rs `number_in_lobby`, player 1's window, between rounds): the places
  (`SetGamePlayers`, 4 at most), the places past it emptied (`SetEntryPeerID` with peer ID 0; `RemoveEntry` would make
  the place a COM again here), `initJoinRPC` again (its 60 s limit, state and the people's flags are kept) and the game's
  `ChangeEntry` message (type 4: all four places) for the guests. They take the number and P5-P8 from `Frame::Lobby` and
  set their own places (`guest_places`). Team: the size of the teams, 4 places in the session. In the lobby the setup's `updateState` is never called.
  From player 1's start on (a finger, Start, Enter, A or the mouse, going down on its OK while OK can be pressed) the
  number stays and the bar is read only (`starting`): live again when that finger comes up off OK, when the lobby is gone,
  or when OK is live again after 1.5 s (the start was cancelled). A change in the same step as Start had the match with
  the new number but the lobby's last pictures with the old rows.
- **A page pressed as the split-screen starts** (flow.rs `SETUP_PAGES`): A on the stage or a character in the same moment as Start
  opened that page under "Starting split-screen...", where the walk into the session finds no way on. Its jump goes to the
  main menu now, which is on the way.
- **One Match button** (flow.rs, split.rs, autonav.rs): the main menu's Local Match button (-10) leads to Training's setup
  (-268), Single Player's to Coin Shoot (-258). Alone, the match is the game's Training. `split::Join` is the joining:
  `pad_before` sees every controller press there first (`pressed`: A joins, B leaves, player 1's goes on). Player 1's OK
  with people joined (`begin`): `autonav::Mode::Split` walks Back, Match, Create Session, OK under a kept picture of the
  screen (gfx.rs `kept`) into the session's lobby, 6 s; `Mode::Unsplit` is the way back (`going_back`; also `cancel`, after
  30 s, and when everyone else's program closed). flow.rs sends -10 to Create Session (-283) instead while `going_out`.
  During a walk only the mouse's finger reaches the game (`touch::claimed`), so the walk's slide to Yes uses it
  (`input::slide_with`; until 2026-12-20 it used the stick's and the picture stayed dark when everyone else's program had
  closed). Three tries of 2 s, or 12 s for the whole way back; then `split::by_hand`: the window shows the game again and
  player 1 answers the question. A click that starts a walk lets the mouse's finger go at its first pass (`input::pump`,
  2026-12-24): the button's release is dropped during a walk, and the finger, still taken, swallowed the walk's first
  press; the split-screen then never started by mouse (0.4.2, 0.4.3: back to the Match screen after 30 s).
  Create Session has no `BtnSel2` in Team. eight.rs `to_session` / `to_alone` carry stage, type, people and characters
  between COMMON +0x3f0.. (Training) and UserData +0x40e.. (Local Match, read when -10 is pressed). Create Session sets 2
  people for Team (0xa2e68): `SET_JOIN_PEOPLE` makes it as many as joined. A child takes no presses before its lobby.
- **Match Type and Team** (matchscr.rs): `set_type` calls `SetTraTeam` (0x8fda0); then `updateState` as for the number.
  `TEAMS` (A / B of P1-P4, kept while the program runs) is written to COMMON +0x3f5.. or, by player 1's window, to
  LocalConnect +0xb1.. with +0xb5 = 1 ("teams changed", which the game sends its guests). Two marks swap (`marked`), as in
  the game. `Grid` is the rows' places and neighbours, free for all or teams. The marks come before the rows in the button
  list: the first button under a point counts.
- **Its fade**: before "Go back?" and after Cancel the game fades its list (`Sub_lytCMPLInfo`, alpha +0x4c) out and in over
  4 steps. Everything drawn here takes that value (`View.solid`): rows, plates, the plate under the stage (`GrpStage`,
  which the game leaves as it is), the selection box and the actions bar (gfx.rs `Overlay.fades`, read when the picture is
  shown). The buttons are off meanwhile: the box's place is `held_box`, the bar's
  words `MatchBar` (input.rs; kept at most 8 steps after the fade, forgotten on the main menu and in a match). Alone
  there is no fade: Back goes straight to the main menu. On the way out the rows stay as they were (`going_out`): the game
  clears the ready marks as the match begins, and takes player 1's OK away at once (drawn here, fading). In a guest's part
  the game fades only `GrpStage`: its value is taken there. "Beginning mission" is titled Match too (flow.rs `beginning`).
- **Its name** is the game's "Local Match" (text 89, every language): the screen's title (`match_text`) and the main
  menu's button, which keeps the game's own text. The code still calls it the Match screen.
- **Colour balls alone** (`training`): each row's ball is what the match will paint (recolor.rs `match_balls`: the rows'
  characters in place of the lobby's for the moment, `colour_in` as for a match). Training's players 5-8 had no record,
  so eight.rs took them for Chris (record 0): the results showed Chris's face and twins.rs's colour rule counted Chris
  for them, so colours could repeat. Now `load_bots` and `own_char` take the setup's rows (`tra_char`) in Training.
- **End mission alone** (until 2026-12-24, when the port's own pause replaced the dialog alone too): the game's own pause dialog's Yes made `Frame_Pause` (0x65ecc) answer 0;
  `GM_Task_Mis_Main::Frame` then calls `Start_GmCtrl(5)` and jumps to task 39 (from 0x169038), and the title's script
  opens by itself (no `JumpNext`) at the old Single Player page (`BtnSel1` Training, `BtnSel2` Coin Shoot, `BtnBack`,
  `BtnOption`), where Back jumps 65536 ("back" in the script) from 61, which runs the same script again: the same page.
  In Training the port calls `Frame_Pause` itself, and a 0 becomes "End match" (the match's own end, no
  `OnGameOver`, the results' OK behind "Returning to the Local Match screen...", 65535 = the setup). The question says
  so (tweaks.rs `own_text`: text 393 with "Local Match", Japanese as the game's). Whatever still opens that old page:
  flow.rs `from_single_page` (Back: the main menu; Training: the Local Match screen).
- **From the main menu** (flow.rs `pressed_on`, 2026-12-24): back from Options the manager's current id is 65536, not -4, so
  Local Match and Coin Shoot led to the main menu again. That menu is known by its buttons now (`ON_MAIN`).
- **Coin Shoot's way back** (flow.rs, 2026-12-20): its results' OK jumps 65536 ("back" in the script) from 61, and
  Yes on its pause's quit question jumps to task 39 (from 0x169038, as Training did); both ended on the old Single
  Player page. The OK now jumps to the main menu (after task 26 with VS mode 3, Coin Shoot's). After task 39 the title's
  script opens that page by itself (no `JumpNext`; VS mode 0-2 written at the jump and the script position at manager
  +0x56c changed nothing): alone in Coin Shoot or Training, from that jump to the next nothing of the game's screens is
  drawn (`lyt::DRAW` skipped, no bar, no box: black), and autonav.rs presses the page's Back as soon as it takes
  presses (~0.5 s), which `from_single_page` turns into the main menu. Both ways the box is on Coin Shoot again. If the
  page doesn't come in 10 s it is shown as it is. **Found on the way:** Esc on that page still looped: its Back, Help
  and Option go as the page starts to leave, so at the jump `single_page` didn't know it. The page is now noted every
  pass (`flow::pass`) and remembered until the next jump.
- **Page keys and the bars** (input.rs `page_screen`, actions.rs `Act::Page`; mock `out/mocks/bars-results`, approved
  2026-12-20): on stage select, on character select with the box off its selectors, and on the results, Q / E press
  the bumpers' touch points (`MENU`), where the page arrows are, as LB / RB do. The bar ends with "Q / E Page" /
  "LB RB Page" there (en Page, fr Page, es Página, zh 换页 / 換頁). On a selector Q / E change it ("Change").
  The results' bar is Select and Page only: with Help and OK as well it reached OK (x 160) in Spanish and Chinese,
  and lyt.rs would have pushed OK into the page counter; F2 / View and Start still work there.
- **Results with 2-3 players**: were the game's rows moved to the frame's middle; since 2026-12-24 see "Results" above.
- **Coin Shoot's player 2** (flow.rs `CLOSE_CONNECTION`, 2026-12-20): Match screen, Esc, then Coin Shoot started
  with a player 2. Opening the Match screen opens a Training session (`ConnectTraining`); Esc there is the port's
  jump to the main menu ("Quit Training?" skipped), so the game's close never ran: `BioVS_LocalConnect` (0x391b88)
  still had the session at Coin Shoot's match start (+4 made, its places, "VERSUS"; `BioVS_CommonData` identical).
  `BioVS_LocalConnect::Close()` (0xaac18) is now called where the port leaves the Match screen for the main menu,
  and again when Coin Shoot opens. The Match screen keeps its number (its own file) and connects again when opened.
- **Coin Shoot's players 5-8** (eight.rs `players`, 2026-12-24): after a match with more than 4, Coin Shoot had P5 and P8 of
  it: `Close()` clears the game's four places, and the count was still the Match screen's. With VS mode 3 `players()` is 4,
  read from the game each time (Local Match sets its own mode before it connects). Seen in the log: Coin Shoot must not
  print `eight: own models of ...`.
- **OK above the bar from the first picture** (lyt.rs `select_ok`, `coin_stage`, 2026-12-20): lyt.rs moved a button
  up only once the actions bar reached it (`clear_bar`); a page's first picture still had the last screen's bar, so
  OK showed at the game's y 280 for a picture and then jumped to 252 (and on the Match screen's stage page it jumped
  on a scheme change: the English keyboard bar ends at x 156). Stage and character select (both modes) now put OK at
  252 on their first picture, every language and scheme. The results keep theirs (their bar ends at x 121 at most).
  `clear_bar` stays as the fallback for other screens.
- **Coin Shoot's stage select** (layout C, approved 2026-12-20, `build/p45/runs/choice_C.png`): its OK was raised
  onto the "1 / 3" (y 262-284). OK is centred at 252 like the Match screen's; the number is hidden and drawn by
  `stage_number` (76 x 15, y 65.5) between the stage's name and the records, which make room: the name and its plate up
  10 (plate 37-65, under the title bar), the records up 3 (81-250). The game's own 22-high counter does not fit
  there. Its bar is the mock's: no Help (F2 / View still open it).
  `stage_page()` is noted after the `ImgChara` check: character select has the same page parts, and counting it as
  stage select took Help off its bar.
- **Match screen help** (`help_ui`): the port's page on F2 / View; the game's own "?" is left out there.
- **Stage select's page number** (`stage_number`): the game has it on OK; hidden and drawn above it. It has the menus' grey strip behind it, as
  on character select (`selector::counter`, `out/plans/page-counter.md`, version C); the round arrows stay.
- **COM names**: the game names its COMs `Get_Game(0x156 + i)` in `BioVS_Protocol::EntryAI`, and has no text past
  "COM 3" (0x159 is "Training"). The `ENTRY_AI` hook gives peers 4-7 the game's form with the number continued
  (`com_name`: "COM 4", "COM4", "IA 4"), numbered after the people: 2 people P3-P8 = COM 1-6, 4 people P5-P8 = COM 1-4.
- **Screens with 8 rows** (rows8.rs; lyt.rs `score_row`): the HUD score list
  and the loading screen (`BioVS_Hdl_LocLoad`: its OnRender never runs, so it is marked from
  OnFrame). Before the screen is drawn the game's 4 rows move to their places among 8 tighter rows; after it, row 4's
  parts are drawn again for players 5-8, then put back. With 2-3 players the missing rows are hidden. Team matches
  and plain 4 are left alone. "P5".."P8", "6th".."8th" and the "5P".."8P" marks over characters are made at texture
  upload (textures.rs).
- **Colours**: a computer player wears the colour player 1 picked for it, whoever else wears it; without one, its
  character's own colour or the next one in the order that no person and no COM before it has, whatever the character
  (`own_choice`; 10 colours, 8 players; picks for other COMs don't count, so picking one changes no other). People:
  their window decides: picked, or for one who never picked, the first the people before them don't wear; of two people
  in one colour the later goes on to the next free one, and LB / RB pass over colours other people wear. Picks are kept
  per COM and character until the game closes (`coms`, by COM number: `seat` puts them on the rows, as people who join
  push the COMs down), and sent to the other windows with player 1's colours, whose list replaces theirs. Bots 5-8 are
  painted by twins.rs `twin_colour` (`picked_more`, else `bot_choice`), painted at upload. The characters come from the lobby's portraits and, from the match's
  entry, from the game's own calls (eight.rs `note_chars` -> `recolor::set_match`; Training has no lobby portraits,
  so until 0.4 its COMs 1-3 all wore the default). All of it is data every window has, so they agree. Comparing
  colour numbers is enough: the characters' own outfits are Green, Blue and Black in `tools/colors.json` and their
  balls show that. A new session or a match alone drops the last session's colours (`forget_others`). Only if a bot's model failed to load does it borrow a COM's model and get a recoloured
  copy of its outfit at bind time.
- **Messages**: a message the game delivers to itself notes its true sender (`MSG_DELIVER*`); the receivers'
  2-bit reads (`Field` patches) get the true player (msg8.rs). Send masks that leave out "player & 3" are fixed for
  senders 5-8 (`fix_send_mask`).
- **Local Match** (5-8 players; 2-3 stay 4, since a guest can't know the count): new GameKit frames (gamekit.rs),
  which touchHLE skips:

  | Frame | |
  |---|---|
  | `Tag` (8) | 3 bytes before a Data frame whose sender, Attack target or Damage attacker is player 5-8 |
  | `Players8` (9) | the host's records of players 5-8, sent before `LoadData` (unrolled for 4); the guest writes them in |
  | `Relay` (10) | a guest is connected to the host only: a message for another guest goes through the host |
  | `Score` (11) | a guest's points for a bot go to the host (`ADD_SCORE`, `add_bot_score`); a bot's score changes in the host's window only. Not used in a split-screen |
  | `Pause` (13) | the pause for everyone (pause8.rs) |

  The game credits a hit in the victim's window and sends whole scores, so without `Score` several windows wrote
  the same bot's score.
- **Fewer players than before in the same program run** (fixed 2026-12-27; in every version since 0.4.2). The game empties the network entries of
  players 1-4 only (`_BioVS_ProtocolBase::ClearEntry` 0x7553c), so those of players 5-8 stayed after a lobby or a match with more players.
  `_BioVS_PrtUnreliableSend::Send` 0xa1c90 goes over all entries and looks each up with `GetRPCIdx` 0x75af4, a table of 4 a row:
  entries 5, 7 and 8 gave COMs P2, P3 and P4 again and entry 6 (-1 there) player 1. A message to everybody was read twice for them, so a
  Damage paid its attacker twice: points, menace, combo time, kill. Health was right (the victim takes the damage once). `eight::empty_places` empties the entries the match
  doesn't use as it loads (`CREATE_CH_RPC` 0): computer players' only (peer ID below 0), at or above the match's number.
- **Team** matches (`TEAM_BATTLE`, `update_team`) have 4, 6 or 8 players: "Teams of 3 and 4" below. The game's own teams are
  pairs (`GetTeamMate` finds one mate among players 1-4). The session's teams (`BioVS_LocalConnect` +0xb1..) go into the
  records' team bytes in `LocalConnect::StartGame` / `Frame`; players 2-4's through a loop the first patch list had
  missed (found by a free-for-all watch run): their bytes went to the old records, so COMs kept `EntryAI`'s 2 and 3
  and team B's total stayed 0 (fixed in 0.4, 5 `Ea` sites).
- **The partner's panel** (team battle, under the team scores: name, weapon in hand, ammo, health mark) read three
  fields at the records' old place (`SLYT_PlayerBoard::Init` 0x4a0ac, `_UpdateTeamMateStatus` 0x4a1b8 / 0x4a298), all 0
  there: "Chris", the ammo case and 000 for every partner, person or COM (0.4.2; the user, 2026-12-22). `PARTNER_PANEL`.
  COMs carry a case of their own and tell it as people do (`Equipment` 0x21 at each weapon, `NumOfBullet` 0x22 at each
  shot and reload), so the panel shows their real rounds in the gun. A static sweep of the game code for reads of the
  records' old place (registers followed as linear forms; it finds 284 of the 293 known sites again) found no other but the
  online matchmaking's (`BioVS_Matching` 0x1a1834, 0x1a1884, 0x1a2xxx, 0x1a5xxx, 0x1a6xxx, `BioVS_NetworkCustom::IsOK` 0xe6fa0), which
  no port screen is known to reach (read, not run): left alone.
- **Languages** (`REVS_LANG` 0-1 English, 2 French, 3 Spanish, 4-5 Chinese). For COM 4+ the game reads text
  0x156 + i past its 3 COM names and copies it into a 0x40-byte stack buffer before `EntryAI`; Spanish's long texts
  there smashed the stack (Training with 8 players stopped). `com_text_id` (at `Get_Game`'s entry) has them read
  COM 1's text; `ENTRY_AI` then names them. The score-label sheet is one texture per language ("P1", "J1", "1人"):
  textures.rs `LABEL_SHEETS` makes "P5".."P8" / "J5".. / "5人".. on each.
- **Doors** (the user, 2026-12-24: a computer player kicked the same fortress door over and over): once open, a door
  stays open while a character is in the doorway, asked in the host's window (`GM_Hdl_Fix_Door::Main` 0x109710 ->
  `_Check_DoorAreaInCharObj` 0x10925c: within 6000 of the door and on the side it swung from, or player 1 at any side).
  The character's place for the side is read at 0x109308 from the ObjBox's object table, the one read there still at the
  table's old place, now empty: every character stood at the map's origin. So the answer hung on the door: the
  fortress's fixture 2 stayed open, fixture 3 shut 3 steps after it opened, both ways, for everybody but player 1, with
  any player count. A port bug (since 0.4.2, when the table moved), not the game's AI. Fixed in `OBJBOX_ACCESS`, so it
  needs the game library built again. A computer player kicks (45 steps) and walks through after; its door is open
  about 40 steps now. Left as the game has it: a kick from within about 360 of the hinge (a door is 3000 wide) counts as
  the wrong side and the door shuts; the player shifts and passes at the 2nd or 3rd kick. And while another character
  uses the door (`RequestLock`), a computer player asks for its kick again every 2 steps.
- **Bullet hits** (2026-12-24): four more reads of the same table were unmoved, found by the sweep after the door's.
  `GM_Hdl_BullBase::_Hit_Eff_Normal` (0xfb938 what was hit, 0xfb95c who shot; bullet kind 12, the Gatling's only): the
  shooter was never told of its hit (object +0x250 bit 0x800, read by `Set_ObjReqCheck`, then `_SubState_Gat_AimAtk`),
  and no sparks off a hit object of type 3. `_Main_Hit_Attach` (0xfc224, 0xfc27c; a shot that sticks: hit type +0x58 = 1,
  bullet kinds 2-5): an empty object, so a call to 0 and the game stopped. Checked with shots fired by a test hook
  (`Entry_Bull_OwnerShot`) at characters, old and new library: kind 12, 0 and 5 of 5 hits on player 1 told; kind 2,
  stopped at the first hit and 27 hits without trouble. No normal test match fired either; which weapons fire kinds 2-5
  isn't known. In `OBJBOX_ACCESS`: the game library has to be built again.
- **Leaving screens**: the game keeps drawing a screen for ~25 frames as it leaves (a Local Match guest's lobby under
  "Beginning mission", Training's setup after OK) with its layout root disabled (+0x50 = 0). lyt.rs doesn't list the
  buttons of a disabled root, so the selection box and the lobby's colour balls go with the screen.
- **Game Center**: `BioVS_GCLite::AddSendScore` (0x1ce14c, net.rs `GCLITE_ADD_SCORE`) queues nothing. A person who
  scored otherwise went to the Game Center upload after the results, failed, and got "Wi-Fi Connection Error"
  (with any player count).

### When the game crashes (crash.rs)

Always on, no switch. A call to an address that is no function (`rc_miss`) is reported where it happens: the game
functions by name (the r7 / lr chain), the registers, the class of the object in r0, and the last 40 events (`note`:
match start, enemies that enter, Creatures, plagas, traps, mines, blasts, grenades, melee hits, kills, screens, focus).
The `lr 0x13c14` in older logs is `main`'s: each host call on the way out puts lr back, so it was never the caller. A
Rust panic and, on Windows, a fault nobody handled print the same events. All of it is in the console log (lines
"crash:") and in `port_crash.txt` in the save folder (the last one only).

### The game's paused flag in a split-screen match (checked 2026-12-19/20, for the pause for everyone)

`GM_CtrlParam::Pause(bool)` (0x1551dc, static object 0x392288) set in every part, for up to 30 minutes:

- **Stands still**: every object (players, COMs, enemies, traps, barrels, grenades in the air), health, the time of a
  player who is down, the score. A thrown grenade flies on with the next step. The three match clocks (+0x1ec, +0x1f4,
  +0x1fc) are shifted by `SetPausingTime` each step, all by the same amount.
- **Runs on**: the network (`_BioVS_ProtocolBase::Update`, its step counter +0x1d4, about 20 heartbeats a second, so nobody
  is dropped), touches (`LYT_MessageQueue`, `CT_Input`), the cursor's timer, the app's tick, the music.
- **Messages are read while stopped**, at once. One sent just before the stop still counts: Life (type 15) writes the
  other player's health straight into the object, PlayerDied (22) ends it, Position (14) only changes where the other
  player is heading (`GM_Hdl_RpcBase::SetPosition`). Seen about 50 ms after the stop. So a part must not go on earlier than the
  others: its hits would land in parts that still stand. Type 18 (a throw) puts the thrower's grenade at its first place:
  seen to move a grenade once while stopped, to exactly the place in the message. Both are hits and throws already on their way.

### The pause for everyone (split-screen, 2026-12-20)

`pause8.rs` (the state, without pictures) and `pauseui.rs` (what each part shows).

- **Alone too** (2026-12-24, the user's wish): `ALONE`, set at `GM_Task_Mis_Main::Frame` with one person and VS mode 4
  (Local Match) or 3 (Coin Shoot), makes `me()` player 1. The question is "End the match?" (`ASK_ALONE`), a lost
  controller only shows its notice, and the pause disc stays the game's. In Coin Shoot "End match" makes `Frame_Pause`
  answer 0, as Yes on the game's dialog did (`QUITTING`): task 39, then the main menu (flow.rs).
- **Only in a match** (2026-12-24): `State::live` kept its value after one, so the split lobby paused when the window lost the
  focus (Coin Shoot left through the pause, then player 2 joined). `focus_lost` also needs a match step in the last second
  (`in_match`), and leaving for a menu clears `live`.
- **Joining is silent** (audio.rs, split.rs `silent`): while player 1's game walks the menus into or out of a session its
  effects aren't heard from 0.35 s on, until the last press rang out. `REVS_AUDIOLOG=1` prints when effects play and
  whether they are heard. Players 2-4 are silent until they are in the lobby (`shown`).

- **Player 1's part decides** (`Core`: playing, stopped by somebody, countdown, ending). Guests ask (`Ask`) and do what it
  says: GameKit frame `Pause` (13), from player 1 `[0, phase, who, controllers gone, went on without, question open, ms left]`,
  from a guest `[1, player, 0 pause / 1 go on]`. Sent when something changes, over TCP, so nothing repeats it.
- **Together:** the parts' step numbers differ (a guest starts about 0.3 s later), so the countdown is sent as the time that is
  left. Measured over 20 and over 60 pauses: the parts stop and go on within 40 ms of each other, under one step. A part that goes on a little later
  gets the other's first hits while it still stands (4 in 60 pauses, 14-24 ms): the message carries the new health, not the
  damage, so it counts once and both parts agree afterwards.
- **Health copies differ between parts, in the game's own code (not the pause):** `NotifyHPChanged` (0xf0c44) sends the own
  player's health (Life) without setting the sender; `BioVS_PrtLife::Send` takes whoever is acting (protocol +0x11ec). When a COM
  hits player 1, the others write player 1's health into that COM's copy, and player 1's copy stays old. The owner's value
  counts; "down" (+0x97) comes by itself and was the same in both parts in all 640 comparisons (2 matches, 80 stops).
- **Stopping:** at `GM_Task_Mis_Main::Frame` the game's paused flag is set; `Frame_Pause` / `DrawPause` (the game's own dialog) are
  skipped. For `Render` (0x167f80) the flag is lifted: paused, the game draws only its dialog on black.
- **End match:** `_Frame_MissionEnd` (0x1681b0) counts `GM_Task_Mis_Main` +8 down; from 12 on the picture fades, at 0 the match is over.
  The port starts it there in every part and skips `OnGameOver` (0x130ffc: results, profile, high scores, save). The results' OK is
  pressed behind "Returning to the Match screen..." and its jump goes to the lobby (flow.rs).
  Not out of the match after 5 s: `pause: ERROR` in the log, the links end (`gamekit::drop_links`) as after a lost link: a
  guest gets "Session Error", player 1's match plays on with the COMs (the game's way for a host).
- **The cover's end:** "Returning..." goes with the jump to the lobby, with a jump to any other menu (`jumped`), at once when
  this part's last link is gone, and 10 s after "Yes" at the latest (`watch`; "pause: ERROR: no lobby" in the log). The game's
  screen (results, "Session Error") is then seen and answered by hand. Only the results' own jumps become the lobby.
- **Keys** go to `input.rs` `paused` while `pauseui::covers()`; the game's buttons are not listed then and the mouse is claimed
  (touch.rs). Keys and buttons held when the pause opens or ends count only after they were released: `stale_keys` / `stale_pad`,
  and `held_over` for the triggers, the mouse buttons and the D-pad gestures (fire held through the countdown emptied the gun until
  2026-12-20). Wheel notches turned during it are dropped. Walking (stick, W A S D) goes on at once. What the mouse moved
  meanwhile is thrown away ("Mouse aim" below), so the aim is where it was.
- A lost controller (`split::lost_pads`) and the window's focus are noticed in player 1's part.
- Test: `pause: the match stands / goes on` in every part's log.

### A computer partner's score (2026-12-27)

In a Team match with a computer player as your partner, its score could jump to yours, up or down, for good and in every
window (4600 -> 240). The original game does it: the partner's hits, kills and death also count for your combo
(`Get_PartnerEveHandler` 0x15071c), and when that pays, `_AddScore` 0x12aa7c adds to your score but `BioVS_PrtScore::Send`
0x7c804 sends your total as that of the player acting, the partner. A person as partner isn't affected (`IsConnected`).
Fixed in `eight.rs` (`ADD_SCORE`): your points are sent as yours. Checked in a split-screen match: without it the table
had 19200 of 31800 points earned (and the wrong team won), with it 14200 of 14200.
Test: `REVS_EIGHT_SCORES=1` prints every `_AddScore`; their sum per player must be the table.

### Teams of 3 and 4 (`teams.rs`, 2026-12-27)

A Team match is 2 against 2, 3 against 3 or 4 against 4 (`teams::size`; `eight::players()` is twice that). Nothing in
`teams.rs` acts in 2 against 2 or Free For All (`big`), except `pays_nothing` (Team, any size). Approved pictures: `out/mocks/0.6/leaderboard-profile/teams.png`,
sizes in its `MEASURES.md`.

- **Match screen:** the Players control steps the size (`step_players`). `<home>/port_players.txt` has Free For All's number on
  line 1 and the size on line 2 (files from before 0.6 have line 1 only: 2). Data Reset: 4 and 2. `--players=4 / 6 / 8` sets both.
  Another size: `teams::resized` (people keep their team, the last ones of a full team change over, COMs fill A, then B).
  Up to `Grid` 2 a side the tall rows; above, `BIG_ROW`. A guest has the size from player 1's number (`set_both`: half of it).
- **Loading list and results** use the same rows (`leaving`, `team_row`). `results::winners` adds everybody up: the game adds
  P1-P4 only and has A win a draw; now a draw shows neither WIN nor LOSE, with 2 a side too.
- **In the match:** the game knows one partner per player. Each player's team byte (their record + 4) is the only table:
  `teams::give` writes P5-P8's (in player 1's window; guests have them from the lobby's message, `told`, and with `LoadData`, `came`), and the game's questions are answered
  from it. "The" partner (helping, giving, combo): who needs help, else the nearest. The one shown (panel, HELP and DYING,
  arrow): who needs help, else the first by number, so it doesn't change with every step. "Is this one my partner": the one
  asked about. All partners: left out of the aim, the melee's area and own mines; told of a combo.
- `_Check_RPCTouch` answers with bits of P1-P4 where the game looks up the player; one of P5-P8 takes P4's bit there
  (`FOR_FOURTH`). `Heal` counts the heal for P1-P4 only: `HEAL_WHOM` does it for the others.
- Computer players: the 3 nearest living opponents and one partner in the 4 places of `GM_Ai_DefParam` (`targets`).
- **Hitting or killing a partner pays nothing** (the user's rule, 2026-12-27). For a person that is the original:
  `BioVS_PrtDamage::OnRecieve` 0x79720 goes another way at 0x79cc8 when the one hit is their partner, before any kind of
  hit is told apart (no points, menace, combo time or kill; a person's shots, knife and melee pay at once only for
  creatures). It asks that only when the player acting is the window's own, so a computer player was paid as for an
  opponent. `teams::pays_nothing` skips those calls for it: the hit's own (`stats::HITS`: points, menace, combo time, the
  hit counts of the results' pages) and `OnKillPlayer` 0x130764 (points, every 10th kill's bonus, revenge / avenge, combo
  step, Player Kills; the leaderboard reads the same counts). Its shot, knife or melee on the window's own player pays in
  `Set_AimDamage` 0xf17d8 without a message: covered too, though partners are left out of the aim and the melee. The
  functions do nothing else for a computer player; damage, fall, sounds and the victim's own menace are elsewhere.
- `REVS_TEAM_LOG=1`: computer players' hits on partners and kills of them that paid nothing; who frees, helps up, heals; hits on your partners; blasts on players; computer players' targets.

**Rules kept as the original's pairs have them** (the user decides; each has one place):

| Rule | Where to change it |
|---|---|
| Grenades hurt partners | `RangeDamage` 0xf3b14: `teams::on_enter` gets every player a blast reaches (`RANGE_DAMAGE`, now only logged); true there skips it |
| The team's combo ends when any partner dies | the combo message to the partners, `teams::on_enter` `SEND` / `COMBO_SENT` |
| Partners start far apart | the game's start places go by the player's number |

**The lobby's message grew by a byte** (`Frame::Lobby`, 12, from player 1): `[0, number, COM bits, team bits, 4 devices, ..]`, a
bit per player, 1 = B. Before the byte a guest showed P5-P8 in the teams it knew itself: with places changed by the marks,
its rows stood in the wrong columns until the match loaded.

**Online, not done** (the join-code play, `temp/online-*` when this was written):
- `netcheck.rs` checks the length of `Frame::Lobby`: one more byte at 3 (the devices start at 4). Two versions don't mix.
- `places::most()` keeps Team at 4: it must be 2 x `teams::size()`; the link limit "3 in Team" and the texts "Team is always 2
  against 2" go. `people8.rs` skips Team in `on_enter` and `pass`.
- The lobby's guests get the size from the number (`set_both`). A type that changes while guests are in the lobby needs the
  number sent again.
- `teams::give` asks `split::child()` whether this window is player 1's; online it must ask who hosts. Guests take P5-P8's teams
  from the host's `LoadData`; the A / B marks for people at places 5-8 need the session's list (4 wide, `LC_TEAMS`) and P5-P8's.
- Not tried: your own player at place 5-8 with partners (P4's bit, `FOR_FOURTH`, is shared with the online code's).

### Limits and open items

- Players 5-8 left out by the game's code, read and not changed: `_RecoverPlayer` 0x187024 heals players 1-4 only, `GetDropItemID` looks at 3
  others.
- A Local Match with 5-8 players against touchHLE (or the original game) is not supported: they know 4 players
  and skip the port's frames. The host lets such a window in, and after 5 s without any of the port's frames
  (`Names`/`Colors` come every second from a port window) sends it away with a console message
  (`gamekit.rs`, `LEGACY_AFTER`); that window shows the game's "Communication Error". With 4 players it plays.
  (Since 0.3.2 the port itself can't join touchHLE's sessions, see Local Match above.)
  Tested with `REVS_GK_LEGACY` (a split window acting like touchHLE), not with touchHLE itself.
- The game's heap grows each match (the loaded model files are never freed): ~25 MB a Training match with 8 players,
  ~17 MB with 4. The 2.25 GB guest heap fills after ~92 matches with 8 (~135 with 4). Not fixed. Of that, players
  5-8's loads leave 60 blocks (~2.5 MB) when their data ends; a conservative mark (statics, libraries, stack, live
  heap) found the 13 large ones (2572 KB: the model files) still pointed into from the game's data, so they are
  kept (freeing what is provably unreferenced gives back 2 KB).
- Ranks 6th-8th on Total Results are the port's art, one strip per language's rank sheet (2d_cmn_07_<lang>, same
  layout; put in its empty strip at (260,200), textures.rs `RANK_SHEETS` by the sheet's hash): English "6th"..
  (`rank_6_8.png`, `tools/make-rank-art.ps1`), French "6e".., Spanish "6º".., Chinese "第6名".. (simplified and
  traditional share one; `rank_6_8_fr.png` / `_es` / `_zh`, `tools/make-rank-art-lang.ps1 -Lang fr|es|zh`).
- The Docks (stage 0, seen in Local Match) and the village (stage 2) have 2 barrels a match. In the original a barrel belongs to the window that processed the hit
  (state 4 + that window's player), never to a bot: a computer player's was player 1's, also alone in one window. Since
  2026-12-28 it is whoever hit it (`note_barrel`: a shot, a grenade, a mine, or another barrel with an owner; `BLAST_BY`).
  The window that explodes it is the same as before; there `Set_RangeDamage` gets the owner at the next call after the game's own
  answer (`CH_RANGE_DO`, `CH_RANGE_SEND_FROM`: hooks, no code patch), and the blast's message carries it like a grenade's.
  Set off by an enemy or by nothing known: still the window's player.
- The host waits ~10 s (wall clock) for each guest to load and then drops it; only an overloaded PC reaches it.

### Test switches (8 players)

`REVS_EIGHT_SCORES`, `REVS_TEAM`, `REVS_FAKE_PADS`, `REVS_AUTOREADY`, `REVS_COLORLOG` and `REVS_WATCH` are listed
above.

| Switch | |
|---|---|
| `REVS_EXP_PLAYERS=N` | the same as `--players=N` (2-8; `--players` wins) |
| `REVS_EIGHT_POS=1` | every 20 frames each player's position (+0x88; +0x11c is where an object wants to go this step, position + speed before walls, and far off the map for your own player while aiming: never read it as a place), team bytes and flags; once per results the scores and rows' players |
| `REVS_EIGHT_JOIN=1` | the place each Local Match COM gets |
| `REVS_EIGHT_TRAPS=1` | traps set (place, player, caller), bots' mine owners, mine and barrel explosions, barrel states, everyone caught, shots and blasts that hit a barrel (with the attacker) |
| `REVS_EIGHT_HEAP=1` / `2` | the heap at each match's load and what the bots' loads left; `2` also what each match left, by the game code that asked |
| `REVS_EIGHT_HITS=1` | `_Hit_GunAttack` hit entries whose box has no object |
| `REVS_EIGHT_KILLS=1` | `OnKillPlayer` calls, kills of players 5-8, bots' new targets |
| `REVS_EIGHT_CALLERS=1` | callers of the box -> player and event handler answers for players 5-8 |
| `REVS_EIGHT_NO_B2P=1` | the box -> player answer for 5-8 is off (research) |
| `REVS_EIGHT_TRA=1` | presses on Training's rows 5-8 and the characters picked |
| `REVS_EIGHT_LOAD=1` | the loading screen's players 5-8 (character, name) when it shows or changes |
| `REVS_EIGHT_NAMES=1` | each `EntryAI` of players 5-8 with the game's text, callers asking their names, every announcement |
| `REVS_LANG=N` | the game's language is N (0-1 English, 2 French, 3 Spanish, 4 / 5 Chinese) from the start, whatever the save has. The save keeps its own; a choice on the Language page wins from then on and is saved |
| `REVS_SYSTEM_LANGS=a,b` | the computer's languages are these (`fr-CA,en-US`), for what "Default" gives |
| `REVS_GK_LOCAL=1` | Local Match on 127.0.0.1 only, on discovery ports of its own (42794-42801): nobody on the network can see or reach the window, nor it them. For every test with a host or a guest: the log's "discovery Some(127.0.0.1:..)" shows it |
| `REVS_GK_LEGACY=W` | window W (1 the host, 2-4 split players) acts like touchHLE: sends none of the port's frames and skips them |
| `REVS_EIGHT_SHOTS=1` | with `--screenshot`: a shot every 12 frames (20 at most) while the loading screen with 8 rows, Total Results or Player Kills is drawn |
| `REVS_MSG8=1` | true senders and targets noted and given to the 2-bit reads, tags sent and received |
| `REVS_TRAP_AT=B` | players 5-8's traps are put where box B stands (1 = the second player) |
| `REVS_DOWN_AT=P[:T[:A[:S[:W]]]]` | player P goes down in front of player W (default 1, the host; others in split-screen), S player steps into the match (default 100; 0: when real hits down it), with T left before dying, downed by player A; P = 0: the first of players 5-8 that real hits down; P = 9-11: the Ganado of box P - 1 staggers in front of you. With 4 players too |
| `REVS_DOWN_HIT=N` | with it: the action button is pressed N steps after the prompt; with `--screenshot`, pictures of the melee |
| `REVS_HOLD_AT=P[:W[:D[:H]]]` | player P (2-8) is kept D (default 3000) in front of player W (default 1; others in split-screen), its health at H at most and printed (a COM: host's window and log; a person: their own); with `REVS_PADS`, for shots |
| `REVS_MELEE_LOG=1` | prompts that change, and every melee hit (attacker's and target's box, the target's health) |
| `REVS_EIGHT_NO_MELEE=1` | the melee prompt on players 5-8 is off (to compare) |
| `REVS_BARREL_AT=P[,P2]` | barrel i is kept at player list[i % len]'s place, in every window |
| `REVS_STAGE=N` | the stage is N (0-2) in every window, whatever the menus pick |
| `REVS_OVERSLEEP=MS` | every wait of the run loop ends MS ms too late, as on macOS (1-2; about 10 for a program started over SSH): the game must still run at full speed (`uikit.rs` `carry`) |
| `REVS_STEPLOG=MS` | every game step that took longer, or started later, than MS ms |
| `REVS_STALL=W:S:SEC` | window W (1 host, 2-4 the split children) stops once for SEC s after step S |
| `REVS_TWINLOG=1` | each bot's colour and each recoloured copy |
| `REVS_TWINTRACE=F` | frame F's character draws and outfit binds, in order |
| `REVS_HOLD_RESULTS=N` | `--gk-auto=single`: autonav stays on the results' page N; Local Match with `REVS_AUTOREADY=1`: it doesn't press the results' OK (any N), nor the lobby's after it: script both |
| `--key=R30-R32:NAME`, `REVS_PADS=R30:N:EVENT` | times counted from the opening of the first results (a match's length differs from run to run); `--key` ones come after all plain ones |
| `--key=F1-F2:Click:X,Y` | a left click on a menu at a landscape point, through the real events' path |
| `--key=F1-F2:Move:X,Y` | the mouse moves to a landscape point at F1 (shows the menu pointer) |
| `--key=F1-F2:Drag:X,Y` | at F1 the mouse moves there with the left button down (between a `Click`'s press and release: a drag, e.g. a slide bar's knob) |
| `REVS_CHILD_KEYS="F1-F2:NAME ..."` | the split-screen children's own `--key` script (their frames); player 1's `--key` stay player 1's |
| `--key=F1-F2:MouseMove:DX,DY` | the mouse moves by so many counts (right, down) in every frame from F1 to before F2, as during play (mouse aim) |
| `REVS_AIMLOG=1` | at every player step: the state, the mouse's counts, yaw and pitch, the weapon line's and the camera's direction, the scope; each shot's line; lock-ons held off |
| `REVS_CHAR=N[,N2...]` | autonav chooses your character before each match: Training's setup (`--gk-auto=single`) or the host's lobby (`--gk-auto=host`): your portrait, Next N times from the one shown, OK |
| `REVS_HOLD_TAPS=N` | `--gk-auto=single`: autonav stops after N taps (5: on Training's setup) |
| `REVS_COM_DRAW=2,0,..` | Local Match: the characters drawn for COM 1, 2, ... (0 Chris, 1 Jill, 2 Wesker) |
| `REVS_EXP_PLACES=N` | the lobby's places when not split-screen (default 4; research) |
| `REVS_CRASH_LOG=1` | Windows: every access violation, also one that something handles (a real crash is always reported) |
| `REVS_CRASH_TEST=F[:panic\|:fault]` | crashes on purpose at frame F: a call to 0 in the game's code, a panic or a bad write. `REVS_CRASH_TEST=plaga` with `REVS_PLAGA=N`: the first plaga out is past the end of the list (the crash fixed in 0.4) |
| `REVS_PLAGA=N` | every enemy that can carry a plaga does; N > 0: it comes out N steps after the enemy enters |
| `REVS_SUMMON=S:I[,S:I...]` | S steps into the match other player I (0 = the 2nd player .. 6 = the 8th) calls a Creature |
| `REVS_MATCH_SECONDS=N` | a match starts with N seconds on the clock (short runs to the results and the rematch) |
| `REVS_ENEMY_NEAR=N` | every N steps enemies far from you are put where you were 30 steps before |
| `REVS_GIVE=F:SLOT:ID:COUNT[,...]` | at frame F the case's slot holds this item (ids: 4 / 5 Chris's guns, 7 / 8 Jill's, 9 the Rocket Launcher, 12 / 13 grenades, 14-16 Wesker's, 40 green herb, 49 spray; 0: nothing) |
| `REVS_QUICKLOG=1` | the quick inventory: opened (with its items), the box's moves, closed, used |
| `REVS_GRENADES=N` | every N steps grenades come to your hand (5 of them when they run out), if you carry any |
| `REVS_ENEMY_LOG=1` | enemies that enter, plagas, Creature calls, grenades thrown |
| `REVS_WATCH_PROTOCOL=1`, `_CHDATA=1`, `_OBJBOX=1` | research build only (`REVS_WATCH_BUILD=1` at `cargo build`): every game function that reads or writes the protocol's per-player parts, `GM_CtrlMain_Data` or the ObjBox tables; there `REVS_WATCH=ADDR:LEN[:NAME]` watches fixed ranges instead |

Split-screen test (one run at a time; delete `build/home_lm_p2`..`p4` first for fresh homes; player 2-N's logs are
`build/split_pN.log`):

```
REVS_FAKE_PADS=N REVS_AUTOREADY=1 target/release/revs-run build --hidden --mute --controller=9 --players=8 \
  --home=build/home_lm --split=N --gk-auto=host --frames=7600
```

`--controller=9` keeps a plugged-in pad from driving the test windows. Single Player: `--gk-auto=single` instead of
`--split=N --gk-auto=host`, no `REVS_FAKE_PADS` (`REVS_HOLD_TAPS=5` stops on Training's setup).

## Characters from another game (prototype, 2026-12-24)

`character.rs`, `model.rs`: a character of another Mascot Capsule game of the player's own (tried: RE4 iOS) in place of
one of this game's. `revs-run <game folder> --import-character=ch_leon:ch_chris "--from=<RE4 .ipa>"` writes
`mods/ch_chris.mcms` and `.mcts` in the game folder and quits; at every start the files in `mods/` take the place of the
3D archives' entries of the same name (`fs.rs` overlay, in memory). No folder, or `--mods=off`: nothing is different.
The files hold game data: never in the repository or a release. A file that is damaged or made for another character is
left out with a line in the log ("mods: ..."), and so is the other half of its pair; the import quits with a message and
code 1 on a wrong path or name and leaves earlier files alone.

- RE4's people and this game's stand in the same T with the same bones; only the numbering differs (Leon has one hips
  node more above, his chest and neck bones bend a little higher). `body` finds the parts by the skeleton's branches.
- The target keeps its skeleton, animations, material numbers (100 the solid part, 101 the see-through one) and
  texture number (Appearance +0x2d, `MCT_` +0x1a); it gets the shape, the skin weights, the texture and each
  material's drawing state (Appearance +0x14..0x1c: alpha limit, blending).
- This game's meshes are stored with the hips at 0, Leon's with the feet at 0 (`bind_offset`).
- The outfit colours don't apply (recipes go by the texture's hash); `recolor.rs` counts the stand-in's upload, so the
  others keep theirs from the second match on.
- Stays the replaced character's: name, portraits, voice, weapons, and the outfit colour shown in the menus. Chris's knife
  on the back is part of his model, so Leon has none there (the knife in the hand is there).
- In split-screen every window reads the same `mods/`; an online match shows it only to the player who has it (not tried).
- Looked at with Leon on Windows (2026-12-24, a circling test camera): all three stages, moving, every weapon of Chris, the
  Rocket Launcher, Jill's and Wesker's long guns (raised only: Chris can't fire them), grenades, reloads, knife, uppercut given and taken, hits, dying, ladder
  (raise, climb, knock over), jump down, doors, chest, trap, Coin Shoot, the pause, split-screen, 8 players twice in a row.
  Not tried: macOS, Steam Deck, online.

## SDL3 (2026-12-26)

SDL 2.26 (touchHLE's rust-sdl2 fork) became **SDL 3.4.22** (`sdl3` crate 0.23, built from source, linked in), with nothing
new to see: the ground for more controller kinds, the Deck's own controls and wired Xbox controllers on the Mac.

- Only `window.rs` knows SDL. The rest uses its `Button` (since "All controllers" by place, but A and B by their print), `Axis`, `Scancode` and `AudioOut` (an SDL3 audio stream used as SDL2's queue was).
- **Kept as SDL2 had it, by hints** (a variable of the same name in the environment wins): SDL3's drivers for the Steam
  Deck's own controls and the old Steam Controller are off (`SDL_JOYSTICK_HIDAPI_STEAMDECK` / `_STEAM` = 0; the Deck's is on since "All controllers", which leaves out the keys Steam
  types for the same presses); on Linux X11 comes before Wayland (`SDL_VIDEO_DRIVER`).
- **Different by itself:** on Windows SDL3 makes the program DPI aware: with a display scale over 100 % the picture has
  the screen's real pixels (before, Windows enlarged a smaller one). The window at the start is made larger by the same
  scale (`zoomed`), so it looks as large as before.
- **libusb** (Switch 2 Pro over USB; on the Mac also wired Xbox controllers): SDL's CMake looks for it when it is
  configured (`.cargo/config.toml`), and SDL loads it at run time from beside `revs-run`. Windows: the 1.0.30 release unpacked into
  `build/libusb`; `package.py` checks the DLL's and the licence's SHA-256 and that `revs-run.exe` was built with it.
  macOS: `tools/build-libusb-mac.sh` builds it from source, `tools/sdl3-src-mac.sh` makes the patched SDL
  (`tools/sdl3-patches`: ask a controller for its identity before starting it). Linux: the system's. SDL configured
  without libusb doesn't notice it later: `cargo clean --release -p sdl3-sys`.
- **Compared on Windows, hidden and muted, the same scripted runs with 0.5.3 and with this:** speed in a match equal at
  60, 40 and 20 fps (1103 steps in 57.1-57.4 s); the mouse aim's 509 logged angles and its pictures the same; the menus'
  route the same, 10 of 12 pictures without any difference; pause, end of the match, split-screen with 2 and 4 simulated
  controllers and a controller that drops out behave the same; four times Alt+Enter gives the same window rectangles and
  style. The sound path outside the game (SDL's disk driver) gave out exactly the samples it was fed, and a silent
  device never ran dry. Virtual Xbox, PS5 and Switch controllers work through SDL itself with the labels SDL2 gave.
  The package was set up from a clean folder and plays with and without `libusb-1.0.dll`.
- **Not tried:** a shown full screen (and recording it), Alt+Enter from a maximized window, a real mouse, sound by ear
  and a change of sound device, real controllers, a display scale over 100 %. Linux: built and unit tests passed in WSL
  (without the XTEST and libusb headers).
- **The 0.6.3 packages on a Mac (M1, macOS 15.4) and a Steam Deck (Desktop Mode)**, 2026-12-29, by script, hidden and muted: new install,
  update over 0.5.3, 8 players, 4 against 4, split-screen with 2, results, the new pages, four virtual controllers; 95-99 % game speed with
  loading. Mac: Cocoa, CoreAudio, libusb loaded from inside the app. Deck: X11 through XWayland (Wayland starts too), PulseAudio (the build box
  has no PipeWire headers), the system's libusb, its own controls recognised. Not tried there: a visible window, sound by ear, real presses.
- **macOS version:** `package-unix.sh` sets `MACOSX_DEPLOYMENT_TARGET=11.0` for the C parts too and checks them; up to 0.5.3 SDL was built for the
  SDK's version (14.4).
- **Split-screen test runs:** REVS_AUTOREADY taps OK for player 2 as well, so what a scripted A does in the lobby
  after a match depends on the frame: with that tap ready, just before it Character, after it no longer ready.

## Recomp settings (2026-12-26)

The port's own page: full screen, frame rate, overall volume, reset. Spec: `out/plans/recomp-settings-and-controllers.md`
(its section 0 wins), approved pictures and measures: `out/mocks/0.6/settings-controllers/`.

- **`settings.rs`**: the values, where each comes from, and `<home>/settings.json` (only what isn't the default; a second file,
  then a rename; a broken file or value is the default; keys of other versions stay). Who wins: start option (`take_args`; from
  RecompLauncher when `RECOMPLAUNCHER=1`), the file, the default. A start option is never written. Written 1 s after a change
  (`tick`), when the page closes and when the game ends. Test runs (`--frames`, `--hidden`) neither read nor write it, unless
  `REVS_SETTINGS=1`: then the hidden window also has the size the setting says.
- **`settingspage.rs`**: the page. `input` gets what is held (keys, D-pad, stick, Q / E, LB / RB, the wheel, where the pointer
  moved), `mouse` the left button; both only change `State`. Held from before the page opened: nothing until let go. In Options
  it is drawn into the game's own screen (`draw`, a hook on the layout's Draw, as howto.rs): the game's entries, "?" and title
  fade out (opacity +0x4c and drawn +0x51 of each and of every part in it, put back after the call; the button list is taken before) as the page fades in. Over a match it is an overlay on the pause's
  dim, and the pause's window fades out under it (`over_pause`). The fourth entry of Options is a button of the port's in the
  list (`fix`), enabled as long as the game's first one is.
- **Frame rate while playing**: `extra_frames()` is looked at after every step, `interp::begin_step` looks at the mode before
  it. The hooks of interp.rs are there from the start, also at 20 (mode 0: what a step draws is noted, nothing is changed), so
  40 or 60 have a step before to blend from at once.
- **Volume**: a gain in audio.rs's one mix loop, before the cut to 16 bits; squared (50 is 12 dB down); 100 leaves the samples as
  they are. The end-of-run "peak" is after the gain and before `--mute`.
- **Full screen**: `update` compares the window with how it was last pass, so Alt+Enter and the Mac's green button are noted like
  the row. Not in Gaming Mode (`REVS_GAMING_MODE=1` says it is on, for tests).
- **Split-screen**: only player 1's process has the file. The others get `--fps` and `--volume` as they are when they start, and
  `fps N` / `volume N` lines on their stdin after a change, put to use between two steps (`split::pump`).
- **Chinese**: 14 letters more in `assets/chinese_extra.dat` (23 of the 28 places in the sheet's empty row are used).
- **Mouse**: touch.rs's `claimed` asks the page before the pause: the pause's menu is hidden under it, and a click there would
  reach "End match". After the page was opened with the mouse, the box is on its entry (`entry`).
- **Tested** (2026-12-26, Windows, hidden and muted): each row by keys, mouse, wheel, drag and a virtual controller; set by the
  launcher and by options; Gaming Mode (simulated); a file that can't be written; restart; Reset; 1, 2 and 4 parts; five languages.
  20 > 60 > 40 > 20 in one match: 97 % game speed, as without changes. Peak of the sound: 7480 at 100 (as before), 1870 at 50, 0
  at 0. **Not tested**: a shown window (Full screen, Alt+Enter), the sound by ear, real controllers.

## All controllers (2026-12-26)

Every kind of controller shows its own buttons, in every place that names one. Spec: `out/plans/recomp-settings-and-controllers.md`
(part B, steps 6 to 8), approved pictures and measures: `out/mocks/0.6/settings-controllers/` 11 to 20c.

- **`pads.rs`**: `Kind` (Xbox, Ps5, Switch, Deck) from the USB ids, then the name, then what SDL takes it for; everything
  unknown is Xbox. A button has a place, a meaning and a label: the code goes on naming buttons as an Xbox controller does
  (`Pad::Face("A")`, `Pill("LB")`), and `Kind::face` / `Kind::pill` say what this kind has printed there. On Nintendo's,
  `window.rs` `label` gives `Button::A` for the printed A (right) and `Button::B` for the printed B (bottom): A means yes
  everywhere. X and Y stay places (left: reload, printed Y; top: inventory, printed X).
- **The kind in use** comes before the event that changed it (`Input::Kind`; `split::tell_kind`, a controller each player used last):
  a button, a stick past its dead zone or a trigger past half way (`pads::uses`). Plugging one in changes nothing until then,
  except before any input. `Scheme::Controller` holds the kind, so whatever takes the scheme is right by itself, and a change
  between two kinds is a change of scheme with its notice (in a match at y 48, under your place; in a Team match at 90, under the partner's panel; not while the leaderboard is held).
- **Drawings**: `actions.rs` (`pad_prompt`: the PS5's shapes, Create's rays, plus and minus are drawn; `sentence`: a text with a
  button in it, "@"), `controls.rs` (`device`: one `Device` a kind), the shapes and the notice's icons in `controls_art.rs`,
  made by `tools/make-controls-art.py` from the RE4 port's drawings.
- **Split-screen**: each player's kind goes to their copy as the line `kind ps5` when it starts and at every change. The rows' icons
  come through the lobby message's byte a person (`scheme_byte`: 1 keyboard, 2 to 5 the kinds; what an older version doesn't know shows no icon
  there). The join hint has one button for each different one the free controllers have (only the PS5's differs). A lost
  controller's message has its own button; another kind that takes the place changes that part at once, with the notice.
- **One controller shown twice**: where Steam's copy and the real one are both there, only Steam's counts (`pads::twins`).
- **Steam Deck, Desktop Mode** (`steam_kbm.rs`, from the RE4 port): SDL reads the Deck's own controls now, and Steam types keys and
  clicks for the same presses. Those are left out while a Valve controller is open. A tap on the touchscreen, and the right
  trackpad's pointer and press, arrive as `Input::Touched`: they do what the mouse does, but neither the buttons shown nor who
  plays with the controller change. Because the controller stays in use, the trackpad doesn't aim: that is the spec's step 9.
- **Chinese**: no new letters.
- **Adding a kind**: `Kind`, its labels and ids in `pads.rs`, a line in the script's `PICTURES`, a `Device`, an icon in `notice.rs`, a byte.
  The tests go through `Kind::ALL`: labels, every button on the picture, no line or name over another in any language.
- **A controller that drops out**: SDL first sends its sticks and triggers back to rest, when it no longer counts as connected.
  `window.rs` `known` still has it then, so those events stay with their player and don't count as using it.
- **Small parts**: shapes have no smooth edges there, and a line under a pixel comes and goes. The Deck's icon has a thicker frame in the
  rows (`notice::small_icon`).
- **Tested** (Windows, hidden runs with SDL's virtual controllers): the four kinds, a PS4 pad and an unknown one in the menus, the match, the
  inventory, the pause, How to Play and the settings page; joining, four players, a lost controller and another kind in its place;
  Team in one window, halves and quarters; the Steam filter, taps and trackpad with simulated input; one Deck listed twice; pictures in English, French and
  simplified Chinese. The unit tests also ran on Linux (WSL), before the last changes to `notice.rs` and `window.rs`.
- **Not tested**: any real controller, Switch 2 Pro over USB, presses on a real Steam Deck; the controls pictures in Spanish and traditional Chinese
  in the game (their layout only by the unit tests).
