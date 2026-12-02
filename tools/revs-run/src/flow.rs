//! Menu flow changes, made where the game picks its next menu.
//!
//! The menus are tasks run by a script (`BioVS_GameTaskManager`); a button's
//! action ends in `JumpNext(id)` (0x83aa0, called from 0x81dc8) with the next
//! menu's id. Ids seen (negative: script states):
//!   -4 main menu, -10 / -280 Local Match menu (Create / Join / Profile; -280
//!   when backing out of Create Session or leaving a lobby), -283 Create
//!   Session (team mode, COM players), -286 Number of Players, -287 the host's
//!   lobby, -288 its leave dialog, -303.. the guest's session list and lobby, 61 the results, -497 the
//!   rematch question ("Would you like a rematch in the same session?", an
//!   overlay on the results), 65535 its Yes (back to the session's lobby).
//!
//! - Player 1 never sees the Local Match menu: a jump to it goes to Create
//!   Session instead, and from Create Session (Back) to the main menu. Join
//!   Session found nothing on one PC and Profile only shows Local Match
//!   records (for a Records screen later). Split-screen players 2-4 still go
//!   through it to Join Session (autonav.rs).
//! - The rematch question is answered Yes for every player without showing
//!   it: its jump becomes the Yes's.
//!
//! - `--fast-join` (split-screen players 2-4): until Join Session's search
//!   (-303, nothing on the network before it) the copy's game steps run back
//!   to back (uikit.rs) and the company logo screens' and fades' timers (real
//!   time) read as long past; autonav.rs taps through the menus with short
//!   waits. The search shows ~1.6 s after starting, and runs the same way
//!   once player 1's session is found (until its list): the lobby at ~2.7 s. The menus are not skipped: their
//!   handlers set the match up (the main menu: `SetNetworkAreaFlag(false)`,
//!   Local Match: `SetVSMode(2)`, the team format, the Local Match menu: the
//!   host wallpaper...). Jumping past them (title or main menu straight to
//!   Join Session's search, -303) got player 2 to the lobby, but it was
//!   dropped as the match loaded and a COM player took its place.
//!
//! REVS_JUMPLOG=1 prints every jump (id, current, return address, seconds,
//! game steps run).

use crate::{Cpu, Host};

/// `BioVS_GameTaskManager::JumpNext(long)`.
pub const JUMP_NEXT: u32 = 0x83aa0;
/// Its call at the end of a button's action.
const FROM_ACTION: u32 = 0x81dc8;
/// `this` + 0x18: the current task id.
const CURRENT: u32 = 0x18;

const MAIN_MENU: i32 = -4;
const LOCAL_MENU: i32 = -10;
/// The Local Match menu again, when backing out of Create Session or leaving
/// a lobby.
const LOCAL_MENU_BACK: i32 = -280;
const CREATE_SESSION: i32 = -283;
const REMATCH: i32 = -497;

/// `--fast-join` (split-screen players 2-4): the logos and the title rushed,
/// the menus tapped through quickly.
static FAST_JOIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_fast_join() {
    FAST_JOIN.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn fast_join() -> bool {
    FAST_JOIN.load(std::sync::atomic::Ordering::Relaxed)
}

/// `--fast-join`: the title has been left (for the main menu).
static PAST_TITLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--fast-join`: the title has been left (later screens without buttons are
/// not the title).
pub fn past_title() -> bool {
    PAST_TITLE.load(std::sync::atomic::Ordering::Relaxed)
}

/// `--fast-join`: Join Session's search was reached.
static AT_SEARCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `--fast-join`: the search's session list showed.
static AT_LIST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Join Session's search (Local Match menu, Join Session).
const JOIN_SEARCH: i32 = -303;
/// Its session list.
const JOIN_LIST: i32 = -306;

/// `--fast-join` player 2-4 on the logos, the title or the menus before
/// Join Session's search (nothing on the network yet), and on the search
/// itself once player 1's session is found (the game shows "Searching..." for
/// ~120 steps, 6 s, however soon it finds one): uikit.rs runs game steps back
/// to back and the fades' waits are skipped.
pub fn boot_turbo() -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if !fast_join() || crate::split::child().is_none() {
        return false;
    }
    !AT_SEARCH.load(Relaxed) || (!AT_LIST.load(Relaxed) && crate::gamekit::available_peers() > 0)
}

/// `CMN_Timer::GetMilliSeconds()`: the company logo, mascot and "HI" screens
/// (`Bio4_CTTask_CompanyAttract`, task 3) and the data load after them wait on
/// it, in real time, so faster steps alone don't shorten them.
pub const TIMER_MS: u32 = 0x712b8;
/// Callers whose waits are skipped: `CompanyAttract::_Frame_Company`,
/// `_Frame_Mascot`, `_Frame_HI`, `Bio4_CTTask_DataLoad::_Frame_Loading` and
/// the fades (`Bio4_DispCtrl::Sync`, ~1 s each).
const SKIPPED_WAITS: [(u32, u32); 3] = [(0x519d0, 0x5313c), (0x548d8, 0x548d8 + 1044), (0x1a784, 0x1a784 + 660)];

/// At `TIMER_MS`'s entry: true (r0 = a minute) to skip it, for a boot wait of
/// a `--fast-join` player 2-4.
pub fn on_timer_ms(c: &mut Cpu) -> bool {
    let lr = c.r[14];
    if !boot_turbo() || !SKIPPED_WAITS.iter().any(|&(a, b)| (a..b).contains(&lr)) {
        return false;
    }
    c.r[0] = 60_000;
    true
}

/// The task manager (`JumpNext`'s this).
static MANAGER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The title screen's task: the menus' ids are steps of its script.
const TITLE: i32 = 61;

/// The title screen is up (its task runs; the menus are steps of it).
pub fn on_title(h: &Host) -> bool {
    let m = MANAGER.load(std::sync::atomic::Ordering::Relaxed);
    m != 0 && h.rd32(m + CURRENT) as i32 == TITLE
}
const REMATCH_YES: i32 = 65535;

fn log_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_JUMPLOG").is_some())
}

/// The id to jump to instead of `to`, from `cur`.
fn instead(cur: i32, to: i32, child: bool) -> i32 {
    match to {
        // (JumpNext moves the menu script: called from outside it, the
        // script's next step undoes it, so a button's own jump is changed.)
        LOCAL_MENU | LOCAL_MENU_BACK if !child && cur == CREATE_SESSION => MAIN_MENU,
        LOCAL_MENU | LOCAL_MENU_BACK if !child => CREATE_SESSION,
        REMATCH => REMATCH_YES,
        _ => to,
    }
}

/// At `JUMP_NEXT`'s entry.
pub fn on_jump(h: &Host, c: &mut Cpu) {
    let (to, cur) = (c.r[1] as i32, h.rd32(c.r[0] + CURRENT) as i32);
    MANAGER.store(c.r[0], std::sync::atomic::Ordering::Relaxed);
    let from_action = c.r[14] == FROM_ACTION;
    let child = crate::split::child().is_some();
    let new = if from_action {
        instead(cur, to, child)
    } else {
        to
    };
    if log_on() {
        println!("jump: {to} from {cur} (lr {:#x}, {:.2} s, step {}){}", c.r[14], h.ui.now(), h.ui.steps, if new != to { format!(" -> {new}") } else { String::new() });
    }
    if from_action && to == MAIN_MENU && cur == TITLE {
        PAST_TITLE.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if new == JOIN_SEARCH {
        AT_SEARCH.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if new == JOIN_LIST {
        AT_LIST.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    c.r[1] = new as u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_match_menu_is_skipped_both_ways() {
        assert_eq!(instead(MAIN_MENU, LOCAL_MENU, false), CREATE_SESSION);
        assert_eq!(instead(CREATE_SESSION, LOCAL_MENU, false), MAIN_MENU);
        assert_eq!(instead(CREATE_SESSION, LOCAL_MENU_BACK, false), MAIN_MENU);
        // Leaving the lobby (its dialog's Yes) goes back to Create Session.
        assert_eq!(instead(-288, LOCAL_MENU_BACK, false), CREATE_SESSION);
        // Players 2-4 go through it to Join Session.
        assert_eq!(instead(MAIN_MENU, LOCAL_MENU, true), LOCAL_MENU);
    }

    #[test]
    fn rematch_question_is_answered_yes() {
        assert_eq!(instead(61, REMATCH, false), REMATCH_YES);
        assert_eq!(instead(61, REMATCH, true), REMATCH_YES);
    }
}
