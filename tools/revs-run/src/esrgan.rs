//! Real-ESRGAN upscaling of the game's images, part of a release's setup.
//!
//! `revs-run <build> --prepare-textures` (run by revs-prepare after linking):
//!  1. saves the game's 2D and 3D images from the .ipa to `textures/dump`
//!     (mcts.rs);
//!  2. upscales the ones tools/textures.txt lists into `textures/load`, with
//!     the Real-ESRGAN in `realesrgan/` next to the exe (or --realesrgan=
//!     <folder>): the model per kind as in tools/upscale-textures.ps1; `sharp`
//!     images are only copied (the port enlarges them when loading);
//!  3. writes `textures/upscaled.txt`, the marker the launcher checks: setup
//!     is done once it exists. Then `dump` is deleted.
//!
//! When Real-ESRGAN can't run (no Vulkan GPU, say), the marker still gets
//! written and says so: the port's own upscaler (textures.rs) enlarges the
//! 2D images at run time and the 3D ones stay as they were.
//!
//! The two 2D images made at run time (text sheets) aren't in the .ipa: the
//! first time the game uploads one, `later` upscales it in the background,
//! and it loads from the next launch on.
//!
//! Progress goes to stdout as `progress <0..1> <text>` (revs-prepare passes
//! it on to the launcher). The images are made from the user's own game and
//! stay in their game folder.

use crate::textures::Kind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub const MARKER: &str = "upscaled.txt";

/// What textures.txt says to do with an image.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Ai(&'static str, &'static str),
    Copy,
}

fn job(kind: &str) -> Option<Job> {
    Some(match kind {
        "ui" => Job::Ai("realesrgan-x4plus-anime", ""),
        "photo" | "model" => Job::Ai("realesrgan-x4plus", ""),
        "font" => Job::Ai("realesrgan-x4plus", ".font"),
        "sharp" => Job::Copy,
        _ => return None,
    })
}

/// tools/textures.txt: hash -> job (2D and 3D).
fn list() -> HashMap<u64, Job> {
    include_str!("../../textures.txt")
        .lines()
        .filter_map(|l| {
            let l = l.split('#').next()?.trim();
            let mut it = l.split_whitespace();
            let h = u64::from_str_radix(it.next()?, 16).ok()?;
            Some((h, job(it.next()?)?))
        })
        .collect()
}

/// The file name in `load/` for a dumped `<hash>_<w>x<h>[_pvrtc].png`.
fn out_name(dump_name: &str, j: Job) -> String {
    let base = dump_name.strip_suffix(".png").unwrap_or(dump_name);
    match j {
        Job::Ai(_, "") => dump_name.to_string(),
        Job::Ai(_, tag) => format!("{base}{tag}.png"),
        Job::Copy => format!("{base}.sharp.png"),
    }
}

/// Real-ESRGAN's exe: --realesrgan=<folder>, REVS_REALESRGAN, or
/// `realesrgan/` next to this exe.
pub fn tool(arg: Option<&str>) -> Option<PathBuf> {
    let dir = arg
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("REVS_REALESRGAN").map(PathBuf::from))
        .or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("realesrgan")))?;
    let exe = dir.join(if cfg!(windows) { "realesrgan-ncnn-vulkan.exe" } else { "realesrgan-ncnn-vulkan" });
    exe.is_file().then_some(exe)
}

/// One image through Real-ESRGAN (4x); written next to `out` first, then
/// moved there, so a half-written file is never loaded.
fn upscale(exe: &Path, model: &str, src: &Path, out: &Path) -> Result<(), String> {
    // It runs in its own folder (where its models are): paths from here must be absolute.
    let abs = |p: &Path| std::path::absolute(p).map_err(|e| format!("{}: {e}", p.display()));
    let (exe, src, out) = (abs(exe)?, abs(src)?, abs(out)?);
    let (exe, src, out) = (exe.as_path(), src.as_path(), out.as_path());
    let tmp = out.with_extension("part.png");
    let _ = std::fs::remove_file(&tmp);
    let mut cmd = Command::new(exe);
    cmd.arg("-i").arg(src).arg("-o").arg(&tmp).args(["-n", model, "-s", "4", "-f", "png"]);
    cmd.current_dir(exe.parent().unwrap());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let r = cmd.output().map_err(|e| format!("{}: {e}", exe.display()))?;
    if !r.status.success() || !tmp.is_file() {
        let _ = std::fs::remove_file(&tmp);
        let err = String::from_utf8_lossy(&r.stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty() && !l.contains('%')).unwrap_or("no output");
        return Err(format!("exit {:?}: {}", r.status.code(), last.trim()));
    }
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())
}

fn progress(f: f64, text: &str) {
    use std::io::Write;
    println!("progress {:.3} {text}", f.clamp(0.0, 1.0));
    let _ = std::io::stdout().flush();
}

/// `--prepare-textures`. `fs` holds the mounted .ipa.
pub fn prepare(fs: &mut crate::fs::Fs, build: &Path, tool_arg: Option<&str>) -> Result<(), String> {
    let dir = build.join("textures");
    let dump = dir.join("dump");
    let load = dir.join("load");
    let marker = dir.join(MARKER);
    let _ = std::fs::remove_file(&marker);
    std::fs::create_dir_all(&load).map_err(|e| format!("{}: {e}", load.display()))?;
    progress(0.0, "Reading the game's images");
    let n = crate::mcts::extract(fs, &dump);
    println!("textures: saved {n} images from the .ipa");
    let jobs = list();
    let mut todo: Vec<(PathBuf, PathBuf, Job)> = Vec::new();
    let mut found = HashSet::new();
    for e in std::fs::read_dir(&dump).map_err(|e| e.to_string())?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(h) = name.get(..16).and_then(|s| u64::from_str_radix(s, 16).ok()) else { continue };
        let Some(&j) = jobs.get(&h) else { continue };
        found.insert(h);
        let out = load.join(out_name(&name, j));
        if !out.is_file() {
            todo.push((e.path(), out, j));
        }
    }
    // Small ones first: a 4x of a 1024 atlas takes the longest.
    todo.sort_by_key(|(p, _, _)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
    let exe = tool(tool_arg);
    let mut broken: Option<String> = match &exe {
        Some(e) => {
            println!("textures: Real-ESRGAN {}", e.display());
            None
        }
        None => Some("Real-ESRGAN not found (realesrgan/ next to revs-run)".into()),
    };
    let (mut done, mut failed) = (0, 0);
    for (i, (src, out, j)) in todo.iter().enumerate() {
        let name = src.file_name().unwrap().to_string_lossy();
        progress(0.05 + 0.95 * i as f64 / todo.len() as f64, &format!("Upscaling the game's images ({} of {})", i + 1, todo.len()));
        let r = match (j, &exe, &broken) {
            (Job::Copy, _, _) => std::fs::copy(src, out).map(|_| ()).map_err(|e| e.to_string()),
            (Job::Ai(model, _), Some(exe), None) => upscale(exe, model, src, out),
            _ => continue,
        };
        match r {
            Ok(()) => done += 1,
            Err(e) => {
                println!("textures: {name}: {e}");
                failed += 1;
                // Nothing worked yet: Real-ESRGAN can't run here.
                if done == 0 && matches!(j, Job::Ai(..)) {
                    broken = Some(format!("Real-ESRGAN could not run ({e})"));
                }
            }
        }
    }
    let missing = jobs.len() - found.len();
    let mut text = format!(
        "# Made by revs-run {} --prepare-textures. Delete this file to have setup upscale again.\nupscaled {done}, failed {failed}, already there {}, made at run time {missing}\n",
        env!("CARGO_PKG_VERSION"),
        found.len() - todo.len()
    );
    if let Some(b) = &broken {
        text += &format!("real-esrgan: off: {b}\n");
        println!("textures: {b}: the port's own upscaler is used for the 2D images");
    }
    std::fs::write(&marker, &text).map_err(|e| format!("{}: {e}", marker.display()))?;
    let _ = std::fs::remove_dir_all(&dump);
    print!("textures: {text}");
    progress(1.0, "Images upscaled");
    Ok(())
}

/// Hashes being upscaled in the background this run.
static LATER: Mutex<Option<(PathBuf, PathBuf, HashSet<u64>)>> = Mutex::new(None);

/// At start: background upscaling is on when setup upscaled with Real-ESRGAN
/// and the tool is there.
pub fn init(build: &Path) {
    let dir = build.join("textures");
    let Ok(m) = std::fs::read_to_string(dir.join(MARKER)) else { return };
    if m.contains("real-esrgan: off") {
        return;
    }
    if let Some(exe) = tool(None) {
        *LATER.lock().unwrap() = Some((exe, dir, HashSet::new()));
    }
}

/// A listed 2D image the game uploaded with no file in `load/` (pixels RGBA):
/// upscale it in the background, for the next launch.
pub fn later(key: u64, kind: Kind, w: u32, h: u32, px: &[u8]) {
    let mut st = LATER.lock().unwrap();
    let Some((exe, dir, started)) = st.as_mut() else { return };
    let j = match kind {
        Kind::Ui => job("ui"),
        Kind::Photo => job("photo"),
        Kind::Font => job("font"),
        Kind::Sharp => job("sharp"),
    };
    let Some(j) = j else { return };
    if !started.insert(key) {
        return;
    }
    let (exe, dir) = (exe.clone(), dir.clone());
    let name = format!("{key:016x}_{w}x{h}.png");
    let png = crate::textures::png_write(w, h, px);
    std::thread::spawn(move || {
        let tmp = dir.join("dump");
        let _ = std::fs::create_dir_all(&tmp);
        let src = tmp.join(&name);
        let out = dir.join("load").join(out_name(&name, j));
        let r = std::fs::write(&src, png).map_err(|e| e.to_string()).and_then(|_| match j {
            Job::Copy => std::fs::copy(&src, &out).map(|_| ()).map_err(|e| e.to_string()),
            Job::Ai(model, _) => upscale(&exe, model, &src, &out),
        });
        let _ = std::fs::remove_file(&src);
        match r {
            Ok(()) => println!("textures: upscaled {name} for the next start"),
            Err(e) => println!("textures: {name}: {e}"),
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_and_list() {
        use super::Job;
        assert_eq!(super::out_name("00ab_64x64.png", Job::Ai("m", "")), "00ab_64x64.png");
        assert_eq!(super::out_name("00ab_64x64.png", Job::Ai("m", ".font")), "00ab_64x64.font.png");
        assert_eq!(super::out_name("00ab_64x64_pvrtc.png", Job::Copy), "00ab_64x64_pvrtc.sharp.png");
        let l = super::list();
        assert!(l.len() > 70);
        assert_eq!(l[&0x367663e40dd6ed64], Job::Ai("realesrgan-x4plus", ".font"));
    }
}
