//! The game's window (SDL2), with the small API the GLES layer expects
//! (the same shape as touchHLE's window, see gles/gles1_on_gl2.rs).

#[allow(dead_code)]
pub enum GLVersion {
    GLES11,
    GL21Compat,
}

pub struct GLContext(sdl2::video::GLContext);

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
    Key(sdl2::keyboard::Scancode, bool, bool),
    /// A controller button went down or up.
    Pad(sdl2::controller::Button, bool),
    /// A controller axis moved (-32768..32767; triggers 0..32767).
    Axis(sdl2::controller::Axis, i16),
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

pub struct Window {
    _sdl: sdl2::Sdl,
    video_ctx: sdl2::VideoSubsystem,
    window: sdl2::video::Window,
    events: sdl2::EventPump,
    /// None if SDL's game-controller subsystem didn't start.
    controllers: Option<sdl2::GameControllerSubsystem>,
    /// Open controllers (kept open so their events arrive).
    pads: Vec<sdl2::controller::GameController>,
    pub quit: bool,
    /// The Return key of an Alt+Enter: its key-up is not passed on either.
    alt_enter: Option<sdl2::keyboard::Scancode>,
    /// The mouse pointer is held in the window (`hold_pointer`), and whether
    /// the system's pointer is shown over it (None: never set).
    held: bool,
    cursor: Option<bool>,
    /// Windows: the window's place and size before it went full screen.
    windowed_rect: Option<(i32, i32, u32, u32)>,
}

/// The player's .ipa (main.rs): its icon is the window's.
pub static ICON_FROM: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// The window's icon: the .ipa's artwork (revs-analyze icon.rs), read from the
/// player's own .ipa at each start (the release holds nothing of the game).
fn set_icon(window: &mut sdl2::video::Window) {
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
    let surface = sdl2::surface::Surface::from_data(&mut px, SIZE, SIZE, SIZE * 4, sdl2::pixels::PixelFormatEnum::ABGR8888);
    match surface {
        Ok(s) => window.set_icon(&s),
        Err(e) => println!("window: no icon ({e})"),
    };
}

impl Window {
    /// A window of `w` x `h` pixels.
    /// A push-style 16-bit audio output (the run loop feeds it).
    pub fn open_audio(&self, rate: i32, channels: u8) -> Result<sdl2::audio::AudioQueue<i16>, String> {
        let audio = self._sdl.audio()?;
        let spec = sdl2::audio::AudioSpecDesired { freq: Some(rate), channels: Some(channels), samples: Some(1024) };
        let q = audio.open_queue::<i16, _>(None, &spec)?;
        q.resume();
        Ok(q)
    }

    pub fn new(title: &str, w: u32, h: u32) -> Result<Window, String> {
        // Controllers keep working while the window is in the background: with
        // two windows on one computer (Local Match), each player's pad drives
        // its own window whichever one has focus.
        sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        // Windows: the full screen's borderless window keeps a caption style
        // (SDL hides the frame), as SDL3 makes it in RE4 and RE:D. SDL2's
        // plain popup covering the screen is taken by Windows for a full
        // screen program: Snipping Tool's overlay stayed under it (user,
        // 2026-12-20).
        sdl2::hint::set("SDL_BORDERLESS_WINDOWED_STYLE", "1");
        let sdl = sdl2::init()?;
        let video_ctx = sdl.video()?;
        let player = PLAYER.get().copied().unwrap_or(1);
        let title = if player > 1 { format!("{title} - PLAYER {player}") } else { title.to_string() };
        // A split-screen child (split.rs) draws off screen for player 1's
        // window: its own window stays hidden and small, and it opens no
        // controllers (player 1 sends it its controller's events).
        let child = crate::split::child().is_some();
        let hidden = HIDDEN.get().copied().unwrap_or(false);
        let mut builder = video_ctx.window(&title, if child { 64 } else { w }, if child { 64 } else { h });
        builder.position_centered().opengl().allow_highdpi();
        let full = !child && !hidden && !WINDOWED.get().copied().unwrap_or(false);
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
        let events = sdl.event_pump()?;
        let controllers = if child { None } else { sdl.game_controller().ok() };
        let mut w = Window { _sdl: sdl, video_ctx, window, events, controllers, pads: Vec::new(), quit: false, alt_enter: None, held: false, cursor: None, windowed_rect: None };
        if full {
            w.toggle_fullscreen();
            w.window.show();
        }
        Ok(w)
    }

    pub fn create_gl_context(&self, version: GLVersion) -> Result<GLContext, String> {
        let attr = self.video_ctx.gl_attr();
        match version {
            GLVersion::GLES11 => {
                attr.set_context_version(1, 1);
                attr.set_context_profile(sdl2::video::GLProfile::GLES);
            }
            GLVersion::GL21Compat => {
                attr.set_context_version(2, 1);
                attr.set_context_profile(sdl2::video::GLProfile::Compatibility);
            }
        }
        self.window.gl_create_context().map(GLContext)
    }

    pub fn gl_get_proc_address(&self, procname: &str) -> *const std::ffi::c_void {
        self.video_ctx.gl_get_proc_address(procname) as *const _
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
        let (w, h) = self.window.drawable_size();
        (w, h.saturating_sub(self.over_top()))
    }

    /// Handles window events: returns mouse, keyboard and controller input.
    /// Controllers are opened as they are found (also when plugged in later).
    pub fn poll_events(&mut self) -> Vec<Input> {
        use sdl2::event::Event;
        use sdl2::keyboard::{Mod, Scancode};
        use sdl2::mouse::MouseButton;
        let mut out = Vec::new();
        let mut added = Vec::new();
        let mut toggle = false;
        let pad_ids: Vec<u32> = self.pads.iter().map(|p| p.instance_id()).collect();
        let wanted = |which: u32| match ONLY_PAD.get().copied().flatten() {
            None => true,
            Some(n) => pad_ids.iter().position(|&i| i == which) == Some(n),
        };
        // Split-screen: each controller's events go to the player it belongs
        // to (split.rs); the others' are sent to their copy of the game.
        // On the Match screen the others' presses join and leave.
        let mut attached: Vec<u32> = self.pads.iter().filter(|p| p.attached()).map(|p| p.instance_id()).collect();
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
                        if let Input::Pad(sdl2::controller::Button::A, true) = e {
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
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(0, x as f32, y as f32)),
                Event::MouseMotion { xrel, yrel, .. } if held => out.push(Input::MouseDelta(xrel as f32, yrel as f32)),
                Event::MouseMotion { mousestate, x, y, .. } if mousestate.left() => out.push(Input::Mouse(1, x as f32, y as f32)),
                Event::MouseMotion { x, y, .. } => out.push(Input::Hover(x as f32, y as f32)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(3, x as f32, y as f32)),
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(true)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(false)),
                Event::MouseWheel { y, direction, .. } if y != 0 => {
                    let flipped = direction == sdl2::mouse::MouseWheelDirection::Flipped;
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
                Event::Window { win_event: sdl2::event::WindowEvent::FocusGained, .. } => out.push(Input::Focus(true)),
                Event::Window { win_event: sdl2::event::WindowEvent::FocusLost, .. } => out.push(Input::Focus(false)),
                Event::ControllerDeviceAdded { which, .. } => added.push(which),
                Event::ControllerDeviceRemoved { which, .. } if pad_ids.contains(&which) => {
                    if let Some(i) = self.pads.iter().position(|p| p.instance_id() == which) {
                        println!("controller disconnected: {}", self.pads[i].name());
                        self.pads.remove(i);
                    }
                    if wanted(which) {
                        dropped(which, &mut out);
                    }
                }
                Event::ControllerButtonDown { button, which, .. } if wanted(which) => pad(which, Input::Pad(button, true), &mut out),
                Event::ControllerButtonUp { button, which, .. } if wanted(which) => pad(which, Input::Pad(button, false), &mut out),
                Event::ControllerAxisMotion { axis, value, which, .. } if wanted(which) => pad(which, Input::Axis(axis, value), &mut out),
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
                if let Ok(pad) = gc.open(which) {
                    println!("controller connected: {}", pad.name());
                    self.pads.push(pad);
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
            self._sdl.mouse().set_relative_mouse_mode(on);
            if !on && self.window.has_input_focus() {
                let (x, y, w, h) = self.picture();
                self._sdl.mouse().warp_mouse_in_window(&self.window, (x + w / 2.0) as i32, (y + h / 2.0) as i32);
                // The jump isn't a move of the hand.
                if let Ok(e) = self._sdl.event() {
                    e.flush_event(sdl2::event::EventType::MouseMotion);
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
        self.pads.iter().filter(|p| p.attached()).count()
    }

    /// The window's size in the units mouse events use.
    pub fn size(&self) -> (u32, u32) {
        self.window.size()
    }

    /// Size of the desktop the window is on (in pixels).
    pub fn desktop_size(&self) -> (u32, u32) {
        let i = self.window.display_index().unwrap_or(0);
        self.video_ctx.desktop_display_mode(i).map_or((960, 640), |m| (m.w as u32, m.h as u32))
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

    /// Full screen (borderless, desktop resolution) <-> a window.
    ///
    /// Windows: a borderless window one pixel taller than the screen (its top
    /// row above it), not SDL's "desktop" full screen: a GL window that covers
    /// the screen exactly is shown by the driver directly, past Windows'
    /// compositor, and screen recorders get about one frame a second.
    /// Elsewhere SDL's own.
    #[cfg(windows)]
    pub fn toggle_fullscreen(&mut self) {
        use sdl2::video::WindowPos::Positioned;
        if let Some((x, y, w, h)) = self.windowed_rect.take() {
            self.window.set_bordered(true);
            let _ = self.window.set_size(w, h);
            self.window.set_position(Positioned(x), Positioned(y));
            return;
        }
        let Ok(r) = self.window.display_index().and_then(|i| self.video_ctx.display_bounds(i)) else {
            println!("window: no display bounds, full screen switch skipped");
            return;
        };
        let ((x, y), (w, h)) = (self.window.position(), self.window.size());
        self.windowed_rect = Some((x, y, w, h));
        self.window.set_bordered(false);
        let _ = self.window.set_size(r.width(), r.height() + 1);
        self.window.set_position(Positioned(r.x()), Positioned(r.y() - 1));
    }

    #[cfg(not(windows))]
    pub fn toggle_fullscreen(&mut self) {
        use sdl2::video::FullscreenType;
        let to = if self.window.fullscreen_state() == FullscreenType::Off { FullscreenType::Desktop } else { FullscreenType::Off };
        if let Err(e) = self.window.set_fullscreen(to) {
            println!("window: full screen switch failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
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
