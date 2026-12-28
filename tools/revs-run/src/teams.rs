//! Teams of 3 and 4, chosen on the Match screen (matchscr.rs). Nothing here
//! acts outside a Team match, or in 2 against 2 except `pays_nothing`: a
//! computer player gets nothing for hitting or killing its own partner, as a
//! person never did (the user's rule, 2026-12-27).
//!
//! The game knows pairs: `BioVS_Protocol::GetTeamMate` answers one partner,
//! looked for among players 1-4. The team byte of each player's record is the
//! one source of truth: the port writes it for all 8 (`each_frame`) and
//! answers the game's questions about partners from it:
//! - "the" partner (panel, arrow, giving, combo, helped out of a trap): one
//!   who needs help, else the nearest;
//! - "is this my partner?" (a hit's report, the marks' colours, the Happening's
//!   targets, a downed player in reach, mines): the one asked about;
//! - all partners: hidden from the game's own loops over the boxes while they
//!   run (aiming, the melee's area), the combo message, the Recover Happening.
//!
//! As in the original's pairs, until the user decides (each in one place):
//! - explosions hurt partners: the game's own `RangeDamage`, untouched
//!   (`RANGE_DAMAGE` is only looked at for the log);
//! - the team's combo ends with any partner's death: the game's own message,
//!   sent to all partners (`COMBO_SENT`);
//! - the start places: the game's, by the player's number.
//!
//! REVS_TEAM_LOG=1 prints who helps, heals and gives to whom, blasts on
//! partners and the computer players' targets.

use crate::{Cpu, Host};
use revs_analyze::eight::{OBJBOX_B1, OBJBOX_W1, RECORDS, RECORD_SIZE};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// Players in a team, as chosen: 2 to 4.
static SIZE: AtomicU32 = AtomicU32::new(2);
pub fn size() -> u32 {
    SIZE.load(Relaxed)
}
pub fn set_size(n: u32) {
    SIZE.store(n.clamp(2, 4), Relaxed);
}
/// A Team match with more than two in a team.
pub fn big() -> bool {
    size() > 2 && crate::eight::team() && crate::eight::layout()
}
fn log() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_TEAM_LOG").is_some())
}
fn frame(h: &Host) -> u64 {
    h.gfx.as_ref().map_or(0, |g| g.frames)
}

/// The teams a match starts with: the first `size` players against the rest.
pub const fn first(size: u32) -> [u8; 8] {
    let mut t = [1; 8];
    let mut p = 0;
    while p < size as usize {
        t[p] = 0;
        p += 1;
    }
    t
}

/// The teams with `size` in each: the first `people` players keep theirs (one
/// too many: the last of them go to the other), computer players fill A,
/// then B.
pub fn resized(was: [u8; 8], people: u32, size: u32) -> [u8; 8] {
    let mut t = [1; 8];
    let mut have = [0; 2];
    for p in 0..2 * size as usize {
        let want = if p < people as usize { was[p].min(1) } else { 0 };
        t[p] = if have[want as usize] < size { want } else { 1 - want };
        have[t[p] as usize] += 1;
    }
    t
}

/// The team byte of player `p`'s record.
const fn byte_at(p: u32) -> u32 {
    RECORDS + 4 + RECORD_SIZE * p
}
fn byte(h: &Host, proto: u32, p: u32) -> u8 {
    h.rd8(proto + byte_at(p))
}

/// Players 5-8's teams as player 1's window sent them (a guest's window): in
/// the lobby with each message (matchscr.rs), for the match in its records.
static SENT: Mutex<Option<[u8; 4]>> = Mutex::new(None);
/// Everyone's team, a bit each (1: B), for the lobby's message.
pub fn bits(t: [u8; 8]) -> u8 {
    (0..8).fold(0, |b, p| b | (t[p] & 1) << p)
}
/// The lobby's message has them (`bits`).
pub fn told(bits: u8) {
    *SENT.lock().unwrap() = Some([4, 5, 6, 7].map(|p| bits >> p & 1));
}
/// The session is over.
pub fn forget() {
    *SENT.lock().unwrap() = None;
}
/// They came with LoadData (eight.rs).
pub fn came(h: &Host, proto: u32) {
    *SENT.lock().unwrap() = Some([4, 5, 6, 7].map(|p| byte(h, proto, p).min(1)));
}
/// Players 5-8's teams, for the port's own screens.
pub fn of_bots(chosen: [u8; 8]) -> [u8; 4] {
    let mine = [4, 5, 6, 7].map(|p| chosen[p as usize]);
    if crate::split::child().is_none() { mine } else { SENT.lock().unwrap().unwrap_or(mine) }
}

/// Writes players 5-8's team bytes (1-4's are the game's: Training's list or
/// the session's).
pub fn give(h: &Host, proto: u32) {
    if !big() || proto == 0 || crate::split::child().is_some() {
        return;
    }
    for (p, t) in (4..).zip(of_bots(crate::matchscr::chosen_teams())) {
        h.wr8(proto + byte_at(p), t);
    }
}

fn protocol(h: &Host, c: &mut Cpu) -> u32 {
    match crate::msg8::protocol() {
        0 => {
            let net = crate::guest_call(c, crate::eight::NET_INSTANCE, &[]);
            if net != 0 {
                give(h, net + 4);
                net + 4
            } else {
                0
            }
        }
        p => p,
    }
}
const OWN: u32 = 0x11e8;
const ACTING: u32 = 0x11ec;
const CTRL: u32 = 0x11e4;
fn own(h: &Host, proto: u32) -> u32 {
    h.rd32(proto + OWN)
}
fn acting(h: &Host, proto: u32) -> u32 {
    match h.rd32(proto + ACTING) {
        u32::MAX => own(h, proto),
        p => p,
    }
}
/// The box of player `p` in the window of player `own`.
fn box_of(p: u32, own: u32) -> u32 {
    if p == own { 0 } else if p > own { p } else { p + 1 }
}
fn object(h: &Host, proto: u32, p: u32) -> u32 {
    let ctrl = h.rd32(proto + CTRL);
    let boxes = if ctrl == 0 { 0 } else { h.rd32(ctrl + 0x44) };
    if boxes == 0 { 0 } else { h.rd32(boxes + OBJBOX_W1 + 4 * box_of(p, own(h, proto))) }
}

fn same(h: &Host, proto: u32, a: u32, b: u32) -> bool {
    mates(a, b, crate::eight::players(), |p| byte(h, proto, p))
}
/// Two of the match's `n` players, on one team.
fn mates(a: u32, b: u32, n: u32, team: impl Fn(u32) -> u8) -> bool {
    a != b && a < n && b < n && team(a) == team(b)
}
fn partners(h: &Host, proto: u32, p: u32) -> impl Iterator<Item = u32> + '_ {
    (0..crate::eight::players()).filter(move |&q| same(h, proto, p, q))
}

fn pos(h: &Host, o: u32) -> [f32; 3] {
    [0, 1, 2].map(|k| f32::from_bits(h.rd32(o + crate::melee8::POS + 4 * k)))
}
fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}
/// An object in a trap (`GM_ObjP_ChState::Set_TrapFlg`).
const TRAP_FLAG: u32 = crate::melee8::STATE + 0xa8;
fn down(h: &Host, o: u32) -> bool {
    o != 0 && h.rd8(o + crate::melee8::DYING) != 0
}
/// Down, or held by a trap.
fn needs(h: &Host, o: u32) -> bool {
    down(h, o) || o != 0 && h.rd8(o + TRAP_FLAG) == 1
}
fn alive(h: &Host, o: u32) -> bool {
    o != 0 && (h.rd16(o + crate::melee8::STATE) as i16 > 0 || down(h, o))
}

/// The partner of `p` the game means: in need, then alive, then nearest.
fn partner(h: &Host, proto: u32, p: u32) -> Option<u32> {
    let me = object(h, proto, p);
    let at = if me == 0 { [0.0; 3] } else { pos(h, me) };
    let list = partners(h, proto, p).map(|q| {
        let o = object(h, proto, q);
        (q, needs(h, o), alive(h, o), if o == 0 || me == 0 { f32::MAX } else { far(at, pos(h, o)) })
    });
    pick(list)
}
/// (player, in need, alive, how far): the one that counts.
fn pick(list: impl Iterator<Item = (u32, bool, bool, f32)>) -> Option<u32> {
    list.min_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.3.total_cmp(&b.3))).map(|e| e.0)
}

// ---- The game's questions ----

const MATE_OF: u32 = 0x75c30;
const MATE: u32 = 0x775dc;
/// `GetTeamMate`'s callers that ask about one player (where they go on).
const HURT_BY: u32 = 0x79cb8;
const MARK: u32 = 0x14e4fc;
const TARGET: u32 = 0x187214;
const TARGET_OBJ: u32 = 0x187ae4;
const TOUCH: u32 = 0x143d5c;
/// Its callers that show the one partner: the same one while nobody needs help.
const SHOWN: [u32; 3] = [0x4a084, 0x4a16c, 0x1808bc];

/// `GM_ObjBase::Check_LookParts` / `Check_ComLookParts` (r1: the boxes),
/// `GM_CtrlMain_ObjBox::Check_isAllObjAreaIn` (r0).
const LOOK: u32 = 0xf954c;
const COM_LOOK: u32 = 0xf975c;
const AREA: u32 = 0x139364;

const PARTNER_HANDLER: u32 = 0x15071c;
const IS_VS_PARTNER: u32 = 0x8fc18;
const RPC_TOUCH: u32 = 0x13bf14;
const RPC_TOUCH_ASK: u32 = 0x143cec;
const RPC_IDX: u32 = 0x75af4;
/// In `_Check_ObjTouch`: player 4's bit of the answer above is looked at.
const FOURTH: u32 = 0x143f94;
const CHANGE_STATE: u32 = 0x13b5c8;
const TO_HELP: [u32; 2] = [0x145010, 0x1458a0];
/// The player object: whom it helps.
const HELPS: u32 = 0x5a;
const SEND: u32 = 0xa1c90;
const COMBO_SENT: u32 = 0x791a8;
const RECOVER: u32 = 0x187024;
const RECOVER_PARTNER: u32 = 0x187528;
const RECOVER_OTHERS: [u32; 3] = [0x1874e8, 0x1874c8, 0x18746c];
const RECOVER_BEGIN: u32 = 0x1874fc;
const RECOVER_OBJECT: u32 = 0x186f34;
const AI_TARGETS: u32 = 0x16f884;
const HEAL_ALLY: u32 = 0x12f864;
/// `GM_CtrlMain_Player::Heal` asks who is near; `Get_CtrlEveHandler`.
const HEAL_WHOM: u32 = 0x13c5d0;
const MY_HANDLER: u32 = 0x15066c;
const RESCUE_ALLY: u32 = 0x12f6e0;
const RANGE_DAMAGE: u32 = 0xf3b14;
/// `SetBeHelpedFromDying` of another player (r2: who helps, r3: who is helped,
/// among the others) and of yours (r2).
const RPC_HELPED: u32 = 0x14eea8;
const HELPED: u32 = 0x13c3c4;
const GIVE: u32 = 0x96a0c;

pub const HOOKS: [u32; 18] = [RPC_HELPED, HELPED, MATE_OF, MATE, LOOK, COM_LOOK, AREA, PARTNER_HANDLER, IS_VS_PARTNER, RPC_TOUCH, RPC_IDX, CHANGE_STATE, SEND, RECOVER, AI_TARGETS, HEAL_ALLY, RESCUE_ALLY, RANGE_DAMAGE];

/// The game's own function runs inside ours.
static INSIDE: AtomicBool = AtomicBool::new(false);
/// The player (5-8) who has player 4's bit in `_Check_ObjTouch`.
static FOR_FOURTH: AtomicU32 = AtomicU32::new(0);

/// At the entry of a HOOKS function; true: the game's own is skipped.
pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) -> bool {
    if log() && (matches!(addr, HEAL_ALLY | RESCUE_ALLY | RANGE_DAMAGE | RPC_HELPED | HELPED) || addr == MATE_OF && c.r[14] == HURT_BY) {
        note(h, c, addr);
    }
    if !big() || INSIDE.load(Relaxed) {
        return false;
    }
    match addr {
        MATE_OF => {
            let (proto, p) = (c.r[0], c.r[1]);
            let asked = match c.r[14] {
                HURT_BY => Some(crate::msg8::sender(c.r[13], h.rd8(h.rd32(c.r[13] + 0x80)) as u32)),
                MARK | TARGET_OBJ => Some(c.r[4]),
                TARGET => Some(c.r[6]),
                _ => None,
            };
            c.r[0] = match asked {
                Some(q) => if same(h, proto, p, q) { q } else { u32::MAX },
                None => partner(h, proto, p).unwrap_or(u32::MAX),
            };
            if c.r[14] == RECOVER_BEGIN {
                // The Happening heals the other team.
                let (this, ctrl, of) = (c.r[10], c.r[8], h.rd32(c.r[4] + 8));
                let much = h.rd32(h.rd32(c.r[4]) + 8);
                let (them, answer) = ((0..crate::eight::players()).filter(|&q| q != of && !same(h, proto, of, q)).collect::<Vec<_>>(), c.r[0]);
                recover(h, c, proto, this, ctrl, much, &them);
                c.r[0] = answer;
            }
            true
        }
        MATE => {
            let (proto, lr) = (c.r[0], c.r[14]);
            let p = acting(h, proto);
            c.r[0] = if lr == TOUCH {
                // (melee8.rs leaves all partners out.)
                u32::MAX
            } else if SHOWN.contains(&lr) {
                partners(h, proto, p).find(|&q| needs(h, object(h, proto, q))).or_else(|| partners(h, proto, p).next()).unwrap_or(u32::MAX)
            } else {
                partner(h, proto, p).unwrap_or(u32::MAX)
            };
            if lr == GIVE && log() {
                println!("teams: P{} gives an item to P{} f{}", p + 1, c.r[0].wrapping_add(1), frame(h));
            }
            true
        }
        LOOK | COM_LOOK | AREA => {
            let boxes = if addr == AREA { c.r[0] } else { c.r[1] };
            let proto = protocol(h, c);
            if proto == 0 || boxes == 0 {
                return false;
            }
            let me = own(h, proto);
            let hidden: Vec<(u32, u8)> = partners(h, proto, acting(h, proto)).map(|q| boxes + OBJBOX_B1 + box_of(q, me)).map(|a| (a, h.rd8(a))).collect();
            hidden.iter().for_each(|e| h.wr8(e.0, 0));
            c.r[0] = original(c, addr);
            hidden.iter().for_each(|e| h.wr8(e.0, e.1));
            true
        }
        PARTNER_HANDLER => {
            // A computer player's hit counts for your combo too, when it is
            // on your team (`IsVSPartner` was asked first).
            let ctrl = c.r[0];
            let proto = protocol(h, c);
            if proto == 0 {
                return false;
            }
            let (me, p) = (own(h, proto), acting(h, proto));
            let q = if same(h, proto, me, p) { Some(me) } else { partner(h, proto, p) };
            c.r[0] = match q {
                None => 0,
                Some(q) if q < 4 => h.rd32(ctrl + 0x50 + 4 * q),
                Some(q) => crate::eight::handler(q),
            };
            true
        }
        IS_VS_PARTNER => {
            let proto = protocol(h, c);
            if proto == 0 {
                return false;
            }
            let (me, q) = (own(h, proto), c.r[1]);
            c.r[0] = (q == me || same(h, proto, me, q)) as u32;
            true
        }
        RPC_TOUCH => {
            let proto = protocol(h, c);
            if proto == 0 || h.rd8(c.r[13]) == 0 {
                return false;
            }
            let me = h.rd32(h.rd32(c.r[0]) + 0x140);
            let (r, tall) = (f32::from_bits(c.r[2]), f32::from_bits(c.r[3]));
            let at = pos(h, me);
            let near: Vec<u32> = partners(h, proto, own(h, proto))
                .filter(|&q| {
                    let o = object(h, proto, q);
                    o != 0 && in_touch(at, pos(h, o), r, tall)
                })
                .collect();
            c.r[0] = if c.r[14] == RPC_TOUCH_ASK {
                // Who is asked about has player 1-4's bit there: one of players
                // 5-8 who needs help takes the last.
                FOR_FOURTH.store(0, Relaxed);
                let help = |q: &u32| {
                    let o = object(h, proto, *q);
                    down(h, o) || needs(h, o)
                };
                match near.iter().find(|q| help(q)) {
                    Some(&q) if q > 3 => {
                        FOR_FOURTH.store(q, Relaxed);
                        1 << 3
                    }
                    Some(&q) => 1 << q,
                    None => near.iter().filter(|&&q| q < 4).fold(0, |m, q| m | 1 << q),
                }
            } else {
                if c.r[14] == HEAL_WHOM {
                    // The game counts a heal for players 1-4 only.
                    let (much, handler) = (c.r[8], crate::guest_call(c, MY_HANDLER, &[c.r[6]]));
                    for &q in near.iter().filter(|&&q| q > 3 && handler != 0) {
                        crate::guest_call(c, HEAL_ALLY, &[handler, q, 0, much]);
                    }
                }
                near.iter().fold(0, |m, q| m | 1 << q)
            };
            true
        }
        RPC_IDX => {
            // (eight.rs answers.)
            let q = FOR_FOURTH.load(Relaxed);
            if c.r[14] == FOURTH && q > 3 {
                c.r[1] = q;
            }
            false
        }
        CHANGE_STATE => {
            let q = FOR_FOURTH.load(Relaxed);
            if TO_HELP.contains(&c.r[14]) {
                if h.rd8(c.r[0] + HELPS) == 3 && q > 3 {
                    h.wr8(c.r[0] + HELPS, q as u8);
                }
                if log() {
                    println!("teams: you help P{} (state {}) f{}", h.rd8(c.r[0] + HELPS) + 1, c.r[1], frame(h));
                }
            }
            false
        }
        SEND => {
            if c.r[14] == COMBO_SENT {
                let proto = protocol(h, c);
                if proto != 0 {
                    let mask = partners(h, proto, acting(h, proto)).fold(0, |m, q| m | 1 << q);
                    h.wr32(c.r[13], mask);
                }
            }
            false
        }
        RECOVER => {
            let lr = c.r[14];
            if RECOVER_OTHERS.contains(&lr) {
                return true;
            }
            if lr != RECOVER_PARTNER {
                return false;
            }
            let proto = protocol(h, c);
            let of = h.rd32(c.r[4] + 8);
            let them: Vec<u32> = partners(h, proto, of).collect();
            let (this, ctrl, much) = (c.r[0], c.r[1], c.r[3]);
            recover(h, c, proto, this, ctrl, much, &them);
            true
        }
        AI_TARGETS => {
            let ctrl = h.rd32(c.r[0]);
            let units = h.rd32(c.r[0] + 4);
            let me = h.rd32(h.rd32(ctrl + 4) + 0x140);
            let get = h.rd32(h.rd32(units) + 0x28);
            let ai = crate::guest_call(c, get, &[units]);
            let proto = protocol(h, c);
            if ai == 0 || me == 0 || proto == 0 {
                return false;
            }
            // (The players after this one aren't on the stage yet.)
            targets(h, proto, ai, me, true);
            true
        }
        _ => false,
    }
}

/// The game's own function, with the arguments it was called with (those on
/// the stack too).
fn original(c: &mut Cpu, addr: u32) -> u32 {
    INSIDE.store(true, Relaxed);
    let args = [c.r[0], c.r[1], c.r[2], c.r[3]];
    let r = crate::guest_call(c, addr, &args);
    INSIDE.store(false, Relaxed);
    r
}

/// As the game's `_Check_RPCTouch`: `r` 0 or more: a radius on the ground, and
/// the height between -`tall` and `tall`.
fn in_touch(a: [f32; 3], b: [f32; 3], r: f32, tall: f32) -> bool {
    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    r < 0.0 || dx * dx + dz * dz < r * r && dy >= -tall && dy < tall
}

/// `_RecoverPlayer` for each of `them` this window plays.
fn recover(h: &Host, c: &mut Cpu, proto: u32, this: u32, ctrl: u32, much: u32, them: &[u32]) {
    let me = own(h, proto);
    for &q in them {
        let o = object(h, proto, q);
        if o != 0 && (q == me || me == 0 && q >= crate::split::players()) {
            crate::guest_call(c, RECOVER_OBJECT, &[this, ctrl, o, much]);
            if log() {
                println!("teams: Recover heals P{} f{}", q + 1, frame(h));
            }
        }
    }
}

/// Whether the partner with this handler (`_Check_ObjTouch`: a downed player
/// in reach of a melee) is left out (melee8.rs).
pub fn is_partner(h: &Host, ctrl: u32, hdl: u32) -> bool {
    let proto = crate::msg8::protocol();
    if !big() || proto == 0 {
        return false;
    }
    let me = own(h, proto);
    (0..crate::eight::others()).find(|&i| crate::melee8::rpc_handler(h, ctrl, i) == hdl).is_some_and(|i| same(h, proto, me, if i < me { i } else { i + 1 }))
}

/// `GM_Hdl_Fix_Mine::_Main_On`'s loop (eight.rs `MINE_ON_BOX`): player `p` is
/// the owner's partner and doesn't set it off.
pub fn mine_skips(owner: u32, p: u32) -> bool {
    let proto = crate::msg8::protocol();
    big() && proto != 0 && same(crate::host(), proto, owner, p)
}

// ---- A partner hit or killed by a computer player ----

/// `BioVS_PrtDamage::OnRecieve(message)`: a player hit, or killed, by the
/// player acting; where its frame has the message.
const ON_DAMAGE: (u32, u32) = (0x79720, 3712);
const DAMAGE_MESSAGE: u32 = 0x80;
/// `GM_Obj_ChBase::Set_AimDamage`: pays a computer player itself for its
/// shot, knife or melee on the window's own player (the message is for the
/// others).
const ON_AIM_DAMAGE: (u32, u32) = (0xf17d8, 7172);

/// All that pays an attacker for a hit on a player, or for their end.
pub const PAYS: [u32; 7] = {
    let h = crate::stats::HITS;
    [crate::eight::KILL_PLAYER, h[0], h[1], h[2], h[3], h[4], h[5]]
};

/// Who a call from `lr` that pays for a hit is about.
#[derive(Debug, PartialEq)]
enum Hit {
    /// The sender of the Damage message being read.
    Sender,
    /// The window's own player.
    Own,
}
/// None: a hit on a creature (the same functions pay for those).
fn hit_of(lr: u32) -> Option<Hit> {
    let within = |(at, size): (u32, u32)| (at..at + size).contains(&lr);
    if within(ON_DAMAGE) {
        Some(Hit::Sender)
    } else {
        within(ON_AIM_DAMAGE).then_some(Hit::Own)
    }
}

/// At the entry of a `PAYS` function; true: skipped, because the one hit is
/// the attacker's partner. The original pays a person nothing for that
/// (`OnRecieve` 0x79cc8 leaves before), but a computer player like for an
/// opponent: a hit's points, menace and time for the combo, and for a kill
/// `OnKillPlayer` (points, the bonus of every 10th, revenge and avenge, a step
/// of the combo, the counts). These functions do nothing else for a computer
/// player; the damage, the fall, sounds and all of the victim's side are
/// elsewhere.
pub fn pays_nothing(h: &Host, c: &mut Cpu, addr: u32) -> bool {
    let (kill, sp) = (addr == crate::eight::KILL_PLAYER, c.r[13]);
    let hit = hit_of(c.r[14]);
    if !crate::eight::team() || !(kill || hit.is_some()) {
        return false;
    }
    let proto = protocol(h, c);
    if proto == 0 {
        return false;
    }
    let by = h.rd32(c.r[0]);
    let victim = match hit {
        _ if kill => c.r[1],
        Some(Hit::Sender) => crate::msg8::sender(sp, h.rd8(h.rd32(sp + DAMAGE_MESSAGE)) as u32),
        _ => own(h, proto),
    };
    let nothing = same(h, proto, by, victim);
    if nothing && log() {
        println!("teams: P{} {} partner P{}: {addr:#x} pays nothing f{}", by + 1, if kill { "kills" } else { "hits" }, victim + 1, frame(h));
    }
    nothing
}

// ---- The computer players' targets ----

/// `GM_Ai_DefParam`: 4 places (boxes), whether each is in sight, which of
/// them is the partner's and which are the others', all / partners / others.
const TRG: u32 = 0x8;
const SEEN: u32 = 0x18;
const MATE_SLOT: u32 = 0x1c;
const ENEMY_SLOT: u32 = 0x20;
const ALL: u32 = 0x38;
const MATES: u32 = 0x3c;
const ENEMIES: u32 = 0x40;

/// The computer player `me` goes for the 3 nearest living opponents, and has
/// the partner who needs help (else the nearest) as its partner.
/// `early`: also those not there yet.
pub fn targets(h: &Host, proto: u32, ai: u32, me: u32, early: bool) {
    let mine = own(h, proto);
    let n = crate::eight::players();
    let Some(p) = (0..n).find(|&p| object(h, proto, p) == me) else { return };
    let at = pos(h, me);
    let mut foes: Vec<(bool, f32, u32)> = (0..n)
        .filter(|&q| q != p && !same(h, proto, p, q))
        .map(|q| (q, object(h, proto, q)))
        .filter(|e| e.1 != 0 || early)
        .map(|(q, o)| (!alive(h, o), if o == 0 { f32::MAX } else { far(at, pos(h, o)) }, q))
        .collect();
    foes.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let foes: Vec<u32> = foes.into_iter().take(3).map(|e| box_of(e.2, mine)).collect();
    let mate = partner(h, proto, p).map(|q| box_of(q, mine));
    let was: Vec<u32> = (0..h.rd32(ai + ALL).min(4)).map(|k| h.rd32(ai + TRG + 4 * k)).collect();
    let now = placed(&was, &foes, mate);
    for (k, &b) in now.iter().enumerate() {
        let k = k as u32;
        if was.get(k as usize) != Some(&b) {
            h.wr32(ai + TRG + 4 * k, b);
            h.wr8(ai + SEEN + k, 0);
        }
    }
    let f = foes.len() as u32;
    for k in 0..f {
        h.wr32(ai + ENEMY_SLOT + 4 * k, k);
    }
    h.wr32(ai + MATE_SLOT, f);
    h.wr32(ai + ENEMIES, f);
    h.wr32(ai + MATES, mate.is_some() as u32);
    h.wr32(ai + ALL, now.len() as u32);
    if log() && was != now {
        println!("teams: P{} (team {}) targets {:?}, partner {:?} f{}", p + 1, byte(h, proto, p), foes.iter().map(|b| player_of(*b, mine) + 1).collect::<Vec<_>>(), mate.map(|b| player_of(b, mine) + 1), frame(h));
    }
}
fn player_of(b: u32, own: u32) -> u32 {
    if b == 0 { own } else if b <= own { b - 1 } else { b }
}

/// The places: the opponents first (those that stay keep theirs), then the
/// partner.
fn placed(was: &[u32], foes: &[u32], mate: Option<u32>) -> Vec<u32> {
    let mut out: Vec<Option<u32>> = (0..foes.len()).map(|k| was.get(k).copied().filter(|b| foes.contains(b))).collect();
    let mut new: Vec<u32> = foes.iter().copied().filter(|b| !out.contains(&Some(*b))).rev().collect();
    for o in out.iter_mut().filter(|o| o.is_none()) {
        *o = new.pop();
    }
    out.into_iter().flatten().chain(mate).collect()
}

/// REVS_TEAM_LOG.
fn note(h: &Host, c: &mut Cpu, addr: u32) {
    let proto = crate::msg8::protocol();
    if proto == 0 {
        return;
    }
    match addr {
        HEAL_ALLY => println!("teams: P{} heals P{} ({}) f{}", h.rd32(c.r[0]) + 1, c.r[1].wrapping_add(1), c.r[3] as i32, frame(h)),
        MATE_OF => {
            let (p, q) = (c.r[1], crate::msg8::sender(c.r[13], h.rd8(h.rd32(c.r[13] + 0x80)) as u32));
            if same(h, proto, p, q) {
                println!("teams: P{}'s partner P{} is hit f{}", p + 1, q + 1, frame(h));
            }
        }
        RPC_HELPED | HELPED => {
            let me = own(h, proto);
            let of = |i: u32| if i < me { i + 1 } else { i.wrapping_add(2) };
            println!("teams: P{} helps P{} up f{}", of(c.r[2]), if addr == HELPED { me + 1 } else { of(c.r[3]) }, frame(h));
        }
        RESCUE_ALLY => println!("teams: P{} freed P{} from a trap f{}", h.rd32(c.r[0]) + 1, c.r[1].wrapping_add(1), frame(h)),
        _ => {
            let o = c.r[0];
            let who = (0..crate::eight::players()).find(|&p| object(h, proto, p) == o);
            println!("teams: a blast reaches P{:?} health {} r {:x?} lr {:#x} f{}", who.map(|p| p + 1), h.rd16(o + crate::melee8::STATE) as i16, [c.r[1], c.r[2], c.r[3]], c.r[14], frame(h));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teams_of_a_size() {
        assert_eq!(first(2), [0, 0, 1, 1, 1, 1, 1, 1]);
        assert_eq!(first(3), [0, 0, 0, 1, 1, 1, 1, 1]);
        assert_eq!(first(4), [0, 0, 0, 0, 1, 1, 1, 1]);
    }

    #[test]
    fn another_size_keeps_the_peoples_teams() {
        // Alone.
        assert_eq!(resized(first(2), 1, 3), first(3));
        assert_eq!(resized(first(3), 1, 4), first(4));
        assert_eq!(resized(first(4), 1, 2), first(2));
        // Player 1 in B: the computer players fill A.
        assert_eq!(resized([1, 0, 0, 1, 1, 1, 1, 1], 1, 3), [1, 0, 0, 0, 1, 1, 1, 1]);
        // Two people against each other, and back.
        assert_eq!(resized([0, 1, 0, 1, 1, 1, 1, 1], 2, 4), [0, 1, 0, 0, 0, 1, 1, 1]);
        assert_eq!(resized([0, 1, 0, 0, 0, 1, 1, 1], 2, 2), [0, 1, 0, 1, 1, 1, 1, 1]);
        // Four people in one team: 3 and 2 have no room for the last ones.
        assert_eq!(resized(first(4), 4, 3), [0, 0, 0, 1, 1, 1, 1, 1]);
        assert_eq!(resized(first(4), 4, 2), [0, 0, 1, 1, 1, 1, 1, 1]);
        assert_eq!(resized([1, 1, 1, 0, 1, 0, 0, 0], 4, 2), [1, 1, 0, 0, 1, 1, 1, 1]);
        // Always the same number in both.
        for bits in 0..=255u32 {
            let was = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| (bits >> k & 1) as u8);
            for (people, size) in (1..=4).flat_map(|p| (2..=4).map(move |s| (p, s))) {
                let t = resized(was, people, size);
                assert_eq!(t[..2 * size as usize].iter().filter(|&&t| t == 0).count(), size as usize);
            }
        }
    }

    #[test]
    fn the_teams_as_bits() {
        assert_eq!(bits([0, 1, 0, 0, 0, 1, 1, 1]), 0b1110_0010);
        told(0b1110_0010);
        assert_eq!(*SENT.lock().unwrap(), Some([0, 1, 1, 1]));
        forget();
        assert_eq!(*SENT.lock().unwrap(), None);
    }

    #[test]
    fn the_partner_in_need_counts() {
        let of = |l: &[(u32, bool, bool, f32)]| pick(l.iter().copied());
        assert_eq!(of(&[(1, false, true, 9.0), (2, false, true, 3.0)]), Some(2));
        assert_eq!(of(&[(1, true, true, 9.0), (2, false, true, 3.0)]), Some(1));
        assert_eq!(of(&[(1, false, false, 1.0), (2, false, true, 3.0)]), Some(2));
        assert_eq!(of(&[]), None);
    }

    #[test]
    fn a_hit_on_a_partner_pays_nothing() {
        // Who pays: 2 against 2 (the record of a player who isn't there
        // counts for nothing), 4 against 4 with places changed.
        let pays = |t: [u8; 8], n, by, of| !mates(by, of, n, |p| t[p as usize]);
        assert!(!pays(first(2), 4, 0, 1) && !pays(first(2), 4, 3, 2));
        assert!(pays(first(2), 4, 0, 2) && pays(first(2), 4, 2, 4) && pays(first(2), 4, 1, 1));
        let t = [0, 1, 0, 0, 0, 1, 1, 1];
        assert!(!pays(t, 8, 0, 4) && !pays(t, 8, 5, 1) && pays(t, 8, 0, 1) && pays(t, 8, 7, 4));
        // Where the calls come from: the Damage message (0x79d3c OnHitBomb,
        // 0x79b94 OnHit), a computer player's shot at you (0xf2f54), your
        // grenade on a creature (0xf4b14: not a player).
        assert_eq!([0x79d40, 0x79b98, 0xf2f58, 0xf4b18].map(hit_of), [Some(Hit::Sender), Some(Hit::Sender), Some(Hit::Own), None]);
        // Every call that pays is looked at, once: the kill, all hits.
        assert_eq!(PAYS.len(), 1 + crate::stats::HITS.len());
        assert!(PAYS.iter().enumerate().all(|(k, a)| !PAYS[..k].contains(a)));
    }

    #[test]
    fn places_stay_when_they_can() {
        assert_eq!(placed(&[], &[3, 4, 5], Some(1)), [3, 4, 5, 1]);
        assert_eq!(placed(&[3, 4, 5, 1], &[6, 5, 4], Some(2)), [6, 4, 5, 2]);
        assert_eq!(placed(&[3, 4, 5, 1], &[4], None), [4]);
    }

    #[test]
    fn boxes_and_players() {
        for own in 0..4 {
            for p in 0..8 {
                assert_eq!(player_of(box_of(p, own), own), p);
            }
        }
        assert!(in_touch([0.0; 3], [3.0, 1.0, 0.0], 4.0, 2.0) && !in_touch([0.0; 3], [3.0, 2.0, 0.0], 4.0, 2.0));
    }
}
