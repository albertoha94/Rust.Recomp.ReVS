//! The port's global header, on every screen: a message at the top left for
//! a few seconds (hidden otherwise), and with it, at the top right, the icon
//! of the control scheme in use.
//!
//! - At start: the icon alone, until a few seconds after the first input.
//!
//! Everything fades in and out; an icon flashes for its first seconds.
//! - Switching between keyboard / mouse and a controller, or to another kind
//!   of controller (pads.rs): "Control scheme changed." and the new scheme's
//!   icon. In a match under your place (`LOW`).
//! - A controller unplugged: "Control disconnected". In split-screen the player
//!   it belonged to gets "Controller disconnected. Press (A) to continue" instead,
//!   in the middle under the timer (the match's "?" icon covers the top left),
//!   until a controller takes its place (split.rs `pad_lost`, `adopt`).
//!
//! The scheme is whatever sent the last input (input.rs calls `used`).

use crate::gfx::Ui;
use crate::lang::{pick, Word};
use crate::pads::{self, Kind};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scheme {
    Keyboard,
    /// And what is printed on its buttons (pads.rs).
    Controller(Kind),
}

impl Scheme {
    /// The controller in the player's hands.
    pub fn held() -> Scheme {
        Scheme::Controller(pads::current())
    }

    /// The kind of controller to draw, where a screen shows one's button to
    /// somebody at the keyboard too.
    pub fn kind(self) -> Kind {
        match self {
            Scheme::Keyboard => pads::any(),
            Scheme::Controller(k) => k,
        }
    }

    /// The keyboard and every kind of controller.
    pub fn all() -> [Scheme; 5] {
        [Scheme::Keyboard, Scheme::Controller(Kind::Xbox), Scheme::Controller(Kind::Ps5), Scheme::Controller(Kind::Switch), Scheme::Controller(Kind::Deck)]
    }
}

/// A message fades in over FADE_IN, stays until SHOW (seconds), then fades
/// out over FADE. An icon flashes for FLASH seconds after it appears.
const FADE_IN: f64 = 0.3;
const SHOW: f64 = 2.5;
const FADE: f64 = 0.5;
const FLASH: f64 = 2.0;
const FLASH_HZ: f64 = 2.5;
/// Text size (the game's font: cell height) and the header's margin, landscape points.
const TEXT: f32 = 13.0;
const MARGIN: f32 = 4.0;
/// Top of the lost controller's message: under the match's timer.
const LOST_Y: f32 = 40.0;
/// Top of the other messages in a match: under your place (leaderboard.rs).
const LOW: f32 = 48.0;
/// In a Team match: under the partner's panel, which ends at 87.
const LOW_TEAM: f32 = 90.0;
/// The game's menu teal, and its brighter edge.
const TEAL: [f32; 3] = [0.33, 0.78, 0.68];
const TEAL_HI: [f32; 3] = [0.62, 0.95, 0.86];

struct State {
    /// None until the first input (the icon then follows the controllers).
    scheme: Option<Scheme>,
    /// The message and when it was shown.
    msg: Option<(&'static Word, f64)>,
    /// When the first input came (the start icon fades after it).
    first_input: Option<f64>,
    /// When the header was first drawn (the start icon fades in from then).
    start: Option<f64>,
    /// Split-screen: this player's controller is gone.
    lost: bool,
    /// Opacity of that message (it fades like the others), and the last frame's time.
    lost_a: f32,
    /// How far the message has made way for the leaderboard.
    board_a: f32,
    last: f64,
}

const CHANGED: Word = ["Control scheme changed.", "Commandes changées.", "Controles cambiados.", "操作方式已更改", "操作方式已變更"];
const UNPLUGGED: Word = ["Control disconnected", "Manette déconnectée", "Mando desconectado", "连接已断开", "手把已中斷連線"];

/// The word in the game's language; in English until the game's font is there
/// (the port's small letters, which stand in for it, are ASCII).
fn say(w: &Word) -> &'static str {
    if crate::font::get().is_some_and(|f| f.pages().is_some()) { pick(w) } else { w[0] }
}

/// What a split-screen player whose controller dropped out reads: the pause's
/// two lines as one.
fn lost_text() -> String {
    let [gone, press] = crate::pauseui::YOURS_GONE.each_ref().map(say);
    format!("{gone}{}{press}", if gone.is_ascii() || gone.ends_with('.') { " " } else { "，" })
}

static STATE: Mutex<State> = Mutex::new(State { scheme: None, msg: None, first_input: None, start: None, lost: false, lost_a: 0.0, board_a: 0.0, last: 0.0 });

/// Input came from `s` at time `now`.
pub fn used(s: Scheme, now: f64) {
    let mut st = STATE.lock().unwrap();
    if st.scheme.is_some_and(|old| old != s) {
        st.msg = Some((&CHANGED, now));
    }
    if st.scheme != Some(s) {
        println!("control scheme: {s:?}");
    }
    st.scheme = Some(s);
    st.first_input.get_or_insert(now);
}

/// A controller was unplugged; `left` are still connected.
pub fn disconnected(left: usize, now: f64) {
    let mut st = STATE.lock().unwrap();
    st.msg = Some((&UNPLUGGED, now));
    if let Some(Scheme::Controller(_)) = st.scheme {
        st.scheme = Some(if left > 0 {
            Scheme::held()
        } else if pads::on_deck() {
            // (Its own controls are still there, also where SDL has none.)
            Scheme::Controller(Kind::Deck)
        } else {
            Scheme::Keyboard
        });
    }
}

/// Split-screen: this player's controller dropped out; the message stays
/// until `pad_back`.
pub fn pad_lost() {
    let mut st = STATE.lock().unwrap();
    st.lost = true;
    st.msg = None;
    println!("notice: {} {}", crate::pauseui::YOURS_GONE[0][0], crate::pauseui::YOURS_GONE[1][0]);
}

/// Another controller took its place (or player 1 went on with the keyboard,
/// or the split-screen ended).
pub fn pad_back() {
    let mut st = STATE.lock().unwrap();
    if st.lost {
        st.lost = false;
        println!("notice: controller back");
    }
}

/// The scheme in use (before any input: a controller if one is connected).
pub fn scheme(pads: usize) -> Scheme {
    STATE.lock().unwrap().scheme.unwrap_or(if pads > 0 || crate::split::child().is_some() { Scheme::held() } else { Scheme::Keyboard })
}

fn mix(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

/// Opacity of something appearing at `since`: fading in.
fn fade_in(now: f64, since: f64) -> f32 {
    ((now - since) / FADE_IN).clamp(0.0, 1.0) as f32
}

/// Opacity of something that goes `SHOW` seconds after `since`: fading out.
fn fade_out(now: f64, since: f64) -> f32 {
    (1.0 - (now - since - SHOW) / FADE).clamp(0.0, 1.0) as f32
}

/// The most the corner's message may take, in points: the match's "?" is next.
const CORNER_W: f32 = 96.0;

fn top(play: bool, team: bool) -> f32 {
    match (play, team) {
        (false, _) => MARGIN,
        (true, false) => LOW,
        (true, true) => LOW_TEAM,
    }
}

/// The header to draw now (empty when there is nothing to show); `play`: in
/// a match, your place is shown (also under the pause).
pub fn frame(now: f64, pads: usize, play: bool) -> Vec<Ui> {
    let mut st = STATE.lock().unwrap();
    let start = *st.start.get_or_insert(now);
    let scheme = st.scheme.unwrap_or(if pads > 0 || crate::split::child().is_some() { Scheme::held() } else { Scheme::Keyboard });
    let step = (now - st.last).clamp(0.0, 0.1) as f32;
    st.last = now;
    st.lost_a = if st.lost { (st.lost_a + step / FADE_IN as f32).min(1.0) } else { (st.lost_a - step / FADE as f32).max(0.0) };
    // (The leaderboard, while it is held, has the place to itself.)
    let held = play && crate::leaderboard::is_open();
    st.board_a = if held { (st.board_a + step / FADE_IN as f32).min(1.0) } else { (st.board_a - step / FADE as f32).max(0.0) };
    // (The pause for everyone says it in its own window: pauseui.rs.)
    let lost_a = if crate::pauseui::covers() { 0.0 } else { st.lost_a };
    let msg = st.msg.as_ref().map(|(word, since)| (say(word), *since, fade_in(now, *since) * fade_out(now, *since))).filter(|m| m.2 > 0.0);
    // The icon: with a message, and at start until after the first input.
    let start_a = fade_in(now, start) * st.first_input.map_or(1.0, |t| fade_out(now, t));
    let msg_a = msg.map_or(0.0, |m| m.2);
    // (It would lie over the weapon circle: not while the quick inventory is open.)
    let icon_a = if crate::quick::is_open() { 0.0 } else { msg_a.max(start_a).max(lost_a) };
    // The icon (re)appears with each message: it flashes from then.
    let shown_since = msg.map_or(start, |m| m.1.max(start));
    let mut ui = Vec::new();
    // (The lost controller's message has the place to itself.)
    let lost = lost_text();
    let lost_at = ((480.0 - crate::actions::sentence_w(&lost, TEXT) - 12.0) / 2.0, LOST_Y);
    let plate = if lost_a > 0.0 { Some((lost.as_str(), lost_a, lost_at)) } else { msg.map(|(text, _, a)| (text, a * (1.0 - st.board_a), (MARGIN, top(play, crate::eight::team())))) };
    if let Some((text, a, (x, y))) = plate {
        // A see-through plate with a teal underline, like the game's bars.
        // (The Chinese font's Latin letters are wide: smaller, so that the
        // message in the corner ends before the match's "?".)
        let room = if lost_a > 0.0 { f32::MAX } else { CORNER_W };
        let mut size = TEXT;
        while crate::actions::sentence_w(text, size) + 12.0 > room && size > TEXT * 0.6 {
            size -= 0.5;
        }
        let w = crate::actions::sentence_w(text, size) + 12.0;
        ui.push(Ui::Rect([x, y, w, 15.0], [0.02, 0.07, 0.07, 0.5 * a]));
        ui.push(Ui::Rect([x, y + 14.0, w, 1.0], mix(TEAL_HI, a)));
        // (The button the lost controller has.)
        ui.extend(crate::actions::sentence(text, (x + 6.0, y + 7.5), size, [0.93, 0.93, 0.89, 1.0], pads::current()).0.into_iter().map(|u| u.faded(a)));
    }
    if icon_a > 0.0 {
        // Flashing for its first seconds: the icon pulses, the plate stays.
        let t = now - shown_since;
        let pulse = if t < FLASH { (0.625 + 0.375 * (t * FLASH_HZ * std::f64::consts::TAU).cos()) as f32 } else { 1.0 };
        let (iw, ih) = (44.0, 30.0);
        let ix = 480.0 - MARGIN - iw;
        ui.push(Ui::Rect([ix, MARGIN, iw, ih], [0.02, 0.07, 0.07, 0.5 * icon_a]));
        ui.push(Ui::Rect([ix, MARGIN + ih - 1.0, iw, 1.0], mix(TEAL_HI, icon_a)));
        ui.extend(icon(scheme, (ix + iw / 2.0, MARGIN + ih / 2.0 - 0.5), icon_a * pulse));
    }
    ui
}

/// The controller's outline and the band above it (bumpers and the guide
/// button's part), in the reference picture's units (980 x 980).
const PAD_BODY: [(f32, f32); 40] = [
    (165.0, 285.0), (230.0, 262.0), (290.0, 246.0), (318.0, 252.0), (342.0, 268.0), (372.0, 300.0), (398.0, 326.0),
    (430.0, 338.0), (550.0, 338.0), (582.0, 326.0), (608.0, 300.0), (638.0, 268.0), (662.0, 252.0), (690.0, 246.0),
    (750.0, 262.0), (815.0, 285.0), (848.0, 318.0), (878.0, 410.0), (902.0, 510.0), (915.0, 610.0), (912.0, 705.0),
    (888.0, 778.0), (842.0, 802.0), (800.0, 785.0), (745.0, 722.0), (695.0, 665.0), (660.0, 650.0), (320.0, 650.0),
    (285.0, 665.0), (235.0, 722.0), (180.0, 785.0), (138.0, 802.0), (92.0, 778.0), (68.0, 705.0), (65.0, 610.0),
    (78.0, 510.0), (102.0, 410.0), (132.0, 318.0), (148.0, 300.0), (157.0, 291.0),
];
const PAD_BAND: [(f32, f32); 20] = [
    (182.0, 250.0), (205.0, 220.0), (255.0, 200.0), (305.0, 186.0), (338.0, 188.0), (378.0, 210.0), (602.0, 210.0),
    (642.0, 188.0), (675.0, 186.0), (725.0, 200.0), (775.0, 220.0), (798.0, 250.0), (745.0, 236.0), (690.0, 228.0),
    (650.0, 238.0), (590.0, 304.0), (550.0, 316.0), (430.0, 316.0), (390.0, 304.0), (330.0, 238.0),
];

/// The Deck's icon with its frame `more` thicker above and below the screen.
/// As drawn (0.72) it is thinner than a pixel in a small part of a
/// split-screen, and gone.
fn rim(u: Ui, kind: Kind, more: f32) -> Ui {
    match u {
        Ui::RoundRect([x, y, w, h], c, top, bottom) if kind == Kind::Deck && h > 9.0 => {
            Ui::RoundRect([x, y + more, w, h - 2.0 * more], c, top, bottom)
        }
        u => u,
    }
}

/// The icon at the size of the Match screen's rows.
pub fn small_icon(s: Scheme, c: (f32, f32)) -> Vec<Ui> {
    row_icon(s, c, 0.62)
}
/// ... `k` times its size.
pub fn row_icon(s: Scheme, c: (f32, f32), k: f32) -> Vec<Ui> {
    icon(s, (0.0, 0.0), 1.0).into_iter().map(|u| if s == Scheme::Controller(Kind::Deck) { rim(u, Kind::Deck, 0.53) } else { u }.scaled(k, c)).collect()
}

/// The scheme's icon, centred at `c` (about 32 x 23 points), after the usual
/// controller and keyboard pictograms: one teal shape (a gradient from the
/// bright edge teal to a deeper one) with its details cut out in dark teal.
pub fn icon(s: Scheme, c: (f32, f32), a: f32) -> Vec<Ui> {
    let rgba = |c: [f32; 3]| [c[0], c[1], c[2], a];
    let light = rgba(TEAL_HI);
    let deep = rgba([TEAL[0] * 0.7, TEAL[1] * 0.7, TEAL[2] * 0.7]);
    let hole = rgba([0.03, 0.14, 0.13]);
    let mut v = Vec::new();
    match s {
        Scheme::Controller(kind @ (Kind::Ps5 | Kind::Switch | Kind::Deck)) => {
            use crate::controls_art as art;
            let shapes = [art::ICON_PS5, art::ICON_SWITCH, art::ICON_DECK][kind as usize - 1];
            v.extend(shapes.iter().map(|s| rim(s.ui(), kind, 0.13).scaled(1.0, c).faded(a)));
        }
        Scheme::Controller(Kind::Xbox) => {
            // Reference units -> points.
            let (k, ox, oy) = (32.0 / 850.0, 490.0, 495.0);
            let pt = |(x, y): (f32, f32)| (c.0 + (x - ox) * k, c.1 + (y - oy) * k);
            let shade = |y: f32| {
                let t = ((y - 185.0) / 617.0).clamp(0.0, 1.0);
                let m = |i: usize| light[i] + (deep[i] - light[i]) * t;
                [m(0), m(1), m(2), a]
            };
            v.push(Ui::Poly(PAD_BAND.iter().map(|&q| pt(q)).collect(), shade(186.0), shade(316.0)));
            v.push(Ui::Poly(PAD_BODY.iter().map(|&q| pt(q)).collect(), shade(246.0), shade(802.0)));
            v.push(Ui::Circle(pt((490.0, 262.0)), 30.0 * k, hole));
            // Two crosses (D-pad and left stick, as in the pictogram).
            for (x, y) in [(255.0, 395.0), (378.0, 532.0)] {
                let (cx, cy) = pt((x, y));
                v.push(Ui::RoundRect([cx - 66.0 * k, cy - 22.0 * k, 132.0 * k, 44.0 * k], 10.0 * k, hole, hole));
                v.push(Ui::RoundRect([cx - 22.0 * k, cy - 66.0 * k, 44.0 * k, 132.0 * k], 10.0 * k, hole, hole));
            }
            for x in [423.0, 555.0] {
                v.push(Ui::Circle(pt((x, 395.0)), 18.0 * k, hole));
            }
            for (x, y) in [(723.0, 335.0), (665.0, 395.0), (783.0, 395.0), (723.0, 455.0)] {
                v.push(Ui::Circle(pt((x, y)), 26.0 * k, hole));
            }
            // The right stick: a ring.
            v.push(Ui::Circle(pt((602.0, 528.0)), 62.0 * k, hole));
            v.push(Ui::Circle(pt((602.0, 528.0)), 47.0 * k, shade(528.0)));
        }
        Scheme::Keyboard => {
            // Reference units (1920 x 1920) -> points.
            let (k, ox, oy) = (32.0 / 1484.0, 960.0, 959.0);
            let pt = |(x, y): (f32, f32)| (c.0 + (x - ox) * k, c.1 + (y - oy) * k);
            let (x0, y0) = pt((218.0, 585.0));
            v.push(Ui::RoundRect([x0, y0, 1484.0 * k, 748.0 * k], 100.0 * k, light, deep));
            let key = |v: &mut Vec<Ui>, x: f32, y: f32, w: f32| {
                let (kx, ky) = pt((x, y));
                v.push(Ui::RoundRect([kx, ky, w * k, 97.0 * k], 16.0 * k, hole, hole));
            };
            for row in 0..3 {
                for col in 0..9 {
                    key(&mut v, 322.0 + col as f32 * 147.5, 690.0 + row as f32 * 148.0, 97.0);
                }
            }
            for col in [0, 1, 7, 8] {
                key(&mut v, 322.0 + col as f32 * 147.5, 1133.0, 97.0);
            }
            key(&mut v, 617.0, 1133.0, 686.0);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The place display ends at 44.7, the partner's panel at 87.
    #[test]
    fn the_message_covers_no_panel() {
        assert_eq!(top(false, false), top(false, true));
        assert!(top(true, false) > 44.7);
        assert!(top(true, true) > 87.0);
    }

    #[test]
    fn words() {
        [CHANGED, UNPLUGGED].iter().for_each(crate::lang::tests::check);
    }

    #[test]
    fn messages_and_scheme() {
        // At start: the icon alone (no message), fading in, until after the
        // first input.
        let text = |ui: &[Ui]| ui.iter().any(|u| matches!(u, Ui::Label(..)));
        assert!(frame(0.0, 0, false).is_empty());
        let start_icon = frame(0.5, 0, false);
        assert!(!start_icon.is_empty() && !text(&start_icon));
        used(Scheme::Keyboard, 1.0);
        assert!(!text(&frame(1.2, 0, false)));
        assert!(frame(1.0 + SHOW + FADE + 0.1, 0, false).is_empty());
        // A switch shows the message and the icon for a while.
        used(Scheme::Controller(Kind::Xbox), 10.0);
        assert!(text(&frame(10.5, 1, false)));
        assert!(frame(10.0 + SHOW + FADE + 0.1, 1, false).is_empty());
        assert_eq!(scheme(1), Scheme::Controller(Kind::Xbox));
        // The same kind again: nothing; another kind: the message.
        used(Scheme::Controller(Kind::Xbox), 14.0);
        assert!(frame(14.5, 1, false).is_empty());
        used(Scheme::Controller(Kind::Ps5), 15.0);
        assert!(text(&frame(15.5, 1, true)));
        assert_eq!(scheme(1), Scheme::Controller(Kind::Ps5));
        // Unplugging the last controller goes back to the keyboard.
        disconnected(0, 20.0);
        assert_eq!(scheme(0), Scheme::Keyboard);
        assert!(!frame(20.5, 0, false).is_empty());
        // Split-screen: a lost controller's message stays until it is back.
        pad_lost();
        for t in [30.0, 30.1, 30.2, 30.3, 60.0] {
            frame(t, 0, false);
        }
        assert!(text(&frame(60.1, 0, false)));
        pad_back();
        for k in 1..8 {
            frame(60.1 + 0.1 * k as f64, 0, false);
        }
        assert!(frame(61.0, 0, false).is_empty());
    }

    #[test]
    fn controller_outline_triangulates() {
        for pts in [&PAD_BODY[..], &PAD_BAND[..]] {
            assert_eq!(crate::gfx::triangulate(pts).len(), pts.len() - 2);
        }
    }
}
