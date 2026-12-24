//! Laser sight colour, per player.
//!
//! Each player's `GM_CtrlMain_Player` makes one `GM_CtrlSub_LaserSite`
//! (`_Make_CtrlSubUnit`). `LaserSite::Draw` draws two things:
//! - the beam: an `ERP_Prim` at LaserSite +0xa4 whose colour `_Make_LaserSite`
//!   sets once (`ERP_Prim::Set_PolColor(0xff202060)`,
//!   `_mceAppearance_setColor(appearance, 1, ...)`: four floats at appearance
//!   +0xac..+0xb8; the appearance is at prim +8). The port writes the chosen
//!   colour into the beam each time `LaserSite::Draw` draws it, and sets the
//!   appearance's "changed" byte (+0x390) as setColor does: the engine copies
//!   the colour into its drawing state only when that byte is set (from the
//!   second match on the old colour stayed without it);
//! - the dot where the beam ends: a model (LaserSite +0x14, drawn by
//!   `GM_Element_Model::Direct_Draw`) with a red texture. While it is drawn,
//!   the texture it binds is swapped for a copy in the chosen colour (made
//!   once per texture and colour: the red becomes the colour, the white core
//!   stays white).
//!
//! A window only makes a LaserSite for its own player (COM players have none,
//! the other players' beams aren't drawn), so each player's colour is simply
//! their window's choice: picked on character select (colorui.rs), saved in
//! `<home>/port_laser.txt`. Split-screen players each have their own home.

use crate::{Cpu, Host};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;

/// `ERP_Prim::Draw()`, and the return address of its call in `LaserSite::Draw`.
pub const PRIM_DRAW: u32 = 0x1a3b8;
const FROM_LASER_DRAW: u32 = 0x15a33c;
/// The beam's prim in the LaserSite, the appearance in the prim, and the
/// colour in the appearance.
const BEAM: u32 = 0xa4;
const APPEARANCE: u32 = 8;
const COLOR: u32 = 0xac;
/// The appearance's "colour changed" byte (`_mceAppearance_setColor` sets it).
const CHANGED: u32 = 0x390;
/// `GM_Element_Model::Direct_Draw(tagTransform*)`, and the return address of
/// its call in `LaserSite::Draw` (the dot).
pub const MODEL_DIRECT_DRAW: u32 = 0x16428c;
const FROM_DOT_DRAW: u32 = 0x15a324;
/// `_mceGraphics3D_drawFigure`: the dot's figure is the next one drawn.
pub const DRAW_FIGURE: u32 = 0x2f9f18;
/// `GM_CtrlLyt::Draw` (the 2D layouts) and `CT_Application::Render`: no dot
/// is drawn past these.
const LYT_DRAW: u32 = crate::lyt::DRAW;
const RENDER: u32 = crate::RENDER;
/// `GM_CtrlSub_LaserSite::Entry(float range)`: the player's character gives
/// 20000 (`GM_CtrlMain_Player`). The beam is as long as what it hits, but no
/// longer than the range, and the dot is drawn only on a hit: at 20000 a
/// beam aimed at a far player stopped short in mid-air. The port gives
/// `RANGE` instead (the laser only; aiming and shots don't use it).
pub const ENTRY: u32 = 0x159764;
const GAME_RANGE: f32 = 20000.0;
const RANGE: f32 = 100000.0;
/// The game's beam: R, G, B, A floats (1.0, 0.125, 0.125, 0.376: a
/// see-through red). The colours keep its alpha.
const BEAM_ALPHA: f32 = 96.0 / 255.0;

pub const HOOKS: [u32; 6] = [PRIM_DRAW, MODEL_DIRECT_DRAW, DRAW_FIGURE, LYT_DRAW, RENDER, ENTRY];

/// The dot: 0 not being drawn, 1 its Direct_Draw called (its figure is next),
/// 2 its figure being drawn (textures bound now are the dot's).
static DOT: AtomicU8 = AtomicU8::new(0);
/// Recoloured copies of the dot's textures: (GL texture, colour) -> copy.
static COPIES: Mutex<Option<HashMap<(u32, usize), u32>>> = Mutex::new(None);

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
    crate::matchscr::change_sound();
    println!("laser: {}", COLOURS[c].0);
}

fn log_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_LASERLOG").is_some())
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    let (r0, lr) = (c.r[0], c.r[14]);
    match addr {
        ENTRY => {
            if f32::from_bits(c.r[1]) == GAME_RANGE {
                c.r[1] = RANGE.to_bits();
            }
            return;
        }
        MODEL_DIRECT_DRAW => {
            DOT.store(if lr == FROM_DOT_DRAW { 1 } else { 0 }, Ordering::Relaxed);
            return;
        }
        DRAW_FIGURE => {
            let d = DOT.load(Ordering::Relaxed);
            DOT.store(if d == 1 { 2 } else { 0 }, Ordering::Relaxed);
            return;
        }
        PRIM_DRAW if lr == FROM_LASER_DRAW => DOT.store(0, Ordering::Relaxed),
        _ => {
            DOT.store(0, Ordering::Relaxed);
            return;
        }
    }
    // Red too (the game's own), so a change back to it shows at once.
    let c = choice();
    let app = h.rd32(r0 + APPEARANCE);
    if app == 0 {
        return;
    }
    let rgb = COLOURS[c].1;
    let v = [rgb[0], rgb[1], rgb[2], BEAM_ALPHA];
    let was: Vec<f32> = (0..4).map(|k| f32::from_bits(h.rd32(app + COLOR + 4 * k))).collect();
    for (k, f) in v.iter().enumerate() {
        h.wr32(app + COLOR + 4 * k as u32, f.to_bits());
    }
    h.wr8(app + CHANGED, 1);
    // Logged when the colour was something else (a new match sets the
    // game's own again).
    if log_on() && was != v {
        println!("laser: beam of {:#x}, appearance {app:#x}: {was:?} -> {v:?}", r0.wrapping_sub(BEAM));
    }
}

/// glBindTexture(GL_TEXTURE_2D, tex): the texture to bind instead (the dot's
/// texture in the chosen colour while the dot is drawn).
///
/// # Safety
/// On the game's thread, with its GL context current.
pub unsafe fn bind(tex: u32) -> u32 {
    let c = choice();
    if tex == 0 || c == 0 || DOT.load(Ordering::Relaxed) != 2 {
        return tex;
    }
    use crate::gles::gl21compat_raw as gl;
    let mut copies = COPIES.lock().unwrap();
    let copies = copies.get_or_insert_with(HashMap::new);
    if let Some(&t) = copies.get(&(tex, c)) {
        if gl::IsTexture(t) != 0 {
            return t;
        }
        // GL no longer has the copy (its name was deleted): make it again.
        copies.remove(&(tex, c));
    }
    // Not cached when it fails (the texture isn't loaded yet): tried again
    // at the next draw.
    let Some(t) = recolour(tex, COLOURS[c].1) else { return tex };
    if log_on() {
        println!("laser: dot texture {tex} -> {t} ({})", COLOURS[c].0);
    }
    copies.insert((tex, c), t);
    t
}

/// A copy of texture `tex` with its colour turned into `rgb`: each pixel's
/// strongest channel becomes the colour's brightness and its weakest stays as
/// white on top (a red glow with a white core becomes a `rgb` glow with a
/// white core). None if it can't be read.
unsafe fn recolour(tex: u32, rgb: [f32; 3]) -> Option<u32> {
    use crate::gles::gl21compat_raw as gl;
    if gl::IsTexture(tex) == 0 {
        return None;
    }
    let (mut bound, mut pack) = (0, 0);
    gl::GetIntegerv(gl::TEXTURE_BINDING_2D, &mut bound);
    gl::GetIntegerv(gl::PACK_ALIGNMENT, &mut pack);
    gl::BindTexture(gl::TEXTURE_2D, tex);
    let (mut w, mut hgt) = (0, 0);
    gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, gl::TEXTURE_WIDTH, &mut w);
    gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, gl::TEXTURE_HEIGHT, &mut hgt);
    let ok = w > 0 && hgt > 0 && w <= 4096 && hgt <= 4096;
    let mut px = vec![0u8; if ok { (w * hgt * 4) as usize } else { 0 }];
    if ok {
        gl::PixelStorei(gl::PACK_ALIGNMENT, 1);
        gl::GetTexImage(gl::TEXTURE_2D, 0, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        gl::PixelStorei(gl::PACK_ALIGNMENT, pack);
    }
    gl::BindTexture(gl::TEXTURE_2D, bound as u32);
    if !ok {
        return None;
    }
    for p in px.chunks_exact_mut(4) {
        let hi = p[0].max(p[1]).max(p[2]) as f32;
        let lo = p[0].min(p[1]).min(p[2]) as f32;
        for k in 0..3 {
            p[k] = (lo + (hi - lo) * rgb[k]).round().clamp(0.0, 255.0) as u8;
        }
    }
    let mut t = 0;
    gl::GenTextures(1, &mut t);
    let mut unpack = 0;
    gl::GetIntegerv(gl::UNPACK_ALIGNMENT, &mut unpack);
    gl::BindTexture(gl::TEXTURE_2D, t);
    gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
    gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGBA as i32, w, hgt, 0, gl::RGBA, gl::UNSIGNED_BYTE, px.as_ptr() as *const _);
    gl::PixelStorei(gl::UNPACK_ALIGNMENT, unpack);
    gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as i32);
    gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as i32);
    gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as i32);
    gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as i32);
    gl::BindTexture(gl::TEXTURE_2D, bound as u32);
    Some(t)
}

/// glDeleteTextures: copies of deleted textures go too (GL reuses names).
///
/// # Safety
/// As `bind`.
pub unsafe fn on_delete(names: &[u32]) {
    let mut copies = COPIES.lock().unwrap();
    let Some(copies) = copies.as_mut() else { return };
    let gone: Vec<(u32, usize)> = copies.keys().copied().filter(|k| names.contains(&k.0)).collect();
    for k in gone {
        if let Some(t) = copies.remove(&k) {
            crate::gles::gl21compat_raw::DeleteTextures(1, &t);
        }
    }
}
