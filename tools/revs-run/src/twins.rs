//! Own outfit colours for players 5-8.
//!
//! A match loads a character for you and for the 3 other players the game
//! knows (`Create_ChPL`, `Create_ChRPC(0..2)`), each with its own outfit
//! texture (recolor.rs colours it). Players 5-8 get their own too (eight.rs
//! `BOTS`): their outfit is painted at upload in the colour `twin_colour`
//! picks (recolor.rs asks `colour_of`). Only if a bot's model didn't load
//! does it draw with a COM's data, outfit texture included (eight.rs
//! CH_USE_MDL; REVS_TWINTRACE shows it), as that COM's exact twin; then the
//! copies below give it its colour.
//!
//! So while a character is drawn (`GM_Obj_ChBase::Draw`, eight.rs
//! `CH_DRAW`: the player whose object it is), binding one of the outfit
//! textures binds, for players 5-8, a copy of it in the player's own colour:
//! one nobody else in the match wears (made on first use,
//! from the texture's pixels, as recolor.rs paints outfits).
//!
//! REVS_TWINLOG=1: each copy made, and which colour each twin got.
//! REVS_TWINTRACE=N: frame N's character draws and outfit binds, in order.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// The player whose character is being drawn (u32::MAX: none).
static DRAWING: AtomicU32 = AtomicU32::new(u32::MAX);

#[derive(Default)]
struct State {
    /// Outfit textures: GL name -> (character, the player it was loaded for).
    outfits: HashMap<u32, (usize, u32)>,
    /// Copies: (outfit texture, player) -> GL name.
    copies: HashMap<(u32, u32), u32>,
    /// This match's colours of players 5-8: (character, player) -> colour.
    colour: HashMap<(usize, u32), usize>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_with(State::default))
}

fn log_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_TWINLOG").is_some())
}

/// A new match (`Create_ChPL`): its players may wear other colours.
pub fn new_match() {
    with(|s| s.colour.clear());
}

/// Players 1-4's characters, to compare: the game's numbers as the match
/// entered them (eight.rs), else (not all known) the characters of the
/// outfits uploaded so far (an outfit reaches GL only at its first draw, so
/// those may lack some).
fn player_chars(s: &State, own: u32) -> [Option<u32>; 4] {
    let g = crate::eight::player_chars(own);
    if g.iter().all(Option::is_some) {
        return g;
    }
    [0u32, 1, 2, 3].map(|q| s.outfits.values().find(|&&(_, o)| o == q).map(|&(c, _)| crate::recolor::to_game(c)))
}

/// The colour player `p` (4-7) wears on character `ch` this match (for the
/// results' colour balls, colorui.rs); one never drawn yet gets theirs now,
/// as at their first draw. `owner`: the player whose character they borrow.
pub fn colour_of(p: u32, ch: usize, owner: u32) -> usize {
    with(|s| twin_colour(s, p, ch, owner))
}

/// The player whose character is drawn now (`CH_DRAW`), or u32::MAX.
pub fn set_drawing(player: u32) {
    DRAWING.store(player, Ordering::Relaxed);
    trace(|| if player == u32::MAX { "draw (no player)".into() } else { format!("draw P{}", player + 1) });
}

/// The player whose character is drawn now (8-player layout only), if any.
pub fn drawing() -> Option<u32> {
    Some(DRAWING.load(Ordering::Relaxed)).filter(|&p| p < 8)
}

static FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The frame GL calls belong to now (gfx.rs).
pub fn set_frame(f: u64) {
    FRAME.store(f, Ordering::Relaxed);
}

fn trace(what: impl FnOnce() -> String) {
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let at = *AT.get_or_init(|| std::env::var("REVS_TWINTRACE").ok().and_then(|v| v.parse().ok()));
    if at == Some(FRAME.load(Ordering::Relaxed)) {
        println!("twintrace: {}", what());
    }
}

/// Texture `tex` was given character `ch`'s outfit, loaded for `player`.
pub fn on_outfit(tex: u32, ch: usize, player: u32) {
    let old = with(|s| {
        s.outfits.insert(tex, (ch, player));
        drop_copies(s, &[tex])
    });
    delete(&old);
}

/// glDeleteTextures: their copies go too (GL reuses names).
pub fn on_delete(names: &[u32]) {
    let old = with(|s| {
        s.outfits.retain(|t, _| !names.contains(t));
        drop_copies(s, names)
    });
    delete(&old);
}

fn drop_copies(s: &mut State, names: &[u32]) -> Vec<u32> {
    let gone: Vec<(u32, u32)> = s.copies.keys().copied().filter(|k| names.contains(&k.0)).collect();
    gone.iter().filter_map(|k| s.copies.remove(k)).collect()
}

fn delete(names: &[u32]) {
    for t in names {
        unsafe { crate::gles::gl21compat_raw::DeleteTextures(1, t) };
    }
}

/// The colour player `p` (4-7) wears on character `ch`: the character's own,
/// or the next one in the order that nobody in the match wears: not players
/// 1-4 (recolor.rs `worn`) nor the bots before `p`, whatever their character
/// (10 colours for 8 players). Only data every Local Match window has goes in
/// (each player's character and colour, recolor.rs keeps them the same
/// everywhere), never which window drew whom first or whose outfit a bot
/// borrows, so every window gives a bot the same colour. A bot with its own
/// model (eight.rs `own_char`) is painted at upload (recolor.rs); one that
/// borrows another's is drawn with a painted copy, so never in the own
/// colours. `owner`: the player whose outfit it borrows (if eight.rs doesn't
/// know).
fn twin_colour(s: &mut State, p: u32, ch: usize, owner: u32) -> usize {
    if let Some(&c) = s.colour.get(&(ch, p)) {
        return c;
    }
    let own = crate::recolor::local_player() as u32;
    let chars = player_chars(s, own);
    // The character a bot plays and is drawn as: its own, or the one of the
    // player whose model it borrows.
    let played = |q: u32, owner: Option<u32>| -> Option<usize> {
        let game = crate::eight::own_char(q).or_else(|| chars[crate::eight::drawn_like(q, own).or(owner)?.min(3) as usize])?;
        crate::recolor::of_game(game)
    };
    // (Picked in the Local Match lobby.)
    if let Some(c) = crate::recolor::picked_more(p as usize, ch) {
        if log_on() {
            println!("twins: P{} {} in {} (picked)", p + 1, crate::recolor::char_name(ch), crate::recolor::names()[c]);
        }
        s.colour.insert((ch, p), c);
        return c;
    }
    let mut worn = crate::recolor::worn();
    for q in p + 1..8 {
        worn.extend(played(q, None).and_then(|theirs| crate::recolor::picked_more(q as usize, theirs)));
    }
    for q in 4..p {
        if let Some(theirs) = played(q, None) {
            let like = crate::eight::drawn_like(q, own).unwrap_or(q);
            worn.push(twin_colour(s, q, theirs, like));
        }
    }
    let own_model = crate::eight::own_char(p).is_some();
    if !own_model {
        worn.push(crate::recolor::default_colour(ch));
    }
    let pick = crate::recolor::first_free(ch, &worn);
    if log_on() {
        let model = if own_model { "own model" } else { "borrowed model" };
        println!("twins: P{} {} in {} ({model}; worn {worn:?}; players 1-4 play {chars:?}, P{}'s outfit)", p + 1, crate::recolor::char_name(ch), crate::recolor::names()[pick], owner + 1);
    }
    s.colour.insert((ch, p), pick);
    pick
}

/// glBindTexture(GL_TEXTURE_2D, tex): the texture to bind instead (player
/// 5-8's copy of an outfit while their character is drawn).
///
/// # Safety
/// On the game's thread, with its GL context current.
pub unsafe fn bind(tex: u32) -> u32 {
    let p = DRAWING.load(Ordering::Relaxed);
    trace(|| {
        let o = with(|s| s.outfits.get(&tex).copied());
        format!("  bind {tex}{}", o.map(|(ch, q)| format!(" = outfit {} of P{}", crate::recolor::char_name(ch), q + 1)).unwrap_or_default())
    });
    if !(4..8).contains(&p) || tex == 0 {
        return tex;
    }
    let (ch, owner, colour, have) = {
        let mut st = STATE.lock().unwrap();
        let s = st.get_or_insert_with(State::default);
        let Some(&(ch, owner)) = s.outfits.get(&tex) else { return tex };
        if owner == p {
            return tex;
        }
        let colour = twin_colour(s, p, ch, owner);
        (ch, owner, colour, s.copies.get(&(tex, p)).copied())
    };
    use crate::gles::gl21compat_raw as gl;
    if let Some(t) = have {
        if gl::IsTexture(t) != 0 {
            return t;
        }
    }
    let Some(v) = crate::recolor::variant(ch, colour, p) else { return tex };
    // Not kept when it fails (the texture isn't loaded yet): tried again at
    // the next draw.
    let Some(t) = copy(tex, |w, h, px| crate::recolor::apply(v, w, h, px)) else { return tex };
    if log_on() {
        println!("twins: outfit {tex} (P{}'s) -> {t} for P{}", owner + 1, p + 1);
    }
    with(|s| s.copies.insert((tex, p), t));
    t
}

/// A copy of texture `tex` with `paint` applied to its pixels, filtered and
/// wrapped like it.
unsafe fn copy(tex: u32, paint: impl FnOnce(u32, u32, &mut [u8])) -> Option<u32> {
    use crate::gles::gl21compat_raw as gl;
    if gl::IsTexture(tex) == 0 {
        return None;
    }
    let (mut bound, mut pack, mut unpack) = (0, 0, 0);
    gl::GetIntegerv(gl::TEXTURE_BINDING_2D, &mut bound);
    gl::GetIntegerv(gl::PACK_ALIGNMENT, &mut pack);
    gl::GetIntegerv(gl::UNPACK_ALIGNMENT, &mut unpack);
    gl::BindTexture(gl::TEXTURE_2D, tex);
    let (mut w, mut h) = (0, 0);
    gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, gl::TEXTURE_WIDTH, &mut w);
    gl::GetTexLevelParameteriv(gl::TEXTURE_2D, 0, gl::TEXTURE_HEIGHT, &mut h);
    let ok = w > 0 && h > 0 && w <= 4096 && h <= 4096;
    let mut params = [0i32; 4];
    for (k, &name) in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER, gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T].iter().enumerate() {
        gl::GetTexParameteriv(gl::TEXTURE_2D, name, &mut params[k]);
    }
    let mut px = vec![0u8; if ok { (w * h * 4) as usize } else { 0 }];
    if ok {
        gl::PixelStorei(gl::PACK_ALIGNMENT, 1);
        gl::GetTexImage(gl::TEXTURE_2D, 0, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        gl::PixelStorei(gl::PACK_ALIGNMENT, pack);
    }
    if !ok {
        gl::BindTexture(gl::TEXTURE_2D, bound as u32);
        return None;
    }
    paint(w as u32, h as u32, &mut px);
    let mut t = 0;
    gl::GenTextures(1, &mut t);
    gl::BindTexture(gl::TEXTURE_2D, t);
    gl::TexParameteri(gl::TEXTURE_2D, gl::GENERATE_MIPMAP, gl::TRUE as i32);
    gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
    gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGBA as i32, w, h, 0, gl::RGBA, gl::UNSIGNED_BYTE, px.as_ptr() as *const _);
    gl::PixelStorei(gl::UNPACK_ALIGNMENT, unpack);
    for (k, &name) in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER, gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T].iter().enumerate() {
        gl::TexParameteri(gl::TEXTURE_2D, name, params[k]);
    }
    gl::BindTexture(gl::TEXTURE_2D, bound as u32);
    Some(t)
}
