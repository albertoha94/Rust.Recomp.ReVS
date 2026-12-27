//! Your place and the leaderboard (approved 2026-12-26, out/plans/
//! leaderboard-teams-profile.md, out/mocks/0.6/leaderboard-profile): in a
//! match only your own place stays on the HUD, where the game listed
//! everyone's score; F1 / View held shows everyone.
//!
//! - The game's score rows (`Sub_lytScore1..4`) are left out of its drawing
//!   (`hides`), not taken away: the port knows play by them (input.rs
//!   `in_match`, gfx.rs `Overlay`), and the game goes on counting with them.
//!   Coin Shoot keeps its own.
//! - `key` (input.rs, each pass of play) opens and closes the leaderboard;
//!   `drop_all` when play is over or covered.
//! - `ui` draws both: the place with your menace gauge (Team: your team's), a
//!   mark for 2 s when it changes, and the leaderboard while it is held.
//!
//! Scores and gauges are the game's (`m_aScore`, `m_aMenace`, moved for 8
//! players: revs-analyze eight.rs), the same in every split-screen window.
//! Names, characters and colours are read when the leaderboard opens.
//!
//! REVS_BOARDLOG=1 prints openings, changes of your place, the numbers once a
//! second and the sheets it has. REVS_BOARD_SCORES=F:S1,S2,..[;F:..] (tests):
//! from frame F on the scores are these; REVS_BOARD_MENACE the same for the
//! gauges.

use crate::gfx::{label_width, Ui};
use crate::lang::{pick, Word};
use crate::matchscr::{self, pic, Look};
use crate::rows8::{COMMON, MY_IDX};
use crate::textures::Sheet;
use crate::{Cpu, Host};
use revs_analyze::eight::{MAX_PLAYERS, MENACE, SCORE};
use std::sync::Mutex;

/// `BioVS_CommonData` + VS mode: Local Match, and a match alone (Coin Shoot
/// is 3).
const VS_MODE: u32 = COMMON + 0x34;
const MODES: [u8; 2] = [2, 4];
/// A full menace gauge (`ScoreInfo::Draw`).
const FULL: i32 = 5000;

const TITLE: Word = ["Leaderboard", "Classement", "Clasificación", "排行榜", "排行榜"];
const KILLS: Word = ["Kills", "Kills", "Bajas", "击杀", "擊殺"];
const SCORE_WORD: Word = ["Score", "Score", "Puntos", "得分", "得分"];

const TEAL: [f32; 4] = [0.33, 0.78, 0.68, 1.0];
const TEAL_HI: [f32; 4] = [0.66, 0.97, 0.88, 1.0];
const INK: [f32; 4] = [0.02, 0.07, 0.07, 1.0];
const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
const NUMBER: [f32; 4] = [0.98, 0.91, 0.745, 1.0];
const HEADING: [f32; 4] = [0.933, 0.808, 0.718, 1.0];
const RED: [f32; 4] = [0.86, 0.22, 0.20, 1.0];
const UP: [f32; 4] = [0.45, 0.92, 0.40, 1.0];
const DOWN: [f32; 4] = [0.95, 0.30, 0.25, 1.0];
/// Opening and closing, the mark's time, the pulse's (seconds) and its most.
const FADE: f64 = 0.15;
const MARK: f64 = 2.0;
const PULSE: f64 = 0.3;
const PULSE_BY: f32 = 0.25;

// ---- Places ----

/// The players by score, each with their place. The same score: the same
/// place, the next ones skipped, and by number (as on the results).
pub(crate) fn ranked(scores: &[i32]) -> Vec<(u32, u32)> {
    let mut order: Vec<u32> = (0..scores.len() as u32).collect();
    order.sort_by_key(|&p| (-(scores[p as usize] as i64), p));
    order.into_iter().map(|p| (p, place_of(scores, p as usize))).collect()
}

fn place_of(scores: &[i32], p: usize) -> u32 {
    1 + scores.iter().filter(|&&s| s > scores[p]).count() as u32
}

/// What each team (A, B) has together of `v`.
pub(crate) fn totals(v: &[i32], teams: &[u8]) -> [i32; 2] {
    let mut t = [0; 2];
    for (&v, &team) in v.iter().zip(teams) {
        t[team.min(1) as usize] += v;
    }
    t
}

/// Your place, or your team's: None before anyone has scored (all would be
/// first).
fn standing(scores: &[i32], teams: Option<&[u8]>, me: usize) -> Option<u32> {
    if scores.iter().all(|&s| s == 0) || me >= scores.len() {
        return None;
    }
    Some(match teams {
        Some(t) => place_of(&totals(scores, t), t[me].min(1) as usize),
        None => place_of(scores, me),
    })
}

// ---- State ----

#[derive(Default)]
struct State {
    /// The key was down at the last pass (it needs to go up in between).
    held: bool,
    open: bool,
    /// How solid the leaderboard is, and when it was last drawn.
    solid: f32,
    last: f64,
    /// Your place as shown, and its last change: when, and upwards.
    place: Option<u32>,
    change: Option<(f64, bool)>,
    /// The players as the leaderboard shows them, and when they were read.
    looks: Vec<Look>,
    read: f64,
    logged: f64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(STATE.lock().unwrap().get_or_insert_with(State::default))
}

pub fn logging() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("REVS_BOARDLOG").is_some())
}

/// This match has a leaderboard (Coin Shoot has none).
pub fn here(h: &Host) -> bool {
    MODES.contains(&h.rd8(VS_MODE))
}

/// The game's layout `root` isn't drawn: its score rows.
pub fn hides(h: &Host, root: u32) -> bool {
    here(h) && crate::lyt::name_of(h, root).starts_with(crate::gfx::SCOREBOARD)
}

/// A pass of play: F1 / View is `down` (pressed since play goes on);
/// `free`: nothing else is up that was there first.
pub fn key(down: bool, free: bool, now: f64) {
    with(|s| {
        let pressed = down && !s.held;
        s.held = down;
        let open = if s.open { down && free } else { pressed && free };
        if open != s.open && logging() {
            println!("board: {} at {now:.2}", if open { "opened" } else { "closed" });
        }
        if open && !s.open {
            // (Names, characters: as they are now.)
            s.read = f64::MIN;
        }
        s.open = open;
    });
}

pub fn is_open() -> bool {
    with(|s| s.open)
}

/// Play is over or covered: gone at once; held on, it stays away.
pub fn drop_all() {
    with(|s| {
        if s.open && logging() {
            println!("board: gone");
        }
        (s.open, s.solid, s.held) = (false, 0.0, true);
    });
}

/// The numbers of a match.
struct Numbers {
    scores: Vec<i32>,
    menace: Vec<i32>,
    /// (None: this window doesn't know them all.)
    kills: Option<[u16; 8]>,
    teams: Option<Vec<u8>>,
    me: usize,
}

/// REVS_BOARD_SCORES / REVS_BOARD_MENACE: `F:N,N,..;F:..`.
fn forced(name: &str, frame: u64) -> Option<Vec<i32>> {
    let v = std::env::var(name).ok()?;
    let steps = v.split(';').filter_map(|s| {
        let (f, l) = s.split_once(':')?;
        Some((f.trim().parse::<u64>().ok()?, l.split(',').filter_map(|n| n.trim().parse().ok()).collect::<Vec<i32>>()))
    });
    steps.filter(|s| s.0 <= frame).last().map(|s| s.1)
}

fn tests() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("REVS_BOARD_SCORES").is_some() || std::env::var_os("REVS_BOARD_MENACE").is_some())
}

fn numbers(h: &Host, frame: u64) -> Numbers {
    let n = crate::eight::players().min(MAX_PLAYERS);
    if tests() {
        for (name, at) in [("REVS_BOARD_SCORES", SCORE), ("REVS_BOARD_MENACE", MENACE)] {
            for (p, v) in forced(name, frame).unwrap_or_default().into_iter().take(n as usize).enumerate() {
                h.wr32(at + 4 * p as u32, v as u32);
            }
        }
    }
    let all = |at: u32| (0..n).map(|p| h.rd32(at + 4 * p) as i32).collect::<Vec<i32>>();
    let teams = matchscr::teams(h).map(|t| t[..].iter().copied().take(n as usize).collect::<Vec<u8>>());
    Numbers {
        scores: all(SCORE),
        menace: all(MENACE),
        kills: crate::kills::table(crate::pause8::now()),
        teams: teams.filter(|t| t.len() == n as usize),
        me: h.rd8(COMMON + MY_IDX) as usize,
    }
}

// ---- Drawing ----

/// The place's plate: the upper part of the game's own score row, and its
/// gauge's channel.
const PLATE_SRC: [f32; 4] = [389.3, 142.6, 82.0, 12.0];
const CHANNEL_SRC: [f32; 4] = [389.3, 154.2, 82.0, 6.6];
const PLATE: [f32; 4] = [0.0, 9.0, 70.0, 29.0];
/// Wider with the team's shield.
const SHIELD_W: f32 = 18.0;

/// The gauge, `w` long: `part` of it is full; `lit`: how bright (a full one
/// blinks as the game's).
fn channel(ui: &mut Vec<Ui>, x: f32, y: f32, w: f32, part: f32, lit: f32) {
    ui.push(pic(Sheet::Hud, CHANNEL_SRC, [x, y, w, CHANNEL_SRC[3]], [1.0, 1.0, 1.0, 0.9]));
    let long = (w - 3.0) * part.clamp(0.0, 1.0);
    if long > 0.5 {
        for (dy, h, c) in [(1.5, 0.9, [0.93, 0.36, 0.32]), (2.4, 0.7, [0.62, 0.13, 0.13]), (3.1, 1.1, [0.90, 0.27, 0.25]), (4.2, 0.7, [0.62, 0.13, 0.13])] {
            let c = c.map(|v: f32| v + (1.0 - v) * lit * 0.7);
            ui.push(Ui::Rect([x + 1.0, y + dy, long, h], [c[0], c[1], c[2], 0.95]));
        }
    }
    if lit > 0.0 {
        ui.extend(matchscr::outline([x + 0.2, y + 0.6, w - 0.6, 5.2], [1.0, 0.85, 0.6], 0.7).into_iter().map(|u| u.faded(lit)));
    }
}

/// The "1st".. picture around `c`, `k` times its size.
fn rank(place: u32, c: (f32, f32), k: f32) -> Ui {
    let src = crate::rows8::rank_src(place).map(|v| v as f32);
    let (w, h) = (src[2] * k, src[3] * k);
    pic(Sheet::Ranks, src, [c.0 - w / 2.0, c.1 - h / 2.0, w, h], [1.0; 4])
}

/// How big the place is `t` seconds after it changed.
fn pulse(t: f64) -> f32 {
    if !(0.0..PULSE).contains(&t) {
        return 1.0;
    }
    1.0 + PULSE_BY * (std::f64::consts::PI * t / PULSE).sin() as f32
}

/// Your place on the HUD. `team`: yours. `change`: seconds since it changed,
/// and upwards. `gauge`: its part and light.
fn place_ui(place: Option<u32>, team: Option<u8>, change: Option<(f64, bool)>, gauge: (f32, f32)) -> Vec<Ui> {
    let [x, y, w, h] = PLATE;
    let w = w + if team.is_some() { SHIELD_W } else { 0.0 };
    let mut ui = Vec::new();
    let plate = place.is_some() || team.is_some();
    if plate {
        ui.push(pic(Sheet::Hud, PLATE_SRC, [x, y, w, h], [1.0, 1.0, 1.0, 0.92]));
    }
    let c = (if team.is_some() { 47.0 } else { 27.0 }, y + 14.5);
    if let Some(t) = team {
        ui.push(matchscr::shield(t, [5.0, y + 4.5, 17.0, 20.6]));
    }
    if let Some(p) = place {
        ui.push(rank(p, c, change.map_or(1.0, |c| pulse(c.0))));
        if let Some((_, up)) = change.filter(|c| c.0 < MARK) {
            let (m, d) = (c.0 + 30.5, if up { 1.0 } else { -1.0 });
            for (g, colour) in [(1.5, [INK[0], INK[1], INK[2], 0.8]), (0.0, if up { UP } else { DOWN })] {
                let foot = c.1 + d * (4.0 + g * 0.8);
                ui.push(Ui::Poly(vec![(m, c.1 - d * (5.5 + g * 1.2)), (m - 5.0 - g, foot), (m + 5.0 + g, foot)], colour, colour));
            }
        }
    }
    channel(&mut ui, x, if plate { y + h } else { y }, w, gauge.0, gauge.1);
    ui
}

/// A player's line on the leaderboard.
#[derive(Clone)]
struct Line {
    player: u32,
    /// 0: none yet.
    place: u32,
    score: i32,
    kills: Option<u32>,
    gauge: f32,
    look: Look,
}

fn chinese() -> bool {
    crate::lang::chinese()
}

/// The Chinese font is drawn larger than the other: its words smaller.
fn heading(size: f32) -> f32 {
    if chinese() { size - 2.0 } else { size }
}

fn right(ui: &mut Vec<Ui>, text: &str, x: f32, y: f32, size: f32, colour: [f32; 4]) {
    ui.push(Ui::Label((x - label_width(text, size), y), text.into(), size, colour));
}

fn panel([x, y, w, h]: [f32; 4]) -> Vec<Ui> {
    vec![Ui::Rect([x, y, w, h], [INK[0], INK[1], INK[2], 0.74]), Ui::Rect([x, y, w, 1.0], TEAL_HI), Ui::Rect([x, y + h - 1.0, w, 1.0], TEAL_HI)]
}

/// A gauge as a thin line.
fn thin(ui: &mut Vec<Ui>, x: f32, y: f32, w: f32, part: f32) {
    ui.push(Ui::Rect([x, y, w, 1.5], [0.30, 0.36, 0.35, 0.55]));
    if part > 0.0 {
        ui.push(Ui::Rect([x, y, w * part.min(1.0), 1.5], RED));
    }
}

/// The green strip under your own line.
fn own(ui: &mut Vec<Ui>, [x, y, w, h]: [f32; 4]) {
    ui.extend(matchscr::back(x, y, w, h, [0.55, 0.95, 0.86, 1.0], [0.01, 0.12, 0.10]));
}

/// "P1", the face and its colour's ball, the name.
fn who(ui: &mut Vec<Ui>, l: &Line, label: (f32, f32), face: (f32, f32), name: (f32, f32), size: f32, room: f32) {
    ui.push(matchscr::label_ui(l.player, label, 0.82, &l.look));
    ui.extend(l.look.face_ui([face.0, face.1, 26.0, 17.3]));
    if let Some(rgb) = l.look.colour() {
        ui.extend(crate::colorui::ball((face.0 + 25.5, face.1 + 13.4), 3.7, rgb));
    }
    let (text, colour) = l.look.name();
    let size = if text.is_ascii() { size } else { size * 0.8 };
    let mut fits = size;
    while label_width(text, fits) > room && fits > 6.0 {
        fits -= 0.5;
    }
    ui.push(Ui::Label(name, text.into(), fits, colour));
}

const FFA: [f32; 3] = [80.0, 54.0, 320.0];
const FFA_ROWS: f32 = 75.0;
const STEP: f32 = 21.0;

/// Everyone for themselves: a list, the best first.
fn ffa_ui(lines: &[Line]) -> Vec<Ui> {
    let [x, y, w] = FFA;
    let mut ui = panel([x, y, w, FFA_ROWS - y + STEP * lines.len() as f32 + 2.0]);
    let size = heading(15.0);
    ui.push(Ui::Label((x + 10.0, y + 11.0), pick(&TITLE).into(), size, HEADING));
    if lines.iter().all(|l| l.kills.is_some()) {
        right(&mut ui, pick(&KILLS), 324.0, y + 11.0, size, TEAL_HI);
    }
    right(&mut ui, pick(&SCORE_WORD), 390.0, y + 11.0, size, TEAL_HI);
    for (i, l) in lines.iter().enumerate() {
        let top = FFA_ROWS + STEP * i as f32;
        let mid = top + 9.4;
        if l.look.is_own() {
            own(&mut ui, [x + 1.0, top, w - 2.0, 19.0]);
        }
        if l.place == 0 {
            ui.push(Ui::Label((106.0 - label_width("-", 19.0) / 2.0, mid), "-".into(), 19.0, NUMBER));
        } else {
            ui.push(rank(l.place, (106.0, mid), 0.66));
        }
        who(&mut ui, l, (136.0, mid), (151.0, top + 0.8), (188.0, mid), 19.0, 100.0);
        if let Some(k) = l.kills {
            right(&mut ui, &k.to_string(), 324.0, mid, 19.0, WHITE);
        }
        right(&mut ui, &l.score.to_string(), 390.0, mid, 19.0, NUMBER);
        thin(&mut ui, x + 6.0, top + 19.0, w - 12.0, l.gauge);
    }
    ui
}

const TEAM: [f32; 3] = [20.0, 76.0, 440.0];
const TEAM_COLS: [f32; 2] = [26.0, 244.0];
const TEAM_COL_W: f32 = 210.0;
const TEAM_ROWS: f32 = 115.0;

/// Two teams: a column each, A on the left. `gauges`: each team's.
fn team_ui(cols: &[Vec<Line>; 2], gauges: [f32; 2]) -> Vec<Ui> {
    let [x, y, w] = TEAM;
    let rows = cols[0].len().max(cols[1].len());
    let mut ui = panel([x, y, w, TEAM_ROWS - y + STEP * rows as f32 + 3.0]);
    let kills = cols.iter().flatten().all(|l| l.kills.is_some());
    for (t, (lines, x)) in cols.iter().zip(TEAM_COLS).enumerate() {
        ui.push(matchscr::shield(t as u8, [x + 5.0, y + 2.5, 15.5, 18.9]));
        ui.push(Ui::Label((x + 26.0, y + 12.0), pick(&matchscr::TEAM).into(), if chinese() { 16.0 } else { 19.0 }, WHITE));
        let end = x + TEAM_COL_W - 5.0;
        right(&mut ui, &lines.iter().map(|l| l.score).sum::<i32>().to_string(), end, y + 12.0, 23.0, NUMBER);
        thin(&mut ui, x, y + 22.5, TEAM_COL_W, gauges[t]);
        let size = heading(14.0);
        if kills {
            right(&mut ui, pick(&KILLS), x + 146.0, y + 31.0, size, TEAL_HI);
        }
        right(&mut ui, pick(&SCORE_WORD), end, y + 31.0, size, TEAL_HI);
        for (i, l) in lines.iter().enumerate() {
            let top = TEAM_ROWS + STEP * i as f32;
            let mid = top + 9.6;
            if l.look.is_own() {
                own(&mut ui, [x - 2.0, top, TEAM_COL_W + 4.0, 20.0]);
            }
            who(&mut ui, l, (x + 13.0, mid), (x + 27.0, top + 1.2), (x + 62.0, mid), 18.0, 64.0);
            if let Some(k) = l.kills {
                right(&mut ui, &k.to_string(), x + 146.0, mid, 18.0, WHITE);
            }
            right(&mut ui, &l.score.to_string(), end, mid, 18.0, NUMBER);
            if i > 0 {
                ui.push(Ui::Rect([x, top - 0.5, TEAM_COL_W, 0.5], [TEAL[0], TEAL[1], TEAL[2], 0.22]));
            }
        }
    }
    ui
}

fn lines(n: &Numbers, looks: &[Look]) -> Vec<Line> {
    let known = |p: u32| looks.get(p as usize).cloned();
    // (Before anybody has points: not eight times "1st".)
    let none = n.scores.iter().all(|&s| s == 0);
    ranked(&n.scores)
        .into_iter()
        .filter_map(|(p, place)| {
            let i = p as usize;
            let place = if none { 0 } else { place };
            Some(Line { player: p, place, score: n.scores[i], kills: n.kills.map(|k| k[p as usize] as u32), gauge: n.menace[i] as f32 / FULL as f32, look: known(p)? })
        })
        .collect()
}

fn board_ui(n: &Numbers, looks: &[Look]) -> Vec<Ui> {
    let all = lines(n, looks);
    match &n.teams {
        Some(t) => {
            let col = |k: u8| all.iter().filter(|l| t[l.player as usize].min(1) == k).cloned().collect::<Vec<_>>();
            team_ui(&[col(0), col(1)], totals(&n.menace, t).map(|v| v as f32 / FULL as f32))
        }
        None => ffa_ui(&all),
    }
}

/// Your place and, while it is held, the leaderboard: (what belongs under
/// the other parts of the HUD, what goes over them). `board`: play goes on.
pub fn ui(h: &mut Host, c: &mut Cpu, now: f64, board: bool) -> (Vec<Ui>, Vec<Ui>) {
    if !here(h) {
        return Default::default();
    }
    crate::textures::want_faces(h);
    crate::textures::want_board(h);
    if board {
        crate::kills::playing();
        crate::stats::playing(now);
    }
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    let n = numbers(h, frame);
    let team = n.teams.as_ref().and_then(|t| t.get(n.me)).copied();
    let place = standing(&n.scores, n.teams.as_deref(), n.me);
    let (change, solid, reread) = with(|s| {
        let gap = now - s.last;
        s.last = now;
        if gap > 1.0 {
            // Another match, or back from somewhere: no mark for it.
            (s.place, s.change) = (place, None);
        }
        if place != s.place {
            if let (Some(was), Some(is)) = (s.place, place) {
                s.change = Some((now, is < was));
            } else {
                s.change = None;
            }
            if logging() {
                println!("board: f{frame} place {:?} -> {place:?}, scores {:?}", s.place, n.scores);
            }
            s.place = place;
        }
        let step = (gap.clamp(0.0, 0.1) / FADE) as f32;
        let open = s.open && board;
        s.solid = if !board { 0.0 } else { (s.solid + if open { step } else { -step }).clamp(0.0, 1.0) };
        if open && s.solid == 0.0 {
            s.solid = step.max(0.01);
        }
        let reread = s.solid > 0.0 && now - s.read > 1.0;
        if logging() && now - s.logged > 1.0 {
            s.logged = now;
            let there = [Sheet::Hud, Sheet::Ranks, Sheet::Labels, Sheet::Windows, Sheet::Faces].map(|s| crate::textures::sheet(s).is_some());
            println!("board: f{frame} me {} teams {:?} scores {:?} menace {:?} kills {:?} sheets {there:?}", n.me, n.teams, n.scores, n.menace, n.kills);
        }
        (s.change.map(|(at, up)| (now - at, up)), s.solid, reread)
    });
    if reread {
        let looks = looks(h, c, &n);
        with(|s| (s.looks, s.read) = (looks, now));
    }
    let gauge = match (&n.teams, team) {
        (Some(t), Some(k)) => totals(&n.menace, t)[k.min(1) as usize],
        _ => n.menace.get(n.me).copied().unwrap_or(0),
    };
    let lit = crate::eight::gauge_light(h, n.me as u32, team);
    let under = place_ui(place, team, change, (gauge as f32 / FULL as f32, lit));
    let over = if solid > 0.0 { with(|s| board_ui(&n, &s.looks)).into_iter().map(|u| u.faded(solid)).collect() } else { Vec::new() };
    (under, over)
}

/// The players as they are now.
fn looks(h: &Host, c: &mut Cpu, n: &Numbers) -> Vec<Look> {
    (0..n.scores.len() as u32).map(|p| crate::results::look_in_match(h, c, p, n.me as u32, n.teams.as_ref().map(|t| t[p as usize]))).collect()
}

/// For How to Play: a match's place and leaderboard, everyone made up.
pub fn sample() -> Vec<Ui> {
    let people = [("COM 2", 0, 0.30, false), ("VERSUS", 1, 0.42, true), ("COM 1", 2, 0.10, false), ("COM 3", 2, 0.0, false)];
    let scores = [26800, 19200, 19200, 16850];
    let players = [2, 0, 1, 3];
    let balls = [[0.12, 0.45, 0.12], [0.95, 0.45, 0.10], [0.15, 0.35, 0.85], [0.05, 0.05, 0.05]];
    let lines: Vec<Line> = ranked(&scores)
        .into_iter()
        .map(|(i, place)| {
            let (name, ch, gauge, own) = people[i as usize];
            let look = Look::on_results(name.into(), Some(ch), own, !own, Some(balls[i as usize]), None);
            Line { player: players[i as usize], place, score: scores[i as usize], kills: Some([7, 4, 5, 4][i as usize]), gauge, look }
        })
        .collect();
    let mut ui = place_ui(Some(2), None, None, (0.42, 0.0));
    ui.extend(ffa_ui(&lines));
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_ties() {
        assert_eq!(ranked(&[19200, 19200, 26800, 19200, 8520, 0, 10380, 0]), [(2, 1), (0, 2), (1, 2), (3, 2), (6, 5), (4, 6), (5, 7), (7, 7)]);
        assert_eq!(standing(&[100, 100, 50], None, 0), Some(1));
        assert_eq!(standing(&[100, 100, 50], None, 1), Some(1));
        assert_eq!(standing(&[100, 100, 50], None, 2), Some(3), "the next one is skipped");
        assert_eq!(standing(&[0, 10], None, 0), Some(2));
    }

    #[test]
    fn no_place_before_anyone_scored() {
        assert_eq!(standing(&[0; 8], None, 0), None);
        assert_eq!(standing(&[0; 4], Some(&[0, 0, 1, 1]), 3), None);
        assert_eq!(standing(&[0, -100], None, 0), Some(1));
        assert_eq!(standing(&[5], None, 4), None, "not in this match");
    }

    #[test]
    fn a_team_stands_by_its_total() {
        let t = [0, 1, 0, 1];
        assert_eq!(totals(&[100, 20, 5, 90], &t), [105, 110]);
        assert_eq!(standing(&[100, 20, 5, 90], Some(&t), 0), Some(2), "the best player, but the other team is ahead");
        assert_eq!(standing(&[100, 20, 5, 90], Some(&t), 1), Some(1));
        // Level: both are first.
        assert_eq!([0, 1, 2, 3].map(|p| standing(&[60, 50, 0, 10], Some(&t), p)), [Some(1); 4]);
        // Four a side.
        let t = [0, 0, 0, 0, 1, 1, 1, 1];
        assert_eq!(standing(&[1, 1, 1, 1, 0, 0, 0, 5], Some(&t), 3), Some(2));
    }

    #[test]
    fn held_and_let_go() {
        let go = |down, free| {
            key(down, free, 0.0);
            is_open()
        };
        drop_all();
        assert!(!go(true, true), "held since before play: a fresh press first");
        assert!(!go(false, true));
        assert!(go(true, true));
        assert!(go(true, true));
        assert!(!go(false, true));
        // Something else was up first: this press never opens it.
        assert!(!go(true, false));
        assert!(!go(true, true));
        assert!(!go(false, true));
        assert!(go(true, true));
        assert!(!go(true, false), "it closes, and stays closed");
        assert!(!go(true, true));
    }

    #[test]
    fn the_place_beats_once() {
        assert_eq!(pulse(0.0), 1.0);
        assert!((pulse(PULSE / 2.0) - 1.25).abs() < 1e-6);
        assert_eq!(pulse(PULSE), 1.0);
        assert_eq!(pulse(10.0), 1.0);
    }

    fn bounds(ui: &[Ui]) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for u in ui {
            let r = match u {
                Ui::Rect(r, _) | Ui::Pic { at: r, .. } => *r,
                Ui::Label((x, y), t, h, _) => [*x, y - h / 2.0, label_width(t, *h), *h],
                _ => continue,
            };
            b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])];
        }
        b
    }

    fn line(p: u32) -> Line {
        let look = Look::on_results("VERSUS-LONGEST-NAME".into(), Some(0), p == 0, p != 0, Some([1.0; 3]), None);
        Line { player: p, place: p + 1, score: 999999, kills: Some(999), gauge: 1.0, look }
    }

    #[test]
    fn it_leaves_the_clock_and_the_messages_free() {
        for n in 2..=8 {
            let b = bounds(&ffa_ui(&(0..n).map(line).collect::<Vec<_>>()));
            assert!(b[0] >= 80.0 && b[2] <= 400.0 && b[1] >= 54.0 && b[3] <= 246.0, "{n}: {b:?}");
        }
        for n in 1..=4 {
            let col = |from: u32| (from..from + n).map(line).collect::<Vec<_>>();
            let b = bounds(&team_ui(&[col(0), col(4)], [0.5, 1.0]));
            assert!(b[0] >= 20.0 && b[2] <= 460.0 && b[1] >= 50.0 && b[3] <= 246.0, "{n} a side: {b:?}");
        }
        // The partner panel begins at 47.
        let b = bounds(&place_ui(Some(1), Some(0), Some((0.0, true)), (1.0, 1.0)));
        assert!(b[3] <= 44.7 && b[2] < 95.0, "{b:?}");
    }

    #[test]
    fn its_words_in_every_language() {
        for w in [TITLE, KILLS, SCORE_WORD] {
            crate::lang::tests::check(&w);
        }
    }
}
