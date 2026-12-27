//! The port's own settings ("Recomp settings" in the game's Options and in
//! player 1's pause): what is chosen, where it came from, and the file that
//! keeps it. settingspage.rs is the page; `apply` puts a change to use.
//!
//! Who wins: a start option (the command line or RecompLauncher; the last one
//! given), then `settings.json` in the save folder (`--home`), then the
//! default. A start option is never written to the file.
//!
//! The file has only the values that aren't the default. Nothing in it can
//! stop the game: a file that isn't JSON is one without values, an unknown
//! value is the default for that setting, and what another version wrote in it
//! stays. It is written to a second file and renamed over the old one.
//!
//! Split-screen: only player 1's process has a file. The others get the frame
//! rate and the volume as start options, and each change as a line (split.rs).

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    /// 1 full screen, 0 a window.
    FullScreen,
    /// Frames a second: 20, 40, 60.
    FrameRate,
    /// 0 to 100.
    Volume,
}

use Key::*;

/// In the page's order.
pub const KEYS: [Key; 3] = [FullScreen, FrameRate, Volume];

/// The file, in the save folder beside `Documents`.
const FILE: &str = "settings.json";
/// A change is written this long after it (s), unless something sooner does.
const WRITE_AFTER: f64 = 1.0;

impl Key {
    pub fn default(self) -> i32 {
        match self {
            FullScreen => 1,
            FrameRate => 60,
            Volume => 100,
        }
    }

    /// What it can be, in the order the page goes through it.
    pub fn values(self) -> Vec<i32> {
        match self {
            FullScreen => vec![1, 0],
            FrameRate => vec![20, 40, 60],
            Volume => (0..=100).collect(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            FullScreen => "full_screen",
            FrameRate => "frame_rate",
            Volume => "volume",
        }
    }

    fn to_json(self, v: i32) -> Value {
        match self {
            FullScreen => (v != 0).into(),
            _ => v.into(),
        }
    }

    /// None: not a value this version knows.
    fn from_json(self, v: &Value) -> Option<i32> {
        self.values().into_iter().find(|&k| self.to_json(k) == *v)
    }

    /// The value a start option gives, if `arg` is one of this setting's.
    fn from_arg(self, arg: &str) -> Option<i32> {
        let number = |p: &str| arg.strip_prefix(p)?.trim().parse::<i32>().ok();
        match self {
            FullScreen => match arg {
                "--fullscreen" => Some(1),
                "--windowed" => Some(0),
                _ => None,
            },
            FrameRate => number("--fps=").map(|n| n.clamp(20, 60) / 20 * 20),
            Volume => number("--volume=").map(|n| n.clamp(0, 100)),
        }
    }
}

/// Where a start option came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum From {
    Launcher,
    Start,
}

/// Every setting's start option: its value and where it is from.
pub type Given = [Option<(i32, From)>; KEYS.len()];

/// Takes the settings' start options out of `args`. Of several for the same
/// setting the last one counts. `launcher`: RecompLauncher started the game.
pub fn take_args(args: &mut Vec<String>, launcher: bool) -> Given {
    let mut given = Given::default();
    args.retain(|a| {
        for (i, key) in KEYS.iter().enumerate() {
            if let Some(v) = key.from_arg(a) {
                given[i] = Some((v, if launcher { From::Launcher } else { From::Start }));
                return false;
            }
        }
        // One with a value it doesn't know is as good as not there.
        let junk = ["--fps=", "--volume="].iter().any(|p| a.starts_with(p));
        if junk {
            println!("{a}: unknown value, ignored");
        }
        !junk
    });
    given
}

#[derive(Default)]
pub struct Settings {
    /// None: nothing is read or written (test runs).
    file: Option<PathBuf>,
    /// The file's contents, what this version doesn't know included.
    saved: Map<String, Value>,
    given: Given,
    /// A change that isn't written: since when.
    unsaved: Option<f64>,
    /// The last write failed.
    failed: bool,
}

fn index(key: Key) -> usize {
    KEYS.iter().position(|&k| k == key).unwrap()
}

impl Settings {
    pub fn new(file: Option<PathBuf>, given: Given) -> Settings {
        let saved = file.as_deref().map(read).unwrap_or_default();
        Settings { file, saved, given, ..Settings::default() }
    }

    /// The value in use (full screen: at start; the window itself knows then).
    pub fn value(&self, key: Key) -> i32 {
        self.given(key).map_or_else(|| self.own(key), |g| g.0)
    }

    /// The page's value, whatever a start option says.
    fn own(&self, key: Key) -> i32 {
        self.saved.get(key.name()).and_then(|v| key.from_json(v)).unwrap_or(key.default())
    }

    /// The start option that sets it.
    pub fn given(&self, key: Key) -> Option<(i32, From)> {
        self.given[index(key)]
    }

    /// Another value is chosen. False: nothing changed (or a start option has it).
    pub fn set(&mut self, key: Key, value: i32, now: f64) -> bool {
        if self.given(key).is_some() || self.own(key) == value || !key.values().contains(&value) {
            return false;
        }
        if value == key.default() {
            self.saved.remove(key.name());
        } else {
            self.saved.insert(key.name().into(), key.to_json(value));
        }
        self.unsaved = Some(now);
        true
    }

    /// Writes a change that has waited long enough (`now`), or any (None).
    pub fn write(&mut self, now: Option<f64>) {
        if !self.unsaved.is_some_and(|t| now.is_none_or(|now| now - t >= WRITE_AFTER)) {
            return;
        }
        self.unsaved = None;
        let Some(file) = &self.file else { return };
        let done = store(file, &self.saved);
        self.failed = done.is_err();
        match done {
            Ok(()) => println!("settings: {} written: {}", file.display(), Value::Object(self.saved.clone())),
            Err(e) => println!("settings: couldn't write {}: {e}", file.display()),
        }
    }
}

/// The file's values; none when it can't be read as settings.
fn read(file: &Path) -> Map<String, Value> {
    let text = match std::fs::read(file) {
        Ok(t) => t,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                println!("settings: couldn't read {}: {e}", file.display());
            }
            return Map::new();
        }
    };
    // (An editor may have put a byte order mark in front.)
    match serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text)) {
        Ok(Value::Object(m)) => {
            println!("settings: {} from {}", Value::Object(m.clone()), file.display());
            m
        }
        _ => {
            println!("settings: {} can't be read as settings: the defaults are used", file.display());
            Map::new()
        }
    }
}

/// Writes a second file beside it, then renames that over it.
fn store(file: &Path, values: &Map<String, Value>) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all((serde_json::to_string_pretty(values).unwrap_or_default() + "\n").as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, file)
}

// ---- The game's settings.

static NOW: Mutex<Option<Settings>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Settings) -> T) -> T {
    f(NOW.lock().unwrap().get_or_insert_with(Settings::default))
}

/// REVS_SETTINGS=1: a test run reads and writes the file, and has the window
/// it says (hidden all the same).
pub fn tested() -> bool {
    std::env::var("REVS_SETTINGS").is_ok_and(|v| v == "1")
}

/// At start. `home`: the save folder, None in a test run.
pub fn start(home: Option<&Path>, given: Given) {
    *NOW.lock().unwrap() = Some(Settings::new(home.map(|h| h.join(FILE)), given));
}

pub fn value(key: Key) -> i32 {
    with(|s| s.value(key))
}

pub fn given(key: Key) -> Option<(i32, From)> {
    with(|s| s.given(key))
}

pub fn set(key: Key, value: i32, now: f64) -> bool {
    with(|s| s.set(key, value, now))
}

/// The last change couldn't be written.
pub fn failed() -> bool {
    with(|s| s.failed)
}

/// Once a pass.
pub fn tick(now: f64) {
    with(|s| s.write(Some(now)));
}

/// The page closes, the game ends.
pub fn write_now() {
    with(|s| s.write(None));
}

/// Puts the frame rate and the volume chosen to use, here and in the other
/// players' processes. (Full screen: window.rs does it, then says so.)
pub fn apply(key: Key) {
    let v = value(key) as u32;
    match key {
        FullScreen => return,
        FrameRate => crate::set_fps(v),
        Volume => crate::audio::set_volume(v),
    }
    crate::split::tell_all(&format!("{} {v}", if key == FrameRate { "fps" } else { "volume" }));
}

/// A line of `apply`'s from player 1 (a split-screen child).
pub fn told(key: &str, value: &str) -> bool {
    let Ok(v) = value.parse::<u32>() else { return false };
    match key {
        "fps" => crate::set_fps(v.clamp(20, 60) / 20 * 20),
        "volume" => crate::audio::set_volume(v.min(100)),
        _ => return false,
    }
    println!("settings: {key} {v} from player 1");
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("revs-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn all(s: &Settings) -> [i32; 3] {
        KEYS.map(|k| s.value(k))
    }

    const DEFAULTS: [i32; 3] = [1, 60, 100];

    #[test]
    fn saved_and_read_again() {
        let f = folder("again").join(FILE);
        let mut s = Settings::new(Some(f.clone()), Given::default());
        assert_eq!(all(&s), DEFAULTS);
        for (k, v) in [(FullScreen, 0), (FrameRate, 20), (Volume, 35)] {
            assert!(s.set(k, v, 1.0) && !s.set(k, v, 1.0), "{k:?}");
        }
        // About a second after the last change, not before.
        s.write(Some(1.5));
        assert!(!f.exists());
        s.write(Some(2.0));
        assert!(!f.with_extension("json.tmp").exists());
        assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), [0, 20, 35]);
        // Defaults aren't in the file.
        assert!(s.set(FrameRate, 60, 3.0));
        s.write(None);
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({ "full_screen": false, "volume": 35 }));
        for k in KEYS {
            s.set(k, k.default(), 3.0);
        }
        s.write(None);
        assert_eq!(std::fs::read_to_string(&f).unwrap().trim(), "{}");
    }

    #[test]
    fn nothing_changed_writes_nothing() {
        let f = folder("nothing").join(FILE);
        let mut s = Settings::new(Some(f.clone()), Given::default());
        s.write(None);
        assert!(!s.set(Volume, 100, 0.0) && !s.set(Volume, 101, 0.0) && !s.set(FrameRate, 30, 0.0));
        s.write(None);
        assert!(!f.exists());
        // A test run, a split-screen child: changes work, no file.
        let mut s = Settings::new(None, Given::default());
        assert!(s.set(Volume, 10, 0.0));
        s.write(None);
        assert!(s.value(Volume) == 10 && !s.failed);
    }

    #[test]
    fn damaged_and_newer_files() {
        let f = folder("damaged").join(FILE);
        for bad in ["", "{", "[1, 2]", "null", "\u{0}\u{0}\u{0}", "{\"volume\": 40"] {
            std::fs::write(&f, bad).unwrap();
            assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), DEFAULTS, "{bad:?}");
        }
        std::fs::write(&f, [0xff, 0xfe, 0x7b]).unwrap();
        assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), DEFAULTS);
        // A bad value is the default for its row only.
        std::fs::write(&f, r#"{"full_screen": "no", "frame_rate": 30, "volume": 40}"#).unwrap();
        assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), [1, 60, 40]);
        // What a newer version wrote stays, a value this one doesn't know too.
        std::fs::write(&f, "\u{feff}{\"frame_rate\": 120, \"hud\": {\"size\": 2}, \"volume\": 40}").unwrap();
        let mut s = Settings::new(Some(f.clone()), Given::default());
        assert!(s.value(Volume) == 40 && s.set(FullScreen, 0, 0.0));
        s.write(None);
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({ "frame_rate": 120, "hud": { "size": 2 }, "volume": 40, "full_screen": false }));
    }

    #[test]
    fn failing_to_save() {
        let d = folder("fails");
        // The file's place is taken by a folder.
        std::fs::create_dir_all(d.join(FILE).join("x")).unwrap();
        let mut s = Settings::new(Some(d.join(FILE)), Given::default());
        assert!(s.set(Volume, 50, 0.0));
        s.write(None);
        assert!(s.failed && s.value(Volume) == 50);
        // The next change tries again.
        std::fs::remove_dir_all(d.join(FILE)).unwrap();
        assert!(s.set(Volume, 55, 0.0));
        s.write(None);
        assert!(!s.failed && d.join(FILE).exists());
    }

    #[test]
    fn start_options_win() {
        let f = folder("wins").join(FILE);
        std::fs::write(&f, r#"{"frame_rate": 40, "volume": 40}"#).unwrap();
        let mut a = args(&["revs-run", "game", "--fps=20", "--home=x"]);
        let given = take_args(&mut a, true);
        assert_eq!(a, args(&["revs-run", "game", "--home=x"]));
        let mut s = Settings::new(Some(f.clone()), given);
        assert_eq!((s.value(FrameRate), s.value(Volume)), (20, 40));
        assert_eq!((s.given(FrameRate), s.given(Volume)), (Some((20, From::Launcher)), None));
        // Not changed from the page, and the saved one is untouched.
        assert!(!s.set(FrameRate, 60, 0.0) && s.set(Volume, 45, 0.0));
        s.write(None);
        assert_eq!(all(&Settings::new(Some(f), Given::default())), [1, 40, 45]);
    }

    /// The last one counts; what the options have always meant.
    #[test]
    fn options() {
        let mut a = args(&["x", "--fps=40", "--windowed", "--fps=60", "--fullscreen", "--mute", "build"]);
        let g = take_args(&mut a, false);
        assert_eq!(a, args(&["x", "--mute", "build"]));
        assert_eq!(g, [Some((1, From::Start)), Some((60, From::Start)), None]);
        for (arg, key, v) in [
            ("--windowed", FullScreen, Some(0)),
            ("--fps=30", FrameRate, Some(20)),
            ("--fps=144", FrameRate, Some(60)),
            ("--fps=", FrameRate, None),
            ("--volume=150", Volume, Some(100)),
            ("--volume=0", Volume, Some(0)),
            ("--volume=loud", Volume, None),
        ] {
            let mut a = args(&["x", arg]);
            assert_eq!(take_args(&mut a, false)[index(key)].map(|g| g.0), v, "{arg}");
            assert_eq!(a, args(&["x"]), "{arg}");
        }
    }
}
