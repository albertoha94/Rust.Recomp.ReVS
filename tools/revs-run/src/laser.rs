//! Laser sight colour, per player.
//!
//! Each player's `GM_CtrlMain_Player` makes one `GM_CtrlSub_LaserSite`
//! (`_Make_CtrlSubUnit`). The beam is an `ERP_Prim` at LaserSite +0xa4 whose
//! colour `_Make_LaserSite` sets once (`ERP_Prim::Set_PolColor(0xff202060)`,
//! `_mceAppearance_setColor(appearance, 1, ...)`: four floats at appearance
//! +0xac..+0xb8; the appearance is at prim +8). The port writes the chosen
//! colour into the beam each time `LaserSite::Draw` draws it.
//!
//! A window only makes a LaserSite for its own player (COM players have none,
//! the other players' beams aren't drawn), so each player's colour is simply
//! their window's choice: picked on character select (colorui.rs), saved in
//! `<home>/port_laser.txt`. Split-screen players each have their own home.

use crate::Host;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// `ERP_Prim::Draw()`, and the return address of its call in `LaserSite::Draw`.
pub const PRIM_DRAW: u32 = 0x1a3b8;
const FROM_LASER_DRAW: u32 = 0x15a33c;
/// The beam's prim in the LaserSite, the appearance in the prim, and the
/// colour in the appearance.
const BEAM: u32 = 0xa4;
const APPEARANCE: u32 = 8;
const COLOR: u32 = 0xac;
/// The game's beam: R, G, B, A floats (1.0, 0.125, 0.125, 0.376: a
/// see-through red). The colours keep its alpha.
const BEAM_ALPHA: f32 = 96.0 / 255.0;

pub const HOOKS: [u32; 1] = [PRIM_DRAW];

/// The colours, in the order the bar shows them. Red is the game's own.
pub const COLOURS: [(&str, [f32; 3]); 9] = [
    ("Red", [1.0, 0.125, 0.125]),
    ("Orange", [1.0, 0.5, 0.06]),
    ("Yellow", [1.0, 0.92, 0.12]),
    ("Green", [0.15, 1.0, 0.2]),
    ("Teal", [0.1, 0.95, 0.85]),
    ("Blue", [0.2, 0.45, 1.0]),
    ("Purple", [0.7, 0.3, 1.0]),
    ("Pink", [1.0, 0.35, 0.75]),
    ("White", [1.0, 1.0, 1.0]),
];

static CHOICE: AtomicUsize = AtomicUsize::new(0);
static FILE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

fn index_of(name: &str) -> Option<usize> {
    COLOURS.iter().position(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
}

/// Reads the saved colour (`<home>/port_laser.txt`: a colour name).
/// `REVS_LASER=Green` (tests) overrides it without saving.
pub fn init(home: &std::path::Path) {
    let file = home.join("port_laser.txt");
    let saved = std::fs::read_to_string(&file).ok().and_then(|t| index_of(&t));
    let forced = std::env::var("REVS_LASER").ok().and_then(|v| index_of(&v));
    CHOICE.store(forced.or(saved).unwrap_or(0), Ordering::Relaxed);
    *FILE.lock().unwrap() = Some(file);
}

/// The chosen colour (index in `COLOURS`).
pub fn choice() -> usize {
    CHOICE.load(Ordering::Relaxed).min(COLOURS.len() - 1)
}

/// The next (+1) or previous (-1) colour, saved for next time.
pub fn step(d: i32) {
    let c = (choice() as i32 + d).rem_euclid(COLOURS.len() as i32) as usize;
    CHOICE.store(c, Ordering::Relaxed);
    if let Some(f) = FILE.lock().unwrap().as_ref() {
        if let Err(e) = std::fs::write(f, format!("{}\n", COLOURS[c].0)) {
            println!("laser: can't save {}: {e}", f.display());
        }
    }
    println!("laser: {}", COLOURS[c].0);
}

fn log_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_LASERLOG").is_some())
}

pub fn on_enter(h: &Host, addr: u32, r0: u32, lr: u32) {
    if addr != PRIM_DRAW || lr != FROM_LASER_DRAW {
        return;
    }
    // Red too (the game's own), so a change back to it shows at once.
    let c = choice();
    let app = h.rd32(r0 + APPEARANCE);
    if app == 0 {
        return;
    }
    let rgb = COLOURS[c].1;
    let v = [rgb[0], rgb[1], rgb[2], BEAM_ALPHA];
    for (k, f) in v.iter().enumerate() {
        h.wr32(app + COLOR + 4 * k as u32, f.to_bits());
    }
    if log_on() {
        static N: AtomicUsize = AtomicUsize::new(0);
        if N.fetch_add(1, Ordering::Relaxed) < 4 {
            println!("laser: beam of {:#x} -> {v:?}", r0.wrapping_sub(BEAM));
        }
    }
}
