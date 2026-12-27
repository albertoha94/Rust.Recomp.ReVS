//! The game's own on-screen buttons, read live from its layout objects (the
//! LYT_ classes), for controller focus and the Backtrack back button.
//!
//! Every screen is a tree of layout parts (LYT_CmpProduct). The root of each
//! tree goes through `LYT_CmpProduct::Draw` (0x3456c) every frame; children
//! are drawn inside it. The run loop marks that function so `on_draw` runs
//! just before each root is drawn: it walks the tree and
//! - lists the buttons that are on screen (visible with all their parents)
//!   with their landscape rectangle, name and enabled flag;
//! - hides the pictures of every `BtnBack` (the ↺ back button): the button
//!   itself stays where it is and still works, so the controller's B presses
//!   it, but it is not drawn (touchHLE v17 did this in the texture);
//! - split-screen: hides player 1's kick buttons (`BtnBng2P`..) in the lobby
//!   (`split::removed`).
//!
//! A part (layout notes from touchHLE v14 and the setters here):
//!   +0x08 its layout node; node +0x30 = name (C string)
//!   +0x0c children array, +0x18 child count
//!   +0x3c x, y, w, h on screen (landscape points, i32)
//!   +0x50 enabled, +0x51 visible (`Set_State` 0x35ad0 writes both)
//! Button classes are told apart by vtable slot 12, their own `doMsgProc`
//! (Button 0x42b4c, PushButton 0x59f64, ActionButton 0x470bc, and
//! SliderButton 0x45f14: the slide-to-confirm bar `SlBtnYes`).

use crate::Host;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

/// `LYT_CmpProduct::Draw`.
pub const DRAW: u32 = 0x3456c;

/// Menu screens changed by the port (touchHLE patches v11-v14 rebuilt).
/// Their per-frame update or render gets (this, context); the screen's
/// layouts are the array at `[context + 0x7c]` (Bio4_ResourceMgr::Get_Layout).
/// The hook only notes the root; `on_draw` changes it.
/// `BioVS_Hdl_Ttl_TMenu` update: the title menu (BtnMovie: the video button).
pub const TMENU_UPDATE: u32 = 0x90fcc;
/// `BioVS_Hdl_OptTop` update: Options (BtnSel3 "Get More", BtnSel4 "Language").
pub const OPT_UPDATE: u32 = 0x1cebd0;
/// `Bio4_CTTask_ControllerSettingB::Render`: Controls > Other Settings
/// (layout 1; "Icon Layout" has the only Dec / Inc arrows there).
pub const CTRLB_RENDER: u32 = 0x10b50;
pub const SCREEN_HOOKS: [u32; 3] = [TMENU_UPDATE, OPT_UPDATE, CTRLB_RENDER];

/// Roots of the title menu, Options and Other Settings while they run.
static SCREENS: Mutex<[u32; 3]> = Mutex::new([0; 3]);

/// Presented frame of Options' last update.
static OPTIONS_AT: AtomicU64 = AtomicU64::new(u64::MAX);

/// `root` is Options' layout, and Options runs. (The next screen's layout can
/// be at the address of the one just gone.)
pub fn is_options(root: u32) -> bool {
    let now = || crate::host().gfx.as_ref().map_or(0, |g| g.frames);
    root != 0 && root == SCREENS.lock().unwrap()[1] && now().wrapping_sub(OPTIONS_AT.load(Ordering::Relaxed)) <= 2
}

/// Options was on screen in the last complete frame.
pub fn options_up() -> bool {
    button_at("BtnSel4").iter().any(|b| is_options(b.0))
}

/// Called at the entry of a SCREEN_HOOKS function with its context (r1).
pub fn on_update(h: &Host, addr: u32, ctx: u32) {
    let Some(i) = SCREEN_HOOKS.iter().position(|&a| a == addr) else { return };
    let layout = if addr == CTRLB_RENDER { 1 } else { 0 };
    if addr == OPT_UPDATE {
        OPTIONS_AT.store(h.gfx.as_ref().map_or(0, |g| g.frames), Ordering::Relaxed);
    }
    let p = h.rd32(ctx + 0x7c);
    SCREENS.lock().unwrap()[i] = if p == 0 { 0 } else { h.rd32(p + 4 * layout) };
}

/// Every part called `name` under `o`.
fn find_all(h: &Host, o: u32, name: &str, depth: u32, out: &mut Vec<u32>) {
    if o == 0 || depth > 16 {
        return;
    }
    if name_of(h, o) == name {
        out.push(o);
    }
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids != 0 && n < 256 {
        for i in 0..n {
            find_all(h, h.rd32(kids + 4 * i), name, depth + 1, out);
        }
    }
}

/// The part called `name` under `o` (depth first).
pub(crate) fn find(h: &Host, o: u32, name: &str, depth: u32) -> Option<u32> {
    if o == 0 || depth > 16 {
        return None;
    }
    if name_of(h, o) == name {
        return Some(o);
    }
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids == 0 || n >= 256 {
        return None;
    }
    (0..n).find_map(|i| find(h, h.rd32(kids + 4 * i), name, depth + 1))
}

/// Removes a part: not drawn, not active, and (for a button) its two touch
/// rectangles off screen, so no touch, click or controller press reaches it.
fn remove(h: &Host, o: u32) {
    h.wr8(o + 0x50, 0);
    h.wr8(o + 0x51, 0);
    if kind_of_vt(h, o).is_some() {
        h.wr32(o + 0xb0, OFFSCREEN);
        h.wr32(o + 0xc4, OFFSCREEN);
    }
}
const OFFSCREEN: u32 = 0x4000_0000;

/// Moves a part and everything in it down by `dy` points (y fields of the
/// layout, the screen rectangle and the drawn position).
fn shift(h: &Host, o: u32, dy: i32, depth: u32) {
    shift_by(h, o, 0, dy, depth);
}

/// The same, across too.
pub fn shift_by(h: &Host, o: u32, dx: i32, dy: i32, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    for (off, d) in [(0x34, dy), (0x40, dy), (0x5c, dy), (0x68, dy), (0x30, dx), (0x3c, dx), (0x58, dx), (0x64, dx)] {
        if d != 0 {
            h.wr32(o + off, (h.rd32(o + off) as i32 + d) as u32);
        }
    }
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids != 0 && n < 256 {
        for i in 0..n {
            shift_by(h, h.rd32(kids + 4 * i), dx, dy, depth + 1);
        }
    }
}

/// Character select: the page counter ("1 / 3": `InfoPageNow`, `MessSlash`,
/// `InfoPageMax`, a panel and the backing, y 262 to 284) sat on the OK (252
/// to 296, raised above the actions bar). It is hidden: colorui.rs draws the
/// page number between the colour and laser bars instead (the game's digits
/// are dark grey, unreadable off the OK's green).
fn page_counter(h: &Host, root: u32) {
    if find(h, root, "ImgChara", 0).is_none() {
        return;
    }
    let Some(now) = find(h, root, "InfoPageNow", 0) else { return };
    let y = h.rd32(now + 0x40) as i32;
    let (n, kids) = (h.rd32(root + 0x18), h.rd32(root + 0xc));
    if kids == 0 || n >= 256 {
        return;
    }
    // The counter's parts: around InfoPageNow's line (the backing starts 3
    // above it), between x 200 and 280. Not the OK.
    for o in (0..n).map(|i| h.rd32(kids + 4 * i)) {
        let r = rect_of(h, o);
        if kind_of_vt(h, o).is_none() && (y - 3..=y).contains(&(r[1] as i32)) && r[0] >= 200.0 && r[0] + r[2] <= 280.0 && r[3] <= 24.0 {
            h.wr8(o + 0x51, 0);
        }
    }
}

/// Coin Shoot's stage select (its records, `Sub_lytStgInfoCC`): the game's
/// OK (y 280 to 324) sat under the actions bar (y 298), and raised over it,
/// on the page number. From the first picture: OK at y 252, centred, as on
/// the Match screen's stage select; the number (y 262 to 284) hidden, and
/// drawn by matchscr.rs between the stage's name and the records, which make
/// room for it: the name up 10 (plate 37 to 65, under the title bar's 37),
/// the records up 3 (81 to 250, OK's box from 251). (User, 2026-12-20.)
const SELECT_OK_Y: i32 = 252;
const COIN_STAGE_NAME_UP: i32 = 10;
const COIN_STAGE_RECORDS_Y: i32 = -3;

fn coin_stage(h: &Host, root: u32) {
    if find(h, root, "ImgChara", 0).is_some() {
        return;
    }
    let (Some(records), Some(ok), Some(name)) = (find(h, root, "Sub_lytStgInfoCC", 0), find(h, root, "BtnOK", 0), find(h, root, "MessSel", 0)) else { return };
    let (n, kids) = (h.rd32(root + 0x18), h.rd32(root + 0xc));
    if kids == 0 || n >= 256 {
        return;
    }
    let kids: Vec<u32> = (0..n).map(|i| h.rd32(kids + 4 * i)).collect();
    // The page number's parts: on InfoPageNow's line (the backing starts 3
    // above it), between x 200 and 280; not the OK.
    if let Some(now) = find(h, root, "InfoPageNow", 0) {
        let y = h.rd32(now + 0x40) as i32;
        for &o in &kids {
            let r = rect_of(h, o);
            if kind_of_vt(h, o).is_none() && (y - 3..=y).contains(&(r[1] as i32)) && r[0] >= 200.0 && r[0] + r[2] <= 280.0 && r[3] <= 24.0 {
                h.wr8(o + 0x51, 0);
            }
        }
    }
    move_to_y(h, ok, SELECT_OK_Y);
    move_to_y(h, records, COIN_STAGE_RECORDS_Y);
    // The name and its plate (the part after it, 260 wide): 53 and 47 in
    // the game.
    move_to_y(h, name, 53 - COIN_STAGE_NAME_UP);
    if let Some(&plate) = kids.iter().position(|&k| k == name).and_then(|i| kids.get(i + 1)) {
        if rect_of(h, plate)[2] == 260.0 {
            move_to_y(h, plate, 47 - COIN_STAGE_NAME_UP);
        }
    }
}

/// Stage and character select (the Match screen's and Coin Shoot's): the
/// game's OK (y 280 to 324) is under the actions bar (y 298), which reaches
/// it in most languages and schemes. It sits above the bar from the page's
/// first picture, at y 252 (the bar's own fallback, `clear_bar`, moved it a
/// picture late, and only once the bar was long enough: a jump the user saw,
/// 2026-12-20). Not the results (no `MessSel`, OK stays: their bar is short).
fn select_ok(h: &Host, root: u32) {
    let char_page = find(h, root, "ImgChara", 0).is_some();
    let stage_page = find(h, root, "MessSel", 0).is_some() && find(h, root, "InfoPageNow", 0).is_some() && find(h, root, "BtnPrev", 0).is_some();
    if !(char_page || stage_page) || find(h, root, "Sub_lytStgInfoCC", 0).is_some() {
        return;
    }
    if let Some(ok) = find(h, root, "BtnOK", 0).filter(|&o| (h.rd32(o + 0x40) as i32) > SELECT_OK_Y) {
        move_to_y(h, ok, SELECT_OK_Y);
    }
}

/// Where the help button goes (its top, points): under the black title bar.
const HELP_Y: i32 = 40;
/// Where the first scoreboard row goes (its layout's top, points; the row
/// starts 4 below it): just under the header's message plate (notice.rs,
/// y 4 to 19), so the message never covers P1. The game puts it at 0.
const SCORE_Y: i32 = 17;
/// 8 players: row 4 drawn again as row n (5-8) by eight.rs; 0 when not.
static SCORE_ROW4_AS: AtomicU32 = AtomicU32::new(0);

/// Places the scoreboard's row-4 layout `root` as row `n` (1-based; eight.rs
/// draws it again for players 5-8), until it is placed back as row 4.
pub fn score_row(h: &Host, root: u32, n: i32) {
    SCORE_ROW4_AS.store(if n == 4 { 0 } else { n as u32 }, Ordering::Relaxed);
    move_to_y(h, root, SCORE_Y + 20 * (n - 1));
}

/// Moves a part (and its touch areas) so its top is at `y`.
pub fn move_to_y(h: &Host, o: u32, y: i32) {
    let dy = y - h.rd32(o + 0x40) as i32;
    if dy == 0 {
        return;
    }
    if kind_of_vt(h, o).is_some() {
        for off in [0xb4, 0xc8] {
            h.wr32(o + off, (h.rd32(o + off) as i32 + dy) as u32);
        }
    }
    shift(h, o, dy, 0);
}

/// The port's actions bar (actions.rs), x, y, w, h: buttons under it move up.
static KEEP_CLEAR: Mutex<Option<[f32; 4]>> = Mutex::new(None);

/// Sets the area the game's buttons must leave free (None: none).
pub fn keep_clear(r: Option<[f32; 4]>) {
    *KEEP_CLEAR.lock().unwrap() = r;
}

/// A button low on the screen and under the actions bar moves up above it
/// (with its pictures and touch areas). Done before every draw: the game may
/// put it back.
fn clear_bar(h: &Host, o: u32) {
    let Some(bar) = *KEEP_CLEAR.lock().unwrap() else { return };
    let r = rect_of(h, o);
    let over = r[0] < bar[0] + bar[2] && bar[0] < r[0] + r[2] && r[1] < bar[1] + bar[3] && bar[1] < r[1] + r[3];
    // Not a full-screen touch area: only buttons in the lower half.
    if !over || r[2] <= 0.0 || r[3] <= 0.0 || r[1] < 160.0 {
        return;
    }
    let dy = (bar[1] - 2.0 - (r[1] + r[3])).floor() as i32;
    for off in [0xb4, 0xc8] {
        h.wr32(o + off, (h.rd32(o + off) as i32 + dy) as u32);
    }
    shift(h, o, dy, 0);
}

/// The first part under `o` whose image is the sheet area `src` (x, y, w, h
/// at +0x98..+0xa4).
fn find_src(h: &Host, o: u32, src: [u32; 4], depth: u32) -> Option<u32> {
    if o == 0 || depth > 16 {
        return None;
    }
    if [0x98, 0x9c, 0xa0, 0xa4].map(|k| h.rd32(o + k)) == src {
        return Some(o);
    }
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids == 0 || n >= 256 {
        return None;
    }
    (0..n).find_map(|i| find_src(h, h.rd32(kids + 4 * i), src, depth + 1))
}

/// Title screen: the "(c) CAPCOM 2011" part shows the longer line the port
/// put on the sheet ("(c) CAPCOM 2011 . Recomp by albertoha94", textures.rs),
/// as wide as that line and centred. Part fields: x at +0x30 / +0x3c / +0x58
/// / +0x64, width at +0x44 / +0x6c, image area at +0x98..+0xa4.
fn title_credit(h: &Host, root: u32) {
    let line_w = crate::textures::title_line_w();
    if root == 0 || line_w == 0 || find(h, root, "ImgTitle", 0).is_none() {
        return;
    }
    let Some(o) = find_src(h, root, crate::textures::COPYRIGHT_SRC, 0) else { return };
    let (ax, ay) = crate::textures::TITLE_LINE_AT;
    for (k, v) in [(0x98, ax), (0x9c, ay), (0xa0, line_w)] {
        h.wr32(o + k, v);
    }
    let x = (480 - line_w.min(480)) / 2;
    for k in [0x30, 0x3c, 0x58, 0x64] {
        h.wr32(o + k, x);
    }
    for k in [0x44, 0x6c] {
        h.wr32(o + k, line_w);
    }
}

/// Title screen: "Tap" (`ImgTouch`, on another sheet) shows the port's "Press
/// any key" from the title sheet (textures.rs): it takes the copyright part's
/// sheet (+0x90), the picture's area, and its size, centred where "Tap" was.
/// The game still fades it in and out (alpha at +0x4c).
fn title_press(h: &Host, root: u32) {
    let Some((pw, ph)) = crate::textures::press_size() else { return };
    if root == 0 || find(h, root, "ImgTitle", 0).is_none() {
        return;
    }
    let Some(touch) = find(h, root, "ImgTouch", 0) else { return };
    crate::textures::press_language();
    let (ax, ay) = crate::textures::PRESS_AT;
    if [0x98, 0x9c].map(|k| h.rd32(touch + k)) == [ax, ay] {
        return;
    }
    let (lx, ly) = crate::textures::TITLE_LINE_AT;
    let line = find_src(h, root, crate::textures::COPYRIGHT_SRC, 0).or_else(|| {
        let w = crate::textures::title_line_w();
        find_src(h, root, [lx, ly, w, crate::textures::COPYRIGHT_SRC[3]], 0)
    });
    let Some(line) = line else { return };
    h.wr32(touch + 0x90, h.rd32(line + 0x90));
    for (k, v) in [(0x98, ax), (0x9c, ay), (0xa0, pw), (0xa4, ph)] {
        h.wr32(touch + k, v);
    }
    // The centre of "Tap" (x, y, w, h at +0x58..+0x64).
    let (x, y, w, hh) = (h.rd32(touch + 0x58), h.rd32(touch + 0x5c), h.rd32(touch + 0x44), h.rd32(touch + 0x48));
    let (nx, ny) = ((x + w / 2).saturating_sub(pw / 2), (y + hh / 2).saturating_sub(ph / 2));
    for k in [0x30, 0x3c, 0x58, 0x64] {
        h.wr32(touch + k, nx);
    }
    for k in [0x34, 0x40, 0x5c, 0x68] {
        h.wr32(touch + k, ny);
    }
    for (k, v) in [(0x44, pw), (0x6c, pw), (0x48, ph), (0x70, ph)] {
        h.wr32(touch + k, v);
    }
}

/// Auto-aim's page: the text's box (`Mess`, 240 points wide in a window of 360)
/// cut off both ends of its longest lines: wider, in the same place.
const MESS: [i32; 2] = [120, 240];
const MESS_WIDE: [u32; 2] = [80, 320];

fn wide_message(h: &Host, root: u32) {
    if root == 0 || find(h, root, "Swt", 0).is_none() {
        return;
    }
    let Some(o) = find(h, root, "Mess", 0) else { return };
    if [0x58, 0x44].map(|k| h.rd32(o + k) as i32) != MESS {
        return;
    }
    for k in [0x30, 0x3c, 0x58, 0x64] {
        h.wr32(o + k, MESS_WIDE[0]);
    }
    for k in [0x44, 0x6c] {
        h.wr32(o + k, MESS_WIDE[1]);
    }
}

/// The port's changes to the menu screens, made just before each draw:
/// - Auto-aim: its text's box wider (`wide_message`);
/// - title menu: the video button (and its animated overlay) removed;
/// - Options: "Get More" removed and "Language" moved up into its place;
/// - Other Settings: the "Icon Layout" arrows removed, so the on-screen
///   button layout the controller mapping uses stays as saved.
fn edit_screens(h: &Host, root: u32) {
    title_press(h, root);
    title_credit(h, root);
    if root == 0 {
        return;
    }
    // Help ("?"): top left, just under the screens' black title bar.
    if let Some(o) = find(h, root, "BtnHelp", 0) {
        move_to_y(h, o, HELP_Y);
    }
    // Online Match: greyed (not pressable; the port draws it dimmed).
    if let Some(o) = find(h, root, "BtnOnline", 0) {
        h.wr8(o + 0x50, 0);
        h.wr32(o + 0xb0, OFFSCREEN);
        h.wr32(o + 0xc4, OFFSCREEN);
    }
    // The match scoreboard (one layout per player, 20 points apart): down
    // a little, under the header's message.
    let name = name_of(h, root);
    if name == "MesWinAct" {
        MES_WIN.store(root, Ordering::Relaxed);
    }
    if name == "MesWinItm" {
        MES_WIN_ITEM.store(root, Ordering::Relaxed);
    }
    event_prompt(h, root);
    page_counter(h, root);
    wide_message(h, root);
    coin_stage(h, root);
    select_ok(h, root);
    if let Some(n) = name.strip_prefix("Sub_lytScore").and_then(|n| n.parse::<i32>().ok()) {
        if (1..=4).contains(&n) {
            let n = match SCORE_ROW4_AS.load(Ordering::Relaxed) {
                m if n == 4 && m != 0 => m as i32,
                _ => n,
            };
            move_to_y(h, root, SCORE_Y + 20 * (n - 1));
        }
    }
    let [title, opt, ctrlb] = *SCREENS.lock().unwrap();
    if root != 0 && root == ctrlb {
        let mut arrows = Vec::new();
        find_all(h, root, "Dec", 0, &mut arrows);
        find_all(h, root, "Inc", 0, &mut arrows);
        for o in arrows {
            remove(h, o);
        }
    }
    if root != 0 && root == title {
        for name in ["BtnMovie", "ImgAnimBtn"] {
            if let Some(o) = find(h, root, name, 0) {
                remove(h, o);
            }
        }
    }
    if root != 0 && root == opt {
        let (Some(get_more), Some(lang)) = (find(h, root, "BtnSel3", 0), find(h, root, "BtnSel4", 0)) else { return };
        remove(h, get_more);
        let dy = h.rd32(get_more + 0x68) as i32 - h.rd32(lang + 0x68) as i32;
        if dy != 0 {
            for off in [0xb4, 0xc8] {
                h.wr32(lang + off, (h.rd32(lang + off) as i32 + dy) as u32);
            }
            shift(h, lang, dy, 0);
        }
    }
}

fn kind_of_vt(h: &Host, o: u32) -> Option<Kind> {
    let vt = h.rd32(o);
    if vt == 0 || vt >= 0x40_0000 {
        return None;
    }
    let f = h.rd32(vt + 4 * MSGPROC_SLOT) & !1;
    MARKS.iter().find(|e| e.0 == f).map(|e| e.1)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Button,
    Action,
    Slider,
    /// A slider and a two-way switch of a settings page (setpages.rs).
    Level,
    Switch,
}

#[derive(Clone, Debug)]
pub struct Btn {
    pub name: String,
    /// The root layout it belongs to (e.g. "Sub_lytAC", the inventory).
    pub root: String,
    pub kind: Kind,
    pub enabled: bool,
    /// x, y, w, h in landscape game points.
    pub rect: [f32; 4],
    /// Its visible pictures: the area on the texture sheet (x, y, w, h; a
    /// lobby portrait tells the character by it) and where it is drawn
    /// (landscape points).
    pub pics: Vec<([u32; 4], [f32; 4])>,
}

impl Btn {
    pub fn centre(&self) -> (f32, f32) {
        (self.rect[0] + self.rect[2] / 2.0, self.rect[1] + self.rect[3] / 2.0)
    }
    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.rect[0] && p.1 >= self.rect[1] && p.0 < self.rect[0] + self.rect[2] && p.1 < self.rect[1] + self.rect[3]
    }
}

/// A visible picture part named Img*.
#[derive(Clone, Debug)]
pub struct Img {
    pub name: String,
    /// Its area on the texture sheet (x, y, w, h).
    pub src: [u32; 4],
    /// Where it is drawn (landscape points).
    pub rect: [f32; 4],
    /// How opaque it is, with the parts it is in (0-1).
    pub alpha: f32,
}

#[derive(Default)]
struct Lists {
    /// Presented frame the `current` list is being filled for.
    frame: u64,
    current: Vec<Btn>,
    /// The last complete frame's buttons.
    last: Vec<Btn>,
    /// Names of the visible root layouts drawn, this frame and the last one.
    current_roots: Vec<String>,
    last_roots: Vec<String>,
    /// Each button's layout (its address) and name, this frame and the last.
    current_button_roots: Vec<(u32, String)>,
    last_button_roots: Vec<(u32, String)>,
    /// Visible pictures named Img*, with their sheet area (this frame, last).
    current_imgs: Vec<Img>,
    last_imgs: Vec<Img>,
    /// Hidden buttons inside drawn layouts, with their (visible) pictures:
    /// the game draws those pictures anyway (another player's lobby
    /// portrait, dimmed). Not for the focus.
    current_hidden: Vec<Btn>,
    last_hidden: Vec<Btn>,
    /// Layouts walked this frame: one is drawn once per game step, so up to
    /// 3 times a presented frame at 60 fps and a varying number of times
    /// when frames take longer. Walked once, the lists hold each button once
    /// whatever the timing (a changing list sent the selection box back to
    /// the top button: input.rs `signature`).
    current_walked: Vec<u32>,
    /// Class of each vtable seen (None: not a button).
    kinds: HashMap<u32, Option<Kind>>,
}

static LISTS: Mutex<Option<Lists>> = Mutex::new(None);

/// Each button class's own `doMsgProc` (vtable slot 12 of every LYT part).
const MARKS: [(u32, Kind); 6] = [
    (0x42b4c, Kind::Button),
    (0x59f64, Kind::Button),
    (0x470bc, Kind::Action),
    (0x45f14, Kind::Slider),
    (0x44b9c, Kind::Level),
    (0x44728, Kind::Switch),
];
const MSGPROC_SLOT: u32 = 12;

pub(crate) fn name_of(h: &Host, o: u32) -> String {
    let node = h.rd32(o + 8);
    if node == 0 {
        return String::new();
    }
    let p = h.rd32(node + 0x30);
    if p == 0 { String::new() } else { h.cstr(p) }
}

fn kind_of(h: &Host, l: &mut Lists, o: u32) -> Option<Kind> {
    let vt = h.rd32(o);
    *l.kinds.entry(vt).or_insert_with(|| {
        if vt == 0 || vt >= 0x40_0000 {
            return None;
        }
        let f = h.rd32(vt + 4 * MSGPROC_SLOT) & !1;
        MARKS.iter().find(|e| e.0 == f).map(|e| e.1)
    })
}

pub fn rect_of(h: &Host, o: u32) -> [f32; 4] {
    [0, 4, 8, 12].map(|k| h.rd32(o + 0x3c + k) as i32 as f32)
}

/// REVS_LYT=2: the whole tree of a root, every 30 frames (names, flags, rects).
fn dump(h: &Host, o: u32, depth: u32) {
    if o == 0 || depth > 16 {
        return;
    }
    println!(
        "  {:indent$}{:?} vis={} alpha={} en={} rect={:?} hit={:?} src={:?}",
        "",
        name_of(h, o),
        h.rd8(o + 0x51),
        h.rd32(o + 0x4c),
        h.rd8(o + 0x50),
        rect_of(h, o),
        [0, 4, 8, 12].map(|k| h.rd32(o + 0xb0 + k) as i32),
        [0x98, 0x9c, 0xa0, 0xa4].map(|k| h.rd32(o + k)),
        indent = 2 * depth as usize
    );
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids != 0 && n < 256 {
        for i in 0..n {
            dump(h, h.rd32(kids + 4 * i), depth + 1);
        }
    }
}

/// The visible pictures among a part's children (their sheet areas).
fn pics_of(h: &Host, o: u32) -> Vec<([u32; 4], [f32; 4])> {
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    let mut pics = Vec::new();
    if kids != 0 && n < 64 {
        for i in 0..n {
            let k = h.rd32(kids + 4 * i);
            if k == 0 {
                continue;
            }
            let src = [0x98, 0x9c, 0xa0, 0xa4].map(|o| h.rd32(k + o));
            if h.rd8(k + 0x51) != 0 && src[2] > 0 && src[2] < 4096 {
                pics.push((src, rect_of(h, k)));
            }
        }
    }
    pics
}

fn walk(h: &Host, l: &mut Lists, o: u32, root: &str, depth: u32, alpha: f32) {
    if o == 0 || depth > 16 {
        return;
    }
    if h.rd8(o + 0x51) == 0 {
        // Hidden: only a hidden button's pictures are noted.
        if depth > 0 && kind_of(h, l, o).is_some() {
            let name = name_of(h, o);
            let (kind, rect, pics) = (kind_of(h, l, o).unwrap(), rect_of(h, o), pics_of(h, o));
            l.current_hidden.push(Btn { name, root: root.to_string(), kind, enabled: false, rect, pics });
        }
        return;
    }
    let alpha = alpha * h.rd32(o + 0x4c).min(255) as f32 / 255.0;
    let name = name_of(h, o);
    let n = h.rd32(o + 0x18);
    let kids = h.rd32(o + 0xc);
    if let Some(kind) = kind_of(h, l, o).or(crate::langpage::is_entry(o).then_some(Kind::Button)) {
        if crate::split::removed(&name) {
            // Split-screen: not drawn (its pictures and text hidden) and
            // can't be pressed (disabled); left out of the buttons.
            h.wr8(o + 0x50, 0);
            hide_pics(h, o);
            return;
        }
        if name == "BtnBack" {
            // Backtrack: the button stays, its pictures are not drawn.
            hide_pics(h, o);
        }
        if matches!(kind, Kind::Level | Kind::Switch) {
            // (No touch areas of their own to move: not `clear_bar`.)
            crate::setpages::seen(h, o, &name);
            if !crate::setpages::is_value(&name) {
                return;
            }
        } else if name != "BtnBack" {
            clear_bar(h, o);
        }
        let enabled = h.rd8(o + 0x50) != 0;
        let pics = pics_of(h, o);
        let rect = if matches!(kind, Kind::Level | Kind::Switch) { crate::setpages::rect(h, o) } else { rect_of(h, o) };
        l.current.push(Btn { name, root: root.to_string(), kind, enabled, rect, pics });
        // A button's children are its own pictures and texts.
        return;
    }
    if name.starts_with("Img") {
        l.current_imgs.push(Img { src: [0x98, 0x9c, 0xa0, 0xa4].map(|k| h.rd32(o + k)), rect: rect_of(h, o), alpha, name });
    }
    if kids != 0 && n < 256 {
        for i in 0..n {
            let k = h.rd32(kids + 4 * i);
            walk(h, l, k, root, depth + 1, alpha);
        }
    }
}

/// Called just before `LYT_CmpProduct::Draw(this)` runs.
/// While set (rows8.rs drawing a row's parts again elsewhere), drawn parts
/// are not listed: those copies are pictures, not buttons.
static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_quiet(q: bool) {
    QUIET.store(q, Ordering::Relaxed);
}

/// Root layouts drawn into the picture being made (visible ones; true: also
/// enabled), since the last `take_drawn`.
static DRAWN: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());
/// The buttons of the enabled ones: the layout's address, the button's name.
static DRAWN_AT: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

/// The buttons drawn into the picture being made, since the last call.
pub fn take_drawn_at() -> Vec<(u32, String)> {
    std::mem::take(&mut DRAWN_AT.lock().unwrap())
}

/// The layouts with a button `name` in the last complete frame.
pub fn button_at(name: &str) -> Vec<(u32, String)> {
    LISTS.lock().unwrap().as_ref().map_or(Vec::new(), |l| l.last_button_roots.iter().filter(|b| b.1 == name).cloned().collect())
}

/// What this picture shows, at its `present` (gfx.rs). The lists below are
/// those of the last complete frame, up to two game steps older: the port's
/// parts made from them must not stay on a picture whose screen is gone.
pub fn take_drawn() -> Vec<(String, bool)> {
    std::mem::take(&mut DRAWN.lock().unwrap())
}

/// The pictures of every `BtnBack` under `o` are not drawn (Backtrack).
fn hide_back(h: &Host, o: u32) {
    let mut backs = Vec::new();
    find_all(h, o, "BtnBack", 0, &mut backs);
    for b in backs {
        hide_pics(h, b);
    }
}

/// A button's pictures and texts are not drawn; the button still works.
fn hide_pics(h: &Host, o: u32) {
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids != 0 && n < 64 {
        for i in 0..n {
            let k = h.rd32(kids + 4 * i);
            if k != 0 {
                h.wr8(k + 0x51, 0);
            }
        }
    }
}

/// Draws a part of a layout by itself; its buttons aren't listed (they are
/// the whole layout's).
pub fn draw_part(c: &mut crate::Cpu, part: u32) {
    let before = QUIET.swap(true, Ordering::Relaxed);
    crate::guest_call(c, DRAW, &[part]);
    QUIET.store(before, Ordering::Relaxed);
}

pub fn on_draw(h: &Host, this: u32) {
    if QUIET.load(Ordering::Relaxed) {
        edit_screens(h, this);
        return;
    }
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    let mut guard = LISTS.lock().unwrap();
    let l = guard.get_or_insert_with(Lists::default);
    if frame != l.frame {
        l.last = std::mem::take(&mut l.current);
        l.last_roots = std::mem::take(&mut l.current_roots);
        l.last_button_roots = std::mem::take(&mut l.current_button_roots);
        l.last_imgs = std::mem::take(&mut l.current_imgs);
        l.last_hidden = std::mem::take(&mut l.current_hidden);
        l.current_walked.clear();
        l.frame = frame;
        // REVS_LYT=1: print the buttons on screen every 30 frames.
        if frame % 30 == 0 && std::env::var_os("REVS_LYT").is_some() {
            println!("lyt f{frame}: {} buttons", l.last.len());
            for b in &l.last {
                println!("  {:<12} {:<14} {:?} enabled={} {:?}", b.name, b.root, b.kind, b.enabled, b.rect);
            }
        }
    }
    edit_screens(h, this);
    let root = name_of(h, this);
    if std::env::var_os("REVS_LYT").is_some() && frame % 30 == 0 {
        println!("lyt root {this:#x} {root:?} visible={}", h.rd8(this + 0x51));
        if std::env::var("REVS_LYT").as_deref() == Ok("2") && h.rd8(this + 0x51) != 0 {
            dump(h, this, 0);
        }
    }
    if h.rd8(this + 0x51) != 0 {
        DRAWN.lock().unwrap().push((root.clone(), h.rd8(this + 0x50) != 0));
    }
    if l.current_walked.contains(&this) {
        // (A press turns the back button's pictures on again.)
        hide_back(h, this);
        // Drawn again, for another picture of this frame.
        // (Only buttons it has: the next screen's layout can be at the same
        // address as the one just gone.)
        DRAWN_AT.lock().unwrap().extend(l.current_button_roots.iter().filter(|b| b.0 == this && find(h, this, &b.1, 0).is_some()).cloned());
        return;
    }
    l.current_walked.push(this);
    if h.rd8(this + 0x51) != 0 {
        l.current_roots.push(root.clone());
    }
    let (n0, h0) = (l.current.len(), l.current_hidden.len());
    walk(h, l, this, &root, 0, 1.0);
    if h.rd8(this + 0x50) == 0 {
        // A disabled layout takes no presses: the game disables a screen as
        // it leaves (a Local Match guest's lobby stays drawn, fading, under
        // "Beginning mission" for ~25 frames, its Cancel button still shown;
        // the host's hides its buttons). Its buttons aren't listed, so no
        // selection box and no lobby colour balls (colorui.rs) on it.
        l.current.truncate(n0);
        l.current_hidden.truncate(h0);
    }
    let here: Vec<(u32, String)> = l.current[n0..].iter().map(|b| (this, b.name.clone())).collect();
    DRAWN_AT.lock().unwrap().extend(here.iter().cloned());
    l.current_button_roots.extend(here);
}

/// Names of the visible root layouts drawn in the last complete frame
/// (e.g. "Sub_lytScore1", the scoreboard of a match screen).
pub fn roots() -> Vec<String> {
    let guard = LISTS.lock().unwrap();
    guard.as_ref().map_or(Vec::new(), |l| l.last_roots.clone())
}

/// The sheet area of the visible picture `name` in the last complete frame.
pub fn image(name: &str) -> Option<[u32; 4]> {
    let guard = LISTS.lock().unwrap();
    guard.as_ref()?.last_imgs.iter().find(|e| e.name == name).map(|e| e.src)
}

/// The visible Img* pictures of the last complete frame.
pub fn images() -> Vec<Img> {
    let guard = LISTS.lock().unwrap();
    guard.as_ref().map_or(Vec::new(), |l| l.last_imgs.clone())
}

/// Hidden buttons in the drawn layouts of the last complete frame (with the
/// pictures the game still draws for them).
pub fn hidden_buttons() -> Vec<Btn> {
    let guard = LISTS.lock().unwrap();
    guard.as_ref().map_or(Vec::new(), |l| l.last_hidden.clone())
}

/// The buttons on screen in the last complete frame (the Match screen's
/// where the port draws them: matchscr.rs; the results' page number:
/// results.rs; the game's selectors: ctlpage.rs; How to Play's topics:
/// howto.rs; Options' "Recomp settings": settingspage.rs).
pub fn buttons() -> Vec<Btn> {
    crate::settingspage::fix(crate::howto::fix(crate::ctlpage::fix(crate::results::fix(crate::matchscr::fix(raw_buttons())))))
}

/// The same as the game has them.
pub fn raw_buttons() -> Vec<Btn> {
    let guard = LISTS.lock().unwrap();
    guard.as_ref().map_or(Vec::new(), |l| l.last.clone())
}

/// The match's message windows, as last drawn: the action one
/// (`MesWinAct`: the one-line grey bar with "Examine", "Open"...) and the
/// item one (`MesWinItm`: "Pick up ...?" with the item's picture, 232 x 101
/// at 124,91).
static MES_WIN: AtomicU32 = AtomicU32::new(0);
static MES_WIN_ITEM: AtomicU32 = AtomicU32::new(0);
/// Where the event icon is drawn under that window (x, y, w, h), this frame.
static EVENT_ICON: Mutex<Option<[f32; 4]>> = Mutex::new(None);

/// The event icon's size under the message window (its disc is about 0.8
/// of that; the rest is see-through), and the space above it.
const ICON: u32 = 40;
const ICON_GAP: u32 = 0;
/// The port's key / button on the icon's right (actions.rs `prompt`, about
/// as tall as the icon's disc) and the space between them.
pub const ICON_KEY: f32 = 30.0;
pub const ICON_KEY_GAP: f32 = 0.0;

/// The interact prompt: while the action message window is up, the HUD's
/// event button icon (`ActBtn_Event` > `Img`, its picture set by the game
/// for the action: `Set_EveBtn`) is shown, small, centred under the window;
/// otherwise it is back in its place and as see-through as the other touch
/// buttons (alpha 0: "Icon Transparency", tweaks.rs). Up only while the
/// step has an event (main.rs `event_now`), the window is shown and the
/// game shows the button: the window's layout stays "visible" after an
/// interaction. Not while the quick inventory is open (E / A do nothing then).
/// The picture is drawn untinted (the game greys it, +0xac
/// 6b6b6bff; its glow, `Effect`, is white).
fn event_prompt(h: &Host, root: u32) {
    let Some(btn) = find(h, root, "ActBtn_Event", 0) else { return };
    let Some(img) = find(h, btn, "Img", 0) else { return };
    // The shown window that reaches lowest (the item one when both are up).
    let win = [MES_WIN.load(Ordering::Relaxed), MES_WIN_ITEM.load(Ordering::Relaxed)]
        .into_iter()
        .filter(|&w| w != 0 && h.rd8(w + 0x51) != 0 && h.rd32(w + 0x4c) != 0)
        .max_by_key(|&w| shown_bottom(h, w, 0).max(h.rd32(w + 0x40) + h.rd32(w + 0x48)));
    let up = !crate::quick::is_open() && crate::event_now() && h.rd8(btn + 0x51) != 0 && h.rd8(img + 0x51) != 0;
    let (x, y, w, hh, alpha) = if let (true, Some(win)) = (up, win) {
        let [wx, wy, ww, wh] = [0x3c, 0x40, 0x44, 0x48].map(|k| h.rd32(win + k));
        let total = ICON + (ICON_KEY_GAP + ICON_KEY) as u32;
        h.wr32(img + 0xac, 0xffff_ffff);
        let bottom = shown_bottom(h, win, 0).max(wy + wh);
        (wx + ww / 2 - total / 2, bottom + ICON_GAP, ICON, ICON, 255)
    } else {
        let [bx, by, bw, bh] = [0x3c, 0x40, 0x44, 0x48].map(|k| h.rd32(btn + k));
        (bx, by, bw, bh, 0)
    };
    for k in [0x30, 0x3c, 0x58, 0x64] {
        h.wr32(img + k, x);
    }
    for k in [0x34, 0x40, 0x5c, 0x68] {
        h.wr32(img + k, y);
    }
    for (k, v) in [(0x44, w), (0x6c, w), (0x48, hh), (0x70, hh)] {
        h.wr32(img + k, v);
    }
    h.wr32(btn + 0x4c, alpha);
    h.wr32(img + 0x4c, alpha);
    *EVENT_ICON.lock().unwrap() = (alpha != 0).then(|| [x as f32, y as f32, w as f32, hh as f32]);
}

/// The lowest edge (y + h, points) of a part's shown pieces (visible, not
/// see-through), below the window's own rectangle if a piece is moved.
fn shown_bottom(h: &Host, o: u32, depth: u32) -> u32 {
    if o == 0 || depth > 8 || h.rd8(o + 0x51) == 0 || h.rd32(o + 0x4c) == 0 {
        return 0;
    }
    let mut b = if depth > 0 { h.rd32(o + 0x40).wrapping_add(h.rd32(o + 0x48)) } else { 0 };
    if b > 320 {
        b = 0;
    }
    let (n, kids) = (h.rd32(o + 0x18), h.rd32(o + 0xc));
    if kids != 0 && n < 64 {
        for i in 0..n {
            b = b.max(shown_bottom(h, h.rd32(kids + 4 * i), depth + 1));
        }
    }
    b
}

/// Where the interact icon is under the message window (None: no prompt).
pub fn event_icon() -> Option<[f32; 4]> {
    *EVENT_ICON.lock().unwrap()
}
