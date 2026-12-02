//! The game's icon, from the player's own .ipa: `iTunesArtwork` (a 512 x 512
//! JPEG at the top of the .ipa; the app's own icons are 57 and 114 px).
//!
//! revs-run sets it as the window's icon at run time (every build), and its
//! build script embeds it in developer builds' exe (Windows: an .ico in a .res
//! the linker takes). The release exe holds nothing of the game, so it keeps
//! the default icon.

use std::io::Read;
use std::path::Path;

/// The artwork's file name, at the top of the .ipa (or of an unpacked folder).
const ARTWORK: &str = "iTunesArtwork";

/// An RGBA picture (rows top to bottom).
pub struct Picture {
    pub size: u32,
    pub rgba: Vec<u8>,
}

/// The .ipa's artwork as a square RGBA picture.
pub fn artwork(ipa: &Path) -> Result<Picture, String> {
    let jpeg = if ipa.is_dir() {
        std::fs::read(ipa.join(ARTWORK)).map_err(|e| format!("{ARTWORK}: {e}"))?
    } else {
        let f = std::fs::File::open(ipa).map_err(|e| format!("{}: {e}", ipa.display()))?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        let mut entry = zip.by_name(ARTWORK).map_err(|e| format!("{ARTWORK}: {e}"))?;
        let mut data = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut data).map_err(|e| e.to_string())?;
        data
    };
    let mut d = jpeg_decoder::Decoder::new(&jpeg[..]);
    let px = d.decode().map_err(|e| format!("{ARTWORK}: {e}"))?;
    let info = d.info().ok_or("no picture")?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba: Vec<u8> = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|&l| [l, l, l, 255]).collect(),
        f => return Err(format!("{ARTWORK}: pixels as {f:?}")),
    };
    // (Square: the middle of a picture that isn't.)
    let size = w.min(h);
    let (x0, y0) = ((w - size) / 2, (h - size) / 2);
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        let row = ((y0 + y) * w + x0) * 4;
        out.extend_from_slice(&rgba[row..row + size * 4]);
    }
    Ok(Picture { size: size as u32, rgba: out })
}

impl Picture {
    /// The picture at `size` x `size`: each pixel the average of the ones it
    /// covers (partly covered ones by how much).
    pub fn scaled(&self, size: u32) -> Picture {
        let (n, s) = (self.size as f64, size as f64);
        let k = n / s;
        // Source pixels a destination span covers, with their weights.
        let spans: Vec<Vec<(usize, f64)>> = (0..size)
            .map(|d| {
                let (a, b) = (d as f64 * k, (d as f64 + 1.0) * k);
                (a.floor() as usize..(b.ceil() as usize).min(self.size as usize))
                    .map(|i| (i, (b.min(i as f64 + 1.0) - a.max(i as f64)).max(0.0)))
                    .filter(|&(_, w)| w > 0.0)
                    .collect()
            })
            .collect();
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for ys in &spans {
            for xs in &spans {
                let mut sum = [0f64; 4];
                let mut total = 0.0;
                for &(y, wy) in ys {
                    for &(x, wx) in xs {
                        let p = (y * self.size as usize + x) * 4;
                        for (c, v) in sum.iter_mut().enumerate() {
                            *v += self.rgba[p + c] as f64 * wx * wy;
                        }
                        total += wx * wy;
                    }
                }
                rgba.extend(sum.map(|v| (v / total).round().clamp(0.0, 255.0) as u8));
            }
        }
        Picture { size, rgba }
    }

    /// As an icon image in a .ico / .res: a 32-bit DIB (bottom-up BGRA, twice
    /// the height for the AND mask, which stays clear: the alpha decides).
    fn dib(&self) -> Vec<u8> {
        let n = self.size;
        let mask_row = n.div_ceil(32) * 4;
        let mut out = Vec::new();
        for v in [40u32, n, 2 * n] {
            out.extend(v.to_le_bytes());
        }
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        for v in [0u32, n * n * 4 + mask_row * n, 0, 0, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let p = ((y * n + x) * 4) as usize;
                out.extend([self.rgba[p + 2], self.rgba[p + 1], self.rgba[p], self.rgba[p + 3]]);
            }
        }
        out.extend(std::iter::repeat(0).take((mask_row * n) as usize));
        out
    }
}

/// The sizes an exe's icon comes in.
pub const ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// A Windows resource file (.res) with `pic` as the exe's icon: one
/// RT_ICON per size and the RT_GROUP_ICON 1 that lists them. MSVC's linker
/// takes the .res as an input.
pub fn res_file(pic: &Picture) -> Vec<u8> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    // One resource: its header (ordinal type and name) and its data, padded.
    fn entry(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(32u32.to_le_bytes());
        for v in [0xffffu16, kind, 0xffff, id] {
            out.extend(v.to_le_bytes());
        }
        out.extend(0u32.to_le_bytes());
        out.extend(flags.to_le_bytes());
        out.extend(if kind == 0 { 0u16 } else { 0x0409u16 }.to_le_bytes());
        out.extend(0u64.to_le_bytes());
        out.extend_from_slice(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    let mut out = Vec::new();
    entry(&mut out, 0, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend((ICON_SIZES.len() as u16).to_le_bytes());
    for (i, &size) in ICON_SIZES.iter().enumerate() {
        let dib = pic.scaled(size).dib();
        let id = i as u16 + 1;
        entry(&mut out, RT_ICON, id, 0x1010, &dib);
        let side = if size >= 256 { 0 } else { size as u8 };
        group.extend([side, side, 0, 0]);
        group.extend(1u16.to_le_bytes());
        group.extend(32u16.to_le_bytes());
        group.extend((dib.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    entry(&mut out, RT_GROUP_ICON, 1, 0x1030, &group);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_averages() {
        let pic = Picture { size: 4, rgba: (0..16).flat_map(|i| [if i % 2 == 0 { 0 } else { 200 }, 10, 20, 255]).collect() };
        let small = pic.scaled(2);
        assert_eq!(small.rgba[..4], [100, 10, 20, 255]);
        assert_eq!(pic.scaled(3).rgba.len(), 36);
    }

    #[test]
    fn res_lists_every_size() {
        let pic = Picture { size: 8, rgba: vec![128; 256] };
        let res = res_file(&pic);
        // The empty first entry, then the icons and the group.
        assert_eq!(&res[..8], &[0, 0, 0, 0, 32, 0, 0, 0]);
        let group_count = res.windows(6).any(|w| w == [0, 0, 1, 0, ICON_SIZES.len() as u8, 0]);
        assert!(group_count);
        assert_eq!(res.len() % 4, 0);
    }
}
