//! Goes through the menus by itself: split-screen players 2-4 (split.rs)
//! start their own copy of the game, which walks title → Local Match → Join
//! and joins player 1's session, so nobody has to do it by hand.
//!
//! Player 1's walks are here too, under a kept picture of the Match screen:
//! from it into a new session's lobby (`Mode::Split`) and back
//! (`Mode::Unsplit`); `split::walk` names the buttons. In test runs the
//! session is also created from the start (`--gk-auto=host`).
//!
//! Each pass looks at the buttons on screen (lyt.rs, by name) and taps the
//! first one in `STEPS` that is there and enabled, once per screen (a new
//! set of buttons is a new screen). It stops once the lobby is reached: the
//! player takes over from there (character, colour, ready).
//!
//! REVS_AUTOREADY=1 (test runs) goes on in the lobby: OK is tapped whenever
//! it is there (guests: ready; host: start, once every split-screen player
//! is connected), and on the results after a match.
//!
//! After a match the rematch question is not shown (flow.rs answers it);
//! REVS_AUTOREADY test runs press the results' OK (`after_match`).
//!
//! REVS_BTNLOG=1 prints each new screen's root layouts and buttons (to find
//! the names).

use crate::lyt::Btn;
use crate::{Cpu, Host};
use std::sync::Mutex;

/// What to tap on the screen whose buttons are `names` (None: wait).
/// The screens' root layouts have no names, so a screen is told by its
/// buttons:
/// - title ("Press any key"): no buttons yet, the main menu not seen: tap the
///   middle;
/// - main menu (BtnOnline / BtnOffline / BtnSingle): BtnOffline, Local Match;
/// - Local Match (BtnSel1-3 Create / Join / Profile, with BtnOption): BtnSel2,
///   Join Session (host: BtnSel1, Create Session);
/// - Join Session (the session list: BtnUpdate, no other buttons; the rows
///   are a table, not buttons): once a session is found, its first row
///   (tapped again every RETRY_EVERY frames until the screen changes).
///   The host's game takes one new player at a time (two joining at once:
///   one is dropped), so split-screen player N waits JOIN_GAP frames per
///   player before it;
/// - dropped while joining (only BtnOK on screen, not connected): BtnOK, back
///   to the list to try again;
/// - host, Create Session (BtnSel1 / BtnSel2 / BtnOK: Team / Free For All,
///   COM players): split-screen, first BtnSel2 (COM players), then BtnOK;
/// - Number of Players (BtnSel1-3 None / 1 COM / 2 COM, only BtnBack
///   besides), opened by that BtnSel2: the 4 - N choice.
fn step(s: &State, names: &[&str]) -> Option<(Target, After)> {
    let has = |n: &str| names.contains(&n);
    let mode = s.mode;
    if matches!(mode, Mode::Split | Mode::Unsplit) {
        return crate::split::walk(mode == Mode::Split, names).map(|b| (Target::Button(b), After::Nothing));
    }
    let split = crate::split::players();
    let creating = mode != Mode::Join;
    let create_screen = has("BtnSel1") && has("BtnSel2") && has("BtnOK") && !has("BtnOption");
    let com_screen = has("BtnSel1") && has("BtnSel2") && has("BtnSel3") && has("BtnBack") && !has("BtnOption") && !has("BtnOK") && !has("BtnHelp");
    // REVS_TEAM=N (tests): Team / Free For All first (Create Session's
    // BtnSel1 opens it; BtnSel<N> there), and in Training (its setup's BtnSel
    // opens it).
    if let Some(pick) = team_pick() {
        let team_screen = has("BtnSel1") && has("BtnSel2") && !has("BtnSel3") && !has("BtnOK") && !has("BtnOption");
        if mode == Mode::Host && !s.team_done {
            if has("BtnSel1") && has("BtnOK") && !has("BtnOption") && !has("BtnSel3") && !s.team_open {
                return Some((Target::Button("BtnSel1"), After::TeamOpened));
            }
            if team_screen && s.team_open {
                return Some((Target::Button(pick), After::TeamSet));
            }
        }
        if mode == Mode::Host && s.team_done && has("BtnSel1") && has("BtnOK") && !has("BtnSel2") && !has("BtnOption") {
            return Some((Target::Button("BtnOK"), After::Nothing));
        }
        // Training's setup (BtnSel: the team screen).
        if mode == Mode::Single && !s.team_done {
            if has("BtnChara1P") && has("BtnSel") && !s.team_open {
                return Some((Target::Button("BtnSel"), After::TeamOpened));
            }
            if team_screen && s.team_open {
                return Some((Target::Button(pick), After::TeamSet));
            }
        }
    }
    if creating && split > 1 {
        if create_screen && !s.com_done && !s.com_open {
            return Some((Target::Button("BtnSel2"), After::ComOpened));
        }
        if com_screen && s.com_open {
            let pick = ["BtnSel1", "BtnSel2", "BtnSel3"][(4 - split.min(4)) as usize];
            return Some((Target::Button(pick), After::ComSet));
        }
    }
    if mode == Mode::Assist {
        return None;
    }
    let seen_menu = s.seen_menu || (fast() && crate::flow::past_title());
    let tap = |t: Target| Some((t, After::Nothing));
    if names.is_empty() {
        return if seen_menu { None } else { tap(Target::Point(240.0, 160.0)) };
    }
    if mode == Mode::Single {
        // EXPLORING: Single Player, then the first choice on each screen.
        // REVS_HOLD_RESULTS=N (research): stay on the results' page N (1: the
        // first; Next tapped N - 1 times); in Local Match any N: the results'
        // OK isn't pressed;
        // REVS_HOLD_TAPS=N: stop after N taps of a run (e.g. 4: on Training's setup).
        if has("BtnPrev") && has("BtnNext") {
            if let Ok(v) = std::env::var("REVS_HOLD_RESULTS") {
                let page = v.parse::<u32>().unwrap_or(1);
                if PAGES.load(std::sync::atomic::Ordering::Relaxed) >= page {
                    return None;
                }
                PAGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                // (On the port's pages its page number: a press is the next page.)
                return tap(Target::Button(if has(crate::results::PAGE) { crate::results::PAGE } else { "BtnNext" }));
            }
        }
        if std::env::var("REVS_HOLD_TAPS").ok().and_then(|v| v.parse::<u32>().ok()).is_some_and(|n| s.taps >= n) {
            return None;
        }
        // REVS_CHAR=N[,N2...] (tests): your character on Training's setup
        // (the Nth match: the Nth number): its P1 portrait, Next N times on
        // character select (from the one shown: the last one played; Chris
        // first: 1 Jill, 2 Wesker), then OK.
        if !s.char_open && has("BtnPrev") && has("BtnNext") {
            // The results: the next match's character is chosen next.
            CHAR_DUE.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(n) = char_pick(s.char_round).filter(|_| CHAR_DUE.load(std::sync::atomic::Ordering::Relaxed)) {
            if !s.char_open && has("BtnChara1P") && has("BtnOK") {
                return Some((Target::Button("BtnChara1P"), After::CharOpened));
            }
            if s.char_open && has("BtnPrev") && has("BtnNext") && has("BtnOK") {
                if s.char_steps < n {
                    PAGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return Some((Target::Button("BtnNext"), After::CharStep));
                }
                return Some((Target::Button("BtnOK"), After::CharSet));
            }
            if s.char_open {
                return None;
            }
        }
        for b in ["BtnOffline", "BtnOK", "BtnSel1"] {
            if has(b) {
                return tap(Target::Button(b));
            }
        }
        return None;
    }
    if has("BtnOffline") {
        return tap(Target::Button("BtnOffline"));
    }
    if has("BtnSel1") && has("BtnSel2") && has("BtnSel3") && has("BtnOption") && !has("BtnOK") {
        return tap(Target::Button(if mode == Mode::Host { "BtnSel1" } else { "BtnSel2" }));
    }
    if mode == Mode::Join && has("BtnUpdate") && !has("BtnSel1") {
        let turn = s.list_since + JOIN_GAP * (s.player.max(2) - 2) as u64;
        return if crate::gamekit::available_peers() > 0 && s.frame >= turn { tap(Target::Point(FIRST_ROW.0, FIRST_ROW.1)) } else { None };
    }
    if mode == Mode::Join && s.joined && has("BtnOK") && crate::gamekit::connected_peers() == 0
        && !names.iter().any(|n| n.starts_with("BtnSel") || n.starts_with("BtnChara") || n.starts_with("BtnName"))
    {
        return tap(Target::Button("BtnOK"));
    }
    if mode == Mode::Host && create_screen && (split <= 1 || s.com_done) {
        return tap(Target::Button("BtnOK"));
    }
    None
}

/// What a tap did, for the next screens.
enum After {
    Nothing,
    /// Number of Players opened.
    ComOpened,
    /// The COM players chosen.
    ComSet,
    /// REVS_TEAM: Team / Free For All opened, chosen.
    TeamOpened,
    TeamSet,
    /// REVS_CHAR: character select opened, a page on, the character chosen.
    CharOpened,
    CharStep,
    CharSet,
}

/// REVS_CHAR=N,...: Next N times on Training's character select, before
/// match `round` (0 first).
fn char_pick(round: u32) -> Option<u32> {
    std::env::var("REVS_CHAR").ok()?.split(',').nth(round as usize)?.trim().parse().ok()
}

/// REVS_CHAR: a character is to be chosen on the next Training setup.
static CHAR_DUE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// REVS_TEAM=N: the team screens' button to tap (BtnSel1 / BtnSel2).
fn team_pick() -> Option<&'static str> {
    match std::env::var("REVS_TEAM").ok()?.as_str() {
        "1" => Some("BtnSel1"),
        "2" => Some("BtnSel2"),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Off,
    /// Join the Local Match on this computer (split-screen players 2-4).
    Join,
    /// Create one (test runs: `--gk-auto=host`).
    Host,
    /// Split-screen player 1 creating the session by hand: only the COM
    /// players are set for them.
    Assist,
    /// The Match screen's way into a session with the people who joined, and
    /// the way back (split.rs `walk`), behind the kept picture.
    Split,
    Unsplit,
    /// Start a Single Player match (test runs: `--gk-auto=single`).
    Single,
}

enum Target {
    Button(&'static str),
    Point(f32, f32),
}

/// Frames between split-screen players joining (the host takes one at a time).
const JOIN_GAP: u64 = 100;
/// REVS_AUTOREADY host: frames between the last player joining and the start.
const START_AFTER: u64 = 180;
/// Frames a tap is held down.
const TAP_FRAMES: u64 = 3;
/// Frames a screen must stay the same before a tap (its buttons are still
/// sliding in while it opens).
const SETTLE_FRAMES: u64 = 20;
/// The title screen: first tap (after the logos). Screens without buttons to
/// watch change (the title, the session list) are tapped again this often.
const TITLE_FROM: u64 = 150;
const RETRY_EVERY: u64 = 60;
/// `--fast-join` (split-screen players 2-4, flow.rs): the title is tapped as
/// soon as it shows and again this often, and a screen needs only
/// FAST_SETTLE frames before a tap.
const FAST_RETRY: u64 = 8;
const FAST_SETTLE: u64 = 6;

fn fast() -> bool {
    crate::flow::fast_join() && crate::split::child().is_some()
}

fn settle() -> u64 {
    // (Only on the way in: the lobby's OK, tapped again before it settles,
    // un-readies.)
    if fast() && crate::gamekit::connected_peers() == 0 { FAST_SETTLE } else { SETTLE_FRAMES }
}
/// The middle of the session list's first row (landscape points).
const FIRST_ROW: (f32, f32) = (230.0, 82.0);

#[derive(Default)]
struct State {
    mode: Mode,
    done: bool,
    /// The main menu was seen (the title is behind).
    seen_menu: bool,
    /// Number of Players was opened by us / the COM players are set.
    com_open: bool,
    com_done: bool,
    /// REVS_TEAM: the team screen opened / chosen.
    team_open: bool,
    team_done: bool,
    /// REVS_CHAR: character select opened by us, pages turned, chosen.
    char_open: bool,
    char_steps: u32,
    char_round: u32,
    /// This copy's player number, the frame now, and since when the session
    /// list is shown.
    player: u32,
    frame: u64,
    list_since: u64,
    /// Connected to the host once (a later drop is retried).
    joined: bool,
    /// The buttons last pass, and since when they've been the same.
    sig: String,
    since: u64,
    /// The screen tapped on already (taps once per screen).
    tapped: String,
    /// Finger down until this frame.
    up_at: Option<(u64, (f32, f32))>,
    /// The last tap on a screen that is tapped again until it changes.
    retry_tap: u64,
    /// REVS_AUTOREADY: in the lobby, going on to the match; since when every
    /// split-screen player is connected (host).
    in_lobby: bool,
    all_in_since: Option<u64>,
    /// A match was played (its HUD seen) since the lobby (`after_match`).
    played: bool,
    /// Slides of the leave question's Yes (`leave_lobby`).
    slides: u32,
    /// Taps made from `step` (REVS_HOLD_TAPS).
    taps: u32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// `--gk-auto=join` / `host`: this copy joins (creates) the Local Match by itself.
pub fn enable(mode: Mode) {
    STATE.lock().unwrap().get_or_insert_with(State::default).mode = mode;
}

/// Starts over in `mode` (a new split-screen, or its end: Off).
pub fn restart(mode: Mode) {
    // (The walks start behind the title.)
    let seen_menu = matches!(mode, Mode::Split | Mode::Unsplit);
    *STATE.lock().unwrap() = Some(State { mode, seen_menu, ..State::default() });
}

/// The same, unless a mode is set already.
pub fn enable_if_off(mode: Mode) {
    let mut g = STATE.lock().unwrap();
    let s = g.get_or_insert_with(State::default);
    if s.mode == Mode::Off {
        s.mode = mode;
    }
}

fn log_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_BTNLOG").is_some())
}

/// The results page autonav went to (REVS_HOLD_RESULTS): in the screen's
/// signature, so each page is a new screen to tap on.
static PAGES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn signature(roots: &[String], btns: &[Btn]) -> String {
    let mut s = roots.join(",");
    s.push_str(&format!("#{}", PAGES.load(std::sync::atomic::Ordering::Relaxed)));
    s.push('|');
    for b in btns {
        s.push_str(&b.name);
        s.push(if b.enabled { '+' } else { '-' });
        s.push(',');
    }
    s
}

/// Called by the run loop on every pass.
pub fn pump(h: &mut Host, c: &mut Cpu) {
    let mut guard = STATE.lock().unwrap();
    let s = guard.get_or_insert_with(State::default);
    crate::split::play_sounds(c);
    crate::pause8::watch();
    let leaving = crate::pause8::leaving();
    crate::flow::pass(h.ui.now());
    if s.mode == Mode::Off && !log_on() && !leaving && s.up_at.is_none() && !crate::flow::skipping() {
        return;
    }
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    if let Some((at, p)) = s.up_at {
        if frame >= at {
            crate::touch::finger_at(h, c, crate::touch::MOUSE, 3, p.0, p.1);
            s.up_at = None;
        }
        return;
    }
    // A quit alone: the old Single Player page's Back, unseen (flow.rs).
    if let Some(p) = crate::flow::skip_back_at().filter(|_| frame % 10 == 0) {
        println!("autonav: frame {frame}: tap BtnBack (the old Single Player page, after a quit)");
        crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
        s.up_at = Some((frame + TAP_FRAMES, p));
        return;
    }
    let (roots, btns) = (crate::lyt::roots(), crate::lyt::buttons());
    if std::env::var("REVS_BTNLOG").as_deref() == Ok("2") && frame % 50 == 0 {
        for b in &btns {
            println!("autonav: frame {frame}: {} pics {:?}", b.name, b.pics);
        }
        for i in crate::lyt::images() {
            println!("autonav: frame {frame}: image {} {:?} at {:?}", i.name, i.src, i.rect);
        }
    }
    if leaving {
        // (The next lobby looks like the last one: OK counts again.)
        s.tapped = Default::default();
        s.all_in_since = None;
        // "End match": the results' OK, behind "Returning to the Match
        // screen..." (again until it is taken).
        if let Some(b) = btns.iter().find(|b| b.name == "BtnOK" && b.enabled && frame % 10 == 0) {
            let p = b.centre();
            crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
            s.up_at = Some((frame + TAP_FRAMES, p));
        }
        return;
    }
    let sig = signature(&roots, &btns);
    if roots.iter().any(|r| r == "Sub_lytHealthBar") {
        s.played = true;
    }
    if sig != s.sig {
        if log_on() {
            println!("autonav: frame {frame}: roots {roots:?}");
            for b in &btns {
                println!("  {} ({}) {:?}{} at {:?}", b.name, b.root, b.kind, if b.enabled { "" } else { " disabled" }, b.rect);
            }
        }
        s.sig = sig;
        s.since = frame;
        return;
    }
    if s.mode == Mode::Unsplit && frame >= s.since + settle() && s.tapped != s.sig && leave_lobby(h, c, s, &btns, frame) {
        return;
    }
    if frame >= s.since + settle() && s.tapped != s.sig && after_match(h, c, s, &btns, frame) {
        return;
    }
    if s.mode == Mode::Off || s.done || frame < s.since + settle() {
        return;
    }
    let names: Vec<&str> = btns.iter().map(|b| b.name.as_str()).collect();
    if names.contains(&"BtnOffline") {
        s.seen_menu = true;
    }
    // A Help window (BtnAH, with its own BtnBack on top): a save can open one
    // by itself on a screen's first visit (player 2's: the Local Match menu,
    // the session list, the lobby), covering the screen. Players 2-4 close it.
    if s.mode == Mode::Join && names.contains(&"BtnAH") && s.tapped != s.sig {
        if let Some(b) = btns.iter().find(|b| b.name == "BtnBack" && b.enabled) {
            let p = b.centre();
            println!("autonav: frame {frame}: tap BtnBack (close the Help window)");
            crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
            s.up_at = Some((frame + TAP_FRAMES, p));
            s.tapped = s.sig.clone();
            return;
        }
    }
    // The lobby (each player's portrait and name buttons, connected): the
    // player takes over.
    let lobby = names.iter().any(|n| n.starts_with("BtnChara") || n.starts_with("BtnName"));
    let auto_ready = std::env::var_os("REVS_AUTOREADY").is_some() && s.mode != Mode::Assist;
    // REVS_CHAR with --gk-auto=host: player 1's character, chosen in the
    // lobby once everyone is in (its portrait, then as on Training's setup).
    if s.mode == Mode::Host && auto_ready && s.tapped != s.sig && CHAR_DUE.load(std::sync::atomic::Ordering::Relaxed) {
        if let Some(n) = char_pick(s.char_round) {
            let has = |n: &str| btns.iter().any(|b| b.name == n && b.enabled);
            let all_in = crate::gamekit::connected_peers() + 1 >= crate::split::players() as usize;
            let pick = if lobby && !s.char_open && all_in && has("BtnChara1P") {
                s.char_open = true;
                Some("BtnChara1P")
            } else if s.char_open && has("BtnPrev") && has("BtnNext") && has("BtnOK") {
                if s.char_steps < n {
                    s.char_steps += 1;
                    PAGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    Some("BtnNext")
                } else {
                    s.char_open = false;
                    println!("autonav: character chosen in the lobby ({} pages on)", s.char_steps);
                    s.char_round += 1;
                    s.char_steps = 0;
                    CHAR_DUE.store(false, std::sync::atomic::Ordering::Relaxed);
                    Some("BtnOK")
                }
            } else {
                None
            };
            if let Some(b) = pick.and_then(|n| btns.iter().find(|b| b.name == n && b.enabled)) {
                let p = b.centre();
                println!("autonav: frame {frame}: tap {} (character)", b.name);
                crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
                s.up_at = Some((frame + TAP_FRAMES, p));
                s.tapped = s.sig.clone();
                return;
            }
            if s.char_open {
                return;
            }
        }
    }
    // Left the lobby (a guest waiting once ready, or the match): nothing
    // more to tap, but a return to it taps OK again.
    if s.in_lobby && !lobby {
        return;
    }
    if crate::gamekit::connected_peers() > 0 && lobby {
        // A split-screen player's picture and sound from here on.
        crate::split::child_ready();
        if !auto_ready {
            println!("autonav: frame {frame}: in the lobby, done");
            s.done = true;
            return;
        }
        if !s.in_lobby {
            println!("autonav: frame {frame}: in the lobby, tapping OK when it shows");
            s.in_lobby = true;
        }
        if s.tapped == s.sig {
            return;
        }
        // The host starts once every split-screen player is in.
        // (A few seconds later: the last one sees the lobby and everyone's
        // name first.)
        if matches!(s.mode, Mode::Host | Mode::Split) {
            if crate::gamekit::connected_peers() + 1 < crate::split::players() as usize {
                s.all_in_since = None;
                return;
            }
            if frame < *s.all_in_since.get_or_insert(frame) + START_AFTER {
                return;
            }
        }
        let Some(b) = btns.iter().find(|b| b.name == "BtnOK" && b.enabled) else { return };
        let p = b.centre();
        println!("autonav: frame {frame}: tap BtnOK (lobby)");
        crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
        s.up_at = Some((frame + TAP_FRAMES, p));
        s.tapped = s.sig.clone();
        return;
    }
    let dropped = s.mode == Mode::Join && s.joined && names.contains(&"BtnOK") && crate::gamekit::connected_peers() == 0;
    // (The title: no buttons, the main menu not seen; with --fast-join the
    // main menu is never seen, and the title's own jump says it was left.)
    let title = names.is_empty() && !s.seen_menu && !(fast() && crate::flow::past_title());
    let retried = title || (names.contains(&"BtnUpdate") && !names.contains(&"BtnSel1")) || dropped;
    if retried {
        let (title_ok, every) = if fast() {
            (!title || crate::flow::on_title(h), FAST_RETRY)
        } else {
            (frame >= TITLE_FROM, RETRY_EVERY)
        };
        if !title_ok || (s.retry_tap > 0 && frame < s.retry_tap + every) {
            return;
        }
    } else if s.tapped == s.sig {
        return;
    }
    s.frame = frame;
    if crate::gamekit::connected_peers() > 0 {
        s.joined = true;
    }
    s.player = crate::window::PLAYER.get().copied().unwrap_or(1);
    let on_list = names.contains(&"BtnUpdate") && !names.contains(&"BtnSel1");
    if !on_list {
        s.list_since = u64::MAX / 2;
    } else if s.list_since == u64::MAX / 2 || s.list_since == 0 {
        s.list_since = frame;
    }
    let Some((target, after)) = step(s, &names) else { return };
    let (p, what) = match target {
        Target::Point(x, y) => ((x, y), "the middle".to_string()),
        Target::Button(n) => match btns.iter().find(|b| b.name == n && b.enabled) {
            Some(b) => (b.centre(), b.name.clone()),
            None => return,
        },
    };
    match after {
        After::Nothing => {}
        After::ComOpened => s.com_open = true,
        After::TeamOpened => s.team_open = true,
        After::CharOpened => s.char_open = true,
        After::CharStep => s.char_steps += 1,
        After::CharSet => {
            s.char_open = false;
            println!("autonav: character chosen for match {} ({} pages on)", s.char_round + 1, s.char_steps);
            s.char_round += 1;
            s.char_steps = 0;
            CHAR_DUE.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        After::TeamSet => {
            s.team_open = false;
            s.team_done = true;
            println!("autonav: team screen: {what}");
        }
        After::ComSet => {
            s.com_open = false;
            s.com_done = true;
            println!("autonav: {} COM players for {} split-screen players", 4 - crate::split::players().min(4), crate::split::players());
            if s.mode == Mode::Assist {
                s.done = true;
            }
        }
    }
    if retried {
        s.retry_tap = frame;
    }
    println!("autonav: frame {frame}: tap {what}");
    crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
    s.up_at = Some((frame + TAP_FRAMES, p));
    s.tapped = s.sig.clone();
    s.taps += 1;
}

/// Tries to answer the leave question (about 2 s each).
const SLIDES: u32 = 3;

/// Player 1 gave up while the session's lobby was opening: its Back, then
/// its dialog's Yes (a slider), which ends the session and goes back to the
/// main menu (flow.rs). True: it pressed one.
fn leave_lobby(h: &mut Host, c: &mut Cpu, s: &mut State, btns: &[Btn], frame: u64) -> bool {
    if let Some(b) = btns.iter().find(|b| b.name == "SlBtnYes" && b.enabled) {
        // Again until the question is gone; never for long behind the kept
        // picture: then player 1 answers it.
        s.slides += 1;
        if s.slides > SLIDES {
            crate::split::by_hand();
            s.tapped = s.sig.clone();
            return true;
        }
        println!("autonav: frame {frame}: slide SlBtnYes (leave the session)");
        // (Only the mouse's finger reaches the game during the walk.)
        crate::input::slide_with(h, b, crate::touch::MOUSE);
        s.since = frame + SETTLE_FRAMES;
        return true;
    }
    let lobby = btns.iter().any(|b| b.name.starts_with("BtnChara") || b.name.starts_with("BtnName")) && !crate::matchscr::setup_shown();
    if let Some(b) = btns.iter().find(|b| b.name == "BtnBack" && b.enabled).filter(|_| lobby) {
        let p = b.centre();
        println!("autonav: frame {frame}: tap BtnBack (leave the session)");
        crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
        s.up_at = Some((frame + TAP_FRAMES, p));
        s.tapped = s.sig.clone();
        return true;
    }
    false
}

/// After a match, REVS_AUTOREADY test runs: the results' OK (the rematch
/// question after it is answered by flow.rs). True: it tapped.
fn after_match(h: &mut Host, c: &mut Cpu, s: &mut State, btns: &[Btn], frame: u64) -> bool {
    let has = |n: &str| btns.iter().any(|b| b.name == n && b.enabled);
    if btns.iter().any(|b| b.name.starts_with("BtnChara") || b.name.starts_with("BtnName") || b.name == "BtnOffline") {
        // The lobby (or the main menu): a new round.
        s.played = false;
        return false;
    }
    if !s.played || std::env::var_os("REVS_AUTOREADY").is_none() || std::env::var_os("REVS_HOLD_RESULTS").is_some() {
        return false;
    }
    // The results (Total Results, Player Kills...: pages and OK).
    if has("BtnOK") && has("BtnPrev") && has("BtnNext") && btns.len() <= 5 {
        let p = btns.iter().find(|b| b.name == "BtnOK").unwrap().centre();
        println!("autonav: frame {frame}: tap BtnOK (results)");
        CHAR_DUE.store(true, std::sync::atomic::Ordering::Relaxed);
        crate::touch::finger_at(h, c, crate::touch::MOUSE, 0, p.0, p.1);
        s.up_at = Some((frame + TAP_FRAMES, p));
        s.tapped = s.sig.clone();
        return true;
    }
    false
}
