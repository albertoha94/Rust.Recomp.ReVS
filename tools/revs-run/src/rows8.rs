//! 8 players (0.4, `--players` past 4): the game's 4-row screens shown with
//! 8 rows (Total Results, Player Kills, Training's setup, the match's loading
//! screen). With 4 players, or a team battle, they are left alone. All work
//! the same way:
//! just before the screen is drawn, the game's 4 rows are moved to their
//! places among 8 tighter rows; after it, row 4's parts are drawn again for
//! players 5-8 with their contents, then given back their own. The extra
//! drawings are kept out of lyt.rs's lists (`lyt::set_quiet`): they are
//! pictures, not buttons.
//!
//! ## Total Results
//!
//! `BioVS_Hdl_GameResult1::OnInit` fills the page (`Sub_lytRsltInfo1`) once,
//! for 4 players: it ranks them (unrolled for 4) from the 24-byte records
//! `BioVS_CommonData::GetVSPlayerInfo(0..3)` and fills 4 rows of loose parts,
//! 42 points apart: the rank (`Img1st`..`Img4th` in `SingleInfo`), the "Pn"
//! picture (`ImgP1`..`4`), the name (`InfoP1Name`..), the character
//! (`ImgIconChara1`..) and the score (`InfoScore1`.., with a panel after it).
//!
//! With more players the port takes over the layout, every frame, just
//! before the page is drawn: all players are ranked by score (players 5-8's
//! from the moved score array, revs-analyze eight.rs SCORE), the game's 4
//! rows go to their players' places among 8 rows 22 points apart (pictures a
//! little smaller), with that place's rank picture ("6th".."8th" are the
//! port's, textures.rs). After the page is drawn, row 4's parts are drawn
//! again for players 5-8: their rank, "P5".."P8" (textures.rs), their name
//! (eight.rs `bot_name`: "COM n", numbered after the game's own COMs),
//! the character each one played (its own model, eight.rs `bot_char`:
//! Training's pick on rows 5-8, the Local Match host's records) and score;
//! then row 4 gets its own name and score back.
//!
//! Rows 5-8's portraits are noted (`extra_icons`) for colorui.rs's outfit
//! balls: the colour each one wore (twins.rs).
//!
//! (Training's setup, the fourth of these screens, is the Match screen now:
//! matchscr.rs.)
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
const COMMON: u32 = 0x391620;
const MY_IDX: u32 = 0x402;
const INFO: u32 = 0x404;
const INFO_SIZE: u32 = 24;
/// `BioVS_CommonData::Str2WStr(const char*)`: a name as the layout's text.
const STR2WSTR: u32 = 0x90270;
/// `Bio4_ResTextSys` (static) and `Get_Game(id)`; text 4 is the score's format.
pub const TEXT_SYS: u32 = 0x38f4dc;
pub const GET_GAME: u32 = 0x6e2c4;
const SCORE_FORMAT: u32 = 4;
/// `SLYT_StringCtrl::Set(LYT_Cmp_String*, format, 1, value)`.
const STRING_SET: u32 = 0x50574;
/// `LYT_Cmp_String::Set_PltNo(n)` and `LYT_Cmp_Image::Set_PltNo(n)` (the
/// image's palette at +0xac): 0 your own row, 1 the others.
const STRING_PLT: u32 = 0x32408;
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
fn rank_src(rank: u32) -> [u32; 4] {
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

/// The 8 rows: the first one's middle, the step, and each part's place
/// (x, width, height; pictures 0.82 of the game's size).
/// (They fit in the page's window, y 48 to 251, as it is.)
const ROW_MID: i32 = 70;
const ROW_STEP: i32 = 22;
const RANK_BOX: (i32, i32, i32) = (104, 38, 21);
const P_BOX: (i32, i32, i32) = (153, 20, 17);
const ICON_BOX: (i32, i32, i32) = (298, 33, 21);

static DRAWING: AtomicBool = AtomicBool::new(false);

/// REVS_EIGHT_SHOTS=1 (test runs with --screenshot): screenshots every 12
/// frames while one of the 8-row screens (results, loading, Training's setup,
/// Player Kills) is drawn, 20 at most each time it shows up, so the names and
/// rows are caught whatever the timing.
static SHOTS: Mutex<(Vec<u64>, [(u64, u64, u32); 4])> = Mutex::new((Vec::new(), [(0, 0, 0); 4]));

/// Screen `k` (0 results, 1 loading, 2 Training's setup, 3 Player Kills) drawn now.
fn note_screen(h: &Host, k: usize) {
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

/// Total Results' rows 5-8 portraits as last drawn (the frame; player,
/// character, the player it borrows from, place): lyt.rs doesn't list them
/// (quiet), colorui.rs puts the outfit balls on them.
static EXTRA_ICONS: Mutex<(u64, Vec<(u32, usize, u32, [f32; 4])>)> = Mutex::new((0, Vec::new()));

/// Rows 5-8's portraits on Total Results, if drawn in the last 2 frames.
pub fn extra_icons(h: &Host) -> Vec<(u32, usize, u32, [f32; 4])> {
    let e = EXTRA_ICONS.lock().unwrap();
    if frame(h).wrapping_sub(e.0) <= 1 { e.1.clone() } else { Vec::new() }
}

/// One of the game's rows: its parts.
#[derive(Clone, Copy)]
struct Row {
    rank: u32,
    p: u32,
    name: u32,
    icon: u32,
    score: u32,
    /// The part after the score (drawn with it).
    panel: u32,
}

/// Called with every layout root just before it is drawn (after lyt.rs).
/// True: the port drew it (the game's own draw is skipped).
pub fn on_draw(h: &Host, c: &mut Cpu) -> bool {
    let n = crate::eight::players();
    if DRAWING.load(Relaxed) {
        return false;
    }
    DRAWING.store(true, Relaxed);
    let drawn = crate::matchscr::draw(h, c)
        || match n {
            4 => false,
            2 | 3 => fewer(h, c, n),
            _ => results(h, c) || player_kills(h, c) || loading(h, c),
        };
    DRAWING.store(false, Relaxed);
    crate::lyt::set_quiet(false);
    drawn
}

fn results(h: &Host, c: &mut Cpu) -> bool {
    let root = c.r[0];
    let Some(page) = crate::lyt::find(h, root, "Sub_lytRsltInfo1", 0) else { return false };
    let single = crate::lyt::find(h, page, "SingleInfo", 0);
    if h.rd8(page + 0x51) == 0 || single.map_or(true, |s| h.rd8(s + 0x51) == 0) {
        return false;
    }
    let Some(rows) = game_rows(h, page) else { return false };
    note_screen(h, 0);
    // Whose each game row is (its "Pn" picture), and everyone's score.
    let row_player: Vec<u32> = rows.iter().map(|r| (h.rd32(r.p + 0x98).wrapping_sub(P_X)) / P_W).collect();
    if row_player.iter().any(|&p| p > 3) {
        return false;
    }
    let n = crate::eight::others() + 1;
    let info = |p: u32| (0..4).map(|i| COMMON + INFO + INFO_SIZE * i).find(|&a| h.rd8(a + 0x14) as u32 == p);
    let score = |p: u32| -> i32 {
        match (p < 4).then(|| info(p)).flatten() {
            Some(a) => h.rd32(a + 0x10) as i32,
            None => h.rd32(revs_analyze::eight::SCORE + 4 * p) as i32,
        }
    };
    let scores: Vec<i32> = (0..n).map(score).collect();
    let mut order: Vec<u32> = (0..n).collect();
    order.sort_by_key(|&p| (-(scores[p as usize] as i64), p));
    let rank = |p: u32| 1 + scores.iter().filter(|&&s| s > scores[p as usize]).count() as u32;
    let slot = |p: u32| order.iter().position(|&q| q == p).unwrap() as i32;
    research_once(h, &scores, &row_player);

    // The game's rows: to their players' places.
    for (r, &p) in rows.iter().zip(&row_player) {
        place_row(h, r, slot(p));
        set_src(h, r.rank, rank_src(rank(p)));
    }
    separators(h, page, |o, k| place(h, o, None, ROW_MID + ROW_STEP * k + ROW_STEP / 2 - 1, None));

    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    crate::lyt::set_quiet(true);
    // Players 5..n: row 4's parts again.
    let t = rows[3];
    let saved_p = src_of(h, t.p);
    let saved_icon = src_of(h, t.icon);
    let saved_rank = src_of(h, t.rank);
    let saved_p_plt = h.rd32(t.p + IMAGE_PLT_FIELD);
    crate::guest_call(c, IMAGE_PLT, &[t.p, 1]);
    let fmt = crate::guest_call(c, GET_GAME, &[TEXT_SYS, SCORE_FORMAT]);
    let mut icons = Vec::new();
    for p in 4..n {
        set_src(h, t.rank, rank_src(rank(p)));
        set_src(h, t.p, p_src(p));
        // The character they were drawn as: their own model's (eight.rs
        // `bot_char`), else the model of player `like` they borrowed.
        let me = h.rd8(COMMON + MY_IDX) as i8 as u32;
        let like = crate::eight::drawn_like(p, me).unwrap_or(1 + (p - 4) % 3);
        if let Some(ch) = crate::eight::bot_char(p).or_else(|| info(like).map(|a| h.rd8(a + 0x16) as u32)) {
            set_src(h, t.icon, [ch * ICON_W, 0, ICON_W, 26]);
        }
        let buf = TEXT_BUF + 0x40 * (p - 4);
        write_name(h, c, buf, p);
        set_text(h, c, t.name, buf);
        crate::guest_call(c, STRING_PLT, &[t.name, 1]);
        crate::guest_call(c, STRING_SET, &[t.score, fmt, 1, scores[p as usize].max(0) as u32]);
        place_row(h, &t, slot(p));
        let ch = (src_of(h, t.icon)[0] / ICON_W) as usize;
        let r = [0, 4, 8, 12].map(|k| h.rd32(t.icon + 0x3c + k) as i32 as f32);
        icons.push((p, ch, like, r));
        for o in [t.rank, t.p, t.name, t.icon, t.score, t.panel] {
            if o != 0 {
                crate::guest_call(c, crate::lyt::DRAW, &[o]);
            }
        }
    }
    *EXTRA_ICONS.lock().unwrap() = (frame(h), icons);
    // Separators 4..7 (the game has 3): the last one again.
    let mut seps = Vec::new();
    separators(h, page, |o, _| seps.push(o));
    if let Some(&s) = seps.last() {
        for k in seps.len() as i32..n as i32 - 1 {
            place(h, s, None, ROW_MID + ROW_STEP * k + ROW_STEP / 2 - 1, None);
            crate::guest_call(c, crate::lyt::DRAW, &[s]);
        }
    }
    // Row 4 back as the game made it.
    set_src(h, t.p, saved_p);
    set_src(h, t.icon, saved_icon);
    set_src(h, t.rank, saved_rank);
    h.wr32(t.p + IMAGE_PLT_FIELD, saved_p_plt);
    place_row(h, &t, slot(row_player[3]));
    if let Some(a) = info(row_player[3]) {
        let w = crate::guest_call(c, STR2WSTR, &[COMMON, a]);
        set_text(h, c, t.name, w);
        let own = h.rd8(COMMON + MY_IDX) as i8 as i32 == row_player[3] as i32;
        crate::guest_call(c, STRING_PLT, &[t.name, if own { 0 } else { 1 }]);
        crate::guest_call(c, STRING_SET, &[t.score, fmt, 1, (h.rd32(a + 0x10) as i32).max(0) as u32]);
    }
    true
}

// ---- 2-3 players ----

/// With 2-3 players the same screens keep the game's layout, but the rows
/// (and lines between them) of players who aren't in the match are hidden
/// while the screen is drawn: Total Results (ranks among the players there),
/// Player Kills, Training's setup. On the results the rows left (and their
/// lines) move down to the middle of the frame (the user's pick, option B of
/// the 2026-12-20 mock: `before_draw`).
fn fewer(h: &Host, c: &mut Cpu, n: u32) -> bool {
    let root = c.r[0];
    let mut hide: Vec<u32> = Vec::new();
    let mut ranks: Vec<(u32, [u32; 4])> = Vec::new();
    let pick_seps = |page: u32, from: i32, hide: &mut Vec<u32>| separators(h, page, |o, k| if k >= from { hide.push(o) });
    let p_of = |o: u32| (h.rd32(o + 0x98).wrapping_sub(P_X)) / P_W;
    let shown = |o: u32| o != 0 && h.rd8(o + 0x51) != 0;
    if let Some(page) = crate::lyt::find(h, root, "Sub_lytRsltInfo1", 0).filter(|&p| shown(p)) {
        let Some(rows) = game_rows(h, page) else { return false };
        let info = |p: u32| (0..4).map(|i| COMMON + INFO + INFO_SIZE * i).find(|&a| h.rd8(a + 0x14) as u32 == p);
        let score = |p: u32| info(p).map_or(0, |a| h.rd32(a + 0x10) as i32);
        let scores: Vec<i32> = (0..n).map(score).collect();
        for r in &rows {
            let p = p_of(r.p);
            if p >= n {
                hide.extend([r.rank, r.p, r.name, r.icon, r.score, r.panel]);
            } else {
                let rank = 1 + scores.iter().filter(|&&s| s > scores[p as usize]).count() as u32;
                ranks.push((r.rank, src_of(h, r.rank)));
                set_src(h, r.rank, rank_src(rank));
            }
        }
        pick_seps(page, n as i32 - 1, &mut hide);
    } else if let Some(page) = crate::lyt::find(h, root, "Sub_lytRsltInfo3", 0).filter(|&p| shown(p)) {
        let f = |name: &str| crate::lyt::find(h, page, name, 0);
        let kids = children(h, page);
        for (i, label) in ["ID_Img1st", "ID_Img2nd", "ID_Img3rd"].iter().enumerate() {
            let k = i + 1;
            let Some(p) = f(label) else { continue };
            let num = f(&format!("InfoKillNum{k}"));
            let panel = num.and_then(|m| kids.iter().position(|&x| x == m)).and_then(|j| kids.get(j + 1).copied());
            if p_of(p) >= n {
                hide.extend([Some(p), f(&format!("ImgIconChara{k}")), f(&format!("InfoP{k}Name")), num, panel].into_iter().flatten());
            }
        }
        pick_seps(page, n as i32 - 2, &mut hide);
    } else if let Some((rows, seps, _)) = load_rows(h, root) {
        // The match's loading screen: the rows of players not in it.
        for (r, parts) in rows.iter().enumerate() {
            if r as u32 >= n {
                hide.extend(parts);
            }
        }
        hide.extend(seps.into_iter().skip(n as usize - 1));
    } else {
        return false;
    }
    hide.retain(|&o| shown(o));
    if hide.is_empty() && ranks.is_empty() {
        return false;
    }
    for &o in &hide {
        h.wr8(o + 0x51, 0);
    }
    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    for &o in &hide {
        h.wr8(o + 0x51, 1);
    }
    for (o, src) in ranks {
        set_src(h, o, src);
    }
    true
}

/// The results' rows: the first one's middle and the step (Total Results 4,
/// Player Kills 3, the other players), in the frame whose middle is y 149.5
/// (48 to 251).
const TOTAL_FIRST: f32 = 86.0;
const TOTAL_PITCH: f32 = 42.0;
const KILLS_FIRST: f32 = 102.0;
const KILLS_PITCH: f32 = 48.0;
const FRAME_MID: f32 = 149.5;

/// The results' rows moved to the middle (`before_draw`) and by how much.
pub struct Moved(Vec<u32>, i32);

/// Just before a layout root is drawn (before lyt.rs notes it, so the
/// colour balls follow): with 2-3 players, Total Results' and Player Kills'
/// rows left (and the lines between them) move down to the middle of the
/// frame, until `after_draw`.
pub fn before_draw(h: &Host, root: u32) -> Moved {
    let n = crate::eight::players();
    if DRAWING.load(Relaxed) || !(2..=3).contains(&n) {
        return Moved(Vec::new(), 0);
    }
    let shown = |o: u32| o != 0 && h.rd8(o + 0x51) != 0;
    let p_of = |o: u32| (h.rd32(o + 0x98).wrapping_sub(P_X)) / P_W;
    let mut moved = Vec::new();
    let dy;
    if let Some(page) = crate::lyt::find(h, root, "Sub_lytRsltInfo1", 0).filter(|&p| shown(p)) {
        let Some(rows) = game_rows(h, page) else { return Moved(Vec::new(), 0) };
        for r in rows.iter().filter(|r| p_of(r.p) < n) {
            moved.extend([r.rank, r.p, r.name, r.icon, r.score, r.panel]);
        }
        separators(h, page, |o, k| if k < n as i32 - 1 { moved.push(o) });
        dy = centred_shift(TOTAL_FIRST, TOTAL_PITCH, n);
    } else if let Some(page) = crate::lyt::find(h, root, "Sub_lytRsltInfo3", 0).filter(|&p| shown(p)) {
        let f = |name: &str| crate::lyt::find(h, page, name, 0);
        let kids = children(h, page);
        for (i, label) in ["ID_Img1st", "ID_Img2nd", "ID_Img3rd"].iter().enumerate() {
            let k = i + 1;
            let Some(p) = f(label).filter(|&p| p_of(p) < n) else { continue };
            let num = f(&format!("InfoKillNum{k}"));
            let panel = num.and_then(|m| kids.iter().position(|&x| x == m)).and_then(|j| kids.get(j + 1).copied());
            moved.extend([Some(p), f(&format!("ImgIconChara{k}")), f(&format!("InfoP{k}Name")), num, panel].into_iter().flatten());
        }
        separators(h, page, |o, k| if k < n as i32 - 2 { moved.push(o) });
        dy = centred_shift(KILLS_FIRST, KILLS_PITCH, n - 1);
    } else {
        return Moved(Vec::new(), 0);
    }
    moved.retain(|&o| shown(o));
    moved.iter().for_each(|&o| nudge(h, o, 0, dy, 0));
    Moved(moved, dy)
}

/// After the draw: the rows back where the game keeps them.
pub fn after_draw(h: &Host, m: Moved) {
    m.0.iter().for_each(|&o| nudge(h, o, 0, -m.1, 0));
}

/// How far `rows` rows move down so that they sit in the middle of the frame.
fn centred_shift(first: f32, pitch: f32, rows: u32) -> i32 {
    (FRAME_MID - pitch * rows.saturating_sub(1) as f32 / 2.0 - first).round() as i32
}

/// The game's 4 rows, if all their parts are there.
fn game_rows(h: &Host, page: u32) -> Option<[Row; 4]> {
    let ranks = ["Img1st", "Img2nd", "Img3rd", "Img4th"];
    let kids = children(h, page);
    let mut rows = [Row { rank: 0, p: 0, name: 0, icon: 0, score: 0, panel: 0 }; 4];
    for (i, r) in rows.iter_mut().enumerate() {
        let n = i + 1;
        let f = |name: &str| crate::lyt::find(h, page, name, 0);
        let score = f(&format!("InfoScore{n}"))?;
        *r = Row {
            rank: f(ranks[i])?,
            p: f(&format!("ImgP{n}"))?,
            name: f(&format!("InfoP{n}Name"))?,
            icon: f(&format!("ImgIconChara{n}"))?,
            score,
            panel: kids.iter().position(|&k| k == score).and_then(|j| kids.get(j + 1).copied()).unwrap_or(0),
        };
    }
    Some(rows)
}

fn children(h: &Host, o: u32) -> Vec<u32> {
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids == 0 || n >= 256 {
        return Vec::new();
    }
    (0..n).map(|i| h.rd32(kids + 4 * i)).collect()
}

/// The lines between the rows (3, the page's 320 x 3 pictures), top down.
fn separators(h: &Host, page: u32, mut f: impl FnMut(u32, i32)) {
    let mut v: Vec<u32> = children(h, page).into_iter().filter(|&o| src_of(h, o) == [3, 419, 320, 3]).collect();
    v.sort_by_key(|&o| h.rd32(o + 0x40) as i32);
    for (k, o) in v.into_iter().enumerate() {
        f(o, k as i32);
    }
}

/// A row's parts, centred on row `k`'s middle.
fn place_row(h: &Host, r: &Row, k: i32) {
    let mid = ROW_MID + ROW_STEP * k;
    let pic = |o: u32, (x, w, hh): (i32, i32, i32)| place(h, o, Some(x), mid - hh / 2, Some((w, hh)));
    pic(r.rank, RANK_BOX);
    pic(r.p, P_BOX);
    pic(r.icon, ICON_BOX);
    for o in [r.name, r.score, r.panel] {
        if o != 0 {
            let hh = h.rd32(o + 0x48) as i32;
            place(h, o, None, mid - hh / 2, None);
        }
    }
}

/// Moves a part (and what is in it) so its top left is at (x, y), and gives
/// it a new size (pictures are drawn at their part's size). Part fields: x at
/// +0x30 / +0x3c / +0x58 / +0x64, y at +0x34 / +0x40 / +0x5c / +0x68, width
/// at +0x44 / +0x6c, height at +0x48 / +0x70.
fn place(h: &Host, o: u32, x: Option<i32>, y: i32, size: Option<(i32, i32)>) {
    let dx = x.map_or(0, |x| x - h.rd32(o + 0x3c) as i32);
    let dy = y - h.rd32(o + 0x40) as i32;
    nudge(h, o, dx, dy, 0);
    if let Some((w, hh)) = size {
        for (k, v) in [(0x44, w), (0x6c, w), (0x48, hh), (0x70, hh)] {
            h.wr32(o + k, v as u32);
        }
    }
}

fn nudge(h: &Host, o: u32, dx: i32, dy: i32, depth: u32) {
    if o == 0 || depth > 8 || (dx == 0 && dy == 0) {
        return;
    }
    for (offs, d) in [([0x30, 0x3c, 0x58, 0x64], dx), ([0x34, 0x40, 0x5c, 0x68], dy)] {
        for off in offs {
            h.wr32(o + off, (h.rd32(o + off) as i32 + d) as u32);
        }
    }
    for k in children(h, o) {
        nudge(h, k, dx, dy, depth + 1);
    }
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

/// REVS_EIGHT_POS=1 (research): once per results, the scores used and the
/// game rows' players (the records' scores against the moved score array).
fn research_once(h: &Host, scores: &[i32], row_player: &[u32]) {
    static SHOWN: AtomicBool = AtomicBool::new(false);
    if std::env::var_os("REVS_EIGHT_POS").is_none() || SHOWN.swap(true, Relaxed) {
        return;
    }
    let moved: Vec<i32> = (0..8).map(|p| h.rd32(revs_analyze::eight::SCORE + 4 * p) as i32).collect();
    let recs: Vec<(u8, i32, u8)> = (0..4).map(|i| COMMON + INFO + INFO_SIZE * i).map(|a| (h.rd8(a + 0x14), h.rd32(a + 0x10) as i32, h.rd8(a + 0x16))).collect();
    println!("rows8: results: scores {scores:?}; rows' players {row_player:?}; records (player, score, character) {recs:?}; moved scores {moved:?} f{}", frame(h));
}

// ---- Player Kills (results page 3) ----

/// `_tagBioVS_ScoreInfo` (your own player's, copied at the match's end) in
/// `BioVS_CommonData`: kills of each player at +0x2c (4).
const SCORE_RESULT: u32 = 0x468;
const KILLS_AT: u32 = 0x2c;
/// The kill count's text ("x %d").
const KILLS_FORMAT: u32 = 8;
/// 7 rows: the first one's middle, the step; the character picture smaller.
const KILL_MID: i32 = 78;
const KILL_STEP: i32 = 24;
const KILL_ICON: (i32, i32) = (34, 22);

/// The page's rows (the other players: 3 in the game): "Pn", character,
/// name, count and the panel after it.
#[derive(Clone, Copy)]
struct KillRow {
    p: u32,
    icon: u32,
    name: u32,
    num: u32,
    panel: u32,
}

fn player_kills(h: &Host, c: &mut Cpu) -> bool {
    let root = c.r[0];
    let Some(page) = crate::lyt::find(h, root, "Sub_lytRsltInfo3", 0) else { return false };
    if h.rd8(page + 0x51) == 0 {
        return false;
    }
    let kids = children(h, page);
    let f = |name: &str| crate::lyt::find(h, page, name, 0);
    let mut rows = Vec::new();
    for (i, label) in ["ID_Img1st", "ID_Img2nd", "ID_Img3rd"].iter().enumerate() {
        let n = i + 1;
        let (Some(p), Some(icon), Some(name), Some(num)) = (f(label), f(&format!("ImgIconChara{n}")), f(&format!("InfoP{n}Name")), f(&format!("InfoKillNum{n}"))) else { return false };
        let panel = kids.iter().position(|&k| k == num).and_then(|j| kids.get(j + 1).copied()).unwrap_or(0);
        rows.push(KillRow { p, icon, name, num, panel });
    }
    let row_player: Vec<u32> = rows.iter().map(|r| (h.rd32(r.p + 0x98).wrapping_sub(P_X)) / P_W).collect();
    if row_player.iter().any(|&p| p > 3) || rows.iter().any(|r| h.rd8(r.p + 0x51) == 0) {
        return false;
    }
    note_screen(h, 3);
    let n = crate::eight::others() + 1;
    let me = h.rd8(COMMON + MY_IDX) as i8 as u32;
    let kills = |p: u32| if p < 4 { h.rd32(COMMON + SCORE_RESULT + KILLS_AT + 4 * p) } else { crate::eight::kills(me, p) };
    let info = |p: u32| (0..4).map(|i| COMMON + INFO + INFO_SIZE * i).find(|&a| h.rd8(a + 0x14) as u32 == p);

    for (k, r) in rows.iter().enumerate() {
        kill_row_place(h, r, k as i32);
    }
    separators(h, page, |o, k| place(h, o, None, KILL_MID + KILL_STEP * k + KILL_STEP / 2 - 1, None));

    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    crate::lyt::set_quiet(true);
    let t = rows[2];
    let saved_p = src_of(h, t.p);
    let saved_icon = src_of(h, t.icon);
    let fmt = crate::guest_call(c, GET_GAME, &[TEXT_SYS, KILLS_FORMAT]);
    for p in 4..n {
        set_src(h, t.p, p_src(p));
        let like = crate::eight::drawn_like(p, me).unwrap_or(1 + (p - 4) % 3);
        if let Some(ch) = crate::eight::bot_char(p).or_else(|| info(like).map(|a| h.rd8(a + 0x16) as u32)) {
            set_src(h, t.icon, [ch * ICON_W, 0, ICON_W, 26]);
        }
        let buf = TEXT_BUF + 0x40 * (p - 4);
        write_name(h, c, buf, p);
        set_text(h, c, t.name, buf);
        crate::guest_call(c, STRING_SET, &[t.num, fmt, 1, kills(p)]);
        kill_row_place(h, &t, p as i32 - 1);
        for o in [t.p, t.name, t.icon, t.num, t.panel] {
            if o != 0 {
                crate::guest_call(c, crate::lyt::DRAW, &[o]);
            }
        }
    }
    let mut seps = Vec::new();
    separators(h, page, |o, _| seps.push(o));
    if let Some(&s) = seps.last() {
        for k in seps.len() as i32..n as i32 - 2 {
            place(h, s, None, KILL_MID + KILL_STEP * k + KILL_STEP / 2 - 1, None);
            crate::guest_call(c, crate::lyt::DRAW, &[s]);
        }
    }
    // Row 3 back as the game made it.
    set_src(h, t.p, saved_p);
    set_src(h, t.icon, saved_icon);
    kill_row_place(h, &t, 2);
    let p = row_player[2];
    if let Some(a) = info(p) {
        let w = crate::guest_call(c, STR2WSTR, &[COMMON, a]);
        set_text(h, c, t.name, w);
    }
    crate::guest_call(c, STRING_SET, &[t.num, fmt, 1, kills(p)]);
    true
}

/// A Player Kills row's parts, centred on row `k`'s middle (x kept; the
/// character picture smaller, about its middle).
fn kill_row_place(h: &Host, r: &KillRow, k: i32) {
    let mid = KILL_MID + KILL_STEP * k;
    let (iw, ih) = KILL_ICON;
    let icon_mid_x = h.rd32(r.icon + 0x3c) as i32 + h.rd32(r.icon + 0x44) as i32 / 2;
    place(h, r.icon, Some(icon_mid_x - iw / 2), mid - ih / 2, Some((iw, ih)));
    for o in [r.p, r.name, r.num, r.panel] {
        if o != 0 {
            let hh = h.rd32(o + 0x48) as i32;
            place(h, o, None, mid - hh / 2, None);
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fewer_rows_sit_in_the_middle() {
        // Total Results: 2 and 3 rows move down, 4 stay (the game's 0.5 off).
        assert_eq!(centred_shift(TOTAL_FIRST, TOTAL_PITCH, 2), 43);
        assert_eq!(centred_shift(TOTAL_FIRST, TOTAL_PITCH, 3), 22);
        assert_eq!(centred_shift(TOTAL_FIRST, TOTAL_PITCH, 4), 1);
        // Player Kills: 1 and 2 rows (2 and 3 players).
        assert_eq!(centred_shift(KILLS_FIRST, KILLS_PITCH, 1), 48);
        assert_eq!(centred_shift(KILLS_FIRST, KILLS_PITCH, 2), 24);
    }
}
