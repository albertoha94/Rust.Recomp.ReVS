//! Split-screen Local Match: 2-4 players on one PC, in one window.
//!
//! The game runs one player per copy (one guest memory, one `Host` per
//! process), and Local Match is played between copies. So split-screen keeps
//! one process per player, and makes them look like one game:
//! - Player 1's process (this one, `--split=N`) owns the only window, the
//!   controllers and the sound. It draws its own picture in its part of the
//!   window and each other player's latest frame in theirs.
//! - Players 2-N are child processes (`--child=N`, started here): a hidden
//!   window, sound effects but no music (`--sfx-only`: player 1 plays it), no
//!   controllers of their own. They go through
//!   the menus and join player 1's session by themselves (`--gk-auto=join`,
//!   autonav.rs).
//! - Frames: each child draws its picture into an off-screen framebuffer the
//!   size of its part of the window (gfx.rs `present`) and copies it into a
//!   shared memory block (`Shm`) that player 1 made: a header, then two frame
//!   slots (BGRA, bottom-up rows). `seq` counts finished frames; the newest is
//!   in slot `seq % 2`.
//! - Input: player 1 sends each child its own controller's events as text
//!   lines on the child's stdin ("b NAME 0|1", "a NAME VALUE", SDL names). A
//!   child quits when its stdin closes (player 1 quit or crashed).
//! - Controllers: keyboard and mouse are always player 1's. With as many
//!   controllers as players, controller k is player k + 1; with fewer, they go
//!   to the last players (one controller and 2 players: keyboard player 1,
//!   controller player 2).

use crate::window::Input;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Mutex, OnceLock};

pub const MAX_PLAYERS: u32 = 4;
const MAGIC: u32 = 0x5245_5653; // "REVS"
const HEADER: usize = 64;

/// Players in the split-screen (player 1's process; 1 = off).
static PLAYERS: AtomicU32 = AtomicU32::new(1);

pub fn players() -> u32 {
    PLAYERS.load(Ordering::Relaxed).max(1)
}

/// `--split=N`: player 1 of an N-player split-screen.
pub fn set_players(n: u32) {
    PLAYERS.store(n.clamp(1, MAX_PLAYERS), Ordering::Relaxed);
}

// ------------------------------------------------------------- layout

/// The divider between players: about 4 pixels on a 1080p window.
pub fn divider(h: f32) -> f32 {
    (h / 270.0).round().max(2.0)
}

/// The colour of the dividers (the menus' teal-green).
pub const DIVIDER: [f32; 3] = [0.33, 0.78, 0.68];

/// The grid for `n` players in a `w` x `h` window: columns, rows and the
/// size of each 3:2 picture. Picks the grid (2 x 1, 1 x 2, 2 x 2, ...) whose
/// pictures come out largest: on 16:9, 2 players sit side by side.
fn grid(n: u32, w: f32, h: f32) -> (u32, u32, f32, f32) {
    let d = divider(h);
    let mut best = (1, 1, 0.0f32);
    for cols in 1..=n.max(1) {
        let rows = n.max(1).div_ceil(cols);
        let pw = ((w - d * (cols - 1) as f32) / cols as f32).min((h - d * (rows - 1) as f32) / rows as f32 * 1.5);
        if pw > best.2 + 0.5 {
            best = (cols, rows, pw);
        }
    }
    (best.0, best.1, best.2, best.2 / 1.5)
}

/// Each player's picture in a `w` x `h` window (x, y, w, h; top left
/// origin), player 1 first. The pictures are packed edge to edge, a divider
/// between them, and the group is centred: black only on its outer edges, no
/// picture stretched.
pub fn cells(n: u32, w: f32, h: f32) -> Vec<[f32; 4]> {
    let n = n.max(1);
    let (cols, rows, pw, ph) = grid(n, w, h);
    let d = if n > 1 { divider(h) } else { 0.0 };
    let (gw, gh) = (cols as f32 * pw + (cols - 1) as f32 * d, rows as f32 * ph + (rows - 1) as f32 * d);
    let (x0, y0) = ((w - gw) / 2.0, (h - gh) / 2.0);
    (0..n).map(|i| [x0 + (i % cols) as f32 * (pw + d), y0 + (i / cols) as f32 * (ph + d), pw, ph]).collect()
}

/// The dividers between the pictures (x, y, w, h; top left origin): one
/// between each two columns and each two rows, across the whole group.
pub fn dividers(n: u32, w: f32, h: f32) -> Vec<[f32; 4]> {
    if n <= 1 {
        return Vec::new();
    }
    let (cols, rows, pw, ph) = grid(n, w, h);
    let d = divider(h);
    let (gw, gh) = (cols as f32 * pw + (cols - 1) as f32 * d, rows as f32 * ph + (rows - 1) as f32 * d);
    let (x0, y0) = ((w - gw) / 2.0, (h - gh) / 2.0);
    let mut out = Vec::new();
    for c in 1..cols {
        out.push([x0 + c as f32 * (pw + d) - d, y0, d, gh]);
    }
    for r in 1..rows {
        out.push([x0, y0 + r as f32 * (ph + d) - d, gw, d]);
    }
    out
}

/// Where player `p`'s (1-based) picture goes in a `w` x `h` window (x, y, w,
/// h; top left origin).
pub fn picture_of(p: u32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let c = cells(players(), w, h)[(p - 1) as usize];
    (c[0], c[1], c[2], c[3])
}

// ------------------------------------------------------------- shared memory

/// A named block of memory shared between player 1 and one child.
pub struct Shm {
    ptr: *mut u8,
    len: usize,
    #[cfg(windows)]
    handle: isize,
    #[cfg(unix)]
    name: Option<std::ffi::CString>,
}

// Only ever used from the run loop's thread; the block itself is shared by
// design (the header's counters are atomics).
unsafe impl Send for Shm {}
unsafe impl Sync for Shm {}

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;
    extern "system" {
        pub fn CreateFileMappingW(file: isize, attrs: *const c_void, protect: u32, hi: u32, lo: u32, name: *const u16) -> isize;
        pub fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> isize;
        pub fn MapViewOfFile(h: isize, access: u32, hi: u32, lo: u32, size: usize) -> *mut c_void;
        pub fn UnmapViewOfFile(p: *const c_void) -> i32;
        pub fn CloseHandle(h: isize) -> i32;
    }
    pub const PAGE_READWRITE: u32 = 4;
    pub const FILE_MAP_ALL_ACCESS: u32 = 0xF001F;
    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

impl Shm {
    fn os_name(name: &str) -> String {
        if cfg!(windows) {
            format!("Local\\{name}")
        } else {
            format!("/{name}")
        }
    }

    #[cfg(windows)]
    fn map(name: &str, len: usize, create: bool) -> Result<Shm, String> {
        let wname = sys::wide(&Self::os_name(name));
        unsafe {
            let handle = if create {
                sys::CreateFileMappingW(-1, std::ptr::null(), sys::PAGE_READWRITE, (len as u64 >> 32) as u32, len as u32, wname.as_ptr())
            } else {
                sys::OpenFileMappingW(sys::FILE_MAP_ALL_ACCESS, 0, wname.as_ptr())
            };
            if handle == 0 {
                return Err(format!("shared memory {name}: {}", std::io::Error::last_os_error()));
            }
            let ptr = sys::MapViewOfFile(handle, sys::FILE_MAP_ALL_ACCESS, 0, 0, len) as *mut u8;
            if ptr.is_null() {
                sys::CloseHandle(handle);
                return Err(format!("shared memory {name}: {}", std::io::Error::last_os_error()));
            }
            Ok(Shm { ptr, len, handle })
        }
    }

    #[cfg(unix)]
    fn map(name: &str, len: usize, create: bool) -> Result<Shm, String> {
        let cname = std::ffi::CString::new(Self::os_name(name)).unwrap();
        unsafe {
            let flags = libc::O_RDWR | if create { libc::O_CREAT } else { 0 };
            let fd = libc::shm_open(cname.as_ptr(), flags, 0o600);
            if fd < 0 {
                return Err(format!("shared memory {name}: {}", std::io::Error::last_os_error()));
            }
            if create && libc::ftruncate(fd, len as libc::off_t) != 0 {
                libc::close(fd);
                return Err(format!("shared memory {name}: {}", std::io::Error::last_os_error()));
            }
            let p = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
            libc::close(fd);
            if p == libc::MAP_FAILED {
                return Err(format!("shared memory {name}: {}", std::io::Error::last_os_error()));
            }
            Ok(Shm { ptr: p as *mut u8, len, name: create.then_some(cname) })
        }
    }

    fn size_for(w: u32, h: u32) -> usize {
        HEADER + 2 * (w * h * 4) as usize
    }

    /// Player 1: a new block for a `w` x `h` picture.
    fn create(name: &str, w: u32, h: u32) -> Result<Shm, String> {
        let s = Self::map(name, Self::size_for(w, h), true)?;
        s.word(1).store(w, Ordering::Relaxed);
        s.word(2).store(h, Ordering::Relaxed);
        s.word(3).store(0, Ordering::Relaxed);
        s.word(4).store(0, Ordering::Relaxed);
        s.word(0).store(MAGIC, Ordering::Release);
        Ok(s)
    }

    /// A child: player 1's block.
    fn open(name: &str, w: u32, h: u32) -> Result<Shm, String> {
        let s = Self::map(name, Self::size_for(w, h), false)?;
        if s.word(0).load(Ordering::Acquire) != MAGIC || s.word(1).load(Ordering::Relaxed) != w || s.word(2).load(Ordering::Relaxed) != h {
            return Err(format!("shared memory {name}: not player 1's {w} x {h} block"));
        }
        Ok(s)
    }

    /// Header word `i` (0 magic, 1 width, 2 height, 3 frames finished,
    /// 4 the child is in the lobby: its picture is shown from then on).
    fn word(&self, i: usize) -> &AtomicU32 {
        unsafe { &*(self.ptr.add(i * 4) as *const AtomicU32) }
    }

    fn slot(&self, k: u32) -> *mut u8 {
        let (w, h) = (self.word(1).load(Ordering::Relaxed), self.word(2).load(Ordering::Relaxed));
        unsafe { self.ptr.add(HEADER + (k % 2) as usize * (w * h * 4) as usize) }
    }
}

impl Drop for Shm {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            sys::UnmapViewOfFile(self.ptr as *const _);
            sys::CloseHandle(self.handle);
        }
        #[cfg(unix)]
        unsafe {
            libc::munmap(self.ptr as *mut _, self.len);
            if let Some(n) = &self.name {
                libc::shm_unlink(n.as_ptr());
            }
        }
        let _ = self.len;
    }
}

// ------------------------------------------------------------- player 1

struct ChildProc {
    player: u32,
    proc: Child,
    stdin: Option<ChildStdin>,
    shm: Shm,
    gone: bool,
}

struct Parent {
    children: Vec<ChildProc>,
}

static PARENT: Mutex<Option<Parent>> = Mutex::new(None);
/// What player 1 was started with, for starting the children.
struct Setup {
    build: PathBuf,
    home: PathBuf,
    /// Options passed on as they are (--fps, --upscale, ...).
    pass: Vec<String>,
}
static SETUP: OnceLock<Setup> = OnceLock::new();
/// Input lines for the children, by player (filled by window.rs).
static FORWARD: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

/// Player 1: notes the build folder, player 1's home and the options the
/// children get too.
pub fn setup(build: &Path, home: &Path, pass: Vec<String>) {
    let _ = SETUP.set(Setup { build: build.to_path_buf(), home: home.to_path_buf(), pass });
}

/// The controllers that joined on the join screen (SDL instance ids), in
/// player order: the first is player 1's.
static OWNERS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The player controller `which` (SDL instance id; `index` in connection
/// order, of `count`) belongs to: the one it joined as, or (`--split=N`, no
/// join screen) by connection order. None: a controller that didn't join.
pub fn owner(which: u32, index: usize, count: usize) -> Option<u32> {
    let owners = OWNERS.lock().unwrap();
    if owners.is_empty() {
        return Some(pad_owner(index, count));
    }
    owners.iter().position(|&w| w == which).map(|i| i as u32 + 1)
}

/// Player `p`'s copy (2..N) has quit (or never started).
pub fn gone(p: u32) -> bool {
    let guard = PARENT.lock().unwrap();
    guard.as_ref().is_some_and(|g| g.children.iter().find(|c| c.player == p).is_none_or(|c| c.gone))
}

/// The player controller `index` (connection order, of `count`) belongs to.
pub fn pad_owner(index: usize, count: usize) -> u32 {
    let n = players() as usize;
    if n <= 1 || child().is_some() {
        return 1;
    }
    let p = if count >= n { index + 1 } else { n - count + 1 + index };
    p.min(n) as u32
}

/// Sends a controller event to player `p`'s copy.
pub fn forward(p: u32, e: &Input) {
    let line = match e {
        Input::Pad(b, down) => format!("b {} {}", b.string(), *down as u8),
        Input::Axis(a, v) => format!("a {} {v}", a.string()),
        _ => return,
    };
    FORWARD.lock().unwrap().push((p, line));
}

/// Split-screens started in this run: each one's shared memory has its own
/// names (the last one's may still be open while its children close).
static GEN: AtomicU32 = AtomicU32::new(0);

fn shm_name(player: u32) -> String {
    format!("revs-split-{}-{}-{player}", std::process::id(), GEN.load(Ordering::Relaxed))
}

/// Player 1, once its window is open (`w` x `h` drawable pixels): starts
/// players 2..N.
fn start(w: u32, h: u32) -> Parent {
    let n = players();
    let setup = SETUP.get().expect("split::setup first");
    let exe = std::env::current_exe().expect("this program's path");
    let mut children = Vec::new();
    for p in 2..=n {
        let (_, _, pw, ph) = picture_of(p, w as f32, h as f32);
        let (pw, ph) = (pw.round().max(48.0) as u32, ph.round().max(32.0) as u32);
        let shm = match Shm::create(&shm_name(p), pw, ph) {
            Ok(s) => s,
            Err(e) => {
                println!("split: player {p}: {e}");
                continue;
            }
        };
        // Each player's own save: player 1's home + "_pN" (build/home_p2, ...),
        // first a copy of player 1's save.
        let home = PathBuf::from(format!("{}_p{p}", setup.home.display()));
        if !home.join("Documents").join("savevs7.dat").exists() && setup.home.join("Documents").join("savevs7.dat").exists() {
            if let Err(e) = crate::import::import_save(&setup.home, &home) {
                println!("split: player {p}: couldn't copy player 1's save: {e}");
            }
        }
        let scale = ((ph as f32 / 320.0).ceil() as i32).clamp(1, 8);
        let log = setup.build.join(format!("split_p{p}.log"));
        let out = std::fs::File::create(&log).ok();
        let mut cmd = Command::new(&exe);
        cmd.arg(&setup.build)
            .arg(format!("--child={p}"))
            .arg(format!("--player={p}"))
            .arg(format!("--home={}", home.display()))
            .arg(format!("--split-frame={}:{pw}x{ph}", shm_name(p)))
            .arg(format!("--scale={scale}"))
            .arg("--sfx-only")
            .arg("--gk-auto=join")
            .args(&setup.pass)
            .stdin(Stdio::piped());
        match out.as_ref().map(|f| (f.try_clone(), f.try_clone())) {
            Some((Ok(a), Ok(b))) => {
                cmd.stdout(a).stderr(b);
            }
            _ => {
                cmd.stdout(Stdio::null()).stderr(Stdio::null());
            }
        }
        match cmd.spawn() {
            Ok(mut proc) => {
                println!("split: player {p} started (pid {}, {pw} x {ph}, scale {scale}, log {})", proc.id(), log.display());
                let stdin = proc.stdin.take();
                children.push(ChildProc { player: p, proc, stdin, shm, gone: false });
            }
            Err(e) => println!("split: player {p}: couldn't start: {e}"),
        }
    }
    Parent { children }
}

/// Player 1's run loop, every pass: starts the children once the window is
/// open, sends them their input and notices those that quit.
pub fn pump(h: &mut crate::Host) {
    reap();
    if players() <= 1 || child().is_some() {
        return;
    }
    let mut guard = PARENT.lock().unwrap();
    if guard.is_none() {
        // REVS_SPLIT_AFTER=S (tests, --split=N): players 2-N start S seconds
        // in, as when they join a session that is already up.
        let after = std::env::var("REVS_SPLIT_AFTER").ok().and_then(|v| v.parse::<f64>().ok());
        if after.is_some_and(|s| h.ui.now() < s) {
            return;
        }
        let Some(g) = h.gfx.as_ref() else { return };
        let (w, hh) = g.window.drawable_size();
        *guard = Some(start(w, hh));
    }
    let parent = guard.as_mut().unwrap();
    let lines = std::mem::take(&mut *FORWARD.lock().unwrap());
    for (p, line) in lines {
        let Some(c) = parent.children.iter_mut().find(|c| c.player == p) else { continue };
        if let Some(stdin) = &mut c.stdin {
            if writeln!(stdin, "{line}").and_then(|_| stdin.flush()).is_err() {
                c.stdin = None;
            }
        }
    }
    for c in &mut parent.children {
        if !c.gone {
            if let Ok(Some(status)) = c.proc.try_wait() {
                println!("split: player {} quit ({status})", c.player);
                c.gone = true;
                c.stdin = None;
            }
        }
    }
}

/// Player 1: the newest frame of player `p` (2..N): frames finished, width,
/// height and its pixels (BGRA, rows bottom-up), or None (not started, gone).
/// The pointer stays valid until the next `pump`.
pub fn frame(p: u32) -> Option<(u32, u32, u32, *const u8)> {
    let guard = PARENT.lock().unwrap();
    let c = guard.as_ref()?.children.iter().find(|c| c.player == p && !c.gone)?;
    let seq = c.shm.word(3).load(Ordering::Acquire);
    // Until it is in the lobby (title, menus, joining: autonav.rs), only
    // "Player N is joining...".
    if seq == 0 || c.shm.word(4).load(Ordering::Acquire) == 0 {
        return None;
    }
    let (w, h) = (c.shm.word(1).load(Ordering::Relaxed), c.shm.word(2).load(Ordering::Relaxed));
    Some((seq, w, h, c.shm.slot(seq) as *const u8))
}

/// Children told to quit (their stdin closed), and when to stop them if
/// they haven't.
static CLOSING: Mutex<Vec<(ChildProc, std::time::Instant)>> = Mutex::new(Vec::new());

/// Each pass: children told to quit that did are let go; those still running
/// after a few seconds are stopped.
fn reap() {
    let mut closing = CLOSING.lock().unwrap();
    closing.retain_mut(|(c, until)| {
        if !matches!(c.proc.try_wait(), Ok(None)) {
            return false;
        }
        if std::time::Instant::now() >= *until {
            let _ = c.proc.kill();
            let _ = c.proc.wait();
            return false;
        }
        true
    });
}

/// Player 1, back on the main menu or out of the lobby: players 2-N quit (without waiting for
/// them) and player 1 has the whole window again.
fn end() {
    if let Some(parent) = PARENT.lock().unwrap().take() {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut closing = CLOSING.lock().unwrap();
        for mut c in parent.children {
            c.stdin = None;
            closing.push((c, until));
        }
    }
    GEN.fetch_add(1, Ordering::Relaxed);
    set_players(1);
    OWNERS.lock().unwrap().clear();
    crate::autonav::restart(crate::autonav::Mode::Off);
    println!("split: back to one screen");
}

/// Player 1 quits: closes the children's input (they quit by themselves),
/// then waits a moment for them and stops those still running.
pub fn stop() {
    let mut parent = PARENT.lock().unwrap().take().unwrap_or(Parent { children: Vec::new() });
    parent.children.extend(CLOSING.lock().unwrap().drain(..).map(|(c, _)| c));
    for c in &mut parent.children {
        c.stdin = None;
    }
    let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
    for c in &mut parent.children {
        while std::time::Instant::now() < until && matches!(c.proc.try_wait(), Ok(None)) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if matches!(c.proc.try_wait(), Ok(None)) {
            let _ = c.proc.kill();
            let _ = c.proc.wait();
        }
    }
}

// ------------------------------------------------------------- names

/// `BioVS_UserData::GetMyProf_Name(this)`: the profile name, a C string at
/// `this + 0x412` (`SetMyProf_Name` takes at most 10 characters).
pub const GET_PROF_NAME: u32 = 0x9d1e8;
const NAME_AT: u32 = 0x412;
const NAME_MAX: usize = 10;

/// Player N's name for player 1's `name`: "-N" at the end (VERSUS,
/// VERSUS-2, VERSUS-3...), the name shortened to fit 10 characters.
/// Player 1 and a name already ending in "-N" stay as they are.
pub fn local_name(name: &str, player: u32) -> String {
    let tag = format!("-{player}");
    if player <= 1 || name.ends_with(&tag) {
        return name.to_string();
    }
    let keep: String = name.chars().take(NAME_MAX - tag.len()).collect();
    format!("{keep}{tag}")
}

/// Hook at GetMyProf_Name's entry: on a Local Match player 2-4's copy
/// (`--player=N`, split-screen or separate windows) the profile name, a copy
/// of player 1's, gets "-N", so the lobby tells the players apart. It is
/// changed in the game's own data, so it is saved with that player's save.
pub fn on_get_name(h: &crate::Host, this: u32) {
    let player = crate::window::PLAYER.get().copied().unwrap_or(1);
    if player <= 1 || this == 0 {
        return;
    }
    let at = this + NAME_AT;
    let name = h.cstr(at);
    let new = local_name(&name, player);
    if new != name {
        for (k, b) in new.bytes().chain(std::iter::once(0)).enumerate() {
            h.wr8(at + k as u32, b);
        }
        println!("player {player}: name {name:?} -> {new:?}");
    }
}

// ------------------------------------------------------------- lobby size

/// `BioVS_Protocol::SetGamePlayers(this, n)`: the places in the match.
pub const SET_GAME_PLAYERS: u32 = 0x75d8c;
/// Its call in `BioVS_LocalConnect::Connect` (the return address), when a
/// Local Match session is made or joined.
const FROM_CONNECT: u32 = 0xac784;

/// Hook at SetGamePlayers' entry. The game's Local Match is for 2 people:
/// Create Session's "Number of Players" only adds COM players (2 COM: 4
/// places, 1 COM: 3, None: 2; a table indexed by the choice), and a third
/// person asking to join is sent "entry full". Online Match plays 4 people,
/// so the match itself takes them. Split-screen: always 4 places; the COM
/// players chosen (4 - N, autonav.rs) fill the ones the players leave.
pub fn on_set_game_players(c: &mut crate::Cpu) {
    if c.r[14] != FROM_CONNECT {
        return;
    }
    if players() <= 1 && child().is_none() {
        // Player 1 pressed OK on Create Session: the join screen opens in the
        // lobby, for the players the COM choice leaves (4 places: 2 COM, 2
        // players; 1 COM, 3; None, 4).
        let mut j = JOIN.lock().unwrap();
        if j.setup && !j.open && !j.leaving {
            let asked = c.r[1].clamp(2, MAX_PLAYERS);
            j.expected = (MAX_PLAYERS - (asked - 2)) as usize;
            j.pending = true;
            c.r[1] = MAX_PLAYERS;
            println!("lobby: {MAX_PLAYERS} places for split-screen ({} COM, {} players)", asked - 2, j.expected);
        }
        return;
    }
    if c.r[1] != MAX_PLAYERS {
        println!("lobby: {MAX_PLAYERS} places (the game asked for {})", c.r[1]);
        c.r[1] = MAX_PLAYERS;
    }
}

// ------------------------------------------------------------- children

struct ChildState {
    player: u32,
    size: (u32, u32),
    shm: Option<Shm>,
    input: Mutex<Option<Receiver<Input>>>,
}

static CHILD: OnceLock<ChildState> = OnceLock::new();

/// This process is split-screen player N (`--child=N`), or None.
pub fn child() -> Option<u32> {
    CHILD.get().map(|c| c.player)
}

/// `--child=N --split-frame=NAME:WxH`: sets this process up as player N.
pub fn set_child(player: u32, frame: &str) -> Result<(), String> {
    let (name, size) = frame.rsplit_once(':').ok_or("--split-frame=NAME:WxH")?;
    let (w, h) = size.split_once('x').ok_or("--split-frame=NAME:WxH")?;
    let size = (w.parse().map_err(|_| "bad width")?, h.parse().map_err(|_| "bad height")?);
    let shm = Shm::open(name, size.0, size.1).map_err(|e| format!("split: {e}"))?;
    // Player 1's input: one line per event on stdin, read on a thread.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let mut it = line.split_whitespace();
            let e = match (it.next(), it.next(), it.next()) {
                (Some("b"), Some(n), Some(v)) => sdl2::controller::Button::from_string(n).map(|b| Input::Pad(b, v == "1")),
                (Some("a"), Some(n), Some(v)) => {
                    sdl2::controller::Axis::from_string(n).zip(v.parse().ok()).map(|(a, v)| Input::Axis(a, v))
                }
                _ => None,
            };
            if let Some(e) = e {
                if tx.send(e).is_err() {
                    break;
                }
            }
        }
        // stdin closed: player 1 is gone; dropping tx tells the run loop.
    });
    let _ = CHILD.set(ChildState { player, size, shm: Some(shm), input: Mutex::new(Some(rx)) });
    Ok(())
}

/// A child's window: player 1's input since the last call. False once
/// player 1 is gone (quit).
pub fn child_events(out: &mut Vec<Input>) -> bool {
    let Some(c) = CHILD.get() else { return true };
    let guard = c.input.lock().unwrap();
    let Some(rx) = guard.as_ref() else { return false };
    loop {
        match rx.try_recv() {
            Ok(e) => out.push(e),
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => return false,
        }
    }
}

/// A child: the size of the picture player 1 shows (its off-screen target).
pub fn child_size() -> Option<(u32, u32)> {
    CHILD.get().map(|c| c.size)
}

/// A child: where to write the next frame (BGRA, bottom-up), then call
/// `child_frame_done`.
pub fn child_slot() -> Option<*mut u8> {
    let c = CHILD.get()?;
    let shm = c.shm.as_ref()?;
    let next = shm.word(3).load(Ordering::Relaxed).wrapping_add(1);
    Some(shm.slot(next))
}

/// A child reached the lobby (autonav.rs): player 1 shows its picture from
/// now on, and its sound plays.
pub fn child_ready() {
    if let Some(shm) = CHILD.get().and_then(|c| c.shm.as_ref()) {
        if shm.word(4).swap(1, Ordering::Release) == 0 {
            println!("split: in the lobby, shown");
        }
    }
}

/// Not a child, or a child that reached the lobby: its picture and sound
/// are shown. (Before, it is going through the menus by itself.)
pub fn shown() -> bool {
    match CHILD.get().and_then(|c| c.shm.as_ref()) {
        Some(shm) => shm.word(4).load(Ordering::Relaxed) != 0,
        None => true,
    }
}

pub fn child_frame_done() {
    if let Some(shm) = CHILD.get().and_then(|c| c.shm.as_ref()) {
        shm.word(3).fetch_add(1, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_players_side_by_side_on_16_9() {
        // 958 x 638.7 each, a 4-pixel divider between, black above and below.
        let c = cells(2, 1920.0, 1080.0);
        assert_eq!(c[0][0], 0.0);
        assert_eq!(c[0][2], 958.0);
        assert_eq!(c[1][0], 962.0);
        assert!((c[0][1] - (1080.0 - 958.0 / 1.5) / 2.0).abs() < 0.01);
        assert_eq!(dividers(2, 1920.0, 1080.0), vec![[958.0, c[0][1], 4.0, c[0][3]]]);
    }

    #[test]
    fn four_players_packed_in_a_grid() {
        // 807 x 538 each, edge to edge with dividers, centred: black only at
        // the far left and right.
        let c = cells(4, 1920.0, 1080.0);
        assert_eq!((c[0][1], c[0][3]), (0.0, 538.0));
        assert_eq!(c[1][0], c[0][0] + 807.0 + 4.0);
        assert_eq!(c[2][1], 542.0);
        assert!((c[0][0] - (1920.0 - 1618.0) / 2.0).abs() < 0.01);
        assert_eq!(dividers(4, 1920.0, 1080.0).len(), 2);
    }

    #[test]
    fn names_get_the_player_number() {
        assert_eq!(local_name("VERSUS", 1), "VERSUS");
        assert_eq!(local_name("VERSUS", 2), "VERSUS-2");
        assert_eq!(local_name("VERSUS-2", 2), "VERSUS-2");
        assert_eq!(local_name("ABCDEFGHIJ", 3), "ABCDEFGH-3");
    }

    #[test]
    fn pads_fill_the_last_players() {
        set_players(2);
        assert_eq!(pad_owner(0, 1), 2);
        assert_eq!(pad_owner(0, 2), 1);
        assert_eq!(pad_owner(1, 2), 2);
        set_players(1);
    }
}

// ------------------------------------------------------------- join screen
//
// Player 1 creates a Local Match session (Local Match goes straight to Create
// Session, flow.rs): a screen over the session's lobby asks who plays. Each
// controller's A joins, and so does Enter on the keyboard (the keyboard and
// mouse are always player 1's: they join as player 1, the controllers after
// them; playing on the keyboard, it has joined already). Local Match is for
// 2 or more people: every place the COM players leave needs one. Player 2-4's
// B leaves its place; player 1's B (Esc for the keyboard, or B / Esc before
// anyone joined) leaves the session, back to Create Session. Once everyone
// is in, player 1 starts the split-screen: A or Start, Enter on the keyboard.
// A controller plugged in plays the game's entry sound, one pulled out its
// error sound (and leaves its place). Back on the main menu, the
// split-screen ends.

struct Join {
    open: bool,
    /// Player 1 left: the lobby is being left (autonav.rs), back to Create
    /// Session; the screen stays drawn meanwhile.
    leaving: bool,
    /// The split-screen reached Local Match (it ends on the main menu).
    in_local: bool,
    /// The split-screen's lobby showed: back on Create Session or the Local
    /// Match menu (the lobby was left), it ends.
    in_lobby: bool,
    /// When the screen opened (fade in).
    since: f64,
    /// Create Session was seen (since the main menu): a session made from it
    /// opens the join screen.
    setup: bool,
    /// The players to join.
    expected: usize,
    /// The session was made: open the join screen once the lobby shows.
    pending: bool,
}

static JOIN: Mutex<Join> = Mutex::new(Join {
    open: false,
    leaving: false,
    in_local: false,
    in_lobby: false,
    since: 0.0,
    setup: false,
    expected: 0,
    pending: false,
});

/// Sounds for the join screen, played at the game's next step (autonav.rs:
/// `play_sounds`).
static SOUNDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// `SND_VS_SE_SWITCH` (a player joins) and `SND_VS_SE_CAUTION` (a player
/// leaves, or player 1 can't start yet) (`Bio4_Sound::PlaySE` ids).
const SE_SWITCH: u32 = 9;
const SE_CAUTION: u32 = 6;

/// Plays the join screen's sounds (autonav.rs, every pass).
pub fn play_sounds(c: &mut crate::Cpu) {
    let ids = std::mem::take(&mut *SOUNDS.lock().unwrap());
    for id in ids {
        crate::player::play_se(c, id);
    }
}

pub(crate) fn sound(id: u32) {
    SOUNDS.lock().unwrap().push(id);
}

/// Lobby buttons a split-screen takes away (lyt.rs): player 1's kick
/// buttons ("BANG", `BtnBng2P`..). The players share this PC: one kicked
/// leaves its part stranded. (Players 2-4 can't leave either: input.rs.)
pub fn removed(name: &str) -> bool {
    child().is_none() && players() > 1 && name.starts_with("BtnBng")
}

/// The keyboard (and mouse) among the joined players: always player 1.
const KEYBOARD: u32 = u32::MAX;

/// The join screen is up: input goes to it, not the game.
pub fn joining() -> bool {
    let j = JOIN.lock().unwrap();
    j.open || j.leaving
}

/// Player 1 left the join screen: autonav.rs leaves the lobby.
pub fn leaving() -> bool {
    JOIN.lock().unwrap().leaving
}

/// A controller was pulled out (window.rs): it leaves its place.
pub fn pad_removed(which: u32) {
    if !JOIN.lock().unwrap().open {
        return;
    }
    let mut owners = OWNERS.lock().unwrap();
    if let Some(i) = owners.iter().position(|&w| w == which) {
        owners.remove(i);
        sound(SE_CAUTION);
        println!("split: player {} left (controller pulled out)", i + 1);
    }
}

/// The game's Local Match menu (Create / Join / Profile, Options).
fn local_match_menu(btns: &[crate::lyt::Btn]) -> bool {
    let has = |n: &str| btns.iter().any(|b| b.name == n);
    has("BtnSel1") && has("BtnSel2") && has("BtnSel3") && has("BtnOption") && !has("BtnOK")
}

/// Local Match's Create Session screen (Team / Free For All, COM players, OK).
fn create_session(btns: &[crate::lyt::Btn]) -> bool {
    let has = |n: &str| btns.iter().any(|b| b.name == n);
    has("BtnSel1") && has("BtnSel2") && has("BtnOK") && !has("BtnOption") && !has("BtnSel3")
}

fn lobby(btns: &[crate::lyt::Btn]) -> bool {
    btns.iter().any(|b| b.name.starts_with("BtnChara") || b.name.starts_with("BtnName"))
}

/// Player 1 leaves: the session's lobby is left (autonav.rs), back to
/// Create Session.
fn leave() {
    OWNERS.lock().unwrap().clear();
    let mut j = JOIN.lock().unwrap();
    j.open = false;
    j.leaving = true;
    println!("split: leaving the session");
}

/// Starts the split-screen with the controllers that joined, once every
/// place left by the COM players has a player.
fn begin() {
    let n = OWNERS.lock().unwrap().len() as u32;
    let mut j = JOIN.lock().unwrap();
    if n < 2 || (n as usize) < j.expected {
        sound(SE_CAUTION);
        return;
    }
    j.open = false;
    j.in_local = true;
    set_players(n);
    // The session is made already; a new one (back in Local Match) gets the
    // COM players set for these players (autonav.rs).
    crate::autonav::restart_split();
    println!("split: {n} players");
}

/// Players who can join: the places the COM players leave.
fn limit() -> usize {
    let e = JOIN.lock().unwrap().expected;
    if e == 0 { MAX_PLAYERS as usize } else { e }
}

/// A controller button while the join screen is up (window.rs).
pub fn join_pad(which: u32, b: sdl2::controller::Button, down: bool) {
    use sdl2::controller::Button;
    if !down {
        return;
    }
    let mut owners = OWNERS.lock().unwrap();
    let joined = owners.iter().position(|&w| w == which);
    match (b, joined) {
        (Button::A, None) if owners.len() < limit() => {
            owners.push(which);
            sound(SE_SWITCH);
            println!("split: player {} joined", owners.len());
        }
        // Player 1 starts.
        (Button::A | Button::Start, Some(0)) => {
            drop(owners);
            begin();
        }
        (Button::B, Some(0)) => {
            drop(owners);
            leave();
        }
        (Button::B, None) if owners.is_empty() => {
            drop(owners);
            leave();
        }
        (Button::B, Some(i)) => {
            owners.remove(i);
            sound(SE_CAUTION);
            println!("split: player {} left", i + 1);
        }
        _ => {}
    }
}

/// A key while the join screen is up (input.rs): Enter starts, Esc closes.
pub fn join_key(k: sdl2::keyboard::Scancode, down: bool) {
    use sdl2::keyboard::Scancode as K;
    if !down {
        return;
    }
    // REVS_FAKE_PADS (tests): keys 1-4 are controller 1-4's A.
    let fake = [K::Num1, K::Num2, K::Num3, K::Num4].iter().position(|&n| n == k);
    if let Some(i) = fake.filter(|&i| i < fake_pads()) {
        join_pad(FAKE_PAD + i as u32, sdl2::controller::Button::A, true);
        return;
    }
    let mut owners = OWNERS.lock().unwrap();
    let keyboard = owners.first() == Some(&KEYBOARD);
    match k {
        K::Return | K::KpEnter | K::Space if !keyboard && owners.len() < limit() => {
            // Always player 1 (its window has the keyboard and mouse).
            owners.insert(0, KEYBOARD);
            sound(SE_SWITCH);
            println!("split: keyboard joined as player 1");
        }
        K::Return | K::KpEnter | K::Space if keyboard => {
            drop(owners);
            begin();
        }
        // The keyboard is player 1 (or nobody joined yet): leave the session.
        K::Escape | K::Backspace if keyboard || owners.is_empty() => {
            drop(owners);
            leave();
        }
        _ => {}
    }
}

/// REVS_FAKE_PADS=N (tests): N controllers counted as connected, which join
/// with the keys 1-N (their ids from FAKE_PAD on).
const FAKE_PAD: u32 = 1000;
fn fake_pads() -> usize {
    std::env::var("REVS_FAKE_PADS").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Player 1 can't start the match yet: a split-screen player isn't in the
/// session (still starting, or gone). A match started with a place empty is
/// ended by the game as soon as it loads.
fn waiting() -> bool {
    players() > 1 && child().is_none() && crate::gamekit::connected_peers() + 1 < players() as usize
}

/// A press at `at` (landscape points) the game shouldn't get (touch.rs):
/// the lobby's OK while `waiting`.
/// Also the lobby's name places (`BtnName1P`..`4P`), always: they open a
/// player's profile (Local Match records), not used on one PC. They can
/// still be selected.
pub fn blocks(at: (f32, f32)) -> bool {
    let btns = crate::lyt::buttons();
    let place = |n: &str| n.strip_prefix("BtnName").and_then(|r| r.strip_suffix('P')).is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit());
    if btns.iter().any(|b| place(&b.name) && b.contains(at)) {
        return true;
    }
    if !waiting() {
        return false;
    }
    lobby(&btns) && btns.iter().any(|b| b.name == "BtnOK" && b.contains(at))
}

/// Player 1, every pass (input.rs): opens and closes the join screen, ends
/// the split-screen on the main menu, and returns what to draw.
pub fn screen(btns: &[crate::lyt::Btn], pads: usize, now: f64) -> Vec<crate::gfx::Ui> {
    use crate::gfx::{label_width, Ui};
    if child().is_some() {
        return Vec::new();
    }
    let pads = pads.max(fake_pads());
    let main_menu = btns.iter().any(|b| b.name == "BtnOffline");
    let mut j = JOIN.lock().unwrap();
    if main_menu {
        j.setup = false;
        j.pending = false;
        j.leaving = false;
        j.expected = 0;
        j.in_lobby = false;
        if j.in_local {
            j.in_local = false;
            drop(j);
            end();
            return Vec::new();
        }
    }
    if players() > 1 {
        // (--split=N: from Local Match on, the main menu ends it too.)
        let setup_screen = (local_match_menu(btns) || create_session(btns)) && !lobby(btns);
        if setup_screen && j.in_lobby {
            // The lobby was left (its leave dialog's Yes): the session is
            // gone, so are players 2-N. Create Session opens the join screen
            // again for the next one.
            j.in_local = false;
            j.in_lobby = false;
            j.pending = false;
            j.setup = create_session(btns);
            drop(j);
            end();
            return Vec::new();
        }
        if setup_screen {
            j.in_local = true;
        }
        if lobby(btns) {
            j.in_lobby = true;
        }
    } else if create_session(btns) && !j.pending {
        // Setting up a session (again, after leaving one): the join screen
        // opens for it. (Pending: OK was pressed, the screen is still going.)
        j.setup = true;
        if j.leaving {
            j.leaving = false;
            println!("split: left the session");
        }
    } else if j.pending && lobby(btns) {
        // The session is made (Create Session's OK): its lobby is up.
        j.pending = false;
        j.open = true;
        j.since = now;
        let mut owners = OWNERS.lock().unwrap();
        owners.clear();
        // Playing on the keyboard: it is player 1 already.
        let scheme = crate::notice::scheme(pads);
        if scheme == crate::notice::Scheme::Keyboard {
            owners.push(KEYBOARD);
        }
        println!("split: join screen ({pads} controllers and the keyboard, {} players; {scheme:?} in use)", j.expected);
    }
    let mut ui = Vec::new();
    const TEXT: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
    const DIM: [f32; 4] = [0.55, 0.62, 0.6, 1.0];
    let label = |ui: &mut Vec<Ui>, cx: f32, cy: f32, s: &str, size: f32, c: [f32; 4]| {
        ui.push(Ui::Label((cx - label_width(s, size) / 2.0, cy), s.to_string(), size, c));
    };
    if j.open || j.leaving {
        let a = ((now - j.since) / 0.25).clamp(0.0, 1.0) as f32;
        ui.push(Ui::Rect([0.0, 0.0, 480.0, 320.0], [0.0, 0.02, 0.02, 0.72]));
        let panel = [40.0, 60.0, 400.0, 200.0];
        ui.push(Ui::Rect(panel, [0.02, 0.07, 0.07, 0.92]));
        ui.push(Ui::Frame(panel, DIVIDER, 1.0));
        label(&mut ui, 240.0, 80.0, "Split-screen", 16.0, TEXT);
        if j.leaving {
            // Until Create Session shows (the lobby's leave dialog under it).
            label(&mut ui, 240.0, 160.0, "Leaving the session...", 11.0, DIM);
            return ui.into_iter().map(|u| u.faded(a)).collect();
        }
        label(&mut ui, 240.0, 98.0, "Press A on your controller or Enter on the keyboard.", 11.0, DIM);
        let want = if j.expected == 0 { MAX_PLAYERS as usize } else { j.expected };
        let (owners, keyboard) = {
            let o = OWNERS.lock().unwrap();
            (o.len(), o.first() == Some(&KEYBOARD))
        };
        for i in 0..want {
            let x0 = 240.0 - (want as f32 * 91.0 - 9.0) / 2.0;
            let r = [x0 + i as f32 * 91.0, 114.0, 82.0, 84.0];
            let joined = i < owners;
            ui.push(Ui::Rect(r, if joined { [0.05, 0.2, 0.18, 0.9] } else { [0.0, 0.0, 0.0, 0.5] }));
            ui.push(Ui::Frame(r, if joined { DIVIDER } else { [0.2, 0.32, 0.3] }, 1.0));
            let cx = r[0] + r[2] / 2.0;
            label(&mut ui, cx, r[1] + 16.0, &format!("P{}", i + 1), 15.0, if joined { TEXT } else { DIM });
            if joined {
                let scheme = if i == 0 && keyboard { crate::notice::Scheme::Keyboard } else { crate::notice::Scheme::Controller };
                ui.extend(crate::notice::icon(scheme, (cx, r[1] + 44.0), 1.0));
                label(&mut ui, cx, r[1] + 70.0, "Ready", 11.0, TEXT);
            } else if i == owners {
                // Pulsing: the next place.
                let p = (0.6 + 0.4 * (now * 4.0).cos()) as f32;
                label(&mut ui, cx, r[1] + 48.0, "Press A", 11.0, [TEXT[0], TEXT[1], TEXT[2], p]);
            }
        }
        use crate::actions::{hints, Hint, Pad};
        let ready = owners >= want.max(2);
        let status = if ready {
            format!("Everyone ready. Player 1 must press {} to continue.", if keyboard { "Enter" } else { "A" })
        } else {
            let n = want - owners.min(want);
            format!("Waiting for {n} more player{}", if n == 1 { "" } else { "s" })
        };
        label(&mut ui, 240.0, 212.0, &status, 11.0, if ready { TEXT } else { DIM });
        let mut row = Vec::new();
        if ready {
            row.push(if keyboard { Hint::key("Enter", "Continue") } else { Hint::pad(Pad::Face("A"), "Continue") });
        } else {
            row.push(Hint::both(Pad::Face("A"), "Enter", "Join"));
        }
        row.push(Hint::both(Pad::Face("B"), "Esc", "Back"));
        ui.extend(hints(&row, (240.0, 238.0)));
        // Frames can't fade (Ui::faded): they show once it's half in.
        return ui.into_iter().filter(|u| a >= 0.5 || !matches!(u, Ui::Frame(..))).map(|u| u.faded(a)).collect();
    }
    // The lobby's OK while a player is still joining.
    if waiting() && lobby(btns) {
        if let Some(b) = btns.iter().find(|b| b.name == "BtnOK") {
            let r = b.rect;
            ui.push(Ui::Rect([r[0], r[1] + 4.0, r[2], r[3] - 8.0], [0.02, 0.05, 0.05, 0.85]));
            label(&mut ui, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, "Waiting for players", 11.0, DIM);
        }
    }
    ui
}

/// What to show in player `p`'s part of the window while it has no picture
/// (gfx.rs): starting, or gone.
pub fn status(p: u32) -> String {
    if gone(p) {
        format!("Player {p} disconnected")
    } else {
        format!("Player {p} is joining...")
    }
}
