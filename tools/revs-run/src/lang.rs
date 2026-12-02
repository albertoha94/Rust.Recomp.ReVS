//! The game's language, for the port's own words: the actions bar
//! (actions.rs) and the Match screen (matchscr.rs). The game's own word is
//! used where it has one; the others are the approved translations.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

/// The game's language (eight.rs `language`), noted each pass.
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
    /// 页頁 for "Page": glyphs 0x9875 / 0x9801 in the font with both Chinese languages, 2026-12-20.)
    const CHINESE: &str = "。中为交人他位余作你使供停備入关其出分切到加助单取可台各合同名后單回团團在型备复\
        多不失头定家对将將對少己已帮幫开弃待後復恢戏或战戰戲所手才把择按换捨接換擇操改敗断\
        斷无时明是時更最有束棄止正每法消游為無玩用由电画畫的真码确確碼离等类組結線續组结\
        续能脑腦自至舍色行装裝角試說請试说请败返这连退选递這連遊遞選重鈕钮開關队隊離電面\
        頭類餘，：？上与即参置補要需本地任务務吗嗎页頁";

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
}
