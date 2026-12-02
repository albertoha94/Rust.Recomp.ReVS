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
  `progress <0..1> <text>` lines for RecompLauncher and logs to `<out>/prepare.log`. Without `--ipa` it reuses the
  kept `game.ipa`. It writes `rc_game.version` next to the DLL; run again by the same release with the same `.ipa`,
  it keeps the DLL and only does the images. Last, it runs `revs-run <out> --prepare-textures` (`src/esrgan.rs`):
  every 2D and 3D image from the `.ipa` to `textures/dump` (`mcts.rs`), the ones in `tools/textures.txt` 4x with
  the bundled Real-ESRGAN into `textures/load` (the models and names of `tools/upscale-textures.ps1`; small ones
  first; no console window), `textures/upscaled.txt` written, `dump` deleted. The manifest's `prepare.done` lists
  `upscaled.txt`, so RecompLauncher runs setup again until it exists. If Real-ESRGAN fails on the first image (no
  Vulkan), the marker says `real-esrgan: off` and the built-in upscaler does the 2D images at run time.
- `tools/release/trim-llvm-mingw.py` cuts llvm-mingw down to clang, lld and the 17 headers / 13 libraries a probe
  build of the runtime uses (133 MB, 50 MB zipped). `tools/release/package.py --realesrgan=<folder>` copies
  `realesrgan-ncnn-vulkan.exe`, `vcomp140.dll` and the two models setup uses (`x4plus`, `x4plus-anime`; checked by
  SHA-256) into `realesrgan/` with their licences (`realesrgan/LICENSE.txt`). It makes
  `Rust.Recomp.ReVS-v<version>-windows-x64.zip` and refuses a developer `revs-run` or anything made from a game.
  `tools/release/recomplauncher.json` is the launcher manifest (`@VERSION@` filled in).
- `.github/workflows/release.yml` does all of it on a `v*` tag and makes a GitHub pre-release.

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

Needs Rust (rustup), CMake and a C compiler; SDL2 is built from source (bundled).
- **Linux (Debian / Ubuntu):** `build-essential cmake pkg-config` and SDL's headers: `libx11-dev libxext-dev
  libxrandr-dev libxcursor-dev libxi-dev libxss-dev libxfixes-dev libxinerama-dev libwayland-dev libxkbcommon-dev
  wayland-protocols libdecor-0-dev libgl-dev libegl-dev libpulse-dev libasound2-dev libudev-dev libdbus-1-dev`.
- **macOS:** the Xcode command line tools (`xcode-select --install`) and CMake (`brew install cmake`).

Differences from Windows: `--watchdog` still stops a stuck run and names the last OS call, but host code offsets
print as 0 (the thread sampler is Windows-only); the guest's 4 GiB is one `mmap` (`MAP_NORESERVE`). The repo's
`.cargo/config.toml` sets `CMAKE_POLICY_VERSION_MINIMUM=3.5` (CMake 4 refuses SDL2's old minimum) and C17 for
Linux targets (GCC 15 defaults to C23, which SDL2's source predates); the script sets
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
(NSString keys, `__stderrp`, `CGAffineTransformIdentity`). `src/audio.rs` feeds an SDL2 queue (44.1 kHz stereo)
from the run loop: sound effects come from the game's own RemoteIO render callback (two buffers at the hardware rate,
like touchHLE does for this engine), music from AVAudioPlayer with the MP3 decoded by symphonia. `--mute` keeps the
sound running but silent (for test runs).

Touch (`src/touch.rs`): the left mouse button is one finger. A click is turned back into the game's portrait points
by undoing the rotation the frame is drawn with, hit-tested from the key window, and sent as
`touchesBegan/Moved/Ended:withEvent:` with a UITouch in an NSSet (NSSet, NSEnumerator and fast enumeration are
native). `--tap=F:x,y` presses at presented frame F and releases 3 frames later, at (x, y) in landscape game points
(480 x 320), for scripted test runs.

Graphics and UIKit (Phase 3.4). `src/window.rs` opens an SDL2 window (touchHLE's rust-sdl2 fork, SDL built from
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
fingers, each its own UITouch; the mouse is finger 0). An Xbox-style controller (SDL game controller, also when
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

Stage 3 (2026-11-25), weapon swap: LB / wheel up takes out the previous main weapon, RB / wheel down the next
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
pause is gone); a left click on it toggles the
picture instead of firing (`controls::on_help`; the release after it doesn't fire either). The OS cursor is shown
in gameplay, so it can be aimed at. The panel is now 400 x 282 at 40,30 with 19-point rows, so the left column fits
8 rows. Texts: Shift + S "180 Turn", Shift + W "Dash (Wesker only)", Shift + WASD "While aiming - Dodge" (any direction), right
mouse "Aim (Toggle On/Off)", left mouse "While aiming - Fire", "Interact / Pick up", "Pause (Single Player Only)";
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
| help ("?", `BtnHelp`), while held | Select (View) | F1 | its centre |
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
- Overlay: coloured badges (A green, B red, X blue, Y yellow, others grey) at each mapped point (none in gameplay since
  gameplay stage 6): Equip/Give/Combine/Discard and the back button in the inventory, Cancel in menus (the hidden back
  button's B is on the actions bar since UI stage 2).
  Shown while the controller is the scheme in use (`REVS_OVERLAY=1` forces it for screenshots). (Until
  2026-11-24 holding View toggled it; View is now help.)
Checked with scripted keys (`--key`, REVS_OVERLAY=1): main menu focus and hidden back button, inventory open /
focus / select / close, pause dialog Cancel, slide-to-quit, back from Single Player to the main menu. Not
checked by script: real mouse presses on the hidden back button, controller buttons (same code paths as keys).

Menu pointer and selection box, header (UI stage 1, 2026-11-24; `input.rs`, `notice.rs`, `gfx.rs`, `window.rs`):
- Selection box: always on a button in menus (inventory too). When the set of selectable buttons changes (a new
  screen or dialog) it starts on the top one (then the leftmost). Drawn in the game's teal: a dark line, a soft
  glow, a bright edge and corner brackets (`draw_selection`).
- Pointer: always shown in menus, a triangle pointing up and left (18 points) in the menu teal, bright at the
  tip, with a bright inner edge and a dark outline (`draw_pointer`); the system
  cursor is hidden there and shown in gameplay. The mouse moves it (SDL motion events with no button held arrive
  as `Input::Hover`), and so do both sticks. When it moves over a selectable button the selection box goes there;
  A / Enter always press the selected button, so there is one target.
- Help: Select (View) or F1 holds a finger on `BtnHelp` while down. The View hold that toggled the overlay is gone.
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
- Actions bar (`actions.rs`): bottom left in menus (not in a match or the inventory), on the header's plate.
  Select (A / Enter) when something is selectable, Back (B / Esc) when there is a back button or Cancel, Quit
  instead on the main menu, Help (View / F1) when there is a "?" button, OK (Menu; controller only) when there is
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

Local Match (Phase 4 milestone 4, 2026-11-20; `tools/revs-run/src/gamekit.rs`): the port has its own `GKSession`
(adapted from the touchHLE fork's `gk_session.rs`, MPL-2.0) with the same wire protocol, so port windows can play
each other and touchHLE. Discovery: UDP on ports 41794-41801, `touchHLE-GKSession-1<TAB>session<TAB>peer<TAB>mode<TAB>tcpport<TAB>name`
announced to this computer, the LAN broadcast address and each `--gk-peer=HOST`; data: TCP frames
`[u32 LE length][u8 type][payload]` (Hello 1, Accept 2, Deny 3, Data 4, Bye 5; port-only: Colors 6). Delegate calls
(`session:peer:didChangeState:`, connection requests, failures) and the data handler run from the run loop.
The game's own C++ wrapper (`gkcpp::GKSessionCPPWrapper`) needed two more Foundation methods: `-[NSString
longLongValue]` (peer IDs become 64-bit numbers; without it every peer was 0, listed as "unknown", and joining
failed) and `+[NSMutableArray array]` / `addObject:` (the peer list for `sendData:toPeers:`). The "Local Matches
require Bluetooth" screen is only a notice; its OK leads to Create / Join Session.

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

Full screen (2026-11-21): the game starts full screen (borderless, at the desktop's resolution) and **Alt+Enter**
switches between full screen and a window; the window can also be resized. The picture keeps its 3:2 shape, with
black bars on a screen of another shape, and mouse clicks are mapped through the same rectangle (`window::fit`).
Alt+Enter is not passed to the game as Enter. `--windowed` starts in a window; test runs (`--frames`) and Local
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
no dialog open) closes the game instead of going back to the title screen (`input.rs`). The title screen's bottom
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
  character select for any player while they keep that character; else (COM) the starting colour, or the next
  free one in the order when an earlier player wears it on the same character. `--colors=P1:Red,P3:Teal` forces
  colours for tests.
- Menus (`colorui.rs`): the lobby is told by its portrait buttons `BtnChara1P`..`4P`, each character by its
  portrait's area on the sheet (42 x 28, x / 42 = character; the button's other pictures are skipped); character
  select by `ImgChara` (x / 158 = character) with `BtnPrev` / `BtnNext`. The port draws the lobby balls and the
  colour bar itself (`gfx.rs` `Ui`), after the game's picture.
- Colour balls (UI stage 4, 2026-11-24; `colorui.rs` `ball`): a dark outline, a teal rim (the game's frame teal), then
  the colour in layers lit from the top left (45 % at the foot, full, a lifted highlight and a white glint). On the
  top right corner of each portrait picture (the picture's own rectangle from `lyt.rs`: buttons are taller), 5.5
  points. LB / RB (Q / E) with the selection box on a lobby portrait step that player's colour (`lobby_step`,
  through `recolor::pick`); their menu touch points are not pressed then. The actions bar shows "LB RB Color" there.
- Result pages and records: rows of `ImgIconChara1`..`5` (40 x 26; sheet x / 40 = character). Match results have
  `ImgP<row>` pictures ("P1".."P4" at sheet x 213 + 23 per player, y 50, 23 x 20): the row's player, so the ball
  is `recolor::colour_of(player, character)` (used only with one P picture per row: another page's layout can leave
  one drawn). Player Kills has no P pictures (its names are text): its rows are the lobby's players in order,
  everyone but you (or everyone, by the row count), and a row whose portrait is not that player's character gets
  no ball. Checked in a Training match: Total Results and Player Kills. Coin Shoot's stage pages (records, no P pictures): `records.rs`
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
  `glTexImage2D` format 0x1908 / 0x1907). 18 of the 20 listed 2D images are there; the menu font
  (367663e40dd6ed64) and the P1-P4 labels (849d8dce29b58110) are made at run time: the first time one is uploaded
  without a file, `esrgan::later` upscales it in a background thread (it loads from the next start; the built-in
  upscaler draws it meanwhile).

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
  In split-screen the hook makes it 4: the COM players fill the places the players leave. A match started with a
  place still empty is ended by the host's game as soon as the stage loads ("connection lost"), so player 1's lobby
  OK is held (`split::blocks`, through touch.rs's claimed presses) and covered by "Waiting for players" until every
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
  no earlier player wears, like a COM, so split-screen players don't all wear the default.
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
  window's own, saved in `<home>/port_laser.txt`, never sent. The bar is `PortLaser` on character select next to
  `PortColor` (colorui.rs), shown only when character select is for your own player. The bars are 98 wide (x 100
  and 282) with the page number between them (x 202 to 278, "1 / 3", drawn by colorui.rs from the character): the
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
- Character select bars: LB / RB (Q / E) change the focused bar (left / right moved focus nowhere: the two bars share
  a row), the actions bar shows "Color"; together the bars span x 100-380, the box above them.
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
  4 places and opens the join screen for 4 - COM players (Start waits for all of them). A join screen from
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
- `--fast-join` (passed on to the children; the launcher setting `fast_join`, On first; flow.rs `boot_turbo`, until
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
  `--fast-join`). autonav taps the Help window's BtnBack whenever `BtnAH` shows for a joining player (before
  "in the lobby, done"); after that the player closes it with their controller.

| Switch | |
|---|---|
| `--split=N` | split-screen with N players (2-4) at start, no join screen; with `--gk-auto=host` the host side runs by itself |
| `REVS_FAKE_PADS=N` | N controllers counted as connected; on the join screen keys 1-N are controller 1-N's A |
| `REVS_AUTOREADY=1` | autonav goes on in the lobby: OK whenever it shows (guests ready; the host starts 180 frames after every split-screen player is connected), and on the results after a match |
| `REVS_BTNLOG=1` / `2` | each new screen's buttons; `2` also every button's pictures and every image, every 50 frames |
| `REVS_GKLOG=1` / `2` | every GKSession data message (first 48 bytes; `2`: all of it); a repeated identical send is one line |
| `REVS_WINDOW=WxH` | the window's size (split-screen layouts at a given size) |
| `REVS_LASER=Green` | this laser colour, not saved (tests); `REVS_LASERLOG=1` logs each match's beam and the dot's texture copies |
