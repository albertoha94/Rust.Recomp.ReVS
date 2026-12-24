//! 8 players: where the game's per-player tables of 4 move to, and the code
//! patches that point the game at them (patches.rs applies them).
//!
//! `BioVS_Protocol` (inside `BioVS_NetworkDelegate` at +4; the delegate is
//! allocated as 0x45a0 bytes in `-[Bio4AppView setupView]`) keeps a record
//! of 0x98 bytes per player at +0x11f8, a word per player at +0x14fc and a
//! 16-byte name per player at +0x150c (4 of each), with other fields right
//! after each table. The tables move to new space at the end of a larger
//! delegate, with room for 8; every other field stays.
//!
//! Offsets below are from the protocol object (delegate + 4).

/// Players a match can have.
pub const MAX_PLAYERS: u32 = 8;

/// The game's own size of the delegate, and the size the port allocates.
pub const DELEGATE_SIZE_OLD: u32 = 0x45a0;
pub const DELEGATE_SIZE: u32 = 0x4b10;

/// Per-player records (0x98 bytes each): old place (4) and new place (8).
pub const RECORD_SIZE: u32 = 0x98;
pub const RECORDS_OLD: u32 = 0x11f8;
pub const RECORDS: u32 = 0x45a0;

/// Per-player words: old place (4) and new place (8).
pub const FLAGS_OLD: u32 = 0x14fc;
pub const FLAGS: u32 = RECORDS + MAX_PLAYERS * RECORD_SIZE;

/// Per-player names (16 bytes each): old place (4) and new place (8).
pub const NAME_SIZE: u32 = 0x10;
pub const NAMES_OLD: u32 = 0x150c;
pub const NAMES: u32 = FLAGS + MAX_PLAYERS * 4;

/// The protocol object's end with the new tables (must fit the delegate).
const _: () = assert!(4 + NAMES + MAX_PLAYERS * NAME_SIZE <= DELEGATE_SIZE);

/// How far each table moves.
const REC: u32 = RECORDS - RECORDS_OLD;
const WORD: u32 = FLAGS - FLAGS_OLD;
const NAME: u32 = NAMES - NAMES_OLD;

/// Where the delegate's size is loaded in `-[Bio4AppView setupView]`.
const DELEGATE_NEW_AT: u32 = 0x16430;

/// Instructions that form a table address handed on (to memcpy/memset, a
/// string copy or compare, or a shared loop), as `base + constant`:
/// (instruction, constant, table). The constant moves.
const FORM: &[(u32, u32, u32)] = &[
    (0x75df4, 0x11c0, REC),
    (0x760f4, 0x1200, REC),
    (0x77250, 0x11c0, REC),
    (0x77298, 0x1500, NAME),
    (0x772bc, 0x1280, REC),
    (0x772e4, 0x1500, NAME),
    (0x7730c, 0x1300, REC),
    (0x77334, 0x1500, NAME),
    (0x77358, 0x13c0, REC),
    (0x77384, 0x1500, NAME),
    (0x77404, 0x1500, NAME),
    (0x775c8, 0x1200, REC),
    (0x7780c, 0x1500, NAME),
    (0x7788c, 0x11c0, REC),
    (0x778e8, 0x1200, REC),
    (0x7794c, 0x1200, REC),
    (0x77b30, 0x1200, REC),
    (0x7cbec, 0x13c0, REC),
    (0x7cc38, 0x11c0, REC),
    (0x7cca0, 0x1280, REC),
    (0x7cce8, 0x1300, REC),
    (0x7ce70, 0x11c0, REC),
    (0x7cf0c, 0x1280, REC),
    (0x7cfa8, 0x1300, REC),
    (0x7d048, 0x13c0, REC),
    (0x7d2d8, 0x11c0, REC),
    (0x7d34c, 0x1280, REC),
    (0x7d3c4, 0x1300, REC),
    (0x7d43c, 0x13c0, REC),
    (0x7d494, 0x11c0, REC),
    (0x7d87c, 0x13c0, REC),
    (0x7dba8, 0x1300, REC),
    (0x7dc68, 0x1280, REC),
    (0x7dd2c, 0x11c0, REC),
    (0xaa824, 0x1200, REC),
    (0xadd5c, 0x11c0, REC),
    (0xe7094, 0x1200, REC),
    (0x183bd8, 0x1280, REC),
    (0x183c04, 0x1300, REC),
    (0x183c30, 0x13c0, REC),
];

/// Instructions that read or write a table: (instruction, table). Found with a
/// research watch of a 4-player match, plus the same patterns on paths that
/// match didn't run (a player leaving, other message branches), found by
/// tracing each address back to its constant (see docs/RESEARCH.md, section 6).
#[rustfmt::skip]
const ACCESS: &[(u32, u32)] = &[
    (0x63fa4, REC), (0x6b9ec, REC), (0x75b48, WORD), (0x75bbc, WORD),
    (0x75be8, WORD), (0x75c14, WORD), (0x75c60, REC), (0x75d10, REC),
    (0x75d28, REC), (0x75d40, REC), (0x75e18, NAME), (0x75e30, NAME),
    (0x75e40, NAME), (0x75e58, NAME), (0x75ebc, WORD), (0x75f34, WORD),
    (0x75fac, WORD), (0x76100, REC), (0x76114, REC), (0x76118, REC),
    (0x76120, REC), (0x76134, REC), (0x76144, REC), (0x7614c, REC),
    (0x7615c, WORD), (0x76f04, REC), (0x76f10, REC), (0x76f38, REC),
    (0x76f40, REC), (0x76f48, REC), (0x76f50, REC), (0x76f58, WORD),
    (0x76f64, REC), (0x76f70, REC), (0x76f98, REC), (0x76fa0, REC),
    (0x76fa8, REC), (0x76fb0, REC), (0x76fbc, WORD), (0x76fc8, REC),
    (0x76fd4, REC), (0x76ff8, REC), (0x77000, REC), (0x77008, REC),
    (0x77010, REC), (0x77018, WORD), (0x77024, REC), (0x77030, REC),
    (0x77058, REC), (0x77060, REC), (0x77068, REC), (0x77070, REC),
    (0x77078, WORD), (0x770ec, REC), (0x770f8, REC), (0x77100, REC),
    (0x77108, REC), (0x7712c, REC), (0x77134, REC), (0x7713c, REC),
    (0x77144, REC), (0x77168, REC), (0x77170, REC), (0x77178, REC),
    (0x77180, REC), (0x771a4, REC), (0x771ac, REC), (0x771b4, REC),
    (0x771bc, REC), (0x77264, REC), (0x7727c, REC), (0x77288, REC),
    (0x77294, REC), (0x772ac, WORD), (0x772b8, REC), (0x772d0, REC),
    (0x772dc, REC), (0x772e8, REC), (0x772fc, WORD), (0x77308, REC),
    (0x77320, REC), (0x7732c, REC), (0x77338, REC), (0x7734c, WORD),
    (0x7735c, REC), (0x77370, REC), (0x7737c, REC), (0x77388, REC),
    (0x7739c, WORD), (0x77480, REC), (0x77620, REC), (0x776b8, REC),
    (0x776d0, REC), (0x776e8, REC), (0x77700, REC), (0x77884, REC),
    (0x77890, REC), (0x778a0, REC), (0x778a8, REC), (0x778c4, WORD),
    (0x7792c, REC), (0x7795c, REC), (0x77970, REC), (0x77974, REC),
    (0x7797c, REC), (0x77990, WORD), (0x79ad4, REC), (0x7a82c, REC),
    (0x7bb28, REC), (0x7bb58, REC), (0x7c5d8, REC), (0x7ca3c, REC),
    (0x7cabc, REC), (0x7cb14, REC), (0x7cb80, REC), (0x7cbf0, REC),
    (0x7cc04, REC), (0x7cc30, REC), (0x7cc48, REC), (0x7cc9c, REC),
    (0x7ccb4, REC), (0x7cce0, REC), (0x7ccf8, REC), (0x7ce78, REC),
    (0x7ce88, REC), (0x7cf14, REC), (0x7cf24, REC), (0x7cfb0, REC),
    (0x7cfc4, REC), (0x7d050, REC), (0x7d060, REC), (0x7d2e0, REC),
    (0x7d2f0, REC), (0x7d354, REC), (0x7d364, REC), (0x7d3c8, REC),
    (0x7d3dc, REC), (0x7d440, REC), (0x7d454, REC), (0x7d5d0, REC),
    (0x7d5d4, REC), (0x7d5f4, REC), (0x7d5f8, REC), (0x7d60c, REC),
    (0x7d610, REC), (0x7d624, REC), (0x7d628, REC), (0x7d868, REC),
    (0x7d878, REC), (0x7dad8, REC), (0x7dae0, REC), (0x7db90, REC),
    (0x7dba4, REC), (0x7dbf4, WORD), (0x7dc54, REC), (0x7dc64, REC),
    (0x7dcb4, WORD), (0x7dd14, REC), (0x7dd28, REC), (0x7dd78, WORD),
    (0x7dd88, REC), (0x7dd90, REC), (0x7dda8, REC), (0x7ddb0, REC),
    (0x7ddc8, REC), (0x7ddd0, REC), (0x7de8c, WORD), (0x7df54, WORD),
    (0x7e01c, WORD), (0x7e050, WORD), (0x7e278, WORD), (0x7e584, REC),
    (0x7e680, REC), (0x7e6c8, REC), (0x7e710, REC), (0x7e758, REC),
    (0x900f8, REC), (0x90104, REC), (0x9012c, REC), (0x9013c, REC),
    (0x90158, REC), (0x90168, REC), (0x90184, REC), (0x90194, REC),
    (0x99eac, REC), (0x9a94c, REC), (0x9aeec, REC), (0x9af44, REC),
    (0x9af9c, REC), (0x9afdc, REC), (0x9b15c, REC), (0x9b194, REC),
    (0x9b1d0, REC), (0x9b20c, REC), (0x9b2f8, REC), (0x9b648, REC),
    (0x9b678, REC), (0x9b6b0, REC), (0x9b6f0, REC), (0x9b72c, REC),
    (0x9b76c, REC), (0x9b7ac, REC), (0xaa20c, REC), (0xaa2b0, REC),
    (0xaa2c4, WORD), (0xaa788, WORD), (0xaa7a0, REC), (0xaab54, REC),
    (0xaabbc, REC), (0xaabd8, REC), (0xaabe4, REC), (0xaabf0, REC),
    (0xaaf94, REC), (0xab700, REC), (0xab70c, REC), (0xab8c4, REC),
    (0xab8e0, REC), (0xab928, WORD), (0xab968, WORD), (0xab9a8, WORD),
    (0xabbd8, REC), (0xabbe4, REC), (0xabbf0, REC), (0xabd70, REC),
    (0xabdd0, REC), (0xabe48, REC), (0xada04, WORD), (0xada6c, WORD),
    (0xadd54, REC), (0xe6f50, REC), (0xe6fb4, WORD), (0xe75d8, WORD),
    (0xe7608, WORD), (0xe7638, WORD), (0xe765c, REC), (0xe7668, REC),
    (0xe7674, REC), (0xe76fc, REC), (0xe77c8, REC), (0xe7cac, REC),
    (0xe7e70, REC), (0xe7e8c, REC), (0xe7e98, REC), (0xe7ea4, REC),
    (0xe7f44, REC), (0xe8808, REC), (0xe8810, REC), (0xf2618, REC),
    (0xf2cb8, REC), (0xfe1f8, REC), (0x11f298, REC), (0x123804, REC),
    (0x12f19c, REC), (0x12f25c, REC), (0x12f344, REC), (0x12f3a8, REC),
    (0x12f3e8, REC), (0x12f428, REC), (0x12f440, REC), (0x12f464, REC),
    (0x12f488, REC), (0x12f4ac, REC), (0x133880, REC), (0x133888, REC),
    (0x133898, REC), (0x1338a8, REC), (0x1345f0, REC), (0x1345f4, REC),
    (0x13c1f4, REC), (0x13c234, REC), (0x13c27c, REC), (0x13c5a0, REC),
    (0x1442e4, REC), (0x144444, REC), (0x14453c, REC), (0x149078, REC),
    (0x14c798, REC), (0x14f3d0, REC), (0x16f9c0, REC), (0x16f9c4, REC),
    (0x16fa44, REC), (0x16fa4c, REC), (0x16facc, REC), (0x16fad4, REC),
    (0x16fb5c, REC), (0x16fb64, REC), (0x17375c, REC), (0x18c730, REC),
    // Team battle only (the watch match was free for all): the team bytes of
    // players 2-4 (record + 4), written in a loop through `record(i) + 0x9c`
    // from the session's teams: `BioVS_LocalConnect::StartGame` and `Frame`
    // (Local Match), `BioVS_NetworkCustom::doWaitEntry` (2) and `StartGame`.
    // Missed, they went to the old records and the COMs kept `EntryAI`'s 2, 3.
    (0xaaba4, REC), (0xabebc, REC), (0xe7760, REC), (0xe7830, REC), (0xe7f98, REC),
    // Team battle only too: the partner's panel under the team scores (PARTNER_PANEL).
    (PARTNER_PANEL[0], REC), (PARTNER_PANEL[1], REC), (PARTNER_PANEL[2], REC),
];

/// The partner's panel reads the partner's record: the character (its name) in
/// `SLYT_PlayerBoard::Init`, the weapon in hand and its ammo in
/// `_UpdateTeamMateStatus`. Missed in 0.4.2, it read the old records, all 0:
/// "Chris", the ammo case, 000.
const PARTNER_PANEL: [u32; 3] = [0x4a0ac, 0x4a1b8, 0x4a298];

/// `_BioVS_ProtocolBase`'s network entries (+0x14, 0x38 each) already have
/// room for 8 (its constructor clears 0x1c0 bytes, `GetNumOfEntries` counts
/// 8); only these accessors stop at index 3: (instruction, old, new).
/// `IsConnected` also counts peer IDs -4..0 as "no network peer" (COM players
/// get -index): that becomes -7..0.
const ENTRY_BOUNDS: &[(u32, u32, u32)] = &[
    (0x74484, 3, 7), // IsConnected: index
    (0x744ac, 4, 7), // IsConnected: id + 4 ...
    (0x744dc, 4, 7), // ... <= 4
    (0x744e8, 3, 7), // GetEntryPeerID
    (0x74514, 3, 7), // GetEntryName
    (0x74af0, 3, 7), // IsEntry
];

/// `GM_CtrlMain_ObjBox` (0x354 bytes, made in `GM_CtrlMain::_Make_CtrlUnits`)
/// keeps four tables of 46 boxes inside itself: the object per box (+0x124)
/// and a word (+0x1dc), and two flag bytes (+0x294, +0x2c2); the stage's
/// bounds pointer follows at +0x2f0. Boxes for other players 4-7 and for 16
/// more fixtures (`FIXTURES`; 66 boxes in all, revs-run eight.rs) would write
/// over it, so the tables move to the end of a larger object, with room for 70.
/// Accesses: ObjBox's methods and functions given the ObjBox, plus `GM_CtrlMain`+0x44 users (static sweep with stack slots,
/// out/research8/objbox_sweep.py, objbox_*.txt; checked with a watch run, REVS_WATCH_OBJBOX).
/// The game reads the object table at box -1 ("no box": a hit list's unused
/// entry, `GM_Ctrl_ObjScriptCh::_Hit_GunAttack`) and casts what it finds; in
/// the moved layout that word would be another field, so the table starts
/// after a guard word (`OBJBOX_GUARD`), which the runner keeps at 0 (no object).
pub const OBJBOX_SIZE_OLD: u32 = 0x354;
pub const OBJBOX_BOXES: u32 = 54 + FIX_EXTRA;
pub const OBJBOX_GUARD: u32 = OBJBOX_SIZE_OLD;
pub const OBJBOX_W1: u32 = OBJBOX_GUARD + 4;
pub const OBJBOX_W2: u32 = OBJBOX_W1 + OBJBOX_BOXES * 4;
pub const OBJBOX_B1: u32 = OBJBOX_W2 + OBJBOX_BOXES * 4;
pub const OBJBOX_B2: u32 = OBJBOX_B1 + OBJBOX_BOXES;
pub const OBJBOX_SIZE: u32 = (OBJBOX_B2 + OBJBOX_BOXES + 3) & !3;
const OB_W1: u32 = OBJBOX_W1 - 0x124;
const OB_W2: u32 = OBJBOX_W2 - 0x1dc;
const OB_B1: u32 = OBJBOX_B1 - 0x294;
const OB_B2: u32 = OBJBOX_B2 - 0x2c2;

/// The ObjBox table accesses: (instruction, how far its table moved).
const OBJBOX_ACCESS: &[(u32, u32)] = &[
    (0x78be0, OB_W1), (0x78de4, OB_W1), (0x79b24, OB_W1), (0x79be8, OB_W1),
    (0xe9dc4, OB_W1), (0xe9e30, OB_W1), (0xeb5c4, OB_W1), (0xeb9bc, OB_W1),
    (0xecbd4, OB_W1 + 4 * BOX_SHIFT), (0xed0ec, OB_B1), (0xed128, OB_W1), (0xef800, OB_W1), (0xf08e0, OB_B1),
    (0xf08f8, OB_W1), (0xf2fbc, OB_W1), (0xf34a4, OB_W1), (0xf44d4, OB_W1),
    (0xf4a40, OB_W1), (0xf93fc, OB_B1), (0xf940c, OB_W1), (0xf9498, OB_B1),
    (0xf94a8, OB_W1), (0xf95a4, OB_B1), (0xf95b4, OB_W1), (0xf9628, OB_B1),
    (0xf9638, OB_W1), (0xf969c, OB_B1), (0xf96ac, OB_W1), (0xf9710, OB_B1),
    (0xf9720, OB_W1), (0xf97b4, OB_B1), (0xf97c4, OB_W1), (0xf9824, OB_B1),
    (0xf9840, OB_W1), (0xfb840, OB_W1), (0xfb938, OB_W1), (0xfb95c, OB_W1), (0xfc224, OB_W1), (0xfc27c, OB_W1), (0xfc2e4, OB_W1), (0xfc674, OB_W1),
    (0xfc84c, OB_W1), (0xfd28c, OB_W1), (0xfd50c, OB_W1), (0xff800, OB_W1),
    (0xff88c, OB_W1), (0xffbb4, OB_W1), (0xffea0, OB_W1), (0x100364, OB_W1),
    (0x100478, OB_W1), (0x100734, OB_W1), (0x101648, OB_W1), (0x1056dc, OB_W1),
    (0x1060ec, OB_W1), (0x106a08, OB_W1), (0x1072f4, OB_W1), (0x1073c8, OB_W1),
    (0x1074f0, OB_W1), (0x108334, OB_W1), (0x1090d0, OB_B1), (0x1090f0, OB_W1),
    (0x109284, OB_B1), (0x1092a4, OB_B1), (0x1092b4, OB_W1), (0x109308, OB_W1), (0x10b904, OB_W1),
    (0x10c258, OB_B1), (0x10c264, OB_W2), (0x10c274, OB_W1), (0x111ce0, OB_W1),
    (0x112088, OB_W1), (0x114228, OB_W1), (0x114840, OB_B1), (0x1152a4, OB_W1),
    (0x1152b0, OB_W2), (0x115bc8, OB_B1), (0x115d18, OB_W2), (0x115d84, OB_W1),
    (0x115eb4, OB_W1), (0x137a78, OB_B1), (0x138628, OB_W1), (0x13862c, OB_B1),
    (0x138630, OB_B2), (0x138638, OB_W2), (0x138650, OB_W1), (0x138670, OB_B1),
    (0x138678, OB_B2), (0x13867c, OB_B2), (0x138830, OB_W1), (0x138890, OB_B1),
    (0x1388c0, OB_W1), (0x1388d8, OB_W1), (0x1388fc, OB_W1), (0x138900, OB_W1),
    (0x138918, OB_W1), (0x138934, OB_W1), (0x138978, OB_W1), (0x1389d8, OB_B1),
    (0x1389ec, OB_W2), (0x138a0c, OB_W1), (0x138a10, OB_W1), (0x138a3c, OB_W1),
    (0x138a80, OB_W2), (0x138a84, OB_W1), (0x138a90, OB_B1), (0x138a94, OB_B2),
    (0x138ad8, OB_W1), (0x138b00, OB_B2), (0x138b08, OB_W1), (0x138b40, OB_W1),
    (0x138bac, OB_W1), (0x138bd4, OB_B2), (0x138be0, OB_W1), (0x138c08, OB_W1),
    (0x138c18, OB_B2), (0x138c24, OB_W1), (0x138c5c, OB_W1), (0x138c70, OB_W1),
    (0x138cc8, OB_W1), (0x138cfc, OB_W1), (0x138d00, OB_B1), (0x138d04, OB_B2),
    (0x138d0c, OB_W2), (0x138d1c, OB_W1), (0x138d20, OB_B1), (0x138d24, OB_B2),
    (0x138d30, OB_W2), (0x138d80, OB_W1), (0x138d84, OB_B1), (0x138d88, OB_B2),
    (0x138d9c, OB_B1), (0x138da0, OB_B2), (0x138da4, OB_W1), (0x138dcc, OB_B1),
    (0x138dec, OB_W1), (0x138df8, OB_W1), (0x138e60, OB_W1), (0x138e64, OB_B1),
    (0x138e68, OB_B2), (0x138e70, OB_W2), (0x138e88, OB_W1), (0x138e8c, OB_B1),
    (0x138e90, OB_B2), (0x138e9c, OB_W2), (0x138f0c, OB_B1), (0x138f18, OB_W2),
    (0x138f28, OB_W1), (0x138f3c, OB_W1), (0x138f7c, OB_W1), (0x138f80, OB_W1),
    (0x138fe0, OB_W1), (0x138fe4, OB_W1), (0x139008, OB_W1), (0x13900c, OB_W1),
    (0x139088, OB_W1), (0x1390d8, OB_W1), (0x1390dc, OB_W1), (0x139128, OB_B1),
    (0x13916c, OB_W1), (0x139178, OB_W1), (0x1391c0, OB_W1), (0x1391c4, OB_W1),
    (0x1391fc, OB_W1), (0x139200, OB_W1), (0x1392bc, OB_W1), (0x1392c0, OB_B1),
    (0x1392c4, OB_B2), (0x1392cc, OB_W2), (0x1392e4, OB_W1), (0x1392e8, OB_B1),
    (0x1392ec, OB_B2), (0x1392f8, OB_W2), (0x13943c, OB_B1), (0x13947c, OB_W1),
    (0x1394a4, OB_W1), (0x1394c8, OB_W1), (0x1394cc, OB_W1), (0x1394e0, OB_W1),
    (0x1394fc, OB_W1), (0x13952c, OB_W1), (0x13956c, OB_W1), (0x139570, OB_W1),
    (0x139590, OB_W1), (0x1395b0, OB_W1), (0x139674, OB_B1), (0x139680, OB_W2),
    (0x13969c, OB_W1), (0x1396b4, OB_B1), (0x1396c0, OB_W1), (0x1396cc, OB_W1),
    (0x1396f0, OB_W1), (0x1396f4, OB_W1), (0x139708, OB_W1), (0x139728, OB_W1),
    (0x13975c, OB_W1), (0x139784, OB_W1), (0x139788, OB_W1), (0x1397c4, OB_W1),
    (0x139810, OB_W1), (0x139814, OB_W1), (0x1408e4, OB_W1), (0x140d20, OB_W1),
    (0x141ed0, OB_W1), (0x14cf34, OB_B1), (0x14cf50, OB_W1), (0x14d430, OB_W1),
    (0x15140c, OB_W1), (0x155670, OB_B1), (0x155698, OB_W1), (0x156428, OB_W1),
    (0x156644, OB_W1), (0x1569ec, OB_W1), (0x156ef8, OB_W1), (0x157038, OB_W1),
    (0x1586e8, OB_W1), (0x158810, OB_W1), (0x1588c8, OB_W1), (0x159b50, OB_B1),
    (0x159bdc, OB_W1), (0x159cfc, OB_W2), (0x172284, OB_W1), (0x1737f4, OB_W1),
    (0x181e78, OB_W1), (0x181f38, OB_W1), (0x18262c, OB_W1), (0x186440, OB_W1),
    (0x186db0, OB_W1), (0x1870d8, OB_W1), (0x187144, OB_W1), (0x1871b0, OB_W1),
    (0x187c28, OB_W1), (0x18963c, OB_W1), (0x18b36c, OB_W1), (0x18d99c, OB_W1),
    (0x18dbc0, OB_W1), (0x19efa8, OB_W1), (0x19f90c, OB_W1), (0x1c2d58, OB_W1),
    (0x1c3080, OB_W1), (0x1c3288, OB_W1), (0x1c3490, OB_W1), (0x1c3a50, OB_W1),
    (0x1c3a6c, OB_W1), (0x1c3f34, OB_W1), (0x1c4054, OB_W1), (0x1c42bc, OB_W1),
    (0x1c4460, OB_W1), (0x1c46a4, OB_W1), (0x1c47c4, OB_W1), (0x1c4ff0, OB_W1),
    (0x1c6d5c, OB_W1), (0x1c778c, OB_W1), (0x1c7cdc, OB_W1), (0x1cfa3c, OB_B1),
    (0x1cfa4c, OB_W1), (0x1cfc58, OB_B1), (0x1cfc68, OB_W1),
    // Fixed boxes (W1[1] / W2[1] as a loop's base; the mine's Ganados below), found by
    // matching any offset inside the tables (out/research8/objbox_sweep4.py).
    (0x137a84, OB_W1), (0x137aa8, OB_W2),
    // GM_Hdl_Fix_Mine::_Main_On: the Ganados, boxes 4-6, which move to 8-10.
    (0x189490, OB_B1 + BOX_SHIFT), (0x1894a0, OB_W1 + 4 * BOX_SHIFT),
    (0x1894d4, OB_B1 + BOX_SHIFT), (0x1894e0, OB_W1 + 4 * BOX_SHIFT),
    (0x189510, OB_B1 + BOX_SHIFT), (0x18951c, OB_W1 + 4 * BOX_SHIFT),
];

/// With more players every box from 4 on moves up by this (players 0-7, the
/// Ganados 8-10, ...; revs-run eight.rs answers `Get_UseBoxId` the same way).
pub const BOX_SHIFT: u32 = 4;

/// The plaga objects `GM_CtrlMain_Equip` makes: one per box up to the last Ganado's.
pub const PLAGAS_OLD: u32 = 7;

/// Fixtures (`GM_CtrlMain_Fixture`, made with `Init(28)`): the stage's
/// doors, ladders, item boxes ... from 0 up, and the players' traps (mines)
/// at the end: `Set_TrapEntry` (0x137df0) gives player p the 4 places
/// `count - 4 p - 1 .. - 4`, so 28 held 16 trap places (players 1-4) and
/// players 5-8 indexed the stage's fixtures and then below 0 (a call to 0
/// from 0x137f2c). Made with 44: 32 trap places, 4 per player (players 1-4
/// at 28-43, 5-8 at 12-27; the stage keeps 0-11). Every per-fixture table
/// of the Fixture is made `count` long; the fixture objects (28 in
/// `GM_CtrlMain_ObjFactory`, 0x560 bytes each) and the fixture boxes (kind
/// 4, 8 + index; 28) grow by 16 too, so every box from the bullets (kind 5,
/// old 36) on moves up by `FIX_EXTRA` more.
pub const FIXTURES_OLD: u32 = 28;
pub const FIXTURES: u32 = FIXTURES_OLD + FIX_EXTRA;
pub const FIX_EXTRA: u32 = 16;
/// Trap places per player.
pub const TRAPS_EACH: u32 = 4;
/// The first box of the bullets (kind 5) before any move: boxes from here on
/// move by `BOX_SHIFT + FIX_EXTRA`.
pub const BULLETS_OLD: u32 = 36;
const FIX_OBJ_SIZE: u32 = 0x560;
const _: () = assert!(FIXTURES >= MAX_PLAYERS * TRAPS_EACH + 12);

/// Box numbers the game writes as numbers (out/research8/boxcmp.txt, boxfield.py): compares
/// with the last other player (3), the last character (6, or 7 as a loop's end), a Ganado's
/// box (4) or box 7, and the first box of a kind. Each moves with its range: by `BOX_SHIFT`,
/// the bullets' (from `BULLETS_OLD`) by `BOX_SHIFT + FIX_EXTRA`.
const BOX_RANGES: &[(u32, u32)] = &[
    // GM_Obj_ChBase::Set_AimDamage: bullet owner (+0x27c) <= 3 = a player; == 7.
    (0xf2f94, 3), (0xf2f9c, 7),
    // GM_Hdl_BullBase::_Hit_Eff_ExpFire: owner <= 3.
    (0xfb43c, 3),
    // GM_Hdl_Ch_Normal::_Main_State_Obj_LadderNear: own box (+0x224) == 4, the first Ganado.
    (0x1009f4, 4),
    // GM_Hdl_Fix_Door::_Set_DoorAtk, _Check_DoorAreaInCharObj: loops over the characters 0-6.
    (0x109194, 6), (0x109290, 6),
    // GM_CtrlMain_Fixture::Set_DoorNearMoveAp: loop over boxes 1-6.
    (0x137a64, 6), (0x137acc, 6),
    // GM_CtrlMain_ObjBox::Set_AllRangeEnemyAtk: kind 2 and box <= 6.
    (0x138f64, 6),
    // GM_CtrlMain_ObjBox::Set_AllRangeAtk: owner <= 3; skip boxes 1-3; kind 2 and box <= 6.
    (0x1390b8, 3), (0x13915c, 3), (0x1391a8, 6),
    // GM_CtrlMain_ObjBox::Check_isAllObjAreaIn: skip boxes 4-6 (the Ganados).
    (0x139460, 3), (0x13946c, 6),
    // GM_Analyze_Dash::_CondProc_EnemyDist, _CondProc_EnemyOnTheLine: loops over boxes 0-6.
    (0x1cfabc, 7), (0x1cfcd8, 7),
    // Boxes made by adding a kind's first box to an index (calls to Set_EntryTbl_Direct):
    // bullets (kind 5) 36 + i in GM_Hdl_BullBase::Set_StartPurgePlaga, _StartFall, _StartThrow,
    // _StartRemote, _StartGren, _StartBull, _StartAcid, _StartCtpl; fixtures (kind 4) 8 + i in
    // GM_Hdl_FixBase::Set_Entry; kind 3, box 7, in GM_CtrlMain_Field::Set_Start.
    (0xfbe38, 0x24), (0xfd0a4, 0x24), (0xfda1c, 0x24), (0xfdde4, 0x24),
    (0xfe170, 0x24), (0xfe720, 0x24), (0xfedac, 0x24), (0xff218, 0x24),
    (0x10e120, 8), (0x132d58, 7),
    // A kind's index from a box (own box +0x224 minus the kind's first box; boxarith.py):
    // GM_Hdl_Ch_Normal::_Main_State_Obj_LadderNear (== 4, twice); GM_Obj_ChBase::NotifyHPChanged
    // (Ganado handler box - 4); fixtures box - 8 in Set_AimDamage, Set_RangeDamage and the
    // computer players' field actions (GM_HdlUnit_FieldAct_ComNormal: _Main_Task_TimeBonus,
    // doCloseRequest, _Main_Task_TrapLegHold, _LadderStand, _LadderClimb, _LadderVerClimb);
    // bullets box - 36 in GM_Hdl_BullBase::Start_Remote, Set_End, Update_Remote.
    (0x100a20, 4), (0xf0d24, 4),
    (0xf2de8, 8), (0xf3038, 8), (0xf4058, 8),
    (0x173b24, 8), (0x173d88, 8), (0x173de8, 8), (0x1740d8, 8), (0x174bfc, 8), (0x175130, 8),
    (0xfbd54, 0x24), (0xfc044, 0x24), (0xfc508, 0x24),
    // The same boxes kept in the handler (missed by the first sweep: they are not the object's +0x224),
    // read back for Del_EntryTbl_Direct when it ends and, a fixture's, as the attacker's box of its
    // explosion (Set_AllRangeAtk in GM_Hdl_Fix_Mine / Fix_Normal::_Set_Exp): GM_Hdl_FixBase::Set_Entry
    // +0x24 = 8 + index; the bullets' +0x10 = 36 + index in each Set_Start*. Unmoved, an ending fixture
    // took a Ganado's or another fixture's box out, and a mine or barrel exploded "from" another box
    // (none: no damage at all).
    (0x10e134, 8),
    (0xfbe4c, 0x24), (0xfd0c4, 0x24), (0xfda3c, 0x24), (0xfddf8, 0x24),
    (0xfe180, 0x24), (0xfe730, 0x24), (0xfedbc, 0x24), (0xff228, 0x24),
    // A bullet's hit box (+0x148) - 36 <= 10: another bullet (GM_Hdl_BullBase::_Main_Move_Shot).
    (0xfc7e8, 0x24),
    // A grenade's hit box == 7, the stage: only then the game looks at the ground's slope (through the stage's
    // object: 0xecbd4 in OBJBOX_ACCESS), and only on a floor does the grenade lose speed
    // (GM_Obj_Bullet::_MainMove_Gren). Unmoved it slid on at full speed.
    (0xecba8, 7),
    // Fixtures box - 8 through other registers: GM_CtrlSub_MvtHandler::_Check_Cond_Trg_Floor
    // ((box - 8) < 28: a fixture), FieldAct_ComNormal::_Main_Task_DoorQuickOpen, _DoorOpen,
    // _LadderDown (handler index).
    (0x15c490, 8), (0x1743a0, 8), (0x174630, 8), (0x174948, 8),
    // The other way: fixture index + 8 = box. GM_Analyze_MoveFieldAct::CheckFieldAct -> SetTrgObj
    // (without it a bot's ladder target was a Ganado's box: Get_ObjState(-2), a call to 0).
    (0x172374, 8),
    // Ganado index + 4 = box: GM_CtrlMain_Player::_State_Intrude (your melee on a staggered Ganado:
    // it went at the box of players 5-7, or at none), GM_CtrlMain_Enemy::_Check_EntryEn and
    // _Entry_PlgPurge (Set_MoveHajiki: one that appears pushes the others away).
    (0x141eac, 4), (0x122834, 4), (0x122a04, 4),
    // Back: your killer (+0x4fc: a player, or a Ganado's box) - 4 = the Ganado: GM_CtrlMain_Player::
    // _State_Down (OnDeath), _State_Respawn (DeleteBoss: the creature that killed you leaves).
    (0x1426b0, 4), (0x14cf2c, 4),
    // Time bonus index + 8 = box to look at: _State_Obj_KickTimeBonus, FieldAct_ComNormal::
    // _Main_Task_TimeBonus.
    (0x14ab90, 8), (0x173bbc, 8),
];

/// Fixed guest memory for statics that grow to 8 players: free between the
/// game's image (ends 0x652000) and libgcc (0x700000).
pub const STATICS: u32 = 0x0068_0000;
/// `GM_CtrlMain_EventHandler::m_aMenace[4]` (0x3a29cc) and `m_aScore[4]`
/// (0x3a29dc): room for 8 each here.
pub const MENACE: u32 = STATICS;
pub const SCORE: u32 = STATICS + 0x20;
const MENACE_OLD: u32 = 0x3a29cc;
const SCORE_OLD: u32 = 0x3a29dc;
/// `_AddMenacePoint`: the sum (r5) of the menace points of the acting player's
/// side (r10: its team; r4 the network object), added up for players 1-4 only,
/// before the test for 5000 (a Creature comes, +2000 points): the runner adds
/// players 5-8's (revs-run eight.rs).
pub const MENACE_SUM: u32 = 0x12f20c;
/// Their pointer slots (__nl_symbol_ptr), read by the HUD and the mission
/// task: revs-run eight.rs points them at the new places.
pub const MENACE_SLOT: u32 = 0x36eb8c;
pub const SCORE_SLOT: u32 = 0x36eb90;
/// The event handlers of players 4-7 (`GM_CtrlMain_EventHandler`, 0x110
/// bytes each; the game makes 0-3): revs-run eight.rs.
pub const HANDLERS: u32 = STATICS + 0x100;
pub const HANDLER_SIZE: u32 = 0x110;

/// Literals whose pc-relative address is m_aMenace / m_aScore (as an
/// address or a direct read): (instruction, literal). Found with
/// out/research8/pcref.py; all in GM_CtrlMain_EventHandler.
const MENACE_LITS: &[(u32, u32)] = &[
    (0x12a8c8, 0x2780f8), (0x12c0d0, 0x2768e8), (0x12f114, 0x2738a4), (0x12f350, 0x273670), (0x12f36c, 0x27364c),
    (0x12f3b4, 0x273604), (0x12f3f4, 0x2735c4), (0x12f44c, 0x273570), (0x12f470, 0x27354c), (0x12f494, 0x273528),
    (0x12f4b8, 0x273504), (0x12f4c8, 0x2734f4),
];
const SCORE_LITS: &[(u32, u32)] = &[
    (0x12a89c, 0x278130), (0x12ab20, 0x277eb0), (0x12ab44, 0x277e88), (0x12ab78, 0x277e50), (0x12c0d8, 0x2768e0),
    (0x12c500, 0x2764cc), (0x12c530, 0x2764a0), (0x12c54c, 0x276484), (0x12c568, 0x276468), (0x12c5a4, 0x276428),
    (0x12c5d4, 0x2763fc), (0x12c5f0, 0x2763e0), (0x12c60c, 0x2763c4), (0x12d3e4, 0x2755e8), (0x12d414, 0x2755bc),
    (0x12d430, 0x2755a0), (0x12d44c, 0x275584), (0x12d4a8, 0x275524), (0x12d4d8, 0x2754f8), (0x12d4f4, 0x2754dc),
    (0x12d510, 0x2754c0), (0x12d780, 0x27524c), (0x12d7b0, 0x275220), (0x12d7cc, 0x275204), (0x12d7e8, 0x2751e8),
    (0x12d844, 0x275188), (0x12d874, 0x27515c), (0x12d890, 0x275140), (0x12d8ac, 0x275124), (0x12db54, 0x274e78),
    (0x12db84, 0x274e4c), (0x12dba0, 0x274e30), (0x12dbbc, 0x274e14), (0x12dc90, 0x274d3c), (0x12dcc0, 0x274d10),
    (0x12dcdc, 0x274cf4), (0x12dcf8, 0x274cd8), (0x12e888, 0x274144), (0x12e8b8, 0x274118), (0x12e8d4, 0x2740fc),
    (0x12e8f0, 0x2740e0), (0x12e990, 0x27403c), (0x12e9c0, 0x274010), (0x12e9dc, 0x273ff4), (0x12e9f8, 0x273fd8),
    (0x12ee08, 0x273bc4), (0x12ee38, 0x273b98), (0x12ee54, 0x273b7c), (0x12ee70, 0x273b60), (0x12ef0c, 0x273ac0),
    (0x12ef3c, 0x273a94), (0x12ef58, 0x273a78), (0x12ef74, 0x273a5c), (0x1301ac, 0x272820), (0x1301dc, 0x2727f4),
    (0x1301f8, 0x2727d8), (0x130214, 0x2727bc), (0x130244, 0x27278c), (0x130260, 0x272770), (0x13027c, 0x272754),
    (0x130298, 0x272738), (0x130348, 0x272684), (0x130378, 0x272658), (0x130394, 0x27263c), (0x1303b0, 0x272620),
    (0x1308b4, 0x272118), (0x1308e4, 0x2720ec), (0x130900, 0x2720d0), (0x13091c, 0x2720b4), (0x1309e4, 0x271fe8),
    (0x130a14, 0x271fbc), (0x130a30, 0x271fa0), (0x130a4c, 0x271f84), (0x130ae4, 0x271ee8), (0x130b14, 0x271ebc),
    (0x130b30, 0x271ea0), (0x130b4c, 0x271e84), (0x130bf0, 0x271ddc), (0x130c20, 0x271db0), (0x130c3c, 0x271d94),
    (0x130c58, 0x271d78), (0x131074, 0x271958), (0x13110c, 0x2718c4), (0x131128, 0x2718a8), (0x131144, 0x27188c),
    (0x1312d8, 0x2716f8), (0x1313fc, 0x2715d4), (0x1314c4, 0x27150c),
];

/// "Player <= 3" in GM_CtrlMain_EventHandler (this->peer, or a player
/// argument): 3 -> 7. Clear(EPeer) keeps 0 for a player above it.
/// (Not changed: the unrolled ranking among players 0-3, game-mode tests.)
const PEER_BOUNDS: &[u32] = &[
    0x12a894, 0x12a8c0, 0x12aa98, 0x12ab14, 0x12c0f8, 0x12c490, 0x12c4f8, 0x12d37c, 0x12d3dc, 0x12d710,
    0x12d778, 0x12d910, 0x12daec, 0x12db4c, 0x12e714, 0x12e880, 0x12e988, 0x12ee00, 0x12ef04, 0x12f288,
    0x12f760, 0x12f8f0, 0x130054, 0x1301a0, 0x130340, 0x1307d0, 0x1308ac, 0x1309d8, 0x130be8, 0x1310d0,
    0x1312cc, 0x1313f0,
    // The killer (+0x4fc) is a player, not a Ganado (its box, 8-10): GM_CtrlMain_Player::_FrameDying
    // and GM_Ai_CtrlRpc::_Main_Dying, Main (the time of a player who is down ran out: the kill is told
    // to whoever downed them), _State_Down (OnDeath), _State_Respawn ("Killed by X!").
    0x140100, 0x171840, 0x171fa8, 0x142688, 0x14c8d0,
];

/// Loops over all 46 boxes (compare with 0x2e; the constructor's with 46 * 4).
const OBJBOX_LOOPS: &[u32] = &[0xf9438, 0xf94d4, 0xf95e8, 0xf9664, 0xf96d8, 0xf974c, 0xf97f8, 0x10c248, 0x10c3a8, 0x138af0, 0x138bc4, 0x138ca8, 0x138d14, 0x138e80, 0x138efc, 0x138fbc, 0x139118, 0x1392dc, 0x139428, 0x139664, 0x1397dc];

/// Messages between players (`BioVS_Prt*`) carry players in 2 bits: the
/// header byte is type << 2 | sender, and some carry another player inside.
/// A message the game delivers to itself (`_BioVS_PrtUnreliableSend::Send`,
/// Single Player and the host's own bots) is read while it is sent: the
/// runner notes the true sender there (`MSG_DELIVER` / `MSG_DELIVERED`) and
/// gives it at the receivers' 2-bit reads (revs-run msg8.rs).
pub const MSG_DELIVER: u32 = 0xa216c;
pub const MSG_DELIVERED: u32 = 0xa2170;
/// The same for a message to a computer player of yours (read there by
/// `BioVS_Protocol::OnRecieveAIData`, as that player).
pub const MSG_DELIVER_AI: u32 = 0xa21b4;
pub const MSG_DELIVERED_AI: u32 = 0xa21b8;
/// In `OnRecieveAIData`: the store of the acting player, read from a table
/// 3 computer players wide (computer players 3-6 read past it). The runner
/// puts the right player in r3 there.
pub const MSG_AI_ACTING: u32 = 0x77e58;
/// Receivers' reads of the sender (header & 3), in every `OnRecieve`
/// (out/research8/prtflow.py).
pub const MSG_SENDER_READS: &[u32] = &[
    0x173730, 0x188d94, 0x18b1b0, 0x18b338, 0x192cfc, 0x192d44, 0x192e90, 0x1c5e24, 0x1c5f58, 0x1c60ac, 0x78b9c, 0x78c34,
    0x78ee8, 0x79414, 0x79894, 0x798ec, 0x79aac, 0x79af8, 0x79c1c, 0x79c7c, 0x79cc0, 0x79dd4, 0x7a1a4, 0x7a760, 0x7a7fc,
    0x7ad44, 0x7ad98, 0x7b400, 0x7b930, 0x7baf0, 0x7bb08, 0x7bba0, 0x7bcc4, 0x7c3f0, 0x7c940, 0x7e26c, 0x7e520, 0x7e544,
    0x7e5e8, 0x7e7e0, 0x8de10, 0x8de6c, 0x8de94, 0x8decc, 0x8e024, 0xace14, 0xad134, 0xad43c, 0xad50c, 0xad658, 0xad708,
    0xad9f8, 0xada5c, 0xe671c, 0xe6740, 0xe9e18,
];
/// `BioVS_PrtAttack`: its target (byte 1 & 3) is packed in
/// `GM_Obj_ChBase::Set_AimDamage` and read in `OnRecieve`.
pub const MSG_ATTACK_TARGET_PACK: u32 = 0xf19fc;
pub const MSG_ATTACK_TARGET_READS: &[u32] = &[0x78bc0, 0x78de8];
/// `BioVS_PrtAttack::Send` sends it to its target only (1 << target).
pub const MSG_ATTACK_SEND_TO: u32 = 0x78af4;
/// `BioVS_PrtDamage`: its attacker ((byte 1 >> 1) & 3), read in `OnRecieve`
/// (the attack's sender: Damage is sent while the Attack is read).
pub const MSG_DAMAGE_ATTACKER_READS: &[u32] = &[0x79834, 0x798c0, 0x79c80, 0x79fcc];
/// A `BioVS_PrtDamage` sent on its own: the time of a player who is down ran
/// out (_FrameDying, GM_Ai_CtrlRpc::_Main_Dying, Main) or the host's own
/// player is finished off by a computer player (Set_AimDamage, 0xf322c): its
/// attacker packed.
pub const MSG_DAMAGE_ATTACKER_PACKS: &[u32] = &[0x140158, 0x1718d8, 0x172100, 0xf322c];
/// A message from the network is queued (`_BioVS_ProtocolBase::OnRecieve`)
/// and read later in `_BioVS_ProtocolBase::Update`: its call of the
/// message's `OnRecieve` (message at r1, length r2). The runner gives the
/// true players the sender noted with it (revs-run msg8.rs, gamekit.rs
/// `Frame::Tag`).
pub const MSG_NET_READ: u32 = 0x75060;
pub const MSG_NET_READ_DONE: u32 = 0x75064;

/// The runner's `rc_at` here (startup, once): the game code carries the
/// 8-player patches (`patches`), whatever the match's player count.
pub const LAYOUT_MARK: u32 = DELEGATE_NEW_AT;

/// `BioVS_Hdl_LocSetUp_H::initJoinRPC` (Local Match host) enters the COM
/// players: `GetLocalMatch_JoinPlayerCnt` (people: 2, 3 or 4, from Create
/// Session's COM choice) above 3 skips them (`JOIN_CNT_BOUND`, made
/// players - 1), else players - people COMs go to places 2, 3, ... (i + 2,
/// flag byte this + 0x5e + i). The people past 2 join the first free place
/// below 4, so with more than 4 players the COMs must leave theirs: at
/// `JOIN_COM_SLOT` (r0 = i, r1 = i + 2, r3 = this + i) the runner puts the
/// place in r1 and the flag's base in r3 (revs-run eight.rs `at`).
pub const JOIN_CNT_BOUND: u32 = 0xa3b44;
pub const JOIN_COM_SLOT: u32 = 0xa3b78;
/// Flag bytes for COM places 4-7 (the handler's 4 bytes end at +0x5f;
/// +0x61 is another field): here instead.
pub const JOIN_COM_FLAGS: u32 = STATICS + 0x5f0;

/// `GM_CtrlMain::_Make_CtrlUnits`: `GM_CtrlMain_Fixture::Init(28)`.
const FIXTURE_INIT: u32 = 0x153594;

/// A mine (`GM_Hdl_Fix_Mine`) keeps its owner in its state: 10 * owner +
/// step (0-3 for players 1-4; `SetOwner` ignores 4-7, and every switch on the
/// state stops at 33). The mines of players 5-8 run as owner 0 (the host's
/// window explodes them, where the bots are), and the runner gives the true
/// owner where the game takes it from the state (revs-run eight.rs, by the
/// mine's fixture index): `_Main_On` at the owner (r10, `MINE_ON_OWNER`), the
/// test "this window is the owner's" for the Ganados (r0 against r10,
/// `MINE_ON_MINE`) and the "draw for the owner only" flag (r2,
/// `MINE_ON_DRAW`); `_Main_Off`'s flag (r2, `MINE_OFF_DRAW`).
/// `MINE_ON_BOX`: the host's loop over the players who can set a mine off
/// reads their boxes from a table of 4 on the stack (r3 just read for player
/// r5): the runner gives players 4-7's.
pub const MINE_ON_OWNER: u32 = 0x189384;
pub const MINE_ON_MINE: u32 = 0x1893c0;
pub const MINE_ON_DRAW: u32 = 0x18969c;
pub const MINE_OFF_DRAW: u32 = 0x189224;
pub const MINE_ON_BOX: u32 = 0x189634;
const MINE_AT: [u32; 5] = [MINE_ON_OWNER, MINE_ON_MINE, MINE_ON_DRAW, MINE_OFF_DRAW, MINE_ON_BOX];

/// The code patches for 8 players.
pub fn patches() -> Vec<crate::patches::Patch> {
    use crate::patches::Patch;
    let mut v = vec![Patch::Const { at: DELEGATE_NEW_AT, old: DELEGATE_SIZE_OLD, new: DELEGATE_SIZE }];
    v.extend(FORM.iter().map(|&(at, old, add)| Patch::Const { at, old, new: old + add }));
    v.extend(ACCESS.iter().map(|&(at, add)| Patch::Ea { at, add }));
    v.extend(ENTRY_BOUNDS.iter().map(|&(at, old, new)| Patch::Const { at, old, new }));
    // Up to 8 players: room for 8 always; the match's count (`Players`) is the
    // runner's (4: the game's own). Local Match COM players (initJoinRPC:
    // players - humans).
    {
        v.push(Patch::At { at: LAYOUT_MARK });
        v.push(Patch::Players { at: 0xa3b50, old: 4, less: 0 });
        // ... also with 4 people (COMs past 4), at places the people leave free.
        v.push(Patch::Players { at: JOIN_CNT_BOUND, old: 3, less: 1 });
        v.push(Patch::At { at: JOIN_COM_SLOT });
        // Training: ConnectTraining's places, initDelegate's COM loop.
        v.push(Patch::Players { at: 0xac1b4, old: 4, less: 0 });
        v.push(Patch::Players { at: 0x199284, old: 3, less: 1 });
        // Boxes for other players 4-7 and the 16 more fixtures (revs-run eight.rs): 46 -> 70.
        v.push(Patch::Const { at: 0x138d48, old: 0x2e, new: OBJBOX_BOXES });
        // GM_CtrlMain_Rpc::_Entry_ComRPCs / _Entry_ConnectRPCs: loops over the other players.
        v.push(Patch::Players { at: 0x14fff8, old: 4, less: 0 });
        v.push(Patch::Players { at: 0x1504e4, old: 3, less: 1 });
        // GM_CtrlMain_Rpc::_Make_CtrlUnit: room for 7 handlers in each array (the port builds 3-6).
        v.push(Patch::Const { at: 0x14e8bc, old: 0x274, new: 4 + 7 * 0xd0 });
        v.push(Patch::Const { at: 0x14e994, old: 0x214, new: 4 + 7 * 0xb0 });
        // GM_CtrlMain_ObjBox: its per-box tables move out (room for 54 boxes).
        v.push(Patch::Const { at: 0x1532e0, old: OBJBOX_SIZE_OLD, new: OBJBOX_SIZE });
        v.extend(OBJBOX_ACCESS.iter().map(|&(at, add)| Patch::Ea { at, add }));
        v.extend(OBJBOX_LOOPS.iter().map(|&at| Patch::Const { at, old: 0x2e, new: OBJBOX_BOXES }));
        v.extend(BOX_RANGES.iter().map(|&(at, old)| Patch::Const { at, old, new: old + BOX_SHIFT + if old >= BULLETS_OLD { FIX_EXTRA } else { 0 } }));
        v.push(Patch::Const { at: 0x138d94, old: 0xb8, new: OBJBOX_BOXES * 4 });
        // Scores and menace points for 8 (GM_CtrlMain_EventHandler).
        v.extend(MENACE_LITS.iter().map(|&(at, old)| Patch::Const { at, old, new: old.wrapping_add(MENACE.wrapping_sub(MENACE_OLD)) }));
        v.extend(SCORE_LITS.iter().map(|&(at, old)| Patch::Const { at, old, new: old.wrapping_add(SCORE.wrapping_sub(SCORE_OLD)) }));
        v.extend(PEER_BOUNDS.iter().map(|&at| Patch::Const { at, old: 3, new: 7 }));
        // GM_CtrlMain_Equip::Init(13, ..): weapon objects are indexed by box: one per box.
        v.push(Patch::Const { at: 0x1535e8, old: 0xd, new: OBJBOX_BOXES });
        // ... and the plagas (what comes out of a Ganado's head) by box too: 7, for
        // boxes 0-6 (players 0-3, Ganados 4-6). The Ganados are 8-10 here: unchanged,
        // the first plaga to come out was past the end of the list (a call to 0 from
        // GM_ObjBase::Entry, 0xf9a94).
        v.push(Patch::Const { at: 0x1535ec, old: PLAGAS_OLD, new: PLAGAS_OLD + BOX_SHIFT });
        // Fixtures for 32 trap places (FIXTURES): the Fixture's count, the fixture
        // objects (GM_CtrlMain_ObjFactory::_Make_Fixture: new[] of 28 x 0x560, made
        // unrolled for 0 then a loop of 27 / 26; Rent_ObjFixture and Term: the end of
        // the array), and "(box - 8) < 28: a fixture" in _Check_Cond_Trg_Floor.
        v.push(Patch::Const { at: FIXTURE_INIT, old: FIXTURES_OLD, new: FIXTURES });
        v.push(Patch::Const { at: 0x139ea8, old: 4 + FIXTURES_OLD * FIX_OBJ_SIZE, new: 4 + FIXTURES * FIX_OBJ_SIZE });
        v.push(Patch::Const { at: 0x139eb8, old: FIXTURES_OLD, new: FIXTURES });
        v.push(Patch::Const { at: 0x139ed4, old: FIXTURES_OLD - 1, new: FIXTURES - 1 });
        v.push(Patch::Const { at: 0x139eec, old: FIXTURES_OLD - 2, new: FIXTURES - 2 });
        v.push(Patch::Const { at: 0x139f64, old: FIXTURES_OLD * FIX_OBJ_SIZE, new: FIXTURES * FIX_OBJ_SIZE });
        v.push(Patch::Const { at: 0x13aa00, old: FIXTURES_OLD * FIX_OBJ_SIZE - 0x80, new: FIXTURES * FIX_OBJ_SIZE - 0x80 });
        v.push(Patch::Const { at: 0x13b204, old: FIXTURES_OLD * FIX_OBJ_SIZE, new: FIXTURES * FIX_OBJ_SIZE });
        v.push(Patch::Const { at: 0x15c498, old: FIXTURES_OLD - 1, new: FIXTURES - 1 });
        // Mines of players 5-8: their owner (MINE_*).
        v.extend(MINE_AT.iter().map(|&at| Patch::At { at }));
        // Players in messages (MSG_*).
        v.push(Patch::At { at: MENACE_SUM });
        v.push(Patch::At { at: MSG_DELIVER });
        v.push(Patch::At { at: MSG_DELIVERED });
        v.push(Patch::At { at: MSG_DELIVER_AI });
        v.push(Patch::At { at: MSG_DELIVERED_AI });
        v.push(Patch::At { at: MSG_AI_ACTING });
        v.push(Patch::At { at: MSG_NET_READ });
        v.push(Patch::At { at: MSG_NET_READ_DONE });
        v.push(Patch::Field { at: MSG_ATTACK_TARGET_PACK, wide: false });
        v.extend(MSG_DAMAGE_ATTACKER_PACKS.iter().map(|&at| Patch::Field { at, wide: false }));
        let reads = [MSG_SENDER_READS, MSG_ATTACK_TARGET_READS, MSG_DAMAGE_ATTACKER_READS, &[MSG_ATTACK_SEND_TO]];
        v.extend(reads.iter().flat_map(|r| r.iter()).map(|&at| Patch::Field { at, wide: true }));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patches::Patch;

    /// Everything the partner's panel shows comes from the moved records, and
    /// no instruction is moved twice.
    #[test]
    fn partner_panel_reads_the_moved_records() {
        let list = patches();
        for at in PARTNER_PANEL {
            let adds: Vec<u32> = list.iter().filter_map(|p| if let Patch::Ea { at: a, add } = *p { (a == at).then_some(add) } else { None }).collect();
            assert_eq!(adds, [RECORDS - RECORDS_OLD], "{at:#x}");
        }
        let mut sites: Vec<u32> = ACCESS.iter().map(|a| a.0).collect();
        sites.sort();
        assert!(sites.windows(2).all(|w| w[0] != w[1]));
    }

    /// What a bullet hit and who shot it: `GM_Hdl_BullBase::_Hit_Eff_Normal`
    /// (the Gatling's mark and sparks) and `_Main_Hit_Attach` (a shot that
    /// sticks: an empty object here is a call to 0).
    #[test]
    fn bullet_hits_read_the_moved_boxes() {
        let list = patches();
        for at in [0xfb840, 0xfb938, 0xfb95c, 0xfc224, 0xfc27c] {
            let adds: Vec<u32> = list.iter().filter_map(|p| if let Patch::Ea { at: a, add } = *p { (a == at).then_some(add) } else { None }).collect();
            assert_eq!(adds, [OB_W1], "{at:#x}");
        }
    }

    /// A door is held open by a character in the doorway: every read of the
    /// boxes in `GM_Hdl_Fix_Door::_Check_DoorAreaInCharObj` is moved. With one
    /// left (0x109308) the fortress's second door shut in the face of whoever
    /// opened it.
    #[test]
    fn door_area_reads_the_moved_boxes() {
        let list = patches();
        for (at, table) in [(0x109284, OB_B1), (0x1092a4, OB_B1), (0x1092b4, OB_W1), (0x109308, OB_W1)] {
            let adds: Vec<u32> = list.iter().filter_map(|p| if let Patch::Ea { at: a, add } = *p { (a == at).then_some(add) } else { None }).collect();
            assert_eq!(adds, [table], "{at:#x}");
        }
        let mut sites: Vec<u32> = OBJBOX_ACCESS.iter().map(|a| a.0).collect();
        sites.sort();
        assert!(sites.windows(2).all(|w| w[0] != w[1]));
    }
}
