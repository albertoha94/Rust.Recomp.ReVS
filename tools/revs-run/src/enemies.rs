//! Enemies (Ganados, Creatures) with 5-8 players, and tests with them.
//!
//! **Creatures**: a player whose menace points are full calls one into the
//! others' windows (`BioVS_PrtSummon` -> `GM_CtrlMain_Enemy::SummonBoss`). The
//! window keeps one place per caller, numbered as its other players: 3 of
//! them, each tied to one of its 3 enemies (the Creature takes that Ganado's
//! place). Players 5-8 as callers are numbers 3-6: past the places (and past
//! the list of enemies), so their Creature never came. `SUMMON` gives such a
//! call one of the 3 places: a free one, else one whose Creature is in the
//! field (it grows stronger, as when its own caller calls twice), and the
//! game's messages about that place then name who called (`caller`).
//!
//! **Plagas**: an enemy some way into a match can carry a plaga: when it goes
//! down, `GM_Hdl_Ch_Normal::_Main_Plg_Appear` enters the plaga object of its
//! box (`GM_CtrlMain_Equip::Set_PlgEntry`; revs-analyze eight.rs `PLAGAS_OLD`).
//! Chance decides who carries one: a whole match can go by without any.
//!
//! Tests:
//! - REVS_PLAGA=0: every enemy that can carry a plaga does (it comes out when
//!   the game would let it, once the enemy goes down);
//!   REVS_PLAGA=N: and it comes out N steps after the enemy starts;
//! - REVS_SUMMON=S:I[,S:I...]: S enemy steps into the match other player I
//!   (0: the 2nd player .. 6: the 8th) calls a Creature;
//! - REVS_ENEMY_NEAR=N: every N steps the enemies (Creatures too) far from you
//!   are put where you were 30 steps before, so you fight all match;
//! - REVS_MATCH_SECONDS=N: a match's time at its start;
//! - REVS_ENEMY_LOG=1: enemies that start, plagas, Creature calls, printed.

use crate::{crash, Cpu, Host};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// `GM_CtrlMain_Enemy::SummonBoss(GM_CtrlMain*, ERpcIndex)`.
const SUMMON: u32 = 0x122208;
/// `GM_CtrlMain_Enemy::Main_Mission(GM_CtrlMain*)`: each step of the match.
const STEP: u32 = 0x123e28;
/// `GM_CtrlMain_Enemy::Set_Start(GM_CtrlMain*)`: a match starts.
const MATCH: u32 = 0x1241c4;
/// `GM_Hdl_Ch_Normal::Main(GM_CtrlMain*)`: each step of each enemy.
const MAIN: u32 = 0x103220;
/// `GM_Hdl_Ch_Normal::doStart(GM_CtrlMain*)`: an enemy enters.
const START: u32 = 0x1029b0;
/// `GM_CtrlMain_Equip::Set_PlgEntry(box, kind)`.
const PLG_ENTRY: u32 = 0x125148;
/// `GM_CtrlMain_ObjBox::Set_AllRangeAtk(attacker's box, owner, ...)`: a blast.
const BLAST: u32 = 0x139038;
/// `GM_CtrlMain_Equip::Entry_Bull_Throw`, `Entry_Bull_Gren`.
const THROW: u32 = 0x125df0;
const GRENADE: u32 = 0x1261dc;
/// `Entry_Bull_Gren` called for your own player (`_ObjReq_BullShot`).
const YOU_THROW: u32 = 0x13d900;
/// `GM_CtrlParam::Set_MisLimitTime(seconds)`: a match's time.
const LIMIT: u32 = 0x154ce8;
pub const HOOKS: [u32; 10] = [SUMMON, STEP, MATCH, MAIN, START, PLG_ENTRY, BLAST, THROW, GRENADE, LIMIT];

/// The handler: carries a plaga, it comes out now.
const CARRIES: u32 = 0xa0;
const APPEARS: u32 = 0xa1;
/// The `MvtHandler`'s kind of enemy: 2-4 can carry one (`doStart`).
const KIND: u32 = 0x148;
/// `GM_CtrlMain_Equip`: the plagas, how many.
const PLAGAS: u32 = 0x80;
const PLAGA_COUNT: u32 = 0x84;
const PLAGA_SIZE: u32 = 0x2a0;

/// The Creature places of `GM_CtrlMain_Enemy`: 3, each a state (0: free, 3:
/// its Creature is in the field) and more.
const PLACES: u32 = 3;
const PLACE: u32 = 0x38;
const PLACE_SIZE: u32 = 0x1c;
const IN_FIELD: u32 = 3;
/// Where `_SummonBoss` asks which player a place is (`GetRPCPlayerNo`): a
/// Creature came, was defeated, grew stronger.
const ASKS_CALLER: [u32; 3] = [0x122fd4, 0x1232f8, 0x123440];
/// Who called each place's Creature (other player 0-6), NONE: the place's own.
const NONE: u32 = u32::MAX;
static CALLER: [AtomicU32; 3] = [const { AtomicU32::new(NONE) }; 3];

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}
fn plaga_after() -> Option<u32> {
    static W: OnceLock<Option<u32>> = OnceLock::new();
    *W.get_or_init(|| env("REVS_PLAGA")?.parse().ok())
}
fn summons() -> &'static [(u32, u32)] {
    static W: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    W.get_or_init(|| env("REVS_SUMMON").unwrap_or_default().split(',').filter_map(|e| e.split_once(':').and_then(|(s, i)| Some((s.parse().ok()?, i.parse().ok()?)))).collect())
}
fn log() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| env("REVS_ENEMY_LOG").is_some() || plaga_after().is_some() || !summons().is_empty())
}
fn seconds() -> Option<u32> {
    env("REVS_MATCH_SECONDS")?.parse().ok()
}
fn near() -> Option<u32> {
    static W: OnceLock<Option<u32>> = OnceLock::new();
    *W.get_or_init(|| env("REVS_ENEMY_NEAR")?.parse().ok().filter(|&n| n > 0))
}
/// REVS_ENEMY_NEAR, each step `n` (`ctrl`: the `GM_CtrlMain`).
fn bring(h: &Host, ctrl: u32, n: u32) {
    use revs_analyze::eight::OBJBOX_W1;
    static TRAIL: Mutex<std::collections::VecDeque<[f32; 3]>> = Mutex::new(std::collections::VecDeque::new());
    let Some(every) = near() else { return };
    let table = h.rd32(ctrl + 0x44) + OBJBOX_W1;
    let me = h.rd32(table);
    if me == 0 {
        return;
    }
    let at = |o: u32| [0, 1, 2].map(|k| f32::from_bits(h.rd32(o + crate::melee8::POS + 4 * k)));
    let mut trail = TRAIL.lock().unwrap();
    trail.push_back(at(me));
    if trail.len() <= 30 {
        return;
    }
    let spot = trail.pop_front().unwrap();
    if n % every != 0 {
        return;
    }
    for b in 8..11 {
        let o = h.rd32(table + 4 * b);
        if o != 0 {
            let (p, q) = (at(o), at(me));
            if (p[0] - q[0]).hypot(p[2] - q[2]) > 4000.0 {
                crate::melee8::place(h, o, spot);
            }
        }
    }
}
/// The functions to watch: each enemy's every step only in a test.
pub fn hooks() -> impl Iterator<Item = u32> {
    HOOKS.into_iter().filter(|&a| match a {
        MAIN => plaga_after().is_some(),
        LIMIT => seconds().is_some(),
        STEP => !summons().is_empty() || near().is_some(),
        _ => true,
    })
}

/// Keeps it for a crash report, and prints it in tests.
fn say(h: &Host, what: String) {
    if log() {
        println!("enemies: {what} f{}", h.gfx.as_ref().map_or(0, |g| g.frames));
    }
    crash::note(h, what);
}

/// The place for a call by other player `i`, given the places' states and who
/// called each one's Creature (NONE: the place's own player).
fn place(i: u32, states: [u32; 3], callers: [u32; 3]) -> u32 {
    let lent = |p: u32| ![NONE, p].contains(&callers[p as usize]);
    if i < PLACES && (states[i as usize] == 0 || !lent(i)) {
        return i;
    }
    let order = || (0..PLACES).map(|k| (i + k) % PLACES);
    order()
        .find(|&p| states[p as usize] == 0)
        .or_else(|| order().find(|&p| states[p as usize] == IN_FIELD))
        .unwrap_or(i % PLACES)
}

/// At `GetRPCPlayerNo(i)`: the player to answer for, when `_SummonBoss` asks
/// about a place (`lr`: where from).
pub fn caller(i: u32, lr: u32) -> u32 {
    if !ASKS_CALLER.contains(&lr) {
        return i;
    }
    match CALLER.get(i as usize).map_or(NONE, |c| c.load(Relaxed)) {
        NONE => i,
        c => c,
    }
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    static STEPS: Mutex<Option<HashMap<u32, u32>>> = Mutex::new(None);
    static MATCH_STEPS: AtomicU32 = AtomicU32::new(0);
    let this = c.r[0];
    match addr {
        MATCH => {
            MATCH_STEPS.store(0, Relaxed);
            CALLER.iter().for_each(|c| c.store(NONE, Relaxed));
            crash::note(h, format!("a match starts, {} players", crate::eight::players()));
        }
        SUMMON => {
            let i = c.r[2];
            let states = [0, 1, 2].map(|p| h.rd32(this + PLACE + PLACE_SIZE * p));
            let p = place(i, states, [0, 1, 2].map(|p: usize| CALLER[p].load(Relaxed)));
            // Free, or its Creature is in the field: the game takes the call.
            if [0, IN_FIELD].contains(&states[p as usize]) {
                CALLER[p as usize].store(i, Relaxed);
            }
            c.r[2] = p;
            say(h, format!("a Creature called by other player {i}: place {p} (the places' states {states:?})"));
        }
        LIMIT => c.r[1] = seconds().unwrap_or(c.r[1]),
        BLAST => crash::note(h, format!("a blast from box {}, owner {}", c.r[1] as i32, c.r[2] as i32)),
        THROW => crash::note(h, "a weapon is thrown".to_string()),
        GRENADE => say(h, format!("{} a grenade", if c.r[14] == YOU_THROW { "you throw" } else { "someone else throws" })),
        STEP => {
            let n = MATCH_STEPS.fetch_add(1, Relaxed);
            bring(h, c.r[1], n);
            for &(_, i) in summons().iter().filter(|e| e.0 == n) {
                crate::guest_call(c, SUMMON, &[this, c.r[1], i]);
            }
        }
        PLG_ENTRY => {
            if env("REVS_CRASH_TEST").is_some_and(|v| v == "plaga") {
                c.r[1] = h.rd32(this + PLAGA_COUNT) + 1;
            }
            let (list, n, b) = (h.rd32(this + PLAGAS), h.rd32(this + PLAGA_COUNT), c.r[1]);
            say(h, format!("a plaga comes out of box {b} (kind {}; {n} plagas, class {:#x})", c.r[2], h.rd32(list + PLAGA_SIZE * b)));
        }
        START | MAIN => {
            let mvt = h.rd32(this + 8);
            let o = if mvt == 0 { 0 } else { h.rd32(mvt + 0x140) };
            if o == 0 {
                return;
            }
            let (b, kind) = (h.rd32(o + 0x224), h.rd32(mvt + KIND));
            let mut steps = STEPS.lock().unwrap();
            let steps = steps.get_or_insert_with(HashMap::new);
            if addr == START {
                steps.insert(this, 0);
                say(h, format!("enemy of kind {kind} enters, box {b}"));
                return;
            }
            let Some(after) = plaga_after() else { return };
            let n = steps.entry(this).or_insert(0);
            *n += 1;
            if (2..=4).contains(&kind) && h.rd8(this + APPEARS) == 0 {
                h.wr8(this + CARRIES, 1);
                if after != 0 && *n == after {
                    h.wr8(this + APPEARS, 1);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{place, NONE};

    #[test]
    fn creatures_of_players_5_to_8_get_one_of_the_three_places() {
        const OWN: [u32; 3] = [NONE; 3];
        // Players 2-4: their own place, whatever is there ...
        assert_eq!([0, 1, 2].map(|i| place(i, [3, 3, 3], OWN)), [0, 1, 2]);
        assert_eq!(place(1, [0, 4, 0], [NONE, 1, NONE]), 1);
        // ... unless another player's Creature has it.
        assert_eq!(place(0, [4, 0, 3], [3, NONE, NONE]), 1);
        assert_eq!(place(0, [0, 0, 3], [3, NONE, NONE]), 0);
        // 5-8: a free one, starting at their number.
        assert_eq!([3, 4, 5, 6].map(|i| place(i, [0, 0, 0], OWN)), [0, 1, 2, 0]);
        assert_eq!(place(3, [3, 5, 0], OWN), 2);
        // None free: a Creature in the field.
        assert_eq!(place(3, [5, 3, 3], OWN), 1);
        assert_eq!(place(5, [1, 2, 5], OWN), 2);
    }
}
