//! The results after a match of the Match screen (approved 2026-12-23,
//! out/plans/results-rows.md): Total Results (page 1) and Player Kills (page 3)
//! show the players in the Match screen's rows (matchscr.rs), and all six pages
//! have the page number as one of the port's selectors (selector.rs) in place
//! of the game's round arrows and "?". Coin Shoot's results stay the game's.
//!
//! The game keeps its pages: the parts drawn here are only left out of its
//! drawing, and the port draws right after it, into the game's own picture, as
//! solid as the page is. So everything comes and goes with the page.
//!
//! - Turning a page is always a press on the game's own arrow button (its
//!   sound, its fade): Q / E and LB / RB have a finger there, a press on the
//!   page number goes to it (`touch_at`), the wheel and left / right tap it.
//! - The button list has the page number (`PAGE`) and OK as drawn. The game's
//!   arrows and "?" stay in it without a size: F2 / View press the "?" there.
//! - Page 1: the rank, "P1", name and score of each player (the scores of
//!   players 5-8 from the moved array, revs-analyze eight.rs SCORE); Team: a
//!   column per team, A on the left, the higher score first, the game's WIN /
//!   LOSE at the headings. Page 3: the others and how often you killed each.

use crate::gfx::{label_width, Ui};
use crate::gles::gl21compat_raw as gl21;
use crate::leaderboard::ranked;
use crate::lyt::{self, Btn, Kind};
use crate::matchscr::{self, Look, COLUMNS, ROW_H, ROW_STEP, ROW_W, TEAM_H, TEAM_STEP, TEAM_TOP};
use crate::rows8::{COMMON, INFO, INFO_SIZE, MY_IDX};
use crate::selector::{self, By, Icon, Selector};
use crate::textures::Sheet;
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

type R = [f32; 4];

/// The page number's name in the button list, and its place.
pub const PAGE: &str = "PortPage";
const PAGE_AT: R = [185.0, 263.0, 110.0, selector::H];
/// OK as it is drawn (the game's touch area begins above its plate).
const OK_AT: R = [162.5, 288.0, 155.0, 28.0];
/// The rows sit this much higher than on the Match screen.
const UP: f32 = 27.0;
/// The scores' colour, the game's.
const YELLOW: [f32; 4] = [0.98, 0.91, 0.745, 1.0];
const TEXT: f32 = 25.0;
/// `BioVS_CommonData` + VS mode: Training (the Match screen alone), Local Match.
const VS_MODE: u32 = COMMON + 0x34;
const MODES: [u8; 2] = [4, 2];
/// `_tagBioVS_ScoreInfo` (your own player's, copied at the match's end) in
/// `BioVS_CommonData`: kills of each player at +0x2c (4).
const SCORE_RESULT: u32 = 0x468;
const KILLS_AT: u32 = 0x2c;

static DRAWN: AtomicU64 = AtomicU64::new(u64::MAX);
/// The results have been whole on screen since they opened, and whether the
/// page number fades with the page now.
static OPEN: AtomicBool = AtomicBool::new(false);
static FADES: AtomicBool = AtomicBool::new(true);

fn frame(h: &Host) -> u64 {
    h.gfx.as_ref().map_or(0, |g| g.frames)
}

/// These pages are on screen.
pub fn shown() -> bool {
    frame(crate::host()).wrapping_sub(DRAWN.load(Relaxed)) <= 2
}

// ---- Drawing ----

/// Called with each layout root before it is drawn (rows8.rs). True: drawn here.
pub fn draw(h: &Host, c: &mut Cpu) -> bool {
    let root = c.r[0];
    if !MODES.contains(&h.rd8(VS_MODE)) {
        return false;
    }
    let part = |n: &str| lyt::find(h, root, n, 0);
    let seen = |o: u32| h.rd8(o + 0x51) != 0;
    let (Some(now), Some(max)) = (part("InfoPageNow"), part("InfoPageMax")) else { return false };
    // (The layout holds one page at a time. Between two, and before the first,
    // there are pictures where it isn't visible: only the number.)
    let Some((which, page)) = (1..=6).find_map(|i| Some((i, part(&format!("Sub_lytRsltInfo{i}"))?))) else { return false };
    let which = if seen(page) { which } else { 0 };
    let solid = |o: u32| h.rd32(o + 0x4c).min(255) as f32 / 255.0;
    // The number fades with the page as the results open and, after OK, as
    // they close; between two pages it stays, as the game's does.
    let shows = if which == 0 { 0.0 } else { solid(page) };
    let pressed = |n: &str| part(n).and_then(|b| lyt::find(h, b, "Press", 0)).is_some_and(seen);
    if !shown() || pressed("BtnOK") {
        FADES.store(true, Relaxed);
    } else if pressed("BtnPrev") || pressed("BtnNext") || (shows == 1.0 && !OPEN.load(Relaxed)) {
        FADES.store(false, Relaxed);
    }
    OPEN.store(shown() && (OPEN.load(Relaxed) || shows == 1.0), Relaxed);
    let number_solid = if FADES.load(Relaxed) { shows } else { 1.0 };
    DRAWN.store(frame(h), Relaxed);
    let rows = match which {
        1 => total(h, c),
        3 => kills(h, c),
        _ => Vec::new(),
    };
    let own_page = matches!(which, 1 | 3);
    if own_page {
        // The game loads its sheets when it first draws from them: its own
        // page is drawn once, unseen.
        let rank = if crate::eight::team() { Sheet::Marks } else { Sheet::Ranks };
        if crate::textures::sheet(Sheet::Labels).is_none() || which == 1 && crate::textures::sheet(rank).is_none() {
            // SAFETY: the game's thread, its GL context current, inside its drawing.
            unsafe { gl21::ColorMask(0, 0, 0, 0) };
            lyt::draw_part(c, page);
            unsafe { gl21::ColorMask(1, 1, 1, 1) };
        }
    }
    // Left out of the game's drawing: its arrows and "?", the page number's
    // parts (around its line, x 200 to 280), and a page that is drawn here.
    let y = lyt::rect_of(h, now)[1];
    let number = crate::rows8::children(h, root).into_iter().filter(|&o| {
        let r = lyt::rect_of(h, o);
        (y - 3.0..=y).contains(&r[1]) && r[0] >= 200.0 && r[0] + r[2] <= 280.0 && r[3] <= 24.0
    });
    let left_out: Vec<u32> =
        number.chain(["BtnPrev", "BtnNext", "BtnHelp"].iter().filter_map(|n| part(n))).chain(own_page.then_some(page)).filter(|&o| seen(o)).collect();
    left_out.iter().for_each(|&o| h.wr8(o + 0x51, 0));
    crate::guest_call(c, lyt::DRAW, &[root]);
    left_out.iter().for_each(|&o| h.wr8(o + 0x51, 1));

    let mut ui: Vec<Ui> = if own_page { rows.into_iter().map(|u| u.faded(solid(root) * solid(page))).collect() } else { rows };
    let digit = |o: u32| String::from_utf16_lossy(&crate::rows8::text_of(h, o)).trim_matches(['\0', ' ']).to_string();
    let (now_at, of) = (digit(now), digit(max));
    // (A page's first picture can be without a number.)
    if !now_at.is_empty() && !of.is_empty() {
        let value = format!("{now_at} / {of}");
        // (It goes round: no ends.)
        let s = Selector { at: PAGE_AT, id: PAGE, name: None, value: &value, icon: Icon::None, left: true, right: true, live: true };
        ui.extend(selector::ui(&s).into_iter().map(|u| u.faded(solid(root) * solid(now) * number_solid)));
    }
    // SAFETY: the game's thread, its GL context current, inside its drawing.
    unsafe { crate::gfx::draw_in_game(&ui) };
    true
}

/// Your player, and the record of player `p` (0-3).
fn me(h: &Host) -> u32 {
    h.rd8(COMMON + MY_IDX) as i8 as u32
}
fn record(h: &Host, p: u32) -> Option<u32> {
    (0..4).map(|i| COMMON + INFO + INFO_SIZE * i).find(|&a| h.rd8(a + 0x14) as u32 == p)
}

/// Player `p` in the middle of a match (leaderboard.rs): the results' records
/// aren't there yet, so names come from the match's own.
pub(crate) fn look_in_match(h: &Host, c: &mut Cpu, p: u32, me: u32, team: Option<u8>) -> Look {
    let name = crate::eight::bot_name(h, c, p);
    let (ch, colour) = if p < 4 {
        let ch = crate::eight::player_chars(me)[p as usize].and_then(crate::recolor::of_game);
        (ch, ch.map(|ch| crate::recolor::colour_of(p as usize, ch)))
    } else {
        let like = crate::eight::drawn_like(p, me).unwrap_or(1 + (p - 4) % 3);
        let theirs = || crate::eight::player_chars(me).get(like as usize).copied().flatten().and_then(crate::recolor::of_game);
        let ch = crate::eight::bot_char(p).map(|ch| ch as usize).or_else(theirs);
        (ch, ch.map(|ch| crate::twins::colour_of(p, ch, like)))
    };
    let own = p == me;
    Look::on_results(String::from_utf16_lossy(&name), ch.filter(|&ch| ch < 3), own, !own && matchscr::is_com(p), colour.map(crate::recolor::swatch), team)
}

/// Player `p` as a row shows them.
fn look(h: &Host, c: &mut Cpu, p: u32, team: Option<u8>) -> Look {
    let me = me(h);
    let ch_of = |p: u32| record(h, p).map(|a| h.rd8(a + 0x16) as usize);
    let (name, ch, colour) = if p < 4 {
        let ch = ch_of(p);
        let name = record(h, p).map_or(Vec::new(), |a| crate::rows8::wide_name(h, c, a));
        (name, ch, ch.map(|ch| crate::recolor::colour_of(p as usize, ch)))
    } else {
        // The character they were drawn as: their own model's (eight.rs
        // `bot_char`), else the model of player `like` they borrowed.
        let like = crate::eight::drawn_like(p, me).unwrap_or(1 + (p - 4) % 3);
        let ch = crate::eight::bot_char(p).map(|ch| ch as usize).or_else(|| ch_of(like));
        (crate::eight::bot_name(h, c, p), ch, ch.map(|ch| crate::twins::colour_of(p, ch, like)))
    };
    let own = p == me;
    Look::on_results(String::from_utf16_lossy(&name), ch.filter(|&ch| ch < 3), own, !own && matchscr::is_com(p), colour.map(crate::recolor::swatch), team)
}

/// A team match's rows for `players` in the order given: A's on the left.
/// `big`: 3 or 4 in a team.
fn team_rows(players: &[u32], teams: [u8; 8], big: bool) -> Vec<(u32, R)> {
    let mut lines = [0.0; 2];
    let (step, high) = if big { (ROW_STEP, ROW_H) } else { (TEAM_STEP, TEAM_H) };
    players
        .iter()
        .map(|&p| {
            let t = teams[p as usize].min(1) as usize;
            let line: f32 = lines[t];
            lines[t] += 1.0;
            (p, [COLUMNS[t], TEAM_TOP - UP + line * step, ROW_W, high])
        })
        .collect()
}

fn single_rows(n: u32) -> Vec<R> {
    matchscr::places(n).into_iter().map(|[x, y, w, h]| [x, y - UP, w, h]).collect()
}

/// Every player's score at the match's end.
pub fn scores(h: &Host) -> Vec<i32> {
    (0..crate::eight::players())
        .map(|p| match record(h, p).filter(|_| p < 4) {
            Some(a) => h.rd32(a + 0x10) as i32,
            None => h.rd32(revs_analyze::eight::SCORE + 4 * p) as i32,
        })
        .collect()
}

/// How often your player (`me`) killed `p` in the match.
pub fn kills_of(h: &Host, me: u32, p: u32) -> u32 {
    if p < 4 { h.rd32(COMMON + SCORE_RESULT + KILLS_AT + 4 * p) } else { crate::eight::kills(me, p) }
}

/// Your player's character, as the results show it.
pub fn character(h: &Host) -> Option<usize> {
    record(h, me(h)).map(|a| h.rd8(a + 0x16) as usize)
}

/// Page 1.
fn total(h: &Host, c: &mut Cpu) -> Vec<Ui> {
    crate::rows8::note_screen(h, 0);
    let n = crate::eight::players();
    let scores = scores(h);
    log(h, &scores);
    let order = ranked(&scores);
    let text = |p: u32| scores[p as usize].max(0).to_string();
    let mut ui = Vec::new();
    if let Some(teams) = matchscr::teams(h) {
        ui.extend(matchscr::headings_at(TEAM_TOP - UP - 26.0, winners(&scores, &teams)));
        let players: Vec<u32> = order.iter().map(|o| o.0).collect();
        for (p, r) in team_rows(&players, teams, n > 4) {
            team_row(&mut ui, r, p, &look(h, c, p, Some(teams[p as usize])), &text(p));
        }
        return ui;
    }
    for ((p, rank), r) in order.into_iter().zip(single_rows(n)) {
        let l = look(h, c, p, None);
        let [x, y, ..] = r;
        ui.extend(matchscr::person_ui(r, &l));
        ui.push(matchscr::label_ui(p, (x + 17.0, y + 26.2), 0.72, &l));
        let src = crate::rows8::rank_src(rank).map(|v| v as f32);
        let (w, hh) = (src[2] * 0.8, src[3] * 0.8);
        ui.push(matchscr::pic(Sheet::Ranks, src, [x + 16.5 - w / 2.0, y + 11.5 - hh / 2.0, w, hh], [1.0; 4]));
        name_and_number(&mut ui, r, &l, &text(p));
    }
    ui
}

/// The team with more points (0 A, 1 B); a draw: neither. (The game adds up
/// players 1-4 only, and has team A win a draw.)
fn winners(scores: &[i32], teams: &[u8; 8]) -> Option<u8> {
    let t = crate::leaderboard::totals(scores, teams);
    (t[0] != t[1]).then_some((t[1] > t[0]) as u8)
}

/// A row in a team's column, with its number.
fn team_row(ui: &mut Vec<Ui>, r: R, p: u32, l: &Look, number: &str) {
    if r[3] < TEAM_H {
        ui.extend(matchscr::person_ui(r, l));
        ui.push(matchscr::label_ui(p, (r[0] + 17.0, r[1] + r[3] / 2.0), 1.0, l));
        name_and_number(ui, r, l, number);
    } else {
        ui.extend(matchscr::row_ui(r, p, l));
        ui.push(right(number, r, r[1] + 37.0));
    }
}

/// Page 3: the others.
fn kills(h: &Host, c: &mut Cpu) -> Vec<Ui> {
    crate::rows8::note_screen(h, 3);
    let me = me(h);
    let others: Vec<u32> = (0..crate::eight::players()).filter(|&p| p != me).collect();
    let count = |p: u32| kills_of(h, me, p);
    if crate::leaderboard::logging() {
        static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
        let sum = others.iter().map(|&p| count(p)).sum();
        if LAST.swap(sum, std::sync::atomic::Ordering::Relaxed) != sum {
            println!("board: the results' own kills page: {me} has {sum}; everyone's {:?}", crate::kills::table(crate::pause8::now()));
        }
    }
    let text = |p: u32| format!("x {}", count(p));
    let mut ui = Vec::new();
    if let Some(teams) = matchscr::teams(h) {
        ui.extend(matchscr::headings_at(TEAM_TOP - UP - 26.0, None));
        for (p, r) in team_rows(&others, teams, others.len() > 3) {
            team_row(&mut ui, r, p, &look(h, c, p, Some(teams[p as usize])), &text(p));
        }
        return ui;
    }
    for (p, r) in others.iter().copied().zip(single_rows(others.len() as u32)) {
        let l = look(h, c, p, None);
        ui.extend(matchscr::person_ui(r, &l));
        ui.push(matchscr::label_ui(p, (r[0] + 17.0, r[1] + r[3] / 2.0), 1.0, &l));
        name_and_number(&mut ui, r, &l, &text(p));
    }
    ui
}

/// A score or count, its right end at the row's.
fn right(text: &str, r: R, y: f32) -> Ui {
    Ui::Label((r[0] + 194.0 - label_width(text, TEXT), y), text.into(), TEXT, YELLOW)
}

/// The name, smaller until it ends before the number, and the number.
fn name_and_number(ui: &mut Vec<Ui>, r: R, l: &Look, number: &str) {
    let y = r[1] + r[3] / 2.0 - 0.5;
    ui.push(right(number, r, y));
    let (name, colour) = l.name();
    let size = matchscr::fitting(name, TEXT, name_room(label_width(number, TEXT)));
    ui.push(Ui::Label((r[0] + 85.0, y), name.into(), size, colour));
}

fn name_room(number: f32) -> f32 {
    194.0 - 85.0 - 7.0 - number
}

/// REVS_EIGHT_POS=1 (research): once per results, the scores used and what
/// the records and the moved array have.
fn log(h: &Host, scores: &[i32]) {
    static LAST: Mutex<Vec<i32>> = Mutex::new(Vec::new());
    if std::env::var_os("REVS_EIGHT_POS").is_none() || *LAST.lock().unwrap() == scores {
        return;
    }
    *LAST.lock().unwrap() = scores.to_vec();
    let moved: Vec<i32> = (0..8).map(|p| h.rd32(revs_analyze::eight::SCORE + 4 * p) as i32).collect();
    let recs: Vec<(u8, i32, u8)> = (0..4).map(|i| COMMON + INFO + INFO_SIZE * i).map(|a| (h.rd8(a + 0x14), h.rd32(a + 0x10) as i32, h.rd8(a + 0x16))).collect();
    println!("results: scores {scores:?}; records (player, score, character) {recs:?}; moved scores {moved:?} f{}", frame(h));
}

// ---- The buttons ----

/// The button list as the port shows it (nothing changes while a page fades:
/// the game has no buttons then).
pub fn fix(mut btns: Vec<Btn>) -> Vec<Btn> {
    if !shown() {
        return btns;
    }
    let Some(next) = btns.iter().find(|b| b.name == "BtnNext").cloned() else { return btns };
    for b in btns.iter_mut() {
        match b.name.as_str() {
            "BtnOK" => b.rect = OK_AT,
            "BtnPrev" | "BtnNext" | "BtnHelp" => {
                let (x, y) = b.centre();
                b.rect = [x, y, 0.0, 0.0];
            }
            _ => {}
        }
    }
    btns.push(Btn { name: PAGE.into(), root: "port".into(), kind: Kind::Button, enabled: next.enabled, rect: PAGE_AT, pics: Vec::new() });
    btns
}

/// The middle of the game's arrow that way, if it can be pressed.
fn arrow(d: i32) -> Option<(f32, f32)> {
    let name = if d < 0 { "BtnPrev" } else { "BtnNext" };
    lyt::raw_buttons().iter().find(|b| b.name == name && b.enabled).filter(|_| shown()).map(Btn::centre)
}

/// Turns the page (the wheel, left / right): a tap on the game's arrow.
pub fn turn(h: &mut Host, d: i32, by: By) {
    if let Some(at) = arrow(d) {
        if crate::input::tap(h, at) {
            selector::light(PAGE, d, by);
        }
    }
}

/// Where the selection box goes from `from`: up from OK to the page number,
/// down again. Left / right on the page number turn the page.
pub fn step<'a>(list: &[&'a Btn], from: &Btn, dir: (i32, i32)) -> (Option<&'a Btn>, i32) {
    let to = match (from.name.as_str(), dir) {
        ("BtnOK", (_, -1)) => PAGE,
        (PAGE, (_, 1)) => "BtnOK",
        (PAGE, (d, 0)) => return (None, d),
        _ => return (None, 0),
    };
    (list.iter().copied().find(|b| b.name == to), 0)
}

/// The page number is at `at` (for the wheel).
pub fn at_page(at: (f32, f32)) -> bool {
    selector::hit(PAGE_AT, at).is_some() && shown()
}

/// A click going down at `at`. True: on one of the game's round buttons, which
/// aren't there to be seen.
pub fn press(at: (f32, f32)) -> bool {
    shown() && !at_page(at) && lyt::raw_buttons().iter().any(|b| matches!(b.name.as_str(), "BtnPrev" | "BtnNext" | "BtnHelp") && b.contains(at))
}

/// Per finger: how far its events are moved (to the game's arrow).
static MOVED: Mutex<[Option<(f32, f32)>; 8]> = Mutex::new([None; 8]);

/// A finger event at `at` on its way to the game: a press on the page number
/// goes to the game's arrow (its left arrow: the page before; else the next
/// one), its moves and release follow.
pub fn touch_at(id: usize, phase: u32, at: (f32, f32)) -> (f32, f32) {
    let mut moved = MOVED.lock().unwrap();
    let Some(m) = moved.get_mut(id) else { return at };
    if phase == 0 {
        *m = selector::hit(PAGE_AT, at).and_then(|part| {
            let to = arrow(if part < 0 { -1 } else { 1 })?;
            if part != 0 {
                selector::light(PAGE, part, By::Mouse);
            }
            Some((to.0 - at.0, to.1 - at.1))
        });
    }
    let (dx, dy) = m.unwrap_or((0.0, 0.0));
    if phase >= 3 {
        *m = None;
    }
    (at.0 + dx, at.1 + dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_share_a_place() {
        assert_eq!(ranked(&[19200, 19200, 26800, 19200, 8520, 0, 10380, 0]), [(2, 1), (0, 2), (1, 2), (3, 2), (6, 5), (4, 6), (5, 7), (7, 7)]);
        assert_eq!(ranked(&[0, 0, 0]), [(0, 1), (1, 1), (2, 1)]);
        assert_eq!(ranked(&[-500, 100]), [(1, 1), (0, 2)]);
    }

    #[test]
    fn where_the_rows_are() {
        let at = |n: u32| single_rows(n).iter().map(|r| (r[0], r[1])).collect::<Vec<_>>();
        assert_eq!(at(8), [(35.0, 70.0), (35.0, 111.0), (35.0, 152.0), (35.0, 193.0), (247.0, 70.0), (247.0, 111.0), (247.0, 152.0), (247.0, 193.0)]);
        assert_eq!(at(3), [(141.0, 90.5), (141.0, 131.5), (141.0, 172.5)]);
        // (Player Kills with 2 players.)
        assert_eq!(at(1), [(141.0, 131.5)]);
        // Team: A on the left whoever won, the better one first.
        let r = team_rows(&[3, 2, 0, 1], [0, 0, 1, 1, 1, 1, 1, 1], false);
        assert_eq!(r.iter().map(|(p, r)| (*p, r[0], r[1])).collect::<Vec<_>>(), [(3, 247.0, 98.0), (2, 247.0, 158.0), (0, 35.0, 98.0), (1, 35.0, 158.0)]);
        let r = team_rows(&[7, 0, 1, 2, 3, 4, 5, 6], [0, 0, 0, 0, 1, 1, 1, 1], true);
        assert_eq!((r[0].1, r[4].1), ([247.0, 98.0, 198.0, 35.0], [35.0, 221.0, 198.0, 35.0]));
        assert!(r.iter().all(|r| r.1[1] + r.1[3] < PAGE_AT[1]));
        // All end above the page number.
        assert!(at(8).iter().all(|r| r.1 + 35.0 < PAGE_AT[1]) && 158.0 + TEAM_H < PAGE_AT[1]);
    }

    #[test]
    fn the_team_with_more_points_wins() {
        let two = [0, 0, 1, 1, 1, 1, 1, 1];
        assert_eq!(winners(&[100, 0, 50, 0], &two), Some(0));
        assert_eq!(winners(&[100, 0, 50, 60], &two), Some(1));
        assert_eq!(winners(&[14200, 9800, 16500, 7500], &two), None);
        // Players 5-8 count too.
        assert_eq!(winners(&[100, 0, 0, 0, 0, 0, 0, 150], &[0, 0, 0, 0, 1, 1, 1, 1]), Some(1));
        assert_eq!(winners(&[100, 0, 0, 0, 50, 0], &[0, 1, 1, 0, 0, 1, 1, 1]), Some(0));
    }

    #[test]
    fn the_box_and_its_places() {
        let b = |name: &str, rect| Btn { name: name.into(), root: String::new(), kind: Kind::Button, enabled: true, rect, pics: Vec::new() };
        let (ok, page) = (b("BtnOK", OK_AT), b(PAGE, PAGE_AT));
        let list = [&ok, &page];
        let go = |from: &Btn, dir| {
            let (to, d) = step(&list, from, dir);
            (to.map(|b| b.name.as_str()), d)
        };
        assert_eq!(go(&ok, (0, -1)), (Some(PAGE), 0));
        assert_eq!(go(&page, (0, 1)), (Some("BtnOK"), 0));
        assert_eq!(go(&page, (-1, 0)), (None, -1));
        assert_eq!(go(&ok, (1, 0)), (None, 0));
        assert_eq!(go(&page, (0, -1)), (None, 0));
        assert!(PAGE_AT[1] + PAGE_AT[3] <= OK_AT[1] && OK_AT[1] + OK_AT[3] <= 320.0);
    }
}
