//! Players 5-8 in the game's messages (8 players, `--players` past 4; the
//! code patches named below are always in, and do nothing with 4 players).
//!
//! The messages between players (`BioVS_Prt*`) carry players in 2 bits: the
//! header byte is type << 2 | sender, `BioVS_PrtAttack` names its target and
//! `BioVS_PrtDamage` its attacker in 2 more. With 8 players, P5-P8 become
//! P1-P4 there: P5's messages look like your own (dropped), hits and kills
//! go to the wrong player.
//!
//! A message the game delivers to itself (Single Player: every one; the
//! bots' and your own) is read while it is sent, inside
//! `_BioVS_PrtUnreliableSend::Send`: to you, or to one of your computer
//! players (`OnRecieveAIData`). There (code patches `MSG_DELIVER*`) the
//! runner notes a frame: the true sender (the acting player the message was
//! sent as) and, for an Attack, the target its sender packed
//! (`MSG_ATTACK_TARGET_PACK`; an Attack goes to its target only,
//! `MSG_ATTACK_SEND_TO`). The receivers' 2-bit reads (code patches
//! `Field`, mask widened to 3 bits) get the true player from the frame being
//! read, when its 2 bits agree; otherwise the 2 bits. A Damage is sent while
//! its Attack is read: its attacker is that Attack's sender. One sent on its
//! own (the time of a player who is down ran out) has the attacker its
//! sender packed (`MSG_DAMAGE_ATTACKER_PACKS`).
//!
//! Between windows (Local Match), a message whose sender, Attack target or
//! Damage attacker is player 5-8 goes with a tag (gamekit.rs `Frame::Tag`,
//! `send_tag`). The receiver notes every message it gets (`receive_begin`);
//! the game reads nearly all at once. One about something that isn't there
//! yet is refused (its handler gives a length below 0) and tried again at
//! every `_BioVS_ProtocolBase::Update`, from a queue (code patches
//! `MSG_NET_READ*`): there the runner finds the message among those noted
//! and notes a frame from its tag; refused again, it is kept (`read_done`).
//!
//! A guest's message to one of the host's computer players goes inside
//! another (`BioVS_PrtAiData`: the player, the length, the message), which
//! has the player in a whole byte, but the message inside has 2 bits like any
//! other: the tag tells about the one inside (`inside`).
//!
//! A blast (`BioVS_PrtAttackRange`) is sent as the window's own player; whose
//! grenade or mine it was is in 3 more bits, as player + 1: player 8's is
//! lost there and the Damage it answers with has 2 bits. The owner is noted
//! where the blast starts (`blast_owner`) and goes as the tag's third byte.
//! The receiver keeps the sender as who hit you last: for a computer player's
//! grenade that is the host. Without a noted owner, `named_owner` takes the
//! one in those 3 bits.
//!
//! REVS_MSG8=1 (research): every frame and every read that the 2 bits
//! couldn't hold, printed.

use crate::{Cpu, Host};
use revs_analyze::eight::{MSG_ATTACK_SEND_TO, MSG_ATTACK_TARGET_PACK, MSG_ATTACK_TARGET_READS, MSG_DAMAGE_ATTACKER_PACKS, MSG_DAMAGE_ATTACKER_READS, MSG_DELIVER, MSG_DELIVERED, MSG_DELIVERED_AI, MSG_DELIVER_AI, MSG_AI_ACTING, MSG_NET_READ, MSG_NET_READ_DONE, MSG_SENDER_READS};
use std::sync::Mutex;

/// Message types (header >> 2).
const ATTACK: u32 = 0x70 >> 2;
const ATTACK_RANGE: u32 = 0x74 >> 2;
/// `BioVS_PrtAttackRange::OnRecieve`: its sender, kept as who hit you last.
const BLAST_HIT_BY: u32 = 0x18b338;
const DAMAGE: u32 = 0x78 >> 2;
/// `BioVS_PrtAiData`: header, player, length, then the message.
const AI_DATA: u32 = 0x08 >> 2;
const AI_DATA_HEAD: usize = 3;
/// In `_BioVS_PrtUnreliableSend::Send`'s frame at the delivery: the protocol
/// and the acting player before the game set it to you for the reading.
const SEND_PROTOCOL: u32 = 0x48;
const SEND_ACTING: u32 = 0x5c;
/// `BioVS_Protocol` + this: your own player, the acting one (-1: you).
const OWN_PEER: u32 = 0x11e8;
/// In `OnRecieveAIData`'s frame: the computer player index.
const AI_RPC: u32 = 0x20;
const ACTING: u32 = 0x11ec;

/// A message being read: the delivery's stack place (inner ones lower).
struct Frame {
    sp: u32,
    sender: u32,
    ty: u32,
    target: Option<u32>,
    /// A Damage sent on its own: its attacker. A blast: its owner.
    attacker: Option<u32>,
    /// Inside a `BioVS_PrtAiData`.
    wrapped: bool,
    /// From another window: hurt by player 8's grenade or mine. A blast's owner
    /// is packed as the number + 1, 8 is 0 there, so the Damage names player
    /// 1; its tag knows.
    p8s_blast: bool,
}

static FRAMES: Mutex<Vec<Frame>> = Mutex::new(Vec::new());
static PENDING_TARGET: Mutex<Option<u32>> = Mutex::new(None);
/// The last attacker packed in a Damage sent on its own.
static PENDING_ATTACKER: Mutex<Option<u32>> = Mutex::new(None);
/// The protocol (`BioVS_Protocol`), noted at the first delivery.
static PROTOCOL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Network messages received lately, with their tags, until the game reads
/// them from its queue (`MSG_NET_READ`): the bytes, the tag, when.
static RECEIVED: Mutex<std::collections::VecDeque<Received>> = Mutex::new(std::collections::VecDeque::new());
type Received = (Vec<u8>, Option<[u8; 3]>, std::time::Instant);
/// The one being read from the queue: the game refuses a message about
/// something that isn't there yet (a negative length) and tries it again at
/// every update; until then it is kept, however long that takes.
static TRYING: Mutex<Option<Received>> = Mutex::new(None);
/// A received message not read within this long was read at once (inside
/// `receiveData:`) or never: forgotten.
const RECEIVED_KEPT: std::time::Duration = std::time::Duration::from_secs(3);

fn research() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_MSG8").is_some())
}

/// The protocol noted (0: none yet).
pub fn protocol() -> u32 {
    PROTOCOL.load(std::sync::atomic::Ordering::Relaxed)
}

/// The protocol, found before any delivery (eight.rs `MSG_SEND`).
pub fn note_protocol(p: u32) {
    let _ = PROTOCOL.compare_exchange(0, p, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed);
}

/// Code patch `At`.
pub fn at(h: &Host, c: &mut Cpu, at: u32) {
    let sp = c.r[13];
    let mut frames = FRAMES.lock().unwrap();
    match at {
        MSG_DELIVER | MSG_DELIVER_AI => {
            frames.retain(|f| f.sp > sp);
            // To you: the game has set the acting player to you already (it
            // was kept on the stack); to a computer player: not yet.
            let (protocol, acting, msg) = if at == MSG_DELIVER {
                let p = h.rd32(sp + SEND_PROTOCOL);
                (p, h.rd32(sp + SEND_ACTING), c.r[1])
            } else {
                (c.r[0], h.rd32(c.r[0] + ACTING), c.r[2])
            };
            let sender = if acting == u32::MAX { h.rd32(protocol + OWN_PEER) } else { acting };
            let was = PROTOCOL.swap(protocol, std::sync::atomic::Ordering::Relaxed);
            if was != protocol && (research() || std::env::var_os("REVS_EIGHT_SCORES").is_some()) {
                println!("msg8: protocol {protocol:#x} at a delivery (was {was:#x})");
            }
            let ty = h.rd8(msg) as u32 >> 2;
            let pending = PENDING_TARGET.lock().unwrap().take();
            let target = if ty == ATTACK { pending } else { None };
            if research() {
                let to = if at == MSG_DELIVER { String::new() } else { format!(" to com rpc {}", c.r[1]) };
                println!("msg8: deliver{to} type {ty} from {sender} target {target:?} depth {}", frames.len());
            }
            let attacker = own_attacker(&frames, ty, h.rd8(msg + 1)).or_else(|| owner_of(ty, h.rd8(msg + 1)));
            frames.push(Frame { sp, sender, ty, target, attacker, wrapped: false, p8s_blast: false });
        }
        MSG_DELIVERED | MSG_DELIVERED_AI => frames.retain(|f| f.sp > sp),
        MSG_NET_READ => {
            frames.retain(|f| f.sp > sp + 1);
            let len = c.r[2].min(0x1000) as usize;
            let msg: Vec<u8> = (0..len as u32).map(|k| h.rd8(c.r[1] + k)).collect();
            let taken = take_received(&msg);
            let tag = taken.as_ref().and_then(|e| e.1);
            *TRYING.lock().unwrap() = taken;
            let Some(t) = tag else { return };
            let ty = inside(&msg).0;
            push_tagged(&mut frames, sp, &msg, t);
            if research() {
                println!("msg8: queued read type {ty} tagged {t:?}");
            }
        }
        MSG_NET_READ_DONE => {
            frames.retain(|f| f.sp > sp + 1);
            read_done(c.r[0] as i32);
        }
        MSG_AI_ACTING => {
            // The computer player reading acts as its player (as
            // `GetRPCPlayerNo`): the table holds computer players 0-2 only.
            let rpc = h.rd32(sp + AI_RPC);
            if rpc >= 3 {
                let own = h.rd32(c.r[1] + OWN_PEER);
                c.r[3] = if rpc < own { rpc } else { rpc + 1 };
            }
        }
        _ => {}
    }
}

/// Code patch `Field`.
pub fn field(h: &Host, c: &mut Cpu, at: u32, v: u32, wide: bool) -> u32 {
    if !wide {
        if at == MSG_ATTACK_TARGET_PACK {
            *PENDING_TARGET.lock().unwrap() = Some(v);
        } else if MSG_DAMAGE_ATTACKER_PACKS.contains(&at) {
            *PENDING_ATTACKER.lock().unwrap() = Some(v);
        }
        return v;
    }
    let low = v & 3;
    if at == BLAST_HIT_BY || MSG_DAMAGE_ATTACKER_READS.contains(&at) {
        let sp = c.r[13];
        let frames = FRAMES.lock().unwrap();
        if let Some(p) = blast_read(frames.iter().filter(|f| f.sp >= sp), at == BLAST_HIT_BY) {
            if research() && p != low {
                println!("msg8: read at {at:#x}: {low} -> {p} (a blast's owner)");
            }
            return p;
        }
        if at == BLAST_HIT_BY {
            return named_owner(h.rd8(c.r[4] + 1), crate::eight::players()).unwrap_or(low);
        }
    }
    if at == MSG_ATTACK_SEND_TO {
        // Sent to its target: the one packed (taken at its delivery).
        return PENDING_TARGET.lock().unwrap().filter(|&p| p & 3 == low).unwrap_or(low);
    }
    let sp = c.r[13];
    let frames = FRAMES.lock().unwrap();
    let active: Vec<&Frame> = frames.iter().filter(|f| f.sp >= sp).collect();
    let want = if MSG_SENDER_READS.contains(&at) {
        active.last().map(|f| f.sender)
    } else if MSG_ATTACK_TARGET_READS.contains(&at) {
        active.last().filter(|f| f.ty == ATTACK).and_then(|f| f.target)
    } else if MSG_DAMAGE_ATTACKER_READS.contains(&at) {
        active.last().and_then(|f| f.attacker).or_else(|| active.len().checked_sub(2).map(|i| active[i]).filter(|f| f.ty == ATTACK || f.ty == ATTACK_RANGE).map(|f| f.sender))
    } else {
        None
    };
    let p8 = MSG_DAMAGE_ATTACKER_READS.contains(&at) && low == 0 && crate::split::counts_in_one() && active.last().is_some_and(|f| f.p8s_blast);
    let out = if p8 { 7 } else { want.filter(|&p| p & 3 == low).unwrap_or(low) };
    if research() && out != low {
        println!("msg8: read at {at:#x}: {low} -> {out}");
    }
    out
}

/// Whose grenade or mine the blast starting now is (eight.rs
/// `CH_RANGE_DAMAGE`), None: not known.
static BLAST_OWNER: Mutex<Option<u32>> = Mutex::new(None);
pub fn blast_owner(p: Option<u32>) {
    *BLAST_OWNER.lock().unwrap() = p;
}

/// The owner of the blast whose message is of type `ty` with this second
/// byte (its low 3 bits: the owner + 1).
fn owner_of(ty: u32, byte1: u8) -> Option<u32> {
    if ty != ATTACK_RANGE {
        return None;
    }
    BLAST_OWNER.lock().unwrap().filter(|&p| (p + 1) & 7 == byte1 as u32 & 7)
}

/// The owner a blast names in its second byte (low 3 bits: the owner + 1,
/// 0: nobody), if that is one of the match's `players`.
fn named_owner(byte1: u8, players: u32) -> Option<u32> {
    (byte1 as u32 & 7).checked_sub(1).filter(|&p| p < players)
}

/// The owner of the blast being read (`hit_by`: in the blast's own reading,
/// otherwise in that of the Damage it caused), if it is known.
fn blast_read<'a>(active: impl DoubleEndedIterator<Item = &'a Frame>, hit_by: bool) -> Option<u32> {
    let mut last = active.rev();
    if !hit_by && last.next()?.attacker.is_some() {
        return None;
    }
    last.next().filter(|f| f.ty == ATTACK_RANGE).and_then(|f| f.attacker)
}

/// The owner of the blast a character is being hurt by (eight.rs).
pub fn reading_blast_owner(sp: u32) -> Option<u32> {
    blast_read(FRAMES.lock().unwrap().iter().filter(|f| f.sp >= sp), true)
}

/// The type of the message in `bytes`, and the computer player it is for
/// when it goes inside a `BioVS_PrtAiData`.
fn inside(bytes: &[u8]) -> (u32, Option<u32>) {
    let ty = bytes.first().map_or(0, |&b| b as u32 >> 2);
    match bytes.get(AI_DATA_HEAD) {
        Some(&head) if ty == AI_DATA => (head as u32 >> 2, Some(bytes[1] as u32)),
        _ => (ty, None),
    }
}

/// The Damage a guest answers a computer player's shot or knife with, before
/// player 1's window counts it: without the weak point (bit 5 of byte 1, twice
/// the points). The game gives a computer player none for a hit on the
/// window's own player, so a hit on you and one on player 2 pay the same.
pub fn without_weak_point(bytes: &mut [u8]) {
    if matches!(inside(bytes), (DAMAGE, Some(_))) {
        if let Some(b) = bytes.get_mut(AI_DATA_HEAD + 1).filter(|b| matches!(**b >> 3 & 3, 1 | 2)) {
            *b &= !0x20;
        }
    }
}

/// Whether this Damage is of a grenade or mine: a bomb (1 and 1 of bits 3-4
/// in byte 1), or bit 6 of byte 2 (as `BioVS_PrtAttackRange::OnRecieve` packs).
fn of_a_blast(damage: &[u8]) -> bool {
    let b = |i: usize| damage.get(i).copied().unwrap_or(0);
    b(1) >> 3 & 3 == 3 || b(2) & 0x40 != 0
}

/// Who sent the message being read below stack place `sp` (`low`: the
/// message's own 2 bits).
pub fn sender(sp: u32, low: u32) -> u32 {
    FRAMES.lock().unwrap().iter().filter(|f| f.sp >= sp).last().map(|f| f.sender).filter(|&p| p & 3 == low & 3).unwrap_or(low & 3)
}

/// The host's computer player is reading the Damage a guest sent it (below
/// stack place `sp`): the guest counts its points too and sends them
/// (eight.rs `ADD_SCORE`).
pub fn reading_guest_damage(sp: u32) -> bool {
    FRAMES.lock().unwrap().iter().any(|f| f.sp >= sp && f.wrapped && f.ty == DAMAGE)
}

/// The attacker of a Damage sent on its own (no Attack being read around it),
/// as its sender packed it, if its 2 bits in `byte1` agree.
fn own_attacker(frames: &[Frame], ty: u32, byte1: u8) -> Option<u32> {
    if ty != DAMAGE || frames.iter().any(|f| f.ty == ATTACK || f.ty == ATTACK_RANGE) {
        return None;
    }
    PENDING_ATTACKER.lock().unwrap().filter(|&p| p & 3 == (byte1 as u32 >> 1) & 3)
}

/// A message going to the network (gamekit.rs): its true players, when one
/// of them is 5-8 (the message's 2 bits can't hold it): sender (the acting
/// player), an Attack's target, a Damage's attacker (the Attack being read);
/// 0xff for none.
pub fn send_tag(h: &Host, bytes: &[u8]) -> Option<[u8; 3]> {
    let protocol = PROTOCOL.load(std::sync::atomic::Ordering::Relaxed);
    bytes.first()?;
    if protocol == 0 {
        return None;
    }
    let acting = h.rd32(protocol + ACTING);
    let sender = if acting == u32::MAX { h.rd32(protocol + OWN_PEER) } else { acting };
    let (ty, to) = inside(bytes);
    let target = match to {
        _ if ty != ATTACK => None,
        // An Attack goes to its target.
        Some(p) => Some(p),
        None => *PENDING_TARGET.lock().unwrap(),
    };
    let byte1 = bytes.get(1 + if to.is_some() { AI_DATA_HEAD } else { 0 }).copied().unwrap_or(0);
    let attacker = if ty == DAMAGE {
        let frames = FRAMES.lock().unwrap();
        own_attacker(&frames, ty, byte1).or_else(|| frames.iter().rev().find(|f| f.ty == ATTACK || f.ty == ATTACK_RANGE).map(|f| f.attacker.unwrap_or(f.sender)))
    } else {
        owner_of(ty, byte1)
    };
    let wide = |p: Option<u32>| p.is_some_and(|p| (4..8).contains(&p));
    if !(wide(Some(sender)) || wide(target) || wide(attacker)) {
        return None;
    }
    let b = |p: Option<u32>| p.filter(|&p| p < 8).map_or(0xff, |p| p as u8);
    let tag = [b(Some(sender)), b(target), b(attacker)];
    if research() {
        println!("msg8: send type {ty} tagged {tag:?}");
    }
    Some(tag)
}

/// A message from the network is read below stack place `sp`: with a tag,
/// its true players (frames as for a delivery: a Damage's attacker as the
/// sender of an Attack being read around it).
pub fn receive_begin(sp: u32, bytes: &[u8], tag: Option<[u8; 3]>) {
    {
        let now = std::time::Instant::now();
        let mut r = RECEIVED.lock().unwrap();
        while r.front().is_some_and(|e| now.duration_since(e.2) > RECEIVED_KEPT) {
            r.pop_front();
        }
        r.push_back((bytes.to_vec(), tag, now));
    }
    let Some(t) = tag else { return };
    let ty = inside(bytes).0;
    let mut frames = FRAMES.lock().unwrap();
    frames.retain(|f| f.sp > sp);
    if research() {
        println!("msg8: receive type {ty} tagged {t:?}");
    }
    push_tagged(&mut frames, sp, bytes, t);
}

/// Frames for a tagged message read below `sp`.
fn push_tagged(frames: &mut Vec<Frame>, sp: u32, bytes: &[u8], t: [u8; 3]) {
    let (ty, to) = inside(bytes);
    let wrapped = to.is_some();
    let p8s_blast = ty == DAMAGE && t[2] == 7 && of_a_blast(if wrapped { bytes.get(AI_DATA_HEAD..).unwrap_or(&[]) } else { bytes });
    let p = |b: u8| (b < 8).then_some(b as u32);
    let blast = if ty == ATTACK_RANGE { p(t[2]) } else { None };
    if let Some(a) = p(t[2]).filter(|_| blast.is_none()) {
        frames.push(Frame { sp: sp + 1, sender: a, ty: ATTACK, target: None, attacker: None, wrapped, p8s_blast: false });
    }
    if let Some(s) = p(t[0]) {
        frames.push(Frame { sp, sender: s, ty, target: p(t[1]), attacker: blast, wrapped, p8s_blast });
    }
}

/// The game reads queued message `msg`: the oldest received message holding
/// it is taken.
fn take_received(msg: &[u8]) -> Option<Received> {
    if msg.is_empty() {
        return None;
    }
    let mut r = RECEIVED.lock().unwrap();
    let i = r.iter().position(|(b, _, _)| b.windows(msg.len()).any(|w| w == msg))?;
    r.remove(i)
}

/// The queued message was read (`result`: its length) or refused (below 0).
fn read_done(result: i32) {
    let Some((msg, tag, _)) = TRYING.lock().unwrap().take().filter(|_| result < 0) else { return };
    RECEIVED.lock().unwrap().push_back((msg, tag, std::time::Instant::now()));
}

/// The message given at `receive_begin(sp)` has been read.
pub fn receive_end(sp: u32) {
    FRAMES.lock().unwrap().retain(|f| f.sp > sp + 1);
}

/// `_BioVS_PrtUnreliableSend::Send`, entry (eight.rs `MSG_SEND`): the
/// messages' `Send`s address "everyone but the sender" as all bits but
/// 1 << (header & 3) (`BioVS_PrtScore::Send` and others): for player 5-8
/// that leaves out the player sharing its 2 bits (P6: the guest, P5: the
/// host's own player) and keeps the sender. The bit left out becomes the
/// true sender's. The mask is the 5th argument (on the stack).
pub fn fix_send_mask(h: &Host, c: &Cpu) {
    let protocol = PROTOCOL.load(std::sync::atomic::Ordering::Relaxed);
    if protocol == 0 {
        return;
    }
    let acting = h.rd32(protocol + ACTING);
    let sender = if acting == u32::MAX { h.rd32(protocol + OWN_PEER) } else { acting };
    if !(4..8).contains(&sender) {
        return;
    }
    let at = c.r[13];
    let mask = h.rd32(at);
    let low = sender & 3;
    if mask & (1 << low) != 0 || mask & (1 << sender) == 0 {
        return;
    }
    let fixed = (mask | (1 << low)) & !(1 << sender);
    if research() {
        println!("msg8: send mask {mask:#x} -> {fixed:#x} for P{}", sender + 1);
    }
    h.wr32(at, fixed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damage_on_its_own_names_the_player_packed() {
        *PENDING_ATTACKER.lock().unwrap() = Some(6);
        let attack = Frame { sp: 10, sender: 5, ty: ATTACK, target: Some(1), attacker: None, wrapped: false, p8s_blast: false };
        // Byte 1: player 6's low bits (2) << 1, a kill.
        assert_eq!(own_attacker(&[], DAMAGE, 2 << 1 | 1), Some(6));
        // Other 2 bits, another message, or an Attack being read around it.
        assert_eq!(own_attacker(&[], DAMAGE, 1 << 1 | 1), None);
        assert_eq!(own_attacker(&[], ATTACK, 2 << 1 | 1), None);
        assert_eq!(own_attacker(&[attack], DAMAGE, 2 << 1 | 1), None);
    }

    #[test]
    fn a_blast_names_its_owner() {
        // P8's grenade, sent by the host (P1) to P6, who answers with a Damage.
        let mut f = Vec::new();
        push_tagged(&mut f, 100, &[(ATTACK_RANGE << 2) as u8, 0], [0, 0xff, 7]);
        assert_eq!(blast_read(f.iter(), true), Some(7));
        f.push(Frame { sp: 50, sender: 5, ty: DAMAGE, target: None, attacker: None, wrapped: false, p8s_blast: false });
        assert_eq!(blast_read(f.iter(), false), Some(7));
        // Not known, or an Attack: the sender is read as before.
        let mut f = Vec::new();
        push_tagged(&mut f, 100, &[(ATTACK << 2) as u8, 0], [4, 1, 0xff]);
        assert_eq!(blast_read(f.iter(), true), None);
        f.push(Frame { sp: 50, sender: 1, ty: DAMAGE, target: None, attacker: None, wrapped: false, p8s_blast: false });
        assert_eq!(blast_read(f.iter(), false), None);
    }

    #[test]
    fn player_8s_blast_is_known_by_its_tag() {
        // P2's answer to P8's grenade (seen: it names P1), to all and to P8's
        // computer player; not its answer to a shot, nor to another's grenade.
        let p8s = |bytes: &[u8], tag| {
            let mut f = Vec::new();
            push_tagged(&mut f, 100, bytes, tag);
            f.last().unwrap().p8s_blast
        };
        assert!(p8s(&[0x79, 0x98, 0x42, 0, 0, 0x58, 2, 0xff, 0xff], [1, 0xff, 7]));
        assert!(p8s(&[0x09, 7, 9, 0x79, 0x98, 0x42, 0, 0, 0x58, 2, 0xff, 0xff], [1, 0xff, 7]));
        assert!(!p8s(&[0x79, 0x0e, 0, 0x18, 4, 0x14, 0, 0x0a, 0xff], [1, 0xff, 7]));
        assert!(!p8s(&[0x79, 0x9a, 0x42, 0, 0, 0x58, 2, 0xff, 0xff], [1, 0xff, 5]));
    }

    #[test]
    fn a_computer_players_shot_has_no_weak_point() {
        let after = |b1: u8, wrapped: bool| {
            let mut m = if wrapped { vec![0x09, 2, 9, 0x79, b1] } else { vec![0x79, b1, 0, 0, 0] };
            without_weak_point(&mut m);
            m[if wrapped { 4 } else { 1 }]
        };
        // A shot that kills, a knife; not a melee hit or a bomb, nor a Damage to a person.
        assert_eq!(after(0x20 | 1 << 3 | 1, true), 1 << 3 | 1);
        assert_eq!(after(0x60 | 2 << 3, true), 0x40 | 2 << 3);
        assert_eq!(after(0x20, true), 0x20);
        assert_eq!(after(0x20 | 3 << 3, true), 0x20 | 3 << 3);
        assert_eq!(after(0x20 | 1 << 3, false), 0x20 | 1 << 3);
        without_weak_point(&mut [0x09, 2, 9, 0x79]);
    }

    #[test]
    fn a_blast_without_a_tag_names_its_owner_itself() {
        // P3's grenade (bits 3-5: the kind, bit 7: more), sent by the host.
        assert_eq!(named_owner(0x80 | 2 << 3 | 3, 4), Some(2));
        assert_eq!(named_owner(1, 4), Some(0));
        // Nobody's, or not a player of this match: the sender is kept.
        assert_eq!(named_owner(0x80 | 2 << 3, 8), None);
        assert_eq!(named_owner(5, 4), None);
        assert_eq!(named_owner(5, 5), Some(4));
    }

    #[test]
    fn a_refused_message_keeps_its_player() {
        let (msg, long_ago) = ([0xa1u8, 7, 9, 0x33], std::time::Instant::now() - RECEIVED_KEPT);
        RECEIVED.lock().unwrap().push_back((msg.to_vec(), Some([5, 0xff, 0xff]), long_ago));
        for _ in 0..3 {
            let e = take_received(&msg).expect("still there");
            assert_eq!(e.1, Some([5, 0xff, 0xff]));
            *TRYING.lock().unwrap() = Some(e);
            read_done(-4);
            assert!(RECEIVED.lock().unwrap().iter().any(|e| e.0 == msg && e.2.elapsed() < RECEIVED_KEPT));
        }
        *TRYING.lock().unwrap() = take_received(&msg);
        read_done(4);
        assert!(take_received(&msg).is_none());
    }

    #[test]
    fn a_message_to_a_computer_player_is_inside_another() {
        // P2's Attack on P5, as sent to all and to the host's P5 (a real one's start).
        assert_eq!(inside(&[0x71, 0x60, 0, 2]), (ATTACK, None));
        assert_eq!(inside(&[0x09, 4, 0x18, 0x71, 0x60, 0, 2]), (ATTACK, Some(4)));
        // P2's Damage, to P8.
        assert_eq!(inside(&[0x09, 7, 9, 0x79, 0x48]), (DAMAGE, Some(7)));
        assert_eq!(inside(&[]), (0, None));
    }
}
