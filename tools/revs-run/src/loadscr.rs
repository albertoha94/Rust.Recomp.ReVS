//! From OK on the Match screen to the match (the approved pictures are
//! out/mocks/loading-list): the players' rows, the title and the stage stay
//! where they are, fully lit, until the match is ready.
//!
//! The game makes this of three screens (the Match screen dimmed under a
//! "Beginning mission" window, a loading screen with a list of its own, black).
//! They are all still drawn and run as before, unseen: from OK on, gfx.rs
//! `present` shows this page in their place.
//!
//! - The page is the Match screen's own picture. matchscr.rs draws its layout
//!   (title, stage) before the controls, and copies the picture there
//!   (`Gfx::copy_page`) each time. At OK the rows are drawn on it once, as they
//!   look when nothing can be pressed (`bake`): the match's loading lets go of
//!   the menus' sheets, so they can't be drawn later.
//! - The last picture with the controls fades out over it.
//! - On top, drawn each time: "Beginning mission" where OK was, then the
//!   loading line and "Loading..." (the game's words, its places).
//! - It ends at the first picture that has the match on it: 0.3 s to black,
//!   then the match. The game's own fade to black (0.5 s, unseen now) is
//!   skipped (`on_fade_out`), so the match shows no later than before.
//!   It ends at once when anything else comes: a dialog (a player lost), another
//!   menu, or after `LONGEST`.
//!
//! Each split-screen part does this for itself. Coin Shoot has no Match
//! screen and keeps the game's loading screen.

use crate::gfx::Ui;
use crate::{Cpu, Host};
use std::sync::Mutex;
use std::time::Instant;

/// The controls out and the message in; the message out and the line in.
const CHANGE: f64 = 0.15;
/// To black, once the match is ready.
const TO_BLACK: f64 = 0.3;
/// Never longer than this (s): the game waits 10 s at most for the others.
const LONGEST: f64 = 60.0;
/// The lobby's list began to fade as if a match began: that must follow
/// within this (s).
const TO_BEGIN: f64 = 2.0;

/// `Bio4_DispCtrl::SetFadeOut(ms, colour, priority)`, and its return address in
/// the loading task (`_Frame_Loading`, once all is loaded).
pub const FADE_OUT: u32 = 0x1a6fc;
const FROM_LOADING: u32 = 0x54af0;

/// Jumps (flow.rs) to "Beginning mission" and to the loading screen: alone,
/// player 1's in a split-screen, the others'.
const BEGIN: [i32; 3] = [-273, -301, -322];
const LOAD: [i32; 3] = [-274, -302, -321];
const MATCH: i32 = 25;

/// How far the line is when the game has loaded all of its own (the match's
/// start is still to come).
const LOADED: f32 = 0.9;

struct Cover {
    /// OK; the jump to "Beginning mission"; the loading screen; the match.
    ok: f64,
    begun: bool,
    load: Option<f64>,
    ready: Option<f64>,
    /// The rows are on the page.
    baked: bool,
    message: String,
    loading: String,
    /// The game's loading line, 0-1.
    line: f32,
    /// The port's parts over the last picture before it, on their way out.
    old: Option<(Vec<Ui>, Option<[f32; 4]>)>,
}

static COVER: Mutex<Option<Cover>> = Mutex::new(None);

fn now() -> f64 {
    static START: Mutex<Option<Instant>> = Mutex::new(None);
    START.lock().unwrap().get_or_insert_with(Instant::now).elapsed().as_secs_f64()
}

/// The page is shown instead of the game's screens.
pub fn on() -> bool {
    COVER.lock().unwrap().is_some()
}

/// OK was pressed and the Match screen starts to leave (matchscr.rs; the
/// split lobby fades before its jump).
pub fn begin() {
    let mut g = COVER.lock().unwrap();
    if g.is_none() && crate::matchscr::leaving_rows().is_some() {
        println!("loading list: shown from OK");
        *g = Some(Cover { ok: now(), begun: false, load: None, ready: None, baked: false, message: String::new(), loading: String::new(), line: 0.0, old: None });
    }
}

fn end(why: &str) {
    if COVER.lock().unwrap().take().is_some() {
        println!("loading list: gone ({why})");
    }
}

/// Every jump (flow.rs).
pub fn on_jump(to: i32) {
    if BEGIN.contains(&to) {
        begin();
        if let Some(c) = COVER.lock().unwrap().as_mut() {
            c.begun = true;
        }
    } else if on() && !expected(to) {
        end(&format!("jump {to}"));
    }
}

fn expected(to: i32) -> bool {
    to == MATCH || LOAD.contains(&to)
}

/// Each layout root about to be drawn (main.rs, before the port looks at it).
pub fn on_root(h: &Host, c: &mut Cpu) {
    let root = c.r[0];
    let Some(baked) = COVER.lock().unwrap().as_ref().map(|c| c.baked) else { return };
    if !baked {
        bake(h, c);
    }
    if let Some(o) = crate::lyt::find(h, root, "ProgBer", 0) {
        let line = (crate::lyt::rect_of(h, o)[2] / 480.0).clamp(0.0, 1.0);
        if let Some(c) = COVER.lock().unwrap().as_mut() {
            c.line = c.line.max(line);
        }
    }
}

/// Puts the rows on the page and gets the game's words.
fn bake(h: &Host, c: &mut Cpu) {
    let Some(rows) = crate::matchscr::leaving_rows() else { return end("no rows") };
    let (message, loading) = (crate::matchscr::words(h, c, BEGINNING_TEXT), crate::matchscr::words(h, c, LOADING_TEXT));
    // SAFETY: the game's thread, its GL context current, inside its drawing
    // (of a picture that isn't shown).
    let done = unsafe { crate::gfx::draw_on_page(&rows) };
    if !done {
        return end("no picture of the Match screen");
    }
    if let Some(c) = COVER.lock().unwrap().as_mut() {
        (c.baked, c.message, c.loading) = (true, message, loading);
    }
    // REVS_LOAD_SHOTS=N (test runs with --screenshot): the next N pictures.
    if let Some(n) = std::env::var("REVS_LOAD_SHOTS").ok().and_then(|v| v.parse::<u64>().ok()) {
        let f = h.gfx.as_ref().map_or(0, |g| g.frames);
        crate::rows8::add_shots(f..f + n);
    }
}

/// The game's loading screen runs (rows8.rs, each frame).
pub fn loading() {
    if let Some(c) = COVER.lock().unwrap().as_mut() {
        c.load.get_or_insert_with(now);
    }
}

/// At `FADE_OUT`'s entry: the loading's fade to black isn't seen.
pub fn on_fade_out(c: &mut Cpu) {
    if c.r[14] == FROM_LOADING && on() {
        c.r[1] = 1;
    }
}

/// What `present` shows.
pub struct Shown {
    /// The first picture: all as it was (`keep` takes the port's parts).
    pub first: bool,
    /// How solid the picture before is, over the page.
    pub old: f32,
    /// Its parts of the port's (already as solid).
    pub parts: Vec<Ui>,
    pub focus: Option<[f32; 4]>,
    /// Over the page.
    pub ui: Vec<Ui>,
}

/// The picture about to be shown: the layouts drawn in it; `kept`: the menus are
/// walked behind the Match screen's picture (split.rs), which goes first. None:
/// the game's (or that one).
pub fn present(drawn: &[(String, bool)], kept: bool) -> Option<Shown> {
    let mut g = COVER.lock().unwrap();
    let c = g.as_mut()?;
    let t = now();
    if drawn.iter().any(|r| r.0.starts_with(crate::gfx::SCOREBOARD)) && c.ready.is_none() {
        c.ready = Some(t);
        println!("loading list: the match is ready after {:.2} s", t - c.ok);
    }
    let why = if kept {
        "back to the Match screen"
    } else if c.ready.is_some_and(|r| t - r >= TO_BLACK) {
        "the match"
    } else if t - c.ok > LONGEST {
        "too long"
    } else if !c.begun && t - c.ok > TO_BEGIN {
        "no match began"
    } else if c.load.is_some() && c.ready.is_none() && crate::lyt::raw_buttons().iter().any(|b| b.enabled) {
        "a dialog"
    } else {
        ""
    };
    if !why.is_empty() {
        drop(g);
        end(why);
        return None;
    }
    if !c.baked {
        return Some(Shown { first: true, old: 1.0, parts: Vec::new(), focus: None, ui: Vec::new() });
    }
    let a = Alphas::at(t - c.ok, c.load.map(|l| t - l), c.ready.map(|r| t - r));
    let first = c.old.is_none();
    let (parts, focus) = c.old.as_ref().filter(|_| a.old > 0.0).cloned().unwrap_or_default();
    Some(Shown { first, old: a.old, parts: parts.into_iter().map(|u| u.faded(a.old)).collect(), focus, ui: page_ui(c, a) })
}

/// The port's parts over the last picture before the page.
pub fn keep(parts: Vec<Ui>, focus: Option<[f32; 4]>) {
    if let Some(c) = COVER.lock().unwrap().as_mut().filter(|c| c.baked) {
        // (The fade starts from this picture.)
        c.ok = now();
        c.old = Some((parts, focus));
    }
}

/// How solid each part is.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Alphas {
    old: f32,
    message: f32,
    line: f32,
    black: f32,
}

impl Alphas {
    /// `ok`, `load`, `ready`: the time (s) since each.
    fn at(ok: f64, load: Option<f64>, ready: Option<f64>) -> Alphas {
        let part = |t: f64, of: f64| (t / of).clamp(0.0, 1.0) as f32;
        let (shown, line) = (part(ok, CHANGE), load.map_or(0.0, |t| part(t, CHANGE)));
        Alphas { old: 1.0 - shown, message: shown.min(1.0 - line), line, black: ready.map_or(0.0, |t| part(t, TO_BLACK)) }
    }
}

/// The game's texts "Beginning mission" and "Loading...".
const BEGINNING_TEXT: u32 = 135;
const LOADING_TEXT: u32 = 0;

/// The loading line (the game's `ProgBer2`), the filled part's y and height
/// (`ProgBer`), "Loading..." (`Mess`) and their colours.
const LINE: [f32; 4] = [0.0, 258.0, 480.0, 3.0];
const FILLED: (f32, f32) = (259.0, 1.0);
const LOADING_AT: (f32, f32) = (27.9, 271.7);
const LINE_GREY: [f32; 4] = [0.66, 0.66, 0.66, 0.298];
const LINE_RED: [f32; 4] = [1.0, 0.6, 0.522, 1.0];
const TEXT_RED: [f32; 4] = [1.0, 0.604, 0.529, 1.0];

fn page_ui(c: &Cover, a: Alphas) -> Vec<Ui> {
    let mut ui = Vec::new();
    if a.message > 0.0 {
        ui.extend(crate::matchscr::plate(&c.message).into_iter().map(|u| u.faded(a.message)));
    }
    if a.line > 0.0 {
        let to = if c.ready.is_some() { 1.0 } else { c.line * LOADED };
        let line = [Ui::Rect(LINE, LINE_GREY), Ui::Rect([0.0, FILLED.0, 480.0 * to, FILLED.1], LINE_RED), Ui::Label(LOADING_AT, c.loading.clone(), 25.0, TEXT_RED)];
        ui.extend(line.into_iter().map(|u| u.faded(a.line)));
    }
    if a.black > 0.0 {
        ui.push(Ui::Rect([0.0, 0.0, 480.0, 320.0], [0.0, 0.0, 0.0, a.black]));
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_changes_only_its_own_parts() {
        let at = Alphas::at;
        assert_eq!(at(0.0, None, None), Alphas { old: 1.0, message: 0.0, line: 0.0, black: 0.0 });
        assert_eq!(at(0.15, None, None), Alphas { old: 0.0, message: 1.0, line: 0.0, black: 0.0 });
        assert_eq!(at(1.4, Some(0.0), None), Alphas { old: 0.0, message: 1.0, line: 0.0, black: 0.0 });
        assert_eq!(at(1.6, Some(0.2), None), Alphas { old: 0.0, message: 0.0, line: 1.0, black: 0.0 });
        assert_eq!(at(3.9, Some(2.0), Some(0.3)), Alphas { old: 0.0, message: 0.0, line: 1.0, black: 1.0 });
        // Never both words at full.
        let half = at(1.5, Some(0.075), None);
        assert!((half.message - 0.5).abs() < 0.01 && (half.line - 0.5).abs() < 0.01);
    }

    #[test]
    fn only_the_way_to_the_match_is_expected() {
        assert!([-274, -302, -321, MATCH].into_iter().all(expected));
        assert!(![-4, -268, -287, -288, -271, -276, 26, 27, 61, 65535].into_iter().any(expected));
    }
}
