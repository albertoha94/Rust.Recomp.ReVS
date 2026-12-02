//! Research only: which game functions read or write a memory range (the
//! 8-player work: every user of the game's per-player tables of 4).
//!
//! Needs a runner built with REVS_WATCH_BUILD=1 (rc_cpu.h `RC_WATCH`: every
//! game memory access is checked against the ranges set here; each hit names
//! the game function it ran in). Without it this module does nothing.
//!
//! Ranges, at run time:
//! - REVS_WATCH_PROTOCOL=1: the `BioVS_Protocol` object's per-player parts,
//!   set when its constructor runs: the network entries (+0x14, 4 x 0x38) and
//!   +0x11e0..+0x1550 (own peer, RPC slots, per-player records, flags and names),
//!   and "moved": where the 8-player patches put those tables
//!   (revs_analyze::eight). Every access a patch moved (`RC_PATCHED`) must
//!   land in "moved", else `patched miss` is printed.
//! - REVS_WATCH_CHDATA=1: the match's `GM_CtrlMain_Data` (0x1b64 bytes: the
//!   character-data slots), set when its constructor runs.
//! - REVS_WATCH_OBJBOX=1: the match's `GM_CtrlMain_ObjBox` up to its
//!   per-box tables' end (+0x2f4: +0x124 / +0x1dc words, +0x294 / +0x2c2
//!   bytes, 46 boxes each; +0x2f0 the stage's bounds), set at its constructor.
//! - REVS_WATCH=ADDR:LEN[:NAME],... (hex): fixed ranges (static objects).
//!
//! Each new (function, range, offset, read / write) is printed once, as
//! `watch fn=0x... name+0xOFF r|w size`; `tools/watch-names.py` (or
//! functions.json) names the functions.

/// `BioVS_Protocol::BioVS_Protocol(IGKSessionCPP*, u16)`.
pub const PROTOCOL_CTOR: u32 = 0x76b78;
/// `GM_CtrlMain_Data::GM_CtrlMain_Data()` and the object's size.
pub const CHDATA_CTOR: u32 = 0x11ae54;
const CHDATA_SIZE: u32 = 0x1b64;
/// `GM_CtrlMain_ObjBox::GM_CtrlMain_ObjBox()`.
pub const OBJBOX_CTOR: u32 = 0x138d60;

#[cfg(rc_watch)]
mod imp {
    use std::collections::HashSet;
    use std::sync::Mutex;

    extern "C" {
        fn rc_watch_set(i: u32, lo: u32, hi: u32);
        pub static mut rc_fsp: i32;
        static rc_fstack: [u32; 512];
        static rc_pc: u32;
    }

    /// The game function running now (top of the shadow stack), or 0.
    pub fn current() -> u32 {
        unsafe {
            let d = rc_fsp;
            if d > 0 && d <= 512 { rc_fstack[(d - 1) as usize] } else { 0 }
        }
    }

    /// Named ranges: (lo, hi, name). Index = the runtime's range slot.
    static RANGES: Mutex<Vec<(u32, u32, String)>> = Mutex::new(Vec::new());
    static SEEN: Mutex<Option<HashSet<(u32, usize, u32, bool, String)>>> = Mutex::new(None);

    pub fn set(slot: usize, lo: u32, len: u32, name: &str) {
        let mut r = RANGES.lock().unwrap();
        while r.len() <= slot {
            r.push((0, 0, String::new()));
        }
        r[slot] = (lo, lo + len, name.to_string());
        unsafe { rc_watch_set(slot as u32, lo, lo + len) };
        println!("watch: {name} at {lo:#x}..{:#x}", lo + len);
    }

    /// The protocol object the moved tables belong to (0: none yet).
    pub static PROTO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    /// The match's ObjBox (0: none yet): its moved per-box tables count as "moved" too.
    pub static OBJBOX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static MISSED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

    #[no_mangle]
    pub extern "C" fn rc_patched(ea: u32) {
        use revs_analyze::eight::{MAX_PLAYERS, NAMES, NAME_SIZE, RECORDS};
        let p = PROTO.load(std::sync::atomic::Ordering::Relaxed);
        let ob = OBJBOX.load(std::sync::atomic::Ordering::Relaxed);
        use revs_analyze::eight::{OBJBOX_SIZE, OBJBOX_W1};
        if ob != 0 && (ob + OBJBOX_W1..ob + OBJBOX_SIZE).contains(&ea) {
            return;
        }
        if p == 0 || (p + RECORDS..p + NAMES + MAX_PLAYERS * NAME_SIZE).contains(&ea) {
            return;
        }
        let pc = unsafe { rc_pc };
        if MISSED.lock().unwrap().get_or_insert_with(HashSet::new).insert(pc) {
            println!("watch patched miss fn={:#x} pc={pc:#x} ea=proto{:+#x}", current(), ea.wrapping_sub(p) as i32);
        }
    }

    #[no_mangle]
    pub extern "C" fn rc_watch_hit(fun: u32, addr: u32, size: u32, write: i32) {
        let pc = unsafe { rc_pc };
        if pc != 0 {
            hit(fun, addr, size, write != 0, &format!(" pc={pc:#x}"));
        } else {
            hit(fun, addr, size, write != 0, "");
        }
    }

    pub fn hit(fun: u32, addr: u32, size: u32, write: bool, via: &str) {
        let r = RANGES.lock().unwrap();
        let Some((i, (lo, _, name))) = r.iter().enumerate().find(|(_, (lo, hi, _))| (*lo..*hi).contains(&addr)) else {
            return;
        };
        let off = addr - lo;
        let mut seen = SEEN.lock().unwrap();
        if seen.get_or_insert_with(HashSet::new).insert((fun, i, off, write, via.to_string())) {
            println!("watch fn={fun:#x} {name}+{off:#x} {} {size}{via}", if write { "w" } else { "r" });
        }
    }

    /// A native copy over [a, a+n): every watched range it overlaps, as one hit at the overlap's start.
    pub fn span(fun: u32, a: u32, n: u32, write: bool, via: &str) {
        let r: Vec<(u32, u32)> = RANGES.lock().unwrap().iter().map(|x| (x.0, x.1)).collect();
        for (lo, hi) in r {
            let (s, e) = (a.max(lo), a.saturating_add(n).min(hi));
            if s < e {
                hit(fun, s, e - s, write, via);
            }
        }
    }
}

/// At start: the fixed ranges from REVS_WATCH (slots from 2 on).
pub fn setup() {
    #[cfg(rc_watch)]
    {
        let list = std::env::var("REVS_WATCH").unwrap_or_default();
        for (k, item) in list.split(',').filter(|s| !s.is_empty()).enumerate() {
            let mut it = item.split(':');
            let hex = |t: Option<&str>| t.and_then(|t| u32::from_str_radix(t.trim_start_matches("0x"), 16).ok());
            if let (Some(lo), Some(len)) = (hex(it.next()), hex(it.next())) {
                let name = it.next().map(str::to_string).unwrap_or_else(|| format!("r{k}"));
                imp::set(2 + k, lo, len, &name);
            }
        }
    }
}

/// Whether the protocol ranges are wanted (the constructor is then hooked).
pub fn protocol_wanted() -> bool {
    cfg!(rc_watch) && std::env::var_os("REVS_WATCH_PROTOCOL").is_some()
}

/// Whether the character-data range is wanted (its constructor is then hooked).
pub fn chdata_wanted() -> bool {
    cfg!(rc_watch) && std::env::var_os("REVS_WATCH_CHDATA").is_some()
}

/// Whether the ObjBox range is wanted (its constructor is then hooked).
pub fn objbox_wanted() -> bool {
    cfg!(rc_watch) && std::env::var_os("REVS_WATCH_OBJBOX").is_some()
}

/// At `GM_CtrlMain_ObjBox`'s constructor: watch it (range slot 5).
pub fn on_objbox(_this: u32) {
    #[cfg(rc_watch)]
    {
        imp::set(5, _this, 0x2f4, "objbox");
        imp::OBJBOX.store(_this, std::sync::atomic::Ordering::Relaxed);
    }
}

/// At `GM_CtrlMain_Data`'s constructor: watch the new object (range slot 6).
pub fn on_chdata(_this: u32) {
    #[cfg(rc_watch)]
    // A bit past the end too: a 4th per-other-player record (+0x18f0 + 3 * 0xc8) would end at +0x1c10.
    imp::set(6, _this, CHDATA_SIZE + 0xb0, "chdata");
}

/// At `BioVS_Protocol`'s constructor: watch the new object's per-player parts.
pub fn on_protocol(_this: u32) {
    #[cfg(rc_watch)]
    {
        imp::set(0, _this + 0x14, 4 * 0x38, "entries");
        imp::set(1, _this + 0x11e0, 0x1550 - 0x11e0, "proto");
        use revs_analyze::eight::{MAX_PLAYERS, NAMES, NAME_SIZE, RECORDS};
        imp::set(7, _this + RECORDS, NAMES + MAX_PLAYERS * NAME_SIZE - RECORDS, "moved");
        imp::PROTO.store(_this, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The shadow call stack's depth (rc_cpu.h): game code returning to the port
/// never pops, so each call from the port puts it back (main.rs call_guest, run).
pub fn depth() -> i32 {
    #[cfg(rc_watch)]
    return unsafe { imp::rc_fsp };
    #[cfg(not(rc_watch))]
    0
}

pub fn set_depth(_d: i32) {
    #[cfg(rc_watch)]
    unsafe {
        imp::rc_fsp = _d
    };
}

/// A native memory function the game called (os.rs): its destination
/// `(addr, len)` is written, its source read. Counted for the calling function.
pub fn native(_name: &str, _dst: Option<(u32, u32)>, _src: Option<(u32, u32)>) {
    #[cfg(rc_watch)]
    {
        let f = imp::current();
        let via = format!(" via {_name}");
        if let Some((a, n)) = _dst {
            imp::span(f, a, n, true, &via);
        }
        if let Some((a, n)) = _src {
            imp::span(f, a, n, false, &via);
        }
    }
}
