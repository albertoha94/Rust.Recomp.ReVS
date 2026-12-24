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
//! A 2D image made at run time (the menu font) isn't in the .ipa: the
//! first time the game uploads it, `later` upscales it in the background,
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
    // Any file for an image counts, whatever its kind and ending: the player may
    // have put a picture of their own there (textures.rs goes by the hash).
    let have: HashSet<u64> = crate::textures::files(&load).into_iter().map(|(h, _)| h).collect();
    for e in std::fs::read_dir(&dump).map_err(|e| e.to_string())?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(h) = name.get(..16).and_then(|s| u64::from_str_radix(s, 16).ok()) else { continue };
        let Some(&j) = jobs.get(&h) else { continue };
        found.insert(h);
        let out = load.join(out_name(&name, j));
        if !have.contains(&h) {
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

/// One image at a time in the background: Real-ESRGAN takes over a GB of the
/// graphics card's memory, and a language's first screen uploads several.
static TURN: Mutex<()> = Mutex::new(());

/// At start: background upscaling is on when setup upscaled with Real-ESRGAN
/// and the tool is there. (In split-screen, player 1's game does it for all.)
pub fn init(build: &Path) {
    if crate::split::child().is_some() {
        return;
    }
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
        // Drawn anew each time, from the port's own letters.
        Kind::Letters => None,
    };
    let Some(j) = j else { return };
    if !started.insert(key) {
        return;
    }
    let (exe, dir) = (exe.clone(), dir.clone());
    let name = format!("{key:016x}_{w}x{h}.png");
    let png = fill_hidden(w, h, px);
    std::thread::spawn(move || {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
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

/// The game's image as a PNG for Real-ESRGAN, which enlarges colour and alpha
/// apart: see-through pixels get their neighbours' colour, or the one the game
/// left there (red in the menu font) shows as an edge around the letters.
fn fill_hidden(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let mut px = px.to_vec();
    crate::textures::bleed(w as usize, h as usize, &mut px);
    crate::textures::png_write(w, h, &px)
}

/// The menu font: made at run time, so its file comes from `later`.
pub const MENU_FONT: u64 = 0x367663e40dd6ed64;

/// 0.2.2 to 0.4.3 upscaled the menu font without `fill_hidden`: red edges.
/// `file` is the one in `load/`, `big` its pixels, `px` the game's own. If it
/// looks like such a file, upscale the old way again in the background, and
/// only when that gives this very file (so it isn't the player's own picture)
/// put a clean one in its place, for the next launch.
pub fn redo_red_font(file: &Path, w: u32, h: u32, px: &[u8], (w2, h2, big): (u32, u32, &[u8])) {
    let mut st = LATER.lock().unwrap();
    let Some((exe, dir, started)) = st.as_mut() else { return };
    let name = format!("{MENU_FONT:016x}_{w}x{h}.png");
    let Some(j @ Job::Ai(model, _)) = job("font") else { return };
    let ours = file.file_name().is_some_and(|f| f.to_string_lossy() == out_name(&name, j));
    if !ours || (w2, h2) != (4 * w, 4 * h) || !hidden_colour_shows(w, h, px, big) || !started.insert(MENU_FONT) {
        return;
    }
    let (exe, tmp, file, px) = (exe.clone(), dir.join("dump"), file.to_path_buf(), px.to_vec());
    std::thread::spawn(move || {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let _ = std::fs::create_dir_all(&tmp);
        let (src, old) = (tmp.join(&name), tmp.join("old.png"));
        let read = |p: &Path| std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| crate::textures::png_read(&b));
        let r = (|| {
            std::fs::write(&src, crate::textures::png_write(w, h, &px)).map_err(|e| e.to_string())?;
            upscale(&exe, model, &src, &old)?;
            if !same_picture(&read(&old)?, &read(&file)?) {
                return Ok(false);
            }
            std::fs::write(&src, fill_hidden(w, h, &px)).map_err(|e| e.to_string())?;
            upscale(&exe, model, &src, &file).map(|_| true)
        })();
        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_file(&old);
        match r {
            Ok(true) => println!("textures: {name} had red edges, upscaled again for the next start"),
            Ok(false) => println!("textures: {name}: not the file the port made, left as it is"),
            Err(e) => println!("textures: {name}: {e}"),
        }
    });
}

/// Whether the colour the game left under see-through pixels shows in the 4x
/// image `big`: there it still is, and its faint edge pixels are far from the
/// colour of the visible pixels next to them.
fn hidden_colour_shows(w: u32, h: u32, px: &[u8], big: &[u8]) -> bool {
    let mut filled = px.to_vec();
    crate::textures::bleed(w as usize, h as usize, &mut filled);
    // Summed differences: hidden pixels to the game's, edge pixels to the filled image.
    let (mut hidden, mut edge) = (([0i64; 3], 0i64), ([0i64; 3], 0i64));
    for (i, p) in big.chunks(4).enumerate() {
        let (x, y) = (i as u32 % (4 * w) / 4, i as u32 / (4 * w) / 4);
        let k = 4 * (y * w + x) as usize;
        let (sum, own) = match p[3] {
            0 if px[k + 3] == 0 => (&mut hidden, px),
            1..=59 => (&mut edge, &filled[..]),
            _ => continue,
        };
        for c in 0..3 {
            sum.0[c] += (p[c] as i64 - own[k + c] as i64).abs();
        }
        sum.1 += 1;
    }
    let worst = |s: ([i64; 3], i64)| s.0.iter().max().unwrap() / s.1.max(1);
    hidden.1 > 0 && edge.1 > 0 && worst(hidden) < 40 && worst(edge) > 60
}

/// The same image but for the last digits another graphics card or driver
/// rounds differently.
fn same_picture(a: &(u32, u32, Vec<u8>), b: &(u32, u32, Vec<u8>)) -> bool {
    (a.0, a.1) == (b.0, b.1) && a.2.iter().zip(&b.2).all(|(x, y)| x.abs_diff(*y) <= 8)
}

#[cfg(test)]
mod tests {
    use super::{fill_hidden, hidden_colour_shows, same_picture};

    /// A white 2 px stroke with soft sides on see-through pure red, as in the
    /// game's menu font.
    fn stroke() -> (u32, u32, Vec<u8>) {
        let (w, h) = (24u32, 8u32);
        let px = (0..w * h).flat_map(|i| match i % w {
            11 | 12 => [255, 255, 255, 255],
            10 | 13 => [255, 255, 255, 90],
            _ => [255, 0, 0, 0],
        });
        (w, h, px.collect())
    }

    /// 4x, colour and alpha apart (bilinear), as Real-ESRGAN's program does.
    fn enlarge(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
        let at = |x: i32, y: i32, c: usize| px[4 * (y.clamp(0, h as i32 - 1) * w as i32 + x.clamp(0, w as i32 - 1)) as usize + c] as f32;
        let mut out = Vec::new();
        for y in 0..4 * h {
            for x in 0..4 * w {
                let (fx, fy) = ((x as f32 + 0.5) / 4.0 - 0.5, (y as f32 + 0.5) / 4.0 - 0.5);
                let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
                let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                for c in 0..4 {
                    let row = |y: i32| at(x0, y, c) * (1.0 - tx) + at(x0 + 1, y, c) * tx;
                    out.push((row(y0) * (1.0 - ty) + row(y0 + 1) * ty).round() as u8);
                }
            }
        }
        out
    }

    #[test]
    fn edges_keep_the_letters_colour() {
        let (w, h, px) = stroke();
        let (_, _, fed) = crate::textures::png_read(&fill_hidden(w, h, &px)).unwrap();
        // The shape is untouched, and every edge pixel of the 4x is white.
        assert!(fed.chunks(4).zip(px.chunks(4)).all(|(a, b)| a[3] == b[3]));
        let clean = enlarge(w, h, &fed);
        assert!(clean.chunks(4).all(|p| p[3] == 0 || p[..3] == [255, 255, 255]));
        assert!(!hidden_colour_shows(w, h, &px, &clean));
        // The old way: red edges, found as such.
        let red = enlarge(w, h, &px);
        assert!(red.chunks(4).any(|p| p[3] > 0 && p[1] < 128));
        assert!(hidden_colour_shows(w, h, &px, &red));
        // A player's own red-edged font on black isn't taken for it.
        let own: Vec<u8> = red.chunks(4).flat_map(|p| if p[3] == 0 { [0, 0, 0, 0] } else { [p[0], p[1], p[2], p[3]] }).collect();
        assert!(!hidden_colour_shows(w, h, &px, &own));
    }

    #[test]
    fn same_picture_allows_rounding_only() {
        let a = (1, 1, vec![200, 100, 50, 255]);
        assert!(same_picture(&a, &(1, 1, vec![198, 103, 50, 255])));
        assert!(!same_picture(&a, &(1, 1, vec![200, 100, 90, 255])));
        assert!(!same_picture(&a, &(2, 1, vec![200, 100, 50, 255, 0, 0, 0, 0])));
    }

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
