//! The game's own text font (`rcx::font::ImageFont`), for the port's text.
//!
//! The game draws its menu text from a sheet of glyphs (an `ImageFont`, made
//! into a GL texture by `rcx::font::TexFont`). The port learns where the font
//! object is from the game's own glyph lookups (`ImageFont::FindGlyph`, hooked),
//! reads its glyph table from memory, and draws its own text from the same GL
//! texture (textures.rs notes its name when the sheet is uploaded), so any
//! text gets the game's letters. Nothing of the font is kept on disk.
//!
//! `ImageFont` (seen in its getters): +0x14 char height, +0x18 ascent, +0x1c
//! descent, +0x20 leading, +0x30 / +0x34 cell width / height, +0x38 / +0x3c
//! image width / height, +0x40 pixels, +0x444 / +0x448 the glyph table (begin,
//! end; 8 bytes each, sorted by code): +0 u16 code, +2 u8 x offset in the cell,
//! +3 u8 width, +4 u16 column, +6 u16 row.

use crate::gles::gl21compat_raw as gl21;
use crate::{Cpu, Host};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// `rcx::font::ImageFont::FindGlyph(unsigned short) const`.
pub const FIND_GLYPH: u32 = 0x2acbc;
/// `__mceTexture_createGLTexture(texture, graphics, int* error)`: uploads a
/// texture, called when one is drawn from.
const UPLOAD: u32 = 0x310334;
pub const HOOKS: [u32; 2] = [FIND_GLYPH, UPLOAD];
/// The return address of `TexFont::FindCharData`'s call of `FindGlyph`: there
/// r4 is the `TexFont`.
const FROM_TEX_FONT: u32 = 0x2c0fc;

/// The menu font's `TexFont` and the game's graphics object, once seen.
static TEX_FONT: AtomicU32 = AtomicU32::new(0);
static GRAPHICS: AtomicU32 = AtomicU32::new(0);
/// The menu font's image width (texels): the font the port uses.
const MENU_FONT_W: u32 = 512;

/// One glyph on the sheet, in texels.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

pub struct Font {
    glyphs: HashMap<char, Glyph>,
    /// Cell height (the height of every glyph's rectangle), texels.
    pub cell_h: f32,
    /// The GL texture's size (the image rounded up to powers of two; at most
    /// 512 high, see `CHINESE_PAGE_2`).
    pub tex_w: f32,
    pub tex_h: f32,
    /// The Chinese font (cell 19, for both Chinese languages).
    pub chinese: bool,
}

/// The Chinese font's image is 512 x 950: the game uploads it as two 512 x
/// 512 textures, the second one from this row of the image on.
const CHINESE_PAGE_2: f32 = 494.0;

/// Sizes of the European font's text (cell 25) and the Chinese letters that
/// go with them (the approved pictures); its cells are 19 high, so 19 is the
/// game's own size.
const CHINESE_SIZES: [(f32, f32); 6] = [(12.0, 12.0), (13.0, 13.0), (16.0, 14.0), (18.0, 16.0), (22.0, 17.0), (25.0, 19.0)];

fn chinese_size(size: f32) -> f32 {
    let t = &CHINESE_SIZES;
    if size <= t[0].0 {
        return size;
    }
    match t.windows(2).find(|w| size <= w[1].0) {
        Some(w) => w[0].1 + (w[1].1 - w[0].1) * (size - w[0].0) / (w[1].0 - w[0].0),
        None => size * t[5].1 / t[5].0,
    }
}

/// The menu font (its address, its glyph table's, its image's height: another
/// language's font may come to the same place) and its table, once seen.
static FONT: Mutex<Option<([u32; 3], Arc<Font>)>> = Mutex::new(None);

/// The language in use is Traditional Chinese (as of the last upload).
static TRADITIONAL: AtomicBool = AtomicBool::new(false);

pub fn traditional() -> bool {
    TRADITIONAL.load(Relaxed)
}

/// At the entry of a HOOKS function.
pub fn on_enter(h: &Host, addr: u32, c: &Cpu) {
    if addr == UPLOAD {
        TRADITIONAL.store(crate::lang::in_use(h) == 5, Relaxed);
        GRAPHICS.store(c.r[1], Relaxed);
        return;
    }
    let r0 = c.r[0];
    let key = [r0, h.rd32(r0 + 0x444), h.rd32(r0 + 0x3c)];
    let mut f = FONT.lock().unwrap();
    if f.as_ref().is_some_and(|(k, _)| *k == key) {
        if c.r[14] == FROM_TEX_FONT {
            TEX_FONT.store(c.r[4], Relaxed);
        }
        return;
    }
    if h.rd32(r0 + 0x38) != MENU_FONT_W {
        return;
    }
    TEX_FONT.store(0, Relaxed);
    if std::env::var_os("REVS_FONTDUMP").is_some() {
        dump(h, r0);
    }
    let font = read(h, r0);
    println!("font: the game's menu font at {r0:#x}, {} glyphs", font.glyphs.len());
    *f = Some((key, Arc::new(font)));
}

fn read(h: &Host, f: u32) -> Font {
    let (cw, ch) = (h.rd32(f + 0x30) as f32, h.rd32(f + 0x34) as f32);
    let (iw, ih) = (h.rd32(f + 0x38), h.rd32(f + 0x3c));
    let (begin, end) = (h.rd32(f + 0x444), h.rd32(f + 0x448));
    let mut glyphs = HashMap::new();
    let mut g = begin;
    while g < end && glyphs.len() < 4096 {
        if let Some(c) = char::from_u32(h.rd16(g) as u32) {
            let x = h.rd16(g + 4) as f32 * cw + h.rd8(g + 2) as f32;
            let y = h.rd16(g + 6) as f32 * ch;
            glyphs.insert(c, Glyph { x, y, w: h.rd8(g + 3) as f32 });
        }
        g += 8;
    }
    if ih > 512 {
        // (As wide as the game's own, and as far in the cell.)
        for (c, x, y) in crate::zhfont::extra_cells() {
            glyphs.entry(c).or_insert(Glyph { x: x as f32 + 2.0, y: y as f32, w: 13.0 });
        }
    }
    Font { glyphs, cell_h: ch, tex_w: iw.next_power_of_two() as f32, tex_h: ih.next_power_of_two().min(512) as f32, chinese: ih > 512 }
}

/// The game uploads each half of its Chinese font when it first draws a letter
/// from it. The port's words may need a half the game hasn't used yet (the
/// main menu's bar): it is uploaded with the game's own function.
pub fn pump(h: &mut Host, c: &mut Cpu) {
    let (tex_font, graphics) = (TEX_FONT.load(Relaxed), GRAPHICS.load(Relaxed));
    if let (Some(f), language @ 4..=5, true) = (get().filter(|f| f.chinese), crate::lang::in_use(h), h.gfx.is_some()) {
        crate::textures::letters_for(&f, language == 5);
    }
    if tex_font == 0 || graphics == 0 || h.gfx.is_none() || get().is_none_or(|f| !f.chinese || f.pages().is_some()) {
        return;
    }
    // TexFont +0xc: its textures (a vector of 8-byte smart pointers, the
    // pointer at +4); TexImage +0x14: the texture; +0x4c: its GL object.
    let (begin, end) = (h.rd32(tex_font + 0xc), h.rd32(tex_font + 0x10));
    if end.wrapping_sub(begin) != 2 * 8 {
        return;
    }
    for k in 0..2 {
        let image = h.rd32(begin + 8 * k + 4);
        let texture = if image == 0 { 0 } else { h.rd32(image + 0x14) };
        // (+0x2c: its size. The font of the language before may be gone.)
        if texture == 0 || h.rd32(texture + 0x2c) != 512 << 16 | 512 {
            continue;
        }
        let object = h.rd32(texture + 0x4c);
        if object != 0 {
            // Uploaded; the object starts with its GL name. Its contents don't
            // tell it (textures.rs `FONTS`): below the last letters the game
            // sends whatever was in memory, so they differ each time the font
            // is loaded, as when the language changes to Chinese again.
            let tex = h.rd32(object);
            // SAFETY: as below.
            if tex != 0 && unsafe { gl21::IsTexture(tex) } != 0 {
                crate::textures::note_font(k as usize + 1, tex);
            }
            continue;
        }
        let mut bound = 0;
        // SAFETY: the game's thread, with its GL context current.
        unsafe { gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound) };
        c.r[13] -= 16;
        let error = c.r[13];
        crate::guest_call(c, UPLOAD, &[texture, graphics, error]);
        c.r[13] += 16;
        // (The game sets a texture's filter when it draws from it; GL's default
        // needs smaller copies of the picture and shows white without them.)
        unsafe {
            for p in [gl21::TEXTURE_MIN_FILTER, gl21::TEXTURE_MAG_FILTER] {
                gl21::TexParameteri(gl21::TEXTURE_2D, p, gl21::LINEAR as i32);
            }
            gl21::BindTexture(gl21::TEXTURE_2D, bound as u32);
        }
    }
}

/// The menu font, once the game has used it.
pub fn get() -> Option<Arc<Font>> {
    FONT.lock().unwrap().as_ref().map(|(_, f)| f.clone())
}

impl Font {
    /// A character's glyph (unknown ones: '?').
    pub fn glyph(&self, c: char) -> Option<Glyph> {
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?')).copied()
    }

    /// The height of the cells for text of `size` (the European font's sizes).
    pub fn height(&self, size: f32) -> f32 {
        if self.chinese { chinese_size(size) } else { size }
    }

    /// A Chinese font with these letters (column, row).
    #[cfg(test)]
    pub fn for_tests(letters: &[(char, u16, u16)]) -> Font {
        let glyphs = letters.iter().map(|&(c, col, row)| (c, Glyph { x: col as f32 * 18.0 + 2.0, y: row as f32 * 19.0, w: 13.0 })).collect();
        Font { glyphs, cell_h: 19.0, tex_w: 512.0, tex_h: 512.0, chinese: true }
    }

    /// Every letter it has.
    pub fn glyphs(&self) -> impl Iterator<Item = (char, Glyph)> + '_ {
        self.glyphs.iter().map(|(&c, &g)| (c, g))
    }

    /// Its textures, if they are all there: each one's GL name and the row of
    /// the image it starts at.
    pub fn pages(&self) -> Option<Vec<(u32, f32)>> {
        let tex = crate::textures::font_tex;
        Some(if self.chinese { vec![(tex(1)?, 0.0), (tex(2)?, CHINESE_PAGE_2)] } else { vec![(tex(0)?, 0.0)] })
    }

    /// Which of `pages` has the glyph.
    pub fn page(&self, g: Glyph) -> usize {
        (self.chinese && g.y >= CHINESE_PAGE_2) as usize
    }

    /// Width of `text` drawn at `size`.
    pub fn width(&self, text: &str, size: f32) -> f32 {
        let k = self.height(size) / self.cell_h;
        text.chars().filter_map(|c| self.glyph(c)).map(|g| g.w * k).sum()
    }
}

/// REVS_FONTDUMP=1: the font's header and glyph table, once.
fn dump(h: &Host, f: u32) {
    let r = |o: u32| h.rd32(f + o);
    let (begin, end) = (r(0x444), r(0x448));
    println!(
        "font {f:#x}: char h {} ascent {} descent {} leading {} cell {}x{} image {}x{} glyphs {}",
        r(0x14),
        r(0x18),
        r(0x1c),
        r(0x20),
        r(0x30),
        r(0x34),
        r(0x38),
        r(0x3c),
        end.wrapping_sub(begin) / 8
    );
    let mut g = begin;
    while g < end {
        let code = h.rd16(g);
        let ch = char::from_u32(code as u32).unwrap_or('?');
        println!("  glyph {code:#06x} {ch:?} x+{} w={} col={} row={}", h.rd8(g + 2), h.rd8(g + 3), h.rd16(g + 4), h.rd16(g + 6));
        g += 8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_sizes_grow_with_the_others() {
        assert_eq!([10.0, 13.0, 25.0].map(chinese_size), [10.0, 13.0, 19.0]);
        let all: Vec<f32> = (16..80).map(|k| chinese_size(k as f32 / 2.0)).collect();
        assert!(all.windows(2).all(|w| w[0] < w[1]), "{all:?}");
    }
}
