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
//! - The main menu's Match (the game's Local Match button) goes straight to
//!   Training's setup, the Match screen (matchscr.rs): the pages between
//!   (Single Player -8, Team / Free For All -265) only set the mode and the
//!   music the main menu plays already, and enter you as a player
//!   (`ConnectTraining`, at their OK): done here. Its Back goes to the main
//!   menu, without "Quit Training?" (-269).
//! - Coin Shoot (the game's Single Player button) goes straight to its first
//!   page (-258), and that page's Back (-256, the Single Player menu) to the
//!   main menu, and so do its results' OK (65536, "back" in the
//!   script) and Yes on its pause's quit question (task 39; the title's
//!   script then opens the old Single Player page by itself: it is not drawn
//!   and its Back is pressed for you, `skipping`).
//! - With people joined (split.rs) the Local Match button leads to Create
//!   Session instead of the Local Match menu, and Back there, or leaving the
//!   lobby, to the main menu. Split-screen players 2-4 still go through the
//!   Local Match menu to Join Session (autonav.rs).
//! - The first Local Match of a save never shows "Local Matches require
//!   Bluetooth. (...)" (-9, an overlay on the main menu; its OK jumps to -10):
//!   the jump goes where its OK leads. The game marks and saves "Local Match
//!   opened" (`BioVS_UserData` +0xd, `SetSelectedLocalMatch`, `Save(2)`) as it
//!   picks this jump (`BioVS_Hdl_Ttl_TMenu::TestCondition` 0x91350), not at the
//!   OK, so nothing is left out.
//! - The rematch question is answered Yes for every player without showing
//!   it: its jump becomes the Yes's.
//!
//! - Split-screen players 2-4 join fast (not with `--slow-join`): until Join Session's search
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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// `BioVS_GameTaskManager::JumpNext(long)`.
pub const JUMP_NEXT: u32 = 0x83aa0;
/// Its call at the end of a button's action.
const FROM_ACTION: u32 = 0x81dc8;
/// `BioVS_CTTask` + the id its button chose (there, `sp` + 0x14 is the task).
const TASK_NEXT: u32 = 0x18;
/// `this` + 0x18: the current task id.
const CURRENT: u32 = 0x18;

const MAIN_MENU: i32 = -4;
/// Options' How to Play (whose screen the Profile uses, profile.rs), and
/// the main menu's Reset Data: its question, and the task the title's script
/// starts on the way there.
const HOW_TO_PLAY: i32 = -241;
const RESET_QUESTION: i32 = -5;
const TITLE_TASK: i32 = 1;
const LOCAL_MENU: i32 = -10;
/// "Local Matches require Bluetooth...", the first time on a save.
const BLUETOOTH_NOTICE: i32 = -9;
/// The Local Match menu again, when backing out of Create Session or leaving
/// a lobby.
const LOCAL_MENU_BACK: i32 = -280;
const CREATE_SESSION: i32 = -283;
const REMATCH: i32 = -497;
/// The match, and what comes after it (the results).
const MATCH: i32 = 25;
const AFTER_MATCH: i32 = 27;
/// The results' first page.
const RESULTS: i32 = -482;
/// Single Player (Training / Coin Shoot), and again when backing out of
/// Coin Shoot.
const SINGLE_MENU: i32 = -8;
const SINGLE_MENU_BACK: i32 = -256;
const COIN_SHOOT: i32 = -258;
/// Training: Team / Free For All, the setup, "Quit Training?".
const TRAINING_MENU: i32 = -265;
const SETUP: i32 = -268;
const QUIT_TRAINING: i32 = -269;
/// The Match screen's pages alone: stage, "Beginning mission", character.
/// (The split lobby has its own.)
const SETUP_PAGES: [i32; 3] = [-271, -273, -276];
/// `BioVS_CommonData` + VS mode, and Training's (`SetVSMode(4)`).
const VS_MODE: u32 = 0x391620 + 0x34;
const TRAINING: u8 = 4;
/// `BioVS_LocalConnect` (static) and its `ConnectTraining()`.
const LOCAL_CONNECT: u32 = 0x391b88;
const CONNECT_TRAINING: u32 = 0xabf98;
/// `BioVS_LocalConnect::Close()`: ends the session (Training's too) and
/// clears its places.
const CLOSE_CONNECTION: u32 = 0xaac18;
/// The lobby's leave question.
const LEAVE_QUESTION: i32 = -288;

/// Split-screen players 2-4 join fast: the logos and the title rushed,
/// the menus tapped through quickly.
static FAST_JOIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// `--slow-join`.
pub fn set_slow_join() {
    FAST_JOIN.store(false, std::sync::atomic::Ordering::Relaxed);
}

pub fn fast_join() -> bool {
    FAST_JOIN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Fast join: the title has been left (for the main menu).
static PAST_TITLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Fast join: the title has been left (later screens without buttons are
/// not the title).
pub fn past_title() -> bool {
    PAST_TITLE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Fast join: Join Session's search was reached.
static AT_SEARCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Fast join: the search's session list showed.
static AT_LIST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Join Session's search (Local Match menu, Join Session).
const JOIN_SEARCH: i32 = -303;
/// Its session list.
const JOIN_LIST: i32 = -306;

/// Fast join player 2-4 on the logos, the title or the menus before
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
/// a fast joining player 2-4.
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
/// `people`: how many play on this PC (split-screen from 2).
fn instead(cur: i32, to: i32, child: bool, people: u32) -> i32 {
    let to = if to == BLUETOOTH_NOTICE && cur == MAIN_MENU { LOCAL_MENU } else { to };
    match to {
        // (JumpNext moves the menu script: called from outside it, the
        // script's next step undoes it, so a button's own jump is changed.)
        LOCAL_MENU if !child && cur == MAIN_MENU => if people > 1 { CREATE_SESSION } else { SETUP },
        LOCAL_MENU | LOCAL_MENU_BACK if !child => MAIN_MENU,
        SINGLE_MENU if !child && cur == MAIN_MENU => COIN_SHOOT,
        SINGLE_MENU | SINGLE_MENU_BACK | TRAINING_MENU | QUIT_TRAINING if !child => MAIN_MENU,
        REMATCH => REMATCH_YES,
        // Pressed in the same moment as the start of the split-screen: on
        // the way, not to a page that would open under "Starting".
        _ if SETUP_PAGES.contains(&to) && !child && people > 1 => MAIN_MENU,
        _ => to,
    }
}

/// The old Single Player page (Training, Coin Shoot) is on screen. The
/// title's script can still open it by itself (where a match quit through the
/// game's own pause dialog came back to before 0.4's "End match" alone), and
/// its Back (`SCRIPT_BACK` from the title) opened it again.
fn single_page() -> bool {
    let names: Vec<String> = crate::lyt::raw_buttons().iter().map(|b| b.name.clone()).collect();
    single_page_of(&names)
}

fn single_page_of(names: &[String]) -> bool {
    let has = |n: &str| names.iter().any(|b| b == n);
    has("BtnSel1") && has("BtnSel2") && has("BtnBack") && has("BtnOption") && !has("BtnSel3") && !has("BtnOK") && !has("BtnOffline")
}

/// "Back" in the title's script (its previous page).
const SCRIPT_BACK: i32 = 65536;

/// The main menu is the last screen whose buttons took presses (kept while it
/// fades out, when they don't). The manager's current id can't always tell: back
/// from Options it is "back" (65536), and Local Match and Coin Shoot
/// pressed then led to the main menu again (user, 2026-12-24).
static ON_MAIN: AtomicBool = AtomicBool::new(false);

/// `ON_MAIN` after a pass with these buttons (name, takes presses).
fn main_menu_up(was: bool, btns: &[(&str, bool)]) -> bool {
    if !btns.iter().any(|b| b.1) {
        return was;
    }
    btns.iter().any(|&(n, on)| on && n == "BtnOffline")
}

/// Where a button's jump `to` comes from: the main menu's own ones are from
/// the main menu, whatever the manager's current id is.
fn pressed_on(cur: i32, to: i32, on_main: bool) -> i32 {
    if on_main && [LOCAL_MENU, BLUETOOTH_NOTICE, SINGLE_MENU].contains(&to) { MAIN_MENU } else { cur }
}

/// Tasks: after a match ended by Yes on its pause's "End the mission and
/// return to the top screen?" (from 0x169038), and the results' task.
const QUIT_TASK: i32 = 39;
const RESULTS_TASK: i32 = 26;
/// `VS_MODE`: Coin Shoot's.
const COIN_SHOOT_MODE: u8 = 3;

/// The old Single Player page has been on screen since the last jump (its
/// Back and Help go when the page starts to leave, so the jump itself can't
/// always tell it).
static ON_SINGLE: AtomicBool = AtomicBool::new(false);
/// The last task the manager jumped to (ids from 0 up).
static LAST_TASK: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
/// Coin Shoot (or Training) alone was quit by its pause: the title's script
/// opens the old Single Player page by itself (no jump to change). From that
/// jump to the next one the page is not drawn and its Back is pressed
/// (autonav.rs), which leads to the main menu (`from_single_page`). The
/// time it began (`f64` bits; 0 = off).
static SKIP_SINCE: AtomicU64 = AtomicU64::new(0);
/// Never longer than this (s): the page didn't come.
const SKIP_FOR: f64 = 10.0;

/// The old Single Player page is being skipped: nothing of the game's
/// screens is drawn, nor the port's bar.
pub fn skipping() -> bool {
    SKIP_SINCE.load(Relaxed) != 0
}

/// Every pass of the run loop: notes the main menu and the old Single Player page; ends a skip
/// that takes too long.
pub fn pass(now: f64) {
    if single_page() {
        ON_SINGLE.store(true, Relaxed);
    }
    let btns = crate::lyt::raw_buttons();
    let btns: Vec<(&str, bool)> = btns.iter().map(|b| (b.name.as_str(), b.enabled)).collect();
    ON_MAIN.store(main_menu_up(ON_MAIN.load(Relaxed), &btns), Relaxed);
    let since = SKIP_SINCE.load(Relaxed);
    if since != 0 && now - f64::from_bits(since) > SKIP_FOR {
        println!("flow: ERROR: the old Single Player page didn't come in {SKIP_FOR} s after a quit: shown as it is");
        SKIP_SINCE.store(0, Relaxed);
    }
}

/// While skipping: where to press the page's Back, once it takes presses.
pub fn skip_back_at() -> Option<(f32, f32)> {
    if !skipping() || !single_page() {
        return None;
    }
    crate::lyt::raw_buttons().iter().find(|b| b.name == "BtnBack" && b.enabled).map(|b| b.centre())
}

/// A jump from the old Single Player page: Back to the main menu, Training to
/// the Match screen (as the main menu's Match), Coin Shoot as it is.
fn from_single_page(to: i32) -> i32 {
    match to {
        SCRIPT_BACK | SINGLE_MENU_BACK | LOCAL_MENU_BACK => MAIN_MENU,
        TRAINING_MENU => SETUP,
        _ => to,
    }
}

/// The step of the last jump to the leave question (u64::MAX: another jump
/// came after it, or none yet).
static LEAVE_ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
/// Steps after that jump in which the dialog that opens is that question.
const LEAVE_OPENS: u64 = 40;

/// A dialog opening now is "You will leave your current game session.
/// Continue?" (Back in the Local Match lobby). By the jump: the lobby stays
/// the manager's current id under it, and Cancel closes it without a jump.
pub fn leave_question(h: &Host) -> bool {
    opens_now(LEAVE_ASKED.load(std::sync::atomic::Ordering::Relaxed), h.ui.steps)
}

/// The last button used on the main menu was Coin Shoot: the selection box
/// is on it again after Back.
static COINS_LAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn coins_last() -> bool {
    COINS_LAST.load(std::sync::atomic::Ordering::Relaxed)
}

/// The last jump was to "Beginning mission" in a Local Match (the host's two
/// pages, a guest's two).
static BEGINNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const BEGIN_PAGES: [i32; 4] = [-301, -302, -321, -322];
pub fn beginning() -> bool {
    BEGINNING.load(std::sync::atomic::Ordering::Relaxed)
}

/// The leave question was the last jump (it is open, or was cancelled).
pub fn leave_asked() -> bool {
    LEAVE_ASKED.load(std::sync::atomic::Ordering::Relaxed) != u64::MAX
}

fn opens_now(asked: u64, now: u64) -> bool {
    asked <= now && now - asked <= LEAVE_OPENS
}

/// The Profile's way through the game's screens: from the main menu's Reset
/// Data to How to Play's screen, from there back or to the question, and from
/// its Cancel to the Profile again.
fn profile_jump(cur: i32, to: i32, new: i32, from_action: bool, child: bool) -> i32 {
    use crate::profile;
    if !from_action || child {
        profile::close(false);
        return new;
    }
    let on_main = ON_MAIN.load(Relaxed) || cur == MAIN_MENU;
    if profile::is_open() {
        let asks = profile::asks();
        profile::close(!asks);
        ASKING.store(asks, Relaxed);
        return if asks { RESET_QUESTION } else { MAIN_MENU };
    }
    if to != TITLE_TASK && ASKING.swap(false, Relaxed) && [SCRIPT_BACK, MAIN_MENU].contains(&to) {
        profile::open(true);
        return HOW_TO_PLAY;
    }
    if on_main && to == RESET_QUESTION {
        profile::open(false);
        return HOW_TO_PLAY;
    }
    profile::close(false);
    if new == HOW_TO_PLAY {
        profile::not_this();
    }
    new
}
/// "Delete all saved data?" is up (or on its way), asked by the Profile.
static ASKING: AtomicBool = AtomicBool::new(false);
pub fn asks_reset() -> bool {
    ASKING.load(Relaxed)
}
/// stats.rs: Yes was the answer; the main menu comes next, not the Profile.
pub fn was_reset() {
    ASKING.store(false, Relaxed);
}

/// At `JUMP_NEXT`'s entry.
pub fn on_jump(h: &mut Host, c: &mut Cpu) {
    let (to, cur) = (c.r[1] as i32, h.rd32(c.r[0] + CURRENT) as i32);
    MANAGER.store(c.r[0], std::sync::atomic::Ordering::Relaxed);
    crate::lang::on_jump(h, c);
    let from_action = c.r[14] == FROM_ACTION;
    let id = cur;
    let cur = if from_action { pressed_on(cur, to, ON_MAIN.load(Relaxed)) } else { cur };
    let child = crate::split::child().is_some();
    let coin_shoot = h.rd8(VS_MODE) == COIN_SHOOT_MODE;
    let on_single = ON_SINGLE.swap(false, Relaxed) || single_page();
    let last_task = LAST_TASK.load(Relaxed);
    let new = if from_action && cur == TITLE && [RESULTS, REMATCH].contains(&to) && crate::pause8::leaving() {
        // The results after "End match": straight to the lobby.
        REMATCH_YES
    } else if from_action && cur == TITLE && !child && on_single {
        from_single_page(to)
    } else if from_action && cur == TITLE && !child && to == SCRIPT_BACK && last_task == RESULTS_TASK && coin_shoot {
        // Coin Shoot's results' OK: the game's way back is the old Single
        // Player page; Coin Shoot is started from the main menu now.
        MAIN_MENU
    } else if from_action {
        instead(cur, to, child, crate::split::players())
    } else {
        to
    };
    let new = profile_jump(cur, to, new, from_action, child);
    if from_action && new == RESET_QUESTION && new != to {
        // The question lies over the page. After the jump the game asks whether
        // the task's own next id is such an overlay, so it gets the question's
        // too. (Only the jump changed: the question opened a step or two late
        // by a second jump, or not at all with the game standing still.)
        let task = h.rd32(c.r[13] + 0x14);
        h.wr32(task + TASK_NEXT, -RESET_QUESTION as u32);
    }
    if log_on() {
        println!("jump: {to} from {id} (lr {:#x}, {:.2} s, step {}){}", c.r[14], h.ui.now(), h.ui.steps, if new != to { format!(" -> {new}") } else { String::new() });
    }
    if [MATCH, AFTER_MATCH].contains(&new) {
        crate::pause8::reset();
    }
    if new >= 0 && new != SCRIPT_BACK && new != REMATCH_YES {
        LAST_TASK.store(new, Relaxed);
    }
    let alone_quit = new == QUIT_TASK && cur == MATCH && !child && crate::split::players() <= 1 && [COIN_SHOOT_MODE, TRAINING].contains(&h.rd8(VS_MODE));
    if alone_quit {
        println!("flow: {} quit alone: the old Single Player page is skipped", if coin_shoot { "Coin Shoot" } else { "Training" });
    }
    SKIP_SINCE.store(if alone_quit { h.ui.now().max(f64::MIN_POSITIVE).to_bits() } else { 0 }, Relaxed);
    if new == MAIN_MENU && cur == TITLE && from_action && to != MAIN_MENU {
        // Back from Coin Shoot: the box on its button again.
        COINS_LAST.store(coin_shoot, Relaxed);
    }
    let away = ![AFTER_MATCH, TITLE, RESULTS].contains(&new);
    crate::pause8::jumped(away);
    if away {
        crate::stats::left();
    }
    LEAVE_ASKED.store(if new == LEAVE_QUESTION { h.ui.steps } else { u64::MAX }, std::sync::atomic::Ordering::Relaxed);
    BEGINNING.store(BEGIN_PAGES.contains(&new), std::sync::atomic::Ordering::Relaxed);
    if from_action && to == MAIN_MENU && cur == TITLE {
        PAST_TITLE.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if from_action && to == LOCAL_MENU_BACK && new == MAIN_MENU {
        // Out of the split lobby: on to the Match screen (split.rs).
        crate::split::going_back();
    }
    if cur == MAIN_MENU && from_action {
        COINS_LAST.store(new == COIN_SHOOT, std::sync::atomic::Ordering::Relaxed);
    }
    if new == SETUP && (cur == MAIN_MENU || cur == TITLE) {
        if crate::split::busy() {
            crate::eight::to_alone(h);
        }
        h.wr8(VS_MODE, TRAINING);
        crate::guest_call(c, CONNECT_TRAINING, &[LOCAL_CONNECT]);
    }
    // The Match screen's session (made by ConnectTraining above) is closed
    // where the port leaves it for the main menu ("Quit Training?" skipped,
    // so the game's own close never runs). Left open, its places put a
    // player 2 in Coin Shoot (user, 2026-12-20). Coin Shoot closes it too, in
    // case another way left it open. The Match screen keeps its number
    // (matchscr.rs); opening it again connects again.
    let leaves_setup = to == QUIT_TRAINING && new == MAIN_MENU && crate::split::players() <= 1;
    if !child && (leaves_setup || new == COIN_SHOOT && cur == MAIN_MENU) {
        crate::guest_call(c, CLOSE_CONNECTION, &[LOCAL_CONNECT]);
        if log_on() {
            println!("flow: the Match screen's session closed");
        }
    }
    if new == JOIN_SEARCH {
        AT_SEARCH.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if new == JOIN_LIST {
        AT_LIST.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    crate::loadscr::on_jump(new);
    c.r[1] = new as u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_goes_straight_to_its_screen() {
        assert_eq!(instead(MAIN_MENU, LOCAL_MENU, false, 1), SETUP);
        assert_eq!(instead(SETUP, QUIT_TRAINING, false, 1), MAIN_MENU);
        // Back from a match the manager's current id is another one.
        assert_eq!(instead(REMATCH_YES, QUIT_TRAINING, false, 1), MAIN_MENU);
        // The setup's own pages stay.
        assert_eq!(instead(SETUP, -276, false, 1), -276);
        assert_eq!(instead(-276, SETUP, false, 1), SETUP);
        // Stage or character pressed as the split-screen starts.
        assert_eq!(instead(SETUP, -271, false, 1), -271);
        assert_eq!(instead(SETUP, -271, false, 2), MAIN_MENU);
        assert_eq!(instead(REMATCH_YES, -276, false, 3), MAIN_MENU);
    }

    #[test]
    fn with_people_joined_it_goes_to_a_session() {
        assert_eq!(instead(MAIN_MENU, LOCAL_MENU, false, 2), CREATE_SESSION);
        assert_eq!(instead(CREATE_SESSION, LOCAL_MENU, false, 2), MAIN_MENU);
        assert_eq!(instead(CREATE_SESSION, LOCAL_MENU_BACK, false, 2), MAIN_MENU);
        // Leaving the lobby (its dialog's Yes).
        assert_eq!(instead(-288, LOCAL_MENU_BACK, false, 2), MAIN_MENU);
        // Players 2-4 go through the Local Match menu to Join Session.
        assert_eq!(instead(MAIN_MENU, LOCAL_MENU, true, 2), LOCAL_MENU);
    }

    #[test]
    fn the_main_menus_buttons_work_after_options() {
        // Back from Options: the current id is "back".
        for to in [LOCAL_MENU, BLUETOOTH_NOTICE] {
            assert_eq!(instead(pressed_on(SCRIPT_BACK, to, true), to, false, 1), SETUP);
            assert_eq!(instead(pressed_on(SCRIPT_BACK, to, true), to, false, 2), CREATE_SESSION);
        }
        assert_eq!(instead(pressed_on(SCRIPT_BACK, SINGLE_MENU, true), SINGLE_MENU, false, 1), COIN_SHOOT);
        // Back from Create Session after Options there: still the main menu.
        assert_eq!(instead(pressed_on(SCRIPT_BACK, LOCAL_MENU, false), LOCAL_MENU, false, 2), MAIN_MENU);
        assert_eq!(pressed_on(SCRIPT_BACK, -7, true), SCRIPT_BACK);
    }

    #[test]
    fn the_main_menu_is_known_by_its_buttons() {
        assert!(main_menu_up(false, &[("BtnOffline", true), ("BtnOption", true)]));
        // Fading out: still it. Another page, once its buttons work: not.
        assert!(main_menu_up(true, &[("BtnOffline", false)]) && main_menu_up(true, &[]));
        assert!(main_menu_up(true, &[("BtnBack", false)]) && !main_menu_up(true, &[("BtnBack", true)]));
        assert!(!main_menu_up(false, &[("BtnOffline", false)]));
    }

    #[test]
    fn coin_shoot_opens_from_the_main_menu() {
        assert_eq!(instead(MAIN_MENU, SINGLE_MENU, false, 1), COIN_SHOOT);
        assert_eq!(instead(COIN_SHOOT, SINGLE_MENU_BACK, false, 1), MAIN_MENU);
    }

    #[test]
    fn only_the_leave_question_is_known() {
        assert!(opens_now(100, 100) && opens_now(100, 100 + LEAVE_OPENS));
        assert!(!opens_now(100, 101 + LEAVE_OPENS), "a later question in the lobby");
        assert!(!opens_now(u64::MAX, 100), "no leave question asked");
    }

    #[test]
    fn bluetooth_notice_is_skipped() {
        // Where its OK leads: player 1 to the Match screen, players 2-4 to
        // the Local Match menu.
        assert_eq!(instead(MAIN_MENU, BLUETOOTH_NOTICE, false, 1), SETUP);
        assert_eq!(instead(MAIN_MENU, BLUETOOTH_NOTICE, true, 2), LOCAL_MENU);
        assert_eq!(instead(TITLE, BLUETOOTH_NOTICE, false, 1), BLUETOOTH_NOTICE);
    }

    #[test]
    fn the_old_single_player_page_leads_on() {
        let page: Vec<String> = ["BtnSel1", "BtnSel2", "BtnHelp", "BtnBack", "BtnOption"].map(String::from).to_vec();
        assert!(single_page_of(&page));
        assert!(!single_page_of(&[page.clone(), vec!["BtnOffline".into()]].concat()), "the main menu");
        assert!(!single_page_of(&[page, vec!["BtnSel3".into()]].concat()));
        assert_eq!(from_single_page(SCRIPT_BACK), MAIN_MENU);
        assert_eq!(from_single_page(TRAINING_MENU), SETUP);
        assert_eq!(from_single_page(COIN_SHOOT), COIN_SHOOT);
    }

    #[test]
    fn rematch_question_is_answered_yes() {
        assert_eq!(instead(61, REMATCH, false, 1), REMATCH_YES);
        assert_eq!(instead(61, REMATCH, true, 2), REMATCH_YES);
    }
}
