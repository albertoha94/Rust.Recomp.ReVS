//! The game's Control Settings page (main menu > the wrench > Game Settings >
//! Controls): its two selectors, "Firearm Aim Speed" and "Knife Aim Speed".
//! The game draws them; the port has each as one place for the selection box
//! (the game's list has every arrow by itself), steps them by the rules of the
//! port's own selectors (selector.rs), and greys an arrow at its end.
//!
//! Each is an `LYT_Cmp_Counter`: its text (+0x90), its buttons `Inc` (+0x94)
//! and `Dec` (+0x98), the value (+0x9c) and its ends (+0xa0, +0xa4: 0 to 4). A
//! button's press changes the value and marks it (+0xac); the counter tells the
//! page when it is drawn next, which writes the word and keeps the setting.
//! The port sends the button the game's own events of a click (down, then up on
//! it), so the game does all of that, its sound too.

use crate::lyt::{Btn, Kind};
use crate::selector::{self, By};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

type R = [f32; 4];

/// `Bio4_CTTask_ControllerSettingA::Render` (its object): it has the page's
/// layout at +8 and the counters at +0x10 (firearm) and +0x14 (knife).
pub const RENDER: u32 = 0xf7f8;
const COUNTERS: [u32; 2] = [0x10, 0x14];
/// `LYT_Cmp_Counter::doMsgProc` (slot 12 of its class).
const COUNTER_MSG: u32 = 0x43a18;
/// `LYT_CmpProduct::postEvent(event, data)`; a button's events.
const POST_EVENT: u32 = 0x33838;
const DOWN: u32 = 0;
const UP_ON_IT: u32 = 1;

/// Their names in the button list, and their value lines (the game's arrows are
/// 45.5 wide; the space up to the value's strip counts as the arrow).
const NAMES: [&str; 2] = ["PortAimGun", "PortAimKnife"];
const PLACES: [R; 2] = [[108.5, 99.0, 263.0, 26.0], [108.5, 197.0, 263.0, 26.0]];
const ARROW: f32 = 52.0;

static PAGE: AtomicU32 = AtomicU32::new(0);
static DRAWN: AtomicU64 = AtomicU64::new(u64::MAX);
/// Steps to do (which, up or down).
static DUE: Mutex<Vec<(usize, i32)>> = Mutex::new(Vec::new());

fn frame(h: &Host) -> u64 {
    h.gfx.as_ref().map_or(0, |g| g.frames)
}

/// The page, if it was drawn just now.
fn page(h: &Host) -> Option<u32> {
    Some(PAGE.load(Relaxed)).filter(|&p| p != 0 && frame(h).wrapping_sub(DRAWN.load(Relaxed)) <= 2)
}

/// Its counters, if they are what they should be.
fn counters(h: &Host, page: u32) -> Option<[u32; 2]> {
    let c = COUNTERS.map(|k| h.rd32(page + k));
    let is = |o: u32| o != 0 && {
        let vt = h.rd32(o);
        vt != 0 && vt < 0x40_0000 && h.rd32(vt + 4 * 12) & !1 == COUNTER_MSG && h.rd32(o + 0x94) != 0 && h.rd32(o + 0x98) != 0
    };
    c.iter().all(|&o| is(o)).then_some(c)
}

/// There is a value further that way.
fn leads(value: i32, ends: (i32, i32), d: i32) -> bool {
    (ends.0..=ends.1).contains(&(value + d))
}

fn can(h: &Host, counter: u32, d: i32) -> bool {
    let at = |k: u32| h.rd32(counter + k) as i32;
    leads(at(0x9c), (at(0xa0), at(0xa4)), d)
}

/// The arrow button of a counter.
fn arrow(h: &Host, counter: u32, d: i32) -> u32 {
    h.rd32(counter + if d > 0 { 0x94 } else { 0x98 })
}

/// Entry of `RENDER`: how the arrows look.
pub fn on_render(h: &Host, this: u32) {
    PAGE.store(this, Relaxed);
    DRAWN.store(frame(h), Relaxed);
    let Some(both) = counters(h, this) else { return };
    for (c, name) in both.into_iter().zip(NAMES) {
        for d in [-1, 1] {
            let button = arrow(h, c, d);
            // The port takes the presses.
            h.wr32(button + 0xb0, OFFSCREEN);
            h.wr32(button + 0xc4, OFFSCREEN);
            let live = can(h, c, d);
            let pressed = live && selector::lit(name) == Some(d);
            // Its two pictures (+0x90 `Wait` as it is, +0x94 `Press`).
            for (k, shown) in [(0x90, !pressed), (0x94, pressed)] {
                let p = h.rd32(button + k);
                if p != 0 {
                    h.wr8(p + 0x51, shown as u8);
                    tint(h, p, live, 0);
                }
            }
        }
    }
}
const OFFSCREEN: u32 = 0x4000_0000;

/// A picture as it is, or grey at its end (its colour +0xac, the grey the game
/// itself uses; how solid +0x4c), with the pictures in it.
fn tint(h: &Host, o: u32, live: bool, depth: u32) {
    h.wr32(o + 0xac, if live { 0xffff_ffff } else { 0x6b6b_6bff });
    h.wr32(o + 0x4c, if live { 255 } else { 204 });
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids != 0 && n < 16 && depth < 3 {
        for i in 0..n {
            let k = h.rd32(kids + 4 * i);
            if k != 0 {
                tint(h, k, live, depth + 1);
            }
        }
    }
}

/// The button list as the port shows it: a selector for each pair of arrows.
pub fn fix(mut btns: Vec<Btn>) -> Vec<Btn> {
    let arrow = |b: &Btn| matches!(b.name.as_str(), "Inc" | "Dec");
    if page(crate::host()).is_none() || !btns.iter().any(arrow) {
        return btns;
    }
    let enabled = btns.iter().filter(|b| arrow(b)).all(|b| b.enabled);
    btns.retain(|b| !arrow(b));
    for (name, rect) in NAMES.into_iter().zip(PLACES) {
        btns.push(Btn { name: name.into(), root: "port".into(), kind: Kind::Button, enabled, rect, pics: Vec::new() });
    }
    btns
}

/// The page takes presses.
fn up() -> bool {
    page(crate::host()).is_some() && crate::lyt::raw_buttons().iter().any(|b| b.name == "Inc" && b.enabled)
}

/// One of them (by its name in the list).
pub fn is_value(name: &str) -> bool {
    NAMES.contains(&name)
}

/// The one at `at`, for the wheel.
pub fn value_at(at: (f32, f32)) -> Option<&'static str> {
    (0..2).find(|&i| selector::part(PLACES[i], ARROW, at).is_some() && up()).map(|i| NAMES[i])
}

/// One step (nothing at its end).
pub fn step(name: &str, d: i32) {
    if let Some(i) = NAMES.iter().position(|&n| n == name) {
        DUE.lock().unwrap().push((i, d));
    }
}

/// A click or A going down at `at`. True: it is on one of them.
pub fn press(at: (f32, f32)) -> bool {
    let Some((i, part)) = (0..2).find_map(|i| Some((i, selector::part(PLACES[i], ARROW, at)?))).filter(|_| up()) else { return false };
    if part != 0 {
        selector::light(NAMES[i], part, By::Mouse);
    }
    // (The value: the next one. It has ends, also for A.)
    step(NAMES[i], if part == 0 { 1 } else { part });
    true
}

/// Each pass, after the input: the steps reach the game.
pub fn pump(h: &mut Host, c: &mut Cpu) {
    let due = std::mem::take(&mut *DUE.lock().unwrap());
    if due.is_empty() || !up() {
        return;
    }
    let Some(both) = page(h).and_then(|p| counters(h, p)) else { return };
    for (i, d) in due {
        if !can(h, both[i], d) {
            continue;
        }
        let button = arrow(h, both[i], d);
        // (The events' data is where the finger is.)
        c.r[13] -= 16;
        let at = c.r[13];
        h.wr32(at, h.rd32(button + 0x3c));
        h.wr32(at + 4, h.rd32(button + 0x40));
        for event in [DOWN, UP_ON_IT] {
            crate::guest_call(c, POST_EVENT, &[button, event, at]);
        }
        c.r[13] += 16;
        println!("control settings: {} {}", NAMES[i], h.rd32(both[i] + 0x9c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speeds_have_ends() {
        assert!(!leads(0, (0, 4), -1) && leads(0, (0, 4), 1));
        assert!(leads(4, (0, 4), -1) && !leads(4, (0, 4), 1));
    }

    #[test]
    fn the_space_beside_an_arrow_is_the_arrow() {
        let at = |x| selector::part(PLACES[0], ARROW, (x, 110.0));
        assert_eq!([110.0, 156.0, 240.0, 322.0, 370.0].map(at), [Some(-1), Some(-1), Some(0), Some(1), Some(1)]);
        assert_eq!(selector::part(PLACES[0], ARROW, (240.0, 97.0)), None);
    }
}
