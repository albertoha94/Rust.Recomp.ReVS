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
//!   quick-heal; F1 / View show the controls picture (controls.rs).
//! - inventory (in a match, the inventory layout `Sub_lytAC` on screen):
//!   D-pad / arrows / W A S D move a focus rectangle over its buttons, A /
//!   Enter / Space press the focused one, Y / RB / X / LB (1-4) press Equip /
//!   Give / Combine / Discard, B / Esc / Backspace close it.
//! - menus (everything else, the pause dialog included): the selection box
//!   is always on one of the game's own buttons on screen (lyt.rs), the top
//!   one when a screen opens; D-pad / arrows / W A S D move it. The pointer is always
//!   shown: the mouse or either stick moves it, and over a button it takes
//!   the selection box there. A / Enter / Space press the selected button (on a
//!   slide-to-confirm bar A slides it); B / Esc / Backspace press the back
//!   button (or the dialog's Cancel); on the main menu they close the game;
//!   Select (View) / F1 press the help button ("?"); other buttons touch
//!   fixed menu points.
//!
//! The back button is not drawn (Backtrack, lyt.rs) and the mouse can't press
//! it: only B does. The mouse stays finger 0 everywhere. Switching layout
//! lifts every finger.
//!
//! Overlay: while the controller is the control scheme in use (notice.rs),
//! badges show which pad button touches where in menus and the inventory
//! (none in gameplay: the controls picture shows the buttons).

use crate::colorui;
use crate::gfx::{Badge, Ui};
use crate::lyt::{self, Btn, Kind};
use crate::notice::{self, Scheme};
use crate::touch;
use crate::window::Input;
use crate::{Cpu, Host};
use sdl2::controller::{Axis, Button};
use sdl2::keyboard::Scancode as K;
use std::collections::HashSet;
use std::sync::Mutex;

/// Finger of the virtual stick (gameplay) and of the swipe (menus).
const STICK: usize = 2;
/// Fingers of the buttons: FIRST + index in the layout's table.
const FIRST: usize = 3;
/// Finger of the help button (Select / F1), after the menu table's.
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
    b(&[Button::Y], &[K::Num1], 39.0, 141.0),
    b(&[Button::LeftShoulder], &[K::Num2], 39.0, 211.0),
    Bind { pad: &[], trigger: Some(Axis::TriggerLeft), keys: &[K::Num3], at: (441.0, 141.0) },
    b(&[Button::RightShoulder], &[K::Num4], 441.0, 211.0),
    Bind { pad: &[], trigger: Some(Axis::TriggerRight), keys: &[K::Num5], at: (441.0, 281.0) },
];

/// Menu swipe on X (touchHLE `--menu-button-to-swipe=X,147,228,353,228`).
const SWIPE: ((f32, f32), (f32, f32)) = ((147.0, 228.0), (353.0, 228.0));

/// Inventory buttons: pad button (None: RT), key, the game's button, badge
/// label (their actions bar entries: `inventory_acts`). Y closes the
/// inventory (the button that opened it), so Equip is on RT.
const INVENTORY: [(Option<Button>, K, &str, &str); 4] = [
    (None, K::Num1, "BtnSel1", "RT"),                        // Equip / Use
    (Some(Button::RightShoulder), K::Num2, "BtnSel2", "RB"), // Give
    (Some(Button::X), K::Num3, "BtnSel3", "X"),              // Combine
    (Some(Button::LeftShoulder), K::Num4, "BtnSel4", "LB"),  // Discard
];
/// The inventory's root layout (the attache case).
const INVENTORY_ROOT: &str = "Sub_lytAC";
/// D-pad focus: first repeat after this long held, then every NAV_REPEAT s.
const NAV_DELAY: f64 = 0.4;
const NAV_REPEAT: f64 = 0.15;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Gameplay,
    Inventory,
    Menu,
}

#[derive(Default)]
struct State {
    keys: HashSet<K>,
    pad: HashSet<Button>,
    /// Left and right sticks, -1..1 (y down), and triggers 0..1.
    stick: (f32, f32),
    rstick: (f32, f32),
    lt: f32,
    rt: f32,
    right_mouse: bool,
    /// The left mouse button, in gameplay (fire; it touches nothing there).
    left_mouse: bool,
    /// The left button went down on the help icon (until it is up).
    help_click: bool,
    /// Gameplay gestures down last pass (forward, back, left, right).
    flick_held: [bool; 4],
    /// Gameplay actions down last pass: aim toggle, LT, fire, interact, reload.
    aim_held: bool,
    lt_held: bool,
    fire_held: bool,
    event_held: bool,
    reload_held: bool,
    /// F1 / View down last pass in gameplay (the controls picture).
    controls_held: bool,
    /// The inventory item the selection box was last on (its centre).
    inv_item: Option<(f32, f32)>,
    /// LB / RB down last pass (weapon swap).
    swap_held: [bool; 2],
    /// Q / X down last pass (quick heal).
    heal_held: bool,
    /// Keys and buttons already down when the layout changed: they press
    /// nothing until released (Esc or B that closed the inventory must not
    /// also pause or reopen it).
    stale_keys: HashSet<K>,
    stale_pad: HashSet<Button>,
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
    /// Whether the system cursor is shown (in gameplay; menus draw their own).
    cursor: Option<bool>,
    /// Select / F1 down last pass (help).
    help_held: bool,
    /// D-pad direction last pass and when it repeats.
    nav: (i32, i32),
    nav_next: f64,
    /// A / B down last pass, and where their finger is held (None: nowhere).
    a_held: bool,
    a_at: Option<(f32, f32)>,
    /// A's finger follows the pointer (it was pressed at the pointer).
    a_follow: bool,
    b_held: bool,
    b_at: Option<(f32, f32)>,
    /// The mouse press started on the hidden back button: ignored to the end.
    mouse_blocked: bool,
    last: f64,
    /// X was down on the last pass (a swipe starts on the press).
    swipe_held: bool,
    /// LB / Q and RB / E down last pass (lobby colours).
    lb_held: bool,
    rb_held: bool,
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
}

/// Scripted keys (`--key=F1-F2:NAME`): (frame, key, down), in frame order.
static KEY_SCRIPT: Mutex<Vec<(u64, Scripted, bool)>> = Mutex::new(Vec::new());

/// Parses `--key=F1-F2:NAME` (SDL key names: W, Space, Return, Left Shift,
/// Escape, Up, ...; or Mouse Left / Mouse Right): the key is held from
/// presented frame F1 to F2. A scripted left button is the gameplay one only
/// (it touches nothing). Wheel Up / Wheel Down turn the wheel one notch at F1.
/// Controller (SDL names): `Pad:a`, `Pad:leftshoulder`, `Pad:dpup`, ...;
/// `Axis:leftx=0.9`, `Axis:lefttrigger=1` (held at that value).
pub fn parse_keys(args: &[String]) {
    let mut v = Vec::new();
    for a in args {
        let Some(r) = a.strip_prefix("--key=") else { continue };
        let Some((frames, name)) = r.split_once(':') else { continue };
        let Some((f1, f2)) = frames.split_once('-') else { continue };
        let (Ok(f1), Ok(f2)) = (f1.parse::<u64>(), f2.parse::<u64>()) else { continue };
        let key = match name {
            "Mouse Left" => Some(Scripted::MouseLeft),
            "Mouse Right" => Some(Scripted::MouseRight),
            "Wheel Up" => Some(Scripted::Wheel(1)),
            "Wheel Down" => Some(Scripted::Wheel(-1)),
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
/// - LB / wheel up: previous main weapon; RB / wheel down: next;
/// - Q / B: quick heal (player.rs `quick_heal`).
fn gameplay_actions(h: &crate::Host, s: &mut State) {
    use crate::player;
    // Held since the screen changed (B or Esc that closed the inventory): not
    // pressed until released.
    let key = |s: &State, k: K| s.keys.contains(&k) && !s.stale_keys.contains(&k);
    let pad = |s: &State, b: Button| s.pad.contains(&b) && !s.stale_pad.contains(&b);
    let heal = key(s, K::Q) || pad(s, Button::B);
    if pressed(&mut s.heal_held, heal) {
        player::quick_heal();
    }
    let (lb, rb) = (pad(s, Button::LeftShoulder), pad(s, Button::RightShoulder));
    let prev = pressed(&mut s.swap_held[0], lb);
    let next = pressed(&mut s.swap_held[1], rb);
    let wheel = std::mem::take(&mut s.wheel);
    if prev || wheel > 0 {
        player::swap(-1);
    } else if next || wheel < 0 {
        player::swap(1);
    }
    let aiming = player::aiming();
    let mut bits = 0;
    let flicks = [
        (Button::DPadUp, K::W, player::FLICK_FORWARD),
        (Button::DPadDown, K::S, player::FLICK_BACK),
        (Button::DPadLeft, K::A, player::FLICK_LEFT),
        (Button::DPadRight, K::D, player::FLICK_RIGHT),
    ];
    for (i, (pad, key, bit)) in flicks.into_iter().enumerate() {
        let down = s.pad.contains(&pad) || (shift(s) && s.keys.contains(&key));
        if pressed(&mut s.flick_held[i], down) {
            bits |= bit;
        }
    }
    let aim_mouse = pressed(&mut s.aim_held, s.right_mouse);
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
    let fire = s.left_mouse || s.rt > 0.5;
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

/// The left stick past the dead zone, else (0, 0).
fn stick(s: &State) -> (f32, f32) {
    dead_zone(s.stick)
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

/// The D-pad, arrow keys or W A S D as a direction (-1, 0, 1 each): menus
/// and the inventory (in gameplay W A S D walk).
fn dpad(s: &State) -> (i32, i32) {
    let on = |b: Button, k: K, w: K| s.pad.contains(&b) || s.keys.contains(&k) || s.keys.contains(&w);
    (
        on(Button::DPadRight, K::Right, K::D) as i32 - on(Button::DPadLeft, K::Left, K::A) as i32,
        on(Button::DPadDown, K::Down, K::S) as i32 - on(Button::DPadUp, K::Up, K::W) as i32,
    )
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

/// `GM_CtrlLayout` (a static object) +0x8c: the player's input is on. The
/// match's `EnableInput(1)` event sets it at the start; it clears when time
/// runs out (MISSION OVER). It stays set in the pause dialog and inventory.
const INPUT_ON: u32 = 0x39550c + 0x8c;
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
    btns.iter().any(|b| place(&b.name)).then(|| btns.iter().find(|b| b.name.starts_with("BtnCncl") && b.enabled))
}

/// What B presses: the back button, else a dialog's Cancel (`BtnNo`), else
/// in the lobby a ready player's Cancel (players 2-4: not ready again).
fn b_target(btns: &[Btn]) -> Option<&Btn> {
    back_button(btns)
        .or_else(|| btns.iter().find(|b| b.name == "BtnNo" && b.enabled))
        .or_else(|| lobby_place(btns).flatten())
}

/// The main menu (Online Match / Local Match / Single Player), with no
/// dialog over it: there B closes the game instead of going back to the
/// title screen.
fn main_menu(btns: &[Btn]) -> bool {
    let has = |n: &str| btns.iter().any(|b| b.name == n && b.enabled);
    has("BtnSingle") && has("BtnOffline") && !has("BtnNo")
}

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

fn focusable(btns: &[Btn], screen: Screen) -> Vec<&Btn> {
    btns.iter()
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
    let y = b.rect[1] + b.rect[3] / 2.0;
    swipe(h, (b.rect[0] + 38.0, y), (b.rect[0] + b.rect[2] - 18.0, y));
}

/// A scripted drag on the stick finger (one swipe), unless one is running.
pub(crate) fn swipe(h: &mut Host, from: (f32, f32), to: (f32, f32)) {
    if touch::is_down(h, STICK) || h.touch.script.iter().any(|e| e.1 == STICK) {
        return;
    }
    let f = h.gfx.as_ref().map_or(0, |g| g.frames);
    h.touch.script.push((f, STICK, 0, from.0, from.1));
    for k in 1..=4u64 {
        let t = k as f32 / 4.0;
        h.touch.script.push((f + k, STICK, 1, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    h.touch.script.push((f + 6, STICK, 3, to.0, to.1));
    h.touch.script.sort_by_key(|e| e.0);
}

fn badge_colour(label: &str) -> [f32; 3] {
    match label {
        "A" => [0.20, 0.65, 0.20],
        "B" => [0.80, 0.18, 0.18],
        "X" => [0.20, 0.40, 0.90],
        "Y" => [0.85, 0.70, 0.10],
        _ => [0.30, 0.30, 0.32],
    }
}

fn badge(at: (f32, f32), label: &'static str) -> Badge {
    Badge { at: (at.0.clamp(10.0, 470.0), at.1.clamp(10.0, 310.0)), label, colour: badge_colour(label) }
}

/// A badge at a button's left end (inside it, so it reads as that button's).
fn badge_left(b: &Btn, label: &'static str) -> Badge {
    badge((b.rect[0] + 14.0, b.rect[1] + b.rect[3] / 2.0), label)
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

/// Window events and scripted taps: called by the run loop on every pass.
pub fn pump(h: &mut Host, c: &mut Cpu, events: Vec<Input>) {
    let mut guard = STATE.lock().unwrap();
    let s = guard.get_or_insert_with(|| State { pointer: (240.0, 160.0), ..State::default() });
    let now = h.ui.now();
    s.pointer_moved = false;
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    // The split-screen join screen (split.rs) takes the presses; releases
    // still go through, so nothing stays held.
    // --sound-test's keys (soundtest.rs).
    let mut events = events;
    events.retain(|e| !matches!(e, Input::Key(k, true, _) if crate::soundtest::key(*k)));
    let events: Vec<Input> = if crate::split::joining() {
        events
            .into_iter()
            .filter(|e| match e {
                Input::Key(k, true, _) => {
                    crate::split::join_key(*k, true);
                    false
                }
                Input::Mouse(p, ..) => *p == 3,
                Input::Wheel(_) | Input::RightMouse(true) => false,
                _ => true,
            })
            .collect()
    } else {
        events
    };
    for e in events {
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
        match &e {
            Input::Mouse(..) | Input::Hover(..) | Input::RightMouse(_) | Input::Wheel(_) | Input::Key(..) => {
                notice::used(Scheme::Keyboard, now)
            }
            Input::Pad(..) => notice::used(Scheme::Controller, now),
            Input::Axis(a, v) => {
                let trigger = matches!(a, Axis::TriggerLeft | Axis::TriggerRight);
                if (*v as f32 / 32767.0).abs() > if trigger { 0.5 } else { DEAD_ZONE } {
                    notice::used(Scheme::Controller, now);
                }
            }
            Input::PadPlugged(_) | Input::Focus(_) => {}
        }
        match e {
            Input::Hover(x, y) => {
                if let Some(at) = touch::window_to_landscape(h, x, y) {
                    s.pointer = at;
                    s.pointer_moved = true;
                }
            }
            Input::PadPlugged(on) => {
                if !on {
                    let left = h.gfx.as_ref().map_or(0, |g| g.window.pad_count());
                    notice::disconnected(left, now);
                }
            }
            // In gameplay the left button fires (gameplay_actions); it touches
            // nothing. A press on the help icon opens the controls picture
            // instead (and doesn't fire until the button is up again).
            Input::Mouse(p, x, y) if s.screen == Some(Screen::Gameplay) => {
                let on_help = touch::window_to_landscape(h, x, y).is_some_and(crate::controls::on_help);
                if p == 0 && on_help {
                    crate::controls::toggle();
                    s.help_click = true;
                } else if !s.help_click {
                    s.left_mouse = p != 3;
                }
                if p == 3 {
                    s.help_click = false;
                }
            }
            Input::Mouse(p, x, y) => {
                if let Some(at) = touch::window_to_landscape(h, x, y) {
                    s.pointer = at;
                    s.pointer_moved = true;
                }
                // Backtrack: a press on the hidden back button is ignored.
                if p == 0 {
                    let at = touch::window_to_landscape(h, x, y).unwrap_or((-1.0, -1.0));
                    s.mouse_blocked = back_button(&lyt::buttons()).is_some_and(|b| b.contains(at));
                }
                if !s.mouse_blocked {
                    touch::mouse(h, c, p, x, y);
                }
                if p == 3 {
                    s.mouse_blocked = false;
                }
            }
            Input::Focus(_) => {}
            Input::RightMouse(d) => s.right_mouse = d,
            Input::Wheel(n) => s.wheel += n,
            Input::Key(k, true, _) => {
                s.keys.insert(k);
            }
            Input::Key(k, false, _) => {
                s.keys.remove(&k);
            }
            Input::Pad(b, true) => {
                s.pad.insert(b);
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
            if frame < f {
                break;
            }
            ks.remove(0);
            if let (Scripted::Key(k), true) = (k, down) {
                if crate::soundtest::key(k) {
                    continue;
                }
                if crate::split::joining() {
                    crate::split::join_key(k, true);
                    continue;
                }
            }
            let pad = matches!(k, Scripted::Pad(_) | Scripted::Axis(..));
            notice::used(if pad { Scheme::Controller } else { Scheme::Keyboard }, h.ui.now());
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
    let screen = if !in_match(h) {
        Screen::Menu
    } else if btns.iter().any(|b| b.root == INVENTORY_ROOT) {
        Screen::Inventory
    } else {
        Screen::Gameplay
    };
    // The port's colour menus (lobby chips, the character select bar).
    let port_ui = colorui::frame(h, &btns, screen == Screen::Menu);
    btns.extend(colorui::buttons());
    let inventory_opened = screen == Screen::Inventory && s.screen != Some(Screen::Inventory);
    {
        let State { keys, pad, stale_keys, stale_pad, .. } = &mut *s;
        stale_keys.retain(|k| keys.contains(k));
        stale_pad.retain(|b| pad.contains(b));
    }
    if s.screen != Some(screen) {
        if s.screen.is_some() {
            lift_all(h, c);
        }
        s.stale_keys = s.keys.clone();
        s.stale_pad = s.pad.clone();
        s.screen = Some(screen);
        s.a_at = None;
        s.b_at = None;
        // A and B need a fresh press on the new screen (Esc that opened the
        // pause dialog must not also cancel it).
        s.a_held = true;
        s.b_held = true;
    }
    let mut badges = Vec::new();
    let mut focus_rect = None;
    // The actions bar (menus only).
    let mut acts = Vec::new();
    if screen == Screen::Gameplay {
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
            hold(h, c, FIRST + i, down, bd.at);
        }
        // No badges on the HUD's touch buttons: the controls picture (F1 /
        // View) and the prompts under the help and pause icons show the
        // buttons instead.
        gameplay_actions(h, s);
        // F1 / View: the controls picture on / off (controls.rs).
        if pressed(&mut s.controls_held, s.pad.contains(&Button::Back) || s.keys.contains(&K::F1)) {
            crate::controls::toggle();
        }
    } else {
        crate::controls::hide();
        s.controls_held = true;
        // The pointer: the mouse (above) or either stick.
        let (lx, ly) = stick(s);
        let (rx, ry) = dead_zone(s.rstick);
        let (dx, dy) = ((lx + rx).clamp(-1.0, 1.0), (ly + ry).clamp(-1.0, 1.0));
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
        let mut cur = if screen == Screen::Inventory && (inventory_opened || sig != s.screen_sig) {
            inventory_focus(h, &list, inventory_opened, s.inv_item)
        } else if sig != s.screen_sig {
            // The lobby opens on the map (`BtnSel`) and keeps the focus while
            // its buttons change (players joining, ready).
            match lobby_place(&btns) {
                Some(_) if s.in_lobby => s.focus.and_then(|f| resolve(&list, f)).or_else(|| top(&list)),
                Some(_) => list.iter().copied().find(|b| b.name == "BtnSel").or_else(|| top(&list)),
                None => top(&list),
            }
        } else {
            s.focus.and_then(|f| resolve(&list, f))
        };
        s.screen_sig = sig;
        s.in_lobby = lobby_place(&btns).is_some();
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
                cur = step(&list, from, nav.0 as f32 / l, nav.1 as f32 / l).or(cur);
            } else {
                cur = top(&list);
            }
        }
        s.nav = nav;
        s.focus = cur.map(|b| b.centre());
        if let Some(b) = cur.filter(|b| b.name == "BtnIconItem") {
            s.inv_item = Some(b.centre());
        }
        let focused = cur.cloned();
        // LB / RB (Q / E) on a lobby portrait: that player's colour, one per press.
        let portrait = focused.as_ref().and_then(|b| colorui::portrait_slot(&b.name));
        // A character select colour bar has the focus.
        let bar = focused.as_ref().is_some_and(|b| colorui::is_bar(&b.name));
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
        // LB / RB (Q / E) on a character select bar (outfit or laser
        // colour): the previous / next colour. The D-pad moves between the
        // bars like between buttons.
        if let Some(b) = focused.as_ref().filter(|_| bar) {
            if lb && !s.lb_held {
                colorui::step_bar(&b.name, -1);
            }
            if rb && !s.rb_held {
                colorui::step_bar(&b.name, 1);
            }
        }
        s.lb_held = lb;
        s.rb_held = rb;

        // A / Enter / Space: the focused button, else at the pointer.
        let a = s.pad.contains(&Button::A) || [K::Return, K::KpEnter, K::Space].iter().any(|k| s.keys.contains(k));
        if a && !s.a_held {
            s.a_follow = false;
            s.a_at = None;
            match &focused {
                Some(b) if b.kind == Kind::Slider => slide(h, b),
                Some(b) => s.a_at = Some(b.centre()),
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
        let bk = s.pad.contains(&Button::B) || s.keys.contains(&K::Escape) || s.keys.contains(&K::Backspace) || closes;
        if bk && !s.b_held {
            s.b_at = b_target(&btns).map(|b| b.centre());
            if main_menu(&btns) {
                println!("B on the main menu: closing the game");
                s.b_at = None;
                if let Some(g) = h.gfx.as_mut() {
                    g.window.quit = true;
                }
            }
        }
        if !bk {
            s.b_at = None;
        }
        s.b_held = bk;
        hold(h, c, FIRST + 1, s.b_at.is_some(), s.b_at.unwrap_or((0.0, 0.0)));
        // (The hidden back button gets no badge: the actions bar shows B.)
        if let Some(b) = b_target(&btns).filter(|b| b.name != "BtnBack") {
            badges.push(badge_left(b, "B"));
        }

        // Select (View) / F1: the help button, while held.
        let help = s.pad.contains(&Button::Back) || s.keys.contains(&K::F1);
        let help_at = btns.iter().find(|b| b.name == "BtnHelp" && b.enabled).map(|b| b.centre());
        hold(h, c, HELP, help && help_at.is_some(), help_at.unwrap_or((0.0, 0.0)));
        s.help_held = help;

        if screen == Screen::Menu {
            use crate::actions::Act;
            if !list.is_empty() {
                acts.push(Act::Select);
            }
            if main_menu(&btns) {
                acts.push(Act::Quit);
            } else if b_target(&btns).is_some() {
                acts.push(Act::Back);
            }
            if help_at.is_some() {
                acts.push(Act::Help);
            }
            if btns.iter().any(|b| b.name == "BtnOK" && b.enabled) {
                acts.push(Act::Ok);
            }
            if portrait.is_some() || bar {
                acts.push(Act::Colour);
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
            for (i, bd) in MENU.iter().enumerate() {
                // On a lobby portrait LB / RB are the colour, not their touch points.
                let down = bind_down(s, bd) && !((portrait.is_some() || bar) && bumper(bd));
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
        }
    }

    let pads = h.gfx.as_ref().map_or(0, |g| g.window.pad_count());
    // The overlay: while the controller is in use. REVS_OVERLAY=1 shows it
    // anyway (for test screenshots). Never over the controls picture.
    let show_badges = (notice::scheme(pads) == Scheme::Controller || std::env::var_os("REVS_OVERLAY").is_some())
        && !crate::controls::visible();
    let menu = screen != Screen::Gameplay;
    let shown = menu.then_some(s.pointer);
    let mut port_ui = port_ui;
    // Online Match is greyed (lyt.rs makes it unpressable): dimmed here.
    if let Some(b) = btns.iter().find(|b| b.name == "BtnOnline") {
        let r = b.rect;
        port_ui.insert(0, Ui::Rect([r[0], r[1] + 6.0, r[2], r[3] - 12.0], [0.04, 0.05, 0.06, 0.62]));
    }
    port_ui.extend(notice::frame(now, pads));
    let scheme = notice::scheme(pads);
    if !menu {
        let pause = btns.iter().any(|b| b.name == "BtnPause" && b.enabled);
        port_ui.extend(crate::controls::help_icon(scheme, pause));
    }
    port_ui.extend(crate::controls::frame(now, scheme));
    port_ui.extend(crate::actions::frame(scheme, &acts));
    // The lobby: buttons are kept clear of the bar with Color on it too, so
    // a guest's OK sits where it goes once Color shows (on their portrait)
    // from the start, instead of jumping up then.
    let mut clear = acts.clone();
    let lobby = btns.iter().any(|b| b.name.starts_with("BtnChara") || b.name.starts_with("BtnName"));
    if menu && lobby && !clear.contains(&crate::actions::Act::Colour) {
        clear.push(crate::actions::Act::Colour);
    }
    lyt::keep_clear(crate::actions::rect(scheme, &clear));
    // Interact: E / A next to the game's event icon under the message window.
    if let Some(r) = lyt::event_icon().filter(|_| !menu) {
        let c = (r[0] + r[2] + lyt::ICON_KEY_GAP + lyt::ICON_KEY / 2.0, r[1] + r[3] / 2.0);
        port_ui.extend(crate::actions::prompt(scheme, "E", "A", c, lyt::ICON_KEY));
    }
    if s.cursor != Some(!menu) {
        s.cursor = Some(!menu);
        if let Some(g) = h.gfx.as_ref() {
            g.window.show_cursor(!menu);
        }
    }
    // Split-screen: the join screen over Local Match, the lobby's "waiting".
    let joining = crate::split::screen(&btns, pads, now);
    let shown = if crate::split::joining() { None } else { shown };
    port_ui.extend(joining);
    port_ui.extend(crate::soundtest::ui());
    if let Some(g) = h.gfx.as_mut() {
        g.pointer = shown;
        let joining = crate::split::joining();
        g.focus = focus_rect.filter(|_| !joining);
        g.badges = if show_badges && !joining { badges } else { Vec::new() };
        g.ui = port_ui;
    }
}
