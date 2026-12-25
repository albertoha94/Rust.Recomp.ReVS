//! Colour variants of the characters' outfits (tools/colors.json).
//!
//! Each player's character loads its own copy of its outfit texture, so every
//! player can wear a different colour. The recipe for a character says which
//! parts of its texture are the outfit (rectangles and outlines in the
//! texture's own 512-pixel coordinates, plus colour limits); each part is
//! turned into a gray base (its shading, brought to one brightness) and then
//! coloured. The same recipe works on the game's texture and on a bigger
//! replacement. A recipe is numbers only: the pixels are the user's own.
//!
//! Which player an upload belongs to: a match creates your character first
//! (`GM_CtrlMain_Data::Create_ChPL`), then the other three
//! (`Create_ChRPC(index)`, which asks `BioVS_Protocol::GetRPCPlayerNo` for
//! the player number; players 5-8 with indices 3-6, eight.rs). Each hands its character's texture data to
//! `GM_Element_MdlTbl::Entry_ErpTex`; the upload later reads its pixels from
//! inside that data. The port notes each data address with its player and
//! looks the upload's pixel address up. (Uploads don't come in creation
//! order: in a network match a player's texture may be shared with another
//! player of the same character, or uploaded later.) From the second match
//! on, the game uploads from a copy elsewhere, not from that data: then the
//! n-th outfit upload of the match is taken as the n-th character created
//! (the order seen in single player matches).

use crate::Host;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// `GM_CtrlMain_Data::Create_ChPL()`: your character; the first of a match.
pub const CREATE_CH_PL: u32 = 0x11f054;
/// `BioVS_Protocol::GetRPCPlayerNo(ERpcIndex)`: player = TABLE[local * 3 + index].
pub const GET_RPC_PLAYER_NO: u32 = 0x75acc;
/// `BioVS_Protocol::GetEntryNameUncode(...)`: called every frame on the
/// lobbies (the players' names); only its `this` is used.
pub const GET_ENTRY_NAME: u32 = 0x77494;
/// `GM_Element_MdlTbl::Entry_ErpTex(data)`: a character's texture data.
pub const ENTRY_ERP_TEX: u32 = 0x163ebc;
pub const HOOKS: [u32; 4] = [CREATE_CH_PL, GET_RPC_PLAYER_NO, GET_ENTRY_NAME, ENTRY_ERP_TEX];
/// The return address of that call inside `Create_ChRPC` (it has other callers).
const FROM_CREATE_CH_RPC: u32 = 0x11f27c;
/// The return addresses of the `Entry_ErpTex` calls in `Create_ChPL` and `Create_ChRPC`.
const ERP_FROM_PL: u32 = 0x11f208;
const ERP_FROM_RPC: u32 = 0x11f4e0;
/// How far into the data an upload's pixels may start (0xc4 seen).
const ERP_SPAN: u32 = 0x1000;
/// Your player number (0..3) in the protocol object.
const LOCAL_NO: u32 = 0x11e8;

enum Shape {
    Ellipse { cx: f64, cy: f64, rx: f64, ry: f64 },
    Poly(Vec<(f64, f64)>),
}

impl Shape {
    fn parse(v: &Value) -> Option<Shape> {
        if let Some(e) = v.get("ellipse") {
            let n: Vec<f64> = e.as_array()?.iter().filter_map(|x| x.as_f64().map(|f| f as f64)).collect();
            return Some(Shape::Ellipse { cx: *n.first()?, cy: *n.get(1)?, rx: *n.get(2)?, ry: *n.get(3)? });
        }
        let pts = v.get("poly")?.as_array()?.iter().filter_map(|p| Some((p.get(0)?.as_f64()? as f64, p.get(1)?.as_f64()? as f64))).collect();
        Some(Shape::Poly(pts))
    }

    fn inside(&self, x: f64, y: f64) -> bool {
        match self {
            Shape::Ellipse { cx, cy, rx, ry } => ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0,
            Shape::Poly(p) => {
                let mut c = false;
                let mut j = p.len() - 1;
                for i in 0..p.len() {
                    let ((xi, yi), (xj, yj)) = (p[i], p[j]);
                    if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                        c = !c;
                    }
                    j = i;
                }
                c
            }
        }
    }

    /// [x0, y0, x1, y1), as the recipe tool scans it.
    fn bbox(&self) -> [f64; 4] {
        match self {
            Shape::Ellipse { cx, cy, rx, ry } => [cx - rx, cy - ry, cx + rx + 1.0, cy + ry + 1.0],
            Shape::Poly(p) => {
                let f = |g: fn(f64, f64) -> f64, s: f64, k: fn(&(f64, f64)) -> f64| p.iter().map(k).fold(s, g);
                [f(f64::min, f64::MAX, |q| q.0), f(f64::min, f64::MAX, |q| q.1), f(f64::max, f64::MIN, |q| q.0) + 1.0, f(f64::max, f64::MIN, |q| q.1) + 1.0]
            }
        }
    }
}

/// A hue range in degrees; inside it a pixel counts only if it is no brighter
/// than `vmax` or no more saturated than `smax` (when given).
struct Hue {
    lo: f64,
    hi: f64,
    vmax: Option<f64>,
    smax: Option<f64>,
}

struct Part {
    regions: Vec<[f64; 4]>,
    shapes: Vec<Shape>,
    exclude: Vec<Shape>,
    hues: Vec<Hue>,
    smin: f64,
    smax: f64,
    /// Lowest alpha (0..1) of a picked pixel: keeps the transparent
    /// background of a picture out (its colour is only filled in).
    amin: f64,
    vmin: f64,
    vmax: f64,
    /// Mean brightness (0..255) of the gray base; None keeps the texture's own.
    gray_level: Option<f64>,
    /// Gray = gray_level * (lum / mean) ^ gamma (softer contrast) instead of lum * gain.
    gamma: Option<f64>,
    fill: u32,
    /// Blend of the brightness with its blur (0..1), the blur's radius.
    smooth: f64,
    blur: f64,
    sat_scale: f64,
}

#[derive(Clone, Copy)]
enum Look {
    Original,
    Gray,
    Tint { hue: f64, sat: f64, lift: f64 },
}

struct Character {
    name: String,
    hash: u64,
    start: usize,
    size: f64,
    parts: Vec<Part>,
    looks: Vec<Look>,
    /// Its picture on character select (one sheet for all the characters).
    art: Option<Art>,
}

/// A character's area on the character select sheet, coloured the same way.
struct Art {
    hash: u64,
    size: f64,
    parts: Vec<Part>,
}

struct Recipes {
    order: Vec<String>,
    swatches: Vec<[f32; 3]>,
    chars: Vec<Character>,
}

fn f(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).map_or(d, |x| x as f64)
}

fn parse(s: &str) -> Option<Recipes> {
    let v: Value = serde_json::from_str(s).ok()?;
    let order: Vec<String> = v["order"].as_array()?.iter().filter_map(|x| Some(x.as_str()?.to_string())).collect();
    let mut chars = Vec::new();
    for c in v["characters"].as_array()? {
        let rects = |p: &Value, k: &str| -> Vec<[f64; 4]> {
            p.get(k).and_then(Value::as_array).map_or(Vec::new(), |a| {
                a.iter()
                    .filter_map(|r| {
                        let n: Vec<f64> = r.as_array()?.iter().filter_map(|x| x.as_f64().map(|f| f as f64)).collect();
                        Some([*n.first()?, *n.get(1)?, *n.get(2)?, *n.get(3)?])
                    })
                    .collect()
            })
        };
        let shapes = |p: &Value, k: &str| -> Vec<Shape> { p.get(k).and_then(Value::as_array).map_or(Vec::new(), |a| a.iter().filter_map(Shape::parse).collect()) };
        let parse_parts = |a: &Vec<Value>| -> Vec<Part> {
            a.iter()
            .map(|p| Part {
                regions: rects(p, "regions"),
                shapes: shapes(p, "shapes"),
                exclude: shapes(p, "exclude"),
                hues: p.get("hues").and_then(Value::as_array).map_or_else(
                    || vec![Hue { lo: 0.0, hi: 360.0, vmax: None, smax: None }],
                    |a| {
                        a.iter()
                            .filter_map(|h| {
                                let n: Vec<f64> = h.as_array()?.iter().filter_map(|x| x.as_f64().map(|f| f as f64)).collect();
                                Some(Hue { lo: *n.first()?, hi: *n.get(1)?, vmax: n.get(2).copied(), smax: n.get(3).copied() })
                            })
                            .collect()
                    },
                ),
                smin: f(p, "smin", 0.0),
                smax: f(p, "smax", 1.0),
                amin: f(p, "amin", 0.0),
                vmin: f(p, "vmin", 0.0),
                vmax: f(p, "vmax", 1.0),
                gray_level: p.get("gray_level").and_then(Value::as_f64).map(|x| x as f64),
                gamma: p.get("gamma").and_then(Value::as_f64).map(|x| x as f64),
                fill: f(p, "fill", 2.0) as u32,
                smooth: f(p, "smooth", 0.0),
                blur: f(p, "blur", 2.0),
                sat_scale: f(p, "sat_scale", 1.0),
            })
            .collect()
        };
        let parts = parse_parts(c["parts"].as_array()?);
        let art = c.get("art").and_then(|a| {
            Some(Art { hash: u64::from_str_radix(a["hash"].as_str()?, 16).ok()?, size: f(a, "size", 512.0), parts: parse_parts(a["parts"].as_array()?) })
        });
        let looks = c["colors"]
            .as_array()?
            .iter()
            .map(|l| match l.as_str() {
                Some("gray") => Look::Gray,
                Some(_) => Look::Original,
                None => {
                    let n: Vec<f64> = l.as_array().map_or(Vec::new(), |a| a.iter().filter_map(|x| x.as_f64().map(|f| f as f64)).collect());
                    Look::Tint { hue: n.first().copied().unwrap_or(0.0), sat: n.get(1).copied().unwrap_or(0.0), lift: n.get(2).copied().unwrap_or(1.0) }
                }
            })
            .collect();
        let start = c["start"].as_str().and_then(|s| order.iter().position(|o| o == s)).unwrap_or(0);
        chars.push(Character {
            name: c["name"].as_str()?.to_string(),
            hash: u64::from_str_radix(c["hash"].as_str()?, 16).ok()?,
            start,
            size: f(c, "size", 512.0),
            parts,
            looks,
            art,
        });
    }
    let swatches = v["swatches"]
        .as_array()
        .map_or(Vec::new(), |a| a.iter().map(|c| [0, 1, 2].map(|k| c.get(k).and_then(Value::as_f64).unwrap_or(0.5) as f32)).collect());
    Some(Recipes { order, swatches, chars })
}

fn recipes() -> &'static Recipes {
    static R: OnceLock<Recipes> = OnceLock::new();
    R.get_or_init(|| parse(include_str!("../../colors.json")).expect("tools/colors.json"))
}

/// The colour names, in the order the menus show them.
pub fn names() -> &'static [String] {
    &recipes().order
}

/// How a colour looks on a menu chip (RGB 0..1).
pub fn swatch(colour: usize) -> [f32; 3] {
    recipes().swatches.get(colour).copied().unwrap_or([0.5; 3])
}

/// Number of characters with colours (their index is the game's: the
/// lobby portraits and the character select pages go in the same order).
pub fn characters() -> usize {
    recipes().chars.len()
}

/// A character's name (as in the colour files), "?" if unknown.
pub fn char_name(ch: usize) -> String {
    recipes().chars.get(ch).map_or_else(|| "?".to_string(), |c| c.name.clone())
}

/// The game's number for playable characters in a match (Chris 0, Jill 1,
/// Wesker 9) as ours, and back.
pub fn of_game(n: u32) -> Option<usize> {
    match n {
        0 | 1 => Some(n as usize),
        9 => Some(2),
        _ => None,
    }
}

pub fn to_game(ch: usize) -> u32 {
    if ch == 2 { 9 } else { ch as u32 }
}

/// The character with this name.
pub fn char_index(name: &str) -> Option<usize> {
    recipes().chars.iter().position(|c| c.name.eq_ignore_ascii_case(name))
}

/// The colour a character wears unless one is picked (its own outfit).
pub fn default_colour(ch: usize) -> usize {
    recipes().chars.get(ch).map_or(0, |c| c.start)
}

// ---- Which colour each player wears.
//
// - your own player: the colour you last chose for that character (saved in
//   the port's home folder), else the character's starting colour;
// - the others (COM): the starting colour, or, when a person or a COM before
//   it has it, the next free one in the order (colours picked for other COMs
//   don't count: picking one leaves the rest as they are). A colour number looks the same on every character
//   (their own outfits are Green, Blue and Black), so numbers are compared.
//   Players 5-8 go on from there (twins.rs);
// - a colour player 1 picked for a COM (the Match screen: on its row or on its
//   character select) is theirs on that character until the game closes, also
//   if someone else wears it;
// - Local Match: the other windows send theirs (gamekit.rs, a port-only
//   frame): each player's own colours, and the colours picked for COM
//   players, so every window shows the same.

#[derive(Default)]
struct Choices {
    /// `--colors` (tests): always this colour.
    forced: [Option<usize>; 4],
    /// Picked on character select or in the lobby, for players 1-8: the
    /// colour per character.
    picked: [HashMap<usize, usize>; 8],
    /// The ones picked for COMs, by COM (1 = COM 1): people who join push the
    /// COMs down a row, and a session starts and ends (`seat`).
    coms: [HashMap<usize, usize>; 8],
    /// The people on the Match screen as last seen (0: not seen yet).
    people: usize,
    /// Your colour per character, and the file it is kept in.
    saved: HashMap<usize, usize>,
    file: Option<std::path::PathBuf>,
    /// The characters of P1..P8, as last seen in the lobby or (P1..P4)
    /// entered in a match.
    lobby: [Option<usize>; 8],
    /// Local Match: each other player's own colour per character, as their
    /// window sent it.
    remote: [HashMap<usize, usize>; 4],
    /// The last COM pick each window sent, per (its player, COM player,
    /// character): a new one is taken over as if picked here.
    remote_picks: HashMap<(usize, usize, usize), usize>,
    /// Which players' colours came from their own window (passed on to the
    /// others; colours passed on to us are not passed on again).
    direct: [bool; 4],
}

/// A colour changed here: send to the other windows now (gamekit.rs).
static CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static CHOICES: Mutex<Option<Choices>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Choices) -> R) -> R {
    f(CHOICES.lock().unwrap().get_or_insert_with(Choices::default))
}

/// Reads your saved colours (`<home>/port_colors.txt`: "Chris Red" per line).
pub fn init(home: &std::path::Path) {
    let file = home.join("port_colors.txt");
    let r = recipes();
    let mut saved = HashMap::new();
    for l in std::fs::read_to_string(&file).unwrap_or_default().lines() {
        let mut it = l.split_whitespace();
        let (Some(c), Some(n)) = (it.next(), it.next()) else { continue };
        let ch = r.chars.iter().position(|x| x.name.eq_ignore_ascii_case(c));
        let col = r.order.iter().position(|x| x.eq_ignore_ascii_case(n));
        if let (Some(ch), Some(col)) = (ch, col) {
            saved.insert(ch, col);
        }
    }
    with(|s| {
        s.saved = saved;
        s.file = Some(file);
    });
}

/// `--colors=P1:Red,P3:Teal` (tests): these players always wear these colours.
pub fn parse_arg(v: &str) {
    for item in v.split(',') {
        let Some((p, c)) = item.split_once(':') else { continue };
        let p = p.trim().trim_start_matches(['P', 'p']).parse::<usize>().unwrap_or(0);
        match names().iter().position(|n| n.eq_ignore_ascii_case(c.trim())) {
            Some(i) if (1..=4).contains(&p) => with(|s| s.forced[p - 1] = Some(i)),
            _ => println!("colors: '{item}' not understood (P1..P4 : {})", names().join(", ")),
        }
    }
}

/// Your player number (0..3), read from the game's protocol object whenever
/// a hook sees it (0 until then).
static LOCAL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn local_player() -> usize {
    LOCAL.load(std::sync::atomic::Ordering::Relaxed)
}

/// The characters in the lobby (P1..P4), from its portraits.
pub fn set_lobby(chars: [Option<usize>; 4]) {
    with(|s| {
        if s.lobby[..4] != chars {
            s.lobby[..4].copy_from_slice(&chars);
            if std::env::var_os("REVS_TWINLOG").is_some() {
                println!("colors: lobby's characters {chars:?}");
            }
        }
    });
}

/// The character player `slot` (0..7) has in the lobby.
pub fn lobby_char(slot: usize) -> Option<usize> {
    with(|s| s.lobby.get(slot).copied().flatten())
}

/// Player `slot` is a person: you, or another window's own player (it sent
/// its colours). The others are COM players.
fn person(s: &Choices, slot: usize, local: usize) -> bool {
    slot == local || s.remote.get(slot).is_some_and(|r| !r.is_empty())
}

/// The colour player `slot` has on character `ch` whatever the others wear:
/// forced, a person's, or picked for a COM (as picked, worn by others or not).
/// None: a COM's own choice.
fn fixed_in(s: &Choices, slot: usize, ch: usize, local: usize) -> Option<usize> {
    if person(s, slot, local) || s.forced.get(slot).copied().flatten().is_some() {
        return person_in(s, slot, ch, local);
    }
    s.picked[slot].get(&ch).copied()
}

/// The COMs' picked colours on their rows, after `people` people.
fn seat(s: &mut Choices, people: usize) {
    let people = people.max(1);
    s.people = people;
    for row in 1..8 {
        s.picked[row] = if row < people { HashMap::new() } else { s.coms[row + 1 - people].clone() };
    }
}

/// `fixed_in` for a person (or a forced colour).
fn person_in(s: &Choices, slot: usize, ch: usize, local: usize) -> Option<usize> {
    if let Some(c) = s.forced.get(slot).copied().flatten() {
        return Some(c);
    }
    if slot == local {
        return Some(own_colour(s, ch, local));
    }
    s.remote.get(slot)?.get(&ch).copied()
}

/// Your own colour on character `ch`: the one you last chose for it (the
/// first time: its own), or the next one the people before you don't wear.
/// Not the COMs: they go around yours, and your window tells the others what
/// it wears.
fn own_colour(s: &Choices, ch: usize, local: usize) -> usize {
    let taken: Vec<usize> = (0..local).filter(|&j| person(s, j, local)).filter_map(|j| person_in(s, j, s.lobby[j]?, local)).collect();
    let picked = s.picked[local].get(&ch).copied();
    free_from(picked.or_else(|| s.saved.get(&ch).copied()).unwrap_or_else(|| default_colour(ch)), &taken)
}

/// Character `ch`'s own colour, or the next one in the order not in `taken`.
fn first_free(ch: usize, taken: &[usize]) -> usize {
    free_from(default_colour(ch), taken)
}

/// `start`, or the next colour in the order not in `taken`.
fn free_from(start: usize, taken: &[usize]) -> usize {
    let n = colours().max(1);
    (0..n).map(|k| (start + k) % n).find(|c| !taken.contains(c)).unwrap_or(start)
}

fn colour_in(s: &Choices, slot: usize, ch: usize, local: usize) -> usize {
    if let Some(c) = fixed_in(s, slot, ch, local) {
        return c;
    }
    own_choice(s, &s.lobby, slot, ch, local, None)
}

/// A COM's own choice among these characters: the people come first, wherever
/// their places are, then the COMs before it, each with its own choice (also
/// if another colour was picked for it: picking one changes no other COM).
/// (Every window knows all of these, so they all get the same.) `not`: nor
/// this one.
fn own_choice(s: &Choices, chars: &[Option<usize>; 8], slot: usize, ch: usize, local: usize, not: Option<usize>) -> usize {
    let sure = |j: usize| person(s, j, local) || s.forced.get(j).copied().flatten().is_some();
    let mut taken: Vec<usize> = (0..4).filter(|&j| j != slot && sure(j)).filter_map(|j| person_in(s, j, chars[j]?, local)).chain(not).collect();
    for theirs in (0..slot).filter(|&j| !sure(j)).filter_map(|j| chars[j]) {
        taken.push(first_free(theirs, &taken));
    }
    first_free(ch, &taken)
}

/// `own_choice` for player `slot` (4..7) in a match with these characters
/// (twins.rs).
pub fn bot_choice(chars: &[Option<usize>; 8], slot: usize, ch: usize, not: Option<usize>) -> usize {
    let local = local_player();
    with(|s| own_choice(s, chars, slot, ch, local, not))
}

/// What players 5-8 will wear, by their characters (the lobby): as twins.rs
/// paints them in the match.
pub fn lobby_more(chars: &[Option<usize>]) -> Vec<Option<usize>> {
    let local = local_player();
    with(|s| {
        for (k, ch) in s.lobby[4..].iter_mut().enumerate() {
            *ch = chars.get(k).copied().flatten();
        }
        (4..4 + chars.len().min(4)).map(|j| Some(colour_in(s, j, s.lobby[j]?, local))).collect()
    })
}

/// What players 1-8 of a match alone will wear, by their characters on the
/// Match screen (None: not known yet; the first `people` are people), as the
/// match paints them (`set_match`, twins.rs).
pub fn match_balls(chars: &[Option<usize>], people: usize) -> Vec<Option<usize>> {
    let local = local_player();
    with(|s| {
        for (j, ch) in s.lobby.iter_mut().enumerate() {
            *ch = chars.get(j).copied().flatten();
        }
        seat(s, people);
        (0..chars.len().min(8)).map(|j| Some(colour_in(s, j, s.lobby[j]?, local))).collect()
    })
}

/// Player `slot` (4..7) of a Local Match, on character `ch`, has a colour
/// picked in the lobby: what they wear.
pub fn picked_more(slot: usize, ch: usize) -> Option<usize> {
    let local = local_player();
    with(|s| fixed_in(s, slot.min(7), ch, local))
}

/// The colour `d` steps from the one player `slot` wears on `ch`: any for a
/// COM; a person's goes past those the other people wear.
pub fn next_colour(slot: usize, ch: usize, d: i32) -> usize {
    let (slot, local) = (slot.min(7), local_player());
    with(|s| {
        let taken: Vec<usize> = if person(s, slot, local) {
            (0..4).filter(|&j| j != slot && person(s, j, local)).filter_map(|j| person_in(s, j, s.lobby[j]?, local)).collect()
        } else {
            Vec::new()
        };
        step_free(colour_in(s, slot, ch, local), d, &taken, names().len())
    })
}

fn step_free(from: usize, d: i32, taken: &[usize], n: usize) -> usize {
    (1..n as i32).map(|k| (from as i32 + d * k).rem_euclid(n as i32) as usize).find(|c| !taken.contains(c)).unwrap_or(from)
}

/// Players 1-4's characters as the match entered them (eight.rs): Training's
/// setup has no lobby portraits to read them from.
pub fn set_match(chars: [Option<usize>; 4]) {
    with(|s| {
        if s.lobby[..4] != chars {
            s.lobby[..4].copy_from_slice(&chars);
            if std::env::var_os("REVS_TWINLOG").is_some() {
                let local = local_player();
                let wear: Vec<String> = (0..4)
                    .filter_map(|j| chars[j].map(|ch| format!("P{} {} {}", j + 1, char_name(ch), names()[colour_in(s, j, ch, local)])))
                    .collect();
                println!("colors: in this match {}", wear.join(", "));
            }
        }
    });
}

/// The other players of the last Local Match are gone (split.rs `end`; also
/// a new session, or a match alone): their colours with them. The COMs keep
/// the ones picked for them. (Your own picks are in `saved`.)
pub fn forget_others() {
    with(forget_in);
}

fn forget_in(s: &mut Choices) {
    s.picked = Default::default();
    s.lobby[4..].fill(None);
    s.remote = Default::default();
    s.remote_picks.clear();
    s.direct = [false; 4];
    seat(s, s.people);
}

/// The colour player `slot` wears on character `ch`.
pub fn colour_of(slot: usize, ch: usize) -> usize {
    let local = local_player();
    with(|s| colour_in(s, slot.min(7), ch, local))
}

/// A colour picked on character select for player `slot`; yours is also
/// saved for next time.
pub fn pick(slot: usize, ch: usize, colour: usize) {
    let local = local_player();
    let r = recipes();
    with(|s| {
        let slot = slot.min(7);
        s.picked[slot].insert(ch, colour);
        if local == 0 && !person(s, slot, local) {
            let people = s.people.max((0..4).filter(|&j| person(s, j, local)).count());
            if let Some(com) = (slot + 1).checked_sub(people).filter(|&k| k > 0) {
                s.coms[com].insert(ch, colour);
            }
        }
        CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
        if slot == local {
            s.saved.insert(ch, colour);
            if let Some(f) = &s.file {
                let mut text = String::new();
                for (c, col) in r.chars.iter().enumerate().filter_map(|(i, c)| Some((c, *s.saved.get(&i)?))) {
                    text += &format!("{} {}\n", c.name, r.order[col]);
                }
                if let Err(e) = std::fs::write(f, text) {
                    println!("colors: can't save {}: {e}", f.display());
                }
            }
        }
    });
    println!("colors: P{} {} -> {}", slot + 1, r.chars.get(ch).map_or("?", |c| c.name.as_str()), r.order[colour]);
}

// ---- Local Match: the colours sent between windows.
//
// "colors1 TAB <your player> TAB <character>=<colour>,... TAB <player>:<character>=<colour>,..."
// (indices): your colour for every character, then the colours picked here
// for the other players (COM).
//
// A guest is connected to the host only, so each window also passes on the
// colours it heard from other windows themselves, as "colors1 TAB r<player>
// TAB <character>=<colour>,... TAB" (older versions skip these: "r1" isn't a
// number).

/// True once after a colour changed here.
pub fn take_changed() -> bool {
    CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// What this window sends to the others: its own colours, then the ones
/// passed on.
pub fn sync_payloads() -> Vec<Vec<u8>> {
    let local = local_player();
    let n = characters();
    with(|s| {
        let own: Vec<String> = (0..n).map(|ch| format!("{ch}={}", colour_in(s, local, ch, local))).collect();
        // (Only player 1 picks for COMs. From the others it would be an echo,
        // older than player 1's next press.)
        let picks: Vec<String> =
            (0..8).filter(|&p| local == 0 && !person(s, p, local)).flat_map(|p| s.picked[p].iter().map(move |(ch, c)| format!("{p}:{ch}={c}"))).collect();
        let mut out = vec![format!("colors1\t{local}\t{}\t{}", own.join(","), picks.join(",")).into_bytes()];
        for p in (0..4).filter(|&p| p != local && s.direct[p]) {
            let mut theirs: Vec<(&usize, &usize)> = s.remote[p].iter().collect();
            theirs.sort();
            let list: Vec<String> = theirs.iter().map(|(ch, c)| format!("{ch}={c}")).collect();
            out.push(format!("colors1\tr{p}\t{}\t", list.join(",")).into_bytes());
        }
        out
    })
}

/// Another window's colours.
pub fn on_sync(payload: &[u8]) {
    let text = String::from_utf8_lossy(payload);
    let f: Vec<&str> = text.split('\t').collect();
    let [magic, from, own, picks] = f[..] else { return };
    let relayed = from.starts_with('r');
    let (Ok(from), true) = (from.trim_start_matches('r').parse::<usize>(), magic == "colors1") else { return };
    let local = local_player();
    if from > 3 || from == local {
        return;
    }
    let (r, n) = (recipes(), names().len());
    let pair = |x: &str| -> Option<(usize, usize)> {
        let (a, b) = x.split_once('=')?;
        let (a, b) = (a.parse().ok()?, b.parse().ok()?);
        (a < r.chars.len() && b < n).then_some((a, b))
    };
    with(|s| {
        // Heard from their own window: that wins over passed-on colours.
        if relayed && s.direct[from] {
            return;
        }
        if !relayed {
            s.direct[from] = true;
        }
        let theirs: HashMap<usize, usize> = own.split(',').filter_map(pair).collect();
        if s.remote[from] != theirs {
            for (&ch, &c) in &theirs {
                if s.remote[from].get(&ch) != Some(&c) {
                    let how = if relayed { "passed on" } else { "from their window" };
                    println!("colors: P{} {} wears {} ({how})", from + 1, r.chars[ch].name, r.order[c]);
                }
            }
            s.remote[from] = theirs;
            if !relayed {
                // Pass the change on now.
                CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        if relayed {
            return;
        }
        // Player 1's are all there are (not what was picked here before).
        let before = s.picked.clone();
        if from == 0 {
            for p in (0..8).filter(|&p| !person(s, p, local)).collect::<Vec<_>>() {
                s.picked[p].clear();
            }
        }
        for x in picks.split(',') {
            let Some((p, rest)) = x.split_once(':') else { continue };
            let (Ok(p), Some(pick)) = (p.parse::<usize>(), pair(rest)) else { continue };
            // People keep their own colours.
            if p > 7 || p == from || person(s, p, local) {
                continue;
            }
            let new = s.remote_picks.insert((from, p, pick.0), pick.1) != Some(pick.1);
            if new || from == 0 {
                s.picked[p].insert(pick.0, pick.1);
            }
            if new && before[p].get(&pick.0) != Some(&pick.1) {
                println!("colors: P{} {} -> {} (picked on P{}'s window)", p + 1, r.chars[pick.0].name, r.order[pick.1], from + 1);
            }
        }
    });
}

// ---- Player numbers, as the match creates the characters.

/// The guest address of the pixels being uploaded (gfx.rs, before on_upload).
pub static UPLOAD_SRC: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

struct Created {
    /// The player of the character being created (None: yours).
    current: Option<u32>,
    /// Each character's texture data address and its player.
    data: Vec<(u32, Option<u32>)>,
    /// Outfit uploads seen since the match started.
    uploads: usize,
}

static CREATED: Mutex<Created> = Mutex::new(Created { current: None, data: Vec::new(), uploads: 0 });

/// At the entry of a HOOKS function.
pub fn on_enter(h: &Host, addr: u32, r0: u32, r1: u32, lr: u32) {
    if addr == GET_RPC_PLAYER_NO || addr == GET_ENTRY_NAME {
        LOCAL.store((h.rd32(r0 + LOCAL_NO) as usize).min(3), std::sync::atomic::Ordering::Relaxed);
    }
    let mut c = CREATED.lock().unwrap();
    match addr {
        CREATE_CH_PL => {
            crate::twins::new_match();
            if crate::gamekit::connected_peers() == 0 {
                // (The Match screen's characters stay, for the results.)
                with(|s| {
                    let chars = s.lobby;
                    forget_in(s);
                    s.lobby = chars;
                });
            }
            // A new match: anything left from the last one is stale.
            c.data.clear();
            c.current = None;
            c.uploads = 0;
        }
        GET_RPC_PLAYER_NO if lr == FROM_CREATE_CH_RPC => {
            // The others in order, skipping yours (as the game's 3-wide
            // table at 0x31f14c); players 5-8's own models (eight.rs) are
            // made with indices 3-6.
            let local = h.rd32(r0 + LOCAL_NO);
            c.current = Some(if r1 < local { r1 } else { r1 + 1 });
        }
        ENTRY_ERP_TEX if lr == ERP_FROM_PL => c.data.push((r1, None)),
        ENTRY_ERP_TEX if lr == ERP_FROM_RPC => {
            let p = c.current;
            c.data.push((r1, p));
        }
        _ => {}
    }
}

/// A character's outfit in one colour.
#[derive(Clone, Copy)]
pub struct Variant {
    ch: usize,
    look: usize,
    player: u32,
}

/// An outfit upload: its character, its player, and the colour it gets if
/// that player wears one other than the original.
pub struct Outfit {
    pub ch: usize,
    pub player: u32,
    pub variant: Option<Variant>,
}

/// Textures of characters put in place of the game's (character.rs, `mods/`).
pub static STAND_INS: OnceLock<Vec<u64>> = OnceLock::new();

/// For an upload of texture `key`: what it is, if it is an outfit.
pub fn take(key: u64) -> Option<Outfit> {
    let r = recipes();
    // A stand-in's texture has no colours, but it is one of the uploads
    // counted below: the characters after it keep their own.
    if STAND_INS.get().is_some_and(|v| v.contains(&key)) {
        CREATED.lock().unwrap().uploads += 1;
        return None;
    }
    let ch = r.chars.iter().position(|c| c.hash == key)?;
    let src = UPLOAD_SRC.load(std::sync::atomic::Ordering::Relaxed);
    if std::env::var_os("REVS_COLORLOG").is_some() {
        let c = CREATED.lock().unwrap();
        println!("colors: upload of {} from {src:#x} (drawing {:?}); character data {:x?}", r.chars[ch].name, crate::twins::drawing(), c.data);
    }
    let player = {
        let mut c = CREATED.lock().unwrap();
        let n = c.uploads;
        c.uploads += 1;
        let by_address = c.data.iter().find(|&&(d, _)| src.wrapping_sub(d) < ERP_SPAN).map(|&(_, p)| p);
        // From the second match on, the pictures may come from a buffer of
        // their own (not next to the character's data). Outfits reach GL at
        // their character's first draw: with players 5-8 (eight.rs tracks
        // whose character is drawn) that player's; else the n-th character
        // made, which depends on what each window sees first.
        let drawn = crate::twins::drawing().map(|p| if p as usize == local_player() { None } else { Some(p) });
        by_address.or(drawn).or_else(|| c.data.get(n).map(|&(_, p)| p))?
    };
    let player = player.unwrap_or(local_player() as u32);
    // Players 5-8 (their own models, eight.rs): twins.rs's colour rule.
    let look = if player >= 4 { crate::twins::colour_of(player, ch, player) } else { colour_of(player as usize, ch) };
    Some(Outfit { ch, player, variant: variant(ch, look, player) })
}

/// Character `ch` in colour `look` for `player`; None: its own colours.
pub fn variant(ch: usize, look: usize, player: u32) -> Option<Variant> {
    if matches!(recipes().chars.get(ch)?.looks.get(look), None | Some(Look::Original)) {
        return None;
    }
    Some(Variant { ch, look, player })
}

/// How many colours there are (the order colour numbers index).
pub fn colours() -> usize {
    recipes().order.len()
}

// ---- The recolouring.

/// One outfit pixel: index, cover (0..9 ninths), part, gray base (0..65535).
#[derive(Clone, Copy)]
struct Px {
    i: u32,
    cover: u8,
    part: u8,
    gray: u16,
}

/// Covered pixels per (character, its picture, width, height): worked out once.
static CACHE: Mutex<Option<HashMap<(usize, bool, u32, u32), std::sync::Arc<Vec<Px>>>>> = Mutex::new(None);

fn lum(px: &[u8], i: usize) -> f64 {
    0.3 * px[i * 4] as f64 + 0.59 * px[i * 4 + 1] as f64 + 0.11 * px[i * 4 + 2] as f64
}

/// HSV of a pixel: hue in degrees, saturation and value 0..1.
fn hsv(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let s = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
    if mx == mn {
        return (0.0, s, mx);
    }
    let d = mx - mn;
    let (rc, gc, bc) = ((mx - r) / d, (mx - g) / d, (mx - b) / d);
    let h = if r == mx {
        bc - gc
    } else if g == mx {
        2.0 + rc - bc
    } else {
        4.0 + gc - rc
    };
    ((h / 6.0).rem_euclid(1.0) * 360.0, s, mx)
}

/// One part's cover per pixel (0..9 ninths): the pixels its rules pick, specks
/// removed, small holes filled, edges softened.
fn part_mask(w: usize, h: usize, px: &[u8], size: f64, p: &Part) -> Vec<u8> {
    let k = w as f64 / size;
    let mut m = vec![0u8; w * h];
    let boxes = p.regions.iter().copied().chain(p.shapes.iter().map(Shape::bbox));
    for [x0, y0, x1, y1] in boxes {
        for y in (y0 * k).max(0.0) as usize..((y1 * k).min(h as f64) as usize) {
            for x in (x0 * k).max(0.0) as usize..((x1 * k).min(w as f64) as usize) {
                let (fx, fy) = (x as f64 / k, y as f64 / k);
                if !p.shapes.is_empty() && p.regions.is_empty() && !p.shapes.iter().any(|s| s.inside(fx, fy)) {
                    continue;
                }
                if p.exclude.iter().any(|s| s.inside(fx, fy)) {
                    continue;
                }
                let i = (y * w + x) * 4;
                if (px[i + 3] as f64) < p.amin * 255.0 {
                    continue;
                }
                let (hd, s, v) = hsv(px[i], px[i + 1], px[i + 2]);
                if p.vmin <= v
                    && v <= p.vmax
                    && p.smin <= s
                    && s <= p.smax
                    && p.hues.iter().any(|r| r.lo <= hd && hd <= r.hi && (r.vmax.is_none() || r.vmax.is_some_and(|m| v <= m) || r.smax.is_some_and(|m| s <= m)))
                {
                    m[y * w + x] = 1;
                }
            }
        }
    }
    let nb = |a: &[u8], x: usize, y: usize| -> u8 { (y - 1..=y + 1).map(|yy| a[yy * w + x - 1] + a[yy * w + x] + a[yy * w + x + 1]).sum() };
    // The outer pixel border keeps the picked pixels as they are.
    let mut out = m.clone();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            out[y * w + x] = (nb(&m, x, y) >= 5) as u8;
        }
    }
    for _ in 0..p.fill {
        let prev = out.clone();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                if prev[y * w + x] == 0 && nb(&prev, x, y) >= 5 {
                    out[y * w + x] = 1;
                }
            }
        }
    }
    let mut soft = vec![0u8; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let n = nb(&out, x, y);
            if out[y * w + x] != 0 || n >= 3 {
                soft[y * w + x] = n;
            }
        }
    }
    soft
}

/// The pixels `parts` cover in an RGBA image (sheet `size` points wide), with
/// their gray base.
fn prepare(parts: &[Part], size: f64, w: usize, h: usize, px: &[u8]) -> Vec<Px> {
    let masks: Vec<Vec<u8>> = parts.iter().map(|p| part_mask(w, h, px, size, p)).collect();
    let mut gray_of = Vec::new();
    for (p, m) in parts.iter().zip(&masks) {
        let (mut sum, mut n) = (0.0f64, 0u64);
        for i in 0..w * h {
            if m[i] == 9 {
                sum += lum(px, i) as f64;
                n += 1;
            }
        }
        let mean = ((sum / n.max(1) as f64) as f64).max(1.0);
        // Its brightness, smoothed if asked (a box blur over an integral image).
        let blurred: Option<Vec<f64>> = (p.smooth > 0.0).then(|| {
            let rad = ((p.blur * w as f64 / size) as usize).max(1);
            let mut integ = vec![0.0f64; (w + 1) * (h + 1)];
            for y in 0..h {
                let mut row = 0.0;
                for x in 0..w {
                    row += lum(px, y * w + x) as f64;
                    integ[(y + 1) * (w + 1) + x + 1] = integ[y * (w + 1) + x + 1] + row;
                }
            }
            (0..w * h)
                .map(|i| {
                    if m[i] == 0 {
                        return 0.0;
                    }
                    let (y, x) = (i / w, i % w);
                    let (y0, y1, x0, x1) = (y.saturating_sub(rad), (y + rad + 1).min(h), x.saturating_sub(rad), (x + rad + 1).min(w));
                    let s = integ[y1 * (w + 1) + x1] - integ[y0 * (w + 1) + x1] - integ[y1 * (w + 1) + x0] + integ[y0 * (w + 1) + x0];
                    (s / ((y1 - y0) * (x1 - x0)) as f64) as f64
                })
                .collect()
        });
        gray_of.push((mean, blurred));
    }
    let mut out = Vec::new();
    for i in 0..w * h {
        // The part that covers it most (the later one on a tie).
        let mut best: Option<(u8, usize)> = None;
        for (j, m) in masks.iter().enumerate() {
            if m[i] > 0 && best.map_or(true, |(a, _)| m[i] >= a) {
                best = Some((m[i], j));
            }
        }
        let Some((cover, j)) = best else { continue };
        let (p, (mean, blurred)) = (&parts[j], &gray_of[j]);
        let mut l = lum(px, i);
        if let Some(b) = blurred {
            l = l * (1.0 - p.smooth) + b[i] * p.smooth;
        }
        let g = match (p.gray_level, p.gamma) {
            (Some(gl), Some(gm)) => gl * (l.max(0.0) / mean).powf(gm),
            (Some(gl), None) => l * gl / mean,
            (None, _) => l,
        };
        out.push(Px { i: i as u32, cover, part: j as u8, gray: ((g / 255.0).clamp(0.0, 1.0) * 65535.0) as u16 });
    }
    out
}

fn hls_to_rgb(h: f64, l: f64, s: f64) -> [f64; 3] {
    if s == 0.0 {
        return [l; 3];
    }
    let m2 = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let m1 = 2.0 * l - m2;
    let v = |hue: f64| {
        let hue = hue.rem_euclid(1.0);
        if hue < 1.0 / 6.0 {
            m1 + (m2 - m1) * hue * 6.0
        } else if hue < 0.5 {
            m2
        } else if hue < 2.0 / 3.0 {
            m1 + (m2 - m1) * (2.0 / 3.0 - hue) * 6.0
        } else {
            m1
        }
    };
    [v(h + 1.0 / 3.0), v(h), v(h - 1.0 / 3.0)]
}

/// Paints `look` on the pixels `parts` cover (cached per key), in place.
fn paint(key: (usize, bool, u32, u32), parts: &[Part], size: f64, look: Look, px: &mut [u8]) {
    let (_, _, w, h) = key;
    let pixels = {
        let mut cache = CACHE.lock().unwrap();
        let cache = cache.get_or_insert_with(HashMap::new);
        cache.entry(key).or_insert_with(|| std::sync::Arc::new(prepare(parts, size, w as usize, h as usize, px))).clone()
    };
    for q in pixels.iter() {
        let l = q.gray as f64 / 65535.0;
        let col = match look {
            Look::Original => return,
            Look::Gray => [l; 3],
            Look::Tint { hue, sat, lift } => hls_to_rgb(hue / 360.0, (l * lift).min(0.92), sat * parts[q.part as usize].sat_scale),
        };
        let a = q.cover as f64 / 9.0;
        let i = q.i as usize * 4;
        for k in 0..3 {
            px[i + k] = (px[i + k] as f64 * (1.0 - a) + col[k] * 255.0 * a).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Texture `key` is a character's outfit.
pub fn is_outfit(key: u64) -> bool {
    recipes().chars.iter().any(|c| c.hash == key)
}

/// Works out the pixels outfit `key` covers ahead of its first `apply`
/// (texload.rs, on a thread), from its image as loaded.
pub fn prepare_outfit(key: u64, w: u32, h: u32, px: &[u8]) {
    let Some(ch) = recipes().chars.iter().position(|c| c.hash == key) else { return };
    let (c, at) = (&recipes().chars[ch], (ch, false, w, h));
    let have = |s: &Option<HashMap<_, _>>| s.as_ref().is_some_and(|m| m.contains_key(&at));
    if have(&CACHE.lock().unwrap()) {
        return;
    }
    let pixels = std::sync::Arc::new(prepare(&c.parts, c.size, w as usize, h as usize, px));
    CACHE.lock().unwrap().get_or_insert_with(HashMap::new).entry(at).or_insert(pixels);
}

/// Recolours an RGBA image of the outfit (any size) in place.
pub fn apply(v: Variant, w: u32, h: u32, px: &mut [u8]) {
    let r = recipes();
    let c = &r.chars[v.ch];
    let t = std::time::Instant::now();
    paint((v.ch, false, w, h), &c.parts, c.size, c.looks[v.look], px);
    println!("colors: P{} {} in {} ({} ms)", v.player + 1, c.name, r.order[v.look], t.elapsed().as_millis());
}

/// The character select sheet (all the characters' pictures), if any
/// character has a picture recipe.
pub fn art_hash() -> Option<u64> {
    recipes().chars.iter().find_map(|c| c.art.as_ref().map(|a| a.hash))
}

/// Paints character `ch`'s picture on the character select sheet (RGBA, any
/// size) in `colour`, in place. False: nothing to paint (its own colours).
pub fn apply_art(ch: usize, colour: usize, w: u32, h: u32, px: &mut [u8]) -> bool {
    let r = recipes();
    let Some(c) = r.chars.get(ch) else { return false };
    let (Some(art), Some(&look)) = (&c.art, c.looks.get(colour)) else { return false };
    if matches!(look, Look::Original) {
        return false;
    }
    paint((ch, true, w, h), &art.parts, art.size, look, px);
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn recipes_parse() {
        let r = super::recipes();
        assert_eq!(r.order.len(), 10);
        assert_eq!(r.chars.len(), 3);
        for c in &r.chars {
            assert_eq!(c.looks.len(), 10, "{}", c.name);
            assert!(matches!(c.looks[c.start], super::Look::Original), "{} starts in its own colours", c.name);
        }
    }

    /// REVS_RECOLOR=in.png,CHARACTER,COLOUR,out.png cargo test -- --ignored:
    /// recolours a texture file (to compare with the recipe tool's output).
    #[test]
    #[ignore]
    fn recolor_file() {
        let arg = std::env::var("REVS_RECOLOR").expect("REVS_RECOLOR=in.png,CHARACTER,COLOUR,out.png");
        let a: Vec<&str> = arg.split(',').collect();
        let r = super::recipes();
        let ch = r.chars.iter().position(|c| c.name.eq_ignore_ascii_case(a[1])).unwrap();
        let look = r.order.iter().position(|o| o.eq_ignore_ascii_case(a[2])).unwrap();
        let (w, h, mut px) = crate::textures::png_read(&std::fs::read(a[0]).unwrap()).unwrap();
        super::apply(super::Variant { ch, look, player: 0 }, w, h, &mut px);
        std::fs::write(a[3], crate::textures::png_write(w, h, &px)).unwrap();
    }

    /// Another window's colours: its own player's, and its COM picks (not
    /// for our player, whose colours stay ours); this window is player 1.
    #[test]
    fn sync_from_another_window() {
        super::on_sync(b"colors1\t1\t0=1,1=2,2=3\t2:0=7,0:0=4");
        assert_eq!(super::colour_of(1, 0), 1, "P2 Chris, as their window says");
        assert_eq!(super::colour_of(1, 2), 3, "P2 Wesker");
        assert_eq!(super::colour_of(2, 0), 7, "P3 (COM) Chris, picked on P2's window");
        assert_eq!(super::colour_of(0, 0), super::recipes().chars[0].start, "our own colour stays ours");
        let all = super::sync_payloads();
        let mine = String::from_utf8(all[0].clone()).unwrap();
        assert!(mine.starts_with("colors1\t0\t") && mine.contains("2:0=7"), "{mine}");
        // P3 is a person after all: their own colour. P2's colours are passed
        // on to the others; P3's, passed on to us, not.
        super::on_sync(b"colors1\tr2\t0=5\t");
        assert_eq!(super::colour_of(2, 0), 5, "P3 Chris: their own");
        let again = super::sync_payloads();
        assert_eq!(again.len(), 2, "only P2's passed on");
        assert!(String::from_utf8(again[1].clone()).unwrap().starts_with("colors1\tr1\t0=1,"));
        // Passed-on colours don't override what a window said itself.
        super::on_sync(b"colors1\tr1\t0=6\t");
        assert_eq!(super::colour_of(1, 0), 1);
        super::on_sync(b"garbage");
        super::on_sync(b"colors1\t9\t0=1\t");
    }

    /// Everybody in their own colour: COMs go around the people and the COMs
    /// before them, a picked colour moves nobody, and every window works out the same.
    #[test]
    fn coms_avoid_every_colour() {
        use super::{colour_in, Choices};
        // Chris 0 (Green 5), Jill 1 (Blue 0), Wesker 2 (Black 9).
        let all = |s: &Choices, local: usize| (0..4).map(|j| colour_in(s, j, s.lobby[j].unwrap(), local)).collect::<Vec<_>>();
        // You (Chris in Blue), then Jill, Chris, Jill: not Blue, and no repeats.
        let mut s = Choices { lobby: lobby(&[0, 1, 0, 1]), ..Choices::default() };
        s.saved.insert(0, 0);
        assert_eq!(all(&s, 0), [0, 1, 5, 2]);
        // COM 3 picked Red, as COM 1 has: nobody else changes.
        s.picked[3].insert(1, 1);
        assert_eq!(all(&s, 0), [0, 1, 5, 1]);
        // Two people (P1 Chris in Blue; P4 Jill, who never picked: Red, her
        // Blue being P1's) and COMs on P2 and P3: the same in both windows.
        let chars = lobby(&[0, 1, 1, 1]);
        let mut p4 = Choices { lobby: chars, ..Choices::default() };
        p4.remote[0].insert(0, 0);
        assert_eq!(all(&p4, 3), [0, 2, 3, 1]);
        let mut p1 = Choices { lobby: chars, ..Choices::default() };
        p1.saved.insert(0, 0);
        p1.remote[3].insert(1, 1);
        assert_eq!(all(&p1, 0), all(&p4, 3));
        // Two people who picked the same colour keep it.
        p1.remote[3].insert(1, 0);
        assert_eq!(all(&p1, 0), [0, 1, 2, 0]);
    }

    /// Colours player 1 picked for COMs, players 5-8 too.
    #[test]
    fn picked_for_coms() {
        use super::{colour_in, Choices};
        // P1 and P2 people (Chris: Green 5, Grey 6), then 6 COMs.
        let chars = [0, 0, 1, 2, 1, 2, 0, 1];
        let all = |s: &Choices, local: usize| (0..8).map(|j| colour_in(s, j, chars[j], local)).collect::<Vec<_>>();
        let unlike = |c: &[usize]| (0..8).all(|i| !c[..i].contains(&c[i]));
        let mut p1 = Choices { lobby: lobby(&chars), ..Choices::default() };
        p1.remote[1].insert(0, 6);
        let before = all(&p1, 0);
        assert!(unlike(&before), "{before:?}");
        // COM 5 (P7) gets COM 1's colour: nobody else changes.
        p1.picked[6].insert(0, before[2]);
        let now = all(&p1, 0);
        assert!((0..8).all(|j| now[j] == before[if j == 6 { 2 } else { j }]), "{now:?}");
        // Player 2 comes to wear it: both do, as picked.
        p1.remote[1].insert(0, before[2]);
        let now = all(&p1, 0);
        assert!(now[1] == before[2] && now[6] == before[2], "{now:?}");
        // Player 2's window works out the same.
        let mut p2 = Choices { lobby: lobby(&chars), ..Choices::default() };
        p2.remote[0].insert(0, now[0]);
        p2.saved.insert(0, before[2]);
        p2.picked[6].insert(0, before[2]);
        assert_eq!(all(&p2, 1), now);
        // Another character for that COM: its own colour again.
        p1.lobby[6] = Some(2);
        assert_eq!(super::fixed_in(&p1, 6, 2, 0), None);
    }

    /// The COMs keep their picked colours when people join, when a session
    /// starts and after it.
    #[test]
    fn coms_keep_their_colours() {
        use super::{seat, Choices};
        let mut s = Choices::default();
        s.coms[1].insert(0, 3);
        s.coms[7].insert(2, 3);
        seat(&mut s, 1);
        assert_eq!((s.picked[1].get(&0), s.picked[7].get(&2)), (Some(&3), Some(&3)), "two in one colour");
        // Two join: COM 1 is on the fourth row; there is no COM 7.
        seat(&mut s, 3);
        assert_eq!((s.picked[1].get(&0), s.picked[3].get(&0), s.picked[7].get(&2)), (None, Some(&3), None));
        super::forget_in(&mut s);
        assert_eq!(s.picked[3].get(&0), Some(&3), "the session starts");
        seat(&mut s, 1);
        assert_eq!((s.picked[1].get(&0), s.picked[7].get(&2)), (Some(&3), Some(&3)));
    }

    /// After the session nothing of the others' is left for Training's COMs.
    #[test]
    fn nothing_left_after_a_session() {
        use super::{colour_in, Choices};
        let chars = [0, 1, 0, 2, 1, 2, 0, 1];
        let all = |s: &Choices| (0..8).map(|j| colour_in(s, j, chars[j], 0)).collect::<Vec<_>>();
        let fresh = all(&Choices { lobby: lobby(&chars), ..Choices::default() });
        let mut s = Choices { lobby: lobby(&chars), ..Choices::default() };
        s.remote[1].insert(1, 8);
        s.remote_picks.insert((0, 6, 0), 3);
        s.picked[3].insert(2, 3);
        s.picked[6].insert(0, 7);
        assert_ne!(all(&s), fresh);
        super::forget_in(&mut s);
        assert!(s.lobby[4..].iter().all(Option::is_none) && s.lobby[..4] == lobby(&chars)[..4]);
        s.lobby = lobby(&chars);
        assert_eq!(all(&s), fresh);
        assert!((0..8).all(|i| !fresh[..i].contains(&fresh[i])), "{fresh:?}");
    }

    fn lobby(chars: &[usize]) -> [Option<usize>; 8] {
        std::array::from_fn(|i| chars.get(i).copied())
    }

    /// The later of two people in the same colour goes on to the next free
    /// one; LB / RB pass over what others wear.
    #[test]
    fn two_people_in_one_colour() {
        use super::{colour_in, step_free, Choices};
        let chars = lobby(&[0, 0]);
        let mut p2 = Choices { lobby: chars, ..Choices::default() };
        p2.remote[0].insert(0, 3);
        p2.saved.insert(0, 3);
        assert_eq!(colour_in(&p2, 1, 0, 1), 4, "P2 had player 1's colour");
        p2.remote[0].insert(0, 7);
        assert_eq!(colour_in(&p2, 1, 0, 1), 3, "theirs again");
        assert_eq!(step_free(3, 1, &[4, 5], 10), 6);
        assert_eq!(step_free(0, -1, &[9], 10), 8);
        assert_eq!(step_free(2, 1, &[], 10), 3);
    }

    #[test]
    fn colour_space() {
        let (h, s, v) = super::hsv(255, 0, 0);
        assert!((h - 0.0).abs() < 1e-3 && (s - 1.0).abs() < 1e-6 && (v - 1.0).abs() < 1e-6);
        let c = super::hls_to_rgb(0.0, 0.5, 1.0);
        assert!((c[0] - 1.0).abs() < 1e-6 && c[1].abs() < 1e-6 && c[2].abs() < 1e-6);
    }
}
