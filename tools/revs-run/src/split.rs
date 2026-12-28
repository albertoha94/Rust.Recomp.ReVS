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
//!   lines on the child's stdin ("b NAME 0|1", "a NAME VALUE", SDL names;
//!   "kind ps5" when it is another kind of controller: pads.rs). A
//!   child quits when its stdin closes (player 1 quit or crashed).
//! - Controllers: keyboard and mouse are always player 1's. A controller is
//!   whoever's who joined with it on the Match screen (`Join`). With
//!   `--split=N` (tests) by connection order: with as many controllers as
//!   players, controller k is player k + 1; with fewer, they go to the last
//!   players.
//! - A controller that drops out during the session (`pad_lost`): everything it
//!   held is let go and that player's part says so (notice.rs `pad_lost`). The
//!   next controller nobody owns that presses A takes the place (`adopt`),
//!   the lowest player first; the match goes on meanwhile.

use crate::window::Input;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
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
    /// Options passed on as they are (--upscale, --mute, ...).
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

/// Players 2-4's folders, by player 1's.
pub fn other_homes(home: &Path) -> [PathBuf; 3] {
    [2, 3, 4].map(|p| PathBuf::from(format!("{}_p{p}", home.display())))
}

/// The people's controllers (SDL instance ids; `KEYBOARD`: the keyboard), in
/// player order: the first is player 1's.
static OWNERS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The player controller `which` (SDL instance id; `index` in connection
/// order, of `count`) belongs to: the one it joined as, or (`--split=N`, no
/// Match screen) by connection order. None: a controller that didn't join.
pub fn owner(which: u32, index: usize, count: usize) -> Option<u32> {
    let owners = OWNERS.lock().unwrap();
    if owners.is_empty() {
        return Some(pad_owner(index, count));
    }
    owners.iter().position(|&w| w == which).map(|i| i as u32 + 1)
}

/// In `OWNERS`: this player's controller dropped out.
const NOBODY: u32 = u32::MAX - 1;
/// Player 1's controller dropped out and they went on with the keyboard
/// (`keyboard_takes_over`): a controller can still take the place back.
static ON_KEYBOARD: AtomicBool = AtomicBool::new(false);

/// `owners` without the Match screen (`--split=N`): the controllers `ids` by
/// connection order; player 1 without one plays on the keyboard.
fn owners_by_order(ids: &[u32], n: u32) -> Vec<u32> {
    (1..=n)
        .map(|p| {
            let mine = (0..ids.len()).find(|&i| pad_owner(i, ids.len()) == p).map(|i| ids[i]);
            mine.unwrap_or(if p == 1 { KEYBOARD } else { NOBODY })
        })
        .collect()
}

/// Controller `which` dropped out during a split-screen session (`ids`: the
/// controllers connected until then, in order): the player it belonged to.
/// None: nobody's, or no session (the Match screen has `pad_removed`).
pub fn pad_lost(which: u32, ids: &[u32]) -> Option<u32> {
    if players() <= 1 || child().is_some() {
        return None;
    }
    let mut owners = OWNERS.lock().unwrap();
    if owners.is_empty() {
        *owners = owners_by_order(ids, players());
    }
    let p = take_away(&mut owners, which)?;
    println!("split: player {p}'s controller dropped out");
    Some(p)
}

fn take_away(owners: &mut [u32], which: u32) -> Option<u32> {
    let i = owners.iter().position(|&w| w == which)?;
    owners[i] = NOBODY;
    Some(i as u32 + 1)
}

/// The players without a controller since theirs dropped out (a bit each;
/// not those whose program closed): player 1's part, for the pause.
pub fn lost_pads() -> u8 {
    if child().is_some() {
        return 0;
    }
    let none: Vec<u32> = OWNERS.lock().unwrap().iter().enumerate().filter(|o| *o.1 == NOBODY).map(|o| o.0 as u32).collect();
    none.into_iter().filter(|&p| p < players() && (p == 0 || !gone(p + 1))).fold(0, |m, p| m | 1 << p)
}

/// Controller `which`, nobody's, pressed A: the player whose place it takes
/// (the lowest one without a controller), if any.
pub fn adopt(which: u32) -> Option<u32> {
    let mut owners = OWNERS.lock().unwrap();
    let p = give(&mut owners, which, ON_KEYBOARD.load(Ordering::Relaxed))?;
    if p == 1 {
        ON_KEYBOARD.store(false, Ordering::Relaxed);
    }
    println!("split: a controller took player {p}'s place");
    Some(p)
}

/// `on_keyboard`: player 1 lost theirs and plays on the keyboard; after the
/// players who have nothing to play with, a controller is for them.
fn give(owners: &mut [u32], which: u32, on_keyboard: bool) -> Option<u32> {
    if owners.contains(&which) {
        return None;
    }
    let i = owners.iter().position(|&w| w == NOBODY).or_else(|| (on_keyboard && owners.first() == Some(&KEYBOARD)).then_some(0))?;
    owners[i] = which;
    Some(i as u32 + 1)
}

/// Player 1 pressed a key or mouse button while their controller is gone:
/// they go on with the keyboard. True: it was gone.
pub fn keyboard_takes_over() -> bool {
    LAST.store(KEYBOARD, Ordering::Relaxed);
    let open = JOIN.lock().unwrap().open;
    let mut owners = OWNERS.lock().unwrap();
    // On the Match screen: at any time.
    if players() <= 1 && open && owners.first().is_some_and(|&w| w != KEYBOARD) {
        owners[0] = KEYBOARD;
        println!("split: player 1 is on the keyboard, their controller may join");
        return true;
    }
    if players() <= 1 || owners.first() != Some(&NOBODY) {
        return false;
    }
    owners[0] = KEYBOARD;
    ON_KEYBOARD.store(true, Ordering::Relaxed);
    println!("split: player 1 goes on with the keyboard");
    true
}

/// Player 1 plays with the keyboard and mouse (one player: always may).
/// `pads`: controllers connected (without the Match screen, player 1 has one only
/// if there is one for everybody).
pub fn keyboard_plays(pads: usize) -> bool {
    let n = players() as usize;
    n <= 1 || OWNERS.lock().unwrap().first().map_or(pads.max(fake_pads()) < n, |&w| w == KEYBOARD)
}

/// The program of player `p` (2..N) was started, and closed by itself.
pub fn lost(p: u32) -> bool {
    let guard = PARENT.lock().unwrap();
    guard.as_ref().is_some_and(|g| g.children.iter().any(|c| c.player == p && c.gone))
}

/// Everybody else's did.
fn all_lost() -> bool {
    let guard = PARENT.lock().unwrap();
    guard.as_ref().is_some_and(|g| !g.children.is_empty() && g.children.iter().all(|c| c.gone))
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
        Input::Kind(k) => format!("kind {}", k.name()),
        Input::PadLost => "lost".to_string(),
        Input::PadBack => "back".to_string(),
        _ => return,
    };
    FORWARD.lock().unwrap().push((p, line));
}

/// The controller each player used last (`NOBODY`: none yet).
static LAST_PAD: Mutex<[u32; MAX_PLAYERS as usize]> = Mutex::new([NOBODY; MAX_PLAYERS as usize]);

/// Player `p` is using controller `which` now: another one than before is
/// told first, with its kind (to player 1's own events `out`, or their copy).
pub fn tell_kind(p: u32, which: u32, out: &mut Vec<Input>) {
    let Some(last) = LAST_PAD.lock().unwrap().get_mut(p as usize - 1).map(|l| std::mem::replace(l, which)) else { return };
    if last == which {
        return;
    }
    let e = Input::Kind(crate::pads::kind_of(which));
    if p == 1 {
        out.push(e);
    } else {
        forward(p, &e);
    }
}

/// Player 1's last controller: `None` before they used one.
pub fn last_pad() -> Option<u32> {
    Some(LAST_PAD.lock().unwrap()[0]).filter(|&w| w != NOBODY)
}

pub fn forget_last_pad() {
    LAST_PAD.lock().unwrap()[0] = NOBODY;
}

/// The controller in player 1's place, on the Match screen and in a
/// split-screen.
pub fn first_pad() -> Option<u32> {
    OWNERS.lock().unwrap().first().copied().filter(|&w| w != KEYBOARD && w != NOBODY)
}

/// The controller of player `p`, if they have one.
fn pad_of(p: u32) -> Option<u32> {
    let owners = OWNERS.lock().unwrap();
    if !owners.is_empty() {
        return owners.get(p as usize - 1).copied().filter(|&w| w != KEYBOARD && w != NOBODY);
    }
    let ids = ATTACHED.lock().unwrap();
    (0..ids.len()).find(|&i| pad_owner(i, ids.len()) == p).map(|i| ids[i])
}

/// The kind of controller player `p` joined with.
pub fn kind_of_player(p: u32) -> crate::pads::Kind {
    pad_of(p).map_or(Default::default(), crate::pads::kind_of)
}

/// One kind for each different button these controllers confirm with, in
/// order.
fn confirm_kinds(kinds: impl Iterator<Item = crate::pads::Kind>) -> Vec<crate::pads::Kind> {
    let mut out: Vec<crate::pads::Kind> = Vec::new();
    for k in kinds {
        if !out.iter().any(|o| o.face("A") == k.face("A")) {
            out.push(k);
        }
    }
    out.sort_by_key(|k| *k == crate::pads::Kind::Ps5);
    out
}

/// Sends a line to every other player's copy, if there are any.
pub fn tell_all(line: &str) {
    if child().is_none() {
        FORWARD.lock().unwrap().extend((2..=players()).map(|p| (p, line.to_string())));
    }
}

/// A child: player 1's settings (settings.rs `apply`), put to use between two
/// steps (`pump`).
static TOLD: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// Split-screens started in this run: each one's shared memory has its own
/// names (the last one's may still be open while its children close).
static GEN: AtomicU32 = AtomicU32::new(0);

fn shm_name(player: u32) -> String {
    format!("{}-{player}", own_group())
}

fn own_group() -> String {
    format!("revs-split-{}-{}", std::process::id(), GEN.load(Ordering::Relaxed))
}

/// The split-screen this process is part of: the same words in player 1's
/// process and its players 2-N, others in any other copy of the port. None:
/// no split-screen.
pub fn group() -> Option<String> {
    match CHILD.get() {
        Some(c) => Some(c.group.clone()),
        None => (players() > 1).then(own_group),
    }
}

/// A computer player's hits on every window's player are counted in player 1's
/// window only (eight.rs `ADD_SCORE`): in a split-screen, whose windows are all
/// this program. A Local Match with other PCs may have older copies in it.
pub fn counts_in_one() -> bool {
    group().is_some()
}

/// `group` of the child whose shared memory has this name.
fn group_of(shm: &str) -> String {
    shm.rsplit_once('-').map_or(shm, |(g, _)| g).to_string()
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
        let home = other_homes(&setup.home)[p as usize - 2].clone();
        if !home.join("Documents").join("savevs7.dat").exists() && setup.home.join("Documents").join("savevs7.dat").exists() {
            if let Err(e) = crate::import::import_save(&setup.home, &home) {
                println!("split: player {p}: couldn't copy player 1's save: {e}");
            }
        }
        // What the part's size needs; a sharpness asked for (`--scale`) caps it.
        let scale = ((ph as f32 / 320.0).ceil() as i32).clamp(1, 8).min(crate::gfx::SCALE_ASKED.get().copied().unwrap_or(8));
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
            // (Player 1's settings as they are now; later changes: `tell_all`.)
            .arg(format!("--fps={}", crate::settings::value(crate::settings::Key::FrameRate)))
            .arg(format!("--volume={}", crate::settings::value(crate::settings::Key::Volume)))
            // The number as it is now: it can change between sessions.
            .arg(format!("--players={}", if crate::eight::team() { crate::eight::players() } else { crate::eight::chosen().max(n) }))
            // Every part in player 1's language (their saves keep their own).
            .arg(format!("--language={}", crate::lang::for_children(crate::host())))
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
                // (Before anything of its own: pads.rs.)
                if let Some(which) = pad_of(p) {
                    LAST_PAD.lock().unwrap()[p as usize - 1] = which;
                    FORWARD.lock().unwrap().insert(0, (p, format!("kind {}", crate::pads::kind_of(which).name())));
                }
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
    FRAME.store(h.gfx.as_ref().map_or(0, |g| g.frames), Ordering::Relaxed);
    for (key, value) in std::mem::take(&mut *TOLD.lock().unwrap()) {
        crate::settings::told(&key, &value);
    }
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

/// Player 1, back on the main menu: players 2-N quit (without waiting for
/// them) and player 1 has the whole window again. `keep`: on the way back to
/// the Match screen, with everyone still joined.
fn end(keep: bool) {
    if let Some(parent) = PARENT.lock().unwrap().take() {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut closing = CLOSING.lock().unwrap();
        for mut c in parent.children {
            c.stdin = None;
            closing.push((c, until));
        }
    }
    GEN.fetch_add(1, Ordering::Relaxed);
    BY_HAND.store(false, Ordering::Relaxed);
    set_players(1);
    {
        let mut owners = OWNERS.lock().unwrap();
        if keep {
            // (A place whose controller is gone is free again.)
            let first = owners.first().copied();
            owners.retain(|&w| w != NOBODY);
            if first == Some(NOBODY) {
                owners.insert(0, NOBODY);
            }
        } else {
            owners.clear();
        }
    }
    ON_KEYBOARD.store(false, Ordering::Relaxed);
    if !keep {
        crate::notice::pad_back();
        crate::autonav::restart(crate::autonav::Mode::Off);
        JOIN.lock().unwrap().open = false;
    }
    JOIN.lock().unwrap().in_lobby = false;
    crate::matchscr::fit(if keep { people() } else { 1 });
    // What was picked for the session's COMs, and what its people wore.
    crate::recolor::forget_others();

    crate::matchscr::forget_com();
    crate::teams::forget();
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
/// so the match itself takes them. Split-screen: as many places as players
/// (4 at most): a match with an empty place is ended by the game.
pub fn on_set_game_players(c: &mut crate::Cpu) {
    if c.r[14] != FROM_CONNECT {
        return;
    }
    if players() <= 1 && child().is_none() {
        return;
    }
    // EXPERIMENT (8 players): REVS_EXP_PLACES=N sets the places.
    if child().is_none() {
        crate::eight::set_people(players());
    }
    let places = std::env::var("REVS_EXP_PLACES").ok().and_then(|v| v.parse().ok()).unwrap_or(crate::eight::players().min(MAX_PLAYERS));
    if c.r[1] != places {
        println!("lobby: {places} places (the game asked for {})", c.r[1]);
        c.r[1] = places;
    }
}

// ------------------------------------------------------------- children

struct ChildState {
    player: u32,
    size: (u32, u32),
    shm: Option<Shm>,
    group: String,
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
                (Some("b"), Some(n), Some(v)) => crate::window::Button::from_string(n).map(|b| Input::Pad(b, v == "1")),
                (Some("a"), Some(n), Some(v)) => {
                    crate::window::Axis::from_string(n).zip(v.parse().ok()).map(|(a, v)| Input::Axis(a, v))
                }
                (Some("kind"), Some(k), None) => crate::pads::Kind::from_name(k).map(Input::Kind),
                (Some("lost"), ..) => Some(Input::PadLost),
                (Some("back"), ..) => Some(Input::PadBack),
                (Some(key @ ("fps" | "volume")), Some(v), None) => {
                    TOLD.lock().unwrap().push((key.into(), v.into()));
                    None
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
    let _ = CHILD.set(ChildState { player, size, shm: Some(shm), group: group_of(name), input: Mutex::new(Some(rx)) });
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
            // (Still on its way through the menus by itself: a press there
            // would take it elsewhere.)
            Ok(Input::Pad(_, true) | Input::Key(_, true, _) | Input::Mouse(..) | Input::RightMouse(true) | Input::Wheel(_)) if !shown() => {}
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
    fn a_child_knows_its_group() {
        assert_eq!(group_of(&shm_name(2)), own_group());
        assert_eq!(group_of(&shm_name(4)), own_group());
    }

    #[test]
    fn names_get_the_player_number() {
        assert_eq!(local_name("VERSUS", 1), "VERSUS");
        assert_eq!(local_name("VERSUS", 2), "VERSUS-2");
        assert_eq!(local_name("VERSUS-2", 2), "VERSUS-2");
        assert_eq!(local_name("ABCDEFGHIJ", 3), "ABCDEFGH-3");
    }

    /// A controller that drops out leaves its place; the next one nobody owns
    /// takes the lowest empty one.
    #[test]
    fn dropped_controllers_come_back() {
        let mut o = vec![10, 11, 12];
        assert_eq!(give(&mut o, 20, false), None, "nobody misses a controller");
        assert_eq!(take_away(&mut o, 12), Some(3));
        assert_eq!(take_away(&mut o, 11), Some(2));
        assert_eq!(take_away(&mut o, 99), None);
        assert_eq!(give(&mut o, 10, false), None, "player 1's own A");
        assert_eq!(give(&mut o, 20, false), Some(2));
        assert_eq!(give(&mut o, 21, false), Some(3));
        assert_eq!(o, [10, 20, 21]);
        // Player 1 went on with the keyboard: the others come first.
        let mut o = vec![KEYBOARD, NOBODY];
        assert_eq!(give(&mut o, 30, true), Some(2));
        assert_eq!(give(&mut o, 31, true), Some(1));
        // The keyboard joined as player 1: no controller takes that place.
        let mut o = vec![KEYBOARD, 11];
        assert_eq!(give(&mut o, 31, false), None);
    }

    /// The join hint: only the PS5's button is another one.
    #[test]
    fn what_the_free_controllers_join_with() {
        use crate::pads::Kind::*;
        let of = |k: &[crate::pads::Kind]| confirm_kinds(k.iter().copied());
        assert_eq!(of(&[]), []);
        assert_eq!(of(&[Switch, Deck, Xbox]), [Switch]);
        assert_eq!(of(&[Ps5, Ps5]), [Ps5]);
        assert_eq!(of(&[Ps5, Xbox, Deck]), [Xbox, Ps5]);
    }

    #[test]
    fn the_font_has_the_joining_line() {
        crate::lang::tests::check(&JOINING);
        assert!(JOINING.iter().all(|s| crate::gfx::label_width(s, 16.0) < 300.0));
    }

    /// The Match screen's joining: A takes the next place, B leaves.
    #[test]
    fn joining_and_leaving() {
        use crate::window::Button::{Start, A, B};
        let mut o = vec![KEYBOARD];
        assert_eq!(pressed(&mut o, 5, Start, true), Pressed::Nothing);
        assert_eq!(pressed(&mut o, 5, A, false), Pressed::Nothing, "on one of its pages");
        assert_eq!(pressed(&mut o, 5, A, true), Pressed::Joined(2));
        assert_eq!(pressed(&mut o, 5, A, true), Pressed::Nothing, "again");
        assert_eq!(pressed(&mut o, 6, A, true), Pressed::Joined(3));
        assert_eq!(pressed(&mut o, 7, A, true), Pressed::Joined(4));
        assert_eq!(pressed(&mut o, 8, A, true), Pressed::Full);
        assert_eq!(pressed(&mut o, 6, B, true), Pressed::Left(3));
        assert_eq!(o, [KEYBOARD, 5, 7], "the fourth moves up");
        // Player 1's controller is the game's; pulled out, the next A is player 1.
        let mut o = vec![1, 2];
        assert_eq!(pressed(&mut o, 1, B, true), Pressed::Game);
        o[0] = NOBODY;
        assert_eq!(pressed(&mut o, 2, A, true), Pressed::Nothing);
        assert_eq!(pressed(&mut o, 3, A, true), Pressed::First);
        assert_eq!(o, [3, 2]);
    }

    #[test]
    fn pads_fill_the_last_players() {
        set_players(2);
        assert_eq!(pad_owner(0, 1), 2);
        assert_eq!(pad_owner(0, 2), 1);
        assert_eq!(pad_owner(1, 2), 2);
        // The same as a list (a controller dropping out in `--split=N`).
        assert_eq!(owners_by_order(&[7], 2), [KEYBOARD, 7]);
        assert_eq!(owners_by_order(&[7, 8], 2), [7, 8]);
        set_players(1);
    }
}

// ------------------------------------------------------------- joining
//
// On the Match screen (matchscr.rs, over Training's setup): the device that
// opened it is player 1's; another controller's A takes the next place, its B
// (or pulling it out) leaves again. The keyboard and mouse are always player
// 1's: a key or click takes player 1 over, and their controller may join.
// Player 1's OK with people joined starts the split-screen (`Way::Out`): the
// menus are walked (autonav.rs `Split`) from the setup through the main menu
// into a Local Match session with the same settings (eight.rs `to_session`),
// behind the Match screen's last picture; players 2-N start meanwhile. Once
// the session's lobby shows, the window splits. Leaving the lobby goes the
// other way (`Way::Back`), everyone still joined. On the main menu, or in a
// match, it is all over.

/// Where the menus are being walked behind the kept picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    No,
    Out,
    Back,
}

struct Join {
    /// The Match screen or one of its pages is up (one window).
    open: bool,
    path: Way,
    /// When the path began; since when its end shows.
    since: f64,
    there: Option<f64>,
    /// The session's settings are to be set (matchscr.rs `pump`).
    set_up: bool,
    /// The split-screen's lobby was reached: the main menu ends it.
    in_lobby: bool,
    /// When somebody last joined or left, or came too late.
    moved_at: f64,
    late_at: f64,
    now: f64,
    /// The menu driver to set next pass (autonav.rs; not from inside it).
    mode: Option<crate::autonav::Mode>,
}

static JOIN: Mutex<Join> =
    Mutex::new(Join { open: false, path: Way::No, since: 0.0, there: None, set_up: false, in_lobby: false, moved_at: -9.0, late_at: -9.0, now: 0.0, mode: None });
/// What was pressed last: a controller's id, or `KEYBOARD`.
static LAST: AtomicU32 = AtomicU32::new(KEYBOARD);
/// The controllers connected now (window.rs, each pass).
static ATTACHED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The way into a session may take this long (seconds).
const PATH_TIME: f64 = 30.0;
/// ... and the way back (about 5 s).
const BACK_TIME: f64 = 12.0;
/// The walk back hung: not started by itself again in this session.
static BY_HAND: AtomicBool = AtomicBool::new(false);
/// The lobby has faded in this long after it first shows.
const LOBBY_IN: f64 = 0.3;
/// After someone joined or left, player 1's OK does nothing for this long.
const SETTLE: f64 = 0.5;
/// How long "To let others join, go back." stays.
const LATE: f64 = 3.0;

/// Sounds for the joining, played at the game's next step (autonav.rs:
/// `play_sounds`).
static SOUNDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// `SND_VS_SE_SWITCH` (a player joins) and `SND_VS_SE_CAUTION` (a player
/// leaves, or can't join) (`Bio4_Sound::PlaySE` ids).
const SE_SWITCH: u32 = 9;
const SE_CAUTION: u32 = 6;
/// `SND_VS_SE_KETTEI`: a menu's confirm.
const SE_OK: u32 = 3;

/// Plays the joining's sounds (autonav.rs, every pass).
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

/// The menus are being walked behind the kept picture: input doesn't reach
/// the game, and the window shows the last picture whole.
pub fn busy() -> bool {
    JOIN.lock().unwrap().path != Way::No
}

/// Seconds of the walk with sound: the press that began it.
const HEARD: f64 = 0.35;

/// ... and the game's sounds are of buttons nobody pressed: not heard.
pub fn silent() -> bool {
    let j = JOIN.lock().unwrap();
    j.path != Way::No && j.now - j.since > HEARD
}

/// ... on the way into a session.
pub fn going_out() -> bool {
    JOIN.lock().unwrap().path == Way::Out
}

/// The people on the Match screen (one window).
pub fn people() -> u32 {
    (OWNERS.lock().unwrap().len() as u32).clamp(1, MAX_PLAYERS)
}

/// Somebody joined or left a moment ago.
pub fn settling() -> bool {
    let j = JOIN.lock().unwrap();
    j.now - j.moved_at < SETTLE
}

pub fn note_attached(ids: &[u32]) {
    let mut a = ATTACHED.lock().unwrap();
    if *a != ids {
        *a = ids.to_vec();
    }
}

fn moved(what: &str, player: usize, se: u32) {
    {
        let mut j = JOIN.lock().unwrap();
        j.moved_at = j.now;
    }
    sound(se);
    println!("split: player {player} {what}");
    crate::matchscr::fit(people());
}

/// What a controller's press does to `owners` on the Match screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pressed {
    /// Player 1's: the game's.
    Game,
    Nothing,
    /// It took player 1's place.
    First,
    /// Player N joined, left.
    Joined(usize),
    Left(usize),
    Full,
}

/// `here`: the Match screen itself is up (not one of its pages).
fn pressed(owners: &mut Vec<u32>, which: u32, b: crate::window::Button, here: bool) -> Pressed {
    use crate::window::Button::{A, B};
    match (owners.iter().position(|&w| w == which), b) {
        (Some(0), _) => Pressed::Game,
        (Some(i), B) if here => {
            owners.remove(i);
            Pressed::Left(i + 1)
        }
        (None, A) if owners.first() == Some(&NOBODY) => {
            owners[0] = which;
            Pressed::First
        }
        (None, A) if here && owners.len() < MAX_PLAYERS as usize => {
            owners.push(which);
            Pressed::Joined(owners.len())
        }
        (None, A) if here => Pressed::Full,
        _ => Pressed::Nothing,
    }
}

/// A controller's event (window.rs), before anyone gets it. True: it isn't
/// player 1's, or the menus are being walked; the game doesn't get it.
pub fn pad_before(which: u32, e: &Input) -> bool {
    use crate::window::Button;
    if child().is_some() {
        return false;
    }
    let down = match e {
        Input::Pad(b, true) => Some(*b),
        _ => None,
    };
    if down.is_some() {
        LAST.store(which, Ordering::Relaxed);
    }
    let (open, path) = {
        let j = JOIN.lock().unwrap();
        (j.open, j.path)
    };
    if path != Way::No {
        if down == Some(Button::B) && OWNERS.lock().unwrap().first() == Some(&which) {
            cancel("player 1's B");
        }
        // What was held is let go.
        return !matches!(e, Input::Pad(_, false)) && !matches!(e, Input::Axis(_, v) if (*v as i32).abs() < 8000);
    }
    if !open || players() > 1 {
        return false;
    }
    let here = crate::matchscr::setup_up();
    let Some(b) = down else { return OWNERS.lock().unwrap().first() != Some(&which) };
    let what = pressed(&mut OWNERS.lock().unwrap(), which, b, here);
    match what {
        Pressed::Game => return false,
        Pressed::Nothing => {}
        Pressed::First => {
            println!("split: a controller took player 1's place");
            crate::notice::pad_back();
        }
        Pressed::Joined(p) => moved("joined", p, SE_SWITCH),
        Pressed::Left(p) => moved("left", p, SE_CAUTION),
        Pressed::Full => sound(SE_CAUTION),
    }
    true
}

/// A controller was pulled out (window.rs) on the Match screen: its place is
/// free. None: not on that screen; Some(true): it was player 1's.
pub fn pad_removed(which: u32) -> Option<bool> {
    if players() > 1 || !JOIN.lock().unwrap().open {
        return None;
    }
    let mut owners = OWNERS.lock().unwrap();
    match owners.iter().position(|&w| w == which) {
        Some(0) => {
            owners[0] = NOBODY;
            Some(true)
        }
        Some(i) => {
            owners.remove(i);
            drop(owners);
            moved("left (controller pulled out)", i + 1, SE_CAUTION);
            Some(false)
        }
        None => Some(false),
    }
}

/// A controller nobody owns pressed A while the screen is split: there is
/// no place for it.
pub fn came_late() {
    if !crate::matchscr::host_up() {
        return;
    }
    let mut j = JOIN.lock().unwrap();
    j.late_at = j.now;
    drop(j);
    sound(SE_CAUTION);
    println!("split: somebody came late");
}

/// Player 1's OK on the Match screen. True: people joined, the split-screen
/// starts; the game doesn't get the press.
pub fn begin() -> bool {
    let n = OWNERS.lock().unwrap().len() as u32;
    if n < 2 {
        return false;
    }
    {
        let mut j = JOIN.lock().unwrap();
        if j.path != Way::No {
            return true;
        }
        (j.path, j.since, j.there, j.set_up, j.in_lobby) = (Way::Out, j.now, None, true, false);
        j.mode = Some(crate::autonav::Mode::Split);
    }
    set_players(n);
    sound(SE_OK);
    println!("split: {n} players");
    true
}

/// The session's settings are to be set now (asked once): how many people.
pub fn take_set_up() -> Option<u32> {
    std::mem::take(&mut JOIN.lock().unwrap().set_up).then(players)
}

/// Player 1 gives up on the way into a session, or it took too long.
pub fn cancel(why: &str) {
    let mut j = JOIN.lock().unwrap();
    if j.path != Way::Out {
        return;
    }
    (j.path, j.since, j.there, j.set_up) = (Way::Back, j.now, None, false);
    j.mode = Some(crate::autonav::Mode::Unsplit);
    drop(j);
    sound(SE_CAUTION);
    println!("split: not started ({why}), back to the Match screen");
}

/// Player 1 ends the session (gamekit.rs), the leave question's Yes: the last
/// picture stays from here on, before the others' parts lose theirs.
pub fn leaving() {
    if child().is_some() || players() < 2 || !crate::flow::leave_asked() {
        return;
    }
    let mut j = JOIN.lock().unwrap();
    if j.path == Way::No {
        (j.path, j.since, j.there) = (Way::Back, j.now, None);
    }
}

/// Player 1 leaves the lobby (flow.rs): back to the Match screen.
pub fn going_back() {
    let mut j = JOIN.lock().unwrap();
    if j.path == Way::Out {
        return;
    }
    if j.path == Way::No {
        (j.path, j.since, j.there) = (Way::Back, j.now, None);
    }
    j.mode = Some(crate::autonav::Mode::Unsplit);
}

/// The walk back doesn't get on (autonav.rs, or it took too long): the window
/// shows the game again and player 1 goes back by hand.
pub fn by_hand() {
    println!("split: ERROR: the way back hangs, player 1 goes on by hand");
    BY_HAND.store(true, Ordering::Relaxed);
    let mut j = JOIN.lock().unwrap();
    (j.path, j.mode) = (Way::No, Some(crate::autonav::Mode::Off));
}

fn lobby(btns: &[crate::lyt::Btn]) -> bool {
    btns.iter().any(|b| b.name.starts_with("BtnChara") || b.name.starts_with("BtnName"))
}

/// The walk's next button on this screen (autonav.rs), if it has one.
pub fn walk(out: bool, names: &[&str]) -> Option<&'static str> {
    let has = |n: &str| names.contains(&n);
    // (Create Session; in Team without BtnSel2, the number of people.)
    let create = has("BtnSel1") && has("BtnOK") && !has("BtnOption") && !has("BtnSel3");
    if out && create {
        return Some("BtnOK");
    }
    if has("BtnOffline") && (if out { going_out() } else { players() == 1 }) {
        return Some("BtnOffline");
    }
    if out { (going_out() && crate::matchscr::setup_up()).then_some("BtnBack") } else { create.then_some("BtnBack") }
}

/// REVS_FAKE_PADS=N (tests): N controllers counted as connected, which join
/// with the keys 1-N (their ids from FAKE_PAD on).
const FAKE_PAD: u32 = 1000;
/// Presented frames, for `REVS_PADS`.
static FRAME: AtomicU64 = AtomicU64::new(0);

/// What a scripted controller does (`REVS_PADS`).
pub enum FakePad {
    Event(Input),
    /// Unplugged.
    Drop,
}

/// REVS_PADS=F:N:EVENT;... (tests, player 1's process): from presented frame
/// F, controller N (1-`REVS_FAKE_PADS`, the ones that joined; a higher number
/// is one plugged in later) sends EVENT as a real one would: `a+` / `a-` (a
/// button down / up, SDL names), `leftx=0.9` (an axis), or `drop`
/// (unplugged). `R30` as F: 30 frames after player 1's first results opened.
/// What is due now, with the controller's id.
pub fn scripted_pads() -> Vec<(u32, FakePad)> {
    static SCRIPT: OnceLock<Mutex<Vec<(u64, u32, String)>>> = OnceLock::new();
    let script = SCRIPT.get_or_init(|| {
        let v = std::env::var("REVS_PADS").unwrap_or_default();
        let parse = |e: &str| {
            let mut it = e.trim().splitn(3, ':');
            Some((crate::input::script_time(it.next()?)?, it.next()?.parse::<u32>().ok()?, it.next()?.to_string()))
        };
        let on = child().is_none();
        Mutex::new(v.split(';').filter(|e| on && !e.trim().is_empty()).filter_map(parse).collect())
    });
    let now = FRAME.load(Ordering::Relaxed);
    let mut out = Vec::new();
    script.lock().unwrap().retain(|(f, n, e)| {
        if !crate::input::script_due(*f, now) {
            return true;
        }
        // (REVS_PLUG_PAD: SDL's own virtual controllers.)
        if crate::window::plug_pad::send(*n, e) {
            println!("REVS_PADS: frame {now}: controller {n} {e} (through SDL)");
            return false;
        }
        let button = |name: &str, down| crate::window::Button::from_string(name).map(|b| FakePad::Event(Input::Pad(b, down)));
        let what = if e == "drop" {
            Some(FakePad::Drop)
        } else if let Some((a, v)) = e.split_once('=') {
            let v = v.parse::<f32>().unwrap_or(0.0).clamp(-1.0, 1.0);
            crate::window::Axis::from_string(a).map(|a| FakePad::Event(Input::Axis(a, (v * 32767.0) as i16)))
        } else {
            e.strip_suffix('+').and_then(|b| button(b, true)).or_else(|| e.strip_suffix('-').and_then(|b| button(b, false)))
        };
        println!("REVS_PADS: frame {now}: controller {n} {e}{}", if what.is_none() { " (not understood)" } else { "" });
        out.extend(what.map(|w| (FAKE_PAD + n.saturating_sub(1), w)));
        false
    });
    out
}

/// The simulated controllers' ids (`REVS_FAKE_PADS`).
pub fn fake_ids() -> Vec<u32> {
    (0..fake_pads() as u32).map(|i| FAKE_PAD + i).collect()
}

fn fake_pads() -> usize {
    std::env::var("REVS_FAKE_PADS").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Player 1 can't start the match yet: a split-screen player isn't in the
/// session (still starting, or gone). A match started with a place empty is
/// ended by the game as soon as it loads.
pub fn waiting() -> bool {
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

/// Player 1, every pass (input.rs): opens and closes the joining, ends the
/// split-screen on the main menu, and returns what to draw.
pub fn screen(btns: &[crate::lyt::Btn], now: f64) -> Vec<crate::gfx::Ui> {
    if child().is_some() {
        return Vec::new();
    }
    let main_menu = btns.iter().any(|b| b.name == "BtnOffline");
    let (setup, setup_up) = (crate::matchscr::setup_shown(), crate::matchscr::setup_up());
    let (open, path, in_lobby) = {
        let mut j = JOIN.lock().unwrap();
        j.now = now;
        if let Some(m) = j.mode.take() {
            crate::autonav::restart(m);
        }
        (j.open, j.path, j.in_lobby)
    };
    if players() > 1 {
        if main_menu && (in_lobby || path == Way::Back) || path == Way::Back && setup_up {
            end(path == Way::Back);
        } else if lobby(btns) && !setup {
            let mut j = JOIN.lock().unwrap();
            j.in_lobby = true;
            if path == Way::Out && now - *j.there.get_or_insert(now) > LOBBY_IN {
                j.path = Way::No;
                println!("split: the lobby is up after {:.1} s", now - j.since);
            }
        }
    } else if setup {
        if path == Way::Back && setup_up {
            JOIN.lock().unwrap().path = Way::No;
            crate::autonav::restart(crate::autonav::Mode::Off);
        }
        if !open {
            JOIN.lock().unwrap().open = true;
            let mut owners = OWNERS.lock().unwrap();
            if owners.is_empty() {
                owners.push(LAST.load(Ordering::Relaxed));
            }
            println!("split: the Match screen, {} joined, player 1 on {}", owners.len(), if owners[0] == KEYBOARD { "the keyboard" } else { "a controller" });
        }
    } else if open && path == Way::No && (main_menu || crate::lyt::roots().iter().any(|r| r == "Sub_lytHealthBar")) {
        JOIN.lock().unwrap().open = false;
        OWNERS.lock().unwrap().clear();
        crate::notice::pad_back();
        crate::matchscr::fit(1);
    }
    if players() > 1 && all_lost() {
        // Nobody else is left (or their programs can't start): back.
        match path {
            Way::Out => cancel("everyone else's game closed"),
            Way::No if !BY_HAND.load(Ordering::Relaxed) && crate::matchscr::host_up() => {
                println!("split: everyone else's game closed, back to the Match screen");
                going_back();
            }
            _ => {}
        }
    }
    if path != Way::No && now - JOIN.lock().unwrap().since > if path == Way::Out { PATH_TIME } else { BACK_TIME } {
        if path == Way::Out {
            cancel("it took too long");
        } else {
            by_hand();
        }
    }
    let late = now - JOIN.lock().unwrap().late_at;
    if path == Way::No && players() > 1 && late < LATE && crate::matchscr::host_up() {
        return crate::matchscr::late_ui((late.min(LATE - late) / 0.2).clamp(0.0, 1.0) as f32);
    }
    if path == Way::No && players() == 1 && setup_up {
        let owners = OWNERS.lock().unwrap();
        let free = confirm_kinds(ATTACHED.lock().unwrap().iter().filter(|w| !owners.contains(w)).map(|&w| crate::pads::kind_of(w)));
        if !free.is_empty() && owners.len() < MAX_PLAYERS as usize && owners.first() != Some(&NOBODY) {
            return crate::matchscr::join_hint(owners.len() as u32, &free);
        }
    }
    Vec::new()
}

/// A part whose game is still starting (for 2: the right number).
const JOINING: crate::lang::Word = [
    "Player 2 is joining...",
    "Le joueur 2 arrive...",
    "El jugador 2 est\u{e1} entrando...",
    "玩家 2 正在加入...",
    "玩家 2 正在加入...",
];

/// What to show in player `p`'s part of the window while it has no picture
/// (gfx.rs): starting, or gone.
pub fn status(p: u32) -> String {
    if gone(p) {
        crate::matchscr::gone_line(p)
    } else {
        crate::lang::pick(&JOINING).replace('2', &p.to_string())
    }
}
