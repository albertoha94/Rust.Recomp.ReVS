//! The computer's preferred languages, for the Language page's "Default"
//! (lang.rs): asked from the system itself, in its order. (SDL's list isn't
//! used: on Windows it loses the script of Chinese, on Linux it reads LANG
//! before LANGUAGE and never LC_ALL, and long lists are cut.)
//!
//! - Windows: the display languages.
//! - macOS: the preferred languages of System Settings.
//! - Linux: `LANGUAGE`, else the locale's variables. Steam sets `LC_ALL=C` for
//!   games and keeps the real one in `HOST_LC_ALL`.
//! - The Steam Deck's Game Mode: Steam's own language, the one the player sees
//!   and changes there (`registry.vdf`), else as Linux.
//!
//! `REVS_SYSTEM_LANGS=zh-Hant-TW,fr-FR` (tests): this list instead.

/// The game's language for a language tag or a locale ("zh-Hans-CN",
/// "zh_TW.UTF-8", "es-419"): 1 English, 2 French, 3 Spanish, 4 / 5 Chinese
/// (simplified, traditional). None: the game doesn't have it.
fn of_tag(tag: &str) -> Option<u8> {
    let tag = tag.trim().split(['.', '@']).next()?.to_ascii_lowercase();
    let mut parts = tag.split(['-', '_']);
    let first = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let has = |names: &[&str]| rest.iter().any(|p| names.contains(p));
    match first {
        "en" => Some(1),
        "fr" => Some(2),
        "es" => Some(3),
        // (The script beats the country: zh-Hans-HK is simplified.)
        "zh" | "yue" if has(&["hant"]) => Some(5),
        "zh" | "yue" if has(&["hans"]) => Some(4),
        "yue" => Some(5),
        "zh" => Some(if has(&["tw", "hk", "mo"]) { 5 } else { 4 }),
        _ => None,
    }
}

/// Steam's name of a language. The game has no other: English.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn of_steam(name: &str) -> u8 {
    match name.to_ascii_lowercase().as_str() {
        "french" => 2,
        "spanish" | "latam" => 3,
        "schinese" => 4,
        "tchinese" => 5,
        _ => 1,
    }
}

/// The first language of the list that the game has, with its tag.
fn first<'a>(list: &'a [String]) -> Option<(u8, &'a str)> {
    list.iter().find_map(|t| Some((of_tag(t)?, t.as_str())))
}

/// What "Default" gives, and where it is from (for the log). English when
/// nothing can be read or nothing fits.
pub fn default_language() -> (u8, String) {
    if let Ok(v) = std::env::var("REVS_SYSTEM_LANGS") {
        return describe(&v.split(',').map(str::to_string).collect::<Vec<_>>(), "REVS_SYSTEM_LANGS");
    }
    #[cfg(target_os = "linux")]
    if let Some(name) = steam_language() {
        return (of_steam(&name), format!("{name}, from Steam"));
    }
    let (list, from) = system();
    describe(&list, from)
}

fn describe(list: &[String], from: &str) -> (u8, String) {
    match first(list) {
        Some((l, tag)) => (l, format!("{tag}, from {from}")),
        None if list.is_empty() => (1, format!("no language from {from}")),
        None => (1, format!("none of {}, from {from}", list.join(", "))),
    }
}

#[cfg(windows)]
fn system() -> (Vec<String>, &'static str) {
    extern "system" {
        fn GetUserPreferredUILanguages(flags: u32, count: *mut u32, buffer: *mut u16, len: *mut u32) -> i32;
    }
    /// Names ("zh-Hant-TW"), not numbers.
    const MUI_LANGUAGE_NAME: u32 = 8;
    let (mut count, mut len) = (0u32, 0u32);
    let mut buf: Vec<u16> = Vec::new();
    // SAFETY: first asked for the length only, then with room for it.
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, std::ptr::null_mut(), &mut len) != 0 && len > 0 {
            buf = vec![0; len as usize];
            if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buf.as_mut_ptr(), &mut len) == 0 {
                buf.clear();
            }
        }
    }
    // Names with a 0 after each, and one more at the end.
    (buf.split(|&u| u == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect(), "Windows")
}

#[cfg(target_os = "macos")]
fn system() -> (Vec<String>, &'static str) {
    use std::ffi::{c_char, c_void, CStr};
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFLocaleCopyPreferredLanguages() -> *const c_void;
        fn CFArrayGetCount(array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
        fn CFStringGetCString(s: *const c_void, buffer: *mut c_char, size: isize, encoding: u32) -> u8;
        fn CFRelease(o: *const c_void);
    }
    const UTF8: u32 = 0x0800_0100;
    let mut list = Vec::new();
    // SAFETY: a new array of strings, released here; the strings are its own.
    unsafe {
        let array = CFLocaleCopyPreferredLanguages();
        if !array.is_null() {
            for i in 0..CFArrayGetCount(array) {
                let mut buf: [c_char; 128] = [0; 128];
                let s = CFArrayGetValueAtIndex(array, i);
                if !s.is_null() && CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) != 0 {
                    list.push(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned());
                }
            }
            CFRelease(array);
        }
    }
    (list, "macOS")
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system() -> (Vec<String>, &'static str) {
    (locale_list(|n| std::env::var(n).ok()), "the environment")
}

/// The languages the environment of a Unix program names. `C` and `POSIX`
/// say nothing about the player's language: passed over.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn locale_list(var: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let real = |v: &str| {
        let name = v.trim().split(['.', '@']).next().unwrap_or("");
        !name.is_empty() && !name.eq_ignore_ascii_case("c") && !name.eq_ignore_ascii_case("posix")
    };
    let list: Vec<String> = var("LANGUAGE").unwrap_or_default().split(':').filter(|v| real(v)).map(str::to_string).collect();
    if !list.is_empty() {
        return list;
    }
    ["HOST_LC_ALL", "LC_ALL", "LC_MESSAGES", "LANG"].into_iter().filter_map(var).find(|v| real(v)).into_iter().collect()
}

/// Steam's language in the Deck's Game Mode. None anywhere else, or if it
/// can't be read.
#[cfg(target_os = "linux")]
fn steam_language() -> Option<String> {
    if !game_mode(|n| std::env::var(n).ok()) {
        return None;
    }
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    [".steam/registry.vdf", ".local/share/Steam/registry.vdf"]
        .iter()
        .find_map(|f| steam_language_in(&String::from_utf8_lossy(&std::fs::read(home.join(f)).ok()?)))
}

/// The game runs in Steam's Gaming Mode, which always fills the screen.
/// REVS_GAMING_MODE=1 says so (tests).
pub fn gaming_mode() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("REVS_GAMING_MODE").is_ok_and(|v| v == "1") || cfg!(target_os = "linux") && game_mode(|n| std::env::var(n).ok()))
}

/// Steam's full-screen session: its desktop is gamescope, or Steam says so.
fn game_mode(var: impl Fn(&str) -> Option<String>) -> bool {
    var("XDG_CURRENT_DESKTOP").is_some_and(|d| d.eq_ignore_ascii_case("gamescope")) || var("SteamGamepadUI").is_some_and(|v| v == "1")
}

/// `Registry/HKCU/Software/Valve/Steam/language` in Steam's `registry.vdf`:
/// quoted words, one key and value a line, `{` `}` around a key's own.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn steam_language_in(text: &str) -> Option<String> {
    const AT: [&str; 5] = ["registry", "hkcu", "software", "valve", "steam"];
    let (mut path, mut last): (Vec<String>, String) = (Vec::new(), String::new());
    for line in text.lines() {
        let line = line.trim();
        match line {
            "{" => path.push(std::mem::take(&mut last)),
            "}" => {
                path.pop();
            }
            _ => {
                let mut words = line.split('"').skip(1).step_by(2);
                let key = words.next().unwrap_or("").to_ascii_lowercase();
                match words.next() {
                    Some(value) if key == "language" && path == AT => return Some(value.to_string()).filter(|v| !v.is_empty()),
                    _ => last = key,
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(s: &str) -> Vec<String> {
        s.split(',').map(str::to_string).collect()
    }

    #[test]
    fn tags_of_each_system() {
        for (tag, want) in [
            ("en-US", Some(1)),
            ("en", Some(1)),
            ("en_GB.UTF-8", Some(1)),
            ("fr-CA", Some(2)),
            ("fr_FR@euro", Some(2)),
            ("FR-fr", Some(2)),
            ("es-419", Some(3)),
            ("es_MX.UTF-8", Some(3)),
            ("zh-Hans-CN", Some(4)),
            ("zh-Hans-HK", Some(4)),
            ("zh-SG", Some(4)),
            ("zh_MY.UTF-8", Some(4)),
            ("zh-CN", Some(4)),
            ("zh", Some(4)),
            ("zh-Hant-HK", Some(5)),
            ("zh-Hant-TW", Some(5)),
            ("zh-Hant-CN", Some(5)),
            ("zh_TW.UTF-8", Some(5)),
            ("zh-HK", Some(5)),
            ("zh-MO", Some(5)),
            ("yue", Some(5)),
            ("yue-HK", Some(5)),
            ("yue-Hans-CN", Some(4)),
            ("de-DE", None),
            ("ja", None),
            ("est", None),
            ("C", None),
            ("C.UTF-8", None),
            ("POSIX", None),
            ("", None),
        ] {
            assert_eq!(of_tag(tag), want, "{tag:?}");
        }
    }

    #[test]
    fn the_first_language_the_game_has() {
        assert_eq!(first(&list("de-DE,fr-FR")), Some((2, "fr-FR")));
        assert_eq!(first(&list("zh-Hant-HK,en-US")), Some((5, "zh-Hant-HK")));
        assert_eq!(first(&list("de-DE,ja-JP")), None);
        assert_eq!(describe(&list("de-DE,ja-JP"), "Windows").0, 1);
        assert_eq!(describe(&[], "Windows").0, 1);
        assert_eq!(describe(&list("zh-Hans-CN,en-US"), "Windows"), (4, "zh-Hans-CN, from Windows".into()));
    }

    #[test]
    fn the_environment() {
        let env = |vars: &'static [(&'static str, &'static str)]| move |n: &str| vars.iter().find(|v| v.0 == n).map(|v| v.1.to_string());
        assert_eq!(locale_list(env(&[("LANGUAGE", "de:fr"), ("LANG", "es_ES.UTF-8")])), ["de", "fr"]);
        assert_eq!(locale_list(env(&[("LANG", "zh_TW.UTF-8")])), ["zh_TW.UTF-8"]);
        assert_eq!(locale_list(env(&[("LC_ALL", "fr_FR.UTF-8"), ("LC_MESSAGES", "es_ES"), ("LANG", "en_US")])), ["fr_FR.UTF-8"]);
        assert_eq!(locale_list(env(&[("LC_MESSAGES", "es_ES"), ("LANG", "en_US")])), ["es_ES"]);
        // Steam: LC_ALL=C, the real one in HOST_LC_ALL.
        assert_eq!(locale_list(env(&[("LC_ALL", "C"), ("HOST_LC_ALL", "zh_CN.UTF-8"), ("LANG", "en_US.UTF-8")])), ["zh_CN.UTF-8"]);
        assert_eq!(locale_list(env(&[("LC_ALL", "C"), ("HOST_LC_ALL", ""), ("LANG", "fr_FR.UTF-8")])), ["fr_FR.UTF-8"]);
        assert_eq!(locale_list(env(&[("LANGUAGE", ""), ("LANG", "C.UTF-8")])), Vec::<String>::new());
        assert_eq!(locale_list(env(&[])), Vec::<String>::new());
        assert!(game_mode(env(&[("XDG_CURRENT_DESKTOP", "gamescope")])));
        assert!(game_mode(env(&[("SteamGamepadUI", "1")])));
        assert!(!game_mode(env(&[("XDG_CURRENT_DESKTOP", "KDE"), ("SteamDeck", "1")])));
    }

    #[test]
    fn steam() {
        for (name, want) in [("schinese", 4), ("tchinese", 5), ("french", 2), ("spanish", 3), ("latam", 3), ("english", 1), ("german", 1)] {
            assert_eq!(of_steam(name), want, "{name}");
        }
        let vdf = |s: &str| {
            format!(
                "\"Registry\"\n{{\n\t\"HKLM\"\n\t{{\n\t\t\"Software\"\n\t\t{{\n\t\t\t\"Valve\"\n\t\t\t{{\n\t\t\t\t\"Steam\"\n\t\t\t\t{{\n\t\t\t\t\t\"language\"\t\t\"english\"\n\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n\
                 \t\"HKCU\"\n\t{{\n\t\t\"Software\"\n\t\t{{\n\t\t\t\"Valve\"\n\t\t\t{{\n\t\t\t\t\"Steam\"\n\t\t\t\t{{\n\t\t\t\t\t\"Apps\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"42\"\n\t\t\t\t\t\t{{\n\t\t\t\t\t\t\t\"language\"\t\t\"german\"\n\t\t\t\t\t\t}}\n\t\t\t\t\t}}\n{s}\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n"
            )
        };
        assert_eq!(steam_language_in(&vdf("\t\t\t\t\t\"language\"\t\t\"tchinese\"\n")).as_deref(), Some("tchinese"));
        assert_eq!(steam_language_in(&vdf("")), None);
        assert_eq!(steam_language_in(&vdf("\t\t\t\t\t\"language\"\t\t\"\"\n")), None);
        assert_eq!(steam_language_in("not such a file"), None);
        assert_eq!(steam_language_in(""), None);
    }
}
