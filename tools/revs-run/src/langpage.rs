//! Options > Language: six languages in two columns of three.
//!
//! The game's page (`Bio4_CTTask_LanguageSetting`, layout `OptionLanguage`)
//! has two groups of buttons: `GrpEn` (English, French, Spanish, Default),
//! shown, and `GrpCh` (`BtnCh1`, `BtnCh2` and a Default of its own), hidden.
//! Its change handler knows all six; its Init hooks up the first four only.
//! The port shows both groups, hooks up the two Chinese buttons as Init does
//! the others, and moves the buttons to their places (from the approved
//! picture M1).
//!
//! The languages' names are a picture of the port's own (`names`), the same
//! whatever language is on: the game's fonts lack some of their letters. The
//! picture's letters come from Noto Serif and Noto Sans CJK (SIL Open Font
//! License 1.1; assets/language_names.txt). Default is the game's word.
//!
//! The game had no way back but OK: B, Esc and the right button leave the
//! page with nothing changed (`back`). OK applies and saves, and goes on to
//! the main menu, as in the game.

use crate::gfx::Ui;
use crate::{guest_call, Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

/// `Bio4_CTTask_LanguageSetting`'s functions (this, ..).
const INIT: u32 = 0x55f34;
const FRAME: u32 = 0x55d88;
const TERM: u32 = 0x56564;
const ON_CHANGE: u32 = 0x55b9c;
const ON_OK: u32 = 0x55d70;
/// `LYT_Cmp_ToggleButton::doMsgProc` and `::SetValue(bool)`: the languages'
/// buttons (objects of 0xa8 bytes: no touch area at +0xb0 as other buttons
/// have; their pictures' places are what a press is compared with).
const TOGGLE_PROC: u32 = 0x46674;
const TOGGLE_SET: u32 = 0x462a0;
/// Its `TitleWait` and `TitlePress` parts (the text of each look).
const TITLES: [u32; 2] = [0x98, 0x9c];
pub const HOOKS: [u32; 6] = [INIT, FRAME, TERM, ON_CHANGE, ON_OK, TOGGLE_PROC];

/// The page's `this`: its state (0 opening, 1 open, 2 leaving), the state's
/// step, the language marked, the one marked at first (OK does nothing
/// without a difference), and the buttons, by language (0 Default..5).
const STATE: u32 = 0x8;
const STEP: u32 = 0xc;
const MARKED: u32 = 0x10;
const BEFORE: u32 = 0x14;
const BUTTONS: u32 = 0x1c;
const OPEN: u32 = 1;
const LEAVING: u32 = 2;

/// `Bio4_ResourceMgr::Get_Layout(long)`, `LYT_CmpProduct::Set_State(enabled,
/// visible)`, `::AddEventHandler(handler)`.
const GET_LAYOUT: u32 = 0x3d5d8;
const SET_STATE: u32 = 0x35ad0;
const ADD_HANDLER: u32 = 0x36f04;
/// `LYT_EventHandlerImpl<Bio4_CTTask_LanguageSetting>`'s functions.
const HANDLER_CLASS: u32 = 0x3710bc + 8;
/// The port's own, for the two Chinese buttons (guest memory past tweaks.rs's
/// `END_MISSION_BUF`): class, references, page, function, 0.
const HANDLER: u32 = revs_analyze::eight::STATICS + 0xc00;
/// Never down to 0: the game doesn't free it.
const KEPT: u32 = 0x1000;

/// The buttons by language, and where each goes (points; 182 x 40).
const NAMES: [&str; 6] = ["BtnDef", "BtnEng", "BtnFre", "BtnSpa", "BtnCh1", "BtnCh2"];
const PLACES: [(i32, i32); 6] = [(247, 172), (51, 72), (247, 72), (51, 122), (247, 122), (51, 172)];
/// A name on its button, and its row of the picture (points, 4 texels each).
const NAME_AT: (f32, f32) = (27.0, 10.0);
const NAME_SIZE: (f32, f32) = (128.0, 20.0);

/// `this` while the page is there (0: not), its layout and its buttons.
static PAGE: AtomicU32 = AtomicU32::new(0);
static ROOT: AtomicU32 = AtomicU32::new(0);
static BUTTON: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
/// The page's state and mark, noted each step.
static NOW: Mutex<(u32, u32)> = Mutex::new((0, 0));
static BACK: AtomicBool = AtomicBool::new(false);
/// Options is next, and the box starts on this button of it: the page closed
/// with nothing changed, or How to Play (`back_to`).
static CAME_BACK: Mutex<Option<&'static str>> = Mutex::new(None);
/// The game's Init runs inside the port's.
static IN_INIT: AtomicBool = AtomicBool::new(false);
/// The names for the picture being made.
static DRAWN: Mutex<Vec<Ui>> = Mutex::new(Vec::new());

/// The page is on screen.
pub fn up() -> bool {
    PAGE.load(Relaxed) != 0
}

/// The button of the language marked: where the selection box starts.
pub fn marked_name() -> Option<&'static str> {
    NAMES.get(NOW.lock().unwrap().1 as usize).copied().filter(|_| up())
}

/// Options' Language button (`Bio4_CTTask_Option`'s third).
const IN_OPTIONS: &str = "BtnSel4";
/// ... and How to Play, its second.
pub const HOW_TO_PLAY: &str = "BtnSel2";

/// Options comes back with the box on this button of it.
pub fn back_to(button: &'static str) {
    *CAME_BACK.lock().unwrap() = Some(button);
}

/// Back in Options from one of its pages: the box is on it again. `names`: the
/// buttons on screen (another screen's: that is over).
pub fn came_from<'a>(mut names: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    static SEEN: AtomicBool = AtomicBool::new(false);
    let mut any = false;
    if names.any(|n| {
        any = true;
        n == IN_OPTIONS
    }) {
        let came = *CAME_BACK.lock().unwrap();
        SEEN.store(came.is_some(), Relaxed);
        return came;
    }
    // Another screen, or Options closes again.
    if any || SEEN.swap(false, Relaxed) {
        *CAME_BACK.lock().unwrap() = None;
    }
    None
}

/// Part `o` is one of the languages' buttons (lyt.rs lists them; the game's
/// other buttons of this kind stay out of the lists).
pub fn is_entry(o: u32) -> bool {
    up() && BUTTON.iter().any(|b| b.load(Relaxed) == o)
}

/// Leaves with nothing changed, at the page's next step.
pub fn back() {
    if NOW.lock().unwrap().0 == OPEN {
        BACK.store(true, Relaxed);
    }
}

/// At the entry of a HOOKS function; true: the game's own is left out.
pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) -> bool {
    let this = c.r[0];
    match addr {
        INIT if !IN_INIT.load(Relaxed) => {
            IN_INIT.store(true, Relaxed);
            let done = guest_call(c, INIT, &[this, c.r[1]]);
            IN_INIT.store(false, Relaxed);
            set_up(h, c, this, c.r[1]);
            c.r[0] = done;
            true
        }
        FRAME if this == PAGE.load(Relaxed) => {
            if BACK.swap(false, Relaxed) && h.rd32(this + STATE) == OPEN {
                h.wr32(this + MARKED, h.rd32(this + BEFORE));
                h.wr32(this + STATE, LEAVING);
                h.wr32(this + STEP, 0);
                crate::player::play_se(c, SE_BUTTON);
            }
            place(h);
            *NOW.lock().unwrap() = (h.rd32(this + STATE), h.rd32(this + MARKED));
            false
        }
        TERM => {
            *CAME_BACK.lock().unwrap() = (h.rd32(this + MARKED) == h.rd32(this + BEFORE)).then_some(IN_OPTIONS);
            PAGE.store(0, Relaxed);
            ROOT.store(0, Relaxed);
            BACK.store(false, Relaxed);
            false
        }
        ON_OK if c.r[2] == 1 && this == PAGE.load(Relaxed) => {
            if h.rd32(this + STATE) == LEAVING {
                return true;
            }
            // Under REVS_LANG the save has another language than the one
            // marked: OK keeps the marked one all the same.
            if crate::lang::keeps_forced(h, h.rd32(this + MARKED) as u8) {
                h.wr32(this + BEFORE, u32::MAX);
            }
            false
        }
        // Leaving: no other language any more.
        ON_CHANGE => h.rd32(this + STATE) == LEAVING,
        TOGGLE_PROC if is_entry(this) && h.rd32(PAGE.load(Relaxed) + STATE) == LEAVING => {
            c.r[0] = 1;
            true
        }
        _ => false,
    }
}
/// A button's sound (`LYT_EventSound`).
const SE_BUTTON: u32 = 5;

/// After the game's Init: both groups shown, `BtnCh1` / `BtnCh2` hooked up as
/// languages 4 and 5, and the mark on them if it is theirs.
fn set_up(h: &Host, c: &mut Cpu, this: u32, context: u32) {
    let root = guest_call(c, GET_LAYOUT, &[h.rd32(context + 0x7c), 0]);
    let part = |name: &str| crate::lyt::find(h, root, name, 0);
    let (Some(first), Some(second)) = (part("GrpEn"), part("GrpCh")) else {
        println!("language page: no such groups: the game's own page");
        return;
    };
    let in_second = |name: &str| crate::lyt::find(h, second, name, 0);
    let (Some(ch1), Some(ch2)) = (in_second("BtnCh1"), in_second("BtnCh2")) else { return };
    guest_call(c, SET_STATE, &[first, 1, 1]);
    guest_call(c, SET_STATE, &[second, 1, 1]);
    if let Some(other) = in_second("BtnDef") {
        guest_call(c, SET_STATE, &[other, 0, 0]);
        // (Off the page as well: the game shows the whole group as it leaves.)
        crate::lyt::shift_by(h, other, 2000 - h.rd32(other + 0x3c) as i32, 0, 0);
    }
    for (k, v) in [HANDLER_CLASS, KEPT, this, ON_CHANGE, 0].into_iter().enumerate() {
        h.wr32(HANDLER + 4 * k as u32, v);
    }
    let marked = guest_call(c, GET_LANGUAGE, &[USER_DATA]) & 0xff;
    for (l, o) in [(4, ch1), (5, ch2)] {
        guest_call(c, ADD_HANDLER, &[o, HANDLER]);
        guest_call(c, TOGGLE_SET, &[o, (l == marked) as u32]);
        h.wr32(this + BUTTONS + 4 * l, o);
        if l == marked {
            h.wr32(this + MARKED, l);
            h.wr32(this + BEFORE, l);
        }
    }
    for (l, b) in BUTTON.iter().enumerate() {
        b.store(h.rd32(this + BUTTONS + 4 * l as u32), Relaxed);
    }
    ROOT.store(root, Relaxed);
    BACK.store(false, Relaxed);
    *NOW.lock().unwrap() = (0, h.rd32(this + MARKED));
    PAGE.store(this, Relaxed);
    place(h);
}
/// `BioVS_UserData::GetLanguage()` (lang.rs answers it) and its object.
const GET_LANGUAGE: u32 = 0x9cf50;
const USER_DATA: u32 = 0x38f56c;

/// The buttons at their places, and the game's text off the five that have
/// their name from the port's picture.
fn place(h: &Host) {
    for (l, b) in BUTTON.iter().enumerate() {
        let o = b.load(Relaxed);
        if o == 0 {
            continue;
        }
        let (dx, dy) = (PLACES[l].0 - h.rd32(o + 0x3c) as i32, PLACES[l].1 - h.rd32(o + 0x40) as i32);
        if (dx, dy) != (0, 0) {
            crate::lyt::shift_by(h, o, dx, dy, 0);
        }
        for t in TITLES.map(|k| h.rd32(o + k)).into_iter().filter(|&t| l != 0 && t != 0) {
            h.wr8(t + 0x51, 0);
        }
    }
}

/// Layout `root` is about to be drawn: the names on it, as solid as their
/// buttons.
pub fn on_draw(h: &Host, root: u32) {
    if root == 0 || root != ROOT.load(Relaxed) || h.rd8(root + 0x51) == 0 {
        return;
    }
    let mut ui = DRAWN.lock().unwrap();
    ui.clear();
    for (l, b) in BUTTON.iter().enumerate().skip(1) {
        let o = b.load(Relaxed);
        let Some(a) = (o != 0).then(|| solid(h, root, o, 0)).flatten().filter(|&a| a > 0.0) else { continue };
        let (x, y) = (h.rd32(o + 0x3c) as i32 as f32, h.rd32(o + 0x40) as i32 as f32);
        let (w, ht) = NAME_SIZE;
        let src = [0.0, 4.0 * ht * (l - 1) as f32, 4.0 * w, 4.0 * ht];
        ui.push(crate::matchscr::pic(crate::textures::Sheet::Names, src, [x + NAME_AT.0, y + NAME_AT.1, w, ht], [1.0, 1.0, 1.0, a]));
    }
}

/// How solid part `o` is, with the parts it is in, from `at` down (None: not
/// in it, or hidden).
fn solid(h: &Host, at: u32, o: u32, depth: u32) -> Option<f32> {
    if at == 0 || depth > 16 || h.rd8(at + 0x51) == 0 {
        return None;
    }
    let own = h.rd32(at + 0x4c).min(255) as f32 / 255.0;
    if at == o {
        return Some(own);
    }
    let (n, kids) = (h.rd32(at + 0x18), h.rd32(at + 0xc));
    if kids == 0 || n >= 256 {
        return None;
    }
    (0..n).find_map(|i| solid(h, h.rd32(kids + 4 * i), o, depth + 1)).map(|a| a * own)
}

/// The names for the picture being shown (gfx.rs `present`), once.
pub fn take_names() -> Vec<Ui> {
    std::mem::take(&mut DRAWN.lock().unwrap())
}

const NAMES_PNG: &[u8] = include_bytes!("../assets/language_names.png");

/// The names' picture (its GL texture and size), made the first time.
///
/// # Safety
/// The GL context is current.
pub unsafe fn names() -> Option<(u32, f32, f32)> {
    use crate::gles::gl21compat_raw as gl;
    static TEX: Mutex<Option<(u32, f32, f32)>> = Mutex::new(None);
    let mut t = TEX.lock().unwrap();
    if t.is_none() {
        let (w, h, px) = crate::textures::png_read(NAMES_PNG).ok()?;
        // (To powers of two: the rest is empty.)
        let (tw, th) = (w.next_power_of_two(), h.next_power_of_two());
        let mut big = vec![0u8; (tw * th * 4) as usize];
        for (row, line) in px.chunks_exact(4 * w as usize).enumerate() {
            let at = row * 4 * tw as usize;
            big[at..at + line.len()].copy_from_slice(line);
        }
        let (mut bound, mut align, mut tex) = (0, 0, 0);
        gl::GetIntegerv(gl::TEXTURE_BINDING_2D, &mut bound);
        gl::GetIntegerv(gl::UNPACK_ALIGNMENT, &mut align);
        gl::GenTextures(1, &mut tex);
        gl::BindTexture(gl::TEXTURE_2D, tex);
        gl::TexParameteri(gl::TEXTURE_2D, gl::GENERATE_MIPMAP, gl::TRUE as _);
        gl::PixelStorei(gl::UNPACK_ALIGNMENT, 4);
        gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGBA as _, tw as _, th as _, 0, gl::RGBA, gl::UNSIGNED_BYTE, big.as_ptr() as *const _);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR as _);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
        gl::PixelStorei(gl::UNPACK_ALIGNMENT, align);
        gl::BindTexture(gl::TEXTURE_2D, bound as u32);
        *t = Some((tex, tw as f32, th as f32));
    }
    *t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_picture() {
        let (w, h, px) = crate::textures::png_read(NAMES_PNG).unwrap();
        assert_eq!((w as f32, h as f32), (4.0 * NAME_SIZE.0, 5.0 * 4.0 * NAME_SIZE.1));
        // A name in each row, clear of the row's edges (nothing of a name
        // shows on another's button).
        for row in 0..5 {
            let ink = |y: u32| (0..w).any(|x| px[((y * w + x) * 4 + 3) as usize] > 40);
            let (top, foot) = (row * 80, row * 80 + 79);
            assert!((top..=foot).any(ink) && !ink(top) && !ink(foot), "row {row}");
        }
    }

    #[test]
    fn two_columns_of_three() {
        // English, Français / Español, 简体中文 / 繁體中文, Default.
        let mut order: Vec<usize> = (0..6).collect();
        order.sort_by_key(|&l| (PLACES[l].1, PLACES[l].0));
        assert_eq!(order.iter().map(|&l| NAMES[l]).collect::<Vec<_>>(), ["BtnEng", "BtnFre", "BtnSpa", "BtnCh1", "BtnCh2", "BtnDef"]);
    }
}
