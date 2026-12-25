//! The game's own sliders and switches on its settings pages, for the keyboard
//! and the controller: Sound (`SldBGM`, `SldSE`), Auto-aim function and Profile
//! Display (`Swt`), Other Settings (`SwtFlip`, "Inverted Controls"). The game
//! has them for a finger only. They take the selection box and follow the rules
//! of a selector alone on its line (selector.rs, ctlpage.rs); the mouse still
//! drags them as the game does.
//!
//! Other Settings' two sliders (`SldTP`, `SldSH`) never take the box: the port
//! keeps both values at 0 (tweaks.rs).
//!
//! `LYT_Cmp_Slider`: its ends +0xa0 (low) and +0x9c (high), the value +0xa8 (the
//! finger on it, +0xb0, holds anything until the first one). Events: 0 down, 1 up, 2 / 3 the value went down / up (the
//! data is the value).
//! `LYT_Cmp_Switch`: its bar +0x94, the value +0xa0 (1: the knob is on the left),
//! the finger on it +0xa4. A tap on the bar flips it.

use crate::lyt::{Btn, Kind};
use crate::{Cpu, Host};
use std::sync::Mutex;

/// `LYT_Cmp_Slider::SetVal(long)`: the value and the knob, no event.
const SET_VAL: u32 = 0x44aa4;
/// `LYT_Cmp_Switch::doMsgProc(message, data)`: 1 a finger comes down, 3 it lifts;
/// data +4 the finger, +8 and +0xc where.
const SWITCH_MSG: u32 = 0x44728;
/// `LYT_CmpProduct::postEvent(event, data)`.
const POST_EVENT: u32 = 0x33838;
/// The port's finger on a switch.
const FINGER: u32 = 0x5e75;

const NAMES: [&str; 4] = ["SldBGM", "SldSE", "Swt", "SwtFlip"];
/// Steps from one end of a long slider to the other (the volumes have 0 to 10).
const STEPS: i32 = 10;

/// Those drawn last: the object, which, and the presented frame.
static SEEN: Mutex<[(u32, u64); NAMES.len()]> = Mutex::new([(0, 0); NAMES.len()]);
/// Steps to do: which, down / up (0: Enter or A).
static DUE: Mutex<Vec<(usize, i32)>> = Mutex::new(Vec::new());

fn index(name: &str) -> Option<usize> {
    NAMES.iter().position(|&n| n == name)
}

pub fn is_value(name: &str) -> bool {
    index(name).is_some()
}

/// lyt.rs: a slider or a switch is drawn.
pub fn seen(h: &Host, o: u32, name: &str) {
    if let Some(i) = index(name) {
        SEEN.lock().unwrap()[i] = (o, frame(h));
    }
}

fn frame(h: &Host) -> u64 {
    h.gfx.as_ref().map_or(0, |g| g.frames)
}

/// Where one is seen: its bar (its own area is much taller), with the knob.
pub fn rect(h: &Host, o: u32) -> [f32; 4] {
    match h.rd32(o + 0x94) {
        0 => crate::lyt::rect_of(h, o),
        bar => crate::lyt::rect_of(h, bar),
    }
}

/// The one at `at`, for the wheel.
pub fn value_at(at: (f32, f32)) -> Option<&'static str> {
    crate::lyt::raw_buttons().iter().filter(|b| b.enabled && b.contains(at)).find_map(|b| index(&b.name)).map(|i| NAMES[i])
}

/// Up / down on these pages: every row in turn. (The nearest one ahead skipped
/// Other Settings' switch, which is left of Test and OK.) None: another page.
pub fn next_row<'a>(list: &[&'a Btn], from: &Btn, down: bool) -> Option<&'a Btn> {
    if !list.iter().any(|b| is_value(&b.name)) {
        return None;
    }
    let y = |b: &Btn| b.centre().1;
    let ahead = |b: &&Btn| if down { y(b) > y(from) + 4.0 } else { y(b) < y(from) - 4.0 };
    let rows = list.iter().copied().filter(|b| b.name != "BtnHelp").filter(ahead);
    rows.min_by(|a, b| (y(a) - y(from)).abs().total_cmp(&(y(b) - y(from)).abs()))
}

/// One step: left / right, or 0 for Enter and A.
pub fn step(name: &str, d: i32) {
    if let Some(i) = index(name) {
        DUE.lock().unwrap().push((i, d));
    }
}

/// A slider's next value that way: on tenths of its length.
fn next(value: i32, (low, high): (i32, i32), d: i32) -> i32 {
    let one = ((high - low) / STEPS).max(1);
    let at = value - low;
    let to = if d < 0 { (at - 1).div_euclid(one) * one } else { (at.div_euclid(one) + 1) * one };
    (low + to).clamp(low, high)
}

/// Each pass, after the input: the steps reach the game.
pub fn pump(h: &mut Host, c: &mut Cpu) {
    let due = std::mem::take(&mut *DUE.lock().unwrap());
    for (i, d) in due {
        let (o, drawn) = SEEN.lock().unwrap()[i];
        let Some(b) = crate::lyt::raw_buttons().into_iter().find(|b| b.name == NAMES[i] && b.enabled) else { continue };
        if o == 0 || frame(h).wrapping_sub(drawn) > 2 {
            continue;
        }
        c.r[13] -= 16;
        let data = c.r[13];
        if b.kind == Kind::Level {
            let at = |k: u32| h.rd32(o + k) as i32;
            let (value, to) = (at(0xa8), next(at(0xa8), (at(0xa0), at(0x9c)), if d == 0 { 1 } else { d }));
            if to != value {
                let centre = b.centre();
                h.wr32(data, centre.0 as u32);
                h.wr32(data + 4, centre.1 as u32);
                h.wr32(data + 8, to as u32);
                crate::guest_call(c, SET_VAL, &[o, to as u32]);
                crate::guest_call(c, POST_EVENT, &[o, 0, data]);
                crate::guest_call(c, POST_EVENT, &[o, if to < value { 2 } else { 3 }, data + 8]);
                crate::guest_call(c, POST_EVENT, &[o, 1, data]);
                println!("settings: {} {value} -> {to}", NAMES[i]);
            }
        } else if h.rd32(o + 0xa4) == 0 && (d == 0 || (d < 0) != (h.rd8(o + 0xa0) != 0)) {
            // Left / right: the knob goes there; there already, nothing.
            let bar = crate::lyt::rect_of(h, h.rd32(o + 0x94));
            h.wr32(data, 0);
            h.wr32(data + 4, FINGER);
            h.wr32(data + 8, (bar[0] + bar[2] / 2.0) as u32);
            h.wr32(data + 12, (bar[1] + bar[3] / 2.0) as u32);
            for message in [1, 3] {
                crate::guest_call(c, SWITCH_MSG, &[o, message, data]);
            }
            println!("settings: {} {}", NAMES[i], h.rd8(o + 0xa0));
        }
        c.r[13] += 16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slider_goes_by_tenths_and_stops_at_its_ends() {
        let all = (0, 100);
        assert_eq!([0, 47, 90, 100].map(|v| next(v, all, 1)), [10, 50, 100, 100]);
        assert_eq!([100, 47, 10, 0].map(|v| next(v, all, -1)), [90, 40, 0, 0]);
        // Short ones: by one.
        assert_eq!((next(3, (0, 7), 1), next(3, (0, 7), -1)), (4, 2));
        assert_eq!((next(-5, (-5, 5), -1), next(-5, (-5, 5), 1)), (-5, -4));
    }

    #[test]
    fn down_and_up_visit_every_row() {
        let b = |name: &str, rect| Btn { name: name.into(), root: String::new(), kind: Kind::Button, enabled: true, rect, pics: Vec::new() };
        let all = [b("BtnTest", [160.0, 39.0, 160.0, 44.0]), b("SwtFlip", [57.0, 218.0, 146.0, 30.0]), b("BtnOK", [160.0, 277.0, 160.0, 44.0])];
        let list: Vec<&Btn> = all.iter().collect();
        let go = |i: usize, down| next_row(&list, &all[i], down).map(|b| b.name.as_str());
        assert_eq!([go(0, true), go(1, true), go(2, true)], [Some("SwtFlip"), Some("BtnOK"), None]);
        assert_eq!([go(2, false), go(1, false), go(0, false)], [Some("SwtFlip"), Some("BtnTest"), None]);
        assert!(next_row(&[&all[0], &all[2]], &all[0], true).is_none());
    }

    #[test]
    fn the_two_dead_sliders_are_left_out() {
        assert!(is_value("SldBGM") && is_value("Swt") && !is_value("SldTP") && !is_value("SldSH"));
    }
}
