//! What is printed when the game's code stops or the program crashes: always
//! on, so a crash in a player's own run can be read from its log.
//!
//! - The game's code called an address that isn't a function (`game_stop`,
//!   from `rc_miss`, while its registers and stack still stand): the game
//!   functions by name (the saved r7 / lr pairs), the registers, what r0
//!   points to, and the last events of the match.
//! - The program itself crashed: a Rust panic, or on Windows a fault no one
//!   handled (its address and the return addresses on the stack, as offsets
//!   from revs-run.exe: `llvm-symbolizer --obj=target/release/revs-run.exe
//!   0x<offset>` names them, game functions are `rc_f_<address>`), and the
//!   last events.
//!
//! All of it goes to the console and to `port_crash.txt` next to the save (the
//! last crash only). `note` keeps the events; it is called at rare moments
//! only (a kill, a trap, a Creature), so it costs nothing in play.
//!
//! REVS_CRASH_LOG=1 (Windows) also prints access violations that something
//! does handle. REVS_CRASH_TEST=F[:panic|:fault]: crashes on purpose at
//! presented frame F (a call to 0 in the game's code by default).
//! REVS_CRASH_TEST=plaga: the first plaga to come out is one past the end of
//! the game's list (the crash of 2026-12-18; with REVS_PLAGA=N).

use crate::{Cpu, Host};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// Events kept.
const EVENTS: usize = 40;
static NOTES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static FILE: OnceLock<PathBuf> = OnceLock::new();
/// The game's functions and classes (vtables), by address: C++ names as linked.
static CODE: OnceLock<Vec<(u32, String)>> = OnceLock::new();
static CLASSES: OnceLock<Vec<(u32, String)>> = OnceLock::new();

/// An event of the match, kept in case of a crash.
pub fn note(h: &Host, what: String) {
    let f = h.gfx.as_ref().map_or(0, |g| g.frames);
    if let Ok(mut n) = NOTES.lock() {
        if n.len() == EVENTS {
            n.pop_front();
        }
        n.push_back(format!("f{f} {what}"));
    }
}

pub fn set_home(home: &std::path::Path) {
    let _ = FILE.set(home.join("port_crash.txt"));
}

/// The game's symbols (its own image; sorted by address).
pub fn set_symbols(bin: &revs_analyze::macho::Binary) {
    let _ = CODE.set(bin.text_symbols.iter().map(|s| (s.addr, s.name.clone())).collect());
    let mut v: Vec<(u32, String)> = bin.data_symbols.iter().filter(|s| s.name.starts_with("__ZTV")).map(|s| (s.addr, s.name.clone())).collect();
    v.sort();
    let _ = CLASSES.set(v);
}

/// The last entry at or below `a`, and how far past it `a` is.
fn nearest(list: &[(u32, String)], a: u32) -> Option<(&str, u32)> {
    let i = list.partition_point(|e| e.0 <= a).checked_sub(1)?;
    Some((&list[i].1, a - list[i].0))
}

/// The game function holding `a`: "GM_ObjBase::Entry(...)+0x140 (0xf9a90)".
pub fn function(a: u32) -> String {
    let named = CODE.get().and_then(|l| nearest(l, a)).filter(|_| (0x1000..0x40_0000).contains(&a));
    match named {
        Some((n, off)) => format!("{}+{off:#x} ({a:#x})", revs_analyze::demangle(n).unwrap_or_else(|| n.to_string())),
        None => format!("{a:#x}"),
    }
}

/// What a pointer points to, as far as it can be told.
fn object(h: &Host, o: u32) -> String {
    if !(crate::HEAP_START..h.heap.top()).contains(&o) || o % 4 != 0 {
        return "not an object".to_string();
    }
    let class = h.rd32(o);
    let name = CLASSES.get().and_then(|l| nearest(l, class)).filter(|&(_, off)| off == 8);
    match name {
        Some((n, _)) => {
            let n = revs_analyze::demangle(n).unwrap_or_else(|| n.to_string());
            format!("a {}", n.trim_start_matches("{vtable(").trim_end_matches(")}"))
        }
        None => format!("no class there (first word {class:#x})"),
    }
}

fn events() -> String {
    let Ok(n) = NOTES.try_lock() else { return String::new() };
    let mut s = format!("crash: last events ({}):\n", n.len());
    for l in n.iter() {
        s += &format!("crash:   {l}\n");
    }
    s
}

/// Prints the report and keeps it next to the save. A second report of the same
/// run goes below the first: a panic in the game's calls is followed by
/// "cannot unwind", which says nothing.
fn out(s: &str) {
    print!("{s}");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    if let Some(f) = FILE.get() {
        static SECOND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if SECOND.swap(true, std::sync::atomic::Ordering::Relaxed) {
            if let Ok(mut o) = std::fs::OpenOptions::new().append(true).open(f) {
                let _ = std::io::Write::write_all(&mut o, s.as_bytes());
            }
        } else {
            let _ = std::fs::write(f, format!("RE:VS port {}\n{s}", env!("CARGO_PKG_VERSION")));
        }
    }
}

/// The game's code called `target`, which is no function: the run ends.
pub fn game_stop(h: &Host, c: &Cpu, target: u32) {
    let f = h.gfx.as_ref().map_or(0, |g| g.frames);
    let mut s = format!("crash: the game called {target:#x}, which is no function, at frame {f} ({} players)\n", crate::eight::players());
    s += &format!("crash: in {}\n", function(c.r[14]));
    // iOS keeps a frame chain: r7 -> the caller's r7, then its return address.
    let mut fp = c.r[7];
    for _ in 0..24 {
        if !(crate::STACK..crate::STACK + crate::STACK_SIZE).contains(&fp) || fp % 4 != 0 {
            break;
        }
        let (next, lr) = (h.rd32(fp), h.rd32(fp + 4));
        if lr == 0 || next <= fp {
            break;
        }
        s += &format!("crash:   from {}\n", function(lr));
        fp = next;
    }
    let regs: Vec<String> = (0..15).map(|k| format!("r{k}={:#x}", c.r[k])).collect();
    s += &format!("crash: {}\ncrash: r0 is {}\n", regs.join(" "), object(h, c.r[0]));
    s += &events();
    out(&s);
}

/// REVS_CRASH_TEST, each frame.
pub fn test(h: &Host, c: &mut Cpu) {
    static AT: OnceLock<Option<(u64, String)>> = OnceLock::new();
    let at = AT.get_or_init(|| {
        let v = std::env::var("REVS_CRASH_TEST").ok()?;
        let (f, how) = v.split_once(':').unwrap_or((&v, ""));
        Some((f.parse().ok()?, how.to_string()))
    });
    let Some((f, how)) = at else { return };
    if h.gfx.as_ref().map_or(0, |g| g.frames) != *f {
        return;
    }
    match how.as_str() {
        "panic" => panic!("REVS_CRASH_TEST"),
        "fault" => unsafe { std::ptr::write_volatile(std::hint::black_box(8usize) as *mut u32, 1) },
        _ => unsafe { crate::rc_miss(c, 0) },
    }
}

/// At the start: the reports of the program's own crashes.
pub fn install() {
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        old(p);
        out(&format!("crash: the port stopped: {p}\n{}", events()));
    }));
    #[cfg(windows)]
    win::install();
}

#[cfg(windows)]
mod win {
    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        record: *mut ExceptionRecord,
        address: usize,
        nparams: u32,
        info: [usize; 15],
    }
    #[repr(C)]
    struct Pointers {
        record: *mut ExceptionRecord,
        context: *mut u8,
    }
    type Handler = unsafe extern "system" fn(*mut Pointers) -> i32;
    extern "system" {
        fn AddVectoredExceptionHandler(first: u32, handler: Handler) -> usize;
        fn SetUnhandledExceptionFilter(handler: Handler) -> usize;
        fn GetModuleHandleW(name: *const u16) -> isize;
    }
    /// CONTEXT (x64): Rsp at 0x98, Rip at 0xf8.
    const RSP: usize = 0x98;
    const RIP: usize = 0xf8;

    unsafe fn describe(p: *mut Pointers) -> String {
        let rec = &*(*p).record;
        let base = GetModuleHandleW(std::ptr::null()) as usize;
        let ctx = (*p).context;
        let rip = *(ctx.add(RIP) as *const usize);
        let rsp = *(ctx.add(RSP) as *const usize);
        // The image is well under 256 MB.
        let ours = |a: usize| a > base && a < base + 0x1000_0000;
        let what = if rec.code == 0xC000_0005 {
            format!("access violation ({} {:#x})", if rec.info[0] == 1 { "write" } else { "read" }, rec.info[1])
        } else {
            format!("exception {:#x}", rec.code)
        };
        let mut s = format!("crash: {what} at rip {rip:#x} (exe+{:#x})\ncrash: stack:", rip.wrapping_sub(base));
        // A stack overflow leaves nothing safe to read past the top.
        for k in 0..512 {
            let v = *((rsp + k * 8) as *const usize);
            if ours(v) {
                s += &format!(" {:#x}", v - base);
            }
        }
        s + "\n"
    }

    /// REVS_CRASH_LOG: every access violation, handled or not.
    unsafe extern "system" fn first(p: *mut Pointers) -> i32 {
        if (*(*p).record).code == 0xC000_0005 {
            eprint!("{}", describe(p));
        }
        0
    }
    /// Nothing handled it: the program is about to end.
    unsafe extern "system" fn last(p: *mut Pointers) -> i32 {
        super::out(&(describe(p) + &super::events()));
        0
    }

    pub fn install() {
        unsafe {
            if std::env::var_os("REVS_CRASH_LOG").is_some() {
                AddVectoredExceptionHandler(1, first);
            }
            SetUnhandledExceptionFilter(last);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::nearest;

    #[test]
    fn nearest_names_the_function_an_address_is_in() {
        let l = [(0x100, "a".to_string()), (0x200, "b".to_string())];
        assert_eq!(nearest(&l, 0xff), None);
        assert_eq!(nearest(&l, 0x100), Some(("a", 0)));
        assert_eq!(nearest(&l, 0x1fc), Some(("a", 0xfc)));
        assert_eq!(nearest(&l, 0x300), Some(("b", 0x100)));
    }
}
