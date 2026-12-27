//! Main menu > Profile (approved 2026-12-26, out/mocks/0.6/leaderboard-profile):
//! what this player has done, from stats.rs, on eight pages in How to Play's
//! windows: the list on the left, the page of the entry under the box on the
//! right. The last entry is the game's Reset Data.
//!
//! The button is the main menu's old "Reset Data" (`BtnReset`). Its jump goes
//! to the game's How to Play screen instead (flow.rs), which howto.rs draws
//! over: while `up` that screen is this one. Its back button leads to the main
//! menu, or, after "Reset Data" here, to the game's question ("Delete all
//! saved data?"); Cancel comes back to that entry.

use crate::gfx::{label_width, Ui};
use crate::howto::{fitted, window, GREEN, HEAD_LINE, LINE, TITLE, WHITE};
use crate::lang::{pick, Word};
use crate::lyt::{Btn, Kind};
use crate::matchscr::{outline, pic};
use crate::selector::{self, By, Icon, Selector};
use crate::stats::{self, Stats};
use crate::textures::Sheet;
use crate::{guest_call, Cpu, Host};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;

type R = [f32; 4];

// ---- Words ----

const TITLE_WORD: Word = ["Profile", "Profil", "Perfil", "个人资料", "個人資料"];
const OVERVIEW: Word = ["Overview", "Résumé", "Resumen", "综合", "綜合"];
const MATCHES: Word = ["Matches", "Parties", "Partidas", "对战", "對戰"];
const CHARACTERS: Word = ["Characters", "Personnages", "Personajes", "角色", "角色"];
const WEAPONS: Word = ["Weapons", "Armes", "Armas", "武器", "武器"];
const STAGES: Word = ["Stages", "Niveaux", "Niveles", "场景", "場景"];
const FIGHTING: Word = ["Fighting", "Combat", "Combate", "战斗", "戰鬥"];
const COIN: Word = ["Coin Shoot", "Tir aux pièces", "Disparamonedas", "硬币射击", "硬幣射擊"];
const RESET: Word = ["Reset Data", "Effacer données", "Borrar datos", "重设数据", "重設數據"];
const PLAYED: Word = ["Matches played", "Parties jouées", "Partidas jugadas", "对战次数", "對戰次數"];
const WINS: Word = ["Wins", "Victoires", "Victorias", "胜利", "勝利"];
const RATE: Word = ["Win rate", "Taux de victoire", "Porcentaje de victorias", "胜率", "勝率"];
const TIME: Word = ["Play time", "Temps de jeu", "Tiempo de juego", "游戏时间", "遊戲時間"];
const BEST: Word = ["Best score", "Meilleur score", "Mejor puntuación", "最高得分", "最高得分"];
const DEFEATED: Word = ["Players defeated", "Joueurs vaincus", "Jugadores vencidos", "击倒玩家", "擊倒玩家"];
const DEATHS: Word = ["Deaths", "Morts", "Muertes", "死亡", "死亡"];
const FAV_CHARACTER: Word = ["Favorite character", "Personnage favori", "Personaje favorito", "常用角色", "常用角色"];
const FAV_WEAPON: Word = ["Favorite weapon", "Arme favorite", "Arma favorita", "常用武器", "常用武器"];
const FAV_STAGE: Word = ["Favorite stage", "Niveau favori", "Nivel favorito", "常用场景", "常用場景"];
const SINCE: Word = ["Counted since %", "Compté depuis le %", "Contado desde %", "统计始于 %", "統計始於 %"];
const NONE: Word = ["No matches played yet.", "Aucune partie jouée.", "Aún no hay partidas.", "还没有对战", "還沒有對戰"];
const BEFORE: Word = ["Before %", "Avant le %", "Antes de %", "% 之前", "% 之前"];
const SPLIT_ONLY: Word = ["(split-screen only)", "(écran partagé seulement)", "(solo pantalla dividida)", "（仅画面切分）", "（僅畫面切分）"];
const BY_TYPE: Word = ["By match type", "Par type de partie", "Por tipo de partida", "按对战类型", "按對戰類型"];
const BY_NUMBER: Word = ["By number of players", "Par nombre de joueurs", "Por número de jugadores", "按玩家人数", "按玩家人數"];
const BY_WITH: Word = ["Alone or together", "Seul ou à plusieurs", "A solas o en grupo", "单人或多人", "單人或多人"];
const FFA: Word = ["Free For All", "Chacun pour soi", "Todos contra todos", "个人战", "個人戰"];
const TEAM: Word = ["Team", "Équipe", "Equipo", "团队", "團隊"];
const TOTAL: Word = ["Total", "Total", "Total", "合计", "合計"];
const PLAYERS_N: Word = ["% players", "% joueurs", "% jugadores", "% 人", "% 人"];
const AGAINST: Word = ["% against %", "% contre %", "% contra %", "% 对 %", "% 對 %"];
const ALONE: Word = ["Alone", "Seul", "A solas", "单人", "單人"];
const SPLIT: Word = ["Split-screen", "Écran partagé", "Pantalla dividida", "画面切分", "畫面切分"];
const EARLY: Word = ["Ended early", "Arrêtées avant la fin", "Terminadas antes", "提前结束", "提前結束"];
const EARLY_NOTE: Word = ["Not counted in the other numbers.", "Non comptées dans les autres nombres.", "No cuentan en los demás números.", "不计入其他数据", "不計入其他數據"];
const KILLS: Word = ["Kills", "Éliminations", "Bajas", "击杀", "擊殺"];
const WITH: Word = ["Defeated with", "Vaincus avec", "Vencidos con", "击倒", "擊倒"];
const PLAYERS: Word = ["Players", "Joueurs", "Jugadores", "玩家", "玩家"];
const CREATURES: Word = ["Creatures", "Créatures", "Criaturas", "创造物", "創造物"];
const PEOPLE: Word = ["People defeated", "Personnes vaincues", "Personas vencidas", "击倒真人", "擊倒真人"];
const COMS: Word = ["Computer players defeated", "Joueurs COM vaincus", "Jugadores COM vencidos", "击倒电脑玩家", "擊倒電腦玩家"];
const REVENGE: Word = ["Revenge", "Revanche", "Venganza", "复仇", "復仇"];
const COMBO: Word = ["Best combo", "Meilleur combo", "Mejor combo", "最高连击", "最高連擊"];
const CREATURES_DEFEATED: Word = ["Creatures defeated", "Créatures vaincues", "Criaturas vencidas", "击倒创造物", "擊倒創造物"];
const BOSSES: Word = ["Bosses defeated", "Boss vaincus", "Jefes vencidos", "击倒首领", "擊倒首領"];
const RESCUED: Word = ["Partners rescued", "Partenaires secourus", "Compañeros salvados", "救助同伴", "救助同伴"];
const HEALED: Word = ["Partners healed", "Partenaires soignés", "Compañeros curados", "同伴回复", "同伴回復"];
const GIVEN: Word = ["Items given", "Objets donnés", "Ítems dados", "给予道具", "給予道具"];
const KNIFE: Word = ["Knife", "Couteau", "Cuchillo", "匕首", "匕首"];
const EXPLOSIVE: Word = ["Explosive", "Explosif", "Explosivo", "爆炸", "爆炸"];
const FLASH: Word = ["Flash", "Aveuglant", "Cegadora", "闪光", "閃光"];
const PHYSICAL: Word = ["Physical Attacks", "Attaques physiques", "Ataques físicos", "柔术", "柔術"];
// (Approved word for word. The settings page's Chinese title, \u{79fb}\u{690d}\u{7248}..., has a letter the font lacks.)
const ERASES: Word = ["Deletes your name, records, statistics and game options.", "Efface votre nom, les records, les statistiques et les options du jeu.", "Borra tu nombre, récords, estadísticas y opciones del juego.", "将删除名字、记录、统计和游戏选项", "將刪除名字、記錄、統計和遊戲選項"];
const STAYS: Word = ["Colors, laser sights and Recomp Settings stay.", "Les couleurs, les lasers et les Réglages du recomp restent.", "Se conservan los colores, los láseres y Ajustes del recomp.", "角色配色、雷射和 Recomp 设置会保留", "角色配色、雷射和 Recomp 設定會保留"];
const NO_WAY_BACK: Word = ["This cannot be undone.", "C'est définitif.", "No se puede deshacer.", "删除后无法恢复", "刪除後無法恢復"];
#[cfg(test)]
const WORDS_ALL: [&Word; 55] = [&TITLE_WORD, &OVERVIEW, &MATCHES, &CHARACTERS, &WEAPONS, &STAGES, &FIGHTING, &COIN, &RESET, &PLAYED, &WINS, &RATE, &TIME, &BEST, &DEFEATED, &DEATHS, &FAV_CHARACTER, &FAV_WEAPON, &FAV_STAGE, &SINCE, &NONE, &BEFORE, &SPLIT_ONLY, &BY_TYPE, &BY_NUMBER, &BY_WITH, &FFA, &TEAM, &TOTAL, &PLAYERS_N, &AGAINST, &ALONE, &SPLIT, &EARLY, &EARLY_NOTE, &KILLS, &WITH, &PLAYERS, &CREATURES, &PEOPLE, &COMS, &REVENGE, &COMBO, &CREATURES_DEFEATED, &BOSSES, &RESCUED, &HEALED, &GIVEN, &KNIFE, &EXPLOSIVE, &FLASH, &PHYSICAL, &ERASES, &STAYS, &NO_WAY_BACK];

// ---- Places (points; MEASURES.md) ----

const LIST: R = [4.0, 43.0, 160.0, 249.0];
const PAGE: R = [168.0, 43.0, 308.0, 249.0];
const ROW: R = [8.0, 50.0, 152.0, 27.5];
const ROW_STEP: f32 = 29.5;
const ENTRY: f32 = 22.0;
const NUMBER_END: f32 = 31.0;
const NAME_X: f32 = 40.0;
const NAME_ROOM: f32 = 118.0;
/// The page's content: from X to END.
const X: f32 = 190.0;
const W: f32 = 264.0;
const END: f32 = X + W;
const MID: f32 = 322.0;
const HEAD_Y: f32 = 61.0;
const HEAD: f32 = 24.0;
const HEAD_LINE_Y: f32 = 73.0;
/// The tables' headings.
const COLS_Y: f32 = 84.0;
const COLS: f32 = 15.0;
const SINCE_Y: f32 = 257.0;
const NUMBER: R = [267.0, 268.0, 110.0, selector::H];
const NUMBER_ID: &str = "PortProfilePage";
const BUTTON: R = [244.5, 176.0, 155.0, 28.0];
/// Entries of a list on one page.
const A_PAGE: usize = 7;

const HI: [f32; 4] = [0.66, 0.97, 0.88, 1.0];
const SCORE: [f32; 4] = [0.98, 0.91, 0.745, 1.0];
const SOFT: [f32; 4] = [0.74, 0.83, 0.80, 1.0];
const FRAME: [f32; 3] = [0.27, 0.33, 0.33];

const ENTRIES: [&Word; 8] = [&OVERVIEW, &MATCHES, &CHARACTERS, &WEAPONS, &STAGES, &FIGHTING, &COIN, &RESET];
const ERASE: usize = 7;
const FADE: f64 = 0.15;

// ---- The numbers, ready to show ----

/// A gun as the game shows it: its name and its picture on the items' sheet.
#[derive(Clone, Default)]
struct Gun {
    name: String,
    icon: Option<R>,
}

#[derive(Default)]
struct Data {
    s: Stats,
    guns: HashMap<String, Gun>,
    stages: Vec<String>,
    /// Coin Shoot's best of each stage: score, character, colour.
    coins: Vec<Vec<(u32, usize, usize)>>,
}

impl Data {
    /// Names of `what`, the one with most of `by` first.
    fn ranked(&self, what: &str, by: &str) -> Vec<String> {
        let mut v = self.s.names(what);
        let n = |k: &String, of: &str| self.s.get(&format!("{what}.{k}.{of}"));
        v.sort_by_key(|k| std::cmp::Reverse((n(k, by), n(k, "wins"), n(k, "creatures"))));
        v
    }
    /// The characters and stages this version has, most played first.
    fn characters(&self) -> Vec<String> {
        self.ranked("character", "matches").into_iter().filter(|n| crate::recolor::char_index(n).is_some()).collect()
    }
    fn stages(&self) -> Vec<String> {
        self.ranked("stage", "matches").into_iter().filter(|n| stats::STAGES.contains(&n.as_str())).collect()
    }
    fn weapons(&self) -> Vec<String> {
        self.ranked("weapon", "kills").into_iter().filter(|n| !self.weapon(n).name.is_empty()).collect()
    }
    fn weapon(&self, key: &str) -> Gun {
        // (The mine's, the flash grenade's pictures; a knife has one too.)
        let of = |w: &Word, icon| Gun { name: pick(w).into(), icon };
        match key {
            stats::KNIFE => of(&KNIFE, Some([50.0, 50.0, 50.0, 50.0])),
            stats::EXPLOSIVE => of(&EXPLOSIVE, Some([150.0, 50.0, 50.0, 50.0])),
            stats::FLASH => of(&FLASH, Some([200.0, 50.0, 50.0, 50.0])),
            stats::PHYSICAL => of(&PHYSICAL, None),
            _ => self.guns.get(key).cloned().unwrap_or_default(),
        }
    }
    fn stage(&self, key: &str) -> (usize, String) {
        let i = stats::STAGES.iter().position(|s| *s == key).unwrap_or(0);
        (i, self.stages.get(i).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| key.into()))
    }
    fn before(&self) -> bool {
        self.s.get("old.matches") > 0
    }

    fn pages(&self, entry: usize) -> usize {
        let some = self.s.matches() > 0;
        let list = |n: usize| n.div_ceil(A_PAGE).max(1);
        match entry {
            0 => 1 + self.before() as usize,
            1 if some || self.s.get("early") > 0 => 3,
            2 => list(self.characters().len()),
            3 => list(self.weapons().len()),
            4 => list(self.stages().len()),
            6 => 3,
            _ => 1,
        }
    }
}

static DATA: Mutex<Option<Data>> = Mutex::new(None);

fn data<T>(f: impl FnOnce(&Data) -> T) -> T {
    f(DATA.lock().unwrap().get_or_insert_with(Data::default))
}

const GET_STAGE_NAME: u32 = 0x6e2ec;
const USER_DATA: u32 = 0x38f56c;
const COIN_SCORES: u32 = USER_DATA + 0xba0;

/// Reads everything the pages show, as the screen opens.
fn read(h: &Host, c: &mut Cpu) {
    let mut names = HashMap::new();
    let mut guns = HashMap::new();
    for item in 0..18 {
        let Some(key) = stats::gun(item) else { continue };
        let icon = crate::quick::icon_of(c, item);
        guns.insert(key, Gun { name: crate::quick::name(h, c, item, &mut names), icon });
    }
    let stages = (0..3)
        .map(|i| {
            let at = guest_call(c, GET_STAGE_NAME, &[crate::rows8::TEXT_SYS, i]);
            let units: Vec<u16> = (0..40).map(|k| if at == 0 { 0 } else { h.rd16(at + 2 * k) }).take_while(|&u| u != 0).collect();
            String::from_utf16_lossy(&units).trim().to_string()
        })
        .collect();
    let coins = (0..3).map(|i| crate::records::best(h, COIN_SCORES, i)).collect();
    if logging() {
        println!("profile: stages {stages:?}, guns {:?}, coins {coins:?}", (0..18).filter_map(|i| Some((i, guns.get(&stats::gun(i)?)?.name.clone()))).collect::<Vec<_>>());
    }
    *DATA.lock().unwrap() = Some(Data { s: stats::now(), guns, stages, coins });
}

fn logging() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("REVS_STATLOG").is_some())
}

// ---- What is open ----

/// An entry and its page, from 0.
type At = (usize, usize);

struct State {
    at: At,
    from: At,
    since: f64,
    /// The box is on the page's "Reset Data".
    button: bool,
}
static STATE: Mutex<State> = Mutex::new(State { at: (0, 0), from: (0, 0), since: -9.0, button: false });
static NOW: Mutex<f64> = Mutex::new(0.0);
/// How to Play's screen is this one (also while it fades out, until How to
/// Play itself opens).
static UP: AtomicBool = AtomicBool::new(false);
/// ... and it is the screen the game is on.
static OPEN: AtomicBool = AtomicBool::new(false);
/// "Reset Data" was pressed: the screen's back button leads to the question.
static ASKS: AtomicBool = AtomicBool::new(false);
/// The numbers need to be read.
static STALE: AtomicBool = AtomicBool::new(true);
/// The main menu's box starts on Profile: it was left just now.
static CAME_BACK: AtomicBool = AtomicBool::new(false);

pub fn up() -> bool {
    UP.load(Relaxed)
}
pub fn is_open() -> bool {
    OPEN.load(Relaxed)
}
/// Options opens How to Play.
pub fn not_this() {
    UP.store(false, Relaxed);
}
pub fn asks() -> bool {
    ASKS.load(Relaxed)
}
/// Back was pressed instead.
pub fn ask_no_more() {
    ASKS.store(false, Relaxed);
}
pub fn came_back() -> bool {
    CAME_BACK.load(Relaxed)
}

/// flow.rs: the screen opens; `asked`: back from the question.
pub fn open(asked: bool) {
    let at = if asked { (ERASE, 0) } else { (0, 0) };
    *STATE.lock().unwrap() = State { at, from: at, since: -9.0, button: asked };
    UP.store(true, Relaxed);
    OPEN.store(true, Relaxed);
    ASKS.store(false, Relaxed);
    STALE.store(true, Relaxed);
}

/// flow.rs: the game goes to another screen. `back`: the main menu, from here.
pub fn close(back: bool) {
    OPEN.store(false, Relaxed);
    ASKS.store(false, Relaxed);
    CAME_BACK.store(back, Relaxed);
}

fn go(s: &mut State, to: At) {
    if to != s.at {
        (s.from, s.at, s.since) = (s.at, to, *NOW.lock().unwrap());
    }
}

const SE_MOVE: u32 = 9;
const SE_PAGE: u32 = 7;

const BUTTON_NAME: &str = "PortHowToReset";

fn name(entry: usize) -> String {
    format!("PortHowTo{}", entry + 1)
}

/// Where the selection box is.
pub fn box_name() -> String {
    let s = STATE.lock().unwrap();
    if s.button { BUTTON_NAME.into() } else { name(s.at.0) }
}

/// The box goes up or down (round at the ends; from the button: to its entry
/// first, so nobody comes to it by holding a key).
pub fn step(d: i32) -> String {
    let mut s = STATE.lock().unwrap();
    crate::split::sound(SE_MOVE);
    if std::mem::take(&mut s.button) {
        return name(s.at.0);
    }
    let to = (s.at.0 as i32 + d).rem_euclid(ENTRIES.len() as i32) as usize;
    go(&mut s, (to, 0));
    name(to)
}

/// The pointer is on this one.
pub fn at(button: &str) {
    let mut s = STATE.lock().unwrap();
    s.button = button == BUTTON_NAME && s.at.0 == ERASE;
    if let Some(t) = (0..ENTRIES.len()).find(|&t| name(t) == button).filter(|&t| t != s.at.0) {
        go(&mut s, (t, 0));
    }
}

/// The next (1) or previous page; on Reset Data: to its button and back.
pub fn turn(d: i32, by: By) {
    let mut s = STATE.lock().unwrap();
    if s.at.0 == ERASE {
        if s.button != (d > 0) {
            s.button = d > 0;
            crate::split::sound(SE_MOVE);
        }
        return;
    }
    let to = s.at.1 as i32 + d;
    if (0..data(|a| a.pages(s.at.0)) as i32).contains(&to) {
        let entry = s.at.0;
        go(&mut s, (entry, to as usize));
        selector::light(NUMBER_ID, d, by);
        crate::split::sound(SE_PAGE);
    }
}

pub fn has_pages() -> bool {
    let entry = STATE.lock().unwrap().at.0;
    entry != ERASE && data(|a| a.pages(entry)) > 1
}

/// The bar shows Select: on Reset Data.
pub fn selects() -> bool {
    STATE.lock().unwrap().at.0 == ERASE
}

/// Enter / A. True: the question is asked now (the press goes on to the
/// game's back button).
pub fn enter() -> bool {
    if STATE.lock().unwrap().button {
        ASKS.store(true, Relaxed);
        return true;
    }
    turn(1, By::Wheel);
    false
}

fn row(entry: usize) -> R {
    [ROW[0], ROW[1] + ROW_STEP * entry as f32, ROW[2], ROW[3]]
}

/// The button list: the entries, and the page's button.
pub fn buttons() -> Vec<Btn> {
    let b = |name: String, rect: R| Btn { name, root: "port".into(), kind: Kind::Button, enabled: true, rect, pics: Vec::new() };
    let mut v: Vec<Btn> = (0..ENTRIES.len()).map(|t| b(name(t), row(t))).collect();
    if selects() {
        v.push(b(BUTTON_NAME.into(), BUTTON));
    }
    v
}

fn within([x, y, w, h]: R, p: (f32, f32)) -> bool {
    (x..x + w).contains(&p.0) && (y..y + h).contains(&p.1)
}

/// The mouse is pressed at `at`. True: on "Reset Data", so the question is
/// asked (`touch_at` takes the press to the game's back button).
pub fn click(at: (f32, f32)) -> bool {
    if selects() {
        let on = within(BUTTON, at);
        ASKS.store(on, Relaxed);
        return on;
    }
    let part = selector::hit(NUMBER, at).filter(|_| has_pages());
    match part {
        Some(-1) => turn(-1, By::Mouse),
        Some(_) => turn(1, By::Mouse),
        None if within(PAGE, at) => turn(1, By::Mouse),
        None => {}
    }
    false
}

/// The wheel over the list moves the box, over the page its pages.
pub fn wheel(n: i32, at: Option<(f32, f32)>) -> Option<String> {
    match at {
        Some(p) if within(PAGE, p) => {
            if !selects() {
                turn(-n.signum(), By::Wheel);
            }
            None
        }
        Some(p) if !within(LIST, p) => None,
        _ => Some(step(-n.signum())),
    }
}

/// Where the mouse's press goes: on "Reset Data" the game's back button.
pub fn touch_at(mouse: bool, phase: u32, at: (f32, f32)) -> (f32, f32) {
    static HELD: Mutex<Option<(f32, f32)>> = Mutex::new(None);
    if !mouse {
        return at;
    }
    let mut held = HELD.lock().unwrap();
    if phase == 0 {
        *held = if asks() { crate::lyt::raw_buttons().iter().find(|b| b.name == "BtnBack" && b.enabled).map(|b| b.centre()) } else { None };
    }
    let to = held.unwrap_or(at);
    if phase >= 3 {
        *held = None;
    }
    to
}

/// Each pass on the main menu: the pictures, and once the game's own numbers
/// from before the port counted.
pub fn pump(h: &mut Host, c: &mut Cpu) {
    if up() || crate::lyt::raw_buttons().iter().any(|b| b.name == "BtnReset") {
        crate::textures::want_faces(h);
        crate::textures::want_profile(h);
        if !stats::has_old() {
            // `BioVS_UserData`'s "My Profile": plays, wins, kills, deaths, time.
            let old = [0x9d4ec, 0x9d4d4, 0x9d504, 0x9d51c, 0x9d54c].map(|f| guest_call(c, f, &[USER_DATA]));
            stats::set_old(old);
        }
    }
}

// ---- Drawing ----

/// Text for a part of the game's: "Profile" (guest memory past langpage.rs's).
const WORDS: u32 = revs_analyze::eight::STATICS + 0xc40;

/// Part `o` reads "Profile".
pub fn title(h: &Host, c: &mut Cpu, o: u32) {
    let want: Vec<u16> = pick(&TITLE_WORD).encode_utf16().collect();
    if crate::rows8::text_of(h, o) != want {
        for (i, u) in want.iter().chain([&0]).enumerate() {
            for (k, b) in u.to_le_bytes().into_iter().enumerate() {
                h.wr8(WORDS + (2 * i + k) as u32, b);
            }
        }
        crate::rows8::set_text(h, c, o, WORDS);
    }
}

/// The screen as it is now.
pub fn ui(h: &Host, c: &mut Cpu, now: f64) -> Vec<Ui> {
    if STALE.swap(false, Relaxed) {
        read(h, c);
    }
    *NOW.lock().unwrap() = now;
    let s = STATE.lock().unwrap();
    let t = ((now - s.since) / FADE).clamp(0.0, 1.0) as f32;
    data(|d| screen(d, s.at, s.from, t))
}

fn screen(d: &Data, at: At, from: At, t: f32) -> Vec<Ui> {
    let mut ui = window(LIST);
    ui.extend(window(PAGE));
    let k = if crate::lang::chinese() { CHINESE } else { 1.0 };
    for (i, w) in ENTRIES.iter().enumerate() {
        let r = row(i);
        let cy = r[1] - 1.0 + ROW_STEP / 2.0 - 0.5;
        let on = i == at.0;
        if on {
            ui.push(pic(Sheet::Plates, [60.0, 102.0, 250.0, 28.0], r, [1.0; 4]));
        }
        let n = (i + 1).to_string();
        ui.push(Ui::Label((NUMBER_END - label_width(&n, ENTRY), cy), n, ENTRY, GREEN));
        ui.push(fitted(pick(w), NAME_X, cy, ENTRY * k, NAME_ROOM, if on { WHITE } else { GREEN }));
        if i > 0 {
            ui.push(Ui::Rect([18.0, r[1] - 1.3, 132.0, 0.6], LINE));
        }
    }
    if t < 1.0 {
        ui.extend(page(d, from).into_iter().map(|u| u.faded(1.0 - t)));
    }
    ui.extend(page(d, at).into_iter().map(|u| u.faded(t)));
    let number = |a: At| {
        let n = d.pages(a.0);
        let value = format!("{} / {n}", a.1 + 1);
        let s = Selector { at: NUMBER, id: NUMBER_ID, name: None, value: &value, icon: Icon::None, left: a.1 > 0, right: a.1 + 1 < n, live: true };
        if n > 1 { selector::ui(&s) } else { Vec::new() }
    };
    let gone = t < 1.0 && d.pages(at.0) == 1;
    let (shown, a) = if gone { (from, 1.0 - t) } else { (at, if d.pages(from.0) == 1 { t } else { 1.0 }) };
    ui.extend(number(shown).into_iter().map(|u| u.faded(a)));
    ui
}

/// Chinese letters fill their height: set smaller, as the game does.
const CHINESE: f32 = 0.8;

/// A page being put together.
struct Paper {
    ui: Vec<Ui>,
}

impl Paper {
    fn size(text: &str, size: f32) -> f32 {
        if text.is_ascii() || !crate::lang::chinese() { size } else { size * CHINESE }
    }
    fn left(&mut self, x: f32, cy: f32, text: &str, size: f32, room: f32, c: [f32; 4]) {
        self.ui.push(fitted(text, x, cy, Self::size(text, size), room, c));
    }
    /// Its right end at `x`.
    fn right(&mut self, x: f32, cy: f32, text: &str, size: f32, room: f32, c: [f32; 4]) {
        self.at(x, cy, text, size, room, c, 1.0);
    }
    fn mid(&mut self, x: f32, cy: f32, text: &str, size: f32, room: f32, c: [f32; 4]) {
        self.at(x, cy, text, size, room, c, 0.5);
    }
    fn at(&mut self, x: f32, cy: f32, text: &str, size: f32, room: f32, c: [f32; 4], back: f32) {
        let Ui::Label((_, y), t, size, c) = fitted(text, 0.0, cy, Self::size(text, size), room, c) else { unreachable!() };
        self.ui.push(Ui::Label((x - label_width(&t, size) * back, y), t, size, c));
    }
    fn line(&mut self, x: f32, y: f32, w: f32) {
        self.ui.push(Ui::Rect([x, y, w, 0.6], LINE));
    }
    fn head(&mut self, text: &str) {
        self.mid(MID, HEAD_Y, text, HEAD, W, TITLE);
        self.ui.push(Ui::Rect([X, HEAD_LINE_Y, W, 0.8], HEAD_LINE));
    }
    fn columns(&mut self, cols: &[(f32, &Word)]) {
        for &(x, w) in cols {
            self.right(x, COLS_Y, pick(w), COLS, 58.0, HI);
        }
    }
    fn numbers(&mut self, cols: &[f32], v: &[u64], cy: f32, size: f32) {
        for (&x, n) in cols.iter().zip(v) {
            self.right(x, cy, &n.to_string(), size, 80.0, SCORE);
        }
    }
    /// Names on the left, numbers on the right, a line between two rows.
    fn pairs(&mut self, rows: &[(&Word, String)], y: f32, step: f32, size: f32) {
        for (i, (w, v)) in rows.iter().enumerate() {
            let cy = y + step * i as f32;
            self.left(X, cy, pick(w), size, 180.0, WHITE);
            self.right(END, cy, v, size, 80.0, SCORE);
            if i > 0 {
                self.line(X, cy - step / 2.0, W);
            }
        }
    }
    fn framed(&mut self, r: R) {
        self.ui.extend(outline(r, FRAME, 1.0));
    }
    fn face(&mut self, r: R, ch: Option<usize>) {
        self.ui.extend(crate::matchscr::Look::on_results(String::new(), ch, false, false, None, None).face_ui(r));
    }
    fn stage(&mut self, r: R, i: usize) {
        self.ui.push(pic(Sheet::Stages, [1.0 + 42.0 * i as f32, 1.0, 41.0, 28.0], r, [1.0; 4]));
        self.framed(r);
    }
    /// A weapon's picture in the middle of a square.
    fn weapon(&mut self, (x, y): (f32, f32), g: &Gun, key: &str, size: f32) {
        match g.icon {
            Some(src) => self.ui.push(pic(Sheet::Items, src, [x - size / 2.0, y - size / 2.0, size, size], [1.0; 4])),
            None if key == stats::PHYSICAL => {
                let s = size * 0.8;
                self.ui.push(Ui::Icon([x - s / 2.0, y - s / 2.0, s, s], [384.0, 256.0, 64.0, 64.0], 1.0));
            }
            None => {}
        }
    }
}

fn hours(s: u64) -> String {
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn percent(part: u64, of: u64) -> String {
    format!("{} %", (100 * part + of / 2).checked_div(of).unwrap_or(0))
}

/// `%` in a word by what stands there.
fn filled(w: &Word, by: &str) -> String {
    pick(w).replace('%', by)
}

/// What a page shows (without its number).
fn page(d: &Data, (entry, n): At) -> Vec<Ui> {
    let mut p = Paper { ui: Vec::new() };
    let s = &d.s;
    if entry == 0 && n == 1 {
        p.head(&filled(&BEFORE, &s.since));
        p.mid(MID, COLS_Y, pick(&SPLIT_ONLY), 16.0, W, SOFT);
        let g = |k: &str| s.get(&format!("old.{k}"));
        p.pairs(&[(&PLAYED, g("matches").to_string()), (&WINS, g("wins").to_string()), (&DEFEATED, g("kills").to_string()), (&DEATHS, g("deaths").to_string()), (&TIME, hours(g("seconds")))], 110.0, 24.0, 20.0);
        return p.ui;
    }
    p.head(pick(ENTRIES[entry]));
    if entry < 6 {
        p.mid(MID, SINCE_Y, &filled(&SINCE, &s.since), 14.0, W, SOFT);
        // (Only matches ended early: their page has that number.)
        if s.matches() == 0 && !(entry == 1 && s.get("early") > 0) {
            p.mid(MID, 160.0, pick(&NONE), 21.0, W, WHITE);
            return p.ui;
        }
    }
    match entry {
        0 => overview(&mut p, d),
        1 => matches(&mut p, d, n),
        2 => characters(&mut p, d, n),
        3 => weapons(&mut p, d, n),
        4 => stages(&mut p, d, n),
        5 => fighting(&mut p, d),
        6 => coins(&mut p, d, n),
        _ => {
            // (One size for the three lines, the longest one's.)
            let lines = [&ERASES, &STAYS, &NO_WAY_BACK].map(|w| pick(w));
            let size = lines.iter().map(|t| 20.0 * (W / label_width(t, Paper::size(t, 20.0))).min(1.0)).fold(20.0, f32::min);
            for (i, t) in lines.iter().enumerate() {
                p.mid(MID, 104.0 + 22.0 * i as f32, t, size, W, WHITE);
            }
            p.ui.push(pic(Sheet::Plates, [1.0, 3.0, 154.0, 30.0], BUTTON, [1.0; 4]));
            p.mid(BUTTON[0] + BUTTON[2] / 2.0, BUTTON[1] + BUTTON[3] / 2.0, pick(&RESET), 25.0, 143.0, GREEN);
        }
    }
    p.ui
}

fn best(s: &Stats) -> u64 {
    s.get("ffa.best").max(s.get("team.best"))
}

fn overview(p: &mut Paper, d: &Data) {
    let s = &d.s;
    let (played, wins) = (s.matches(), s.get("ffa.wins") + s.get("team.wins"));
    let rows = [
        (&PLAYED, played.to_string()),
        (&WINS, wins.to_string()),
        (&RATE, percent(wins, played)),
        (&TIME, hours(s.get("seconds"))),
        (&BEST, best(s).to_string()),
        (&DEFEATED, s.get("kills").to_string()),
        (&DEATHS, s.get("deaths").to_string()),
    ];
    p.pairs(&rows, 83.5, 15.4, 18.0);
    for (i, w) in [&FAV_CHARACTER, &FAV_WEAPON, &FAV_STAGE].into_iter().enumerate() {
        let x = X + W / 6.0 + i as f32 * W / 3.0;
        let r = [x - 21.0, 200.0, 42.0, 28.0];
        // (A weapon nobody was defeated with is no favorite.)
        let key = [d.characters(), d.weapons().into_iter().filter(|w| s.get(&format!("weapon.{w}.kills")) > 0).collect(), d.stages()][i].first().cloned();
        let Some(key) = key else { continue };
        p.mid(x, 192.0, pick(w), 13.5, 84.0, HI);
        let name = match i {
            0 => {
                p.face(r, crate::recolor::char_index(&key));
                key
            }
            1 => {
                let g = d.weapon(&key);
                p.ui.push(Ui::Poly(vec![(r[0], r[1]), (r[0] + r[2], r[1]), (r[0] + r[2], r[1] + r[3]), (r[0], r[1] + r[3])], [0.05, 0.08, 0.09, 1.0], [0.02, 0.03, 0.03, 1.0]));
                p.weapon((x, r[1] + r[3] / 2.0), &g, &key, 28.0);
                p.framed(r);
                g.name
            }
            _ => {
                let (k, name) = d.stage(&key);
                p.stage(r, k);
                name
            }
        };
        p.mid(x, 238.0, &name, 15.0, 86.0, WHITE);
    }
}

/// The three columns' right ends.
const THREE: [f32; 3] = [END - 118.0, END - 62.0, END];
const FOUR: [f32; 4] = [END - 157.0, END - 118.0, END - 60.0, END];

fn matches(p: &mut Paper, d: &Data, n: usize) {
    let s = &d.s;
    p.left(X, COLS_Y, pick([&BY_TYPE, &BY_NUMBER, &BY_WITH][n]), COLS, if n == 0 { 84.0 } else { 134.0 }, HI);
    match n {
        0 => {
            p.columns(&[(THREE[0], &MATCHES), (THREE[1], &WINS), (THREE[2], &BEST)]);
            let of = |k: &str| [s.get(&format!("{k}.matches")), s.get(&format!("{k}.wins")), s.get(&format!("{k}.best"))];
            let (a, b) = (of("ffa"), of("team"));
            for (i, (w, v)) in [(&FFA, a), (&TEAM, b), (&TOTAL, [a[0] + b[0], a[1] + b[1], best(s)])].into_iter().enumerate() {
                let cy = 108.0 + 27.0 * i as f32;
                p.line(X, cy - 13.5, W);
                p.left(X, cy, pick(w), 21.0, 100.0, WHITE);
                p.numbers(&THREE, &v, cy, 21.0);
            }
        }
        1 => {
            // (Free For All from 2 players; teams of 2, 3 and 4.)
            const WIDE: f32 = 124.0;
            for (x, w, kind, sizes) in [(X, &FFA, "ffa", 2..9), (END - WIDE, &TEAM, "team", 2..5)] {
                p.left(x, 103.0, pick(w), 17.0, 52.0, TITLE);
                p.right(x + WIDE - 36.0, 104.0, pick(&MATCHES), 12.5, 36.0, HI);
                p.right(x + WIDE, 104.0, pick(&WINS), 12.5, 34.0, HI);
                let played = sizes.filter(|k| s.get(&format!("{kind}.{k}.matches")) > 0);
                for (i, k) in played.enumerate() {
                    let cy = 121.0 + 18.5 * i as f32;
                    p.line(x, cy - 9.2, WIDE);
                    p.left(x, cy, &filled(if kind == "ffa" { &PLAYERS_N } else { &AGAINST }, &k.to_string()), 17.0, 64.0, WHITE);
                    let of = |v: &str| s.get(&format!("{kind}.{k}.{v}"));
                    p.numbers(&[x + WIDE - 36.0, x + WIDE], &[of("matches"), of("wins")], cy, 17.0);
                }
            }
        }
        _ => {
            let cols = [END - 70.0, END];
            p.columns(&[(cols[0], &MATCHES), (cols[1], &WINS)]);
            for (i, (w, k)) in [(&ALONE, "alone"), (&SPLIT, "split")].into_iter().enumerate() {
                let cy = 108.0 + 27.0 * i as f32;
                p.line(X, cy - 13.5, W);
                p.left(X, cy, pick(w), 21.0, 150.0, WHITE);
                p.numbers(&cols, &[s.get(&format!("{k}.matches")), s.get(&format!("{k}.wins"))], cy, 21.0);
            }
            let cy = 108.0 + 27.0 * 2.0 + 14.0;
            p.line(X, cy - 13.5, W);
            p.left(X, cy, pick(&EARLY), 21.0, 150.0, WHITE);
            p.numbers(&cols, &[s.get("early")], cy, 21.0);
            p.left(X, cy + 18.0, pick(&EARLY_NOTE), 15.0, W, SOFT);
        }
    }
}

/// Few rows are big ones: step, picture's width and height, letters.
fn row_size(n: usize) -> (f32, f32, f32, f32) {
    if n <= 4 { (36.0, 42.0, 28.0, 21.0) } else { (22.0, 27.0, 18.0, 19.0) }
}

/// The entries of page `n` of `all`.
fn part_of(all: &[String], n: usize) -> impl Iterator<Item = (usize, &String)> {
    all.iter().skip(n * A_PAGE).take(A_PAGE).enumerate()
}

fn characters(p: &mut Paper, d: &Data, n: usize) {
    p.columns(&[(FOUR[0], &MATCHES), (FOUR[1], &WINS), (FOUR[2], &KILLS), (FOUR[3], &BEST)]);
    let all = d.characters();
    let (step, w, h, size) = row_size(all.len());
    for (i, key) in part_of(&all, n) {
        let cy = 95.0 + step / 2.0 + step * i as f32;
        p.line(X, cy - step / 2.0, W);
        p.face([X, cy - h / 2.0, w, h], crate::recolor::char_index(key));
        p.left(X + w + 7.0, cy, key, size, FOUR[0] - 26.0 - X - w - 7.0, WHITE);
        p.numbers(&FOUR, &["matches", "wins", "kills", "best"].map(|k| d.s.get(&format!("character.{key}.{k}"))), cy, size);
    }
}

fn weapons(p: &mut Paper, d: &Data, n: usize) {
    let cols = [END - 66.0, END];
    p.left(X, COLS_Y, pick(&WITH), COLS, 120.0, HI);
    p.columns(&[(cols[0], &PLAYERS), (cols[1], &CREATURES)]);
    for (i, key) in part_of(&d.weapons(), n) {
        let cy = 105.5 + 21.0 * i as f32;
        let g = d.weapon(key);
        p.line(X, cy - 10.5, W);
        p.weapon((X + 12.0, cy), &g, key, 27.0);
        p.left(X + 30.0, cy, &g.name, 19.0, 122.0, WHITE);
        p.numbers(&cols, &["kills", "creatures"].map(|k| d.s.get(&format!("weapon.{key}.{k}"))), cy, 19.0);
    }
}

fn stages(p: &mut Paper, d: &Data, n: usize) {
    p.columns(&[(THREE[0], &MATCHES), (THREE[1], &WINS), (THREE[2], &BEST)]);
    let all = d.stages();
    let (step, w, h, size) = row_size(all.len());
    for (i, key) in part_of(&all, n) {
        let cy = 95.0 + step / 2.0 + step * i as f32;
        let (k, name) = d.stage(key);
        p.line(X, cy - step / 2.0, W);
        p.stage([X, cy - h / 2.0, w, h], k);
        p.left(X + w + 7.0, cy, &name, size, THREE[0] - 30.0 - X - w - 7.0, WHITE);
        p.numbers(&THREE, &["matches", "wins", "best"].map(|k| d.s.get(&format!("stage.{key}.{k}"))), cy, size);
    }
}

fn fighting(p: &mut Paper, d: &Data) {
    let g = |k: &str| d.s.get(k);
    let rows = [
        (&PEOPLE, g("kills.people")),
        (&COMS, g("kills") - g("kills.people").min(g("kills"))),
        (&REVENGE, g("revenge")),
        (&COMBO, g("combo")),
        (&CREATURES_DEFEATED, g("creatures")),
        (&BOSSES, g("bosses")),
        (&RESCUED, g("rescued")),
        (&HEALED, g("healed")),
        (&GIVEN, g("given")),
    ];
    p.pairs(&rows.map(|(w, n)| (w, n.to_string())), 84.0, 18.6, 19.0);
}

fn coins(p: &mut Paper, d: &Data, n: usize) {
    p.stage([X, 79.0, 42.0, 28.0], n);
    p.left(X + 49.0, 93.0, &d.stage(stats::STAGES[n]).1, 21.0, 130.0, WHITE);
    p.right(END, 99.0, pick(&BEST), COLS, 80.0, HI);
    for (i, &(score, ch, colour)) in d.coins.get(n).into_iter().flatten().enumerate() {
        let cy = 125.5 + 28.0 * i as f32;
        p.line(X, cy - 14.0, W);
        let src = crate::rows8::rank_src(i as u32 + 1).map(|v| v as f32);
        let (w, h) = (src[2] * 0.82, src[3] * 0.82);
        p.ui.push(pic(Sheet::Ranks, src, [X + 20.0 - w / 2.0, cy - h / 2.0, w, h], [1.0; 4]));
        p.face([X + 46.0, cy - 12.0, 36.0, 24.0], Some(ch));
        p.ui.extend(crate::colorui::ball((X + 81.0, cy + 8.0), 4.6, crate::recolor::swatch(colour)));
        p.left(X + 95.0, cy, &crate::recolor::char_name(ch), 21.0, 90.0, WHITE);
        p.right(END, cy, &score.to_string(), 21.0, 80.0, SCORE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_every_language() {
        WORDS_ALL.iter().for_each(|w| crate::lang::tests::check(&w.map(|t| t.trim_start_matches('%'))));
    }

    #[test]
    fn numbers_as_text() {
        assert_eq!((hours(34_935), hours(59)), ("9:42:15".into(), "0:00:59".into()));
        assert_eq!((percent(60, 128), percent(1, 200), percent(0, 0), percent(3, 3)), ("47 %".into(), "1 %".into(), "0 %".into(), "100 %".into()));
    }

    fn example(characters: usize) -> Data {
        let mut t = "revs-stats 1\nsince 2026-12-26\nffa.matches 9\nffa.wins 4\nffa.best 48620\nffa.8.matches 9\nweapon.Knife.kills 2\nweapon.Physical Attacks.kills 5\nstage.Castle.matches 9\nstage.Moon.matches 40\n".to_string();
        for i in 0..characters {
            t += &format!("character.{}.matches {}\n", crate::recolor::char_name(i), i + 1);
        }
        Data { s: Stats::read(&(t + "end\n")).unwrap(), ..Data::default() }
    }

    #[test]
    fn lists_grow_and_leave_out_what_isnt_there() {
        let d = example(3);
        // Most played first; a stage this version doesn't have isn't listed.
        assert_eq!(d.characters().first(), Some(&crate::recolor::char_name(2)));
        assert_eq!(d.stages(), ["Castle"]);
        assert_eq!(d.weapons(), ["Physical Attacks", "Knife"]);
        assert_eq!((0..8).map(|e| d.pages(e)).collect::<Vec<_>>(), [1, 3, 1, 1, 1, 1, 3, 1]);
        let none = Data::default();
        assert_eq!((0..8).map(|e| none.pages(e)).collect::<Vec<_>>(), [1, 1, 1, 1, 1, 1, 3, 1]);
    }

    #[test]
    fn everything_can_fade_and_stays_in_the_window() {
        for d in [example(3), Data::default()] {
            for e in 0..ENTRIES.len() {
                for n in 0..d.pages(e) {
                    for u in page(&d, (e, n)) {
                        match u {
                            Ui::Frame(..) => panic!("{e} {n}"),
                            Ui::Label((x, y), t, size, _) => assert!(x >= PAGE[0] && x + label_width(&t, size) <= PAGE[0] + PAGE[2] && y < PAGE[1] + PAGE[3], "{t}"),
                            _ => {}
                        }
                    }
                }
            }
        }
        assert!(row(ERASE)[1] + ROW[3] <= LIST[1] + LIST[3]);
    }
}
