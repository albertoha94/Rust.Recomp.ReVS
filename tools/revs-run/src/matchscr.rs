//! The Match screen (0.4; the approved pictures are out/mocks/lobby-2-8):
//! the players as two columns of wide rows on the game's striped window, 2-4
//! in one centred column, and the Players control on the right.
//!
//! On Training's setup (`BioVS_Hdl_TraSetUp`) and in the Local Match lobby
//! (`BioVS_Hdl_LocSetUp_H`, player 1's, and `_G`, everyone else's). The game's
//! list (`Sub_lytCMPLInfo`: its window, 4 rows and lines) is left out of the drawing only: its buttons
//! stay where they are and work. The port draws its rows right after the
//! game's layout, into the game's own picture (gfx.rs `draw_in_game`), so
//! they come and go with the screen and dialogs cover them. "Beginning
//! mission" (`GrpNaviwin`) belongs to the same layout: it is drawn after them.
//!
//! - The button list (lyt.rs `buttons`) gets each row where it is drawn now:
//!   `BtnChara1P`..`8P`, and the Players control (`PLAYERS`).
//! - A press on a row goes to the game's character button of that row; rows
//!   5-8 to row 4's, with the row noted (`pressed_row`; eight.rs then opens
//!   character select for it). The game's list area takes no other press.
//! - The number: Q / E or LB / RB with the box on it (held: repeats, stops
//!   at 2 and 8), Enter / A / a click in the middle the next one (after 8:
//!   2), its arrows, the wheel over it. The game enters its COMs again
//!   (`initDelegate`, `updateState`). Kept in `<home>/port_players.txt` (4 at first; Data
//!   Reset: 4 again); `--players=N` counts for that run and isn't kept.
//!
//! - Match Type: Free For All or Team, as the number. In Team the Players
//!   control has "2 / 3 / 4 against .." (teams.rs `size`; the file's second
//!   line), a column per team; pressing the A / B marks of two players swaps
//!   them. With 3 or 4 a side the rows are lower (`BIG_ROW`; the approved
//!   pictures are out/mocks/0.6/leaderboard-profile/teams.png).
//! - People join here (split.rs): their rows, "(B) Leave", the hint at the
//!   bottom right. OK with people joined splits the screen.
//! - F2 / View: the port's help page.
//!
//! The lobby: names, characters and ready marks of P1-P4 are the game's. It
//! tells its guests nothing of P5-P8, nor the number: player 1's window sends
//! them, with their teams, who is a COM and each person's device (`lobby_message`,
//! gamekit.rs `Frame::Lobby`; guests send their device). The number is read
//! only there. Each person changes only their own row (player 1 the stage
//! too); the selection box skips the rest. At the foot: player 1's OK, or who
//! isn't ready; a guest's OK, or once ready the waiting line with CANCEL
//! (the game's button next to their row, moved).

use crate::gfx::{label_width, Ui};
use crate::gles::gl21compat_raw as gl21;
use crate::lang::{pick, Word};
use crate::lyt::{Btn, Kind};
use crate::notice::Scheme;
use crate::selector::{self, By, Icon, Selector};
use crate::textures::Sheet;
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

type R = [f32; 4];

/// The Players control's name in the button list.
pub const PLAYERS: &str = "PortPlayers";
const PLAYERS_BAR: R = [354.0, 58.0, 120.0, 19.0];
/// The Match Type control's.
pub const TYPE: &str = "PortType";
const TYPE_BAR: R = [6.0, 58.0, 120.0, 19.0];
/// The selection box on the stage and on OK.
const STAGE_BOX: R = [138.0, 39.5, 204.0, 43.0];
const OK_BOX: R = [162.5, 260.0, 155.0, 28.0];
/// A ready guest's CANCEL: the selection box, and the picture.
const CANCEL_BOX: R = [371.0, 261.0, 78.0, 26.0];
const CANCEL_PIC: R = [365.5, 257.0, 89.0, 34.0];
/// Rows: size, the space under one, the first one's top, the two columns and
/// the single one.
pub(crate) const ROW_W: f32 = 198.0;
pub(crate) const ROW_H: f32 = 35.0;
const ROW_GAP: f32 = 6.0;
pub(crate) const ROW_STEP: f32 = ROW_H + ROW_GAP;
const ROW_TOP: f32 = 97.0;
pub(crate) const COLUMNS: [f32; 2] = [35.0, 247.0];
const ONE_COLUMN: f32 = 141.0;

pub const MIN: u32 = 2;
pub const MAX: u32 = revs_analyze::eight::MAX_PLAYERS;

/// Rows fade in and out at the end of the list and slide, for this long.
const MOVE_TIME: f64 = 0.15;

const TEAL: [f32; 3] = [0.33, 0.78, 0.68];
const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
const DIM: [f32; 4] = [0.55, 0.62, 0.60, 1.0];
const SMALL_LINE: [f32; 4] = [0.74, 0.83, 0.80, 1.0];
const OWN_NAME: [f32; 4] = [1.0, 0.604, 0.529, 1.0];
const COM_NAME: [f32; 4] = [0.76, 0.78, 0.78, 1.0];
const PERSON_NAME: [f32; 4] = [0.90, 0.90, 0.90, 1.0];
/// Text on a dark plate, and the frame of a picture you can't change.
const HINT: [f32; 4] = [0.66, 0.97, 0.88, 1.0];
const GREY: [f32; 4] = [0.808, 0.808, 0.808, 1.0];
const DIM_FRAME: [f32; 3] = [0.27, 0.33, 0.33];

/// Each player's row with `n` players: 2-4 in one column, centred in
/// height; 5-8 in two, P1-P4 on the left.
pub fn places(n: u32) -> Vec<R> {
    let step = ROW_H + ROW_GAP;
    if n <= 4 {
        let h = n as f32 * step - ROW_GAP;
        let y = ROW_TOP + (4.0 * step - ROW_GAP - h) / 2.0;
        return (0..n).map(|i| [ONE_COLUMN, y + i as f32 * step, ROW_W, ROW_H]).collect();
    }
    (0..n).map(|i| [COLUMNS[(i / 4) as usize], ROW_TOP + (i % 4) as f32 * step, ROW_W, ROW_H]).collect()
}

/// Team rows: taller, two in each team's column.
pub(crate) const TEAM_H: f32 = 52.0;
pub(crate) const TEAM_TOP: f32 = 125.0;
pub(crate) const TEAM_STEP: f32 = 60.0;
/// With 3 or 4 a side: the first row's top, their height (the results: as
/// Free For All's), from one to the next.
const BIG_TOP: f32 = 111.0;
const BIG_ROW: f32 = 34.0;
const BIG_STEP: f32 = 37.0;
/// A team row is one of those (also on its way between the two sizes).
fn low(r: R) -> bool {
    r[3] < (TEAM_H + BIG_ROW) / 2.0
}

/// The rows as they stand: free for all, or each player's team (0 A, 1 B).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Grid {
    n: u32,
    teams: Option<[u8; 8]>,
}

impl Grid {
    fn places(self) -> Vec<R> {
        let Some(t) = self.teams else { return places(self.n) };
        let (top, step, high) = if self.n > 4 { (BIG_TOP, BIG_STEP, BIG_ROW) } else { (TEAM_TOP, TEAM_STEP, TEAM_H) };
        (0..self.n)
            .map(|p| {
                let (col, line) = spot(t, p);
                [COLUMNS[col as usize], top + line as f32 * step, ROW_W, high]
            })
            .collect()
    }
    fn neighbour(self, from: Place, dir: (i32, i32)) -> Option<Place> {
        match self.teams {
            None => neighbour(self.n, from, dir),
            Some(t) => team_neighbour(self.n, t, from, dir),
        }
    }
}

/// Player `p`'s column (team) and line in it.
fn spot(t: [u8; 8], p: u32) -> (u32, u32) {
    let col = t[p as usize];
    (col as u32, (0..p).filter(|&q| t[q as usize] == col).count() as u32)
}

/// Who is at a column and line.
fn at_spot(n: u32, t: [u8; 8], col: u32, line: u32) -> Option<u32> {
    (0..n).find(|&p| spot(t, p) == (col, line))
}

/// The neighbours with teams: a row, its A / B mark, the other team's row.
fn team_neighbour(n: u32, t: [u8; 8], from: Place, dir: (i32, i32)) -> Option<Place> {
    let row = |col, line| at_spot(n, t, col, line).map(Place::Row);
    match (from, dir) {
        (Place::Type, (1, 0)) => Some(Place::Stage),
        (Place::Stage, (-1, 0)) => Some(Place::Type),
        (Place::Stage, (1, 0)) => Some(Place::Players),
        (Place::Players, (-1, 0)) => Some(Place::Stage),
        (Place::Type | Place::Stage, (0, 1)) => row(0, 0),
        (Place::Players, (0, 1)) => row(1, 0),
        (Place::Ok, (0, -1)) => row(0, n / 2 - 1),
        (Place::Row(p) | Place::Mark(p), (0, d)) => {
            let (col, line) = spot(t, p);
            let same = |q| if matches!(from, Place::Mark(_)) { Place::Mark(q) } else { Place::Row(q) };
            match (line, d) {
                (0, -1) => Some(if col == 0 { Place::Stage } else { Place::Players }),
                (_, -1) => at_spot(n, t, col, line - 1).map(same),
                _ => Some(at_spot(n, t, col, line + 1).map_or(Place::Ok, same)),
            }
        }
        (Place::Row(p), (1, 0)) => Some(Place::Mark(p)),
        (Place::Mark(p), (-1, 0)) => Some(Place::Row(p)),
        (Place::Mark(p), (1, 0)) if t[p as usize] == 0 => row(1, spot(t, p).1),
        (Place::Row(p), (-1, 0)) if t[p as usize] == 1 => at_spot(n, t, 0, spot(t, p).1).map(Place::Mark),
        _ => None,
    }
}

/// A row's A / B mark.
fn mark_of(r: R) -> R {
    if low(r) { [r[0] + 166.0, r[1] + r[3] / 2.0 - 11.0, 28.0, 22.0] } else { [r[0] + 102.0, r[1] + 26.0, 28.0, 22.0] }
}

/// A place the selection box can be at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Type,
    Stage,
    Players,
    Row(u32),
    /// A player's A / B mark.
    Mark(u32),
    Ok,
    /// A ready guest's (player n's) CANCEL.
    Cancel(u32),
}

impl Place {
    fn of(name: &str) -> Option<Place> {
        match name {
            "BtnSel" => Some(Place::Stage),
            PLAYERS => Some(Place::Players),
            TYPE => Some(Place::Type),
            "BtnOK" => Some(Place::Ok),
            _ => row_of(name).map(Place::Row).or_else(|| numbered("PortTeam", name).map(Place::Mark)).or_else(|| numbered("BtnCncl", name).map(Place::Cancel)),
        }
    }
    fn name(self) -> String {
        match self {
            Place::Stage => "BtnSel".into(),
            Place::Players => PLAYERS.into(),
            Place::Type => TYPE.into(),
            Place::Mark(p) => format!("PortTeam{}P", p + 1),
            Place::Ok => "BtnOK".into(),
            Place::Row(p) => format!("BtnChara{}P", p + 1),
            Place::Cancel(p) => format!("BtnCncl{}P", p + 1),
        }
    }
}

/// The row (0-7) of a character button's name.
fn row_of(name: &str) -> Option<u32> {
    numbered("BtnChara", name)
}

/// The player (0-7) in a button's name (`BtnChara3P`: 2).
fn numbered(prefix: &str, name: &str) -> Option<u32> {
    let n = name.strip_prefix(prefix)?.strip_suffix('P')?.parse::<u32>().ok()?;
    (1..=MAX).contains(&n).then(|| n - 1)
}

/// The fixed neighbours of each place with `n` players (the mocks' `moves`).
pub fn neighbour(n: u32, from: Place, dir: (i32, i32)) -> Option<Place> {
    let left = n.min(4);
    let first_right = (n > 4).then_some(Place::Row(4));
    match (from, dir) {
        (Place::Type, (1, 0)) => Some(Place::Stage),
        (Place::Stage, (-1, 0)) => Some(Place::Type),
        (Place::Stage, (1, 0)) => Some(Place::Players),
        (Place::Stage | Place::Type, (0, 1)) => Some(Place::Row(0)),
        (Place::Players, (-1, 0)) => Some(Place::Stage),
        (Place::Players, (0, 1)) => first_right.or(Some(Place::Row(0))),
        (Place::Ok, (0, -1)) => Some(Place::Row(left - 1)),
        (Place::Row(p), (0, d)) if d != 0 => {
            let (top, end, above) = if p < 4 { (0, left, Place::Stage) } else { (4, n, Place::Players) };
            match d {
                -1 if p == top => Some(above),
                -1 => Some(Place::Row(p - 1)),
                _ if p + 1 < end => Some(Place::Row(p + 1)),
                _ => Some(Place::Ok),
            }
        }
        (Place::Row(p), (1, 0)) if p < 4 && n > 4 => Some(Place::Row((p + 4).min(n - 1))),
        (Place::Row(p), (-1, 0)) if p >= 4 => Some(Place::Row(p - 4)),
        _ => None,
    }
}

/// Where the box goes from `from`: on over the places it can't be at. (Up
/// from OK with only your own row on the right: there.)
fn step_over(g: Grid, from: Place, dir: (i32, i32), live: &[Place]) -> Option<Place> {
    let mut at = from;
    for _ in 0..MAX {
        match g.neighbour(at, dir) {
            Some(p) => at = p,
            None => break,
        }
        if live.contains(&at) {
            return Some(at);
        }
    }
    live.iter().copied().find(|p| from == Place::Ok && dir == (0, -1) && matches!(p, Place::Row(_)))
}

// ---- The type ----

/// Each row's team (0 A, 1 B).
static TEAMS: std::sync::LazyLock<Mutex<[u8; 8]>> = std::sync::LazyLock::new(|| Mutex::new(teams_first()));
fn teams_first() -> [u8; 8] {
    crate::teams::first(crate::teams::size())
}
/// Everyone's team as chosen on this screen.
pub(crate) fn chosen_teams() -> [u8; 8] {
    *TEAMS.lock().unwrap()
}
/// The mark pressed first (player + 1): the next one, of the other team,
/// changes places with it.
static PICKED: AtomicU32 = AtomicU32::new(0);
/// Team / Free For All was changed: the game is to be told.
static TYPE_DUE: AtomicBool = AtomicBool::new(false);

/// Changes the type (it has two: either way).
fn step_type() -> bool {
    if !setup_up() {
        return false;
    }
    PICKED.store(0, Relaxed);
    TYPE_DUE.store(true, Relaxed);
    SOUND.store(true, Relaxed);
    true
}

/// A press on player `p`'s mark: the first picks, the second, if of the other
/// team, swaps the two (as the game's own marks).
fn press_mark(p: u32) {
    let mut t = TEAMS.lock().unwrap();
    let before = PICKED.load(Relaxed);
    let next = marked(&mut t, before, p);
    PICKED.store(next, Relaxed);
    SOUND.store(true, Relaxed);
    if before > 0 && next == 0 && before != p + 1 {
        CHANGED.store(true, Relaxed);
        println!("match screen: teams {t:?}");
    }
}

/// The mark picked after a press on `p`'s, with `before` picked.
fn marked(t: &mut [u8; 8], before: u32, p: u32) -> u32 {
    let Some(q) = before.checked_sub(1) else { return p + 1 };
    if q == p {
        0
    } else if t[q as usize] == t[p as usize] {
        p + 1
    } else {
        t.swap(q as usize, p as usize);
        0
    }
}

// ---- The number ----

static FILE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
/// The number chosen (the one played can be higher: `fit`).
static KEPT: AtomicU32 = AtomicU32::new(4);
/// The number changed: the setup's COMs are to be entered again.
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Reads what is kept (`<home>/port_players.txt`): Free For All's number and,
/// on the second line, how many are in a team. `given`: `--players` set the
/// number for this run (4, 6 and 8: Team too); nothing is read or kept then.
pub fn init(home: &std::path::Path, given: bool) {
    KEPT.store(crate::eight::chosen(), Relaxed);
    if given {
        set_both(crate::eight::chosen());
        return;
    }
    let file = home.join("port_players.txt");
    let (n, size) = parse(&std::fs::read_to_string(&file).unwrap_or_default());
    if let Some(n) = n {
        crate::eight::set_players(n);
        KEPT.store(n, Relaxed);
    }
    if let Some(size) = size {
        set_size(size, 1);
    }
    *FILE.lock().unwrap() = Some(file);
}

/// (Before 0.6 the file had the number only.)
fn parse(text: &str) -> (Option<u32>, Option<u32>) {
    let mut lines = text.lines().map(|l| l.trim().parse::<u32>().ok());
    let mut next = || lines.next().flatten();
    (next().filter(|n| (MIN..=MAX).contains(n)), next().filter(|n| SIZES.contains(n)))
}

fn keep() {
    if let Some(f) = FILE.lock().unwrap().as_ref() {
        if let Err(e) = std::fs::write(f, format!("{}\n{}\n", KEPT.load(Relaxed), crate::teams::size())) {
            println!("match screen: can't save {}: {e}", f.display());
        }
    }
}

/// The number, whichever type is played: the players of a Team match are
/// twice a team (a guest: from player 1's window).
fn set_both(n: u32) {
    crate::eight::set_players(n);
    if n % 2 == 0 && SIZES.contains(&(n / 2)) {
        crate::teams::set_size(n / 2);
    }
}

/// How many there can be in a team.
const SIZES: std::ops::RangeInclusive<u32> = 2..=4;

/// Another size of the teams, with `people` on this PC.
fn set_size(size: u32, people: u32) {
    crate::teams::set_size(size);
    let mut t = TEAMS.lock().unwrap();
    *t = crate::teams::resized(*t, people, size);
    PICKED.store(0, Relaxed);
}

/// `people` joined: never fewer players than them (not kept: with fewer
/// people the number chosen is back).
pub fn fit(people: u32) {
    let n = KEPT.load(Relaxed).max(people);
    if n != crate::eight::chosen() {
        crate::eight::set_players(n);
        CHANGED.store(true, Relaxed);
        println!("match screen: {n} players for {people} people");
    }
}

fn set_number(n: u32) {
    KEPT.store(n, Relaxed);
    crate::eight::set_players(n);
    CHANGED.store(true, Relaxed);
    keep();
    println!("match screen: {n} players");
}

/// Data Reset: 4 again, and 2 in a team.
pub fn reset() {
    crate::teams::set_size(2);
    set_number(4);
    CHANGED.store(false, Relaxed);
    *TEAMS.lock().unwrap() = teams_first();
}

/// The next number up (1) or down (-1), from `min` to `max`; `wrap`: from the
/// last to the first.
fn stepped(n: u32, d: i32, wrap: bool, min: u32, max: u32) -> u32 {
    let to = n as i32 + d;
    if wrap && to > max as i32 {
        min
    } else {
        to.clamp(min as i32, max as i32) as u32
    }
}

/// Player 1 started the match in the split lobby: a finger (Start, Enter, A,
/// the mouse) went down on its OK while the OK could be pressed. From then on
/// the number stays (`starting`); it is live again when that finger comes up
/// off the OK, when the lobby is gone, or when its OK is live again (the start
/// was cancelled, or a part failed).
static START: Mutex<Option<(std::time::Instant, usize)>> = Mutex::new(None);
/// After this long an OK that is live again means the start didn't happen.
const START_GONE: f64 = 1.5;

/// The match is being started: the number can't change.
pub fn starting() -> bool {
    START.lock().unwrap().is_some()
}

/// `touch_at`: a finger `id` goes down (phase 0) or up (3) at `at`.
fn start_touch(v: &View, id: usize, phase: u32, at: (f32, f32)) {
    let mut s = START.lock().unwrap();
    match phase {
        0 if v.on == On::Host && v.ok && !v.ready && contains(OK_BOX, at) => *s = Some((std::time::Instant::now(), id)),
        3 if s.is_some_and(|(_, f)| f == id) && !contains(OK_BOX, at) => *s = None,
        _ => {}
    }
}

/// Each picture of player 1's lobby (`ok_live`: its OK can be pressed and the
/// screen is solid), or None when no lobby is drawn.
fn start_seen(ok_live: Option<bool>) {
    let mut s = START.lock().unwrap();
    if s.is_some_and(|(t, _)| ok_live.is_none_or(|live| live && t.elapsed().as_secs_f64() > START_GONE)) {
        *s = None;
    }
}

/// Changes the number (Team: the size of both teams); false at its end.
fn step_players(d: i32, wrap: bool) -> bool {
    if starting() {
        return false;
    }
    // (In the lobby: also those started with --split, who never joined here.)
    let people = if lobby() { crate::split::players() } else { 1 }.max(crate::split::people());
    let team = crate::eight::team();
    // (Team: also the smallest has room for everybody.)
    let (n, min, max) = if team { (crate::teams::size(), *SIZES.start(), *SIZES.end()) } else { (crate::eight::chosen(), MIN.max(people), MAX) };
    let to = stepped(n, d, wrap, min, max);
    if to == n || !up() || guest() {
        return false;
    }
    if team {
        set_size(to, people);
        CHANGED.store(true, Relaxed);
        keep();
        println!("match screen: {to} against {to}, teams {:?}", chosen_teams());
    } else {
        set_number(to);
    }
    SOUND.store(true, Relaxed);
    true
}
/// A control whose value Q / E, LB / RB and the wheel change.
pub fn is_value(name: &str) -> bool {
    matches!(name, PLAYERS | TYPE)
}

/// Changes it; `held`: not the first step of a held button (the type only
/// changes once).
pub fn step_value(name: &str, d: i32, held: bool) {
    match name {
        PLAYERS => {
            step_players(d, false);
        }
        TYPE if !held => {
            step_type();
        }
        _ => {}
    }
}

/// The change is to be heard.
static SOUND: AtomicBool = AtomicBool::new(false);

/// A value changed (any selector of the port's): the game's sound for it, at
/// the next pass.
pub fn change_sound() {
    SOUND.store(true, Relaxed);
}

// ---- The screen ----

/// `BioVS_Hdl_TraSetUp::OnFrame` (its object, for the two below);
/// `initDelegate()`: enters every COM of the match (its loop has the
/// `Players` patch, revs-analyze eight.rs), COM 1-3 with the character of the
/// one before them; `updateState()`: sets the stage, your character and the
/// teams, and enters COM 1-3 again (its loop ends at 4). The game's `OnInit`
/// calls both, in this order, when the screen opens.
pub const TRA_FRAME: u32 = 0x1970e8;
const INIT_DELEGATE: u32 = 0x1990ec;
const UPDATE_STATE: u32 = 0x198854;
const ENTER_COMS: [u32; 2] = [INIT_DELEGATE, UPDATE_STATE];
static SETUP: AtomicU32 = AtomicU32::new(0);

/// Which of the game's screens it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum On {
    /// Training's setup.
    Training,
    /// The Local Match lobby: player 1's window, another person's.
    Host,
    Guest,
}

/// The screen as last drawn.
struct View {
    frame: u64,
    on: On,
    n: u32,
    teams: Option<[u8; 8]>,
    /// Your player.
    me: u32,
    /// OK can be pressed; a guest is ready (CANCEL shows).
    ok: bool,
    ready: bool,
    /// The middles of the game's buttons behind the places drawn elsewhere
    /// (rows, CANCEL), and the area the game's buttons take.
    game: Vec<(Place, (f32, f32))>,
    area: R,
    /// The rows before the last change (place and look), when it happened.
    from: Vec<(R, Look)>,
    changed_at: f64,
    looks: Vec<Look>,
    /// How solid the game has its own list now (it fades it out before the
    /// question or another screen, and in again): all of this screen follows.
    solid: f32,
}

/// What a row shows.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Look {
    name: String,
    /// None: not known yet (someone still joining).
    ch: Option<usize>,
    own: bool,
    com: bool,
    /// They joined, before the split: no picture yet, how to leave instead.
    joined: bool,
    /// Their game closed by itself (player 1 knows): the picture says so.
    gone: bool,
    /// You may change it.
    live: bool,
    ready: bool,
    /// A person's device.
    device: Option<Scheme>,
    /// The outfit's colour (the lobby).
    ball: Option<[f32; 3]>,
    /// Team: theirs, whether you can change it, and whether it is picked.
    team: Option<(u8, bool, bool)>,
    /// Nothing can be pressed any more (`leaving`).
    left: bool,
}

impl Look {
    fn own(name: String, ch: Option<usize>, device: Scheme) -> Look {
        Look { name, ch, own: true, com: false, joined: false, gone: false, live: true, ready: false, device: Some(device), ball: None, team: None, left: false }
    }
    /// Once nothing can be pressed: no teal frame, OK mark or A / B button.
    fn leaving(&self) -> Look {
        Look { joined: false, live: false, ready: false, team: self.team.map(|(t, ..)| (t, false, false)), left: true, ..self.clone() }
    }
    /// On the results (results.rs): nothing to change.
    pub(crate) fn on_results(name: String, ch: Option<usize>, own: bool, com: bool, ball: Option<[f32; 3]>, team: Option<u8>) -> Look {
        Look { own, com, ball, team: team.map(|t| (t, false, false)), ..Look::com(name, ch, false) }
    }
    /// The name and its colour.
    pub(crate) fn name(&self) -> (&str, [f32; 4]) {
        (&self.name, if self.own { OWN_NAME } else if self.com { COM_NAME } else { PERSON_NAME })
    }
    pub(crate) fn is_own(&self) -> bool {
        self.own
    }
    /// The outfit's colour.
    pub(crate) fn colour(&self) -> Option<[f32; 3]> {
        self.ball
    }
    /// Their picture in a thin frame at `r` (leaderboard.rs).
    pub(crate) fn face_ui(&self, r: R) -> Vec<Ui> {
        let [x, y, w, h] = r;
        let mut ui = vec![Ui::Poly(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], [0.10, 0.13, 0.15, 1.0], [0.03, 0.04, 0.05, 1.0])];
        if let Some(ch) = self.ch {
            let (fx, fy) = FACES[ch.min(2)];
            ui.push(pic(Sheet::Faces, [fx, fy, 60.0, 40.0], r, [1.0; 4]));
        }
        ui.extend(outline(r, [0.27, 0.33, 0.33], 1.0));
        ui
    }
    fn com(name: String, ch: Option<usize>, live: bool) -> Look {
        Look { name, ch, own: false, com: true, joined: false, gone: false, live, ready: false, device: None, ball: None, team: None, left: false }
    }
}

impl View {
    fn grid(&self) -> Grid {
        Grid { n: self.n, teams: self.teams }
    }
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);
/// Who was a computer player when the screen was last drawn (a bit each), for
/// the results.
static COMS: AtomicU32 = AtomicU32::new(0xfe);

pub(crate) fn is_com(p: u32) -> bool {
    COMS.load(Relaxed) & (1 << p) != 0
}

/// Each player's team (0 A, 1 B), if this is or was a team match.
pub(crate) fn teams(h: &Host) -> Option<[u8; 8]> {
    crate::eight::team().then(|| if h.rd8(VS_MODE) == TRAINING { *TEAMS.lock().unwrap() } else { crate::eight::session_teams(h) })
}
/// The place the selection box left the screen at.
static LEFT_AT: Mutex<Option<Place>> = Mutex::new(None);

fn frame_of(h: &Host) -> u64 {
    h.gfx.as_ref().map_or(0, |g| g.frames)
}

static FRAME: AtomicU64 = AtomicU64::new(0);

/// The screen, if it is being drawn.
fn view<T>(f: impl FnOnce(&View) -> T) -> Option<T> {
    let v = VIEW.lock().unwrap();
    v.as_ref().filter(|v| FRAME.load(Relaxed).wrapping_sub(v.frame) <= 2).map(f)
}

/// The Local Match lobby is drawn with the port's rows.
pub fn lobby() -> bool {
    view(|v| v.on != On::Training).unwrap_or(false)
}

/// It is another person's part of the split Match screen.
fn guest() -> bool {
    view(|v| v.on == On::Guest).unwrap_or(false)
}

/// The Match screen in one window is being drawn.
pub fn setup_shown() -> bool {
    view(|v| v.on == On::Training).unwrap_or(false)
}

/// ... and takes presses.
pub fn setup_up() -> bool {
    setup_shown() && up() && !help_open()
}

/// From `was` solid to `now`: on its way out.
fn going_out(was: f32, now: f32) -> bool {
    now < 1.0 && now <= was
}

/// How solid the screen is while the game fades it (None: not fading).
pub fn fading() -> Option<f32> {
    view(|v| (v.solid < 1.0).then_some(v.solid)).flatten()
}

/// Player 1's part of the split Match screen is being drawn.
pub fn host() -> bool {
    view(|v| v.on == On::Host).unwrap_or(false)
}

/// Its OK can be pressed (a guest: not ready yet).
pub fn ok_live() -> bool {
    view(|v| v.ok).unwrap_or(false)
}

/// How solid it is on the picture being shown (not on it: 0).
pub fn solid() -> f32 {
    let now = FRAME.load(Relaxed);
    VIEW.lock().unwrap().as_ref().filter(|v| now.wrapping_sub(v.frame) <= 1).map_or(0.0, |v| v.solid)
}

/// While it fades: where the selection box was, and is again after Cancel
/// (the buttons themselves are off then).
pub fn held_box() -> Option<R> {
    let left = *LEFT_AT.lock().unwrap();
    view(|v| {
        let at = v.grid().places();
        let place = left.or_else(|| live(v).first().copied()).filter(|_| v.solid < 1.0)?;
        Some(match place {
            Place::Stage => STAGE_BOX,
            Place::Ok => OK_BOX,
            Place::Cancel(_) => CANCEL_BOX,
            Place::Type => TYPE_BAR,
            Place::Players => PLAYERS_BAR,
            Place::Row(p) => *at.get(p as usize)?,
            Place::Mark(p) => mark_of(*at.get(p as usize)?),
        })
    })
    .flatten()
}

/// Player 1's split Match screen is up and takes presses.
pub fn host_up() -> bool {
    view(|v| v.on == On::Host).unwrap_or(false) && up() && !help_open()
}

/// LB / RB change the colour on this row: your own, for player 1 and on the
/// setup the COMs'.
pub fn colour_row(name: &str) -> bool {
    view(|v| match Place::of(name) {
        Some(Place::Row(p)) => v.on == On::Training || v.looks.get(p as usize).is_some_and(|l| l.live),
        _ => v.on == On::Training,
    })
    .unwrap_or(true)
}

/// The places the box can be at now.
fn live(v: &View) -> Vec<Place> {
    let mut l = Vec::new();
    if v.on != On::Guest {
        l.push(Place::Stage);
    }
    match v.on {
        On::Training => {
            l.extend([Place::Type, Place::Players]);
            l.extend((0..v.n).filter(|&p| v.looks[p as usize].live).map(Place::Row));
        }
        _ if v.ready => l.push(Place::Cancel(v.me)),
        // (Player 1 picks the COMs' characters too.)
        On::Host => {
            if !starting() {
                l.push(Place::Players);
            }
            l.extend((0..v.n).filter(|&p| v.looks[p as usize].live).map(Place::Row));
        }
        On::Guest => l.push(Place::Row(v.me)),
    }
    if v.teams.is_some() && v.on != On::Guest {
        l.extend((0..v.n).map(Place::Mark));
    }
    if v.ok {
        l.push(Place::Ok);
    }
    l
}

/// The game's button that tells the screen takes presses: your own.
fn takes_presses(v: &View, b: &Btn) -> bool {
    let me = if v.ready { Place::Cancel(v.me) } else { Place::Row(v.me) };
    b.enabled && (b.name == me.name() || v.on == On::Host && b.name == "BtnSel")
}

/// The screen is up and takes presses (no dialog over it, not leaving).
pub fn up() -> bool {
    let btns = crate::lyt::raw_buttons();
    view(|v| btns.iter().any(|b| takes_presses(v, b))).unwrap_or(false)
}

/// The button list as the port shows it: the rows where they are drawn now.
pub fn fix(mut btns: Vec<Btn>) -> Vec<Btn> {
    let Some(Some((on, grid, live, first))) = view(|v| Some((v.on, v.grid(), live(v), btns.iter().find(|b| takes_presses(v, b)).cloned()?))) else { return btns };
    let port = |name: &str, rect: R| Btn { name: name.into(), root: "port".into(), kind: Kind::Button, enabled: true, rect, pics: Vec::new() };
    if help_open() {
        // The port's help page covers the screen: its OK.
        return vec![port(HELP_OK, OK_BOX)];
    }
    let at = grid.places();
    let lobby = on != On::Training;
    // (The lobby's list has more buttons: names, the game's CANCEL of
    // each place, A / B.)
    btns.retain(|b| match Place::of(&b.name) {
        Some(p) => live.contains(&p),
        // (The game's "?" is under Match Type: F2 / View open our page.)
        None => b.name != "BtnHelp" && (!lobby || b.name == "BtnBack"),
    });
    for b in btns.iter_mut() {
        match Place::of(&b.name) {
            Some(Place::Stage) => b.rect = STAGE_BOX,
            Some(Place::Ok) => b.rect = OK_BOX,
            Some(Place::Cancel(_)) => b.rect = CANCEL_BOX,
            Some(Place::Row(p)) => b.rect = at[p as usize],
            _ => {}
        }
    }
    // (First: they are on their rows, and the first button at a place counts.)
    let marks = live.iter().filter_map(|p| if let Place::Mark(q) = *p { Some(port(&p.name(), mark_of(at[q as usize]))) } else { None });
    btns.splice(0..0, marks);
    if lobby {
        // The COMs' rows, for player 1: the game has no live button there.
        for &p in &live {
            if matches!(p, Place::Row(_)) && !btns.iter().any(|b| b.name == p.name()) {
                let Place::Row(r) = p else { continue };
                btns.push(Btn { name: p.name(), rect: at[r as usize], pics: Vec::new(), ..first.clone() });
            }
        }
        if live.contains(&Place::Players) {
            btns.push(port(PLAYERS, PLAYERS_BAR));
        }
        return btns;
    }
    for p in live.iter().filter_map(|p| if let Place::Row(r @ 4..) = *p { Some(r) } else { None }) {
        btns.push(Btn { name: Place::Row(p).name(), rect: at[p as usize], pics: Vec::new(), ..first.clone() });
    }
    if live.contains(&Place::Players) {
        btns.push(port(PLAYERS, PLAYERS_BAR));
    }
    btns.push(port(TYPE, TYPE_BAR));
    btns
}

/// The button the box goes to from `from` (None: it stays).
pub fn step<'a>(list: &[&'a Btn], from: &Btn, dir: (i32, i32)) -> Option<&'a Btn> {
    let from = Place::of(&from.name)?;
    let to = view(|v| step_over(v.grid(), from, dir, &live(v)))??.name();
    list.iter().copied().find(|b| b.name == to)
}

/// The game's own button behind a name in `fix`'s list.
pub fn game_button(name: &str) -> &str {
    match Place::of(name) {
        Some(Place::Players | Place::Type | Place::Mark(_)) => "BtnChara1P",
        None if name == HELP_OK => "BtnChara1P",
        Some(Place::Row(p)) if p >= 4 || view(|v| v.on == On::Host).unwrap_or(false) => "BtnChara1P",
        _ => name,
    }
}

/// Where the box starts: where it left the screen, else on the stage (a
/// guest: on their row).
pub fn start_name() -> Option<String> {
    let left = *LEFT_AT.lock().unwrap();
    if help_open() {
        return Some(HELP_OK.into());
    }
    let first = view(|v| left.filter(|p| live(v).contains(p)).unwrap_or(live(v)[0]))?;
    Some(first.name())
}

/// The lobby: where the box goes when the button it was on is gone (OK once
/// ready: CANCEL; CANCEL, or OK when someone isn't ready: your row).
pub fn instead_name() -> Option<String> {
    view(|v| (v.on != On::Training).then(|| takes_back(v).name()))?
}

fn takes_back(v: &View) -> Place {
    if v.ready { Place::Cancel(v.me) } else { Place::Row(v.me) }
}

/// The box is on `name` (each pass while the screen is up).
pub fn at(name: &str) {
    if up() {
        if let Some(p) = Place::of(name) {
            *LEFT_AT.lock().unwrap() = Some(p);
        }
    }
}

/// The main menu is up: the next visit starts on the stage.
pub fn forget_place() {
    *LEFT_AT.lock().unwrap() = None;
}

fn contains(r: R, p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

/// The control at `at`, if the wheel may change it.
pub fn value_at(at: (f32, f32)) -> Option<&'static str> {
    // (The type can't be changed once split.)
    let values: &[(&'static str, R)] = if setup_up() {
        &[(TYPE, TYPE_BAR), (PLAYERS, PLAYERS_BAR)]
    } else if host_up() && !starting() {
        &[(PLAYERS, PLAYERS_BAR)]
    } else {
        &[]
    };
    values.iter().find(|v| contains(v.1, at)).map(|v| v.0)
}

/// Where a place on screen is, if a press there goes to another button of
/// the game's.
fn moved_place(v: &View, at: (f32, f32)) -> Option<(Place, (f32, f32))> {
    let rows = v.grid().places();
    v.game.iter().copied().find(|(p, _)| match *p {
        Place::Row(p) => rows.get(p as usize).is_some_and(|&r| contains(r, at)),
        Place::Cancel(_) => contains(CANCEL_BOX, at),
        _ => false,
    })
}

/// A finger or click going down, before the game sees it. True: the port's
/// (the Players control, or the game's hidden buttons between the rows).
pub fn press(at: (f32, f32)) -> bool {
    if help_open() {
        if contains(OK_BOX, at) {
            close_help();
        }
        return true;
    }
    if !up() {
        return false;
    }
    if let Some(d) = selector::hit(TYPE_BAR, at).filter(|_| !lobby()) {
        if step_type() && d != 0 {
            selector::light(TYPE, d, By::Mouse);
        }
        return true;
    }
    let mark = view(|v| (v.on != On::Guest).then(|| marks_at(v, at)))
        .flatten()
        .flatten();
    if let Some(p) = mark {
        press_mark(p);
        return true;
    }
    if contains(GAME_HELP, at) {
        // (The game's "?" isn't drawn.)
        return true;
    }
    if let Some(d) = selector::hit(PLAYERS_BAR, at).filter(|_| !guest()) {
        // (The value itself: the next, after the last the first.)
        if step_players(if d == 0 { 1 } else { d }, d == 0) && d != 0 {
            selector::light(PLAYERS, d, By::Mouse);
        }
        return true;
    }
    if !lobby() && contains(OK_BOX, at) && ok_taken() {
        return true;
    }
    let v = VIEW.lock().unwrap();
    let Some(v) = v.as_ref() else { return false };
    // (The game's OK is under the plate that says who isn't ready.)
    !v.ok && contains(OK_BOX, at) && !v.ready || contains(v.area, at) && moved_place(v, at).is_none()
}

/// A press on the one-window screen's OK, if it isn't the game's: too soon
/// after somebody joined or left, or with people joined, when the
/// split-screen starts.
fn ok_taken() -> bool {
    crate::split::settling() || crate::split::begin()
}

/// Whose A / B mark is at `at`.
fn marks_at(v: &View, at: (f32, f32)) -> Option<u32> {
    v.teams?;
    v.grid().places().iter().position(|&r| contains(mark_of(r), at)).map(|p| p as u32)
}

/// Where the game's large "?" is.
const GAME_HELP: R = [7.0, 40.0, 64.0, 64.0];

/// The row (player 4-7) whose press opened character select last.
static PRESSED_ROW: AtomicU32 = AtomicU32::new(0);
/// Per finger: how far its events are moved (from a row to the game's button).
static MOVED: Mutex<[Option<(f32, f32)>; 8]> = Mutex::new([None; 8]);

/// A finger event at `at` (landscape points) on its way to the game: a press
/// on a row goes to the middle of the game's button for it, its moves and
/// release follow.
pub fn touch_at(id: usize, phase: u32, at: (f32, f32)) -> (f32, f32) {
    let mut moved = MOVED.lock().unwrap();
    let Some(slot) = moved.get_mut(id) else { return at };
    if let Some(v) = VIEW.lock().unwrap().as_ref() {
        start_touch(v, id, phase, at);
    }
    if phase == 0 {
        *slot = None;
        PRESSED_ROW.store(0, Relaxed);
        if up() {
            PRESSED_COM.store(0, Relaxed);
        }
        if up() {
            let v = VIEW.lock().unwrap();
            let v = v.as_ref().unwrap();
            let on = moved_place(v, at);
            if let Some((_, to)) = on {
                *slot = Some((to.0 - at.0, to.1 - at.1));
            }
            let row = on.and_then(|(p, _)| if let Place::Row(p) = p { Some(p) } else { None });
            if v.on == On::Training {
                crate::colorui::set_edit(row.map(|p| p as usize));
            }
            // (On the setup: the game's player behind the row.)
            let row = if v.on == On::Training { row.map(|r| game_row(r, people(&v.looks))) } else { row };
            PRESSED_ROW.store(row.unwrap_or(0), Relaxed);
            if let Some(p) = row.filter(|_| v.on != On::Training) {
                crate::colorui::set_edit(Some(p as usize));
            }
            let com = row.filter(|&p| v.on == On::Host && p != v.me);
            let k = com.map(|p| p + 1 - v.looks.iter().filter(|l| !l.com).count() as u32);
            PRESSED_COM.store(k.unwrap_or(0), Relaxed);
        }
    }
    let d = *slot;
    if phase == 3 {
        *slot = None;
    }
    d.map_or(at, |(dx, dy)| (at.0 + dx, at.1 + dy))
}

/// The COM (1-7) of the lobby whose row opened character select last (0: your
/// own did). Kept while that screen is up.
static PRESSED_COM: AtomicU32 = AtomicU32::new(0);
/// The session is over (split.rs).
pub fn forget_com() {
    PRESSED_COM.store(0, Relaxed);
}

pub fn pressed_com() -> Option<u32> {
    Some(PRESSED_COM.load(Relaxed)).filter(|&k| k > 0)
}

/// The row (player 4-7) a character button press was for, if the last press
/// was on rows 5-8.
pub fn pressed_row() -> Option<u32> {
    Some(PRESSED_ROW.load(Relaxed)).filter(|p| (4..MAX).contains(p))
}

/// Entry of `TRA_FRAME`.
pub fn on_setup_frame(this: u32) {
    SETUP.store(this, Relaxed);
}

/// Each pass, after the input: the new number reaches the game.
pub fn pump(h: &mut Host, c: &mut Cpu) {
    FRAME.store(frame_of(h), Relaxed);
    crate::lang::pump(h);
    if SOUND.swap(false, Relaxed) {
        crate::player::play_se(c, SE_CHANGE);
    }
    if let Some(people) = crate::split::take_set_up() {
        crate::eight::to_session(h, people);
    }
    if TYPE_DUE.swap(false, Relaxed) && setup_up() {
        let team = !crate::eight::team();
        crate::eight::set_type(h, c, team);
        CHANGED.store(true, Relaxed);
        println!("match screen: {}", if team { "Team" } else { "Free For All" });
    }
    if crate::eight::team() {
        // (The session's by player 1's window: the others are told.)
        if let Some(on) = view(|v| v.on).filter(|&on| on != On::Guest) {
            crate::eight::give_teams(h, *TEAMS.lock().unwrap(), on == On::Host);
        }
    }
    if CHANGED.swap(false, Relaxed) {
        let this = SETUP.load(Relaxed);
        if lobby() {
            if host() {
                number_in_lobby(h, c);
            }
        } else if this != 0 && up() {
            // As when the screen opens: `updateState` alone left players 5-8
            // out of the match (score rows, no character on the stage) when
            // the number went up past the one the screen opened with.
            for f in ENTER_COMS {
                crate::guest_call(c, f, &[this]);
            }
            // The match's own count of players is set only when the session is
            // made (`ConnectTraining`, as the screen opens). Lowered after
            // that, it stayed above the characters on the stage, and
            // `GM_CtrlMain::_CheckPCObjects` then stops every character of
            // the match at each step (T pose; the clock and the HUD go on).
            if let Some(net) = protocol(c) {
                crate::guest_call(c, crate::split::SET_GAME_PLAYERS, &[net, crate::eight::players()]);
            }
        }
    }
    if guest() {
        guest_places(h, c);
    }
    if !host() {
        start_seen(None);
    }
    if crate::lyt::raw_buttons().iter().any(|b| b.name == "BtnOffline") {
        crate::textures::want_faces(h);
        crate::textures::want_windows(h);
        forget_place();
    }
}
/// `BioVS_Hdl_LocSetUp_H::OnFrame` (player 1's lobby; its object) and
/// `initJoinRPC()`: enters every COM again, with its 60 s limit (+0x54), state
/// (+0x58) and a flag per place (+0x5c).
pub const LOBBY_FRAME: u32 = 0xa6ecc;
const INIT_JOIN: u32 = 0xa3a7c;
static LOBBY: AtomicU32 = AtomicU32::new(0);

pub fn on_lobby_frame(this: u32) {
    LOBBY.store(this, Relaxed);
}

/// `BioVS_Protocol` (the network's + 4): the places of the match, an entry's
/// peer ID (0: the place is empty), and its virtual `Send(type, ..)`, with
/// `BioVS_PrtSetup_ChangeEntry`'s type: all four places, for the guests.
const SET_ENTRY: u32 = 0x752f4;
const SEND: u32 = 0x10;
const CHANGE_ENTRY: u32 = 4;

/// The network's protocol object.
fn protocol(c: &mut Cpu) -> Option<u32> {
    match crate::guest_call(c, crate::eight::NET_INSTANCE, &[]) {
        0 => None,
        net => Some(net + 4),
    }
}

/// `f` with a fifth argument, 0, on the stack.
fn call_5(h: &mut Host, c: &mut Cpu, f: u32, args: &[u32; 4]) {
    c.r[13] -= 8;
    h.wr32(c.r[13], 0);
    crate::guest_call(c, f, args);
    c.r[13] += 8;
}

/// Player 1 changed the number in the split lobby: the places past it are
/// emptied, the COMs entered again and the guests told (they get the number
/// and P5-P8 from `lobby_message`). The people's places, characters and OKs
/// stay.
fn number_in_lobby(h: &mut Host, c: &mut Cpu) {
    let this = LOBBY.load(Relaxed);
    let Some(net) = protocol(c).filter(|_| this != 0) else { return };
    let (n, people) = (crate::eight::players().min(4), crate::split::players());
    crate::guest_call(c, crate::split::SET_GAME_PLAYERS, &[net, n]);
    for p in people.max(n)..4 {
        call_5(h, c, SET_ENTRY, &[net, p, 0, 0]);
    }
    let before: Vec<u8> = (0..8 + people).map(|k| h.rd8(this + 0x54 + k)).collect();
    crate::guest_call(c, INIT_JOIN, &[this]);
    for (k, b) in before.into_iter().enumerate() {
        h.wr8(this + 0x54 + k as u32, b);
    }
    let send = h.rd32(h.rd32(net) + SEND);
    call_5(h, c, send, &[net, CHANGE_ENTRY, 0, 0]);
    println!("match screen: {} players in the lobby, {n} places", crate::eight::players());
}

/// A guest: as many places as player 1 says.
fn guest_places(h: &Host, c: &mut Cpu) {
    let Some(n) = SHARED.lock().unwrap().as_ref().map(|s| s.n.min(4)) else { return };
    let Some(net) = protocol(c).filter(|&net| h.rd32(net + 0x154c) != n) else { return };
    crate::guest_call(c, crate::split::SET_GAME_PLAYERS, &[net, n]);
    println!("match screen: {n} places");
}

/// `SND_VS_SE_SWITCH` (`Bio4_Sound::PlaySE`): a value changed.
const SE_CHANGE: u32 = 9;

// ---- Drawing ----

/// `BioVS_CommonData` + VS mode (4: Training).
const VS_MODE: u32 = 0x391620 + 0x34;
const TRAINING: u8 = 4;
const LOCAL_MATCH: u8 = 2;
/// OK's top: above the actions bar (lyt.rs `clear_bar` moves it there a
/// frame after the screen opens; here from its first frame).
const OK_Y: i32 = 252;

/// Called with each layout root before it is drawn (rows8.rs). True: drawn
/// here, with the port's rows.
pub fn draw(h: &Host, c: &mut Cpu) -> bool {
    let root = c.r[0];
    main_menu(h, c, root);
    // "Beginning mission" in the split screen (the game: "Local Match").
    if crate::flow::beginning() && crate::lyt::find(h, root, "MessBody", 0).is_some() {
        title(h, c, root);
    }
    if question(h, c, root) || stage_number(h, c, root) {
        return true;
    }
    // (By the mode, not by OnRender: under a dialog the game goes on drawing
    // the layout, dimmed, without it.)
    let mode = h.rd8(VS_MODE);
    if !matches!(mode, TRAINING | LOCAL_MATCH) {
        return false;
    }
    let seen = |o: u32| o != 0 && h.rd8(o + 0x51) != 0;
    let Some(info) = crate::lyt::find(h, root, "Sub_lytCMPLInfo", 0) else { return false };
    let wait = crate::lyt::find(h, root, "GrpMessWait", 0);
    narrow_stage(h, root);
    if !seen(info) {
        // After Cancel the game has the lobby's OK on again a step before
        // its list: it waits for the list.
        let Some(o) = crate::lyt::find(h, root, "BtnOK", 0).filter(|&o| mode == LOCAL_MATCH && wait.is_some() && seen(o)) else { return false };
        h.wr8(o + 0x51, 0);
        crate::guest_call(c, crate::lyt::DRAW, &[root]);
        h.wr8(o + 0x51, 1);
        return true;
    }
    let on = match mode {
        TRAINING => On::Training,
        _ if wait.is_none() => return false,
        _ if h.rd8(LOCAL_CONNECT + LC_HOST) != 0 => On::Host,
        _ => On::Guest,
    };
    let Some(mut now_up) = (if on == On::Training { training(h, c, info) } else { in_lobby(h, c, info, on) }) else { return false };
    let ok = crate::lyt::find(h, root, "BtnOK", 0);
    // (Player 1's OK: the game asks only player 2's mark; here everyone who
    // was started must be in, and ready.)
    let host_waits = on == On::Host && (crate::split::waiting() || !missing(&now_up.looks).is_empty());
    // The game fades its list; in a guest's part only the stage.
    let stage = crate::lyt::find(h, root, "GrpStage", 0);
    let fader = if on == On::Guest { stage.unwrap_or(info) } else { info };
    now_up.solid = h.rd32(fader + 0x4c).min(255) as f32 / 255.0;
    let solid = now_up.solid;
    // (While it fades the game has player 1's OK off.)
    now_up.ok = on == On::Training || (ok.is_some_and(seen) || on == On::Host && solid < 1.0) && !now_up.ready && !host_waits;
    if on == On::Host {
        start_seen(Some(now_up.ok && solid >= 1.0));
    }
    if crate::eight::team() {
        let t = match on {
            On::Training => *TEAMS.lock().unwrap(),
            _ => crate::eight::session_teams(h),
        };
        now_up.teams = Some(t);
        let picked = PICKED.load(Relaxed);
        for (p, l) in now_up.looks.iter_mut().enumerate().take(8) {
            l.team = Some((t[p], on != On::Guest, on != On::Guest && picked == p as u32 + 1));
        }
    } else {
        PICKED.store(0, Relaxed);
    }
    // The split lobby fades as the match begins, a moment before the game says so.
    if solid < 1.0 && VIEW.lock().unwrap().as_ref().is_some_and(|v| v.on == on && going_out(v.solid, solid) && (on == On::Host && starting() || on == On::Guest && v.ready)) {
        crate::loadscr::begin();
    }
    // Going out it stays as it was: the game clears the ready marks as the
    // match begins.
    if let Some(v) = VIEW.lock().unwrap().as_ref().filter(|v| v.on == on && v.n == now_up.n && frame_of(h).wrapping_sub(v.frame) <= 2 && going_out(v.solid, solid)) {
        (now_up.looks, now_up.ok, now_up.ready) = (v.looks.clone(), v.ok, v.ready);
    }
    let foot = foot_ui(h, &now_up, wait.filter(|&o| seen(o)));
    COMS.store(now_up.looks.iter().enumerate().fold(0, |bits, (p, l)| bits | (l.com as u32) << p), Relaxed);
    let n = now_up.n;
    let grid = now_up.grid();
    let now = h.ui.now();
    let ui = {
        let mut guard = VIEW.lock().unwrap();
        let frame = frame_of(h);
        let before = guard.take().filter(|v| v.on == on && frame.wrapping_sub(v.frame) <= 2);
        if before.is_none() {
            // (Opened anew: no mark is picked.)
            PICKED.store(0, Relaxed);
        }
        if let Some(v) = before {
            if v.grid() != grid {
                now_up.from = v.grid().places().into_iter().zip(v.looks).collect();
                now_up.changed_at = now;
            } else {
                (now_up.from, now_up.changed_at) = (v.from, v.changed_at);
            }
        }
        let v = guard.insert(View { frame, ..now_up });
        let t = ((now - v.changed_at) / MOVE_TIME).clamp(0.0, 1.0) as f32;
        let mut ui = rows_ui(&grid.places(), &v.looks, &v.from, t);
        if grid.teams.is_some() {
            ui.extend(headings_ui(n).into_iter().map(|u| u.faded(if v.from.is_empty() || v.from[0].1.team.is_some() { 1.0 } else { t })));
        }
        ui.extend(type_ui(grid.teams.is_some(), on == On::Training));
        ui.extend(players_ui(n, on == On::Training || on == On::Host && !starting(), people(&v.looks), grid.teams.is_some()));
        ui
    };
    if let Some(o) = ok {
        crate::lyt::move_to_y(h, o, OK_Y);
    }
    let navi = crate::lyt::find(h, root, "GrpNaviwin", 0).filter(|&o| seen(o));
    // The game loads its sheets when it first draws from them: its own list
    // is drawn once, unseen.
    if crate::textures::sheet(Sheet::Labels).is_none() || (on != On::Training && crate::textures::sheet(Sheet::Marks).is_none()) {
        // SAFETY: the game's thread, its GL context current, inside its drawing.
        unsafe { gl21::ColorMask(0, 0, 0, 0) };
        crate::lyt::draw_part(c, info);
        unsafe { gl21::ColorMask(1, 1, 1, 1) };
    }
    title(h, c, root);
    // Left out of the game's own drawing: what is drawn here, and the "?"
    // (F2 / View open the port's page).
    let help = crate::lyt::find(h, root, "BtnHelp", 0);
    let left_out: Vec<u32> = [Some(info), navi, help, ok.filter(|_| !foot.is_empty()), wait.filter(|_| !foot.is_empty())]
        .into_iter()
        .flatten()
        .filter(|&o| seen(o))
        .collect();
    for &o in &left_out {
        h.wr8(o + 0x51, 0);
    }
    // The plate under the stage and player 1's OK: the game leaves the one
    // as it is and takes the other away at once.
    let ok_back = ok.filter(|&o| on == On::Host && solid < 1.0 && foot.is_empty() && !seen(o));
    let mut faded = Vec::new();
    if on != On::Guest && solid < 1.0 {
        for o in [stage, ok.filter(|&o| on == On::Host && (ok_back.is_some() || seen(o)))].into_iter().flatten() {
            faded.extend(fade_parts(h, o, solid));
        }
    }
    if let Some(o) = ok_back {
        h.wr8(o + 0x51, 1);
    }
    // The loading screen's page (loadscr.rs): this picture without the
    // controls, OK's plate the last to be drawn.
    let page = !crate::loadscr::on() && solid >= 1.0 && navi.is_none() && h.rd32(root + 0x4c) >= 255;
    let ok_last = ok.filter(|&o| page && seen(o));
    if let Some(o) = ok_last {
        h.wr8(o + 0x51, 0);
    }
    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    if page {
        // SAFETY: the game's thread, its GL context current, inside its drawing.
        unsafe { crate::gfx::copy_page() };
    }
    if let Some(o) = ok_last {
        h.wr8(o + 0x51, 1);
        crate::lyt::draw_part(c, o);
    }
    if let Some(o) = ok_back {
        h.wr8(o + 0x51, 0);
    }
    for (o, a) in faded {
        h.wr32(o + 0x4c, a);
    }
    for &o in &left_out {
        h.wr8(o + 0x51, 1);
    }
    // As see-through as the layout itself (the game fades it in and out);
    // dimmed under "Beginning mission".
    let a = h.rd32(root + 0x4c).min(255) as f32 / 255.0 * if navi.is_some() { LEAVING } else { 1.0 } * solid;
    let ui: Vec<Ui> = ui.into_iter().chain(foot.into_iter().filter(|_| navi.is_none())).map(|u| u.faded(a)).collect();
    // SAFETY: the game's thread, its GL context current, inside its drawing.
    unsafe { crate::gfx::draw_in_game(&ui) };
    if let Some(o) = navi {
        crate::lyt::draw_part(c, o);
    }
    true
}

/// The stage's plate makes room for the selectors beside it: 192 points wide
/// (250 in the game's layout), its picture and frame with it, the name in the
/// middle of what is free. Another person's part has only a grey plate with
/// the name (`GrpStage`).
fn narrow_stage(h: &Host, root: u32) {
    // (Every place a part keeps: event_prompt in lyt.rs.)
    let place = |o: u32, x: i32, w: Option<i32>| {
        for k in [0x30, 0x3c, 0x58, 0x64] {
            h.wr32(o + k, x as u32);
        }
        for k in [0x44, 0x6c].into_iter().filter(|_| w.is_some()) {
            h.wr32(o + k, w.unwrap() as u32);
        }
    };
    let name = |o: u32, middle: i32| place(o, middle - h.rd32(o + 0x44) as i32 / 2, None);
    let plate = |o: u32| place(o, 146, Some(200));
    let kids = |o: u32| -> Vec<u32> {
        let (n, k) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
        if k == 0 || n > 32 { Vec::new() } else { (0..n).map(|i| h.rd32(k + 4 * i)).filter(|&k| k != 0).collect() }
    };
    let width = |o: u32| h.rd32(o + 0x44) as i32;
    let button = crate::lyt::find(h, root, "BtnSel", 0);
    let own = button.is_some_and(|b| h.rd8(b + 0x51) != 0);
    if let Some(b) = button {
        place(b, 138, Some(204));
        for (k, v) in [138, 39, 204, 44].into_iter().enumerate() {
            h.wr32(b + 0xb0 + 4 * k as u32, v);
            h.wr32(b + 0xc4 + 4 * k as u32, v);
        }
        for o in kids(b) {
            if crate::lyt::name_of(h, o).starts_with("Title") {
                name(o, STAGE_NAME);
                continue;
            }
            place(o, 138, Some(208));
            for p in kids(o) {
                match width(p) {
                    48 => place(p, 138, None),
                    42 => place(p, 141, None),
                    200.. => plate(p),
                    _ => {}
                }
            }
        }
    }
    if let Some(g) = crate::lyt::find(h, root, "GrpStage", 0) {
        plate(g);
        for o in kids(g) {
            match crate::lyt::name_of(h, o).as_str() {
                "MessSel" => name(o, if own { STAGE_NAME } else { 246 }),
                _ if width(o) >= 200 => plate(o),
                _ => {}
            }
        }
    }
}
/// The middle of the stage's name, right of its picture.
const STAGE_NAME: i32 = 256;

/// A part and all in it `solid` times as solid; gives what they had.
fn fade_parts(h: &Host, o: u32, solid: f32) -> Vec<(u32, u32)> {
    let (mut had, mut todo) = (Vec::new(), vec![o]);
    while let Some(o) = todo.pop() {
        let a = h.rd32(o + 0x4c);
        had.push((o, a));
        h.wr32(o + 0x4c, (a.min(255) as f32 * solid) as u32);
        let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
        if kids != 0 && n < 64 && had.len() < 256 {
            todo.extend((0..n).map(|i| h.rd32(kids + 4 * i)).filter(|&k| k != 0));
        }
    }
    had
}

// ---- The help page ----

/// Its OK's name in the button list.
const HELP_OK: &str = "PortHelpOK";
/// Open, and when it was opened or closed.
static HELP: Mutex<(bool, f64)> = Mutex::new((false, -9.0));
const HELP_FADE: f64 = 0.2;

pub fn help_open() -> bool {
    HELP.lock().unwrap().0
}

/// F2 / View on the Match screen (not another person's part): opens or
/// closes it. False: another screen, the game's own help.
pub fn help_key(now: f64) -> bool {
    if help_open() {
        close_help();
        return true;
    }
    if !has_help() {
        return false;
    }
    *HELP.lock().unwrap() = (true, now);
    SOUND.store(true, Relaxed);
    true
}

/// F2 / View open the page here.
pub fn has_help() -> bool {
    setup_up() || host_up()
}

pub fn close_help() {
    let mut h = HELP.lock().unwrap();
    if h.0 {
        *h = (false, NOW.lock().unwrap().0);
        SOUND.store(true, Relaxed);
    }
}
static NOW: Mutex<(f64,)> = Mutex::new((0.0,));

/// The page's lines (an empty one: a new paragraph; "@": the A button).
const HELP_TEXT: [Word; 8] = [
    ["Choose 2 to 8 players.", "Choisissez de 2 \u{e0} 8 joueurs.", "Elige de 2 a 8 jugadores.", "请选择 2 到 8 名玩家。", "請選擇 2 到 8 名玩家。"],
    ["", "", "", "", ""],
    ["Up to 4 people can play on this PC:", "Jusqu'\u{e0} 4 personnes peuvent jouer sur ce PC :", "En este PC pueden jugar hasta 4 personas:", "这台电脑最多可供 4 人同时对战：", "這台電腦最多可供 4 人同時對戰："],
    ["each presses @ on a controller to join.", "chacune appuie sur @ sur une manette pour entrer.", "cada una pulsa @ en un mando para unirse.", "每人按各自的 @ 钮加入。", "每人按各自的 @ 鈕加入。"],
    ["", "", "", "", ""],
    ["COM players fill the rest.", "Les joueurs IA compl\u{e8}tent la partie.", "Los jugadores COM completan la partida.", "其余由 COM 加入。", "其餘由 COM 加入。"],
    ["", "", "", "", ""],
    ["Select your row or a COM row|to change the character.", "Choisissez votre ligne ou une ligne IA|pour changer de personnage.", "Elige tu fila o una fila COM|para cambiar el personaje.", "选择自己或 COM 的行，可更换角色。", "選擇自己或 COM 的行，可更換角色。"],
];
const TEXT_GREY: [f32; 4] = [0.82, 0.82, 0.82, 1.0];
const GREEN_TEXT: [f32; 4] = [0.624, 0.906, 0.812, 1.0];

/// The help page as it stands now (over the screen).
pub fn help_ui(now: f64, kind: crate::pads::Kind) -> Vec<Ui> {
    NOW.lock().unwrap().0 = now;
    if help_open() && view(|_| ()).is_none() {
        close_help();
    }
    let (open, since) = *HELP.lock().unwrap();
    let t = ((now - since) / HELP_FADE).clamp(0.0, 1.0) as f32;
    let a = if open { t } else { 1.0 - t };
    if a <= 0.0 {
        return Vec::new();
    }
    let mut ui = vec![Ui::Rect([0.0, 0.0, 480.0, 320.0], [0.0, 0.005, 0.01, 0.78])];
    ui.extend(back(77.5, 14.5, 325.0, 235.0, [1.0, 1.0, 1.0, 0.97], [0.0; 3]));
    let lines: Vec<&str> = HELP_TEXT.iter().flat_map(|w| pick(w).split('|')).collect();
    let width = |l: &str, size: f32| l.split('@').map(|p| label_width(p, size)).sum::<f32>() + 15.0 * l.matches('@').count() as f32;
    let mut size = 25.0;
    while lines.iter().any(|l| width(l, size) > 286.0) && size > 10.0 {
        size -= 0.5;
    }
    let mut y = 41.0;
    for l in lines {
        if l.is_empty() {
            y += 12.0;
            continue;
        }
        let mut x = 97.0;
        for (i, part) in l.split('@').enumerate() {
            if i > 0 {
                crate::actions::pad_prompt(&mut ui, crate::actions::Pad::Face("A"), (x + 1.0 + crate::actions::PROMPT / 2.0, y), kind);
                x += 15.0;
            }
            ui.push(Ui::Label((x, y - 0.2), part.into(), size, TEXT_GREY));
            x += label_width(part, size);
        }
        y += 20.0;
    }
    ui.push(pic(Sheet::Plates, [1.0, 3.0, 154.0, 30.0], OK_BOX, [1.0; 4]));
    ui.push(centred(crate::actions::Act::Ok.label(), (240.0, 274.0), 25.0, GREEN_TEXT));
    ui.into_iter().map(|u| u.faded(a)).collect()
}

// ---- Stage select ----

/// The page number's plate: above OK (the game has it on OK).
const PAGE: R = [202.0, 224.0, 76.0, 19.0];
/// Coin Shoot's: between the stage's name (to y 65) and its records (from
/// 81), lyt.rs `coin_stage`.
const COIN_PAGE: R = [202.0, 65.5, 76.0, 15.0];

/// The frame stage select (the Match screen's or Coin Shoot's) was last
/// drawn in.
static STAGE_PAGE: AtomicU64 = AtomicU64::new(u64::MAX);

/// Stage select is on screen: Q / E turn its pages, as LB / RB (input.rs).
pub fn stage_page() -> bool {
    FRAME.load(Relaxed).wrapping_sub(STAGE_PAGE.load(Relaxed)) <= 2
}

/// Stage select: the page number is drawn here, off OK. True: drawn.
fn stage_number(h: &Host, c: &mut Cpu, root: u32) -> bool {
    let part = |n: &str| crate::lyt::find(h, root, n, 0);
    let (Some(now), Some(max), Some(slash), Some(_), Some(_)) = (part("InfoPageNow"), part("InfoPageMax"), part("MessSlash"), part("MessSel"), part("BtnPrev")) else { return false };
    // (Character select has these parts too: not stage select.)
    if part("ImgChara").is_some() {
        return false;
    }
    STAGE_PAGE.store(frame_of(h), Relaxed);
    // Coin Shoot's: between the stage's name and its records (lyt.rs makes
    // room and hides the game's).
    let coin = part("Sub_lytStgInfoCC").is_some();
    if !coin && !matches!(h.rd8(VS_MODE), TRAINING | LOCAL_MATCH) {
        return false;
    }
    let (plate, size) = if coin { (COIN_PAGE, 16.0) } else { (PAGE, 18.0) };
    let digit = |o: u32| String::from_utf16_lossy(&crate::rows8::text_of(h, o)).trim_matches(['\0', ' ']).to_string();
    let text = format!("{} / {}", digit(now), digit(max));
    // The number's parts: on its line, between x 200 and 280.
    let y = crate::lyt::rect_of(h, slash)[1];
    let (n, kids) = (h.rd32(root + 0x18).min(255), h.rd32(root + 0xc));
    let hidden: Vec<u32> = (0..n)
        .map(|i| h.rd32(kids + 4 * i))
        .filter(|&o| {
            let r = crate::lyt::rect_of(h, o);
            (y - 3.0..=y).contains(&r[1]) && r[0] >= 200.0 && r[0] + r[2] <= 280.0 && r[3] <= 24.0 && h.rd8(o + 0x51) != 0
        })
        .collect();
    for &o in &hidden {
        h.wr8(o + 0x51, 0);
    }
    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    for &o in &hidden {
        h.wr8(o + 0x51, 1);
    }
    let a = h.rd32(root + 0x4c).min(255) as f32 / 255.0;
    if digit(now).is_empty() || digit(max).is_empty() {
        // (The page's first picture: no number yet.)
        return true;
    }
    let ui = crate::selector::counter(plate, &text, size);
    // SAFETY: the game's thread, its GL context current, inside its drawing.
    unsafe { crate::gfx::draw_in_game(&ui.into_iter().map(|u| u.faded(a)).collect::<Vec<_>>()) };
    true
}

// ---- The question before going back ----

/// Someone's game closed by itself (for 3: the right number).
const GONE: Word = ["P3 is gone. Go back.", "J3 est parti. Retour.", "J3 se fue. Vuelve.", "玩家 3 已离开，请返回", "玩家 3 已離開，請返回"];

/// The same, on their row.
const GONE_ROW: Word = ["Gone", "Parti", "Se fue", "已离开", "已離開"];

/// `GONE`'s first sentence, for player `p` (split.rs: their part of the window).
pub fn gone_line(p: u32) -> String {
    first_sentence(pick(&GONE)).replace('3', &p.to_string())
}

fn first_sentence(s: &str) -> &str {
    s.find(['.', '，']).map_or(s, |i| if s[i..].starts_with('.') { &s[..=i] } else { &s[..i] })
}

const BACK_QUESTION: Word = [
    "Go back? The split-screen closes.",
    "Retour ? L'\u{e9}cran partag\u{e9} se ferme.",
    "\u{bf}Volver? Se cierra la pantalla dividida.",
    "返回？画面切分将结束。",
    "返回？畫面切分將結束。",
];

/// Player 1's Back in the split lobby: the game's dialog ("You will leave
/// your current game session..."), with our question and title. True: drawn.
fn question(h: &Host, c: &mut Cpu, root: u32) -> bool {
    if crate::split::players() < 2 || crate::split::child().is_some() || !crate::flow::leave_asked() {
        return false;
    }
    if crate::lyt::find(h, root, "SlBtnYes", 0).is_none() {
        return false;
    }
    let Some(body) = crate::lyt::find(h, root, "MessBody", 0).filter(|&o| h.rd8(o + 0x51) != 0) else { return false };
    title(h, c, root);
    h.wr8(body + 0x51, 0);
    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    h.wr8(body + 0x51, 1);
    let line = pick(&BACK_QUESTION);
    let a = h.rd32(root + 0x4c).min(255) as f32 / 255.0 * h.rd32(body + 0x4c).min(255) as f32 / 255.0;
    // SAFETY: the game's thread, its GL context current, inside its drawing.
    unsafe { crate::gfx::draw_in_game(&[centred(line, (240.0, 125.0), fitting(line, 25.0, 290.0), WHITE).faded(a)]) };
    true
}

/// The game's text "Local Match": the screen's title (its button on the main
/// menu is the game's own).
const LOCAL_MATCH_TEXT: u32 = 89;
/// The game's text "Coin Shoot".
const COIN_SHOOT_TEXT: u32 = 128;

/// The screen's title: the game shows "Training" there, or the session's
/// name (player 1's).
fn title(h: &Host, c: &mut Cpu, root: u32) {
    if let Some(head) = crate::lyt::find(h, root, "MessHead", 0) {
        match_text(h, c, head);
    }
}

/// Text part `o` reads the game's text `id`.
fn game_text(h: &Host, c: &mut Cpu, o: u32, id: u32) {
    let words = crate::guest_call(c, crate::rows8::GET_GAME, &[crate::rows8::TEXT_SYS, id]);
    if words == 0 {
        return;
    }
    let want: Vec<u16> = (0..64).map(|k| h.rd16(words + 2 * k)).take_while(|&u| u != 0).collect();
    if crate::rows8::text_of(h, o) != want {
        crate::rows8::set_text(h, c, o, words);
    }
}

/// Text part `o` reads "Local Match", in the game's words.
fn match_text(h: &Host, c: &mut Cpu, o: u32) {
    game_text(h, c, o, LOCAL_MATCH_TEXT);
}

/// The main menu: its Local Match button leads to the Match screen as it is,
/// its Single Player button is Coin Shoot (flow.rs has where they go). Each has
/// its text twice, for its two looks.
fn main_menu(h: &Host, c: &mut Cpu, root: u32) {
    let Some(coins) = crate::lyt::find(h, root, "BtnSingle", 0) else { return };
    crate::lang::set(crate::lang::in_use(h));
    for look in ["TitleWait", "TitlePress"] {
        if let Some(o) = crate::lyt::find(h, coins, look, 0) {
            game_text(h, c, o, COIN_SHOOT_TEXT);
        }
        // Reset Data is the last page of the Profile (profile.rs).
        if let Some(o) = crate::lyt::find(h, root, "BtnReset", 0).and_then(|b| crate::lyt::find(h, b, look, 0)) {
            crate::profile::title(h, c, o);
        }
    }
}

/// A part's touch area.
fn touch_area(h: &Host, o: u32) -> R {
    [0xb0, 0xb4, 0xb8, 0xbc].map(|k| h.rd32(o + k) as i32 as f32)
}

fn middle(r: R) -> (f32, f32) {
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

/// What contains all of `areas`.
fn around(areas: &[R]) -> R {
    let a = areas.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, r| {
        [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[0] + r[2]), a[3].max(r[1] + r[3])]
    });
    [a[0], a[1], a[2] - a[0], a[3] - a[1]]
}

fn device(h: &Host) -> Scheme {
    crate::notice::scheme(h.gfx.as_ref().map_or(0, |g| g.window.pad_count()))
}

fn text(h: &Host, o: Option<u32>) -> String {
    o.map_or(String::new(), |o| String::from_utf16_lossy(&crate::rows8::text_of(h, o)))
}

/// How many of them are people.
fn people(looks: &[Look]) -> u32 {
    looks.iter().filter(|l| !l.com).count() as u32
}

/// The game's player behind row `r` of the setup: the game knows you and its
/// COMs; people who joined push the COMs down (COM 1 keeps its character).
fn game_row(r: u32, people: u32) -> u32 {
    if r < people { 0 } else { r + 1 - people }
}

/// Training's setup: you and COMs, all yours to change, and between them
/// who joined.
fn training(h: &Host, c: &mut Cpu, info: u32) -> Option<View> {
    let part = |name: String| crate::lyt::find(h, info, &name, 0);
    let n = crate::eight::players();
    let (mut game, mut areas, mut looks) = (Vec::new(), Vec::new(), Vec::new());
    let people = crate::split::people().min(n);
    for p in 0..n.max(4) {
        let own = p == 0;
        let row = if own { 0 } else { p + people - 1 };
        let (name, ch) = if p < 4 {
            let b = part(Place::Row(p).name())?;
            let r = touch_area(h, b);
            areas.push(r);
            game.push((Place::Row(row), middle(r)));
            let name = text(h, part(format!("MessName{}P", p + 1)));
            // (The game enters its COMs a frame after the screen opens.)
            let name = if name.is_empty() && !own { String::from_utf16_lossy(&crate::eight::com_name(h, c, p)) } else { name };
            (name, crate::rows8::portrait(h, b).unwrap_or(0))
        } else {
            let last = game[3].1;
            game.push((Place::Row(row), last));
            (String::from_utf16_lossy(&crate::eight::bot_name(h, c, p)), crate::eight::tra_char(p) as usize)
        };
        if own {
            let joined: Vec<_> = (2..=people).map(|k| (crate::split::local_name(&name, k), Scheme::Controller(crate::split::kind_of_player(k)))).collect();
            looks.push(Look::own(name, Some(ch), device(h)));
            looks.extend(joined.into_iter().map(|(name, device)| Look { own: false, joined: true, live: false, ..Look::own(name, None, device) }));
        } else if row < n {
            looks.push(Look::com(name, Some(ch), true));
        }
    }
    game.truncate((n + 1 - people) as usize);
    // Each one's colour, as the match will paint it.
    let chars: Vec<Option<usize>> = looks.iter().map(|l| l.ch).collect();
    for (l, colour) in looks.iter_mut().zip(crate::recolor::match_balls(&chars, people as usize)) {
        l.ball = colour.map(crate::recolor::swatch);
    }
    Some(View { frame: 0, on: On::Training, n, teams: None, me: 0, ok: true, ready: false, game, area: around(&areas), from: Vec::new(), changed_at: f64::MIN, looks, solid: 1.0 })
}

/// The Local Match lobby: P1-P4 from the game's list, P5-P8 from the host's
/// records (a guest: from player 1's message).
fn in_lobby(h: &Host, c: &mut Cpu, info: u32, on: On) -> Option<View> {
    let host = on == On::Host;
    let part = |name: String| crate::lyt::find(h, info, &name, 0);
    let seen = |o: u32| h.rd8(o + 0x51) != 0;
    let me = crate::guest_call(c, GET_MY_IDX, &[LOCAL_CONNECT]).min(3);
    let net = crate::guest_call(c, crate::eight::NET_INSTANCE, &[]);
    let told = SHARED.lock().unwrap().clone().filter(|_| !host);
    let n = told.as_ref().map_or(crate::eight::players(), |t| t.n);
    let own_device = device(h);
    DEVICES.lock().unwrap()[me as usize] = Some(own_device);
    let devices = if host { *DEVICES.lock().unwrap() } else { told.as_ref().map_or([None; 4], |t| t.devices) };
    let (mut game, mut areas, mut looks) = (Vec::new(), Vec::new(), Vec::new());
    let mut coms = 0u8;
    let mut cancel = false;
    for p in 0..4 {
        let b = part(Place::Row(p).name())?;
        let r = touch_area(h, b);
        areas.push(r);
        areas.extend(part(format!("BtnName{}P", p + 1)).map(|o| touch_area(h, o)));
        let own = p == me;
        if let Some(o) = part(Place::Cancel(p).name()) {
            areas.push(touch_area(h, o));
            if own && seen(o) {
                cancel = true;
                game.push((Place::Cancel(p), middle(touch_area(h, o))));
            }
        }
        if own {
            game.push((Place::Row(p), middle(r)));
        }
        // The game's entry of a COM has the negative of its place as its ID.
        let id = |k: u32| if net == 0 { 0 } else { h.rd32(net + 4 + ENTRY_ID + ENTRY_SIZE * p + k) };
        let com = told.as_ref().map_or(p > 0 && id(0) as i32 == -(p as i32) && id(4) == u32::MAX, |t| t.coms & (1 << p) != 0);
        coms |= (com as u8) << p;
        // An empty place (someone still joining) has no signal icon. (Nor has
        // a COM after someone's game closed, for player 1: it is still in.)
        let here = own || com || part(format!("ImgIconAntn{}P", p + 1)).is_some_and(seen);
        let name = if here { text(h, part(format!("MessName{}P", p + 1))) } else { String::new() };
        let ch = crate::rows8::portrait(h, b).filter(|_| here);
        // (Your own: with CANCEL, not a second later.)
        let ready = !com && here && if own && !host { cancel } else { part(format!("ImgOK{}P", p + 1)).is_some_and(seen) };
        let device = match (com, own) {
            (true, _) => None,
            (_, true) => Some(own_device),
            _ => devices[p as usize].filter(|_| here),
        };
        let ball = ch.map(|ch| crate::recolor::swatch(crate::recolor::colour_of(p as usize, ch)));
        let look = Look { name, ch, own, com, joined: false, gone: false, live: own || host && com, ready, device, ball, team: None, left: false };
        let gone = host && !own && !com && crate::split::lost(p + 1);
        looks.push(if gone { Look { ch: None, gone, ready: false, device: None, ball: None, ..look } } else { look });
    }
    looks[me as usize].live = !cancel;
    let more: Vec<(Option<usize>, String)> = match &told {
        Some(t) => t.more.clone(),
        None => (4..n)
            .map(|p| (crate::eight::record_char(h, c, p).map(|ch| ch as usize), String::from_utf16_lossy(&crate::eight::bot_name(h, c, p))))
            .collect(),
    };
    let colours = crate::recolor::lobby_more(&more.iter().map(|m| m.0).collect::<Vec<_>>());
    if host {
        tell(lobby_message(n, coms, crate::teams::bits(chosen_teams()), devices, &more));
    } else {
        tell(vec![FROM_GUEST, me as u8, scheme_byte(Some(own_device))]);
    }
    for ((ch, name), colour) in more.into_iter().zip(colours) {
        looks.push(Look { ball: colour.map(crate::recolor::swatch), ..Look::com(name, ch, host) });
    }
    looks.truncate(n as usize);
    // A COM's row opens character select with your own button.
    if let Some(own) = game.iter().find(|g| g.0 == Place::Row(me)).map(|g| g.1) {
        game.extend((0..n).filter(|&p| p != me && looks[p as usize].live).map(|p| (Place::Row(p), own)));
    }
    Some(View { frame: 0, on, n, teams: None, me, ok: false, ready: cancel, game, area: around(&areas), from: Vec::new(), changed_at: f64::MIN, looks, solid: 1.0 })
}

/// `BioVS_LocalConnect` (static): + 4: this window made the session.
const LOCAL_CONNECT: u32 = 0x391b88;
const LC_HOST: u32 = 4;
/// `BioVS_LocalConnect::GetMyIdx()`.
const GET_MY_IDX: u32 = 0xaa1a8;
/// The protocol's entries of the players: peer ID (i64), name.
pub const ENTRY_ID: u32 = 0x14;
pub const ENTRY_SIZE: u32 = 0x38;

// ---- What player 1's window tells the others ----

/// The lobby as player 1's window told it.
#[derive(Clone, PartialEq, Debug)]
struct Shared {
    n: u32,
    /// Which of P1-P4 are COMs (bits).
    coms: u8,
    /// Everyone's team (teams.rs `bits`).
    teams: u8,
    devices: [Option<Scheme>; 4],
    /// P5..: character, name.
    more: Vec<(Option<usize>, String)>,
}
static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
/// Each person's device: your own, and as the guests told player 1.
static DEVICES: Mutex<[Option<Scheme>; 4]> = Mutex::new([None; 4]);
/// What this window has to say, and whether that is new.
static MESSAGE: Mutex<(Vec<u8>, bool)> = Mutex::new((Vec::new(), false));

const FROM_HOST: u8 = 0;
const FROM_GUEST: u8 = 1;

fn scheme_byte(s: Option<Scheme>) -> u8 {
    match s {
        None => 0,
        Some(Scheme::Keyboard) => 1,
        // (2 was every controller before 0.6.)
        Some(Scheme::Controller(k)) => 2 + k as u8,
    }
}

fn scheme_of(b: u8) -> Option<Scheme> {
    match b {
        0 => None,
        1 => Some(Scheme::Keyboard),
        // (A kind of a later version: a controller.)
        _ => Some(Scheme::Controller(crate::pads::Kind::from_number(b - 2))),
    }
}

/// `FROM_HOST`, the number, the COMs' bits, the teams' bits, 4 devices, then for P5 on the
/// character (255: not known), the name's length and the name.
fn lobby_message(n: u32, coms: u8, teams: u8, devices: [Option<Scheme>; 4], more: &[(Option<usize>, String)]) -> Vec<u8> {
    let mut v = vec![FROM_HOST, n as u8, coms, teams];
    v.extend(devices.map(scheme_byte));
    for (ch, name) in more {
        let name: String = name.chars().take(20).collect();
        v.extend([ch.map_or(255, |c| c as u8), name.len() as u8]);
        v.extend(name.as_bytes());
    }
    v
}

fn read_message(m: &[u8]) -> Option<Shared> {
    let (&[kind, n, coms, teams, d0, d1, d2, d3], mut rest) = m.split_first_chunk::<8>()?;
    if kind != FROM_HOST || !(MIN..=MAX).contains(&(n as u32)) {
        return None;
    }
    let mut more = Vec::new();
    while let [ch, len, tail @ ..] = rest {
        let name = tail.get(..*len as usize)?;
        more.push((Some(*ch as usize).filter(|&c| c < 3), String::from_utf8_lossy(name).into_owned()));
        rest = &tail[*len as usize..];
    }
    (more.len() == (n as usize).saturating_sub(4)).then_some(Shared { n: n as u32, coms, teams, devices: [d0, d1, d2, d3].map(scheme_of), more })
}

fn tell(m: Vec<u8>) {
    let mut g = MESSAGE.lock().unwrap();
    if g.0 != m {
        *g = (m, true);
    }
}

/// gamekit.rs: what to send to every connected window, and whether it is new
/// (asked once).
pub fn message() -> (Vec<u8>, bool) {
    let mut g = MESSAGE.lock().unwrap();
    (g.0.clone(), std::mem::take(&mut g.1))
}

/// gamekit.rs: another window's message. `guest`: this window is one.
pub fn on_message(m: &[u8], guest: bool) {
    if guest {
        let Some(s) = read_message(m) else { return };
        crate::teams::told(s.teams);
        let mut g = SHARED.lock().unwrap();
        if g.as_ref() != Some(&s) {
            println!("match screen: player 1 says {} players, teams {:08b}, {:?}", s.n, s.teams, s.more);
            set_both(s.n);
            *g = Some(s);
        }
    } else if let [FROM_GUEST, p @ 1..=3, d] = *m {
        DEVICES.lock().unwrap()[p as usize] = scheme_of(d);
    }
}

/// The rows' opacity under "Beginning mission".
const LEAVING: f32 = 0.45;

/// The rows, `t` (0-1) of the way from the ones before the last change.
fn rows_ui(at: &[R], looks: &[Look], from: &[(R, Look)], t: f32) -> Vec<Ui> {
    let ease = 1.0 - (1.0 - t) * (1.0 - t);
    // Out in the first half, in in the second: the first column slides
    // through the second one's place.
    let (out, into) = (1.0 - (2.0 * t).min(1.0), (2.0 * t - 1.0).max(0.0));
    let mut ui = Vec::new();
    if t < 1.0 {
        for (p, (r, look)) in from.iter().enumerate().skip(at.len()) {
            ui.extend(row_ui(*r, p as u32, look).into_iter().map(|u| u.faded(out)));
        }
    }
    for (p, (&r, look)) in at.iter().zip(looks).enumerate() {
        match from.get(p).filter(|_| t < 1.0) {
            Some((f, _)) => {
                let r = [f[0] + (r[0] - f[0]) * ease, f[1] + (r[1] - f[1]) * ease, r[2], f[3] + (r[3] - f[3]) * ease];
                ui.extend(row_ui(r, p as u32, look));
            }
            None if t < 1.0 && !from.is_empty() => ui.extend(row_ui(r, p as u32, look).into_iter().map(|u| u.faded(into))),
            None => ui.extend(row_ui(r, p as u32, look)),
        }
    }
    ui
}

/// A picture from one of the game's sheets.
pub(crate) fn pic(sheet: Sheet, src: R, at: R, colour: [f32; 4]) -> Ui {
    Ui::Pic { sheet, src, at, colour, add: [0.0; 3] }
}

/// An outline inside `r`, as rectangles (they can fade).
pub fn outline([x, y, w, h]: R, c: [f32; 3], t: f32) -> [Ui; 4] {
    let c = [c[0], c[1], c[2], 1.0];
    [Ui::Rect([x, y, w, t], c), Ui::Rect([x, y + h - t, w, t], c), Ui::Rect([x, y + t, t, h - 2.0 * t], c), Ui::Rect([x + w - t, y + t, t, h - 2.0 * t], c)]
}

/// The row's background: the list window's lit top and foot and its stripes
/// at their own size, its soft ends narrowed.
pub(crate) fn back(x: f32, y: f32, w: f32, h: f32, colour: [f32; 4], add: [f32; 3]) -> Vec<Ui> {
    const END: f32 = 24.0;
    let (top, foot) = (9.0, 8.0);
    let mut bands = vec![(115.0, 0.0, top)];
    let mut at = top;
    while at < h - foot {
        let b = (h - foot - at).min(38.0);
        bands.push((128.0, at, b));
        at += b;
    }
    bands.push((174.0, h - foot, foot));
    let mid = w - 2.0 * END;
    let mut v = Vec::new();
    for (sy, dy, b) in bands {
        for (sx, sw, dx, dw) in [(3.0, 46.0, 0.0, END), (49.0, mid, END, mid), (306.0, 46.0, w - END, END)] {
            v.push(Ui::Pic { sheet: Sheet::Windows, src: [sx, sy, sw, b], at: [x + dx, y + dy, dw, b], colour, add });
        }
    }
    v
}

/// A character's face on the character select sheet (60 x 40 texels).
const FACES: [(f32, f32); 3] = [(50.0, 34.0), (211.0, 39.0), (374.0, 40.0)];

pub(crate) fn row_ui(r: R, p: u32, look: &Look) -> Vec<Ui> {
    let mut ui = person_ui(r, look);
    let low = look.team.is_some() && low(r);
    // (On the Match screen their device is under it.)
    let (y, k) = if low && look.device.is_some() && !look.left { (12.0, 0.85) } else { (r[3] / 2.0, 1.0) };
    ui.push(label_ui(p, (r[0] + 17.0, r[1] + y), k, look));
    let (name, colour) = look.name();
    let size = fitting(name, 25.0, if !low || look.left { 80.0 } else if look.ready && look.team.is_some_and(|t| t.1) { 46.0 } else { 78.0 });
    let at = if look.team.is_some() && !low { (r[0] + 104.0, r[1] + 14.8) } else { (r[0] + 85.0, r[1] + r[3] / 2.0 - 0.5) };
    ui.push(Ui::Label(at, name.into(), size, colour));
    ui
}

/// "P1".."P8" around `c`, `k` times its size.
pub(crate) fn label_ui(p: u32, c: (f32, f32), k: f32, look: &Look) -> Ui {
    let tint = if look.own { [1.0, 0.62, 0.55, 1.0] } else if look.com { [0.85, 0.85, 0.85, 1.0] } else { [1.0; 4] };
    let src = crate::rows8::p_src(p).map(|v| v as f32);
    pic(Sheet::Labels, src, [c.0 - 11.5 * k, c.1 - 10.0 * k, 23.0 * k, 20.0 * k], tint)
}

/// A row without its "P1" and name.
pub(crate) fn person_ui([x, y, w, rh]: R, look: &Look) -> Vec<Ui> {
    let mid = y + rh / 2.0;
    let com = look.com;
    let mut ui = if look.own {
        back(x - 9.0, y, w + 18.0, rh, [0.55, 0.95, 0.86, 1.0], [0.01, 0.12, 0.10])
    } else {
        back(x - 9.0, y, w + 18.0, rh, [1.0, 1.0, 1.0, if com { 0.80 } else { 0.95 }], [0.0; 3])
    };
    let team = look.team;
    let high = team.is_some() && !low([x, y, w, rh]);
    let tall = if rh < ROW_H { 27.0 } else { 28.0 };
    let face = if high { [x + 33.0, y + 6.0, 60.0, 40.0] } else { [x + 33.0, mid - tall / 2.0, 1.5 * tall, tall] };
    let corners = vec![(face[0], face[1]), (face[0] + face[2], face[1]), (face[0] + face[2], face[1] + face[3]), (face[0], face[1] + face[3])];
    if let Some(ch) = look.ch {
        ui.push(Ui::Poly(corners, [0.10, 0.13, 0.15, 1.0], [0.03, 0.04, 0.05, 1.0]));
        let light = if com { 0.85 } else { 1.0 };
        let (fx, fy) = FACES[ch.min(2)];
        ui.push(pic(Sheet::Faces, [fx, fy, 60.0, 40.0], face, [light, light, light, 1.0]));
    } else {
        // Someone still joining: dark.
        ui.push(Ui::Poly(corners, [0.035, 0.05, 0.055, 1.0], [0.015, 0.02, 0.025, 1.0]));
    }
    if look.joined {
        let w = 15.0 + label_width(pick(&LEAVE), 12.0);
        let (x, cy) = (face[0] + (face[2] - w) / 2.0, face[1] + face[3] / 2.0);
        // (Their own controller's.)
        let kind = look.device.map_or(Default::default(), Scheme::kind);
        crate::actions::pad_prompt(&mut ui, crate::actions::Pad::Face("B"), (x + crate::actions::PROMPT / 2.0, cy), kind);
        ui.push(Ui::Label((x + 15.0, cy - 0.2), pick(&LEAVE).into(), 12.0, WHITE));
    }
    if look.gone {
        let word = pick(&GONE_ROW);
        ui.push(centred(word, (face[0] + face[2] / 2.0, face[1] + face[3] / 2.0), fitting(word, 14.0, 38.0), GREY));
    }
    ui.extend(outline(face, if look.live { TEAL } else { DIM_FRAME }, 1.0));
    if let Some(rgb) = look.ball {
        let c = (face[0] + face[2] - 0.5, face[1] + face[3] - 5.0);
        ui.extend(crate::colorui::ball(c, 5.5, rgb));
    }
    if let Some((t, live, picked)) = team {
        let m = mark_of([x, y, w, rh]);
        if live {
            ui.push(pic(Sheet::Plates, if t == 0 { [375.0, 102.0, 28.0, 22.0] } else { [438.0, 239.0, 28.0, 22.0] }, m, [1.0; 4]));
            if picked {
                // Picked: lit, until the other one is.
                ui.push(Ui::Rect(m, [0.66, 0.97, 0.88, 0.25]));
                ui.extend(outline([m[0] - 1.0, m[1] - 1.0, m[2] + 2.0, m[3] + 2.0], [0.66, 0.97, 0.88], 1.2));
            }
        } else if high {
            ui.push(shield(t, [x + 107.0, y + 28.0, 14.0, 17.0]));
        }
        if !high {
            // (No room at the right: the device is under the number.)
            if let Some(d) = look.device {
                let (c, k) = if look.left { ((x + 181.0, mid), 0.62) } else { ((x + 17.0, y + 26.5), 0.5) };
                ui.extend(crate::notice::row_icon(d, c, k));
            }
            if look.ready {
                ui.push(pic(Sheet::Marks, [415.0, 20.0, 46.0, 30.0], [x + if live { 133.0 } else { 165.0 }, mid - 9.8, 30.0, 19.6], [1.0; 4]));
            }
            return ui;
        }
        if let Some(d) = look.device {
            ui.extend(crate::notice::small_icon(d, (x + 147.0, y + 37.0)));
        }
        if look.ready {
            ui.push(pic(Sheet::Marks, [415.0, 20.0, 46.0, 30.0], [x + 160.5, y + 27.2, 30.0, 19.6], [1.0; 4]));
        }
        return ui;
    }
    if let Some(d) = look.device {
        let c = (x + 181.0, if look.ready { mid - 7.0 } else { mid });
        ui.extend(crate::notice::small_icon(d, c));
    }
    if look.ready {
        ui.push(pic(Sheet::Marks, [415.0, 20.0, 46.0, 30.0], [x + 165.5, mid - 1.3, 30.0, 19.6], [1.0; 4]));
    }
    ui
}

/// Team A's or B's shield.
pub(crate) fn shield(t: u8, at: R) -> Ui {
    pic(Sheet::Labels, [if t == 0 { 2.0 } else { 19.0 }, 15.0, 14.0, 17.0], at, [1.0; 4])
}

/// The team columns' headings, `n` players.
fn headings_ui(n: u32) -> Vec<Ui> {
    if n > 4 { headings(99.0, 0.84, None) } else { headings_at(99.0, None) }
}

/// The game's WIN and LOSE pictures: their glow fills them, in every language.
const WON: [(Sheet, R); 2] = [(Sheet::Labels, [150.0, 74.0, 47.0, 29.0]), (Sheet::Marks, [336.0, 80.0, 47.0, 29.0])];

/// The same with their top at `y`; `won`: who won (the results), if known.
pub(crate) fn headings_at(y: f32, won: Option<u8>) -> Vec<Ui> {
    headings(y + 11.0, 1.0, won)
}

/// Their middle at `mid`, the shield `k` times its size.
fn headings(mid: f32, k: f32, won: Option<u8>) -> Vec<Ui> {
    let (y, side) = (mid - 11.0, 18.0 * k);
    let word = pick(&TEAM);
    let mut ui = Vec::new();
    for (t, x) in COLUMNS.into_iter().enumerate() {
        let words = side + 5.0 + label_width(word, 18.0);
        let w = words + if won.is_some() { 52.0 } else { 0.0 };
        let l = x + (ROW_W - w) / 2.0;
        ui.push(shield(t as u8, [l, mid - 11.0 * k, side, 21.9 * k]));
        ui.push(Ui::Label((l + side + 5.0, y + 10.8), word.into(), 18.0, WHITE));
        if let Some(won) = won {
            let (sheet, src) = WON[(won as usize == t) as usize];
            ui.push(pic(sheet, src, [l + words + 3.0, y - 3.5, src[2], src[3]], [1.0; 4]));
        }
        let c = if t == 0 { [0.25, 0.45, 0.80, 1.0] } else { [0.72, 0.74, 0.76, 1.0] };
        ui.push(Ui::Rect([x, y + 10.5, l - 8.0 - x, 1.5], c));
        ui.push(Ui::Rect([l + w + 8.0, y + 10.5, x + ROW_W - l - w - 8.0, 1.5], c));
    }
    ui
}

/// The size, `size` at most, at which `text` is no wider than `w`.
pub(crate) fn fitting(text: &str, mut size: f32, w: f32) -> f32 {
    while label_width(text, size) > w && size > 10.0 {
        size -= 0.5;
    }
    size
}

/// The people after player 1 who aren't ready.
fn missing(looks: &[Look]) -> Vec<u32> {
    looks.iter().zip(0..4).filter(|(l, p)| *p > 0 && !l.com && !l.ready).map(|(_, p)| p).collect()
}

/// The lobby's foot: player 1's plate while someone isn't ready, a ready
/// guest's waiting line and CANCEL (none of both: OK). `wait`: the game's
/// waiting line, for its text.
fn foot_ui(h: &Host, v: &View, wait: Option<u32>) -> Vec<Ui> {
    let missing = missing(&v.looks);
    match v.on {
        On::Host if !v.ok => {
            let gone = (1..4).find(|&p| v.looks.len() > p && crate::split::lost(p as u32 + 1));
            let who: Vec<String> = missing.iter().map(|p| format!("{}{}", pick(&P_WORD), p + 1)).collect();
            let line = if let Some(p) = gone {
                pick(&GONE).replace('3', &(p + 1).to_string())
            } else if who.is_empty() { pick(&ALL).to_string() } else { format!("{}{}", pick(&WAIT_FOR), who.join(", ")) };
            vec![
                pic(Sheet::Windows, [212.0, 191.0, 253.0, 28.0], OK_BOX, [1.0; 4]),
                centred(&line, (240.0, 274.0), fitting(&line, 22.0, 143.0), GREY),
            ]
        }
        On::Guest if v.ready => {
            let game = text(h, wait.and_then(|o| crate::lyt::find(h, o, "MessWait", 0)));
            let line = if missing.is_empty() {
                pick(&WAIT_FIRST).to_string()
            } else if game.is_empty() {
                pick(&ALL).to_string()
            } else {
                game
            };
            vec![
                pic(Sheet::Windows, [0.0, 425.0, 480.0, 28.0], [0.0, 260.0, 480.0, 28.0], [1.0; 4]),
                centred(&line, (218.0, 274.0), fitting(&line, 25.0, 290.0), GREY),
                pic(Sheet::Plates, [100.0, 302.0, 89.0, 34.0], CANCEL_PIC, [1.0; 4]),
            ]
        }
        _ => Vec::new(),
    }
}

/// The plate of the hints at the bottom right, `w` wide.
fn hint_plate(w: f32) -> [Ui; 2] {
    let x = 476.0 - w;
    [Ui::Rect([x, 298.0, w, 18.0], [0.02, 0.07, 0.07, 0.5]), Ui::Rect([x, 315.0, w, 1.0], HINT)]
}

/// "P2 (A) Join": a free controller could take the place after `people`;
/// `kinds`: one for each different button they join with ("(A) / (Cross)").
pub fn join_hint(people: u32, kinds: &[crate::pads::Kind]) -> Vec<Ui> {
    // (In Chinese as on the rows: "2人".)
    let p = pick(&P_WORD);
    let who = if p.is_ascii() { format!("{p}{}", people + 1) } else { format!("{}人", people + 1) };
    let (a, b) = (label_width(&who, 13.0), label_width(pick(&JOIN), 13.0));
    const SLASH: f32 = 10.0;
    let buttons = (crate::actions::PROMPT + SLASH) * kinds.len() as f32 - SLASH;
    let w = 6.0 + a + 5.0 + buttons + 3.0 + b + 6.0;
    let x = 476.0 - w + 6.0;
    let mut ui = hint_plate(w).to_vec();
    ui.push(Ui::Label((x, 306.3), who, 13.0, HINT));
    let mut bx = x + a + 5.0;
    for (i, &kind) in kinds.iter().enumerate() {
        if i > 0 {
            ui.push(Ui::Label((bx + 3.0, 306.5), "/".into(), 11.0, HINT));
            bx += SLASH;
        }
        crate::actions::pad_prompt(&mut ui, crate::actions::Pad::Face("A"), (bx + crate::actions::PROMPT / 2.0, 306.5), kind);
        bx += crate::actions::PROMPT;
    }
    ui.push(Ui::Label((bx + 3.0, 306.3), pick(&JOIN).into(), 13.0, WHITE));
    ui
}

/// Somebody pressed A on the split screen: why they can't join.
pub fn late_ui(a: f32) -> Vec<Ui> {
    let w = label_width(pick(&TOO_LATE), 13.0) + 12.0;
    let text = Ui::Label((476.0 - w + 6.0, 306.3), pick(&TOO_LATE).into(), 13.0, WHITE);
    hint_plate(w).into_iter().chain([text]).map(|u| u.faded(a)).collect()
}

/// The rows as last drawn, as they look once nothing can be pressed (the
/// loading screen's page, loadscr.rs). None: the screen isn't there.
pub fn leaving_rows() -> Option<Vec<Ui>> {
    view(|v| {
        let grid = v.grid();
        let looks: Vec<Look> = v.looks.iter().map(|l| l.leaving()).collect();
        let mut ui = rows_ui(&grid.places(), &looks, &[], 1.0);
        if grid.teams.is_some() {
            ui.extend(headings_ui(grid.n));
        }
        ui
    })
}

/// The game's text `id`.
pub fn words(h: &Host, c: &mut Cpu, id: u32) -> String {
    let at = crate::guest_call(c, crate::rows8::GET_GAME, &[crate::rows8::TEXT_SYS, id]);
    if at == 0 {
        return String::new();
    }
    String::from_utf16_lossy(&(0..64).map(|k| h.rd16(at + 2 * k)).take_while(|&u| u != 0).collect::<Vec<_>>())
}

/// A message on the dark plate where OK was.
pub fn plate(line: &str) -> [Ui; 2] {
    [pic(Sheet::Windows, [212.0, 191.0, 253.0, 28.0], OK_BOX, [1.0; 4]), centred(line, (240.0, 274.0), fitting(line, 22.0, 143.0), WHITE)]
}

/// Over the kept picture while the menus are walked; `out`: the split-screen
/// is starting.
pub fn kept_ui(out: bool) -> Vec<Ui> {
    let mut ui = vec![Ui::Rect([0.0, 0.0, 480.0, 320.0], [0.0, 0.02, 0.02, 0.6])];
    if out {
        ui.extend(plate(pick(&STARTING)));
    }
    ui
}

/// The text centred on `c`.
fn centred(text: &str, c: (f32, f32), size: f32, colour: [f32; 4]) -> Ui {
    Ui::Label((c.0 - label_width(text, size) / 2.0, c.1 - 0.2), text.to_string(), size, colour)
}

/// The port's words on this screen (the approved list: the plan's section 8).
const PLAYERS_WORD: Word = ["Players", "Joueurs", "Jugadores", "玩家", "玩家"];
const YOU: Word = ["You", "Vous", "T\u{fa}", "你", "你"];
const COM: Word = ["COM", "IA", "COM", "COM", "COM"];
const PEOPLE: Word = [" people", " personnes", " personas", " 真人", " 真人"];
/// "Waiting for " + "P2, P3".
const WAIT_FOR: Word = ["Waiting for ", "En attente de ", "Esperando a ", "等待", "等待"];
const P_WORD: Word = ["P", "J", "J", "玩家 ", "玩家 "];
const WAIT_FIRST: Word = ["Waiting for player 1", "En attente du joueur 1", "Esperando al jugador 1", "等待玩家 1", "等待玩家 1"];
const JOIN: Word = ["Join", "Rejoindre", "Unirse", "加入", "加入"];
const LEAVE: Word = ["Leave", "Quitter", "Salir", "退出", "退出"];
const STARTING: Word = ["Starting split-screen...", "\u{c9}cran partag\u{e9}...", "Pantalla dividida...", "正在切分画面...", "正在切分畫面..."];
const TOO_LATE: Word = [
    "To let others join, go back.",
    "Retour pour laisser entrer d'autres joueurs.",
    "Vuelve atr\u{e1}s para que se unan otros.",
    "返回后其他人才能加入",
    "返回後其他人才能加入",
];
/// The game's line (text 0x155), should it be empty.
const ALL: Word = ["Waiting for all players...", "En attente...", "Esperando...", "等待玩家", "等待玩家"];

const TYPE_WORD: Word = ["Match Type", "Type", "Tipo", "类型", "類型"];
/// The game's own words (texts 241 and 242; the French one shortened).
const FREE: Word = ["Free For All", "Match \u{e0} mort", "Solo", "单人", "單人"];
pub(crate) const TEAM: Word = ["Team", "\u{c9}quipe", "Equipo", "团队", "團隊"];
/// "3 against 3".
const AGAINST: Word = [" against ", " contre ", " contra ", " 对 ", " 對 "];

/// Match Type and its first value (howto.rs).
pub fn type_words() -> (&'static str, &'static str) {
    (pick(&TYPE_WORD), pick(&FREE))
}

/// The Match Type selector; `live`: it can be changed (not once split).
fn type_ui(team: bool, live: bool) -> Vec<Ui> {
    let value = pick(if team { &TEAM } else { &FREE });
    selector::ui(&Selector { at: TYPE_BAR, id: TYPE, name: Some(pick(&TYPE_WORD)), value, icon: Icon::None, left: true, right: true, live })
}

/// The Players selector, and under it who plays. `live`: it can be changed (by
/// player 1); `team`: the value is "3 against 3".
fn players_ui(n: u32, live: bool, people: u32, team: bool) -> Vec<Ui> {
    let side = n / 2;
    let (left, right) = if team { (side > *SIZES.start(), side < *SIZES.end()) } else { (n > MIN.max(people), n < MAX) };
    let value = if team { format!("{side}{}{side}", pick(&AGAINST)) } else { n.to_string() };
    let mut ui = selector::ui(&Selector { at: PLAYERS_BAR, id: PLAYERS, name: Some(pick(&PLAYERS_WORD)), value: &value, icon: Icon::None, left, right, live });
    let line = match people {
        1 => format!("{} + {} {}", pick(&YOU), n - 1, pick(&COM)),
        p if p >= n => format!("{p}{}", pick(&PEOPLE)),
        p => format!("{p}{} + {} {}", pick(&PEOPLE), n - p, pick(&COM)),
    };
    ui.push(centred(&line, (PLAYERS_BAR[0] + PLAYERS_BAR[2] / 2.0, 86.8), fitting(&line, 16.0, 118.0), if live { SMALL_LINE } else { DIM }));
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new number enters all its COMs: the first function called is the one
    /// whose loop goes to the match's number (the code patch), and
    /// `updateState`, which gives COM 1-3 their right characters, is the last.
    #[test]
    fn a_new_number_enters_every_com() {
        const INIT_DELEGATE_SIZE: u32 = 692;
        let to_the_number = |f: u32, size: u32| revs_analyze::eight::patches().iter().any(|p| matches!(p, revs_analyze::patches::Patch::Players { at, less: 1, .. } if (f..f + size).contains(at)));
        assert!(to_the_number(ENTER_COMS[0], INIT_DELEGATE_SIZE));
        assert_eq!(ENTER_COMS.last(), Some(&UPDATE_STATE));
    }

    #[test]
    fn the_number_stays_once_the_match_is_started() {
        let at_ok = (OK_BOX[0] + 10.0, OK_BOX[1] + 10.0);
        let view = |ok| View { frame: 0, on: On::Host, n: 4, teams: None, me: 0, ok, ready: false, game: Vec::new(), area: [0.0; 4], from: Vec::new(), changed_at: 0.0, looks: Vec::new(), solid: 1.0 };
        let v = view(true);
        start_touch(&v, 0, 0, at_ok);
        assert!(starting() && !step_players(1, false));
        start_seen(Some(true));
        assert!(starting(), "OK still live just after the press: the game takes it on release");
        start_touch(&v, 0, 3, (10.0, 10.0));
        assert!(!starting(), "released off the OK: no start");
        start_touch(&view(false), 0, 0, at_ok);
        assert!(!starting(), "'Waiting for P2': OK can't be pressed");
        start_touch(&v, 0, 0, at_ok);
        start_seen(None);
        assert!(!starting(), "the lobby is gone");
    }

    #[test]
    fn the_rows_are_held_only_on_the_way_out() {
        let steps = [1.0, 0.85, 0.57, 0.28, 0.0, 0.14, 0.43, 0.71, 1.0];
        let held: Vec<bool> = steps.windows(2).map(|w| going_out(w[0], w[1])).collect();
        assert_eq!(held, [true, true, true, true, false, false, false, false]);
    }

    #[test]
    fn rows_are_where_the_mocks_have_them() {
        let y = |n| places(n).iter().map(|r| r[1]).collect::<Vec<_>>();
        assert_eq!(y(2), [138.0, 179.0]);
        assert_eq!(y(3), [117.5, 158.5, 199.5]);
        assert_eq!(y(4), [97.0, 138.0, 179.0, 220.0]);
        assert!(places(4).iter().all(|r| r[0] == 141.0));
        let eight = places(8);
        assert_eq!(eight[3], [35.0, 220.0, 198.0, 35.0]);
        assert_eq!(eight[4], [247.0, 97.0, 198.0, 35.0]);
        assert_eq!(places(5).len(), 5);
    }

    #[test]
    fn every_place_reaches_every_other() {
        const DIRS: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        for n in MIN..=MAX {
            let all: Vec<Place> = [Place::Type, Place::Stage, Place::Players, Place::Ok].into_iter().chain((0..n).map(Place::Row)).collect();
            for &a in &all {
                let mut seen = vec![a];
                let mut i = 0;
                while i < seen.len() {
                    for d in DIRS {
                        if let Some(b) = neighbour(n, seen[i], d) {
                            assert!(all.contains(&b), "{n} {b:?}");
                            if !seen.contains(&b) {
                                seen.push(b);
                            }
                        }
                    }
                    i += 1;
                }
                assert_eq!(seen.len(), all.len(), "{n} players, from {a:?}");
            }
        }
        assert_eq!(neighbour(6, Place::Row(3), (1, 0)), Some(Place::Row(5)));
        assert_eq!(neighbour(3, Place::Players, (0, 1)), Some(Place::Row(0)));
        assert_eq!(neighbour(8, Place::Players, (0, 1)), Some(Place::Row(4)));
        assert_eq!(neighbour(8, Place::Ok, (0, -1)), Some(Place::Row(3)));
    }

    #[test]
    fn the_box_steps_over_others_rows() {
        let step_over = |n: u32, from, dir, live: &[Place]| step_over(Grid { n, teams: None }, from, dir, live);
        // Player 1: the stage, their row, OK.
        let host = [Place::Stage, Place::Row(0), Place::Ok];
        assert_eq!(step_over(8, Place::Stage, (0, 1), &host), Some(Place::Row(0)));
        assert_eq!(step_over(8, Place::Row(0), (0, 1), &host), Some(Place::Ok));
        assert_eq!(step_over(8, Place::Row(0), (1, 0), &host), None);
        assert_eq!(step_over(8, Place::Ok, (0, -1), &host), Some(Place::Row(0)));
        // Nobody ready yet: no OK.
        assert_eq!(step_over(8, Place::Row(0), (0, 1), &host[..2]), None);
        // With COMs: their rows too, not player 2's.
        let coms: Vec<Place> = host.iter().copied().chain((2..8).map(Place::Row)).collect();
        assert_eq!(step_over(8, Place::Row(0), (0, 1), &coms), Some(Place::Row(2)));
        assert_eq!(step_over(8, Place::Row(0), (1, 0), &coms), Some(Place::Row(4)));
        assert_eq!(step_over(8, Place::Row(3), (0, 1), &coms), Some(Place::Ok));
        assert_eq!(step_over(8, Place::Row(2), (0, -1), &coms), Some(Place::Row(0)));
        // Player 3.
        let guest = [Place::Row(2), Place::Ok];
        assert_eq!(step_over(8, Place::Row(2), (0, 1), &guest), Some(Place::Ok));
        assert_eq!(step_over(8, Place::Ok, (0, -1), &guest), Some(Place::Row(2)));
        assert_eq!(step_over(8, Place::Row(2), (0, -1), &guest), None);
    }

    #[test]
    fn player_1_tells_the_lobby() {
        let more = vec![(Some(2), "COM 3".to_string()), (None, "COM 4".to_string())];
        use crate::pads::Kind;
        let devices = [Some(Scheme::Keyboard), Some(Scheme::Controller(Kind::Switch)), None, Some(Scheme::Controller(Kind::Deck))];
        for s in Scheme::all() {
            assert_eq!(scheme_of(scheme_byte(Some(s))), Some(s));
        }
        assert_eq!((scheme_byte(None), scheme_of(0)), (0, None));
        // An older version's controller, a newer one's kind.
        assert_eq!([2, 99].map(scheme_of), [Some(Scheme::Controller(Kind::Xbox)); 2]);
        let m = lobby_message(6, 0b1100, 0b10_1010, devices, &more);
        assert_eq!(read_message(&m), Some(Shared { n: 6, coms: 0b1100, teams: 0b10_1010, devices, more }));
        assert_eq!(read_message(&lobby_message(4, 0, 0, devices, &[])).unwrap().more, []);
        // Cut short, the wrong number of names, another kind.
        assert_eq!(read_message(&m[..m.len() - 1]), None);
        assert_eq!(read_message(&lobby_message(8, 0, 0, devices, &[])), None);
        assert_eq!(read_message(&[FROM_GUEST, 1, 2]), None);
    }

    #[test]
    fn the_number_stops_at_its_ends_or_goes_round() {
        assert_eq!(stepped(2, -1, false, MIN, MAX), 2);
        assert_eq!(stepped(8, 1, false, MIN, MAX), 8);
        assert_eq!(stepped(8, 1, true, MIN, MAX), 2);
        assert_eq!(stepped(4, 1, true, MIN, MAX), 5);
        // Three people.
        assert_eq!(stepped(3, -1, false, 3, MAX), 3);
        assert_eq!(stepped(8, 1, true, 3, MAX), 3);
        // The size of a team.
        assert_eq!([(2, -1, false), (2, 1, false), (4, 1, false), (4, 1, true)].map(|(n, d, wrap)| stepped(n, d, wrap, 2, 4)), [2, 3, 4, 2]);
    }

    #[test]
    fn the_file_has_the_number_and_the_size_of_a_team() {
        assert_eq!(parse("8\n3\n"), (Some(8), Some(3)));
        assert_eq!(parse("2\r\n4\r\n"), (Some(2), Some(4)));
        // Before 0.6.
        assert_eq!(parse("7\n"), (Some(7), None));
        assert_eq!(parse(" 7 "), (Some(7), None));
        // Damaged: only what is right counts.
        assert_eq!(parse("9\n3"), (None, Some(3)));
        assert_eq!(parse("x\n5"), (None, None));
        assert_eq!(parse("6\n1"), (Some(6), None));
        assert_eq!(parse(""), (None, None));
    }

    #[test]
    fn words() {
        HELP_TEXT.iter().filter(|w| !w[0].is_empty()).for_each(|w| crate::lang::tests::check(&w.map(|s| if s.contains(['|', '@']) { Box::leak(s.replace(['|', '@'], " ").into_boxed_str()) } else { s })));
        [PLAYERS_WORD, YOU, COM, PEOPLE, WAIT_FOR, P_WORD, WAIT_FIRST, ALL, JOIN, LEAVE, STARTING, TOO_LATE, GONE, GONE_ROW, BACK_QUESTION, TYPE_WORD, FREE, TEAM, AGAINST].iter().for_each(crate::lang::tests::check);
        assert_eq!(GONE.map(first_sentence), ["P3 is gone.", "J3 est parti.", "J3 se fue.", "玩家 3 已离开", "玩家 3 已離開"]);
    }

    #[test]
    fn team_rows_and_marks() {
        let t = [0, 1, 0, 1, 1, 1, 1, 1];
        let g = Grid { n: 4, teams: Some(t) };
        assert_eq!(g.places().iter().map(|r| (r[0], r[1])).collect::<Vec<_>>(), [(35.0, 125.0), (247.0, 125.0), (35.0, 185.0), (247.0, 185.0)]);
        assert_eq!(mark_of(g.places()[1]), [349.0, 151.0, 28.0, 22.0]);
        let four = Grid { n: 8, teams: Some([0, 0, 1, 0, 1, 1, 0, 1]) };
        assert_eq!(four.places()[6], [35.0, 222.0, 198.0, 34.0]);
        assert_eq!(mark_of(four.places()[7]), [413.0, 228.0, 28.0, 22.0]);
        assert!(four.places().iter().all(|r| r[1] + r[3] <= OK_BOX[1]));
        // Every place reaches every other.
        let three = Grid { n: 6, teams: Some([1, 0, 1, 0, 1, 0, 1, 1]) };
        for g in [g, three, four] {
            let all: Vec<Place> = [Place::Type, Place::Stage, Place::Players, Place::Ok].into_iter().chain((0..g.n).map(Place::Row)).chain((0..g.n).map(Place::Mark)).collect();
            for &a in &all {
                let mut seen = vec![a];
                let mut i = 0;
                while i < seen.len() {
                    for d in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                        if let Some(b) = step_over(g, seen[i], d, &all).filter(|b| !seen.contains(b)) {
                            seen.push(b);
                        }
                    }
                    i += 1;
                }
                assert_eq!(seen.len(), all.len(), "{} players, from {a:?}", g.n);
            }
        }
        assert_eq!(four.neighbour(Place::Row(2), (0, -1)), Some(Place::Players));
        assert_eq!(four.neighbour(Place::Players, (0, 1)), Some(Place::Row(2)));
        // Player 2 in team B: their row and OK.
        let guest = [Place::Row(1), Place::Ok];
        assert_eq!(step_over(g, Place::Row(1), (0, 1), &guest), Some(Place::Ok));
        assert_eq!(step_over(g, Place::Ok, (0, -1), &guest), Some(Place::Row(1)));
    }

    #[test]
    fn two_marks_swap_teams() {
        let mut t = crate::teams::first(2);
        assert_eq!(marked(&mut t, 0, 1), 2);
        // Of the same team: that one instead. The same again: none.
        assert_eq!(marked(&mut t, 2, 0), 1);
        assert_eq!(marked(&mut t, 2, 1), 0);
        assert_eq!(t, crate::teams::first(2));
        assert_eq!(marked(&mut t, 2, 2), 0);
        assert_eq!(t, [0, 1, 0, 1, 1, 1, 1, 1]);
    }

    #[test]
    fn com_1_stays_com_1_when_people_join() {
        assert_eq!([0, 1, 2, 7].map(|r| game_row(r, 1)), [0, 1, 2, 7]);
        // Three people: rows 2 and 3 are theirs, row 4 is COM 1.
        assert_eq!([0, 3, 7].map(|r| game_row(r, 3)), [0, 1, 5]);
    }

    #[test]
    fn names() {
        for p in [Place::Type, Place::Stage, Place::Players, Place::Ok, Place::Row(0), Place::Row(7), Place::Mark(2), Place::Cancel(1)] {
            assert_eq!(Place::of(&p.name()), Some(p));
        }
        // The name screen's keyboard has BtnChara1..26 (no P).
        assert_eq!(Place::of("BtnChara5"), None);
        assert_eq!(Place::of("BtnChara9P"), None);
        assert_eq!(game_button(PLAYERS), "BtnChara1P");
        assert_eq!(game_button("BtnChara6P"), "BtnChara1P");
        assert_eq!(game_button("BtnChara2P"), "BtnChara2P");
    }
}
