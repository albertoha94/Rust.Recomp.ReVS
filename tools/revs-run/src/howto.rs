//! Options > How to Play: the port's own page (approved 2026-12-23): 13 topics
//! on the left, the chosen one's page on the right, 35 pages, in the game's
//! five languages (howto_text.rs), with the keys or buttons of the control
//! scheme in use.
//!
//! The game's list (`BioVS_Hdl_SelHowTo`, its layout's `SelHTblView`) is left
//! out of the drawing; its title, background and hidden back button stay. The
//! port draws its page right after the layout, into the game's own picture
//! (as matchscr.rs), and takes every press but the back button's. The game's
//! own pages (`BioVS_Hdl_HowTo`) can't be opened any more.
//!
//! The Profile (profile.rs) uses the same screen of the game's: while it is up,
//! everything asked here is answered by it.
//!
//! - The topics are buttons in the list lyt.rs gives (`fix`), so the menus'
//!   selection box and pointer work as on every screen (input.rs). The page
//!   follows the box; `turn` goes through a topic's pages.
//! - The pictures are cells of the game's help sheet, which the port loads
//!   itself (textures.rs `want_help`), or put together from those cells and
//!   the port's own parts (`Pic`): no picture is shipped.

use crate::controls::{names, Click, Prompt};
use crate::gfx::{label_width, Ui};
use crate::lang::{pick, Word};
use crate::lyt::{Btn, Kind};
use crate::matchscr::{back, pic};
use crate::notice::Scheme;
use crate::selector::{self, By, Icon, Selector};
use crate::textures::Sheet;
use crate::{profile, Cpu, Host};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

#[path = "howto_text.rs"]
mod text;
use text::TOPICS;

type R = [f32; 4];

pub struct Topic {
    title: Word,
    pages: &'static [Page],
}

pub struct Page {
    title: Word,
    text: Word,
    pic: Pic,
}

/// A page's picture.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pic {
    /// A cell of the game's sheet (column, row).
    Cell(usize, usize),
    /// Its left part only, this wide (the rest is an icon to touch).
    Part(usize, usize, f32),
    /// The quick inventory: items in a row, the box on one.
    Quick,
    /// Split-screen: four views.
    Split,
    /// The Match screen's and character select's selectors.
    Settings,
    /// The pause menu.
    Pause,
    /// Your place and the leaderboard.
    Board,
    /// Down, and then the one who did it.
    Revenge,
}

// ---- Places (points) ----

const LIST: R = [4.0, 43.0, 160.0, 249.0];
const PAGE: R = [168.0, 43.0, 308.0, 249.0];
/// The windows: the port's striped one, this solid; not made wider than this
/// (then it is stretched sideways: its stripes are level).
const SOLID: f32 = 0.92;
const WIDEST: f32 = 300.0;
const ROW: R = [8.0, 47.0, 152.0, 17.4];
const ROW_STEP: f32 = 18.4;
const NUMBER_END: f32 = 31.0;
const TITLE_X: f32 = 38.0;
const TITLE_ROOM: f32 = 120.0;
const TOPIC: f32 = 20.0;
/// The page's content.
const X: f32 = 190.0;
const W: f32 = 264.0;
const MID: f32 = 322.0;
const PICTURE: R = [214.0, 52.0, 216.0, 75.4];
const HEAD_Y: f32 = 140.4;
const HEAD: f32 = 24.0;
const TEXT_Y: f32 = 160.9;
const TEXT_STEP: f32 = 18.3;
const TEXT: f32 = 21.0;
/// The lists of keys.
const KEYS_HEAD_Y: f32 = 61.0;
const KEYS_LINE_Y: f32 = 73.0;
const KEYS_Y: f32 = 88.0;
const KEYS_STEP: f32 = 20.5;
const KEYS: f32 = 18.0;
/// The page number: a selector's value line (selector.rs).
const NUMBER: R = [267.0, 268.5, 110.0, selector::H];
const NUMBER_ID: &str = "PortHowToPage";

/// Colours: the title bar's text, the menu buttons' text.
pub(crate) const TITLE: [f32; 4] = [0.933, 0.808, 0.718, 1.0];
pub(crate) const GREEN: [f32; 4] = [0.624, 0.906, 0.812, 1.0];
pub(crate) const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
pub(crate) const LINE: [f32; 4] = [0.33, 0.78, 0.68, 0.22];
pub(crate) const HEAD_LINE: [f32; 4] = [0.66, 0.97, 0.88, 0.45];

/// From one page to another (seconds).
const FADE: f64 = 0.15;

// ---- What is open ----

/// A topic and its page, from 0.
type At = (usize, usize);

struct State {
    at: At,
    /// The page before, and when it went.
    from: At,
    since: f64,
}
/// (The last topic stays while the game runs.)
static STATE: Mutex<State> = Mutex::new(State { at: (0, 0), from: (0, 0), since: -9.0 });
static DRAWN: AtomicU64 = AtomicU64::new(u64::MAX);
static NOW: Mutex<f64> = Mutex::new(0.0);

fn pages(topic: usize) -> usize {
    if topic == 0 { 2 } else { TOPICS[topic].pages.len() }
}

/// The page was drawn just now.
fn shown() -> bool {
    let frame = crate::host().gfx.as_ref().map_or(0, |g| g.frames);
    frame.wrapping_sub(DRAWN.load(Relaxed)) <= 2
}

/// The page is on screen and takes presses.
pub fn up() -> bool {
    shown() && crate::lyt::raw_buttons().iter().any(|b| b.name == "BtnBack" && b.enabled)
}

fn go(s: &mut State, to: At) {
    if to != s.at {
        s.from = s.at;
        s.at = to;
        s.since = *NOW.lock().unwrap();
    }
}

/// The game's sounds: the box moves, a page turns.
const SE_MOVE: u32 = 9;
const SE_PAGE: u32 = 7;

/// The box moves up or down (round at the ends): the topic's name in the list.
pub fn step(d: i32) -> String {
    if profile::up() {
        return profile::step(d);
    }
    let mut s = STATE.lock().unwrap();
    let to = (s.at.0 as i32 + d).rem_euclid(TOPICS.len() as i32) as usize;
    go(&mut s, (to, 0));
    crate::split::sound(SE_MOVE);
    name(to)
}

/// The box is on this topic (the pointer took it there).
pub fn at(button: &str) {
    if profile::up() {
        return profile::at(button);
    }
    if let Some(t) = (0..TOPICS.len()).find(|&t| name(t) == button) {
        let mut s = STATE.lock().unwrap();
        if s.at.0 != t {
            go(&mut s, (t, 0));
        }
    }
}

/// The next (1) or previous page; nothing at the ends.
pub fn turn(d: i32, by: By) {
    if profile::up() {
        return profile::turn(d, by);
    }
    let mut s = STATE.lock().unwrap();
    let to = s.at.1 as i32 + d;
    if (0..pages(s.at.0) as i32).contains(&to) {
        let topic = s.at.0;
        go(&mut s, (topic, to as usize));
        selector::light(NUMBER_ID, d, by);
        crate::split::sound(SE_PAGE);
    }
}

pub fn has_pages() -> bool {
    if profile::up() {
        return profile::has_pages();
    }
    pages(STATE.lock().unwrap().at.0) > 1
}

/// Where the selection box starts.
pub fn start_name() -> String {
    if profile::up() {
        return profile::box_name();
    }
    name(STATE.lock().unwrap().at.0)
}

fn name(topic: usize) -> String {
    format!("PortHowTo{}", topic + 1)
}

pub fn is_topic(button: &str) -> bool {
    button.starts_with("PortHowTo")
}

fn row(topic: usize) -> R {
    [ROW[0], ROW[1] + ROW_STEP * topic as f32, ROW[2], ROW[3]]
}

/// The button list as the port shows it: the topics, and the game's back
/// button. While Options leaves the game shuts its own two buttons, but not
/// the port's Language: the box would jump there for four pictures.
pub fn fix(mut btns: Vec<Btn>) -> Vec<Btn> {
    if options_leaves(&btns) {
        btns[2].enabled = false;
    }
    if !shown() || !btns.iter().any(|b| b.name == "BtnBack" && b.enabled) {
        return btns;
    }
    btns.retain(|b| b.name == "BtnBack");
    if profile::up() {
        btns.extend(profile::buttons());
        return btns;
    }
    btns.extend((0..TOPICS.len()).map(|t| Btn { name: name(t), root: "port".into(), kind: Kind::Button, enabled: true, rect: row(t), pics: Vec::new() }));
    btns
}

fn options_leaves(btns: &[Btn]) -> bool {
    matches!(btns, [a, b, c] if a.name == "BtnSel1" && !a.enabled && b.name == "BtnSel2" && !b.enabled && c.name == "BtnSel4" && c.enabled)
}

fn within([x, y, w, h]: R, p: (f32, f32)) -> bool {
    (x..x + w).contains(&p.0) && (y..y + h).contains(&p.1)
}

/// The wheel at `at` (None: no pointer, the box has it): over the list the
/// box, over the page its pages. Up is back. The topic to go to.
pub fn wheel(n: i32, at: Option<(f32, f32)>) -> Option<String> {
    if profile::up() {
        return profile::wheel(n, at);
    }
    match at {
        Some(p) if within(PAGE, p) => {
            turn(-n.signum(), By::Wheel);
            None
        }
        Some(p) if !within(LIST, p) => None,
        _ => Some(step(-n.signum())),
    }
}

/// A finger goes down at `at` (`mouse`: the mouse's). True: it isn't the
/// game's. (The topics are chosen by the pointer going there.)
pub fn press(at: (f32, f32), mouse: bool, back: bool) -> bool {
    if back {
        profile::ask_no_more();
    }
    if back || !up() {
        return false;
    }
    if profile::up() {
        // (Its "Reset Data" is a press on the game's back button.)
        return if mouse { !profile::click(at) } else { !profile::asks() };
    }
    if mouse {
        if let Some(d) = pressed(at, has_pages()) {
            turn(d, By::Mouse);
        }
    }
    true
}

/// What a click there does to the page.
fn pressed(at: (f32, f32), pages: bool) -> Option<i32> {
    match selector::hit(NUMBER, at).filter(|_| pages) {
        Some(-1) => Some(-1),
        Some(_) => Some(1),
        None => within(PAGE, at).then_some(1),
    }
}

/// Each pass: the pictures are loaded from Options on, before the page opens.
pub fn pump(h: &mut Host) {
    if shown() || crate::lyt::raw_buttons().iter().any(|b| b.name == crate::langpage::HOW_TO_PLAY) {
        crate::textures::want_help(h);
        crate::textures::want_faces(h);
        crate::textures::want_board(h);
    }
}

// ---- Drawing ----

/// Called with each layout root before it is drawn (main.rs). True: drawn
/// here.
pub fn draw(h: &Host, c: &mut Cpu) -> bool {
    let root = c.r[0];
    let Some(list) = crate::lyt::find(h, root, "SelHTblView", 0).filter(|&l| h.rd8(root + 0x51) != 0 && h.rd8(l + 0x51) != 0) else { return false };
    DRAWN.store(h.gfx.as_ref().map_or(0, |g| g.frames), Relaxed);
    // (Hidden, so this call comes back out of `draw` at once.)
    h.wr8(list + 0x51, 0);
    if profile::up() {
        if let Some(o) = ["MessHead", "MessTitle", "Title"].iter().find_map(|n| crate::lyt::find(h, root, n, 0)) {
            profile::title(h, c, o);
        }
    }
    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    h.wr8(list + 0x51, 1);
    let now = h.ui.now();
    *NOW.lock().unwrap() = now;
    let scheme = crate::notice::scheme(h.gfx.as_ref().map_or(0, |g| g.window.pad_count()));
    let ui = if profile::up() {
        profile::ui(h, c, now)
    } else {
        let s = STATE.lock().unwrap();
        screen(s.at, s.from, ((now - s.since) / FADE).clamp(0.0, 1.0) as f32, scheme)
    };
    let solid = h.rd32(root + 0x4c).min(255) as f32 / 255.0;
    let ui: Vec<Ui> = ui.into_iter().map(|u| u.faded(solid)).collect();
    // SAFETY: the game's thread, its GL context current, inside its drawing.
    unsafe { crate::gfx::draw_in_game(&ui) };
    true
}

/// The whole page: `at` `t` of the way in, `from` going.
fn screen(at: At, from: At, t: f32, scheme: Scheme) -> Vec<Ui> {
    let mut ui = window(LIST);
    ui.extend(window(PAGE));
    for (i, topic) in TOPICS.iter().enumerate() {
        let r = row(i);
        let cy = r[1] + ROW_STEP / 2.0 - 0.5;
        let on = i == at.0;
        if on {
            ui.push(pic(Sheet::Plates, [60.0, 102.0, 250.0, 28.0], r, [1.0; 4]));
        }
        let n = (i + 1).to_string();
        ui.push(Ui::Label((NUMBER_END - label_width(&n, TOPIC), cy), n, TOPIC, GREEN));
        ui.push(fitted(pick(&topic.title), TITLE_X, cy, TOPIC, TITLE_ROOM, if on { WHITE } else { GREEN }));
        if i > 0 {
            ui.push(Ui::Rect([18.0, r[1] - 0.6, 132.0, 0.6], LINE));
        }
    }
    if t < 1.0 {
        ui.extend(page(from, scheme).into_iter().map(|u| u.faded(1.0 - t)));
    }
    ui.extend(page(at, scheme).into_iter().map(|u| u.faded(t)));
    // (The arrows don't fade while the pages turn, only when the number goes.)
    let number = |a: At| {
        let n = pages(a.0);
        let value = format!("{} / {n}", a.1 + 1);
        let s = Selector { at: NUMBER, id: NUMBER_ID, name: None, value: &value, icon: Icon::None, left: a.1 > 0, right: a.1 + 1 < n, live: true };
        if n > 1 { selector::ui(&s) } else { Vec::new() }
    };
    let gone = t < 1.0 && pages(at.0) == 1;
    let (shown, a) = if gone { (from, 1.0 - t) } else { (at, if pages(from.0) == 1 { t } else { 1.0 }) };
    ui.extend(number(shown).into_iter().map(|u| u.faded(a)));
    ui
}

/// The port's striped window.
pub(crate) fn window([x, y, w, h]: R) -> Vec<Ui> {
    let own = w.min(WIDEST);
    let k = w / own;
    let mut v = back(0.0, 0.0, own, h, [1.0, 1.0, 1.0, SOLID], [0.0; 3]);
    for u in &mut v {
        if let Ui::Pic { at, .. } = u {
            *at = [x + at[0] * k, y + at[1], at[2] * k, at[3]];
        }
    }
    v
}

/// A line of text from `x`, smaller if it is wider than `room`.
pub(crate) fn fitted(text: &str, x: f32, cy: f32, mut size: f32, room: f32, colour: [f32; 4]) -> Ui {
    while label_width(text, size) > room && size > 8.0 {
        size -= 0.25;
    }
    Ui::Label((x, cy), text.into(), size, colour)
}

fn centred(text: &str, cy: f32, size: f32, colour: [f32; 4]) -> Ui {
    let Ui::Label((x, y), t, size, c) = fitted(text, 0.0, cy, size, W, colour) else { unreachable!() };
    Ui::Label((x + MID - label_width(&t, size) / 2.0, y), t, size, c)
}

/// What a page shows (without its number).
fn page((topic, n): At, scheme: Scheme) -> Vec<Ui> {
    if topic == 0 {
        return keys(n, scheme);
    }
    let p = &TOPICS[topic].pages[n];
    let mut ui = picture(p.pic, scheme);
    ui.push(centred(pick(&p.title), HEAD_Y, HEAD, TITLE));
    for (i, line) in lay(pick(&p.text), TEXT, W, scheme).into_iter().enumerate() {
        let cy = TEXT_Y + TEXT_STEP * i as f32;
        for (x, part) in line {
            match part {
                Part::Text(t) => ui.push(Ui::Label((X + x, cy), t, TEXT, WHITE)),
                Part::Key(k) => k.draw(&mut ui, X + x, cy),
            }
        }
    }
    ui
}

/// Basic Controls: the two lists of keys, with F1's names (controls.rs).
fn keys(n: usize, scheme: Scheme) -> Vec<Ui> {
    let (title, rows) = rows(n, scheme);
    let mut ui = vec![centred(pick(title), KEYS_HEAD_Y, HEAD, TITLE), Ui::Rect([X, KEYS_LINE_Y, W, 0.8], HEAD_LINE)];
    let widest = rows.iter().map(|r| r.0.width()).fold(0.0, f32::max);
    for (i, (key, label)) in rows.into_iter().enumerate() {
        let cy = KEYS_Y + KEYS_STEP * i as f32;
        // (The controller's signs: in the middle of their column.)
        let x = if scheme == Scheme::Controller { X + (widest - key.width()) / 2.0 } else { X };
        key.draw(&mut ui, x, cy);
        let lx = widest + 12.0;
        ui.push(fitted(pick(label), X + lx, cy, KEYS, W - lx, WHITE));
    }
    ui
}

const FIGHTING: Word = ["Moving & Fighting", "Se déplacer et combattre", "Moverse y luchar", "移动与战斗", "移動與戰鬥"];
const ITEMS: Word = ["Items & Menus", "Objets et menus", "Ítems y menús", "道具与菜单", "道具與功能表"];

fn rows(n: usize, scheme: Scheme) -> (&'static Word, Vec<(Prompt, &'static Word)>) {
    use names::*;
    let pad = scheme == Scheme::Controller;
    let rows: Vec<(&str, &Word)> = if n == 0 {
        vec![("Move", &MOVE), ("Turn", &TURN), ("Dash", &DASH), ("Aim", &AIM), ("AimMove", &AIMING), ("Fire", &FIRE), ("Dodge", &DODGE), ("Knife", if pad { &KNIFE_PRESS } else { &KNIFE })]
    } else {
        // (A controller has no button for the controls picture: the pause menu's.)
        vec![("Interact", &INTERACT), ("Reload", &RELOAD), ("Swap", if pad { &PREVIOUS } else { &SWAP }), ("Quick", &QUICK), ("Heal", &HEAL), ("Inventory", &INVENTORY), ("Pause", &PAUSE), ("Leaderboard", &BOARD), if pad { ("", &CONTROLS) } else { ("Controls", &CONTROLS) }]
    };
    ([&FIGHTING, &ITEMS][n], rows.into_iter().filter_map(|(k, l)| Some((key(k, scheme)?, l))).collect())
}

/// The key or button a text calls `name`.
fn key(name: &str, scheme: Scheme) -> Option<Prompt> {
    use crate::actions::Pad;
    use Prompt::*;
    let (keyboard, pad) = match name {
        "Move" => (Keys(&["WASD"]), Stick("L")),
        "Turn" => (Keys(&["Shift", "S"]), DPad([false, true, false, false])),
        "Dash" => (Keys(&["Shift", "W"]), DPad([true, false, false, false])),
        "Dodge" => (Keys(&["Shift", "WASD"]), DPad([true; 4])),
        "Aim" => (Mouse(Click::Right), Pill(&["LT"])),
        "AimMove" => (Mouse(Click::Move), Stick("L")),
        "Fire" => (Mouse(Click::Left), Pill(&["RT"])),
        "Reload" => (Keys(&["R"]), Face(Pad::Face("X"))),
        "Knife" => (Keys(&["F"]), Stick("R")),
        "Swap" => (Mouse(Click::Wheel), Pill(&["LB"])),
        "Quick" => (Keys(&["Space"]), Pill(&["RB"])),
        "QMove" => (Mouse(Click::Move), Stick("R")),
        "Interact" => (Keys(&["E"]), Face(Pad::Face("A"))),
        "Heal" => (Keys(&["Q"]), Face(Pad::Face("B"))),
        "Inventory" => (Keys(&["Tab"]), Face(Pad::Face("Y"))),
        "Pause" => (Keys(&["Esc"]), Face(Pad::Menu)),
        "Leaderboard" => (Keys(&["F1"]), View),
        // (The text says "on the keyboard".)
        "Controls" => (Keys(&["F2"]), Keys(&["F2"])),
        "Color" => (Either(&["Q", "E"]), Pill(&["LB", "RB"])),
        // The same in both: joining takes a controller, and the mouse's
        // sign stands for a word the Chinese font can't write.
        "Join" => (Face(Pad::Face("A")), Face(Pad::Face("A"))),
        "Mouse" => (Mouse(Click::Move), Mouse(Click::Move)),
        _ => return None,
    };
    Some(if scheme == Scheme::Controller { pad } else { keyboard })
}

// ---- Text with keys in it ----

#[derive(Clone)]
enum Part {
    Text(String),
    Key(Prompt),
}

impl Part {
    fn width(&self, size: f32) -> f32 {
        match self {
            Part::Text(t) => label_width(t, size),
            Part::Key(k) => k.width() + 2.0 * KEY_AIR,
        }
    }
}
/// The space at each side of a key (besides the letters' own).
const KEY_AIR: f32 = 0.75;
const KEY_AIR_CHINESE: f32 = 2.0;

/// Signs that never start a line in Chinese.
const NOT_FIRST: &str = "，。、：；！？”）";
/// ... and never end one.
const NOT_LAST: &str = "“（";

fn chinese(c: char) -> bool {
    c >= '\u{2000}'
}

/// `text` in lines no wider than `room`: each line's parts, and where they
/// start. Breaks at spaces and between Chinese letters.
fn lay(text: &str, size: f32, room: f32, scheme: Scheme) -> Vec<Vec<(f32, Part)>> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let wide = paragraph.chars().any(chinese);
        let air = if wide { KEY_AIR_CHINESE } else { KEY_AIR };
        let space = label_width(" ", size);
        let mut line: Vec<(f32, Part)> = Vec::new();
        let mut x = 0.0;
        for (gap, parts) in chunks(paragraph, scheme) {
            let w: f32 = parts.iter().map(|p| p.width(size) + if matches!(p, Part::Key(_)) { 2.0 * (air - KEY_AIR) } else { 0.0 }).sum();
            let before = if gap && !line.is_empty() { space } else { 0.0 };
            if !line.is_empty() && x + before + w > room {
                lines.push(std::mem::take(&mut line));
                x = 0.0;
            } else {
                x += before;
            }
            for p in parts {
                let (dx, w) = match &p {
                    Part::Text(_) => (0.0, p.width(size)),
                    Part::Key(k) => (air, k.width() + 2.0 * air),
                };
                line.push((x + dx, p));
                x += w;
            }
        }
        lines.push(line);
    }
    lines
}

/// A paragraph in pieces that stay together, and whether a space comes before
/// each.
fn chunks(paragraph: &str, scheme: Scheme) -> Vec<(bool, Vec<Part>)> {
    let wide = paragraph.chars().any(chinese);
    // A line may break beside these with no space there.
    let loose = |c: char| chinese(c) || wide && matches!(c, '{' | '}');
    let mut out: Vec<(bool, Vec<Part>)> = Vec::new();
    let mut spaced = false;
    let mut before = None;
    let mut rest = paragraph;
    while let Some(c) = rest.chars().next() {
        if c == ' ' {
            spaced = true;
            rest = &rest[1..];
            continue;
        }
        let len = match c {
            '{' => rest.find('}').map_or(rest.len(), |e| e + 1),
            _ if chinese(c) => c.len_utf8(),
            _ => rest.find(|c| matches!(c, ' ' | '{') || chinese(c)).unwrap_or(rest.len()),
        };
        let piece = &rest[..len];
        let part = match key(piece.trim_matches(['{', '}']), scheme) {
            Some(k) if c == '{' => Part::Key(k),
            _ => Part::Text(piece.replace('\u{a0}', " ")),
        };
        let stays = !spaced && before.is_some_and(|b| NOT_FIRST.contains(c) || NOT_LAST.contains(b) || !loose(b) && !loose(c));
        if let Some(last) = out.last_mut().filter(|_| stays) {
            last.1.push(part);
        } else {
            // (In Chinese a key has its own space.)
            out.push((spaced && !(wide && (c == '{' || before == Some('}'))), vec![part]));
        }
        (spaced, before) = (false, piece.chars().next_back());
        rest = &rest[len..];
    }
    out
}

// ---- Pictures ----

/// The sheet's cells (texels): columns, rows, size.
const COLUMNS: [f32; 5] = [1.0, 206.0, 409.0, 613.0, 817.0];
const CELL: (f32, f32) = (202.0, 70.5);
/// A cut side fades out over this many texels, in as many steps.
const SOFT: f32 = 10.0;
const SOFT_STEPS: usize = 10;

/// Part `[x, y, w, h]` (texels) of cell (`col`, `row`), drawn at `at`; `cut`:
/// its left / right side is cut, and fades out.
fn cell(ui: &mut Vec<Ui>, (col, row): (usize, usize), [x, y, w, h]: R, at: R, cut: [bool; 2]) {
    let (sx, sy) = (COLUMNS[col] + x, 72.0 * row as f32 + 0.5 + y);
    let k = at[2] / w;
    let mut part = |from: f32, to: f32, a: f32| {
        ui.push(pic(Sheet::Help, [sx + from, sy, to - from, h], [at[0] + from * k, at[1], (to - from) * k, at[3]], [1.0, 1.0, 1.0, a]));
    };
    let (l, r) = (if cut[0] { SOFT } else { 0.0 }, if cut[1] { SOFT } else { 0.0 });
    let step = SOFT / SOFT_STEPS as f32;
    for i in 0..SOFT_STEPS {
        let a = (i as f32 + 0.5) / SOFT_STEPS as f32;
        if cut[0] {
            part(i as f32 * step, (i + 1) as f32 * step, a);
        }
        if cut[1] {
            part(w - (i + 1) as f32 * step, w - i as f32 * step, a);
        }
    }
    part(l, w - r, 1.0);
}

/// The pause menu's window is 158 high, from y 66 on.
const PAUSE_K: f32 = PICTURE[3] / 158.0;

/// The leaderboard's picture is the whole width of the screen, small.
const BOARD_K: f32 = PICTURE[2] / 480.0;

fn picture(p: Pic, scheme: Scheme) -> Vec<Ui> {
    let mut ui = Vec::new();
    let [x, y, w, h] = PICTURE;
    let k = w / CELL.0;
    match p {
        Pic::Cell(col, row) => cell(&mut ui, (col, row), [0.0, 0.0, CELL.0, CELL.1], PICTURE, [false; 2]),
        Pic::Part(col, row, wide) => cell(&mut ui, (col, row), [0.0, 0.0, wide, CELL.1], [MID - wide * k / 2.0, y, wide * k, h], [false, true]),
        Pic::Quick => {
            // (Each item in the middle of a fifth of the picture.)
            let wide = CELL.0 / 5.0;
            for (i, (at, mid)) in [((0, 5), 42.0), ((0, 5), 82.0), ((1, 5), 72.0), ((3, 5), 50.0), ((4, 5), 50.0)].into_iter().enumerate() {
                cell(&mut ui, at, [mid - wide / 2.0, 0.0, wide, CELL.1], [x + w / 5.0 * i as f32, y, w / 5.0, h], [i == 0, i == 4]);
            }
            let c = (x + w / 5.0 * 1.5, y + h * 0.5);
            ui.push(Ui::Selection([c.0 - 20.0, c.1 - 20.0, 40.0, 40.0], 1.0));
        }
        Pic::Split => {
            // Four people's views: pieces without an icon to touch, in the shape of the whole.
            let views: [((usize, usize), f32, f32, f32); 4] = [((3, 0), 10.0, 0.0, 180.0), ((1, 0), 6.0, 8.0, 124.0), ((3, 6), 10.0, 0.0, 180.0), ((2, 0), 4.0, 6.0, 124.0)];
            for (i, (at, sx, sy, sw)) in views.into_iter().enumerate() {
                let (col, line) = ((i % 2) as f32, (i / 2) as f32);
                let sh = sw * CELL.1 / CELL.0;
                cell(&mut ui, at, [sx, sy, sw, sh], [x + col * w / 2.0, y + line * h / 2.0, w / 2.0, h / 2.0], [col == 0.0, col == 1.0]);
            }
            const TEAL: [f32; 4] = [0.33, 0.78, 0.68, 1.0];
            ui.push(Ui::Rect([MID - 0.4, y, 0.8, h], TEAL));
            ui.push(Ui::Rect([x + 6.0, y + h / 2.0 - 0.4, w - 12.0, 0.8], TEAL));
        }
        Pic::Settings => {
            let words = crate::colorui::sample();
            let kind = crate::matchscr::type_words();
            let mut s = |at: R, name: &str, value: &str, icon| ui.extend(selector::ui(&Selector { at, id: "", name: Some(name), value, icon, left: true, right: true, live: true }));
            s([MID - 60.0, y + 18.5, 120.0, selector::H], kind.0, kind.1, Icon::None);
            s([x, y + 57.0, 104.0, selector::H], words[0].0, &words[0].1, words[0].2);
            s([x + w - 104.0, y + 57.0, 104.0, selector::H], words[1].0, &words[1].1, words[1].2);
        }
        Pic::Pause => ui.extend(crate::pauseui::sample().into_iter().map(|u| u.scaled(PAUSE_K, (MID - 240.0 * PAUSE_K, y - 66.0 * PAUSE_K)))),
        Pic::Board => {
            let all = crate::leaderboard::sample().into_iter().chain([crate::pauseui::disc()]).chain(crate::controls::icons(scheme, true, true));
            ui.extend(all.map(|u| u.scaled(BOARD_K, (x, y))));
        }
        Pic::Revenge => {
            let half = CELL.0 / 2.0;
            cell(&mut ui, (2, 3), [8.0, 0.0, half, CELL.1], [x, y, w / 2.0, h], [true, true]);
            cell(&mut ui, (3, 6), [62.0, 0.0, half, CELL.1], [MID, y, w / 2.0, h], [true, true]);
        }
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMES: [Scheme; 2] = [Scheme::Keyboard, Scheme::Controller];

    fn all() -> impl Iterator<Item = &'static Page> {
        TOPICS.iter().flat_map(|t| t.pages)
    }

    #[test]
    fn thirteen_topics_and_36_pages() {
        assert_eq!((0..TOPICS.len()).map(pages).collect::<Vec<_>>(), [2, 3, 2, 4, 4, 3, 4, 4, 1, 2, 1, 2, 4]);
        // All in the list's window.
        let last = row(TOPICS.len() - 1);
        assert!(last[1] + last[3] <= LIST[1] + LIST[3]);
    }

    #[test]
    fn every_text_in_every_language() {
        use crate::lang::tests::check;
        TOPICS.iter().for_each(|t| check(&t.title));
        check(&FIGHTING);
        check(&ITEMS);
        for p in all() {
            check(&p.title);
            // The keys out of the texts, and what isn't a letter.
            for (k, t) in p.text.iter().enumerate() {
                let mut plain = String::new();
                for (i, part) in t.split(['{', '}']).enumerate() {
                    if i % 2 == 0 {
                        plain.push_str(&part.replace(['\n', '\u{a0}'], " "));
                    } else {
                        for s in SCHEMES {
                            assert!(key(part, s).is_some(), "{part:?} in {t:?}");
                        }
                    }
                }
                let leaked: &'static str = Box::leak(plain.into_boxed_str());
                let mut w = ["-"; 5];
                w[k] = leaked;
                check(&w);
            }
        }
    }

    #[test]
    fn the_same_keys_in_every_language() {
        for p in all() {
            let keys = |t: &str| {
                let mut v: Vec<String> = t.split('{').skip(1).map(|s| s.split('}').next().unwrap().to_string()).filter(|k| k != "Mouse").collect();
                v.sort();
                v
            };
            for t in &p.text {
                assert_eq!(keys(t), keys(p.text[0]), "{t}");
            }
        }
    }

    #[test]
    fn no_line_is_longer_than_the_page() {
        // (Without the game's font: a plain one, wider than it.)
        for s in SCHEMES {
            for t in all().flat_map(|p| p.text) {
                let lines = lay(t, TEXT, W, s);
                for l in &lines {
                    let (x, last) = l.last().unwrap();
                    assert!(x + last.width(TEXT) <= W + 3.0, "{t}");
                }
            }
        }
    }

    fn said(line: &[(f32, Part)]) -> String {
        line.iter().map(|(_, p)| if let Part::Text(t) = p { t.clone() } else { "#".into() }).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn where_lines_may_break() {
        let first = |t: &str, room| lay(t, TEXT, room, Scheme::Keyboard).iter().map(|l| said(l)).collect::<Vec<_>>();
        assert_eq!(first("aaaa bbbb {Reload}, cc", 1000.0), ["aaaa|bbbb|#|,|cc"]);
        assert_eq!(first("aaaa bbbb {Reload}, cc", 60.0), ["aaaa", "bbbb", "#|,|cc"]);
        // French: the sign stays with its word.
        assert_eq!(first("aaaa\u{a0}: b", 45.0), ["aaaa :", "b"]);
        // Chinese: between any two letters, but not before a full stop.
        assert_eq!(first("按住按住。", 36.0), ["按|住|按", "住|。"]);
        assert_eq!(first("Wesker按", 10.0), ["Wesker", "按"]);
    }

    #[test]
    fn clicks_on_the_page() {
        assert_eq!(pressed((NUMBER[0] + 3.0, NUMBER[1] + 5.0), true), Some(-1));
        assert_eq!(pressed((NUMBER[0] + 100.0, NUMBER[1] + 5.0), true), Some(1));
        assert_eq!(pressed((MID, 180.0), true), Some(1));
        assert_eq!(pressed((40.0, 60.0), true), None, "the list");
        assert_eq!(pressed((166.0, 60.0), true), None, "between the two");
    }

    #[test]
    fn no_box_on_language_while_options_leaves() {
        let b = |n: &str, enabled| Btn { name: n.into(), root: String::new(), kind: Kind::Button, enabled, rect: [0.0; 4], pics: Vec::new() };
        assert!(options_leaves(&[b("BtnSel1", false), b("BtnSel2", false), b("BtnSel4", true)]));
        assert!(!options_leaves(&[b("BtnSel1", true), b("BtnSel2", true), b("BtnSel4", true)]));
        assert!(!options_leaves(&[b("BtnSel1", false), b("BtnSel2", false), b("BtnSel3", true), b("BtnSel4", true)]));
    }

    #[test]
    fn everything_can_fade() {
        // (The outline has no opacity.)
        for s in SCHEMES {
            for (t, topic) in TOPICS.iter().enumerate() {
                for n in 0..pages(t) {
                    assert!(!page((t, n), s).iter().any(|u| matches!(u, Ui::Frame(..))), "{} {n}", topic.title[0]);
                }
            }
        }
    }
}
