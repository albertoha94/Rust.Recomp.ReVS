//! `--sound-test`: a panel over the game to hear its interface sounds and
//! pick one (the split-screen join screen's plug / unplug sounds). F9 / F10
//! step back / on through the list and play the sound, F11 plays it again.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::gfx::{label_width, Ui};

/// `Bio4_Sound::PlaySE` ids (`SND_VS_SE_*`) and what the game uses them for.
const SOUNDS: [(u32, &str, &str); 20] = [
    (0, "TITLE", "title screen"),
    (1, "START", "start"),
    (2, "KETTEISUB", "small confirm (menus)"),
    (3, "KETTEI", "confirm (menus)"),
    (4, "KETTEIBIG", "big confirm"),
    (5, "ICONPUSH", "button press (menus)"),
    (6, "CAUTION", "error: controller pulled out (now)"),
    (7, "PAGE", "page"),
    (8, "TBLVIEW", "table view"),
    (9, "SWITCH", "switch"),
    (10, "SLIDER", "slider"),
    (11, "ENTRY", "entry: controller plugged in (now)"),
    (12, "MEDALGET", "medal won"),
    (13, "AC", "AC"),
    (14, "ITEM", "item picked up"),
    (15, "USE", "item used"),
    (16, "EQUIP", "item equipped"),
    (41, "TIMEBONUS", "time bonus"),
    (43, "MENACEBONUS", "menace bonus"),
    (44, "COIN", "coin"),
];

static ON: AtomicBool = AtomicBool::new(false);
static AT: AtomicUsize = AtomicUsize::new(SOUNDS.len() - 1);
/// A sound was played (the panel shows from then on).
static PLAYED: AtomicBool = AtomicBool::new(false);

pub fn enable() {
    ON.store(true, Ordering::Relaxed);
}

/// A key pressed (input.rs): true if it was the sound test's.
pub fn key(k: sdl2::keyboard::Scancode) -> bool {
    use sdl2::keyboard::Scancode as K;
    if !ON.load(Ordering::Relaxed) {
        return false;
    }
    let n = SOUNDS.len();
    let at = AT.load(Ordering::Relaxed);
    let at = match k {
        K::F9 => (at + n - 1) % n,
        K::F10 => (at + 1) % n,
        K::F11 => at,
        _ => return false,
    };
    AT.store(at, Ordering::Relaxed);
    PLAYED.store(true, Ordering::Relaxed);
    let (id, name, _) = SOUNDS[at];
    println!("sound test: {id} {name}");
    crate::split::sound(id);
    true
}

/// The panel (top of the screen).
pub fn ui() -> Vec<Ui> {
    if !ON.load(Ordering::Relaxed) {
        return Vec::new();
    }
    const TEXT: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
    const DIM: [f32; 4] = [0.55, 0.62, 0.6, 1.0];
    let (id, name, what) = SOUNDS[AT.load(Ordering::Relaxed)];
    let lines = [
        ("Sound test   F9 / F10: previous / next   F11: again".to_string(), DIM),
        if PLAYED.load(Ordering::Relaxed) {
            (format!("{id}  {name}: {what}"), TEXT)
        } else {
            ("Press F10 to play the first sound".to_string(), TEXT)
        },
    ];
    let w = lines.iter().map(|(s, _)| label_width(s, 11.0)).fold(0.0, f32::max) + 16.0;
    let mut ui = vec![Ui::Rect([240.0 - w / 2.0, 2.0, w, 32.0], [0.02, 0.07, 0.07, 0.85])];
    for (i, (s, c)) in lines.into_iter().enumerate() {
        ui.push(Ui::Label((240.0 - label_width(&s, 11.0) / 2.0, 11.0 + i as f32 * 14.0), s, 11.0, c));
    }
    ui
}
