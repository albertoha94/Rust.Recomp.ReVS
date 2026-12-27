//! Which kind of controller somebody holds, and what is printed on its
//! buttons.
//!
//! Three things are kept apart: a button's place, its meaning, its label.
//! The game's code and window.rs `Button` go by place, except A and B on
//! Nintendo's controllers: there `Button::A` ("yes": select, join, interact)
//! is the printed A on the right, `Button::B` ("no": back, leave, heal) the
//! printed B at the bottom. The port's screens name a button as an Xbox
//! controller does ("A", "X", "LB"); `Kind::face` and `Kind::pill` say what
//! this kind has printed there.
//!
//! The kind follows the controller of each player's last input
//! (`Input::Kind`, before the event itself); split-screen players 2-4 are
//! told theirs by player 1's window (split.rs). `REVS_DEVICE=xbox|ps5|switch|deck`
//! forces one (tests).

use crate::window::{Axis, Input};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    /// Also every controller the port doesn't know.
    #[default]
    Xbox,
    /// PS5 and PS4.
    Ps5,
    /// Switch Pro and Switch 2 Pro.
    Switch,
    Deck,
}

/// What a face button shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Face {
    Letter(&'static str),
    Cross,
    Circle,
    Square,
    Triangle,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Xbox, Kind::Ps5, Kind::Switch, Kind::Deck];

    pub fn name(self) -> &'static str {
        ["xbox", "ps5", "switch", "deck"][self as usize]
    }

    pub fn from_name(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == s.to_ascii_lowercase())
    }

    pub fn from_number(n: u8) -> Kind {
        Kind::ALL.get(n as usize).copied().unwrap_or_default()
    }

    /// The kind of a controller, from its name and USB ids, what SDL takes it
    /// for (`Some(Ps5)` or `Some(Switch)`: a licensed one of another maker),
    /// and whether this machine is a Steam Deck: there Steam's own
    /// controller stands for the Deck's.
    fn of(name: &str, vendor: Option<u16>, product: Option<u16>, sdl: Option<Kind>, on_deck: bool) -> Kind {
        let n = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
        match vendor {
            Some(0x054c) => Kind::Ps5,
            Some(0x057e) => Kind::Switch,
            Some(VALVE) if product == Some(DECK) || on_deck => Kind::Deck,
            _ if has(&["steam deck"]) => Kind::Deck,
            _ if has(&["dualsense", "dualshock", "ps5", "ps4", "playstation"]) => Kind::Ps5,
            _ if has(&["nintendo", "switch", "pro controller"]) => Kind::Switch,
            _ => sdl.unwrap_or_default(),
        }
    }

    /// The label of a face button; `xbox`: its name on an Xbox controller.
    pub fn face(self, xbox: &'static str) -> Face {
        match (self, xbox) {
            (Kind::Ps5, "A") => Face::Cross,
            (Kind::Ps5, "B") => Face::Circle,
            (Kind::Ps5, "X") => Face::Square,
            (Kind::Ps5, "Y") => Face::Triangle,
            // (A and B by meaning, the other two by place.)
            (Kind::Switch, "X") => Face::Letter("Y"),
            (Kind::Switch, "Y") => Face::Letter("X"),
            _ => Face::Letter(xbox),
        }
    }

    /// The label of a shoulder button or trigger; `xbox`: LB, RB, LT or RT.
    pub fn pill(self, xbox: &'static str) -> &'static str {
        match (self, xbox) {
            (Kind::Ps5 | Kind::Deck, "LB") => "L1",
            (Kind::Ps5 | Kind::Deck, "RB") => "R1",
            (Kind::Ps5 | Kind::Deck, "LT") => "L2",
            (Kind::Ps5 | Kind::Deck, "RT") => "R2",
            (Kind::Switch, "LB") => "L",
            (Kind::Switch, "RB") => "R",
            (Kind::Switch, "LT") => "ZL",
            (Kind::Switch, "RT") => "ZR",
            _ => xbox,
        }
    }
}

/// USB vendor id of Valve's controllers, and a Steam Deck's product id.
pub const VALVE: u16 = 0x28de;
pub const DECK: u16 = 0x1205;
/// The controller Steam puts in a real one's place, where SDL doesn't know
/// which one is behind it (it gives the real one's ids otherwise).
pub const STEAMS_PAD: u16 = 0x11ff;

/// This machine is a Steam Deck (its board: Jupiter is the LCD one, Galileo
/// the OLED one), or Steam says so.
pub fn on_deck() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(target_os = "linux")
            && (std::env::var("SteamDeck").is_ok_and(|v| v == "1")
                || std::fs::read_to_string("/sys/devices/virtual/dmi/id/product_name").is_ok_and(|n| matches!(n.trim(), "Jupiter" | "Galileo")))
    })
}

fn forced() -> Option<Kind> {
    static FORCED: OnceLock<Option<Kind>> = OnceLock::new();
    *FORCED.get_or_init(|| Kind::from_name(&std::env::var("REVS_DEVICE").ok()?))
}

/// An open controller, as `twins` compares them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pad {
    pub id: u32,
    pub kind: Kind,
    pub ids: (u16, u16),
    /// Made by Steam from a real one.
    pub steams: bool,
}

/// What SDL says of an opened controller.
pub fn look(id: u32, p: &sdl3::gamepad::Gamepad) -> Pad {
    use sdl3::sys::gamepad::{self as g, SDL_GamepadType as T};
    // SAFETY: the controller is open. (Not `p.type()`: it knows fewer types than SDL.)
    let sdl = match unsafe { g::SDL_GetGamepadType(p.raw()) } {
        T::PS3 | T::PS4 | T::PS5 => Some(Kind::Ps5),
        T::NINTENDO_SWITCH_PRO | T::NINTENDO_SWITCH_JOYCON_LEFT | T::NINTENDO_SWITCH_JOYCON_RIGHT | T::NINTENDO_SWITCH_JOYCON_PAIR => Some(Kind::Switch),
        _ => None,
    };
    let (vendor, product) = (p.vendor_id(), p.product_id());
    let kind = forced().unwrap_or_else(|| Kind::of(&p.name().unwrap_or_default(), vendor, product, sdl, on_deck()));
    // SAFETY: as above.
    let handle = unsafe { g::SDL_GetGamepadSteamHandle(p.raw()) } != 0;
    let steams = handle || (vendor, product) == (Some(VALVE), Some(STEAMS_PAD)) || crate::window::plug_pad::steams(id);
    Pad { id, kind, ids: (vendor.unwrap_or(0), product.unwrap_or(0)), steams }
}

/// The real controllers in `open` that Steam's own ones stand for: with both
/// there, one person's press would count as two people's. (Steam's stay: they
/// have what the player set up in Steam.)
pub fn twins(open: &[Pad]) -> Vec<u32> {
    let mut real: Vec<&Pad> = open.iter().filter(|p| !p.steams).collect();
    let mut out = Vec::new();
    for s in open.iter().filter(|p| p.steams) {
        let same = |p: &Pad| p.ids == s.ids || s.ids == (VALVE, STEAMS_PAD) && s.kind == Kind::Deck && p.ids == (VALVE, DECK);
        if let Some(i) = real.iter().position(|p| same(p)) {
            out.push(real.remove(i).id);
        }
    }
    out
}

/// The kinds of the controllers in use, by their ids (window.rs).
static OPEN: Mutex<Vec<(u32, Kind)>> = Mutex::new(Vec::new());
/// The kind this window's player holds.
static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn note_open(pads: impl Iterator<Item = (u32, Kind)>) {
    let mut o = OPEN.lock().unwrap();
    o.clear();
    o.extend(pads);
}

/// The kind of controller `id` (a test's simulated one: an Xbox controller).
pub fn kind_of(id: u32) -> Kind {
    forced().unwrap_or_else(|| OPEN.lock().unwrap().iter().find(|p| p.0 == id).map_or(Kind::Xbox, |p| p.1))
}

/// The kind of any controller here, for a screen that tells the person at the
/// keyboard about one.
pub fn any() -> Kind {
    forced().unwrap_or_else(|| OPEN.lock().unwrap().first().map_or(Kind::Xbox, |p| p.1))
}

pub fn current() -> Kind {
    forced().unwrap_or_else(|| Kind::from_number(CURRENT.load(Relaxed)))
}

pub fn set_current(k: Kind) {
    CURRENT.store(k as u8, Relaxed);
}

/// A stick counts as used from this tilt on, a trigger from half way.
pub const STICK_USED: f32 = 0.25;

/// `e` is somebody using their controller: not a stick that rests a little
/// off its centre.
pub fn uses(e: &Input) -> bool {
    match e {
        Input::Pad(_, down) => *down,
        Input::Axis(a, v) => (*v as f32 / 32767.0).abs() > if matches!(a, Axis::TriggerLeft | Axis::TriggerRight) { 0.5 } else { STICK_USED },
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_from_ids_and_names() {
        let of = |n: &str, v, p| Kind::of(n, Some(v), Some(p), None, false);
        assert_eq!(of("DualSense Wireless Controller", 0x054c, 0x0ce6), Kind::Ps5);
        assert_eq!(of("Wireless Controller", 0x054c, 0x09cc), Kind::Ps5);
        assert_eq!(of("Nintendo Switch 2 Pro Controller", 0x057e, 0x2069), Kind::Switch);
        assert_eq!(of("Steam Deck Controller", VALVE, DECK), Kind::Deck);
        assert_eq!(of("Xbox Series X Controller", 0x045e, 0x0b12), Kind::Xbox);
        assert_eq!(of("USB Gamepad", 0x0079, 0x0006), Kind::Xbox);
        // By name: other makers, or no ids at all.
        assert_eq!(of("PowerA Wired Controller for Nintendo Switch", 0x20d6, 0xa711), Kind::Switch);
        assert_eq!(Kind::of("PS4 Controller", None, None, None, false), Kind::Ps5);
        // By what SDL takes it for.
        assert_eq!(Kind::of("HORI Fighting Commander", Some(0x0f0d), Some(0x0184), Some(Kind::Ps5), false), Kind::Ps5);
        // Steam's own controller: on a Deck the Deck's, elsewhere anyone's.
        assert_eq!(Kind::of("Steam Virtual Gamepad", Some(VALVE), Some(STEAMS_PAD), None, true), Kind::Deck);
        assert_eq!(Kind::of("Steam Virtual Gamepad", Some(VALVE), Some(STEAMS_PAD), None, false), Kind::Xbox);
        // Not on a Deck: somebody's Xbox controller plugged into one.
        assert_eq!(Kind::of("Xbox 360 Controller", Some(0x045e), Some(0x028e), None, true), Kind::Xbox);
        for k in Kind::ALL {
            assert_eq!((Kind::from_name(k.name()), Kind::from_number(k as u8)), (Some(k), k));
        }
    }

    /// The approved table (out/mocks/0.6/settings-controllers/MEASURES.md).
    #[test]
    fn labels() {
        use Face::*;
        let faces = |k: Kind| ["A", "B", "X", "Y"].map(|b| k.face(b));
        assert_eq!(faces(Kind::Xbox), ["A", "B", "X", "Y"].map(Letter));
        assert_eq!(faces(Kind::Deck), ["A", "B", "X", "Y"].map(Letter));
        assert_eq!(faces(Kind::Ps5), [Cross, Circle, Square, Triangle]);
        // A yes, B no; reload (left) is printed Y, the inventory (top) X.
        assert_eq!(faces(Kind::Switch), ["A", "B", "Y", "X"].map(Letter));
        let pills = |k: Kind| ["LB", "RB", "LT", "RT"].map(|b| k.pill(b));
        assert_eq!(pills(Kind::Xbox), ["LB", "RB", "LT", "RT"]);
        assert_eq!(pills(Kind::Ps5), ["L1", "R1", "L2", "R2"]);
        assert_eq!(pills(Kind::Deck), ["L1", "R1", "L2", "R2"]);
        assert_eq!(pills(Kind::Switch), ["L", "R", "ZL", "ZR"]);
    }

    #[test]
    fn a_pad_steam_shows_twice_counts_once() {
        let p = |id, ids, steams| Pad { id, kind: Kind::of("", Some(ids).map(|i: (u16, u16)| i.0), Some(ids.1), None, true), ids, steams };
        let (xbox, ps5, deck) = ((0x045e, 0x0b12), (0x054c, 0x0ce6), (VALVE, DECK));
        assert_eq!(twins(&[p(1, xbox, false), p(2, ps5, false)]), [0u32; 0]);
        assert_eq!(twins(&[p(1, xbox, false), p(2, ps5, false), p(3, ps5, true)]), [2]);
        // Two of the same: each has its own.
        assert_eq!(twins(&[p(1, ps5, false), p(2, ps5, false), p(3, ps5, true), p(4, ps5, true)]), [1, 2]);
        assert_eq!(twins(&[p(1, ps5, false), p(2, ps5, false), p(3, ps5, true)]), [1]);
        // The Deck's, with and without the real one's ids.
        assert_eq!(twins(&[p(1, deck, false), p(2, deck, true)]), [1]);
        assert_eq!(twins(&[p(1, xbox, false), p(2, (VALVE, STEAMS_PAD), true), p(3, deck, false)]), [3]);
        // Steam's alone.
        assert_eq!(twins(&[p(2, (VALVE, STEAMS_PAD), true), p(1, xbox, false)]), [0u32; 0]);
    }

    #[test]
    fn a_resting_stick_isnt_used() {
        assert!(!uses(&Input::Axis(Axis::LeftX, 3000)) && uses(&Input::Axis(Axis::LeftX, -20000)));
        assert!(!uses(&Input::Axis(Axis::TriggerLeft, 12000)) && uses(&Input::Axis(Axis::TriggerLeft, 20000)));
        assert!(uses(&Input::Pad(crate::window::Button::A, true)) && !uses(&Input::Pad(crate::window::Button::A, false)));
    }
}
