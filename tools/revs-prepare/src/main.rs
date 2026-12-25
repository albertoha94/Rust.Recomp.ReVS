//! Setup step of a release (RecompLauncher's "prepare", or run by hand): builds
//! the game on the player's PC from their own .ipa. A release holds no game
//! code; this makes it, and it never leaves that PC.
//!
//!   revs-prepare [--ipa=<game.ipa>] [--out=<folder>] [--jobs=N] [--cc=<compiler>]
//!   revs-prepare <game.ipa>      (a file dropped on the program: the same as --ipa)
//!
//! Without either (find.rs): the copy kept in --out, else the first .ipa in
//! --out or next to this exe that is the supported game, whatever its name.
//!
//! Next to this exe, the release has revs-analyze(.exe), dylibs/ (touchHLE's
//! open-source ARM libraries), runtime/ (rc_runtime.c, rc_cpu.h) and, on
//! Windows, clang/ (a trimmed llvm-mingw). Into --out (default: game/ next to
//! this exe) it writes:
//!   game.ipa                 a copy of the player's .ipa (the game reads its files at run time)
//!   dylibs/, lib/, recomp/   the libraries, function maps and images.json (paths relative to --out)
//!   rc_game.dll              the recompiled game (librc_game.so on Linux), loaded by revs-run
//!   rc_game.version          which revs-prepare built it (a rerun of the same release keeps it)
//!   textures/load/           the game's images upscaled with Real-ESRGAN (realesrgan/ next to
//!                            this exe), by `revs-run --prepare-textures`
//!   textures/upscaled.txt    written last: setup is finished when it exists
//! The generated C and object files are deleted at the end.
//!
//! Progress goes to stdout as `progress <0..1> <text>` lines (the launcher shows
//! them); everything else also goes to <out>/prepare.log. Exit code 0 = done.
//! Double-clicked, it waits for Enter at the end (revs_analyze::console).

mod find;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const LIBS: [(&str, &str, Option<&str>); 3] = [
    ("libgcc_s.1.dylib", "libgcc", Some("0x700000")),
    ("libstdc++.6.0.9.dylib", "libstdc++", Some("0x800000")),
    ("libsqlite3.dylib", "libsqlite3", None),
];
const DLL: &str = if cfg!(windows) {
    "rc_game.dll"
} else if cfg!(target_os = "macos") {
    "librc_game.dylib"
} else {
    "librc_game.so"
};

/// What rc_game.version says after a setup with this program. `--build-id`
/// prints it (tools/release/unix/launcher.sh compares them).
const BUILD: &str = concat!("revs-prepare ", env!("CARGO_PKG_VERSION"));

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn log(s: &str) {
    if let Some(f) = LOG.lock().unwrap().as_mut() {
        let _ = writeln!(f, "{s}");
    }
}

fn say(s: &str) {
    println!("{s}");
    let _ = std::io::stdout().flush();
    log(s);
}

fn progress(f: f64, text: &str) {
    say(&format!("progress {:.3} {text}", f.clamp(0.0, 1.0)));
}

fn main() {
    // Not `args()`: that stops at a file name that isn't valid Unicode.
    let os_args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let args: Vec<String> = os_args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let files: Vec<PathBuf> = os_args.iter().zip(&args).filter(|(_, a)| !a.is_empty() && !a.starts_with('-')).map(|(a, _)| PathBuf::from(a)).collect();
    let result = run(&args, &files);
    if let Err(e) = &result {
        eprintln!("setup failed: {e}");
        log(&format!("setup failed: {e}"));
    }
    revs_analyze::console::hold_window(&args);
    if result.is_err() {
        std::process::exit(1);
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().find_map(|a| a.strip_prefix(&format!("--{name}=")).map(str::to_string))
}

/// `files`: the arguments that aren't options (a dropped .ipa).
fn run(args: &[String], files: &[PathBuf]) -> Result<(), String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("usage: revs-prepare [--ipa=<game.ipa>] [--out=<folder>] [--jobs=N] [--cc=<compiler>]");
        println!("Without --ipa: a file dropped on it, or the .ipa in the game folder or next to this program.");
        return Ok(());
    }
    if args.iter().any(|a| a == "--build-id") {
        println!("{BUILD}");
        return Ok(());
    }
    let exe_dir = std::env::current_exe().map_err(|e| e.to_string())?.parent().unwrap().to_path_buf();
    let out = arg(args, "out").map(PathBuf::from).unwrap_or_else(|| exe_dir.join("game"));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let out = std::fs::canonicalize(&out).map_err(|e| e.to_string())?;
    *LOG.lock().unwrap() = std::fs::File::create(out.join("prepare.log")).ok();
    log(&format!("revs-prepare {} {}", env!("CARGO_PKG_VERSION"), args.join(" ")));

    // Before anything is taken away: with no file to use, what is set up stays.
    let given = arg(args, "ipa").filter(|s| !s.is_empty()).map(PathBuf::from);
    let by_hand = given.is_none();
    let ipa = match given {
        Some(ipa) => Some(ipa),
        None => {
            let found = find::find(&out, &exe_dir, files, &revs_analyze::ipa::check_game)?;
            found.notes.iter().for_each(|n| say(n));
            found.ipa
        }
    };

    // The setup is finished only when the library and the upscaled images
    // exist: take the old markers away first. A library this same release
    // built from the same .ipa is kept (only the images are left to do).
    let dll = out.join(DLL);
    let marker = out.join("textures").join("upscaled.txt");
    let stamp = out.join("rc_game.version");
    let keep = ipa.as_ref().is_none_or(|ipa| same_file(ipa, &out.join("game.ipa")))
        && dll.is_file()
        && out.join("recomp/images.json").is_file()
        && std::fs::read_to_string(&stamp).is_ok_and(|s| s.trim() == BUILD);
    // What can stop setup at once is looked at before anything is taken away:
    // a wrong .ipa over a finished setup must leave the game playable.
    let cc = if keep {
        PathBuf::new()
    } else {
        progress(0.0, "Checking your copy of the game");
        if let Some(ipa) = &ipa {
            check_copy(ipa)?;
        }
        compiler(args, &exe_dir)?
    };
    let _ = std::fs::remove_file(&marker);
    if keep {
        say(&format!("{} was built by this release: keeping it", find::shown(&dll)));
        copy_libs(&exe_dir, &out, true)?;
    } else {
        let _ = std::fs::remove_file(&stamp);
        let _ = std::fs::remove_file(&dll);
        build(args, ipa.as_deref(), &cc, &exe_dir, &out, &dll)?;
        std::fs::write(&stamp, BUILD).map_err(|e| e.to_string())?;
    }

    // 7. The game's images, upscaled (revs-run from the same release).
    let run = exe_dir.join(if cfg!(windows) { "revs-run.exe" } else { "revs-run" });
    progress(0.82, "Upscaling the game's images");
    textures(&run, &out)?;
    if !marker.is_file() {
        return Err(format!("{} wasn't written", marker.display()));
    }
    // Setup is finished without Real-ESRGAN too, but the player should know.
    if let Some(why) = std::fs::read_to_string(&marker).ok().as_deref().and_then(no_ai) {
        say(&format!("note: the images weren't upscaled with AI: {why}. The port enlarges them itself while you play."));
        say(&format!("To try again, delete {} and run setup again.", find::shown(&marker)));
    }
    progress(1.0, "Done");
    say(&format!("set up: {}", find::shown(&dll)));
    if by_hand {
        let default = std::fs::canonicalize(exe_dir.join("game")).is_ok_and(|g| g == out);
        let folder = if default { String::new() } else { format!(" \"{}\"", find::shown(&out)) };
        say(&format!("Start the game with {}{folder}", run.file_name().unwrap().to_string_lossy()));
    }
    Ok(())
}

/// Steps 1-6: the player's copy, the libraries, mapping, recompiling,
/// compiling and linking `dll`. `ipa`: the file to copy to game.ipa; None: the
/// copy already there. Both are checked before (find.rs, `check_copy`).
fn build(args: &[String], ipa: Option<&Path>, cc: &Path, exe_dir: &Path, out: &Path, dll: &Path) -> Result<(), String> {
    // 1. The player's copy.
    let kept = out.join("game.ipa");
    if let Some(ipa) = ipa {
        if std::fs::canonicalize(ipa).ok() != std::fs::canonicalize(&kept).ok() {
            // Through another name: a copy that stops halfway (full disk,
            // window closed) never looks like a game.ipa.
            let tmp = out.join("game.ipa.tmp");
            let mut copied = std::fs::copy(ipa, &tmp);
            if copied.is_ok() && std::fs::rename(&tmp, &kept).is_err() {
                // Such as a virus scanner still reading the new file.
                copied = std::fs::copy(ipa, &kept);
            }
            let _ = std::fs::remove_file(&tmp);
            copied.map_err(|e| format!("copying {}: {e}", ipa.display()))?;
        }
    }

    // 2. touchHLE's libraries, copied next to it so the folder stands on its own.
    copy_libs(exe_dir, out, false)?;

    // 3. Map and recompile (revs-analyze, from the same release).
    let analyze = exe_dir.join(if cfg!(windows) { "revs-analyze.exe" } else { "revs-analyze" });
    progress(0.02, "Mapping the game's code");
    tool(&analyze, &["functions".into(), "game.ipa".into(), ".".into()], out)?;
    for (k, (file, dir, base)) in LIBS.iter().enumerate() {
        progress(0.06 + 0.02 * k as f64, &format!("Mapping {file}"));
        let mut a = vec!["functions".into(), format!("dylibs/{file}"), format!("lib/{dir}")];
        if let Some(b) = base {
            a.push(format!("--base={b}"));
        }
        tool(&analyze, &a, out)?;
    }
    progress(0.12, "Recompiling the game to C");
    let mut a: Vec<String> = vec!["recompile".into(), "game.ipa".into(), ".".into(), "all".into()];
    a.extend(LIBS.iter().map(|(_, dir, _)| format!("--lib=lib/{dir}")));
    tool(&analyze, &a, out)?;
    relative_images(out)?;

    // 4. Compile the C into the game library.
    let recomp = out.join("recomp");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&recomp)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "c"))
        .collect();
    files.sort();
    let runtime = exe_dir.join("runtime");
    files.push(runtime.join("rc_runtime.c"));
    let obj = out.join("obj");
    let _ = std::fs::remove_dir_all(&obj);
    std::fs::create_dir_all(&obj).map_err(|e| e.to_string())?;
    let jobs: usize = arg(args, "jobs")
        .and_then(|j| j.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8))
        .max(1);
    say(&format!("compiling {} files with {} ({jobs} at a time)", files.len(), cc.display()));
    let next = AtomicUsize::new(0);
    let finished = AtomicUsize::new(0);
    let failed: Mutex<Option<String>> = Mutex::new(None);
    progress(0.25, "Compiling the game (this takes a few minutes)");
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= files.len() || failed.lock().unwrap().is_some() {
                    break;
                }
                let src = &files[i];
                let o = obj.join(format!("{i:03}.o"));
                let mut cmd = Command::new(cc);
                cmd.args(cflags()).arg("-I").arg(&runtime).arg("-c").arg(src).arg("-o").arg(&o);
                if let Err(e) = run_cmd(cmd, out) {
                    *failed.lock().unwrap() = Some(format!("{}: {e}", src.display()));
                    break;
                }
                let n = finished.fetch_add(1, Ordering::SeqCst) + 1;
                progress(0.25 + 0.55 * n as f64 / files.len() as f64, &format!("Compiling the game ({n} of {})", files.len()));
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }

    // 5. Link.
    progress(0.81, "Linking");
    let tmp = out.join(format!("{DLL}.tmp"));
    let mut cmd = Command::new(cc);
    cmd.args(ldflags()).arg("-o").arg(&tmp);
    for i in 0..files.len() {
        cmd.arg(obj.join(format!("{i:03}.o")));
    }
    run_cmd(cmd, out)?;
    std::fs::rename(&tmp, dll).map_err(|e| e.to_string())?;

    // 6. The generated C and objects aren't needed to play.
    for f in files.iter().filter(|f| f.starts_with(&recomp)) {
        let _ = std::fs::remove_file(f);
    }
    let _ = std::fs::remove_dir_all(&obj);
    Ok(())
}

/// The port only works with one game version: Ok if `ipa` is it.
fn check_copy(ipa: &Path) -> Result<(), String> {
    if !ipa.is_file() {
        return Err(format!("{} not found", ipa.display()));
    }
    revs_analyze::ipa::check_game(ipa).map_err(|e| {
        // RecompLauncher marks the copy wrong with this reason and asks again.
        say(&format!("wrong-input ipa {}", capitalised(&e.replace('\n', " "))));
        format!("{}: {e}", ipa.display())
    })
}

/// The release's libraries into <out>/dylibs; `missing`: only those not there.
fn copy_libs(exe_dir: &Path, out: &Path, missing: bool) -> Result<(), String> {
    let dylibs = out.join("dylibs");
    std::fs::create_dir_all(&dylibs).map_err(|e| e.to_string())?;
    for (file, _, _) in LIBS {
        let (from, to) = (exe_dir.join("dylibs").join(file), dylibs.join(file));
        if !(missing && to.is_file()) {
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e} (is the release complete?)", from.display()))?;
        }
    }
    Ok(())
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Why Real-ESRGAN wasn't used, from upscaled.txt (revs-run's esrgan.rs).
fn no_ai(marker: &str) -> Option<&str> {
    marker.lines().find_map(|l| l.strip_prefix("real-esrgan: off: "))
}

/// The same file (by size and contents), e.g. the launcher passing the copy kept in --out.
fn same_file(a: &Path, b: &Path) -> bool {
    if std::fs::canonicalize(a).ok().is_some_and(|x| std::fs::canonicalize(b).ok() == Some(x)) {
        return true;
    }
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
    ma.len() == mb.len() && std::fs::read(a).ok().is_some_and(|x| std::fs::read(b).ok() == Some(x))
}

/// `revs-run <out> --prepare-textures`, its progress (0..1) passed on as 0.82..1.
fn textures(run: &Path, out: &Path) -> Result<(), String> {
    use std::io::BufRead;
    let mut cmd = Command::new(run);
    cmd.arg(out).arg("--prepare-textures").current_dir(out);
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    log(&format!("> {} {} --prepare-textures", run.display(), out.display()));
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e} (is the release complete?)", run.display()))?;
    let err = child.stderr.take().unwrap();
    let err = std::thread::spawn(move || std::io::read_to_string(err).unwrap_or_default());
    for line in std::io::BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
        match line.strip_prefix("progress ").and_then(|r| r.split_once(' ')) {
            Some((f, text)) => progress(0.82 + 0.18 * f.parse::<f64>().unwrap_or(0.0), text),
            None => log(&line),
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err.join().unwrap_or_default();
    log(&err);
    if !status.success() {
        return Err(format!("upscaling the images: {}", err.lines().last().unwrap_or("failed")));
    }
    Ok(())
}

/// Same rules as the developer build (tools/revs-run/build.rs): native mode,
/// -O2, and never fuse a*b+c (the game's VFP rounds each step).
fn cflags() -> Vec<&'static str> {
    let mut f = vec!["-O2", "-w", "-ffp-contract=off", "-DRC_NATIVE", "-DRC_DLL"];
    if cfg!(windows) {
        f.insert(0, "--target=x86_64-w64-mingw32");
    } else {
        f.extend(["-fPIC", "-fvisibility=hidden", "-std=gnu17"]);
    }
    f
}

fn ldflags() -> Vec<&'static str> {
    if cfg!(windows) {
        // -static: no MinGW runtime DLLs next to it (Windows 10+ has the UCRT).
        vec!["--target=x86_64-w64-mingw32", "-shared", "-static", "-fuse-ld=lld", "-s"]
    } else if cfg!(target_os = "macos") {
        vec!["-dynamiclib", "-lm"]
    } else {
        vec!["-shared", "-lm", "-s"]
    }
}

fn compiler(args: &[String], exe_dir: &Path) -> Result<PathBuf, String> {
    if let Some(c) = arg(args, "cc") {
        return Ok(PathBuf::from(c));
    }
    if cfg!(windows) {
        let c = exe_dir.join("clang/bin/clang.exe");
        return if c.is_file() { Ok(c) } else { Err(format!("{} not found (is the release complete?)", c.display())) };
    }
    let c = PathBuf::from(std::env::var("CC").unwrap_or_else(|_| "cc".into()));
    match Command::new(&c).arg("--version").output() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(no_compiler(&c)),
        _ => Ok(c),
    }
}

/// Said before any work: without it setup stopped minutes later, at the first file.
fn no_compiler(c: &Path) -> String {
    let how = if cfg!(target_os = "macos") {
        "Open Terminal and run \"xcode-select --install\" (Apple's Command Line Tools), then set the game up again."
    } else {
        "On a Steam Deck use the AppImage, which has its own. Elsewhere install gcc or clang, then set the game up again."
    };
    format!("a C compiler is needed and \"{}\" wasn't found.\n{how}", c.display())
}

/// Runs revs-analyze in `dir`, its output into the log.
fn tool(exe: &Path, args: &[String], dir: &Path) -> Result<(), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    run_cmd(cmd, dir)
}

fn run_cmd(mut cmd: Command, dir: &Path) -> Result<(), String> {
    cmd.current_dir(dir);
    let shown = format!("{cmd:?}");
    log(&format!("> {shown}"));
    let o = cmd.output().map_err(|e| format!("{shown}: {e}"))?;
    log(&String::from_utf8_lossy(&o.stdout));
    log(&String::from_utf8_lossy(&o.stderr));
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr);
        let last: Vec<&str> = err.lines().rev().take(8).collect();
        return Err(format!("{shown} failed ({}): {}", o.status, last.into_iter().rev().collect::<Vec<_>>().join(" | ")));
    }
    Ok(())
}

/// images.json with paths relative to the build folder, so it still works if
/// the launcher moves the game's folder.
fn relative_images(out: &Path) -> Result<(), String> {
    let p = out.join("recomp/images.json");
    let s = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut v: serde_json::Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    for im in v.as_array_mut().ok_or("images.json: not a list")? {
        for key in ["path", "dir"] {
            if let Some(path) = im[key].as_str() {
                let path = PathBuf::from(path);
                let full = std::fs::canonicalize(out.join(&path)).unwrap_or(path);
                if let Ok(rel) = full.strip_prefix(out) {
                    im[key] = serde_json::Value::String(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_when_the_ai_was_not_used() {
        let off = "# Made by revs-run\nupscaled 0, failed 1\nreal-esrgan: off: Real-ESRGAN could not run (x)\n";
        assert_eq!(no_ai(off), Some("Real-ESRGAN could not run (x)"));
        assert_eq!(no_ai("# Made by revs-run\nupscaled 246, failed 0\n"), None);
    }

    #[test]
    fn a_missing_compiler_is_named() {
        assert!(no_compiler(Path::new("cc")).starts_with("a C compiler is needed and \"cc\""));
    }
}
