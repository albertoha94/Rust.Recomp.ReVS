//! What this player has done in matches, for the Profile screen
//! (out/plans/leaderboard-teams-profile.md, C): counted by the port from the
//! first start with it, in `<home>/port_stats.txt` beside the save.
//!
//! The game's own "My Profile" counts online and split-screen matches only,
//! and never the number of players, the characters, the stages or weapons. Its
//! numbers from before are copied once (`old.*`) and shown apart.
//!
//! - A match counts when its results open (`RESULTS_INIT`), all of it at once.
//!   One left before that adds 1 to "ended early" and nothing else; one the
//!   program was closed in adds nothing. Coin Shoot has its own records.
//! - Kills, combos, creatures and so on are the numbers of the results' own
//!   pages: the game's `_tagBioVS_ScoreInfo` of your player.
//! - Weapons aren't there: noted at each kill. The killer's window gets the
//!   damage message (`BioVS_PrtDamage::OnRecieve`), with the kind of hit and
//!   the weapon, and calls `OnKillPlayer` from it. A creature's death comes
//!   just before the hit's own call (`OnHitWeapon`, `OnHitKnife`...), in the
//!   same step.
//! - Each window counts its own player in its own folder. The main window's is
//!   the one shown.
//!
//! The file: a line with its version, "since" and the day, then "name number"
//! lines. Characters, stages and weapons stand there by name, so one that is
//! added or goes later mixes with no other; a name this version doesn't know
//! is kept. It is written beside and then put in place, so a crash or a full
//! disk leaves the old one. One that can't be read is renamed, not written
//! over.

use crate::{Cpu, Host};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FILE: &str = "port_stats.txt";
const HEADER: &str = "revs-stats";
const VERSION: u32 = 1;

// ---- The numbers ----

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// The day counting began, "2026-12-26".
    pub since: String,
    n: BTreeMap<String, u64>,
}

/// How a match was played.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum With {
    Alone,
    Split,
}

/// A match that reached its results.
#[derive(Clone, Debug)]
pub struct Match {
    pub team: bool,
    /// Players in all.
    pub players: usize,
    pub with: With,
    pub won: bool,
    pub score: u64,
    pub character: String,
    pub stage: String,
    pub seconds: u64,
    /// Players killed, and how many of them were people.
    pub kills: u64,
    pub people: u64,
    /// `FIGHT`'s, in its order.
    pub fight: [u64; FIGHT.len()],
    pub deaths: u64,
    /// By weapon: players, creatures.
    pub weapons: BTreeMap<String, (u64, u64)>,
}

/// The numbers from the results' pages, as they are in the file. The combo
/// is the best one, the others add up.
pub const FIGHT: [&str; 7] = ["revenge", "combo", "creatures", "bosses", "rescued", "healed", "given"];
const COMBO: usize = 1;

impl Stats {
    fn new(since: String) -> Stats {
        Stats { since, n: BTreeMap::new() }
    }
    pub fn get(&self, key: &str) -> u64 {
        self.n.get(key).copied().unwrap_or(0)
    }
    fn add(&mut self, key: &str, v: u64) {
        if v > 0 {
            let e = self.n.entry(key.to_string()).or_default();
            *e = e.saturating_add(v);
        }
    }
    fn best(&mut self, key: &str, v: u64) {
        if v > self.get(key) {
            self.n.insert(key.to_string(), v);
        }
    }
    /// The names that have `what` ("character", "stage", "weapon").
    pub fn names(&self, what: &str) -> Vec<String> {
        let mut v: Vec<String> = self.n.keys().filter_map(|k| k.strip_prefix(what)?.strip_prefix('.')?.rsplit_once('.')).map(|(n, _)| n.to_string()).collect();
        v.dedup();
        v
    }
    /// Anything to show (a match ended early has its line too).
    pub fn matches(&self) -> u64 {
        self.get("ffa.matches") + self.get("team.matches")
    }

    fn count(&mut self, m: &Match) {
        let kind = if m.team { "team" } else { "ffa" };
        let size = if m.team { m.players / 2 } else { m.players };
        let with = if m.with == With::Split { "split" } else { "alone" };
        // (A character's and a stage's best are of any kind of match.)
        for at in [kind.to_string(), format!("{kind}.{size}"), with.to_string(), format!("character.{}", m.character), format!("stage.{}", m.stage)] {
            self.add(&format!("{at}.matches"), 1);
            self.add(&format!("{at}.wins"), m.won as u64);
            self.best(&format!("{at}.best"), m.score);
        }
        self.add(&format!("character.{}.kills", m.character), m.kills);
        self.add("kills", m.kills);
        self.add("kills.people", m.people.min(m.kills));
        self.add("deaths", m.deaths);
        self.add("seconds", m.seconds);
        for (i, k) in FIGHT.iter().enumerate() {
            if i == COMBO { self.best(k, m.fight[i]) } else { self.add(k, m.fight[i]) }
        }
        for (w, &(players, creatures)) in &m.weapons {
            self.add(&format!("weapon.{w}.kills"), players);
            self.add(&format!("weapon.{w}.creatures"), creatures);
        }
    }

    fn text(&self) -> String {
        let mut t = format!("{HEADER} {VERSION}\nsince {}\n", self.since);
        for (k, v) in &self.n {
            t += &format!("{k} {v}\n");
        }
        // (A file cut short misses it.)
        t + "end\n"
    }

    /// None: not whole, or not such a file. (One of a later version is read
    /// for what this one knows; the rest is kept.)
    pub(crate) fn read(t: &str) -> Option<Stats> {
        let mut lines = t.lines();
        lines.next()?.strip_prefix(HEADER)?.trim().parse::<u32>().ok()?;
        let since = lines.next()?.strip_prefix("since ")?.trim();
        let day = since.len() == 10 && since.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
        let mut s = day.then(|| Stats::new(since.to_string()))?;
        for l in lines {
            if l == "end" {
                return Some(s);
            }
            let (k, v) = l.rsplit_once(' ')?;
            s.n.insert(k.to_string(), v.parse().ok()?);
        }
        None
    }
}

/// First place in Free For All (a shared one too), or the team with more
/// points (a draw is nobody's).
fn won(scores: &[i32], teams: Option<&[u8]>, me: usize) -> bool {
    let Some(&own) = scores.get(me) else { return false };
    match teams {
        None => scores.iter().all(|&s| s <= own),
        Some(t) => {
            let sum = |k: bool| -> i64 { scores.iter().zip(t).filter(|(_, &q)| (q == t[me]) == k).map(|(&s, _)| s as i64).sum() };
            sum(true) > sum(false)
        }
    }
}

// ---- The file ----

/// Written beside and put in place: the old one stays whole until then.
fn write(file: &Path, s: &Stats) -> std::io::Result<()> {
    use std::io::Write;
    let beside = file.with_extension("new");
    let done = (|| {
        let mut f = std::fs::File::create(&beside)?;
        f.write_all(s.text().as_bytes())?;
        f.sync_all()?;
        drop(f);
        // (A virus scanner may still have the new file open for a moment.)
        let mut tries = 0;
        loop {
            match std::fs::rename(&beside, file) {
                Err(_) if tries < 5 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                r => return r,
            }
        }
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    done
}

/// The file's numbers. None: there is none yet (or none that can be read:
/// that one gets another name). An error: it is there but can't be opened
/// now, so it must not be written over.
fn load(file: &Path) -> std::io::Result<Option<Stats>> {
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if let Some(s) = std::str::from_utf8(&bytes).ok().and_then(Stats::read) {
        return Ok(Some(s));
    }
    let to = (1..).map(|i| file.with_extension(format!("broken{i}.txt"))).find(|p| !p.exists()).unwrap();
    println!("stats: {} can't be read: kept as {}", file.display(), to.display());
    std::fs::rename(file, &to)?;
    Ok(None)
}

/// Today, on this computer's calendar.
fn today() -> String {
    #[cfg(windows)]
    let (y, m, d) = {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(t: *mut [u16; 8]);
        }
        let mut t = [0u16; 8];
        // SAFETY: SYSTEMTIME is 8 words: year, month, weekday, day, ...
        unsafe { GetLocalTime(&mut t) };
        (t[0] as i32, t[1] as i32, t[3] as i32)
    };
    #[cfg(unix)]
    let (y, m, d) = {
        // SAFETY: localtime_r fills `t`.
        let t = unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut t: libc::tm = std::mem::zeroed();
            libc::localtime_r(&now, &mut t);
            t
        };
        (t.tm_year + 1900, t.tm_mon + 1, t.tm_mday)
    };
    format!("{y:04}-{m:02}-{d:02}")
}

// ---- The match being played ----

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Phase {
    #[default]
    No,
    /// Being played: a match that isn't left this way at its results was
    /// ended early.
    Playing,
    Counted,
}

#[derive(Default)]
struct State {
    file: Option<PathBuf>,
    stats: Stats,
    /// The file couldn't be opened at the start: it isn't written.
    locked: bool,
    phase: Phase,
    seconds: f64,
    last: f64,
    people: u64,
    weapons: BTreeMap<String, (u64, u64)>,
    /// Creatures killed whose hit hasn't said yet what it was.
    waiting: u64,
}

impl State {
    fn begin(&mut self) {
        (self.phase, self.seconds, self.people, self.waiting) = (Phase::No, 0.0, 0, 0);
        self.weapons.clear();
    }
    fn playing(&mut self, now: f64) {
        // (Counted: the picture behind the results.)
        if self.phase == Phase::No {
            self.phase = Phase::Playing;
        } else if self.phase == Phase::Playing {
            // (A longer gap was a pause.)
            self.seconds += Some(now - self.last).filter(|d| (0.0..0.5).contains(d)).unwrap_or(0.0);
        }
        self.last = now;
    }
    fn save(&self) {
        let Some(f) = self.file.as_ref().filter(|_| !self.locked) else { return };
        if let Err(e) = write(f, &self.stats) {
            println!("stats: can't save {}: {e}", f.display());
        }
    }
    /// True: a match was left.
    /// "End match": the game shows its results all the same, behind the
    /// port's words.
    fn ended(&mut self) {
        self.left();
        self.phase = Phase::Counted;
    }
    fn left(&mut self) -> bool {
        let early = self.phase == Phase::Playing;
        if early {
            self.stats.add("early", 1);
            self.save();
        }
        self.begin();
        early
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_with(State::default))
}

fn logging() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("REVS_STATLOG").is_some())
}

pub fn init(home: &Path) {
    let file = home.join(FILE);
    let (stats, locked) = match load(&file) {
        Ok(Some(s)) => (s, false),
        Ok(None) => (Stats::new(today()), false),
        Err(e) => {
            println!("stats: can't open {}: {e}: nothing is counted this time", file.display());
            (Stats::new(today()), true)
        }
    };
    with(|s| *s = State { file: Some(file), stats, locked, ..State::default() });
}

/// The game's own numbers from before are in the file (or there were none).
pub fn has_old() -> bool {
    with(|s| s.stats.get("old.read") > 0)
}

/// ... matches, wins, players killed, deaths, seconds: kept once.
pub fn set_old(old: [u32; 5]) {
    with(|s| {
        for (k, v) in ["matches", "wins", "kills", "deaths", "seconds"].into_iter().zip(old) {
            s.stats.add(&format!("old.{k}"), v as u64);
        }
        s.stats.add("old.read", 1);
        println!("stats: the game's numbers from before {}: {old:?}", s.stats.since);
        s.save();
    });
}

/// The numbers as they are now.
pub fn now() -> Stats {
    with(|s| s.stats.clone())
}

// ---- In the game ----

/// `BioVS_Hdl_GameResult1::OnInit`: the results open (or page 1 again).
const RESULTS_INIT: u32 = 0x175adc;
/// `GM_CtrlMain_EventHandler`'s, r0 the handler (its first word: its player).
/// `OnDefeatCreature(player, kind, "the stage's Creature", bool)`. The kind
/// tells a boss; the yes or no doesn't: `NotifyHPChanged` compares the wrong
/// field (+0x1b4, always 2 there, where the kind is +0x1b8), so it is never
/// true. (Nor does `OnKilledBossCreture`: every window gets that, with the
/// player who summoned it.)
const DEFEAT_CREATURE: u32 = 0x12ffb4;
/// `OnDeath(bool, who)`: your player died (the time down ran out); computer
/// players' come with their own handler.
const DEATH: u32 = 0x12fc0c;
/// The Creatures that menace points call (`mis_data` basis section, byte 67):
/// one kind per stage. The stages' other enemies are of the kinds 2-4.
const BOSS_KINDS: std::ops::RangeInclusive<usize> = 6..=8;
/// How many kinds have points: a death of another kind isn't counted.
const KINDS: u32 = 0x3a29fc;
/// A partner freed from a trap: the helper asks (state "HelpFromTrap", step 0),
/// the trapped one answers. `BioVS_PrtAnsHelpFromTrap::OnRecieve(message)`:
/// its byte 2 says whether that freed them; then, for the helper's own window
/// only, `GM_CtrlMain_Player::HelpFromTrap`. (`OnRescueAlly` comes for a
/// computer player's help too.)
const ANSWER: u32 = 0x8e15c;
const HELPED: u32 = 0x13c28c;
/// The character's state and its step; helping, and up to which step the game
/// takes the answer: a computer partner's comes at once, still in step 0.
const STATE_AT: u32 = 0x2a;
const HELPING: u16 = 0x24;
const STEP_AT: u32 = 0x2c;
const WAITS: u16 = 1;
/// `OnHealAlly(healed player, bool, long)`, and `GM_CtrlMain_Player::Heal`,
/// which calls it for everybody your healing item reaches (you too).
const HEAL: u32 = 0x12f864;
const HEAL_ITEM: (u32, u32) = (0x13c450, 748);
/// `OnPassItem()`: the item has left your case.
const PASS_ITEM: u32 = 0x12fa0c;
/// `OnHitGrapple(bool, bool)`, `OnHitFlash(long, ...)`, `OnHitBomb(long, ...)`,
/// `OnHitKnife(long, ...)`, `OnHitWeapon(EPeer, long weapon, ...)`.
const HIT_GRAPPLE: u32 = 0x12ca1c;
const HIT_FLASH: u32 = 0x12cbf4;
const HIT_BOMB: u32 = 0x12cd80;
const HIT_KNIFE: u32 = 0x12cf80;
const HIT_WEAPON: u32 = 0x12d10c;
/// `BioVS_UserData::Clear(this, flags)`. The game clears everything at every
/// start too, before it loads the save (`Init`), and for a new save
/// (`_create`): only Reset Data's own call erases the numbers.
const CLEAR: u32 = 0xa0f30;
/// `BioVS_Hdl_Ttop_DataReset::OnAction`, and its size.
const DATA_RESET: (u32, u32) = (0x922d8, 1800);
fn by_reset_data(flags: u32, lr: u32) -> bool {
    flags == ALL && (DATA_RESET.0..DATA_RESET.0 + DATA_RESET.1).contains(&lr)
}
const ALL: u32 = 0xffff;
pub const HOOKS: [u32; 14] =
    [RESULTS_INIT, DEATH, DEFEAT_CREATURE, ANSWER, HELPED, HEAL, PASS_ITEM, HIT_GRAPPLE, HIT_FLASH, HIT_BOMB, HIT_KNIFE, HIT_WEAPON, CLEAR, HIT];

/// `OnRecieve`'s call of `OnKillPlayer`, and its message's place in its frame.
const FROM_MESSAGE: u32 = 0x79c94;
const MESSAGE_AT: u32 = 0x80;

/// `_tagBioVS_ScoreInfo` (your player's) in `BioVS_CommonData`: what page 2
/// ("InfoMaxCombo") and 6 ("InfoRevenge") show.
const SCORE_INFO: u32 = crate::rows8::COMMON + 0x468;
/// How many of each kind of enemy you beat (page 4, "Enemy Kills"). (+0x4 to
/// +0x1c are points, "Death Penalty" too.)
const INFO_KINDS: u32 = 0x3c;
const KIND_COUNT: usize = 16;
const INFO_COMBO: u32 = 0x20;
const INFO_REVENGE: u32 = 0xc0;

/// What isn't a gun, by the results' "Attack Breakdown".
pub const KNIFE: &str = "Knife";
pub const EXPLOSIVE: &str = "Explosive";
pub const FLASH: &str = "Flash";
pub const PHYSICAL: &str = "Physical Attacks";

/// The stages' names in the file, by the game's number.
pub const STAGES: [&str; 3] = ["Docks", "Fortress", "Castle"];

/// The guns' names in the file, by the game's item number (0-17).
pub fn gun(item: u32) -> Option<String> {
    (item < 18).then(|| format!("Gun {item}"))
}

/// The weapon a damage message names: byte 1 has the kind of hit (bits 3-4;
/// bit 7: a blast), byte 2 whether it was a flash, byte 4 the weapon.
fn weapon_of(m: [u8; 5]) -> Option<String> {
    match (m[1] >> 3) & 3 {
        _ if m[2] & 1 != 0 => Some(FLASH.into()),
        3 => Some(EXPLOSIVE.into()),
        2 => Some(KNIFE.into()),
        1 => gun(m[4] as u32),
        _ if m[1] & 0x80 != 0 => Some(EXPLOSIVE.into()),
        _ => Some(PHYSICAL.into()),
    }
}

/// The message isn't a hit: a player who was down ran out of time (its sender,
/// `_FrameDying` 0x140120 or `GM_Ai_CtrlRpc` 0x1718a0, writes nothing but the
/// kill, whose it is, and "was down").
fn ran_out(m: [u8; 5]) -> bool {
    m[1] & 0xf9 == 1 && m[2] & 2 != 0 && m[3] == 0 && m[4] == 0
}
/// `OnHit(...)`: in `OnRecieve`, after each hit of yours on a player.
const HIT: u32 = 0x12f558;
const HIT_FROM_MESSAGE: u32 = 0x79b98;
/// What you hit each player with last, for a death by running out of time.
static LAST_HIT: Mutex<[Option<String>; 8]> = Mutex::new([None, None, None, None, None, None, None, None]);

/// All of an attacker's own calls for a hit.
pub const HITS: [u32; 6] = [HIT_GRAPPLE, HIT_FLASH, HIT_BOMB, HIT_KNIFE, HIT_WEAPON, HIT];

/// The damage message being read in `OnRecieve`'s frame at `sp`.
fn message(h: &Host, sp: u32) -> [u8; 5] {
    let at = h.rd32(sp + MESSAGE_AT);
    std::array::from_fn(|i| h.rd8(at + i as u32))
}

/// These counts of this match so far that no page of the results has.
/// (deaths, rescued, healed, given)
static EXTRA: Mutex<[u64; 4]> = Mutex::new([0; 4]);
const DEATHS: usize = 0;
const RESCUED: usize = 1;
const HEALED: usize = 2;
const GIVEN: usize = 3;
/// The last answer to a call for help out of a trap: it did free them.
static FREED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn one_more(k: usize) {
    EXTRA.lock().unwrap()[k] += 1;
    if logging() {
        println!("stats: one more of {}", ["deaths", "rescued", "healed", "given"][k]);
    }
}

/// `OnDefeatCreature` counts it (its own tests).
fn defeated(player: u32, kind: u32, kinds: u32) -> bool {
    player <= 7 && kind < kinds
}

/// All enemies beaten, and the bosses among them, of the counts by kind.
fn creatures(by_kind: &[u64]) -> (u64, u64) {
    let bosses = by_kind.iter().enumerate().filter(|(k, _)| BOSS_KINDS.contains(k)).map(|(_, n)| n).sum();
    (by_kind.iter().sum(), bosses)
}

/// Your help freed your partner.
fn rescued(team: bool, state: (u16, u16), freed: bool) -> bool {
    team && state.0 == HELPING && state.1 <= WAITS && freed
}

/// The match's numbers start again (eight.rs `EVE_CLEAR`).
pub fn clear() {
    with(State::begin);
    *EXTRA.lock().unwrap() = [0; 4];
    *LAST_HIT.lock().unwrap() = Default::default();
}

/// A pass of play.
pub fn playing(now: f64) {
    with(|s| s.playing(now));
}

/// flow.rs: the game goes to another screen, not the match's own end.
pub fn left() {
    if with(State::left) {
        println!("stats: a match ended early");
    }
}

/// At a kill of a player (eight.rs `KILL_PLAYER`): before the game counts it.
pub fn on_kill(h: &Host, c: &Cpu) {
    let own = crate::recolor::local_player() as u32;
    let (by, victim, lr) = (h.rd32(c.r[0]), c.r[1], c.r[14]);
    if by != own || victim > 7 || victim == own || crate::eight::in_kill() || !crate::leaderboard::here(h) {
        return;
    }
    let mut raw = [0u8; 5];
    let mut what = None;
    if lr == FROM_MESSAGE {
        raw = message(h, c.r[13]);
        let last = LAST_HIT.lock().unwrap()[victim as usize].take();
        what = if ran_out(raw) { last } else { weapon_of(raw) };
    }
    if logging() {
        println!("stats: P{} killed with {what:?} (message {raw:02x?}, from {lr:#x})", victim + 1);
    }
    with(|s| {
        s.people += !crate::matchscr::is_com(victim) as u64;
        if let Some(w) = what {
            s.weapons.entry(w).or_default().0 += 1;
        }
    });
}

/// Your item healed `who`, somebody else.
fn healed(who: u32, own: u32, lr: u32) -> bool {
    who != own && who <= 7 && (HEAL_ITEM.0..HEAL_ITEM.0 + HEAL_ITEM.1).contains(&lr)
}

/// At the entry of a HOOKS function.
pub fn on_enter(h: &Host, c: &Cpu, addr: u32) {
    if addr == CLEAR {
        if by_reset_data(c.r[1], c.r[14]) && crate::split::child().is_none() {
            reset();
        }
        return;
    }
    if !crate::leaderboard::here(h) {
        return;
    }
    if addr == RESULTS_INIT {
        return finish(h);
    }
    if addr == HIT {
        if c.r[14] == HIT_FROM_MESSAGE && h.rd32(c.r[0]) == crate::recolor::local_player() as u32 {
            let m = message(h, c.r[13]);
            let victim = crate::msg8::sender(c.r[13], m[0] as u32);
            if !ran_out(m) {
                LAST_HIT.lock().unwrap()[victim as usize & 7] = weapon_of(m);
            }
            if logging() {
                println!("stats: hit P{} with {:?} (message {m:02x?})", victim + 1, weapon_of(m));
            }
        }
        return;
    }
    if addr == ANSWER {
        FREED.store(h.rd8(c.r[1] + 2) != 0, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    if addr == HELPED {
        let freed = FREED.swap(false, std::sync::atomic::Ordering::Relaxed);
        let state = (h.rd16(c.r[0] + STATE_AT), h.rd16(c.r[0] + STEP_AT));
        if logging() {
            println!("stats: my help out of a trap: state {state:x?}, freed {freed}");
        }
        if rescued(crate::matchscr::teams(h).is_some(), state, freed) {
            one_more(RESCUED);
        }
        return;
    }
    if h.rd32(c.r[0]) != crate::recolor::local_player() as u32 {
        return;
    }
    if logging() && ![HIT_WEAPON, HIT_KNIFE, HIT_BOMB, HIT_FLASH, HIT_GRAPPLE].contains(&addr) {
        println!("stats: {addr:#x}({:#x}, {:#x}, {:#x}) from {:#x}", c.r[1], c.r[2], c.r[3], c.r[14]);
    }
    if addr == HEAL || addr == PASS_ITEM {
        let own = crate::recolor::local_player() as u32;
        if addr == PASS_ITEM {
            one_more(GIVEN);
        } else if crate::matchscr::teams(h).is_some() && healed(c.r[1], own, c.r[14]) {
            one_more(HEALED);
        }
        return;
    }
    if addr == DEATH {
        return one_more(DEATHS);
    }
    let what = match addr {
        DEFEAT_CREATURE => {
            let counts = defeated(c.r[1], c.r[2], h.rd32(KINDS));
            return with(|s| s.waiting += counts as u64);
        }
        HIT_WEAPON => gun(c.r[2]),
        HIT_KNIFE => Some(KNIFE.into()),
        HIT_BOMB => Some(EXPLOSIVE.into()),
        HIT_FLASH => Some(FLASH.into()),
        _ => Some(PHYSICAL.into()),
    };
    with(|s| {
        let n = std::mem::take(&mut s.waiting);
        if n > 0 {
            if logging() {
                println!("stats: {n} creature(s) killed with {what:?}");
            }
            if let Some(w) = what {
                s.weapons.entry(w).or_default().1 += n;
            }
        }
    });
}

/// The results open: the match counts.
fn finish(h: &Host) {
    if with(|s| s.phase) != Phase::Playing {
        return;
    }
    if crate::pause8::ended() {
        with(State::ended);
        println!("stats: a match ended early");
        return;
    }
    let me = crate::recolor::local_player();
    let scores = crate::results::scores(h);
    let teams = crate::matchscr::teams(h);
    let info = |at: u32| h.rd32(SCORE_INFO + at) as u64;
    let kills = (0..scores.len() as u32).filter(|&p| p as usize != me).map(|p| crate::results::kills_of(h, me as u32, p) as u64).sum();
    let [deaths, rescued, healed, given] = *EXTRA.lock().unwrap();
    let (beaten, bosses) = creatures(&std::array::from_fn::<_, KIND_COUNT, _>(|k| info(INFO_KINDS + 4 * k as u32)));
    let ch = crate::results::character(h);
    if logging() {
        println!("stats: the results' numbers {:?}", (0..0x34).map(|i| h.rd32(SCORE_INFO + 4 * i)).collect::<Vec<_>>());
    }
    with(|s| {
        let m = Match {
            team: teams.is_some(),
            players: scores.len(),
            with: if crate::split::child().is_some() || crate::split::players() > 1 { With::Split } else { With::Alone },
            won: won(&scores, teams.as_ref().map(|t| &t[..]), me),
            score: scores.get(me).copied().unwrap_or(0).max(0) as u64,
            character: ch.map_or("?".into(), crate::recolor::char_name),
            stage: STAGES.get(crate::eight::stage(h)).map_or_else(|| format!("Stage {}", crate::eight::stage(h) + 1), |n| n.to_string()),
            seconds: s.seconds.round() as u64,
            kills,
            people: s.people,
            fight: [info(INFO_REVENGE), info(INFO_COMBO), beaten, bosses, rescued, healed, given],
            deaths,
            weapons: std::mem::take(&mut s.weapons),
        };
        println!("stats: counted {m:?}");
        if s.waiting > 0 {
            println!("stats: {} creature(s) without a weapon", s.waiting);
        }
        s.stats.count(&m);
        s.phase = Phase::Counted;
        s.save();
    });
}

/// Reset Data: from zero, from today. Players 2-4's go too (their windows
/// aren't open at the main menu).
fn reset() {
    crate::flow::was_reset();
    let file = with(|s| {
        s.stats = Stats::new(today());
        // (Also a file that couldn't be opened at the start.)
        s.locked = false;
        s.begin();
        s.save();
        s.file.clone()
    });
    println!("stats: all erased");
    for f in file.iter().flat_map(|f| crate::split::other_homes(f.parent().unwrap_or(Path::new(".")))).map(|d| d.join(FILE)) {
        if let Err(e) = std::fs::remove_file(&f) {
            if e.kind() != std::io::ErrorKind::NotFound {
                println!("stats: can't erase {}: {e}", f.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_match() -> Match {
        Match {
            team: false,
            players: 8,
            with: With::Alone,
            won: true,
            score: 48_620,
            character: "Chris".into(),
            stage: "Docks".into(),
            seconds: 300,
            kills: 7,
            people: 0,
            fight: [1, 20, 30, 1, 0, 0, 0],
            deaths: 3,
            weapons: [("Ithaca M37".to_string(), (4, 20)), (PHYSICAL.to_string(), (3, 0))].into(),
        }
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("revs-stats-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn every_number_adds_up() {
        let mut s = Stats::new("2026-12-26".into());
        let a = a_match();
        s.count(&a);
        s.count(&Match { won: false, score: 100, players: 4, with: With::Split, team: true, kills: 2, people: 1, character: "Jill".into(), fight: [0, 9, 1, 0, 2, 3, 4], ..a.clone() });
        let get = |k: &str| s.get(k);
        assert_eq!((s.matches(), get("ffa.matches"), get("team.matches")), (2, 1, 1));
        assert_eq!((get("ffa.8.wins"), get("team.2.matches"), get("team.2.wins")), (1, 1, 0));
        assert_eq!((get("alone.matches"), get("split.matches")), (1, 1));
        assert_eq!((get("character.Chris.kills"), get("character.Jill.kills"), get("kills"), get("kills.people")), (7, 2, 9, 1));
        assert_eq!((get("stage.Docks.matches"), get("stage.Docks.best")), (2, 48_620));
        // The best combo, not their sum; the others add up.
        assert_eq!((get("combo"), get("creatures"), get("given")), (20, 31, 4));
        assert_eq!((get("weapon.Ithaca M37.kills"), get("weapon.Ithaca M37.creatures")), (8, 40));
        assert_eq!(s.names("weapon"), ["Ithaca M37", "Physical Attacks"]);
        assert_eq!(s.names("character"), ["Chris", "Jill"]);
        assert_eq!(Stats::read(&s.text()), Some(s));
    }

    #[test]
    fn who_won() {
        // A shared first place is a win, a draw between teams isn't.
        assert!(won(&[5, 5, 2], None, 1) && !won(&[5, 4, 2], None, 1));
        assert!(won(&[1, 9, 5, 2], Some(&[0, 1, 1, 0]), 2));
        assert!(!won(&[5, 2, 5, 2], Some(&[0, 0, 1, 1]), 0));
        // (Teams of 4 bytes and more players: nobody else's team.)
        assert!(!won(&[1], None, 3));
    }

    #[test]
    fn the_file_survives() {
        let d = folder("file");
        let f = d.join(FILE);
        assert_eq!(load(&f).unwrap(), None);
        let mut s = Stats::new("2026-12-26".into());
        s.count(&a_match());
        write(&f, &s).unwrap();
        assert_eq!(load(&f).unwrap(), Some(s.clone()));
        // A name of a later version, and its number, stay in the file.
        std::fs::write(&f, s.text().replace("revs-stats 1", "revs-stats 7").replace("end\n", "character.HUNK.wins 3\nend\n")).unwrap();
        let mut later = load(&f).unwrap().unwrap();
        later.count(&a_match());
        write(&f, &later).unwrap();
        assert_eq!(load(&f).unwrap().unwrap().get("character.HUNK.wins"), 3);
        // Nothing can be written beside it (as on a full disk): the old one
        // is whole, and nothing is left lying there.
        std::fs::create_dir(f.with_extension("new")).unwrap();
        assert!(write(&f, &s).is_err());
        assert_eq!(load(&f).unwrap(), Some(later));
        std::fs::remove_dir(f.with_extension("new")).unwrap();
        // Half a file, letters for a number, something else: kept aside.
        let text = s.text();
        for (i, bad) in [&text[..text.len() / 2], &text.replace("kills 7", "kills x"), "", "revs-stats 1\nsince yesterday\nend\n"].iter().enumerate() {
            std::fs::write(&f, bad).unwrap();
            assert_eq!(load(&f).unwrap(), None, "{bad}");
            assert_eq!(&std::fs::read_to_string(d.join(format!("port_stats.broken{}.txt", i + 1))).unwrap(), bad);
            assert!(!f.exists());
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_match_left_counts_only_as_ended_early() {
        let mut s = State { stats: Stats::new("2026-12-26".into()), ..State::default() };
        // Nothing was played: a setup that was left.
        assert!(!s.left());
        for t in [10.0, 10.1, 10.2, 60.0, 60.1] {
            s.playing(t);
        }
        // (The pause doesn't count as play.)
        assert!((s.seconds - 0.3).abs() < 1e-6);
        assert!(s.left() && !s.left());
        assert_eq!((s.stats.get("early"), s.stats.matches(), s.seconds), (1, 0, 0.0));
        // The results are open, the picture behind them still says "play".
        s.phase = Phase::Counted;
        s.playing(70.0);
        assert!(!s.left());
        assert_eq!(s.stats.get("early"), 1);
        // "End match": its results come too, then the way to the menu.
        s.playing(80.0);
        s.ended();
        s.playing(80.1);
        assert!(!s.left());
        assert_eq!((s.stats.get("early"), s.stats.matches()), (2, 0));
    }

    #[test]
    fn a_boss_is_known_by_its_kind() {
        // (The page of a real match: Ganado (Villager) x 9, Chainsaw Man x 2.)
        assert_eq!(creatures(&[0, 0, 9, 0, 0, 0, 2, 0, 0, 0]), (11, 2));
        assert_eq!(creatures(&[0, 0, 1, 1, 1, 1, 0, 1, 1, 1]), (7, 2));
        assert!(defeated(0, 2, 12) && defeated(0, 7, 12));
        // Nobody's (a fall), a kind without points: not in the results either.
        assert_eq!([defeated(u32::MAX, 7, 12), defeated(0, u32::MAX, 12), defeated(0, 7, 7)], [false; 3]);
    }

    #[test]
    fn a_rescue_needs_the_partner_freed() {
        assert!(rescued(true, (HELPING, WAITS), true) && rescued(true, (HELPING, 0), true));
        // Came too late, no longer waiting for it, not a Team match.
        assert!(!rescued(true, (HELPING, WAITS), false) && !rescued(true, (HELPING, 2), true) && !rescued(true, (0, WAITS), true) && !rescued(false, (HELPING, WAITS), true));
    }

    #[test]
    fn healing_yourself_is_no_help() {
        // (Another call of the event: a dying partner helped up.)
        assert!(healed(2, 0, 0x13c710) && !healed(0, 0, 0x13c730) && !healed(u32::MAX, 0, 0x13c710) && !healed(2, 0, 0x140c44));
    }

    #[test]
    fn only_reset_data_erases() {
        assert!(by_reset_data(ALL, 0x92500));
        // Every start, a new save; a part of the save only.
        assert!(!by_reset_data(ALL, 0xa176c) && !by_reset_data(ALL, 0xa1678) && !by_reset_data(0x20, 0x92500));
    }

    #[test]
    fn a_player_who_was_down_ran_out_of_time() {
        assert!(ran_out([0x79, 0x01, 0x02, 0, 0]) && ran_out([0x7b, 0x07, 0x7e, 0, 0]));
        // Finished off by hand, with the pistol, with the knife; shot, not down.
        for m in [[0x79, 0x21, 0x02, 0x18, 0x04], [0x79, 0x09, 0x02, 0, 4], [0x79, 0x11, 0x02, 0, 4], [0x79, 0x01, 0, 0, 0]] {
            assert!(!ran_out(m), "{m:02x?}");
        }
    }

    #[test]
    fn the_message_names_the_weapon() {
        let kind = |k: u8, blast: bool| 1 | k << 3 | (blast as u8) << 7;
        assert_eq!(weapon_of([0, kind(1, false), 0, 0, 5]), gun(5));
        assert_eq!(weapon_of([0, kind(1, false), 0, 0, 0xff]), None);
        assert_eq!(weapon_of([0, kind(2, false), 0, 0, 5]).unwrap(), KNIFE);
        assert_eq!(weapon_of([0, kind(3, false), 0, 0, 5]).unwrap(), EXPLOSIVE);
        assert_eq!(weapon_of([0, kind(0, true), 0, 0, 5]).unwrap(), EXPLOSIVE);
        assert_eq!(weapon_of([0, kind(0, false), 0, 0, 5]).unwrap(), PHYSICAL);
        assert_eq!(weapon_of([0, kind(0, false), 1, 0, 5]).unwrap(), FLASH);
    }
}
