//! The enlarged images of a match, read ahead of their use.
//!
//! The game gives GL a match's stage, characters and props all at once, in the
//! match's first step. Reading their enlarged files there (a stage's is
//! 4096 x 4096) froze the picture for a second or more. Now threads read them
//! while the loading screen is up (`match_loading`), and `take` hands them to
//! textures.rs. An image that isn't listed, or that no thread has begun yet,
//! is read there as before, so the lists only decide how fast it goes, never
//! what is shown.
//!
//! What was read is let go once used, an outfit (one upload per player who
//! wears it) and anything the match didn't ask for a few seconds later.

use crate::Host;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub type Image = (u32, u32, Vec<u8>);

enum Slot {
    Reading,
    Read(Arc<Image>),
    /// Couldn't be read: textures.rs tries by itself and says why.
    Failed,
}

#[derive(Default)]
struct State {
    slots: HashMap<u64, Slot>,
    waiting: VecDeque<(u64, PathBuf)>,
    workers: usize,
    /// When the last reading began or image was taken.
    used: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static DONE: Condvar = Condvar::new();

/// What is kept with no use for this long is let go.
const KEEP: Duration = Duration::from_secs(8);
/// Threads reading at once (each holds one image and its file).
const WORKERS: usize = 4;

/// What each stage's first step was seen to load, the biggest first
/// (textures.txt has their names): the stage and the enemies it starts with.
const STAGES: [&[u64]; 3] = [
    &[0xb9d0f460448a9e07, 0xa1d7f0a59dd58928, 0xe500628275ea8990, 0x229d8412680b4ec0],
    &[0xd5c3e4c6fef07909, 0xc6f4471f5d4a3b5b, 0x02e73e684ba99a33, 0x19a62610aa9e2819],
    &[0x12af6b055ea5775f, 0x405cc6e437f01c94, 0x644fc4d746e4fc8a],
];
/// The characters' outfits.
const OUTFITS: [u64; 3] = [0xf19809ab9e3a9a51, 0x8ce1c573307acd24, 0x6909a0e6f8e93368];
/// And with any stage: item icons, scope, mission text, HUD bars, labels,
/// names, barrel, door, time bonus.
const ALWAYS: [u64; 9] = [
    0xe55ddbf3ace5449c,
    0x320039f9377ed309,
    0x6db1dad46511154f,
    0x4358c4b55cc967ec,
    0x849d8dce29b58110,
    0xc8726fd459046599,
    0x1fd32ea6dfa1ee9d,
    0x048fdb5d7306920e,
    0x7943ec8641c453ff,
];

/// The loading screen before a match opened: its images are read from here on.
pub fn match_loading(h: &Host) {
    let stage = STAGES.get(crate::eight::stage(h)).copied().unwrap_or(&[]);
    start(crate::textures::enlarged(stage.iter().take(2).chain(&OUTFITS).chain(stage.iter().skip(2)).chain(&ALWAYS).copied()));
}

/// Reads these files on threads of their own, in this order.
fn start(files: Vec<(u64, PathBuf)>) {
    let mut g = STATE.lock().unwrap();
    let s = g.get_or_insert_with(State::default);
    for (key, path) in files {
        if !s.slots.contains_key(&key) && !s.waiting.iter().any(|w| w.0 == key) {
            s.waiting.push_back((key, path));
        }
    }
    s.used = Some(Instant::now());
    let most = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, WORKERS);
    while s.workers < most.min(s.waiting.len()) {
        // (No thread to be had: textures.rs reads them, as before.)
        if std::thread::Builder::new().spawn(work).is_err() {
            break;
        }
        s.workers += 1;
    }
}

fn work() {
    let mut g = STATE.lock().unwrap();
    loop {
        let s = g.get_or_insert_with(State::default);
        let Some((key, path)) = s.waiting.pop_front() else {
            s.workers -= 1;
            return;
        };
        s.slots.insert(key, Slot::Reading);
        drop(g);
        // (A panic would leave the game waiting for this image.)
        let read = std::panic::catch_unwind(|| std::fs::read(&path).ok().and_then(|b| crate::textures::png_read(&b).ok())).ok().flatten();
        let read = read.map(Arc::new);
        g = STATE.lock().unwrap();
        let s = g.get_or_insert_with(State::default);
        s.slots.insert(key, read.clone().map_or(Slot::Failed, Slot::Read));
        DONE.notify_all();
        if let Some(i) = read.filter(|_| crate::recolor::is_outfit(key)) {
            // Its outfit's pixels too: the first player in another colour
            // waited up to 0.35 s for them.
            drop(g);
            crate::recolor::prepare_outfit(key, i.0, i.1, &i.2);
            drop(i);
            g = STATE.lock().unwrap();
        }
    }
}

/// Image `key`, if it was read ahead (waits for the end of a reading under
/// way). None: read it now.
pub fn take(key: u64) -> Option<Image> {
    let mut g = STATE.lock().unwrap();
    loop {
        let s = g.as_mut()?;
        s.waiting.retain(|w| w.0 != key);
        match s.slots.get(&key)? {
            Slot::Reading => g = DONE.wait(g).unwrap(),
            Slot::Failed => {
                s.slots.remove(&key);
                return None;
            }
            Slot::Read(i) if crate::recolor::is_outfit(key) => {
                // The next player who wears it needs it again, unpainted.
                let i = i.clone();
                s.used = Some(Instant::now());
                drop(g);
                return Some((*i).clone());
            }
            Slot::Read(_) => {
                s.used = Some(Instant::now());
                let Some(Slot::Read(i)) = s.slots.remove(&key) else { return None };
                drop(g);
                return Some(Arc::try_unwrap(i).unwrap_or_else(|i| (*i).clone()));
            }
        }
    }
}

/// Each frame: lets go of what the last match left.
pub fn tidy() {
    let Ok(mut g) = STATE.try_lock() else { return };
    let Some(s) = g.as_mut() else { return };
    if s.workers == 0 && s.used.is_some_and(|t| t.elapsed() > KEEP) {
        *s = State::default();
    }
}

#[cfg(test)]
mod tests {
    /// Read ahead, taken once (an outfit as often as asked); a broken file
    /// and one never asked for are left to textures.rs.
    #[test]
    fn read_ahead_and_taken() {
        let dir = std::env::temp_dir().join(format!("revs-texload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let px: Vec<u8> = (0..4 * 8 * 8).map(|i| (i * 7) as u8).collect();
        let (good, bad) = (dir.join("good.png"), dir.join("bad.png"));
        std::fs::write(&good, crate::textures::png_write(8, 8, &px)).unwrap();
        std::fs::write(&bad, b"no picture").unwrap();
        let outfit = super::OUTFITS[0];
        assert!(super::OUTFITS.iter().all(|&k| crate::recolor::is_outfit(k)));
        super::start(vec![(1, good.clone()), (2, bad), (outfit, good)]);
        while super::STATE.lock().unwrap().as_ref().unwrap().workers > 0 {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(super::take(1), Some((8, 8, px.clone())));
        assert_eq!(super::take(1), None, "let go once taken");
        assert_eq!(super::take(2), None);
        assert_eq!(super::take(3), None);
        assert_eq!(super::take(outfit), Some((8, 8, px.clone())));
        assert_eq!(super::take(outfit), Some((8, 8, px)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
