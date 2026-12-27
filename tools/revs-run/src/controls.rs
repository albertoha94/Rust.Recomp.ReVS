//! The controls picture: F2 in a match, or "Controls" on its pause menu,
//! shows how to play with the control scheme in use (notice.rs): a drawing
//! of the controller with a line from each button to what it does, or of the
//! keyboard and mouse with the keys used lit and a list of them. Drawn by
//! the port in the actions bar's style (no game pictures). It fades in and
//! out, and crossfades when the scheme changes while it is up.
//!
//! Also the round icons at the top of a match with their keys (`icons`): the
//! leaderboard's, left of the pause button.

use crate::actions::{keycap, pad_prompt, Pad, PROMPT};
use crate::controls_art::Art;
use crate::gfx::{label_width, Ui};
use crate::lang::{pick, Word};
use crate::notice::Scheme;
use crate::pads::Kind;
use std::sync::Mutex;

/// Fade time (seconds).
const FADE: f32 = 0.2;

struct State {
    /// Asked to show.
    shown: bool,
    /// Opacity of each scheme's picture (`Scheme::all`: the keyboard, each
    /// kind of controller).
    alpha: [f32; 5],
    /// Time of the last frame (seconds).
    last: f64,
}

static STATE: Mutex<State> = Mutex::new(State { shown: false, alpha: [0.0; 5], last: 0.0 });

/// Shows the picture, or hides it if shown.
pub fn toggle() {
    let mut s = STATE.lock().unwrap();
    s.shown = !s.shown;
}

/// Asked to show (not one that is fading out).
pub fn shown() -> bool {
    STATE.lock().unwrap().shown
}

/// The picture is on screen (or fading).
pub fn visible() -> bool {
    let s = STATE.lock().unwrap();
    s.shown || s.alpha.iter().any(|&a| a > 0.0)
}

/// How solid it is (0: not there).
pub fn solid() -> f32 {
    let s = STATE.lock().unwrap();
    s.alpha.iter().copied().fold(0.0, f32::max)
}

/// Hides it (fading out).
pub fn hide() {
    STATE.lock().unwrap().shown = false;
}

/// The picture to draw this frame (nothing once faded out).
pub fn frame(now: f64, scheme: Scheme) -> Vec<Ui> {
    let mut s = STATE.lock().unwrap();
    let dt = if s.last == 0.0 { 0.0 } else { (now - s.last).clamp(0.0, 0.1) as f32 };
    s.last = now;
    let step = dt / FADE;
    for (i, sch) in Scheme::all().into_iter().enumerate() {
        let target = if s.shown && sch == scheme { 1.0 } else { 0.0 };
        let a = &mut s.alpha[i];
        *a = if *a < target { (*a + step).min(target) } else { (*a - step).max(target) };
    }
    let plate = s.alpha.iter().copied().fold(0.0, f32::max);
    if plate <= 0.0 {
        return Vec::new();
    }
    let mut ui: Vec<Ui> = panel().into_iter().map(|u| u.faded(plate)).collect();
    for (i, sch) in Scheme::all().into_iter().enumerate() {
        if s.alpha[i] > 0.0 {
            let body = match sch {
                Scheme::Keyboard => keyboard(),
                Scheme::Controller(kind) => controller(kind),
            };
            ui.extend(body.into_iter().map(|u| u.faded(s.alpha[i])));
        }
    }
    ui
}

const TEAL: [f32; 4] = [0.33, 0.78, 0.68, 1.0];
const TEAL_HI: [f32; 4] = [0.66, 0.97, 0.88, 1.0];
const INK: [f32; 4] = [0.02, 0.07, 0.07, 1.0];
const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
const DIM: [f32; 4] = [0.30, 0.38, 0.37, 1.0];
const BODY: [f32; 4] = [0.07, 0.17, 0.16, 1.0];

/// The leaderboard's icon: the game's own cup (on the action icon sheet at
/// 192,256) left of the match's pause button (`BtnPause`, [133, -4, 46, 46],
/// centre 156,19: a disc about 34 points across), as big as it; the disc
/// fills 50 of its 64 texels. Under each, the key / button that does it.
const PAUSE: (f32, f32) = (156.0, 19.0);
const CUP: (f32, f32) = (118.0, 19.0);
const CUP_SIZE: f32 = 45.0;
const CUP_SRC: [f32; 4] = [192.0, 256.0, 64.0, 64.0];
/// The prompts' centre line under the discs.
const PROMPT_Y: f32 = 45.0;

/// The leaderboard's icon and its key (`board`: not in Coin Shoot), and the
/// pause button's key (`pause`: the game shows its pause button only alone;
/// split-screen: pauseui.rs `disc`), in a match's gameplay.
pub fn icons(scheme: Scheme, pause: bool, board: bool) -> Vec<Ui> {
    let h = CUP_SIZE;
    let mut ui = Vec::new();
    if board {
        ui.push(Ui::Icon([CUP.0 - h / 2.0, CUP.1 - h / 2.0, h, h], CUP_SRC, 1.0));
    }
    let mut under = |c: (f32, f32), key: &str, pad: Option<Pad>| match scheme {
        Scheme::Keyboard => {
            let w = (label_width(key, 10.0) + 6.0).max(17.0);
            keycap(&mut ui, key, [c.0 - w / 2.0, c.1 - 7.0, w, 14.0]);
        }
        Scheme::Controller(kind) => match pad {
            Some(pad) => pad_prompt(&mut ui, pad, c, kind),
            None => view(&mut ui, c, kind),
        },
    };
    if board {
        under((CUP.0, PROMPT_Y), "F1", None);
    }
    if pause {
        under((PAUSE.0, PROMPT_Y), "Esc", Some(Pad::Menu));
    }
    ui
}

/// The panel (x, y, w, h), the title's centre line; the keyboard's rows: the
/// first line, the step and the two columns' left ends.
const PANEL: [f32; 4] = [40.0, 30.0, 400.0, 282.0];
const TITLE_Y: f32 = 44.0;
const ROW_Y: f32 = 166.0;
const ROW_STEP: f32 = 17.0;
const COLS: [f32; 2] = [56.0, 262.0];
/// Where each column's labels start, from the column (after its widest
/// prompt), and where they have to end.
const LABEL_X: [f32; 2] = [66.0, 26.0];
const LABEL_END: [f32; 2] = [256.0, 434.0];
/// The mouse's signs are centred in a slot this wide, and lower than
/// elsewhere: four of them under each other.
const SLOT: f32 = 18.0;
const MOUSE: (f32, f32) = (10.6, 15.0);
const TEXT: f32 = 12.0;

fn panel() -> Vec<Ui> {
    let [x, y, w, h] = PANEL;
    vec![
        Ui::Rect([x, y, w, h], [0.02, 0.07, 0.07, 0.88]),
        Ui::Rect([x, y + h - 1.0, w, 1.0], TEAL_HI),
        Ui::Rect([x, y, w, 1.0], TEAL_HI),
        Ui::Rect([x + 16.0, TITLE_Y + 10.0, w - 32.0, 1.0], [0.66, 0.97, 0.88, 0.5]),
    ]
}

fn title(ui: &mut Vec<Ui>, text: &str) {
    let size = 15.0;
    ui.push(Ui::Label((240.0 - label_width(text, size) / 2.0, TITLE_Y), text.into(), size, WHITE));
}

/// The rows' names, letter by letter the same in How to Play (howto.rs).
pub(crate) mod names {
    use crate::lang::Word;
    pub const MOVE: Word = ["Move", "Se déplacer", "Moverse", "移动", "移動"];
    pub const TURN: Word = ["180 Turn", "Demi-tour rapide", "Giro rápido", "快速转身", "快速轉身"];
    pub const DASH: Word = ["Dash (Wesker only)", "Ruée (Wesker)", "Embestida (Wesker)", "高速移动（仅 Wesker）", "高速移動（僅 Wesker）"];
    pub const AIM: Word = ["Aim (Toggle On/Off)", "Viser (oui / non)", "Apuntar (sí / no)", "瞄准（开 / 关）", "瞄準（開 / 關）"];
    pub const AIMING: Word = ["While aiming - Aim", "En visant : orienter", "Apuntando: mover la mira", "瞄准时：调整方向", "瞄準時：調整方向"];
    pub const FIRE: Word = ["While aiming - Fire", "En visant : tirer", "Apuntando: disparar", "瞄准时：攻击", "瞄準時：攻擊"];
    pub const DODGE: Word = ["While aiming - Dodge", "En visant : esquiver", "Apuntando: esquivar", "瞄准时：躲避", "瞄準時：躲避"];
    pub const KNIFE: Word = ["Knife", "Couteau", "Cuchillo", "匕首", "匕首"];
    pub const KNIFE_PRESS: Word = ["Knife (press)", "Couteau (appuyer)", "Cuchillo (pulsar)", "匕首（按下）", "匕首（按下）"];
    pub const INTERACT: Word = ["Interact / Pick up", "Agir / Ramasser", "Actuar / Recoger", "动作 / 捡拾", "動作 / 撿拾"];
    pub const RELOAD: Word = ["Reload", "Recharger", "Recargar", "装弹", "裝彈"];
    pub const SWAP: Word = ["Weapon swap", "Changer d'arme", "Cambiar de arma", "更换武器", "更換武器"];
    pub const PREVIOUS: Word = ["Previous weapon", "Arme précédente", "Arma anterior", "上一个武器", "上一個武器"];
    pub const QUICK: Word = ["Quick inventory (hold)", "Inventaire rapide (maintenir)", "Inventario rápido (mantener)", "快速道具库（按住）", "快速道具庫（按住）"];
    pub const HEAL: Word = ["Quick heal", "Soin rapide", "Curación rápida", "快速恢复", "快速恢復"];
    pub const INVENTORY: Word = ["Inventory", "Inventaire", "Inventario", "道具库", "道具庫"];
    pub const PAUSE: Word = ["Pause", "Pause", "Pausa", "停止游戏", "停止遊戲"];
    pub const BOARD: Word = ["Leaderboard (hold)", "Classement (maintenir)", "Clasificación (mantener)", "排行榜（按住）", "排行榜（按住）"];
    pub const CONTROLS: Word = ["Controls", "Commandes", "Controles", "操作说明", "操作說明"];
}
/// The two pages' titles. (The game's Chinese font lacks the letters of "mouse" and "controller": there
/// both say "Controls".)
const KEYBOARD_TITLE: Word = ["Keyboard and mouse", "Clavier et souris", "Teclado y ratón", "操作说明", "操作說明"];
const CONTROLLER_TITLE: Word = ["Controller", "Manette", "Mando", "操作说明", "操作說明"];

/// Mouse buttons.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Click {
    Left,
    Right,
    Wheel,
    /// Moving it: no button.
    Move,
}

/// D-pad arms lit: up, down, left, right.
type Arms = [bool; 4];

/// A key or button as the rows show it (How to Play's texts too).
#[derive(Clone, Copy)]
pub(crate) enum Prompt {
    /// Key caps joined by "+".
    Keys(&'static [&'static str]),
    /// Either of them: "Q / E".
    Either(&'static [&'static str]),
    /// A small mouse with one button lit, or none and an arrow on each side.
    Mouse(Click),
    /// A round face button (A, B, X, Y: an Xbox controller's names) or Menu.
    Face(Pad),
    /// The View button.
    View,
    /// Pills with their names (LB, RT..., an Xbox controller's).
    Pill(&'static [&'static str]),
    /// A thumbstick, "L" or "R".
    Stick(&'static str),
    /// The D-pad's cross with these arms lit.
    DPad(Arms),
}

/// A round prompt's size, and a pill's and the space between two.
const ROUND: f32 = PROMPT + 1.0;
const PILL: f32 = 20.0;
const PILL_GAP: f32 = 2.0;

impl Prompt {
    pub(crate) fn width(&self) -> f32 {
        let joined = |keys: &[&str]| keys.iter().map(|k| key_w(k)).sum::<f32>() + 8.0 * (keys.len() as f32 - 1.0);
        match self {
            Prompt::Keys(keys) | Prompt::Either(keys) => joined(keys),
            Prompt::Mouse(Click::Move) => 20.0,
            Prompt::Mouse(_) => 12.0,
            Prompt::Pill(names) => names.iter().map(|n| pill_w(n)).sum::<f32>() + PILL_GAP * (names.len() as f32 - 1.0),
            _ => ROUND,
        }
    }

    /// Draws it from `x` on, its middle at `cy`; a controller's button as
    /// `kind` has it.
    pub(crate) fn draw(&self, ui: &mut Vec<Ui>, x: f32, cy: f32, kind: Kind) {
        let mid = (x + ROUND / 2.0, cy);
        match *self {
            Prompt::Keys(keys) | Prompt::Either(keys) => {
                let (between, dx) = if matches!(self, Prompt::Keys(_)) { ("+", 1.0) } else { ("/", 2.0) };
                let mut kx = x;
                for (n, k) in keys.iter().enumerate() {
                    if n > 0 {
                        ui.push(Ui::Label((kx + dx, cy), between.into(), 10.0, TEAL_HI));
                        kx += 8.0;
                    }
                    let w = key_w(k);
                    keycap(ui, k, [kx, cy - ROUND / 2.0, w, ROUND]);
                    kx += w;
                }
            }
            Prompt::Mouse(b) => {
                let left = if b == Click::Move { x + 4.0 } else { x };
                mouse(ui, [left, cy - 8.5, 12.0, 17.0], Some(b));
                if b == Click::Move {
                    for (tip, base) in [(x, x + 3.0), (x + 20.0, x + 17.0)] {
                        ui.push(Ui::Tri([(tip, cy), (base, cy - 2.5), (base, cy + 2.5)], [TEAL_HI[0], TEAL_HI[1], TEAL_HI[2]]));
                    }
                }
            }
            Prompt::Face(pad) => pad_prompt(ui, pad, mid, kind),
            Prompt::View => view(ui, mid, kind),
            Prompt::Pill(names) => {
                let mut px = x;
                for n in names {
                    keycap(ui, kind.pill(n), [px, cy - ROUND / 2.0 + 1.0, pill_w(n), ROUND - 2.0]);
                    px += pill_w(n) + PILL_GAP;
                }
            }
            Prompt::Stick(side) => {
                // The stick's cap from above: rim, a groove, and its letter.
                let r = ROUND / 2.0;
                ui.push(Ui::Circle(mid, r, TEAL_HI));
                ui.push(Ui::Circle(mid, r - 1.2, INK));
                ui.push(Ui::Circle(mid, r - 2.4, TEAL));
                ui.push(Ui::Circle(mid, r - 3.2, INK));
                let w = label_width(side, 9.0);
                ui.push(Ui::Label((mid.0 - w / 2.0, mid.1), side.into(), 9.0, TEAL_HI));
            }
            Prompt::DPad(arms) => dpad(ui, mid, ROUND / 2.0, arms),
        }
    }
}

fn key_w(k: &str) -> f32 {
    (label_width(k, 10.0) + 6.0).max(PROMPT)
}

fn pill_w(n: &str) -> f32 {
    (label_width(n, 10.0) + 6.0).max(PILL)
}

fn row(ui: &mut Vec<Ui>, col: usize, i: usize, p: Prompt, label: &Word) {
    let x = COLS[col];
    let cy = ROW_Y + ROW_STEP * i as f32;
    let wide = if let Prompt::Mouse(b) = p {
        mouse(ui, [x + (SLOT - MOUSE.0) / 2.0, cy - MOUSE.1 / 2.0, MOUSE.0, MOUSE.1], Some(b));
        if b == Click::Move {
            for (tip, base) in [(x, x + 2.6), (x + SLOT, x + SLOT - 2.6)] {
                ui.push(Ui::Tri([(tip, cy), (base, cy - 2.2), (base, cy + 2.2)], [TEAL_HI[0], TEAL_HI[1], TEAL_HI[2]]));
            }
        }
        SLOT
    } else {
        p.draw(ui, x, cy, Kind::Xbox);
        p.width()
    };
    let lx = (x + LABEL_X[col]).max(x + wide + 6.0);
    // (Smaller where a language's name is longer than its column.)
    let (label, mut size) = (pick(label), TEXT);
    while label_width(label, size) > LABEL_END[col] - lx && size > 8.0 {
        size -= 0.25;
    }
    ui.push(Ui::Label((lx, cy), label.into(), size, WHITE));
}

/// A D-pad of half-size `r` centred on `c`: the lit arms bright, the others dim.
pub(crate) fn dpad(ui: &mut Vec<Ui>, c: (f32, f32), r: f32, arms: Arms) {
    let t = r * 0.66;
    ui.push(Ui::RoundRect([c.0 - r, c.1 - t / 2.0, 2.0 * r, t], 1.2, DIM, DIM));
    ui.push(Ui::RoundRect([c.0 - t / 2.0, c.1 - r, t, 2.0 * r], 1.2, DIM, DIM));
    let arm = r - t / 2.0 + 0.3;
    let rects = [
        [c.0 - t / 2.0, c.1 - r, t, arm],
        [c.0 - t / 2.0, c.1 + t / 2.0 - 0.3, t, arm],
        [c.0 - r, c.1 - t / 2.0, arm, t],
        [c.0 + t / 2.0 - 0.3, c.1 - t / 2.0, arm, t],
    ];
    for (on, q) in arms.into_iter().zip(rects) {
        if on {
            ui.push(Ui::RoundRect(q, 1.0, TEAL_HI, TEAL_HI));
        }
    }
    let centre = if arms.iter().all(|&a| a) { TEAL_HI } else { DIM };
    ui.push(Ui::Rect([c.0 - t / 2.0, c.1 - t / 2.0, t, t], centre));
}

/// The View button: a little bigger than the bar's where it is two windows.
fn view(ui: &mut Vec<Ui>, c: (f32, f32), kind: Kind) {
    if matches!(kind, Kind::Ps5 | Kind::Switch) {
        return pad_prompt(ui, Pad::View, c, kind);
    }
    pad_prompt(ui, Pad::Face(""), c, kind);
    view_glyph(ui, c, 1.0, TEAL_HI);
}

/// Its picture: two overlapping windows, `k` times its size in
/// a prompt (filled shapes only, so it fades).
fn view_glyph(ui: &mut Vec<Ui>, c: (f32, f32), k: f32, colour: [f32; 4]) {
    for (dx, dy) in [(-1.2, -1.2), (1.2, 1.2)] {
        let (w, h) = (4.4 * k, 3.4 * k);
        let (x, y) = (c.0 + dx * k - w / 2.0, c.1 + dy * k - h / 2.0);
        ui.push(Ui::Rect([x, y, w, h], colour));
        ui.push(Ui::Rect([x + 0.8 * k, y + 0.8 * k, w - 1.6 * k, h - 1.6 * k], INK));
    }
}

/// One button beside the drawing and what it does: `at` its middle, its name
/// left or right of it.
struct Sign {
    prompt: Prompt,
    name: &'static Word,
    at: (f32, f32),
    left: bool,
}
/// Buttons that sit together on the controller, and the lines from them to it
/// (straight up, down or across), each with a dot where it touches one.
struct Group {
    signs: &'static [Sign],
    lines: &'static [&'static [(f32, f32)]],
    dots: &'static [(f32, f32)],
}
/// A controller's picture (out/mocks/0.6/settings-controllers/MEASURES.md,
/// "Controls pictures"): its drawing (controls_art.rs), the letters on its
/// face buttons, and everything around it.
struct Device {
    art: &'static [Art],
    letters: Letters,
    groups: &'static [Group],
}

impl Art {
    pub(crate) fn ui(&self) -> Ui {
        match *self {
            Art::R(r, c) => Ui::Rect(r, c),
            Art::RR(r, rad, a, b) => Ui::RoundRect(r, rad, a, b),
            Art::C(c, r, col) => Ui::Circle(c, r, col),
            Art::P(p, a, b) => Ui::Poly(p.to_vec(), a, b),
        }
    }
}

/// The letters on the drawing's face buttons: their size, the dark circle
/// that covers the drawing's own dot (its radius, 0: none), and each one.
struct Letters {
    size: f32,
    hole: f32,
    at: &'static [(&'static str, (f32, f32), [f32; 4])],
}

const fn sign(prompt: Prompt, name: &'static Word, x: f32, y: f32, left: bool) -> Sign {
    Sign { prompt, name, at: (x, y), left }
}

const XBOX: Device = {
    use names as n;
    use Prompt::*;
    Device {
        art: crate::controls_art::XBOX,
        letters: Letters { size: 8.0, hole: 5.0, at: &[
            ("Y", (289.3, 172.5), [0.95, 0.80, 0.25, 1.0]),
            ("B", (301.2, 182.6), [0.95, 0.36, 0.31, 1.0]),
            ("A", (287.8, 193.9), [0.45, 0.85, 0.35, 1.0]),
            ("X", (275.3, 183.5), [0.40, 0.62, 1.0, 1.0]),
        ] },
        groups: &[
            Group {
                signs: &[sign(Pill(&["LT"]), &n::AIM, 158.0, 72.0, true), sign(Pill(&["LB"]), &n::PREVIOUS, 158.0, 90.0, true)],
                lines: &[&[(158.0, 96.0), (158.0, 160.0)], &[(158.0, 132.1), (183.0, 132.1)], &[(158.0, 160.0), (166.3, 160.0)]],
                dots: &[(183.0, 132.1), (166.3, 160.0)],
            },
            Group {
                signs: &[sign(Pill(&["RT"]), &n::FIRE, 322.0, 72.0, false), sign(Pill(&["RB"]), &n::QUICK, 322.0, 90.0, false)],
                lines: &[&[(322.0, 96.0), (322.0, 160.0)], &[(322.0, 132.1), (297.0, 132.1)], &[(322.0, 160.0), (313.7, 160.0)]],
                dots: &[(297.0, 132.1), (313.7, 160.0)],
            },
            Group { signs: &[sign(View, &n::BOARD, 226.3, 72.0, false)], lines: &[&[(226.3, 78.5), (226.3, 179.9)]], dots: &[(226.3, 179.9)] },
            Group { signs: &[sign(Face(Pad::Menu), &n::PAUSE, 253.7, 90.0, false)], lines: &[&[(253.7, 96.5), (253.7, 179.9)]], dots: &[(253.7, 179.9)] },
            Group {
                signs: &[
                    sign(Face(Pad::Face("A")), &n::INTERACT, 346.0, 155.6, false),
                    sign(Face(Pad::Face("X")), &n::RELOAD, 346.0, 173.6, false),
                    sign(Face(Pad::Face("Y")), &n::INVENTORY, 346.0, 191.6, false),
                    sign(Face(Pad::Face("B")), &n::HEAL, 346.0, 209.6, false),
                ],
                lines: &[
                    &[(333.0, 155.6), (339.0, 155.6)],
                    &[(333.0, 173.6), (339.0, 173.6)],
                    &[(333.0, 191.6), (339.0, 191.6)],
                    &[(333.0, 209.6), (339.0, 209.6)],
                    &[(333.0, 155.6), (333.0, 209.6)],
                    &[(333.0, 182.6), (307.4, 182.6)],
                ],
                dots: &[(307.4, 182.6)],
            },
            Group {
                signs: &[sign(Stick("L"), &n::MOVE, 132.0, 173.0, true), sign(Stick("L"), &n::AIMING, 132.0, 191.0, true)],
                lines: &[&[(145.0, 173.0), (139.0, 173.0)], &[(145.0, 191.0), (139.0, 191.0)], &[(145.0, 173.0), (145.0, 191.0)], &[(145.0, 182.0), (176.1, 182.0)]],
                dots: &[(176.1, 182.0)],
            },
            Group {
                signs: &[
                    sign(DPad([false, true, false, false]), &n::TURN, 162.0, 251.0, true),
                    sign(DPad([true, false, false, false]), &n::DASH, 162.0, 269.0, true),
                    sign(DPad([true; 4]), &n::DODGE, 162.0, 287.0, true),
                ],
                lines: &[
                    &[(175.0, 251.0), (169.0, 251.0)],
                    &[(175.0, 269.0), (169.0, 269.0)],
                    &[(175.0, 287.0), (169.0, 287.0)],
                    &[(175.0, 251.0), (175.0, 287.0)],
                    &[(175.0, 251.0), (215.1, 251.0), (215.1, 220.9)],
                ],
                dots: &[(215.1, 220.9)],
            },
            Group { signs: &[sign(Stick("R"), &n::KNIFE_PRESS, 264.1, 251.0, false)], lines: &[&[(264.1, 244.0), (264.1, 217.0)]], dots: &[(264.1, 217.0)] },
        ],
    }
};

const PS5: Device = {
    use names as n;
    use Prompt::*;
    Device {
        art: crate::controls_art::PS5,
        letters: Letters { size: 0.0, hole: 0.0, at: &[] },
        groups: &[
            // The left shoulders.
            Group {
                signs: &[
                    sign(Pill(&["LT"]), &n::AIM, 156.0, 72.0, true),
                    sign(Pill(&["LB"]), &n::PREVIOUS, 156.0, 90.0, true),
                ],
                lines: &[
                    &[(156.0, 96.0), (156.0, 147.1)],
                    &[(156.0, 133.3), (174.1, 133.3)],
                    &[(156.0, 147.1), (166.4, 147.1)],
                ],
                dots: &[(174.1, 133.3), (166.4, 147.1)],
            },
            // The right shoulders.
            Group {
                signs: &[
                    sign(Pill(&["RT"]), &n::FIRE, 324.0, 72.0, false),
                    sign(Pill(&["RB"]), &n::QUICK, 324.0, 90.0, false),
                ],
                lines: &[
                    &[(324.0, 96.0), (324.0, 147.1)],
                    &[(324.0, 133.3), (305.9, 133.3)],
                    &[(324.0, 147.1), (313.6, 147.1)],
                ],
                dots: &[(305.9, 133.3), (313.6, 147.1)],
            },
            // The View.
            Group {
                signs: &[
                    sign(View, &n::BOARD, 198.8, 72.0, false),
                ],
                lines: &[
                    &[(198.8, 78.5), (198.8, 158.3)],
                ],
                dots: &[(198.8, 158.3)],
            },
            // The Menu.
            Group {
                signs: &[
                    sign(Face(Pad::Menu), &n::PAUSE, 281.2, 90.0, true),
                ],
                lines: &[
                    &[(281.2, 96.5), (281.2, 158.3)],
                ],
                dots: &[(281.2, 158.3)],
            },
            // The face buttons.
            Group {
                signs: &[
                    sign(Face(Pad::Face("A")), &n::INTERACT, 352.0, 152.5, false),
                    sign(Face(Pad::Face("X")), &n::RELOAD, 352.0, 170.5, false),
                    sign(Face(Pad::Face("Y")), &n::INVENTORY, 352.0, 188.5, false),
                    sign(Face(Pad::Face("B")), &n::HEAL, 352.0, 206.5, false),
                ],
                lines: &[
                    &[(339.0, 152.5), (345.0, 152.5)],
                    &[(339.0, 170.5), (345.0, 170.5)],
                    &[(339.0, 188.5), (345.0, 188.5)],
                    &[(339.0, 206.5), (345.0, 206.5)],
                    &[(339.0, 152.5), (339.0, 206.5)],
                    &[(339.0, 179.5), (316.8, 179.5)],
                ],
                dots: &[(316.8, 179.5)],
            },
            // The left stick.
            Group {
                signs: &[
                    sign(Stick("L"), &n::MOVE, 211.7, 263.0, false),
                    sign(Stick("L"), &n::AIMING, 211.7, 281.0, false),
                ],
                lines: &[
                    &[(198.7, 263.0), (204.7, 263.0)],
                    &[(198.7, 281.0), (204.7, 281.0)],
                    &[(198.7, 263.0), (198.7, 281.0)],
                    &[(211.7, 256.0), (211.7, 214.9)],
                ],
                dots: &[(211.7, 214.9)],
            },
            // The D-pad.
            Group {
                signs: &[
                    sign(DPad([false, true, false, false]), &n::TURN, 130.0, 245.0, true),
                    sign(DPad([true, false, false, false]), &n::DASH, 130.0, 263.0, true),
                    sign(DPad([true; 4]), &n::DODGE, 130.0, 281.0, true),
                ],
                lines: &[
                    &[(143.0, 245.0), (137.0, 245.0)],
                    &[(143.0, 263.0), (137.0, 263.0)],
                    &[(143.0, 281.0), (137.0, 281.0)],
                    &[(143.0, 245.0), (143.0, 281.0)],
                    &[(143.0, 245.0), (143.0, 179.7), (168.4, 179.7)],
                ],
                dots: &[(168.4, 179.7)],
            },
            // The right stick.
            Group {
                signs: &[
                    sign(Stick("R"), &n::KNIFE_PRESS, 268.3, 245.0, false),
                ],
                lines: &[
                    &[(268.3, 238.0), (268.3, 214.9)],
                ],
                dots: &[(268.3, 214.9)],
            },
        ],
    }
};

const SWITCH: Device = {
    use names as n;
    use Prompt::*;
    Device {
        art: crate::controls_art::SWITCH,
        letters: Letters { size: 6.6, hole: 0.0, at: &[("X", (287.4, 186.0), TEAL_HI), ("A", (301.3, 195.0), TEAL_HI), ("B", (287.4, 204.0), TEAL_HI), ("Y", (273.4, 195.0), TEAL_HI)] },
        groups: &[
            // The left shoulders.
            Group {
                signs: &[
                    sign(Pill(&["LT"]), &n::AIM, 157.0, 72.0, true),
                    sign(Pill(&["LB"]), &n::PREVIOUS, 157.0, 90.0, true),
                ],
                lines: &[
                    &[(157.0, 96.0), (157.0, 160.7)],
                    &[(157.0, 143.6), (175.5, 143.6)],
                    &[(157.0, 160.7), (166.9, 160.7)],
                ],
                dots: &[(175.5, 143.6), (166.9, 160.7)],
            },
            // The right shoulders.
            Group {
                signs: &[
                    sign(Pill(&["RT"]), &n::FIRE, 323.0, 72.0, false),
                    sign(Pill(&["RB"]), &n::QUICK, 323.0, 90.0, false),
                ],
                lines: &[
                    &[(323.0, 96.0), (323.0, 160.7)],
                    &[(323.0, 143.6), (304.5, 143.6)],
                    &[(323.0, 160.7), (313.1, 160.7)],
                ],
                dots: &[(304.5, 143.6), (313.1, 160.7)],
            },
            // The View.
            Group {
                signs: &[
                    sign(View, &n::BOARD, 218.8, 72.0, false),
                ],
                lines: &[
                    &[(218.8, 78.5), (218.8, 179.2)],
                ],
                dots: &[(218.8, 179.2)],
            },
            // The Menu.
            Group {
                signs: &[
                    sign(Face(Pad::Menu), &n::PAUSE, 261.6, 90.0, false),
                ],
                lines: &[
                    &[(261.6, 96.5), (261.6, 179.2)],
                ],
                dots: &[(261.6, 179.2)],
            },
            // The face buttons.
            Group {
                signs: &[
                    sign(Face(Pad::Face("A")), &n::INTERACT, 350.0, 168.0, false),
                    sign(Face(Pad::Face("X")), &n::RELOAD, 350.0, 186.0, false),
                    sign(Face(Pad::Face("Y")), &n::INVENTORY, 350.0, 204.0, false),
                    sign(Face(Pad::Face("B")), &n::HEAL, 350.0, 222.0, false),
                ],
                lines: &[
                    &[(337.0, 168.0), (343.0, 168.0)],
                    &[(337.0, 186.0), (343.0, 186.0)],
                    &[(337.0, 204.0), (343.0, 204.0)],
                    &[(337.0, 222.0), (343.0, 222.0)],
                    &[(337.0, 168.0), (337.0, 222.0)],
                    &[(337.0, 195.0), (307.2, 195.0)],
                ],
                dots: &[(307.2, 195.0)],
            },
            // The left stick.
            Group {
                signs: &[
                    sign(Stick("L"), &n::MOVE, 132.0, 182.4, true),
                    sign(Stick("L"), &n::AIMING, 132.0, 200.4, true),
                ],
                lines: &[
                    &[(145.0, 182.4), (139.0, 182.4)],
                    &[(145.0, 200.4), (139.0, 200.4)],
                    &[(145.0, 182.4), (145.0, 200.4)],
                    &[(145.0, 191.4), (177.8, 191.4)],
                ],
                dots: &[(177.8, 191.4)],
            },
            // The D-pad.
            Group {
                signs: &[
                    sign(DPad([false, true, false, false]), &n::TURN, 162.0, 256.0, true),
                    sign(DPad([true, false, false, false]), &n::DASH, 162.0, 274.0, true),
                    sign(DPad([true; 4]), &n::DODGE, 162.0, 292.0, true),
                ],
                lines: &[
                    &[(175.0, 256.0), (169.0, 256.0)],
                    &[(175.0, 274.0), (169.0, 274.0)],
                    &[(175.0, 292.0), (169.0, 292.0)],
                    &[(175.0, 256.0), (175.0, 292.0)],
                    &[(175.0, 256.0), (212.9, 256.0), (212.9, 223.0)],
                ],
                dots: &[(212.9, 223.0)],
            },
            // The right stick.
            Group {
                signs: &[
                    sign(Stick("R"), &n::KNIFE_PRESS, 261.2, 256.0, false),
                ],
                lines: &[
                    &[(261.2, 249.0), (261.2, 223.4)],
                ],
                dots: &[(261.2, 223.4)],
            },
        ],
    }
};

const DECK: Device = {
    use names as n;
    use Prompt::*;
    Device {
        art: crate::controls_art::DECK,
        letters: Letters { size: 7.0, hole: 4.2, at: &[("Y", (396.3, 147.4), TEAL_HI), ("B", (406.3, 153.4), TEAL_HI), ("A", (394.7, 160.6), TEAL_HI), ("X", (385.3, 154.0), TEAL_HI)] },
        groups: &[
            // The left shoulders.
            Group {
                signs: &[
                    sign(Pill(&["LT"]), &n::AIM, 54.0, 65.0, false),
                    sign(Pill(&["LB"]), &n::PREVIOUS, 54.0, 81.0, false),
                ],
                lines: &[
                    &[(54.0, 87.0), (54.0, 132.4)],
                    &[(54.0, 115.0), (73.7, 115.0)],
                    &[(54.0, 132.4), (66.3, 132.4)],
                ],
                dots: &[(73.7, 115.0), (66.3, 132.4)],
            },
            // The right shoulders.
            Group {
                signs: &[
                    sign(Pill(&["RT"]), &n::FIRE, 426.0, 65.0, true),
                    sign(Pill(&["RB"]), &n::QUICK, 426.0, 81.0, true),
                ],
                lines: &[
                    &[(426.0, 87.0), (426.0, 132.4)],
                    &[(426.0, 115.0), (406.3, 115.0)],
                    &[(426.0, 132.4), (413.7, 132.4)],
                ],
                dots: &[(406.3, 115.0), (413.7, 132.4)],
            },
            // The View.
            Group {
                signs: &[
                    sign(View, &n::BOARD, 134.0, 97.0, false),
                ],
                lines: &[
                    &[(134.0, 103.5), (134.0, 131.5), (103.3, 131.5), (103.3, 140.4)],
                ],
                dots: &[(103.3, 140.4)],
            },
            // The left stick.
            Group {
                signs: &[
                    sign(Stick("L"), &n::MOVE, 222.0, 65.0, false),
                    sign(Stick("L"), &n::AIMING, 222.0, 81.0, false),
                ],
                lines: &[
                    &[(209.0, 65.0), (215.0, 65.0)],
                    &[(209.0, 81.0), (215.0, 81.0)],
                    &[(209.0, 65.0), (209.0, 81.0)],
                    &[(222.0, 88.0), (222.0, 140.0), (118.3, 140.0), (118.3, 147.2)],
                ],
                dots: &[(118.3, 147.2)],
            },
            // The right stick.
            Group {
                signs: &[
                    sign(Stick("R"), &n::KNIFE_PRESS, 268.0, 97.0, false),
                ],
                lines: &[
                    &[(268.0, 104.0), (268.0, 140.0), (361.3, 140.0), (361.3, 147.2)],
                ],
                dots: &[(361.3, 147.2)],
            },
            // The Menu.
            Group {
                signs: &[
                    sign(Face(Pad::Menu), &n::PAUSE, 346.0, 97.0, false),
                ],
                lines: &[
                    &[(346.0, 103.5), (346.0, 131.5), (376.9, 131.5), (376.9, 140.4)],
                ],
                dots: &[(376.9, 140.4)],
            },
            // The D-pad.
            Group {
                signs: &[
                    sign(DPad([false, true, false, false]), &n::TURN, 83.7, 244.0, false),
                    sign(DPad([true, false, false, false]), &n::DASH, 83.7, 260.0, false),
                    sign(DPad([true; 4]), &n::DODGE, 83.7, 276.0, false),
                ],
                lines: &[
                    &[(70.7, 244.0), (76.7, 244.0)],
                    &[(70.7, 260.0), (76.7, 260.0)],
                    &[(70.7, 276.0), (76.7, 276.0)],
                    &[(70.7, 244.0), (70.7, 276.0)],
                    &[(83.7, 237.0), (83.7, 165.7)],
                ],
                dots: &[(83.7, 165.7)],
            },
            // The face buttons.
            Group {
                signs: &[
                    sign(Face(Pad::Face("A")), &n::INTERACT, 394.7, 244.0, true),
                    sign(Face(Pad::Face("X")), &n::RELOAD, 394.7, 260.0, true),
                    sign(Face(Pad::Face("Y")), &n::INVENTORY, 394.7, 276.0, true),
                    sign(Face(Pad::Face("B")), &n::HEAL, 394.7, 292.0, true),
                ],
                lines: &[
                    &[(407.7, 244.0), (401.7, 244.0)],
                    &[(407.7, 260.0), (401.7, 260.0)],
                    &[(407.7, 276.0), (401.7, 276.0)],
                    &[(407.7, 292.0), (401.7, 292.0)],
                    &[(407.7, 244.0), (407.7, 292.0)],
                    &[(394.7, 237.5), (394.7, 167.9)],
                ],
                dots: &[(394.7, 167.9)],
            },
        ],
    }
};
fn device(kind: Kind) -> &'static Device {
    match kind {
        Kind::Xbox => &XBOX,
        Kind::Ps5 => &PS5,
        Kind::Switch => &SWITCH,
        Kind::Deck => &DECK,
    }
}

/// How far the names may go, and a name's distance from its button and the
/// next one's in its row.
const NAMES: [f32; 2] = [46.0, 434.0];
const NAME_AIR: f32 = 4.0;

impl Device {
    fn signs(&self) -> impl Iterator<Item = &Sign> {
        self.groups.iter().flat_map(|g| g.signs)
    }

    /// The name of `s` as it is written: its left end, its size, its width.
    /// `word`: a name in the game's language.
    fn name(&self, s: &Sign, word: impl Fn(&'static Word) -> &'static str, width: impl Fn(&str, f32) -> f32) -> (f32, f32, f32) {
        let half = |o: &Sign| o.prompt.width() / 2.0;
        let base = if crate::lang::chinese() { TEXT - 1.0 } else { TEXT };
        // From its button outwards: where the next thing in its row begins,
        // or a line that comes down through it.
        let out = |x: f32| if s.left { s.at.0 - x } else { x - s.at.0 };
        let lines = self.groups.iter().filter(|g| !g.signs.iter().any(|o| o.at == s.at)).flat_map(|g| g.lines).flat_map(|l| l.windows(2));
        let mut end = out(NAMES[!s.left as usize]);
        for p in lines.filter(|p| p[0].0 == p[1].0 && p[0].1.min(p[1].1) < s.at.1 + 8.0 && p[0].1.max(p[1].1) > s.at.1 - 8.0) {
            if out(p[0].0) > 0.0 {
                end = end.min(out(p[0].0) - NAME_AIR);
            }
        }
        let text = word(s.name);
        for o in self.signs().filter(|o| (o.at.1 - s.at.1).abs() < 11.0 && out(o.at.0) > 0.0) {
            let mut room = out(o.at.0) - half(o) - NAME_AIR;
            // Its name comes towards this one: they share the room.
            if o.left != s.left {
                let (own, others) = (width(text, base), width(word(o.name), base));
                let free = room - half(s) - 3.0 * NAME_AIR;
                room = half(s) + NAME_AIR + if own + others > free { free * own / (own + others) } else { own };
            }
            end = end.min(room);
        }
        let room = end - half(s) - NAME_AIR;
        let mut size = base;
        while width(text, size) > room + 0.01 && size > 7.0 {
            size -= 0.25;
        }
        let w = width(text, size);
        (if s.left { s.at.0 - half(s) - NAME_AIR - w } else { s.at.0 + half(s) + NAME_AIR }, size, w)
    }
}

/// The controller, a line from each group of its buttons to what they do.
fn controller(kind: Kind) -> Vec<Ui> {
    let mut ui = Vec::new();
    title(&mut ui, pick(&CONTROLLER_TITLE));
    let d = device(kind);
    ui.extend(d.art.iter().map(Art::ui));
    let Letters { size, hole, at } = d.letters;
    for &(l, c, colour) in at {
        if hole > 0.0 {
            ui.push(Ui::Circle(c, hole, INK));
        }
        ui.push(Ui::Label((c.0 - label_width(l, size) / 2.0, c.1), l.into(), size, colour));
    }
    for (w, colour) in [(1.9, [INK[0], INK[1], INK[2], 0.75]), (0.75, TEAL)] {
        for l in d.groups.iter().flat_map(|g| g.lines) {
            for p in l.windows(2) {
                let ((x0, y0), (x1, y1)) = (p[0], p[1]);
                ui.push(Ui::Rect([x0.min(x1) - w / 2.0, y0.min(y1) - w / 2.0, (x1 - x0).abs() + w, (y1 - y0).abs() + w], colour));
            }
        }
    }
    for &c in d.groups.iter().flat_map(|g| g.dots) {
        ui.push(Ui::Circle(c, 2.3, INK));
        ui.push(Ui::Circle(c, 1.6, TEAL_HI));
    }
    for s in d.signs() {
        s.prompt.draw(&mut ui, s.at.0 - s.prompt.width() / 2.0, s.at.1, kind);
        let (x, size, _) = d.name(s, |w| pick(w), label_width);
        ui.push(Ui::Label((x, s.at.1), pick(s.name).into(), size, WHITE));
    }
    ui
}

/// A mouse in `r`; with `lit`, only that button lit (else both and the wheel).
fn mouse(ui: &mut Vec<Ui>, r: [f32; 4], lit: Option<Click>) {
    let [mx, my, mw, mh] = r;
    let rad = mw * 0.45;
    let split = mh * 0.4;
    ui.push(Ui::RoundRect(r, rad, TEAL_HI, TEAL));
    ui.push(Ui::RoundRect([mx + 1.0, my + 1.0, mw - 2.0, mh - 2.0], rad - 1.0, BODY, INK));
    let on = |b: Click| lit.map_or(true, |l| l == b);
    let glow = [0.33, 0.78, 0.68, 0.55];
    let half = mw / 2.0 - 2.5;
    for (b, x) in [(Click::Left, mx + 2.0), (Click::Right, mx + mw / 2.0 + 0.5)] {
        if on(b) {
            ui.push(Ui::RoundRect([x, my + 2.0, half, split - 2.5], (rad - 2.0).max(1.0), glow, [0.33, 0.78, 0.68, 0.3]));
        }
    }
    ui.push(Ui::Rect([mx + 1.0, my + split, mw - 2.0, 0.8], TEAL_HI));
    ui.push(Ui::Rect([mx + mw / 2.0 - 0.4, my + 1.0, 0.8, split], TEAL_HI));
    let ww = (mw * 0.16).max(1.8);
    let wheel = if on(Click::Wheel) { TEAL_HI } else { DIM };
    ui.push(Ui::RoundRect([mx + mw / 2.0 - ww / 2.0, my + split * 0.25, ww, split * 0.5], ww / 2.0, wheel, wheel));
}

/// The keyboard and mouse: a drawing with the keys used lit, and the actions.
fn keyboard() -> Vec<Ui> {
    let mut ui = Vec::new();
    title(&mut ui, pick(&KEYBOARD_TITLE));
    // Keys: (name, x, y, width) from the drawing's top left.
    let (ox, oy) = (172.0, 59.0);
    let k = 17.0;
    let keys: [(&str, f32, f32, f32); 14] = [
        ("Esc", 0.0, 0.0, 22.0),
        ("F1", 28.0, 0.0, k),
        ("F2", 47.0, 0.0, k),
        ("Tab", 0.0, 22.0, 24.0),
        ("Q", 26.0, 22.0, k),
        ("W", 45.0, 22.0, k),
        ("E", 64.0, 22.0, k),
        ("R", 83.0, 22.0, k),
        ("A", 31.0, 41.0, k),
        ("S", 50.0, 41.0, k),
        ("D", 69.0, 41.0, k),
        ("F", 88.0, 41.0, k),
        ("Shift", 0.0, 60.0, 36.0),
        ("Space", 38.0, 79.0, 67.0),
    ];
    for (name, x, y, w) in keys {
        keycap(&mut ui, name, [ox + x, oy + y, w, k]);
    }
    // The mouse: both buttons and the wheel lit.
    mouse(&mut ui, [ox + 122.0, oy + 14.0, 32.0, 56.0], None);
    use names as n;
    use Prompt::*;
    let rows: [(usize, Prompt, &Word); 17] = [
        (0, Keys(&["WASD"]), &n::MOVE),
        (0, Keys(&["Shift", "S"]), &n::TURN),
        (0, Keys(&["Shift", "W"]), &n::DASH),
        (0, Keys(&["Shift", "WASD"]), &n::DODGE),
        (0, Keys(&["E"]), &n::INTERACT),
        (0, Keys(&["R"]), &n::RELOAD),
        (0, Keys(&["F"]), &n::KNIFE),
        (0, Keys(&["Q"]), &n::HEAL),
        (1, Mouse(Click::Right), &n::AIM),
        (1, Mouse(Click::Left), &n::FIRE),
        (1, Mouse(Click::Move), &n::AIMING),
        (1, Mouse(Click::Wheel), &n::SWAP),
        (1, Keys(&["Space"]), &n::QUICK),
        (1, Keys(&["Tab"]), &n::INVENTORY),
        (1, Keys(&["Esc"]), &n::PAUSE),
        (1, Keys(&["F1"]), &n::BOARD),
        (1, Keys(&["F2"]), &n::CONTROLS),
    ];
    let mut count = [0; 2];
    for (col, p, label) in rows {
        row(&mut ui, col, count[col], p, label);
        count[col] += 1;
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_in_every_language() {
        use names::*;
        for w in [MOVE, TURN, DASH, AIM, AIMING, FIRE, DODGE, KNIFE, KNIFE_PRESS, INTERACT, RELOAD, SWAP, PREVIOUS, QUICK, HEAL, INVENTORY, PAUSE, BOARD, CONTROLS] {
            crate::lang::tests::check(&w);
        }
        crate::lang::tests::check(&KEYBOARD_TITLE);
        crate::lang::tests::check(&CONTROLLER_TITLE);
    }

    /// The gap between two rectangles (left, top, right, bottom); below 0:
    /// they overlap.
    fn gap(a: [f32; 4], b: [f32; 4]) -> f32 {
        (a[0] - b[2]).max(b[0] - a[2]).max(a[1] - b[3]).max(b[1] - a[3])
    }

    /// Every line leads from its buttons to the drawing without touching
    /// another group's line, sign or name, in every language.
    #[test]
    fn the_controllers_lines_never_cross() {
        // About the game's letters (the tests have no font).
        let width = |t: &str, size: f32| t.chars().map(|c| if c.is_ascii() || "áéíóúüñçèêÉ".contains(c) { 0.29 } else { 1.0 }).sum::<f32>() * size;
        for d in Kind::ALL.map(device) {
            let mut segments = Vec::new();
            for (g, group) in d.groups.iter().enumerate() {
                for p in group.lines.iter().flat_map(|l| l.windows(2)) {
                    let ((x0, y0), (x1, y1)) = (p[0], p[1]);
                    assert!(x0 == x1 || y0 == y1, "a slanted line at {x0} {y0}");
                    segments.push((g, [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]));
                }
                assert!(!group.dots.is_empty());
                for &c in group.dots {
                    assert!(group.lines.iter().any(|l| l.contains(&c)), "no line ends on the dot at {c:?}");
                }
            }
            for (i, a) in segments.iter().enumerate() {
                for b in &segments[i + 1..] {
                    assert!(a.0 == b.0 || gap(a.1, b.1) >= 5.0, "lines {a:?} {b:?}");
                }
            }
            for lang in 0..5 {
                let mut boxes = Vec::new();
                for (g, group) in d.groups.iter().enumerate() {
                    for s in group.signs {
                        let (x, y) = s.at;
                        let half = s.prompt.width() / 2.0;
                        boxes.push((g, [x - half, y - 6.5, x + half, y + 6.5]));
                        let (nx, size, w) = d.name(s, |w| w[lang], width);
                        assert!(size >= 7.5, "{lang}: {} at {size}", s.name[lang]);
                        boxes.push((g, [nx, y - 5.0, nx + w, y + 5.0]));
                    }
                }
                for (i, a) in boxes.iter().enumerate() {
                    assert!(a.1[0] >= 42.0 && a.1[2] <= 438.0 && a.1[3] <= 310.0, "outside {a:?}");
                    for b in &boxes[i + 1..] {
                        assert!(gap(a.1, b.1) >= 1.5, "{lang}: {a:?} {b:?}");
                    }
                    for s in &segments {
                        assert!(gap(s.1, a.1) >= if s.0 == a.0 { -0.5 } else { 3.0 }, "{lang}: line {s:?} {a:?}");
                    }
                }
            }
        }
    }

    /// Every kind's picture names all its buttons, with its own labels.
    #[test]
    fn every_kind_has_every_button() {
        let names = |k: Kind| {
            let mut v: Vec<&str> = device(k).signs().map(|s| s.name[0]).collect();
            v.sort();
            v
        };
        for k in Kind::ALL {
            assert_eq!(names(k), names(Kind::Xbox), "{k:?}");
            let labels: Vec<String> = controller(k).into_iter().filter_map(|u| if let Ui::Label(_, t, ..) = u { Some(t) } else { None }).collect();
            for pill in ["LB", "RB", "LT", "RT"] {
                assert!(labels.iter().any(|l| l == k.pill(pill)), "{k:?} {pill}");
            }
        }
    }

    /// F1 is the leaderboard, F2 the controls, on the picture and its icons.
    #[test]
    fn the_key_map() {
        let text = |ui: Vec<Ui>| ui.into_iter().filter_map(|u| if let Ui::Label(_, t, ..) = u { Some(t) } else { None }).collect::<Vec<_>>();
        let k = text(keyboard());
        let after = |key: &str| k[k.iter().rposition(|t| t == key).unwrap() + 1].clone();
        assert_eq!(after("F1"), pick(&names::BOARD));
        assert_eq!(after("F2"), pick(&names::CONTROLS));
        assert_eq!(after("Esc"), pick(&names::PAUSE));
        let c = text(controller(Kind::Xbox));
        assert!(c.iter().any(|t| t == pick(&names::BOARD)) && !c.iter().any(|t| t == pick(&names::CONTROLS)));
        assert!(text(icons(Scheme::Keyboard, true, true)).contains(&"F1".to_string()));
        // Coin Shoot: only the pause.
        assert_eq!(text(icons(Scheme::Keyboard, true, false)), ["Esc"]);
        assert!(icons(Scheme::Controller(Kind::Xbox), false, false).is_empty());
    }

    #[test]
    fn a_prompt_is_as_wide_as_it_says() {
        use Prompt::*;
        for p in [Keys(&["Shift", "WASD"]), Either(&["Q", "E"]), Mouse(Click::Move), Mouse(Click::Left), Face(Pad::Menu), View, Pill(&["LB", "RB"]), Stick("L"), DPad([true; 4])] {
            for kind in Kind::ALL {
                let mut ui = Vec::new();
                p.draw(&mut ui, 100.0, 50.0, kind);
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for u in ui {
                let (a, b) = match u {
                    Ui::Rect(r, _) | Ui::RoundRect(r, ..) => (r[0], r[0] + r[2]),
                    Ui::Circle(c, r, _) => (c.0 - r, c.0 + r),
                    Ui::Tri(t, _) => (t.iter().map(|p| p.0).fold(f32::MAX, f32::min), t.iter().map(|p| p.0).fold(f32::MIN, f32::max)),
                    _ => continue,
                };
                (lo, hi) = (lo.min(a), hi.max(b));
            }
            assert!((lo - 100.0).abs() < 0.6 && (hi - 100.0 - p.width()).abs() < 0.6, "{lo} {hi} {}", p.width());
            }
        }
    }
}
