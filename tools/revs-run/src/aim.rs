//! Mouse aim: the aim goes as far as the mouse moved, however fast it moved
//! (the same way as in the RE4 port).
//!
//! input.rs adds up the mouse's counts while the mouse aims (`add`). At the
//! start of each player step (`GM_CtrlMain_Player::Main_Mission`, 20 a second)
//! `step` uses them all, turning the aim angles the game itself keeps. The
//! virtual stick isn't involved: it turns at a speed, with a top speed.
//!
//! - Gun, grenades and knife. `_Set_AimMainRot` (0x13ed24) is what the stick
//!   goes through. The yaw is the player object's +0xa4 (65536 a turn, more is
//!   left), set with `GM_ObjBase::Set_TurnY`. The pitch is the character
//!   handler's +0x150 (0 to 65536, 32768 level, more is up): it blends the
//!   pose between aiming down and up. The weapon is in the hands of that pose,
//!   the laser and the shot leave from the weapon.
//! - Scope (Rocket Launcher). `_State_AtkAimScope` (0x146cd0) turns the scope
//!   camera's pitch (+0x0, more is down) and yaw (+0x4), and makes the two
//!   above from them.
//!
//! The camera makes the turn in the same step, so does the line of a shot
//! fired in it, and interp.rs blends the turn as a turn, however big it is.
//! The game's lock-on (its option "Auto-aim function") doesn't start while the
//! mouse moves, nor in the half second after.
//!
//! REVS_AIMLOG=1 prints the aim at the start of every player step.

use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

/// Degrees the aim turns per mouse count, at the aim speed "Normal" and with
/// no zoom. The one number to tune (0.04: 9000 counts for a full turn, 28.6 cm
/// at 800 DPI; RE4's).
const DEGREES_PER_COUNT: f32 = 0.04;

/// The game's angle units in a degree (65536 a turn).
pub const UNITS: f32 = 65536.0 / 360.0;
/// The gun's pitch: its units per angle unit (the camera's pitch is a third
/// of it), and its end, the game's own limit.
const GUN_PITCH: f32 = 3.0;
const GUN_PITCH_MAX: f32 = 65536.0;
/// The scope's pitch limit up and down (the game's), and the field of view
/// without zoom: a zoomed scope turns finer by the ratio, as with the stick.
/// (This game's only scope, the Rocket Launcher's, always has 45.)
const SCOPE_PITCH_MAX: f32 = 15984.0;
const SCOPE_FOV: f32 = 45.0;
/// The gun's pitch over level for the scope's (`_State_AtkAimScope`, 0x147060).
const SCOPE_TO_GUN: f32 = 2.0;

/// `GM_CtrlMain_Player`: the character handler, the laser, the turn speeds of
/// the five aim speeds (ints, yaw), has a scope, stays in the scope while firing.
const HANDLER: u32 = 0x0;
const LASER: u32 = 0x4;
const TURN_SPEEDS: u32 = 0xbc;
const HAS_SCOPE: u32 = 0x94;
const FIRES_IN_SCOPE: u32 = 0x95;
/// The laser: it reached another character than before. The aim state
/// (`_State_AtkAimM`, 0x1487ec) starts the lock-on on it.
const LASER_NEW: u32 = 0x10;
/// The handler: the player object, the pitch, the script that blends the pose.
const OBJECT: u32 = 0x140;
const PITCH: u32 = 0x150;
const POSE: u32 = 0x170;
/// The object: its matrix (the position at +0x30 of it), position, yaw, and a
/// turn under way (`Set_StaTurn`: on, the yaw it started from).
const MATRIX: u32 = 0x4;
const POSITION: u32 = 0x88;
/// The place the game puts into the matrix (`GM_Obj_ChBase::Set_Transform`):
/// the position, less the character's height over the ground (+0x3b4: 1000).
const PLACE: u32 = 0x94;
const YAW: u32 = 0xa4;
const TURNING: u32 = 0x1cf;
const TURN_FROM: u32 = 0x1dc;
/// The object's weapon (`GM_Obj_Eqp_Weapon`), and its line: direction, muzzle,
/// the point behind it shots start from. These points are in the units of
/// POSITION; the weapon's matrix and the camera are in those of MATRIX, 256
/// times bigger.
const WEAPON: u32 = 0x414;
const LINE_DIR: u32 = 0x270;
const LINE_MUZZLE: u32 = 0x27c;
const LINE_START: u32 = 0x288;
/// `GM_CtrlMain`: the cameras; of them, the one that draws (pitch, yaw,
/// position), its mover (where it started: the same three; the way from there
/// to its place) and the scope's (pitch, yaw, field of view).
const CAMERAS: u32 = 0x40;
const CAMERA: u32 = 0x14;
const CAM_PITCH: u32 = 0x10;
const CAM_YAW: u32 = 0x14;
const CAM_AT: u32 = 0x1c;
/// The direction it looks in; a shot through the scope takes it (0x14733c).
const CAM_LOOK: u32 = 0x28;
const MOVER: u32 = 0x18;
const MOVE_PITCH: u32 = 0x4;
const MOVE_AT: u32 = 0x10;
const MOVE_LEFT: u32 = 0x2c;
const SCOPE_CAM: u32 = 0x1c;
const SCOPE_YAW: u32 = 0x4;
const SCOPE_CAM_FOV: u32 = 0x1c;
/// `BioVS_UserData` (a static object): the Firearm Aim Speed (0-4, 2 is
/// Normal) and Inverted Controls, as chosen in the options.
const USER_SPEED: u32 = 0x38f56c + 0x4;
const USER_INVERTED: u32 = 0x38f56c + 0x8;

/// Units of POSITION in one of the drawn matrices' (interp.rs).
const DRAWN: f32 = 256.0;

/// `GM_ObjBase::Set_TurnY(float)`; it leaves the matrix without its position,
/// which `ERP_CalcMtx::Set_Translate` puts back.
const SET_TURN_Y: u32 = 0xf8d60;
const SET_TRANSLATE: u32 = 0x17ac4;
/// `GM_Ctrl_ObjScriptCh::Set_BlendEntryAct(long, long, float)`: the pose
/// between two of the aim's; `_Change_State(short)`.
const SET_BLEND: u32 = 0x112a54;
const CHANGE_STATE: u32 = 0x13b5c8;

/// `GM_Ctrl_ObjScriptCh::_Cmd_Ch_AtkWep`: a weapon's shot, worked out along
/// its line; the script's +0x22c is who shoots.
pub const SHOT: u32 = 0x116668;
const SCRIPT_OBJECT: u32 = 0x22c;

/// Player states: aiming, scope, lock-on, firing (player.rs).
const AIM: u16 = 2;
const SCOPE: u16 = 4;
const LOCKED: u16 = 5;
const FIRE: u16 = 6;

/// Counts not used yet (right, down).
static COUNTS: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));
/// Player steps until the lock-on may start again: a hand moving slowly skips
/// steps, and the game would take the aim over in each gap.
static MOUSE_HOLDS: AtomicU32 = AtomicU32::new(0);
const HOLD_STEPS: u32 = 10;
/// The mouse turned the aim last, not the stick (or W A S D): no lock-on, also
/// with a still hand.
static MOUSE_AIMS: AtomicBool = AtomicBool::new(false);
/// `GM_CtrlLyt_Input`'s held word: the stick's four directions.
const INPUT_HELD: u32 = 0x39299c + 0x28;
const STICK: u32 = 0xf;
/// The mouse's turns the weapon's model doesn't show yet (`fire`).
static UNSEEN: Mutex<Unseen> = Mutex::new(Unseen { obj: 0, left: 0.0, up: 0.0, step: 0.0, pitch: (0.0, 0.0) });

#[derive(Clone, Copy)]
struct Unseen {
    /// The player's object.
    obj: u32,
    left: f32,
    up: f32,
    /// This step's part of `left`.
    step: f32,
    /// The pitch before and after this step.
    pitch: (f32, f32),
}

/// What an aiming step writes to: the handler, the object, the cameras: the
/// one that draws, its mover, the scope's.
struct Parts {
    handler: u32,
    obj: u32,
    cam: u32,
    mover: u32,
    scope: u32,
}

/// None if any of them isn't there (a match starting or ending): nothing is
/// read or written then.
fn parts(h: &Host, p: u32, main: u32) -> Option<Parts> {
    let at = |a: u32, o: u32| Some(h.rd32(a + o)).filter(|&v| v != 0);
    if p == 0 || main == 0 {
        return None;
    }
    let handler = at(p, HANDLER)?;
    let cameras = at(main, CAMERAS)?;
    Some(Parts {
        handler,
        obj: at(handler, OBJECT)?,
        cam: at(cameras, CAMERA)?,
        mover: at(cameras, MOVER)?,
        scope: at(cameras, SCOPE_CAM)?,
    })
}

/// The mouse moved by these counts while it aims.
pub fn add(dx: f32, dy: f32) {
    let mut c = COUNTS.lock().unwrap();
    c.0 += dx;
    c.1 += dy;
}

/// The mouse doesn't aim (any more): counts not used yet are forgotten.
pub fn clear() {
    *COUNTS.lock().unwrap() = (0.0, 0.0);
}

/// Counts as angles (the game's units, left and up): `speed` is the aim
/// speed's part of "Normal", `fov` the scope's field of view.
fn angles((dx, dy): (f32, f32), speed: f32, fov: f32) -> (f32, f32) {
    let k = DEGREES_PER_COUNT * UNITS * speed * fov / SCOPE_FOV;
    (-dx * k, -dy * k)
}

/// A yaw back in -32768..32768, as the game keeps it.
fn wrap(a: f32) -> f32 {
    (a + 32768.0).rem_euclid(65536.0) - 32768.0
}

/// Where a point (x, z) at `from` the player goes when the player turns by
/// `yaw` units.
pub fn around((x, z): (f32, f32), yaw: f32) -> (f32, f32) {
    let (s, c) = (yaw / UNITS).to_radians().sin_cos();
    (x * c + z * s, z * c - x * s)
}

/// The pose for a pitch: the numbers `_Set_AimMainRot` gives `SET_BLEND` below
/// level and from level up.
fn pose(pitch: f32) -> (u32, u32, f32) {
    let k = pitch / GUN_PITCH_MAX;
    if k >= 0.5 { (0, 2, (k - 0.5) * 2.0) } else { (2, 1, k * 2.0) }
}

fn rf(h: &Host, a: u32) -> f32 {
    f32::from_bits(h.rd32(a))
}

fn wf(h: &Host, a: u32, v: f32) {
    h.wr32(a, v.to_bits());
}

/// The Firearm Aim Speed chosen in the options, as a part of "Normal": the
/// game's own table (1/3, 1/2, 1, 2, 3). For the knife too, so the same move
/// of the hand is the same turn.
fn speed(h: &Host, p: u32) -> f32 {
    let of = |i: u32| h.rd32(p + TURN_SPEEDS + 4 * i) as i32 as f32;
    let chosen = h.rd8(USER_SPEED).min(4) as u32;
    if of(2) > 0.0 && of(chosen) > 0.0 {
        of(chosen) / of(2)
    } else {
        1.0
    }
}

/// At the start of a player step: `p` the player (`GM_CtrlMain_Player`),
/// `main` the `GM_CtrlMain`, `state` the player's state. Uses the counts so
/// far; outside the aiming states (raising or lowering the weapon, reloading,
/// a dodge, hit, grabbed) the game doesn't let the aim turn, and they are
/// forgotten.
pub fn step(h: &Host, c: &mut Cpu, frame: u64, p: u32, main: u32, state: u16) {
    let parts = parts(h, p, main);
    if logging() {
        if let Some(t) = &parts {
            log(h, frame, p, t, state);
        }
    }
    let counts = std::mem::take(&mut *COUNTS.lock().unwrap());
    let turns = counts != (0.0, 0.0) && matches!(state, AIM | SCOPE | LOCKED | FIRE);
    let holds = if turns { HOLD_STEPS } else { MOUSE_HOLDS.load(Ordering::Relaxed).saturating_sub(1) };
    MOUSE_HOLDS.store(holds, Ordering::Relaxed);
    if turns {
        MOUSE_AIMS.store(true, Ordering::Relaxed);
    } else if matches!(state, AIM | SCOPE | LOCKED | FIRE) && h.rd32(INPUT_HELD) & STICK != 0 {
        MOUSE_AIMS.store(false, Ordering::Relaxed);
    }
    let holds = holds > 0 || MOUSE_AIMS.load(Ordering::Relaxed);
    {
        let mut u = UNSEEN.lock().unwrap();
        *u = Unseen { left: u.step * crate::interp::unseen(), up: 0.0, step: 0.0, ..*u };
    }
    let Some(Parts { handler, obj, cam, mover, scope }) = parts else { return };
    let laser = h.rd32(p + LASER);
    if holds && laser != 0 && h.rd8(laser + LASER_NEW) != 0 {
        h.wr8(laser + LASER_NEW, 0);
        if logging() {
            println!("aim: lock-on skipped, the mouse has the aim");
        }
    }
    if !turns {
        if state == AIM {
            turn_weapon_place(h, obj);
        }
        return;
    }
    // The mouse takes the aim back from the lock-on, as the game ends it.
    if state == LOCKED {
        crate::guest_call(c, CHANGE_STATE, &[p, AIM as u32]);
    }
    // Through the scope; the step that goes to it; a shot that stays in it.
    let scoped = match state {
        SCOPE => true,
        FIRE => h.rd8(p + FIRES_IN_SCOPE) != 0,
        _ => h.rd8(p + HAS_SCOPE) != 0,
    };
    let fov = if scoped { rf(h, scope + SCOPE_CAM_FOV) } else { SCOPE_FOV };
    let (left, mut up) = angles(counts, speed(h, p), fov);
    if h.rd8(USER_INVERTED) != 0 {
        up = -up;
    }
    let at = std::array::from_fn(|i| rf(h, obj + POSITION + 4 * i as u32) / DRAWN);
    if scoped {
        let was = rf(h, scope);
        let pitch = (was - up).clamp(-SCOPE_PITCH_MAX, SCOPE_PITCH_MAX);
        wf(h, scope, pitch);
        wf(h, scope + SCOPE_YAW, wrap(rf(h, scope + SCOPE_YAW) + left));
        // A shot in this step goes where the camera looks, which the game
        // turns later in the step.
        // So does the body: the game sets it from the scope later too, but
        // not in the step of a shot, and the view went back to where the
        // turn began while the rocket launcher kicked.
        if state == SCOPE {
            turn_line(h, cam + CAM_LOOK, left, was - pitch);
        }
        turn_body(h, c, obj, left);
        if state == SCOPE {
            set_pitch(h, c, handler, GUN_PITCH_MAX / 2.0 - SCOPE_TO_GUN * pitch);
        }
        crate::interp::turned(left, was - pitch, at);
        return;
    }

    turn_body(h, c, obj, left);
    let was = rf(h, handler + PITCH);
    let pitch = set_pitch(h, c, handler, was + up * GUN_PITCH);
    let up = (pitch - was) / GUN_PITCH;
    {
        let mut u = UNSEEN.lock().unwrap();
        *u = Unseen { obj, left: u.left + left, up, step: left, pitch: (was, pitch) };
    }
    turn_weapon_place(h, obj);
    turn_camera(h, cam, mover, obj, left, up);
    crate::interp::turned(left, up, at);
}

/// Turns the player's body to the left. Its matrix keeps its place: during a
/// shot the game hangs the camera on it, and `POSITION` (as `Main_StaTurn`
/// puts it there) is 1000 higher: the camera went up or down by 4 of the drawn
/// units and back whenever the mouse moved in some steps of a shot.
fn turn_body(h: &Host, c: &mut Cpu, obj: u32, left: f32) {
    let yaw = wrap(rf(h, obj + YAW) + left);
    crate::guest_call(c, SET_TURN_Y, &[obj, yaw.to_bits()]);
    crate::guest_call(c, SET_TRANSLATE, &[obj + MATRIX, obj + PLACE]);
    if h.rd8(obj + TURNING) != 0 {
        wf(h, obj + TURN_FROM, rf(h, obj + TURN_FROM) + left);
    }
}

/// Raises the weapon to this pitch, inside the game's limits: the pitch it has now.
fn set_pitch(h: &Host, c: &mut Cpu, handler: u32, pitch: f32) -> f32 {
    let pitch = pitch.clamp(0.0, GUN_PITCH_MAX);
    wf(h, handler + PITCH, pitch);
    let (from, to, part) = pose(pitch);
    crate::guest_call(c, SET_BLEND, &[h.rd32(handler + POSE), from, to, part.to_bits()]);
    pitch
}

/// A shot is worked out (`SHOT`; `script` is the script of the one who
/// shoots), in the same step as a turn. The game takes the shot's line from
/// the weapon, which is where the last frame drew it: without this step's
/// turn, and at 40 and 60 fps without the rest of the last one. A flick and a
/// click at once hit where the flick began. So the weapon's line (muzzle,
/// direction, the shot's start) makes the turn too; the next frame sets it
/// anew. Only the player's shots are turned.
pub fn fire(h: &Host, frame: u64, script: u32) {
    turn_shot(h, script);
    if !logging() {
        return;
    }
    let obj = h.rd32(script + SCRIPT_OBJECT);
    let weapon = if obj != 0 { h.rd32(obj + WEAPON) } else { 0 };
    if weapon != 0 {
        let (az, el) = direction(std::array::from_fn(|i| rf(h, weapon + LINE_DIR + 4 * i as u32)));
        println!("aim: shot f{frame} object {obj:#x} {az:.2},{el:.2}");
    }
}

fn turn_shot(h: &Host, script: u32) {
    let mut u = UNSEEN.lock().unwrap();
    let Unseen { obj, left, up, pitch, .. } = *u;
    if (left, up) == (0.0, 0.0) || obj == 0 || h.rd32(script + SCRIPT_OBJECT) != obj {
        return;
    }
    let weapon = h.rd32(obj + WEAPON);
    if weapon == 0 {
        return;
    }
    (u.left, u.up) = (0.0, 0.0);
    turn_line(h, weapon + LINE_DIR, left, up);
    for a in [weapon + LINE_MUZZLE, weapon + LINE_START] {
        turn_place(h, a, obj + POSITION, left);
    }
    if up == 0.0 {
        return;
    }
    // Up and down the arms carry the weapon along: the start goes the poses'
    // way, and the muzzle is ahead of it on the line.
    let v = |a: u32| -> [f32; 3] { std::array::from_fn(|i| rf(h, a + 4 * i as u32)) };
    let (dir, muzzle, start) = (v(weapon + LINE_DIR), v(weapon + LINE_MUZZLE), v(weapon + LINE_START));
    let long = (0..3).map(|i| (muzzle[i] - start[i]).powi(2)).sum::<f32>().sqrt();
    let (rise, ahead) = start_moves(start[1] - rf(h, obj + POSITION + 4), pitch);
    let (x, z) = around((0.0, ahead), rf(h, obj + YAW));
    for (i, d) in [x, rise, z].into_iter().enumerate() {
        wf(h, weapon + LINE_START + 4 * i as u32, start[i] + d);
        wf(h, weapon + LINE_MUZZLE + 4 * i as u32, start[i] + d + dir[i] * long);
    }
}

/// Where a shot's line starts at nine pitches from all down to all up: its
/// height over the player's place, and how far it is ahead of it, in parts of
/// the height at level aim. Measured with the seven guns of the three
/// characters (2026-12-21), the mean: within 30 degrees of level they are at
/// most 3% off it, two of Wesker's 10%.
const START_HEIGHT: [f32; 9] = [0.636, 0.831, 0.944, 0.988, 1.0, 1.013, 1.082, 1.223, 1.425];
const START_AHEAD: [f32; 9] = [0.31, 0.234, 0.126, 0.035, -0.006, 0.02, 0.069, 0.101, 0.062];

/// How far a line's start at `height` rises and goes ahead between two pitches.
fn start_moves(height: f32, (was, now): (f32, f32)) -> (f32, f32) {
    let of = |t: &[f32; 9], pitch: f32| {
        let k = (pitch / GUN_PITCH_MAX).clamp(0.0, 1.0) * 8.0;
        let i = (k as usize).min(7);
        t[i] + (t[i + 1] - t[i]) * (k - i as f32)
    };
    let level = height / of(&START_HEIGHT, was);
    let moves = |t: &[f32; 9]| (of(t, now) - of(t, was)) * level;
    (moves(&START_HEIGHT), moves(&START_AHEAD))
}

/// The game puts the camera by the weapon's place (its matrix), also as last
/// drawn: without this the camera went aside at a flick and came back.
fn turn_weapon_place(h: &Host, obj: u32) {
    let u = *UNSEEN.lock().unwrap();
    let weapon = h.rd32(obj + WEAPON);
    if u.obj == obj && u.left != 0.0 && weapon != 0 {
        turn_place(h, weapon + MATRIX + 0x30, obj + MATRIX + 0x30, u.left);
    }
}

/// Turns the place at `a` (x and z) around the one at `centre`.
fn turn_place(h: &Host, a: u32, centre: u32, left: f32) {
    let at = (rf(h, centre), rf(h, centre + 8));
    let (x, z) = around((rf(h, a) - at.0, rf(h, a + 8) - at.1), left);
    wf(h, a, at.0 + x);
    wf(h, a + 8, at.1 + z);
}

/// Turns the direction at `a`.
fn turn_line(h: &Host, a: u32, left: f32, up: f32) {
    let dir = std::array::from_fn(|i| rf(h, a + 4 * i as u32));
    for (i, v) in turned(dir, left, up).iter().enumerate() {
        wf(h, a + 4 * i as u32, *v);
    }
}

/// A direction turned left and up.
fn turned([x, y, z]: [f32; 3], left: f32, up: f32) -> [f32; 3] {
    let (x, z) = around((x, z), left);
    let flat = x.hypot(z);
    let (s, c) = (up / UNITS).to_radians().sin_cos();
    let k = (flat * c - y * s) / flat.max(1e-6);
    [x * k, y * c + flat * s, z * k]
}

/// Turns the camera with the player, around the player's place. The
/// game's mover (`GM_Hdl_Cam_Behind`) brings the camera to its place over a
/// few steps, so it trailed the laser by half a second: the way it still has
/// to go (the aim's start, the pitch's other height) is turned too, and goes on.
fn turn_camera(h: &Host, cam: u32, mover: u32, obj: u32, left: f32, up: f32) {
    for (angles, place) in [(cam + CAM_PITCH, cam + CAM_AT), (mover + MOVE_PITCH, mover + MOVE_AT)] {
        wf(h, angles, (rf(h, angles) - up).rem_euclid(65536.0));
        wf(h, angles + 4, (rf(h, angles + 4) + left).rem_euclid(65536.0));
        turn_place(h, place, obj + MATRIX + 0x30, left);
    }
    let (x, z) = around((rf(h, mover + MOVE_LEFT), rf(h, mover + MOVE_LEFT + 8)), left);
    wf(h, mover + MOVE_LEFT, x);
    wf(h, mover + MOVE_LEFT + 8, z);
}

/// A direction's angles, degrees.
fn direction([x, y, z]: [f32; 3]) -> (f32, f32) {
    (x.atan2(z).to_degrees(), y.atan2(x.hypot(z)).to_degrees())
}

fn logging() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("REVS_AIMLOG").is_some())
}

/// REVS_AIMLOG=1: the aim as the last step left it: the counts this step
/// uses, yaw (degrees) and pitch, the weapon line's direction and the
/// camera's (degrees), the scope, the laser on a character. Shots print their
/// line.
fn log(h: &Host, frame: u64, p: u32, parts: &Parts, state: u16) {
    let &Parts { handler, obj, cam, scope, .. } = parts;
    let (weapon, laser) = (h.rd32(obj + WEAPON), h.rd32(p + LASER));
    let v = |a: u32| [rf(h, a), rf(h, a + 4), rf(h, a + 8)];
    let line = direction(if weapon != 0 { v(weapon + LINE_DIR) } else { [0.0; 3] });
    let counts = *COUNTS.lock().unwrap();
    println!(
        "aim f{frame} state {state} counts {},{} yaw {:.2} pitch {:.0} line {:.2},{:.2} camera {:.2},{:.2} scope {:.2},{:.0} at {:.0},{:.0} laser on {}",
        counts.0,
        counts.1,
        wrap(rf(h, obj + YAW)) / UNITS,
        rf(h, handler + PITCH),
        line.0,
        line.1,
        wrap(rf(h, cam + CAM_YAW)) / UNITS,
        -wrap(rf(h, cam + CAM_PITCH)) / UNITS,
        wrap(rf(h, scope + SCOPE_YAW)) / UNITS,
        rf(h, scope),
        rf(h, obj + POSITION),
        rf(h, obj + POSITION + 8),
        if laser != 0 { h.rd8(laser + 0x11) } else { 0 },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: f32 = 1.0;

    /// All counts of a move, whatever the number of steps it takes.
    fn total(steps: u32, dx: f32, dy: f32) -> (f32, f32) {
        let (mut yaw, mut up) = (0.0f32, 0.0f32);
        for _ in 0..steps {
            let a = angles((dx / steps as f32, dy / steps as f32), NORMAL, SCOPE_FOV);
            yaw += a.0;
            up += a.1;
        }
        (yaw, up)
    }

    #[test]
    fn a_thousand_counts_are_40_degrees() {
        for steps in [1, 2, 7, 20, 60] {
            let (left, up) = total(steps, 1000.0, -500.0);
            assert!((left / UNITS + 40.0).abs() < 0.01 && (up / UNITS - 20.0).abs() < 0.01, "{steps} steps: {left}, {up}");
        }
    }

    #[test]
    fn right_is_less_yaw_and_up_is_more_pitch() {
        let (left, up) = angles((10.0, -10.0), NORMAL, SCOPE_FOV);
        assert!(left < 0.0 && up > 0.0 && (left + up).abs() < 1e-3);
    }

    #[test]
    fn speed_and_zoom_scale_the_angle() {
        let one = angles((100.0, 0.0), NORMAL, SCOPE_FOV).0;
        assert!((angles((100.0, 0.0), 3.0, SCOPE_FOV).0 / one - 3.0).abs() < 1e-4);
        assert!((angles((100.0, 0.0), NORMAL, 10.0).0 / one - 10.0 / 45.0).abs() < 1e-4);
    }

    #[test]
    fn yaw_wraps_both_ways() {
        assert_eq!(wrap(32768.0), -32768.0);
        assert_eq!(wrap(33000.0), -32536.0);
        assert_eq!(wrap(-33000.0), 32536.0);
        assert_eq!(wrap(-100.0), -100.0);
        assert_eq!(wrap(65536.0 * 3.0 + 5.0), 5.0);
    }

    #[test]
    fn points_go_around_the_player() {
        let (x, z) = around((0.0, 100.0), 16384.0);
        assert!((x - 100.0).abs() < 1e-3 && z.abs() < 1e-3);
        let (x, z) = around(around((30.0, -40.0), 5000.0), -5000.0);
        assert!((x - 30.0).abs() < 1e-3 && (z + 40.0).abs() < 1e-3);
    }

    #[test]
    fn shot_turns_with_the_aim() {
        let d = turned([0.0, 0.0, 1.0], 30.0 * UNITS, 10.0 * UNITS);
        assert!((d[0].atan2(d[2]).to_degrees() - 30.0).abs() < 1e-3);
        assert!((d[1].atan2(d[0].hypot(d[2])).to_degrees() - 10.0).abs() < 1e-3);
        assert!((d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn pose_goes_down_level_up() {
        assert_eq!(pose(0.0), (2, 1, 0.0));
        assert_eq!(pose(16384.0), (2, 1, 0.5));
        assert_eq!(pose(32768.0), (0, 2, 0.0));
        assert_eq!(pose(65536.0), (0, 2, 1.0));
    }

    #[test]
    fn shots_start_where_the_pose_holds_the_weapon() {
        // No move, no change; there and back is nothing.
        assert_eq!(start_moves(2500.0, (32768.0, 32768.0)), (0.0, 0.0));
        let (up, ahead) = start_moves(2477.0, (32768.0, 49152.0));
        // (Measured with Jill's machine gun: 161 up, 172 ahead.)
        assert!((up - 161.0).abs() < 60.0 && (ahead - 172.0).abs() < 60.0, "{up}, {ahead}");
        let back = start_moves(2477.0 + up, (49152.0, 32768.0));
        assert!((back.0 + up).abs() < 0.1 && (back.1 + ahead).abs() < 0.1);
    }

    /// Counts add up until a step uses them; cleared, none are left.
    #[test]
    fn counts_wait_and_clear() {
        clear();
        add(3.0, -2.0);
        add(4.0, 1.0);
        assert_eq!(std::mem::take(&mut *COUNTS.lock().unwrap()), (7.0, -1.0));
        add(1.0, 1.0);
        clear();
        assert_eq!(*COUNTS.lock().unwrap(), (0.0, 0.0));
    }
}
