//! The selector: a setting you step through, in the format of the game's own
//! Control Settings page (approved 2026-12-23): a strip with its name, under it
//! a strip with the value between two arrow buttons, all from the game's
//! sheets. The Match screen's Match Type and Players (matchscr.rs), character
//! select's colour and laser sight (colorui.rs); the game's own two aim speeds
//! follow the same rules (ctlpage.rs).
//!
//! The rules: the selection box goes around the whole value line. Q / E, LB /
//! RB and the wheel step it, Enter / A / a click on the value the next one, a
//! click on an arrow one step. An arrow that leads nowhere is grey and does
//! nothing. One that can't be changed has no arrows and never has the box.

use crate::gfx::{label_width, Ui};
use crate::matchscr::pic;
use crate::textures::Sheet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

type R = [f32; 4];

/// The value line's height, and an arrow button's width in it (the game's 26
/// and 45.5, at 73 %).
pub const H: f32 = 19.0;
const ARROW: f32 = 33.25;
/// The value's strip goes this far under each arrow.
const UNDER: f32 = 15.0;
/// The name's strip: its height, the space under it, how much narrower it is
/// at each end.
const NAME_H: f32 = 15.0;
const NAME_GAP: f32 = 3.5;
const INSET: f32 = 6.0;
const NAME_SIZE: f32 = 15.0;
const VALUE_SIZE: f32 = 18.0;
/// Text sizes in Chinese (its letters fill more of the line).
const CHINESE: f32 = 0.86;

const GREY: [f32; 4] = [0.808, 0.808, 0.808, 1.0];
const DIM: [f32; 4] = [0.55, 0.62, 0.60, 1.0];
/// An arrow that leads nowhere; the strips of one that can't be changed.
const END_TINT: [f32; 4] = [0.42, 0.42, 0.42, 0.8];
const READ_ONLY: f32 = 0.6;

/// The arrow buttons on the plates' sheet: left, right; as they are, pressed.
/// Around each `EDGE` of soft light.
const ARROWS: [R; 2] = [[380.5, 436.75, 48.0, 28.5], [381.5, 469.75, 48.0, 28.5]];
const PRESSED: [R; 2] = [[319.75, 435.75, 49.5, 30.5], [320.75, 468.75, 49.5, 30.5]];
const EDGE: f32 = 1.25;
/// The grey strip with soft ends on the windows' sheet, and the long one its
/// middle comes from when it has to be much longer or shorter.
const STRIP: R = [334.0, 280.0, 168.0, 26.0];
const LONG: [f32; 2] = [60.0, 426.0];
const STRIP_END: f32 = 44.0;

/// What is drawn before the value.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    None,
    /// A colour ball.
    Ball([f32; 3]),
    /// The laser sight: a beam and its dot.
    Laser([f32; 3]),
}

impl Icon {
    fn width(self) -> f32 {
        match self {
            Icon::None => 0.0,
            Icon::Ball(_) => 11.5,
            Icon::Laser(_) => 17.0,
        }
    }
}

/// A selector as it stands. `at`: the value line, from the left arrow's edge to
/// the right one's (the selection box goes around it).
pub struct Selector<'a> {
    pub at: R,
    /// Its name in the button list (whose arrow is pressed: `light`).
    pub id: &'a str,
    /// The strip above it (none: only the value line).
    pub name: Option<&'a str>,
    pub value: &'a str,
    pub icon: Icon,
    /// There is a value further that way.
    pub left: bool,
    pub right: bool,
    /// It can be changed.
    pub live: bool,
}

/// Its parts, to draw.
pub fn ui(s: &Selector) -> Vec<Ui> {
    let [x, y, w, h] = s.at;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (text, solid) = if s.live { (GREY, 1.0) } else { (DIM, READ_ONLY) };
    let k = if crate::lang::chinese() { CHINESE } else { 1.0 };
    let mut ui = Vec::new();
    if let Some(name) = s.name {
        let r = [x + INSET, y - NAME_GAP - NAME_H, w - 2.0 * INSET, NAME_H];
        strip(&mut ui, r, solid);
        let size = fitting(name, NAME_SIZE * k, w - 20.0);
        ui.push(Ui::Label((cx - label_width(name, size) / 2.0, r[1] + NAME_H / 2.0 - 0.2), name.into(), size, text));
    }
    if s.live {
        strip(&mut ui, [x + ARROW - UNDER, y, w - 2.0 * (ARROW - UNDER), h], solid);
        let lit = lit(s.id);
        for (i, live) in [s.left, s.right].into_iter().enumerate() {
            ui.push(arrow(i, [x + i as f32 * (w - ARROW), y, ARROW, h], live, lit == Some([-1, 1][i])));
        }
    } else {
        strip(&mut ui, [x + INSET, y, w - 2.0 * INSET, h], solid);
    }
    let gap = if s.icon == Icon::None { 0.0 } else { 4.0 };
    let icon = s.icon.width();
    let room = if s.live { w - 2.0 * ARROW - 2.0 } else { w - 30.0 };
    let size = fitting(s.value, VALUE_SIZE * k, room - icon - gap);
    let left = cx - (icon + gap + label_width(s.value, size)) / 2.0;
    match s.icon {
        Icon::None => {}
        Icon::Ball(c) => ui.extend(crate::colorui::ball((left + icon / 2.0, cy), 4.5, c)),
        Icon::Laser([r, g, b]) => {
            ui.push(Ui::Rect([left, cy - 0.75, 12.0, 1.5], [r, g, b, 0.85]));
            ui.push(Ui::Circle((left + 13.0, cy), 3.0, [r, g, b, 1.0]));
            ui.push(Ui::Circle((left + 13.0, cy), 1.3, [1.0, 1.0, 1.0, 0.9]));
        }
    }
    ui.push(Ui::Label((left + icon + gap, cy - 0.2), s.value.into(), size, text));
    ui
}

/// An arrow button (0 left, 1 right) in `r`; `live`: it leads somewhere.
pub(crate) fn arrow(i: usize, r: R, live: bool, pressed: bool) -> Ui {
    button(if live && pressed { PRESSED[i] } else { ARROWS[i] }, r, if live { [1.0; 4] } else { END_TINT })
}

/// The sheet's picture `src` so that its solid part fills `r`.
fn button(src: R, r: R, colour: [f32; 4]) -> Ui {
    let (kx, ky) = (r[2] / (src[2] - 2.0 * EDGE), r[3] / (src[3] - 2.0 * EDGE));
    pic(Sheet::Plates, src, [r[0] - EDGE * kx, r[1] - EDGE * ky, src[2] * kx, src[3] * ky], colour)
}

/// The grey strip in `r`. Near its own length it is one picture; else its
/// ends keep their shape.
pub(crate) fn strip(ui: &mut Vec<Ui>, r: R, solid: f32) {
    let [x, y, w, h] = r;
    let [sx, sy, sw, sh] = STRIP;
    let k = h / sh;
    let colour = [1.0, 1.0, 1.0, solid];
    if (0.6..1.5).contains(&(w / (sw * k))) {
        ui.push(pic(Sheet::Windows, STRIP, r, colour));
        return;
    }
    let end = (STRIP_END * k).min(w * 0.3);
    let mid = w - 2.0 * end;
    ui.push(pic(Sheet::Windows, [sx, sy, STRIP_END, sh], [x, y, end, h], colour));
    ui.push(pic(Sheet::Windows, [LONG[0], LONG[1], mid / k, sh], [x + end, y, mid, h], colour));
    ui.push(pic(Sheet::Windows, [sx + sw - STRIP_END, sy, STRIP_END, sh], [x + w - end, y, end, h], colour));
}

/// A page number between the game's big round arrows (character select, the
/// stage pages): the strip behind it, nothing to press (approved 2026-12-24).
pub fn counter(at: R, text: &str, size: f32) -> Vec<Ui> {
    let mut ui = Vec::new();
    strip(&mut ui, at, 1.0);
    let [x, y, w, h] = at;
    ui.push(Ui::Label((x + (w - label_width(text, size)) / 2.0, y + h / 2.0 - 0.2), text.into(), size, GREY));
    ui
}

/// The size, `size` at most, at which `text` is no wider than `w`.
pub(crate) fn fitting(text: &str, mut size: f32, w: f32) -> f32 {
    while label_width(text, size) > w && size > 8.0 {
        size -= 0.5;
    }
    size
}

/// Where a press at `p` lands on the value line `at` whose arrows are `arrow`
/// wide: -1 / 1 an arrow, 0 the value, None beside it.
pub fn part([x, y, w, h]: R, arrow: f32, p: (f32, f32)) -> Option<i32> {
    if p.0 < x || p.1 < y || p.0 >= x + w || p.1 >= y + h {
        return None;
    }
    Some(if p.0 < x + arrow { -1 } else if p.0 >= x + w - arrow { 1 } else { 0 })
}

/// The same for one of the port's own.
pub fn hit(at: R, p: (f32, f32)) -> Option<i32> {
    part(at, ARROW, p)
}

// ---- The arrow being pressed ----

/// What holds an arrow down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By {
    /// A key or a controller's button.
    Key,
    Mouse,
    /// The wheel: nothing to hold.
    Wheel,
}

struct Lit {
    id: String,
    d: i32,
    by: By,
    since: Instant,
    held: bool,
}
static LIT: Mutex<Option<Lit>> = Mutex::new(None);
/// It shows pressed at least this long.
const SHORTEST: Duration = Duration::from_millis(100);

/// Selector `id`'s arrow (`d`: -1 left, 1 right) goes down.
pub fn light(id: &str, d: i32, by: By) {
    *LIT.lock().unwrap() = Some(Lit { id: id.into(), d, by, since: Instant::now(), held: by != By::Wheel });
}

/// ... and up again.
pub fn lift(by: By) {
    if let Some(l) = LIT.lock().unwrap().as_mut().filter(|l| l.by == by) {
        l.held = false;
    }
}

/// The arrow of `id` that shows pressed now.
pub fn lit(id: &str) -> Option<i32> {
    LIT.lock().unwrap().as_ref().filter(|l| l.id == id && (l.held || l.since.elapsed() < SHORTEST)).map(|l| l.d)
}

/// Tests that press arrows take turns (`LIT` is one for all).
#[cfg(test)]
pub static ONE_BY_ONE: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    const AT: R = [354.0, 58.0, 120.0, 19.0];

    #[test]
    fn a_press_lands_on_what_is_drawn() {
        assert_eq!(hit(AT, (355.0, 60.0)), Some(-1));
        assert_eq!(hit(AT, (387.0, 60.0)), Some(-1));
        assert_eq!(hit(AT, (388.0, 60.0)), Some(0));
        assert_eq!(hit(AT, (414.0, 67.0)), Some(0));
        assert_eq!(hit(AT, (441.0, 76.0)), Some(1));
        assert_eq!(hit(AT, (473.0, 76.0)), Some(1));
        // The name isn't part of it.
        assert_eq!(hit(AT, (414.0, 50.0)), None);
        assert_eq!(hit(AT, (474.0, 60.0)), None);
    }

    fn pics(s: &Selector) -> Vec<(Sheet, R, [f32; 4])> {
        ui(s).into_iter().filter_map(|u| if let Ui::Pic { sheet, src, colour, .. } = u { Some((sheet, src, colour)) } else { None }).collect()
    }

    #[test]
    fn its_looks() {
        let _one = ONE_BY_ONE.lock().unwrap_or_else(|e| e.into_inner());
        let s = |left, right, live| Selector { at: AT, id: "looks", name: Some("Players"), value: "8", icon: Icon::None, left, right, live };
        let arrows = |s: &Selector| pics(s).into_iter().filter(|p| p.0 == Sheet::Plates).collect::<Vec<_>>();
        let a = arrows(&s(true, false, true));
        assert_eq!(a.iter().map(|p| p.1).collect::<Vec<_>>(), ARROWS);
        assert_eq!((a[0].2, a[1].2), ([1.0; 4], END_TINT));
        // It can't be changed: both strips, no arrows.
        assert!(arrows(&s(true, true, false)).is_empty());
        assert_eq!(pics(&s(true, true, false)).len(), 2);
        // Pressed, but not where it leads nowhere.
        light("looks", 1, By::Key);
        assert_eq!(arrows(&s(true, true, true))[1].1, PRESSED[1]);
        assert_eq!(arrows(&s(true, false, true))[1].1, ARROWS[1]);
        assert_eq!(lit("another"), None);
        lift(By::Mouse);
        std::thread::sleep(SHORTEST);
        assert_eq!(lit("looks"), Some(1), "still held");
        lift(By::Key);
        assert_eq!(lit("looks"), None);
        light("looks", -1, By::Wheel);
        assert_eq!(lit("looks"), Some(-1));
        std::thread::sleep(SHORTEST);
        assert_eq!(lit("looks"), None);
    }

    #[test]
    fn everything_stays_in_its_place() {
        // (110 wide: the results' page number.)
        for w in [110.0, 120.0, 142.0] {
            for live in [true, false] {
                let s = Selector { at: [100.0, 58.0, w, H], id: "", name: Some("Laser Sight"), value: "Match \u{e0} mort", icon: Icon::Laser([1.0; 3]), left: true, right: true, live };
                for u in ui(&s) {
                    let (l, r) = match u {
                        Ui::Pic { at, .. } => (at[0], at[0] + at[2]),
                        Ui::Label(p, t, size, _) => (p.0, p.0 + label_width(&t, size)),
                        _ => continue,
                    };
                    assert!(l >= 100.0 - 1.0 && r <= 100.0 + w + 1.0, "{w} {l} {r}");
                }
            }
        }
    }
}
