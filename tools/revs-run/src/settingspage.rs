//! The "Recomp settings" page (approved 2026-12-26): full screen, frame rate,
//! overall volume and a reset, all used at once. It is the fourth entry of the
//! game's Options, and in player 1's pause (pauseui.rs). settings.rs keeps
//! the values.
//!
//! In Options the page is drawn into the game's own screen, in the place of
//! its entries (`draw`, as howto.rs); over a match it lies on the dimmed
//! picture (`ui`). While it is up (`up`) input.rs gives it the keys, the
//! controller and the pointer (`input`), and touch.rs the mouse's button
//! (`mouse`); nothing under it can be pressed.

use crate::actions::Act;
use crate::gfx::Ui;
use crate::lang::{pick, Word};
use crate::lyt::{Btn, Kind};
use crate::matchscr::pic;
use crate::notice::Scheme;
use crate::selector::{self, fitting, By};
use crate::settings::{self, From, Key, KEYS};
use crate::textures::Sheet;
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

type R = [f32; 4];

pub const TITLE: Word = ["Recomp settings", "Réglages du recomp", "Ajustes del recomp", "移植版设置", "移植版設定"];
const NAMES: [Word; 3] = [
    ["Full screen", "Plein écran", "Pantalla completa", "全屏", "全螢幕"],
    ["Frame rate", "Images par seconde", "Imágenes por segundo", "帧率", "幀率"],
    ["Overall volume", "Volume général", "Volumen general", "总音量", "總音量"],
];
const RESET_NAME: Word = ["Reset to defaults", "Valeurs par défaut", "Valores predeterminados", "恢复默认", "恢復預設"];
const ON: Word = ["ON", "OUI", "Sí", "ON", "ON"];
const OFF: Word = ["OFF", "NON", "No", "OFF", "OFF"];
/// Why a row is dimmed.
const LAUNCHER: Word = ["Set in RecompLauncher", "Défini dans RecompLauncher", "Definido en RecompLauncher", "由 RecompLauncher 设定", "由 RecompLauncher 設定"];
const START: Word = ["Set at start", "Défini au lancement", "Definido al iniciar", "启动时设定", "啟動時設定"];
const GAMING: Word = ["Always on in Gaming Mode", "Toujours activé en mode Jeu", "Siempre activa en el modo Juego", "游戏模式下始终开启", "遊戲模式下一律開啟"];
/// Started in a window from outside: the row can still be changed.
const WINDOW_LAUNCHER: Word = [
    "Starts in a window: set in RecompLauncher",
    "Démarre en fenêtre : défini dans RecompLauncher",
    "Empieza en ventana: definido en RecompLauncher",
    "以窗口启动：由 RecompLauncher 设定",
    "以視窗啟動：由 RecompLauncher 設定",
];
const WINDOW_START: Word = ["Starts in a window: set at start", "Démarre en fenêtre : défini au lancement", "Empieza en ventana: definido al iniciar", "以窗口启动：启动时设定", "以視窗啟動：啟動時設定"];
/// The line at the bottom, for the row with the box.
const ALT_ENTER: Word = if cfg!(target_os = "macos") {
    ["Option+Return switches too.", "Option+Retour aussi.", "También con Opción+Retorno.", "也可以按 Option+Return。", "也可以按 Option+Return。"]
} else {
    ["Alt+Enter switches too.", "Alt+Entrée aussi.", "También con Alt+Intro.", "也可以按 Alt+Enter。", "也可以按 Alt+Enter。"]
};
const FILL: Word = ["Fill the screen, or play in a window.", "Plein écran ou dans une fenêtre.", "A pantalla completa o en una ventana.", "全屏或窗口显示。", "全螢幕或視窗顯示。"];
const ORIGINAL: Word = [
    "20 is the original. The game's speed stays the same.",
    "20 est la valeur d'origine.|La vitesse du jeu ne change pas.",
    "20 es el valor original.|La velocidad del juego no cambia.",
    "原版为 20。游戏速度不变。",
    "原版為 20。遊戲速度不變。",
];
const TOGETHER: Word = ["Music and effects together.", "Musique et effets ensemble.", "Música y efectos a la vez.", "音乐和音效一起调整。", "音樂和音效一起調整。"];
const PUTS_BACK: Word = [
    "Puts every setting on this page back.",
    "Rétablit tous les réglages de cette page.",
    "Restablece todos los ajustes de esta página.",
    "恢复本页的所有设置。",
    "恢復本頁的所有設定。",
];
const FAILED: Word = [
    "Couldn't save. These settings last|until you close the game.",
    "Enregistrement impossible. Réglages valables|jusqu'à la fermeture du jeu.",
    "No se pudo guardar. Los ajustes durarán|hasta que cierres el juego.",
    "无法保存。这些设置在关闭游戏前有效。",
    "無法儲存。這些設定在關閉遊戲前有效。",
];

// ---- Places (points) ----

/// The rows: KEYS in their order, then "Reset to defaults".
const FULL: usize = 0;
const RATE: usize = 1;
const VOLUME: usize = 2;
const RESET: usize = 3;
const FIRST_Y: f32 = 64.0;
const STEP_Y: f32 = 44.0;
const H: f32 = 22.0;
const NAME_X: f32 = 28.0;
const NAME_W: f32 = 190.0;
/// The value line, and its arrow buttons.
const X: f32 = 236.0;
const W: f32 = 206.0;
const MID: f32 = X + W / 2.0;
const ARROW: f32 = 38.0;
const UNDER: f32 = 16.0;
const SWITCH_W: f32 = 104.0;
/// The slider: the knob's middle at 0 and at 100.
const BAR: [f32; 2] = [X + 6.0, 146.0];
const KNOB: [f32; 2] = [252.0, 378.0];
const RESET_AT: R = [145.0, 202.0, 190.0, 28.0];
/// The page over a match: its window.
const WINDOW: R = [8.0, 22.0, 464.0, 262.0];
/// The entry in Options: its plate and the selection box.
const PLATE: R = [115.0, 208.0, 250.0, 28.0];
const PLATE_BOX: R = [110.0, 200.0, 260.0, 44.0];
/// Its name in the button list.
pub const ENTRY: &str = "PortRecompSettings";

const PEACH: [f32; 4] = [0.933, 0.808, 0.718, 1.0];
const GREEN: [f32; 4] = [0.624, 0.906, 0.812, 1.0];
const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
const GREY: [f32; 4] = [0.808, 0.808, 0.808, 1.0];
const DIM: [f32; 4] = [0.55, 0.62, 0.60, 1.0];
const SOFT: [f32; 4] = [0.70, 0.78, 0.76, 1.0];
const WARN: [f32; 4] = [1.0, 0.72, 0.62, 1.0];
/// What can't be changed: the switch's art.
const DARK: [f32; 4] = [0.55, 0.55, 0.55, 0.8];

const FADE: f64 = 0.15;
/// One step of the volume, by key and by drag.
const VOLUME_STEP: i32 = 5;
/// Held up / down, and left / right on the slider (s).
const ROW_REPEAT: (f64, f64) = (0.4, 0.15);
const VOLUME_REPEAT: (f64, f64) = (0.22, 0.055);
/// The game's sounds: a value changes, a button.
const SE_CHANGE: u32 = 9;
const SE_BUTTON: u32 = 3;

// ---- What a row can do ----

/// The settings as the page shows them.
#[derive(Clone, Copy, PartialEq, Debug)]
struct View {
    /// (Full screen: the window now, whatever it started as.)
    values: [i32; 3],
    given: [Option<(i32, From)>; 3],
    /// Steam's Gaming Mode: always full screen.
    gaming: bool,
    /// The last change couldn't be written.
    failed: bool,
}

impl View {
    /// The row can be changed: the box goes there.
    fn enabled(&self, row: usize) -> bool {
        match row {
            FULL => !self.gaming,
            RESET => (FULL..RESET).any(|r| self.resets(r) && self.values[r] != KEYS[r].default()),
            _ => self.given[row].is_none(),
        }
    }

    /// Reset is for this row too: no start option sets it.
    fn resets(&self, row: usize) -> bool {
        self.enabled(row) && self.given[row].is_none()
    }

    fn first(&self) -> Option<usize> {
        (FULL..=RESET).find(|&r| self.enabled(r))
    }

    /// The next one above (-1) or below (1).
    fn next(&self, row: usize, d: i32) -> Option<usize> {
        if d < 0 { (FULL..row).rev().find(|&r| self.enabled(r)) } else { (row + 1..=RESET).find(|&r| self.enabled(r)) }
    }

    /// The row's value one step to the left (-1) or right (1). The switch's
    /// knob goes there, as on the game's pages: left is ON.
    fn stepped(&self, row: usize, d: i32) -> i32 {
        let v = self.values[row];
        match row {
            FULL => (d < 0) as i32,
            VOLUME => {
                // (From 63: 65 or 60.)
                let at = if d > 0 { v.div_euclid(VOLUME_STEP) } else { (v + VOLUME_STEP - 1).div_euclid(VOLUME_STEP) };
                ((at + d) * VOLUME_STEP).clamp(0, 100)
            }
            _ => {
                let all = KEYS[row].values();
                let at = all.iter().position(|&x| x == v).unwrap_or(0) as i32;
                all[(at + d).clamp(0, all.len() as i32 - 1) as usize]
            }
        }
    }

    /// Enter, A or a click on the value: the other side, the next one (round
    /// at the end). The slider has none.
    fn chosen(&self, row: usize) -> i32 {
        match row {
            FULL => 1 - self.values[FULL],
            RATE if self.stepped(RATE, 1) == self.values[RATE] => KEYS[RATE].values()[0],
            RATE => self.stepped(RATE, 1),
            _ => self.values[row],
        }
    }

    /// The small line under the value.
    fn note(&self, row: usize) -> Option<&'static Word> {
        match (row, self.given[row]) {
            (FULL, _) if self.gaming => Some(&GAMING),
            (FULL, Some((0, From::Launcher))) => Some(&WINDOW_LAUNCHER),
            (FULL, Some((0, From::Start))) => Some(&WINDOW_START),
            (FULL, _) | (_, None) => None,
            (_, Some((_, From::Launcher))) => Some(&LAUNCHER),
            (_, Some((_, From::Start))) => Some(&START),
        }
    }

    fn line(&self, row: Option<usize>, scheme: Scheme) -> Option<&'static Word> {
        if self.failed {
            return Some(&FAILED);
        }
        Some(match row? {
            FULL if scheme == Scheme::Controller => &FILL,
            FULL => &ALT_ENTER,
            RATE => &ORIGINAL,
            VOLUME => &TOGETHER,
            _ => &PUTS_BACK,
        })
    }
}

fn acts(row: Option<usize>) -> Vec<Act> {
    match row {
        None => vec![Act::Back],
        Some(FULL) => vec![Act::Move, Act::Change, Act::Select, Act::Back],
        Some(RESET) => vec![Act::Move, Act::Select, Act::Back],
        Some(_) => vec![Act::Move, Act::Change, Act::Back],
    }
}

// ---- What is open ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Options,
    Pause,
}

/// What is held down now.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Held {
    /// D-pad, left stick, arrows, W A S D.
    pub dir: (i32, i32),
    /// Q / E, LB / RB.
    pub turn: i32,
    pub ok: bool,
    pub back: bool,
}

struct State {
    /// Where it was opened, while it is up.
    open: Option<Place>,
    /// The last one (it fades out there), and how solid it is.
    shown: Place,
    alpha: f32,
    now: f64,
    /// The row with the box.
    row: Option<usize>,
    view: View,
    scheme: Scheme,
    /// What was held at the last look; None: just opened (what is held then
    /// does nothing until it is let go).
    was: Option<Held>,
    /// The next step of what is held, up / down and left / right.
    repeat: (f64, f64),
    /// The slider's knob is in the mouse's hand.
    drag: bool,
    /// The window's state as last seen, and the one asked for.
    full: Option<bool>,
    want_full: Option<bool>,
}

const NEVER: f64 = f64::INFINITY;
const VIEW: View = View { values: [1, 60, 100], given: [None; 3], gaming: false, failed: false };
static STATE: Mutex<State> = Mutex::new(State {
    open: None,
    shown: Place::Options,
    alpha: 0.0,
    now: 0.0,
    row: None,
    view: VIEW,
    scheme: Scheme::Keyboard,
    was: None,
    repeat: (NEVER, NEVER),
    drag: false,
    full: None,
    want_full: None,
});

pub fn open(place: Place) {
    let mut s = STATE.lock().unwrap();
    if s.open.is_some() {
        return;
    }
    (s.open, s.shown, s.was, s.repeat, s.drag) = (Some(place), place, None, (NEVER, NEVER), false);
    look(&mut s);
    s.row = s.view.first();
    drop(s);
    crate::split::sound(SE_BUTTON);
    println!("recomp settings: open from {place:?}");
}

impl State {
    fn close(&mut self) {
        (self.open, self.drag) = (None, false);
        selector::lift(By::Key);
        selector::lift(By::Mouse);
        settings::write_now();
        println!("recomp settings: closed");
    }

    /// The box stays on a row that can be changed.
    fn settle(&mut self) {
        if !self.row.is_some_and(|r| self.view.enabled(r)) {
            self.row = self.view.first();
        }
    }

    /// Row `r` gets `v`, used at once. True: it was another.
    fn set(&mut self, r: usize, v: i32) -> bool {
        if v == self.view.values[r] || !self.view.enabled(r) {
            return false;
        }
        if r == FULL {
            // (`update` does it, and notes it as for Alt+Enter.)
            self.want_full = Some(v != 0);
        } else {
            settings::set(KEYS[r], v, self.now);
            settings::apply(KEYS[r]);
        }
        println!("recomp settings: {:?} {} -> {v}", KEYS[r], self.view.values[r]);
        self.view.values[r] = v;
        true
    }

    /// The same by a key, a click or the wheel, with its sound. (The sound
    /// comes after: for the volume it is the sample.)
    fn change(&mut self, r: usize, v: i32) -> bool {
        let changed = self.set(r, v);
        if changed {
            crate::split::sound(SE_CHANGE);
        }
        changed
    }

    fn choose(&mut self, r: usize) {
        if r != RESET {
            let v = self.view.chosen(r);
            self.change(r, v);
        } else if self.view.enabled(RESET) {
            let v = self.view;
            for r in (FULL..RESET).filter(|&r| v.resets(r)) {
                self.set(r, KEYS[r].default());
            }
            crate::split::sound(SE_CHANGE);
            self.settle();
        }
    }

    fn step(&mut self, r: usize, d: i32, by: By) {
        let v = self.view.stepped(r, d);
        if self.change(r, v) && r == RATE {
            selector::light(ENTRY, d, by);
        }
    }
}

/// The settings, looked at again.
fn look(s: &mut State) {
    let mut values = KEYS.map(settings::value);
    values[FULL] = s.want_full.or(s.full).unwrap_or(values[FULL] != 0) as i32;
    s.view = View { values, given: KEYS.map(settings::given), gaming: crate::syslang::gaming_mode(), failed: settings::failed() };
}

/// Each pass, before the input: puts full screen to use and notes it (also
/// from Alt+Enter), writes what waits, fades. True: the page is up.
pub fn update(h: &mut Host, now: f64) -> bool {
    settings::tick(now);
    let mut s = STATE.lock().unwrap();
    let dt = (now - s.now).clamp(0.0, 0.1);
    s.now = now;
    let window = h.gfx.as_mut().map(|g| &mut g.window).filter(|_| crate::split::child().is_none());
    if let Some(w) = window {
        if s.want_full.take().is_some_and(|want| want != w.full_screen()) {
            w.toggle_fullscreen();
        }
        let full = w.full_screen();
        if s.full.is_some_and(|was| was != full) && !crate::syslang::gaming_mode() {
            settings::set(Key::FullScreen, full as i32, now);
            println!("recomp settings: full screen {}", if full { "on" } else { "off" });
        }
        s.full = Some(full);
        s.scheme = crate::notice::scheme(w.pad_count());
    }
    // The pause under it is over, or it asks something else now.
    if s.open == Some(Place::Pause) && !crate::pauseui::player_1s_menu() {
        s.close();
    }
    if s.open.is_some() {
        look(&mut s);
        s.settle();
    }
    let step = (dt / FADE) as f32;
    s.alpha = if s.open.is_some() { (s.alpha + step).min(1.0) } else { (s.alpha - step).max(0.0) };
    s.open.is_some()
}

/// It has the keys and the pointer.
pub fn up() -> bool {
    STATE.lock().unwrap().open.is_some()
}

/// It is up over Options: the middle of its entry there. The box is on it
/// when the page closes, also after it was opened with the mouse.
pub fn entry() -> Option<(f32, f32)> {
    let [x, y, w, h] = PLATE_BOX;
    (STATE.lock().unwrap().open == Some(Place::Options)).then_some((x + w / 2.0, y + h / 2.0))
}

/// How much of the pause's menu it covers (0-1).
pub fn over_pause() -> f32 {
    let s = STATE.lock().unwrap();
    if s.shown == Place::Pause { s.alpha } else { 0.0 }
}

/// The input of one pass while it is up. `pointer`: where it moved to.
/// Returns the actions bar.
pub fn input(held: Held, wheel: i32, pointer: Option<(f32, f32)>, focused: bool) -> Vec<Act> {
    let mut s = STATE.lock().unwrap();
    let s = &mut *s;
    // Just opened: what is held is from before.
    let was = s.was.replace(held).unwrap_or(held);
    s.drag &= focused;
    if s.drag {
        s.repeat = (NEVER, NEVER);
        return acts(s.row);
    }
    if let Some(r) = pointer.and_then(row_at).filter(|&r| s.view.enabled(r)) {
        s.row = Some(r);
    }
    let y = held.dir.1;
    let due = |now: f64, fresh: bool, next: &mut f64, (first, then): (f64, f64)| {
        let go = fresh || now >= *next;
        if go {
            *next = now + if fresh { first } else { then };
        }
        go
    };
    if y != 0 && due(s.now, y != was.dir.1, &mut s.repeat.0, ROW_REPEAT) {
        s.row = s.row.and_then(|r| s.view.next(r, y)).or(s.row);
    }
    if y == 0 {
        s.repeat.0 = NEVER;
    }
    // Up and down win over left and right, which then have to be let go.
    let side = |h: &Held| if h.dir.0 != 0 { h.dir.0 } else { h.turn };
    let x = side(&held);
    if x == 0 {
        selector::lift(By::Key);
    }
    if x == 0 || y != 0 {
        s.repeat.1 = NEVER;
    } else if let Some(r) = s.row.filter(|&r| r != RESET) {
        let fresh = x != side(&was);
        if (r == VOLUME || fresh) && due(s.now, fresh, &mut s.repeat.1, VOLUME_REPEAT) {
            s.step(r, x, By::Key);
        }
    }
    if let Some(r) = s.row.filter(|&r| wheel != 0 && r != RESET) {
        s.step(r, wheel.signum(), By::Wheel);
    }
    if held.back && !was.back {
        crate::split::sound(SE_BUTTON);
        s.close();
    } else if held.ok && !was.ok {
        if let Some(r) = s.row {
            s.choose(r);
        }
    }
    acts(s.row)
}

/// The mouse's left button (`phase` 0 down, 1 moves, 3 up).
pub fn mouse(phase: u32, at: (f32, f32)) {
    let mut s = STATE.lock().unwrap();
    let s = &mut *s;
    match phase {
        0 => {
            let Some(r) = row_at(at).filter(|&r| s.view.enabled(r)) else { return };
            s.row = Some(r);
            if !within(value_at(r), at) {
                return;
            }
            match r {
                VOLUME => s.drag = at.0 < BAR[0] + BAR[1],
                RATE => match selector::part(value_at(r), ARROW, at) {
                    Some(0) | None => s.choose(r),
                    Some(d) => s.step(r, d, By::Mouse),
                },
                _ => s.choose(r),
            }
        }
        3 => {
            if s.drag {
                s.set_volume(at.0);
            }
            s.drag = false;
            selector::lift(By::Mouse);
            return;
        }
        _ => {}
    }
    if s.drag {
        s.set_volume(at.0);
    }
}

impl State {
    fn set_volume(&mut self, x: f32) {
        self.change(VOLUME, volume_at(x));
    }
}

/// The volume with the knob's middle at `x`.
fn volume_at(x: f32) -> i32 {
    let v = (x - KNOB[0]) / (KNOB[1] - KNOB[0]) * (100 / VOLUME_STEP) as f32;
    (v.round() as i32 * VOLUME_STEP).clamp(0, 100)
}

fn within([x, y, w, h]: R, p: (f32, f32)) -> bool {
    (x..x + w).contains(&p.0) && (y..y + h).contains(&p.1)
}

fn row_y(row: usize) -> f32 {
    FIRST_Y + STEP_Y * row as f32
}

/// Where the box goes: around the value, or the Reset plate.
fn value_at(row: usize) -> R {
    match row {
        FULL => [MID - SWITCH_W / 2.0, row_y(FULL), SWITCH_W, H],
        RESET => RESET_AT,
        _ => [X, row_y(row), W, H],
    }
}

/// The row at a point: its name counts too.
fn row_at(p: (f32, f32)) -> Option<usize> {
    if within(RESET_AT, p) {
        return Some(RESET);
    }
    (FULL..RESET).find(|&r| within([NAME_X, row_y(r) - 2.0, X + W - NAME_X, H + 4.0], p))
}

/// The selection box.
pub fn focus() -> Option<R> {
    STATE.lock().unwrap().row.map(value_at)
}

// ---- Drawing ----

/// Text sizes in Chinese (its letters fill more of the line). As large as in
/// the approved picture, next to the game's own entries.
fn sized(size: f32) -> f32 {
    if crate::lang::chinese() { (size * 0.88 * 2.0).round() / 2.0 } else { size }
}

fn centred(text: &str, c: (f32, f32), size: f32, room: f32, colour: [f32; 4]) -> Ui {
    let size = fitting(text, size, room);
    Ui::Label((c.0 - crate::gfx::label_width(text, size) / 2.0, c.1), text.into(), size, colour)
}

fn switch(ui: &mut Vec<Ui>, on: bool, live: bool) {
    let [x, y, w, _] = value_at(FULL);
    let (tint, text) = if live { ([1.0; 4], GREY) } else { (DARK, DIM) };
    ui.push(pic(Sheet::Plates, [134.5, 268.5, 126.0, 26.5], [x, y - 0.5, w, H + 1.0], tint));
    let knob = w * 0.52;
    let kx = if on { x } else { x + w - knob };
    ui.push(pic(Sheet::Plates, [432.0, 436.0, 72.5, 26.0], [kx, y - 0.5, knob, H + 1.0], tint));
    let middle = if on { x + knob + (w - knob) / 2.0 - 1.0 } else { x + (w - knob) / 2.0 + 1.0 };
    ui.push(centred(pick(if on { &ON } else { &OFF }), (middle, y + H / 2.0 - 0.3), 20.0, w - knob - 4.0, text));
}

fn value_line(ui: &mut Vec<Ui>, view: &View, row: usize) {
    let [x, y, w, h] = value_at(row);
    let text = if row == VOLUME { format!("{} %", view.values[row]) } else { view.values[row].to_string() };
    let live = view.enabled(row);
    if live {
        selector::strip(ui, [x + ARROW - UNDER, y, w - 2.0 * (ARROW - UNDER), h], 1.0);
        for (i, d) in [-1, 1].into_iter().enumerate() {
            let there = view.stepped(row, d) != view.values[row];
            ui.push(selector::arrow(i, [x + i as f32 * (w - ARROW), y, ARROW, h], there, selector::lit(ENTRY) == Some(d)));
        }
    } else {
        selector::strip(ui, [x + 6.0, y, w - 12.0, h], 0.6);
    }
    ui.push(centred(&text, (MID, y + h / 2.0 - 0.2), 21.0, w - 2.0 * ARROW - 2.0, if live { GREY } else { DIM }));
}

fn slider(ui: &mut Vec<Ui>, v: i32) {
    let y = row_y(VOLUME);
    ui.push(pic(Sheet::Windows, [12.0, 457.0, 160.0, 28.0], [BAR[0], y - 1.0, BAR[1], H + 2.0], [1.0; 4]));
    let kx = KNOB[0] + (KNOB[1] - KNOB[0]) * v as f32 / 100.0;
    ui.push(pic(Sheet::Plates, [469.0, 97.0, 33.0, 27.5], [kx - 12.5, y - 0.5, 25.0, H + 1.0], [1.0; 4]));
    ui.push(centred(&format!("{v} %"), (X + 180.0, y + H / 2.0 - 0.2), 21.0, 52.0, GREY));
}

/// The rows and the line under them.
fn rows(view: &View, row: Option<usize>, scheme: Scheme) -> Vec<Ui> {
    let mut ui = Vec::new();
    for r in FULL..RESET {
        let (y, live) = (row_y(r), view.enabled(r));
        selector::strip(&mut ui, [NAME_X, y, NAME_W, H], if live { 1.0 } else { 0.55 });
        let name = pick(&NAMES[r]);
        let size = fitting(name, sized(22.0), NAME_W - 28.0);
        ui.push(Ui::Label((NAME_X + 16.0, y + H / 2.0 - 0.2), name.into(), size, if live { GREY } else { DIM }));
        match r {
            FULL => switch(&mut ui, view.values[FULL] != 0, live),
            VOLUME if live => slider(&mut ui, view.values[VOLUME]),
            _ => value_line(&mut ui, view, r),
        }
        if let Some(note) = view.note(r) {
            ui.push(centred(pick(note), (MID, y + H + 6.3), if crate::lang::chinese() { 11.5 } else { 13.0 }, W + 24.0, SOFT));
        }
    }
    let live = view.enabled(RESET);
    ui.push(if live { pic(Sheet::Plates, [60.0, 102.0, 250.0, 28.0], RESET_AT, [1.0; 4]) } else { pic(Sheet::Windows, [212.0, 191.0, 253.0, 28.0], RESET_AT, [1.0, 1.0, 1.0, 0.6]) });
    ui.push(centred(pick(&RESET_NAME), (240.0, RESET_AT[1] + RESET_AT[3] / 2.0 - 0.3), sized(23.0), 168.0, if live { GREEN } else { DIM }));
    if let Some(text) = view.line(row, scheme) {
        let lines: Vec<&str> = pick(text).split('|').collect();
        let first = 258.0 - 8.5 * (lines.len() as f32 - 1.0);
        for (i, t) in lines.into_iter().enumerate() {
            ui.push(centred(t, (240.0, first + 17.0 * i as f32), if crate::lang::chinese() { 15.0 } else { 18.0 }, 420.0, if view.failed { WARN } else { WHITE }));
        }
    }
    ui
}

/// The list's window, wider than its art: both ends as they are, the middle
/// repeated, mirrored each time (no seam).
fn window([x, y, w, h]: R, solid: f32) -> Vec<Ui> {
    /// How much of a window 300 wide each end is, and the middle's part of it.
    const END: f32 = 150.0;
    const PART: [f32; 2] = [60.0, 90.0];
    let own = crate::matchscr::back(0.0, 0.0, 2.0 * END, h, [1.0, 1.0, 1.0, solid], [0.0; 3]);
    let mut ui = Vec::new();
    // The part of the 300 wide one from `from` on, `wide`, drawn at `to`.
    let mut copy = |from: f32, wide: f32, to: f32, mirrored: bool| {
        for u in &own {
            let Ui::Pic { sheet, src, at, colour, .. } = u else { continue };
            let (l, r) = (at[0].max(from), (at[0] + at[2]).min(from + wide));
            if r <= l {
                continue;
            }
            let k = src[2] / at[2];
            let mut s = [src[0] + (l - at[0]) * k, src[1], (r - l) * k, src[3]];
            let mut dx = l - from;
            if mirrored {
                (s[0], s[2], dx) = (s[0] + s[2], -s[2], from + wide - r);
            }
            ui.push(pic(*sheet, s, [x + to + dx, y + at[1], r - l, at[3]], *colour));
        }
    };
    copy(0.0, END, 0.0, false);
    let (mut at, mut mirrored) = (END, true);
    while at < w - END {
        let wide = PART[1].min(w - END - at);
        // (The last one is cut where it ends.)
        copy(if mirrored { PART[0] + PART[1] - wide } else { PART[0] }, wide, at, mirrored);
        (at, mirrored) = (at + wide, !mirrored);
    }
    copy(END, END, w - END, false);
    ui
}

/// The page over the match (the pause's dim is under it: pauseui.rs).
pub fn ui() -> Vec<Ui> {
    let s = STATE.lock().unwrap();
    if s.shown != Place::Pause || s.alpha <= 0.0 {
        return Vec::new();
    }
    let mut ui = window(WINDOW, 0.95);
    ui.push(centred(pick(&TITLE), (240.0, 43.0), if crate::lang::chinese() { 22.5 } else { 25.0 }, 290.0, PEACH));
    ui.extend(rows(&s.view, s.row, s.scheme));
    ui.into_iter().map(|u| u.faded(s.alpha)).collect()
}

/// The button list as the port shows it: Options has the fourth entry, that
/// opens and closes with the game's own.
pub fn fix(mut btns: Vec<Btn>) -> Vec<Btn> {
    if !crate::lyt::options_up() {
        return btns;
    }
    if let Some(first) = btns.iter().find(|b| b.name == "BtnSel1") {
        let (enabled, root) = (first.enabled, first.root.clone());
        btns.push(Btn { name: ENTRY.into(), root, kind: Kind::Button, enabled, rect: PLATE_BOX, pics: Vec::new() });
    }
    btns
}

/// The mouse goes down on the entry: the page opens.
pub fn press(at: (f32, f32)) -> bool {
    let on = within(PLATE_BOX, at) && fix(crate::lyt::raw_buttons()).iter().any(|b| b.name == ENTRY && b.enabled);
    if on {
        open(Place::Options);
    }
    on
}

/// Options' parts the page takes the place of: the entries, "?" and the title.
const PARTS: [&str; 5] = ["BtnSel1", "BtnSel2", "BtnSel4", "BtnHelp", "MessHead"];
static DRAWING: AtomicBool = AtomicBool::new(false);

/// Part `o` and all in it: how solid, and whether it is drawn.
fn under(h: &Host, o: u32, depth: u32, out: &mut Vec<(u32, u32, u8)>) {
    if o == 0 || depth > 16 {
        return;
    }
    out.push((o, h.rd32(o + 0x4c), h.rd8(o + 0x51)));
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids != 0 && n < 256 {
        (0..n).for_each(|i| under(h, h.rd32(kids + 4 * i), depth + 1, out));
    }
}

/// Called with each layout root before it is drawn (main.rs). True: drawn
/// here (Options, with the port's entry or the page).
pub fn draw(h: &Host, c: &mut Cpu) -> bool {
    let root = c.r[0];
    if DRAWING.load(Relaxed) || !crate::lyt::is_options(root) || h.rd8(root + 0x51) == 0 {
        return false;
    }
    let (page, t) = {
        let s = STATE.lock().unwrap();
        let t = if s.shown == Place::Options { s.alpha } else { 0.0 };
        (if t > 0.0 { rows(&s.view, s.row, s.scheme) } else { Vec::new() }, t)
    };
    // One goes as the other comes. (+0x4c: how solid a part is, of 255; a
    // button's pictures don't follow the button's. +0x51: it is drawn.)
    let tops: Vec<u32> = PARTS.iter().filter_map(|n| crate::lyt::find(h, root, n, 0)).collect();
    let mut parts = Vec::new();
    if t > 0.0 {
        tops.iter().for_each(|&o| under(h, o, 0, &mut parts));
    }
    for &(o, a, _) in &parts {
        h.wr32(o + 0x4c, (a as f32 * (1.0 - t)) as u32);
        if t >= 1.0 {
            h.wr8(o + 0x51, 0);
        }
    }
    DRAWING.store(true, Relaxed);
    crate::guest_call(c, crate::lyt::DRAW, &[root]);
    DRAWING.store(false, Relaxed);
    for (o, a, drawn) in parts {
        h.wr32(o + 0x4c, a);
        h.wr8(o + 0x51, drawn);
    }
    let (head, size) = ((240.0, 22.5), if crate::lang::chinese() { 22.5 } else { 25.0 });
    let entry = [pic(Sheet::Plates, [60.0, 102.0, 250.0, 28.0], PLATE, [1.0; 4]), centred(pick(&TITLE), (240.0, PLATE[1] + PLATE[3] / 2.0), size, 226.0, GREEN)];
    let mut ui: Vec<Ui> = entry.into_iter().map(|u| u.faded(1.0 - t)).collect();
    if t > 0.0 {
        ui.push(centred(pick(&TITLE), head, size, 290.0, PEACH).faded(t));
        ui.extend(page.into_iter().map(|u| u.faded(t)));
    }
    let solid = h.rd32(root + 0x4c).min(255) as f32 / 255.0;
    let ui: Vec<Ui> = ui.into_iter().map(|u| u.faded(solid)).collect();
    // SAFETY: the game's thread, its GL context current, inside its drawing.
    unsafe { crate::gfx::draw_in_game(&ui) };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_goes_over_what_can_be_changed() {
        let v = VIEW;
        // All at their defaults: no Reset. No wrapping round.
        assert_eq!((v.first(), v.next(FULL, -1), v.next(RATE, 1), v.next(VOLUME, 1)), (Some(FULL), None, Some(VOLUME), None));
        let mut v = View { values: [1, 40, 100], ..VIEW };
        assert_eq!((v.next(VOLUME, 1), v.next(RESET, -1), v.next(RESET, 1)), (Some(RESET), Some(VOLUME), None));
        // Set from outside: passed over; only those off their default: no Reset.
        v.given[RATE] = Some((40, From::Launcher));
        assert_eq!((v.next(FULL, 1), v.next(VOLUME, -1), v.enabled(RESET)), (Some(VOLUME), Some(FULL), false));
        v.gaming = true;
        assert_eq!((v.first(), v.next(VOLUME, -1)), (Some(VOLUME), None));
        v.given[VOLUME] = Some((100, From::Start));
        assert_eq!(v.first(), None);
        assert_eq!(acts(None), [Act::Back]);
        // A window from outside: the row works, Reset leaves it.
        let v = View { values: [0, 60, 100], given: [Some((0, From::Launcher)), None, None], ..VIEW };
        assert!(v.enabled(FULL) && !v.enabled(RESET) && v.note(FULL) == Some(&WINDOW_LAUNCHER));
    }

    #[test]
    fn steps() {
        let mut v = VIEW;
        assert_eq!((v.stepped(FULL, -1), v.stepped(FULL, 1), v.chosen(FULL)), (1, 0, 0));
        assert_eq!((v.stepped(RATE, 1), v.stepped(RATE, -1), v.chosen(RATE)), (60, 40, 20));
        assert_eq!((v.stepped(VOLUME, 1), v.stepped(VOLUME, -1), v.chosen(VOLUME)), (100, 95, 100));
        v.values = [0, 20, 63];
        assert_eq!((v.chosen(FULL), v.stepped(RATE, -1), v.chosen(RATE)), (1, 20, 40));
        assert_eq!((v.stepped(VOLUME, 1), v.stepped(VOLUME, -1)), (65, 60));
        assert_eq!([240.0, 252.0, 315.0, 317.0, 378.0, 400.0].map(volume_at), [0, 0, 50, 50, 100, 100]);
    }

    #[test]
    fn a_press_lands_on_what_is_drawn() {
        assert_eq!(row_at((40.0, 70.0)), Some(FULL));
        assert_eq!(row_at((300.0, 119.0)), Some(RATE));
        assert_eq!(row_at((300.0, 100.0)), None);
        assert_eq!(row_at((150.0, 210.0)), Some(RESET));
        assert_eq!(selector::part(value_at(RATE), ARROW, (240.0, 115.0)), Some(-1));
        assert_eq!(selector::part(value_at(RATE), ARROW, (339.0, 115.0)), Some(0));
        assert_eq!(selector::part(value_at(RATE), ARROW, (439.0, 115.0)), Some(1));
    }

    /// The keys (the one test that uses the shared state).
    #[test]
    fn keys() {
        let _one = selector::ONE_BY_ONE.lock().unwrap_or_else(|e| e.into_inner());
        settings::start(None, Default::default());
        let at = |t: f64| {
            let mut s = STATE.lock().unwrap();
            s.now = t;
            look(&mut s);
        };
        let press = |t: f64, held: Held| {
            at(t);
            input(held, 0, None, true);
            STATE.lock().unwrap().view.values
        };
        let row = || STATE.lock().unwrap().row;
        let dir = |x, y| Held { dir: (x, y), ..Held::default() };
        STATE.lock().unwrap().full = Some(true);
        open(Place::Options);
        assert_eq!(row(), Some(FULL));
        // Held from before: nothing until it is let go.
        press(0.0, Held { ok: true, back: true, ..dir(0, 1) });
        press(3.0, Held { ok: true, back: true, ..dir(0, 1) });
        assert!(up() && row() == Some(FULL));
        press(3.1, Held::default());
        press(3.2, dir(0, 1));
        assert_eq!(row(), Some(RATE));
        press(3.3, Held::default());
        // One step a press on the frame rate, however long.
        assert_eq!(press(3.4, dir(-1, 0))[RATE], 40);
        assert_eq!(press(5.0, dir(-1, 0))[RATE], 40);
        // Up / down win; what was held to the side has to be let go.
        press(5.1, dir(-1, 1));
        assert_eq!(row(), Some(VOLUME));
        assert_eq!(press(5.2, dir(-1, 0))[VOLUME], 100);
        press(9.0, dir(-1, 0));
        press(9.1, Held::default());
        // The slider goes on: at 0.22 s, then every 0.055 s.
        let q = Held { turn: -1, ..Held::default() };
        assert_eq!([10.0, 10.2, 10.23, 10.25, 10.29].map(|t| press(t, q)[VOLUME]), [95, 95, 90, 90, 85]);
        press(11.0, Held::default());
        // A drag keeps its value when the window loses the focus.
        mouse(0, (315.0, 160.0));
        mouse(1, (329.0, 170.0));
        at(11.1);
        input(Held::default(), 0, None, false);
        mouse(1, (400.0, 170.0));
        assert_eq!(press(11.2, Held::default())[VOLUME], 60);
        // Reset: all of them, and the box is on a row that can be changed.
        press(11.3, dir(0, 1));
        assert_eq!(row(), Some(RESET));
        press(11.4, Held { ok: true, ..Held::default() });
        assert_eq!((press(11.5, Held::default()), row()), ([1, 60, 100], Some(FULL)));
        press(11.6, Held { back: true, ..Held::default() });
        assert!(!up());
    }

    #[test]
    fn words_are_there_in_every_language() {
        for w in NAMES.iter().chain([&TITLE, &RESET_NAME, &ON, &OFF, &LAUNCHER, &START, &GAMING, &WINDOW_LAUNCHER, &WINDOW_START, &ALT_ENTER, &FILL, &TOGETHER, &PUTS_BACK]) {
            crate::lang::tests::check(w);
        }
        for w in [&ORIGINAL, &FAILED] {
            crate::lang::tests::check(w);
        }
    }

    #[test]
    fn the_wide_window_has_no_holes() {
        let ui = window(WINDOW, 1.0);
        let top: Vec<[f32; 4]> = ui.iter().filter_map(|u| if let Ui::Pic { at, .. } = u { Some(*at) } else { None }).filter(|r| r[1] == WINDOW[1]).collect();
        let mut x = WINDOW[0];
        for r in &top {
            assert!((r[0] - x).abs() < 0.01, "{top:?}");
            x = r[0] + r[2];
        }
        assert!((x - WINDOW[0] - WINDOW[2]).abs() < 0.01);
    }
}
