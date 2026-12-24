//! The match's loading screen shown with 8 rows (8 players; `--players` past
//! 4), and with fewer than 4. With 4 players, or a team battle, it is left
//! alone. Just before the screen is drawn, the game's 4 rows are moved to their
//! places among 8 tighter rows; after it, row 4's parts are drawn again for
//! players 5-8 with their contents, then given back their own. The extra
//! drawings are kept out of lyt.rs's lists (`lyt::set_quiet`): they are
//! pictures, not buttons.
//!
//! (The other screens with a row per player are the port's own now: the Match
//! screen, matchscr.rs; Total Results and Player Kills, results.rs. What they
//! share with this one is here: the records, the texts, the "P1".."P8".)
//!
//! ## The match's loading screen
//!
//! `BioVS_Hdl_LocLoad` (its OnFrame marks the frame) lists the players in
//! `GrpEntryInfo` as rows of the same kind of parts (`Img1P`, `MessName1P`,
//! `ImgIconChara1P`, `ImgIconAntn1P`...), 42 points apart. With more players
//! all 8 go in its window 21 points apart, the way Training's setup does;
//! rows 5-8 show their names and the character each one's record says
//! (`loading`). With 2-3 players the rows of players not there are hidden.
//! (After a Match screen loadscr.rs shows its own page instead of this one; it is
//! seen if that page ends early.)

use crate::{Cpu, Host};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// `BioVS_CommonData` (static) and its player records: +0x402 your own
/// player (i8), +0x404 4 records of 24 bytes: +0 name (C string), +0x10
/// score, +0x14 player (u8), +0x16 character (u8).
pub const COMMON: u32 = 0x391620;
pub const MY_IDX: u32 = 0x402;
pub const INFO: u32 = 0x404;
pub const INFO_SIZE: u32 = 24;
/// `BioVS_CommonData::Str2WStr(const char*)`: a name as the layout's text.
const STR2WSTR: u32 = 0x90270;
/// The name of a record (`INFO`) as the game shows it.
pub fn wide_name(h: &Host, c: &mut Cpu, record: u32) -> Vec<u16> {
    let at = crate::guest_call(c, STR2WSTR, &[COMMON, record]);
    if at == 0 {
        return Vec::new();
    }
    (0..32).map(|i| h.rd16(at + 2 * i)).take_while(|&u| u != 0).collect()
}
/// `Bio4_ResTextSys` (static) and `Get_Game(id)`.
pub const TEXT_SYS: u32 = 0x38f4dc;
pub const GET_GAME: u32 = 0x6e2c4;
/// `LYT_Cmp_Image::Set_PltNo(n)` (the image's palette at +0xac): 0 your own
/// row, 1 the others.
const IMAGE_PLT: u32 = 0x31cc4;
const IMAGE_PLT_FIELD: u32 = 0xac;
/// A `LYT_Cmp_String`'s virtual SetText(const u16*) (vtable +0x34), and
/// its text (a std::u16string at +0x94: the units, the length 12 before).
const SET_TEXT_SLOT: u32 = 0x34;
const TEXT_FIELD: u32 = 0x94;
/// Free guest memory for the port's texts (UTF-16; revs-analyze eight.rs
/// STATICS + 0x600, past the moved scores and handlers).
const TEXT_BUF: u32 = 0x0068_0600;

/// Sheet areas: the rank pictures (1st-5th the game's, 6th-8th the port's)
/// and "P1".."P4" (the game's) / "P5".."P8" (the port's).
pub fn rank_src(rank: u32) -> [u32; 4] {
    if rank <= 5 {
        [260 + 46 * (rank - 1), 174, 46, 26]
    } else {
        let (x, y) = crate::textures::RANKS_AT;
        [x + 46 * (rank - 6), y, 46, 26]
    }
}
pub fn p_src(player: u32) -> [u32; 4] {
    if player < 4 {
        [P_X + P_W * player, P_Y, P_W, 20]
    } else {
        let (x, y) = crate::textures::RESULT_LABELS_AT;
        [x + P_W * (player - 4), y, P_W, 20]
    }
}
const P_X: u32 = 213;
const P_Y: u32 = 50;
const P_W: u32 = 23;
const ICON_W: u32 = 40;


static DRAWING: AtomicBool = AtomicBool::new(false);

/// REVS_EIGHT_SHOTS=1 (test runs with --screenshot): screenshots every 12
/// frames while one of the 8-row screens (results, loading, Training's setup,
/// Player Kills) is drawn, 20 at most each time it shows up, so the names and
/// rows are caught whatever the timing.
static SHOTS: Mutex<(Vec<u64>, [(u64, u64, u32); 4])> = Mutex::new((Vec::new(), [(0, 0, 0); 4]));

/// Screen `k` (0 results, 1 loading, 2 Training's setup, 3 Player Kills) drawn now.
pub fn note_screen(h: &Host, k: usize) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("REVS_EIGHT_SHOTS").is_some()) {
        return;
    }
    let f = frame(h);
    let mut s = SHOTS.lock().unwrap();
    let (last, shot, count) = &mut s.1[k];
    if f.wrapping_sub(*last) > 30 {
        *count = 0;
        *shot = 0;
    }
    *last = f;
    if *count < 20 && f.wrapping_sub(*shot) >= 12 {
        *shot = f;
        *count += 1;
        s.0.push(f + 2);
    }
}

/// Save these frames too (melee8.rs REVS_DOWN_AT, with --screenshot).
pub fn add_shots(frames: impl Iterator<Item = u64>) {
    SHOTS.lock().unwrap().0.extend(frames);
}

/// uikit.rs: save frame `f` too (REVS_EIGHT_SHOTS).
pub fn shot_at(f: u64) -> bool {
    SHOTS.lock().unwrap().0.contains(&f)
}

/// Called with every layout root just before it is drawn (after lyt.rs).
/// True: the port drew it (the game's own draw is skipped).
pub fn on_draw(h: &Host, c: &mut Cpu) -> bool {
    let n = crate::eight::players();
    if DRAWING.load(Relaxed) {
        return false;
    }
    DRAWING.store(true, Relaxed);
    let drawn = crate::results::draw(h, c)
        || crate::matchscr::draw(h, c)
        || match n {
            4 => false,
            2 | 3 => fewer(h, c, n),
            _ => loading(h, c),
        };
    DRAWING.store(false, Relaxed);
    crate::lyt::set_quiet(false);
    drawn
}

// ---- 2-3 players ----

/// With 2-3 players the match's loading screen keeps the game's layout, but
/// the rows (and the lines after them) of players who aren't in the match are
/// hidden while it is drawn.
fn fewer(h: &Host, c: &mut Cpu, n: u32) -> bool {
    let root = c.r[0];
    let Some((rows, seps, _)) = load_rows(h, root) else { return false };
    let mut hide: Vec<u32> = rows.into_iter().skip(n as usize).flatten().chain(seps.into_iter().skip(n as usize - 1)).collect();
    hide.retain(|&o| h.rd8(o + 0x51) != 0);
    if hide.is_empty() {
        return false;
    }
    for &o in &hide {
        h.wr8(o + 0x51, 0);
    }
    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    for &o in &hide {
        h.wr8(o + 0x51, 1);
    }
    true
}

pub fn children(h: &Host, o: u32) -> Vec<u32> {
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids == 0 || n >= 256 {
        return Vec::new();
    }
    (0..n).map(|i| h.rd32(kids + 4 * i)).collect()
}

fn src_of(h: &Host, o: u32) -> [u32; 4] {
    [0x98, 0x9c, 0xa0, 0xa4].map(|k| h.rd32(o + k))
}

fn set_src(h: &Host, o: u32, src: [u32; 4]) {
    for (k, v) in [0x98, 0x9c, 0xa0, 0xa4].into_iter().zip(src) {
        h.wr32(o + k, v);
    }
}

/// Player `p`'s (4-7) name (eight.rs `bot_name`: "COM n" as the game
/// numbers its COMs) at `at`, in its 0x40 bytes.
fn write_name(h: &Host, c: &mut Cpu, at: u32, p: u32) -> String {
    let name = crate::eight::bot_name(h, c, p);
    write_utf16_units(h, at, &name[..name.len().min(31)]);
    String::from_utf16_lossy(&name)
}

pub fn set_text(h: &Host, c: &mut Cpu, o: u32, text: u32) {
    let f = h.rd32(h.rd32(o) + SET_TEXT_SLOT);
    crate::guest_call(c, f, &[o, text]);
}

// ---- Training's setup ----

/// `BioVS_Hdl_TraSetUp::OnRender`: noted with the frame, so the shared
/// layout is only changed on Training's screen.
pub const TRA_RENDER: u32 = 0x1981a0;
static TRA_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
/// The rows' first middle and step (in the window, y 84 to 253); pictures'
/// scale ("Pn" a little larger, to stay readable).
const TRA_SCALE: f32 = 0.72;
const TRA_LABEL_SCALE: f32 = 0.85;
/// The game's rows: the first one's middle and the step.

/// A 4-row screen's rows spread to 8: the game's first row's middle and its
/// step, the port's.
#[derive(Clone, Copy)]
struct Grid {
    orig_mid: f32,
    orig_step: f32,
    mid: f32,
    step: f32,
}
/// The signal backing and separator pictures (sheet areas).
const ANTENNA_SRC: [u32; 4] = [320, 34, 21, 16];
const SEPARATOR_SRC: [u32; 4] = [3, 419, 320, 3];

fn frame(h: &Host) -> u64 {
    h.gfx.as_ref().map_or(0, |g| g.frames)
}

/// The character on a setup's button: the portraits sit 42 texels apart on
/// the sheet, 42 x 28.
pub fn portrait(h: &Host, button: u32) -> Option<usize> {
    let pic = children(h, button).into_iter().map(|k| src_of(h, k)).find(|s| s[2..] == [42, 28] && s[0] % 42 == 0)?;
    Some((pic[0] / 42) as usize)
}

pub fn on_tra_render(h: &Host) {
    TRA_FRAME.store(frame(h), Relaxed);
}

/// Training's setup is being drawn.
pub fn training_setup(h: &Host) -> bool {
    frame(h).wrapping_sub(TRA_FRAME.load(Relaxed)) <= 2
}

/// Each part's first place and size (x, y, w, h) and touch area, for the
/// layout in `ORIG_OF` (kept while it is the same layout).
/// A part's place and size, its touch area and its release area (x, y, w, h).
type Orig = ([i32; 4], [i32; 4], [i32; 4]);
static ORIG: Mutex<Option<HashMap<u32, Orig>>> = Mutex::new(None);
static ORIG_OF: AtomicU32 = AtomicU32::new(0);

/// The row (0-3) of a Training setup part: names end in "<n>P" (or
/// "<n>PA" / "<n>PB").
fn tra_row_of(name: &str) -> Option<usize> {
    let s = name.strip_suffix('A').or_else(|| name.strip_suffix('B')).unwrap_or(name);
    let d = s.strip_suffix('P')?.chars().last()?.to_digit(10)?;
    (1..=4).contains(&d).then(|| d as usize - 1)
}

/// Notes a part's (and what is in it) first place, size and touch area.
fn remember(h: &Host, orig: &mut HashMap<u32, Orig>, o: u32, depth: u32) {
    if o == 0 || depth > 8 {
        return;
    }
    orig.entry(o).or_insert_with(|| {
        let at = |b: u32| [b, b + 4, b + 8, b + 12].map(|k| h.rd32(o + k) as i32);
        (at(0x3c), at(0xb0), at(0xc4))
    });
    for k in children(h, o) {
        remember(h, orig, k, depth + 1);
    }
}

/// Game row `from`'s parts to row `slot` of 8: each part keeps its middle's
/// x, its middle's height in the row is scaled, pictures and buttons get
/// smaller (texts keep their size).
fn tra_place_row(h: &Host, orig: &HashMap<u32, Orig>, g: Grid, parts: &[u32], from: usize, slot: usize) {
    let (om, nm) = (g.orig_mid + g.orig_step * from as f32, g.mid + g.step * slot as f32);
    for &o in parts {
        let Some(&([x, y, w, hh], ..)) = orig.get(&o) else { continue };
        let name = crate::lyt::name_of(h, o);
        let text = name.starts_with("Mess");
        let s = if text { 1.0 } else if name == format!("Img{}P", from + 1) { TRA_LABEL_SCALE } else { TRA_SCALE };
        let (cx, cy) = (x as f32 + w as f32 / 2.0, nm + (y as f32 + hh as f32 / 2.0 - om) * TRA_SCALE);
        let (nw, nh) = (w as f32 * s, hh as f32 * s);
        let at = [cx - nw / 2.0, cy - nh / 2.0];
        set_rect(h, orig, o, at, s, !text, 0);
    }
}

fn tra_place_separator(h: &Host, orig: &HashMap<u32, Orig>, g: Grid, o: u32, k: usize) {
    let Some(&([x, _, _, hh], ..)) = orig.get(&o) else { return };
    let y = g.mid + g.step * k as f32 + g.step / 2.0 - hh as f32 / 2.0;
    set_rect(h, orig, o, [x as f32, y], 1.0, false, 0);
}

/// Puts a part's top left at `at` and, with `sized`, its size at `s` times
/// the first one; what is in it keeps its place in it, scaled. A touch area
/// that covered the part covers it again.
fn set_rect(h: &Host, orig: &HashMap<u32, Orig>, o: u32, at: [f32; 2], s: f32, sized: bool, depth: u32) {
    let Some(&([x, y, w, hh], hit, hit2)) = orig.get(&o) else { return };
    if depth > 8 {
        return;
    }
    let (nx, ny) = (at[0].round() as i32, at[1].round() as i32);
    let (dx, dy) = (nx - h.rd32(o + 0x3c) as i32, ny - h.rd32(o + 0x40) as i32);
    for (offs, d) in [([0x30, 0x3c, 0x58, 0x64], dx), ([0x34, 0x40, 0x5c, 0x68], dy)] {
        for off in offs {
            h.wr32(o + off, (h.rd32(o + off) as i32 + d) as u32);
        }
    }
    let (nw, nh) = if sized { ((w as f32 * s).round() as i32, (hh as f32 * s).round() as i32) } else { (w, hh) };
    if sized {
        for (k, v) in [(0x44, nw), (0x6c, nw), (0x48, nh), (0x70, nh)] {
            h.wr32(o + k, v as u32);
        }
    }
    if hit == [x, y, w, hh] && w > 0 {
        for (k, v) in [(0xb0, nx), (0xb4, ny), (0xb8, nw), (0xbc, nh)] {
            h.wr32(o + k, v as u32);
        }
        // The release area (a button fires when let go in it: the touch
        // area and a margin) goes with it: else a moved button pressed
        // where it is now never fired if that is out of its first place's.
        let m = [x - hit2[0], y - hit2[1], hit2[2] - w, hit2[3] - hh];
        if hit2[2] > 0 && m.iter().all(|&v| (0..=64).contains(&v)) {
            for (k, v) in [(0xc4, nx - m[0]), (0xc8, ny - m[1]), (0xcc, nw + m[2]), (0xd0, nh + m[3])] {
                h.wr32(o + k, v as u32);
            }
        }
    }
    for k in children(h, o) {
        if let Some(&([kx, ky, ..], ..)) = orig.get(&k) {
            let kat = [nx as f32 + (kx - x) as f32 * s, ny as f32 + (ky - y) as f32 * s];
            set_rect(h, orig, k, kat, s, sized, depth + 1);
        }
    }
}

/// A text part's text (UTF-16 units).
pub fn text_of(h: &Host, o: u32) -> Vec<u16> {
    let data = h.rd32(o + TEXT_FIELD);
    if data == 0 {
        return Vec::new();
    }
    let len = h.rd32(data.wrapping_sub(12)).min(256);
    (0..len).map(|i| h.rd16(data + 2 * i)).collect()
}

pub fn write_utf16_units(h: &Host, at: u32, units: &[u16]) {
    for (i, &u) in units.iter().chain([0u16].iter()).enumerate() {
        h.wr8(at + 2 * i as u32, u as u8);
        h.wr8(at + 2 * i as u32 + 1, (u >> 8) as u8);
    }
}

// ---- The match's loading screen ----

/// `BioVS_Hdl_LocLoad::OnFrame` (the screen before every match, Single
/// Player and Local Match; its OnRender isn't called): noted with the frame,
/// as Training's setup.
pub const LOAD_RENDER: u32 = 0xb1988;
static LOAD_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
/// `GrpEntryInfo` (a window from y 45 to 214): the game's 4 rows' middles
/// from 67, 42 apart; the port's 8 rows 21 apart about the same middle.
const LOAD_GRID: Grid = Grid { orig_mid: 67.0, orig_step: 42.0, mid: 56.5, step: 21.0 };

pub fn on_load_render(h: &Host) {
    if frame(h).wrapping_sub(LOAD_FRAME.load(Relaxed)) > 1 {
        crate::texload::match_loading(h);
    }
    LOAD_FRAME.store(frame(h), Relaxed);
    crate::loadscr::loading();
}


/// The loading screen's layout root as last drawn by the port, and when.
/// The game stops calling OnFrame as it leaves the screen, but draws it on
/// through the fade-out: while that root is drawn frame after frame it is
/// still the loading screen (else the fade-out showed the game's 4 rows).
static LOAD_ROOT: AtomicU32 = AtomicU32::new(0);
static LOAD_DRAWN: AtomicU64 = AtomicU64::new(u64::MAX);

/// The loading screen's rows (`BtnTeam1P`, `Img1P`, `ImgFrnd1P`,
/// `MessName1P`, `ImgIconChara1P`, `ImgIconAntn1P`.., with the faint signal
/// backing where there is one, by its place) and its separators, top down,
/// and their group; None if this isn't it, or it shows teams.
fn load_rows(h: &Host, root: u32) -> Option<([Vec<u32>; 4], Vec<u32>, u32)> {
    let f = frame(h);
    let fading = LOAD_ROOT.load(Relaxed) == root && f.wrapping_sub(LOAD_DRAWN.load(Relaxed)) <= 2;
    if f.wrapping_sub(LOAD_FRAME.load(Relaxed)) > 1 && !fading {
        return None;
    }
    LOAD_ROOT.store(root, Relaxed);
    LOAD_DRAWN.store(f, Relaxed);
    let grp = crate::lyt::find(h, root, "GrpEntryInfo", 0).filter(|&g| h.rd8(g + 0x51) != 0)?;
    let kids = children(h, grp);
    let shown = |o: u32| h.rd8(o + 0x51) != 0;
    if kids.iter().any(|&k| crate::lyt::name_of(h, k).starts_with("BtnTeam") && shown(k)) {
        return None;
    }
    let mut rows: [Vec<u32>; 4] = Default::default();
    let mut seps = Vec::new();
    for &k in &kids {
        if let Some(n) = tra_row_of(&crate::lyt::name_of(h, k)) {
            rows[n].push(k);
        } else if src_of(h, k) == ANTENNA_SRC {
            let mid = h.rd32(k + 0x40) as i32 as f32 + h.rd32(k + 0x48) as i32 as f32 / 2.0;
            let r = ((mid - LOAD_GRID.orig_mid) / LOAD_GRID.orig_step).round();
            if (0.0..4.0).contains(&r) {
                rows[r as usize].push(k);
            }
        } else if src_of(h, k) == SEPARATOR_SRC {
            seps.push(k);
        }
    }
    seps.sort_by_key(|&o| h.rd32(o + 0x40) as i32);
    rows.iter().all(|r| !r.is_empty()).then_some((rows, seps, grp))
}

/// The loading screen with 5-8 players: the game's 4 rows and players 5-8's
/// in its window, 8 rows 21 points apart (pictures 0.72 of their size, as
/// Training's setup). Rows 5-8 are row 4's parts drawn again: "P5".."P8",
/// their names (as the results), the character the player's record says (what
/// its own model loads as: eight.rs `record_char`) and the signal icon of
/// your own row (as the game shows its computer players'). The game shows no outfit colours here, so no balls (colorui.rs).
fn loading(h: &Host, c: &mut Cpu) -> bool {
    let root = c.r[0];
    let Some((rows, seps, group)) = load_rows(h, root) else { return false };
    note_screen(h, 1);
    let shown = |o: u32| h.rd8(o + 0x51) != 0;
    let find = |name: &str| rows[3].iter().copied().find(|&o| crate::lyt::name_of(h, o) == format!("{name}4P"));
    let (Some(label), Some(name), Some(icon)) = (find("Img"), find("MessName"), find("ImgIconChara")) else { return false };
    let antenna = find("ImgIconAntn");

    let mut guard = ORIG.lock().unwrap();
    if ORIG_OF.swap(group, Relaxed) != group || guard.is_none() {
        *guard = Some(HashMap::new());
    }
    let orig = guard.as_mut().unwrap();
    for &o in rows.iter().flatten().chain(&seps) {
        remember(h, orig, o, 0);
    }
    for (r, parts) in rows.iter().enumerate() {
        tra_place_row(h, orig, LOAD_GRID, parts, r, r);
    }
    for (k, &s) in seps.iter().enumerate() {
        tra_place_separator(h, orig, LOAD_GRID, s, k);
    }

    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    crate::lyt::set_quiet(true);
    let n = crate::eight::others() + 1;
    let saved_label = (src_of(h, label), h.rd32(label + IMAGE_PLT_FIELD));
    let saved_icon = src_of(h, icon);
    let saved_name = (text_of(h, name), [0x9c, 0xa0, 0xa4, 0xa8].map(|k| h.rd32(name + k)));
    let saved_antenna = antenna.map(|a| src_of(h, a));
    // The others' name colour: the one most rows 1-4 have (only your own
    // row's differs; the palette numbers aren't the results' here).
    let part = |r: usize, name: &str| rows[r].iter().copied().find(|&o| crate::lyt::name_of(h, o) == format!("{name}{}P", r + 1));
    let colours: Vec<(usize, [u32; 4])> = (0..4).filter_map(|r| part(r, "MessName").map(|o| (r, [0x9c, 0xa0, 0xa4, 0xa8].map(|k| h.rd32(o + k))))).collect();
    let others_colour = colours.iter().map(|e| e.1).max_by_key(|c| colours.iter().filter(|d| d.1 == *c).count()).unwrap_or(saved_name.1);
    // Their signal icon: your own row's (the game gives its computer
    // players the same: full bars in a Local Match, none in Training).
    let own_row = colours.iter().find(|e| e.1 != others_colour).map(|e| e.0);
    let bot_antenna = own_row.and_then(|r| part(r, "ImgIconAntn")).map(|a| src_of(h, a)).or(saved_antenna);
    let mut chars = Vec::new();
    for p in 4..n {
        set_src(h, label, p_src(p));
        crate::guest_call(c, IMAGE_PLT, &[label, 1]);
        let ch = crate::eight::record_char(h, c, p).or_else(|| crate::eight::bot_char(p)).unwrap_or_else(|| crate::eight::tra_char(p));
        set_src(h, icon, [ch * ICON_W, 0, ICON_W, 26]);
        if let (Some(a), Some(src)) = (antenna, bot_antenna) {
            set_src(h, a, src);
        }
        let buf = TEXT_BUF + 0x40 * (p - 4);
        let shown_name = write_name(h, c, buf, p);
        chars.push((p + 1, ch, shown_name));
        set_text(h, c, name, buf);
        for (k, v) in [0x9c, 0xa0, 0xa4, 0xa8].into_iter().zip(others_colour) {
            h.wr32(name + k, v);
        }
        tra_place_row(h, orig, LOAD_GRID, &rows[3], 3, p as usize);
        for &o in &rows[3] {
            if shown(o) {
                crate::guest_call(c, crate::lyt::DRAW, &[o]);
            }
        }
    }
    if let Some(&s) = seps.last() {
        for k in seps.len()..n as usize - 1 {
            tra_place_separator(h, orig, LOAD_GRID, s, k);
            crate::guest_call(c, crate::lyt::DRAW, &[s]);
        }
        tra_place_separator(h, orig, LOAD_GRID, s, seps.len() - 1);
    }
    // Row 4 back as the game made it (at its place among the 8).
    tra_place_row(h, orig, LOAD_GRID, &rows[3], 3, 3);
    set_src(h, label, saved_label.0);
    h.wr32(label + IMAGE_PLT_FIELD, saved_label.1);
    set_src(h, icon, saved_icon);
    if let (Some(a), Some(src)) = (antenna, saved_antenna) {
        set_src(h, a, src);
    }
    let buf = TEXT_BUF + 0x100;
    write_utf16_units(h, buf, &saved_name.0);
    set_text(h, c, name, buf);
    for (k, v) in [0x9c, 0xa0, 0xa4, 0xa8].into_iter().zip(saved_name.1) {
        h.wr32(name + k, v);
    }
    load_log(h, &chars);
    true
}

/// REVS_EIGHT_LOAD=1 (research): players 5-8's characters on the loading
/// screen, when it shows up and when they change.
fn load_log(h: &Host, chars: &[(u32, u32, String)]) {
    static LAST: Mutex<(u64, Vec<(u32, u32, String)>)> = Mutex::new((0, Vec::new()));
    if std::env::var_os("REVS_EIGHT_LOAD").is_none() {
        return;
    }
    let mut last = LAST.lock().unwrap();
    let f = frame(h);
    if last.1 != chars || f.wrapping_sub(last.0) > 5 {
        println!("rows8: loading screen f{f}: (player, character, name) {chars:?}");
        last.1 = chars.to_vec();
    }
    last.0 = f;
}
