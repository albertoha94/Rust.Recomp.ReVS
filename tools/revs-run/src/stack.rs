//! What you pick up fills the stacks you already carry.
//!
//! The game's own pickup (`BioVS_GameAttacheCase::Regist` 0x110e40) always
//! takes the first free slot of the attache case, also for one bullet when a
//! stack of the same kind has room: only the inventory's Combine puts them
//! together. Here a pickup first fills the stacks of its kind that have room,
//! in the case's order, up to the game's own limits (its combine table), and
//! only what is left takes a new slot, by the game's own code.
//!
//! Only your own pickups come this way (`GM_CtrlParam::Set_AC_GetItem`, called
//! for something on the ground and for an item box). Start sets, Give, Combine
//! and the computer players' cases don't.

use crate::{Cpu, Host};

/// `GM_CtrlParam::Set_AC_GetItem(this, ushort item, short count)`: 1 if the
/// case took it, else the game plays its error sound and leaves it there.
pub const GET_ITEM: u32 = 0x154e20;
/// Return address in `GM_CtrlMain_Player::_PickUpItem`: from the ground. Its
/// frame has the `GM_CtrlMain` at +0x18 and the item's number at +0x20.
const FROM_GROUND: u32 = 0x13d230;
/// The items on the ground (`GM_CtrlMain` +0x2c, 0x20 each): their count.
const FIELD: u32 = 0x2c;
const GROUND_SIZE: u32 = 0x20;
const GROUND_COUNT: u32 = 0x40c;

/// The player's case (player.rs): 10 slots, the item at +8, its count at +0xc.
const CASE: u32 = 0x392288;
const SLOTS: u32 = 10;
const SLOT_SIZE: u32 = 0x2c;

/// `Bio4_ItemInfo`, the one object: items (how many, table of 0x14 bytes: id
/// +2, kind of ammo +0xd), the most ammo of each kind, and what Combine takes
/// (entries of 8 bytes: item, item, how, most).
const INFO: u32 = 0x390c88;
const AMMO_STACK: u8 = 0;
const ITEM_STACK: u8 = 2;

/// Puts `count` more on the stacks (each one's count now), in order, up to
/// `most` on each: what each one gets, and what is left.
fn fill(stacks: &[u32], most: u32, count: u32) -> (Vec<u32>, u32) {
    let mut left = count;
    let gets = stacks
        .iter()
        .map(|&has| {
            let n = most.saturating_sub(has).min(left);
            left -= n;
            n
        })
        .collect();
    (gets, left)
}

/// What a pickup does to the case.
#[derive(Debug, PartialEq)]
enum Take {
    /// As the game does it: a new slot, or refused.
    Game,
    /// Each stack gets this much; the rest (0: none) goes on to the game.
    Fill(Vec<u32>, u32),
}

/// `free`: the case has a free slot. `ground`: it lies on the ground, where a
/// rest can stay. An item box's can't (what it holds is fixed, and the other
/// windows are told only that it is empty): with no slot for the rest it is
/// refused whole, as in the game.
fn take(stacks: &[u32], most: u32, count: u32, free: bool, ground: bool) -> Take {
    let (gets, left) = fill(stacks, most, count);
    if left == count || (left > 0 && !free && !ground) {
        Take::Game
    } else {
        Take::Fill(gets, left)
    }
}

/// The most of an item on one stack: what the game's Combine allows for two of
/// the same item. None: it doesn't stack (weapons, sprays; two green herbs
/// make another item).
fn most(h: &Host, id: u16) -> Option<u32> {
    let (n, table) = (h.rd16(INFO + 0x68) as u32, h.rd32(INFO + 0x6c));
    let e = (0..n).map(|i| table + 8 * i).find(|&e| h.rd16(e) == id && h.rd16(e + 2) == id)?;
    let most = match h.rd8(e + 4) {
        ITEM_STACK => h.rd16(e + 6),
        AMMO_STACK => {
            let (items, table) = (h.rd16(INFO + 0x10) as u32, h.rd32(INFO + 0x14));
            let item = (0..items).map(|i| table + 0x14 * i).find(|&t| h.rd16(t + 2) == id)?;
            let kind = h.rd8(item + 0xd) as u32;
            if kind >= h.rd16(INFO + 0x28) as u32 {
                return None;
            }
            h.rd16(h.rd32(INFO + 0x2c) + 2 * kind)
        }
        _ => return None,
    };
    Some(most as u32)
}

/// A count is 16 bits; the word next to it stays.
fn set_count(h: &Host, a: u32, n: u32) {
    h.wr8(a, n as u8);
    h.wr8(a + 1, (n >> 8) as u8);
}

/// At the entry of `GET_ITEM`; true: all of it is on the stacks, the call is done.
pub fn on_get_item(h: &Host, c: &mut Cpu) -> bool {
    let (id, count) = (c.r[1] as u16, c.r[2] as u16 as i16);
    if c.r[0] != CASE || count <= 0 {
        return false;
    }
    let Some(most) = most(h, id) else { return false };
    let node = |i: u32| CASE + 4 + i * SLOT_SIZE;
    let item = |i: u32| h.rd32(node(i) + 8);
    let same: Vec<u32> = (0..SLOTS).filter(|&i| item(i) != 0 && h.rd16(item(i) + 2) == id).map(node).collect();
    let has: Vec<u32> = same.iter().map(|&n| h.rd16(n + 0xc) as u32).collect();
    let free = (0..SLOTS).any(|i| item(i) == 0);
    let ground = c.r[14] == FROM_GROUND;
    let Take::Fill(gets, left) = take(&has, most, count as u32, free, ground) else { return false };
    for ((&n, has), gets) in same.iter().zip(has).zip(gets) {
        set_count(h, n + 0xc, has + gets);
    }
    if left == 0 {
        c.r[0] = 1;
        return true;
    }
    if !free {
        let at = h.rd32(h.rd32(c.r[13] + 0x18) + FIELD) + h.rd32(c.r[13] + 0x20) * GROUND_SIZE;
        set_count(h, at + GROUND_COUNT, left);
    }
    c.r[2] = left;
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user's case: 5 and 1 grenades (5 at most), one more.
    #[test]
    fn a_stack_with_room_gets_it() {
        assert_eq!(take(&[5, 1], 5, 1, true, true), Take::Fill(vec![0, 1], 0));
        assert_eq!(take(&[5, 1], 5, 1, false, false), Take::Fill(vec![0, 1], 0));
    }

    #[test]
    fn only_the_rest_takes_a_new_slot() {
        assert_eq!(take(&[5, 4], 5, 3, true, true), Take::Fill(vec![0, 1], 2));
        assert_eq!(take(&[5, 4], 5, 3, true, false), Take::Fill(vec![0, 1], 2));
    }

    #[test]
    fn stacks_fill_in_case_order() {
        assert_eq!(fill(&[3, 5, 1, 0], 5, 7), (vec![2, 0, 4, 1], 0));
        assert_eq!(fill(&[40, 10], 50, 30), (vec![10, 20], 0));
    }

    #[test]
    fn no_room_or_no_stack_is_the_games() {
        assert_eq!(take(&[], 5, 1, true, true), Take::Game);
        assert_eq!(take(&[5, 5], 5, 1, true, true), Take::Game);
        assert_eq!(take(&[5, 5], 5, 1, false, true), Take::Game);
        // More than the most (never seen): left alone.
        assert_eq!(take(&[9], 5, 1, true, true), Take::Game);
    }

    /// A full case: the rest stays on the ground; a box keeps all of it.
    #[test]
    fn full_case() {
        assert_eq!(take(&[45], 50, 20, false, true), Take::Fill(vec![5], 15));
        assert_eq!(take(&[45], 50, 20, false, false), Take::Game);
    }

    #[test]
    fn nothing_is_lost_or_made() {
        for count in 1..60 {
            for (a, b) in [(0, 0), (5, 1), (49, 50), (50, 50), (13, 27)] {
                let (gets, left) = fill(&[a, b], 50, count);
                assert_eq!(gets.iter().sum::<u32>() + left, count);
                assert!(a + gets[0] <= 50 && b + gets[1] <= 50);
            }
        }
    }
}
