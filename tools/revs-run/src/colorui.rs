//! The port's colour menus (the colours themselves: recolor.rs).
//!
//! - Lobby: a colour ball on the top right corner of each player's portrait;
//!   LB / RB (Q / E) change the colour of the portrait the selection box is on.
//! - Character select: a selector "Color" (selector.rs) left of the OK, and
//!   the page number (drawn here, "1 / 3": the game's sat on the OK). Click its
//!   arrows, or turn the wheel over it; or move the selection box onto it, then
//!   LB / RB (Q / E) change the colour (A: the next).
//!   The picture itself shows the colour too (textures.rs `show_art`).
//! - Character select, right of the OK: "Laser Sight" (laser.rs), the same way. Only for your own player (COM players have no
//!   laser sight).
//!
//! The selector changes the colour of the player whose lobby portrait was pressed
//! last (pressing a portrait opens character select for that player, a COM
//! one too), else yours. The Match screen in one window (Training's setup) is
//! the same. The screens are told apart by their own layout
//! parts: the lobby has the portraits `BtnChara1P`..`4P` (the character by
//! the portrait's picture on the sheet, 42 points per character), character
//! select has `ImgChara` (158 points per character) and `BtnPrev` / `BtnNext`.

use crate::gfx::Ui;
use crate::lang::{pick, Word};
use crate::lyt::{self, Btn, Kind};
use crate::recolor;
use crate::selector::{self, By, Icon, Selector};
use crate::Host;
use std::sync::Mutex;

/// The colour's selector (its value line), landscape points.
pub const BAR: [f32; 4] = [8.0, 265.0, 142.0, selector::H];
/// Its name in the D-pad focus list (input.rs).
pub const BAR_NAME: &str = "PortColor";
/// The laser sight's, on the other side of the OK.
pub const LASER_BAR: [f32; 4] = [330.0, 265.0, 142.0, selector::H];
/// The page number ("1 / 3"), beside the name and over the right arrow: above
/// the OK there is no room between it and the ammo numbers (the game's counter
/// sat on the OK: lyt.rs hides it).
const PAGE_BOX: [f32; 4] = [403.0, 51.5, 76.0, 19.0];
pub const LASER_BAR_NAME: &str = "PortLaser";
/// Width of one character's picture on the lobby portraits' sheet and on the
/// character select sheet (Chris, Jill, Wesker in a row).
const PORTRAIT_W: u32 = 42;
const PORTRAIT_H: u32 = 28;
const ART_W: u32 = 158;
/// Their names on the screen. (Chinese: the game's font lacks the letters of
/// "colour" and of "laser" as the simplified script writes it.)
const COLOUR_WORD: Word = ["Color", "Couleur", "Color", "换色", "換色"];
const LASER_WORD: Word = ["Laser Sight", "Laser", "L\u{e1}ser", "雷射", "雷射"];
/// The colours' names on the screen, the characters' and the laser's; the first
/// is the name in tools/colors.json, laser.rs and the port's files.
const COLOUR_NAMES: [Word; 12] = [
    ["Blue", "Bleu", "Azul", "蓝色", "藍色"],
    ["Red", "Rouge", "Rojo", "红色", "紅色"],
    ["Yellow", "Jaune", "Amarillo", "黄色", "黃色"],
    ["Brown", "Marron", "Marr\u{f3}n", "棕色", "棕色"],
    ["Orange", "Orange", "Naranja", "橙色", "橙色"],
    ["Green", "Vert", "Verde", "绿色", "綠色"],
    ["Gray", "Gris", "Gris", "灰色", "灰色"],
    ["Purple", "Violet", "Morado", "紫色", "紫色"],
    ["Teal", "Turquoise", "Turquesa", "青色", "青色"],
    ["Black", "Noir", "Negro", "黑色", "黑色"],
    ["Pink", "Rose", "Rosa", "粉色", "粉色"],
    ["White", "Blanc", "Blanco", "白色", "白色"],
];

/// A colour's name in the game's language (English if the sheet in use lacks
/// the letters the port adds: zhfont.rs).
fn colour_name(name: &str) -> &str {
    match COLOUR_NAMES.iter().find(|w| w[0] == name) {
        Some(w) if !crate::lang::chinese() || crate::zhfont::extra_drawn() => pick(w),
        _ => name,
    }
}
/// The page number's frame, the game's menu green, and its bright edge.
const TEAL: [f32; 3] = [0.33, 0.78, 0.68];
const TEAL_HI: [f32; 3] = [0.66, 0.97, 0.88];
/// Lobby ball radius (points).
const BALL_R: f32 = 5.5;

/// A colour ball: a dark outline, a teal rim like the game's frames, and the
/// colour with a soft light from the top left (dark at the foot, a highlight).
pub fn ball(c: (f32, f32), r: f32, rgb: [f32; 3]) -> Vec<Ui> {
    let k = |f: f32, a: f32| [rgb[0] * f, rgb[1] * f, rgb[2] * f, a];
    let lift = |f: f32| [rgb[0] + (1.0 - rgb[0]) * f, rgb[1] + (1.0 - rgb[1]) * f, rgb[2] + (1.0 - rgb[2]) * f, 1.0];
    let at = |dx: f32, dy: f32| (c.0 + dx * r, c.1 + dy * r);
    vec![
        Ui::Circle(c, r + 1.3, [0.02, 0.07, 0.07, 0.9]),
        Ui::Circle(c, r + 0.5, [TEAL_HI[0], TEAL_HI[1], TEAL_HI[2], 1.0]),
        Ui::Circle(c, r - 0.4, [TEAL[0] * 0.5, TEAL[1] * 0.5, TEAL[2] * 0.5, 1.0]),
        Ui::Circle(c, r - 0.9, k(0.45, 1.0)),
        Ui::Circle(at(-0.08, -0.1), r * 0.78, k(0.8, 1.0)),
        Ui::Circle(at(-0.15, -0.2), r * 0.55, k(1.0, 1.0)),
        Ui::Circle(at(-0.25, -0.32), r * 0.3, lift(0.45)),
        Ui::Circle(at(-0.3, -0.38), r * 0.13, [1.0, 1.0, 1.0, 0.8]),
    ]
}

/// The player (0..7) of a portrait button `BtnChara1P`..`8P`.
pub fn portrait_slot(name: &str) -> Option<usize> {
    let n = name.strip_prefix("BtnChara")?.strip_suffix('P')?.parse::<usize>().ok()?;
    (1..=8).contains(&n).then(|| n - 1)
}

/// The lobby or the setup is up: LB / RB on a portrait change its player's
/// colour.
pub fn in_lobby() -> bool {
    matches!(STATE.lock().unwrap().screen, Screen::Lobby | Screen::Setup)
}

/// Lobby: the next (+1) or previous (-1) colour for player `slot`'s character.
pub fn lobby_step(slot: usize, d: i32) {
    if !in_lobby() {
        return;
    }
    let Some(ch) = recolor::lobby_char(slot) else { return };
    change(slot, ch, d);
}

/// The next colour (`recolor::next_colour`; none: no change, no sound).
fn change(slot: usize, ch: usize, d: i32) {
    let to = recolor::next_colour(slot, ch, d);
    if to != recolor::colour_of(slot, ch) {
        recolor::pick(slot, ch, to);
        crate::matchscr::change_sound();
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Other,
    Lobby,
    /// The Match screen in one window (Training's setup).
    Setup,
    Select,
}

struct State {
    screen: Screen,
    /// The player character select is for (0..7).
    edit: Option<usize>,
    /// Character select: the character on the page.
    sel_ch: Option<usize>,
    /// Lobby: each player's portrait, and character.
    portraits: [Option<[f32; 4]>; 4],
    chars: [Option<usize>; 4],
    /// Character select: the laser bar is shown.
    laser: bool,
}

static STATE: Mutex<State> = Mutex::new(State { screen: Screen::Other, edit: None, sel_ch: None, portraits: [None; 4], chars: [None; 4], laser: false });

/// The lobby's portraits and characters, if this is a lobby. In a Local
/// Match lobby only your own portrait is a live button; the others' are
/// hidden buttons whose pictures the game still draws (dimmed).
fn lobby(btns: &[Btn]) -> Option<([Option<[f32; 4]>; 4], [Option<usize>; 4])> {
    let portrait = |b: &Btn| b.name.starts_with("BtnChara") && b.name.ends_with('P');
    // Once everyone is ready, your own portrait is hidden too.
    let hidden = lyt::hidden_buttons();
    if !btns.iter().chain(hidden.iter()).any(portrait) {
        return None;
    }
    let mut rects = [None; 4];
    let mut chars = [None; 4];
    for (i, b) in btns.iter().chain(hidden.iter().filter(|b| portrait(b))).filter_map(|b| Some((b.name.strip_prefix("BtnChara")?.strip_suffix('P')?.parse::<usize>().ok()?, b))) {
        // (The Match screen's COM rows have no pictures: the game's hidden
        // button of the same name does.)
        if (1..=4).contains(&i) && chars[i - 1].is_none() {
            // The portrait among the button's pictures (frames, marks...):
            // the ball goes on its corner (the button is taller).
            let pic = b.pics.iter().find(|(p, _)| p[2] == PORTRAIT_W && p[3] == PORTRAIT_H && p[0] % PORTRAIT_W == 0);
            rects[i - 1] = Some(pic.map_or(b.rect, |p| p.1));
            chars[i - 1] = pic.map(|(p, _)| (p[0] / PORTRAIT_W) as usize).filter(|&c| c < recolor::characters());
        }
    }
    // An empty place (players still joining) keeps its hidden portrait
    // button and its "P2" label, but has no signal icon (`ImgIconAntn2P`):
    // every player, COM ones too, has one.
    let imgs = lyt::images();
    for i in 0..4 {
        if !imgs.iter().any(|m| m.name == format!("ImgIconAntn{}P", i + 1)) {
            rects[i] = None;
            chars[i] = None;
        }
    }
    rects.iter().any(Option::is_some).then_some((rects, chars))
}

/// The character on the character select page, if this is that screen.
fn select(btns: &[Btn]) -> Option<usize> {
    let has = |n: &str| btns.iter().any(|b| b.name == n);
    if !has("BtnPrev") || !has("BtnNext") {
        return None;
    }
    let src = lyt::image("ImgChara")?;
    (src[2] == ART_W && src[0] % ART_W == 0).then(|| (src[0] / ART_W) as usize).filter(|&c| c < recolor::characters())
}

fn contains(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

/// Once per pass on the menus (input.rs; `menu` false during a match): works
/// out the screen and returns what to draw.
pub fn frame(h: &Host, btns: &[Btn], menu: bool) -> Vec<Ui> {
    let mut s = STATE.lock().unwrap();
    let mut ui = Vec::new();
    if !menu {
        s.screen = Screen::Other;
        s.edit = None;
        // SAFETY: called on the game's thread, whose GL context is current.
        unsafe { crate::textures::show_art(None) };
        return ui;
    }
    // Pressable: your own portrait, and COM ones on the host (live buttons).
    let live = || [1, 2, 3, 4].map(|i| btns.iter().find(|b| b.name == format!("BtnChara{i}P") && b.enabled).map(|b| b.rect));
    if crate::rows8::training_setup(h) && live().iter().any(Option::is_some) {
        s.screen = Screen::Setup;
        s.portraits = live();
        s.laser = false;
        // SAFETY: called on the game's thread, whose GL context is current.
        unsafe { crate::textures::show_art(None) };
    } else if let Some((rects, chars)) = lobby(btns) {
        s.screen = Screen::Lobby;
        s.portraits = live();
        recolor::set_lobby(chars);
        s.chars = chars;
        // (The Match screen draws its own, in its rows.)
        for (slot, (r, ch)) in rects.iter().zip(chars).enumerate().filter(|_| !crate::matchscr::lobby()) {
            let (Some(r), Some(ch)) = (r, ch) else { continue };
            let c = recolor::swatch(recolor::colour_of(slot, ch));
            ui.extend(ball((r[0] + r[2] - 2.0, r[1] + 2.0), BALL_R, c));
        }
    } else if crate::results::shown() {
        // (Its rows have their own.)
        s.screen = Screen::Other;
        s.laser = false;
        // SAFETY: called on the game's thread, whose GL context is current.
        unsafe { crate::textures::show_art(None) };
    } else if let Some(balls) = icon_balls(h, s.chars) {
        s.screen = Screen::Other;
        ui.extend(balls);
    } else if let Some(ch) = select(btns) {
        s.screen = Screen::Select;
        s.sel_ch = Some(ch);
        let slot = s.edit.unwrap_or_else(recolor::local_player);
        let colour = recolor::colour_of(slot, ch);
        // The character's picture in that colour.
        // SAFETY: called on the game's thread, whose GL context is current.
        unsafe { crate::textures::show_art(Some((ch, colour))) };
        let name = colour_name(&recolor::names()[colour]);
        // (Both go round: no ends.)
        let look = |at, id, name, value, icon| selector::ui(&Selector { at, id, name: Some(name), value, icon, left: true, right: true, live: true });
        ui.extend(look(BAR, BAR_NAME, pick(&COLOUR_WORD), name, Icon::Ball(recolor::swatch(colour))));
        page_number(&mut ui, ch);
        if s.edit.is_none_or(|e| e == recolor::local_player()) {
            let (name, rgb) = crate::laser::COLOURS[crate::laser::choice()];
            ui.extend(look(LASER_BAR, LASER_BAR_NAME, pick(&LASER_WORD), colour_name(name), Icon::Laser(rgb)));
            s.laser = true;
        } else {
            s.laser = false;
        }
    } else {
        s.screen = Screen::Other;
        s.laser = false;
        // SAFETY: as above.
        unsafe { crate::textures::show_art(None) };
    }
    ui
}

/// The two selectors as they look, for a picture of them (howto.rs): name,
/// value, icon.
pub fn sample() -> [(&'static str, String, Icon); 2] {
    let (laser, rgb) = crate::laser::COLOURS[0];
    [(pick(&COLOUR_WORD), colour_name(&recolor::names()[0]).to_string(), Icon::Ball(recolor::swatch(0))), (pick(&LASER_WORD), colour_name(laser).to_string(), Icon::Laser(rgb))]
}

/// Character select's page number: the character's place (the pages go in
/// the same order).
fn page_number(ui: &mut Vec<Ui>, ch: usize) {
    ui.extend(selector::counter(PAGE_BOX, &format!("{} / {}", ch + 1, recolor::characters()), 18.0));
}

/// Character portraits in rows (`ImgIconChara1`..`5`, 40 x 26, the
/// character by the picture, 40 points each): a ball on each. (The results of
/// the Match screen's matches have their own: results.rs.)
/// - Pages with P pictures: each row's "P1".."P4"
///   picture (`ImgP<row>`, 23 x 20, at x 213 + 23 per player on the sheet)
///   tells whose row it is: that player's colour.
/// - Pages without P pictures (the names are text): the
///   lobby's players (`lobby`: each one's character, kept from the lobby) in order (all, or all but you), where the portrait is
///   that player's character.
/// - Records (Coin Shoot's stage pages, 1st to 5th; every portrait matches
///   the records table): the colour noted when the record was set (records.rs).
fn icon_balls(h: &Host, lobby: [Option<usize>; 4]) -> Option<Vec<Ui>> {
    let imgs = lyt::images();
    let row = |name: &str, prefix: &str| name.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=5).contains(n));
    // (As opaque as the page: a ball before its row fades in shows nothing.)
    let alpha = imgs.iter().filter(|i| row(&i.name, "ImgIconChara").is_some()).map(|i| i.alpha).fold(1.0, f32::min);
    let mut icons: Vec<(usize, usize, [f32; 4])> = imgs
        .iter()
        .filter_map(|i| {
            let ch = (i.src[2] == ICON_W && i.src[3] == ICON_H).then(|| (i.src[0] / ICON_W) as usize).filter(|&c| c < recolor::characters())?;
            Some((row(&i.name, "ImgIconChara")?, ch, i.rect))
        })
        .collect();
    // (A layout can be drawn more than once a frame: the last place counts.)
    icons.reverse();
    icons.sort_by_key(|e| e.0);
    icons.dedup_by_key(|e| e.0);
    if icons.is_empty() {
        return None;
    }
    let mut players = [None; 6];
    for i in &imgs {
        if let Some(r) = row(&i.name, "ImgP") {
            if i.src[1] == P_Y && i.src[2] == P_W && i.src[0] >= P_X && (i.src[0] - P_X) % P_W == 0 && (i.src[0] - P_X) / P_W < 4 {
                players[r] = Some(((i.src[0] - P_X) / P_W) as usize);
            }
        }
    }
    // P pictures count only with one per row (another page's layout can
    // leave one drawn).
    let rows: Vec<usize> = icons.iter().map(|e| e.0).collect();
    let pictured = rows.iter().all(|&r| players[r].is_some()) && players.iter().filter(|p| p.is_some()).count() == rows.len();
    let records = crate::records::rows(h);
    let is_record = |r: usize, ch: usize| records.get(r - 1).copied().flatten().filter(|&(c, _)| c == ch);
    let record_page = !pictured && !records.is_empty() && icons.iter().all(|&(r, ch, _)| is_record(r, ch).is_some());
    if !pictured && !record_page {
        // No P pictures (Player Kills...: the names are text): the rows are
        // the lobby's players in order, everyone or everyone but you. A row
        // only counts if its portrait is that player's character.
        let all: Vec<usize> = (0..4).filter(|&i| lobby[i].is_some()).collect();
        let others: Vec<usize> = all.iter().copied().filter(|&i| i != recolor::local_player()).collect();
        let order = if rows.len() == others.len() { others } else if rows.len() == all.len() { all } else { Vec::new() };
        players = [None; 6];
        for (&r, &slot) in rows.iter().zip(&order) {
            players[r] = Some(slot);
        }
        for &(r, ch, _) in &icons {
            if players[r].is_some_and(|slot| lobby[slot] != Some(ch)) {
                players[r] = None;
            }
        }
    }
    // 2-3 players: the rows of players not in the match are hidden (rows8.rs).
    for p in players.iter_mut() {
        if p.is_some_and(|slot| slot as u32 >= crate::eight::players()) {
            *p = None;
        }
    }
    let mut ui = Vec::new();
    for (r, ch, rect) in icons {
        let colour = if record_page { is_record(r, ch).map(|(_, colour)| colour) } else { players[r].map(|slot| recolor::colour_of(slot, ch)) };
        if let Some(colour) = colour {
            ui.extend(ball((rect[0] + rect[2] - 2.0, rect[1] + 2.0), BALL_R, recolor::swatch(colour)));
        }
    }
    Some(ui.into_iter().map(|u| u.faded(alpha)).collect())
}

/// A portrait in the result and record rows, and the "P1".."P4" pictures
/// (sheet x of P1, their y and width).
const ICON_W: u32 = 40;
const ICON_H: u32 = 26;
const P_X: u32 = 213;
const P_Y: u32 = 50;
const P_W: u32 = 23;

/// The port's own buttons on this screen, for the D-pad focus.
pub fn buttons() -> Vec<Btn> {
    let s = STATE.lock().unwrap();
    if s.screen != Screen::Select {
        return Vec::new();
    }
    let btn = |name: &str, rect| Btn { name: name.to_string(), root: "port".to_string(), kind: Kind::Button, enabled: true, rect, pics: Vec::new() };
    let mut v = vec![btn(BAR_NAME, BAR)];
    if s.laser {
        v.push(btn(LASER_BAR_NAME, LASER_BAR));
    }
    v
}

/// The selector at `at`, for the wheel.
pub fn value_at(at: (f32, f32)) -> Option<&'static str> {
    let s = STATE.lock().unwrap();
    if s.screen != Screen::Select {
        None
    } else if contains(BAR, at) {
        Some(BAR_NAME)
    } else {
        Some(LASER_BAR_NAME).filter(|_| s.laser && contains(LASER_BAR, at))
    }
}

/// Where the selection box goes from `from` on character select: the page
/// arrows, and under them the selectors with OK between them. None: by the
/// places on the screen; `Some(None)`: nowhere.
pub fn step_box<'a>(list: &[&'a Btn], from: &Btn, dir: (i32, i32)) -> Option<Option<&'a Btn>> {
    let to = neighbour(&from.name, dir).filter(|_| STATE.lock().unwrap().screen == Screen::Select)?;
    if to.is_empty() {
        return Some(None);
    }
    list.iter().copied().find(|b| b.name == to).map(Some)
}

fn neighbour(from: &str, dir: (i32, i32)) -> Option<&'static str> {
    Some(match (from, dir) {
        ("BtnOK", (-1, 0)) => BAR_NAME,
        ("BtnOK", (1, 0)) => LASER_BAR_NAME,
        (BAR_NAME, (1, 0)) | (LASER_BAR_NAME, (-1, 0)) => "BtnOK",
        (BAR_NAME, (0, -1)) | ("BtnNext", (-1, 0)) => "BtnPrev",
        (LASER_BAR_NAME, (0, -1)) | ("BtnPrev", (1, 0)) => "BtnNext",
        ("BtnPrev", (0, 1)) => BAR_NAME,
        ("BtnNext", (0, 1)) => LASER_BAR_NAME,
        (BAR_NAME | LASER_BAR_NAME, _) => "",
        _ => return None,
    })
}

/// One of the port's bars (by its focus name).
pub fn is_bar(name: &str) -> bool {
    name == BAR_NAME || name == LASER_BAR_NAME
}

/// One step of one of the port's bars (by its focus name).
pub fn step_bar(name: &str, d: i32) {
    match name {
        BAR_NAME => step(d),
        LASER_BAR_NAME => crate::laser::step(d),
        _ => {}
    }
}

/// The colour bar: the next (+1) or previous (-1) colour.
pub fn step(d: i32) {
    let (slot, ch) = {
        let s = STATE.lock().unwrap();
        let Some(ch) = s.sel_ch.filter(|_| s.screen == Screen::Select) else { return };
        (s.edit.unwrap_or_else(recolor::local_player), ch)
    };
    change(slot, ch, d);
}

/// Character select will be for player `slot` (0..7) of the Match screen: you,
/// or for player 1 a COM (the colour bar is theirs; no laser bar). None: a
/// press elsewhere there, so yours.
pub fn set_edit(slot: Option<usize>) {
    STATE.lock().unwrap().edit = slot;
}

/// A finger or click going down at `at` (landscape points), before the game
/// sees it. True: it is the port's (the game must not get it). `selectors`: it
/// may press those (touch.rs).
pub fn press(at: (f32, f32), selectors: bool) -> bool {
    let screen = {
        let mut s = STATE.lock().unwrap();
        if matches!(s.screen, Screen::Lobby | Screen::Setup) {
            // A portrait: character select will be for this player. (The
            // nearest one: Training's 8 rows are closer than their buttons
            // are tall.)
            let mid = |r: [f32; 4]| (r[1] + r[3] / 2.0 - at.1).abs();
            let hit = (0..4).filter_map(|i| Some((i, s.portraits[i].filter(|&r| contains(r, at))?))).min_by(|a, b| mid(a.1).total_cmp(&mid(b.1)));
            if let Some((i, _)) = hit {
                s.edit = Some(i);
            }
        }
        s.screen
    };
    let Some(name) = value_at(at).filter(|_| selectors && screen == Screen::Select) else { return false };
    let part = selector::hit(if name == BAR_NAME { BAR } else { LASER_BAR }, at).unwrap_or(0);
    if part != 0 {
        selector::light(name, part, By::Mouse);
    }
    // (The value itself, A too: the next one.)
    step_bar(name, if part == 0 { 1 } else { part });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        [COLOUR_WORD, LASER_WORD].iter().for_each(crate::lang::tests::check);
        COLOUR_NAMES.iter().for_each(crate::lang::tests::check);
        // Every colour there is has one.
        let all = recolor::names().iter().map(String::as_str).chain(crate::laser::COLOURS.iter().map(|c| c.0));
        all.for_each(|n| assert!(COLOUR_NAMES.iter().any(|w| w[0] == n), "{n}"));
    }

    #[test]
    fn the_box_on_character_select() {
        let btn = |name: &str| Btn { name: name.into(), root: String::new(), kind: Kind::Button, enabled: true, rect: [0.0; 4], pics: Vec::new() };
        assert_eq!(neighbour("BtnOK", (-1, 0)), Some(BAR_NAME));
        assert_eq!(neighbour(BAR_NAME, (1, 0)), Some("BtnOK"));
        assert_eq!(neighbour(BAR_NAME, (0, -1)), Some("BtnPrev"));
        assert_eq!(neighbour("BtnNext", (0, 1)), Some(LASER_BAR_NAME));
        // The left end: it stays there.
        assert_eq!(neighbour(BAR_NAME, (-1, 0)), Some(""));
        assert_eq!(neighbour("BtnOK", (0, -1)), None);
        STATE.lock().unwrap().screen = Screen::Select;
        let all = ["BtnOK", BAR_NAME, "BtnPrev", "BtnNext"].map(btn);
        let list: Vec<&Btn> = all.iter().collect();
        assert_eq!(step_box(&list, &all[0], (-1, 0)).flatten().map(|b| b.name.as_str()), Some(BAR_NAME));
        assert!(matches!(step_box(&list, &all[1], (0, 1)), Some(None)));
        // A COM has no laser selector: by the places.
        assert!(step_box(&list, &all[0], (1, 0)).is_none());
        STATE.lock().unwrap().screen = Screen::Other;
    }
}
