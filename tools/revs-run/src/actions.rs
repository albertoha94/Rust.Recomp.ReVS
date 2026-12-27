//! The available-actions bar: bottom left in every menu, what the controller
//! or the keyboard does there ("(A) Select  (B) Back  (View) Help  (Menu) OK"),
//! for the control scheme in use (notice.rs), in the header's style: a
//! see-through dark plate, a teal underline, teal prompts and the game's own
//! font. lyt.rs moves any game button under it up, out of its way.

use crate::gfx::{label_width, Ui};
use crate::lang::{pick, Word};
use crate::notice::Scheme;
use crate::pads::{Face, Kind};

/// One action on the bar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Select,
    /// A on the game's own Help window (no box on its button yet): closes it.
    Close,
    Back,
    /// A ready guest in the lobby: not ready again.
    Cancel,
    /// The pause for everyone (pauseui.rs): B goes on.
    Continue,
    /// Back on the main menu: closes the game.
    Quit,
    /// Recomp settings: from row to row.
    Move,
    Help,
    Ok,
    /// The Match screen: the value the selection box is on.
    Change,
    /// Lobby: the colour of the portrait the selection box is on.
    Colour,
    /// Stage select, character select and the results: the next / previous
    /// page (their arrows).
    Page,
    /// Inventory commands (the game's BtnSel1-4); Use is Equip's button for
    /// an item that isn't a weapon.
    Equip,
    Use,
    Give,
    Combine,
    Discard,
}

impl Act {
    #[cfg(test)]
    const ALL: [Act; 17] = [
        Act::Select, Act::Close, Act::Back, Act::Cancel, Act::Continue, Act::Quit, Act::Move, Act::Help, Act::Ok, Act::Change, Act::Colour, Act::Page, Act::Equip, Act::Use, Act::Give, Act::Combine, Act::Discard,
    ];

    pub(crate) fn label(self) -> &'static str {
        pick(self.word())
    }

    /// (The game's own words, but Select, Close, Back, Help, Change, Color.)
    fn word(self) -> &'static Word {
        match self {
            Act::Select => &["Select", "Choisir", "Elegir", "选择", "選擇"],
            Act::Close => &["Close", "Fermer", "Cerrar", "确定", "確定"],
            Act::Back => &["Back", "Retour", "Volver", "返回", "返回"],
            Act::Cancel => &["Cancel", "Annuler", "Cancelar", "取消", "取消"],
            Act::Continue => &crate::pauseui::GO_ON,
            Act::Quit => &["Quit", "Abandonner", "Retirarse", "退出", "退出"],
            Act::Move => &["Move", "Aller", "Mover", "移动", "移動"],
            Act::Help => &["Help", "Aide", "Ayuda", "帮助", "幫助"],
            Act::Ok => &["OK", "OK", "Aceptar", "OK", "OK"],
            Act::Change => &["Change", "Changer", "Cambiar", "更改", "更改"],
            Act::Colour => &["Color", "Couleur", "Color", "换色", "換色"],
            Act::Page => &["Page", "Page", "Página", "换页", "換頁"],
            Act::Equip => &["Equip", "Équiper", "Equipar", "装备", "裝備"],
            Act::Use => &["Use", "Utiliser", "Usar", "使用", "使用"],
            Act::Give => &["Give", "Donner", "Dar", "递交", "遞交"],
            Act::Combine => &["Combine", "Combiner", "Combinar", "组合", "組合"],
            Act::Discard => &["Discard", "Jeter", "Descartar", "舍弃", "捨棄"],
        }
    }

    /// Its controller button.
    fn pad(self) -> Pad {
        match self {
            Act::Select | Act::Close => Pad::Face("A"),
            Act::Back | Act::Cancel | Act::Continue | Act::Quit => Pad::Face("B"),
            Act::Move => Pad::UpDown,
            Act::Help => Pad::View,
            Act::Ok => Pad::Menu,
            Act::Change | Act::Colour | Act::Page => Pad::Bumpers,
            Act::Equip | Act::Use => Pad::Pill("RT"),
            Act::Give => Pad::Pill("RB"),
            Act::Combine => Pad::Face("X"),
            Act::Discard => Pad::Pill("LB"),
        }
    }

    /// Its keys (several: either one, shown "Q / E"; none: not on the keyboard's bar).
    fn keys(self) -> &'static [&'static str] {
        match self {
            Act::Select | Act::Close => &["Enter"],
            Act::Back | Act::Cancel | Act::Continue | Act::Quit => &["Esc"],
            Act::Move => &["W", "S"],
            Act::Help => &["F2"],
            // No key: Enter on the selected OK does it.
            Act::Ok => &[],
            Act::Change | Act::Colour | Act::Page => &["Q", "E"],
            Act::Equip | Act::Use => &["1"],
            Act::Give => &["2"],
            Act::Combine => &["3"],
            Act::Discard => &["4"],
        }
    }
}

/// A controller's button, by its name on an Xbox controller; drawn as the
/// player's own kind has it (pads.rs).
#[derive(Clone, Copy)]
pub(crate) enum Pad {
    /// A round face button.
    Face(&'static str),
    /// The small one on the left: View (two overlapping windows), Create
    /// (three rays), minus.
    View,
    /// The small one on the right: Menu, Options (three lines), plus.
    Menu,
    /// The D-pad's up and down.
    UpDown,
    /// LB and RB, two small pills.
    Bumpers,
    /// One of them.
    Pill(&'static str),
}

/// Bumper pill width (points) and the space between the two.
const PILL_W: f32 = 17.0;
const PILL_GAP: f32 = 2.0;

fn pad_w(p: Pad) -> f32 {
    match p {
        Pad::Bumpers => 2.0 * PILL_W + PILL_GAP,
        Pad::Pill(_) => PILL_W,
        _ => PROMPT,
    }
}

const TEAL: [f32; 3] = [0.33, 0.78, 0.68];
const TEAL_HI: [f32; 3] = [0.66, 0.97, 0.88];
const INK: [f32; 4] = [0.02, 0.07, 0.07, 1.0];
const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];

/// Bar height, margin from the screen's edge, text size, prompt size (points).
pub const H: f32 = 18.0;
const MARGIN: f32 = 4.0;
const TEXT: f32 = 13.0;
const KEY_TEXT: f32 = 10.0;
const FACE_TEXT: f32 = 12.0;
pub(crate) const PROMPT: f32 = 13.0;
/// Space inside the plate's ends, between a prompt and its label, between actions.
const PAD_X: f32 = 6.0;
const GAP_IN: f32 = 3.0;
const GAP: f32 = 9.0;

fn rgba(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

/// Width of a prompt.
fn prompt_w(scheme: Scheme, a: Act) -> f32 {
    match scheme {
        Scheme::Controller(_) => pad_w(a.pad()),
        Scheme::Keyboard => {
            let keys = a.keys();
            keys.iter().map(|k| key_w(k)).sum::<f32>() + (keys.len() as f32 - 1.0) * 8.0
        }
    }
}

fn key_w(k: &str) -> f32 {
    (label_width(k, KEY_TEXT) + 6.0).max(PROMPT)
}

/// The actions the scheme has a button for.
fn shown(scheme: Scheme, acts: &[Act]) -> Vec<Act> {
    acts.iter().copied().filter(|a| scheme != Scheme::Keyboard || !a.keys().is_empty()).collect()
}

/// The bar's rectangle (x, y, w, h) for these actions.
pub fn rect(scheme: Scheme, acts: &[Act]) -> Option<[f32; 4]> {
    let acts = &shown(scheme, acts)[..];
    if acts.is_empty() {
        return None;
    }
    let w: f32 = acts.iter().map(|&a| prompt_w(scheme, a) + GAP_IN + label_width(a.label(), TEXT)).sum::<f32>()
        + GAP * (acts.len() as f32 - 1.0)
        + 2.0 * PAD_X;
    Some([MARGIN, 320.0 - MARGIN - H, w, H])
}

/// The bar to draw.
pub fn frame(scheme: Scheme, acts: &[Act]) -> Vec<Ui> {
    let Some(r) = rect(scheme, acts) else { return Vec::new() };
    let acts = &shown(scheme, acts)[..];
    let mut ui = vec![
        Ui::Rect(r, [0.02, 0.07, 0.07, 0.5]),
        Ui::Rect([r[0], r[1] + r[3] - 1.0, r[2], 1.0], rgba(TEAL_HI, 1.0)),
    ];
    let cy = r[1] + (r[3] - 1.0) / 2.0;
    let mut x = r[0] + PAD_X;
    for &a in acts {
        match scheme {
            Scheme::Controller(kind) => match a.pad() {
                Pad::Bumpers => {
                    for (i, name) in ["LB", "RB"].into_iter().enumerate() {
                        keycap(&mut ui, kind.pill(name), [x + i as f32 * (PILL_W + PILL_GAP), cy - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0]);
                    }
                }
                Pad::Pill(name) => keycap(&mut ui, kind.pill(name), [x, cy - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0]),
                p => pad_prompt(&mut ui, p, (x + PROMPT / 2.0, cy), kind),
            },
            Scheme::Keyboard => {
                let mut kx = x;
                for (i, k) in a.keys().iter().enumerate() {
                    if i > 0 {
                        ui.push(Ui::Label((kx + 2.0, cy), "/".into(), KEY_TEXT, rgba(TEAL_HI, 1.0)));
                        kx += 8.0;
                    }
                    let w = key_w(k);
                    keycap(&mut ui, k, [kx, cy - PROMPT / 2.0, w, PROMPT]);
                    kx += w;
                }
            }
        }
        x += prompt_w(scheme, a) + GAP_IN;
        ui.push(Ui::Label((x, cy), a.label().into(), TEXT, WHITE));
        x += label_width(a.label(), TEXT) + GAP;
    }
    ui
}

/// A button of this kind of controller: a teal disc with a dark centre and
/// its symbol.
pub(crate) fn pad_prompt(ui: &mut Vec<Ui>, p: Pad, c: (f32, f32), kind: Kind) {
    let r = PROMPT / 2.0;
    if let Pad::UpDown = p {
        return crate::controls::dpad(ui, c, r, [true, true, false, false]);
    }
    ui.push(Ui::Circle(c, r, rgba(TEAL_HI, 1.0)));
    ui.push(Ui::Circle(c, r - 1.2, INK));
    let hi = rgba(TEAL_HI, 1.0);
    match p {
        Pad::Face(name) => match kind.face(name) {
            Face::Letter(letter) => {
                let w = label_width(letter, FACE_TEXT);
                ui.push(Ui::Label((c.0 - w / 2.0, c.1), letter.into(), FACE_TEXT, hi));
            }
            shape => ps_shape(ui, shape, c),
        },
        Pad::View if kind == Kind::Ps5 => {
            for angle in [-50f32, -90.0, -130.0] {
                ui.push(ray((c.0, c.1 + 2.34), angle, 0.91, 4.68, 0.55));
            }
        }
        Pad::View if kind == Kind::Switch => ui.push(Ui::Rect([c.0 - 2.4, c.1 - 0.5, 4.8, 1.0], hi)),
        Pad::Menu if kind == Kind::Switch => {
            ui.push(Ui::Rect([c.0 - 2.4, c.1 - 0.5, 4.8, 1.0], hi));
            ui.push(Ui::Rect([c.0 - 0.5, c.1 - 2.4, 1.0, 4.8], hi));
        }
        Pad::View => {
            // Two overlapping window outlines.
            for (dx, dy) in [(-1.3, -1.3), (1.3, 1.3)] {
                let f = [c.0 + dx - 2.0, c.1 + dy - 1.6, 4.0, 3.2];
                ui.push(Ui::Rect(f, INK));
                // (As bars: `Ui::Frame` can't fade.)
                ui.extend(crate::matchscr::outline(f, TEAL_HI, 0.8));
            }
        }
        Pad::Bumpers | Pad::Pill(_) | Pad::UpDown => {}
        Pad::Menu => {
            for dy in [-1.8, 0.0, 1.8] {
                ui.push(Ui::Rect([c.0 - 2.6, c.1 + dy - 0.45, 5.2, 0.9], hi));
            }
        }
    }
}

/// A bar from `from` to `to` points away from `c`, at `angle` degrees.
fn ray(c: (f32, f32), angle: f32, from: f32, to: f32, half: f32) -> Ui {
    let (dy, dx) = angle.to_radians().sin_cos();
    let p = |d: f32, side: f32| (c.0 + dx * d - dy * side, c.1 + dy * d + dx * side);
    let hi = rgba(TEAL_HI, 1.0);
    Ui::Poly(vec![p(from, half), p(to, half), p(to, -half), p(from, -half)], hi, hi)
}

/// What a PS5 controller has on its face buttons.
fn ps_shape(ui: &mut Vec<Ui>, shape: Face, c: (f32, f32)) {
    const K: f32 = 1.05;
    let hi = rgba(TEAL_HI, 1.0);
    let square = |half: f32| [c.0 - half, c.1 - half, 2.0 * half, 2.0 * half];
    let triangle = |up: f32, wide: f32, down: f32| vec![(c.0, c.1 - up * K), (c.0 + wide * K, c.1 + down * K), (c.0 - wide * K, c.1 + down * K)];
    match shape {
        Face::Cross => ui.extend([45.0, -45.0].map(|a| ray(c, a, -2.6 * K, 2.6 * K, 0.55 * K))),
        Face::Circle => ui.extend([Ui::Circle(c, 2.6 * K, hi), Ui::Circle(c, 1.75 * K, INK)]),
        Face::Square => ui.extend([Ui::Rect(square(2.3 * K), hi), Ui::Rect(square(1.4 * K), INK)]),
        Face::Triangle => ui.extend([Ui::Poly(triangle(2.9, 2.8, 2.0), hi, hi), Ui::Poly(triangle(1.1, 1.25, 1.15), INK, INK)]),
        Face::Letter(_) => {}
    }
}

/// A button in the middle of a menu's plate or at its left end: round, or a
/// pill (LB, RB, LT, RT).
pub(crate) fn badge(ui: &mut Vec<Ui>, name: &'static str, c: (f32, f32), kind: Kind) {
    if name.len() == 2 {
        keycap(ui, kind.pill(name), [c.0 - PILL_W / 2.0, c.1 - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0]);
    } else {
        pad_prompt(ui, Pad::Face(name), c, kind);
    }
}

/// A sentence with the A button of the player's controller where it has "@":
/// its width, and drawn from `at` on (left end, middle).
pub(crate) fn sentence_w(text: &str, size: f32) -> f32 {
    sentence(text, (0.0, 0.0), size, WHITE, Kind::Xbox).1
}

pub(crate) fn sentence(text: &str, at: (f32, f32), size: f32, colour: [f32; 4], kind: Kind) -> (Vec<Ui>, f32) {
    // (Of the message's own size, 25: a button 1.12 times the bar's in 26 points.)
    let k = 1.12 * (size / 25.0).max(0.8);
    let gap = 5.7 * size / 25.0;
    let (mut ui, mut x) = (Vec::new(), at.0);
    for (i, part) in text.split('@').enumerate() {
        if i > 0 {
            x += if x > at.0 { gap } else { 0.0 };
            let mut button = Vec::new();
            pad_prompt(&mut button, Pad::Face("A"), (0.0, 0.0), kind);
            ui.extend(button.into_iter().map(|u| u.scaled(k, (x + PROMPT / 2.0 * k, at.1 + 0.3))));
            x += PROMPT * k + if part.trim().is_empty() { 0.0 } else { gap };
        }
        let part = part.trim();
        if !part.is_empty() {
            ui.push(Ui::Label((x, at.1), part.into(), size, colour));
            x += label_width(part, size);
        }
    }
    (ui, x - at.0)
}

/// A key: a teal keycap with its name.
pub(crate) fn keycap(ui: &mut Vec<Ui>, name: &str, r: [f32; 4]) {
    ui.push(Ui::RoundRect(r, 2.5, rgba(TEAL_HI, 1.0), rgba(TEAL, 1.0)));
    ui.push(Ui::RoundRect([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.5], 1.8, [0.05, 0.15, 0.14, 1.0], INK));
    let w = label_width(name, KEY_TEXT);
    ui.push(Ui::Label((r[0] + (r[2] - w) / 2.0, r[1] + r[3] / 2.0 - 0.5), name.into(), KEY_TEXT, rgba(TEAL_HI, 1.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_in_every_language() {
        Act::ALL.iter().for_each(|a| crate::lang::tests::check(a.word()));
    }

    #[test]
    fn the_whole_bar_can_fade() {
        // (The Match screen takes the bar along when it fades.)
        for s in Scheme::all() {
            for a in Act::ALL {
                assert!(!frame(s, &[a]).iter().any(|u| matches!(u, Ui::Frame(..))), "{a:?}");
            }
        }
    }

    /// Each kind's own labels on the bar, and no other's.
    #[test]
    fn the_bar_has_the_pads_labels() {
        let text = |k: Kind, acts: &[Act]| -> Vec<String> {
            frame(Scheme::Controller(k), acts).into_iter().filter_map(|u| if let Ui::Label(_, t, ..) = u { Some(t) } else { None }).collect()
        };
        let page = |k| text(k, &[Act::Page])[..2].to_vec();
        assert_eq!(Kind::ALL.map(page), [["LB", "RB"], ["L1", "R1"], ["L", "R"], ["L1", "R1"]].map(|v| v.map(String::from).to_vec()));
        let first = |k, a| text(k, &[a])[0].clone();
        assert_eq!((first(Kind::Switch, Act::Select), first(Kind::Switch, Act::Back), first(Kind::Switch, Act::Combine)), ("A".into(), "B".into(), "Y".into()));
        assert_eq!((first(Kind::Switch, Act::Equip), first(Kind::Ps5, Act::Equip)), ("ZR".into(), "R2".into()));
        // The PS5's shapes are drawn.
        assert_eq!(text(Kind::Ps5, &[Act::Select, Act::Combine]).len(), 2);
    }

    #[test]
    fn a_sentence_with_a_button() {
        let labels = |t: &str| sentence(t, (10.0, 5.0), 25.0, WHITE, Kind::Ps5).0.into_iter().filter_map(|u| if let Ui::Label(_, t, ..) = u { Some(t) } else { None }).collect::<Vec<_>>();
        assert_eq!(labels("Press @ to continue"), ["Press", "to continue"]);
        let w = |t: &str| label_width(t, 25.0);
        assert!((sentence_w("Press @ to continue", 25.0) - w("Press") - w("to continue") - 26.0).abs() < 0.1);
        assert!(sentence_w("Pulsa @", 25.0) < w("Pulsa") + 21.0);
    }

    #[test]
    fn bar_fits_and_grows() {
        let one = rect(Scheme::Controller(Kind::Xbox), &[Act::Select]).unwrap();
        let four = rect(Scheme::Controller(Kind::Xbox), &[Act::Select, Act::Back, Act::Help, Act::Ok]).unwrap();
        assert!(four[2] > one[2]);
        assert_eq!(one[1] + one[3], 320.0 - MARGIN);
        assert!(rect(Scheme::Keyboard, &[]).is_none());
        assert!(frame(Scheme::Keyboard, &[Act::Ok]).is_empty());
        assert!(!frame(Scheme::Controller(Kind::Xbox), &[Act::Ok]).is_empty());
    }
}

/// One key or button prompt in the bar's style, `size` points tall,
/// centred on `c` (the interact prompt under the match's message window,
/// lyt.rs `event_icon`): drawn at the bar's size and scaled up.
pub fn prompt(scheme: Scheme, key: &str, face: &'static str, c: (f32, f32), size: f32) -> Vec<Ui> {
    let mut ui = Vec::new();
    match scheme {
        Scheme::Controller(kind) => pad_prompt(&mut ui, Pad::Face(face), (0.0, 0.0), kind),
        Scheme::Keyboard => {
            let w = key_w(key);
            keycap(&mut ui, key, [-w / 2.0, -PROMPT / 2.0, w, PROMPT]);
        }
    }
    let k = size / PROMPT;
    ui.into_iter().map(|u| u.scaled(k, c)).collect()
}
