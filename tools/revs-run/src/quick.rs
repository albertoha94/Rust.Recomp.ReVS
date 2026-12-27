//! The quick inventory: hold RB (Space) to see the game's own quick-equip
//! list, pick with the right stick (mouse or wheel), let go to use it.
//!
//! The game opens this list with a finger on the weapon circle
//! (`GM_CtrlLyt_QuickEqp`): 9 places, the case's slots 1-9 without the item in
//! hand; letting go on one equips the weapon, reloads with the ammo or uses the
//! item, 5 steps later. The port keeps its places, pictures, order and rules,
//! but draws the list itself (gfx.rs `Ui`) and asks the game's own functions
//! directly: at once on letting go, items that can't be used now dark, with the
//! port's selection box and a line with the item's name and what it does.
//!
//! - `step` (each player step, 20 a second) reads the case and uses the item
//!   that was picked;
//! - input.rs (`quick_inventory`) opens it, moves the box and closes it;
//! - `ui` draws it, and the key under the weapon circle while it is closed.
//!
//! REVS_QUICKLOG=1 prints what it shows and does.

use crate::gfx::{label_width, Ui};
use crate::lang::{pick, Word};
use crate::notice::Scheme;
use crate::textures::Sheet;
use crate::{player, Cpu, Host};
use std::collections::HashMap;
use std::sync::Mutex;

/// `GM_CtrlLyt_Input` (the HUD's input, player.rs): +0x4 its layout (the HUD
/// takes presses while it is visible), +0x24 this step's presses, +0x39 it is
/// switched off.
const HUD: u32 = 0x39299c;
const HUD_TRIG: u32 = HUD + 0x24;
const HUD_OFF: u32 = HUD + 0x39;
/// The inventory (`GM_CtrlLyt_AC`, a static object) +8: its layout.
const INVENTORY_LAYOUT: u32 = 0x392c58 + 8;
/// A part's visible flag (lyt.rs).
const VISIBLE: u32 = 0x51;
/// `Bio4_ItemInfo`, the one object; `GetItemIconId(id)`, `IsItemCountable(id)`,
/// `GetItemName(id)` (UTF-16, in the language of the texts loaded).
const ITEM_INFO: u32 = 0x390c88;
const GET_ICON: u32 = 0x20b68;
const IS_COUNTABLE: u32 = 0x24314;
const GET_NAME: u32 = 0x243c8;
/// `BioVS_GameAttacheCase::IsCombineItem(node, node)`: with ammo and the gun
/// in hand: it is its ammo and there is room in it. `::IsHealingItem(item)`.
const IS_COMBINE: u32 = 0x111868;
const IS_HEALING: u32 = 0x110cd4;
/// The case +0x20c / +0x20e: the player's health and its most, as the game's
/// own list reads them (`0x154928`, `0x154934`).
const HEALTH: u32 = player::CASE + 0x20c;
const HEALTH_MAX: u32 = player::CASE + 0x20e;
/// `GM_CtrlMain_Player::Equip(slot)`: 0 if another one is waiting.
const EQUIP: u32 = 0x13b454;
/// The character is dead (`0xef214`), or down waiting for help (`Check_isDying`).
const IS_DEAD: u32 = 0xef214;
const IS_DYING: u32 = 0xfa2b8;
const CH_STATE: u32 = 0x22c;
/// The match's event (`GM_CtrlMain_Happening`, `GM_CtrlMain` +0x60) can forbid
/// healing: its rule's +2 has a bit for each player (`GetTarget(peer)`), and
/// +0x18 is on. The peer is the network object's +0x11f0, or +0x11ec if -1.
const HAPPENING: u32 = 0x60;
const GET_TARGET: u32 = 0x1871c0;
const GET_NETWORK: u32 = 0x74058;

/// The list's places and the weapon circle (centres, landscape points), and a
/// place's size.
const COLS: [f32; 3] = [346.0, 399.0, 452.0];
const ROWS: [f32; 3] = [93.0, 146.0, 199.0];
const HAND: (f32, f32) = (452.0, 40.0);
const SIZE: f32 = 46.0;
/// The selection box on the circle: clear of the health bar above it.
const HAND_BOX: [f32; 4] = [431.5, 23.5, 41.0, 38.0];
/// The mouse's cursor: points per count, and where it can go.
const MOUSE_SPEED: f32 = 320.0 / 1080.0;
const AREA: [f32; 4] = [323.0, 17.0, 475.0, 222.0];
/// The right stick held: the box moves again after this long, then every
/// REPEAT (seconds).
const DELAY: f64 = 0.25;
const REPEAT: f64 = 0.1;
/// Flying out of the circle and back (seconds).
const OUT: f64 = 0.15;
const BACK: f64 = 0.12;
/// The marked disc's size; how solid a dark item and an empty place are.
const MARK: f32 = 1.22;
const DARK: f32 = 0.5;
const EMPTY: f32 = 0.45;

/// Reload (the others are the inventory's words, actions.rs).
const RELOAD: Word = ["Reload", "Recharger", "Recargar", "装弹", "裝彈"];

fn place(i: usize) -> (f32, f32) {
    (COLS[i % 3], ROWS[i / 3])
}

/// What an item is for (its type, `Bio4_ItemParam` +0xc).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Use {
    Equip,
    Reload,
    Heal,
    Use,
}

/// An item of the case, by its slot and what is in it.
type Id = (u32, u32);

#[derive(Clone, PartialEq, Debug)]
struct Item {
    id: Id,
    kind: Use,
    /// Its picture (its place on the sheet), and how many (None: not counted).
    icon: Option<[f32; 4]>,
    count: Option<u32>,
    /// It can be used now.
    ready: bool,
    name: String,
}

/// The case as the last player step saw it.
#[derive(Clone, Default)]
struct Seen {
    places: [Option<Item>; 9],
    /// The name of the item in hand.
    hand: String,
    /// The HUD takes presses; the player is up (not down, not dead).
    hud: bool,
    up: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By {
    Pad,
    Keys,
}

#[derive(Default)]
struct List {
    seen: Seen,
    /// Open, and by which device: it stays in charge until it closes.
    open: Option<By>,
    since: f64,
    /// The item the box is on (None: the circle).
    at: Option<Id>,
    point: (f32, f32),
    dir: (i32, i32),
    again: f64,
    /// Closing: since when, the places as they were, the chosen one (it stays).
    closing: Option<(f64, [Option<Item>; 9], Option<usize>)>,
    /// To use at the player's next step, and for how many steps to try.
    wanted: Option<(Id, u32)>,
    names: HashMap<(u8, u32), String>,
}

static LIST: Mutex<Option<List>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut List) -> T) -> T {
    f(LIST.lock().unwrap().get_or_insert_with(List::default))
}

fn logging() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("REVS_QUICKLOG").is_some())
}

/// Where the box goes from `from` (None: the circle) in direction `dir`:
/// ahead, favouring what is in line. The circle can be gone back to. From the
/// circle no direction is dead: with nothing that way, the nearest item.
fn next(ready: &[bool; 9], from: Option<usize>, dir: (i32, i32)) -> Option<usize> {
    let l = ((dir.0 * dir.0 + dir.1 * dir.1) as f32).sqrt();
    if l == 0.0 {
        return from;
    }
    let (dx, dy) = (dir.0 as f32 / l, dir.1 as f32 / l);
    let at = |p: Option<usize>| p.map_or(HAND, place);
    let (fx, fy) = at(from);
    let items = || (0..9).filter(|&i| ready[i]).map(Some);
    let ahead = items().chain(from.map(|_| None)).filter(|&p| p != from).filter_map(|p| {
        let (ex, ey) = (at(p).0 - fx, at(p).1 - fy);
        let ahead = ex * dx + ey * dy;
        (ahead > 4.0).then(|| (ahead + 2.0 * (ex * dy - ey * dx).abs(), p))
    });
    if let Some((_, p)) = ahead.min_by(|a, b| a.0.total_cmp(&b.0)) {
        return p;
    }
    if from.is_some() {
        return from;
    }
    let far = |p: &Option<usize>| (at(*p).0 - fx).hypot(at(*p).1 - fy);
    items().min_by(|a, b| far(a).total_cmp(&far(b))).flatten()
}

/// The wheel: `n` items on (or back), through the circle and round.
fn turn(ready: &[bool; 9], from: Option<usize>, n: i32) -> Option<usize> {
    let stops: Vec<Option<usize>> = std::iter::once(None).chain((0..9).filter(|&i| ready[i]).map(Some)).collect();
    let at = stops.iter().position(|&s| s == from).unwrap_or(0) as i32;
    stops[(at + n).rem_euclid(stops.len() as i32) as usize]
}

/// Where the box goes with the mouse's point at `p`: the circle, an item that
/// can be used, or it stays.
fn under(ready: &[bool; 9], from: Option<usize>, p: (f32, f32)) -> Option<usize> {
    let on = |c: (f32, f32)| (p.0 - c.0).abs() <= SIZE / 2.0 && (p.1 - c.1).abs() <= SIZE / 2.0;
    if on(HAND) {
        return None;
    }
    (0..9).find(|&i| ready[i] && on(place(i))).or(from)
}

impl List {
    fn ready(&self) -> [bool; 9] {
        std::array::from_fn(|i| self.seen.places[i].as_ref().is_some_and(|p| p.ready))
    }

    /// The box's place. An item that is gone, or can't be used any more, has
    /// lost it: it is on the circle.
    fn marked(&self) -> Option<usize> {
        let id = self.at?;
        self.seen.places.iter().position(|p| p.as_ref().is_some_and(|p| p.id == id && p.ready))
    }

    /// Puts the box there; true if it moved.
    fn mark(&mut self, to: Option<usize>) -> bool {
        let moved = to != self.marked();
        self.at = to.and_then(|i| self.seen.places[i].as_ref()).map(|p| p.id);
        moved
    }

    fn step(&mut self, now: f64, dir: (i32, i32), mouse: (f32, f32), wheel: i32) -> bool {
        let (ready, from) = (self.ready(), self.marked());
        if from.is_none() {
            self.at = None;
        }
        let mut to = from;
        if dir != (0, 0) && (dir != self.dir || now >= self.again) {
            self.again = now + if dir != self.dir { DELAY } else { REPEAT };
            to = next(&ready, to, dir);
        }
        self.dir = dir;
        if wheel != 0 {
            to = turn(&ready, to, -wheel);
        }
        if to != from {
            // The mouse goes on from there.
            self.point = to.map_or(HAND, place);
        }
        if mouse != (0.0, 0.0) {
            self.point.0 = (self.point.0 + mouse.0 * MOUSE_SPEED).clamp(AREA[0], AREA[2]);
            self.point.1 = (self.point.1 + mouse.1 * MOUSE_SPEED).clamp(AREA[1], AREA[3]);
            to = under(&ready, to, self.point);
        }
        self.mark(to)
    }
}

/// The game's sound for a move in a menu.
const SE_MOVE: u32 = 9;

pub fn is_open() -> bool {
    with(|l| l.open.is_some())
}

pub fn opened_by() -> Option<By> {
    with(|l| l.open)
}

/// Where the cursor is, while the list is open by the keyboard (the menus'
/// one is drawn there: input.rs).
pub fn cursor() -> Option<(f32, f32)> {
    with(|l| (l.open == Some(By::Keys)).then_some(l.point))
}

/// The player is up: the list can stay open (a hit doesn't close it).
pub fn can_stay() -> bool {
    with(|l| l.seen.up)
}

/// RB or Space went down in play. (Down or dead, or the HUD switched off: the
/// game's error sound.)
pub fn open(by: By, now: f64) -> bool {
    with(|l| {
        if !l.seen.up || !l.seen.hud {
            if logging() {
                println!("quick: can't open (up {}, HUD {})", l.seen.up, l.seen.hud);
            }
            player::caution();
            return false;
        }
        if logging() {
            println!("quick: opened by {by:?}: {:?}, in hand {:?}", l.seen.places.iter().map(|p| p.as_ref().map(|p| (p.name.as_str(), p.count, p.ready))).collect::<Vec<_>>(), l.seen.hand);
        }
        (l.open, l.since, l.at, l.point, l.dir, l.closing, l.wanted) = (Some(by), now, None, HAND, (0, 0), None, None);
        true
    })
}

/// The box's moves this pass: the right stick's direction, the mouse's counts,
/// the wheel's notches.
pub fn moves(now: f64, dir: (i32, i32), mouse: (f32, f32), wheel: i32) {
    let moved = with(|l| {
        let moved = l.step(now, dir, mouse, wheel);
        if moved && logging() {
            println!("quick: box on {:?}", l.marked().map(|i| (i, l.seen.places[i].as_ref().map(|p| p.name.clone()))));
        }
        moved
    });
    if moved {
        crate::split::sound(SE_MOVE);
    }
}

/// Closes the list; `take`: the item the box is on is used.
pub fn close(take: bool, now: f64, why: &str) {
    with(|l| {
        if l.open.take().is_none() {
            return;
        }
        let chosen = l.marked().filter(|_| take);
        l.wanted = chosen.and_then(|i| l.seen.places[i].as_ref()).map(|p| (p.id, TRIES));
        if logging() {
            println!("quick: closed ({why}), use {:?}", chosen.and_then(|i| l.seen.places[i].as_ref()).map(|p| (p.name.as_str(), p.kind)));
        }
        l.closing = Some((now, l.seen.places.clone(), chosen));
        l.at = None;
    });
}

/// Play is over or covered: nothing of the list stays, nothing is used later.
pub fn drop_all() {
    with(|l| (l.open, l.closing, l.wanted, l.at) = (None, None, None, None));
}

/// How many player steps a reload or a healing item waits for the gun to be up
/// or the shot to be over (a second).
const TRIES: u32 = 20;

/// REVS_GIVE=F:SLOT:ID:COUNT[,...] (test): at frame F the case's slot holds this
/// item (`Bio4_ItemInfo::SearchItem`; ID 0: nothing).
fn give(h: &Host, c: &mut Cpu, frame: u64) {
    const SEARCH_ITEM: u32 = 0x20aa4;
    static WANTED: std::sync::OnceLock<Mutex<Vec<[u64; 4]>>> = std::sync::OnceLock::new();
    let wanted = WANTED.get_or_init(|| {
        let v = std::env::var("REVS_GIVE").unwrap_or_default();
        Mutex::new(v.split(',').filter_map(|e| e.split(':').map(|n| n.trim().parse().ok()).collect::<Option<Vec<u64>>>()?.try_into().ok()).collect())
    });
    wanted.lock().unwrap().retain(|&[at, slot, id, count]| {
        if frame < at {
            return true;
        }
        let node = player::SLOTS + slot.min(9) as u32 * player::SLOT_SIZE;
        let item = if id == 0 { 0 } else { crate::guest_call(c, SEARCH_ITEM, &[ITEM_INFO, id as u32]) };
        h.wr32(node + 8, item);
        h.wr32(node + 12, count as u32);
        println!("REVS_GIVE: f{frame} slot {slot}: item {id} x {count}");
        false
    });
}

/// At the start of a player step (`GM_CtrlMain_Player::Main_Mission`):
/// `p` the player, `main` the `GM_CtrlMain`.
pub fn step(h: &Host, c: &mut Cpu, frame: u64, p: u32, main: u32) {
    give(h, c, frame);
    let mut names = with(|l| std::mem::take(&mut l.names));
    let seen = read(h, c, p, main, &mut names);
    if logging() {
        static HP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let hp = (h.rd16(HEALTH) as u32) << 16 | h.rd16(HEALTH_MAX) as u32;
        let was = HP.swap(hp, std::sync::atomic::Ordering::Relaxed);
        if was != hp {
            println!("quick: f{frame} health {} -> {} of {}", was >> 16, hp >> 16, hp & 0xffff);
        }
    }
    let wanted = with(|l| {
        l.names = names;
        l.seen = seen.clone();
        l.wanted.take()
    });
    let Some((id, left)) = wanted else { return };
    let item = seen.places.iter().flatten().find(|p| p.id == id);
    let (did, again) = match item {
        Some(i) if i.ready && seen.up => use_item(h, c, p, main, i),
        _ => (false, false),
    };
    if again && left > 0 {
        with(|l| l.wanted = Some((id, left - 1)));
        return;
    }
    if logging() {
        println!("quick: f{frame} slot {} {}", id.0, if did { "used" } else { "can't be used" });
    }
    if !did {
        player::play_se(c, player::SE_CAUTION);
    }
}

/// Uses the item as the game's list does (`GM_CtrlLyt_QuickEqp::Frame`):
/// (done, or to be tried again at the next step).
fn use_item(h: &Host, c: &mut Cpu, p: u32, main: u32, i: &Item) -> (bool, bool) {
    let press = |bits: u32| h.wr32(HUD_TRIG, h.rd32(HUD_TRIG) | bits);
    match i.kind {
        // Lowers the gun, then equips: as soon as the player can.
        Use::Equip => {
            press(player::POST);
            (crate::guest_call(c, EQUIP, &[p, i.id.0]) != 0, false)
        }
        Use::Reload if player::nearly_ready() => (false, true),
        Use::Reload if player::ready() => {
            press(player::RELOAD);
            (true, false)
        }
        Use::Heal | Use::Use if player::nearly_ready() => (false, true),
        Use::Heal | Use::Use if player::ready() => {
            let node = player::SLOTS + i.id.0 * player::SLOT_SIZE;
            (crate::guest_call(c, player::USE_ITEM, &[player::CASE, main, node, 0]) != 0, false)
        }
        _ => (false, false),
    }
}

fn read(h: &Host, c: &mut Cpu, p: u32, main: u32, names: &mut HashMap<(u8, u32), String>) -> Seen {
    let on = |at: u32| h.rd32(at) != 0 && h.rd8(h.rd32(at) + VISIBLE) != 0;
    let ch = h.rd32(h.rd32(p) + 0x140);
    let mut seen = Seen { hud: on(HUD + 4) && h.rd8(HUD_OFF) == 0 && !on(INVENTORY_LAYOUT), ..Seen::default() };
    // (Health gone: the character falls for some steps before the game says so.)
    seen.up = ch != 0 && h.rd16(ch + CH_STATE) as i16 > 0 && crate::guest_call(c, IS_DEAD, &[ch]) & 0xff == 0 && crate::guest_call(c, IS_DYING, &[ch + CH_STATE]) & 0xff == 0;
    let hand = h.rd32(player::EQP_GUN);
    let slot_of = |node: u32| node.wrapping_sub(player::SLOTS) / player::SLOT_SIZE;
    let hand_item = if hand != 0 { h.rd32(hand + 8) } else { 0 };
    if hand_item != 0 {
        seen.hand = name(h, c, h.rd16(hand_item + 2) as u32, names);
    }
    let slots = (1..10).filter(|&s| hand_item == 0 || s != slot_of(hand));
    for (at, slot) in slots.take(9).enumerate() {
        let node = player::SLOTS + slot * player::SLOT_SIZE;
        let item = h.rd32(node + 8);
        if item == 0 {
            continue;
        }
        let what = h.rd16(item + 2) as u32;
        let kind = match h.rd8(item + 0xc) {
            0 => Use::Equip,
            1 => Use::Reload,
            2 => Use::Heal,
            _ => Use::Use,
        };
        let ready = seen.up
            && match kind {
                Use::Equip | Use::Use => true,
                Use::Reload => hand_item != 0 && crate::guest_call(c, IS_COMBINE, &[player::CASE, node, hand]) & 0xff != 0,
                Use::Heal => (h.rd16(HEALTH) as i16) < h.rd16(HEALTH_MAX) as i16 && crate::guest_call(c, IS_HEALING, &[player::CASE, item]) & 0xff != 0 && !healing_forbidden(h, c, main),
            };
        let icon = icon_of(c, what);
        let count = (crate::guest_call(c, IS_COUNTABLE, &[ITEM_INFO, what]) & 0xff != 0).then(|| h.rd16(node + 12) as i16).filter(|&n| n >= 0);
        seen.places[at] = Some(Item {
            id: (slot, what),
            kind,
            icon,
            count: count.map(|n| (n as u32).min(999)),
            ready,
            name: name(h, c, what, names),
        });
    }
    seen
}

fn healing_forbidden(h: &Host, c: &mut Cpu, main: u32) -> bool {
    let event = h.rd32(main + HAPPENING);
    let rule = if event != 0 { h.rd32(event) } else { 0 };
    if rule == 0 {
        return false;
    }
    let net = crate::guest_call(c, GET_NETWORK, &[]);
    let peer = match h.rd32(net + 0x11f0) {
        u32::MAX => h.rd32(net + 0x11ec),
        p => p,
    };
    h.rd8(rule + 2) as u32 & crate::guest_call(c, GET_TARGET, &[event, peer]) != 0 && h.rd8(event + 0x18) != 0
}

/// Item `what`'s picture on the items' sheet.
pub(crate) fn icon_of(c: &mut Cpu, what: u32) -> Option<[f32; 4]> {
    let icon = crate::guest_call(c, GET_ICON, &[ITEM_INFO, what]) as i32;
    (icon >= 0).then(|| [(icon % 10 * 50) as f32, (icon / 10 * 50) as f32, 50.0, 50.0])
}

/// The game's name of item `what`, in its language.
pub(crate) fn name(h: &Host, c: &mut Cpu, what: u32, names: &mut HashMap<(u8, u32), String>) -> String {
    let key = (crate::lang::in_use(h), what);
    if let Some(n) = names.get(&key) {
        return n.clone();
    }
    let at = crate::guest_call(c, GET_NAME, &[ITEM_INFO, what]);
    let units: Vec<u16> = (0..64).map(|i| if at == 0 { 0 } else { h.rd16(at + 2 * i) }).take_while(|&u| u != 0).collect();
    let n = String::from_utf16_lossy(&units).replace(['\r', '\n'], " ").trim().to_string();
    names.insert(key, n.clone());
    n
}

/// Colours of the port's plates and texts (actions.rs).
const INK: [f32; 3] = [0.02, 0.07, 0.07];
const TEAL: [f32; 4] = [0.33, 0.78, 0.68, 1.0];
const TEAL_HI: [f32; 4] = [0.66, 0.97, 0.88, 1.0];
const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];

fn square(c: (f32, f32), size: f32) -> [f32; 4] {
    [c.0 - size / 2.0, c.1 - size / 2.0, size, size]
}

/// One place: its disc, the item's picture and digits. `on`: the box is on it.
fn draw_place(ui: &mut Vec<Ui>, c: (f32, f32), item: Option<&Item>, on: bool, a: f32) {
    use crate::matchscr::pic;
    let dark = item.is_some_and(|i| !i.ready);
    let a = a * if item.is_none() { EMPTY } else if dark { DARK } else { 1.0 };
    let light = |l: [f32; 3], a: f32| [l[0], l[1], l[2], a];
    ui.push(pic(Sheet::Hud, [465.0, 47.0, 46.0, 46.0], square(c, SIZE), [1.0, 1.0, 1.0, a]));
    let (size, disc) = if on { (SIZE * MARK, light([1.0; 3], a)) } else { (SIZE, light([0.7; 3], a * 0.8)) };
    ui.push(pic(Sheet::Plates, [340.0, 7.0, 46.0, 46.0], square(c, size), disc));
    let Some(item) = item else { return };
    if let Some(src) = item.icon {
        ui.push(pic(Sheet::Items, src, square(c, 50.0), light(if dark { [0.45, 0.5, 0.5] } else { [1.0; 3] }, a)));
    }
    if let Some(n) = item.count {
        for (k, d) in [n / 100, n / 10 % 10, n % 10].into_iter().enumerate() {
            let at = [c.0 - 3.0 + 7.0 * k as f32, c.1 + 6.0, 9.0, 13.0];
            ui.push(pic(Sheet::Digits, [291.0 + 9.0 * d as f32, 3.0, 9.0, 13.0], at, light(if dark { [0.55, 0.6, 0.6] } else { [1.0; 3] }, a)));
        }
    }
}

/// The line under the list: the item's name and what letting go does.
/// `px`: the picture's pixels per point (small: larger text).
fn name_line(ui: &mut Vec<Ui>, name: &str, act: Option<&str>, px: f32) {
    if name.is_empty() {
        return;
    }
    let size = if px < 1.5 { 16.0 } else { 13.0 };
    let (h, y) = (size + 5.0, 228.0);
    let parts: Vec<(&str, [f32; 4])> = std::iter::once((name, WHITE)).chain(act.into_iter().flat_map(|a| [("  -  ", TEAL), (a, TEAL_HI)])).collect();
    let w = parts.iter().map(|p| label_width(p.0, size)).sum::<f32>() + 12.0;
    let x = 476.0 - w;
    ui.push(Ui::Rect([x, y, w, h], [INK[0], INK[1], INK[2], 0.62]));
    ui.push(Ui::Rect([x, y + h - 1.0, w, 1.0], TEAL_HI));
    let mut at = x + 6.0;
    for (text, colour) in parts {
        ui.push(Ui::Label((at, y + h / 2.0 - 0.5), text.to_string(), size, colour));
        at += label_width(text, size);
    }
}

fn act(kind: Use) -> &'static str {
    match kind {
        Use::Equip => crate::actions::Act::Equip.label(),
        Use::Reload => pick(&RELOAD),
        Use::Heal | Use::Use => crate::actions::Act::Use.label(),
    }
}

/// What to draw in play: the list, or its key under the weapon circle.
pub fn ui(now: f64, scheme: Scheme, px: f32) -> Vec<Ui> {
    with(|l| {
        let mut ui = Vec::new();
        if l.open.is_some() {
            let t = ((now - l.since) / OUT).clamp(0.0, 1.0) as f32;
            let out = 1.0 - (1.0 - t) * (1.0 - t);
            let at = |i: usize| (HAND.0 + (place(i).0 - HAND.0) * out, HAND.1 + (place(i).1 - HAND.1) * out);
            let marked = l.marked();
            // (The marked one last: its disc is larger.)
            for i in (0..9).filter(|&i| Some(i) != marked).chain(marked) {
                draw_place(&mut ui, at(i), l.seen.places[i].as_ref(), Some(i) == marked, 0.35 + 0.65 * t);
            }
            ui.push(Ui::Selection(marked.map_or(HAND_BOX, |i| square(at(i), SIZE)), 1.0));
            match marked.and_then(|i| l.seen.places[i].as_ref()) {
                Some(p) => name_line(&mut ui, &p.name, Some(act(p.kind)), px),
                None => name_line(&mut ui, &l.seen.hand, None, px),
            }
            return ui;
        }
        if let Some((since, places, chosen)) = &l.closing {
            let t = 1.0 - ((now - since) / BACK) as f32;
            if t > 0.0 {
                let out = 1.0 - (1.0 - t) * (1.0 - t);
                for i in (0..9).filter(|&i| Some(i) != *chosen) {
                    let at = (HAND.0 + (place(i).0 - HAND.0) * out, HAND.1 + (place(i).1 - HAND.1) * out);
                    draw_place(&mut ui, at, places[i].as_ref(), false, 0.5);
                }
                if let Some(i) = *chosen {
                    draw_place(&mut ui, place(i), places[i].as_ref(), true, 1.0);
                }
                return ui;
            }
            l.closing = None;
        }
        // Its key, as F1 and Esc under "?" and pause.
        let (name, w, h) = match scheme {
            Scheme::Controller(kind) => (kind.pill("RB"), 17.0, 11.0),
            Scheme::Keyboard => ("Space", (label_width("Space", 10.0) + 6.0).max(17.0), 14.0),
        };
        crate::actions::keycap(&mut ui, name, [HAND.0 - w / 2.0, 67.0 - h / 2.0, w, h]);
        ui
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [bool; 9] = [true; 9];

    fn list(ready: &[bool]) -> List {
        let mut l = List { open: Some(By::Pad), point: HAND, ..List::default() };
        for (i, &r) in ready.iter().enumerate() {
            l.seen.places[i] = Some(Item { id: (i as u32 + 1, 100 + i as u32), kind: Use::Equip, icon: None, count: None, ready: r, name: format!("{i}") });
        }
        l
    }

    #[test]
    fn the_stick_steps_to_the_next_item() {
        // From the circle: down is the item under it, left the nearest that way.
        assert_eq!(next(&ALL, None, (0, 1)), Some(2));
        assert_eq!(next(&ALL, None, (-1, 0)), Some(1));
        assert_eq!(next(&ALL, None, (-1, 1)), Some(1));
        // Inside the list.
        assert_eq!(next(&ALL, Some(4), (0, 1)), Some(7));
        assert_eq!(next(&ALL, Some(4), (1, 0)), Some(5));
        assert_eq!(next(&ALL, Some(4), (-1, 0)), Some(3));
        assert_eq!(next(&ALL, Some(4), (-1, -1)), Some(0));
        // Up from the last column: back to the circle. At an edge it stays.
        assert_eq!(next(&ALL, Some(2), (0, -1)), None);
        assert_eq!(next(&ALL, Some(6), (-1, 0)), Some(6));
        assert_eq!(next(&ALL, Some(8), (0, 1)), Some(8));
    }

    #[test]
    fn no_direction_is_dead_from_the_circle() {
        for dir in [(1, 0), (0, -1), (1, -1), (1, 1), (-1, -1), (0, 1), (-1, 0), (-1, 1)] {
            assert!(next(&ALL, None, dir).is_some(), "{dir:?}");
            let one = std::array::from_fn(|i| i == 6);
            assert_eq!(next(&one, None, dir), Some(6), "{dir:?}");
            assert_eq!(next(&[false; 9], None, dir), None);
        }
    }

    #[test]
    fn dark_items_and_empty_places_are_passed_over() {
        let some = std::array::from_fn(|i| matches!(i, 0 | 3 | 6));
        assert_eq!(next(&some, None, (0, 1)), Some(0));
        assert_eq!(next(&some, Some(0), (1, 0)), None);
        assert_eq!(turn(&some, None, 1), Some(0));
        assert_eq!(turn(&some, Some(0), 1), Some(3));
        assert_eq!(turn(&some, Some(6), 1), None);
        assert_eq!(turn(&some, None, -1), Some(6));
        assert_eq!(turn(&[false; 9], None, 1), None);
        // The mouse over a dark item: the box stays where it was.
        assert_eq!(under(&some, Some(0), place(1)), Some(0));
        assert_eq!(under(&some, Some(0), place(3)), Some(3));
        assert_eq!(under(&some, Some(0), HAND), None);
        assert_eq!(under(&some, Some(3), (372.5, 146.0)), Some(3));
    }

    #[test]
    fn a_held_stick_repeats() {
        let mut l = list(&ALL);
        assert!(l.step(0.0, (0, 1), (0.0, 0.0), 0) && l.marked() == Some(2));
        assert!(!l.step(0.24, (0, 1), (0.0, 0.0), 0));
        assert!(l.step(0.25, (0, 1), (0.0, 0.0), 0) && l.marked() == Some(5));
        assert!(!l.step(0.34, (0, 1), (0.0, 0.0), 0));
        assert!(l.step(0.351, (0, 1), (0.0, 0.0), 0) && l.marked() == Some(8));
        // Let go, the box stays; another direction counts at once.
        assert!(!l.step(0.4, (0, 0), (0.0, 0.0), 0) && l.marked() == Some(8));
        assert!(l.step(0.41, (-1, 0), (0.0, 0.0), 0) && l.marked() == Some(7));
    }

    #[test]
    fn the_mouse_moves_the_cursor() {
        let mut l = list(&ALL);
        // 1 count, 1 pixel at 1080p: 53 points are 179 counts.
        assert!(!l.step(0.0, (0, 0), (0.0, 80.0), 0) && l.marked().is_none());
        assert!(l.step(0.0, (0, 0), (0.0, 99.0), 0) && l.marked() == Some(2));
        // It can't leave the list, so it comes back at once.
        l.step(0.0, (0, 0), (9000.0, 9000.0), 0);
        assert_eq!((l.marked(), l.point), (Some(8), (AREA[2], AREA[3])));
        assert!(l.step(0.0, (0, 0), (-179.0, 0.0), 0) && l.marked() == Some(7));
        // The wheel, then the mouse from there.
        assert!(l.step(0.0, (0, 0), (0.0, 0.0), 1) && l.marked() == Some(6));
        assert_eq!(l.point, place(6));
    }

    #[test]
    fn the_box_stays_on_its_item() {
        let mut l = list(&ALL);
        l.mark(Some(3));
        // The case moves up: the same item, another place.
        l.seen.places.rotate_left(1);
        assert_eq!(l.marked(), Some(2));
        // It can't be used any more, or it is gone: the circle.
        l.seen.places[2].as_mut().unwrap().ready = false;
        assert_eq!(l.marked(), None);
        l.seen.places[2] = None;
        assert_eq!(l.marked(), None);
        assert!(!l.step(0.0, (0, 0), (0.0, 0.0), 0) && l.at.is_none());
    }

    #[test]
    fn reload_in_every_language() {
        crate::lang::tests::check(&RELOAD);
    }
}
