//! Melee on players 5-8 (8 players).
//!
//! The melee prompt on a player who is down comes from
//! `GM_CtrlMain_Player::_Check_ObjTouch`: it tries the other players'
//! handlers 0, 1 and 2, one by one (`Check_isDying`, in sight, in the reach
//! your character's melee has) and keeps the one found on its stack for the
//! prompt and the attack. With 8 players there are 7 handlers: at the test of
//! the last one (`LAST_DYING`) the port goes through the others too and puts
//! the one found in its place, and the game's own code goes on with it.
//!
//! Tests:
//! - REVS_DOWN_AT=P[:T[:A[:S[:W]]]]: player P (1-8) goes down in front of you S
//!   player steps into the match (default 100; 0: when a real hit downs it),
//!   kept there until hit, with T
//!   left before dying (default: the game's), downed by player A (default 1);
//!   split-screen: in front of player W (default 1, the host);
//!   P = 0: the first of players 5-8 that real hits down (with S 0);
//!   P = 9-11: the Ganado in box P - 1 (8-10) staggers instead;
//! - REVS_DOWN_HIT=N: the action button is pressed N steps after the prompt
//!   (with --screenshot: pictures of it);
//! - REVS_HOLD_AT=P[:W[:D[:H]]]: player P (2-8) is kept D (default 3000) in
//!   front of player W (default 1), on its feet or down, its health at H at
//!   most and printed (shots);
//! - REVS_MELEE_LOG=1: prompts, melee hits and downed players' states, printed;
//! - REVS_EIGHT_NO_MELEE=1: without the port's part (to see the fault).

use crate::{Cpu, Host};
use revs_analyze::eight::{OBJBOX_W1, RECORDS};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

/// `GM_ObjP_ChState::Check_isDying()`, and where its call for handler 2 in
/// `_Check_ObjTouch` returns.
const IS_DYING: u32 = 0xfa2b8;
const LAST_DYING: u32 = 0x143e04;
/// Its calls for handlers 0 and 1.
const FIRST_DYING: [u32; 2] = [0x143edc, 0x143dc0];
/// In `_Check_ObjTouch`'s frame there: ctrl, player, the handler tried.
const TOUCH_CTRL: u32 = 0x120;
const TOUCH_PLAYER: u32 = 0x124;
const TOUCH_HANDLER: u32 = 0x154;
/// `GM_CtrlMain_ObjBox::Check_ObjLook(box, from, to, bool)` (0: in sight),
/// `Check_isTrgObjAreaIn(own box, target box, 5 numbers)` (below 0: no).
const OBJ_LOOK: u32 = 0x1387ec;
const AREA_IN: u32 = 0x138878;
/// `GM_CtrlMain_Data::Get_PcParam(character)`: + `MELEE_AREA` the 5 numbers.
const PC_PARAM: u32 = 0x1194f4;
const MELEE_AREA: u32 = 0xb4;
const NET_INSTANCE: u32 = 0x74058;
const ACTING_PEER: u32 = 0x11f0;
const OWN_PEER: u32 = 0x11ec;
/// `ERP_CalcMtx::Get_PointRotY(transform, from, to)`: degrees off its facing.
const POINT_ROT_Y: u32 = 0x185c0;
const TRANSFORM: u32 = 4;
const DATA_SIZE: u32 = 0x98;
const DATA: u32 = RECORDS + 4;
/// An object: its position; where it wants to go this step (position + speed,
/// before walls: can be far off the map, so never read it as a place); box,
/// state (health first), dying flag and count.
pub const POS: u32 = 0x88;
const POS_2: u32 = 0x11c;
const BOX: u32 = 0x224;
pub const STATE: u32 = 0x22c;
pub const DYING: u32 = STATE + 0x97;
const DYING_COUNT: u32 = STATE + 0x98;
/// A staggered Ganado: how (below 0: it isn't), 5 floats (the reach).
const STAGGER: u32 = 0x249;
const STAGGER_AREA: u32 = 0x2a4;
/// Its prompt's text.
const STAGGER_TEXT: u32 = 0x2b8;
/// Who hit it last (player number, or a Ganado's box), who killed it.
const KILLED_BY: u32 = 0x4fc;
const HIT_BY: u32 = 0x500;
/// `GM_MisConduct::Set_ActiveMess(char)` (13: melee),
/// `GM_Ctrl_ObjScriptCh::_Hit_NearAttack`, `GM_Hdl_RpcBase::SetState(state)`.
const ACTIVE_MESS: u32 = 0x164bec;
const NEAR_ATTACK: u32 = 0x115254;
const SET_STATE: u32 = 0x10eec4;

/// `GM_CtrlMain_Enemy::Get_IntrudeTrg(ctrl, box)`: the staggered Ganado in
/// reach (REVS_DOWN_AT=9..).
const INTRUDE_TRG: u32 = 0x121994;

pub const HOOKS: [u32; 4] = [IS_DYING, ACTIVE_MESS, NEAR_ATTACK, INTRUDE_TRG];

fn log() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_MELEE_LOG").is_some())
}
fn off() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_EIGHT_NO_MELEE").is_some())
}
fn frame(h: &Host) -> u64 {
    h.gfx.as_ref().map_or(0, |g| g.frames)
}

/// Other player `i`'s handler (0-6), 0: none.
pub fn rpc_handler(h: &Host, ctrl: u32, i: u32) -> u32 {
    let rpc = h.rd32(ctrl + 0x28);
    let list = if rpc == 0 { 0 } else { h.rd32(rpc) };
    if list == 0 { 0 } else { h.rd32(list + 16 * i + 4) }
}
/// A handler's character object (its `MvtHandler` + 0x140).
fn object(h: &Host, handler: u32) -> u32 {
    let mvt = if handler == 0 { 0 } else { h.rd32(handler + 4) };
    if mvt == 0 { 0 } else { h.rd32(mvt + 0x140) }
}

/// Your (the acting player's) character's parameters, 0: none.
fn melee_param(h: &Host, c: &mut Cpu, ctrl: u32) -> u32 {
    let net = crate::guest_call(c, NET_INSTANCE, &[]);
    if net == 0 {
        return 0;
    }
    let acting = match h.rd32(net + ACTING_PEER) {
        u32::MAX => h.rd32(net + OWN_PEER),
        p => p,
    };
    crate::guest_call(c, PC_PARAM, &[h.rd32(ctrl + 0x4c), h.rd32(net + DATA + DATA_SIZE * acting)])
}

/// `me` can melee `target` from here: the game's two tests.
fn in_reach(h: &Host, c: &mut Cpu, ctrl: u32, me: u32, target: u32) -> bool {
    let boxes = h.rd32(ctrl + 0x44);
    let (mine, its) = (h.rd32(me + BOX), h.rd32(target + BOX));
    let p = melee_param(h, c, ctrl);
    if boxes == 0 || p == 0 {
        return false;
    }
    let sp = c.r[13];
    // Both calls have arguments on the stack.
    c.r[13] = sp - 0x20;
    h.wr32(sp - 0x20, 1);
    let mut ok = crate::guest_call(c, OBJ_LOOK, &[boxes, mine, me + POS, target + POS]) == 0;
    if ok {
        for k in 0..4 {
            h.wr32(sp - 0x20 + 4 * k, h.rd32(p + MELEE_AREA + 4 + 4 * k));
        }
        ok = f32::from_bits(crate::guest_call(c, AREA_IN, &[boxes, mine, its, h.rd32(p + MELEE_AREA)])) >= 0.0;
    }
    c.r[13] = sp;
    ok
}

/// The first of `list` (index, down) that is down and passes `reach`.
fn pick(list: impl Iterator<Item = (u32, bool)>, mut reach: impl FnMut(u32) -> bool) -> Option<u32> {
    list.filter(|e| e.1).map(|e| e.0).find(|&i| reach(i))
}

/// At the entry of a HOOKS function; true: the game's own is skipped.
pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) -> bool {
    match addr {
        IS_DYING if FIRST_DYING.contains(&c.r[14]) && crate::teams::is_partner(h, h.rd32(c.r[13] + TOUCH_CTRL), h.rd32(c.r[13] + TOUCH_HANDLER)) => {
            c.r[0] = 0;
            true
        }
        IS_DYING if c.r[14] == LAST_DYING && crate::eight::others() > 3 && !off() => {
            let sp = c.r[13];
            let ctrl = h.rd32(sp + TOUCH_CTRL);
            let me = h.rd32(h.rd32(h.rd32(sp + TOUCH_PLAYER)) + 0x140);
            let list = (2..crate::eight::others()).map(|i| {
                let o = object(h, rpc_handler(h, ctrl, i));
                (i, o != 0 && h.rd8(o + DYING) != 0 && !crate::teams::is_partner(h, ctrl, rpc_handler(h, ctrl, i)))
            });
            let found = pick(list, |i| in_reach(h, c, ctrl, me, object(h, rpc_handler(h, ctrl, i))));
            if let Some(i) = found {
                h.wr32(sp + TOUCH_HANDLER, rpc_handler(h, ctrl, i));
            }
            c.r[0] = found.is_some() as u32;
            true
        }
        ACTIVE_MESS => {
            if c.r[1] as u8 == 13 || GANADO.load(Relaxed) != 0 {
                PROMPTS.fetch_add(1, Relaxed);
            }
            if log() {
                static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
                if LAST.swap(c.r[1] & 0xff, Relaxed) != c.r[1] & 0xff {
                    println!("melee: prompt {} from {:#x} f{}", c.r[1] as i8, c.r[14], frame(h));
                }
            }
            false
        }
        INTRUDE_TRG => {
            let o = GANADO.load(Relaxed);
            if o != 0 {
                // As its stagger's animation does: how, and the reach (here your
                // character's for a player who is down), last number first.
                let ctrl = c.r[1];
                let p = melee_param(h, c, ctrl);
                h.wr8(o + STAGGER, 0);
                h.wr8(o + STAGGER_TEXT, 13);
                for k in 0..5 {
                    h.wr32(o + STAGGER_AREA + 16 - 4 * k, (h.rd32(p + MELEE_AREA + 4 * k) as i32 as f32).to_bits());
                }
            }
            false
        }
        NEAR_ATTACK => {
            let me = h.rd32(c.r[0] + 0x22c);
            crate::crash::note(h, format!("melee: box {} hits box {}", h.rd32(me + BOX), c.r[2]));
            if !log() {
                return false;
            }
            let o = h.rd32(h.rd32(c.r[1] + 0x44) + OBJBOX_W1 + 4 * c.r[2]);
            let hp = if o == 0 { 0 } else { h.rd16(o + STATE) as i16 };
            println!("melee: box {} (state {}) hits box {} (health {hp}) f{}", h.rd32(me + BOX), crate::player::state().unwrap_or(0), c.r[2], frame(h));
            false
        }
        _ => false,
    }
}

/// Melee prompts asked for (one per step while shown).
static PROMPTS: AtomicU32 = AtomicU32::new(0);
/// REVS_DOWN_AT=9..: the Ganado kept staggered.
static GANADO: AtomicU32 = AtomicU32::new(0);

struct DownAt {
    player: u32,
    count: Option<u32>,
    by: u32,
    step: u32,
    /// Whose player it goes down in front of (0-3).
    whom: u32,
}

/// REVS_HOLD_AT (a COM: in the host's window; a person: in their own).
fn hold_at(h: &Host, c: &mut Cpu, player: u32, ctrl: u32) {
    static AT: OnceLock<Option<(u32, u32, u32, u32)>> = OnceLock::new();
    let at = AT.get_or_init(|| {
        let v = std::env::var("REVS_HOLD_AT").ok()?;
        let n: Vec<u32> = v.split(':').filter_map(|s| s.parse().ok()).collect();
        Some((n.first()?.wrapping_sub(1), n.get(1).map_or(0, |w| w.wrapping_sub(1)), n.get(2).copied().unwrap_or(3000), n.get(3).copied().unwrap_or(0x7fff)))
    });
    let Some((who, whom, far, most)) = *at else { return };
    // A person's place comes from their own window: held there.
    let own = crate::recolor::local_player() as u32;
    let person = own == 0 && who < crate::split::players();
    if (own != 0 && own != who) || person || who == whom || !(1..=crate::eight::others()).contains(&who) || whom > 3 {
        return;
    }
    let of = |p: u32| if p == own { h.rd32(h.rd32(player) + 0x140) } else { object(h, rpc_handler(h, ctrl, if p < own { p } else { p - 1 })) };
    let (o, me) = (of(who), of(whom));
    if o == 0 || me == 0 {
        return;
    }
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    let now = (h.rd16(o + STATE) as u32) << 16 | h.rd8(o + DYING) as u32;
    if LAST.swap(now, Relaxed) != now {
        println!("hold: P{} health {} down {} hit by {} killed by {} f{}", who + 1, (now >> 16) as i16, now & 0xff, h.rd32(o + HIT_BY) as i32, h.rd32(o + KILLED_BY) as i32, frame(h));
    }
    if now == 0 {
        return;
    }
    if (now >> 16) as i16 as i32 > most as i32 {
        h.wr32(o + STATE, h.rd32(o + STATE) & 0xffff_0000 | most);
    }
    let at = [0, 1, 2].map(|k| f32::from_bits(h.rd32(me + POS + 4 * k)));
    let spot = |k: u32, r: f32| {
        let a = k as f32 * std::f32::consts::TAU / 64.0;
        [at[0] + r * a.sin(), at[1], at[2] + r * a.cos()]
    };
    let mut best = (f32::MAX, 0);
    for k in 0..64 {
        place(h, o, spot(k, far as f32));
        let off = f32::from_bits(crate::guest_call(c, POINT_ROT_Y, &[me + TRANSFORM, me + POS, o + POS])).abs();
        if off < best.0 {
            best = (off, k);
        }
    }
    place(h, o, spot(best.1, far as f32));
}

/// Each step of your player (player.rs): the test switches above.
pub fn step(h: &Host, c: &mut Cpu, player: u32, ctrl: u32) {
    hold_at(h, c, player, ctrl);
    static AT: OnceLock<(Option<DownAt>, Option<u32>)> = OnceLock::new();
    let (down, hit) = AT.get_or_init(|| {
        let down = std::env::var("REVS_DOWN_AT").ok().and_then(|v| {
            let n: Vec<Option<u32>> = v.split(':').map(|s| s.parse().ok()).collect();
            let get = |k: usize| n.get(k).copied().flatten();
            Some(DownAt { player: get(0)?.wrapping_sub(1), count: get(1), by: get(2).unwrap_or(1) - 1, step: get(3).unwrap_or(100), whom: get(4).unwrap_or(1).saturating_sub(1) })
        });
        (down, std::env::var("REVS_DOWN_HIT").ok().and_then(|v| v.parse().ok()))
    });
    static STEPS: AtomicU32 = AtomicU32::new(0);
    static PRESS: AtomicU32 = AtomicU32::new(0);
    static DONE: AtomicU32 = AtomicU32::new(0);
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    let Some(d) = down else { return };
    let own = crate::recolor::local_player() as u32;
    // 0: the first of players 5-8 a real hit downs.
    static WHO: AtomicU32 = AtomicU32::new(u32::MAX);
    if d.player != u32::MAX {
        WHO.store(d.player, Relaxed);
    } else if WHO.load(Relaxed) == u32::MAX {
        let found = (4..=crate::eight::others()).find(|&p| {
            let o = object(h, rpc_handler(h, ctrl, p - 1));
            o != 0 && h.rd8(o + DYING) != 0
        });
        match found {
            Some(p) => WHO.store(p, Relaxed),
            None => return,
        }
    }
    let who = WHO.load(Relaxed);
    if who == own || (own != 0 && own != d.whom) {
        return;
    }
    if let Some(after) = *hit {
        if own == d.whom && PROMPTS.load(Relaxed) > after && PRESS.swap(1, Relaxed) == 0 {
            println!("melee: action pressed f{}", frame(h));
            // With --screenshot: the prompt, the melee and after it.
            crate::rows8::add_shots([1].into_iter().chain((4..=40).step_by(3)).chain([60, 90]).map(|k| frame(h) + k));
            crate::player::trigger(crate::player::EVENT);
        }
    }
    // The bots are the host's: it downs them, the other windows see it.
    if own != 0 {
        let o = if who < 8 { object(h, rpc_handler(h, ctrl, if who < own { who } else { who - 1 })) } else { 0 };
        let now = if o == 0 { 0 } else { h.rd8(o + DYING) as u32 };
        if LAST.swap(now, Relaxed) != now {
            println!("melee: here P{} health {} down {now} f{}", who + 1, h.rd16(o + STATE) as i16, frame(h));
        }
        return;
    }
    let ganado = who >= 8;
    let i = if who < own { who } else { who - 1 };
    let handler = if ganado { 0 } else { rpc_handler(h, ctrl, i) };
    let o = if ganado { h.rd32(h.rd32(ctrl + 0x44) + OBJBOX_W1 + 4 * who) } else { object(h, handler) };
    let me = if d.whom == own { h.rd32(h.rd32(player) + 0x140) } else { object(h, rpc_handler(h, ctrl, d.whom - 1)) };
    if o == 0 || me == 0 {
        return;
    }
    if ganado {
        GANADO.store(if DONE.load(Relaxed) == 0 { o } else { 0 }, Relaxed);
    }
    if d.step == 0 && STEPS.load(Relaxed) == 0 && h.rd8(o + DYING) == 0 {
        return;
    }
    let n = STEPS.fetch_add(1, Relaxed);
    if n < d.step {
        return;
    }
    let now = (h.rd16(o + STATE) as u32) << 16 | h.rd8(o + DYING) as u32;
    if n == d.step {
        println!("melee: P{} (box {}) goes down in front of you f{}", who + 1, h.rd32(o + BOX), frame(h));
        if ganado {
            println!("melee: (a Ganado, staggered)");
        } else if d.step != 0 {
            h.wr32(o + STATE, h.rd32(o + STATE) & 0xffff_0000);
            crate::guest_call(c, SET_STATE, &[handler, 2]);
            h.wr32(o + HIT_BY, d.by);
        }
        if let Some(t) = d.count {
            h.wr32(o + DYING_COUNT, t);
        }
        if d.whom != own {
            // Pressed in another window: pictures from here (all parts).
            crate::rows8::add_shots((6..=60).step_by(3).map(|k| frame(h) + k));
        }
        PROMPTS.store(0, Relaxed);
    } else if LAST.swap(now, Relaxed) != now {
        println!(
            "melee: P{} health {} down {} count {} hit by {} killed by {} f{}",
            who + 1, (now >> 16) as i16, now & 0xff, h.rd32(o + DYING_COUNT) as i32, h.rd32(o + HIT_BY) as i32, h.rd32(o + KILLED_BY) as i32, frame(h)
        );
    }
    let prompts = PROMPTS.load(Relaxed);
    // Kept in front of you until the melee starts (or it isn't down any more).
    if DONE.load(Relaxed) == 0 {
        if (!ganado && h.rd8(o + DYING) == 0) || (d.whom == own && crate::player::state() == Some(0x1b)) {
            DONE.store(1, Relaxed);
            println!("melee: P{} let go f{}", who + 1, frame(h));
            return;
        }
        if n == d.step || (prompts == 0 && n % 20 == 0) {
            // In front: the first of 16 places around you the game's own reach test takes.
            let at = [0, 1, 2].map(|k| f32::from_bits(h.rd32(me + POS + 4 * k)));
            let reach = h.rd32(me + 0xc8);
            for k in 0..16 {
                let a = k as f32 * std::f32::consts::TAU / 16.0;
                let r = f32::from_bits(reach).max(300.0) * 1.8;
                place(h, o, [at[0] + r * a.sin(), at[1], at[2] + r * a.cos()]);
                if in_reach(h, c, ctrl, me, o) {
                    println!("melee: P{} put at {k}/16 around you, distance {r:.0} f{}", who + 1, frame(h));
                    break;
                }
            }
            SPOT.lock().unwrap().replace([0, 1, 2].map(|k| f32::from_bits(h.rd32(o + POS + 4 * k))));
        } else if let Some(p) = *SPOT.lock().unwrap() {
            place(h, o, p);
        }
    }
}

static SPOT: std::sync::Mutex<Option<[f32; 3]>> = std::sync::Mutex::new(None);
pub fn place(h: &Host, o: u32, p: [f32; 3]) {
    for k in 0..3 {
        h.wr32(o + POS + 4 * k as u32, p[k].to_bits());
        h.wr32(o + POS_2 + 4 * k as u32, p[k].to_bits());
    }
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn melee_takes_the_first_down_and_in_reach() {
        // (handler, down): 2 up; 3 down but too far; 4 and 6 down near.
        let l = [(2, false), (3, true), (4, true), (5, false), (6, true)];
        let mut asked = Vec::new();
        assert_eq!(pick(l.into_iter(), |i| { asked.push(i); i != 3 }), Some(4));
        assert_eq!(asked, [3, 4]);
        assert_eq!(pick(l.into_iter(), |_| false), None);
        assert_eq!(pick([(2, true), (3, true)].into_iter(), |_| true), Some(2));
    }
}
