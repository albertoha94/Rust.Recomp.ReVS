//! The game's language: which one it runs in (`init`, `on_enter`), and the
//! port's own words in it: the actions bar (actions.rs) and the Match screen
//! (matchscr.rs). The game's own word is used where it has one; the others are
//! the approved translations.
//!
//! The game keeps the player's choice (`BioVS_UserData` + 1, saved): 0
//! "Default", 1 English, 2 French, 3 Spanish, 4 / 5 Chinese (simplified,
//! traditional). For 0 it asks `GetDeviceLanguage`, which the port answers
//! with the computer's language (syslang.rs), read once at the start. The
//! language in use is what the game's texts were loaded in (`in_use`): it
//! changes in the same moment as the font, so the port's words always fit it.
//!
//! `REVS_LANG=N` and a split-screen player's `--language=N` (player 1's) win
//! over the choice without touching it, until the player picks another on the
//! Language page (langpage.rs).
//!
//! Up to 0.4.3 the port read 0 as English on every computer. A save from then
//! with 0 gets 1 (English) once, so nobody's language changes by itself.
//! `port_language.txt` in the save folder says that this was done (it is made
//! for new saves too): with it, 0 is the player's "Default".

use crate::{Cpu, Host};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

/// `BioVS_UserData` (static) + 1: the choice.
const CHOICE: u32 = 0x38f56c + 1;
/// Its place in `savevs7.dat`.
const CHOICE_IN_SAVE: u64 = 0x10;
/// `Bio4_ResTextSys` (static) + 0x8c: the language of the texts loaded.
const TEXT_LANGUAGE: u32 = 0x38f4dc + 0x8c;
/// `BioVS_UserData::GetLanguage()`, `::SetLanguage(char)` (called by the
/// Language page alone, with a new choice), `GetDeviceLanguage()`.
const GET_LANGUAGE: u32 = 0x9cf50;
const SET_LANGUAGE: u32 = 0xa0de0;
const GET_DEVICE_LANGUAGE: u32 = 0x59580;
/// `GetLanguage`'s caller `GM_Obj_ChBase::SetMarker` (return address): the
/// row of the marks over the players, one per style ("1P" for 0, "P1"...).
pub const FROM_MARKER: u32 = 0xf11d4;
/// `Bio4_ResourceMgr::Load_TexLang(char)`, `::Load_LangData(long)`, and their
/// calls in Reset Data's Yes (return addresses).
const LOAD_TEX_LANG: u32 = 0x3f364;
const LOAD_LANG_DATA: u32 = 0x3e848;
const FROM_RESET: [u32; 2] = [0x924a8, 0x924dc];

pub const HOOKS: [u32; 5] = [GET_LANGUAGE, SET_LANGUAGE, GET_DEVICE_LANGUAGE, LOAD_TEX_LANG, LOAD_LANG_DATA];

const NONE: u8 = 0xff;
/// `REVS_LANG` / `--language` (0: English, with Default's marks).
static FORCED: AtomicU8 = AtomicU8::new(NONE);
/// What Default gives (1-5).
static DEVICE: AtomicU8 = AtomicU8::new(1);
/// The save's 1 was a 0 before this version: the marks stay as they were.
static WAS_DEFAULT: AtomicBool = AtomicBool::new(false);
/// The save's choice at the start, until the game has read it.
static SAVED: AtomicU8 = AtomicU8::new(0);
static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Reset Data asked for the default language's data: this resource manager
/// gets it when the menus jump on (`on_jump`; 0: nothing to do).
static RESET: AtomicU32 = AtomicU32::new(0);
/// That was in this step.
static JUMPED: AtomicBool = AtomicBool::new(false);

const FILE_NAME: &str = "port_language.txt";
const FILE_TEXT: &str = "# With this file, \"Default\" in the Language menu follows the computer's language.\n";
const OLD_MARKS: &str = "marks=default\n";

/// Before the game starts: the computer's language, `REVS_LANG`, and a save
/// from before this version. `player`: a split-screen player's `--language`
/// (its own save is left as it is).
pub fn init(home: &Path, player: Option<u8>, child: bool) {
    let (device, why) = crate::syslang::default_language();
    DEVICE.store(device, Relaxed);
    let env = || std::env::var("REVS_LANG").ok().and_then(|v| v.trim().parse().ok());
    let forced = player.or_else(env).filter(|&l| l <= 5);
    FORCED.store(forced.unwrap_or(NONE), Relaxed);
    let saved = saved_choice(home);
    if !child {
        convert(home, saved);
    }
    SAVED.store(saved_choice(home).unwrap_or(0), Relaxed);
    println!(
        "language: Default -> {device} ({why}); the save has {}{}",
        saved_choice(home).map_or("none yet".to_string(), |l| l.to_string()),
        forced.map_or(String::new(), |l| format!("; {l} asked for this run"))
    );
}

fn save_file(home: &Path) -> PathBuf {
    home.join("Documents").join("savevs7.dat")
}

/// The choice in the save file. None: no save yet.
fn saved_choice(home: &Path) -> Option<u8> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(save_file(home)).ok()?;
    f.seek(SeekFrom::Start(CHOICE_IN_SAVE)).ok()?;
    let mut b = [0u8];
    f.read_exact(&mut b).ok()?;
    Some(b[0])
}

/// A save from before this version (no `port_language.txt` yet) with 0: 1.
/// The one byte is written in its place, then the port's file.
fn convert(home: &Path, saved: Option<u8>) {
    let file = home.join(FILE_NAME);
    let before = std::fs::read_to_string(&file).ok();
    *FILE.lock().unwrap() = Some(file.clone());
    if let Some(t) = before {
        WAS_DEFAULT.store(t.contains(OLD_MARKS.trim()), Relaxed);
        return;
    }
    let old = saved == Some(0);
    if old {
        use std::io::{Seek, SeekFrom, Write};
        let write = || {
            let mut f = std::fs::OpenOptions::new().write(true).open(save_file(home))?;
            f.seek(SeekFrom::Start(CHOICE_IN_SAVE))?;
            f.write_all(&[1])
        };
        WAS_DEFAULT.store(true, Relaxed);
        if let Err(e) = write() {
            // As before in this run: 0 is English.
            println!("language: can't write the save: {e}");
            DEVICE.store(1, Relaxed);
            return;
        }
        println!("language: a save from before this version: its Default (English until now) is English");
    }
    // (A folder that isn't there yet is a new player's.)
    let text = format!("{FILE_TEXT}{}", if old { OLD_MARKS } else { "" });
    if let Err(e) = std::fs::create_dir_all(home).and_then(|_| std::fs::write(&file, text)) {
        println!("language: can't write {}: {e}", file.display());
    }
}

fn forced() -> Option<u8> {
    Some(FORCED.load(Relaxed)).filter(|&l| l != NONE)
}

/// What the Language page marks: 0 Default, 1-5 (another value in the save
/// counts as Default).
fn choice(h: &Host) -> u8 {
    choice_of(h.rd8(CHOICE), forced())
}

fn choice_of(saved: u8, forced: Option<u8>) -> u8 {
    match forced {
        Some(l) => l.max(1),
        None if saved > 5 => 0,
        None => saved,
    }
}

/// OK on the Language page keeps what it marks: with a language forced, that
/// isn't what the save has.
pub fn keeps_forced(h: &Host, marked: u8) -> bool {
    forced().is_some() && h.rd8(CHOICE) != marked
}

/// The marks' style: the language, but 0 for English by default (so its marks
/// are the ones the port always had).
pub fn marks(h: &Host) -> u8 {
    marks_of(h.rd8(CHOICE), forced(), DEVICE.load(Relaxed), WAS_DEFAULT.load(Relaxed))
}

fn marks_of(saved: u8, forced: Option<u8>, device: u8, was_default: bool) -> u8 {
    match forced.unwrap_or(saved) {
        1 if forced.is_none() && was_default => 0,
        l @ 1..=5 => l,
        _ if forced.is_some() || device == 1 => 0,
        _ => device,
    }
}

/// What the other players' games are started with (`--language`): player 1's
/// language, as `marks`. (`--split=N` starts them before the game has read the
/// save.)
pub fn for_children(h: &Host) -> u8 {
    match in_use(h) {
        0 => marks_of(SAVED.load(Relaxed), forced(), DEVICE.load(Relaxed), WAS_DEFAULT.load(Relaxed)),
        _ => marks(h),
    }
}

/// The language in use, 1-5 (0 before the game has loaded its texts).
pub fn in_use(h: &Host) -> u8 {
    h.rd8(TEXT_LANGUAGE)
}

/// At the entry of a HOOKS function; true: it is answered here.
pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) -> bool {
    match addr {
        GET_LANGUAGE => c.r[0] = if c.r[14] == FROM_MARKER { marks(h) } else { choice(h) } as u32,
        GET_DEVICE_LANGUAGE => c.r[0] = DEVICE.load(Relaxed) as u32,
        SET_LANGUAGE => {
            chosen(c.r[1] as u8);
            return false;
        }
        // Reset Data's Yes loads the default language at once, under its
        // question: from Chinese, the question had empty boxes for letters
        // while it faded. Loaded once it is gone.
        LOAD_TEX_LANG | LOAD_LANG_DATA if FROM_RESET.contains(&c.r[14]) => RESET.store(c.r[0], Relaxed),
        _ => return false,
    }
    true
}

/// The player picked a language on the page: it counts from now on.
fn chosen(l: u8) {
    println!("language: {l} chosen");
    FORCED.store(NONE, Relaxed);
    if WAS_DEFAULT.swap(false, Relaxed) {
        if let Some(f) = FILE.lock().unwrap().as_ref() {
            if let Err(e) = std::fs::write(f, FILE_TEXT) {
                println!("language: can't write {}: {e}", f.display());
            }
        }
    }
}

/// The menus jump on (flow.rs): what Reset Data asked for.
pub fn on_jump(h: &Host, c: &mut Cpu) {
    let manager = RESET.swap(0, Relaxed);
    if manager != 0 {
        let l = choice(h) as u32;
        crate::guest_call(c, LOAD_TEX_LANG, &[manager, l]);
        crate::guest_call(c, LOAD_LANG_DATA, &[manager, l]);
        println!("language: {} after Reset Data", in_use(h));
        JUMPED.store(true, Relaxed);
    }
}

/// Layout `root` isn't drawn: Reset Data's question, which the game draws once
/// more in the step of that jump.
pub fn hides(h: &Host, root: u32) -> bool {
    JUMPED.load(Relaxed) && crate::lyt::find(h, root, "SlBtnYes", 0).is_some()
}

/// Each pass, before the game's step.
pub fn pump(h: &Host) {
    JUMPED.store(false, Relaxed);
    set(in_use(h));
}

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

/// The language in use (`in_use`), noted each pass.
pub fn set(language: u8) {
    LANGUAGE.store(language, Relaxed);
}

/// A word in English, French, Spanish, Chinese (simplified, traditional).
pub type Word = [&'static str; 5];

/// The game's language -> a column of `Word`.
fn column(language: u8) -> usize {
    match language {
        2..=5 => language as usize - 1,
        _ => 0,
    }
}

/// The language in use as a `Word`'s place (0 English, also before the game
/// has loaded its texts).
pub fn index() -> usize {
    column(LANGUAGE.load(Relaxed))
}

/// The word in the game's language.
pub fn pick(w: &Word) -> &'static str {
    w[column(LANGUAGE.load(Relaxed))]
}

/// The game runs in Chinese (its font is set smaller).
pub fn chinese() -> bool {
    column(LANGUAGE.load(Relaxed)) > 2
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The letters past ASCII the European menu font has, of those our words use.
    const EUROPEAN: &str = "ÀÁÂÇÈÉÊËÍÎÏÑÓÔÚÛÜàáâçèéêëíîïñóôùúûü¿¡";
    /// The Chinese letters checked to be in the game's Chinese font (its
    /// table, REVS_FONTDUMP=1, 2026-12-19). Check a new one there before
    /// adding it: the font has 1379 and lacks many (for example \u{95ed}, \u{6682}, \u{7ee7}).
    /// (本地: in the game's own "Local Match", text 89; 任务務吗嗎: in its quit question, text 393;
    /// 页頁 for "Page": glyphs 0x9875 / 0x9801 in the font with both Chinese languages, 2026-12-20;
    /// 弹彈 in "Reload": 0x5f39 / 0x5f48 in the font, 2026-12-23;
    /// 雷射 for "Laser Sight": 0x96f7, 0x5c04 in the font, 2026-12-24; \u{6fc0} of the other word for laser is not;
    /// 蓝藍红紅绿綠白 and 色: in the font; 黄黃棕橙灰紫青黑粉 and the settings page's 乐启啟屏帧幀幕律植樂窗螢閉闭: not, the port adds them (zhfont.rs); 些口模版终认音預默: in the font, 2026-12-26; 式: in the font;
    /// How to Play's (howto.rs) and the controls picture's: all in the font, 2026-12-24; the last line, the
    /// Profile's (profile.rs), 2026-12-26: \u{6cbb} \u{7597} of "to heal" are not.)
    const CHINESE: &str = "。中为交人他位余作你使供停備入关其出分切到加助单取可台各合同名后單回团團在型备复\
        多不失头定家对将將對少己已帮幫开弃待後復恢戏或战戰戲所手才把择按换捨接換擇操改敗断\
        斷无时明是時更最有束棄止正每法消游為無玩用由电画畫的真码确確碼离等类組結線續组结\
        续能脑腦自至舍色行装裝角試說請试说请败返这连退选递這連遊遞選重鈕钮開關队隊離電面\
        頭類餘，：？上与即参置補要需本地任务務吗嗎页頁弹彈雷射蓝藍红紅绿綠白黄黃棕橙灰紫青黑粉式乐启啟屏帧幀幕律植樂窗螢閉闭些口模版终认音預默\
        “”→、一下专两並个之也习了于亡仅仇仍从以伍优会伤伴但低住体佔何來保個倒值偿储傷\
        僅償優儲先內全兩具内再况准减几击则创別别制則前剩力功动励動勵匕区區占原反发受变只\
        向命和响器图圖场坏垂執基報場增壞处外大天奖好如始威子存容專就展左币幣并库应度庫延\
        弱強强归当形影得從快态急性总情意態慢應成打执报拾拿持挥捡据捷揮撿擊據支攻放效敌救\
        敞数整敵數斗斧斩斬斯新方於旦易显景曾替會服术杀来果枪柔标样根格梯楼榴槍槽樓標樣機\
        次此武歸死殺比沒没況活渐減準满滿漸火点爬物状狀独獎獨獲率现現生異當發盖目着瞄瞬破\
        硬示种秒积移種積空立筒算箭箱紅納累經綠緩練總红纳线练经绿缓習者而脫脱致臺與般若草\
        药获菜落著蓋薄藥處術补表被覆規視规视計設調謂變计设调谓象走起越跚蹒蹣身躲輸轉转输\
        迅近还进送逐通速造進道遭避還部都量鍵鎖锁键長长門間门间阱防附降限陷随隐隨隱零靠響\
        項顯项飛飞首體高鬥魔點！（）排榜看记記边邊期\
        资料資综綜胜利勝常统統提創领領给予給爆炸闪光閃删除录刪錄字配留";

    /// Every language has the word, in letters the game's font can draw.
    pub fn check(w: &Word) {
        for (k, s) in w.iter().enumerate() {
            assert!(!s.trim().is_empty(), "{w:?}");
            for c in s.chars() {
                let known = c.is_ascii_graphic() || c == ' ' || if k < 3 { EUROPEAN.contains(c) } else { CHINESE.contains(c) };
                assert!(known, "{c:?} in {s:?}");
            }
        }
    }

    #[test]
    fn languages() {
        assert_eq!([0, 1, 2, 3, 4, 5, 9].map(column), [0, 0, 1, 2, 3, 4, 0]);
    }

    #[test]
    fn the_page_marks_the_choice() {
        assert_eq!([0, 1, 4, 5, 6, 200].map(|s| choice_of(s, None)), [0, 1, 4, 5, 0, 0]);
        // REVS_LANG wins, whatever is saved.
        assert_eq!([0, 1, 4].map(|f| choice_of(2, Some(f))), [1, 1, 4]);
    }

    #[test]
    fn marks_over_the_players() {
        // Default: the computer's language; English keeps the old "1P".
        assert_eq!([1, 2, 5].map(|d| marks_of(0, None, d, false)), [0, 2, 5]);
        assert_eq!([1, 3, 4, 77].map(|s| marks_of(s, None, 2, false)), [1, 3, 4, 2]);
        // A save that was on Default before this version looks as it did.
        assert_eq!([1, 2].map(|s| marks_of(s, None, 2, true)), [0, 2]);
        assert_eq!([0, 1, 5].map(|f| marks_of(3, Some(f), 2, true)), [0, 1, 5]);
    }

    /// A save folder of its own: the choice in the save (None: no save), and
    /// the port's file from a run before.
    fn home(name: &str, saved: Option<u8>) -> PathBuf {
        let d = std::env::temp_dir().join(format!("revs-lang-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Documents")).unwrap();
        if let Some(l) = saved {
            let mut b = [7u8; 0x40];
            b[0x10] = l;
            std::fs::write(save_file(&d), b).unwrap();
        }
        d
    }

    #[test]
    fn an_old_save_is_converted_once() {
        for (saved, after) in [(Some(0), Some(1)), (Some(1), Some(1)), (Some(3), Some(3)), (Some(4), Some(4)), (Some(5), Some(5)), (None, None)] {
            let d = home("once", saved);
            convert(&d, saved_choice(&d));
            assert_eq!(saved_choice(&d), after, "{saved:?}");
            assert!(d.join(FILE_NAME).exists());
            if saved.is_some() {
                // Only that byte.
                let b = std::fs::read(save_file(&d)).unwrap();
                assert!(b.len() == 0x40 && b.iter().enumerate().all(|(i, &v)| i == 0x10 || v == 7));
            }
            // Default chosen (or Reset Data) after that: stays.
            let mut b = [7u8; 0x40];
            b[0x10] = 0;
            std::fs::write(save_file(&d), b).unwrap();
            convert(&d, saved_choice(&d));
            assert_eq!(saved_choice(&d), Some(0));
            std::fs::remove_dir_all(&d).unwrap();
        }
    }
}
