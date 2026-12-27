//! The pause for everyone in a split-screen match (plan section 16): when one
//! person pauses, the match stands still in every part.
//!
//! Player 1's part decides (`Core`); the others ask it (`Ask`) and do what it
//! says (gamekit.rs `Frame::Pause`). Each part stops its own match with the
//! game's paused flag (`GM_CtrlParam::Pause`), without the game's pause
//! dialog: objects, health and the match's clocks stand still, the network
//! goes on. Going on is counted down, 3 seconds; player 1's part tells how
//! much is left, so that every part starts within one step (50 ms) of the
//! others: a part that played alone would hit players who still stand.
//!
//! End match: the match's own end, started at its fade and without
//! `OnGameOver` (no records, no profile); the results' OK is pressed behind
//! it (autonav.rs) and leads straight to the lobby (flow.rs).
//!
//! Alone (one person) it is the same pause (user, 2026-12-24), in Coin Shoot
//! too; the game's own dialog never opens. Coin Shoot is left the way the
//! game's dialog leaves it (`QUITTING`), to the main menu.

use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

/// `GM_Task_Mis_Main::Frame(void*)`: the match's step. Paused it only shifts
/// the clock bases and runs `GM_CtrlLayout::Frame_Pause()` (the dialog; 0:
/// quit) / `DrawPause()`, both left out here.
const MIS_FRAME: u32 = 0x168ed0;
const FRAME_PAUSE: u32 = 0x65ecc;
const DRAW_PAUSE: u32 = 0x643b4;
/// `GM_Task_Mis_Main::_Frame_MissionEnd(GM_CtrlMain*)`: counts the task's
/// +8 down (-1: not ending); the picture fades out from 12 on, at 0 the match
/// is over: `OnGameOver`, the session made ready for a rematch, the results.
const MISSION_END: u32 = 0x1681b0;
const END_COUNT: u32 = 8;
const END_FROM: u32 = 13;
/// Seconds a part may take from "End match" to the match's end (usually 1).
const END_BY: f64 = 5.0;
/// ... and the lobby has to be there by then (it takes 2-4 s).
const LOBBY_BY: f64 = 10.0;
/// `GM_CtrlMain_EventHandler::OnGameOver(long)`: the results' figures, the
/// profile, the high scores, the save.
const GAME_OVER: u32 = 0x130ffc;
/// `GM_Task_Mis_Main::Render(void*)`: paused it draws only the dialog. Our
/// pause lifts the flag while the match is drawn (pauseui.rs dims it).
const RENDER: u32 = 0x167f80;
/// `GM_CtrlParam` +0x1da: the paused flag.
const PAUSED: u32 = PARAM + 0x1da;
pub const HOOKS: [u32; 5] = [MIS_FRAME, FRAME_PAUSE, DRAW_PAUSE, GAME_OVER, RENDER];
/// `GM_CtrlParam::Pause(bool)` and the static object.
const PAUSE: u32 = 0x1551dc;
const PARAM: u32 = 0x392288;

/// No press counts for so long after the pause opened (seconds).
const DEAF: f64 = 0.5;
/// The countdown.
const COUNT: f64 = 3.0;
/// Pause presses do nothing for so long after it.
const CALM: f64 = 1.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Play,
    /// Stopped by player `who` (0-3), or (None) by a lost controller.
    Stopped { who: Option<u32> },
    Count,
    /// Player 1 ended the match for everyone.
    Ending,
}

/// What a press did.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Done,
    /// Not counted, without a sound.
    Nothing,
    /// Not this person's to decide: the error sound.
    Error,
}

/// The state of the pause, as player 1's part has it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Core {
    pub phase: Phase,
    /// When the phase began (seconds).
    since: f64,
    /// The last countdown's end.
    counted: f64,
    /// Whose controller is gone (a bit each), and for whom player 1 went on.
    lost: u8,
    excused: u8,
    /// Player 1 is asked whether to end the match.
    asking: bool,
}

impl Core {
    const START: Core = Core { phase: Phase::Play, since: 0.0, counted: f64::NEG_INFINITY, lost: 0, excused: 0, asking: false };

    fn to(&mut self, phase: Phase, now: f64) -> Answer {
        (self.phase, self.since, self.asking) = (phase, now, false);
        Answer::Done
    }

    fn pause(&mut self, p: u32, now: f64) -> Answer {
        match self.phase {
            Phase::Stopped { .. } | Phase::Ending => Answer::Nothing,
            Phase::Play if now - self.counted < CALM => Answer::Nothing,
            _ => self.to(Phase::Stopped { who: Some(p) }, now),
        }
    }

    /// The window lost the focus: as if player 1 paused, but always.
    fn focus_lost(&mut self, now: f64) {
        if matches!(self.phase, Phase::Play | Phase::Count) {
            self.to(Phase::Stopped { who: Some(0) }, now);
        }
    }

    fn go_on(&mut self, p: u32, now: f64) -> Answer {
        let Phase::Stopped { who } = self.phase else { return Answer::Nothing };
        if now - self.since < DEAF {
            return Answer::Nothing;
        }
        if p != 0 && (who != Some(p) || self.asking) {
            return Answer::Error;
        }
        self.excused |= self.lost;
        self.to(Phase::Count, now)
    }

    /// End match (player 1 only, from the pause).
    fn end(&mut self, p: u32, now: f64) -> Answer {
        match self.phase {
            Phase::Stopped { .. } if p == 0 => self.to(Phase::Ending, now),
            _ => Answer::Nothing,
        }
    }

    /// Whose controllers are gone now (a bit each).
    fn pads(&mut self, lost: u8, now: f64) {
        self.excused &= lost;
        let new = lost & !self.lost;
        self.lost = lost;
        match self.phase {
            Phase::Play | Phase::Count if new & !self.excused != 0 => {
                self.to(Phase::Stopped { who: None }, now);
            }
            Phase::Stopped { who: None } if lost & !self.excused == 0 => {
                self.to(Phase::Count, now);
            }
            _ => {}
        }
    }

    /// Each step: the countdown's end.
    fn step(&mut self, now: f64) {
        if self.phase == Phase::Count && now - self.since >= COUNT {
            self.counted = now;
            self.to(Phase::Play, now);
        }
    }

    fn message(&self, now: f64) -> Vec<u8> {
        let (phase, who) = match self.phase {
            Phase::Play => (0, 255),
            Phase::Stopped { who } => (1, who.map_or(255, |p| p as u8)),
            Phase::Count => (2, 255),
            Phase::Ending => (3, 255),
        };
        let left = if phase == 2 { ((COUNT - (now - self.since)).max(0.0) * 1000.0) as u16 } else { 0 };
        let [a, b] = left.to_le_bytes();
        vec![FROM_HOST, phase, who, self.lost, self.excused, self.asking as u8, a, b]
    }

    /// A guest: player 1's word.
    fn read(&mut self, m: &[u8], now: f64) -> bool {
        let &[FROM_HOST, phase, who, lost, excused, asking, a, b] = m else { return false };
        let left = u16::from_le_bytes([a, b]) as f64 / 1000.0;
        let (phase, since) = match phase {
            0 => (Phase::Play, now),
            1 => (Phase::Stopped { who: (who < 4).then_some(who as u32) }, now),
            2 => (Phase::Count, now - (COUNT - left)),
            3 => (Phase::Ending, now),
            _ => return false,
        };
        // (The same stop: since when stays, for the half second.)
        let since = if phase == self.phase && phase != Phase::Count { self.since } else { since };
        (self.phase, self.since, self.lost, self.excused, self.asking) = (phase, since, lost, excused, asking != 0);
        true
    }
}

/// A message's first byte: player 1's state, or what a guest asks.
const FROM_HOST: u8 = 0;
const FROM_GUEST: u8 = 1;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ask {
    Pause,
    GoOn,
}

struct State {
    core: Core,
    /// The state changed (player 1's part): to be told.
    told: Option<Core>,
    asked: Vec<Ask>,
    /// Player 1's part: between "Mission start" and MISSION OVER.
    live: bool,
}

static STATE: Mutex<State> = Mutex::new(State { core: Core::START, told: None, asked: Vec::new(), live: false });
/// The game's paused flag is ours.
static STANDS: AtomicBool = AtomicBool::new(false);
/// The match was ended for everyone (no results, nothing kept): until a menu
/// or the next match.
static ENDED: AtomicBool = AtomicBool::new(false);
/// ... and "Returning to the Match screen..." covers what the game shows:
/// until the lobby, never for good (`watch`).
static LEAVING: AtomicBool = AtomicBool::new(false);
/// Since when (`now`'s bits).
static SINCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// This part still had a link then.
static LINKED: AtomicBool = AtomicBool::new(false);

pub fn leaving() -> bool {
    LEAVING.load(Relaxed)
}

/// This match was ended for everyone (stats.rs: it isn't counted).
pub fn ended() -> bool {
    ENDED.load(Relaxed)
}

/// flow.rs: the game goes to another screen. `menu`: not the match's own end
/// or its results.
pub fn jumped(menu: bool) {
    if menu {
        ENDED.store(false, Relaxed);
        LEAVING.store(false, Relaxed);
        LAST_STEP.store(0, Relaxed);
        STATE.lock().unwrap().live = false;
        if ALONE.swap(false, Relaxed) {
            // (QUITTING stays: the match is still drawn once.)
            STATE.lock().unwrap().core = Core::START;
            STANDS.store(false, Relaxed);
        }
    }
}

/// Why the cover goes though the lobby didn't come.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Uncover {
    LinkLost,
    TooLong,
}

/// `since`: seconds since "Yes"; `linked`: this part had a link then.
/// (Player 1 alone from before "Yes" on still comes to the lobby by itself.)
fn uncover(since: f64, linked: bool, links: usize) -> Option<Uncover> {
    if linked && links == 0 {
        Some(Uncover::LinkLost)
    } else if since > LOBBY_BY {
        Some(Uncover::TooLong)
    } else {
        None
    }
}

/// Each pass: the cover never stays when the lobby can't come. What the game
/// shows (its results, "Session Error") is seen and answered by hand then.
pub fn watch() {
    if !leaving() {
        return;
    }
    let since = now() - f64::from_bits(SINCE.load(Relaxed));
    match uncover(since, LINKED.load(Relaxed), crate::gamekit::connected_peers()) {
        None => return,
        Some(Uncover::LinkLost) => println!("pause: no link left {since:.1} s after the end: the game's screen shows"),
        Some(Uncover::TooLong) => println!("pause: ERROR: no lobby {since:.1} s after the end: the game's screen shows"),
    }
    LEAVING.store(false, Relaxed);
}

pub fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// This part's player (0-3), in a split-screen match or in one alone.
pub fn me() -> Option<u32> {
    match crate::split::child() {
        Some(p) => Some(p - 1),
        None => (crate::split::players() > 1 || alone()).then_some(0),
    }
}

/// A match with one person.
pub fn alone() -> bool {
    ALONE.load(Relaxed)
}

/// This part's match stands still.
pub fn stands() -> bool {
    STANDS.load(Relaxed)
}

/// The person of this part presses pause, or wants to go on.
pub fn pause() -> Answer {
    press(Ask::Pause)
}

pub fn go_on() -> Answer {
    press(Ask::GoOn)
}

/// When the match last ran a step (`now`'s bits); it does while it stands.
static LAST_STEP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Without a step for this long (seconds) it is no longer on.
const GONE: f64 = 1.0;

/// The match is on. `live` keeps its last value after it, so the lobby
/// paused when the window lost the focus (user, 2026-12-24).
fn in_match() -> bool {
    let last = f64::from_bits(LAST_STEP.load(Relaxed));
    last > 0.0 && now() - last < GONE
}

/// Player 1's part: the window lost the focus.
pub fn focus_lost() {
    let mut g = STATE.lock().unwrap();
    if g.live && in_match() && me() == Some(0) {
        println!("pause: the window lost the focus");
        g.core.focus_lost(now());
    }
}

/// End match (player 1's part).
pub fn end() -> Answer {
    match me() {
        Some(p) => STATE.lock().unwrap().core.end(p, now()),
        None => Answer::Nothing,
    }
}

/// Player 1 was asked whether to end the match, or answered.
pub fn set_asking(on: bool) {
    if me() == Some(0) {
        STATE.lock().unwrap().core.asking = on;
    }
}

/// The pause has just opened: no press counts yet.
pub fn deaf() -> bool {
    let g = STATE.lock().unwrap();
    now() - g.core.since < DEAF && matches!(g.core.phase, Phase::Stopped { .. })
}

/// For the picture: this part's player, the phase, the players whose
/// controllers are gone (player 1 went on without the others), what is left
/// of the countdown.
pub fn seen() -> Option<(u32, Phase, u8, f64)> {
    // (Alone too, when the match itself is over.)
    if leaving() {
        return Some((me().unwrap_or(0), Phase::Ending, 0, 0.0));
    }
    let p = me()?;
    let g = STATE.lock().unwrap();
    Some((p, g.core.phase, g.core.lost & !g.core.excused, COUNT - (now() - g.core.since)))
}

fn press(a: Ask) -> Answer {
    let Some(p) = me() else { return Answer::Nothing };
    let (mut g, t) = (STATE.lock().unwrap(), now());
    if p == 0 && !g.live {
        return Answer::Nothing;
    }
    // A guest tries it on its copy for the sound; player 1's part decides.
    let mut copy = g.core;
    let core = if p == 0 { &mut g.core } else { &mut copy };
    let answer = match a {
        Ask::Pause => core.pause(p, t),
        Ask::GoOn => core.go_on(p, t),
    };
    if p > 0 && answer == Answer::Done {
        g.asked.push(a);
    }
    answer
}

/// What this part has to send: to all guests (player 1's part), or to player 1.
pub fn messages() -> Vec<Vec<u8>> {
    let mut g = STATE.lock().unwrap();
    match me() {
        Some(0) => {
            let core = g.core;
            if g.told == Some(core) || g.told.is_none() && core == Core::START {
                return Vec::new();
            }
            g.told = Some(core);
            vec![core.message(now())]
        }
        Some(p) => std::mem::take(&mut g.asked).into_iter().map(|a| vec![FROM_GUEST, p as u8, a as u8]).collect(),
        None => Vec::new(),
    }
}

/// Another part's message.
pub fn on_message(m: &[u8]) {
    let (mut g, t) = (STATE.lock().unwrap(), now());
    if me() == Some(0) {
        if !g.live {
            return;
        }
        match *m {
            [FROM_GUEST, p @ 1..=3, 0] => g.core.pause(p as u32, t),
            [FROM_GUEST, p @ 1..=3, 1] => g.core.go_on(p as u32, t),
            _ => return,
        };
    } else {
        g.core.read(m, t);
    }
}

/// A match starts or ends: nothing is paused.
pub fn reset() {
    let mut g = STATE.lock().unwrap();
    (g.core, g.told) = (Core::START, None);
    g.asked.clear();
    g.live = false;
    STANDS.store(false, Relaxed);
    ALONE.store(false, Relaxed);
    QUITTING.store(false, Relaxed);
}

/// `BioVS_CommonData` + VS mode, alone: Training's (the match of the Match
/// screen) and Coin Shoot's.
const VS_MODE: u32 = 0x391620 + 0x34;
const TRAINING: u8 = 4;
const COIN_SHOOT: u8 = 3;
/// The match running is one person's (`MIS_FRAME`).
static ALONE: AtomicBool = AtomicBool::new(false);
/// "End match" in Coin Shoot: the game's `Frame_Pause` answers "quit".
static QUITTING: AtomicBool = AtomicBool::new(false);

/// The match ends now as after "End match": its own end, no records, the
/// results' OK pressed behind "Returning to the Match screen..." (autonav.rs),
/// and from there to the screen the match came from (flow.rs).
fn begin_end(h: &Host, c: &mut Cpu, task: u32) {
    ENDED.store(true, Relaxed);
    LEAVING.store(true, Relaxed);
    LINKED.store(crate::gamekit::connected_peers() > 0, Relaxed);
    SINCE.store(now().to_bits(), Relaxed);
    crate::guest_call(c, PAUSE, &[PARAM, 0]);
    let at = task + END_COUNT;
    h.wr32(at, h.rd32(at).min(END_FROM));
}

/// The match's step while it ends: on to its end (true: the game's own step
/// is skipped).
fn ending_step(h: &Host, c: &mut Cpu) -> bool {
    if now() - f64::from_bits(SINCE.load(Relaxed)) > END_BY {
        // Never stuck in a match that stands: out as after a lost link.
        println!("pause: ERROR: the match did not end in {END_BY} s: leaving as after a lost link");
        reset();
        jumped(true);
        h.wr8(PAUSED, 0);
        crate::gamekit::drop_links();
        return false;
    }
    crate::guest_call(c, MISSION_END, &[c.r[0], c.r[1]]);
    c.r[0] = 1;
    true
}

/// At the entry of a HOOKS function; true: the game's own is skipped.
pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) -> bool {
    if addr == MIS_FRAME {
        LAST_STEP.store(now().to_bits(), Relaxed);
    }
    if addr == MIS_FRAME && !QUITTING.load(Relaxed) {
        let one = crate::split::child().is_none() && crate::split::players() <= 1 && crate::gamekit::connected_peers() == 0;
        ALONE.store(one && [TRAINING, COIN_SHOOT].contains(&h.rd8(VS_MODE)), Relaxed);
    }
    if QUITTING.load(Relaxed) && [FRAME_PAUSE, DRAW_PAUSE].contains(&addr) {
        c.r[0] = 0;
        return true;
    }
    let Some(p) = me() else { return addr == GAME_OVER && ENDED.load(Relaxed) };
    if addr == RENDER {
        if stands() {
            h.wr8(PAUSED, 0);
        }
        return false;
    }
    if addr == GAME_OVER {
        return ENDED.load(Relaxed);
    }
    if addr != MIS_FRAME {
        if stands() && addr == FRAME_PAUSE {
            c.r[0] = 1;
        }
        return stands();
    }
    if ENDED.load(Relaxed) {
        return ending_step(h, c);
    }
    let stand = {
        let (mut g, t) = (STATE.lock().unwrap(), now());
        if p > 0 && crate::gamekit::connected_peers() == 0 {
            g.core = Core::START;
        }
        // (Before "Mission start" and from MISSION OVER on nothing pauses.)
        if p == 0 {
            g.live = stands() || crate::input::input_on(h);
            if g.live {
                // (Alone the keyboard is there: only the notice, notice.rs.)
                g.core.pads(if alone() { 0 } else { crate::split::lost_pads() }, t);
            } else {
                g.core = Core::START;
            }
        }
        g.core.step(t);
        g.core.phase != Phase::Play
    };
    if stand != stands() {
        STANDS.store(stand, Relaxed);
        crate::guest_call(c, PAUSE, &[PARAM, stand as u32]);
        println!("pause: the match {} ({:?})", if stand { "stands" } else { "goes on" }, STATE.lock().unwrap().core.phase);
    }
    if stand {
        h.wr8(PAUSED, 1);
    }
    if STATE.lock().unwrap().core.phase == Phase::Ending {
        if alone() && h.rd8(VS_MODE) == COIN_SHOOT {
            println!("pause: Coin Shoot is left, as by the game's own pause");
            QUITTING.store(true, Relaxed);
            return false;
        }
        println!("pause: the match is ended for everyone");
        begin_end(h, c, c.r[0]);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stopped(p: u32) -> Core {
        let mut c = Core::START;
        assert_eq!(c.pause(p, 10.0), Answer::Done);
        c
    }

    #[test]
    fn the_cover_never_stays() {
        assert_eq!(uncover(2.0, true, 1), None);
        assert_eq!(uncover(0.1, true, 0), Some(Uncover::LinkLost));
        assert_eq!(uncover(LOBBY_BY + 0.1, true, 3), Some(Uncover::TooLong));
        // Everyone had left before "Yes": player 1's way to the lobby works.
        assert_eq!(uncover(2.0, false, 0), None);
        assert_eq!(uncover(LOBBY_BY + 0.1, false, 0), Some(Uncover::TooLong));
    }

    #[test]
    fn only_the_pauser_or_player_1_goes_on() {
        assert_eq!(stopped(1).go_on(2, 11.0), Answer::Error);
        assert_eq!(stopped(0).go_on(1, 11.0), Answer::Error);
        assert_eq!(stopped(1).go_on(1, 11.0), Answer::Done);
        assert_eq!(stopped(1).go_on(0, 11.0), Answer::Done);
    }

    #[test]
    fn no_press_counts_for_half_a_second() {
        let mut c = stopped(1);
        assert_eq!(c.go_on(1, 10.4), Answer::Nothing);
        assert_eq!(c.go_on(2, 10.4), Answer::Nothing, "no error sound either");
        assert_eq!(c.go_on(1, 10.5), Answer::Done);
    }

    #[test]
    fn the_first_of_two_presses_wins() {
        let mut c = stopped(2);
        assert_eq!(c.pause(1, 10.0), Answer::Nothing);
        assert_eq!(c.phase, Phase::Stopped { who: Some(2) });
    }

    #[test]
    fn play_starts_after_the_countdown() {
        let mut c = stopped(1);
        c.go_on(1, 11.0);
        c.step(13.9);
        assert_eq!(c.phase, Phase::Count);
        c.step(14.0);
        assert_eq!(c.phase, Phase::Play);
        // Pausing again only a second later; the focus always.
        assert_eq!(c.pause(1, 14.9), Answer::Nothing);
        let mut d = c;
        d.focus_lost(14.1);
        assert_eq!(d.phase, Phase::Stopped { who: Some(0) });
        assert_eq!(c.pause(1, 15.0), Answer::Done);
    }

    #[test]
    fn a_press_stops_the_countdown() {
        let mut c = stopped(1);
        c.go_on(1, 11.0);
        assert_eq!(c.pause(2, 12.0), Answer::Done);
        c.step(20.0);
        assert_eq!(c.phase, Phase::Stopped { who: Some(2) });
    }

    #[test]
    fn a_lost_controller_stops_and_its_return_counts_down() {
        let mut c = Core::START;
        c.pads(0b110, 10.0);
        assert_eq!(c.phase, Phase::Stopped { who: None });
        assert_eq!(c.go_on(1, 11.0), Answer::Error);
        c.pads(0b100, 12.0);
        assert_eq!(c.phase, Phase::Stopped { who: None }, "the other is still gone");
        c.pads(0, 13.0);
        assert_eq!(c.phase, Phase::Count);
    }

    #[test]
    fn player_1_goes_on_without_a_lost_controller() {
        let mut c = Core::START;
        c.pads(0b10, 10.0);
        assert_eq!(c.go_on(0, 11.0), Answer::Done);
        c.pads(0b10, 12.0);
        c.step(14.0);
        assert_eq!(c.phase, Phase::Play, "the same one doesn't pause again");
        c.pads(0, 20.0);
        assert_eq!(c.phase, Phase::Play);
        c.pads(0b10, 30.0);
        assert_eq!(c.phase, Phase::Stopped { who: None }, "until it was back");
    }

    #[test]
    fn only_player_1_ends_the_match_and_only_from_the_pause() {
        assert_eq!({ Core::START }.end(0, 1.0), Answer::Nothing);
        let mut c = stopped(1);
        assert_eq!(c.end(1, 11.0), Answer::Nothing);
        assert_eq!(c.end(0, 11.0), Answer::Done);
        assert_eq!((c.pause(1, 12.0), c.go_on(0, 12.0)), (Answer::Nothing, Answer::Nothing));
        c.pads(0b10, 12.0);
        c.focus_lost(12.0);
        assert_eq!(c.phase, Phase::Ending);
        let mut guest = Core::START;
        assert!(guest.read(&c.message(12.0), 50.0) && guest.phase == Phase::Ending);
    }

    #[test]
    fn a_return_does_not_end_a_persons_pause() {
        let mut c = stopped(1);
        c.pads(0b100, 11.0);
        c.pads(0, 12.0);
        assert_eq!(c.phase, Phase::Stopped { who: Some(1) });
    }

    #[test]
    fn the_message_carries_what_is_left() {
        let mut c = stopped(1);
        c.go_on(1, 11.0);
        let mut guest = Core::START;
        assert!(guest.read(&c.message(11.5), 100.0));
        guest.step(102.4);
        assert_eq!(guest.phase, Phase::Count);
        guest.step(102.501);
        assert_eq!(guest.phase, Phase::Play);
        assert!(guest.read(&stopped(2).message(10.0), 200.0));
        assert_eq!(guest.phase, Phase::Stopped { who: Some(2) });
        assert!(!guest.read(&[FROM_GUEST, 1, 0], 200.0));
    }
}
