//! Replacement textures: cleaner, bigger versions of the game's images (2D:
//! buttons, icons, fonts, HUD; 3D: characters and stages), loaded from a
//! local folder.
//!
//! Every texture the game uploads is named by a hash of the data it gave
//! (format, size, bytes). `--dump-textures` saves them as `<build>/textures/
//! dump/<hash>_<w>x<h>.png` (8-bit palette and plain RGBA, used for 2D and
//! 3D) or `..._pvrtc.png` (PVRTC: 3D only, decoded to RGBA by the GL layer
//! first). A PNG of any size in `<build>/textures/load/` whose
//! name starts with the same hash is uploaded instead of the game's image.
//! Texture coordinates are 0..1, so a bigger image draws in the same place.
//! A `*.font.png` (a text sheet) gets its glyph edges sharpened on loading;
//! a `*.sharp.png` (a small picture, given at its own size) is enlarged 4x
//! by the port itself (bicubic and a mild sharpen).
//! Replaced textures are always filtered LINEAR (the game asks for NEAREST on
//! many 2D images, which is blocky when enlarged).
//!
//! Both folders hold images made from the user's own game: they live in the
//! git-ignored build folder and are never shared.

use crate::gles::{gl21compat_raw as gl21, gles11_raw as gles11, GLES};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

struct State {
    dump: Option<PathBuf>,
    /// Hash -> replacement PNG.
    load: HashMap<u64, PathBuf>,
    dumped: HashSet<u64>,
    /// GL names of textures that hold a replacement.
    replaced: HashSet<u32>,
    /// Images the port enlarges by itself when there is no file for them.
    auto: HashMap<u64, Kind>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Reads the replacement folder; with `dump`, also saves the game's 2D images;
/// with `upscale`, enlarges the listed images itself (tools/textures.txt).
pub fn init(build: &Path, dump: bool, upscale: bool) {
    let dir = build.join("textures");
    let load: HashMap<u64, PathBuf> = files(&dir.join("load")).into_iter().collect();
    let dump = dump.then(|| dir.join("dump"));
    if let Some(d) = &dump {
        let _ = std::fs::create_dir_all(d);
        println!("textures: saving 2D images to {}", d.display());
    }
    if !load.is_empty() {
        println!("textures: {} replacements in {}", load.len(), dir.join("load").display());
    }
    let auto = if upscale { builtin_list() } else { HashMap::new() };
    if !auto.is_empty() {
        println!("textures: the port enlarges {} 2D images itself (--upscale=off: as the game drew them)", auto.len());
    }
    *STATE.lock().unwrap() = Some(State { dump, load, dumped: HashSet::new(), replaced: HashSet::new(), auto });
}

/// The pictures in a `load` folder and the hash each one is for.
pub fn files(load: &Path) -> Vec<(u64, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(load) else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            // `.part.png`: one the upscaler was still writing when the game was closed.
            if !name.to_ascii_lowercase().ends_with(".png") || name.ends_with(".part.png") {
                return None;
            }
            Some((u64::from_str_radix(name.get(..16)?, 16).ok()?, e.path()))
        })
        .collect()
}

/// REVS_TEXLOG=1: one line per texture upload (GL name, mip level, format,
/// size) and per glTexParameter, to see how the game sets up its textures.
fn tex_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_TEXLOG").is_some())
}

fn is_pvrtc(fmt: u32) -> bool {
    (0x8c00..=0x8c03).contains(&fmt)
}

/// Bytes of a glTexImage2D upload (0 if unknown).
fn tex_bytes(format: u32, type_: u32, w: u32, h: u32) -> usize {
    let px = match (format, type_) {
        (_, gles11::UNSIGNED_SHORT_5_6_5 | gles11::UNSIGNED_SHORT_4_4_4_4 | gles11::UNSIGNED_SHORT_5_5_5_1) => 2,
        (gles11::RGBA, gles11::UNSIGNED_BYTE) | (0x80e1, gles11::UNSIGNED_BYTE) => 4, // RGBA, BGRA
        (gles11::RGB, gles11::UNSIGNED_BYTE) => 3,
        (gles11::LUMINANCE_ALPHA, gles11::UNSIGNED_BYTE) => 2,
        (gles11::ALPHA | gles11::LUMINANCE, gles11::UNSIGNED_BYTE) => 1,
        _ => 0,
    };
    px * w as usize * h as usize
}

pub(crate) fn hash(fmt: u32, w: u32, h: u32, data: &[u8]) -> u64 {
    // FNV-1a, 64-bit.
    let mut x: u64 = 0xcbf29ce484222325;
    for b in fmt.to_le_bytes().iter().chain(&w.to_le_bytes()).chain(&h.to_le_bytes()).chain(data) {
        x = (x ^ *b as u64).wrapping_mul(0x100000001b3);
    }
    x
}

/// After the game's glTexImage2D / glCompressedTexImage2D: `fmt` is the
/// internal format of a compressed upload, else the pixel format; `size` is
/// imageSize for a compressed upload, else 0 (worked out from format/type).
///
/// # Safety
/// `data` points to the game's pixels (or is null); the GL context is current.
pub unsafe fn on_upload(g: &mut dyn GLES, target: u32, level: i32, fmt: u32, type_: u32, w: u32, h: u32, size: usize, data: *const u8) {
    if tex_log() {
        let mut tex = 0;
        gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut tex);
        println!("texlog upload tex={tex} level={level} fmt={fmt:#x} {w}x{h}");
    }
    let mut st = STATE.lock().unwrap();
    let Some(st) = st.as_mut() else { return };
    if level != 0 || target != gles11::TEXTURE_2D {
        return;
    }
    let mut tex = 0;
    gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut tex);
    let tex = tex as u32;
    // New contents for a texture that held an enlarged image (any format, 3D
    // ones too): it is the game's again, with filtering that needs no mipmaps.
    forget_art(tex);
    forget_logo(tex);
    forget_sheet(tex);
    forget_font(tex);
    let _ = ICON_TEX.compare_exchange(tex, 0, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed);
    if st.replaced.remove(&tex) {
        gl21::TexParameteri(gl21::TEXTURE_2D, gl21::GENERATE_MIPMAP, gl21::FALSE as _);
        gl21::TexParameteri(gl21::TEXTURE_2D, gl21::TEXTURE_MIN_FILTER, gl21::LINEAR as _);
    }
    if data.is_null() {
        return;
    }
    let size = if size > 0 { size } else { tex_bytes(fmt, type_, w, h) };
    if size == 0 {
        return;
    }
    let pixels = std::slice::from_raw_parts(data, size);
    // The Chinese font's halves: always the same name, though their unused
    // rows differ each time.
    let half = crate::zhfont::half(fmt, w, h, pixels);
    let key = half.map_or_else(|| hash(fmt, w, h, pixels), |k| FONTS[k + 1]);
    if tex_log() {
        println!("texlog hash tex={tex} {key:016x}");
    }
    if let Some(dir) = &st.dump {
        if st.dumped.insert(key) {
            let mut px = vec![0u8; (w * h * 4) as usize];
            gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
            gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
            bleed(w as usize, h as usize, &mut px);
            // PVRTC (the 3D models' and stages' textures; the GL layer decoded
            // them to RGBA, so they read back like the others) get a tag.
            let tag = if is_pvrtc(fmt) { "_pvrtc" } else { "" };
            let _ = std::fs::write(dir.join(format!("{key:016x}_{w}x{h}{tag}.png")), png_write(w, h, &px));
        }
    }
    // A character's outfit: the colour its player wears (recolor.rs).
    let outfit = crate::recolor::take(key);
    if let Some(o) = &outfit {
        crate::twins::on_outfit(tex, o.ch, o.player);
    }
    let variant = outfit.and_then(|o| o.variant);
    let mut tex_w = w;
    if let Some(path) = st.load.get(&key) {
        let ahead = crate::texload::take(key);
        match ahead.map_or_else(|| std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| png_read(&b)), Ok) {
            Ok((w2, h2, mut px)) => {
                if key == crate::esrgan::MENU_FONT && crate::split::child().is_none() {
                    // Still the game's own image: the file isn't uploaded yet.
                    let mut own = vec![0u8; (w * h * 4) as usize];
                    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
                    gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, own.as_mut_ptr() as *mut _);
                    crate::esrgan::redo_red_font(path, w, h, &own, (w2, h2, &px));
                }
                let lower = path.to_string_lossy().to_ascii_lowercase();
                if lower.ends_with(".font.png") {
                    // (A player's own of another size: everywhere.)
                    let soft = if w2 == 4 * w { soft_parts(key) } else { &[] };
                    sharpen_alpha(w2, &mut px, soft);
                }
                let (w2, h2) = if lower.ends_with(".sharp.png") {
                    let (w4, h4, up) = sharp_upscale(w2, h2, &px);
                    px = up;
                    (w4, h4)
                } else {
                    (w2, h2)
                };
                if let Some(v) = variant {
                    crate::recolor::apply(v, w2, h2, &mut px);
                }
                upload_big(g, w2, h2, &px);
                st.replaced.insert(tex);
                tex_w = w2;
            }
            Err(e) => println!("textures: {}: {e}", path.display()),
        }
    } else if let Some(&kind) = st.auto.get(&key) {
        // The game's own pixels as RGBA (whatever format it uploaded).
        let mut px = vec![0u8; (w * h * 4) as usize];
        gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
        gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        // Real-ESRGAN's version for the next start (made at run time, not in the .ipa).
        crate::esrgan::later(key, kind, w, h, &px);
        let (w2, h2, big) = match (half, crate::font::get()) {
            // (The game looks a letter up before it draws, so the table is there.)
            (Some(k), Some(font)) if font.chinese => {
                let traditional = crate::font::traditional();
                let big = crate::zhfont::draw(k, &font, traditional, &px);
                LETTERS.lock().unwrap()[k] = Some((tex, traditional, px));
                big
            }
            _ => auto_upscale_but(kind, w, h, &px, soft_parts(key)),
        };
        upload_big(g, w2, h2, &big);
        st.replaced.insert(tex);
        tex_w = w2;
    } else if let Some(v) = variant {
        // No bigger file: the game's own outfit, recoloured.
        let mut px = vec![0u8; (w * h * 4) as usize];
        gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
        gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        crate::recolor::apply(v, w, h, &mut px);
        upload_big(g, w, h, &px);
        st.replaced.insert(tex);
    }
    add_art(g, key, tex_w);
    if key == MARK_SHEET {
        *MARKS.lock().unwrap() = Some((tex, None));
        let lang = MARK_LANG.load(std::sync::atomic::Ordering::Relaxed);
        if lang <= 0xff {
            mark_row(lang as u8);
        }
    }
    if key == TITLE_SHEET {
        add_title_credit(g, tex_w / w, w, h);
        add_title_press(g, tex_w / w, w, h);
    }
    if Some(key) == crate::recolor::art_hash() {
        keep_art(tex);
    }
    note_sheet(key, tex);
    if let Some(k) = FONTS.iter().position(|&f| f == key) {
        FONT_TEX[k].store(tex, std::sync::atomic::Ordering::Relaxed);
    }
    if key == ICON_SHEET {
        ICON_TEX.store(tex, std::sync::atomic::Ordering::Relaxed);
    }
    if key == LOGO_SHEET {
        logo_sheet_uploaded(tex, tex_w / w);
    }
    if key == TITLE_LOGO_SHEET {
        title_logo_uploaded(tex_w / w, w, h);
    }
}

/// The main menu's logo (`ImgEyecatch`) is a small copy of the title screen's
/// logo, blurry when enlarged. The port redraws it from the title's sharp
/// logo, scaled down into the same place on its sheet (visible box onto
/// visible box), whichever of the two sheets is uploaded last.
const LOGO_SHEET: u64 = 0xd5188017d419205b;
const TITLE_LOGO_SHEET: u64 = 0xbb3d6a2652dffc9d;
/// The main menu logo's area on its sheet, and each logo's visible box (x, y,
/// w, h), in the game's texels.
const EYECATCH_AREA: [u32; 4] = [0, 0, 180, 35];
const EYECATCH_BOX: [f32; 4] = [5.0, 1.0, 168.0, 33.0];
const TITLE_LOGO_BOX: [f32; 4] = [0.0, 3.0, 403.0, 79.0];
/// The title logo's corner of its sheet kept (game texels).
const TITLE_LOGO_KEEP: (u32, u32) = (420, 100);

/// The title logo's corner of its sheet (RGBA) at the sheet's scale `k`.
struct TitleLogo {
    k: u32,
    w: u32,
    h: u32,
    px: Vec<u8>,
}

static TITLE_LOGO: Mutex<Option<TitleLogo>> = Mutex::new(None);
/// The logo sheet's GL texture and scale.
static LOGO_TEX: Mutex<Option<(u32, u32)>> = Mutex::new(None);

fn forget_logo(tex: u32) {
    let mut logo = LOGO_TEX.lock().unwrap();
    if logo.is_some_and(|(t, _)| t == tex) {
        *logo = None;
    }
}

unsafe fn logo_sheet_uploaded(tex: u32, k: u32) {
    *LOGO_TEX.lock().unwrap() = Some((tex, k));
    if let Some(logo) = TITLE_LOGO.lock().unwrap().as_ref() {
        draw_eyecatch(tex, k, logo);
    }
}

/// The title logo sheet is bound: keep its logo, and redraw the menu's.
unsafe fn title_logo_uploaded(k: u32, w: u32, h: u32) {
    let (tw, th) = (w * k, h * k);
    let mut sheet = vec![0u8; (tw * th * 4) as usize];
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
    gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, sheet.as_mut_ptr() as *mut _);
    let (cw, ch) = ((TITLE_LOGO_KEEP.0 * k).min(tw), (TITLE_LOGO_KEEP.1 * k).min(th));
    let mut px = Vec::with_capacity((cw * ch * 4) as usize);
    for y in 0..ch {
        let i = (y * tw * 4) as usize;
        px.extend_from_slice(&sheet[i..i + (cw * 4) as usize]);
    }
    let logo = TitleLogo { k, w: cw, h: ch, px };
    if let Some((tex, ke)) = *LOGO_TEX.lock().unwrap() {
        draw_eyecatch(tex, ke, &logo);
    }
    *TITLE_LOGO.lock().unwrap() = Some(logo);
}

/// The menu logo's area of texture `tex` (scale `k`), from the title logo:
/// each texel the alpha-weighted average of the title texels it covers.
unsafe fn draw_eyecatch(tex: u32, k: u32, logo: &TitleLogo) {
    let [ax, ay, aw, ah] = EYECATCH_AREA.map(|v| v * k);
    let (e, t) = (EYECATCH_BOX, TITLE_LOGO_BOX);
    let (ke, kt) = (k as f32, logo.k as f32);
    // An eyecatch coordinate (its texels) to the title's (its texels), per axis.
    let to_x = |x: f32| (t[0] + (x / ke - e[0]) * t[2] / e[2]) * kt;
    let to_y = |y: f32| (t[1] + (y / ke - e[1]) * t[3] / e[3]) * kt;
    let mut out = vec![0u8; (aw * ah * 4) as usize];
    for dy in 0..ah {
        let (y0, y1) = (to_y((ay + dy) as f32), to_y((ay + dy + 1) as f32));
        for dx in 0..aw {
            let (x0, x1) = (to_x((ax + dx) as f32), to_x((ax + dx + 1) as f32));
            let (mut wsum, mut acc) = (0.0f32, [0.0f32; 4]);
            for sy in y0.floor() as i64..y1.ceil() as i64 {
                let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
                for sx in x0.floor() as i64..x1.ceil() as i64 {
                    let wgt = wy * (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                    wsum += wgt;
                    // Outside the kept corner: transparent.
                    if sx < 0 || sy < 0 || sx >= logo.w as i64 || sy >= logo.h as i64 {
                        continue;
                    }
                    let i = ((sy as u32 * logo.w + sx as u32) * 4) as usize;
                    let a = logo.px[i + 3] as f32 * wgt;
                    for c in 0..3 {
                        acc[c] += logo.px[i + c] as f32 * a;
                    }
                    acc[3] += a;
                }
            }
            if wsum <= 0.0 || acc[3] <= 0.0 {
                continue;
            }
            let o = ((dy * aw + dx) * 4) as usize;
            for c in 0..3 {
                out[o + c] = (acc[c] / acc[3]).round().min(255.0) as u8;
            }
            out[o + 3] = (acc[3] / wsum).round().min(255.0) as u8;
        }
    }
    // Into the logo sheet, leaving the game's GL state as it was.
    let (mut bound, mut align) = (0, 0);
    gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound);
    gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut align);
    gl21::BindTexture(gl21::TEXTURE_2D, tex);
    gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, 1);
    gl21::TexSubImage2D(gl21::TEXTURE_2D, 0, ax as _, ay as _, aw as _, ah as _, gl21::RGBA, gl21::UNSIGNED_BYTE, out.as_ptr() as *const _);
    gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, align);
    gl21::BindTexture(gl21::TEXTURE_2D, bound as u32);
}

/// The game's menu font sheets (font.rs draws the port's text from them): the
/// European one, and the Chinese one's two halves.
const FONTS: [u64; 3] = [0x367663e40dd6ed64, 0x1bf4a893a5c6de2e, 0x0322a99c508b1037];
/// Their GL texture names (0: not uploaded, or deleted).
static FONT_TEX: [std::sync::atomic::AtomicU32; 3] = [const { std::sync::atomic::AtomicU32::new(0) }; 3];

/// The GL texture of one of the game's menu fonts (`FONTS`), if uploaded.
pub fn font_tex(which: usize) -> Option<u32> {
    Some(FONT_TEX[which].load(std::sync::atomic::Ordering::Relaxed)).filter(|&t| t != 0)
}

/// `which` is texture `tex`, seen by other means than its contents (font.rs).
pub fn note_font(which: usize, tex: u32) {
    FONT_TEX[which].store(tex, std::sync::atomic::Ordering::Relaxed);
}

fn forget_font(tex: u32) {
    for f in &FONT_TEX {
        let _ = f.compare_exchange(tex, 0, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The game's sheets the port's own screens draw from (matchscr.rs).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sheet {
    /// `2d_cmn_00`: windows, bars, plates.
    Windows,
    /// `2d_cmn_02_*`: "P1".."P8" (one per language).
    Labels,
    /// `2d_mychara_00`: the characters as character select shows them. The
    /// port loads its own copy (`want_faces`): the game's is only there on
    /// that screen, and is painted in the colour picked (`show_art`).
    Faces,
    /// `2d_cmn_01_*`: buttons with their words, CANCEL's (one per language).
    Plates,
    /// The OK marks (one per language).
    Marks,
    /// `2d_cmn_07_*`: "1st".. (one per language), 6th to 8th the port's.
    Ranks,
    /// The port's own: the languages' names (langpage.rs).
    Names,
    /// The match's: item pictures, HUD bars and discs, digits (quick.rs).
    Items,
    Hud,
    Digits,
    /// `2d_cmn_12`: the stages, small (profile.rs).
    Stages,
    /// `2d_howto_01`: How to Play's pictures (howto.rs; the port's copy,
    /// `want_help`: the game loads its own only in its own pages).
    Help,
}
/// Each sheet's hashes, and its size in the game's texels.
const SHEETS: [(Sheet, &[u64], (f32, f32)); 9] = [
    (
        Sheet::Plates,
        &[0xc22e2e728f17f5a5, 0xb825cf5135c62799, 0x242df2cb8849e21d, 0xeab4ee4535f804c4, 0xfb30bc48c1a3dac2, 0x17b1eb4b3abf4c22],
        (512.0, 512.0),
    ),
    (
        Sheet::Marks,
        &[0xd92861f52a538fd6, 0xefbd1e3f16d82d89, 0x20f1e612843b02ad, 0xd8a89e74785f307b, 0x618c232ad04db5cf, 0x8f9074e1d202fa25],
        (512.0, 256.0),
    ),
    (Sheet::Windows, &[0xd014cc879af25ce6], (512.0, 512.0)),
    (
        Sheet::Labels,
        &[0xb740f865892d6fd1, 0xf53edb64f66280b0, 0xe9ea5a76876c56e8, 0x04722f4ef54a6ad9, 0x0e2a3119c61aa3c6, 0x313902e66bc126a7],
        (512.0, 256.0),
    ),
    (Sheet::Ranks, &[0xc245e44fde687234, 0x9df7329aa0b7b7ec, 0xfe980daa18f1c7b9, 0xc5bee3becee88e3a, 0x6ebd742e6140b661], (512.0, 256.0)),
    (Sheet::Items, &[0xe55ddbf3ace5449c], (512.0, 512.0)),
    (Sheet::Hud, &[0x4358c4b55cc967ec], (512.0, 256.0)),
    (Sheet::Digits, &[0x320039f9377ed309], (512.0, 512.0)),
    (Sheet::Stages, &[0x30a84d8a524b5353], (128.0, 128.0)),
];
/// The GL textures holding them now, the newest last.
static LIVE: Mutex<Vec<(Sheet, u32)>> = Mutex::new(Vec::new());

fn note_sheet(key: u64, tex: u32) {
    if let Some((s, ..)) = SHEETS.iter().find(|s| s.1.contains(&key)) {
        LIVE.lock().unwrap().push((*s, tex));
    }
}

fn forget_sheet(tex: u32) {
    LIVE.lock().unwrap().retain(|l| l.1 != tex);
}

/// A sheet's GL texture and size (the game's texels), if it is there.
pub fn sheet(s: Sheet) -> Option<(u32, f32, f32)> {
    if s == Sheet::Names {
        // SAFETY: asked while drawing, the GL context current.
        return unsafe { crate::langpage::names() };
    }
    if s == Sheet::Help {
        return match *HELP.lock().unwrap() {
            Faces::Ready(tex) => Some((tex, 1024.0, 512.0)),
            _ => None,
        };
    }
    if s == Sheet::Faces {
        return match *FACES.lock().unwrap() {
            Faces::Ready(tex) => Some((tex, 512.0, 512.0)),
            _ => None,
        };
    }
    let size = SHEETS.iter().find(|e| e.0 == s)?.2;
    let live = LIVE.lock().unwrap().iter().rev().find(|l| l.0 == s).map(|l| l.1);
    let tex = match live {
        Some(tex) => tex,
        // (The game's own first, when it is there: the same picture.)
        None if s == Sheet::Windows => match *WINDOWS.lock().unwrap() {
            Faces::Ready(tex) => tex,
            _ => return None,
        },
        None => match own_copy(s) {
            Some(tex) => tex,
            None => return None,
        },
    };
    Some((tex, size.0, size.1))
}

/// The port's copy of the character select sheet.
enum Faces {
    No,
    /// Being read and enlarged, on a thread of its own.
    /// (its hash as the game's upload would have.)
    Coming(u64, std::sync::mpsc::Receiver<Option<(u32, u32, Vec<u8>)>>),
    Ready(u32),
    Failed,
}
static FACES: Mutex<Faces> = Mutex::new(Faces::No);
/// The port's copy of the windows sheet (`2d_cmn_00`): the game uploads it on
/// some screens only, not on the main menu, where "Quit game?" (pauseui.rs)
/// is drawn with it.
static WINDOWS: Mutex<Faces> = Mutex::new(Faces::No);
static HELP: Mutex<Faces> = Mutex::new(Faces::No);

/// Loads the port's copy of the character select sheet (2d_mychara_00.mct in
/// the game's Acv_Tex.bin; with the same replacement or enlarging as the
/// game's upload gets), from the main menu on; later passes upload it.
pub fn want_faces(h: &mut crate::Host) {
    want_own(h, &FACES, "2d_mychara_00.mct", "the character select sheet");
}

/// Loads the port's copy of the windows sheet (`2d_cmn_00.mct`), as
/// `want_faces` (the main menu on).
pub fn want_windows(h: &mut crate::Host) {
    want_own(h, &WINDOWS, "2d_cmn_00.mct", "the windows' sheet");
}

/// Loads How to Play's pictures, as `want_faces` (from Options on).
pub fn want_help(h: &mut crate::Host) {
    want_own(h, &HELP, "2d_howto_01.mct", "How to Play's pictures");
}

/// The port's copies of the sheets the leaderboard (the first `ON_BOARD`) and
/// the Profile draw from, for where the game's own aren't: the language they are for, and each one.
static BOARD: Mutex<(usize, [Faces; 5])> = Mutex::new((usize::MAX, [const { Faces::No }; 5]));
const ON_BOARD: usize = 3;
const BOARD_SHEETS: [(Sheet, [&str; 5], &str); 5] = [
    (Sheet::Ranks, ["2d_cmn_07_en.mct", "2d_cmn_07_fr.mct", "2d_cmn_07_sp.mct", "2d_cmn_07_ch1.mct", "2d_cmn_07_ch2.mct"], "the places' sheet"),
    (Sheet::Labels, ["2d_cmn_02_en.mct", "2d_cmn_02_fr.mct", "2d_cmn_02_sp.mct", "2d_cmn_02_ch1.mct", "2d_cmn_02_ch2.mct"], "the labels' sheet"),
    (Sheet::Hud, ["2d_cmn_14.mct"; 5], "the HUD's sheet"),
    (Sheet::Items, ["2d_ico_itm.mct"; 5], "the items' sheet"),
    (Sheet::Stages, ["2d_cmn_12.mct"; 5], "the stages' sheet"),
];

fn own_copy(s: Sheet) -> Option<u32> {
    let k = BOARD_SHEETS.iter().position(|b| b.0 == s)?;
    match BOARD.lock().unwrap().1[k] {
        Faces::Ready(tex) => Some(tex),
        _ => None,
    }
}

/// Loads those of them (as `want_faces`) that the game hasn't up now.
pub fn want_board(h: &mut crate::Host) {
    want_sheets(h, ON_BOARD);
}

/// ... for the Profile: all of them.
pub fn want_profile(h: &mut crate::Host) {
    want_sheets(h, BOARD_SHEETS.len());
}

fn want_sheets(h: &mut crate::Host, n: usize) {
    let lang = crate::lang::index();
    let mut b = BOARD.lock().unwrap();
    if b.0 != lang {
        for f in b.1.iter_mut() {
            if let Faces::Ready(tex) = std::mem::replace(f, Faces::No) {
                // SAFETY: the game's thread; the context is made current first.
                if let Some(g) = h.gfx.as_mut() {
                    let _g = g.gl();
                    unsafe { gl21::DeleteTextures(1, &tex) };
                }
            }
        }
        b.0 = lang;
    }
    for (f, (s, files, what)) in b.1.iter_mut().zip(BOARD_SHEETS).take(n) {
        let coming = matches!(f, Faces::Coming(..));
        let there = LIVE.lock().unwrap().iter().any(|l| l.0 == s);
        if coming || matches!(f, Faces::No) && !there {
            want_in(h, f, files[lang], what);
        }
    }
}

/// A sheet of the game's, read from Acv_Tex.bin by the port (`file`), loaded
/// into `own` over the next passes.
fn want_own(h: &mut crate::Host, own: &Mutex<Faces>, file: &str, what: &str) {
    want_in(h, &mut own.lock().unwrap(), file, what);
}

fn want_in(h: &mut crate::Host, f: &mut Faces, file: &str, what: &str) {
    match &*f {
        Faces::No => {
            let Some(d) = h.fs.bundle_file("Acv_Tex.bin") else {
                println!("textures: no Acv_Tex.bin for {what}");
                *f = Faces::Failed;
                return;
            };
            let Some((fmt, w, ht, data)) = crate::mcts::flat_file(&d, file) else {
                println!("textures: no {file} in Acv_Tex.bin");
                *f = Faces::Failed;
                return;
            };
            let key = hash(fmt, w, ht, data);
            let data = data.to_vec();
            let (file, kind) = {
                let st = STATE.lock().unwrap();
                st.as_ref().map_or((None, None), |st| (st.load.get(&key).cloned(), st.auto.get(&key).copied()))
            };
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let has_file = file.is_some();
                let made = file.and_then(|p| std::fs::read(p).ok()).and_then(|b| png_read(&b).ok()).unwrap_or_else(|| {
                    let px = crate::mcts::decode(fmt, w, ht, &data);
                    // (As on_upload: a folder set up before this one was listed.)
                    if let Some(k) = kind.filter(|_| !has_file) {
                        crate::esrgan::later(key, k, w, ht, &px);
                    }
                    kind.map_or((w, ht, px.clone()), |k| auto_upscale(k, w, ht, &px))
                });
                let _ = tx.send(Some(made));
            });
            *f = Faces::Coming(key, rx);
        }
        Faces::Coming(key, rx) => {
            let key = *key;
            let got = match rx.try_recv() {
                Ok(m) => m,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => None,
            };
            let (Some((w, ht, px)), Some(g)) = (got, h.gfx.as_mut()) else {
                println!("textures: {what} couldn't be read");
                *f = Faces::Failed;
                return;
            };
            let mut g = g.gl();
            // SAFETY: the game's thread, its GL context made current above.
            unsafe {
                let (mut bound, mut align, mut tex) = (0, 0, 0);
                gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound);
                gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut align);
                gl21::GenTextures(1, &mut tex);
                gl21::BindTexture(gl21::TEXTURE_2D, tex);
                upload_big(&mut *g, w, ht, &px);
                add_art(&mut *g, key, w);
                gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, align);
                gl21::BindTexture(gl21::TEXTURE_2D, bound as u32);
                println!("textures: {what} (the port's copy), {w} x {ht}");
                *f = Faces::Ready(tex);
            }
        }
        _ => {}
    }
}

/// The game's action icon sheet (512 x 512, 64-texel round icons: the HUD's
/// event button pictures, the menus' "?" at 192,0...), up in menus and
/// matches alike.
const ICON_SHEET: u64 = 0x10cd8e16b58af475;
/// Its GL texture name (0: not uploaded, or deleted).
static ICON_TEX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The GL texture of the game's action icon sheet, if uploaded.
pub fn icon_tex() -> Option<u32> {
    Some(ICON_TEX.load(std::sync::atomic::Ordering::Relaxed)).filter(|&t| t != 0)
}

/// The character select sheet as uploaded (after any enlarging): the port
/// paints the character on show in its colour (colorui.rs, recolor.rs).
struct Art {
    tex: u32,
    w: u32,
    h: u32,
    original: Vec<u8>,
    /// What it shows now: (character, colour), or None for the original.
    shown: Option<(usize, usize)>,
}

static ART: Mutex<Option<Art>> = Mutex::new(None);

/// Keeps the bound texture's pixels as the sheet's original.
unsafe fn keep_art(tex: u32) {
    let (mut w, mut h) = (0, 0);
    gl21::GetTexLevelParameteriv(gl21::TEXTURE_2D, 0, gl21::TEXTURE_WIDTH, &mut w);
    gl21::GetTexLevelParameteriv(gl21::TEXTURE_2D, 0, gl21::TEXTURE_HEIGHT, &mut h);
    if w <= 0 || h <= 0 {
        return;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
    gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
    *ART.lock().unwrap() = Some(Art { tex, w: w as u32, h: h as u32, original: px, shown: None });
}

/// GL name `tex` gets other contents (or is deleted): it isn't the sheet now.
fn forget_art(tex: u32) {
    let mut a = ART.lock().unwrap();
    if a.as_ref().is_some_and(|a| a.tex == tex) {
        *a = None;
    }
}

/// Shows character `ch` in colour `colour` on the character select sheet
/// (None: the sheet as the game made it). Does nothing if it already does.
///
/// # Safety
/// The GL context is current.
pub unsafe fn show_art(want: Option<(usize, usize)>) {
    let mut guard = ART.lock().unwrap();
    let Some(a) = guard.as_mut() else { return };
    if a.shown == want {
        return;
    }
    let t = std::time::Instant::now();
    let mut px = a.original.clone();
    if let Some((ch, colour)) = want {
        crate::recolor::apply_art(ch, colour, a.w, a.h, &mut px);
    }
    a.shown = want;
    // Into the sheet's texture, leaving the game's GL state as it was.
    let (mut bound, mut align) = (0, 0);
    gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound);
    gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut align);
    gl21::BindTexture(gl21::TEXTURE_2D, a.tex);
    gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, 1);
    gl21::TexSubImage2D(gl21::TEXTURE_2D, 0, 0, 0, a.w as _, a.h as _, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_ptr() as *const _);
    gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, align);
    gl21::BindTexture(gl21::TEXTURE_2D, bound as u32);
    if let Some((ch, colour)) = want {
        println!("colors: character select picture {ch} in {} ({} ms)", crate::recolor::names()[colour], t.elapsed().as_millis());
    }
}

/// Uploads an enlarged image (RGBA8) to the bound texture with mipmaps, filtered
/// trilinear. A 4x image is usually drawn smaller than its own size (at 1080p
/// one game texel is about 2 screen pixels, so 4 of its texels share 2), and
/// mipmaps keep that from skipping texels and shimmering.
unsafe fn upload_big(g: &mut dyn GLES, w: u32, h: u32, px: &[u8]) {
    gl21::TexParameteri(gl21::TEXTURE_2D, gl21::GENERATE_MIPMAP, gl21::TRUE as _);
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, 1);
    g.TexImage2D(gles11::TEXTURE_2D, 0, gles11::RGBA as _, w as _, h as _, 0, gles11::RGBA, gles11::UNSIGNED_BYTE, px.as_ptr() as *const _);
    gl21::TexParameteri(gl21::TEXTURE_2D, gl21::TEXTURE_MIN_FILTER, gl21::LINEAR_MIPMAP_LINEAR as _);
    gl21::TexParameteri(gl21::TEXTURE_2D, gl21::TEXTURE_MAG_FILTER, gl21::LINEAR as _);
}

/// The halves of the Chinese font the port drew: GL name, whether with the
/// Traditional forms, and the game's pixels.
static LETTERS: Mutex<[Option<(u32, bool, Vec<u8>)>; 2]> = Mutex::new([None, None]);

/// From one Chinese language to the other the game keeps its font (it is the
/// same one): the letters written differently in the two are drawn again.
/// On the game's thread, with its GL context current.
pub fn letters_for(font: &crate::font::Font, traditional: bool) {
    for (k, half) in LETTERS.lock().unwrap().iter_mut().enumerate() {
        let Some((tex, drawn, px)) = half else { continue };
        if *drawn == traditional || font_tex(k + 1) != Some(*tex) {
            continue;
        }
        *drawn = traditional;
        let (w, h, big) = crate::zhfont::draw(k, font, traditional, px);
        // SAFETY: as above; the texture has this size since `on_upload`.
        unsafe {
            let mut bound = 0;
            gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound);
            gl21::BindTexture(gl21::TEXTURE_2D, *tex);
            // (Its smaller copies are made anew by GL: GENERATE_MIPMAP.)
            gl21::TexSubImage2D(gl21::TEXTURE_2D, 0, 0, 0, w as _, h as _, gl21::RGBA, gl21::UNSIGNED_BYTE, big.as_ptr() as *const _);
            gl21::BindTexture(gl21::TEXTURE_2D, bound as u32);
        }
    }
}

/// The title screen's sheet (logos and the "(c) CAPCOM 2011" line).
const TITLE_SHEET: u64 = 0x1f7cd367695d3dc5;
/// Where the game's copyright line is on it, and where the port puts the
/// longer line (an empty band of the sheet), in the game's texels.
pub const COPYRIGHT_SRC: [u32; 4] = [12, 378, 120, 15];
pub const TITLE_LINE_AT: (u32, u32) = (8, 456);
/// The text added after it (tools/make-title-credit.ps1), 4x the game's size.
const CREDIT_PNG: &[u8] = include_bytes!("../assets/title_credit.png");
/// Width of the new line in game points, once it is on the sheet.
static TITLE_LINE_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn title_line_w() -> u32 {
    TITLE_LINE_W.load(std::sync::atomic::Ordering::Relaxed)
}

/// Builds "(c) CAPCOM 2011 . Recomp by albertoha94" in the empty band of the
/// title sheet: the game's own copyright pixels, then the credit text, at the
/// texture's scale `k` (1, or 4 with a replacement). lyt.rs points the
/// copyright part at it.
unsafe fn add_title_credit(g: &mut dyn GLES, k: u32, w: u32, h: u32) {
    let Ok((cw4, ch4, credit)) = png_read(CREDIT_PNG) else { return };
    let (tw, th) = (w * k, h * k);
    let mut sheet = vec![0u8; (tw * th * 4) as usize];
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
    gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, sheet.as_mut_ptr() as *mut _);
    let [sx, sy, sw, sh] = COPYRIGHT_SRC.map(|v| v * k);
    let (cw, chh, credit) = shrink_4x(&credit, cw4, ch4, k);
    let chh = chh.min(sh);
    let line_w = sw + cw;
    let mut line = vec![0u8; (line_w * sh * 4) as usize];
    for y in 0..sh {
        let src = (((sy + y) * tw + sx) * 4) as usize;
        let dst = (y * line_w * 4) as usize;
        line[dst..dst + (sw * 4) as usize].copy_from_slice(&sheet[src..src + (sw * 4) as usize]);
    }
    for y in 0..chh {
        let (src, dst) = ((y * cw * 4) as usize, ((y * line_w + sw) * 4) as usize);
        line[dst..dst + (cw * 4) as usize].copy_from_slice(&credit[src..src + (cw * 4) as usize]);
    }
    let (ax, ay) = (TITLE_LINE_AT.0 * k, TITLE_LINE_AT.1 * k);
    if ax + line_w > tw || ay + sh > th {
        return;
    }
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, 1);
    g.TexSubImage2D(gles11::TEXTURE_2D, 0, ax as _, ay as _, line_w as _, sh as _, gles11::RGBA, gles11::UNSIGNED_BYTE, line.as_ptr() as *const _);
    TITLE_LINE_W.store(line_w / k, std::sync::atomic::Ordering::Relaxed);
}

/// A port-made picture (4x the game's size) at the sheet's scale `k` (1, 2
/// or 4): as made, else box-filtered down. Returns (w, h, RGBA).
fn shrink_4x(px: &[u8], w4: u32, h4: u32, k: u32) -> (u32, u32, Vec<u8>) {
    let f = 4 / k.clamp(1, 4);
    let (w, h) = (w4 / f, h4 / f);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 4];
            for yy in 0..f {
                for xx in 0..f {
                    let i = (((y * f + yy) * w4 + x * f + xx) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += px[i + c] as u32;
                    }
                }
            }
            let i = ((y * w + x) * 4) as usize;
            for c in 0..4 {
                out[i + c] = (acc[c] / (f * f)) as u8;
            }
        }
    }
    (w, h, out)
}

/// The match score list's labels ("P1".."P4": a grid of 17-point tiles from
/// (34, 15), the n-th tile for player n + 1). With 8 players the port draws
/// "P5".."P8" into the next 4 tiles (empty on the sheet): P1's "P" and the
/// digit from the sheet's top row (9-point cells at y 0, the same font).
/// The same sheet in each language (`REVS_LANG` 0-1 English, 2 French, 3
/// Spanish, 4-5 Chinese), the same places: "P1", "J1" (a letter, then the
/// digit) or "1人" (the digit, then the sign).
const SCORE_LABELS: u64 = 0xb740f865892d6fd1;
const LABEL_SHEETS: [(u64, LabelStyle); 5] = [
    (SCORE_LABELS, LabelStyle::LetterDigit),
    (0xe9ea5a76876c56e8, LabelStyle::LetterDigit),
    (0x04722f4ef54a6ad9, LabelStyle::LetterDigit),
    (0x0e2a3119c61aa3c6, LabelStyle::DigitSign),
    (0x313902e66bc126a7, LabelStyle::DigitSign),
];
#[derive(Clone, Copy, PartialEq)]
enum LabelStyle {
    LetterDigit,
    DigitSign,
}
fn label_style(key: u64) -> Option<LabelStyle> {
    LABEL_SHEETS.iter().find(|s| s.0 == key).map(|s| s.1)
}
const LABEL_TILE: (u32, u32, u32) = (34, 15, 17);
/// Where in a tile the digit goes (x, y; "P1": left of it the letter;
/// "1人": the sign right of its cell), and the top row's digit cells (w, h).
const LABEL_DIGIT_AT: (u32, u32) = (6, 2);
const LABEL_DIGIT_FIRST_AT: (u32, u32) = (0, 2);
const DIGIT_CELL: (u32, u32) = (9, 15);

/// In a new label tile, where pixel `x` comes from, with the digit's cell
/// at `dx` (`cw` wide): P1's tile (the letter, or the sign), the digit, or
/// nothing.
fn label_part(style: LabelStyle, x: u32, dx: u32, cw: u32) -> Option<bool> {
    let digit = x >= dx && x - dx < cw;
    match style {
        LabelStyle::LetterDigit if x < dx => Some(false),
        LabelStyle::DigitSign if x >= dx + cw => Some(false),
        _ => digit.then_some(true),
    }
}

unsafe fn add_score_labels(g: &mut dyn GLES, k: u32, w: u32, h: u32, style: LabelStyle) {
    let (tw, th) = (w * k, h * k);
    let mut sheet = vec![0u8; (tw * th * 4) as usize];
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
    gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, sheet.as_mut_ptr() as *mut _);
    let (x0, y0, t) = (LABEL_TILE.0 * k, LABEL_TILE.1 * k, LABEL_TILE.2 * k);
    let at = if style == LabelStyle::DigitSign { LABEL_DIGIT_FIRST_AT } else { LABEL_DIGIT_AT };
    let (dx, dy) = (at.0 * k, at.1 * k);
    let (cw, chh) = (DIGIT_CELL.0 * k, DIGIT_CELL.1 * k);
    let px = |x: u32, y: u32| (((y * tw) + x) * 4) as usize;
    // Tiles 4..7, side by side.
    let (bw, bh) = (4 * t, t);
    if x0 + 8 * t > tw || y0 + t > th {
        return;
    }
    let mut out = vec![0u8; (bw * bh * 4) as usize];
    for n in 0..4u32 {
        for y in 0..t {
            for x in 0..t {
                let o = ((y * bw + n * t + x) * 4) as usize;
                // The "P" (or "人") from P1's tile; the digit from the top row.
                let src = match label_part(style, x, dx, cw) {
                    Some(false) => Some(px(x0 + x, y0 + y)),
                    Some(true) if y >= dy && y - dy < chh => Some(px((n + 5) * cw + x - dx, y - dy)),
                    _ => None,
                };
                if let Some(i) = src {
                    out[o..o + 4].copy_from_slice(&sheet[i..i + 4]);
                }
            }
        }
    }
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, 1);
    g.TexSubImage2D(gles11::TEXTURE_2D, 0, (x0 + 4 * t) as _, y0 as _, bw as _, bh as _, gles11::RGBA, gles11::UNSIGNED_BYTE, out.as_ptr() as *const _);
}

/// The Total Results rows' "P1".."P4" (23 x 20 tiles from (213, 50) on the
/// same sheet, the digit's cell 11 points in and 3 down). With 8 players
/// "P5".."P8" go in an empty strip below (rows8.rs points the rows
/// there): P1's "P" and the top row's digit, a little lighter (these
/// labels' strokes are thinner).
const RESULT_TILE: (u32, u32, u32, u32) = (213, 50, 23, 20);
pub const RESULT_LABELS_AT: (u32, u32) = (213, 100);
const RESULT_DIGIT_AT: (u32, u32) = (11, 3);
const RESULT_DIGIT_FIRST_AT: (u32, u32) = (1, 3);

unsafe fn add_result_labels(g: &mut dyn GLES, k: u32, w: u32, h: u32, style: LabelStyle) {
    let (tw, th) = (w * k, h * k);
    let mut sheet = vec![0u8; (tw * th * 4) as usize];
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
    gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, sheet.as_mut_ptr() as *mut _);
    let (x0, y0, tw1, th1) = (RESULT_TILE.0 * k, RESULT_TILE.1 * k, RESULT_TILE.2 * k, RESULT_TILE.3 * k);
    let at = if style == LabelStyle::DigitSign { RESULT_DIGIT_FIRST_AT } else { RESULT_DIGIT_AT };
    let (dx, dy) = (at.0 * k, at.1 * k);
    let (cw, chh) = (DIGIT_CELL.0 * k, DIGIT_CELL.1 * k);
    let (ax, ay) = (RESULT_LABELS_AT.0 * k, RESULT_LABELS_AT.1 * k);
    let (bw, bh) = (4 * tw1, th1);
    if ax + bw > tw || ay + bh > th || x0 + tw1 > tw {
        return;
    }
    let px = |x: u32, y: u32| (((y * tw) + x) * 4) as usize;
    let mut out = vec![0u8; (bw * bh * 4) as usize];
    for n in 0..4u32 {
        for y in 0..th1 {
            for x in 0..tw1 {
                let o = ((y * bw + n * tw1 + x) * 4) as usize;
                match label_part(style, x, dx, cw) {
                    Some(false) => {
                        let i = px(x0 + x, y0 + y);
                        out[o..o + 4].copy_from_slice(&sheet[i..i + 4]);
                    }
                    Some(true) if y >= dy && y - dy < chh => {
                        let i = px((n + 5) * cw + x - dx, y - dy);
                        out[o..o + 4].copy_from_slice(&sheet[i..i + 4]);
                        out[o + 3] = (out[o + 3] as u32 * 7 / 8) as u8;
                    }
                    _ => {}
                }
            }
        }
    }
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, 1);
    g.TexSubImage2D(gles11::TEXTURE_2D, 0, ax as _, ay as _, bw as _, bh as _, gles11::RGBA, gles11::UNSIGNED_BYTE, out.as_ptr() as *const _);
}

/// The marks over the characters ("1P".."4P": 32-point tiles, a row per
/// language style: 0 "1P", 1 "P1", 2-3 "J1", 4-5 "1人"; rows 6-7 empty).
/// With 8 players the port puts the language's "5P".."8P" in row 6 when the
/// first mark of players 5-8 is made (eight.rs `SET_MARKER`, which knows the
/// language): the sheet's own letter from one of its tiles, and the digits
/// from tools/make-marker-digits.ps1 (16 x 32 cells, 4x).
const MARK_SHEET: u64 = 0x849d8dce29b58110;
const MARK_DIGITS: &[u8] = include_bytes!("../assets/marker_5_8.png");
pub const MARK_ROW: u32 = 6;
/// The sheet's GL name, and the language its row 6 was made for.
static MARKS: Mutex<Option<(u32, Option<u8>)>> = Mutex::new(None);
/// The language of the last mark of players 5-8 (u32::MAX: none yet).
static MARK_LANG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// A mark of players 5-8 is made, in language `lang`: row 6 gets its
/// style now, or when the sheet is uploaded.
///
/// # Safety
/// On the game's thread, with its GL context current.
pub unsafe fn mark_language(lang: u8) {
    MARK_LANG.store(lang as u32, std::sync::atomic::Ordering::Relaxed);
    mark_row(lang);
}

/// Per language row: the tile whose letter is used, the column where letter
/// and digit meet, whether the digit is left of it, and where the digit's
/// cell goes (all in points).
fn mark_style(lang: u8) -> (u32, u32, bool, i32) {
    match lang {
        0 => (3, 17, true, 1),
        1 => (3, 16, false, 14),
        2 | 3 => (3, 13, false, 12),
        _ => (1, 15, true, 0),
    }
}

/// Row 6 of the marks' sheet holds "5P".."8P" (in language `lang`'s style):
/// made now if needed. False if the sheet isn't loaded.
unsafe fn mark_row(lang: u8) -> bool {
    let mut m = MARKS.lock().unwrap();
    let Some((tex, done)) = m.as_mut() else { return false };
    if *done == Some(lang) {
        return true;
    }
    if gl21::IsTexture(*tex) == 0 {
        return false;
    }
    let (mut bound, mut pack, mut unpack) = (0, 0, 0);
    gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound);
    gl21::GetIntegerv(gl21::PACK_ALIGNMENT, &mut pack);
    gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut unpack);
    gl21::BindTexture(gl21::TEXTURE_2D, *tex);
    let (mut tw, mut th) = (0, 0);
    gl21::GetTexLevelParameteriv(gl21::TEXTURE_2D, 0, gl21::TEXTURE_WIDTH, &mut tw);
    gl21::GetTexLevelParameteriv(gl21::TEXTURE_2D, 0, gl21::TEXTURE_HEIGHT, &mut th);
    let k = (tw / 128).max(1) as u32;
    let ok = tw as u32 == 128 * k && th as u32 == 256 * k;
    let digits = png_read(MARK_DIGITS).ok().filter(|_| ok);
    if let Some((w4, h4, dpx)) = digits {
        let (dw, _, dpx) = shrink_4x(&dpx, w4, h4, k);
        let (tw, t) = (tw as u32, 32 * k);
        let mut sheet = vec![0u8; (tw * th as u32 * 4) as usize];
        gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
        gl21::GetTexImage(gl21::TEXTURE_2D, 0, gl21::RGBA, gl21::UNSIGNED_BYTE, sheet.as_mut_ptr() as *mut _);
        let (tile, split, left, cell_x) = mark_style(lang.min(5));
        let (split, cell_x, cw) = (split * k, cell_x * k as i32, 16 * k);
        let row = lang.min(5) as u32;
        let mut out = vec![0u8; (4 * t * t * 4) as usize];
        for n in 0..4u32 {
            for y in 0..t {
                for x in 0..t {
                    let o = ((y * 4 * t + n * t + x) * 4) as usize;
                    let digit_side = (x < split) == left;
                    if !digit_side {
                        let i = (((row * t + y) * tw + tile * t + x) * 4) as usize;
                        out[o..o + 4].copy_from_slice(&sheet[i..i + 4]);
                        continue;
                    }
                    let cx = x as i32 - cell_x;
                    if (0..cw as i32).contains(&cx) {
                        let i = ((y * dw + n * cw + cx as u32) * 4) as usize;
                        out[o..o + 4].copy_from_slice(&dpx[i..i + 4]);
                    }
                }
            }
        }
        gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, 1);
        gl21::TexSubImage2D(gl21::TEXTURE_2D, 0, 0, (MARK_ROW * t) as _, (4 * t) as _, t as _, gl21::RGBA, gl21::UNSIGNED_BYTE, out.as_ptr() as *const _);
        *done = Some(lang);
    }
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, pack);
    gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, unpack);
    gl21::BindTexture(gl21::TEXTURE_2D, bound as u32);
    done.is_some() && *done == Some(lang)
}

/// The match results' rank pictures ("1st".."5th", 46 x 26 from (260, 174)):
/// with 8 players the port's 6th-8th (4x) go in the empty strip under them.
/// One sheet per language (2d_cmn_07_<lang>), same layout: English "6th"..
/// (tools/make-rank-art.ps1), French "6e", Spanish "6º", Chinese "第6名"
/// (simplified and traditional; tools/make-rank-art-lang.ps1 -Lang fr|es|zh).
const RANK_SHEETS: [(u64, &[u8]); 5] = [
    (0xc245e44fde687234, include_bytes!("../assets/rank_6_8.png")),
    (0x9df7329aa0b7b7ec, include_bytes!("../assets/rank_6_8_fr.png")),
    (0xfe980daa18f1c7b9, include_bytes!("../assets/rank_6_8_es.png")),
    (0xc5bee3becee88e3a, include_bytes!("../assets/rank_6_8_zh.png")),
    (0x6ebd742e6140b661, include_bytes!("../assets/rank_6_8_zh.png")),
];
pub const RANKS_AT: (u32, u32) = (260, 200);

/// What the port adds to the bound sheet `key`, `tex_w` wide now, for players
/// 5-8: their labels and places. (Both sheets are 512 x 256.)
unsafe fn add_art(g: &mut dyn GLES, key: u64, tex_w: u32) {
    let (w, h) = (512, 256);
    if !crate::eight::layout() {
        return;
    }
    if let Some(style) = label_style(key) {
        add_score_labels(g, tex_w / w, w, h, style);
        add_result_labels(g, tex_w / w, w, h, style);
    }
    if let Some(png) = rank_png(key) {
        add_ranks(g, tex_w / w, w, h, png);
    }
}

fn rank_png(key: u64) -> Option<&'static [u8]> {
    RANK_SHEETS.iter().find(|s| s.0 == key).map(|s| s.1)
}

unsafe fn add_ranks(g: &mut dyn GLES, k: u32, w: u32, h: u32, png: &[u8]) {
    let Ok((w4, h4, px)) = png_read(png) else { return };
    let (rw, rh, px) = shrink_4x(&px, w4, h4, k);
    let (ax, ay) = (RANKS_AT.0 * k, RANKS_AT.1 * k);
    if ax + rw > w * k || ay + rh > h * k {
        return;
    }
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, 1);
    g.TexSubImage2D(gles11::TEXTURE_2D, 0, ax as _, ay as _, rw as _, rh as _, gles11::RGBA, gles11::UNSIGNED_BYTE, px.as_ptr() as *const _);
}

/// "Press any key" (tools/make-title-press.ps1, 4x; a picture per language, as
/// `lang::Word`), for the title screen's "Tap": put in another empty area of
/// the title sheet, under the copyright line; lyt.rs points the "Tap" part at it.
const PRESS_PNG: [&[u8]; 5] = [
    include_bytes!("../assets/title_press.png"),
    include_bytes!("../assets/title_press_fr.png"),
    include_bytes!("../assets/title_press_es.png"),
    include_bytes!("../assets/title_press_zh_hans.png"),
    include_bytes!("../assets/title_press_zh_hant.png"),
];
/// The area it goes in (game points): every picture is centred in it, so one
/// covers the one of the language before.
const PRESS_AREA: (u32, u32) = (254, 48);
/// The title sheet: its GL name, its scale, and the language on it.
static PRESS_ON: Mutex<Option<(u32, u32, usize)>> = Mutex::new(None);
pub const PRESS_AT: (u32, u32) = (2, 398);
/// Its size in game points, once it is on the sheet.
static PRESS_SIZE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// (w, h) of "Press any key" on the title sheet, if it is there.
pub fn press_size() -> Option<(u32, u32)> {
    let v = PRESS_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    (v != 0).then(|| (v >> 16, v & 0xffff))
}

unsafe fn add_title_press(g: &mut dyn GLES, k: u32, w: u32, h: u32) {
    let language = crate::lang::index();
    let Some((pw, ph, px)) = press_picture(language, k) else { return };
    let (ax, ay) = (PRESS_AT.0 * k, PRESS_AT.1 * k);
    if ax + pw > w * k || ay + ph > h * k {
        return;
    }
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, 1);
    g.TexSubImage2D(gles11::TEXTURE_2D, 0, ax as _, ay as _, pw as _, ph as _, gles11::RGBA, gles11::UNSIGNED_BYTE, px.as_ptr() as *const _);
    PRESS_SIZE.store((pw / k) << 16 | (ph / k), std::sync::atomic::Ordering::Relaxed);
    let mut tex = 0;
    gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut tex);
    *PRESS_ON.lock().unwrap() = Some((tex as u32, k, language));
}

/// The picture for `language` in the middle of its area, at scale `k`.
fn press_picture(language: usize, k: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (w4, h4, px) = png_read(PRESS_PNG[language]).ok()?;
    let (w, h, px) = shrink_4x(&px, w4, h4, k);
    let (aw, ah) = (PRESS_AREA.0 * k, PRESS_AREA.1 * k);
    if w > aw || h > ah {
        return None;
    }
    let (x, y) = ((aw - w) / 2, (ah - h) / 2);
    let mut out = vec![0u8; (aw * ah * 4) as usize];
    for (row, line) in px.chunks_exact(4 * w as usize).enumerate() {
        let at = 4 * ((y as usize + row) * aw as usize + x as usize);
        out[at..at + line.len()].copy_from_slice(line);
    }
    Some((aw, ah, out))
}

/// Before the title screen is drawn (lyt.rs): the sheet comes before the game
/// has loaded its texts, and the language may change later.
/// On the game's thread, with its GL context current.
pub fn press_language() {
    let language = crate::lang::index();
    let mut on = PRESS_ON.lock().unwrap();
    let Some((tex, k, shown)) = on.as_mut().filter(|o| o.2 != language) else { return };
    *shown = language;
    let Some((w, h, px)) = press_picture(language, *k) else { return };
    // SAFETY: as above; the sheet has that area since `add_title_press`.
    unsafe {
        let (mut bound, mut align) = (0, 0);
        gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound);
        gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut align);
        gl21::BindTexture(gl21::TEXTURE_2D, *tex);
        gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, 1);
        gl21::TexSubImage2D(gl21::TEXTURE_2D, 0, (PRESS_AT.0 * *k) as _, (PRESS_AT.1 * *k) as _, w as _, h as _, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_ptr() as *const _);
        gl21::PixelStorei(gl21::UNPACK_ALIGNMENT, align);
        gl21::BindTexture(gl21::TEXTURE_2D, bound as u32);
    }
}

/// glDeleteTextures: the GL names are free for other textures (the game reuses
/// them, for 3D models too); they must not keep the enlarged images' filtering,
/// which needs mipmaps those textures don't have (they would draw white).
pub fn on_delete(names: &[u32]) {
    let mut marks = MARKS.lock().unwrap();
    if marks.is_some_and(|(t, _)| names.contains(&t)) {
        *marks = None;
    }
    drop(marks);
    for &n in names {
        PRESS_ON.lock().unwrap().take_if(|o| o.0 == n);
        forget_art(n);
        forget_logo(n);
        forget_sheet(n);
        forget_font(n);
    }
    if let Some(st) = STATE.lock().unwrap().as_mut() {
        for n in names {
            st.replaced.remove(n);
        }
    }
}

/// glTexParameter: replaced textures keep trilinear minification and LINEAR
/// magnification, whatever the game asks for.
pub fn filter(pname: u32, value: f32) -> f32 {
    if tex_log() {
        let mut tex = 0;
        unsafe { gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut tex) };
        println!("texlog param tex={tex} pname={pname:#x} value={value}");
    }
    if pname != gles11::TEXTURE_MIN_FILTER && pname != gles11::TEXTURE_MAG_FILTER {
        return value;
    }
    let st = STATE.lock().unwrap();
    let Some(st) = st.as_ref() else { return value };
    if st.replaced.is_empty() {
        return value;
    }
    let mut tex = 0;
    unsafe { gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut tex) };
    if st.replaced.contains(&(tex as u32)) {
        if pname == gles11::TEXTURE_MIN_FILTER { gles11::LINEAR_MIPMAP_LINEAR as f32 } else { gles11::LINEAR as f32 }
    } else {
        value
    }
}

/// How the port enlarges one of the game's 2D images by itself (no files
/// needed): the kinds of tools/textures.txt, which also lists the images.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Buttons, panels, HUD art: edge-aware, then a firm sharpen.
    Ui,
    /// Pictures and icons: edge-aware, a light sharpen.
    Photo,
    /// Text sheets: edge-aware, then crisp glyph edges.
    Font,
    /// Tiny pictures: bicubic and a mild sharpen.
    Sharp,
    /// The Chinese font: drawn from the port's own letters (zhfont.rs).
    Letters,
}

/// tools/textures.txt: texture hash -> kind. Hashes only (no game content).
pub fn builtin_list() -> HashMap<u64, Kind> {
    include_str!("../../textures.txt")
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let mut it = l.split_whitespace();
            let h = u64::from_str_radix(it.next()?, 16).ok()?;
            let k = match it.next()? {
                "ui" => Kind::Ui,
                "photo" => Kind::Photo,
                "font" => Kind::Font,
                "sharp" => Kind::Sharp,
                "letters" => Kind::Letters,
                _ => return None,
            };
            Some((h, k))
        })
        .collect()
}

/// The built-in enlargement: 4x, RGBA8 in and out.
pub fn auto_upscale(kind: Kind, w: u32, h: u32, px: &[u8]) -> (u32, u32, Vec<u8>) {
    auto_upscale_but(kind, w, h, px, &[])
}

/// The same, with a text sheet's `soft_parts`.
fn auto_upscale_but(kind: Kind, w: u32, h: u32, px: &[u8], soft: &[[u32; 4]]) -> (u32, u32, Vec<u8>) {
    if kind == Kind::Sharp {
        return sharp_upscale(w, h, px);
    }
    let (w4, h4) = (4 * w as usize, 4 * h as usize);
    let mut big = edge_upscale(w as usize, h as usize, px, 4);
    match kind {
        Kind::Ui | Kind::Font | Kind::Letters => sharpen(w4, h4, &mut big, 0.7),
        Kind::Photo => sharpen(w4, h4, &mut big, 0.35),
        _ => {}
    }
    let mut out = unpremultiply(&big);
    if matches!(kind, Kind::Font | Kind::Letters) {
        // Softer than sharpen_alpha (made for the AI's thicker strokes): the
        // game's thin glyphs are only partly opaque, and a high cut-off would
        // eat holes into them.
        for (i, p) in out.chunks_mut(4).enumerate() {
            if within(soft, (i % w4) as u32, (i / w4) as u32) {
                continue;
            }
            let t = ((p[3] as f32 / 255.0 - 0.2) / 0.35).clamp(0.0, 1.0);
            p[3] = (255.0 * t * t * (3.0 - 2.0 * t)).round() as u8;
        }
    }
    (w4 as u32, h4 as u32, out)
}

/// FSR 1's polynomial stand-in for Lanczos-2, as a function of distance
/// squared (0 at 2 texels and beyond).
fn lanczos2_sq(d2: f32) -> f32 {
    if d2 >= 4.0 {
        return 0.0;
    }
    let a = 2.0 / 5.0 * d2 - 1.0;
    let b = 0.25 * d2 - 1.0;
    (25.0 / 16.0 * a * a - (25.0 / 16.0 - 1.0)) * b * b
}

/// Edge-aware enlargement by `k` (the idea of AMD FSR 1's EASU, written for
/// still images): each output pixel is a Lanczos-2 blend of the 4 x 4 texels
/// around it, with the kernel stretched along the local edge (found from the
/// structure tensor of a luma + alpha signal) and narrowed across it, so edges
/// stay sharp and smooth instead of stair-stepped or blurred. The result is
/// held within the 2 x 2 nearest texels (no halos). Works on premultiplied
/// colour, so transparent edges get no fringe; returns premultiplied 0..1.
fn edge_upscale(w: usize, h: usize, px: &[u8], k: usize) -> Vec<[f32; 4]> {
    let src: Vec<[f32; 4]> = px
        .chunks(4)
        .map(|p| {
            let a = p[3] as f32 / 255.0;
            [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
        })
        .collect();
    let at = |x: isize, y: isize| y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize;
    let luma: Vec<f32> = src.iter().map(|p| 0.5 * (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) + 0.5 * p[3]).collect();
    let tensor: Vec<[f32; 3]> = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            let gx = 0.5 * (luma[at(x + 1, y)] - luma[at(x - 1, y)]);
            let gy = 0.5 * (luma[at(x, y + 1)] - luma[at(x, y - 1)]);
            [gx * gx, gy * gy, gx * gy]
        })
        .collect();
    let (ow, oh) = (w * k, h * k);
    let mut out = vec![[0f32; 4]; ow * oh];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    let rows_per = oh.div_ceil(threads).max(1);
    let (src, tensor) = (&src, &tensor);
    std::thread::scope(|s| {
        for (ci, chunk) in out.chunks_mut(rows_per * ow).enumerate() {
            s.spawn(move || {
                for (ry, row) in chunk.chunks_mut(ow).enumerate() {
                    let fy = ((ci * rows_per + ry) as f32 + 0.5) / k as f32 - 0.5;
                    let yi = fy.floor() as isize;
                    let ty = fy - yi as f32;
                    for (ox, o) in row.iter_mut().enumerate() {
                        let fx = (ox as f32 + 0.5) / k as f32 - 0.5;
                        let xi = fx.floor() as isize;
                        let tx = fx - xi as f32;
                        // Edge direction and strength here: the bilinear mix of
                        // the 4 nearest texels' structure tensors.
                        let mut t = [0f32; 3];
                        for (dx, dy, wt) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                            let q = tensor[at(xi + dx, yi + dy)];
                            for c in 0..3 {
                                t[c] += q[c] * wt;
                            }
                        }
                        let (a, b, c) = (t[0], t[1], t[2]);
                        let disc = ((a - b) * (a - b) + 4.0 * c * c).sqrt();
                        let (l1, l2) = (0.5 * (a + b + disc), 0.5 * (a + b - disc));
                        let (mut gx, mut gy) = if c.abs() > 1e-12 { (l1 - b, c) } else if a >= b { (1.0, 0.0) } else { (0.0, 1.0) };
                        let n = (gx * gx + gy * gy).sqrt().max(1e-12);
                        gx /= n;
                        gy /= n;
                        let coherence = if l1 + l2 > 1e-10 { (l1 - l2) / (l1 + l2) } else { 0.0 };
                        let e = ((l1.sqrt() - 0.01) / 0.07).clamp(0.0, 1.0);
                        let strength = coherence * e * e * (3.0 - 2.0 * e);
                        let along = 1.0 + 1.5 * strength;
                        let across = 1.0 + 0.5 * strength;
                        let (mut acc, mut wsum) = ([0f32; 4], 0f32);
                        let (mut lo, mut hi) = ([f32::MAX; 4], [f32::MIN; 4]);
                        for j in -1..=2isize {
                            for i in -1..=2isize {
                                let (dx, dy) = ((xi + i) as f32 - fx, (yi + j) as f32 - fy);
                                let u = (dx * gx + dy * gy) * across;
                                let v = (dy * gx - dx * gy) / along;
                                let wt = lanczos2_sq(u * u + v * v);
                                let p = src[at(xi + i, yi + j)];
                                for c in 0..4 {
                                    acc[c] += p[c] * wt;
                                }
                                wsum += wt;
                                if (0..=1).contains(&i) && (0..=1).contains(&j) {
                                    for c in 0..4 {
                                        lo[c] = lo[c].min(p[c]);
                                        hi[c] = hi[c].max(p[c]);
                                    }
                                }
                            }
                        }
                        let inv = if wsum.abs() > 1e-6 { 1.0 / wsum } else { 0.0 };
                        for c in 0..4 {
                            o[c] = (acc[c] * inv).clamp(lo[c], hi[c]);
                        }
                        // Premultiplied: colour never above alpha.
                        for c in 0..3 {
                            o[c] = o[c].min(o[3]);
                        }
                    }
                }
            });
        }
    });
    out
}

/// Unsharp mask (5 x 5 box) held within each pixel's 3 x 3 neighbourhood, so it
/// firms up edges without halos. Premultiplied colour and alpha alike.
fn sharpen(w: usize, h: usize, px: &mut [[f32; 4]], amount: f32) {
    let pass = |src: &[[f32; 4]], horiz: bool, r: usize, op: Op| line_pass(w, h, src, horiz, r, op);
    let blur = pass(&pass(px, true, 2, Op::Mean), false, 2, Op::Mean);
    let lo = pass(&pass(px, true, 1, Op::Min), false, 1, Op::Min);
    let hi = pass(&pass(px, true, 1, Op::Max), false, 1, Op::Max);
    for i in 0..px.len() {
        for c in 0..4 {
            px[i][c] = (px[i][c] + amount * (px[i][c] - blur[i][c])).clamp(lo[i][c], hi[i][c]);
        }
        for c in 0..3 {
            px[i][c] = px[i][c].min(px[i][3]);
        }
    }
}

#[derive(Clone, Copy)]
enum Op {
    Mean,
    Min,
    Max,
}

/// One direction of a separable box filter (mean, min or max over 2r + 1
/// pixels, edges clamped), rows split across threads.
fn line_pass(w: usize, h: usize, src: &[[f32; 4]], horiz: bool, r: usize, op: Op) -> Vec<[f32; 4]> {
    let mut out = vec![[0f32; 4]; src.len()];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    let rows_per = h.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (ci, chunk) in out.chunks_mut(rows_per * w).enumerate() {
            s.spawn(move || {
                for (ry, row) in chunk.chunks_mut(w).enumerate() {
                    let y = ci * rows_per + ry;
                    for (x, o) in row.iter_mut().enumerate() {
                        let mut acc = match op {
                            Op::Mean => [0.0; 4],
                            Op::Min => [f32::MAX; 4],
                            Op::Max => [f32::MIN; 4],
                        };
                        for d in 0..=2 * r {
                            let p = if horiz { src[y * w + (x + d).saturating_sub(r).min(w - 1)] } else { src[(y + d).saturating_sub(r).min(h - 1) * w + x] };
                            for c in 0..4 {
                                acc[c] = match op {
                                    Op::Mean => acc[c] + p[c],
                                    Op::Min => acc[c].min(p[c]),
                                    Op::Max => acc[c].max(p[c]),
                                };
                            }
                        }
                        if let Op::Mean = op {
                            for v in &mut acc {
                                *v /= (2 * r + 1) as f32;
                            }
                        }
                        *o = acc;
                    }
                }
            });
        }
    });
    out
}

/// Premultiplied 0..1 -> straight RGBA8.
fn unpremultiply(px: &[[f32; 4]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(px.len() * 4);
    for p in px {
        let a = p[3].clamp(0.0, 1.0);
        let inv = if a > 1.0 / 512.0 { 1.0 / a } else { 0.0 };
        for c in 0..3 {
            out.push((p[c] * inv * 255.0).round().clamp(0.0, 255.0) as u8);
        }
        out.push((a * 255.0).round() as u8);
    }
    out
}

/// Small pictures (`*.sharp.png`, the original image): 4x bicubic, then a
/// mild unsharp mask (5 x 5 box, amount 0.8). On faces only 40 pixels wide
/// this looks more natural than the AI upscalers, which invent detail.
fn sharp_upscale(w: u32, h: u32, px: &[u8]) -> (u32, u32, Vec<u8>) {
    let (w, h) = (w as i32, h as i32);
    let (w4, h4) = (4 * w, 4 * h);
    let at = |x: i32, y: i32, c: usize| px[(4 * (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize) + c] as f32;
    let cub = |t: f32| {
        let (t, a) = (t.abs(), -0.5f32);
        if t < 1.0 { (a + 2.0) * t * t * t - (a + 3.0) * t * t + 1.0 } else if t < 2.0 { a * t * t * t - 5.0 * a * t * t + 8.0 * a * t - 4.0 * a } else { 0.0 }
    };
    let mut big = vec![0f32; (w4 * h4 * 4) as usize];
    for y in 0..h4 {
        let fy = (y as f32 + 0.5) / 4.0 - 0.5;
        let yi = fy.floor() as i32;
        for x in 0..w4 {
            let fx = (x as f32 + 0.5) / 4.0 - 0.5;
            let xi = fx.floor() as i32;
            let mut c = [0f32; 4];
            for j in -1..3 {
                let wy = cub(fy - (yi + j) as f32);
                for i in -1..3 {
                    let wt = cub(fx - (xi + i) as f32) * wy;
                    for k in 0..4 {
                        c[k] += at(xi + i, yi + j, k) * wt;
                    }
                }
            }
            big[(4 * (y * w4 + x)) as usize..][..4].copy_from_slice(&c);
        }
    }
    // Box blur (separable, radius 2) of the colour, for the unsharp mask.
    let blur_pass = |src: &[f32], horiz: bool| {
        let mut out = vec![0f32; src.len()];
        for y in 0..h4 {
            for x in 0..w4 {
                let mut s = [0f32; 3];
                for d in -2..=2 {
                    let (xx, yy) = if horiz { ((x + d).clamp(0, w4 - 1), y) } else { (x, (y + d).clamp(0, h4 - 1)) };
                    let i = (4 * (yy * w4 + xx)) as usize;
                    for k in 0..3 {
                        s[k] += src[i + k];
                    }
                }
                let i = (4 * (y * w4 + x)) as usize;
                for k in 0..3 {
                    out[i + k] = s[k] / 5.0;
                }
            }
        }
        out
    };
    let blur = blur_pass(&blur_pass(&big, true), false);
    let out = (0..big.len())
        .map(|i| {
            let v = if i % 4 == 3 { big[i] } else { big[i] + 0.8 * (big[i] - blur[i]) };
            v.round().clamp(0.0, 255.0) as u8
        })
        .collect();
    (w4 as u32, h4 as u32, out)
}

/// Parts of a text sheet whose alpha is left as it is (x, y, w, h, the game's
/// texels): the label sheets' "New record" and "Lose" have a glow that the step
/// below makes as solid as the letters in it, and the faint "00'00"00" vanishes.
/// (The English sheet has always had the step everywhere, and still has.)
fn soft_parts(key: u64) -> &'static [[u32; 4]] {
    if key != SCORE_LABELS && label_style(key).is_some() {
        &[[0, 76, 200, 26], [345, 56, 125, 36]]
    } else {
        &[]
    }
}

/// Whether a pixel of the 4x image is in one of `parts`.
fn within(parts: &[[u32; 4]], x: u32, y: u32) -> bool {
    parts.iter().any(|&[px, py, w, h]| (4 * px..4 * (px + w)).contains(&x) && (4 * py..4 * (py + h)).contains(&y))
}

/// Text sheets (`*.font.png`): an upscaled glyph has soft, wide edges; a
/// smooth step on alpha (0.35..0.65) makes them crisp at the same weight.
fn sharpen_alpha(w: u32, px: &mut [u8], soft: &[[u32; 4]]) {
    for (i, p) in px.chunks_mut(4).enumerate() {
        if within(soft, i as u32 % w, i as u32 / w) {
            continue;
        }
        let t = ((p[3] as f32 / 255.0 - 0.35) / 0.3).clamp(0.0, 1.0);
        p[3] = (255.0 * t * t * (3.0 - 2.0 * t)).round() as u8;
    }
}

/// Gives fully transparent pixels the colour of their visible neighbours
/// (alpha stays 0, so the image looks the same). An upscaler works on colour
/// and alpha apart: leftover colour under transparent pixels would otherwise
/// bleed into the edges of glyphs and buttons as a coloured fringe.
pub(crate) fn bleed(w: usize, h: usize, px: &mut [u8]) {
    let mut known: Vec<bool> = px.chunks(4).map(|p| p[3] != 0).collect();
    for _ in 0..8 {
        let mut next = known.clone();
        let mut changed = false;
        for y in 0..h {
            for x in 0..w {
                if known[y * w + x] {
                    continue;
                }
                let (mut sum, mut n) = ([0u32; 3], 0);
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 || !known[ny as usize * w + nx as usize] {
                        continue;
                    }
                    let k = 4 * (ny as usize * w + nx as usize);
                    for c in 0..3 {
                        sum[c] += px[k + c] as u32;
                    }
                    n += 1;
                }
                if n > 0 {
                    for c in 0..3 {
                        px[4 * (y * w + x) + c] = (sum[c] / n) as u8;
                    }
                    next[y * w + x] = true;
                    changed = true;
                }
            }
        }
        known = next;
        if !changed {
            break;
        }
    }
}

/// RGBA8 -> PNG (no filtering, zlib from flate2).
pub(crate) fn png_write(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut raw = Vec::with_capacity(rgba.len() + h as usize);
    for row in rgba.chunks(w as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&raw).unwrap();
    let idat = z.finish().unwrap();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |t: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut c = crc32fast::Hasher::new();
        c.update(t);
        c.update(d);
        out.extend_from_slice(t);
        out.extend_from_slice(d);
        out.extend_from_slice(&c.finalize().to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &idat);
    chunk(b"IEND", &[]);
    out
}

/// The enlarged files of these images, for those that have one.
pub fn enlarged(keys: impl Iterator<Item = u64>) -> Vec<(u64, PathBuf)> {
    let st = STATE.lock().unwrap();
    let Some(st) = st.as_ref() else { return Vec::new() };
    keys.filter_map(|k| Some((k, st.load.get(&k)?.clone()))).collect()
}

/// Undoes a PNG row's filter in place. `above`: the row over it, finished
/// (empty: the first one, as if all 0). RGBA rows take whole pixels at once.
fn unfilter(f: u8, bpp: usize, above: &[u8], row: &mut [u8]) {
    let first = above.is_empty();
    // Four bytes at once, each on its own: sum, and mean rounded down.
    let add = |a: u32, b: u32| ((a & 0x7f7f_7f7f) + (b & 0x7f7f_7f7f)) ^ ((a ^ b) & 0x8080_8080);
    let mean = |a: u32, b: u32| (a & b) + (((a ^ b) & 0xfefe_fefe) >> 1);
    let get = |p: &[u8]| u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
    match (f, bpp) {
        (0, _) => {}
        (2, _) => row.iter_mut().zip(above).for_each(|(v, u)| *v = v.wrapping_add(*u)),
        (1, 4) => {
            let mut a = 0;
            for p in row.chunks_exact_mut(4) {
                a = add(get(p), a);
                p.copy_from_slice(&a.to_le_bytes());
            }
        }
        (3, 4) if !first => {
            let mut a = 0;
            for (p, u) in row.chunks_exact_mut(4).zip(above.chunks_exact(4)) {
                a = add(get(p), mean(a, get(u)));
                p.copy_from_slice(&a.to_le_bytes());
            }
        }
        _ => {
            for x in 0..row.len() {
                let a = if x >= bpp { row[x - bpp] as i32 } else { 0 };
                let u = if first { 0 } else { above[x] as i32 };
                let c = if x >= bpp && !first { above[x - bpp] as i32 } else { 0 };
                let pred = match f {
                    1 => a,
                    3 => (a + u) / 2,
                    4 => {
                        let p = a + u - c;
                        let (pa, pb, pc) = ((p - a).abs(), (p - u).abs(), (p - c).abs());
                        if pa <= pb && pa <= pc { a } else if pb <= pc { u } else { c }
                    }
                    _ => 0,
                };
                row[x] = row[x].wrapping_add(pred as u8);
            }
        }
    }
}

/// PNG (8-bit RGB or RGBA, not interlaced) -> (w, h, RGBA8).
pub(crate) fn png_read(b: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    use std::io::Read;
    if b.get(..8) != Some(b"\x89PNG\r\n\x1a\n") {
        return Err("not a PNG".into());
    }
    let (mut i, mut idat, mut hdr) = (8, Vec::new(), None);
    while i + 8 <= b.len() {
        let n = u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        let t = &b[i + 4..i + 8];
        let d = b.get(i + 8..i + 8 + n).ok_or("cut short")?;
        match t {
            b"IHDR" => hdr = Some((u32::from_be_bytes(d[0..4].try_into().unwrap()), u32::from_be_bytes(d[4..8].try_into().unwrap()), d[8], d[9], d[12])),
            b"IDAT" => idat.extend_from_slice(d),
            _ => {}
        }
        i += 12 + n;
    }
    let (w, h, depth, ct, lace) = hdr.ok_or("no IHDR")?;
    let bpp = match (depth, ct, lace) {
        (8, 2, 0) => 3,
        (8, 6, 0) => 4,
        _ => return Err(format!("unsupported PNG (depth {depth}, colour type {ct}, interlace {lace})")),
    };
    // Row by row, each unfiltered where it lands (a stage's image is 64 MB).
    let s = w as usize * bpp;
    let mut z = flate2::bufread::ZlibDecoder::new(&idat[..]);
    let mut px = vec![0u8; s * h as usize];
    let mut above = &mut [][..];
    for row in px.chunks_exact_mut(s.max(1)) {
        let mut f = [0u8];
        z.read_exact(&mut f).and_then(|_| z.read_exact(row)).map_err(|e| format!("image data: {e}"))?;
        unfilter(f[0], bpp, above, row);
        above = row;
    }
    if bpp == 3 {
        px = px.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    }
    Ok((w, h, px))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sharp_upscale_size_and_flat() {
        // A flat colour stays flat (no ringing) and the size is 4x.
        let px: Vec<u8> = std::iter::repeat([90u8, 120, 200, 255]).take(6 * 5).flatten().collect();
        let (w, h, up) = super::sharp_upscale(6, 5, &px);
        assert_eq!((w, h, up.len()), (24, 20, 24 * 20 * 4));
        assert!(up.chunks(4).all(|p| p == [90, 120, 200, 255]));
    }

    #[test]
    fn auto_upscale_flat_and_list() {
        // A flat colour stays flat, size is 4x, and the list parses.
        let px: Vec<u8> = std::iter::repeat([200u8, 40, 10, 128]).take(7 * 3).flatten().collect();
        for kind in [super::Kind::Ui, super::Kind::Photo] {
            let (w, h, up) = super::auto_upscale(kind, 7, 3, &px);
            assert_eq!((w, h, up.len()), (28, 12, 28 * 12 * 4));
            assert!(up.chunks(4).all(|p| p[3] == 128 && (p[0] as i32 - 200).abs() <= 1 && (p[1] as i32 - 40).abs() <= 1 && (p[2] as i32 - 10).abs() <= 1), "{kind:?}");
        }
        assert_eq!(super::builtin_list().len(), 43);
    }

    /// Side-by-side sheets of the busiest part of each listed image: the
    /// original (enlarged blocky), the built-in result, the Real-ESRGAN file.
    /// Reads the user's own dumps; writes to a folder of theirs:
    ///   REVS_PREVIEW_DUMP=build/textures/dump REVS_PREVIEW_LOAD=build/textures/load
    ///   REVS_PREVIEW_OUT=<folder> cargo test -p revs-run --release -- --ignored upscale_preview
    #[test]
    #[ignore]
    fn upscale_preview() {
        let var = |k: &str| std::path::PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
        let (dump, load, out) = (var("REVS_PREVIEW_DUMP"), var("REVS_PREVIEW_LOAD"), var("REVS_PREVIEW_OUT"));
        std::fs::create_dir_all(&out).unwrap();
        let find = |dir: &std::path::Path, h: u64| {
            std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("{h:016x}")))
        };
        let mut list: Vec<_> = super::builtin_list().into_iter().collect();
        list.sort_by_key(|e| e.0);
        for (h, kind) in list {
            let Some(src) = find(&dump, h) else { continue };
            let (w, hh, px) = super::png_read(&std::fs::read(&src).unwrap()).unwrap();
            let t = std::time::Instant::now();
            let (_, _, auto) = super::auto_upscale(kind, w, hh, &px);
            let ms = t.elapsed().as_millis();
            let ai = find(&load, h).map(|p| {
                let name = p.to_string_lossy().to_ascii_lowercase();
                let (w2, h2, mut q) = super::png_read(&std::fs::read(&p).unwrap()).unwrap();
                if name.ends_with(".font.png") {
                    super::sharpen_alpha(w2, &mut q, super::soft_parts(h));
                }
                if name.ends_with(".sharp.png") { super::sharp_upscale(w2, h2, &q).2 } else { q }
            });
            // Busiest 40 x 28 window of the original (alpha-weighted edges).
            let (cw, ch) = (40u32.min(w), 28u32.min(hh));
            let lum = |x: u32, y: u32| {
                let p = &px[(4 * (y * w + x)) as usize..][..4];
                (p[0] as i32 + 2 * p[1] as i32 + p[2] as i32) * p[3] as i32 / 1020 + p[3] as i32
            };
            let (mut best, mut bx, mut by) = (-1i64, 0, 0);
            for y0 in (0..=hh - ch).step_by(4) {
                for x0 in (0..=w - cw).step_by(4) {
                    let mut e = 0i64;
                    for y in y0..y0 + ch - 1 {
                        for x in x0..x0 + cw - 1 {
                            e += ((lum(x, y) - lum(x + 1, y)).abs() + (lum(x, y) - lum(x, y + 1)).abs()) as i64;
                        }
                    }
                    if e > best {
                        (best, bx, by) = (e, x0, y0);
                    }
                }
            }
            // Panels: each crop at 4x, shown at 2x more (blocky) for viewing.
            let (pw, ph, gap) = (cw * 8, ch * 8, 8u32);
            let panels: Vec<Option<&Vec<u8>>> = vec![None, Some(&auto), ai.as_ref()];
            let sw = 3 * pw + 2 * gap;
            let mut sheet = vec![255u8; (sw * ph * 4) as usize];
            for (n, img) in panels.iter().enumerate() {
                if n == 2 && img.is_none() {
                    continue;
                }
                for y in 0..ph {
                    for x in 0..pw {
                        let (bxx, byy) = (4 * bx + x / 2, 4 * by + y / 2);
                        let p = match img {
                            Some(im) => &im[(4 * (byy * 4 * w + bxx)) as usize..][..4],
                            None => &px[(4 * ((byy / 4) * w + bxx / 4)) as usize..][..4],
                        };
                        let checker = if ((x / 16) + (y / 16)) % 2 == 0 { 70.0 } else { 110.0 };
                        let a = p[3] as f32 / 255.0;
                        let i = (4 * (y * sw + n as u32 * (pw + gap) + x)) as usize;
                        for c in 0..3 {
                            sheet[i + c] = (p[c] as f32 * a + checker * (1.0 - a)).round() as u8;
                        }
                        sheet[i + 3] = 255;
                    }
                }
            }
            std::fs::write(out.join(format!("{h:016x}_{kind:?}.png")), super::png_write(sw, ph, &sheet)).unwrap();
            println!("{h:016x} {kind:?} {w}x{hh}: {ms} ms");
        }
    }

    #[test]
    fn every_language_like_english() {
        let list = super::builtin_list();
        let mut groups: Vec<Vec<u64>> = super::SHEETS.iter().filter(|s| s.1.len() == 6).map(|s| s.1.to_vec()).collect();
        assert_eq!(groups.len(), 3);
        // (The second of each is the Japanese one, which no language here uses.)
        for g in &mut groups {
            g.remove(1);
        }
        groups.push(super::RANK_SHEETS.iter().map(|r| r.0).collect());
        groups.push(vec![0x6db1dad46511154f, 0x6e0bc79cde6fa52a, 0x9ba7ce58bef537a1, 0xc3c1f0c4ff1e4d47, 0xa0a14b2bd618c23c]);
        for g in groups {
            assert_eq!(g.len(), 5);
            assert!(g.iter().all(|h| list.contains_key(h) && list[h] == list[&g[0]]), "{g:016x?}");
        }
    }

    #[test]
    fn glow_kept_in_the_new_label_sheets() {
        assert!(super::soft_parts(0xb740f865892d6fd1).is_empty());
        let soft = super::soft_parts(0xe9ea5a76876c56e8);
        let px = || [255u8, 255, 255, 60].repeat(8);
        // The first eight pixels aren't in a part: too faint for a letter.
        let mut a = px();
        super::sharpen_alpha(2048, &mut a, soft);
        assert!(a.chunks(4).all(|p| p[3] == 0));
        let (mut b, all) = (px(), [[0, 0, 512, 256]]);
        super::sharpen_alpha(2048, &mut b, &all);
        assert_eq!(b, px());
        assert!(super::within(soft, 4 * 100, 4 * 90) && !super::within(soft, 4 * 100, 4 * 60));
    }

    #[test]
    fn pictures_in_the_load_folder() {
        let dir = std::env::temp_dir().join(format!("revs-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["00000000000000ab_64x64.png", "00000000000000ac_my own.PNG", "00000000000000ad_64x64.font.part.png", "00000000000000ae.txt", "readme.png"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let mut got: Vec<u64> = super::files(&dir).into_iter().map(|f| f.0).collect();
        got.sort();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(got, [0xab, 0xac]);
    }

    #[test]
    fn png_round_trip() {
        let px: Vec<u8> = (0..4 * 5 * 3).map(|i| (i * 37 % 256) as u8).collect();
        let (w, h, back) = super::png_read(&super::png_write(5, 3, &px)).unwrap();
        assert_eq!((w, h), (5, 3));
        assert_eq!(back, px);
    }

    /// Every row filter, with 3 and 4 bytes a pixel, against its definition.
    #[test]
    fn png_filters() {
        for bpp in [3usize, 4] {
            let n = 7 * bpp;
            let rows: Vec<Vec<u8>> = (0..11).map(|y| (0..n).map(|x| (x * x * 31 + y * 97 + x * y * 13) as u8).collect()).collect();
            for f in 0..5u8 {
                for y in 0..rows.len() {
                    let none = vec![0u8; n];
                    let (row, up) = (&rows[y], if y > 0 { &rows[y - 1] } else { &none });
                    let left = |r: &Vec<u8>, x: usize| if x >= bpp { r[x - bpp] as i32 } else { 0 };
                    let mut got: Vec<u8> = (0..n)
                        .map(|x| {
                            let (a, b, c) = (left(row, x), up[x] as i32, left(up, x));
                            let near = |v: i32| (a + b - c - v).abs();
                            let pred = match f {
                                0 => 0,
                                1 => a,
                                2 => b,
                                3 => (a + b) / 2,
                                _ if near(a) <= near(b) && near(a) <= near(c) => a,
                                _ if near(b) <= near(c) => b,
                                _ => c,
                            };
                            row[x].wrapping_sub(pred as u8)
                        })
                        .collect();
                    super::unfilter(f, bpp, if y > 0 { up } else { &[] }, &mut got);
                    assert_eq!(&got, row, "filter {f}, {bpp} bytes, row {y}");
                }
            }
        }
    }

    #[test]
    fn rank_art_every_language() {
        // Each rank sheet's 6th-8th: three 46 x 26 tiles at 4x, filling the
        // empty strip (260, 200)-(398, 226) of the 512 x 256 sheet.
        for (key, png) in super::RANK_SHEETS {
            let (w, h, px) = super::png_read(png).unwrap();
            assert_eq!((w, h), (3 * 46 * 4, 26 * 4), "{key:016x}");
            assert!(px.chunks(4).any(|p| p[3] > 0), "{key:016x}");
            assert_eq!(super::rank_png(key), Some(png));
        }
        assert!(super::RANKS_AT.0 + 3 * 46 <= 512 && super::RANKS_AT.1 + 26 <= 256);
    }
}
