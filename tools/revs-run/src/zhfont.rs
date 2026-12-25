//! Sharp letters for the game's Chinese font.
//!
//! Its letters are 16 texels high, and each is one screen pixel in three or
//! four at today's sizes. Enlarging them (Real-ESRGAN or the port's own way)
//! fills dense ones in: the strokes aren't there. So the port brings the same
//! letters drawn at 4x from open fonts (assets/chinese_letters.dat, made by
//! tools/make-chinese-letters.py: Noto Sans CJK and Noto Serif, SIL Open Font
//! License 1.1) and puts them in the game's own cells, found by letter in the
//! game's glyph table (font.rs). Letters it doesn't have are enlarged.
//!
//! Both Chinese languages use this font; a letter that is written differently
//! in the two (過, 需) gets the form of the language in use.
//!
//! The port's words need a few letters the game's font lacks (the names of
//! colours: `EXTRA`). They go in the empty row below its last letters, and
//! font.rs adds them to its table; `extra_drawn` tells whether they are there
//! (not with the game's own sheet, --upscale=off, or a player's file for it).
//!
//! The sheet comes in two halves (font.rs). `half` knows them by their
//! letters: below the last row the game sends whatever was in memory, so the
//! whole upload is not the same twice.

use crate::font::Font;
use crate::textures::{auto_upscale, hash, Kind};
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

const LETTERS: &[u8] = include_bytes!("../assets/chinese_letters.dat");
/// The letters of `extra` (tools/make-chinese-extra.py).
const EXTRA: &[u8] = include_bytes!("../assets/chinese_extra.dat");
/// The font's row they go in: the game's last is 49.
const EXTRA_ROW: usize = 50;
/// They are on the sheet in use.
static EXTRA_DRAWN: AtomicBool = AtomicBool::new(false);
/// A cell of the game's font, in its texels.
const CELL: (usize, usize) = (18, 19);
/// The port's letters are this much bigger.
const K: usize = 4;
/// A half's side in the game's texels, and its rows with letters.
const SIDE: usize = 512;
const ROWS: [usize; 2] = [494, 456];
/// Its format (GL_PALETTE8_RGBA8_OES): 256 colours before the indices.
const FORMAT: u32 = 0x8b96;
const PALETTE: usize = 1024;
/// `hash` of each half's rows with letters.
const HALVES: [u64; 2] = [0x686234a126d4fe2e, 0xde317b8597c56985];

struct Letters {
    /// Letter -> where its picture starts; the Traditional forms apart.
    common: HashMap<char, usize>,
    traditional: HashMap<char, usize>,
    data: Vec<u8>,
}

fn load(file: &[u8]) -> Letters {
    let mut data = Vec::new();
    flate2::read::ZlibDecoder::new(file).read_to_end(&mut data).expect("Chinese letters");
    let u16_at = |o: usize| u16::from_le_bytes([data[o], data[o + 1]]);
    assert_eq!(&data[..4], b"ZHL1");
    let (n, t) = (u16_at(4) as usize, u16_at(6) as usize);
    let one = CELL.0 * K * CELL.1 * K / 2;
    let at = |i: usize| (char::from_u32(u16_at(8 + 2 * i) as u32).unwrap_or('?'), 8 + 2 * (n + t) + one * i);
    let (common, traditional) = ((0..n).map(at).collect(), (n..n + t).map(at).collect());
    Letters { common, traditional, data }
}

fn letters() -> &'static Letters {
    static L: OnceLock<Letters> = OnceLock::new();
    L.get_or_init(|| load(LETTERS))
}

fn extra() -> &'static Letters {
    static L: OnceLock<Letters> = OnceLock::new();
    L.get_or_init(|| load(EXTRA))
}

/// The letters the port adds to the font: each one and the corner of its cell
/// (texels of the font's image), in the order of their codes.
pub fn extra_cells() -> Vec<(char, usize, usize)> {
    let mut cs: Vec<char> = extra().common.keys().copied().collect();
    cs.sort_unstable();
    cs.into_iter().enumerate().map(|(i, c)| (c, i * CELL.0, EXTRA_ROW * CELL.1)).collect()
}

/// The sheet in use has them.
pub fn extra_drawn() -> bool {
    EXTRA_DRAWN.load(Relaxed)
}

/// A letter's picture (at `o` in `l`) into the cell at (`x0`, `y0`) of a half.
fn put(out: &mut [u8], l: &Letters, o: usize, x0: usize, y0: usize) {
    let (w, h) = (CELL.0 * K, CELL.1 * K);
    for y in 0..h {
        for x in 0..w {
            let b = l.data[o + (y * w + x) / 2];
            out[4 * ((y0 * K + y) * SIDE * K + x0 * K + x) + 3] = 17 * if x % 2 == 0 { b & 15 } else { b >> 4 };
        }
    }
}

/// Which half of the Chinese font an upload is.
pub fn half(fmt: u32, w: u32, h: u32, data: &[u8]) -> Option<usize> {
    if (fmt, w as usize, h as usize) != (FORMAT, SIDE, SIDE) || data.len() < PALETTE + SIDE * SIDE {
        return None;
    }
    (0..2).find(|&k| hash(fmt, w, h, &data[..PALETTE + SIDE * ROWS[k]]) == HALVES[k])
}

/// Half `k` of the sheet at 4x (RGBA), from the game's (`px`, RGBA).
pub fn draw(k: usize, font: &Font, traditional: bool, px: &[u8]) -> (u32, u32, Vec<u8>) {
    let l = letters();
    let side = SIDE * K;
    // White everywhere, as the game's: only alpha has the letters.
    let mut out = [255u8, 255, 255, 0].repeat(side * side);
    let first: usize = ROWS[..k].iter().sum();
    for (c, g) in font.glyphs() {
        let (x0, y0) = (g.x as usize / CELL.0 * CELL.0, g.y as usize);
        if y0 < first || y0 + CELL.1 > first + ROWS[k] || x0 + CELL.0 > SIDE {
            continue;
        }
        let y0 = y0 - first;
        let (w, h) = (CELL.0 * K, CELL.1 * K);
        let at = |x: usize, y: usize| 4 * ((y0 * K + y) * side + x0 * K + x) + 3;
        let own = if traditional { l.traditional.get(&c) } else { None };
        if let Some(&o) = own.or_else(|| l.common.get(&c)) {
            put(&mut out, l, o, x0, y0);
            continue;
        }
        let cell: Vec<u8> = (0..CELL.1).flat_map(|y| px[4 * ((y0 + y) * SIDE + x0)..][..4 * CELL.0].iter().copied()).collect();
        if cell.chunks(4).all(|p| p[3] == 0) {
            continue;
        }
        let (_, _, big) = auto_upscale(Kind::Font, CELL.0 as u32, CELL.1 as u32, &cell);
        for y in 0..h {
            for x in 0..w {
                out[at(x, y)] = big[4 * (y * w + x) + 3];
            }
        }
    }
    if k == 1 {
        for (c, x, y) in extra_cells() {
            put(&mut out, extra(), extra().common[&c], x, y - first);
        }
        EXTRA_DRAWN.store(true, Relaxed);
    }
    (side as u32, side as u32, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_forms() {
        let l = letters();
        assert_eq!((l.common.len(), l.traditional.len()), (1376, 339));
        let one = CELL.0 * K * CELL.1 * K / 2;
        assert_eq!(l.data.len(), 8 + (2 + one) * (1376 + 339));
        // Written differently in the two languages; the same in both.
        assert!(l.traditional.contains_key(&'過') && !l.traditional.contains_key(&'中'));
        assert!(l.traditional.keys().all(|c| l.common.contains_key(c)));
    }

    #[test]
    fn letters_in_the_games_cells() {
        // 過 in the second half (row 27), a letter the port doesn't have (a
        // solid block on the game's sheet) and an empty cell in the first.
        let font = Font::for_tests(&[('過', 3, 27), ('\u{e000}', 1, 0), ('\u{e001}', 2, 0)]);
        let mut px = [255u8, 255, 255, 0].repeat(SIDE * SIDE);
        for (x, y) in (4..14).flat_map(|x| (4..14).map(move |y| (x, y))) {
            px[4 * (y * SIDE + CELL.0 + x) + 3] = 255;
        }
        let ink = |p: &[u8], col: usize, row: usize| {
            let side = SIDE * K;
            let (w, h) = (CELL.0 * K, CELL.1 * K);
            (0..w * h).map(|i| p[4 * ((row * h + i / w) * side + col * w + i % w) + 3] as u64).sum::<u64>()
        };
        // (Without the port's added letters, row 50: the second half's 24.)
        let all = |p: &[u8]| p[..4 * SIDE * K * ROWS[1] * K].chunks(4).map(|p| p[3] as u64).sum::<u64>();
        let (w, h, first) = draw(0, &font, false, &px);
        assert_eq!((w, h), (2048, 2048));
        assert!(ink(&first, 1, 0) > 255 * 1000 && ink(&first, 1, 0) == all(&first));
        let (simplified, traditional) = (draw(1, &font, false, &px).2, draw(1, &font, true, &px).2);
        assert!((0..extra_cells().len()).all(|c| ink(&simplified, c, 24) > 255 * 400));
        // (Row 27 is the second half's row 1.)
        assert!(ink(&simplified, 3, 1) > 255 * 1000 && ink(&simplified, 3, 1) == all(&simplified));
        assert!(simplified != traditional && ink(&traditional, 3, 1) == all(&traditional));
    }

    #[test]
    fn letters_added() {
        let cells = extra_cells();
        assert!(cells.len() * CELL.0 <= SIDE && ROWS[0] + SIDE >= (EXTRA_ROW + 1) * CELL.1);
        assert!(cells.iter().all(|(c, _, y)| !letters().common.contains_key(c) && *y >= ROWS[0] + ROWS[1]));
    }

    #[test]
    fn only_the_fonts_halves() {
        assert_eq!(half(FORMAT, 512, 512, &vec![0; PALETTE + SIDE * SIDE]), None);
        assert_eq!(half(0x1908, 512, 512, &vec![0; 4 * SIDE * SIDE]), None);
    }
}
