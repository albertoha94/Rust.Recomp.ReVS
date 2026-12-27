//! How many players each player has killed in the match, the same in every
//! window (leaderboard.rs).
//!
//! The game counts a kill only where the killer is played: a person's in
//! their own window, a computer player's in the host's (eight.rs
//! `KILL_PLAYER`; seen 2026-12-26, three guests' windows counted none of the
//! 9 kills between computer players). So each guest tells the host its own
//! player's number, and the host tells everybody all 8: when one changes, and
//! once a second for whoever came later (gamekit.rs `Frame::Kills`).
//!
//! A lost person's place is taken by a computer player, whose kills the host
//! counts: they are added to the last number the person's window told. If the
//! person comes back their window may count from 0 again: it says which
//! count its number is of, and a new one goes on top of the old one.
//!
//! (Somebody killed by a computer player, or by a guest they aren't connected
//! to, can count that kill too, `Set_AimDamage` 0xf17d8, `IsConnected`: a
//! guest tells only its own player's kills, and the host is connected to all.)
//!
//! `table` has nothing to say while a window hasn't told its number: then
//! the leaderboard has no Kills column, rather than a wrong one.

use crate::Host;
use std::sync::Mutex;

/// Told again after this long, and not known any more after `OLD` seconds.
const EVERY: f64 = 1.0;
const OLD: f64 = 4.0;
/// A message starts with the player whose number it has, or this: all 8.
const ALL: u8 = 0xff;

struct State {
    guest: bool,
    me: usize,
    /// As counted in this window.
    here: [u16; 8],
    /// The host: what each guest's window told last, and when. A guest: what
    /// the host told (`all_at`).
    told: [u16; 8],
    told_at: [f64; 8],
    all_at: f64,
    /// The host: which count (`count`) each `told` is of, and what a person's
    /// earlier ones in this match came to.
    count_of: [u32; 8],
    before: [u16; 8],
    /// The match is being played: a new count now is a person who came back,
    /// not a window that starts the match a moment later.
    playing: bool,
    /// The number of this window's count: another one each match, and in
    /// each window.
    count: u32,
    /// Sent last, and when.
    sent: Option<(Vec<u8>, f64)>,
}

impl State {
    const NEW: State = State { guest: false, me: 0, here: [0; 8], told: [0; 8], told_at: [f64::MIN; 8], all_at: f64::MIN, count_of: [0; 8], before: [0; 8], playing: false, count: 0, sent: None };

    /// The numbers, if they are known (`guests`: windows connected).
    fn table(&self, guests: usize, now: f64) -> Option<[u16; 8]> {
        if self.guest {
            let mut t = self.told;
            // (Your own: from here, without the way to the host and back. If
            // you came back, the host's has more.)
            let own = t.get_mut(self.me)?;
            *own = self.here[self.me].max(*own);
            return (now - self.all_at < OLD).then_some(t);
        }
        let heard = self.told_at.iter().filter(|&&t| now - t < OLD).count();
        (heard >= guests).then(|| std::array::from_fn(|p| self.before[p].saturating_add(self.told[p]).saturating_add(self.here[p])))
    }

    fn message(&mut self, guests: usize, now: f64) -> Option<Vec<u8>> {
        let m = if self.guest {
            let mut m = vec![self.me as u8];
            m.extend(self.here.get(self.me)?.to_le_bytes());
            m.extend(self.count.to_le_bytes());
            m
        } else {
            // (Nothing to say before every guest has told its number.)
            let mut m = vec![ALL];
            m.extend(self.table(guests, now)?.iter().flat_map(|k| k.to_le_bytes()));
            m
        };
        if self.sent.as_ref().is_some_and(|(last, at)| *last == m && now - at < EVERY) {
            return None;
        }
        self.sent = Some((m.clone(), now));
        Some(m)
    }

    fn on_message(&mut self, m: &[u8], now: f64) {
        let n = |i: usize| u16::from_le_bytes([m[i], m[i + 1]]);
        if self.guest && m.len() == 17 && m[0] == ALL {
            self.told = std::array::from_fn(|p| n(1 + 2 * p));
            self.all_at = now;
        } else if !self.guest && m.len() == 7 && (1..8).contains(&m[0]) {
            let (p, count) = (m[0] as usize, u32::from_le_bytes([m[3], m[4], m[5], m[6]]));
            if self.playing && count != self.count_of[p] {
                self.before[p] = self.before[p].saturating_add(self.told[p]);
            }
            (self.told[p], self.count_of[p], self.told_at[p]) = (n(1), count, now);
        }
    }

    /// (Who told its number stays: only the numbers go.)
    fn clear(&mut self, count: u32) {
        (self.here, self.told, self.before, self.playing, self.count) = ([0; 8], [0; 8], [0; 8], false, count);
    }
}

static STATE: Mutex<State> = Mutex::new(State::NEW);

/// The match's numbers start again (eight.rs `EVE_CLEAR`).
pub fn clear() {
    use std::hash::{BuildHasher, Hasher};
    let any = std::collections::hash_map::RandomState::new().build_hasher().finish() as u32;
    STATE.lock().unwrap().clear(any);
}

/// The match is on screen, being played.
pub fn playing() {
    STATE.lock().unwrap().playing = true;
}

/// Each pass in a match: what this window counts, and what it has to send (a
/// guest: to the host only).
pub fn messages(h: &Host, now: f64) -> Option<Vec<u8>> {
    let guests = crate::gamekit::connected_peers();
    let (guest, me) = (crate::gamekit::is_guest(), crate::recolor::local_player());
    let mut g = STATE.lock().unwrap();
    (g.guest, g.me) = (guest, me);
    g.here = std::array::from_fn(|p| crate::eight::kills_by(h, p as u32, 8).min(u16::MAX as u32) as u16);
    if guests == 0 {
        return None;
    }
    g.message(guests, now)
}

pub fn on_message(m: &[u8], now: f64) {
    STATE.lock().unwrap().on_message(m, now);
}

/// Every player's kills, if this window knows them all.
pub fn table(now: f64) -> Option<[u16; 8]> {
    let guests = if crate::gamekit::is_guest() { 0 } else { crate::gamekit::connected_peers() };
    STATE.lock().unwrap().table(guests, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_window_ends_with_the_same_numbers() {
        let mut host = State::NEW;
        let mut guest = State { guest: true, me: 1, ..State::NEW };
        // Nobody has told anything: no numbers.
        assert_eq!((host.table(1, 0.0), guest.table(0, 0.0)), (None, None));
        assert_eq!(host.message(1, 0.0), None);
        host.here = [2, 0, 0, 0, 5, 0, 0, 0];
        guest.here[1] = 3;
        // What a guest counts for others isn't told: only its own.
        guest.here[4] = 9;
        host.on_message(&guest.message(0, 0.0).unwrap(), 0.0);
        let all = host.message(1, 0.1).unwrap();
        guest.on_message(&all, 0.1);
        assert_eq!(host.table(1, 0.1), Some([2, 3, 0, 0, 5, 0, 0, 0]));
        assert_eq!(guest.table(0, 0.1), host.table(1, 0.1));
        // Told again only after a second, or when a number changes.
        assert_eq!(host.message(1, 0.5), None);
        assert!(host.message(1, 1.2).is_some());
        host.here[0] = 3;
        assert!(host.message(1, 1.3).is_some());
        // The person is gone: the computer player's kills come on top.
        host.here[1] = 1;
        assert_eq!(host.table(0, 60.0).unwrap()[1], 4);
        // Messages that aren't for this window, or make no sense.
        guest.on_message(&[1, 9, 0, 0, 0, 0, 0], 2.0);
        host.on_message(&all, 2.0);
        host.on_message(&[0, 9, 0, 0, 0, 0, 0], 2.0);
        host.on_message(&[1], 2.0);
        assert_eq!(host.table(0, 2.0).unwrap()[..2], [3, 4]);
        // The host stopped telling: not known.
        assert_eq!(guest.table(0, 60.0), None);
    }

    /// A person is lost after some kills, a computer player goes on for
    /// them, they come back, twice: nothing is lost or counted twice.
    #[test]
    fn a_person_who_leaves_and_comes_back_goes_on() {
        let mut host = State::NEW;
        let guest = |count, kills| State { guest: true, me: 2, count, here: std::array::from_fn(|p| if p == 2 { kills } else { 0 }), ..State::NEW };
        let two = |s: &State| s.table(0, 100.0).unwrap()[2];
        // The guest's window still tells the last match's number while the
        // host has begun the next one: gone with the guest's own start.
        host.on_message(&guest(7, 5).message(0, 0.0).unwrap(), 0.0);
        host.clear(1);
        host.on_message(&guest(7, 5).message(0, 0.0).unwrap(), 0.0);
        host.on_message(&guest(8, 0).message(0, 0.0).unwrap(), 0.0);
        assert_eq!(two(&host), 0);
        host.playing = true;
        host.on_message(&guest(8, 3).message(0, 0.0).unwrap(), 0.0);
        assert_eq!(two(&host), 3);
        // Lost: the computer player kills 2 more, counted by the host.
        host.here[2] = 2;
        assert_eq!(two(&host), 5);
        // Back in the same window, its count still there.
        host.on_message(&guest(8, 3).message(0, 0.0).unwrap(), 0.0);
        assert_eq!(two(&host), 5);
        // Back in a new window, which counts from 0.
        for kills in [0, 0, 1] {
            host.on_message(&guest(9, kills).message(0, 0.0).unwrap(), 0.0);
        }
        assert_eq!(two(&host), 6);
        host.here[2] = 3;
        host.on_message(&guest(10, 2).message(0, 0.0).unwrap(), 0.0);
        assert_eq!(two(&host), 9);
        // That window shows all of it for its own player.
        let mut back = guest(10, 2);
        back.on_message(&host.message(0, 0.0).unwrap(), 0.0);
        assert_eq!(back.table(0, 0.0).unwrap()[2], 9);
        // The next match starts from 0.
        host.clear(2);
        host.on_message(&guest(11, 0).message(0, 0.0).unwrap(), 0.0);
        assert_eq!((host.playing, two(&host)), (false, 0));
    }
}
