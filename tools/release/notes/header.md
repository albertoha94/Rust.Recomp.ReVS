Windows, macOS and Steam Deck builds, for [RecompLauncher](https://recomplauncher.com/game/rust-recomp-revs) or to set up by hand. **No game files are included:** the setup step recompiles the game on your computer from your own `Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa` (version 1.10.10, unedited) and upscales its images with the bundled Real-ESRGAN.

| You have | Download the file ending in | Setup, once |
|---|---|---|
| Windows 10 or 11 | `-windows-x64.zip` | about 6 minutes |
| A Mac with Apple Silicon (M1 or later), macOS 11 or later | `-macos-arm64.dmg` | about 10 minutes |
| A Steam Deck, or a 64-bit Linux PC (glibc 2.39 or later, as in Ubuntu 24.04) | `-linux-x86_64.AppImage` | about 15 minutes |

The `-macos-arm64.zip` is the same Mac app, packed for RecompLauncher.

**Windows, by hand**
1. Unzip everything into a folder of its own and put your `.ipa` in it, next to `revs-prepare.exe`. Any file name will do.
2. Double-click `revs-prepare.exe` and wait until it says the game is set up. If something is missing, the window says what to do.
3. Double-click `revs-run.exe` to play.

**macOS**
1. Setup needs Apple's Command Line Tools. If you don't have them, run `xcode-select --install` in Terminal.
2. Open the `.dmg` and drag the app into Applications.
3. The app isn't signed by an Apple developer account, so macOS blocks it the first time. Open it once, click Done, then go to System Settings > Privacy & Security and click **Open Anyway**.
4. Choose your `.ipa` when it asks. The game starts by itself when setup is done.

**Steam Deck, in Desktop Mode**
1. Right-click the `.AppImage` > Properties > Permissions, and allow it to run as a program.
2. Double-click it and choose your `.ipa`. The game starts by itself when setup is done.

See the README for features, test status and controls.
