//! Controller and keyboard play: held buttons and keys become fingers on the
//! game's touch screen (touch.rs), with the layout of the user's touchHLE
//! setup. Points are landscape game points (480 x 320, as the player sees it).
//!
//! Three layouts, picked from the game's own state:
//! - gameplay (`in_match`): the left stick / WASD drive the virtual stick
//!   (`stick_shape`: an analog stick reaches the game's "full tilt" like a
//!   key does); the knife, inventory and pause buttons (or keys) hold fingers
//!   on the HUD; aim, fire, interact, reload and the D-pad / Shift+WASD
//!   gestures (turn, dodge, dash) are the game's own input bits
//!   (`gameplay_actions`, player.rs), and the left mouse button fires; Q / X
//!   quick-heal; F1 / View held show the leaderboard, F2 the controls picture; RB / Space
//!   held: the quick inventory (`quick_inventory`, quick.rs);
//! - inventory (in a match, the inventory layout `Sub_lytAC` on screen):
//!   D-pad / arrows / W A S D move a focus rectangle over its buttons, A /
//!   Enter / Space press the focused one, Y / RB / X / LB (1-4) press Equip /
//!   Give / Combine / Discard, B / Esc / Backspace close it.
//! - over (`match_over`): the match picture is up but takes no input (before
//!   "Mission start", MISSION OVER): no selection box, pointer or actions bar,
//!   and presses do nothing;
//! - menus (everything else, the pause dialog included): the selection box
//!   is always on one of the game's own buttons on screen (lyt.rs), the top
//!   one when a screen opens (OK on the results and character select, which
//!   have page arrows above it); D-pad / arrows / W A S D move it. The pointer is always
//!   shown: the mouse or either stick moves it, and over a button it takes
//!   the selection box there. A / Enter / Space press the selected button (on a
//!   slide-to-confirm bar A slides it); B / Esc / Backspace press the back
//!   button (or the dialog's Cancel); on the main menu they ask "Quit game?";
//!   Select (View) / F1 press the help button ("?"); other buttons touch
//!   fixed menu points.
//!
//! The back button is not drawn (Backtrack, lyt.rs) and the mouse can't press
//! it: only B does. The mouse stays finger 0 everywhere. Switching layout
//! lifts every finger.
//!
//! In gameplay the system's mouse pointer is hidden and held in the window
//! (window.rs `hold_pointer`): a shot must not click on something else. It is
//! let go everywhere else, and when the window loses the focus.
//!
//! Overlay: while the controller is the control scheme in use (notice.rs),
//! badges show which pad button touches where in menus and the inventory
//! (none in gameplay: the controls picture shows the buttons).

use crate::colorui;
use crate::gfx::Ui;
use crate::lyt::{self, Btn, Kind};
use crate::notice::{self, Scheme};
use crate::selector::{self, By};
use crate::touch;
use crate::window::{Axis, Button, Input, Scancode as K};
use crate::{Cpu, Host};
use std::collections::HashSet;
use std::sync::Mutex;

/// Finger of the virtual stick (gameplay) and of the swipe (menus).
const STICK: usize = 2;
/// Fingers of the buttons: FIRST + index in the layout's table.
pub(crate) const FIRST: usize = 3;
/// Finger of the help button (Select / F2), after the menu table's.
const HELP: usize = FIRST + 2 + 6;

/// Virtual stick: centre and radius (touchHLE `--stick-to-touch=23,197,100,100`).
const STICK_CENTRE: (f32, f32) = (73.0, 247.0);
const STICK_RADIUS: f32 = 50.0;
/// Below this the stick counts as centred.
const DEAD_ZONE: f32 = 0.25;
/// Menu pointer speed at full tilt, points per second.
const POINTER_SPEED: f32 = 320.0;

/// One button of a layout: what presses it, and where it touches.
struct Bind {
    pad: &'static [Button],
    /// Pressed while this trigger is past half way.
    trigger: Option<Axis>,
    keys: &'static [K],
    at: (f32, f32),
}

const fn b(pad: &'static [Button], keys: &'static [K], x: f32, y: f32) -> Bind {
    Bind { pad, trigger: None, keys, at: (x, y) }
}

/// Gameplay HUD buttons pressed by touch (the user's touchHLE
/// `--button-to-touch` points). Aim, fire, interact and reload are the game's
/// own input bits instead (player.rs, `gameplay_actions`).
const GAMEPLAY: &[Bind] = &[
    b(&[Button::RightStick], &[K::F], 405.0, 280.0), // knife
    b(&[Button::Y], &[K::Tab], 371.0, 138.0),        // inventory (attache case); B is quick heal
    b(&[Button::Start], &[K::Escape], 156.0, 18.0),  // pause
];

/// Menus (the user's touchHLE `--menu-button-to-touch` points). A and B are
/// handled apart (the focused button, the back button).
const MENU: &[Bind] = &[
    Bind { pad: &[Button::Start], trigger: None, keys: &[], at: (240.0, 300.0) },
    b(&[Button::Y], &[K::_1], 39.0, 141.0),
    b(&[Button::LeftShoulder], &[K::_2], 39.0, 211.0),
    Bind { pad: &[], trigger: Some(Axis::TriggerLeft), keys: &[K::_3], at: (441.0, 141.0) },
    b(&[Button::RightShoulder], &[K::_4], 441.0, 211.0),
    Bind { pad: &[], trigger: Some(Axis::TriggerRight), keys: &[K::_5], at: (441.0, 281.0) },
];

/// Menu swipe on X (touchHLE `--menu-button-to-swipe=X,147,228,353,228`).
const SWIPE: ((f32, f32), (f32, f32)) = ((147.0, 228.0), (353.0, 228.0));

/// Inventory buttons: pad button (None: RT), key, the game's button, the
/// button drawn on it (their actions bar entries: `inventory_acts`). Y closes the
/// inventory (the button that opened it), so Equip is on RT.
const INVENTORY: [(Option<Button>, K, &str, &str); 4] = [
    (None, K::_1, "BtnSel1", "RT"),                        // Equip / Use
    (Some(Button::RightShoulder), K::_2, "BtnSel2", "RB"), // Give
    (Some(Button::X), K::_3, "BtnSel3", "X"),              // Combine
    (Some(Button::LeftShoulder), K::_4, "BtnSel4", "LB"),  // Discard
];
/// The inventory's root layout (the attache case).
pub const INVENTORY_ROOT: &str = "Sub_lytAC";
/// D-pad focus: first repeat after this long held, then every NAV_REPEAT s.
const NAV_DELAY: f64 = 0.4;
const NAV_REPEAT: f64 = 0.15;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Gameplay,
    Inventory,
    /// The match picture is up but takes no input.
    Over,
    Menu,
}

/// The split Match screen's actions bar while the screen fades: its buttons
/// are off then, Back a few steps longer.
#[derive(Default)]
struct MatchBar {
    /// What it showed last (forgotten on the main menu and in a match).
    acts: Vec<crate::actions::Act>,
    /// The steps of the last time it was up and the last time it faded.
    seen: u64,
    faded: Option<u64>,
}

impl MatchBar {
    /// Back is on again at most so many steps after the fade; if it is off
    /// for longer, the bar doesn't show it.
    const BACK_LATE: u64 = 8;

    /// `acts`: what the buttons give now, changed to what the bar shows.
    /// `host`: player 1's part; `ok`: OK can be pressed.
    fn step(&mut self, now: u64, fading: bool, host: bool, ok: bool, acts: &mut Vec<crate::actions::Act>) {
        use crate::actions::Act;
        let back_in = now.saturating_sub(self.seen) > 2;
        self.seen = now;
        if back_in && !ok {
            self.acts.retain(|a| *a != Act::Ok);
        }
        if fading {
            self.faded = Some(now);
        }
        let just = self.faded.is_some_and(|f| now.saturating_sub(f) <= Self::BACK_LATE);
        if fading || just && host && !acts.contains(&Act::Back) {
            if !self.acts.is_empty() {
                acts.clone_from(&self.acts);
            } else if host {
                // Opened anew: the box starts on the stage.
                *acts = vec![Act::Select, Act::Back, Act::Help];
            }
        } else {
            self.acts.clone_from(acts);
        }
    }
}

#[derive(Default)]
struct State {
    keys: HashSet<K>,
    match_bar: MatchBar,
    pad: HashSet<Button>,
    /// Left and right sticks, -1..1 (y down), and triggers 0..1.
    stick: (f32, f32),
    rstick: (f32, f32),
    lt: f32,
    rt: f32,
    right_mouse: bool,
    /// The left mouse button, in gameplay (fire; it touches nothing there).
    left_mouse: bool,
    /// Gameplay gestures down last pass (forward, back, left, right).
    flick_held: [bool; 4],
    /// Gameplay actions down last pass: aim toggle, LT, fire, interact, reload.
    aim_held: bool,
    lt_held: bool,
    fire_held: bool,
    event_held: bool,
    reload_held: bool,
    /// The match has a pause button (the "?" icon's place and key labels).
    pause_shown: bool,
    /// F2 down last pass in gameplay (the controls picture).
    controls_held: bool,
    board_held: bool,
    /// Menu / Esc down last pass, split-screen: the pause for everyone.
    pause_held: bool,
    /// The pause for everyone was up last pass; fire held since then shoots
    /// nothing until released.
    was_paused: bool,
    fire_stale: bool,
    /// The inventory item the selection box was last on (its centre).
    inv_item: Option<(f32, f32)>,
    /// LB down last pass (weapon swap).
    swap_held: bool,
    /// RB, Space, and the left button in the quick inventory, down last pass;
    /// the mouse's counts for it; the controller in charge is gone.
    quick_held: [bool; 3],
    quick_mouse: (f32, f32),
    pad_gone: bool,
    /// Q / X down last pass (quick heal).
    heal_held: bool,
    /// Keys and buttons already down when the layout changed: they press
    /// nothing until released (Esc or B that closed the inventory must not
    /// also pause or reopen it).
    stale_keys: HashSet<K>,
    stale_pad: HashSet<Button>,
    /// Pressed since the last pass in play: a press let go again before that
    /// pass was looked at (a quick tap at 20 pictures a second) counts too.
    tapped_keys: HashSet<K>,
    tapped_pad: HashSet<Button>,
    /// Wheel notches since the last pass (positive: away from the user).
    wheel: i32,
    /// The layout in use.
    screen: Option<Screen>,
    /// Menu pointer (landscape points), and whether it moved this pass.
    pointer: (f32, f32),
    pointer_moved: bool,
    /// The selected button (its centre).
    focus: Option<(f32, f32)>,
    /// The selectable buttons' names last pass: a new set is a new screen.
    screen_sig: String,
    /// The last pass was in the lobby (its focus is kept as it changes).
    in_lobby: bool,
    /// The last pass was on a screen with pages (`paged`).
    in_paged: bool,
    /// A match was played since the last lobby or menu: a paged screen is its
    /// results. Since when they are up: A does nothing at first.
    played: bool,
    results_since: Option<f64>,
    /// The page arrow the selection box is on, on the results: it has no
    /// button to sit on while a page fades into the next one.
    page_arrow: Option<&'static str>,
    /// `--key=..:Focus Lost` (tests): as if another window had the focus.
    unfocused: bool,
    /// Select / F1 down last pass (help).
    help_held: bool,
    /// D-pad direction last pass and when it repeats.
    nav: (i32, i32),
    nav_next: f64,
    /// When the buttons on screen last changed.
    screen_since: f64,
    /// When a value held (Q / E, LB / RB) changes again.
    value_next: f64,
    /// A / B down last pass, and where their finger is held (None: nowhere).
    a_held: bool,
    a_at: Option<(f32, f32)>,
    /// A's finger follows the pointer (it was pressed at the pointer).
    a_follow: bool,
    b_held: bool,
    b_at: Option<(f32, f32)>,
    /// The mouse press started on the hidden back button: ignored to the end.
    mouse_blocked: bool,
    /// The menus were being walked at the last pass (`split::busy`).
    walked: bool,
    last: f64,
    /// X was down on the last pass (a swipe starts on the press).
    swipe_held: bool,
    /// LB / Q and RB / E down last pass (lobby colours).
    lb_held: bool,
    rb_held: bool,
    /// The right mouse button was already down when the layout changed: it
    /// does nothing until released (a click that closed the inventory must
    /// not also aim; one held since the match must not go back).
    right_stale: bool,
    /// The menu pointer is drawn: the mouse (or the right stick) moved since
    /// the last key or controller press.
    pointer_shown: bool,
    /// The mouse is held for play (window.rs `hold_pointer`), and hasn't moved
    /// since.
    mouse_held: bool,
    mouse_new: bool,
    /// The window had the focus last pass (the match pauses when it goes).
    had_focus: bool,
    /// When the help button was last pressed by us or the mouse: a Help
    /// window opening soon after is the one asked for, any other one the
    /// game opened by itself on a first visit (`auto_help`).
    help_pressed_at: f64,
    /// The Help window on screen was opened by the game itself.
    auto_help: bool,
    /// The last frame Training's setup / the match's play was on screen.
    setup_frame: u64,
    /// The last frame with the main menu on screen.
    main_frame: u64,
    play_frame: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Input seen, for the end-of-run report: key and controller button presses
/// (counts, and the first ones with the frame and layout), keyboard focus.
#[derive(Default)]
struct InputLog {
    keys: u64,
    buttons: u64,
    lines: Vec<String>,
}

static INPUT_LOG: Mutex<InputLog> = Mutex::new(InputLog { keys: 0, buttons: 0, lines: Vec::new() });
/// Lines kept in the report.
const INPUT_LOG_LINES: usize = 60;

fn log_input(line: impl FnOnce() -> String) {
    let mut l = INPUT_LOG.lock().unwrap();
    if l.lines.len() < INPUT_LOG_LINES {
        let line = line();
        l.lines.push(line);
    }
}

/// The input part of the end-of-run report.
pub fn report() {
    let l = INPUT_LOG.lock().unwrap();
    println!("input: {} key presses, {} controller button presses", l.keys, l.buttons);
    for line in &l.lines {
        println!("  {line}");
    }
}

/// A scripted key or mouse button.
#[derive(Clone, Copy)]
enum Scripted {
    Key(K),
    MouseLeft,
    MouseRight,
    /// One wheel notch (+1 up, away from the user; -1 down).
    Wheel(i32),
    /// A controller button.
    Pad(Button),
    /// A controller axis held at a value (-1..1; triggers 0..1), back to 0 at the end.
    Axis(Axis, f32),
    /// The window counts as without the focus.
    FocusLost,
    /// The left mouse button at a landscape point, as a real click on a menu.
    Click(f32, f32),
    /// The mouse moved to a landscape point (no button).
    Move(f32, f32),
    /// The mouse moves there with the left button down (after a `Click`'s
    /// press: a drag).
    Drag(f32, f32),
    /// The mouse moved by these counts (right, down), as during play.
    MouseMove(f32, f32),
}

/// Script times from here on count from the first results' opening (`R30`:
/// 30 frames after it): a match's length isn't the same every run.
const FROM_RESULTS: u64 = 1 << 40;
/// The presented frame the first results opened at (`u64::MAX`: not yet).
static RESULTS_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

/// A script's time: `F`, or `R` + frames after the first results opened.
pub fn script_time(t: &str) -> Option<u64> {
    match t.strip_prefix('R') {
        Some(n) => n.parse::<u64>().ok().map(|n| FROM_RESULTS + n),
        None => t.parse().ok(),
    }
}

/// Script time `t` (`script_time`) has come at presented frame `frame`.
pub fn script_due(t: u64, frame: u64) -> bool {
    match t.checked_sub(FROM_RESULTS) {
        Some(n) => RESULTS_AT.load(std::sync::atomic::Ordering::Relaxed).checked_add(n).is_some_and(|at| frame >= at),
        None => frame >= t,
    }
}

/// Scripted keys (`--key=F1-F2:NAME`): (frame, key, down), in frame order.
static KEY_SCRIPT: Mutex<Vec<(u64, Scripted, bool)>> = Mutex::new(Vec::new());

/// Parses `--key=F1-F2:NAME` (SDL key names: W, Space, Return, Left Shift,
/// Escape, Up, ...; or Mouse Left / Mouse Right): the key is held from
/// presented frame F1 to F2. A scripted left button is the gameplay one only
/// (it touches nothing). Wheel Up / Wheel Down turn the wheel one notch at F1.
/// `Focus Lost`: the window counts as without the focus from F1 to F2.
/// Controller (SDL names): `Pad:a`, `Pad:leftshoulder`, `Pad:dpup`, ...;
/// `Axis:leftx=0.9`, `Axis:lefttrigger=1` (held at that value).
/// `Click:X,Y`: a click on a menu at that landscape point; `Move:X,Y`: the
/// mouse moves there (at F1); `Drag:X,Y`: it moves there with the left button
/// down (between a `Click`'s press and release). `MouseMove:DX,DY`: it moves by so many counts
/// (right, down) in every frame from F1 to before F2. `R30-R32`: frames
/// after the first results opened (after all the plain ones).
pub fn parse_keys(args: &[String]) {
    let mut v = Vec::new();
    for a in args {
        let Some(r) = a.strip_prefix("--key=") else { continue };
        let Some((frames, name)) = r.split_once(':') else { continue };
        let Some((f1, f2)) = frames.split_once('-') else { continue };
        let (Some(f1), Some(f2)) = (script_time(f1), script_time(f2)) else { continue };
        if let Some((x, y)) = name.strip_prefix("MouseMove:").and_then(|n| n.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
            v.extend((f1..f2).map(|f| (f, Scripted::MouseMove(x, y), true)));
            continue;
        }
        let key = match name {
            "Mouse Left" => Some(Scripted::MouseLeft),
            "Mouse Right" => Some(Scripted::MouseRight),
            "Wheel Up" => Some(Scripted::Wheel(1)),
            "Wheel Down" => Some(Scripted::Wheel(-1)),
            "Focus Lost" => Some(Scripted::FocusLost),
            _ if name.starts_with("Click:") => name[6..].split_once(',').and_then(|(x, y)| Some(Scripted::Click(x.parse().ok()?, y.parse().ok()?))),
            _ if name.starts_with("Drag:") => name[5..].split_once(',').and_then(|(x, y)| Some(Scripted::Drag(x.parse().ok()?, y.parse().ok()?))),
            _ if name.starts_with("Move:") => name[5..].split_once(',').and_then(|(x, y)| Some(Scripted::Move(x.parse().ok()?, y.parse().ok()?))),
            _ if name.starts_with("Pad:") => Button::from_string(&name[4..].to_ascii_lowercase()).map(Scripted::Pad),
            _ if name.starts_with("Axis:") => name[5..].split_once('=').and_then(|(a, v)| {
                Some(Scripted::Axis(Axis::from_string(&a.to_ascii_lowercase())?, v.parse::<f32>().ok()?.clamp(-1.0, 1.0)))
            }),
            _ => K::from_name(name).map(Scripted::Key),
        };
        match key {
            Some(k) => {
                v.push((f1, k, true));
                v.push((f2.max(f1 + 1), k, false));
            }
            None => println!("--key: unknown key name {name:?}"),
        }
    }
    v.sort_by_key(|e| e.0);
    *KEY_SCRIPT.lock().unwrap() = v;
}

fn bind_down(s: &State, bd: &Bind) -> bool {
    bd.pad.iter().any(|p| s.pad.contains(p) && !s.stale_pad.contains(p))
        || bd.trigger.is_some_and(|t| if t == Axis::TriggerLeft { s.lt } else { s.rt } > 0.5)
        || bd.keys.iter().any(|k| s.keys.contains(k) && !s.stale_keys.contains(k))
}

/// A press: down now, not on the last pass.
fn pressed(held: &mut bool, down: bool) -> bool {
    let p = down && !*held;
    *held = down;
    p
}

/// The gestures held: the D-pad, or Shift + W A S D (forward, back, left,
/// right).
fn flicks_down(s: &State) -> [bool; 4] {
    [(Button::DPadUp, K::W), (Button::DPadDown, K::S), (Button::DPadLeft, K::A), (Button::DPadRight, K::D)].map(|(b, k)| s.pad.contains(&b) || (shift(s) && s.keys.contains(&k)))
}

/// The gestures' input bits, as they are pressed.
fn flicks(s: &mut State) -> u32 {
    use crate::player;
    let down = flicks_down(s);
    let bits = [player::FLICK_FORWARD, player::FLICK_BACK, player::FLICK_LEFT, player::FLICK_RIGHT];
    (0..4).filter(|&i| pressed(&mut s.flick_held[i], down[i])).fold(0, |b, i| b | bits[i])
}

fn fire_down(s: &State) -> bool {
    s.left_mouse || s.rt > 0.5
}

/// Play goes on after the pause for everyone: what is held now does nothing
/// until released (keys and buttons: `stale_keys`, `stale_pad`; wheel notches
/// are dropped in `paused`). Walking goes on at once.
fn held_over(s: &mut State) {
    s.flick_held = flicks_down(s);
    (s.aim_held, s.lt_held) = (s.right_mouse, s.lt > 0.5);
    s.fire_stale = fire_down(s);
}

/// F1 / View held: the leaderboard (leaderboard.rs). It takes no other input,
/// but the quick inventory and it aren't up together: the one held first
/// stays, the other needs a fresh press after it. The controls picture goes
/// for it; Esc or B closes that one (and does nothing else).
fn leaderboard_key(h: &Host, s: &mut State, now: f64, focused: bool) {
    let key = |s: &State, k: K| s.keys.contains(&k) && !s.stale_keys.contains(&k);
    let button = |s: &State, b: Button| s.pad.contains(&b) && !s.stale_pad.contains(&b);
    if crate::controls::shown() && (key(s, K::Escape) || button(s, Button::B)) {
        crate::controls::hide();
        s.stale_keys.extend(s.keys.iter().filter(|&&k| k == K::Escape));
        s.stale_pad.extend(s.pad.iter().filter(|&&b| b == Button::B));
    }
    let here = crate::leaderboard::here(h);
    let down = here && (key(s, K::F1) || button(s, Button::Back));
    if down && !std::mem::replace(&mut s.board_held, down) {
        crate::controls::hide();
    }
    s.board_held = down;
    crate::leaderboard::key(down, here && focused && !crate::quick::is_open() && !crate::controls::shown(), now);
    if crate::leaderboard::is_open() {
        s.stale_keys.extend(s.keys.iter().filter(|&&k| k == K::Space));
        s.stale_pad.extend(s.pad.iter().filter(|&&b| b == Button::RightShoulder));
    }
}

/// The quick inventory (quick.rs): RB or Space held shows it, the right stick
/// (the mouse, the wheel) moves its box, letting go (or a left click) uses the
/// item under it; B, Esc or a right click closes it. True while it has the
/// input: only walking, turning and the gestures go on. What is held or
/// pressed meanwhile does nothing until it is released and pressed again.
/// Y / Tab and Start close it and do their own.
fn quick_inventory(s: &mut State, now: f64, focused: bool) -> bool {
    use crate::quick::{self, By};
    let lost = std::mem::take(&mut s.pad_gone);
    let mouse = std::mem::take(&mut s.quick_mouse);
    let fresh = |s: &State, k: K, b: Option<Button>| s.keys.contains(&k) && !s.stale_keys.contains(&k) || b.is_some_and(|b| s.pad.contains(&b) && !s.stale_pad.contains(&b));
    let (rb, space) = (s.pad.contains(&Button::RightShoulder) && !s.stale_pad.contains(&Button::RightShoulder), fresh(s, K::Space, None));
    let (rb, space) = (pressed(&mut s.quick_held[0], rb), pressed(&mut s.quick_held[1], space));
    if !quick::is_open() {
        if !(rb || space) || !focused || !quick::open(if rb { By::Pad } else { By::Keys }, now) {
            return false;
        }
        crate::controls::hide();
        s.wheel = 0;
        s.quick_held[2] = s.left_mouse;
        hush(s);
        quick::moves(now, stick_dir(s.rstick), (0.0, 0.0), 0);
        return true;
    }
    let by_keys = quick::opened_by() == Some(By::Keys);
    let click = pressed(&mut s.quick_held[2], s.left_mouse) && by_keys;
    let wheel = std::mem::take(&mut s.wheel);
    // Closed without using anything: play is over for the player, or something
    // else was pressed. (The keys go up by themselves when the focus or the
    // controller is lost: looked at first.)
    let own = |b: &Bind| b.keys.iter().any(|&k| k != K::Escape && fresh(s, k, None)) || b.pad.iter().any(|&p| s.pad.contains(&p) && !s.stale_pad.contains(&p));
    let other = GAMEPLAY[1..].iter().any(own);
    let why = if !focused {
        Some("focus lost")
    } else if lost && !by_keys {
        Some("controller lost")
    } else if !quick::can_stay() {
        Some("down")
    } else if other {
        Some("another button")
    } else if fresh(s, K::Escape, Some(Button::B)) || s.right_mouse && !s.right_stale {
        Some("cancelled")
    } else {
        None
    };
    if let Some(why) = why {
        quick::close(false, now, why);
    } else {
        let dir = if by_keys { (0, 0) } else { stick_dir(s.rstick) };
        quick::moves(now, dir, if by_keys { mouse } else { (0.0, 0.0) }, if by_keys { wheel } else { 0 });
        if click || !(if by_keys { s.keys.contains(&K::Space) } else { s.pad.contains(&Button::RightShoulder) }) {
            quick::close(true, now, if click { "click" } else { "let go" });
        }
    }
    let keep = |s: &State| -> (Vec<K>, Vec<Button>) {
        let binds = || GAMEPLAY[1..].iter();
        (
            binds().flat_map(|b| b.keys).copied().filter(|&k| k != K::Escape && !s.stale_keys.contains(&k)).collect(),
            binds().flat_map(|b| b.pad).copied().filter(|p| !s.stale_pad.contains(p)).collect(),
        )
    };
    let (keys, pads) = if other && why.is_some() { keep(s) } else { Default::default() };
    hush(s);
    s.stale_keys.retain(|k| !keys.contains(k));
    s.stale_pad.retain(|b| !pads.contains(b));
    true
}

/// Everything held now does nothing in play until it is released (walking
/// and the gestures go on).
fn hush(s: &mut State) {
    s.tapped_keys.clear();
    s.tapped_pad.clear();
    s.stale_keys = s.keys.clone();
    s.stale_pad = s.pad.clone();
    s.right_stale = s.right_mouse;
    (s.aim_held, s.lt_held) = (s.right_mouse, s.lt > 0.5);
    s.fire_stale = fire_down(s);
    s.fire_held = false;
    s.controls_held = s.keys.contains(&K::F2);
    crate::aim::clear();
    crate::player::hold(0);
}

/// Gameplay actions taken as the game's own HUD input bits (player.rs), by
/// the player's state:
/// - right mouse / LT: aim on / off (the gun button, or "Post" that lowers
///   it); with nothing in hand (the last grenade thrown) the game's error
///   sound instead;
/// - left mouse / RT: fire, only while aiming (held: kept down, for
///   automatic weapons);
/// - E / A: interact; R / X: reload (a tap on the move stick);
/// - D-pad / Shift + W A S D: the move stick's double flicks: back turns
///   around, forward is Wesker's dash, left / right dodge while aiming;
/// - LB / wheel up: previous main weapon; wheel down: next (RB / Space:
///   `quick_inventory`);
/// - Q / B: quick heal (player.rs `quick_heal`).
fn gameplay_actions(h: &crate::Host, s: &mut State) {
    use crate::player;
    // Held since the screen changed (B or Esc that closed the inventory): not
    // pressed until released.
    let (keys, pads) = (std::mem::take(&mut s.tapped_keys), std::mem::take(&mut s.tapped_pad));
    let key = |s: &State, k: K| (s.keys.contains(&k) || keys.contains(&k)) && !s.stale_keys.contains(&k);
    let pad = |s: &State, b: Button| (s.pad.contains(&b) || pads.contains(&b)) && !s.stale_pad.contains(&b);
    let heal = key(s, K::Q) || pad(s, Button::B);
    if pressed(&mut s.heal_held, heal) {
        player::quick_heal();
    }
    let lb = pad(s, Button::LeftShoulder);
    let prev = pressed(&mut s.swap_held, lb);
    let wheel = std::mem::take(&mut s.wheel);
    if prev || wheel > 0 {
        player::swap(-1);
    } else if wheel < 0 {
        player::swap(1);
    }
    let aiming = player::aiming();
    let mut bits = flicks(s);
    let aim_mouse = pressed(&mut s.aim_held, s.right_mouse && !s.right_stale);
    let aim_lt = pressed(&mut s.lt_held, s.lt > 0.5);
    if aim_mouse || aim_lt {
        if aiming {
            bits |= player::POST;
        } else if player::has_weapon(h) {
            bits |= player::GUN;
        } else {
            player::caution();
        }
    }
    s.fire_stale &= fire_down(s);
    let fire = fire_down(s) && !s.fire_stale;
    if pressed(&mut s.fire_held, fire) && player::can_fire() {
        bits |= player::GUN;
    }
    player::hold(if fire && player::can_fire() { player::GUN } else { 0 });
    let event = key(s, K::E) || pad(s, Button::A);
    if pressed(&mut s.event_held, event) {
        bits |= player::EVENT;
    }
    let reload = key(s, K::R) || pad(s, Button::X);
    if pressed(&mut s.reload_held, reload) {
        bits |= player::RELOAD;
    }
    if bits != 0 {
        player::trigger(bits);
    }
}

/// A stick position past the dead zone, else (0, 0).
fn dead_zone((sx, sy): (f32, f32)) -> (f32, f32) {
    let l = (sx * sx + sy * sy).sqrt();
    if l < DEAD_ZONE {
        (0.0, 0.0)
    } else {
        let k = l.min(1.0) / l;
        (sx * k, sy * k)
    }
}

/// Shift is down (either one): W A S D are gestures, not moves.
fn shift(s: &State) -> bool {
    s.keys.contains(&K::LShift) || s.keys.contains(&K::RShift)
}

/// The walking direction: the given keys (up, left, down, right; not with
/// Shift), else the left stick (`stick_shape`). The D-pad doesn't walk
/// (gestures).
fn direction(s: &State, keys: [K; 4], aiming: bool) -> (f32, f32) {
    let on = |k: K| !shift(s) && s.keys.contains(&k);
    let x = on(keys[3]) as i32 - on(keys[1]) as i32;
    let y = on(keys[2]) as i32 - on(keys[0]) as i32;
    if x != 0 || y != 0 {
        let l = ((x * x + y * y) as f32).sqrt();
        return (x as f32 / l, y as f32 / l);
    }
    stick_shape(s.stick, aiming)
}

/// Stick tilt from which the virtual stick is at full tilt.
const FULL_TILT: f32 = 0.75;
/// While aiming, an axis under this much tilt counts as 0 (axial dead zone).
const AXIAL_DEAD: f32 = 0.3;
/// While aiming, the most a partly tilted axis gives: under the game's
/// strong threshold (slow turn).
const AIM_WEAK_MAX: f32 = 0.85;

/// The left stick as a virtual stick position (-1..1 per axis; 1 = the
/// stick's radius). The game's virtual pad (`LYT_Cmp_VirtualPad::
/// _Set_InputPoint`) clamps the finger to 45 points from the centre and calls
/// each axis "strong" (fast aim turn, run) only at 44 points or more on that
/// axis. A key puts the finger right on an axis at full radius, but a real
/// stick rarely gives 1.0 or stays within 12 degrees of an axis, so it aimed
/// at the slow speed. So: moving, the tilt is scaled so FULL_TILT is the full
/// radius; aiming, each axis on its own: under AXIAL_DEAD nothing, from
/// FULL_TILT full (fast), in between a slow turn growing with the tilt.
fn stick_shape(raw: (f32, f32), aiming: bool) -> (f32, f32) {
    let (x, y) = dead_zone(raw);
    if x == 0.0 && y == 0.0 {
        return (0.0, 0.0);
    }
    if aiming {
        let axis = |a: f32| {
            let m = a.abs();
            let v = if m < AXIAL_DEAD {
                0.0
            } else if m >= FULL_TILT {
                1.0
            } else {
                AIM_WEAK_MAX * (m - AXIAL_DEAD) / (FULL_TILT - AXIAL_DEAD)
            };
            v.copysign(a)
        };
        return (axis(x), axis(y));
    }
    let m = (x * x + y * y).sqrt();
    let k = ((m - DEAD_ZONE) / (FULL_TILT - DEAD_ZONE)).clamp(0.0, 1.0) / m;
    (x * k, y * k)
}

/// The D-pad, arrow keys, W A S D or the left stick as a direction (-1, 0,
/// 1 each): menus and the inventory (in gameplay W A S D walk).
fn dpad(s: &State) -> (i32, i32) {
    let on = |b: Button, k: K, w: K| s.pad.contains(&b) || s.keys.contains(&k) || s.keys.contains(&w);
    let d = (
        on(Button::DPadRight, K::Right, K::D) as i32 - on(Button::DPadLeft, K::Left, K::A) as i32,
        on(Button::DPadDown, K::Down, K::S) as i32 - on(Button::DPadUp, K::Up, K::W) as i32,
    );
    if d != (0, 0) {
        return d;
    }
    stick_dir(s.stick)
}

/// Left stick tilt from which it moves the selection box.
const NAV_TILT: f32 = 0.5;

/// The left stick as a D-pad direction: each axis tilted past NAV_TILT,
/// and only the main one unless the stick is near a diagonal.
fn stick_dir((x, y): (f32, f32)) -> (i32, i32) {
    if (x * x + y * y).sqrt() < NAV_TILT {
        return (0, 0);
    }
    let axis = |a: f32, other: f32| if a.abs() >= NAV_TILT * 0.8 && a.abs() >= other.abs() * 0.5 { a.signum() as i32 } else { 0 };
    (axis(x, y), axis(y, x))
}

/// The inventory's item buttons (its grid), in the game's order (by row).
fn inventory_items<'a>(list: &[&'a Btn]) -> Vec<&'a Btn> {
    let mut items: Vec<&Btn> = list.iter().copied().filter(|b| b.name == "BtnIconItem").collect();
    items.sort_by(|a, b| (a.rect[1], a.rect[0]).partial_cmp(&(b.rect[1], b.rect[0])).unwrap_or(std::cmp::Ordering::Equal));
    items
}

/// Where the inventory's selection box goes when its buttons change:
/// - just opened: the item in hand (the game marks it "E");
/// - an item was selected (its commands came on): the first command, but
///   not Discard (Enter twice must not throw the item away): with only
///   Discard on it stays on the items;
/// - the commands went off (done or cancelled): back to the item it was on.
fn inventory_focus<'a>(h: &Host, list: &[&'a Btn], opened: bool, last_item: Option<(f32, f32)>) -> Option<&'a Btn> {
    if opened {
        let items = inventory_items(list);
        return crate::player::equipped_grid_index(h).and_then(|i| items.get(i).copied()).or_else(|| top(list));
    }
    let first_cmd = INVENTORY.iter().filter(|e| e.2 != "BtnSel4").find_map(|e| list.iter().copied().find(|b| b.name == e.2));
    first_cmd.or_else(|| last_item.and_then(|p| nearest(&inventory_items(list), p))).or_else(|| top(list))
}

/// The inventory's actions bar: select, back, and its commands that are on.
fn inventory_acts(h: &Host, btns: &[Btn]) -> Vec<crate::actions::Act> {
    use crate::actions::Act;
    let mut acts = vec![Act::Select, Act::Back];
    let on = |name: &str| btns.iter().any(|b| b.name == name && b.root == INVENTORY_ROOT && b.enabled);
    if on("BtnSel1") {
        acts.push(if crate::player::selected_is_usable(h) { Act::Use } else { Act::Equip });
    }
    for (name, act) in [("BtnSel2", Act::Give), ("BtnSel3", Act::Combine), ("BtnSel4", Act::Discard)] {
        if on(name) {
            acts.push(act);
        }
    }
    acts
}

/// Menu / Esc in a match.
fn pause_everyone() {
    if crate::pause8::pause() == crate::pause8::Answer::Done {
        crate::split::sound(3);
    }
}

/// The keys while the match is paused for everyone (pauseui.rs): returns the
/// hints. The screen's change made every key and button held then stale.
///
/// "Quit game?" on the main menu (pauseui.rs `ask_quit`) too: there the main
/// menu's box stays where it was (it is back on it after Cancel), and F2 /
/// View and Start do nothing.
fn paused(s: &mut State, now: f64, dt: f32) -> Vec<crate::actions::Act> {
    use crate::pauseui;
    let quit = pauseui::quitting();
    if !quit {
        s.focus = None;
        s.screen_sig.clear();
        s.in_paged = false;
    }
    s.pause_held = true;
    s.wheel = 0;
    // An A that answers here is not the pointer's press on the screen under
    // it afterwards (a pointer press before, on the title, left `a_follow`
    // on: Enter on "Quit game?"'s Cancel also pressed Local Match).
    (s.a_follow, s.a_at) = (false, None);
    let fresh = |s: &State, p: &[Button], k: &[K]| {
        p.iter().any(|b| s.pad.contains(b) && !s.stale_pad.contains(b)) || k.iter().any(|k| s.keys.contains(k) && !s.stale_keys.contains(k))
    };
    let picture = fresh(s, &[], &[K::F2]) && !quit;
    let a = fresh(s, &[Button::A], &[K::Return, K::KpEnter, K::Space]);
    let backs: &[Button] = if quit { &[Button::B] } else { &[Button::B, Button::Start] };
    let b = fresh(s, backs, &[K::Escape, K::Backspace]) || s.right_mouse && !s.right_stale;
    let (picture, a, b) = (pressed(&mut s.controls_held, picture), pressed(&mut s.a_held, a), pressed(&mut s.b_held, b));
    let menu = pauseui::menu();
    if !menu {
        crate::controls::hide();
    }
    if crate::controls::visible() && menu {
        // The controls picture: any of them closes it, back on its entry.
        if picture || a || b {
            crate::controls::hide();
        }
        s.nav = dpad(s);
        return Vec::new();
    }
    if picture && menu {
        crate::controls::toggle();
        return Vec::new();
    }
    let (dx, dy) = dead_zone(s.rstick);
    if dx != 0.0 || dy != 0.0 {
        s.pointer.0 = (s.pointer.0 + dx * POINTER_SPEED * dt).clamp(0.0, 479.0);
        s.pointer.1 = (s.pointer.1 + dy * POINTER_SPEED * dt).clamp(0.0, 319.0);
        s.pointer_moved = true;
    }
    if s.pointer_moved && s.pointer_shown {
        pauseui::hover(s.pointer);
    }
    let nav = dpad(s);
    if nav.1 != 0 && (nav != s.nav || now >= s.nav_next) {
        s.nav_next = now + if nav != s.nav { NAV_DELAY } else { NAV_REPEAT };
        pauseui::step(nav.1);
    }
    s.nav = nav;
    if a {
        pauseui::choose();
    } else if b {
        pauseui::go_back();
    }
    pauseui::hints()
}

/// The keys while the Recomp settings page is up (settingspage.rs): returns
/// the bar. The box of the screen under it stays where it was, and what is
/// held when it closes does nothing there until it is let go.
fn settings_page(s: &mut State, dt: f32, focused: bool) -> Vec<crate::actions::Act> {
    let (dx, dy) = dead_zone(s.rstick);
    if dx != 0.0 || dy != 0.0 {
        s.pointer.0 = (s.pointer.0 + dx * POINTER_SPEED * dt).clamp(0.0, 479.0);
        s.pointer.1 = (s.pointer.1 + dy * POINTER_SPEED * dt).clamp(0.0, 319.0);
        s.pointer_moved = true;
    }
    let on = |p: Button, k: &[K]| s.pad.contains(&p) || k.iter().any(|k| s.keys.contains(k));
    let held = crate::settingspage::Held {
        dir: dpad(s),
        turn: on(Button::RightShoulder, &[K::E]) as i32 - on(Button::LeftShoulder, &[K::Q]) as i32,
        ok: on(Button::A, &[K::Return, K::KpEnter, K::Space]),
        back: on(Button::B, &[K::Escape, K::Backspace]) || s.right_mouse,
    };
    let pointer = (s.pointer_moved && s.pointer_shown).then_some(s.pointer);
    let acts = crate::settingspage::input(held, std::mem::take(&mut s.wheel), pointer, focused);
    (s.a_held, s.b_held, s.pause_held, s.controls_held, s.help_held, s.lb_held, s.rb_held) = (true, true, true, true, true, true, true);
    (s.a_follow, s.a_at, s.b_at) = (false, None, None);
    (s.nav, s.nav_next) = (held.dir, f64::INFINITY);
    s.focus = crate::settingspage::entry().or(s.focus);
    acts
}

/// `GM_CtrlLayout` (a static object) +0x8c: the player's input is on. The
/// match's `EnableInput(1)` event sets it at the start; it clears when time
/// runs out (MISSION OVER). It stays set in the pause dialog and inventory.
const INPUT_ON: u32 = 0x39550c + 0x8c;
pub fn input_on(h: &Host) -> bool {
    h.rd8(INPUT_ON) != 0
}

/// `GM_CtrlParam` (a static object) +0x1da: the match is paused (set by
/// `GM_CtrlParam::Pause(bool)`; the pause dialog sets it, the inventory doesn't).
const PAUSED: u32 = 0x392288 + 0x1da;

/// True during play in a match (not paused): gameplay or the inventory.
/// Seen with REVS_WATCH: on from the match start (frame ~1511), off in the
/// pause dialog and from MISSION OVER on; the inventory keeps it on. Quitting
/// from the pause dialog leaves INPUT_ON set, so the match screen's
/// scoreboard (the "Sub_lytScore1" layout; a little lower since UI stage 3) must be on screen too.
fn in_match(h: &Host) -> bool {
    h.rd8(INPUT_ON) != 0 && h.rd8(PAUSED) == 0 && lyt::roots().iter().any(|r| r.starts_with("Sub_lytScore"))
}

/// The match picture is up but takes no input: before "Mission start" and from
/// the end of the time (MISSION OVER) until it is gone. The pause dialog (the
/// game sets PAUSED) and a dialog over it (a lost session's "Communication
/// Error": OK, or Yes / No) are menus as usual.
fn match_over(h: &Host, btns: &[Btn]) -> bool {
    h.rd8(INPUT_ON) == 0
        && h.rd8(PAUSED) == 0
        && lyt::roots().iter().any(|r| r.starts_with("Sub_lytScore"))
        && !btns.iter().any(|b| matches!(b.name.as_str(), "BtnOK" | "BtnYes" | "BtnNo" | "SlBtnYes"))
}

/// The results (Total Results, Player Kills) and character select: page
/// arrows with OK under them. The selection box starts on OK there: on the
/// first arrow, A would go back a page.
fn paged(btns: &[Btn]) -> bool {
    let on = |n: &str| btns.iter().any(|b| b.name == n);
    on("BtnPrev") && on("BtnNext") && on("BtnOK") && !on("BtnNo")
}

/// The page arrow (or page number) `b` is, if it is one.
fn arrow(b: &Btn) -> Option<&'static str> {
    ["BtnPrev", "BtnNext", crate::results::PAGE].into_iter().find(|&n| b.name == n)
}

/// Where the selection box goes on a results page that opens: the arrow that
/// turned the page (`from`) if it can be pressed there too, else OK.
fn page_start<'a>(list: &[&'a Btn], from: Option<&str>) -> Option<&'a Btn> {
    let named = |n: &str| list.iter().copied().find(|b| b.name == n);
    from.and_then(named).or_else(|| named("BtnOK")).or_else(|| top(list))
}

/// On the results, A / Enter and Start do nothing for this long (seconds): a
/// press left over from the match must not skip them.
const RESULTS_HOLD: f64 = 1.0;

/// The back button on screen (it is not drawn, but B presses it).
/// Split-screen players 2-4 have none in the lobby: there it leaves player
/// 1's session (anywhere else it goes back as usual).
fn back_button(btns: &[Btn]) -> Option<&Btn> {
    if crate::split::child().is_some() && lobby_place(btns).is_some() {
        return None;
    }
    btns.iter().find(|b| b.name == "BtnBack" && b.enabled)
}

/// The lobby: a player's place buttons (`BtnName2P`, `BtnChara2P`...). Some:
/// the lobby (its own Cancel, `BtnCncl<n>P`, takes back a ready, if shown).
fn lobby_place(btns: &[Btn]) -> Option<Option<&Btn>> {
    let place = |n: &str| ["BtnName", "BtnChara"].iter().any(|p| n.strip_prefix(p).and_then(|r| r.strip_suffix('P')).is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit()));
    let cancel = |n: &str| n.strip_prefix("BtnCncl").is_some_and(|r| r.ends_with('P'));
    btns.iter().any(|b| place(&b.name) || b.enabled && cancel(&b.name)).then(|| btns.iter().find(|b| b.name.starts_with("BtnCncl") && b.enabled))
}

/// What B presses: the back button, else a dialog's Cancel (`BtnNo`), else
/// in the lobby a ready player's Cancel (players 2-4: not ready again).
fn b_target(btns: &[Btn]) -> Option<&Btn> {
    back_button(btns)
        .or_else(|| btns.iter().find(|b| b.name == "BtnNo" && b.enabled))
        .or_else(|| lobby_place(btns).flatten())
}

/// The main menu (Online Match / Local Match / Single Player), with no
/// dialog over it: there B asks "Quit game?" instead of going back to the
/// title screen.
fn main_menu(btns: &[Btn]) -> bool {
    let has = |n: &str| btns.iter().any(|b| b.name == n && b.enabled);
    has("BtnSingle") && has("BtnOffline") && !has("BtnNo")
}

/// The questions whose box starts on Cancel (`BtnNo`), the safe answer: "Quit
/// Training?", "Delete all saved data?" (the Profile's Reset Data) and "You will leave your current game session. Continue?" (Back in
/// the Local Match lobby; flow.rs knows its jump). The user's exception
/// (2026-12-17, 2026-12-19) to "the first option". `from_menu`: Training's setup or the main menu was on
/// screen a moment ago (it isn't drawn under its dialog).
fn safe_start<'a>(h: &Host, list: &[&'a Btn], from_menu: bool) -> Option<&'a Btn> {
    let no = list.iter().copied().find(|b| b.name == "BtnNo")?;
    (from_menu || crate::flow::asks_reset() || crate::flow::leave_question(h)).then_some(no)
}

/// Frames after Training's setup or the main menu was last seen in
/// which a dialog that opens is one of `safe_start`'s.
const DIALOG_FRAMES: u64 = 30;

/// A Help window is up (its "Auto Help Off" button, `BtnAH`).
fn help_window(btns: &[Btn]) -> bool {
    btns.iter().any(|b| b.name == "BtnAH" && b.enabled)
}

/// A Help window opening this long after the help button was pressed is the
/// one asked for (seconds).
const HELP_ASKED_FOR: f64 = 2.0;

/// The buttons the D-pad focus can land on.
/// The name screen's keyboard (`BtnChara1`..`26`, one letter each): a key's
/// touch area (58 x 94) reaches far above its picture (44 x 35), so the
/// selection box would sit across two rows and the D-pad would skip rows.
/// Such a key is taken as its picture, which is inside its touch area, so a
/// press at its middle still lands.
fn fit_keys(btns: &mut [Btn]) {
    for b in btns.iter_mut() {
        let key = b.name.strip_prefix("BtnChara").is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
        if !key || b.pics.len() != 1 {
            continue;
        }
        let p = b.pics[0].1;
        let inside = b.contains((p[0] + p[2] / 2.0, p[1] + p[3] / 2.0));
        if inside && p[2] > 0.0 && p[3] > 0.0 && p[3] < b.rect[3] {
            b.rect = p;
        }
    }
}

/// A button of the match's HUD (pause, the weapon icon that opens the
/// inventory, knife...). It can still be listed while a screen over the match
/// opens or the match picture goes: the selection box must not land on it.
fn hud(b: &Btn) -> bool {
    b.name == "BtnPause" || b.name.starts_with("ActBtn_") || b.root.starts_with("Sub_lytHealthBar")
}

fn focusable(btns: &[Btn], screen: Screen) -> Vec<&Btn> {
    btns.iter()
        .filter(|b| screen != Screen::Menu || !hud(b))
        .filter(|b| b.enabled && b.name != "BtnBack" && b.rect[2] > 0.0 && b.rect[3] > 0.0)
        .filter(|b| screen != Screen::Inventory || b.root == INVENTORY_ROOT)
        .collect()
}

/// The top button (then the leftmost): where the selection box starts. Not
/// the help button (top left since UI stage 3) unless it is the only one.
fn top<'a>(list: &[&'a Btn]) -> Option<&'a Btn> {
    let options: Vec<&Btn> = list.iter().copied().filter(|b| b.name != "BtnHelp").collect();
    let list = if options.is_empty() { list } else { &options[..] };
    list.iter().copied().min_by(|a, b| (a.rect[1], a.rect[0]).partial_cmp(&(b.rect[1], b.rect[0])).unwrap_or(std::cmp::Ordering::Equal))
}

/// Only "?" can be selected.
fn sig_only_help(list: &[&Btn]) -> bool {
    list.len() == 1 && list[0].name == "BtnHelp"
}

/// How long a screen may take to show its buttons (seconds).
const BUILD_UP: f64 = 1.5;

/// The selectable buttons' names, in order: changes when a screen opens.
fn signature(list: &[&Btn]) -> String {
    let mut names: Vec<&str> = list.iter().map(|b| b.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    names.join(",")
}

fn nearest<'a>(list: &[&'a Btn], p: (f32, f32)) -> Option<&'a Btn> {
    let d = |b: &Btn| {
        let (x, y) = b.centre();
        (x - p.0).powi(2) + (y - p.1).powi(2)
    };
    list.iter().copied().min_by(|a, b| d(a).total_cmp(&d(b)))
}

/// The button the focus is on: the one under it, else the nearest.
fn resolve<'a>(list: &[&'a Btn], focus: (f32, f32)) -> Option<&'a Btn> {
    list.iter().copied().find(|b| b.contains(focus)).or_else(|| nearest(list, focus))
}

fn named<'a>(list: &[&'a Btn], name: &str) -> Option<&'a Btn> {
    list.iter().copied().find(|b| b.name == name)
}

/// The next button from `cur` in direction (dx, dy): ahead of it, favouring
/// the ones nearly in line.
fn step<'a>(list: &[&'a Btn], cur: &Btn, dx: f32, dy: f32) -> Option<&'a Btn> {
    let (fx, fy) = cur.centre();
    list.iter()
        .copied()
        .filter_map(|b| {
            let (x, y) = b.centre();
            let (ex, ey) = (x - fx, y - fy);
            let ahead = ex * dx + ey * dy;
            (ahead > 4.0).then(|| (ahead + 2.0 * (ex * dy - ey * dx).abs(), b))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|e| e.1)
}

/// Slide-to-confirm: the knob slid across the bar.
pub(crate) fn slide(h: &mut Host, b: &Btn) {
    slide_with(h, b, STICK);
}

/// The same with finger `id` (the menus' walk has the mouse's: autonav.rs).
pub(crate) fn slide_with(h: &mut Host, b: &Btn, id: usize) {
    let y = b.rect[1] + b.rect[3] / 2.0;
    swipe_with(h, id, (b.rect[0] + 38.0, y), (b.rect[0] + b.rect[2] - 18.0, y));
}

/// A tap at `at` with the stick finger, unless it is busy: false then.
pub(crate) fn tap(h: &mut Host, at: (f32, f32)) -> bool {
    if touch::is_down(h, STICK) || h.touch.script.iter().any(|e| e.1 == STICK) {
        return false;
    }
    let f = h.gfx.as_ref().map_or(0, |g| g.frames);
    h.touch.script.extend([(f, STICK, 0, at.0, at.1), (f + 3, STICK, 3, at.0, at.1)]);
    h.touch.script.sort_by_key(|e| e.0);
    true
}

/// A scripted drag on the stick finger (one swipe), unless one is running.
pub(crate) fn swipe(h: &mut Host, from: (f32, f32), to: (f32, f32)) {
    swipe_with(h, STICK, from, to);
}

fn swipe_with(h: &mut Host, id: usize, from: (f32, f32), to: (f32, f32)) {
    if touch::is_down(h, id) || h.touch.script.iter().any(|e| e.1 == id) {
        return;
    }
    let f = h.gfx.as_ref().map_or(0, |g| g.frames);
    h.touch.script.push((f, id, 0, from.0, from.1));
    for k in 1..=4u64 {
        let t = k as f32 / 4.0;
        h.touch.script.push((f + k, id, 1, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    h.touch.script.push((f + 6, id, 3, to.0, to.1));
    h.touch.script.sort_by_key(|e| e.0);
}

/// The controller's button (an Xbox controller's name) at the left end of one
/// of the game's (inside it, so it reads as that button's).
fn badge_left(b: &Btn, name: &'static str) -> ((f32, f32), &'static str) {
    (((b.rect[0] + 14.0).clamp(10.0, 470.0), (b.rect[1] + b.rect[3] / 2.0).clamp(10.0, 310.0)), name)
}

/// The controller is gone: nothing it held stays held.
fn release_pad(s: &mut State) {
    s.pad.clear();
    s.stick = (0.0, 0.0);
    s.rstick = (0.0, 0.0);
    (s.lt, s.rt) = (0.0, 0.0);
}

fn lift_all(h: &mut Host, c: &mut Cpu) {
    for id in STICK..touch::FINGERS {
        if touch::is_down(h, id) {
            let pt = h.touch.fingers.get(id).map_or((0.0, 0.0), |f| f.loc);
            touch::finger(h, c, id, 3, pt);
        }
    }
}

/// Holds or lifts finger `id` at landscape point `at`.
fn hold(h: &mut Host, c: &mut Cpu, id: usize, down: bool, at: (f32, f32)) {
    match (down, touch::is_down(h, id)) {
        (true, false) => touch::finger_at(h, c, id, 0, at.0, at.1),
        (true, true) => touch::finger_at(h, c, id, 1, at.0, at.1),
        // A finger lifts where it is.
        (false, true) => {
            let pt = h.touch.fingers.get(id).map_or((0.0, 0.0), |f| f.loc);
            touch::finger(h, c, id, 3, pt);
        }
        (false, false) => {}
    }
}

/// The button is a selector: a value to step through (selector.rs).
fn is_selector(name: &str) -> bool {
    crate::matchscr::is_value(name) || colorui::is_bar(name) || alone_on_line(name)
}

/// A value alone on its line: left / right change it too.
fn alone_on_line(name: &str) -> bool {
    crate::ctlpage::is_value(name) || crate::setpages::is_value(name)
}

/// The selector at `at` that can be changed now.
fn selector_at(at: (f32, f32)) -> Option<&'static str> {
    crate::matchscr::value_at(at).or_else(|| colorui::value_at(at)).or_else(|| crate::ctlpage::value_at(at)).or_else(|| crate::setpages::value_at(at))
}

/// Steps it; `held`: not the first step of a held button (only values in order
/// go on then).
fn step_value(name: &str, d: i32, held: bool) {
    if crate::ctlpage::is_value(name) {
        crate::ctlpage::step(name, d);
    } else if crate::setpages::is_value(name) {
        crate::setpages::step(name, d);
    } else if colorui::is_bar(name) {
        if !held {
            colorui::step_bar(name, d);
        }
    } else {
        crate::matchscr::step_value(name, d, held);
    }
}

/// The game's own button that tells a picture has the button `name`.
fn game_button(name: &str) -> &str {
    if crate::ctlpage::is_value(name) {
        "Inc"
    } else if crate::setpages::is_value(name) {
        name
    } else if colorui::is_bar(name) || name == crate::results::PAGE {
        "BtnOK"
    } else if crate::howto::is_topic(name) {
        "BtnBack"
    } else if name == crate::settingspage::ENTRY {
        "BtnSel4"
    } else {
        crate::matchscr::game_button(name)
    }
}

/// Window events and scripted taps: called by the run loop on every pass.
pub fn pump(h: &mut Host, c: &mut Cpu, events: Vec<Input>) {
    let mut guard = STATE.lock().unwrap();
    let s = guard.get_or_insert_with(|| State { pointer: (240.0, 160.0), ..State::default() });
    let now = h.ui.now();
    s.pointer_moved = false;
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    // --sound-test's keys (soundtest.rs).
    let mut events = events;
    KEY_SCRIPT.lock().unwrap().retain(|&(f, k, down)| {
        let (x, y, click) = match k {
            Scripted::Click(x, y) => (x, y, true),
            Scripted::Move(x, y) => (x, y, false),
            Scripted::Drag(x, y) => {
                let due = script_due(f, frame);
                if let Some(g) = h.gfx.as_ref().filter(|_| due && down) {
                    let (px, py, w, ht) = g.window.picture();
                    events.push(Input::Mouse(1, px + x / 480.0 * w, py + y / 320.0 * ht));
                }
                return !due;
            }
            Scripted::MouseMove(x, y) => {
                let due = script_due(f, frame);
                if due {
                    events.push(Input::MouseDelta(x, y));
                }
                return !due;
            }
            _ => return true,
        };
        let due = script_due(f, frame);
        if let Some(g) = h.gfx.as_ref().filter(|_| due) {
            let (px, py, w, ht) = g.window.picture();
            let (wx, wy) = (px + x / 480.0 * w, py + y / 320.0 * ht);
            if click {
                events.push(Input::Mouse(if down { 0 } else { 3 }, wx, wy));
            } else if down {
                events.push(Input::Hover(wx, wy));
            }
        }
        !due
    });
    events.retain(|e| !matches!(e, Input::Key(k, true, _) if crate::soundtest::key(*k)));
    // The menus are walked behind the Match screen's kept picture (split.rs):
    // only Cancel does something.
    let busy = crate::split::busy();
    if busy && !s.walked && touch::is_down(h, touch::MOUSE) {
        // A click on OK started it. The walk presses with
        // the mouse's finger and the button's release is dropped below: the
        // finger goes up now, or the walk's first press would do nothing.
        let (x, y) = s.pointer;
        touch::finger_at(h, c, touch::MOUSE, 3, x, y);
    }
    s.walked = busy;
    if busy {
        events.retain(|e| {
            if matches!(e, Input::Key(K::Escape | K::Backspace, true, _) | Input::RightMouse(true)) {
                crate::split::cancel("key or right click");
            }
            matches!(e, Input::Kind(_) | Input::Hover(..) | Input::Focus(_) | Input::PadLost | Input::PadBack | Input::PadPlugged(_) | Input::Key(_, false, _) | Input::Pad(_, false))
        });
        s.keys.clear();
        s.pad.clear();
        (s.stick, s.left_mouse, s.right_mouse, s.wheel) = ((0.0, 0.0), false, false, 0);
    }
    let pads = h.gfx.as_ref().map_or(0, |g| g.window.pad_count());
    for e in events {
        // From a finger: a click like the mouse's, but it changes neither the
        // buttons shown nor who holds the controller.
        let (e, touched) = match e {
            Input::Touched(e) => (*e, true),
            e => (e, false),
        };
        match &e {
            Input::Key(k, true, _) => {
                INPUT_LOG.lock().unwrap().keys += 1;
                log_input(|| format!("key {} down, frame {frame}, {:?}", k.name(), s.screen));
            }
            Input::Pad(b, true) => {
                INPUT_LOG.lock().unwrap().buttons += 1;
                log_input(|| format!("controller {b:?} down, frame {frame}, {:?}", s.screen));
            }
            Input::Focus(on) => log_input(|| format!("window {} the keyboard focus, frame {frame}", if *on { "got" } else { "lost" })),
            _ => {}
        }
        // Moving the mouse in play doesn't change the scheme (a nudge of the
        // desk while a controller is used); its buttons, wheel and keys do.
        let play = s.screen == Some(Screen::Gameplay);
        let nudge = play && matches!(e, Input::Hover(..) | Input::Mouse(1, ..) | Input::MouseDelta(..));
        match &e {
            _ if nudge || touched => {}
            Input::Mouse(..) | Input::Hover(..) | Input::MouseDelta(..) | Input::RightMouse(_) | Input::Wheel(_) | Input::Key(..) => {
                notice::used(Scheme::Keyboard, now)
            }
            Input::Kind(k) => {
                println!("controller in use: {}", k.name());
                crate::pads::set_current(*k);
            }
            Input::Pad(..) | Input::Axis(..) => {
                if matches!(e, Input::Pad(..)) || crate::pads::uses(&e) {
                    notice::used(Scheme::held(), now);
                }
            }
            // (Another one may have taken the place: its buttons at once.)
            Input::PadBack => notice::used(Scheme::held(), now),
            Input::PadPlugged(_) | Input::PadLost | Input::Focus(_) | Input::Touched(_) => {}
        }
        // The menu pointer shows once the mouse moves or clicks, and goes at
        // the next key or controller press (or left stick tilt); the right
        // stick moves it, so it shows it too.
        match &e {
            _ if nudge && notice::scheme(pads) != Scheme::Keyboard => {}
            Input::Hover(..) | Input::Mouse(..) | Input::MouseDelta(..) | Input::RightMouse(true) => s.pointer_shown = true,
            Input::Key(_, true, _) | Input::Pad(_, true) => s.pointer_shown = false,
            Input::Axis(Axis::LeftX | Axis::LeftY, v) if (*v as f32 / 32767.0).abs() > NAV_TILT => s.pointer_shown = false,
            Input::Axis(Axis::RightX | Axis::RightY, v) if (*v as f32 / 32767.0).abs() > DEAD_ZONE => s.pointer_shown = true,
            _ => {}
        }
        // Split-screen player 1, whose controller is gone, goes on with the
        // keyboard and mouse.
        if !touched && matches!(e, Input::Key(_, true, _) | Input::Mouse(0, ..) | Input::RightMouse(true)) && crate::split::keyboard_takes_over() {
            notice::pad_back();
        }
        match e {
            // Mouse aim (aim.rs). The first move after the pointer was taken
            // is left out: it may be the way back to the window.
            Input::MouseDelta(x, y) => {
                if std::mem::take(&mut s.mouse_new) {
                } else if play && s.mouse_held && !s.unfocused && crate::quick::is_open() {
                    s.quick_mouse = (s.quick_mouse.0 + x, s.quick_mouse.1 + y);
                } else if play && s.mouse_held && !s.unfocused && notice::scheme(pads) == Scheme::Keyboard {
                    crate::aim::add(x, y);
                }
            }
            Input::Hover(x, y) => {
                if let Some(at) = touch::window_to_landscape(h, x, y) {
                    s.pointer = at;
                    s.pointer_moved = true;
                }
            }
            Input::PadPlugged(on) => {
                if !on {
                    s.pad_gone = true;
                    release_pad(s);
                    let left = h.gfx.as_ref().map_or(0, |g| g.window.pad_count());
                    notice::disconnected(left, now);
                }
            }
            Input::PadLost => {
                s.pad_gone = true;
                release_pad(s);
                notice::pad_lost();
            }
            Input::PadBack => notice::pad_back(),
            // In gameplay the left button fires (gameplay_actions); it touches
            // nothing.
            Input::Mouse(p, x, y) if s.screen == Some(Screen::Gameplay) => {
                s.left_mouse = p != 3;
                if let Some(at) = touch::window_to_landscape(h, x, y) {
                    s.pointer = at;
                }
            }
            // No input (MISSION OVER): a press does nothing, to its end.
            Input::Mouse(p, x, y) if s.screen == Some(Screen::Over) && p != 3 => {
                s.mouse_blocked |= p == 0;
                if let Some(at) = touch::window_to_landscape(h, x, y) {
                    s.pointer = at;
                }
            }
            Input::Mouse(p, x, y) => {
                if p == 3 {
                    // (It may have gone down in gameplay.)
                    s.left_mouse = false;
                }
                if let Some(at) = touch::window_to_landscape(h, x, y) {
                    s.pointer = at;
                    s.pointer_moved = true;
                }
                // Backtrack: a press on the hidden back button is ignored.
                if p == 0 {
                    let at = touch::window_to_landscape(h, x, y).unwrap_or((-1.0, -1.0));
                    let btns = lyt::buttons();
                    // (A selector can be over it: that press is its own.)
                    s.mouse_blocked = selector_at(at).is_none() && !crate::howto::up() && back_button(&btns).is_some_and(|b| b.contains(at));
                    if btns.iter().any(|b| b.name == "BtnHelp" && b.enabled && b.contains(at)) {
                        s.help_pressed_at = now;
                    }
                }
                if !s.mouse_blocked {
                    touch::mouse(h, c, p, x, y);
                }
                if p == 3 {
                    s.mouse_blocked = false;
                }
            }
            Input::Focus(_) | Input::Kind(_) | Input::Touched(_) => {}
            Input::RightMouse(d) => s.right_mouse = d,
            Input::Wheel(n) => s.wheel += n,
            Input::Key(k, true, _) => {
                s.keys.insert(k);
                if play {
                    s.tapped_keys.insert(k);
                }
            }
            Input::Key(k, false, _) => {
                s.keys.remove(&k);
            }
            Input::Pad(b, true) => {
                s.pad.insert(b);
                if play {
                    s.tapped_pad.insert(b);
                }
            }
            Input::Pad(b, false) => {
                s.pad.remove(&b);
            }
            Input::Axis(a, v) => {
                let f = (v as f32 / 32767.0).clamp(-1.0, 1.0);
                match a {
                    Axis::LeftX => s.stick.0 = f,
                    Axis::LeftY => s.stick.1 = f,
                    Axis::RightX => s.rstick.0 = f,
                    Axis::RightY => s.rstick.1 = f,
                    Axis::TriggerLeft => s.lt = f,
                    Axis::TriggerRight => s.rt = f,
                }
            }
        }
        if c.halt != 0 {
            return;
        }
    }
    touch::pump_script(h, c);
    if c.halt != 0 || h.gfx.is_none() {
        return;
    }
    {
        let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
        let mut ks = KEY_SCRIPT.lock().unwrap();
        while let Some(&(f, k, down)) = ks.first() {
            if !script_due(f, frame) {
                break;
            }
            ks.remove(0);
            if let (Scripted::Key(k), true) = (k, down) {
                if crate::soundtest::key(k) {
                    continue;
                }
                if busy {
                    if matches!(k, K::Escape | K::Backspace) {
                        crate::split::cancel("key or right click");
                    }
                    continue;
                }
            }
            if busy && down && !matches!(k, Scripted::FocusLost) {
                continue;
            }
            let pad = matches!(k, Scripted::Pad(_) | Scripted::Axis(..));
            notice::used(if pad { Scheme::held() } else { Scheme::Keyboard }, h.ui.now());
            if matches!((k, down), (Scripted::Key(_) | Scripted::MouseLeft | Scripted::MouseRight, true)) && crate::split::keyboard_takes_over() {
                notice::pad_back();
            }
            match (k, down) {
                (Scripted::Key(_) | Scripted::Pad(_), true) => s.pointer_shown = false,
                (Scripted::MouseRight, true) => s.pointer_shown = true,
                (Scripted::Axis(Axis::RightX | Axis::RightY, _), true) => s.pointer_shown = true,
                (Scripted::Axis(Axis::LeftX | Axis::LeftY, v), true) if v.abs() > NAV_TILT => s.pointer_shown = false,
                _ => {}
            }
            match (k, down) {
                (Scripted::Key(k), true) => {
                    s.keys.insert(k);
                }
                (Scripted::Key(k), false) => {
                    s.keys.remove(&k);
                }
                (Scripted::MouseLeft, d) => s.left_mouse = d,
                (Scripted::MouseRight, d) => s.right_mouse = d,
                (Scripted::Wheel(n), true) => s.wheel += n,
                (Scripted::Wheel(_), false) => {}
                (Scripted::FocusLost, d) => s.unfocused = d,
                (Scripted::Click(..) | Scripted::Move(..) | Scripted::Drag(..) | Scripted::MouseMove(..), _) => {} // (above, with the window's events)
                (Scripted::Pad(b), true) => {
                    s.pad.insert(b);
                }
                (Scripted::Pad(b), false) => {
                    s.pad.remove(&b);
                }
                (Scripted::Axis(a, v), d) => {
                    let v = if d { v } else { 0.0 };
                    match a {
                        Axis::LeftX => s.stick.0 = v,
                        Axis::LeftY => s.stick.1 = v,
                        Axis::RightX => s.rstick.0 = v,
                        Axis::RightY => s.rstick.1 = v,
                        Axis::TriggerLeft => s.lt = v,
                        Axis::TriggerRight => s.rt = v,
                    }
                }
            }
        }
    }
    let dt = if s.last == 0.0 { 0.0 } else { (now - s.last).clamp(0.0, 0.1) as f32 };
    s.last = now;

    let mut btns = lyt::buttons();
    fit_keys(&mut btns);
    // The pause for everyone: a menu of the port's over the match.
    if crate::pauseui::update(now) {
        if let Some(g) = h.gfx.as_mut() {
            g.window.quit = true;
        }
    }
    let covers = crate::pauseui::covers();
    // The port's settings, over that menu or over Options.
    let settings = crate::settingspage::update(h, now);
    if covers || settings {
        btns.clear();
    }
    let screen = if covers {
        Screen::Menu
    } else if !in_match(h) {
        if match_over(h, &btns) { Screen::Over } else { Screen::Menu }
    } else if btns.iter().any(|b| b.root == INVENTORY_ROOT) {
        Screen::Inventory
    } else {
        Screen::Gameplay
    };
    // The port's colour menus (lobby chips, character select's selectors).
    let port_ui = colorui::frame(h, &btns, screen == Screen::Menu);
    btns.extend(colorui::buttons());
    let inventory_opened = screen == Screen::Inventory && s.screen != Some(Screen::Inventory);
    {
        let State { keys, pad, stale_keys, stale_pad, .. } = &mut *s;
        stale_keys.retain(|k| keys.contains(k));
        stale_pad.retain(|b| pad.contains(b));
        s.right_stale &= s.right_mouse;
    }
    // Leaving the window during play pauses the match.
    let focused = h.gfx.as_ref().map_or(true, |g| g.window.focused()) && !s.unfocused;
    if s.had_focus && !focused {
        crate::pause8::focus_lost();
    }
    s.had_focus = focused;
    if crate::rows8::training_setup(h) {
        s.setup_frame = frame;
    }
    if main_menu(&btns) {
        s.main_frame = frame;
    }
    if matches!(screen, Screen::Gameplay | Screen::Inventory) {
        s.play_frame = frame;
    }
    if s.screen != Some(screen) {
        if s.screen.is_some() {
            lift_all(h, c);
        }
        s.stale_keys = s.keys.clone();
        s.stale_pad = s.pad.clone();
        s.right_stale = s.right_mouse;
        crate::crash::note(h, format!("screen: {screen:?}{}", if h.rd8(PAUSED) != 0 { " (paused)" } else { "" }));
        s.screen = Some(screen);
        s.a_at = None;
        s.b_at = None;
        // A and B need a fresh press on the new screen (Esc that opened the
        // pause dialog must not also cancel it).
        s.a_held = true;
        s.b_held = true;
        // A mouse moved during play isn't pointing at anything yet. Held
        // then, it comes back at the picture's centre (window.rs).
        s.pointer_moved = false;
        if s.mouse_held {
            s.pointer = (240.0, 160.0);
        }
    }
    if std::mem::replace(&mut s.was_paused, covers) && !covers {
        held_over(s);
    }
    // (Dying in a pause and the like: nothing marked is used.)
    if screen != Screen::Gameplay {
        crate::quick::drop_all();
        s.tapped_keys.clear();
        s.tapped_pad.clear();
        crate::leaderboard::drop_all();
    }
    let mut badges = Vec::new();
    let mut focus_rect = None;
    let mut box_on = Vec::new();
    // The actions bar (menus only).
    let mut acts = Vec::new();
    if screen == Screen::Gameplay {
        s.match_bar = MatchBar::default();
        leaderboard_key(h, s, now, focused);
        let quick = quick_inventory(s, now, focused);
        let (dx, dy) = direction(s, [K::W, K::A, K::S, K::D], crate::player::aiming());
        if dx == 0.0 && dy == 0.0 {
            hold(h, c, STICK, false, STICK_CENTRE);
        } else if !touch::is_down(h, STICK) {
            // The touch starts at the stick's centre; it moves next pass.
            hold(h, c, STICK, true, STICK_CENTRE);
        } else {
            let at = (STICK_CENTRE.0 + dx * STICK_RADIUS, STICK_CENTRE.1 + dy * STICK_RADIUS);
            hold(h, c, STICK, true, at);
        }
        for (i, bd) in GAMEPLAY.iter().enumerate() {
            let down = bind_down(s, bd);
            if i == 2 && crate::pause8::me().is_some() {
                // The port's pause, not the game's button (it has none in
                // split-screen).
                if pressed(&mut s.pause_held, down) {
                    pause_everyone();
                }
                continue;
            }
            hold(h, c, FIRST + i, down, bd.at);
        }
        // No badges on the HUD's touch buttons: the controls picture (F2)
        // and the prompts under the leaderboard and pause icons show the
        // buttons instead.
        if !quick {
            gameplay_actions(h, s);
        } else {
            let bits = flicks(s);
            if bits != 0 {
                crate::player::trigger(bits);
            }
        }
        // F2: the controls picture on / off (controls.rs).
        if pressed(&mut s.controls_held, s.keys.contains(&K::F2)) {
            crate::controls::toggle();
        }
        s.played = true;
        s.results_since = None;
        s.page_arrow = None;
    } else if screen == Screen::Over {
        crate::controls::hide();
        s.controls_held = true;
        s.focus = None;
        s.screen_sig.clear();
        s.in_paged = false;
        s.page_arrow = None;
        // Nothing pressed here counts on the screen after it.
        s.stale_keys = s.keys.clone();
        s.stale_pad = s.pad.clone();
        s.a_held = true;
        s.b_held = true;
        s.wheel = 0;
    } else if settings {
        acts = settings_page(s, dt, focused);
        focus_rect = crate::settingspage::focus();
    } else if covers {
        acts = paused(s, now, dt);
        focus_rect = crate::pauseui::focus().filter(|_| !crate::controls::visible());
    } else {
        crate::controls::hide();
        s.controls_held = true;
        // The inventory: Menu pauses (Esc closes it).
        let start = screen == Screen::Inventory && s.pad.contains(&Button::Start) && !s.stale_pad.contains(&Button::Start);
        if pressed(&mut s.pause_held, start) && crate::pause8::me().is_some() {
            pause_everyone();
        }
        // The pointer: the mouse (above) or the right stick. (The left stick
        // moves the selection box, as the D-pad: `dpad`.)
        let (dx, dy) = dead_zone(s.rstick);
        if dx != 0.0 || dy != 0.0 {
            s.pointer.0 = (s.pointer.0 + dx * POINTER_SPEED * dt).clamp(0.0, 479.0);
            s.pointer.1 = (s.pointer.1 + dy * POINTER_SPEED * dt).clamp(0.0, 319.0);
            s.pointer_moved = true;
        }
        // The selection box: on the top button when a screen opens; the
        // D-pad / arrows move it, and the pointer takes it to a button it
        // moves over.
        let list = focusable(&btns, screen);
        let sig = signature(&list);
        // OK first on the results and character select. Turning a page keeps
        // the box on its arrow: on character select the buttons stay, on the
        // results they go for the fade (`page_arrow`).
        let pages = screen == Screen::Menu && paged(&btns);
        let on_ok = || page_start(&list, None);
        // How to Play (howto.rs): its topics, one list; the page follows the box.
        let howto = crate::howto::up();
        let from_page = crate::langpage::came_from(list.iter().map(|b| b.name.as_str()));
        if howto && !crate::profile::up() {
            crate::langpage::back_to(crate::langpage::HOW_TO_PLAY);
        }
        let same_button = |f: Option<(f32, f32)>| f.and_then(|f| list.iter().copied().find(|b| b.contains(f)));
        let mut cur = if screen == Screen::Inventory && (inventory_opened || sig != s.screen_sig) {
            inventory_focus(h, &list, inventory_opened, s.inv_item)
        } else if sig != s.screen_sig {
            // The lobby opens on the map (`BtnSel`) and keeps the focus while
            // its buttons change (players joining, ready).
            match lobby_place(&btns) {
                None if pages && s.played => page_start(&list, s.page_arrow),
                None if pages && s.in_paged => same_button(s.focus).or_else(on_ok),
                None if pages => on_ok(),
                Some(_) if s.in_lobby => {
                    let named = |n: String| list.iter().copied().find(|b| b.name == n);
                    s.focus.and_then(|f| resolve(&list, f)).or_else(|| crate::matchscr::instead_name().and_then(named)).or_else(|| top(&list))
                }
                // The Match screen: where the box was when it left the screen.
                Some(_) if crate::matchscr::up() => crate::matchscr::start_name().and_then(|n| list.iter().copied().find(|b| b.name == n)).or_else(|| top(&list)),
                Some(_) => list.iter().copied().find(|b| b.name == "BtnSel").or_else(|| top(&list)),
                // A Help window the game opened by itself: no box at first,
                // so A closes it (as B does); a step puts the box on "Auto
                // Help Off". One asked for with the help button: as before.
                None if help_window(&btns) && now - s.help_pressed_at > HELP_ASKED_FOR => None,
                // The Language page: on the language in use.
                None if crate::langpage::up() => list.iter().copied().find(|b| Some(b.name.as_str()) == crate::langpage::marked_name()).or_else(|| top(&list)),
                None if from_page.is_some() => list.iter().copied().find(|b| Some(b.name.as_str()) == from_page),
                None if howto => named(&list, &crate::howto::start_name()),
                None if main_menu(&btns) && crate::flow::coins_last() => list.iter().copied().find(|b| b.name == "BtnSingle").or_else(|| top(&list)),
                None if main_menu(&btns) && crate::profile::came_back() => named(&list, "BtnReset").or_else(|| top(&list)),
                None => safe_start(h, &list, frame <= s.setup_frame.max(s.main_frame) + DIALOG_FRAMES).or_else(|| top(&list)),
            }
        } else {
            s.focus.and_then(|f| resolve(&list, f))
        };
        if sig != s.screen_sig {
            s.auto_help = help_window(&btns) && now - s.help_pressed_at > HELP_ASKED_FOR;
        }
        if !help_window(&btns) {
            s.auto_help = false;
        }
        if s.screen_sig != sig {
            s.screen_since = now;
        }
        s.screen_sig = sig;
        s.in_lobby = lobby_place(&btns).is_some();
        if pages != s.in_paged && (pages || !list.is_empty()) {
            s.in_paged = pages;
        }
        if s.in_lobby || main_menu(&btns) {
            s.played = false;
            s.results_since = None;
        }
        if pages && s.played {
            if s.results_since.is_none() {
                s.results_since = Some(now);
                if RESULTS_AT.compare_exchange(u64::MAX, frame, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed).is_ok() {
                    println!("input: the first results opened at frame {frame} (script times R..)");
                }
            }
        }
        // A results page fading into the next one (or the results closing):
        // nothing to press yet, and OK comes back under the finger.
        let turning = screen == Screen::Menu && list.is_empty() && s.results_since.is_some();
        if turning && s.pad.contains(&Button::Start) {
            s.stale_pad.insert(Button::Start);
        }
        let hold_ok = pages && s.results_since.is_some_and(|t| now < t + RESULTS_HOLD);
        if hold_ok && s.pad.contains(&Button::Start) {
            // (Until it is released, also after that second.)
            s.stale_pad.insert(Button::Start);
        }
        if s.pointer_moved {
            if let Some(b) = list.iter().copied().find(|b| b.contains(s.pointer)) {
                cur = Some(b);
            }
        }
        let nav = dpad(s);
        if nav != (0, 0) && (nav != s.nav || now >= s.nav_next) {
            s.nav_next = now + if nav != s.nav { NAV_DELAY } else { NAV_REPEAT };
            if let Some(from) = cur {
                let l = ((nav.0 * nav.0 + nav.1 * nav.1) as f32).sqrt();
                // (The Match screen and character select: fixed neighbours.)
                cur = if howto {
                    if nav.1 != 0 {
                        named(&list, &crate::howto::step(nav.1))
                    } else {
                        // (Held, it turns one page.)
                        if nav != s.nav {
                            crate::howto::turn(nav.0, By::Key);
                        }
                        // (Reset Data's button is on its page.)
                        named(&list, &crate::howto::start_name()).or(cur)
                    }
                } else if alone_on_line(&from.name) && nav.1 == 0 {
                    // Alone on its line: left / right change it.
                    if nav != s.nav {
                        selector::light(&from.name, nav.0, By::Key);
                    }
                    step_value(&from.name, nav.0, nav == s.nav);
                    cur
                } else if let Some(to) = (nav.0 == 0).then(|| crate::setpages::next_row(&list, from, nav.1 > 0)).flatten() {
                    Some(to)
                } else if crate::matchscr::up() {
                    crate::matchscr::step(&list, from, nav)
                } else if crate::results::shown() {
                    let (to, page) = crate::results::step(&list, from, nav);
                    if page != 0 && nav != s.nav {
                        crate::results::turn(h, page, By::Key);
                    }
                    to
                } else if let Some(to) = colorui::step_box(&list, from, nav) {
                    to
                } else {
                    step(&list, from, nav.0 as f32 / l, nav.1 as f32 / l)
                }
                .or(cur);
            } else {
                cur = top(&list);
            }
        }
        s.nav = nav;
        s.focus = cur.map(|b| b.centre());
        if !turning {
            s.page_arrow = cur.filter(|_| pages && s.played).and_then(arrow);
        }
        if let Some(b) = cur.filter(|b| b.name == "BtnIconItem") {
            s.inv_item = Some(b.centre());
        }
        // Only the help button yet: the screen is still building up, the box
        // waits for its first real option.
        if sig_only_help(&list) && now - s.screen_since < BUILD_UP {
            cur = None;
        }
        let mut focused = cur.cloned();
        // LB / RB (Q / E) on a lobby portrait: that player's colour, one per press.
        let portrait = focused.as_ref().filter(|b| crate::matchscr::colour_row(&b.name)).and_then(|b| colorui::portrait_slot(&b.name));
        // A selector has the focus (selector.rs).
        let value = focused.as_ref().map(|b| b.name.as_str()).filter(|n| is_selector(n)).map(str::to_string);
        let bar = value.is_some();
        // Screens whose LB / RB (and Q / E) turn pages: stage select,
        // character select with the box off its selectors, the results.
        let results = pages && s.results_since.is_some();
        let page_screen = crate::matchscr::stage_page() || results || pages && !bar && portrait.is_none();
        let lb = s.pad.contains(&Button::LeftShoulder) || s.keys.contains(&K::Q);
        let rb = s.pad.contains(&Button::RightShoulder) || s.keys.contains(&K::E);
        if let Some(slot) = portrait {
            if lb && !s.lb_held {
                colorui::lobby_step(slot, -1);
            }
            if rb && !s.rb_held {
                colorui::lobby_step(slot, 1);
            }
        }
        // LB / RB (Q / E) on a selector: the previous / next. Held, the
        // number of players and the aim speeds go on (and stop at their ends).
        if let Some(name) = value.as_ref().filter(|_| lb != rb) {
            let (first, d) = if lb { (!s.lb_held, -1) } else { (!s.rb_held, 1) };
            if first {
                selector::light(name, d, By::Key);
            }
            if first || now >= s.value_next {
                s.value_next = now + if first { NAV_DELAY } else { NAV_REPEAT };
                step_value(name, d, !first);
            }
        }
        // On the results they turn the page (below): its arrow shows it.
        if results && !turning && crate::results::shown() {
            for (_, d) in [(lb && !s.lb_held, -1), (rb && !s.rb_held, 1)].into_iter().filter(|e| e.0) {
                selector::light(crate::results::PAGE, d, By::Key);
            }
        }
        if howto && lb != rb && (lb && !s.lb_held || rb && !s.rb_held) {
            crate::howto::turn(if lb { -1 } else { 1 }, By::Key);
            if let Some(b) = named(&list, &crate::howto::start_name()) {
                s.focus = Some(b.centre());
                focused = Some(b.clone());
            }
        }
        if !lb && !rb && nav.0 == 0 {
            selector::lift(By::Key);
        }
        // The wheel over one (or with the box on it, the pointer hidden).
        let wheel = std::mem::take(&mut s.wheel);
        let on_page = if s.pointer_shown { crate::results::at_page(s.pointer) } else { focused.as_ref().is_some_and(|b| b.name == crate::results::PAGE) };
        if wheel != 0 && on_page && !turning {
            crate::results::turn(h, wheel.signum(), By::Wheel);
        }
        let under = if s.pointer_shown { selector_at(s.pointer).map(str::to_string) } else { value };
        if howto && wheel != 0 {
            if let Some(b) = crate::howto::wheel(wheel, s.pointer_shown.then_some(s.pointer)).and_then(|n| named(&list, &n)) {
                s.focus = Some(b.centre());
                focused = Some(b.clone());
            }
        } else if let Some(name) = under.filter(|_| wheel != 0) {
            selector::light(&name, wheel.signum(), By::Wheel);
            step_value(&name, wheel.signum(), false);
        }
        if let Some(b) = &focused {
            crate::matchscr::at(&b.name);
            crate::howto::at(&b.name);
        }
        s.lb_held = lb;
        s.rb_held = rb;

        // A / Enter / Space: the focused button, else at the pointer.
        let a = s.pad.contains(&Button::A) || [K::Return, K::KpEnter, K::Space].iter().any(|k| s.keys.contains(k));
        if a && !s.a_held && !hold_ok && !turning {
            s.a_follow = false;
            s.a_at = None;
            match &focused {
                Some(_) if howto && crate::profile::up() => {
                    if crate::profile::enter() {
                        s.a_at = back_button(&btns).map(|b| b.centre());
                    }
                    if let Some(b) = named(&list, &crate::howto::start_name()) {
                        s.focus = Some(b.centre());
                        focused = Some(b.clone());
                    }
                }
                Some(_) if howto => crate::howto::turn(1, By::Wheel),
                Some(b) if b.kind == Kind::Slider => slide(h, b),
                Some(b) if crate::setpages::is_value(&b.name) => crate::setpages::step(&b.name, 0),
                Some(b) if b.name == crate::settingspage::ENTRY => crate::settingspage::open(crate::settingspage::Place::Options),
                Some(b) => {
                    if b.name == "BtnHelp" {
                        s.help_pressed_at = now;
                    }
                    s.a_at = Some(b.centre());
                }
                // The game's own Help window, no box yet: A closes it.
                None if s.auto_help => s.a_at = back_button(&btns).map(|b| b.centre()),
                None => {
                    // Backtrack: the pointer can't press the hidden back button.
                    if !back_button(&btns).is_some_and(|b| b.contains(s.pointer)) {
                        s.a_at = Some(s.pointer);
                        s.a_follow = true;
                    }
                }
            }
        }
        if !a {
            s.a_at = None;
        } else if s.a_follow {
            s.a_at = Some(s.pointer);
        }
        s.a_held = a;
        hold(h, c, FIRST, s.a_at.is_some(), s.a_at.unwrap_or(s.pointer));

        // B / Esc / Backspace: the back button, or a dialog's Cancel. In the
        // inventory also Y / Tab, the buttons that opened it (not while still
        // held from opening it).
        let closes = screen == Screen::Inventory
            && ((s.pad.contains(&Button::Y) && !s.stale_pad.contains(&Button::Y)) || (s.keys.contains(&K::Tab) && !s.stale_keys.contains(&K::Tab)));
        // The right mouse button goes back too, except on the main menu
        // (where B / Esc ask "Quit game?") and not while still held from the
        // screen before (aiming in the match, the results after it).
        let right = s.right_mouse && !s.right_stale && !main_menu(&btns);
        let bk = s.pad.contains(&Button::B) || s.keys.contains(&K::Escape) || s.keys.contains(&K::Backspace) || closes || right;
        if bk && !s.b_held && crate::matchscr::help_open() {
            crate::matchscr::close_help();
        } else if bk && !s.b_held && crate::langpage::up() {
            crate::langpage::back();
        } else if bk && !s.b_held {
            s.b_at = b_target(&btns).map(|b| b.centre());
            // The main menu: "Quit game?" (pauseui.rs), never closed at
            // once. A split-screen child passes it on its walk: nothing.
            if main_menu(&btns) {
                s.b_at = None;
                if crate::split::child().is_some() {
                    println!("B on the main menu: nothing (a split-screen child)");
                } else {
                    crate::pauseui::ask_quit();
                }
            }
        }
        if !bk {
            s.b_at = None;
        }
        s.b_held = bk;
        hold(h, c, FIRST + 1, s.b_at.is_some(), s.b_at.unwrap_or((0.0, 0.0)));
        // (The hidden back button gets no badge: the actions bar shows B.)
        if let Some(b) = b_target(&btns).filter(|b| b.name != "BtnBack" && !crate::matchscr::lobby()) {
            badges.push(badge_left(b, "B"));
        }

        // Select (View) / F2: the help button, while held.
        let help = s.pad.contains(&Button::Back) || s.keys.contains(&K::F2);
        let help_at = btns.iter().find(|b| b.name == "BtnHelp" && b.enabled).map(|b| b.centre());
        // (On the Match screen the port's page, not the game's.)
        let port_help = help && !s.help_held && crate::matchscr::help_key(now);
        if help && !s.help_held && help_at.is_some() && !port_help {
            s.help_pressed_at = now;
        }
        let game_help = help && help_at.is_some() && !crate::matchscr::up();
        hold(h, c, HELP, game_help, help_at.unwrap_or((0.0, 0.0)));
        s.help_held = help;

        if screen == Screen::Menu {
            use crate::actions::Act;
            if s.auto_help && focused.is_none() {
                acts.push(Act::Close);
            } else if howto {
                if crate::profile::up() && crate::profile::selects() {
                    acts.push(Act::Select);
                } else if crate::howto::has_pages() {
                    acts.push(Act::Page);
                }
            } else if bar {
                acts.push(Act::Change);
            } else if !list.is_empty() {
                acts.push(Act::Select);
            }
            if crate::matchscr::help_open() {
                acts.push(Act::Back);
            } else if main_menu(&btns) {
                acts.push(Act::Quit);
            } else if crate::langpage::up() {
                if !list.is_empty() {
                    acts.push(Act::Back);
                }
            } else if let Some(b) = b_target(&btns) {
                acts.push(if b.name.starts_with("BtnCncl") { Act::Cancel } else { Act::Back });
            }
            // (Stage select: no Help in the bar, as in the approved mock;
            // F2 / View still open Coin Shoot's.)
            if (help_at.is_some() || crate::matchscr::has_help()) && !crate::matchscr::stage_page() {
                acts.push(Act::Help);
            }
            // (The Language page: no OK in the bar, as in the approved picture;
            // Start still presses it.)
            if btns.iter().any(|b| b.name == "BtnOK" && b.enabled) && !crate::langpage::up() {
                acts.push(Act::Ok);
            }
            if portrait.is_some() && colorui::in_lobby() {
                acts.insert(1, Act::Colour);
            } else if results {
                // The results: Select and Page only (with Help and OK too
                // the bar reached OK; F2 / View and Start still work).
                acts.retain(|a| matches!(a, Act::Select | Act::Close));
                acts.push(Act::Page);
            } else if page_screen {
                acts.push(Act::Page);
            }
        }

        if screen == Screen::Inventory {
            acts = inventory_acts(h, &btns);
            for (i, &(pad, key, name, label)) in INVENTORY.iter().enumerate() {
                let target = btns.iter().find(|b| b.name == name && b.root == INVENTORY_ROOT);
                let down = pad.map_or(s.rt > 0.5, |p| s.pad.contains(&p)) || s.keys.contains(&key);
                let at = target.filter(|b| b.enabled).map(|b| b.centre());
                hold(h, c, FIRST + 2 + i, down && at.is_some(), at.unwrap_or((0.0, 0.0)));
                if let Some(b) = target {
                    badges.push(badge_left(b, label));
                }
            }
        } else {
            // Start presses OK where it is (the actions bar may have moved it up).
            let ok = btns.iter().find(|b| b.name == "BtnOK" && b.enabled).map(|b| b.centre());
            let bumper = |bd: &Bind| bd.pad.iter().any(|p| matches!(p, Button::LeftShoulder | Button::RightShoulder));
            // Stage select, character select (box not on a selector) and
            // the results: Q / E turn the pages, as LB / RB do.
            let page_key = |bd: &Bind| {
                page_screen
                    && (bd.pad.contains(&Button::LeftShoulder) && s.keys.contains(&K::Q) || bd.pad.contains(&Button::RightShoulder) && s.keys.contains(&K::E))
            };
            for (i, bd) in MENU.iter().enumerate() {
                // On a lobby portrait LB / RB are the colour, not their touch points.
                let down = (bind_down(s, bd) || page_key(bd)) && !((portrait.is_some() || bar || crate::matchscr::up()) && bumper(bd));
                let at = if i == 0 { ok.unwrap_or(bd.at) } else { bd.at };
                hold(h, c, FIRST + 2 + i, down, at);
            }
            // X: one swipe per press.
            let x = s.pad.contains(&Button::X) || s.keys.contains(&K::X);
            if x && !s.swipe_held {
                swipe(h, SWIPE.0, SWIPE.1);
            }
            s.swipe_held = x;
        }
        if let Some(b) = &focused {
            focus_rect = Some(b.rect);
            box_on = lyt::button_at(game_button(&b.name));
        }
        // The Match screen fades with the game's list: the box and the
        // actions bar go and come with it, as they were.
        if let Some(r) = crate::matchscr::held_box() {
            (focus_rect, box_on) = (Some(r), Vec::new());
        }
        if crate::matchscr::lobby() && !crate::matchscr::help_open() {
            let fading = crate::matchscr::fading().is_some();
            s.match_bar.step(h.ui.steps, fading, crate::matchscr::host(), crate::matchscr::ok_live(), &mut acts);
        }
        if main_menu(&btns) {
            s.match_bar = MatchBar::default();
        }
    }

    let pads = h.gfx.as_ref().map_or(0, |g| g.window.pad_count());
    // The overlay: while the controller is in use. REVS_OVERLAY=1 shows it
    // anyway (for test screenshots). Never over the controls picture.
    let show_badges = (notice::scheme(pads) != Scheme::Keyboard || std::env::var_os("REVS_OVERLAY").is_some())
        && !crate::controls::visible();
    let play = screen == Screen::Gameplay;
    let menu = matches!(screen, Screen::Inventory | Screen::Menu);
    // The pointer: only after the mouse moved (or the right stick), until
    // the next key or controller press.
    let shown = menu.then_some(s.pointer).filter(|_| s.pointer_shown && (!covers || crate::pauseui::menu()));
    // The quick inventory opened with Space: the same one, on the list.
    let list = crate::quick::cursor().filter(|_| play);
    let shown = shown.or(list);
    let mut port_ui = port_ui;
    // Online Match is greyed (lyt.rs makes it unpressable): dimmed here.
    if let Some(b) = btns.iter().find(|b| b.name == "BtnOnline") {
        let r = b.rect;
        port_ui.insert(0, Ui::Rect([r[0], r[1] + 6.0, r[2], r[3] - 12.0], [0.04, 0.05, 0.06, 0.62]));
    }
    let notice_at = port_ui.len();
    // (The settings page leaves only the top edge free.)
    let place_shown = play || covers && !crate::pause8::leaving() && !crate::settingspage::up();
    port_ui.extend(notice::frame(now, pads, place_shown));
    let notice = notice_at..port_ui.len();
    let scheme = notice::scheme(pads);
    // Your place and gameplay's icons; made for the inventory too, ready for
    // the picture it is gone from (gfx.rs `Overlay`).
    if play {
        s.pause_shown = btns.iter().any(|b| b.name == "BtnPause" && b.enabled);
    }
    let icon_at = port_ui.len();
    let split = crate::pause8::me().is_some() && !crate::pause8::alone();
    let icons = play || screen == Screen::Inventory || covers && !crate::pause8::leaving();
    let (place, board) = if icons || screen == Screen::Over { crate::leaderboard::ui(h, c, now, play) } else { Default::default() };
    port_ui.extend(place);
    if icons {
        if split {
            port_ui.push(crate::pauseui::disc());
        }
        port_ui.extend(crate::controls::icons(scheme, s.pause_shown || split, crate::leaderboard::here(h)));
        // The quick inventory, or its key: with those.
        let part = crate::split::child_size().map(|(w, h)| crate::window::fit(w, h).3);
        let height = part.or_else(|| h.gfx.as_ref().map(|g| g.window.picture().3)).unwrap_or(320.0);
        port_ui.extend(crate::quick::ui(now, scheme, height / 320.0));
    }
    port_ui.extend(board);
    let play_parts = icon_at..port_ui.len();
    port_ui.extend(crate::pauseui::ui());
    port_ui.extend(crate::settingspage::ui());
    port_ui.extend(crate::controls::frame(now, scheme));
    port_ui.extend(crate::matchscr::help_ui(now, scheme.kind()));
    let bar_at = port_ui.len();
    if show_badges {
        for (at, name) in badges {
            crate::actions::badge(&mut port_ui, name, at, scheme.kind());
        }
    }
    port_ui.extend(crate::actions::frame(scheme, &acts));
    let mut overlay = crate::gfx::Overlay {
        root: (screen == Screen::Inventory).then_some(INVENTORY_ROOT),
        box_on,
        fades: crate::matchscr::fading().is_some(),
        over_match: lyt::roots().iter().any(|r| r.starts_with(crate::gfx::SCOREBOARD)),
        bar: bar_at..port_ui.len(),
        play: [play_parts, 0..0],
        notice: notice.clone(),
        play_pointer: list.is_some(),
    };
    // The lobby: buttons are kept clear of the bar with Color on it too, so
    // a guest's OK sits where it goes once Color shows (on their portrait)
    // from the start, instead of jumping up then.
    let mut clear = acts.clone();
    let lobby = btns.iter().any(|b| b.name.starts_with("BtnChara") || b.name.starts_with("BtnName"));
    if menu && lobby && !clear.contains(&crate::actions::Act::Colour) {
        clear.push(crate::actions::Act::Colour);
    }
    lyt::keep_clear(crate::actions::rect(scheme, &clear));
    // Interact: E / A next to the game's event icon under the message window (not over the controls picture or the leaderboard).
    if let Some(r) = lyt::event_icon().filter(|_| play && !crate::controls::visible() && !crate::leaderboard::is_open()) {
        let c = (r[0] + r[2] + lyt::ICON_KEY_GAP + lyt::ICON_KEY / 2.0, r[1] + r[3] / 2.0);
        let at = port_ui.len();
        port_ui.extend(crate::actions::prompt(scheme, "E", "A", c, lyt::ICON_KEY));
        overlay.play[1] = at..port_ui.len();
    }
    if let Some(g) = h.gfx.as_mut() {
        // Play: the pointer is hidden and held at the window's centre, for the
        // mouse aim (split-screen:
        // only while player 1 has the mouse; a controller player's pointer
        // may be needed elsewhere). Menus draw their own; without the focus
        // it is the system's again.
        let focused = g.window.focused() && !s.unfocused;
        let hold = play && focused && crate::split::keyboard_plays(g.window.pad_count());
        s.mouse_new |= hold && !s.mouse_held;
        s.mouse_held = hold;
        if !hold {
            crate::aim::clear();
        }
        let why = if !focused { "no focus".to_string() } else { format!("{screen:?}") };
        g.window.hold_pointer(hold, &why);
        g.window.show_cursor(play && !focused);
    }
    // The joining on the Match screen: its hint, a late joiner's message.
    port_ui.extend(crate::split::screen(&btns, now));
    let kept = crate::split::busy();
    // The old Single Player page being skipped (flow.rs): nothing of ours.
    let blank = crate::flow::skipping();
    if blank {
        port_ui.clear();
        overlay = crate::gfx::Overlay::default();
    }
    let shown = shown.filter(|_| !kept);
    if kept {
        let out = crate::split::going_out();
        port_ui = crate::matchscr::kept_ui(out);
        if out {
            port_ui.extend(crate::actions::frame(scheme, &[crate::actions::Act::Cancel]));
        }
        overlay = crate::gfx::Overlay::default();
    }
    // From OK to the match (loadscr.rs): only the notice.
    let page = crate::loadscr::on() && !kept && !blank;
    if page {
        port_ui = port_ui.drain(notice).collect();
        overlay = crate::gfx::Overlay::default();
    }
    port_ui.extend(crate::soundtest::ui());
    if let Some(g) = h.gfx.as_mut() {
        g.pointer = shown;
        g.kept = kept;
        g.focus = focus_rect.filter(|_| !kept && !blank && !page);
        g.ui = port_ui;
        g.overlay = overlay;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_through_the_pause_does_nothing_until_released() {
        let mut s = State::default();
        (s.lt, s.rt) = (1.0, 1.0);
        s.pad.insert(Button::DPadLeft);
        held_over(&mut s);
        let fires = |s: &mut State| {
            s.fire_stale &= fire_down(s);
            let fire = fire_down(s) && !s.fire_stale;
            pressed(&mut s.fire_held, fire)
        };
        let (lt, left) = (s.lt > 0.5, flicks_down(&s)[2]);
        assert!(!fires(&mut s) && !pressed(&mut s.lt_held, lt) && !pressed(&mut s.flick_held[2], left));
        // Released, pressed again: they count.
        (s.lt, s.rt) = (0.0, 0.0);
        s.pad.clear();
        let left = flicks_down(&s)[2];
        assert!(!fires(&mut s) && !pressed(&mut s.lt_held, false) && !pressed(&mut s.flick_held[2], left));
        s.rt = 1.0;
        assert!(fires(&mut s) && !fires(&mut s) && pressed(&mut s.lt_held, true) && pressed(&mut s.flick_held[2], true));
    }

    #[test]
    fn the_match_bar_while_it_fades() {
        use crate::actions::Act::{Back, Help, Ok, Select};
        let mut b = MatchBar::default();
        let mut at = |now, fading, ok, acts: &[crate::actions::Act]| {
            let mut a = acts.to_vec();
            b.step(now, fading, true, ok, &mut a);
            a
        };
        // First opening: whole from the start.
        assert_eq!(at(100, true, false, &[]), [Select, Back, Help]);
        assert_eq!(at(104, false, false, &[Select, Help]), [Select, Back, Help]);
        assert_eq!(at(106, false, true, &[Select, Back, Help, Ok]), [Select, Back, Help, Ok]);
        // Out, the question, in again without OK.
        assert_eq!(at(107, true, true, &[]), [Select, Back, Help, Ok]);
        assert_eq!(at(300, true, false, &[]), [Select, Back, Help]);
        assert_eq!(at(308, false, false, &[Select, Help]), [Select, Back, Help]);
        // Back off for longer: not shown.
        assert_eq!(at(309, false, false, &[Select, Help]), [Select, Help]);
    }

    #[test]
    fn results_pages_keep_the_arrow() {
        let b = |name: &str, enabled: bool, rect| Btn { name: name.into(), root: String::new(), kind: Kind::Button, enabled, rect, pics: Vec::new() };
        let page = |next: bool| {
            vec![
                b("BtnHelp", true, [7.0, 40.0, 64.0, 64.0]),
                b("BtnPrev", true, [7.0, 179.0, 64.0, 64.0]),
                b("BtnNext", next, [409.0, 179.0, 64.0, 64.0]),
                b("BtnOK", true, [160.0, 280.0, 160.0, 44.0]),
            ]
        };
        let start = |btns: &[Btn], from| page_start(&focusable(btns, Screen::Menu), from).map(|b| b.name.clone()).unwrap();
        assert_eq!(start(&page(true), None), "BtnOK");
        assert_eq!(start(&page(true), Some("BtnNext")), "BtnNext");
        assert_eq!(start(&page(true), Some("BtnPrev")), "BtnPrev");
        // No such arrow to press on the new page: OK.
        assert_eq!(start(&page(false), Some("BtnNext")), "BtnOK");
        let all = page(true);
        assert_eq!(all.iter().filter_map(arrow).collect::<Vec<_>>(), ["BtnPrev", "BtnNext"]);
    }

    #[test]
    fn left_stick_moves_the_box() {
        assert_eq!(stick_dir((0.0, 0.0)), (0, 0));
        assert_eq!(stick_dir((0.3, 0.2)), (0, 0));
        assert_eq!(stick_dir((0.9, 0.1)), (1, 0));
        assert_eq!(stick_dir((-0.2, -0.95)), (0, -1));
        assert_eq!(stick_dir((0.7, 0.7)), (1, 1));
        // Pressing the D-pad wins over the stick.
        let mut s = State { stick: (0.0, 1.0), ..State::default() };
        assert_eq!(dpad(&s), (0, 1));
        s.pad.insert(Button::DPadUp);
        assert_eq!(dpad(&s), (0, -1));
    }

    #[test]
    fn script_times() {
        assert_eq!(script_time("120"), Some(120));
        assert!(script_due(120, 120) && !script_due(120, 119));
        // (No results yet.)
        assert!(!script_due(script_time("R0").unwrap(), 1_000_000));
        assert_eq!(script_time("x"), None);
    }
}
