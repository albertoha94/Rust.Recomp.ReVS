//! Which .ipa setup uses when `--ipa` wasn't given: a file dropped on the
//! program, the copy an earlier setup kept, or one the player put in the game
//! folder or next to the programs, whatever its name. Only reads: the player's
//! files are never changed, renamed or deleted.

use revs_analyze::ipa::SUPPORTED_VERSION;
use std::path::{Path, PathBuf};

/// Is this the game the port needs? (`revs_analyze::ipa::check_game`; its own in tests.)
pub type Check<'a> = &'a dyn Fn(&Path) -> Result<(), String>;

#[derive(Debug, PartialEq)]
pub struct Found {
    /// The file to copy to game.ipa; None: the kept game.ipa is used.
    pub ipa: Option<PathBuf>,
    /// For the player: which file is used, and why others aren't.
    pub notes: Vec<String>,
}

/// `dropped`: the arguments that aren't options.
pub fn find(out: &Path, exe_dir: &Path, dropped: &[PathBuf], check: Check) -> Result<Found, String> {
    if !dropped.is_empty() {
        let (good, notes) = first_good(dropped, check);
        return match good {
            Some(ipa) => Ok(Found { ipa: Some(ipa), notes }),
            None => Err(format!("this file can't be used:\n{}\n\n{}", notes.join("\n"), how(out, exe_dir))),
        };
    }

    let kept = out.join("game.ipa");
    let kept_error = if kept.is_file() { check(&kept).err() } else { None };
    if kept.is_file() && kept_error.is_none() {
        return Ok(Found { ipa: None, notes: vec![format!("using {}", shown(&kept))] });
    }

    // By real path: Windows also finds a "Game.ipa" as game.ipa.
    let kept_real = std::fs::canonicalize(&kept).ok();
    let files: Vec<PathBuf> = ipas(out, exe_dir).into_iter().filter(|p| kept_real.is_none() || std::fs::canonicalize(p).ok() != kept_real).collect();
    let (good, mut notes) = first_good(&files, check);
    if let Some(e) = kept_error {
        // Setup's copy is always called game.ipa, so another file can only be
        // used in its place. It may be the player's own, so they move it.
        return Err(match good {
            Some(ipa) => format!(
                "{} is in the way:\n  {e}\n\n{} is the right file. Move that game.ipa to another folder (or delete it), then start revs-prepare again.",
                shown(&kept),
                shown(&ipa)
            ),
            None => {
                notes.insert(0, format!("  {}\n    {e}", shown(&kept)));
                format!("{}\nMove the game.ipa that is there now to another folder first.", refused(&notes, out, exe_dir))
            }
        });
    }
    match good {
        Some(ipa) => Ok(Found { ipa: Some(ipa), notes }),
        None if notes.is_empty() => Err(format!("your copy of the game (.ipa) wasn't found.\n\n{}", how(out, exe_dir))),
        None => Err(refused(&notes, out, exe_dir)),
    }
}

fn refused(notes: &[String], out: &Path, exe_dir: &Path) -> String {
    format!("the right copy of the game wasn't found. These can't be used:\n{}\n\n{}", notes.join("\n"), how(out, exe_dir))
}

/// The first file that passes, and what to say: the refused ones before it, then its name.
fn first_good(files: &[PathBuf], check: Check) -> (Option<PathBuf>, Vec<String>) {
    let mut notes = Vec::new();
    for f in files {
        let r = if f.is_dir() {
            Err("this is a folder: the .ipa file itself is needed".to_string())
        } else if !f.is_file() {
            Err("not found".to_string())
        } else {
            check(f)
        };
        match r {
            Ok(()) => {
                if !notes.is_empty() {
                    notes.insert(0, "These can't be used:".to_string());
                }
                notes.push(format!("using {}", shown(f)));
                return (Some(f.clone()), notes);
            }
            Err(e) => notes.push(format!("  {}\n    {e}", shown(f))),
        }
    }
    (None, notes)
}

/// The .ipa files in the game folder, then those next to the programs, by name.
fn ipas(out: &Path, exe_dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = Vec::new();
    let same = std::fs::canonicalize(exe_dir).is_ok_and(|d| d == out);
    for dir in [Some(out), (!same).then_some(exe_dir)].into_iter().flatten() {
        let mut here: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        here.retain(|p| {
            p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ipa"))
                // macOS's "._name" companions on other systems' disks.
                && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"))
                && p.is_file()
        });
        here.sort();
        all.extend(here);
    }
    all
}

/// What the player has to do, with the file's name and the folder.
fn how(out: &Path, exe_dir: &Path) -> String {
    let exe = |n: &str| exe_dir.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
    if !exe("revs-analyze").is_file() {
        // Started from inside the zip, or moved away from the release.
        return format!("The release's other files aren't next to this program ({}): unzip the whole release into a folder first.", shown(exe_dir));
    }
    format!(
        "Put your own copy of the game, version {SUPPORTED_VERSION}, unedited:\n  \
         Resident_Evil_Mercenaries_VS._{SUPPORTED_VERSION}_ios_4.2.ipa\n\
         in this folder:\n  {}\n\
         then start revs-prepare again. Another file name is fine if it ends in .ipa.",
        shown(out)
    )
}

/// A path as the player knows it (Windows' `\\?\` prefix left out).
pub fn shown(p: &Path) -> String {
    let s = p.display().to_string();
    match s.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => s.strip_prefix(r"\\?\").unwrap_or(&s).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A release folder: programs in it, `game` inside. The file's contents say what it is.
    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("revs-find-{}-{name} ñ 日本", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("game")).unwrap();
            let d = std::fs::canonicalize(d).unwrap();
            std::fs::write(d.join(format!("revs-analyze{}", std::env::consts::EXE_SUFFIX)), "").unwrap();
            Dir(d)
        }
        fn put(&self, rel: &str, what: &str) -> PathBuf {
            let p = self.0.join(rel);
            std::fs::write(&p, what).unwrap();
            p
        }
        fn find(&self, dropped: &[PathBuf]) -> Result<Found, String> {
            find(&self.0.join("game"), &self.0, dropped, &|p| match std::fs::read_to_string(p).unwrap().as_str() {
                "good" => Ok(()),
                other => Err(format!("is {other}")),
            })
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn any_name_in_the_game_folder_or_next_to_the_programs() {
        let d = Dir::new("name");
        let next_to = d.put("Mi juego ñ.IPA", "good");
        assert_eq!(d.find(&[]).unwrap().ipa, Some(next_to));
        let inside = d.put("game/Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa", "good");
        let f = d.find(&[]).unwrap();
        assert!(f.notes.len() == 1 && f.notes[0].contains("1.10.10"), "{:?}", f.notes);
        assert_eq!(f.ipa, Some(d.0.join("game").join(inside.file_name().unwrap())));
    }

    #[test]
    fn the_right_one_of_several() {
        let d = Dir::new("several");
        d.put("a.ipa", "RE4");
        let good = d.put("b.ipa", "good");
        let f = d.find(&[]).unwrap();
        assert_eq!(f.ipa, Some(good));
        assert!(f.notes[1].contains("a.ipa") && f.notes[1].contains("is RE4") && f.notes[2].starts_with("using "), "{:?}", f.notes);
    }

    #[test]
    fn only_wrong_ones_say_why() {
        let d = Dir::new("wrong");
        d.put("a.ipa", "RE4");
        d.put("b.ipa", "1.10.20");
        d.put("c.zip", "good");
        std::fs::create_dir(d.0.join("folder.ipa")).unwrap();
        let e = d.find(&[]).unwrap_err();
        assert!(e.contains("is RE4") && e.contains("is 1.10.20") && e.contains("Put your own copy"), "{e}");
        assert!(!e.contains("folder.ipa") && !e.contains("c.zip"), "{e}");
    }

    #[test]
    fn nothing_says_what_to_do() {
        let d = Dir::new("nothing");
        let e = d.find(&[]).unwrap_err();
        assert!(e.contains(&shown(&d.0.join("game"))) && e.contains("Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa"), "{e}");
        assert!(!e.contains(r"\\?\"), "{e}");
        // Only revs-prepare taken out of the zip.
        std::fs::remove_file(d.0.join(format!("revs-analyze{}", std::env::consts::EXE_SUFFIX))).unwrap();
        assert!(d.find(&[]).unwrap_err().contains("unzip the whole release"));
    }

    #[test]
    fn the_kept_copy_comes_first() {
        let d = Dir::new("kept");
        d.put("other.ipa", "good");
        d.put("game/game.ipa", "good");
        assert_eq!(d.find(&[]).unwrap().ipa, None);
    }

    #[test]
    fn a_wrong_kept_copy_is_never_overwritten() {
        let d = Dir::new("keptwrong");
        let kept = d.put("game/game.ipa", "RE4");
        let e = d.find(&[]).unwrap_err();
        assert!(e.contains("is RE4") && e.contains("Put your own copy") && e.contains("Move the game.ipa"), "{e}");
        d.put("other.ipa", "good");
        let e = d.find(&[]).unwrap_err();
        assert!(e.contains("in the way") && e.contains("other.ipa is the right file"), "{e}");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "RE4");
    }

    #[test]
    fn a_dropped_file_wins_and_a_wrong_one_is_refused() {
        let d = Dir::new("dropped");
        d.put("game/game.ipa", "good");
        let mine = d.put("mine.ipa", "good");
        let wrong = d.put("wrong.ipa", "RE4");
        assert_eq!(d.find(&[mine.clone()]).unwrap().ipa, Some(mine.clone()));
        assert_eq!(d.find(&[wrong.clone(), mine.clone()]).unwrap().ipa, Some(mine));
        assert!(d.find(&[wrong]).unwrap_err().contains("is RE4"));
        assert!(d.find(&[d.0.join("none.ipa")]).unwrap_err().contains("not found"));
        assert!(d.find(&[d.0.join("game")]).unwrap_err().contains("folder"));
    }
}
