//! Character models (`NAME.mcms`, e.g. `ch_chris`): read, and written back
//! with another shape. Nothing here holds game data: it is read from the
//! user's own .ipa when asked (character.rs).
//!
//! The format is Mascot Capsule eruption's `MCM_` (HI Corp), read by the
//! game's `mceLoader.c` (`__readModelData`). Every field is little-endian and
//! packed (no alignment):
//!
//! ```text
//! .mcms           u32 count, (count + 1) x u32 offsets, then MCM_ blocks
//! MCM_            "MCM_" u32 u8 u8[3], then for each of the 12 classes in
//!                 CLASSES: u16 count, count x object
//! object          u32 size (with this header), u32, u32 id, u32 user; body
//! VertexBuffer    u8 lzw, u32, 8 x (u16 count, u8 type, u8 comps),
//!                 f32 uv scale, f32[3] uv offset, f32[4],
//!                 then each used slot's array: slot 0 positions (f32 x 3),
//!                 slot 5 texture coordinates (i16 x 2: v * scale + offset)
//! IndexBuffer     u8 lzw, u32, u8 type (4 = triangle list), u8, i16 (0),
//!                 i16 segments, i16 count, u32 material id, u32,
//!                 segments x i16 (lengths), count x u16 vertex indices
//! BoneDeformer    u8 lzw, u32, i16 positions, u16 slots, slots x u16 node,
//!                 per position: u8 n, u8 copies, f32 weight[n], u8 slot[n]
//! TransformTree   u32, u16 nodes, per node: i16 parent, f32[3] x axis,
//!                 f32[3] y axis, f32[3] z axis, f32[3] translation,
//!                 f32[3] scale, u8, f32[3] + f32[3] angle limits, f32 damping
//! ```
//!
//! Vertices and positions differ: a position is stored once (with its skin
//! weights) and used by `copies` vertices in a row, the ones split by a
//! texture seam. Vertex k's position is the one whose run holds k.
//!
//! The mesh is not always stored where the skeleton stands: this game's
//! characters are bound with the hips at the origin (their positions sit the
//! hips' rest height below the skeleton), RE4's Leon at the skeleton's own
//! place (`bind_offset`).

const CLASSES: [&str; 12] = [
    "Appearance",
    "VertexBuffer",
    "IndexBuffer",
    "Light",
    "Camera",
    "GeometricShape",
    "Bone",
    "TransformTree",
    "BoneDeformer",
    "MorphDeformer",
    "NodeDeformer",
    "Figure",
];

/// Reads packed little-endian fields; every read is bounds-checked.
struct Rd<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Rd<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        let b = self.d.get(self.p..self.p + n).ok_or_else(|| format!("read past the end at {:#x}", self.p))?;
        self.p += n;
        Ok(b)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    fn i16(&mut self) -> Result<i16, String> {
        Ok(self.u16()? as i16)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn f32s<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut v = [0.0; N];
        for x in &mut v {
            *x = self.f32()?;
        }
        Ok(v)
    }
}

/// One object: its class, where its body starts and ends, its id.
struct Obj {
    class: &'static str,
    body: usize,
    end: usize,
    id: u32,
}

pub struct Node {
    pub parent: i16,
    /// x axis, y axis, z axis, translation (a glTF column-major 4x3).
    pub m: [f32; 12],
    pub scale: [f32; 3],
}

pub struct Part {
    pub material: u32,
    pub indices: Vec<u16>,
    /// The material's drawing state as stored (`BLEND` of its Appearance):
    /// alpha test and its limit, blend factors, the drawing order.
    pub state: [u8; BLEND.end - BLEND.start],
}

/// Where in an Appearance's body the drawing state sits. The same bytes are
/// in every opaque part of this game and RE4 (13 00 01 00 01 ..), and others
/// in the see-through ones (hair, eyelashes).
const BLEND: std::ops::Range<usize> = 0x14..0x1c;
/// The number of the texture an Appearance uses (the `MCT_` file has the
/// same one at `TEX_ID`).
const APP_TEX: usize = 0x2d;
const TEX_ID: usize = 0x1a;

impl Part {
    /// Drawn without blending?
    pub fn opaque(&self) -> bool {
        self.state[1] == 0
    }
}

/// A character model, as far as the shape goes.
pub struct Model {
    pub positions: Vec<[f32; 3]>,
    /// Per position: how many vertices use it, and (node, weight) pairs.
    pub skin: Vec<(u8, Vec<(u16, f32)>)>,
    /// Per vertex: texture coordinates as stored, and scaled (raw * scale + offset).
    pub uv_raw: Vec<[i16; 2]>,
    pub uvs: Vec<[f32; 2]>,
    pub uv_scale: f32,
    pub uv_off: [f32; 2],
    pub parts: Vec<Part>,
    pub nodes: Vec<Node>,
}

fn objects(m: &[u8]) -> Result<Vec<Obj>, String> {
    if m.get(..4) != Some(b"MCM_") {
        return Err("not an MCM_ model".into());
    }
    let mut r = Rd { d: m, p: 12 };
    let mut out = Vec::new();
    for class in CLASSES {
        for _ in 0..r.u16()? {
            let start = r.p;
            let size = r.u32()? as usize;
            r.u32()?;
            let id = r.u32()?;
            r.u32()?;
            out.push(Obj { class, body: r.p, end: start + size, id });
            r.p = start + size;
        }
    }
    Ok(out)
}

/// Reads one model; refuses what it doesn't know rather than guessing.
pub fn parse(m: &[u8]) -> Result<Model, String> {
    let objs = objects(m)?;
    let one = |class: &str| -> Result<&Obj, String> {
        let v: Vec<&Obj> = objs.iter().filter(|o| o.class == class).collect();
        match v.len() {
            1 => Ok(v[0]),
            n => Err(format!("{n} {class} objects (only models with one are supported)")),
        }
    };
    let done = |r: &Rd, o: &Obj| -> Result<(), String> {
        if r.p == o.end {
            Ok(())
        } else {
            Err(format!("{} (id {}) read to {:#x}, but it ends at {:#x}", o.class, o.id, r.p, o.end))
        }
    };

    // Vertex buffer: positions and texture coordinates.
    let o = one("VertexBuffer")?;
    let mut r = Rd { d: m, p: o.body };
    if r.u8()? != 0 {
        return Err("compressed vertex buffer (not supported)".into());
    }
    r.u32()?;
    let mut slots = [(0u16, 0u8, 0u8); 8];
    for s in &mut slots {
        *s = (r.u16()?, r.u8()?, r.u8()?);
    }
    let uv_scale = r.f32()?;
    let uv_off = r.f32s::<3>()?;
    r.f32s::<4>()?;
    for (i, s) in slots.iter().enumerate() {
        let known = match i {
            0 => *s == (s.0, 0, 3),
            5 => *s == (s.0, 3, 2),
            _ => s.0 == 0,
        };
        if !known {
            return Err(format!("vertex slot {i} {s:?} (not supported)"));
        }
    }
    let positions = (0..slots[0].0).map(|_| r.f32s::<3>()).collect::<Result<Vec<_>, _>>()?;
    let uv_raw = (0..slots[5].0).map(|_| Ok([r.i16()?, r.i16()?])).collect::<Result<Vec<_>, String>>()?;
    let uv_off = [uv_off[0], uv_off[1]];
    let uvs = uv_raw.iter().map(|r| uv_value(*r, uv_scale, uv_off)).collect();
    done(&r, o)?;

    // Skin: which vertices share a position, and its weights.
    let o = one("BoneDeformer")?;
    let mut r = Rd { d: m, p: o.body };
    if r.u8()? != 0 {
        return Err("compressed skin (not supported)".into());
    }
    r.u32()?;
    let count = r.i16()? as usize;
    let nodes_of: Vec<u16> = (0..r.u16()?).map(|_| r.u16()).collect::<Result<_, _>>()?;
    let mut skin = Vec::with_capacity(count);
    for _ in 0..count {
        let n = r.u8()? as usize;
        let copies = r.u8()?;
        let w: Vec<f32> = (0..n).map(|_| r.f32()).collect::<Result<_, _>>()?;
        let mut inf = Vec::with_capacity(n);
        for &w in &w {
            let slot = r.u8()? as usize;
            inf.push((*nodes_of.get(slot).ok_or("skin slot out of range")?, w));
        }
        skin.push((copies, inf));
    }
    done(&r, o)?;
    if count != positions.len() {
        return Err(format!("skin has {count} positions, the vertex buffer {}", positions.len()));
    }
    let vertices: usize = skin.iter().map(|s| s.0 as usize).sum();
    if vertices != uv_raw.len() {
        return Err(format!("skin covers {vertices} vertices, the vertex buffer has {}", uv_raw.len()));
    }

    // Triangles, one part per material.
    let mut parts = Vec::new();
    for o in objs.iter().filter(|o| o.class == "IndexBuffer") {
        let mut r = Rd { d: m, p: o.body };
        let (lzw, _, kind, _, f4) = (r.u8()?, r.u32()?, r.u8()?, r.u8()?, r.i16()?);
        let (segments, count, material, _) = (r.i16()?, r.i16()? as usize, r.u32()?, r.u32()?);
        if lzw != 0 || kind != 4 || f4 != 0 {
            return Err(format!("index buffer {} kind ({lzw}, {kind}, {f4}) (only plain triangle lists are supported)", o.id));
        }
        let lens: Vec<i16> = (0..segments).map(|_| r.i16()).collect::<Result<_, _>>()?;
        if lens.iter().map(|&l| l as usize).sum::<usize>() != count || count % 3 != 0 {
            return Err(format!("index buffer {}: segments {lens:?} for {count} indices", o.id));
        }
        let indices: Vec<u16> = (0..count).map(|_| r.u16()).collect::<Result<_, _>>()?;
        if indices.iter().any(|&i| i as usize >= vertices) {
            return Err(format!("index buffer {}: index out of range", o.id));
        }
        done(&r, o)?;
        let a = objs.iter().find(|a| a.class == "Appearance" && a.id == material).ok_or(format!("no material {material}"))?;
        let state = m.get(a.body..a.end).and_then(|b| b.get(BLEND)).ok_or("short material")?.try_into().unwrap();
        parts.push(Part { material, indices, state });
    }

    // Skeleton.
    let o = one("TransformTree")?;
    let mut r = Rd { d: m, p: o.body };
    r.u32()?;
    let mut nodes = Vec::new();
    for _ in 0..r.u16()? {
        let parent = r.i16()?;
        let m = r.f32s::<12>()?;
        let scale = r.f32s::<3>()?;
        r.u8()?;
        r.f32s::<7>()?;
        nodes.push(Node { parent, m, scale });
    }
    done(&r, o)?;
    for (i, n) in nodes.iter().enumerate() {
        if n.parent >= nodes.len() as i16 || n.parent == i as i16 {
            return Err(format!("skeleton node {i} has parent {}", n.parent));
        }
    }
    if let Some(&(_, ref inf)) = skin.iter().find(|s| s.1.iter().any(|&(n, _)| n as usize >= nodes.len())) {
        return Err(format!("skin uses a node the skeleton doesn't have: {inf:?}"));
    }
    Ok(Model { positions, skin, uv_raw, uvs, uv_scale, uv_off, parts, nodes })
}

/// A stored texture coordinate's value.
pub fn uv_value(raw: [i16; 2], scale: f32, off: [f32; 2]) -> [f32; 2] {
    [raw[0] as f32 * scale + off[0], raw[1] as f32 * scale + off[1]]
}

/// The original block with the vertex buffer, index buffers, skin and the
/// materials' drawing state written from `model` (in that order of index
/// buffers); every other object, and the unknown fields of these, are kept
/// byte for byte. Rebuilding an
/// unchanged model gives the same bytes back.
pub fn rebuild(block: &[u8], model: &Model) -> Result<Vec<u8>, String> {
    let objs = objects(block)?;
    let vertices: usize = model.skin.iter().map(|s| s.0 as usize).sum();
    if vertices != model.uv_raw.len() || model.skin.len() != model.positions.len() {
        return Err("positions, skin and texture coordinates don't agree".into());
    }
    if model.positions.len() > i16::MAX as usize || vertices > u16::MAX as usize {
        return Err(format!("{vertices} vertices is more than the format holds"));
    }
    let mut out = block[..12].to_vec();
    let mut part = 0;
    let mut class_at = 12;
    for o in &objs {
        // Class counts sit before each class's first object; copy them as they are.
        let start = o.body - 16;
        out.extend_from_slice(&block[class_at..start]);
        let body = &block[o.body..o.end];
        let new: Option<Vec<u8>> = match o.class {
            "VertexBuffer" => {
                let mut b = body[..69].to_vec();
                b[5..7].copy_from_slice(&(model.positions.len() as u16).to_le_bytes());
                b[25..27].copy_from_slice(&(vertices as u16).to_le_bytes());
                b[37..41].copy_from_slice(&model.uv_scale.to_le_bytes());
                b[41..45].copy_from_slice(&model.uv_off[0].to_le_bytes());
                b[45..49].copy_from_slice(&model.uv_off[1].to_le_bytes());
                for p in &model.positions {
                    p.iter().for_each(|x| b.extend_from_slice(&x.to_le_bytes()));
                }
                for uv in &model.uv_raw {
                    uv.iter().for_each(|x| b.extend_from_slice(&x.to_le_bytes()));
                }
                Some(b)
            }
            "Appearance" => {
                let mut b = body.to_vec();
                if let Some(p) = model.parts.iter().find(|p| p.material == o.id) {
                    b.get_mut(BLEND).ok_or("short material")?.copy_from_slice(&p.state);
                }
                Some(b)
            }
            "IndexBuffer" => {
                let p = model.parts.get(part).ok_or("fewer parts than index buffers")?;
                part += 1;
                let segments = i16::from_le_bytes([body[9], body[10]]);
                if segments != 1 || p.indices.len() > i16::MAX as usize || p.indices.len() % 3 != 0 {
                    return Err(format!("index buffer {}: can't write {} indices ({segments} segments)", o.id, p.indices.len()));
                }
                let mut b = body[..21].to_vec();
                b[11..13].copy_from_slice(&(p.indices.len() as i16).to_le_bytes());
                b.extend_from_slice(&(p.indices.len() as i16).to_le_bytes());
                p.indices.iter().for_each(|i| b.extend_from_slice(&i.to_le_bytes()));
                Some(b)
            }
            "BoneDeformer" => {
                // Slot table: the original's, then any node it lacked.
                let n0 = u16::from_le_bytes([body[7], body[8]]) as usize;
                let mut slots: Vec<u16> = (0..n0).map(|i| u16::from_le_bytes([body[9 + 2 * i], body[10 + 2 * i]])).collect();
                for (_, inf) in &model.skin {
                    for &(node, _) in inf {
                        if !slots.contains(&node) {
                            slots.push(node);
                        }
                    }
                }
                if slots.len() > 256 {
                    return Err("more than 256 bones in the skin".into());
                }
                let mut b = body[..5].to_vec();
                b.extend_from_slice(&(model.positions.len() as i16).to_le_bytes());
                b.extend_from_slice(&(slots.len() as u16).to_le_bytes());
                slots.iter().for_each(|s| b.extend_from_slice(&s.to_le_bytes()));
                for (copies, inf) in &model.skin {
                    b.push(inf.len() as u8);
                    b.push(*copies);
                    inf.iter().for_each(|(_, w)| b.extend_from_slice(&w.to_le_bytes()));
                    inf.iter().for_each(|(n, _)| b.push(slots.iter().position(|s| s == n).unwrap() as u8));
                }
                Some(b)
            }
            _ => None,
        };
        match new {
            Some(b) => {
                out.extend_from_slice(&((16 + b.len()) as u32).to_le_bytes());
                out.extend_from_slice(&block[start + 4..o.body]);
                out.extend_from_slice(&b);
            }
            None => out.extend_from_slice(&block[start..o.end]),
        }
        class_at = o.end;
    }
    if part != model.parts.len() {
        return Err("more parts than index buffers".into());
    }
    // The class counts after the last object, then the padding to 4.
    let tail = objects_end(block)?;
    out.extend_from_slice(&block[class_at..tail]);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    Ok(out)
}

/// Where the last class's data ends (before the padding).
fn objects_end(m: &[u8]) -> Result<usize, String> {
    let mut r = Rd { d: m, p: 12 };
    for _ in CLASSES {
        for _ in 0..r.u16()? {
            let start = r.p;
            r.p = start + r.u32()? as usize;
        }
    }
    Ok(r.p)
}

pub type Mat = [f32; 16];

fn local(n: &Node) -> Mat {
    let (m, s) = (&n.m, &n.scale);
    [
        m[0] * s[0], m[1] * s[0], m[2] * s[0], 0.0,
        m[3] * s[1], m[4] * s[1], m[5] * s[1], 0.0,
        m[6] * s[2], m[7] * s[2], m[8] * s[2], 0.0,
        m[9], m[10], m[11], 1.0,
    ]
}

/// a * b, both column-major.
fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    o
}

/// Every node in the rest pose.
pub fn world(nodes: &[Node]) -> Vec<Mat> {
    let mut w: Vec<Option<Mat>> = vec![None; nodes.len()];
    fn get(i: usize, nodes: &[Node], w: &mut Vec<Option<Mat>>, depth: usize) -> Mat {
        if let Some(m) = w[i] {
            return m;
        }
        let l = local(&nodes[i]);
        let m = match nodes[i].parent {
            p if p < 0 || depth > nodes.len() => l,
            p => mul(&get(p as usize, nodes, w, depth + 1), &l),
        };
        w[i] = Some(m);
        m
    }
    (0..nodes.len()).map(|i| get(i, nodes, &mut w, 0)).collect()
}

/// The hips: from the root, down the first child while the node doesn't
/// move; the first node that does. The mesh is bound with it at the origin.
pub fn hips(nodes: &[Node]) -> Option<usize> {
    let mut i = nodes.iter().position(|n| n.parent < 0)?;
    for _ in 0..nodes.len() {
        if nodes[i].m[9..12].iter().any(|&t| t != 0.0) {
            return Some(i);
        }
        i = nodes.iter().position(|n| n.parent == i as i16)?;
    }
    None
}

/// A `.mcms` file with its first model block swapped for `block` (the
/// blocks after it, if any, move along).
pub fn mcms_replace_first(file: &[u8], block: &[u8]) -> Result<Vec<u8>, String> {
    let u = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).ok_or("short .mcms");
    let n = u(0)?;
    if n == 0 {
        return Err("empty .mcms".into());
    }
    let offs = (0..=n).map(|i| u(4 + 4 * i)).collect::<Result<Vec<_>, _>>()?;
    if offs[0] < 8 + 4 * n || offs.windows(2).any(|w| w[0] > w[1]) || offs[n] > file.len() {
        return Err("bad .mcms offsets".into());
    }
    let delta = block.len() as i64 - (offs[1] - offs[0]) as i64;
    let mut out = file[..offs[0]].to_vec();
    for i in 0..=n {
        let o = if i == 0 { offs[0] } else { (offs[i] as i64 + delta) as usize };
        out[4 + 4 * i..8 + 4 * i].copy_from_slice(&(o as u32).to_le_bytes());
    }
    out.extend_from_slice(block);
    out.extend_from_slice(&file[offs[1]..]);
    Ok(out)
}

/// The number of the texture a model's materials use.
pub fn texture_id(block: &[u8]) -> Result<u8, String> {
    let objs = objects(block)?;
    let mut ids = objs.iter().filter(|o| o.class == "Appearance").map(|o| block[o.body..o.end].get(APP_TEX).copied());
    let first = ids.next().flatten().ok_or("no material")?;
    if ids.any(|i| i != Some(first)) {
        return Err("more than one texture".into());
    }
    Ok(first)
}

/// A one-texture `.mcts` file with its texture's number set to `id`.
pub fn mcts_with_id(file: &[u8], id: u8) -> Result<Vec<u8>, String> {
    let u = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).ok_or("short .mcts");
    if u(0)? != 1 || file.get(u(4)?..u(4)? + 4) != Some(b"MCT_") {
        return Err("not a one-texture .mcts".into());
    }
    let mut out = file.to_vec();
    *out.get_mut(u(4)? + TEX_ID).ok_or("short .mcts")? = id;
    Ok(out)
}

/// How many parts a `.mcms` or `.mcts` file has; None: it isn't whole.
pub fn file_parts(file: &[u8]) -> Option<usize> {
    let u = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let n = u(0)?;
    let head = n.checked_mul(4)?.checked_add(8)?;
    if n == 0 || head > file.len() {
        return None;
    }
    let mut last = head;
    for i in 0..=n {
        let at = u(4 + 4 * i)?;
        if at < last || at > file.len() {
            return None;
        }
        last = at;
    }
    Some(n)
}

/// `.mcms` file: its first model.
pub fn first_block(file: &[u8]) -> Result<&[u8], String> {
    let u = |o: usize| file.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).ok_or("short .mcms");
    file.get(u(4)?..u(8)?).ok_or("bad .mcms offsets".into())
}

/// How far the skeleton stands from where the mesh is stored (module doc):
/// the hips' place, or nothing when the feet are already on the ground.
pub fn bind_offset(model: &Model) -> Result<[f32; 3], String> {
    let h = hips(&model.nodes).ok_or("no hips node in the skeleton")?;
    let w = world(&model.nodes)[h];
    let low = model.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    Ok(if low < -0.5 * w[13] { [w[12], w[13], w[14]] } else { [0.0; 3] })
}
