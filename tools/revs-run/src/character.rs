//! Characters of another game in place of this one's, on the player's own PC.
//!
//! `--import-character=ch_leon:ch_chris --from=<that game's .ipa>` reads both
//! games' files and writes `<build>/mods/ch_chris.mcms` and `.mcts`. At start
//! every file in `mods/` takes the place of the 3D archives' entry of the same
//! name (in memory; the .ipa is never changed). Without that folder nothing is
//! different. The files made here hold game data: they stay on that PC.
//! The colours of the menus don't apply to a stand-in (tools/colors.json has
//! no recipe for its texture).
//!
//! What is taken: the shape (vertices, triangles, texture coordinates, which
//! bone moves what) and the texture. What stays this game's: the skeleton and
//! everything else in the model, so its animations, the hand that holds the
//! weapon and all code that names a bone by number work as before.
//!
//! Both games' people are built the same way (the Mascot Capsule engine, and
//! a common skeleton standing in a T), but number their bones differently.
//! `body` finds the parts by how the skeleton branches, so no game's numbers
//! are written here.

use crate::model::{self, Mat, Model, Node, Part};
use std::collections::HashMap;
use std::path::Path;

/// The parts of a body, as skeleton nodes. Right is the side at x < 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // named for `body`, which fills them in this order
#[repr(usize)]
enum Is {
    Hips,
    RThigh,
    RShin,
    RFoot,
    LThigh,
    LShin,
    LFoot,
    Spine,
    Chest,
    RArm,
    RElbow,
    RHand,
    LArm,
    LElbow,
    LHand,
    Neck,
    Head,
}
const PARTS: usize = 17;

fn at(w: &Mat) -> [f32; 3] {
    [w[12], w[13], w[14]]
}

fn body(nodes: &[Node], w: &[Mat]) -> Result<[usize; PARTS], String> {
    let kids = |i: usize| (0..nodes.len()).filter(move |&c| nodes[c].parent == i as i16);
    // Nodes below, the longest way down (tells an arm from a holster).
    fn depth(nodes: &[Node], i: usize) -> usize {
        (0..nodes.len()).filter(|&c| nodes[c].parent == i as i16).map(|c| 1 + depth(nodes, c)).max().unwrap_or(0)
    }
    // Three nodes in a row: a leg or an arm (the first child on that way that moved away).
    let limb = |a: usize| -> Result<[usize; 3], String> {
        let next = |i: usize| kids(i).filter(|&c| nodes[c].m[9..12].iter().any(|t| t.abs() > 0.5)).max_by_key(|&c| depth(nodes, c));
        let b = next(a).ok_or("a limb with one bone")?;
        Ok([a, b, next(b).ok_or("a limb with two bones")?])
    };
    let hips = model::hips(nodes).ok_or("no hips")?;
    let hy = w[hips][13];
    let side = |i: usize, from: usize| w[i][12] - w[from][12];
    let leg = |right: bool| kids(hips).find(|&c| w[c][13] < hy - 0.5 && (side(c, hips) < 0.0) == right && depth(nodes, c) >= 2);
    let (r, l) = (limb(leg(true).ok_or("no right leg")?)?, limb(leg(false).ok_or("no left leg")?)?);
    let spine = kids(hips).filter(|&c| w[c][13] > hy - 0.5 && side(c, hips).abs() < 0.1).max_by_key(|&c| depth(nodes, c)).ok_or("no spine")?;
    let chest = kids(spine).max_by_key(|&c| depth(nodes, c)).ok_or("no chest")?;
    let arm = |right: bool| kids(chest).filter(|&c| side(c, chest).abs() > 0.5 && (side(c, chest) < 0.0) == right).max_by_key(|&c| depth(nodes, c)).filter(|&c| depth(nodes, c) >= 2);
    let (ra, la) = (limb(arm(true).ok_or("no right arm")?)?, limb(arm(false).ok_or("no left arm")?)?);
    let neck = kids(chest).filter(|&c| side(c, chest).abs() < 0.1 && w[c][13] > w[chest][13]).max_by_key(|&c| depth(nodes, c)).ok_or("no neck")?;
    let head = kids(neck).find(|&c| w[c][13] > w[neck][13]).ok_or("no head")?;
    Ok([hips, r[0], r[1], r[2], l[0], l[1], l[2], spine, chest, ra[0], ra[1], ra[2], la[0], la[1], la[2], neck, head])
}

/// How far each part of `from` moves to stand like `to`: a limb's and the
/// head's joints go exactly onto the other's. The trunk's own joints may sit
/// at another height along the same back (it bends there, it isn't longer),
/// so the trunk follows its ends: the hips, and the arms and neck above.
fn moves(from: &[[f32; 3]; PARTS], to: &[[f32; 3]; PARTS]) -> [[f32; 3]; PARTS] {
    let mut d: [[f32; 3]; PARTS] = std::array::from_fn(|i| std::array::from_fn(|k| to[i][k] - from[i][k]));
    let mean = |v: &[[f32; 3]]| -> [f32; 3] { std::array::from_fn(|k| v.iter().map(|x| x[k]).sum::<f32>() / v.len() as f32) };
    d[Is::Chest as usize] = mean(&[d[Is::RArm as usize], d[Is::LArm as usize], d[Is::Neck as usize]]);
    d[Is::Spine as usize] = mean(&[d[Is::Hips as usize], d[Is::Chest as usize]]);
    d
}

/// `to`'s model block with `from`'s shape.
fn convert(from: &[u8], to: &[u8]) -> Result<Vec<u8>, String> {
    let (src, dst) = (model::parse(from)?, model::parse(to)?);
    let (sw, dw) = (model::world(&src.nodes), model::world(&dst.nodes));
    let (sb, db) = (body(&src.nodes, &sw)?, body(&dst.nodes, &dw)?);
    let d = moves(&sb.map(|n| at(&sw[n])), &db.map(|n| at(&dw[n])));
    let (so, dor) = (model::bind_offset(&src)?, model::bind_offset(&dst)?);
    // A node that is no body part of its own (a second hips node, a strap): the part it hangs on.
    let part = |mut n: usize| -> Result<usize, String> {
        loop {
            if let Some(p) = sb.iter().position(|&b| b == n) {
                return Ok(p);
            }
            n = usize::try_from(src.nodes[n].parent).map_err(|_| "vertices on a bone outside the body")?;
        }
    };
    let (mut positions, mut skin) = (Vec::new(), Vec::new());
    for (p, (copies, inf)) in src.positions.iter().zip(&src.skin) {
        let mut q: [f32; 3] = std::array::from_fn(|k| p[k] + so[k] - dor[k]);
        let mut new: Vec<(u16, f32)> = Vec::new();
        for &(n, w) in inf {
            let b = part(n as usize)?;
            for k in 0..3 {
                q[k] += w * d[b][k];
            }
            let node = db[b] as u16;
            match new.iter_mut().find(|e| e.0 == node) {
                Some(e) => e.1 += w,
                None => new.push((node, w)),
            }
        }
        positions.push(q);
        skin.push((*copies, new));
    }
    // Triangles: each part in one of `to`'s, the same kind (solid or
    // see-through) if there is one left, with its own way of drawing.
    let mut parts: Vec<Part> = dst.parts.iter().map(|p| Part { material: p.material, indices: Vec::new(), state: p.state }).collect();
    for p in &src.parts {
        let free = |same: bool| parts.iter().position(|t| t.indices.is_empty() && (!same || t.opaque() == p.opaque()));
        let i = match free(true).or_else(|| free(false)) {
            Some(i) => i,
            None => {
                println!("character: more parts than the model has room for: two are drawn the same way");
                parts.iter().position(|t| t.opaque() == p.opaque()).ok_or("no part to put them in")?
            }
        };
        if parts[i].indices.is_empty() {
            parts[i].state = p.state;
        }
        parts[i].indices.extend_from_slice(&p.indices);
    }
    if let Some(p) = parts.iter().find(|p| p.indices.is_empty()) {
        // An empty triangle list: never seen in the game's files.
        return Err(format!("nothing for part {}", p.material));
    }
    let new = Model { positions, skin, uv_raw: src.uv_raw, uvs: src.uvs, uv_scale: src.uv_scale, uv_off: src.uv_off, parts, nodes: Vec::new() };
    let out = model::rebuild(to, &new)?;
    model::parse(&out).map_err(|e| format!("the new model doesn't read back: {e}"))?;
    Ok(out)
}

fn entry(d: &[u8], name: &str) -> Option<Vec<u8>> {
    crate::mcts::acv_entries(d).into_iter().find(|(n, _)| n == name).map(|(_, e)| e.to_vec())
}

/// `--import-character=FROM:TO --from=IPA` (module doc).
pub fn import(fs: &mut crate::fs::Fs, arg: &str, ipa: &Path, out: &Path) -> Result<(), String> {
    const CHARS: &str = "Acv_3DChar.bin";
    let ok = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let (from, to) = arg.split_once(':').filter(|(a, b)| ok(a) && ok(b)).ok_or("use --import-character=FROM:TO (such as ch_leon:ch_chris)")?;
    let theirs = revs_analyze::ipa::Bundle::open(ipa).and_then(|mut b| b.read(CHARS)).map_err(|e| format!("can't read {} as a game's .ipa: {e}", ipa.display()))?;
    let ours = fs.bundle_file(CHARS).ok_or(format!("no {CHARS} in this game"))?;
    let get = |d: &[u8], n: &str, ext: &str, game: &str| entry(d, &format!("{n}.{ext}")).ok_or(format!("{game} has no character file {n}.{ext}"));
    let theirs_is = format!("the game in {}", ipa.display());
    let (sm, st, dm) = (get(&theirs, from, "mcms", &theirs_is)?, get(&theirs, from, "mcts", &theirs_is)?, get(&ours, to, "mcms", "this game")?);
    let to_block = model::first_block(&dm)?;
    let new = convert(model::first_block(&sm)?, to_block)?;
    let tex = model::mcts_with_id(&st, model::texture_id(to_block)?)?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    for (ext, data) in [("mcms", model::mcms_replace_first(&dm, &new)?), ("mcts", tex)] {
        let p = out.join(format!("{to}.{ext}"));
        std::fs::write(&p, &data).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("character: {from} as {to}: saved {} ({} bytes)", p.display(), data.len());
    }
    Ok(())
}

/// Puts the files of `dir` in the 3D archives, by name. How many.
pub fn load_mods(fs: &mut crate::fs::Fs, dir: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    for p in rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mcms" || x == "mcts")) {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match std::fs::read(&p) {
            Ok(d) => drop(files.insert(name, d)),
            Err(e) => println!("mods: {name}: {e}"),
        }
    }
    let mut used = 0;
    let mut stand_ins = Vec::new();
    for arc in crate::mcts::ARCHIVES {
        if files.is_empty() {
            break;
        }
        let Some(d) = fs.bundle_file(arc) else { continue };
        let mut new: HashMap<String, Vec<u8>> = HashMap::new();
        let mut bad = Vec::new();
        for (n, old) in crate::mcts::acv_entries(&d) {
            let Some((n, file)) = files.remove_entry(&n) else { continue };
            match check(&n, &file, old) {
                Ok(()) => drop(new.insert(n, file)),
                Err(e) => {
                    println!("mods: {n}: {e}, skipped");
                    bad.push(n);
                }
            }
        }
        // A model without its texture (or the other way round) would look wrong.
        for n in bad {
            let other = if n.ends_with(".mcms") { n.replace(".mcms", ".mcts") } else { n.replace(".mcts", ".mcms") };
            if new.remove(&other).is_some() {
                println!("mods: {other}: skipped too, it goes with {n}");
            }
        }
        if new.is_empty() {
            continue;
        }
        stand_ins.extend(new.iter().filter(|(n, _)| n.ends_with(".mcts")).flat_map(|(_, d)| crate::mcts::keys(d)));
        match crate::mcts::acv_replace(&d, &new) {
            Ok(out) => {
                new.keys().for_each(|n| println!("mods: {n} in use ({arc})"));
                used += new.len();
                fs.replace_bundle_file(arc, out);
            }
            Err(e) => println!("mods: {arc}: {e}"),
        }
    }
    files.keys().for_each(|n| println!("mods: {n}: the game has no such file, skipped"));
    let _ = crate::recolor::STAND_INS.set(stand_ins);
    used
}

/// Can `new` take the place of the game's `old`? A damaged file would stop
/// the game in the middle of a match.
fn check(name: &str, new: &[u8], old: &[u8]) -> Result<(), String> {
    let (n, o) = (model::file_parts(new), model::file_parts(old));
    if n.is_none() || n != o {
        return Err("damaged, or not a file for this character".into());
    }
    if name.ends_with(".mcts") {
        let whole = crate::mcts::keys(new).len() == crate::mcts::keys(old).len();
        return if whole { Ok(()) } else { Err("not a texture this port can read".into()) };
    }
    let read = |f| model::first_block(f).and_then(model::parse).map_err(|e| format!("not a model this port can read ({e})"));
    // The animations move the skeleton's bones by number.
    let bones = |m: &Model| m.nodes.iter().map(|n| n.parent).collect::<Vec<_>>();
    if bones(&read(new)?) != bones(&read(old)?) {
        return Err("a model for another character".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_files_are_refused() {
        // Two parts, "ab" and "cde", as both file kinds start: how many, where each begins, the end.
        let mut f: Vec<u8> = [2u32, 16, 18, 21].iter().flat_map(|v| v.to_le_bytes()).collect();
        f.extend(b"abcde");
        assert_eq!(model::file_parts(&f), Some(2));
        assert!(check("a.mcts", &f, &f).is_ok());
        assert!(check("a.mcms", &f, &f).is_err());
        for bad in [&f[..20], &f[..10], b"".as_slice(), b"this is no texture at all", &[0xff; 40]] {
            assert_eq!(model::file_parts(bad), None);
            assert!(check("a.mcts", bad, &f).is_err());
        }
    }

    fn node(parent: i16, t: [f32; 3]) -> Node {
        Node { parent, m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, t[0], t[1], t[2]], scale: [1.0; 3] }
    }

    /// A made-up person, its bones in an order of its own.
    fn person(extra_root: bool, hip: f32) -> Vec<Node> {
        let mut n = vec![node(-1, [0.0; 3])];
        if extra_root {
            n.push(node(0, [0.0; 3]));
        }
        let h = n.len() as i16;
        n.push(node(h - 1, [0.0, hip, 0.0]));
        n.push(node(h, [0.0, 0.2, 0.0])); // spine h+1
        for x in [1.0, -1.0] {
            let a = n.len() as i16;
            n.push(node(h, [x, -1.0, 0.0]));
            n.push(node(a, [0.0, -4.0, 0.0]));
            n.push(node(a + 1, [0.0, -4.0, 0.0]));
        }
        let c = n.len() as i16;
        n.push(node(h + 1, [0.0, 2.0, 0.0])); // chest
        n.push(node(c, [-1.5, 0.0, -1.5])); // something carried on the back
        for x in [-1.0, 1.0] {
            let a = n.len() as i16;
            n.push(node(c, [2.0 * x, 2.0, 0.0]));
            n.push(node(a, [2.5 * x, 0.0, 0.0]));
            n.push(node(a + 1, [2.5 * x, 0.0, 0.0]));
        }
        let k = n.len() as i16;
        n.push(node(c, [0.0, 2.5, 0.0]));
        n.push(node(k, [0.0, 1.0, 0.0]));
        n
    }

    #[test]
    fn body_parts_found() {
        for extra in [false, true] {
            let n = person(extra, 11.0);
            let w = model::world(&n);
            let b = body(&n, &w).unwrap();
            let p = |i: Is| at(&w[b[i as usize]]);
            assert_eq!(p(Is::Hips), [0.0, 11.0, 0.0]);
            assert_eq!(p(Is::RFoot), [-1.0, 2.0, 0.0]);
            assert_eq!(p(Is::LThigh), [1.0, 10.0, 0.0]);
            assert_eq!(p(Is::RHand), [-7.0, 15.2, 0.0]);
            assert_eq!(p(Is::LElbow), [4.5, 15.2, 0.0]);
            assert_eq!(p(Is::Head), [0.0, 16.7, 0.0]);
        }
    }

    #[test]
    fn trunk_follows_its_ends() {
        let mut to = [[0.0; 3]; PARTS];
        for i in [Is::RArm, Is::LArm, Is::Neck, Is::Head] {
            to[i as usize] = [0.0, 1.0, 0.0];
        }
        to[Is::Chest as usize] = [0.0, -3.0, 0.0]; // bends lower: not moved there
        let d = moves(&[[0.0; 3]; PARTS], &to);
        assert_eq!(d[Is::Chest as usize], [0.0, 1.0, 0.0]);
        assert_eq!(d[Is::Spine as usize], [0.0, 0.5, 0.0]);
        assert_eq!(d[Is::Hips as usize], [0.0; 3]);
    }
}
