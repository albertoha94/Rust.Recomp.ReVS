# Resident Evil: Mercenaries VS Recomp

![Title screen](https://github.com/user-attachments/assets/abbdabb7-61e7-4643-a00d-0aa36e11f257)

[![Get it on RecompLauncher](https://recomplauncher.com/assets/press/launcher/badge-dark.svg)](https://recomplauncher.com/game/rust-recomp-revs)

A native PC port of **Resident Evil: The Mercenaries VS.** (iOS, version 1.10.10). The build recompiles the game's
own ARM code to C on your computer, from your own copy of the game, and runs it natively: no emulator. Written in
Rust.

| System | Status |
|---|---|
| Windows | ✅ Runs |
| Steam Deck | ⚠️ Runs: setup, menus and full matches checked by script in Desktop Mode, also split-screen with 4 (2026-12-25); Gaming Mode, the sound and the Deck's own controls not checked by a person yet |
| macOS (Apple Silicon) | ⚠️ Runs: setup, menus and full matches checked by script on an M1 Mac, also split-screen (2026-12-25); the visible window, the sound and a real keyboard, mouse or controller not checked by a person yet |

**This repository contains no part of the game.** You need your own `.ipa`: see "Playing it" below.

## Features

✅ Tested: checked in real runs, by script or by hand. ⚠️ Not tested yet: the code is there but nobody has checked
it yet, please report what you find. ❌ Not available.

### Main Features

| Feature | Status |
|---|---|
| Native recompiled game: all 12,035 game functions translated, menus, Training and full matches play to Total Results | ✅ Tested |
| Sound effects and music (MP3 music decoded natively) | ✅ Tested |
| Offline Play | ✅ Tested |
| Online Play | ❌ Not available: Capcom's servers are gone |
| Full screen by default (borderless, desktop resolution); **Alt+Enter** switches to a resizable window; `--windowed` | ✅ Tested |
| **Recomp settings** in Options and in the pause: full screen, frame rate and overall volume, used at once and remembered (see "Recomp settings" below) | ✅ Tested (by script, hidden); ⚠️ on macOS and the Steam Deck not tested yet |
| 60 fps (camera, models and animation blended); `--fps=60/40/20` (20 = original) | ✅ Tested |
| Sharper picture: renders several times the game's 480 x 320, picked from your screen (1080p: 4x); `--scale=1..8` | ✅ Tested (1080p) |
| Cleaner buttons, fonts and HUD: the port enlarges the game's 2D images itself (4x, edge-aware), no files needed | ✅ Tested (menus and a match, by script and by hand) |
| Even cleaner: setup upscales the game's 2D images and 3D textures (characters, stages) with AI on your own PC (Real-ESRGAN, bundled) | ✅ Tested |
| Sharper character portraits in the lobby and character select | ✅ Tested |
| Color variants: 10 colors per character, picked on character select; computer players too: pick any for them, or they choose ones that don't repeat (see "New feature: Color variants" below) | ✅ Tested (Training and Local Match, by script) |
| Laser sight color: 9 colors, each player picks their own on character select (see "Laser sight color" below) | ✅ Tested (Training and split-screen, by script) |
| Up to 8 players in a match: computer players fill it up (see "New feature: Up to 8 players" below) | ✅ Tested (Training and split-screen Local Match, by script) |

### Menu changes

| Feature | Status |
|---|---|
| Added Backtrack (↺): B / Esc goes back (the game's back sprite is hidden) | ✅ Tested |
| Total Results and Player Kills in the Match screen's rows; the page number with its own small arrows on all six results pages (Q / E, LB / RB, mouse) | ✅ Tested on Windows (by script) |
| Selection box (teal, always on a button, the top one when a screen opens, OK on the results and character select) on the D-pad / left stick / arrows / W A S D (Enter or Space presses it); the pointer shows once the mouse moves (or the right stick), takes the box to the button under it, and hides at the next key or button | ✅ Tested (by script) |
| Right mouse button goes back, like Esc (not on the main menu; held since the match it does nothing on the results) | ✅ Tested (by script) |
| Main menu: **Local Match** (now alone or with others, Free For All or Team) and **Coin Shoot**, instead of Local Match and Single Player's Training; leaving Coin Shoot (its results or its pause) comes back to the main menu | ✅ Tested (by script) |
| "End the match?", "Delete all saved data?" and "Go back? The split-screen closes." start on Cancel | ✅ Tested (by script) |
| A Help window the game opens by itself: Enter / A closes it (help stays on); "Auto Help Off" is one step down | ✅ Tested (by script, new save) |
| Alone: the same pause as in split-screen (Continue, Controls, Recomp settings, End match; 3-2-1 before play goes on), in Local Match and Coin Shoot; switching to another window during play pauses too | ✅ Tested (by script) |
| Split-screen: pause for everyone, with a 3-2-1 before play goes on; player 1 can end the match for everyone; a lost controller or switching to another window pauses too | ⚠️ Not tested yet with real controllers |
| **Your own controller's buttons** on every screen: Xbox, PS5 / PS4, Switch / Switch 2 Pro and Steam Deck, with a controls picture of each; they change as soon as you use another one. A confirms and B goes back on a Switch controller too, where they are printed | ✅ Tested on Windows (simulated controllers, by script); ⚠️ real ones not tested yet |
| Header: "Control scheme changed." and the scheme's icon when you switch between keyboard / mouse and a controller, or to another kind of controller; "Control disconnected" when a controller is unplugged | ✅ Tested (message); ⚠️ unplugging a real one not tested yet |
| Aiming with the mouse while the weapon is raised: as far as the hand moves, at every frame rate; no lock-on while the mouse aims | ✅ Tested |
| Mouse pointer hidden and kept in the window during play; free in the pause dialog, the inventory, after the match and when you switch to another window | ✅ Tested; ⚠️ a second monitor not tested yet |
| Ammo and grenades you pick up fill the stacks you carry before they take a new slot | ✅ Tested |
| Quick inventory: hold RB / Space in a match, pick with the right stick / mouse / wheel, let go to equip, reload or use | ✅ Tested (by script) |
| Actions bar (bottom left, in the game's font): Select, Back / Quit, Help, OK, with the controller's or the keyboard's buttons, in the game's language; game buttons under it move up | ✅ Tested |
| Language (main menu > the wrench > Language): Simplified and Traditional Chinese too; "Default" follows your computer's language; Esc / B leaves without changing anything | ✅ Tested (by script; "Default" on Windows, a Mac in Spanish and a Steam Deck in English) |
| How to Play (main menu > the wrench): rewritten for the PC, 13 topics on one screen, with the keys or buttons you use, in all five languages | ✅ Tested on Windows (by script) |
| Leaderboard: hold F1 / View in a match to see everyone's score and kills; your place is always at the top left (not in Coin Shoot) | ✅ Tested on Windows (by script) |
| Profile (main menu, where Reset Data was): your matches, wins, characters, weapons and stages, counted from the first start of this version; Reset Data is its last page | ✅ Tested on Windows (by script) |
| Controls picture (F2, or "Controls" on the pause menu) in all five languages | ✅ Tested on Windows (by script) |
| Help ("?") on Select / F2, moved to the top left under the title bar | ✅ Tested |
| Online Match greyed on the main menu (not pressable by controller, keyboard or mouse) | ✅ Tested |
| Lobby: a colour ball on each player's portrait (LB / RB or Q / E change it); results and records show it too | ✅ Tested |
| Title screen: "Tap" reads "Press any key", in the same style and in the game's language | ✅ Tested |
| Main menu logo: drawn sharp, from the title screen's logo | ✅ Tested |
| Slide-to-confirm bars pressed with A / Enter | ✅ Tested |
| Your controller's buttons on the inventory's commands (while the controller is in use) | ✅ Tested |
| B / Esc / Backspace on the main menu asks "Quit game?" (the box starts on Cancel; Yes slides across and closes the game). The window's X, Alt+F4 and Cmd+Q still close at once | ✅ Tested (Windows) |
| Launcher settings: Screen (as set in the game / window / full screen), Frames per second (as set in the game / 40 / 20 / 60), Picture sharpness (automatic / 1x / 2x / 4x), Overall volume | ⚠️ Not tested yet in the launcher |

### Local Match (2-4 players)

Everyone plays on one PC, in split-screen. Joining from a second window or another computer worked up to v0.2.2; since
v0.3.2 the port only creates sessions ("Join Session" is gone with the game's Local Match menu).

| Feature | Status |
|---|---|
| Split-screen: 2-4 players in one window on one PC, joined with A (Cross) on each controller (see "New feature: Split-screen" below) | ✅ Tested (simulated controllers, by script) |
| Split-screen with real controllers (each controller drives its own player) | ⚠️ Not tested yet |
| Split-screen: a controller that drops out can come back (press A, or Cross) | ✅ Tested (simulated controllers, by script) |
| Joining from a second window on the same PC (`--player=2`) or from another computer | ❌ Not available since v0.3.2 |
| A Local Match played to the end | ✅ Tested (4 players, split-screen, by script) |
| Playing with touchHLE | ❌ Not supported: neither can join the other's Local Match in split-screen |
| 3-4 players | ✅ Tested (split-screen, by script) |
| 2-4 people with computer players up to 8: same scores in every part, results and the next round | ✅ Tested (split-screen, by script) |
| Players on one PC told apart: player 2's name gets "-2" (VERSUS, VERSUS-2...), and each one's colour | ✅ Tested |

## Playing it

### With RecompLauncher, or from a release

Releases hold **no game files**: a zip for Windows, an `.AppImage` for the Steam Deck (and other 64-bit PCs with
Linux) and an app for Macs with Apple Silicon. A setup step recompiles the game on your computer from your own
`Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa` (unedited, from your own purchase), then upscales its images
4x with [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN). It takes several minutes and needs nothing else
installed on Windows and the Steam Deck: the download brings a C compiler (clang from llvm-mingw, or Zig) and
Real-ESRGAN. On a Mac it needs Apple's Command Line Tools. Upscaling uses your graphics
card through Vulkan; without it, setup still finishes and the port enlarges the 2D images itself.

Only version **1.10.10** works for now. Setup checks the game's code first and says so if your copy is another
version (such as 1.10.20) or isn't the unedited game.

- **RecompLauncher:** install the game, pick your `.ipa` when it asks, let setup finish, then Play. Saves go in the
  launcher's data folder.
- **Steam Deck / Linux, by hand:** download the `.AppImage` in Desktop Mode, right-click it > Properties > Permissions
  and allow it to run as a program, then double-click it. The first time it asks for your `.ipa`, shows how far setup
  is, and starts the game when it is done; after that it goes straight to the game. For Gaming Mode, add it to Steam
  (right-click > Add to Steam). The game's files and your saves are in `~/.local/share/Rust.Recomp.ReVS`, so a new
  version just takes the old file's place: it sets itself up again from the copy it kept.
- **macOS, by hand** (Apple Silicon, macOS 11 or later): open the `.dmg` and drag the app into Applications. Setup needs
  Apple's Command Line Tools: if you don't have them, run `xcode-select --install` in Terminal. The app isn't signed by an
  Apple developer account, so macOS blocks it the first time: open it once, click Done, then System Settings > Privacy &
  Security > "Open Anyway". The first time it asks for your `.ipa`, shows how far setup is, and starts the game when it is
  done. The game's files and your saves are in `~/Library/Application Support/Rust.Recomp.ReVS`; to update, put the new
  app in the old one's place. More in "Read me first.txt" in the `.dmg`.
- **Windows, by hand:**
  1. Unzip the whole release into a folder of its own.
  2. Put your `.ipa` in that folder, next to `revs-prepare.exe` (or in a folder called `game` there). Any name will do,
     as long as it ends in `.ipa`.
  3. Double-click `revs-prepare.exe` and wait until it says "set up" (a few minutes). Dropping the `.ipa` onto
     `revs-prepare.exe` works too. If something is missing, the window says what to do.
  4. Double-click `revs-run.exe` to play. Saves go in `game/home`.

  After updating (unzip the new release over the old one), start `revs-prepare.exe` again; it needs no `.ipa` then. From
  a command line: `revs-prepare.exe --ipa=<your .ipa>`, then `revs-run.exe`, with the options below if you want any.

  `revs-prepare` makes the `game` folder: a copy of your `.ipa`, maps, `rc_game.dll` (the recompiled game) and
  `textures/load` (the upscaled images; `textures/upscaled.txt` says setup finished them). It's yours only: never
  share that folder. Running `revs-prepare` again redoes only what is missing.

### Building it from your own copy

You need:
- **The game:** `Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa`, unedited, from your own purchase.
- **Tools:** [Rust](https://rustup.rs), CMake, and a C/C++ compiler (Windows: Visual Studio Build Tools with
  "Desktop development with C++"; Linux / macOS: see `docs/DEVELOPMENT.md`, "Linux and macOS").
- **Windows, for the Switch 2 Pro Controller over USB:** `libusb-1.0.30.7z` from
  [libusb's releases](https://github.com/libusb/libusb/releases), unpacked into `build\libusb` before the first build,
  and its `VS2022\MS64\dll\libusb-1.0.dll` copied next to `revs-run.exe`. Without it everything else works.

For developers. Windows:

```
powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1 -Ipa <game.ipa>
target\release\revs-run.exe build
```

Linux / macOS:

```
tools/build-unix.sh <game.ipa>
target/release/revs-run build
```

**Never share what you build.** `build/` and a built `revs-run` contain the recompiled game: they are yours only.
The same goes for anything made from your `.ipa`: textures, dumps, saves, screenshots.

On macOS, `tools/build-unix.sh` also builds libusb from its official source release and copies `libusb-1.0.dylib` next to
`target/release/revs-run` (wired Xbox controllers and the Switch 2 Pro Controller need it): keep the two together.

### Options

| Option | |
|---|---|
| `--windowed` / `--fullscreen` | start in a window / full screen, whatever the Recomp settings page has (Alt+Enter switches at any time) |
| `--hidden` | the window is never shown: the game runs in the background (for test runs with `--frames` / `--screenshot`) |
| `--fps=60` / `40` / `20` | frames drawn per second (20 = the original), instead of the page's |
| `--volume=0..100` | overall volume, instead of the page's |
| `--scale=N` | render scale 1-8 (default, and `auto`: from your screen; 1 = the original look) |
| `--mute` | no sound |
| `--sfx-only` | sound effects, no music (split-screen players 2-4 get it) |
| `--slow-join` | split-screen: players 2-4 go through the logos, the title and the menus at a player's pace; without it they rush to player 1's session (the launcher's "join fast" setting, on by default) |
| `--players=N` | players in a match, 2-8, for this run only (normally you pick it on the Local Match screen, which remembers it; 4, the game's own, at first). 4, 6 and 8 also set a Team match: 2, 3 or 4 against as many |
| `--sound-test` | a panel to hear the game's interface sounds: F9 / F10 previous / next, F11 again |
| `--player=N` | start as player N: own save (`build/home_pN`), "PLAYER N" in the title, controller N, in a window. It was for playing a Local Match in several windows; since v0.3.2 they can't join each other: use split-screen |
| `--controller=N` | only controller N drives this window (0 = all) |
| `--gk-peer=HOST` | Local Match: also announce the session to HOST, another computer. Only useful up to v0.2.2: no port window can join a session from another computer now |
| `--split=N` | split-screen with N players (2-4) straight away, past the Local Match screen (for tests) |
| `--import-save=<folder>` | copy a touchHLE save (`jp.co.capcom.biovsus` or its `Documents`) into the port, then start |
| `--home=DIR` | save folder (default: `home` in the game's folder: `game/home` for a release, `build/home` for a build of your own) |
| `--upscale=off` | draw the game's 2D images as they are (no built-in enlargement) |
| `--colors=P1:Red,P3:Teal` | these players always wear these colours (for tests) |
| `--dump-textures` | save the game's 2D images to `build/textures/dump` |

### Recomp settings

Main menu > the wrench > **Recomp settings**, or player 1's pause in a match. Everything on it is used at once and
remembered (`settings.json` in the save folder, next to `Documents`):

- **Full screen**: also with Alt+Enter at any time (Option+Return on a Mac), which is remembered too.
- **Frame rate**: 20 (the original), 40 or 60. The game's speed is the same with each.
- **Overall volume**: music and effects together, on top of the game's own two volumes.
- **Reset to defaults**: puts these three back. (The main menu's Reset Data is for the game's own data and leaves them.)

An option given at the start (`--fps=40`, or a setting in RecompLauncher) wins: its row is dimmed and says so. In
split-screen the frame rate and the volume are for every part.

### New feature: Up to 8 players

A match can have 2 to 8 players instead of the game's 4. Open **Local Match** on the main menu: one screen for playing alone
and with others on this PC. Computer players fill the match up to the number you pick.

- **Players** (top right) and **Match Type** (top left; Free For All or Team): Q / E or LB / RB with the selection box on
  it, Enter / A for the next value, a click on its arrows, or the mouse wheel over it. Hold Q / E to go on through the
  numbers. A dark arrow means there is no value further that way. The game remembers the number; Reset Data puts it
  back to 4 (a Team match: 2 against 2). Stage, type and characters are kept until you close the game.
- The list shows everyone in two columns (2-4 players: one). Select your row or a computer player's to pick the character.
- **OK** starts the match. With people joined it splits the screen first (see "New feature: Split-screen").
- Each row has the player's colour ball: what they will wear in the match.
- Stage select, character select and the results: Q / E or LB / RB turn the pages (the bar shows "Page"; on Color
  and Laser Sight they change the value).
- Total Results and Player Kills show the players in the same rows as this screen, your own in green. In a Team match
  team A is on the left, team B on the right, with WIN and LOSE at the top. Turn the six pages with Q / E or LB / RB, the
  small arrows at the page number, or the mouse wheel over it; F2 / View open the help.
- Alone, "End match" in the pause ends the match and comes back to this screen (no results, no records).
- **F2** / View shows a short help page.
- Computer players wear a colour nobody else in the match wears, unless you pick one for them (nor do two people: the later one gets the next free colour). The score list,
  the loading screen, Total Results and Player Kills list every player. Computer players are numbered after the game's own (with 2 people: COM 1 to COM 6).
- Mines, grenades and barrels work for every player.
- A **Team** match is **2 against 2, 3 against 3 or 4 against 4**: with Match Type on Team, Players changes the size, and the
  game remembers it apart from Free For All's number. Both teams always have as many players; computer players fill them
  up. The list has a column per team. To change places, press the A / B mark of one player, then the mark of one in the
  other team. Another size keeps the people in their teams (a team that gets too small sends its last ones to the other).
- In 3 against 3 and 4 against 4 every partner has your team's colour; the panel at the left and the arrow show one of
  them: whoever needs help. You can rescue, heal and give items to any partner. The teams' totals count everybody; when
  they are equal, neither team gets WIN or LOSE. As in the original's pairs, your shots pass through partners but
  explosions hurt them, and the team's combo ends when a partner dies.
- A computer player gets nothing for hitting or killing its own partner, just like you.
- When a computer player's grenade or mine takes a player down and their time runs out, the kill is that computer
  player's (it was player 1's).
- When a computer player sets off a barrel, its hits and kills are that computer player's (they were player 1's, also when you play alone).
- When computer player 5-8 uses the event item with mines, the mines' hits and kills are that player's (they were player 1's).
- In split-screen, a computer player's hits on players 2-4 count once, with all their points and in the menace bar. Before, some counted
  twice or not at all, and those of player 8's grenades went to player 1.
- Everyone is on one PC: nobody can join from another window or computer (see "Local Match" above), and split-screen
  players only join their own player 1, also with other computers playing on the same network. touchHLE and the
  original game only know 4 players: if one ever gets into a lobby with 5-8, the host sends it away after a few
  seconds (it shows "Communication Error").

### New feature: Split-screen

Up to 4 players on one PC, each with their own part of one window.

1. Open **Local Match** on the main menu. Player 1 is whoever opened it: on the keyboard and mouse, or on that controller.
2. Every other player presses **A** (PS5: Cross) on their own controller, at any time on this screen: the next row becomes theirs (the
   hint at the bottom right says whose turn it is, with the button of each free controller). **B** (PS5: Circle) leaves
   again. If player 1 played with a controller and
   presses a key, they go on with the keyboard and that controller is free to join.
3. Player 1 picks stage, type, number and the computer players' characters, then presses **OK**. The screen splits after
   about 6 seconds ("Starting split-screen..."; Back cancels). The other parts show "Player 2 is joining..." until their
   game is ready, about 7 seconds later (about 25 with `--slow-join`, the launcher's "Split-screen: players 2-4 join
   fast" off). Nothing of the menus they pass is heard.
4. Everyone picks their character and colour on their own row, then **OK**. **B** or CANCEL takes it back. Player 1's OK
   shows who it still waits for ("Waiting for P2"). Player 1 can also pick the computer players' characters and colours,
   the stage, and in a Team match who plays with whom, and change the number of players (2 to 8, never fewer than the
   people; in a Team match 2, 3 or 4 a side) before each round; whoever pressed OK stays ready.
5. After the results everyone is back on this screen for the next round. (The game's upload of your score to Game
   Center is skipped there: the port has no Game Center, and the game showed "Wi-Fi Connection Error" for it.)
6. To change the type, or to let somebody else join, player 1 goes **Back** ("Go back? The split-screen
   closes."): the Local Match screen in one window again, with everyone still joined. Back once more: the main menu.

Notes:
- **Pause** (Menu / Esc) stops the match for everyone. The person who paused or player 1 goes on, after a 3-2-1; player
  1 can end the match. Hold the stick or W A S D to walk at once; other buttons count after you let go of them.
- If a player's controller drops out (flat battery, unplugged), the match pauses for everyone and that player's part
  shows "Controller disconnected. Press (A) to continue", with that controller's button. Press **A** (PS5: Cross) on that controller when it is back, or on any
  controller nobody uses: it takes the place (if two players lost theirs, the lower number first). Player 1 can also
  go on with the keyboard, or choose "Continue without P2".
- Each player has their own save (player 2's is `build/home_p2`, first a copy of player 1's) and name: player 2's
  is player 1's with "-2" at the end.
- Every player's sound effects are played; the music only once, from player 1.
- After a match, the results' OK goes straight back to the lobby for everyone (the rematch question isn't asked).
  To stop, player 1 goes back.
- People come first: with 3 people they are P1 to P3, and COM 1 is P4.
- If another player's game closes by itself, player 1's OK reads "P3 is gone. Go back." If nobody else is left, the
  Local Match screen comes back by itself.
- The Local Match records (the removed menu's Profile) are not reachable for now: they are meant for a Records
  screen later.

### New feature: Color variants

![Color variants on character select](https://github.com/user-attachments/assets/75aadc14-b3fa-43cc-ad4a-e81da1cf2a5d)

Each character has 10 outfit colors:

| | Color |
|---|---|
| 🔵 | Blue |
| 🔴 | Red |
| 🟡 | Yellow |
| 🟤 | Brown |
| 🟠 | Orange |
| 🟢 | Green |
| 🩶 | Gray |
| 🟣 | Purple |
| 🩵 | Teal |
| ⚫ | Black |

Each one starts in its original outfit:

| Character | Default color |
|---|---|
| Chris | 🟢 Green |
| Jill | 🔵 Blue |
| Wesker | ⚫ Black |

- **Character select:** **Color**, left of OK, shows the colour, and **Laser Sight**, right of OK, the colour of your
  laser sight. Click the arrows, turn the mouse wheel over it, or move the selection box onto it and press LB / RB
  (Q / E), or A (Enter) for the next colour. The character's picture shows the colour too.
- **Match screen:** a colour ball on the top right corner of each player's portrait. With the selection box on a
  portrait, LB / RB (Q / E) step that player's colour back / on: your own, and for player 1 the COMs' too.
- **Results and records:** the match result pages (Total Results, Player Kills...) show each player's ball on their
  portrait; Coin Shoot's stage records show the colour worn when each record was set (records set before this
  shows the character's own colour), kept in `port_records.txt` in the save folder.
- **COM players:** alone or in split-screen, player 1 can pick the colour of every COM: LB / RB (Q / E) on its row, or
  select the row to open character select for it, then use Color. Any colour, also one somebody else wears; the other
  COMs keep theirs. A COM without a picked colour wears its character's default colour, or the next one in
  the table above that no person and no COM before it has, whatever their character. Every Local Match window shows the
  same colours. A picked colour is for that COM on that character, until you close the game.
- **People:** you wear the colour you picked. If a player before you wears it too, you get the next free one; LB / RB
  skip the colours other people wear. A COM without a picked colour moves on when a person comes to wear its own.
- **Saved:** your colour for each character is kept in `port_colors.txt` in the save folder.

The port paints the colours itself when the game loads the outfit, from recipes in `tools/colors.json` (numbers
only, no game images). In a Local Match each player sees the others' colours too.

### Laser sight color

The bar right of the outfit bar on character select (◀ ━● GREEN ▶) sets your laser sight's color: Red (the game's),
Orange, Yellow, Green, Teal, Blue, Purple, Pink or White; the dot where the beam ends takes the same color. Click
its arrows, or with a controller move onto it with the D-pad and press **LB** / **RB** (the outfit bar works the same
way). Each player has their own:
every player only sees their own laser sight, so it is not sent to the others. It is kept in `port_laser.txt` in the
save folder (in split-screen each player has their own save folder).

## Controls

In menus the keys press the game's own touch buttons, so everything the touch screen does still works with the
mouse. In a match the mouse pointer is hidden and stays in the window: with the weapon raised, moving the mouse aims,
and the left button fires instead of touching the screen; the pointer is back in the pause, the inventory and the menus, and Alt+Tab frees it (it also pauses the
match). In menus the D-pad, the left stick, the arrows or W A S D move the selection box, A /
Enter / Space press it, and B / Esc / the right mouse button go back, F2 / View open the help; the pointer shows when the mouse moves. In a match,
F2, or "Controls" on the pause menu, shows these pictures:

![Keyboard and mouse controls](https://github.com/albertoha94/Rust.Recomp.ReVS/releases/download/v0.6.3/controls_keyboard_mouse.png)

![Controller controls](https://github.com/albertoha94/Rust.Recomp.ReVS/releases/download/v0.6.3/controls_controller.png)

The buttons below are an Xbox controller's. The game shows your own controller's, and the controls picture is drawn for
it:

| Xbox | PS5 / PS4 | Switch | Steam Deck | |
|---|---|---|---|---|
| A | Cross | A (right) | A | select, join, interact |
| B | Circle | B (bottom) | B | back, leave, quick heal |
| X | Square | Y | X | reload |
| Y | Triangle | X | Y | inventory |
| LB, RB | L1, R1 | L, R | L1, R1 | previous weapon, quick inventory |
| LT, RT | L2, R2 | ZL, ZR | L2, R2 | aim, fire |
| View, Menu | Create, Options | -, + | View, Menu | leaderboard / help, pause |

The Switch 2 Pro Controller needs a USB cable, and Steam closed (not tried with a real one yet). A controller the port doesn't know gets
the Xbox names. On a Steam Deck in Desktop Mode the port leaves out the keys and clicks Steam makes from the Deck's own
buttons; a tap on the screen or the right trackpad works like the mouse in the menus, without changing the buttons shown. The
right trackpad does not aim in a match for now: use the right stick.

| Gameplay | Controller | Keyboard / mouse |
|---|---|---|
| move / turn | left stick | W A S D |
| turn around | D-pad down | Shift + S |
| dodge (while aiming) | D-pad, any direction | Shift + W / A / S / D |
| dash (Wesker) | D-pad up | Shift + W |
| aim (on / off; with nothing in hand, the game's error sound) | LT | right mouse |
| aim up, down, left and right (while the weapon is raised) | left stick | move the mouse, or W A S D |
| fire (only while aiming) | RT | left mouse |
| interact / pick up (prompt under the message: the game's icon and the key) | A | E |
| reload | X | R |
| previous / next main weapon | LB / - | mouse wheel up / down |
| quick inventory (hold; let go to use the item) | RB, pick with the right stick | Space, pick with the mouse or the wheel |
| knife | right stick press | F |
| quick heal: First Aid Spray, else G+R herb, G+G herb, green herb (none, full health or dying: the game's error sound) | B | Q |
| inventory (Y / Tab again, or B / Esc, closes it; in it, Equip / Use is RT or 1) | Y | Tab |
| pause (split-screen: for everyone; in the inventory Esc only closes it) | Start | Esc |
| leaderboard (hold; the match goes on; not in Coin Shoot) | View | F1 |
| controls picture (on / off; follows the scheme in use) | pause menu > Controls | F2 |

How to Play (main menu > the wrench) explains the game with these keys: up / down choose a topic, Q / E or LB / RB turn its pages.

Leaderboard: the mark at the top left is your place, with an arrow for a moment when it changes, over your menace gauge.
Hold F1 / View for everyone's place, name, score, kills and gauge. In a Team match the mark is your team's shield and
place, and the leaderboard shows the two teams beside each other.

Profile (main menu): up / down choose an entry, Q / E, LB / RB or the wheel turn its pages. It counts the matches that reach their results,
alone and in split-screen; one that ends before only adds to "Ended early". In split-screen it shows player 1's numbers; players 2-4 have
their own in their save folders. The numbers are in `port_stats.txt` in the save folder. **Reset Data** is the last entry.

Quick inventory: hold the key to see what you carry, put the box on an item (with Space the mouse's cursor shows on the list) and let go. Weapons and grenades go in your
hand, ammo reloads, healing items are used at once. Dark items can't be used now. Let go with the box on the weapon
in hand, or press B / Esc / the right mouse button, and nothing is used. The match goes on meanwhile, and you can walk.

Mouse aim goes by the game's own options (main menu > the wrench > Game Settings > Controls): "Firearm Aim Speed" sets
how far the aim turns for a move of the hand, with every weapon, and "Inverted Controls" swaps up and down. On that page,
with the selection box on a speed: left / right, Q / E or LB / RB change it. With the weapon down the mouse does nothing. In split-screen the mouse is player 1's, if player 1 plays with the keyboard.

## Language

Main menu > the wrench > Language: English, Français, Español, 简体中文, 繁體中文 or Default. OK keeps your choice and goes
to the main menu; Esc, B or a right click leaves it as it was. "Default" is your computer's language (on a Steam Deck
in Game Mode, Steam's), or English if the game doesn't have it. If you played an earlier version on "Default", you had
English and keep it until you choose another. In split-screen every part is in player 1's language.

The port's own texts are in the same five languages. The French ones are a draft, and nobody who reads Chinese has checked
the Chinese ones yet: corrections are welcome.

## Licences and credits

- This project's code: MIT, see `LICENSE`.
- `tools/revs-run/src/gles/`: from [touchHLE](https://github.com/touchHLE/touchHLE), Mozilla Public License 2.0
  (see each file's header). The Local Match session is adapted from a touchHLE fork's GameKit code (MPL-2.0), and
  the build downloads touchHLE's open-source ARM libraries (their licences come with them).
- `vendor/PVRTDecompress/`: Imagination Technologies' PVRTC decoder, MIT (`vendor/PVRTDecompress/LICENSE.md`).
- `tools/revs-run/assets/language_names.png` (the names in the Language menu): drawn with Noto Serif (Copyright 2015
  Google Inc.) and Noto Sans CJK (© 2014, 2015, 2018 Adobe), both under the SIL Open Font License 1.1
  (https://openfontlicense.org). The fonts themselves are not included.
- `tools/revs-run/assets/chinese_letters.dat` (sharp letters for the game's Chinese font): pictures of the letters,
  drawn with Noto Sans CJK Regular 1.005 (© 2014-2016 Adobe) and Noto Serif (Copyright 2015 Google Inc.), SIL Open Font License
  1.1 as well; the fonts themselves are not included (`tools/make-chinese-letters.py`). `chinese_extra.dat` beside it
  (letters that font lacks) is drawn with Noto Sans JP Regular, same licence (`tools/make-chinese-extra.py`).
- Built at compile time, not stored here: SDL3 (zlib licence; on macOS with the small fixes in `tools/sdl3-patches`)
  through the sdl3 crate (MIT), symphonia (MPL-2.0) and the other crates in `Cargo.lock` under their own licences.
- The Windows and macOS releases bring libusb (LGPL-2.1), unchanged and as a file of its own, for controllers SDL3
  talks to over USB; the AppImage uses the system's.
- Resident Evil: The Mercenaries VS. and everything in it belong to Capcom. This repository holds none of it, and it
  is not affiliated with or endorsed by Capcom.

## For developers

How the recompiler, checker and native layer work, with every debug switch: `docs/DEVELOPMENT.md`. Features
rebuilt from the earlier touchHLE version of this mod: `docs/FEATURES.md`.
