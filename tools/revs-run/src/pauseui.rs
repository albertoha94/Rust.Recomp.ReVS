//! What each part of a split-screen shows while the match is paused for
//! everyone (pause8.rs; mocks m17b-r): the match dimmed, and over it the menu
//! (the person who paused, and player 1), "Paused by P2" (everybody else),
//! player 1's question before ending the match, or the countdown.
//!
//! The same question, re-titled, asks "Quit game?" on the main menu
//! (`ask_quit`; out/plans/quit-question.md): B / Esc there no longer closes
//! the game at once.
//!
//! input.rs gives it the keys and the pointer while it is up (`covers`); the
//! game's buttons under it can't be pressed.

use crate::gfx::{label_width, Ui};
use crate::lang::{pick, Word};
use crate::matchscr::{back, pic};
use crate::pause8::{self, Answer, Phase};
use crate::textures::Sheet;
use std::sync::Mutex;

type R = [f32; 4];

const PAUSED: Word = ["Paused", "Pause", "Pausa", "\u{6e38}\u{620f}\u{505c}\u{6b62}\u{4e2d}", "\u{904a}\u{6232}\u{505c}\u{6b62}\u{4e2d}"];
/// (#: the player's number, in all of these.)
const BY: Word = ["Paused by P#", "Pause de J#", "Pausa de J#", "\u{73a9}\u{5bb6} # \u{5df2}\u{505c}\u{6b62}\u{6e38}\u{620f}", "\u{73a9}\u{5bb6} # \u{5df2}\u{505c}\u{6b62}\u{904a}\u{6232}"];
pub const GO_ON: Word = ["Continue", "Continuer", "Continuar", "\u{6062}\u{590d}\u{5bf9}\u{6218}", "\u{6062}\u{5fa9}\u{5c0d}\u{6230}"];
/// ("Don't wait for player 2": the game's font has no word for "continue".)
const WITHOUT: Word = ["Continue without P#", "Continuer sans J#", "Continuar sin J#", "\u{4e0d}\u{7b49}\u{73a9}\u{5bb6} #", "\u{4e0d}\u{7b49}\u{73a9}\u{5bb6} #"];
const CONTROLS: Word = ["Controls", "Commandes", "Controles", "\u{64cd}\u{4f5c}\u{8bf4}\u{660e}", "\u{64cd}\u{4f5c}\u{8aaa}\u{660e}"];
const END: Word = ["End match", "Terminer le match", "Terminar partida", "\u{7ed3}\u{675f}\u{5bf9}\u{6218}", "\u{7d50}\u{675f}\u{5c0d}\u{6230}"];
const ASK: Word = [
    "End the match for everyone?",
    "Terminer le match pour tous ?",
    "\u{bf}Terminar la partida para todos?",
    "\u{4e3a}\u{6240}\u{6709}\u{4eba}\u{7ed3}\u{675f}\u{5bf9}\u{6218}\u{ff1f}",
    "\u{70ba}\u{6240}\u{6709}\u{4eba}\u{7d50}\u{675f}\u{5c0d}\u{6230}\u{ff1f}",
];
/// Alone.
const ASK_ALONE: Word = ["End the match?", "Terminer le match ?", "\u{bf}Terminar la partida?", "\u{7ed3}\u{675f}\u{5bf9}\u{6218}\u{ff1f}", "\u{7d50}\u{675f}\u{5c0d}\u{6230}\u{ff1f}"];
/// The main menu's question (`ask_quit`).
const QUIT: Word = ["Quit game?", "Quitter le jeu ?", "\u{bf}Salir del juego?", "\u{9000}\u{51fa}\u{6e38}\u{620f}\u{ff1f}", "\u{9000}\u{51fa}\u{904a}\u{6232}\u{ff1f}"];
const YES: Word = ["Yes", "Oui", "S\u{ed}", "\u{662f}", "\u{662f}"];
/// (The screen's name is the game's "Local Match".)
const RETURNING: Word = [
    "Returning to the Local Match screen...",
    "Retour \u{e0} l'\u{e9}cran Partie locale...",
    "Volviendo a la pantalla Partida local...",
    "\u{6b63}\u{5728}\u{8fd4}\u{56de}\u{672c}\u{5730}\u{5bf9}\u{6218}\u{753b}\u{9762}...",
    "\u{6b63}\u{5728}\u{8fd4}\u{56de}\u{672c}\u{5730}\u{5c0d}\u{6230}\u{756b}\u{9762}...",
];
const PAD_GONE: Word = [
    "P#: controller disconnected",
    "J# : manette d\u{e9}connect\u{e9}e",
    "J#: mando desconectado",
    "\u{73a9}\u{5bb6} #\u{ff1a}\u{8fde}\u{63a5}\u{5df2}\u{65ad}\u{5f00}",
    "\u{73a9}\u{5bb6} #\u{ff1a}\u{624b}\u{628a}\u{5df2}\u{4e2d}\u{65b7}\u{9023}\u{7dda}",
];
/// ("@": the button that stands for A on the controller that is gone.)
pub const YOURS_GONE: [Word; 2] = [
    ["Controller disconnected.", "Manette d\u{e9}connect\u{e9}e.", "Mando desconectado.", "\u{8fde}\u{63a5}\u{5df2}\u{65ad}\u{5f00}", "\u{624b}\u{628a}\u{5df2}\u{4e2d}\u{65b7}\u{9023}\u{7dda}"],
    ["Press @ to continue", "Appuyez sur @", "Pulsa @", "\u{8bf7}\u{6309} @", "\u{8acb}\u{6309} @"],
];

const TITLE: [f32; 4] = [0.933, 0.808, 0.718, 1.0];
const GREEN: [f32; 4] = [0.624, 0.906, 0.812, 1.0];
const WHITE: [f32; 4] = [0.93, 0.93, 0.89, 1.0];
const FADE: f64 = 0.15;

/// The entries' plates; the question's Yes bar and Cancel.
fn entry(i: usize) -> R {
    [162.5, 106.0 + 38.0 * i as f32, 155.0, 28.0]
}
/// The menu's window with all four entries (from y 66 on).
pub const HEIGHT: f32 = 196.0;
const YES_BAR: R = [110.0, 190.0, 260.0, 31.0];
const CANCEL: R = [162.5, 237.0, 155.0, 28.0];
/// The knob on the Yes bar: its width, and how far it goes.
const KNOB: f32 = 71.0;
const KNOB_WAY: f32 = 186.0;

#[derive(Clone, PartialEq, Debug)]
enum Look {
    Menu { title: String, go: String, end: bool },
    Told(Vec<String>),
    Ask(Asks),
    Count(u32),
}

/// The Yes / Cancel question: player 1's "End the match for everyone?" in
/// the pause, or "Quit game?" on the main menu.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Asks {
    End,
    Quit,
}

impl Asks {
    fn text(self) -> &'static str {
        pick(match self {
            Asks::End if pause8::alone() => &ASK_ALONE,
            Asks::End => &ASK,
            Asks::Quit => &QUIT,
        })
    }
}

/// What is under the window: over a match the dim of the pause (the match
/// shows through), over the main menu the game's own dialogs' dim (25 %
/// brightness, black: the menu's green plates would show between Yes and
/// Cancel; out/mocks/quit-question/handoff.md).
fn dim(look: &Look) -> [f32; 4] {
    match look {
        Look::Count(_) => [0.0, 0.01, 0.02, 0.22],
        Look::Ask(Asks::Quit) => [0.0, 0.0, 0.0, 0.75],
        _ => [0.0, 0.01, 0.02, 0.5],
    }
}

struct State {
    look: Option<Look>,
    /// The last one shown (fading out).
    last: Option<Look>,
    alpha: f32,
    now: f64,
    /// The entry the box is on; the question's: 0 Yes, 1 Cancel.
    at: usize,
    asking: bool,
    /// The Yes knob: how far it is (0-1), and where the mouse took it.
    knob: f32,
    drag: Option<f32>,
    /// Yes by key: the knob goes over by itself from then on.
    yes_at: Option<f64>,
    /// "Quit game?" is open (`ask_quit`), and was answered Yes: the game
    /// closes (`update`'s answer).
    quit: bool,
    close: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    look: None,
    last: None,
    alpha: 0.0,
    now: 0.0,
    at: 0,
    asking: false,
    knob: 0.0,
    drag: None,
    yes_at: None,
    quit: false,
    close: false,
});

fn with_number(w: &Word, p: u32) -> String {
    pick(w).replace('#', &(p + 1).to_string())
}

/// "P2, P3": the players in `bits` as `w` names one.
fn numbers(w: &Word, bits: u8) -> String {
    let who: Vec<String> = (0..4).filter(|p| bits >> p & 1 != 0).map(|p| (p + 1).to_string()).collect();
    pick(w).replace('#', &who.join(", "))
}

/// What player `me`'s part shows.
fn look(me: u32, phase: Phase, lost: u8, left: f64, asking: bool) -> Option<Look> {
    Some(match phase {
        Phase::Play => return None,
        Phase::Ending => Look::Told(vec![pick(&RETURNING).into()]),
        Phase::Count => Look::Count((left.ceil() as u32).clamp(1, 3)),
        Phase::Stopped { .. } if lost >> me & 1 != 0 => Look::Told(YOURS_GONE.iter().map(|w| pick(w).into()).collect()),
        Phase::Stopped { .. } if me == 0 && asking => Look::Ask(Asks::End),
        Phase::Stopped { who } => {
            // (Also if a controller drops out in somebody's pause: going on is
            // without that player then.)
            let gone = lost != 0;
            let title = match who {
                _ if gone => numbers(&PAD_GONE, lost),
                None => pick(&PAUSED).into(),
                Some(p) if p == me => pick(&PAUSED).into(),
                Some(p) => with_number(&BY, p),
            };
            if me == 0 || who == Some(me) {
                let go = if gone { numbers(&WITHOUT, lost) } else { pick(&GO_ON).into() };
                Look::Menu { title, go, end: me == 0 }
            } else {
                Look::Told(vec![title])
            }
        }
    })
}

/// Each pass, before the keys. True: "Quit game?" was answered Yes, the
/// game closes now.
pub fn update(now: f64) -> bool {
    let seen = pause8::seen();
    let mut s = STATE.lock().unwrap();
    let dt = (now - s.now).clamp(0.0, 0.1);
    s.now = now;
    let paused = seen.and_then(|(me, phase, lost, left)| look(me, phase, lost, left, s.asking));
    // (The pause is never on the main menu; if it ever were, it comes first.)
    if paused.is_some() {
        s.quit = false;
    }
    let new = paused.or(s.quit.then_some(Look::Ask(Asks::Quit)));
    let menu = |l: &Option<Look>| matches!(l, Some(Look::Menu { .. }));
    if menu(&new) && !menu(&s.look) && !s.asking && !matches!(s.look, Some(Look::Ask(_))) {
        s.at = 0;
    }
    if !matches!(new, Some(Look::Ask(_))) {
        (s.asking, s.yes_at, s.drag, s.knob) = (false, None, None, 0.0);
    }
    if seen.is_some_and(|v| v.0 == 0) {
        // One tick for the whole room: player 1's part.
        if let (Some(Look::Count(n)), o) = (&new, &s.look) {
            if o.as_ref() != Some(&Look::Count(*n)) {
                crate::split::sound(MOVE);
            }
        }
    }
    if let Some(l) = &new {
        s.last = Some(l.clone());
    }
    s.look = new;
    let step = (dt / FADE) as f32;
    let was = s.alpha;
    s.alpha = if s.look.is_some() { (s.alpha + step).min(1.0) } else { (s.alpha - step).max(0.0) };
    if s.quit && was < 1.0 && s.alpha >= 1.0 {
        println!("quit question: faded in at {now:.3} s");
    }
    // (The picture after "Returning..." is the lobby's: gone at once. "Quit
    // game?" fades out over the main menu.)
    if s.look.is_none() && seen.is_none() && s.last != Some(Look::Ask(Asks::Quit)) {
        s.alpha = 0.0;
    }
    if let Some(t) = s.yes_at {
        s.knob = ((now - t) / 0.25).clamp(0.0, 1.0) as f32;
    }
    if s.yes_at.is_some() && s.knob >= 1.0 {
        s.yes_at = None;
        if s.quit {
            println!("quit question: knob across at {now:.3} s, closing the game");
            s.close = true;
        } else {
            drop(s);
            pause8::end();
            return false;
        }
    }
    std::mem::take(&mut s.close)
}

/// B / Esc / Backspace on the main menu: "Quit game?", the box on Cancel
/// (the user's safe-answer rule). Again while it fades out: back from where
/// the fade is. False if something else is up.
pub fn ask_quit() -> bool {
    let mut s = STATE.lock().unwrap();
    if s.quit || s.look.as_ref().is_some_and(|l| *l != Look::Ask(Asks::Quit)) {
        return false;
    }
    (s.quit, s.at, s.yes_at, s.drag, s.knob, s.close) = (true, 1, None, None, 0.0, false);
    if s.look.is_none() {
        // (The first picture already has it, faded in from where it is.)
        s.look = Some(Look::Ask(Asks::Quit));
        s.last = s.look.clone();
    }
    let t = s.now;
    drop(s);
    crate::split::sound(CHOSE);
    println!("quit question: open at {t:.3} s");
    true
}

/// "Quit game?" is up (its keys are its own: no F1, Start does nothing).
pub fn quitting() -> bool {
    STATE.lock().unwrap().quit
}

/// `SND_VS_SE_SWITCH`, `SND_VS_SE_CAUTION`, `SND_VS_SE_KETTEI`.
const MOVE: u32 = 9;
const ERROR: u32 = 6;
const CHOSE: u32 = 3;

/// It is up: the keys and the pointer are its own.
pub fn covers() -> bool {
    STATE.lock().unwrap().look.is_some()
}

/// Player 1's menu is up (Recomp settings can be open over it).
pub fn player_1s_menu() -> bool {
    matches!(STATE.lock().unwrap().look, Some(Look::Menu { end: true, .. }))
}

/// The person has something to choose (a pointer, hints).
pub fn menu() -> bool {
    matches!(STATE.lock().unwrap().look, Some(Look::Menu { .. } | Look::Ask(_)))
}

fn places(l: &Option<Look>) -> Vec<R> {
    match l {
        Some(Look::Menu { end, .. }) => (0..2 + 2 * *end as usize).map(entry).collect(),
        Some(Look::Ask(_)) => vec![YES_BAR, CANCEL],
        _ => Vec::new(),
    }
}

/// Where the selection box is.
pub fn focus() -> Option<R> {
    let s = STATE.lock().unwrap();
    let r = places(&s.look).get(s.at).copied()?;
    // (The menu's plates with some air, as the game's own buttons.)
    Some(if let Some(Look::Menu { .. }) = s.look { [r[0] - 5.0, r[1] - 4.0, r[2] + 10.0, r[3] + 8.0] } else { r })
}

/// The box up (-1) or down.
pub fn step(d: i32) {
    let mut s = STATE.lock().unwrap();
    let n = places(&s.look).len() as i32;
    let to = (s.at as i32 + d).clamp(0, (n - 1).max(0)) as usize;
    if n > 0 && to != s.at && s.yes_at.is_none() {
        s.at = to;
        crate::split::sound(MOVE);
    }
}

/// The pointer moved: the box goes to what is under it.
pub fn hover(at: (f32, f32)) {
    let mut s = STATE.lock().unwrap();
    if let Some(i) = places(&s.look).iter().position(|r| contains(*r, at)).filter(|_| s.yes_at.is_none()) {
        s.at = i;
    }
}

fn contains([x, y, w, h]: R, (px, py): (f32, f32)) -> bool {
    (x..x + w).contains(&px) && (y..y + h).contains(&py)
}

/// What the chosen place does.
enum Does {
    GoOn,
    Controls,
    Settings,
    Ask,
    Yes,
    Cancel,
}

/// A / Enter: the place the box is on.
pub fn choose() {
    let does = {
        let s = STATE.lock().unwrap();
        match (&s.look, s.at) {
            (Some(Look::Menu { .. }), 0) => Does::GoOn,
            (Some(Look::Menu { .. }), 1) => Does::Controls,
            (Some(Look::Menu { .. }), 2) => Does::Settings,
            (Some(Look::Menu { .. }), _) => Does::Ask,
            (Some(Look::Ask(_)), 0) => Does::Yes,
            (Some(Look::Ask(_)), _) => Does::Cancel,
            // Not this person's to decide.
            (Some(Look::Told(_)), _) if matches!(pause8::seen(), Some((_, Phase::Stopped { .. }, ..))) => Does::GoOn,
            _ => return,
        }
    };
    run(does);
}

/// B / Esc / Backspace / right click / Menu.
pub fn go_back() {
    run(if matches!(STATE.lock().unwrap().look, Some(Look::Ask(_))) { Does::Cancel } else { Does::GoOn });
}

fn run(d: Does) {
    if let Does::GoOn = d {
        match pause8::go_on() {
            Answer::Done => crate::split::sound(CHOSE),
            Answer::Error => crate::split::sound(ERROR),
            Answer::Nothing => {}
        }
        return;
    }
    let mut s = STATE.lock().unwrap();
    if s.quit {
        // "Quit game?": once the knob slides only the window's X stops it.
        if s.yes_at.is_some() || s.close {
            return;
        }
        match d {
            Does::Cancel => {
                (s.quit, s.yes_at, s.knob) = (false, None, 0.0);
                println!("quit question: cancel");
            }
            Does::Yes => {
                s.yes_at = Some(s.now);
                println!("quit question: yes at {:.3} s", s.now);
            }
            _ => return,
        }
        drop(s);
        crate::split::sound(CHOSE);
        return;
    }
    drop(s);
    if pause8::deaf() {
        return;
    }
    if let Does::Settings = d {
        return crate::settingspage::open(crate::settingspage::Place::Pause);
    }
    crate::split::sound(CHOSE);
    let mut s = STATE.lock().unwrap();
    match d {
        Does::Controls => crate::controls::toggle(),
        Does::Ask => (s.asking, s.at) = (true, 1),
        Does::Cancel => (s.asking, s.at, s.yes_at, s.knob) = (false, 3, None, 0.0),
        Does::Yes if s.yes_at.is_none() => s.yes_at = Some(s.now),
        _ => {}
    }
    let asking = s.asking;
    drop(s);
    pause8::set_asking(asking);
}

/// The mouse (`phase` 0 down, 1 moves, 3 up) while it is up; the Yes knob is
/// taken to the right end, as on the game's questions.
pub fn mouse(phase: u32, at: (f32, f32)) {
    let mut s = STATE.lock().unwrap();
    if s.quit && (s.yes_at.is_some() || s.close) {
        return;
    }
    if matches!(s.look, Some(Look::Ask(_))) {
        let way = |x: f32, from: f32| ((x - from) / KNOB_WAY).clamp(0.0, 1.0);
        match (phase, s.drag) {
            (0, _) if contains([YES_BAR[0], YES_BAR[1], KNOB + 2.0, YES_BAR[3]], at) => {
                (s.drag, s.at) = (Some(at.0), 0);
                return;
            }
            (1, Some(from)) => {
                s.knob = way(at.0, from);
                return;
            }
            (3, Some(_)) => {
                let yes = s.knob > 0.9;
                (s.drag, s.knob) = (None, if yes { 1.0 } else { 0.0 });
                if yes && s.quit {
                    println!("quit question: yes (dragged), closing the game");
                    s.close = true;
                    drop(s);
                    crate::split::sound(CHOSE);
                    return;
                }
                drop(s);
                if yes && !pause8::deaf() {
                    crate::split::sound(CHOSE);
                    pause8::end();
                }
                return;
            }
            _ => {}
        }
    }
    let hit = places(&s.look).iter().position(|r| contains(*r, at));
    if let Some(i) = hit.filter(|&i| phase == 0 && !(i == 0 && matches!(s.look, Some(Look::Ask(_))))) {
        s.at = i;
        drop(s);
        choose();
    }
}

/// A line around `c`, smaller if it is wider than `room`. (The Chinese font
/// is set smaller, as in the rest of the port.)
fn line(text: &str, c: (f32, f32), room: f32, colour: [f32; 4]) -> Ui {
    let mut size = if crate::lang::chinese() { 19.0 } else { 25.0 };
    while label_width(text, size) > room && size > 10.0 {
        size -= 0.5;
    }
    Ui::Label((c.0 - label_width(text, size) / 2.0, c.1 - 0.2), text.into(), size, colour)
}

/// The same with a button in it (`YOURS_GONE`).
fn button_line(text: &str, c: (f32, f32), room: f32, colour: [f32; 4]) -> Vec<Ui> {
    let mut size = if crate::lang::chinese() { 19.0 } else { 25.0 };
    while crate::actions::sentence_w(text, size) > room && size > 10.0 {
        size -= 0.5;
    }
    let x = c.0 - crate::actions::sentence_w(text, size) / 2.0;
    crate::actions::sentence(text, (x, c.1 - 0.2), size, colour, crate::pads::current()).0
}

fn plate(r: R, text: &str) -> [Ui; 2] {
    [pic(Sheet::Plates, [1.0, 3.0, 154.0, 30.0], r, [1.0; 4]), line(text, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), 143.0, GREEN)]
}

/// The menu as it looks, for a picture of it (howto.rs).
pub fn sample() -> Vec<Ui> {
    let mut ui = back(99.0, 66.0, 282.0, HEIGHT, [1.0, 1.0, 1.0, 0.93], [0.0; 3]);
    ui.push(line(pick(&PAUSED), (240.0, 85.0), 250.0, TITLE));
    for (i, w) in [&GO_ON, &CONTROLS, &crate::settingspage::TITLE, &END].into_iter().enumerate() {
        ui.extend(plate(entry(i), pick(w)));
    }
    ui
}

/// The timer's digits (on the OK marks' sheet), large: x and width of 1, 2, 3.
const DIGITS: [(f32, f32); 3] = [(173.5, 9.5), (186.7, 15.3), (203.3, 14.0)];

pub fn ui() -> Vec<Ui> {
    let s = STATE.lock().unwrap();
    let Some(look) = s.last.as_ref().filter(|_| s.alpha > 0.0) else { return Vec::new() };
    let mut ui = vec![Ui::Rect([0.0, 0.0, 480.0, 320.0], dim(look))];
    let mut window = |[x, y, w, h]: R, a: f32| ui.extend(back(x, y, w, h, [1.0, 1.0, 1.0, a], [0.0; 3]));
    match look {
        Look::Menu { title, go, end } => {
            window([99.0, 66.0, 282.0, if *end { HEIGHT } else { 120.0 }], 0.93);
            ui.push(line(title, (240.0, 85.0), 250.0, TITLE));
            let more: &[&str] = if *end { &[pick(&crate::settingspage::TITLE), pick(&END)] } else { &[] };
            for (i, text) in [go, pick(&CONTROLS)].iter().chain(more).enumerate() {
                ui.extend(plate(entry(i), text));
            }
            // (The settings' page takes its place, on the same dim.)
            let k = 1.0 - crate::settingspage::over_pause();
            ui = ui.into_iter().enumerate().map(|(i, u)| if i == 0 { u } else { u.faded(k) }).collect();
        }
        Look::Told(lines) => {
            let h = if lines.len() == 1 { 46.0 } else { 66.0 };
            window([99.0, 92.0, 282.0, h], 0.93);
            for (i, t) in lines.iter().enumerate() {
                let y = 92.0 + h / 2.0 + (i as f32 - (lines.len() as f32 - 1.0) / 2.0) * 22.0;
                if t.contains('@') {
                    ui.extend(button_line(t, (240.0, y), 250.0, WHITE));
                } else {
                    ui.push(line(t, (240.0, y), 250.0, if i == 0 { TITLE } else { WHITE }));
                }
            }
        }
        Look::Ask(asks) => {
            window([99.0, 66.0, 282.0, 112.0], 0.93);
            ui.push(line(asks.text(), (240.0, 122.0), 250.0, WHITE));
            ui.push(Ui::Rect(YES_BAR, [0.0, 0.0, 0.0, 0.8]));
            ui.push(pic(Sheet::Windows, [212.0, 191.0, 253.0, 28.0], [113.0, 191.5, 253.0, 28.0], [1.0, 1.0, 1.0, 0.9]));
            ui.push(line(pick(&YES), (240.0, 205.5), 100.0, WHITE));
            ui.push(pic(Sheet::Plates, [290.0, 268.0, 71.0, 27.0], [111.0 + s.knob * KNOB_WAY, 191.0, KNOB, 29.0], [1.0; 4]));
            ui.extend(plate(CANCEL, crate::actions::Act::Cancel.label()));
        }
        Look::Count(n) => {
            window([185.0, 62.0, 110.0, 62.0], 0.85);
            let (x, w) = DIGITS[(*n as usize).clamp(1, 3) - 1];
            ui.push(pic(Sheet::Marks, [x, 50.5, w, 27.5], [240.0 - w * 0.875, 69.0, w * 1.75, 48.0], [1.0; 4]));
        }
    }
    // (Under the controls picture only the dimmed match: that one is see-through.)
    let page = 1.0 - crate::controls::solid();
    ui.into_iter().enumerate().map(|(i, u)| u.faded(if i == 0 { s.alpha } else { s.alpha * page })).collect()
}

/// The pause button's picture in play (the game shows its own alone only).
pub fn disc() -> Ui {
    pic(Sheet::Plates, [6.0, 36.0, 38.0, 38.0], [137.5, 0.0, 37.0, 37.0], [1.0, 1.0, 1.0, 0.8])
}

/// The hints of the bar.
pub fn hints() -> Vec<crate::actions::Act> {
    use crate::actions::Act;
    match STATE.lock().unwrap().look {
        Some(Look::Menu { .. }) => vec![Act::Select, Act::Continue],
        Some(Look::Ask(_)) => vec![Act::Select, Act::Back],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_is_the_pausers_and_player_1s() {
        let by = |me, who| look(me, Phase::Stopped { who: Some(who) }, 0, 0.0, false).unwrap();
        assert!(matches!(by(0, 0), Look::Menu { end: true, .. }));
        assert!(matches!(by(1, 1), Look::Menu { end: false, .. }));
        assert_eq!(by(0, 1), Look::Menu { title: "Paused by P2".into(), go: "Continue".into(), end: true });
        assert_eq!(by(2, 1), Look::Told(vec!["Paused by P2".into()]));
    }

    #[test]
    fn a_lost_controller() {
        let at = |me, lost| look(me, Phase::Stopped { who: None }, lost, 0.0, false).unwrap();
        assert_eq!(at(0, 0b10), Look::Menu { title: "P2: controller disconnected".into(), go: "Continue without P2".into(), end: true });
        assert_eq!(at(1, 0b10), Look::Told(vec!["Controller disconnected.".into(), "Press @ to continue".into()]));
        assert_eq!(at(2, 0b10), Look::Told(vec!["P2: controller disconnected".into()]));
        // In P3's pause: the same, and P3's words again once it is back.
        let in_3s = |me, lost| look(me, Phase::Stopped { who: Some(2) }, lost, 0.0, false).unwrap();
        assert_eq!(in_3s(0, 0b110), Look::Menu { title: "P2, 3: controller disconnected".into(), go: "Continue without P2, 3".into(), end: true });
        assert_eq!(in_3s(2, 0b10), Look::Menu { title: "P2: controller disconnected".into(), go: "Continue without P2".into(), end: false });
        assert_eq!(in_3s(0, 0), Look::Menu { title: "Paused by P3".into(), go: "Continue".into(), end: true });
    }

    #[test]
    fn the_countdown_shows_3_2_1() {
        let n = |left| look(1, Phase::Count, 0, left, false).unwrap();
        assert_eq!([n(3.0), n(2.01), n(2.0), n(0.99), n(0.0)], [3, 3, 2, 1, 1].map(Look::Count));
    }

    #[test]
    fn the_quit_dim_is_darker_than_the_pauses() {
        assert_eq!(dim(&Look::Ask(Asks::Quit)), [0.0, 0.0, 0.0, 0.75]);
        assert_eq!(dim(&Look::Ask(Asks::End)), [0.0, 0.01, 0.02, 0.5]);
        assert_eq!(dim(&Look::Menu { title: String::new(), go: String::new(), end: true })[3], 0.5);
        assert_eq!(dim(&Look::Count(3))[3], 0.22);
    }

    /// "Quit game?" (the one test that uses the shared state): it opens on
    /// Cancel, B cancels, only Yes closes, and nothing stops the knob.
    #[test]
    fn the_quit_question() {
        let at = |t: f64| update(t);
        assert!(!at(0.0));
        assert!(ask_quit());
        assert!(!ask_quit(), "a second open while it is up");
        assert!(!at(0.1));
        assert!(covers() && quitting() && menu());
        assert_eq!(focus(), Some(CANCEL));
        assert_eq!(hints(), vec![crate::actions::Act::Select, crate::actions::Act::Back]);
        // Enter on Cancel: closed, and it fades out (not gone at once).
        choose();
        assert!(!quitting());
        assert!(!at(0.12));
        assert!(!covers());
        assert!(!ui().is_empty(), "fading out");
        // B again while it fades: back, from where the fade is.
        assert!(ask_quit());
        assert!(!at(0.13));
        assert_eq!(focus(), Some(CANCEL));
        go_back();
        assert!(!quitting());
        for i in 0..20 {
            assert!(!at(0.14 + i as f64 * 0.02));
        }
        assert!(ui().is_empty(), "faded out");
        // Up, Enter: the knob takes 0.25 s; B in between doesn't stop it.
        assert!(ask_quit());
        assert!(!at(1.0));
        step(-1);
        assert_eq!(focus(), Some(YES_BAR));
        choose();
        assert!(!at(1.1));
        go_back();
        step(1);
        assert!(quitting());
        assert_eq!(focus(), Some(YES_BAR));
        assert!(!at(1.2));
        assert!(at(1.26), "closes once the knob is across");
        assert!(!at(1.27), "once");
        // (Left as it was found.)
        let mut s = STATE.lock().unwrap();
        (s.quit, s.look, s.last, s.alpha, s.yes_at, s.knob) = (false, None, None, 0.0, None, 0.0);
    }

    #[test]
    fn words_are_there_in_every_language() {
        for w in [&PAUSED, &BY, &GO_ON, &WITHOUT, &CONTROLS, &END, &ASK, &QUIT, &YES, &RETURNING, &PAD_GONE, &YOURS_GONE[0]] {
            crate::lang::tests::check(w);
        }
        crate::lang::tests::check(&YOURS_GONE[1].map(|t| &*t.replace('@', "A").leak()));
    }
}
