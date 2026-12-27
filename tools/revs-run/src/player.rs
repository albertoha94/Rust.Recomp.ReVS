//! The local player's state in a match, from the game's own player code
//! (`GM_CtrlMain_Player`), for the port's gameplay input.
//!
//! `GM_CtrlMain_Player::_Change_State(this, short state)` (0x13b5c8) switches
//! the player's state machine (move, aim, reload, dash, ...). The port notes
//! the last state. REVS_PLAYERLOG=1 also prints the HUD's input handlers,
//! reloads and equips as they run.

use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

pub const CHANGE_STATE: u32 = 0x13b5c8;
/// `GM_CtrlMain_Player::Main_Mission(this, GM_CtrlMain*)`: the player's step.
const MAIN_MISSION: u32 = 0x14d86c;
/// `GM_CtrlLyt_Input` (the match HUD's input, a static object) +0x24: the
/// buttons and gestures pressed this step, as the HUD's handlers set them
/// (`_HdlInput_*`; `Clear_Press` empties it); +0x28: those held down.
const INPUT_TRIG: u32 = 0x39299c + 0x24;
const INPUT_HELD: u32 = 0x39299c + 0x28;

/// Bits of the HUD's input word. The gun button aims, or fires while aiming;
/// "Post" lowers the gun; a tap on the move stick reloads; a double flick of
/// the stick back turns around.
pub const GUN: u32 = 0x80;
pub const POST: u32 = 0x10;
pub const EVENT: u32 = 0x20;
pub const RELOAD: u32 = 0x3000;
/// A double flick of the move stick, per direction (the stick handler's
/// directions 1-4). Back turns around; forward is Wesker's dash; left and
/// right dodge while aiming (`_State_AtkAimM` tests all four).
pub const FLICK_FORWARD: u32 = 0x4000;
pub const FLICK_BACK: u32 = 0x8000;
pub const FLICK_LEFT: u32 = 0x10000;
pub const FLICK_RIGHT: u32 = 0x20000;

/// Player states (`_Change_State`; `Main_Mission`'s switch at 0x14d940 runs
/// them): raising the gun (`_State_AtkAimS`), aiming (`_State_AtkAimM`),
/// aiming through the scope (`_State_AtkAimScope`: the Rocket Launcher; from
/// state 2 when player +0x94 is set), aiming on the move (`_State_AtkAimMove`),
/// firing (`_State_AtkMain`). States 4 and 5 fire (0x80, to state 6) and are
/// lowered by 0x10 (`0x143550` / `0x143400`) like state 2.
const MOVE: u16 = 0;
const AIM_START: u16 = 1;
const AIM: u16 = 2;
const AIM_SCOPE: u16 = 4;
const AIM_MOVE: u16 = 5;
const FIRE: u16 = 6;
/// `GM_CtrlMain_Player::_Check_ObjTouch(this, GM_CtrlMain*)`: what the player
/// stands at (items on the ground, doors, ladders, partners), and the only
/// place where the action button picks an item up. It runs in state 0 alone.
const CHECK_TOUCH: u32 = 0x14399c;
/// `GM_MisConduct` (a static object) +0x46: the step's event (main.rs
/// `event_now`), -1 for none; one set before the check leaves the check out.
const STEP_EVENT: u32 = 0x396564 + 0x46;
/// Player +0x64: steps left without the check (10 after a scripted event).
const TOUCH_WAIT: u32 = 0x64;
/// Research only (REVS_PLAYERLOG): reload, equip, the HUD layout's handlers.
const SET_AC_RELOAD: u32 = 0x154d64;
const EQUIP: u32 = 0x13b454;
const SET_EQUIP_CTG: u32 = 0x13b838;
const QUICK_EQP_MODE: u32 = 0x6cfe8;
const SET_EVE_BTN: u32 = 0x6b99c;
const HDL_PAD: u32 = 0x6bc54;
const HDL_KNIF: u32 = 0x6be08;
const HDL_GUN: u32 = 0x6beb0;
const HDL_EVE: u32 = 0x6bf58;
const HDL_POST: u32 = 0x6b880;
const HDL_SCOPE: u32 = 0x6b894;
const AIM_CANCEL: u32 = 0x13b6f0;
/// `GM_CtrlLyt_AC::SelectItem(this, n)`: the inventory selects grid item n
/// (-1: none; the grid is the case's items without the knife, in order).
const SELECT_ITEM: u32 = 0x953ac;
/// Research only: `LYT_Cmp_VirtualPad::_Set_InputPoint(this, Point2i&)`.
const PAD_POINT: u32 = 0x45164;
pub fn hooks() -> Vec<u32> {
    let mut v = vec![CHANGE_STATE, MAIN_MISSION, CHECK_TOUCH, crate::aim::SHOT, SELECT_ITEM, SET_AC_RELOAD, EQUIP, SET_EQUIP_CTG, QUICK_EQP_MODE, SET_EVE_BTN, HDL_PAD, HDL_KNIF, HDL_GUN, HDL_EVE, HDL_POST, HDL_SCOPE, AIM_CANCEL];
    if log() {
        v.extend(STATE_FNS.iter().map(|e| e.0));
        v.push(PAD_POINT);
    }
    v
}

/// Research only (REVS_PLAYERLOG): the state functions, to name the states.
const STATE_FNS: [(u32, &str); 38] = [
    (0x13c924, "_State_MvtPlay"),
    (0x13cb20, "_State_Obj_LadderDown"),
    (0x1405fc, "_State_DashAttack"),
    (0x1406a0, "_State_Team_HelpFromTrap"),
    (0x1407cc, "_State_Team_BeHelpedFromDying"),
    (0x140a98, "_State_Team_HelpFromDying"),
    (0x140e48, "_State_Obj_Equip"),
    (0x141294, "_State_Obj_SetFixItem"),
    (0x141548, "_State_Obj_FlyDown"),
    (0x141928, "_State_Obj_VerLadderClimb"),
    (0x141b6c, "_State_Obj_LadderClimb"),
    (0x141df4, "_State_Intrude"),
    (0x14219c, "_State_Wep_EqpRemove"),
    (0x1422f8, "_State_Down"),
    (0x142c6c, "_State_Damage"),
    (0x142ef4, "_State_StandReload"),
    (0x143044, "_State_AtkReload"),
    (0x14620c, "_State_AtkMain"),
    (0x146b8c, "_State_AtkAimE"),
    (0x146cd0, "_State_AtkAimScope"),
    (0x147cdc, "_State_AtkAimMove"),
    (0x1482f8, "_State_AtkAimM"),
    (0x148bc0, "_State_AtkAimS"),
    (0x148fac, "_State_Move"),
    (0x149c7c, "_State_Dash"),
    (0x14a574, "_State_Obj_Trap"),
    (0x14a9f4, "_State_Obj_KickTimeBonus"),
    (0x14abe0, "_State_Obj_DoorOpen"),
    (0x14b01c, "_State_Obj_LadderThrow"),
    (0x14b200, "_State_Obj_LadderStand"),
    (0x14b4a0, "_State_Wep_MNonToSAim"),
    (0x14b660, "_State_Wep_SAimToMNon"),
    (0x14b878, "_State_Wep_MNonToMAim"),
    (0x14ba94, "_State_Wep_MAimToMNon"),
    (0x14bcb4, "_State_Wep_MNonToMSta"),
    (0x14bef0, "_State_Wep_MStaToMNon"),
    (0x14c158, "_State_Respawn"),
    (0x14d3f0, "_State_HoldDamage"),
];

/// A press of E / A the game didn't look at. It looks for the button only in
/// the step of the press and only while the player stands or walks: pressed
/// during a stagger, a reload, a weapon swap or while the gun goes down, or in
/// the very step a hit lands, an item at the player's feet stayed there and a
/// second press took it. Such a press is kept until that is over, and `KEEP`
/// seconds more, for an item on the ground alone: it is given again once
/// "Pick up ...?" is up.
struct Press {
    at: Option<f64>,
}

impl Press {
    const KEEP: f64 = 1.0;
    /// The event of an item on the ground.
    const PICK_UP: u8 = 0;

    /// The states a press is kept through: walking, aiming, firing, reloading,
    /// staggered (0-9), weapon changes (13-19), turning around (28), equipping
    /// (32). The others have their own use for the button (doors, traps, melee)
    /// or end what the player was doing (down, ladders).
    fn keeps(state: u16) -> bool {
        matches!(state, 0..=9 | 13..=19 | 28 | 32)
    }

    /// Of these, the ones that end by themselves: the player can only wait, so
    /// the time doesn't count (a reload takes up to 2 s). With the gun up or on
    /// foot it does.
    fn waits(state: u16) -> bool {
        Self::keeps(state) && !matches!(state, MOVE | AIM | AIM_SCOPE | AIM_MOVE)
    }

    /// A player step. `event`: what the last step's prompt was for. True: the
    /// game gets the button now.
    fn step(&mut self, now: f64, state: u16, event: Option<u8>, pressed: bool) -> bool {
        if pressed {
            self.at = Some(now);
        }
        self.at = self.at.filter(|t| now - t <= Self::KEEP && Self::keeps(state));
        if Self::waits(state) {
            self.at = self.at.map(|_| now);
        }
        pressed || self.at.is_some() && state == MOVE && event == Some(Self::PICK_UP)
    }

    /// The game looked at the button.
    fn looked(&mut self) {
        self.at = None;
    }
}

static PRESS: Mutex<Press> = Mutex::new(Press { at: None });

#[derive(Default)]
struct State {
    /// The player object and its last state.
    state: Option<(u32, u16)>,
}

static STATE: Mutex<State> = Mutex::new(State { state: None });

fn log() -> bool {
    std::env::var_os("REVS_PLAYERLOG").is_some()
}

/// Research switches, at each player step:
/// - REVS_POKE=F:ADDR:VALUE[,...] (hex): a 32-bit write at presented frame F
///   (the first player step from then);
/// - REVS_SETHP=F:N[,F:N...]: the player's health set to N at frame F (to test healing);
/// - REVS_CASELOG=1: every 100 frames the gun slot and the case's items (item
///   param address, count, its first 0x20 bytes).
fn research(h: &Host, frame: u64, player: u32) {
    static ENV: OnceLock<(Vec<(u64, u32, u32)>, Vec<(u64, u16)>, bool, Option<u64>)> = OnceLock::new();
    let (pokes, set_hp, case_log, set_dying) = ENV.get_or_init(|| {
        let hex = |t: &str| u32::from_str_radix(t.trim_start_matches("0x"), 16).ok();
        let pokes = std::env::var("REVS_POKE").unwrap_or_default().split(',').filter_map(|p| {
            let mut it = p.split(':');
            Some((it.next()?.parse().ok()?, hex(it.next()?)?, hex(it.next()?)?))
        }).collect();
        let set_hp = std::env::var("REVS_SETHP").unwrap_or_default().split(',').filter_map(|v| {
            let (f, n) = v.split_once(':')?;
            Some((f.parse().ok()?, n.parse().ok()?))
        }).collect();
        // REVS_DYING=F: the dying flag set at frame F (only the flag: to test quick heal).
        let dying = std::env::var("REVS_DYING").ok().and_then(|v| v.parse().ok());
        (pokes, set_hp, std::env::var_os("REVS_CASELOG").is_some(), dying)
    });
    // Steps are 20 a second and frames up to 60: due since the last step.
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let last = LAST.swap(frame, Ordering::Relaxed);
    let due = |f: u64| last < f && f <= frame;
    for &(f, a, x) in pokes {
        if due(f) {
            h.wr32(a, x);
        }
    }
    for &(f, n) in set_hp {
        let ch = h.rd32(h.rd32(player) + 0x140);
        if due(f) && ch != 0 {
            h.wr32(ch + 0x22c, (h.rd32(ch + 0x22c) & 0xffff_0000) | n as u32);
        }
    }
    if let Some(f) = *set_dying {
        let ch = h.rd32(h.rd32(player) + 0x140);
        if due(f) && ch != 0 {
            h.wr8(ch + 0x22c + 0x97, 1);
            println!("player f{frame}: dying flag set");
        }
    }
    if *case_log && frame % 100 == 0 {
        let n = h.rd32(EQP_GUN);
        println!("case f{frame} gun slot {n:#x} item {:#x} state {:?}", if n != 0 { h.rd32(n + 8) } else { 0 }, state());
        for i in 0..10u32 {
            let node = SLOTS + i * SLOT_SIZE;
            let item = h.rd32(node + 8);
            if item != 0 {
                let b: Vec<String> = (0..0x20).map(|k| format!("{:02x}", h.rd8(item + k))).collect();
                println!("case f{frame} slot {i} item {item:#x} count {} [{}]", h.rd32(node + 12), b.join(" "));
            }
        }
    }
}

/// At the entry of a HOOKS function.
pub fn on_enter(h: &Host, c: &mut Cpu, frame: u64, addr: u32, r: [u32; 4]) {
    if addr == MAIN_MISSION {
        if CAUTION.swap(false, Ordering::Relaxed) {
            play_se(c, SE_CAUTION);
        }
        research(h, frame, r[0]);
        crate::aim::step(h, c, frame, r[0], r[1], state().unwrap_or(MOVE));
        crate::melee8::step(h, c, r[0], r[1]);
        if HEAL.swap(false, Ordering::Relaxed) {
            use_heal(h, c, frame, r[0], r[1]);
        }
        let held = HELD.load(Ordering::Relaxed);
        if held != 0 {
            h.wr32(INPUT_HELD, h.rd32(INPUT_HELD) | held);
        }
        test_grenades(h, r[0]);
        let dir = SWAP.swap(0, Ordering::Relaxed);
        if dir != 0 {
            swap_weapon(h, frame, r[0], dir);
        }
        crate::quick::step(h, c, frame, r[0], r[1]);
        let mut bits = PENDING.swap(0, Ordering::Relaxed);
        if PRESS.lock().unwrap().step(h.ui.now(), h.rd16(r[0] + 0x2a), crate::event_shown(), bits & EVENT != 0) {
            bits |= EVENT;
        }
        if bits != 0 {
            h.wr32(INPUT_TRIG, h.rd32(INPUT_TRIG) | bits);
            if log() {
                println!("player f{frame}: trig {bits:#x}");
            }
        }
        return;
    }
    if addr == CHECK_TOUCH {
        let skipped = h.rd8(STEP_EVENT) != 0xff || h.rd8(r[0] + TOUCH_WAIT) as i8 > 0;
        if !skipped && h.rd32(INPUT_TRIG) & EVENT != 0 {
            PRESS.lock().unwrap().looked();
        }
        return;
    }
    if addr == CHANGE_STATE {
        let st = r[1] as u16;
        let mut s = STATE.lock().unwrap();
        if log() && s.state != Some((r[0], st)) {
            println!("player f{frame}: {:#x} state {st}", r[0]);
        }
        s.state = Some((r[0], st));
        return;
    }
    if addr == crate::aim::SHOT {
        crate::aim::fire(h, frame, r[0]);
        return;
    }
    if addr == SELECT_ITEM {
        SELECTED.store(r[1] as i32, Ordering::Relaxed);
        return;
    }
    if !log() {
        return;
    }
    if let Some(&(_, n)) = STATE_FNS.iter().find(|e| e.0 == addr) {
        static LAST: Mutex<u32> = Mutex::new(0);
        let mut l = LAST.lock().unwrap();
        if *l != addr {
            println!("player f{frame}: runs {n}");
        }
        *l = addr;
        return;
    }
    if addr == PAD_POINT {
        let f = |o: u32| f32::from_bits(h.rd32(r[0] + o));
        let (cx, cy) = (h.rd32(r[0] + 0xa8) as i32, h.rd32(r[0] + 0xac) as i32);
        let (px, py) = (h.rd32(r[1]) as i32, h.rd32(r[1] + 4) as i32);
        println!(
            "player f{frame}: pad point ({px}, {py}) centre ({cx}, {cy}) b4 {} b8 {} bc {} c0 {} | last c4 {} c8 {} cc {} ce {} e8 {} ec {} f0 {} f4 {}",
            f(0xb4), f(0xb8), f(0xbc), f(0xc0), f(0xc4), f(0xc8),
            h.rd16(r[0] + 0xcc) as i16, h.rd16(r[0] + 0xce) as i16,
            h.rd32(r[0] + 0xe8), h.rd32(r[0] + 0xec), h.rd32(r[0] + 0xf0), h.rd32(r[0] + 0xf4)
        );
        return;
    }
    let name = match addr {
        SET_AC_RELOAD => "Set_AC_Reload",
        EQUIP => "Equip",
        SET_EQUIP_CTG => "Set_EquipCtg",
        QUICK_EQP_MODE => "Set_QuickEqpMode",
        SET_EVE_BTN => "Set_EveBtn",
        HDL_PAD => "HdlInput_Pad",
        HDL_KNIF => "HdlInput_KnifBtn",
        HDL_GUN => "HdlInput_GunBtn",
        HDL_EVE => "HdlInput_EveBtn",
        HDL_POST => "HdlInput_PostBtn",
        HDL_SCOPE => "HdlInput_ScopeBtn",
        AIM_CANCEL => "_Check_AimCancel",
        _ => return,
    };
    // The pad handler runs for every stick move: only its messages' kinds.
    if addr == HDL_PAD {
        static LAST: Mutex<u32> = Mutex::new(u32::MAX);
        let mut l = LAST.lock().unwrap();
        if *l == r[2] {
            return;
        }
        *l = r[2];
    }
    println!("player f{frame}: {name}({:#x}, {:#x}, {:#x}, {:#x})", r[0], r[1], r[2], r[3]);
}

/// The local player's last state (`_Change_State`), if a match has one.
pub fn state() -> Option<u16> {
    STATE.lock().unwrap().state.map(|s| s.1)
}

/// Whether `addr` is one of hooks().
pub fn is_hook(addr: u32) -> bool {
    static H: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    H.get_or_init(hooks).contains(&addr)
}

/// Bits for the HUD's input word, set at the player's next step.
static PENDING: AtomicU32 = AtomicU32::new(0);

/// Presses the game's own trigger bits (`INPUT_TRIG`) at the player's next step.
pub fn trigger(bits: u32) {
    PENDING.fetch_or(bits, Ordering::Relaxed);
}

/// Bits held down (`INPUT_HELD`) at every player step until changed.
static HELD: AtomicU32 = AtomicU32::new(0);

/// Holds these bits down from the player's next step on (0: none).
pub fn hold(bits: u32) {
    HELD.store(bits, Ordering::Relaxed);
}

/// The player has the gun up (raising it, aiming or firing).
pub fn aiming() -> bool {
    matches!(state(), Some(AIM_START | AIM | AIM_SCOPE | AIM_MOVE | FIRE))
}

/// The player can reload or use an item: standing, walking or aiming.
pub fn ready() -> bool {
    matches!(state(), Some(MOVE | AIM | AIM_SCOPE | AIM_MOVE))
}

/// The gun is on its way up, or a shot is not over: `ready` in a moment.
pub fn nearly_ready() -> bool {
    matches!(state(), Some(AIM_START | FIRE))
}

/// The player can fire (aiming, or between shots).
pub fn can_fire() -> bool {
    matches!(state(), Some(AIM | AIM_SCOPE | AIM_MOVE | FIRE))
}

/// `GM_CtrlParam` (a static object) is also the player's attaché case
/// (`BioVS_GameAttacheCase`): 10 item slots (`Bio4_ItemNode`, 0x2c bytes:
/// prev, next, item, count) from +4; +0x1c4 the slot of the gun in hand,
/// +0x1c8 the knife's (`GetEqpWeapon` 0 / 1).
pub const CASE: u32 = 0x392288;
pub const SLOTS: u32 = CASE + 4;
pub const SLOT_SIZE: u32 = 0x2c;
pub const EQP_GUN: u32 = CASE + 0x1c4;
const EQP_KNIFE: u32 = CASE + 0x1c8;
/// Player +0x15c: the slot to equip next (`GM_CtrlMain_Player::Equip` sets
/// it; -2: none waiting).
const EQUIP_REQ: u32 = 0x15c;
const NO_REQ: u32 = 0xffff_fffe;

/// Weapon swap waiting for the player's next step: +1 next, -1 previous.
static SWAP: AtomicI32 = AtomicI32::new(0);

/// Takes the next (+1) or previous (-1) main weapon out at the player's next step.
pub fn swap(dir: i32) {
    SWAP.store(dir.signum(), Ordering::Relaxed);
}

/// REVS_GRENADES=N (test): every N steps grenades come to your hand (5 of them
/// when they run out), when the game would take a weapon swap.
fn test_grenades(h: &Host, player: u32) {
    static EVERY: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    static STEPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let Some(every) = *EVERY.get_or_init(|| std::env::var("REVS_GRENADES").ok()?.parse().ok().filter(|&n| n > 0)) else { return };
    if STEPS.fetch_add(1, Ordering::Relaxed) < every || !matches!(state(), Some(MOVE | AIM)) || h.rd32(player + EQUIP_REQ) != NO_REQ {
        return;
    }
    STEPS.store(0, Ordering::Relaxed);
    let thrown = |i: &u32| {
        let item = h.rd32(SLOTS + i * SLOT_SIZE + 8);
        item != 0 && h.rd8(item + 0xc) == 0 && h.rd8(item + 0xe) == 1
    };
    if let Some(i) = (0..10).find(thrown) {
        let count = SLOTS + i * SLOT_SIZE + 12;
        h.wr32(count, h.rd32(count).max(5));
        h.wr32(player + EQUIP_REQ, i);
    }
}

/// The slots holding a main weapon, in case order: a weapon (item type,
/// +0xc, 0) that isn't thrown (+0xe 0: grenades) and isn't the knife.
fn main_weapons(h: &Host) -> Vec<u32> {
    let knife = h.rd32(EQP_KNIFE);
    (0..10)
        .filter(|i| {
            let node = SLOTS + i * SLOT_SIZE;
            let item = h.rd32(node + 8);
            item != 0 && node != knife && h.rd8(item + 0xc) == 0 && h.rd8(item + 0xe) == 0
        })
        .collect()
}

/// Asks the game to equip the main weapon after (dir 1) or before (-1) the
/// one in hand, the way the quick-equip ring does (`Equip`: the slot index
/// into +0x15c), when standing or aiming and no other equip is waiting.
/// With something else in hand (grenades) either way gives the first main
/// weapon (the starting handgun).
fn swap_weapon(h: &Host, frame: u64, player: u32, dir: i32) {
    if !matches!(state(), Some(MOVE | AIM)) || h.rd32(player + EQUIP_REQ) != NO_REQ {
        return;
    }
    let list = main_weapons(h);
    let held = h.rd32(EQP_GUN).wrapping_sub(SLOTS) / SLOT_SIZE;
    // Something else in hand (a grenade): back to the first main weapon,
    // the starting handgun.
    let to = match list.iter().position(|&i| i == held) {
        Some(_) if list.len() < 2 => return,
        Some(at) => list[(at as i32 + dir).rem_euclid(list.len() as i32) as usize],
        None => match list.first() {
            Some(&first) => first,
            None => return,
        },
    };
    h.wr32(player + EQUIP_REQ, to);
    if log() {
        println!("player f{frame}: swap slot {held} -> {to} (of {list:?})");
    }
}

/// The inventory's selected grid item (`SelectItem`; -1: none).
static SELECTED: AtomicI32 = AtomicI32::new(-1);

/// The case slots the inventory grid shows, in order: every item but the knife.
fn grid_slots(h: &Host) -> Vec<u32> {
    let knife = h.rd32(EQP_KNIFE);
    (0..10)
        .filter(|i| {
            let node = SLOTS + i * SLOT_SIZE;
            node != knife && h.rd32(node + 8) != 0
        })
        .collect()
}

/// The inventory grid's place of the item in hand (gun or grenades).
pub fn equipped_grid_index(h: &Host) -> Option<usize> {
    let held = h.rd32(EQP_GUN).wrapping_sub(SLOTS) / SLOT_SIZE;
    grid_slots(h).iter().position(|&i| i == held)
}

/// The item selected in the inventory is used, not equipped: not a weapon
/// (item type, +0xc, not 0: the spray, herbs...). Its first command then
/// says "Use".
pub fn selected_is_usable(h: &Host) -> bool {
    let Ok(n) = usize::try_from(SELECTED.load(Ordering::Relaxed)) else { return false };
    let Some(&slot) = grid_slots(h).get(n) else { return false };
    let item = h.rd32(SLOTS + slot * SLOT_SIZE + 8);
    item != 0 && h.rd8(item + 0xc) != 0
}

/// `Bio4_Sound::PlaySE(this, id, volume)` and the game's one `Bio4_Sound`.
const PLAY_SE: u32 = 0x256f4;
const SOUND: u32 = 0x391d90;
/// `SND_VS_SE_CAUTION`: the game's "can't do that" sound (the inventory plays
/// it for a command that isn't allowed).
pub const SE_CAUTION: u32 = 6;

pub(crate) fn play_se(c: &mut Cpu, id: u32) {
    crate::guest_call(c, PLAY_SE, &[SOUND, id, 100, u32::MAX]);
}

/// The error sound waiting for the player's next step.
static CAUTION: AtomicBool = AtomicBool::new(false);

/// Plays the game's error sound (at the player's next step).
pub fn caution() {
    CAUTION.store(true, Ordering::Relaxed);
}

/// Something is in hand to aim with: the gun slot holds an item. After the
/// last grenade is thrown it holds none, and the game's aim then goes wrong.
pub fn has_weapon(h: &Host) -> bool {
    let node = h.rd32(EQP_GUN);
    node != 0 && h.rd32(node + 8) != 0
}

/// A quick heal waiting for the player's next step.
static HEAL: AtomicBool = AtomicBool::new(false);

/// Uses the best healing item in the case (at the player's next step).
pub fn quick_heal() {
    HEAL.store(true, Ordering::Relaxed);
}

/// `BioVS_GameAttacheCase::UseItem(case, GM_CtrlMain*, Bio4_ItemNode*, 0)`,
/// what the inventory's Use button calls (`_HdlPressUseEquipBtn`).
pub const USE_ITEM: u32 = 0x111f84;
/// Healing items by the item id (`Bio4_ItemParam` +2), best first: First Aid
/// Spray and the G+R herb heal fully, G+G 1300, Green 600 (the game's
/// healing table, `Bio4_ItemInfo::GetHealing`; the red herb alone heals
/// nothing). Item type (+0xc) 2 is a healing item.
const HEAL_ORDER: [(u16, &str); 4] = [(0x31, "First Aid Spray"), (0x2c, "G+R herb"), (0x2f, "G+G herb"), (0x28, "green herb")];

/// The player's health and its most (`GM_CtrlMain_Player::Heal`): the
/// character object (player +0 -> +0x140) keeps it at +0x22c; the most is in
/// its parameter table (+0x2dc -> +4), entry (+0x24c) of 30 bytes, at +4.
fn health(h: &Host, player: u32) -> Option<(u16, u16)> {
    let ch = h.rd32(h.rd32(player) + 0x140);
    let table = h.rd32(ch + 0x2dc);
    if ch == 0 || table == 0 {
        return None;
    }
    let max = h.rd16(h.rd32(table + 4) + h.rd8(ch + 0x24c) as u32 * 30 + 4);
    Some((h.rd16(ch + 0x22c), max))
}

/// `GM_ObjP_ChState::Check_isDying` (0xfa2b8): a byte at +0x97 of the
/// character's state block (+0x22c, where health is), set by `Set_DyingFlg`.
fn dying(h: &Host, player: u32) -> bool {
    let ch = h.rd32(h.rd32(player) + 0x140);
    ch != 0 && h.rd8(ch + 0x22c + 0x97) != 0
}

/// Uses the first healing item of HEAL_ORDER in the case, standing or aiming;
/// with none, or at full health (nothing to heal: the item is kept), the
/// error sound.
fn use_heal(h: &Host, c: &mut Cpu, frame: u64, player: u32, ctrl: u32) {
    if !matches!(state(), Some(MOVE | AIM)) {
        return;
    }
    // Dying (down, waiting for a partner's help): no healing items, as in the game.
    if dying(h, player) {
        if log() {
            println!("player f{frame}: quick heal: dying, nothing used");
        }
        play_se(c, SE_CAUTION);
        return;
    }
    let hp = health(h, player);
    if log() {
        println!("player f{frame}: quick heal, health {hp:?}");
    }
    if hp.is_some_and(|(now, max)| now >= max) {
        play_se(c, SE_CAUTION);
        return;
    }
    let slot = HEAL_ORDER.iter().find_map(|&(id, name)| {
        (0..10).map(|i| SLOTS + i * SLOT_SIZE).find(|&node| {
            let item = h.rd32(node + 8);
            item != 0 && h.rd8(item + 0xc) == 2 && h.rd16(item + 2) == id && h.rd32(node + 12) > 0
        }).map(|node| (node, name))
    });
    match slot {
        Some((node, name)) => {
            let r = crate::guest_call(c, USE_ITEM, &[CASE, ctrl, node, 0]);
            if log() {
                println!("player f{frame}: quick heal: {name} (slot {:#x}) -> {r}", node);
            }
        }
        None => play_se(c, SE_CAUTION),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: Option<u8> = Some(Press::PICK_UP);

    #[test]
    fn a_press_while_staggered_takes_the_item_afterwards_once() {
        let mut p = Press { at: None };
        // Hit: the game gets the press and doesn't look at it.
        assert!(p.step(1.00, 9, None, true));
        assert!(!p.step(1.05, 9, None, false));
        // On its feet: nothing until the prompt is up, then the button.
        assert!(!p.step(1.40, MOVE, None, false));
        assert!(p.step(1.45, MOVE, ITEM, false));
        p.looked();
        assert!(!p.step(1.50, MOVE, ITEM, false));
    }

    #[test]
    fn a_press_the_game_looked_at_is_over() {
        let mut p = Press { at: None };
        assert!(p.step(1.0, MOVE, None, true));
        p.looked();
        assert!(!p.step(1.05, MOVE, ITEM, false));
    }

    #[test]
    fn a_long_reload_does_not_lose_the_press() {
        let mut p = Press { at: None };
        p.step(1.0, 8, None, true);
        for k in 1..50 {
            assert!(!p.step(1.0 + k as f64 * 0.05, 8, None, false));
        }
        assert!(!p.step(3.5, MOVE, None, false));
        assert!(p.step(3.55, MOVE, ITEM, false));
    }

    #[test]
    fn a_kept_press_is_for_items_only_and_not_for_long() {
        let mut p = Press { at: None };
        p.step(1.0, AIM, None, true);
        // A door's prompt, then too late.
        assert!(!p.step(1.5, MOVE, Some(2), false));
        assert!(!p.step(2.1, MOVE, ITEM, false));
        // Down, a door or a trap: forgotten.
        for state in [10, 11, 26, 27, 33] {
            p.step(3.0, 9, None, true);
            p.step(3.05, state, None, false);
            assert!(!p.step(3.1, MOVE, ITEM, false));
        }
    }
}
