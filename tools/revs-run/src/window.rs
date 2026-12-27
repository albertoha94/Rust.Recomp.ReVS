//! The game's window (SDL3), with the small API the GLES layer expects
//! (the same shape as touchHLE's window, see gles/gles1_on_gl2.rs).
//!
//! The rest of the port doesn't see SDL: keys, buttons, axes and the sound
//! output come as this file's own types (`Scancode` is SDL's own).

pub use sdl3::keyboard::Scancode;

#[allow(dead_code)]
pub enum GLVersion {
    GLES11,
    GL21Compat,
}

pub struct GLContext(sdl3::video::GLContext);

impl GLContext {
    pub fn is_current(&self) -> bool {
        self.0.is_current()
    }
}

/// One input event from the window, keyboard or a game controller.
pub enum Input {
    /// Left mouse button: (phase 0 down / 1 move / 3 up, window x, y).
    Mouse(u32, f32, f32),
    /// Right mouse button down / up.
    RightMouse(bool),
    /// The mouse wheel turned: notches, positive away from the user.
    Wheel(i32),
    /// A key went down or up (key repeats are dropped); shift held.
    Key(Scancode, bool, bool),
    /// A controller button went down or up.
    Pad(Button, bool),
    /// A controller axis moved (-32768..32767; triggers 0..32767).
    Axis(Axis, i16),
    /// The mouse moved with no button held (window x, y).
    Hover(f32, f32),
    /// The mouse moved while it is held (`hold_pointer`): counts, right and
    /// down, without Windows' pointer acceleration.
    MouseDelta(f32, f32),
    /// A controller was connected (true) or disconnected (false).
    PadPlugged(bool),
    /// Split-screen: this player's controller dropped out / another one took
    /// its place (split.rs).
    PadLost,
    PadBack,
    /// The window got (true) or lost (false) the keyboard focus.
    Focus(bool),
}

/// Local Match player number of this window (`--player=N`, default 1).
pub static PLAYER: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
/// The only controller (index in connection order) that drives this window.
pub static ONLY_PAD: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
/// Start in a window instead of full screen (`--windowed`, test runs, Local
/// Match). Alt+Enter switches between the two at any time.
pub static WINDOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
/// The window is never shown (`--hidden`, test runs in the background): the
/// game still runs and draws, screenshots included.
pub static HIDDEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The picture's aspect ratio (landscape 480 x 320).
const ASPECT: f32 = 480.0 / 320.0;

/// The largest 3:2 rectangle centred in a `w` x `h` area (x, y, width,
/// height): the rest is black bars.
pub fn fit(w: u32, h: u32) -> (f32, f32, f32, f32) {
    let (w, h) = (w as f32, h as f32);
    let (vw, vh) = if w / h > ASPECT { (h * ASPECT, h) } else { (w, w / ASPECT) };
    ((w - vw) / 2.0, (h - vh) / 2.0, vw, vh)
}

/// A window's size at a display's scale (1.5 for 150 %).
fn zoomed(w: u32, h: u32, scale: f32) -> (u32, u32) {
    let s = |v: u32| (v as f32 * scale.clamp(1.0, 4.0)).round() as u32;
    (s(w), s(h))
}

pub struct Window {
    _sdl: sdl3::Sdl,
    video_ctx: sdl3::VideoSubsystem,
    window: sdl3::video::Window,
    events: sdl3::EventPump,
    /// None if SDL's gamepad subsystem didn't start.
    controllers: Option<sdl3::GamepadSubsystem>,
    /// Open controllers (kept open so their events arrive), with their SDL
    /// instance ids.
    pads: Vec<(u32, sdl3::gamepad::Gamepad)>,
    pub quit: bool,
    /// The Return key of an Alt+Enter: its key-up is not passed on either.
    alt_enter: Option<Scancode>,
    /// The mouse pointer is held in the window (`hold_pointer`), and whether
    /// the system's pointer is shown over it (None: never set).
    held: bool,
    cursor: Option<bool>,
    /// Windows: the window's place and size before it went full screen, and
    /// whether it was maximized.
    windowed_rect: Option<(i32, i32, u32, u32, bool)>,
}

/// The player's .ipa (main.rs): its icon is the window's.
pub static ICON_FROM: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// The window's icon: the .ipa's artwork (revs-analyze icon.rs), read from the
/// player's own .ipa at each start (the release holds nothing of the game).
fn set_icon(window: &mut sdl3::video::Window) {
    const SIZE: u32 = 64;
    let Some(ipa) = ICON_FROM.get() else { return };
    let pic = match revs_analyze::icon::artwork(ipa) {
        Ok(p) => p.scaled(SIZE),
        Err(e) => {
            println!("window: no icon ({e})");
            return;
        }
    };
    let mut px = pic.rgba;
    // (ABGR8888: R, G, B, A in memory on a little-endian PC.)
    let surface = sdl3::surface::Surface::from_data(&mut px, SIZE, SIZE, SIZE * 4, sdl3::pixels::PixelFormat::ABGR8888);
    match surface {
        Ok(s) => {
            window.set_icon(&s);
        }
        Err(e) => println!("window: no icon ({e})"),
    }
}

impl Window {
    /// A push-style 16-bit audio output (the run loop feeds it).
    pub fn open_audio(&self, rate: i32, channels: u8) -> Result<AudioOut, String> {
        AudioOut::open(&self._sdl, rate, channels)
    }

    /// A window of `w` x `h` pixels.
    pub fn new(title: &str, w: u32, h: u32) -> Result<Window, String> {
        // Controllers keep working while the window is in the background: with
        // two windows on one computer (Local Match), each player's pad drives
        // its own window whichever one has focus.
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        // As SDL2 had it, until the port knows these controllers (a Steam
        // Deck's own controls, an old Steam Controller): SDL3 reads them
        // itself, but Steam's desktop layout types keys for the same presses,
        // so one press would count twice. (A variable of the same name set in
        // the environment wins.)
        sdl3::hint::set("SDL_JOYSTICK_HIDAPI_STEAMDECK", "0");
        sdl3::hint::set("SDL_JOYSTICK_HIDAPI_STEAM", "0");
        // Linux: X11 (XWayland) first, as SDL2 did; SDL3 goes to Wayland by
        // itself on some desktops.
        #[cfg(target_os = "linux")]
        sdl3::hint::set("SDL_VIDEO_DRIVER", "x11,wayland");
        // (Windows: SDL3 gives the full screen's borderless window a caption
        // style with the frame hidden. A plain popup covering the screen is
        // taken by Windows for a full screen program, and Snipping Tool's
        // overlay stayed under it with SDL2 (user, 2026-12-20): keep SDL's
        // SDL_BORDERLESS_WINDOWED_STYLE on.)
        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let video_ctx = sdl.video().map_err(|e| e.to_string())?;
        let player = PLAYER.get().copied().unwrap_or(1);
        let title = if player > 1 { format!("{title} - PLAYER {player}") } else { title.to_string() };
        // A split-screen child (split.rs) draws off screen for player 1's
        // window: its own window stays hidden and small, and it opens no
        // controllers (player 1 sends it its controller's events).
        let child = crate::split::child().is_some();
        let hidden = HIDDEN.get().copied().unwrap_or(false);
        // Windows, display scale over 100 %: SDL3 sizes windows in the screen's
        // own pixels. As large as before to the eye (Windows enlarged SDL2's).
        let zoom = if cfg!(windows) && !child && !hidden { video_ctx.get_primary_display().and_then(|d| d.get_content_scale()).unwrap_or(1.0) } else { 1.0 };
        let (w, h) = if child { (64, 64) } else { zoomed(w, h, zoom) };
        let mut builder = video_ctx.window(&title, w, h);
        builder.position_centered().opengl().high_pixel_density();
        let full = !child && (!hidden || crate::settings::tested()) && !WINDOWED.get().copied().unwrap_or(false);
        if child || hidden {
            builder.hidden();
        } else {
            builder.resizable();
            if full {
                // Shown below, once it has its full-screen size.
                builder.hidden();
            }
        }
        let mut window = builder.build().map_err(|e| e.to_string())?;
        if !child {
            set_icon(&mut window);
        }
        let events = sdl.event_pump().map_err(|e| e.to_string())?;
        let controllers = if child { None } else { sdl.gamepad().ok() };
        let mut w = Window { _sdl: sdl, video_ctx, window, events, controllers, pads: Vec::new(), quit: false, alt_enter: None, held: false, cursor: None, windowed_rect: None };
        plug_pad::start();
        if full {
            w.toggle_fullscreen();
            if !hidden {
                w.window.show();
            }
        }
        Ok(w)
    }

    pub fn create_gl_context(&self, version: GLVersion) -> Result<GLContext, String> {
        let attr = self.video_ctx.gl_attr();
        match version {
            GLVersion::GLES11 => {
                attr.set_context_version(1, 1);
                attr.set_context_profile(sdl3::video::GLProfile::GLES);
            }
            GLVersion::GL21Compat => {
                attr.set_context_version(2, 1);
                attr.set_context_profile(sdl3::video::GLProfile::Compatibility);
            }
        }
        self.window.gl_create_context().map(GLContext).map_err(|e| e.to_string())
    }

    pub fn gl_get_proc_address(&self, procname: &str) -> *const std::ffi::c_void {
        self.video_ctx.gl_get_proc_address(procname).map_or(std::ptr::null(), |f| f as *const _)
    }

    /// # Safety
    /// The context must belong to this window.
    pub unsafe fn make_gl_context_current(&self, gl_ctx: &GLContext) {
        self.window.gl_make_current(&gl_ctx.0).unwrap();
    }

    pub fn swap_window(&self) {
        self.window.gl_swap_window();
    }

    /// Size of the drawable area in pixels.
    pub fn drawable_size(&self) -> (u32, u32) {
        let (w, h) = self.window.size_in_pixels();
        (w, h.saturating_sub(self.over_top()))
    }

    /// Handles window events: returns mouse, keyboard and controller input.
    /// Controllers are opened as they are found (also when plugged in later).
    pub fn poll_events(&mut self) -> Vec<Input> {
        use sdl3::event::{Event, WindowEvent};
        use sdl3::keyboard::Mod;
        use sdl3::mouse::MouseButton;
        plug_pad::run();
        let mut out = Vec::new();
        let mut added = Vec::new();
        let mut toggle = false;
        let pad_ids: Vec<u32> = self.pads.iter().map(|p| p.0).collect();
        let wanted = |which: u32| match ONLY_PAD.get().copied().flatten() {
            None => true,
            Some(n) => pad_ids.iter().position(|&i| i == which) == Some(n),
        };
        // Split-screen: each controller's events go to the player it belongs
        // to (split.rs); the others' are sent to their copy of the game.
        // On the Match screen the others' presses join and leave.
        let mut attached: Vec<u32> = self.pads.iter().filter(|p| p.1.connected()).map(|p| p.0).collect();
        attached.extend(crate::split::fake_ids());
        crate::split::note_attached(&attached);
        // A controller dropped out: its player hears of it (split-screen:
        // only they do, and nobody if it was a spare one).
        let dropped = |which: u32, out: &mut Vec<Input>| {
            match crate::split::pad_removed(which) {
                Some(true) => out.push(Input::PadLost),
                Some(false) => {}
                None => {}
            }
            let ids: Vec<u32> = if ONLY_PAD.get().copied().flatten().is_none() { pad_ids.clone() } else { Vec::new() };
            match crate::split::pad_lost(which, &[ids, crate::split::fake_ids()].concat()) {
                Some(1) => out.push(Input::PadLost),
                Some(p) => crate::split::forward(p, &Input::PadLost),
                None if crate::split::players() <= 1 => out.push(Input::PadPlugged(false)),
                None => {}
            }
        };
        let pad = |which: u32, e: Input, out: &mut Vec<Input>| {
            if crate::split::pad_before(which, &e) {
                return;
            }
            if crate::split::players() > 1 {
                let i = attached.iter().position(|&id| id == which).unwrap_or(0);
                match crate::split::owner(which, i, attached.len()) {
                    Some(1) => {}
                    Some(p) => {
                        crate::split::forward(p, &e);
                        return;
                    }
                    // Nobody's: its A takes the place of a controller that
                    // dropped out. Only that: the game doesn't get the press.
                    None => {
                        if let Input::Pad(Button::A, true) = e {
                            match crate::split::adopt(which) {
                                Some(1) => out.push(Input::PadBack),
                                Some(p) => crate::split::forward(p, &Input::PadBack),
                                None => crate::split::came_late(),
                            }
                        }
                        return;
                    }
                }
            }
            out.push(e);
        };
        let held = self.held && !self.unseen();
        for e in self.events.poll_iter() {
            match e {
                Event::Quit { .. } => self.quit = true,
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(0, x, y)),
                Event::MouseMotion { xrel, yrel, .. } if held => out.push(Input::MouseDelta(xrel, yrel)),
                Event::MouseMotion { mousestate, x, y, .. } if mousestate.left() => out.push(Input::Mouse(1, x, y)),
                Event::MouseMotion { x, y, .. } => out.push(Input::Hover(x, y)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(3, x, y)),
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(true)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(false)),
                Event::MouseWheel { integer_y: y, direction, .. } if y != 0 => {
                    let flipped = direction == sdl3::mouse::MouseWheelDirection::Flipped;
                    out.push(Input::Wheel(if flipped { -y } else { y }));
                }
                // Alt+Enter: full screen <-> window (not passed to the game).
                Event::KeyDown { scancode: Some(k @ (Scancode::Return | Scancode::KpEnter)), keymod, .. }
                    if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) =>
                {
                    if self.alt_enter.is_none() {
                        self.alt_enter = Some(k);
                        toggle = true;
                    }
                }
                Event::KeyUp { scancode: Some(k), .. } if self.alt_enter == Some(k) => self.alt_enter = None,
                Event::KeyDown { scancode: Some(k), repeat: false, keymod, .. } => {
                    out.push(Input::Key(k, true, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::KeyUp { scancode: Some(k), keymod, .. } => {
                    out.push(Input::Key(k, false, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::Window { win_event: WindowEvent::FocusGained, .. } => out.push(Input::Focus(true)),
                Event::Window { win_event: WindowEvent::FocusLost, .. } => out.push(Input::Focus(false)),
                Event::GamepadAdded { which, .. } => added.push(which),
                Event::GamepadRemoved { which, .. } if pad_ids.contains(&which.raw()) => {
                    let which = which.raw();
                    if let Some(i) = self.pads.iter().position(|p| p.0 == which) {
                        println!("controller disconnected: {}", self.pads[i].1.name().unwrap_or_default());
                        self.pads.remove(i);
                    }
                    if wanted(which) {
                        dropped(which, &mut out);
                    }
                }
                Event::GamepadButtonDown { button, which, .. } if wanted(which.raw()) => {
                    pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), true), &mut out)
                }
                Event::GamepadButtonUp { button, which, .. } if wanted(which.raw()) => {
                    pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), false), &mut out)
                }
                Event::GamepadAxisMotion { axis, value, which, .. } if wanted(which.raw()) => {
                    pad(which.raw(), Input::Axis(axis.into(), value), &mut out)
                }
                _ => {}
            }
        }
        for (which, e) in crate::split::scripted_pads() {
            match e {
                crate::split::FakePad::Event(e) => pad(which, e, &mut out),
                crate::split::FakePad::Drop => dropped(which, &mut out),
            }
        }
        // A split-screen child: player 1's input for it; player 1 gone: quit.
        if crate::split::child().is_some() && !crate::split::child_events(&mut out) {
            self.quit = true;
        }
        if toggle {
            self.toggle_fullscreen();
        }
        if let Some(gc) = &self.controllers {
            for which in added {
                // (Some are announced twice; a test run's own ones only.)
                if self.pads.iter().any(|p| p.0 == which.raw()) || !plug_pad::usable(which.raw()) {
                    continue;
                }
                if let Ok(pad) = gc.open(which) {
                    println!("controller connected: {}", pad.name().unwrap_or_default());
                    self.pads.push((which.raw(), pad));
                    out.push(Input::PadPlugged(true));
                }
            }
        }
        out
    }

    /// The window belongs to a run whose window is never shown (`--hidden`, a
    /// split-screen child): it must not touch the desktop's pointer.
    fn unseen(&self) -> bool {
        HIDDEN.get().copied().unwrap_or(false) || crate::split::child().is_some()
    }

    /// Shows or hides the system's mouse cursor over the window (the menus
    /// draw their own).
    pub fn show_cursor(&mut self, on: bool) {
        if self.cursor != Some(on) {
            self.cursor = Some(on);
            if !self.unseen() {
                self._sdl.mouse().show_cursor(on);
            }
        }
    }

    /// Holds the mouse pointer (during play), hidden, at the window's centre,
    /// where a click can't land on another window: SDL's relative mode, only
    /// its moves come in (`Input::MouseDelta`). Or lets it go: it comes back
    /// at the centre of the picture (player 1's part), or stays where it is
    /// once another window has the focus. `why` for the log. The system drops
    /// the hold too when the window loses the focus or closes. Never done for
    /// an unseen window (only logged): the mode is the whole desktop's.
    pub fn hold_pointer(&mut self, on: bool, why: &str) {
        if self.held == on {
            return;
        }
        self.held = on;
        println!("pointer: {} ({why}){}", if on { "held" } else { "let go" }, if self.unseen() { " [hidden window: not done]" } else { "" });
        if !self.unseen() {
            self._sdl.mouse().set_relative_mouse_mode(&self.window, on);
            if !on && self.window.has_input_focus() {
                let (x, y, w, h) = self.picture();
                self._sdl.mouse().warp_mouse_in_window(&self.window, (x + w / 2.0).trunc(), (y + h / 2.0).trunc());
                // The jump isn't a move of the hand.
                if let Ok(e) = self._sdl.event() {
                    e.flush_event(sdl3::event::EventType::MouseMotion);
                }
            }
        }
    }

    /// The window has the keyboard focus (an unseen one counts as focused).
    pub fn focused(&self) -> bool {
        self.unseen() || self.window.has_input_focus()
    }

    /// Controllers connected now.
    pub fn pad_count(&self) -> usize {
        self.pads.iter().filter(|p| p.1.connected()).count()
    }

    /// The window's size in the units mouse events use.
    pub fn size(&self) -> (u32, u32) {
        self.window.size()
    }

    /// Size of the desktop the window is on (in pixels).
    pub fn desktop_size(&self) -> (u32, u32) {
        self.window.get_display().and_then(|d| d.get_mode()).map_or((960, 640), |m| (m.w as u32, m.h as u32))
    }

    /// Where the picture is, in the units mouse events use (see `fit`).
    /// Split-screen: player 1's own part of the window.
    pub fn picture(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.window.size();
        let top = self.over_top();
        let h = h - top;
        let (x, y, pw, ph) = if crate::split::players() > 1 { crate::split::picture_of(1, w as f32, h as f32) } else { fit(w, h) };
        (x, y + top as f32, pw, ph)
    }

    /// Windows' full screen is on (`toggle_fullscreen`): the window's top row
    /// is above the screen.
    fn over_top(&self) -> u32 {
        self.windowed_rect.is_some() as u32
    }

    pub fn full_screen(&self) -> bool {
        if cfg!(windows) { self.windowed_rect.is_some() } else { self.window.fullscreen_state() != sdl3::video::FullscreenType::Off }
    }

    /// Full screen (borderless, desktop resolution) <-> a window.
    ///
    /// Windows: a borderless window one pixel taller than the screen (its top
    /// row above it), not SDL's "desktop" full screen: a GL window that covers
    /// the screen exactly is shown by the driver directly, past Windows'
    /// compositor, and screen recorders get about one frame a second.
    /// Elsewhere SDL's own.
    #[cfg(windows)]
    pub fn toggle_fullscreen(&mut self) {
        use sdl3::video::WindowPos::Positioned;
        if let Some((x, y, w, h, maximized)) = self.windowed_rect.take() {
            self.window.set_bordered(true);
            let _ = self.window.set_size(w, h);
            self.window.set_position(Positioned(x), Positioned(y));
            if maximized {
                self.window.maximize();
            }
            return;
        }
        let Ok(r) = self.window.get_display().and_then(|d| d.get_bounds()) else {
            println!("window: no display bounds, full screen switch skipped");
            return;
        };
        // (SDL3 neither moves nor sizes a maximized window.)
        let maximized = self.window.is_maximized();
        if maximized {
            self.window.restore();
        }
        let ((x, y), (w, h)) = (self.window.position(), self.window.size());
        self.windowed_rect = Some((x, y, w, h, maximized));
        self.window.set_bordered(false);
        let _ = self.window.set_size(r.width(), r.height() + 1);
        self.window.set_position(Positioned(r.x()), Positioned(r.y() - 1));
    }

    #[cfg(not(windows))]
    pub fn toggle_fullscreen(&mut self) {
        // (At the desktop's resolution: no other mode was asked for.)
        let on = self.window.fullscreen_state() == sdl3::video::FullscreenType::Off;
        if let Err(e) = self.window.set_fullscreen(on) {
            println!("window: full screen switch failed: {e}");
        }
    }
}

/// A controller button, named by the label printed on it (as SDL2 did):
/// A confirms on every controller, whichever side of the pad it is on
/// (Nintendo's A is the right one). In SDL's order (`plug_pad`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Button {
    A,
    B,
    X,
    Y,
    Back,
    Guide,
    Start,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    /// Any other one (paddles, a PS5 touchpad's press): not used.
    Misc,
}

/// Their names in SDL's mapping strings: tests (`--key=..:Pad:a`, `REVS_PADS`)
/// and the lines a split-screen child reads (split.rs).
const BUTTONS: [(Button, &str); 16] = [
    (Button::A, "a"),
    (Button::B, "b"),
    (Button::X, "x"),
    (Button::Y, "y"),
    (Button::Back, "back"),
    (Button::Guide, "guide"),
    (Button::Start, "start"),
    (Button::LeftStick, "leftstick"),
    (Button::RightStick, "rightstick"),
    (Button::LeftShoulder, "leftshoulder"),
    (Button::RightShoulder, "rightshoulder"),
    (Button::DPadUp, "dpup"),
    (Button::DPadDown, "dpdown"),
    (Button::DPadLeft, "dpleft"),
    (Button::DPadRight, "dpright"),
    (Button::Misc, "misc1"),
];

impl Button {
    pub fn from_string(s: &str) -> Option<Button> {
        BUTTONS.iter().find(|b| b.1 == s).map(|b| b.0)
    }

    pub fn string(self) -> &'static str {
        BUTTONS[self as usize].1
    }

    /// By place, Xbox style (south = A).
    fn from_place(b: sdl3::gamepad::Button) -> Button {
        use sdl3::gamepad::Button as P;
        match b {
            P::South => Button::A,
            P::East => Button::B,
            P::West => Button::X,
            P::North => Button::Y,
            P::Back => Button::Back,
            P::Guide => Button::Guide,
            P::Start => Button::Start,
            P::LeftStick => Button::LeftStick,
            P::RightStick => Button::RightStick,
            P::LeftShoulder => Button::LeftShoulder,
            P::RightShoulder => Button::RightShoulder,
            P::DPadUp => Button::DPadUp,
            P::DPadDown => Button::DPadDown,
            P::DPadLeft => Button::DPadLeft,
            P::DPadRight => Button::DPadRight,
            _ => Button::Misc,
        }
    }
}

/// Button `b` of controller `which`, by its printed label: SDL3 names the face
/// buttons by place.
fn label(pads: &[(u32, sdl3::gamepad::Gamepad)], which: u32, b: sdl3::gamepad::Button) -> Button {
    use sdl3::gamepad::{Button as P, ButtonLabel as L};
    if let (P::South | P::East | P::West | P::North, Some(p)) = (b, pads.iter().find(|p| p.0 == which)) {
        match p.1.button_label_for_gamepad_type(b) {
            L::A | L::Cross => return Button::A,
            L::B | L::Circle => return Button::B,
            L::X | L::Square => return Button::X,
            L::Y | L::Triangle => return Button::Y,
            L::Unknown => {}
        }
    }
    Button::from_place(b)
}

/// A controller axis (-32768..32767; triggers 0..32767), in SDL's order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    TriggerLeft,
    TriggerRight,
}

/// Their names in SDL's mapping strings (as `BUTTONS`).
const AXES: [(Axis, &str); 6] = [
    (Axis::LeftX, "leftx"),
    (Axis::LeftY, "lefty"),
    (Axis::RightX, "rightx"),
    (Axis::RightY, "righty"),
    (Axis::TriggerLeft, "lefttrigger"),
    (Axis::TriggerRight, "righttrigger"),
];

impl Axis {
    pub fn from_string(s: &str) -> Option<Axis> {
        AXES.iter().find(|a| a.1 == s).map(|a| a.0)
    }

    pub fn string(self) -> &'static str {
        AXES[self as usize].1
    }
}

impl From<sdl3::gamepad::Axis> for Axis {
    fn from(a: sdl3::gamepad::Axis) -> Axis {
        use sdl3::gamepad::Axis as P;
        match a {
            P::LeftX => Axis::LeftX,
            P::LeftY => Axis::LeftY,
            P::RightX => Axis::RightX,
            P::RightY => Axis::RightY,
            P::TriggerLeft => Axis::TriggerLeft,
            P::TriggerRight => Axis::TriggerRight,
        }
    }
}

/// A push-style 16-bit audio output: an SDL3 audio stream on the default
/// device (what SDL2's audio queue was). It follows the system's default
/// device when that changes.
pub struct AudioOut {
    stream: *mut sdl3::sys::audio::SDL_AudioStream,
    _audio: sdl3::AudioSubsystem,
}

impl AudioOut {
    fn open(sdl: &sdl3::Sdl, rate: i32, channels: u8) -> Result<AudioOut, String> {
        use sdl3::sys::audio as a;
        let audio = sdl.audio().map_err(|e| e.to_string())?;
        let spec = a::SDL_AudioSpec { format: a::SDL_AUDIO_S16, channels: channels as i32, freq: rate };
        // SAFETY: `spec` outlives the call; no callback.
        let stream = unsafe { a::SDL_OpenAudioDeviceStream(a::SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, None, std::ptr::null_mut()) };
        if stream.is_null() {
            return Err(sdl3::get_error().to_string());
        }
        // SAFETY: the stream was just opened (paused).
        unsafe { a::SDL_ResumeAudioStreamDevice(stream) };
        Ok(AudioOut { stream, _audio: audio })
    }

    /// Bytes queued and not played yet.
    pub fn size(&self) -> u32 {
        // SAFETY: open until `drop`.
        unsafe { sdl3::sys::audio::SDL_GetAudioStreamQueued(self.stream) }.max(0) as u32
    }

    /// Adds samples (interleaved) to the end of the queue.
    pub fn queue_audio(&self, data: &[i16]) -> bool {
        // SAFETY: open until `drop`; SDL copies the samples.
        unsafe { sdl3::sys::audio::SDL_PutAudioStreamData(self.stream, data.as_ptr().cast(), std::mem::size_of_val(data) as i32) }
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        // SAFETY: not used after this; it closes its device too.
        unsafe { sdl3::sys::audio::SDL_DestroyAudioStream(self.stream) };
    }
}

/// `REVS_PLUG_PAD=KIND[,KIND...]` (tests; `xbox`, `ps5`, `switch`): SDL's
/// virtual controllers, plugged in two seconds after the window opened as real
/// ones are, and no real one is used. `REVS_PADS=F:N:EVENT` drives number N
/// through SDL (its driver, mapping and labels), so the names mean the
/// button's PLACE there: `a` is the bottom one (B on a Switch controller).
/// `drop` unplugs it.
pub mod plug_pad {
    use super::{Axis, Button};
    use sdl3::sys::joystick as j;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    struct Plugged {
        kinds: Vec<String>,
        /// When the window opened.
        since: Option<Instant>,
        /// Their joystick ids, once plugged in.
        ids: Vec<u32>,
    }
    static PADS: Mutex<Plugged> = Mutex::new(Plugged { kinds: Vec::new(), since: None, ids: Vec::new() });

    /// The window is open.
    pub(super) fn start() {
        let kinds = std::env::var("REVS_PLUG_PAD").unwrap_or_default();
        let on = crate::split::child().is_none();
        let mut p = PADS.lock().unwrap();
        p.kinds = kinds.split(',').filter(|k| on && !k.is_empty()).map(str::to_string).collect();
        p.since = Some(Instant::now());
    }

    /// Every pass: plugs them in once it is time.
    pub(super) fn run() {
        let mut p = PADS.lock().unwrap();
        if p.ids.len() == p.kinds.len() || p.since.is_none_or(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        p.ids = p.kinds.iter().map(|k| plug(k)).collect();
    }

    fn plug(kind: &str) -> u32 {
        let mut d = j::SDL_VirtualJoystickDesc::new();
        let (name, ids) = match kind {
            "switch" => (c"Nintendo Switch Pro Controller", (0x057e, 0x2009)),
            "ps5" => (c"DualSense Wireless Controller", (0x054c, 0x0ce6)),
            _ => (c"Xbox Series X Controller", (0x045e, 0x0b12)),
        };
        d.r#type = j::SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16;
        d.name = name.as_ptr();
        (d.vendor_id, d.product_id) = ids;
        (d.naxes, d.axis_mask) = (6, (1 << 6) - 1);
        (d.nbuttons, d.button_mask) = (15, (1 << 15) - 1);
        // SAFETY: SDL copies the description; its name is static.
        let id = unsafe { j::SDL_AttachVirtualJoystick(&d) }.0;
        println!("REVS_PLUG_PAD: {kind} controller plugged in (joystick {id})");
        id
    }

    /// Controller `id` may be opened: any, or only the plugged ones.
    pub(super) fn usable(id: u32) -> bool {
        let p = PADS.lock().unwrap();
        p.kinds.is_empty() || p.ids.contains(&id)
    }

    /// `REVS_PADS`' event `e` for controller `n` (from 1): true if it is a
    /// plugged one and SDL got it.
    pub fn send(n: u32, e: &str) -> bool {
        let p = PADS.lock().unwrap();
        let Some(&id) = (n as usize).checked_sub(1).and_then(|i| p.ids.get(i)) else { return false };
        let id = j::SDL_JoystickID(id);
        // SAFETY: SDL checks the id, the joystick and the numbers.
        unsafe {
            if e == "drop" {
                return j::SDL_DetachVirtualJoystick(id);
            }
            let pad = j::SDL_GetJoystickFromID(id);
            if let Some((a, v)) = e.split_once('=') {
                let (Some(a), Ok(v)) = (Axis::from_string(a), v.parse::<f32>()) else { return false };
                // (At rest a trigger's axis is at its lowest value.)
                let v = if matches!(a, Axis::TriggerLeft | Axis::TriggerRight) { v * 2.0 - 1.0 } else { v };
                return j::SDL_SetJoystickVirtualAxis(pad, a as i32, (v.clamp(-1.0, 1.0) * 32767.0) as i16);
            }
            let (name, down) = e.split_at(e.len().saturating_sub(1));
            Button::from_string(name).is_some_and(|b| j::SDL_SetJoystickVirtualButton(pad, b as i32, down == "+"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Axis, Button};

    /// The names go through a split-screen child's stdin and the test scripts.
    #[test]
    fn button_and_axis_names() {
        for (i, (b, name)) in super::BUTTONS.into_iter().enumerate() {
            assert_eq!((b as usize, b.string(), Button::from_string(name)), (i, name, Some(b)));
        }
        for (i, (a, name)) in super::AXES.into_iter().enumerate() {
            assert_eq!((a as usize, a.string(), Axis::from_string(name)), (i, name, Some(a)));
        }
        assert_eq!(Button::from_string("A"), None);
    }

    /// `plug_pad` hands a button's or an axis's number to SDL.
    #[test]
    fn buttons_and_axes_in_sdl_order() {
        use sdl3::gamepad::{Axis as A, Button as P};
        let places = [
            P::South, P::East, P::West, P::North, P::Back, P::Guide, P::Start, P::LeftStick, P::RightStick, P::LeftShoulder,
            P::RightShoulder, P::DPadUp, P::DPadDown, P::DPadLeft, P::DPadRight, P::Misc1,
        ];
        for (i, p) in places.into_iter().enumerate() {
            assert_eq!((p as usize, Button::from_place(p) as usize), (i, i));
        }
        assert_eq!(Button::from_place(P::Touchpad), Button::Misc);
        for (i, a) in [A::LeftX, A::LeftY, A::RightX, A::RightY, A::TriggerLeft, A::TriggerRight].into_iter().enumerate() {
            assert_eq!((a as usize, Axis::from(a) as usize), (i, i));
        }
    }

    #[test]
    fn window_on_a_scaled_display() {
        assert_eq!(super::zoomed(960, 640, 1.0), (960, 640));
        assert_eq!(super::zoomed(960, 640, 1.5), (1440, 960));
        assert_eq!(super::zoomed(960, 640, 0.0), (960, 640));
    }

    /// The keys' names in test scripts, as SDL2 had them.
    #[test]
    fn key_names() {
        use super::Scancode as K;
        for (name, k) in [("W", K::W), ("1", K::_1), ("Return", K::Return), ("Escape", K::Escape), ("Tab", K::Tab), ("Left Shift", K::LShift), ("Keypad Enter", K::KpEnter), ("F1", K::F1), ("Backspace", K::Backspace)] {
            assert_eq!((K::from_name(name), k.name()), (Some(k), name));
        }
    }

    #[test]
    fn picture_keeps_3_2() {
        assert_eq!(super::fit(960, 640), (0.0, 0.0, 960.0, 640.0));
        // 16:9 screen: bars left and right.
        assert_eq!(super::fit(1920, 1080), (150.0, 0.0, 1620.0, 1080.0));
        // 4:3 screen: bars top and bottom.
        let (x, y, w, h) = super::fit(1600, 1200);
        assert_eq!((x, w), (0.0, 1600.0));
        assert!((y - 66.667).abs() < 0.01 && (h - 1066.667).abs() < 0.01);
    }

    #[test]
    fn scale_from_desktop() {
        use crate::gfx::auto_scale;
        assert_eq!(auto_scale(1920, 1080), 4);
        assert_eq!(auto_scale(2560, 1440), 5);
        assert_eq!(auto_scale(3840, 2160), 7);
        assert_eq!(auto_scale(1280, 720), 3);
    }
}
