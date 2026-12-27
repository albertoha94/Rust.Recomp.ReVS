//! Keyboard and mouse input that Steam makes from a Valve controller, while
//! the same controller is open as a gamepad: dropped. (From the RE4 port.)
//!
//! In the Steam Deck's Desktop Mode Steam's own layout turns the controller's
//! buttons into keys and clicks (B -> Esc, A -> Enter, D-pad -> arrows, the
//! triggers -> mouse buttons). SDL opens the same controller, so every press
//! arrives twice: it could act twice, the prompts would flip between
//! controller and keyboard, and in split-screen player 1 would be "on the
//! keyboard" with their controller free to join as player 2.
//!
//! The window's key events don't say which device sent them. So the Valve
//! devices are read here directly (/dev/input/event*, readable by the user at
//! the screen; it takes nothing away from the desktop), and each key or button
//! the window gets is matched with one they sent in the last `WINDOW` seconds.
//! If they never sent anything (Steam types through the compositor then), a key
//! or click is dropped while the controller is in use: a button held (a thumb
//! on a stick counts as one), a finger on a trackpad, a stick or trigger off
//! centre, or any of these changed in the last `WINDOW` seconds.
//!
//! Only while a Valve controller is open: with none, those keys are the only
//! way to play. The right trackpad moves the pointer and its press clicks, as
//! ever: window.rs passes both on as a touch (`pointer`, `Input::Touched`).
//!
//! `REVS_KBM_TRACE=1` prints every key, click and controller press with the
//! device it came from. Linux only (tests: with `REVS_PLUG_PAD=deck`
//! everywhere).

use sdl3::keyboard::Scancode;

/// A key / button from a Valve device matches the window's event within
/// this long (seconds).
const WINDOW: f64 = 0.25;

/// SDL's number of the right trackpad (0: the left one).
pub const RIGHT: i32 = 1;

/// SDL's button for the press of a Steam Deck's right trackpad.
pub const PAD_CLICK: sdl3::gamepad::Button = sdl3::gamepad::Button::Misc2;

/// Linux key codes 0..127 -> SDL scancode numbers (SDL's own table,
/// src/events/scancodes_linux.h).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const LINUX_TO_SDL: [u16; 128] = [
    0, 41, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 45, 46, 42, 43, 20, 26, 8, 21, 23, 28, 24, 12, 18, 19, 47, 48, 40, 224, 4, 22, 7, 9, 10, 11, 13, 14, 15, 51,
    52, 53, 225, 49, 29, 27, 6, 25, 5, 17, 16, 54, 55, 56, 229, 85, 226, 44, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 83, 71, 95, 96, 97, 86, 92, 93, 94,
    87, 89, 90, 91, 98, 99, 0, 148, 100, 68, 69, 135, 146, 147, 138, 136, 139, 139, 88, 228, 84, 154, 230, 0, 74, 82, 75, 80, 79, 77, 81, 78, 73, 76, 0, 127,
    129, 128, 102, 103, 215, 72, 0, 133, 144, 145, 137, 227, 231, 101,
];

/// What a Valve device sent: a key (SDL scancode number), a mouse button
/// (0 left, 1 right, 2 middle) or a wheel notch.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sent {
    Key(i32),
    Button(u8),
    Wheel,
}

/// The filter (one per window).
#[derive(Default)]
pub struct SteamKbm {
    /// Presses the Valve devices sent and the window hasn't matched yet,
    /// with when they were read.
    pending: Vec<(Sent, f64)>,
    /// Keys / buttons whose press was dropped: their release is dropped too.
    held: Vec<Sent>,
    /// A Valve controller is open as a gamepad (else nothing is dropped).
    active: bool,
    /// Linux only (Windows and macOS keep their behaviour).
    enabled: bool,
    /// Dropped so far (the first is logged).
    dropped: u64,
    /// The Valve devices have sent a press (else presses are matched by
    /// time with the controller's).
    evdev_seen: bool,
    /// When the Valve controller last changed: a button, a trackpad finger,
    /// an axis off centre or back.
    pad_at: Option<f64>,
    /// Its axes off centre (LeftX, LeftY, RightX, RightY, triggers).
    axes: [bool; 6],
    /// Its buttons held (SDL button numbers).
    buttons: Vec<i32>,
    /// Fingers on its trackpads (trackpad, finger).
    fingers: Vec<(i32, i32)>,
    /// When its right trackpad was last touched, pressed or let go.
    right_at: Option<f64>,
    /// When it last moved the pointer.
    rolled_at: Option<f64>,
    /// The time of the last `update`.
    now: f64,
    #[cfg(target_os = "linux")]
    devices: linux::Devices,
}

impl SteamKbm {
    pub fn new() -> SteamKbm {
        // (Scripted runs with a Deck's controller: on every system.)
        let enabled = cfg!(target_os = "linux") || std::env::var("REVS_PLUG_PAD").is_ok_and(|v| v.contains("deck") || v.contains("steam"));
        SteamKbm { enabled, ..Default::default() }
    }

    /// Reads what the Valve devices sent since the last call. `pad_open`: a
    /// Valve controller is open as a gamepad. Call after the window's events
    /// were fetched and before they are matched.
    pub fn update(&mut self, pad_open: bool, now: f64) {
        self.active = pad_open && self.enabled;
        self.now = now;
        #[cfg(target_os = "linux")]
        for s in self.devices.read(now) {
            trace(|| format!("{now:.3} Valve device: {s:?}"));
            self.evdev_seen = true;
            self.pending.push((s, now));
        }
        self.pending.retain(|p| now - p.1 <= WINDOW);
        if !self.active {
            self.pending.clear();
            self.held.clear();
            self.buttons.clear();
            self.fingers.clear();
            self.axes = [false; 6];
            self.right_at = None;
        }
    }

    /// A button of the Valve controller went down or up (SDL's number).
    pub fn pad_button(&mut self, b: i32, down: bool, now: f64) {
        self.pad_at = Some(now);
        if b == PAD_CLICK as i32 {
            self.right_at = Some(now);
        }
        self.buttons.retain(|&h| h != b);
        if down {
            self.buttons.push(b);
        }
    }

    /// An axis of the Valve controller moved (0..6 in window::Axis order).
    pub fn pad_axis(&mut self, axis: usize, v: i16, now: f64) {
        // Off centre: a stick a fifth of the way (Steam turns less than half
        // way into arrow keys), a trigger a tenth.
        let on = if axis >= 4 { v > 3277 } else { v.unsigned_abs() > 6554 };
        if on || self.axes[axis] {
            self.pad_at = Some(now);
        }
        if on != self.axes[axis] {
            trace(|| format!("{now:.3} controller axis {axis} {}", if on { "off centre" } else { "centred" }));
        }
        self.axes[axis] = on;
    }

    /// A finger touched (Some(true)), moved on (None) or left (Some(false))
    /// a trackpad of the Valve controller.
    pub fn pad_touch(&mut self, pad: i32, finger: i32, down: Option<bool>, now: f64) {
        self.pad_at = Some(now);
        if pad == RIGHT {
            self.right_at = Some(now);
        }
        match down {
            Some(true) if !self.fingers.contains(&(pad, finger)) => {
                trace(|| format!("{now:.3} controller trackpad {pad} touched"));
                self.fingers.push((pad, finger));
            }
            Some(false) => {
                trace(|| format!("{now:.3} controller trackpad {pad} let go"));
                self.fingers.retain(|&f| f != (pad, finger));
            }
            _ => {}
        }
    }

    /// The Valve controller is in use (or was a moment ago).
    fn in_use(&self) -> bool {
        !self.buttons.is_empty() || !self.fingers.is_empty() || self.axes.iter().any(|&a| a) || self.pad_at.is_some_and(|t| self.now - t <= WINDOW)
    }

    /// A finger is on the right trackpad, or presses it (or did a moment ago).
    fn on_right_pad(&self) -> bool {
        self.fingers.iter().any(|f| f.0 == RIGHT)
            || self.buttons.contains(&(PAD_CLICK as i32))
            || self.right_at.is_some_and(|t| self.now - t <= WINDOW)
    }

    /// The pointer moved: the right trackpad did it. (Steam lets it roll on
    /// after the finger is gone, without a gap.)
    pub fn pointer(&mut self) -> bool {
        let its = self.active && (self.on_right_pad() || self.rolled_at.is_some_and(|t| self.now - t <= WINDOW));
        if its {
            self.rolled_at = Some(self.now);
        }
        its
    }

    /// Drop the window's key event? (`down`: pressed, else released.)
    pub fn key(&mut self, k: Scancode, down: bool) -> bool {
        self.matched(Sent::Key(k.to_i32()), down, || format!("key {}", k.name()))
    }

    /// Drop the window's mouse button event? (0 left, 1 right, 2 middle.)
    pub fn button(&mut self, b: u8, down: bool) -> bool {
        self.matched(Sent::Button(b), down, || format!("mouse button {b}"))
    }

    /// Drop the window's wheel event?
    pub fn wheel(&mut self) -> bool {
        self.matched(Sent::Wheel, true, || "wheel".to_string())
    }

    /// The left button's press was dropped and it is still held (mouse moves
    /// are then not drags).
    pub fn left_held(&self) -> bool {
        self.held.contains(&Sent::Button(0))
    }

    fn matched(&mut self, s: Sent, down: bool, what: impl FnOnce() -> String) -> bool {
        if !down {
            // A release: dropped if its press was.
            return match self.held.iter().position(|&h| h == s) {
                Some(i) => {
                    self.held.remove(i);
                    true
                }
                None => false,
            };
        }
        if !self.active {
            return false;
        }
        // The right trackpad's press is the controller's: never a click too.
        if s == Sent::Button(0) && self.on_right_pad() {
            if let Some(i) = self.pending.iter().position(|p| p.0 == s) {
                self.pending.remove(i);
            }
            self.held.push(s);
            self.count(what);
            return true;
        }
        if !self.evdev_seen {
            // While the controller is in use.
            if !self.in_use() {
                return false;
            }
            if s != Sent::Wheel {
                self.held.push(s);
            }
            self.count(what);
            return true;
        }
        // The same key / button; for keys, any key if none matches (a key
        // SDL numbers differently).
        let i = self.pending.iter().position(|p| p.0 == s).or_else(|| match s {
            Sent::Key(_) => self.pending.iter().position(|p| matches!(p.0, Sent::Key(_))),
            _ => None,
        });
        let Some(i) = i else { return false };
        self.pending.remove(i);
        if s != Sent::Wheel {
            self.held.push(s);
        }
        self.count(what);
        true
    }

    fn count(&mut self, what: impl FnOnce() -> String) {
        self.dropped += 1;
        if self.dropped == 1 {
            println!("input: {} from the controller's Steam layout ignored (the controller sent it as a button too; logged once)", what());
        }
    }
}

/// REVS_KBM_TRACE=1 is set.
fn tracing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_KBM_TRACE").is_some_and(|v| v == "1"))
}

/// REVS_KBM_TRACE=1: prints `line`.
pub fn trace(line: impl FnOnce() -> String) {
    if tracing() {
        println!("kbm: {}", line());
    }
}

/// REVS_KBM_TRACE=1: prints a key / mouse button / wheel event of the window
/// with the device SDL says it came from.
pub fn trace_event(e: &sdl3::event::Event, now: f64) {
    use sdl3::event::Event;
    use sdl3::sys::{keyboard, mouse};
    if !tracing() {
        return;
    }
    let kb = |w: u32| unsafe { name(keyboard::SDL_GetKeyboardNameForID(keyboard::SDL_KeyboardID(w))) };
    let ms = |w: u32| unsafe { name(mouse::SDL_GetMouseNameForID(mouse::SDL_MouseID(w))) };
    let line = match e {
        Event::KeyDown { scancode, which, repeat: false, .. } => format!("key {scancode:?} down, keyboard {which} {}", kb(*which)),
        Event::KeyUp { scancode, which, .. } => format!("key {scancode:?} up, keyboard {which} {}", kb(*which)),
        Event::MouseButtonDown { mouse_btn, which, .. } => format!("{mouse_btn:?} button down, mouse {which} {}", ms(*which)),
        Event::MouseButtonUp { mouse_btn, which, .. } => format!("{mouse_btn:?} button up, mouse {which} {}", ms(*which)),
        Event::MouseWheel { y, which, .. } => format!("wheel {y}, mouse {which} {}", ms(*which)),
        _ => return,
    };
    println!("kbm: {now:.3} {line}");
}

/// A C string from SDL (null: "?").
unsafe fn name(p: *const std::ffi::c_char) -> String {
    if p.is_null() {
        return "?".to_string();
    }
    format!("\"{}\"", unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy())
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{Sent, LINUX_TO_SDL};
    use crate::pads::VALVE;
    use std::fs::File;
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;

    pub(super) const EV_KEY: u16 = 1;
    const EV_REL: u16 = 2;
    const EV_ABS: u16 = 3;
    const REL_WHEEL: u16 = 8;
    const BTN_LEFT: u16 = 0x110;
    pub(super) const BTN_RIGHT: u16 = 0x111;
    const BTN_MIDDLE: u16 = 0x112;
    /// Devices are looked for again this often (seconds): Steam may add its
    /// virtual ones later.
    const RESCAN: f64 = 2.0;

    #[derive(Default)]
    pub struct Devices {
        /// Open devices: (eventN, file).
        open: Vec<(String, File)>,
        /// Devices that couldn't be opened (logged once each).
        failed: Vec<String>,
        scanned: Option<f64>,
    }

    impl Devices {
        /// Presses and wheel notches the Valve devices sent since last time.
        pub fn read(&mut self, now: f64) -> Vec<Sent> {
            if self.scanned.is_none_or(|t| now - t >= RESCAN) {
                self.scanned = Some(now);
                self.scan();
            }
            let size = std::mem::size_of::<libc::input_event>();
            let mut buf = vec![0u8; size * 64];
            let mut out = Vec::new();
            let mut gone = Vec::new();
            for (i, (_, f)) in self.open.iter_mut().enumerate() {
                loop {
                    match f.read(&mut buf) {
                        Ok(n) if n >= size => {
                            for e in buf[..n - n % size].chunks_exact(size) {
                                // struct input_event: the time, then type u16, code u16, value i32.
                                let t = u16::from_ne_bytes([e[size - 8], e[size - 7]]);
                                let c = u16::from_ne_bytes([e[size - 6], e[size - 5]]);
                                let v = i32::from_ne_bytes([e[size - 4], e[size - 3], e[size - 2], e[size - 1]]);
                                if let Some(s) = sent(t, c, v) {
                                    out.push(s);
                                }
                            }
                        }
                        Ok(0) => {
                            gone.push(i);
                            break;
                        }
                        Ok(_) => break,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                        Err(_) => {
                            gone.push(i);
                            break;
                        }
                    }
                }
            }
            for i in gone.into_iter().rev() {
                self.open.remove(i);
            }
            out
        }

        /// Opens Valve's keyboard / mouse devices not open yet.
        fn scan(&mut self) {
            let Ok(dir) = std::fs::read_dir("/sys/class/input") else { return };
            for d in dir.flatten() {
                let name = d.file_name().to_string_lossy().into_owned();
                if !name.starts_with("event") || self.open.iter().any(|o| o.0 == name) || self.failed.contains(&name) {
                    continue;
                }
                let dev = d.path().join("device");
                let vendor = std::fs::read_to_string(dev.join("id/vendor")).ok().and_then(|v| u16::from_str_radix(v.trim(), 16).ok());
                if vendor != Some(VALVE) {
                    continue;
                }
                // Keys or relative moves (a keyboard or a mouse); not
                // gamepads (Steam's virtual one: keys and sticks, no moves).
                let ev = std::fs::read_to_string(dev.join("capabilities/ev")).ok().and_then(|v| u64::from_str_radix(v.trim(), 16).ok()).unwrap_or(0);
                let gamepad = ev & 1 << EV_ABS != 0 && ev & 1 << EV_REL == 0;
                if ev & (1 << EV_KEY | 1 << EV_REL) == 0 || gamepad {
                    continue;
                }
                let label = std::fs::read_to_string(dev.join("name")).unwrap_or_default();
                match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(format!("/dev/input/{name}")) {
                    Ok(f) => {
                        println!("input: reading {} ({name}): what the controller also sends as keys / mouse is dropped", label.trim());
                        self.open.push((name, f));
                    }
                    Err(e) => {
                        println!("input: can't read {} ({name}): {e}", label.trim());
                        self.failed.push(name);
                    }
                }
            }
        }
    }

    /// A press or a wheel notch (releases and repeats aren't needed: a
    /// release is matched with its press).
    pub(super) fn sent(t: u16, c: u16, v: i32) -> Option<Sent> {
        match (t, c) {
            (EV_KEY, BTN_LEFT) if v == 1 => Some(Sent::Button(0)),
            (EV_KEY, BTN_RIGHT) if v == 1 => Some(Sent::Button(1)),
            (EV_KEY, BTN_MIDDLE) if v == 1 => Some(Sent::Button(2)),
            (EV_KEY, c) if v == 1 && (c as usize) < LINUX_TO_SDL.len() && LINUX_TO_SDL[c as usize] != 0 => Some(Sent::Key(LINUX_TO_SDL[c as usize] as i32)),
            (EV_REL, REL_WHEEL) if v != 0 => Some(Sent::Wheel),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(pending: &[Sent], now: f64) -> SteamKbm {
        let mut f = SteamKbm { active: true, enabled: true, evdev_seen: true, now, ..Default::default() };
        f.pending = pending.iter().map(|&s| (s, now)).collect();
        f
    }

    #[test]
    fn table_is_sdls() {
        // Linux KEY_ESC, KEY_ENTER, KEY_UP / LEFT / RIGHT / DOWN, KEY_A.
        for (code, sc) in [(1, Scancode::Escape), (28, Scancode::Return), (103, Scancode::Up), (105, Scancode::Left), (106, Scancode::Right), (108, Scancode::Down), (30, Scancode::A)] {
            assert_eq!(LINUX_TO_SDL[code] as i32, sc.to_i32());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_events() {
        use linux::*;
        assert_eq!(sent(EV_KEY, 1, 1), Some(Sent::Key(Scancode::Escape.to_i32())));
        assert_eq!(sent(EV_KEY, 1, 0), None);
        assert_eq!(sent(EV_KEY, 1, 2), None);
        assert_eq!(sent(EV_KEY, BTN_RIGHT, 1), Some(Sent::Button(1)));
    }

    #[test]
    fn drops_what_the_controller_sent() {
        let esc = Sent::Key(Scancode::Escape.to_i32());
        let mut f = with(&[esc, Sent::Button(0)], 1.0);
        assert!(f.key(Scancode::Escape, true));
        // A second Esc (a real keyboard) passes.
        assert!(!f.key(Scancode::Escape, true));
        assert!(f.button(0, true));
        assert!(f.left_held());
        assert!(f.button(0, false));
        assert!(!f.left_held());
        // The first release is the dropped press's; the next is the keyboard's.
        assert!(f.key(Scancode::Escape, false));
        assert!(!f.key(Scancode::Escape, false));
    }

    #[test]
    fn keeps_everything_else() {
        // Nothing sent by the controller: a real keyboard and mouse pass.
        let mut f = with(&[], 1.0);
        assert!(!f.key(Scancode::A, true) && !f.button(1, true) && !f.wheel());
        // No Valve controller open as a gamepad: its keys are the only input.
        let mut f = with(&[Sent::Key(Scancode::Escape.to_i32())], 1.0);
        f.update(false, 1.0);
        assert!(!f.key(Scancode::Escape, true));
        // Too old to be the same press.
        let mut f = with(&[Sent::Button(1)], 1.0);
        f.update(true, 2.0);
        assert!(!f.button(1, true));
    }

    /// Steam's click for the right trackpad's press: dropped with its release,
    /// before, during or just after the press, also when the Valve devices
    /// have sent keys before. A real mouse's click passes after it.
    #[test]
    fn right_trackpads_click_is_dropped() {
        for evdev_seen in [false, true] {
            let new = || SteamKbm { enabled: true, evdev_seen, ..Default::default() };
            // The click comes first: the finger is there already.
            let mut f = new();
            f.pad_touch(RIGHT, 0, Some(true), 1.0);
            f.update(true, 5.0);
            assert!(f.button(0, true) && f.left_held());
            f.pad_button(PAD_CLICK as i32, true, 5.0);
            assert!(f.button(0, false) && !f.left_held());
            // It comes after the press was let go.
            let mut f = new();
            f.pad_button(PAD_CLICK as i32, true, 1.0);
            f.pad_button(PAD_CLICK as i32, false, 1.1);
            f.update(true, 1.2);
            assert!(f.button(0, true));
            f.update(true, 3.0);
            assert!(f.button(0, false));
            assert!(!f.button(0, true));
        }
        // The left trackpad: as before, only what the Valve devices sent.
        let mut f = with(&[], 1.0);
        f.pad_touch(0, 0, Some(true), 1.0);
        assert!(!f.button(0, true));
    }

    /// The trackpad's pointer, and its roll after the finger is gone; then a
    /// real mouse's again.
    #[test]
    fn the_pointer_is_the_trackpads() {
        let mut f = SteamKbm { enabled: true, ..Default::default() };
        f.update(true, 1.0);
        assert!(!f.pointer());
        f.pad_touch(RIGHT, 0, Some(true), 1.0);
        assert!(f.pointer());
        f.pad_touch(RIGHT, 0, Some(false), 2.0);
        for t in [2.2, 2.4, 2.6] {
            f.update(true, t);
            assert!(f.pointer());
        }
        f.update(true, 3.0);
        assert!(!f.pointer());
    }

    #[test]
    fn by_time_when_the_devices_are_silent() {
        let mut f = SteamKbm { enabled: true, ..Default::default() };
        f.update(true, 1.0);
        // A key with no press on the controller: a keyboard.
        assert!(!f.key(Scancode::Escape, true));
        assert!(!f.key(Scancode::Escape, false));
        // B, then Esc from Steam: dropped, its release too.
        f.pad_button(1, true, 1.0);
        f.update(true, 1.05);
        assert!(f.key(Scancode::Escape, true));
        assert!(f.key(Scancode::Escape, false));
        f.pad_button(1, false, 1.1);
        // Long after: a keyboard again.
        f.update(true, 2.0);
        assert!(!f.key(Scancode::A, true));
        // A thumb resting on the left stick (a touch button) for seconds, the
        // stick pushed a little: Steam's arrow keys are dropped.
        f.pad_button(19, true, 2.0);
        f.update(true, 5.0);
        f.pad_axis(1, 9000, 5.0);
        f.update(true, 6.0);
        assert!(f.key(Scancode::Up, true));
        f.pad_axis(1, 0, 6.0);
        f.pad_button(19, false, 6.0);
        f.update(true, 7.0);
        assert!(!f.key(Scancode::Up, true));
        // A finger on a trackpad: the wheel and clicks it makes.
        f.pad_touch(0, 0, Some(true), 7.0);
        f.update(true, 9.0);
        assert!(f.wheel() && f.button(0, true));
        f.pad_touch(0, 0, Some(false), 9.0);
        f.update(true, 10.0);
        assert!(!f.wheel());
        // A trigger held: its click; the stick at rest doesn't count.
        f.pad_axis(5, 20000, 10.0);
        f.update(true, 12.0);
        assert!(f.button(1, true));
        f.pad_axis(5, 0, 12.0);
        f.pad_axis(0, 1200, 12.0);
        f.update(true, 13.0);
        assert!(!f.button(2, true));
    }
}
