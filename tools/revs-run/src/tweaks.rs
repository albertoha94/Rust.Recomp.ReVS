//! Small changes to the game's settings and texts (touchHLE patches v15-v17
//! rebuilt as port code; the game's files are not changed).
//!
//! Controls > Other Settings: "Icon Transparency" (BioVS_UserData byte 6) and
//! "Shake Sensitivity" (byte 7) stay 0, as the controller play needs: the
//! setters store 0 and every frame clears both bytes (an old save's values
//! too). The settings object is a static one at USER_DATA.
//!
//! Create Session's title reads "Local Match" (`text_id`): the Local Match
//! menu before it is skipped.
//!
//! Spanish "Single Player": the game says "Monojugador"; the port shows
//! "Un jugador" (in the menu button, its help text and How to Play). The text
//! tables stay in memory as loaded from the user's game; the first time a
//! string is read through Get_Game / Get_HowtoInfo it is fixed in place at the
//! same length (the spare character becomes a space before the line break).

use crate::Host;
use std::collections::HashSet;
use std::sync::Mutex;

/// `Bio4_ResTextSys::Get_Game(long)`: text = [this+8] + [[this+4] + id*48 + lang*4].
pub const GET_GAME: u32 = 0x6e2c4;
/// `Bio4_ResTextSys::Get_HowtoInfo(long)`: entry e = [this+0x58] + id*48; if
/// [e + lang*4 + 0x18] != 0, text = [this+0x5c] + [e + lang*4].
pub const GET_HOWTO_INFO: u32 = 0x6e424;
/// Text ids: "Create Session" (its screen's title and the Local Match menu's
/// button) and "Local Match" (the main menu's button).
const CREATE_SESSION: u32 = 100;
const LOCAL_MATCH: u32 = 89;

/// The text id `Get_Game` should read instead (at its entry, r1). Player 1
/// skips the Local Match menu (autonav.rs), so Create Session is the screen
/// the main menu's Local Match opens: it is titled "Local Match", in the
/// game's own words for every language.
pub fn text_id(id: u32) -> u32 {
    if id == CREATE_SESSION { LOCAL_MATCH } else { id }
}

/// The game's pause question alone: "End the mission and return to the top
/// screen?" (text 393). In a Training match, the Match screen's, it leads back
/// to that screen (pause8.rs `alone`): it says so, in the game's own words
/// with the screen's name (text 89, "Local Match"). Japanese keeps the game's.
const END_MISSION: u32 = 393;
const END_MISSION_WORDS: [&str; 5] = [
    "End the mission and return to\nthe Local Match screen?",
    "Terminer la mission et\nretourner \u{e0} l'\u{e9}cran Partie locale ?",
    "\u{bf}Finalizar la misi\u{f3}n y volver\na la pantalla Partida local?",
    "\u{786e}\u{5b9a}\u{8981}\u{4e2d}\u{65ad}\u{4efb}\u{52a1}\n\u{8fd4}\u{56de}\u{672c}\u{5730}\u{5bf9}\u{6218}\u{753b}\u{9762}\u{5417}\u{ff1f}",
    "\u{78ba}\u{5b9a}\u{8981}\u{4e2d}\u{65b7}\u{4efb}\u{52d9}\u{ff0c}\n\u{8fd4}\u{56de}\u{672c}\u{5730}\u{5c0d}\u{6230}\u{756b}\u{9762}\u{55ce}\u{ff1f}",
];
/// Guest memory for it (UTF-16; past eight.rs's `NAME_BUF`).
const END_MISSION_BUF: u32 = revs_analyze::eight::STATICS + 0xb00;
/// `BioVS_CommonData` + VS mode: 4 in Training.
const VS_MODE: u32 = 0x391620 + 0x34;

/// At `GET_GAME`'s entry (`this`, text `id`): the port's text instead of the
/// game's, if it has one (its address).
pub fn own_text(h: &Host, this: u32, id: u32) -> Option<u32> {
    if id != END_MISSION || h.rd8(VS_MODE) != 4 || crate::split::players() > 1 || crate::split::child().is_some() {
        return None;
    }
    let lang = h.rd32(this + 0x8c);
    let words = END_MISSION_WORDS.get((lang as usize).checked_sub(1)?)?;
    for (k, u) in words.encode_utf16().chain([0]).enumerate() {
        h.wr8(END_MISSION_BUF + 2 * k as u32, u as u8);
        h.wr8(END_MISSION_BUF + 2 * k as u32 + 1, (u >> 8) as u8);
    }
    Some(END_MISSION_BUF)
}

/// Strings already looked at.
static SEEN: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

/// Spanish words replaced (same length in UTF-16 units minus one).
const WORDS: [(&str, &str); 2] = [("Monojugador", "Un jugador"), ("MONOJUGADOR", "UN JUGADOR")];

/// `BioVS_UserData` (the game's settings, saved with the game).
const USER_DATA: u32 = 0x38f56c;
/// `BioVS_UserData::SetIconAlpha(char)`, `::SetShakeSensitivity(char)`.
pub const SET_ICON_ALPHA: u32 = 0x9cfc8;
pub const SET_SHAKE: u32 = 0x9cfe4;
pub const HOOKS: [u32; 4] = [SET_ICON_ALPHA, SET_SHAKE, GET_GAME, GET_HOWTO_INFO];

/// At the entry of a HOOKS function: does its job the port's way. Returns
/// true when the game's own function must be skipped.
pub fn on_enter(h: &Host, addr: u32, this: u32, id: u32) -> bool {
    match addr {
        GET_GAME | GET_HOWTO_INFO => {
            let lang = h.rd32(this + 0x8c);
            let text = if addr == GET_GAME {
                h.rd32(this + 8).wrapping_add(h.rd32(h.rd32(this + 4) + id * 48 + lang * 4))
            } else {
                let e = h.rd32(this + 0x58) + id * 48;
                if h.rd32(e + lang * 4 + 0x18) == 0 {
                    return false;
                }
                h.rd32(this + 0x5c).wrapping_add(h.rd32(e + lang * 4))
            };
            let mut seen = SEEN.lock().unwrap();
            if seen.get_or_insert_with(HashSet::new).insert(text) {
                fix_text(h, text);
            }
            return false;
        }
        SET_ICON_ALPHA => h.wr8(this + 6, 0),
        SET_SHAKE => h.wr8(this + 7, 0),
        _ => return false,
    }
    true
}

/// Replaces WORDS in the UTF-16 string at `p` (ends with a 0), keeping its
/// length: the rest of the line moves left one unit and a space goes before
/// the line break (or the end).
fn fix_text(h: &Host, p: u32) {
    let rd = |i: u32| u16::from_le_bytes([h.rd8(p + 2 * i), h.rd8(p + 2 * i + 1)]);
    let wr = |i: u32, v: u16| {
        h.wr8(p + 2 * i, v as u8);
        h.wr8(p + 2 * i + 1, (v >> 8) as u8);
    };
    let mut s: Vec<u16> = Vec::new();
    while s.len() < 4096 {
        let u = rd(s.len() as u32);
        if u == 0 {
            break;
        }
        s.push(u);
    }
    let changed = replace_words(&mut s);
    if changed {
        for (i, &u) in s.iter().enumerate() {
            wr(i as u32, u);
        }
    }
}

/// WORDS replaced in `s`, same length: the rest of each changed line moves
/// left and a space goes before its line break (or the end).
fn replace_words(s: &mut Vec<u16>) -> bool {
    let mut changed = false;
    for (from, to) in WORDS {
        let (from, to): (Vec<u16>, Vec<u16>) = (from.encode_utf16().collect(), to.encode_utf16().collect());
        while let Some(i) = s.windows(from.len()).position(|w| w == from) {
            let end = s[i..].iter().position(|&u| u == 0x0a).map_or(s.len(), |k| i + k);
            let mut line: Vec<u16> = to.clone();
            line.extend_from_slice(&s[i + from.len()..end]);
            line.push(u16::from(b' '));
            s.splice(i..end, line);
            changed = true;
        }
    }
    changed
}

/// Once per drawn frame.
pub fn each_frame(h: &Host) {
    h.wr8(USER_DATA + 6, 0);
    h.wr8(USER_DATA + 7, 0);
}

#[cfg(test)]
mod tests {
    use super::END_MISSION_WORDS;

    #[test]
    fn end_mission_words_fit_their_place() {
        crate::lang::tests::check(&END_MISSION_WORDS.map(|w| &*Box::leak(w.replace('\n', " ").into_boxed_str())));
        // (Two lines, as the game's; under the 0x100 bytes kept for them.)
        for w in END_MISSION_WORDS {
            assert_eq!(w.matches('\n').count(), 1, "{w}");
            assert!(w.encode_utf16().count() < 0x7f, "{w}");
        }
    }

    fn fixed(s: &str) -> String {
        let mut v: Vec<u16> = s.encode_utf16().collect();
        super::replace_words(&mut v);
        String::from_utf16(&v).unwrap()
    }

    #[test]
    fn spanish_single_player() {
        // The touchHLE v15 / v16 results, same length as before.
        assert_eq!(fixed("Monojugador"), "Un jugador ");
        assert_eq!(fixed("MONOJUGADOR"), "UN JUGADOR ");
        assert_eq!(fixed("El modo Monojugador te permite
jugar"), "El modo Un jugador te permite 
jugar");
        assert_eq!(fixed("en Monojugador te ayudará
"), "en Un jugador te ayudará 
");
        assert_eq!(fixed("Partida local"), "Partida local");
    }
}
