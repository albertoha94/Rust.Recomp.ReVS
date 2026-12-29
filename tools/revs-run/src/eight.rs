//! 8 players (0.4), match side: the places where the game builds a match
//! for "you + 3 others" (out/plans/0.4-eight-players.md, docs/DEVELOPMENT.md
//! "8 players").
//!
//! One build serves every count. The code patches (revs-analyze eight.rs
//! `patches()`) are always in the recompiled game: room for 8 everywhere,
//! whatever the count. The count itself is read at run time: `--players=N`
//! (2-8; the launcher's "Players in a match"), `players()`; 4 when the game
//! code has no patches (`layout()`), in a team battle (`TEAM_BATTLE`), and at
//! least 4 in a Local Match. With 4 the moved layout stays (tables of 8,
//! boxes from 4 on moved up) and the hooks that follow it run, but nobody is
//! entered past player 4, so the match plays as the game's own.
//!
//! - `BioVS_Protocol::GetRPCPlayerNo(ERpcIndex)`: the game reads a 4 x 3 table
//!   (static 0x31f14c: the other players in order, skipping your own). It is
//!   answered here for any number of players: index i is player i, or i + 1
//!   from your own number on.
//! - `BioVS_Protocol::BoxEntryIDToPlayerNo(box)`: the same table, from a
//!   player's box (0 you, 1-3 the others, else -1). Answered for boxes
//!   4..others too, so players 4-7 act (damage, score) as themselves; except
//!   in `GM_Obj_ChBase::SyncPositionAndAnimation`, which keeps -1 (with a
//!   player 4-7 it froze the match: its sync slots are for 4).
//! - `GM_CtrlMain_ObjBox::Get_UseBoxId(kind, index)`: boxes come in groups,
//!   each kind's first box in a static table (0x31f7b8): 0 you, 1-3 the
//!   other players, 4-6 the Ganados, 7 one more character, 8-35 the fixtures
//!   and 36-45 the bullets (46 in all). With more players every box from 4
//!   on moves up by 4: the players are 0-7, the Ganados 8-10, and so on; the
//!   fixtures grow from 28 to 44 (32 trap places, revs-analyze `FIXTURES`):
//!   12-55, and the bullets move up by 16 more: 56-65 (66 boxes; room for 70
//!   by a patch). The game names some of these ranges as numbers too ("box
//!   1-3", "box 0-6": the characters); patches in revs-analyze eight.rs
//!   move those the same way.
//! - `GM_CtrlMain_Rpc::Init(n, ..)`: made with n = 3, once, at the program's
//!   start; room for 7 others instead, whatever the number is then. (`GM_CtrlMain_Enemy::Init(3, ..)` is the Ganados, kind-2
//!   boxes 4-6: not per player, left alone.)
//! - `BioVS_CommonData::GetTraCharID(i)`: Training's characters, a byte each
//!   by player (0 you, 1-3 COM 1-3; chosen in the setup).
//!   `BioVS_Hdl_TraSetUp::initDelegate` enters peers 1.. with i = 0.. (the
//!   setup's OK enters peers 1-3 again with 1-3); for COM 4-7 (i 3-6) the
//!   port answers the character picked on the setup's rows 5-8 (`tra_char`;
//!   character select for those rows: `TRA_CHANGE`, `TRA_CHAR_GET` /
//!   `TRA_CHAR_SET`). Other callers are left alone.
//! - Players 5-8's models: a second `GM_CtrlMain_Data` holds them (`BOTS`,
//!   `load_bots`): the game's own `Create_ChRPC` loads each bot's character
//!   (its record: Training's pick, the Local Match host's), ended and made
//!   again each match. Names: `ENTRY_AI` (COM n numbered after the game's).
//!   Colours: twins.rs.
//! - Traps: `GM_CtrlMain_Fixture::Set_TrapEntry` gives each player 4 places
//!   at the end of the fixtures, 32 in all now (players 5-8 at 12-27). A
//!   mine keeps its owner in its state (players 1-4 only): players 5-8's
//!   run as owner 0 (the host), and the port answers their owner where the
//!   game takes it (`GM_Hdl_Fix_Mine::GetOwner`, `MINE_*` code patches),
//!   from the place the mine is at (`trap_owner`). The host's loop over the
//!   players who can set a mine off (`_Main_On`, `GetGamePlayers` long, a
//!   box table of 4 on the stack) gets players 4-7's boxes (`MINE_ON_BOX`).
//! - Scores: `GM_CtrlMain` makes 4 `GM_CtrlMain_EventHandler`s (+0x50..),
//!   one per player; `Get_CtrlEveHandler()` picks the acting player's. The
//!   port keeps players 4-7's in fixed memory (revs-analyze eight.rs
//!   HANDLERS), clears them when the game clears player 3's, and hands them
//!   out for players 4-7. The score and menace arrays move to room for 8
//!   (patches); their pointer slots are pointed there when a match is made.
//!   A score message carries the whole score (`PrtScore`), and a window
//!   credits an attacker with its hits on its own player: in Local Match a
//!   guest credits bots too. Those points go to the host instead
//!   (`ADD_SCORE`, gamekit.rs `Frame::Score`, `add_bot_score`): a bot's
//!   score changes in the host's window only. In a split-screen the first
//!   window counts every hit of a computer player itself (`left_to_first`).
//! - Team battle: played by 4 (`TEAM_BATTLE`, `update_team`).
//! - The score list (`GM_CtrlLyt_Score`): 4 `ScoreInfo` rows, each its own
//!   layout (`Sub_lytScore1..4`, 20 points apart). When the game draws row
//!   4, the port draws it again for players 5..8: score, menace bar and
//!   label set to that player's, moved down 20 points a row (lyt.rs
//!   `score_row`), then everything put back. The labels pick tile n of a
//!   17-point grid on their sheet; P5-P8 are drawn into the free tiles after
//!   P4 when the sheet is uploaded (textures.rs).
//!
//! - `GM_CtrlMain_Rpc::_Make_CtrlUnit` builds two handler arrays of 3
//!   (`GM_Hdl_Rpc_ComNormal` 0xd0 bytes at +8, `GM_Hdl_Rpc_Connect` 0xb0 at
//!   +0x10, counts at +0xc / +0x14), constructor calls unrolled. A patch
//!   makes room for 7; the port builds the others when the next unit starts
//!   (`GM_CtrlMain_Field`'s constructor, right after in `_Make_CtrlUnits`).

use crate::{crash, Cpu, Host};

/// `BioVS_Protocol::GetRPCPlayerNo(ERpcIndex) const`.
pub const GET_RPC_PLAYER_NO: u32 = 0x75acc;
/// `BioVS_Protocol::GetRPCIdx(EPeer)`: the other way (player -> computer
/// player index; its table is 4 wide: players 4-7 read the next row).
pub const GET_RPC_IDX: u32 = 0x75af4;
/// `BioVS_Protocol::BoxEntryIDToPlayerNo(long) const`, and the return
/// address of its call in `SyncPositionAndAnimation` (which sends a
/// character's position to the other windows): answered there only in Local
/// Match (in Single Player, players 4-7 there froze a match).
pub const BOX_TO_PLAYER: u32 = 0x76e8c;
const BOX_TO_PLAYER_SYNC: u32 = 0xf0850;
/// `GM_CtrlMain_ObjBox::Get_UseBoxId(long, long)`.
pub const GET_USE_BOX_ID: u32 = 0x138684;
/// `GM_CtrlMain_Rpc::Init(long, long)`.
pub const RPC_INIT: u32 = 0x14f0a0;
/// `BioVS_CommonData::GetTraCharID(int)`, and its call in `initDelegate` (return address).
pub const TRA_CHAR_ID: u32 = 0x8fe0c;
const TRA_CHAR_ID_FROM_INIT: u32 = 0x1991fc;
/// Training's character select: `SetTraChangeChar(row)` (the setup's
/// `OnFrame`, after a row's character button) keeps the row at +0x3fa;
/// `GetTraCharID()` / `SetTraCharID(char)` (character select) read and set
/// that row's character, rows 0-3 only. `ResetTraSetUp()`: the defaults
/// again (Data Reset; `BioVS_CommonData::Init` sets the same at start).
const TRA_CHANGE: u32 = 0x8fe48;
const TRA_CHAR_GET: u32 = 0x8fe68;
const TRA_CHAR_SET: u32 = 0x8fe50;
const TRA_RESET: u32 = 0x8faa8;
const TRA_ROW: u32 = 0x3fa;
/// Training's stage in `BioVS_CommonData` (0x391620 + 0x3f9: `GetTraStage`).
const TRA_STAGE_AT: u32 = 0x391620 + 0x3f9;
/// The versus stage (+0x401: `GetVSStage`).
const VS_STAGE_AT: u32 = 0x391620 + 0x401;
/// `GM_CtrlMain_Fixture::Set_TrapEntry(ctrl, type, tagVector3D* at)`: the
/// acting player sets a trap. REVS_TRAP_AT=B (tests): players 5-8's traps
/// are put where box B (in this window: 0 you, 1.. the others) stands, so
/// someone soon sets them off.
const TRAP_ENTRY: u32 = 0x137df0;
/// `GM_Hdl_Fix_Normal::_Set_Exp(ctrl, ..)`: a barrel (a fixture that blows
/// up when shot) explodes; `GM_Obj_ChBase::Set_RangeDamage(this, attacker,
/// ..)`: a character caught in an explosion. Both printed with
/// REVS_EIGHT_TRAPS=1.
const BARREL_EXPLODE: u32 = 0x10b368;
/// `GM_Hdl_Fix_Normal::Main(ctrl)` (each step, each of the stage's
/// breakables: type at +0x84, 3 a barrel; its object at +4, placed at
/// +0x88): REVS_BARREL_AT=P (tests) keeps barrels where player P stands.
const FIX_NORMAL_MAIN: u32 = 0x10be94;
const FIX_TYPE: u32 = 0x84;
const FIX_OBJ: u32 = 0x4;
const FIX_OBJ_POS: u32 = 0x88;
const BARREL: u32 = 3;
/// `GM_Hdl_FixBase::SetState(state, peer, send)`: logged with
/// REVS_EIGHT_TRAPS=1 for barrels.
const FIX_SET_STATE: u32 = 0x10dd94;
/// A `GM_Hdl_Fix_Normal`'s first virtual (its destructor): tells it from
/// the other fixtures (mines...).
const FIX_NORMAL_VTABLE_0: u32 = 0x10b08c;
const CH_RANGE_DAMAGE: u32 = 0xf3b14;
/// `GM_Obj_ChBase::Set_RangeDamagePos(.., EPeer owner)`: what a blast's
/// message does to the character; the owner is the 10th argument.
const CH_RANGE_DAMAGE_POS: u32 = 0xf33dc;
const RANGE_POS_OWNER: u32 = 0x14;
/// `GM_Obj_Bullet::PeerToOwner(EPeer)`, `OwnerToPeer(EOwner)`: whose a
/// grenade is, from tables with -1 and players 1-4 (the same numbers):
/// players 5-8 read what follows (player 5's nobody's, 6-8's players 1-3's).
const PEER_TO_OWNER: u32 = 0xec938;
const OWNER_TO_PEER: u32 = 0xec920;
/// An object's kind (4 a fixture, 5 a bullet or grenade), its box, a
/// bullet's owner.
const OBJ_KIND: u32 = 0x1b4;
const OBJ_BOX: u32 = 0x224;
const BULLET_OWNER: u32 = 0x27c;
const FIRST_FIXTURE: u32 = 12;
/// `GM_Obj_Fixture::Set_AimDamage(this, attacker, ..)` (a shot hits a
/// fixture) and `Set_RangeDamage(this, attacker, damage, ..)` (a blast):
/// REVS_EIGHT_TRAPS=1 prints them for barrels (`BARREL_OBJS`), with the
/// attacker's box.
const FIX_AIM_DAMAGE: u32 = 0xf71ec;
const FIX_RANGE_DAMAGE: u32 = 0xf6714;
/// A fixture object's type (`BARREL`); the attack type that sets a barrel off.
const FIX_OBJ_TYPE: u32 = 0x236;
const AIM_SETS_OFF: u32 = 4;
/// `CH_RANGE_DAMAGE` with a barrel: the game takes the window that saw the hit
/// for the one it belongs to (state 4 + number), so a computer player's was
/// player 1's. Its stack: the attacker, whose blast it is, who hit you last.
/// They are put right at the next call: `doChSet_RangeDamage` (you, the
/// computer players' and the enemies' own window), or `BOX_TO_PLAYER` (somebody
/// else's character: the blast's message).
const CH_RANGE_DO: [u32; 3] = [0xed914, 0xee520, 0xeea38];
const CH_RANGE_DO_FROM: u32 = 0xf3c78;
const CH_RANGE_SEND_FROM: u32 = 0xf4240;
const RANGE_ATTACKER: u32 = 0x3c;
const RANGE_OWNER: [u32; 2] = [0x5c, 0x60];
/// Who set off the barrel at each fixture place, or whose mine (players 1-4)
/// is there: it may set a barrel off.
static BLAST_BY: std::sync::Mutex<[Option<u32>; revs_analyze::eight::FIXTURES as usize]> = std::sync::Mutex::new([None; revs_analyze::eight::FIXTURES as usize]);
/// The barrels' objects seen this run (REVS_EIGHT_TRAPS).
static BARREL_OBJS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
/// COM 4-7's characters in Training (0 Chris, 1 Jill, 2 Wesker), picked on
/// its setup like COM 1-3's (rows8.rs); kept for the session as the game
/// keeps COM 1-3's (+0x3f1..). Defaults: COM 1-3's (Jill, Chris, Wesker),
/// then Jill.
const TRA_DEFAULTS: [u8; 4] = [1, 0, 2, 1];
static TRA_CHARS: std::sync::Mutex<[u8; 4]> = std::sync::Mutex::new(TRA_DEFAULTS);

/// Training's COM 4-7 (player `p` 4-7): the character picked on the setup.
pub fn tra_char(p: u32) -> u32 {
    TRA_CHARS.lock().unwrap().get(p.wrapping_sub(4) as usize).copied().unwrap_or(0) as u32
}
/// `GM_CtrlMain_Field::GM_CtrlMain_Field()`: the next unit after the Rpc one.
pub const FIELD_CTOR: u32 = 0x131f6c;
/// `GM_CtrlMain_ObjBox::GM_CtrlMain_ObjBox()`: remembered for REVS_EIGHT_POS.
pub const OBJBOX_CTOR: u32 = 0x138d60;
/// `GM_CtrlMain::Get_CtrlEveHandler() const` and `GM_CtrlMain_EventHandler::Clear(EPeer)`.
pub const GET_EVE_HANDLER: u32 = 0x15066c;
pub const EVE_CLEAR: u32 = 0x12c080;
/// `BioVS_NetworkDelegate::GetInstance()`; its acting player (-1: the one at +0x11ec).
pub const NET_INSTANCE: u32 = 0x74058;
const ACTING_PEER: u32 = 0x11f0;
const ACTING_PEER_ELSE: u32 = 0x11ec;
/// `GM_CtrlMain_Fixture::Set_FixEntry(ctrl, index, type)`: a fixture made at
/// `index`; a trap when called from `Set_TrapEntry` (the acting player's
/// place: `count - 4 * player - 1..4`) or from the messages that make one in
/// the other windows (`BioVS_PrtFixCreate`, `BioVS_PrtReqFixCreate`; the
/// place is sent as a byte), or from the event item with mines
/// (`Happening_Mine::Begin`: the places of the player who used it). Places 12-27 are
/// players 5-8's (`trap_owner`).
const FIX_ENTRY: u32 = 0x137cdc;
const FIX_ENTRY_FROM_TRAP: [u32; 4] = [0x137f58, 0x18b4f8, 0x18b74c, 0x18775c];
/// `GM_Hdl_Fix_Mine::SetOwner(EPeer)` and `GetOwner()`; a fixture handler's
/// index (`GM_Hdl_FixBase::Init`).
const MINE_SET_OWNER: u32 = 0x188de4;
const MINE_GET_OWNER: u32 = 0x188e64;
/// `GM_Hdl_Fix_Mine::_Set_Exp(ctrl, ..)`: a mine explodes (REVS_EIGHT_TRAPS).
const MINE_EXPLODE: u32 = 0x1897d0;
const FIX_INDEX: u32 = 0x28;
/// The owner (player 4-7) of the trap at each fixture place, while it is there.
static TRAP_OWNERS: std::sync::Mutex<[Option<u32>; revs_analyze::eight::FIXTURES as usize]> = std::sync::Mutex::new([None; revs_analyze::eight::FIXTURES as usize]);
/// `GM_CtrlMain_Fixture::Get_ObjState(char)` (research: a negative fixture index).
pub const FIX_OBJ_STATE: u32 = 0x135118;
/// `GM_CtrlLyt_Score::Draw(GM_CtrlMain*)`: the score list; its rows
/// (`ScoreInfo`, 0x48 bytes) are at this + 0x48 * row.
pub const SCORE_LIST_DRAW: u32 = 0x9b320;
const ROW_SIZE: u32 = 0x48;
/// `ScoreInfo::Draw(menace)` and `ScoreInfo::SetScore(score, bool)`.
pub const ROW_DRAW: u32 = 0x99934;
const ROW_SET_SCORE: u32 = 0x997e4;
/// `LYT_Cmp_Image::Set_ImgFocus(n)` (tile n of the image's grid: rect at
/// +0x98..+0xa4) and `Set_PltNo(n)` (palette at +0xac).
const SET_IMG_FOCUS: u32 = 0x31d14;
const SET_PLT_NO: u32 = 0x31cc4;
/// `GM_CtrlMain_EventHandler::OnKillPlayer(EPeer victim, ..)`: the killer's
/// handler counts its kills of each player at +0x40 + 4 * victim (room for
/// 4: victims 4-7 would count in the words after it, the results' "Killed
/// by" counts). Those are counted by the port (`kills`). REVS_EIGHT_KILLS=1:
/// every call printed. (Kills of and by P5-P8 reach it through msg8.rs:
/// the messages carry players in 2 bits.)
pub const KILL_PLAYER: u32 = 0x130764;
/// `GM_Ai_DefParam::UpdateLookFlg(GM_CtrlMain*, GM_CtrlSub_MvtHandler*)`, a
/// computer player's per-frame look at its targets. Its `GM_Ai_DefParam`
/// keeps 4 target slots (+0x8, players' box numbers), the enemies' slot
/// numbers at +0x20 (3 at most, count +0x40) and a team mate's at +0x1c
/// (count +0x3c); `GM_Ai_CtrlRpc::_Set_TeamTrgObj` fills them with players
/// 0-3 only. With more players the port puts the 3 nearest other players in
/// the enemy slots now and then (free for all only: no team mates).
const UPDATE_LOOK: u32 = 0x18638c;
/// `BioVS_Protocol::PlayerNoToBoxEntryID(EPeer) const`: -1 for players 4-7
/// (its table is 4 wide). The other way of `BOX_TO_PLAYER`.
const PLAYER_TO_BOX: u32 = 0x77420;
/// `GM_Ctrl_ObjScriptCh::_Hit_GunAttack(GM_CtrlMain*, long, short)`: tries
/// entry r2 of the attacker's hit list (a box; -1: none) and returns 1 on a
/// hit (`_Cmd_Ch_AtkWep` then stops; else it tries the next entry). It casts
/// the box's object and calls its vtable without checking for none: a box
/// with no object (-1 reads the guard word, OBJBOX_GUARD) is skipped here as
/// "no hit" (it crashed calling 0, an 8-player match at frame ~6300).
/// REVS_EIGHT_HITS=1: hit boxes whose object has no type, printed.
const HIT_GUN: u32 = 0x115c74;
/// Players 5-8's models. `GM_CtrlSub_MvtHandler::Entry(ctrl, kind, box, ..)`
/// gives a player box 0-3 the model loaded for it (`GM_CtrlMain_Data` +0x2a4
/// + 0x2c * box: you, COM 1-3); other boxes ask
/// `GM_CtrlMain_Data::Get_ChUseMdl(character, 0)`, which for the playable
/// characters is model 0: yours. For player boxes 4-7 the port answers their
/// own model (`BOTS`), or, if it didn't load, the model of a COM (1-3)
/// playing the same character, noted from
/// `GM_CtrlMain_Rpc::Set_ChEntry(ctrl, rpc, i, character)`.
const RPC_SET_CH: u32 = 0x14f55c;
/// `GM_CtrlMain_Player::Set_ChEntry(ctrl, character, 0, .., ..)`: your
/// character (box 0, r2), for `player_chars`.
const PL_SET_CH: u32 = 0x13df0c;
const MVT_ENTRY: u32 = 0x15bf24;
const CH_USE_MDL: u32 = 0x119400;
const CH_USE_MDL_FROM_ENTRY: u32 = 0x15c080;
const MDL_POOL: u32 = 0x2a4;
const MDL_SIZE: u32 = 0x2c;
/// Each player box's character (Rpc::Set_ChEntry: box i + 1), and the box
/// MvtHandler::Entry is entering (kind 1: a player).
static BOX_CH: std::sync::Mutex<[Option<u32>; 8]> = std::sync::Mutex::new([None; 8]);
static ENTERING: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
/// Player boxes 4-7 as entered this match: the box whose loaded model they
/// are drawn with (0: yours, when no COM 1-3 plays their character; Local
/// Match bots can pick any), or their own box (4-7): their own model (`BOTS`).
static PLAYED: std::sync::Mutex<[Option<u32>; 8]> = std::sync::Mutex::new([None; 8]);

/// Players 5-8's own models. A match's characters are loaded into
/// `GM_CtrlMain_Data` (0x1b64 bytes, one per match): `Create_ChPL` (yours)
/// and `Create_ChRPC(i)` (the others, i 0-2), each into a data slot (4,
/// 5 + i: per-slot arrays of 15-24 at +0x0 / +0x40 / +0xa0 and their
/// counts, all taken by the stage, enemies, weapons ...) and a model table
/// (`GM_Element_MdlTbl` + 4 start indices, 0x2c bytes at +0x2a4 + 0x2c *
/// box, 13 of them; boxes 0-3 the players). There is no free slot for 4
/// more, so players 4-7 get a second `GM_CtrlMain_Data` of their own (the
/// "bot data", made with the game's constructor, nothing else loaded): the
/// game's own `Create_ChRPC(bot data, i)` for i 3-6 (`GetRPCPlayerNo`
/// answers player i + 1: their record's character) loads each into slot 5 + i
/// and table i + 1 (= its box) there, its model tables set up like COM 1's
/// (`MdlTbl::Init` with the same counts and start indices). It is done when
/// the game's last `Create_ChRPC(2)` has loaded (the data-load task calls it
/// until it returns 1), and the game's end of the data (`Term_Extra`, `Term`,
/// `PurgeTex`, the destructor) is done to the bot data too. `CH_USE_MDL`
/// then answers boxes 4-7 their own table, so each bot is drawn as the
/// character it plays, with its own outfit texture (recolor.rs paints it).
/// If a load fails, that bot borrows a COM's model as before (twins.rs).
const CREATE_CH_RPC: u32 = 0x11f24c;
const DATA_CTOR: u32 = 0x11a070;
const DATA_DTOR: u32 = 0x119924;
const DATA_TERM: u32 = 0x11b5ec;
const DATA_TERM_EXTRA: u32 = 0x11aefc;
const DATA_PURGE_TEX: u32 = 0x1196b0;
const PURGE_FROM_TERM_EXTRA: u32 = 0x11af5c;
const DATA_SIZE: u32 = 0x1b64;
/// `GM_Element_MdlTbl::Init(figures, actions, textures)`: the counts it
/// keeps at +0xc / +0x10 / +0x14; the start indices after the table (+0x24).
const MDL_INIT: u32 = 0x163ff0;
const MDL_COUNTS: u32 = 0xc;
const MDL_STARTS: u32 = 0x24;

struct Bots {
    /// The match's `GM_CtrlMain_Data`, and players 4-7's (0: none).
    real: u32,
    data: u32,
    /// Players whose own model loaded, and their record's character (0-2).
    loaded: [Option<u32>; 8],
}
static BOTS: std::sync::Mutex<Bots> = std::sync::Mutex::new(Bots { real: 0, data: 0, loaded: [None; 8] });
/// Set while the port calls the data's functions itself.
static IN_BOTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The characters players 4-7's own models were loaded as, kept for the
/// results after the match data ended (until the next match loads).
static MODEL_CH: std::sync::Mutex<[Option<u32>; 8]> = std::sync::Mutex::new([None; 8]);

/// Player `p` (4-7) had its own model this match: its record's character
/// (0 Chris, 1 Jill, 2 Wesker: the results' pictures, recolor.rs).
pub fn bot_char(p: u32) -> Option<u32> {
    MODEL_CH.lock().unwrap().get(p as usize).copied().flatten()
}

/// Player `p`'s (4-7) character in this match's records (0 Chris, 1 Jill,
/// 2 Wesker): what its own model is loaded as (`load_bots`). Single Player:
/// Training's pick; Local Match: the host's (guests take them in with
/// `LoadData`). None without the protocol or before a record is entered.
pub fn record_char(h: &Host, c: &mut Cpu, p: u32) -> Option<u32> {
    if !(4..8).contains(&p) {
        return None;
    }
    let net = crate::guest_call(c, NET_INSTANCE, &[]);
    if net == 0 {
        return None;
    }
    let ch = h.rd32(net + 4 + revs_analyze::eight::RECORDS + revs_analyze::eight::RECORD_SIZE * p);
    (ch < 3).then_some(ch)
}

// ---- Players 5-8's names ----
//
// The game names its computer players itself: `initDelegate` (Training,
// Single Player) and `initJoinRPC` (the Local Match host) enter COM i (0..,
// in place order after the people) with `EntryAI(peer, name, ..)`, the name
// being text 0x156 + i ("COM 1".."COM 3" in English and Spanish, "COM1" in
// Japanese and Chinese, "IA 1" in French) made narrow. The table has 3 of
// them: for COM 4.. (i 3-6) it read the texts after them ("Training", its
// help text, "Quit Training?"), copied into a 0x40-byte stack buffer: the
// Spanish ones overran it, so `com_text_id` has them read COM 1's. `ENTRY_AI`
// gives them the next numbers in the same text's form (`com_name`), so in
// Single Player P5-P8 are COM 4-7, with 2 people P3-P8 are COM 1-6, with 4
// people P5-P8 are COM 1-4. The name goes in the player's record (protocol
// + RECORDS + 0x98 p + 0x15), where the game reads its own players' names
// (`GetEntryNameUncode`), and the guests get it from the host with the rest
// of the record (`LOAD_SEND`): rows8.rs shows it (`bot_name`).

/// `BioVS_Protocol::EntryAI(EPeer, const char* name, EPCType, bool)`, and its
/// calls in `initJoinRPC` (COM i at the caller's sp + 0x24) and Training's
/// `initDelegate` (i at sp + 0x1c).
const ENTRY_AI: u32 = 0x76094;
const ENTRY_AI_FROM_JOIN: u32 = 0xa3c8c;
const ENTRY_AI_FROM_TRA: u32 = 0x199280;
/// `Bio4_ResTextSys` (static), `Get_Game(id)`, and COM 1's name.
const TEXT_SYS: u32 = 0x38f4dc;
const GET_GAME: u32 = 0x6e2c4;
const COM_1_TEXT: u32 = 0x156;
/// A record's name (a C string; the game's buffer is 0x3f long).
const RECORD_NAME: u32 = 0x15;
const NAME_MAX: u32 = 0x3f;
/// Free guest memory for the name handed to `EntryAI` (revs-analyze eight.rs
/// STATICS + 0xa00, past rows8.rs's texts).
const NAME_BUF: u32 = revs_analyze::eight::STATICS + 0xa00;

/// `Get_Game`'s returns in `initDelegate` (Training) and `initJoinRPC` (the
/// Local Match host) where COM i's name is read (text 0x156 + i), before
/// it is copied narrow into a 0x40-byte buffer on the stack, unbounded.
const COM_TEXT_FROM_TRA: u32 = 0x1991a4;
const COM_TEXT_FROM_JOIN: u32 = 0xa3bd8;

/// The text `Get_Game` (called from `lr`) reads instead of `id`: COM 4 and
/// later read COM 1's. Past the game's 3 COM names are long texts (Spanish:
/// "¿Abandonar entrenamiento?" and Training's help), and copying one
/// overran the buffer and smashed the stack (Training with 8 players in
/// Spanish stopped). `ENTRY_AI` names them right after anyway.
pub fn com_text_id(lr: u32, id: u32) -> u32 {
    if (lr == COM_TEXT_FROM_TRA || lr == COM_TEXT_FROM_JOIN) && id > COM_1_TEXT + 2 {
        COM_1_TEXT
    } else {
        id
    }
}

/// COM `n`'s name in the game's own form: COM 1's text (the game's
/// language) with its number changed to `n` ("COM 4", "COM4", "IA 4").
pub fn com_name(h: &Host, c: &mut Cpu, n: u32) -> Vec<u16> {
    let text = crate::guest_call(c, GET_GAME, &[TEXT_SYS, COM_1_TEXT]);
    let one: Vec<u16> = if text == 0 { Vec::new() } else { (0..NAME_MAX).map(|k| h.rd16(text + 2 * k)).take_while(|&u| u != 0).collect() };
    numbered(&one, n)
}

/// `one` (COM 1's name) with its last number changed to `n`; "COM n" if it
/// has none.
fn numbered(one: &[u16], n: u32) -> Vec<u16> {
    let digit = |u: u16| (u16::from(b'0')..=u16::from(b'9')).contains(&u);
    let Some(end) = one.iter().rposition(|&u| digit(u)) else { return format!("COM {n}").encode_utf16().collect() };
    let start = one[..end].iter().rposition(|&u| !digit(u)).map_or(0, |k| k + 1);
    let mut v = one[..start].to_vec();
    v.extend(n.to_string().encode_utf16());
    v.extend_from_slice(&one[end + 1..]);
    v
}

/// Players 4-7's names as last read from their records (the results come
/// after the match's records may be gone).
static BOT_NAMES: std::sync::Mutex<[Option<Vec<u16>>; 8]> = std::sync::Mutex::new([None, None, None, None, None, None, None, None]);

/// Player `p`'s name (P1-P4 too, in a match): the one its record has (the game's way of
/// naming COMs, `ENTRY_AI`; the host's in a Local Match), else the last one
/// seen, else COM p (Single Player's numbers).
pub fn bot_name(h: &Host, c: &mut Cpu, p: u32) -> Vec<u16> {
    if p > 7 {
        return Vec::new();
    }
    let net = crate::guest_call(c, NET_INSTANCE, &[]);
    if net != 0 {
        let at = net + 4 + revs_analyze::eight::RECORDS + revs_analyze::eight::RECORD_SIZE * p + RECORD_NAME;
        // Made wide as the game does (`GetEntryNameUncode`: each byte, signed).
        let name: Vec<u16> = (0..NAME_MAX).map(|k| h.rd8(at + k)).take_while(|&b| b != 0).map(|b| b as i8 as i16 as u16).collect();
        if !name.is_empty() {
            BOT_NAMES.lock().unwrap()[p as usize] = Some(name.clone());
            return name;
        }
    }
    if let Some(name) = BOT_NAMES.lock().unwrap()[p as usize].clone() {
        return name;
    }
    com_name(h, c, p)
}

/// `BioVS_Protocol::GetEntryNameUncode(EPeer, u16*, len, ..)`: where the
/// game reads a player's name (the lobbies, `SetVSInfoName`, and in the match
/// the boss and happening events, respawns, deaths, damage and item gifts).
/// REVS_EIGHT_NAMES=1 (research): each caller asking for players 5-8, once.
const NAME_UNCODE: u32 = 0x77494;

/// `GM_CtrlLyt_AnnounceMessage::ShowMessage(id, texts..)`: the match's
/// announcements (kills, ..), with players' names in them (REVS_EIGHT_NAMES).
const SHOW_MESSAGE: u32 = 0xc0d80;

fn names_log(h: &Host, c: &mut Cpu) {
    static SEEN: std::sync::Mutex<Vec<(u32, u32)>> = std::sync::Mutex::new(Vec::new());
    let (peer, lr) = (c.r[1], c.r[14]);
    if !(4..8).contains(&peer) || std::env::var_os("REVS_EIGHT_NAMES").is_none() || SEEN.lock().unwrap().contains(&(lr, peer)) {
        return;
    }
    SEEN.lock().unwrap().push((lr, peer));
    let at = c.r[0] + revs_analyze::eight::RECORDS + revs_analyze::eight::RECORD_SIZE * peer + RECORD_NAME;
    let text = |at: u32| -> String { (0..NAME_MAX).map(|k| h.rd8(at + k)).take_while(|&b| b != 0).map(char::from).collect() };
    let entry = text(c.r[0] + 0x1c + 0x38 * peer);
    println!("eight: name of P{} asked from {lr:#x}: record says \"{}\", entry \"{entry}\" f{}", peer + 1, text(at), h.gfx.as_ref().map_or(0, |g| g.frames));
}

/// Local Match: the COMs' characters (COM 1 first) for this session: the ones
/// the game drew when its lobby opened, or player 1's picks. The game enters
/// its COMs again after every screen and on OK, with new random ones: the
/// match had others than the lobby showed.
static LOBBY_CHARS: std::sync::Mutex<[Option<u32>; 8]> = std::sync::Mutex::new([None; 8]);

/// `BioVS_UserData` (static): what was chosen for Local Match last, taken up
/// when its button on the main menu is pressed (`BioVS_Hdl_Ttl_TMenu`): the
/// type, the stage, how many people (2-4), your character.
const USER: u32 = 0x38f56c;
const USER_TEAM: u32 = 0x40e;
const USER_STAGE: u32 = 0x40f;
const USER_PEOPLE: u32 = 0x410;
const USER_CHAR: u32 = 0x411;
/// `BioVS_CommonData` + Training's characters (you, COM 1-3) and stage.
const TRA_GAME_CHARS: u32 = 0x3f1;
const TRA_STAGE: u32 = 0x3f9;

/// The Match screen's settings (Training's) for a session with `people`.
pub fn to_session(h: &mut Host, people: u32) {
    set_people(people);
    h.wr8(USER + USER_TEAM, h.rd8(COMMON + TRA_TEAM));
    h.wr8(USER + USER_STAGE, h.rd8(COMMON + TRA_STAGE));
    h.wr8(USER + USER_PEOPLE, people as u8);
    h.wr8(USER + USER_CHAR, h.rd8(COMMON + TRA_GAME_CHARS));
    let mut chars = LOBBY_CHARS.lock().unwrap();
    for k in 1..8 {
        chars[k as usize - 1] = Some(if k < 4 { h.rd8(COMMON + TRA_GAME_CHARS + k) as u32 } else { tra_char(k) });
    }
    println!("match screen: to a session: stage {}, character {}, COMs {:?}", h.rd8(USER + USER_STAGE), h.rd8(USER + USER_CHAR), *chars);
}

/// Back from the session: what was changed there stays.
pub fn to_alone(h: &mut Host) {
    h.wr8(COMMON + TRA_STAGE, h.rd8(USER + USER_STAGE));
    h.wr8(COMMON + TRA_GAME_CHARS, h.rd8(USER + USER_CHAR));
    let chars = *LOBBY_CHARS.lock().unwrap();
    for (k, ch) in (1..8u32).zip(chars).filter_map(|(k, ch)| Some((k, ch?))) {
        if k < 4 {
            h.wr8(COMMON + TRA_GAME_CHARS + k, ch as u8);
        } else {
            TRA_CHARS.lock().unwrap()[k as usize - 4] = ch as u8;
        }
    }
    println!("match screen: back from the session: stage {}, character {}, COMs {chars:?}", h.rd8(USER + USER_STAGE), h.rd8(USER + USER_CHAR));
}

/// Character select for a COM of the Local Match lobby: it was opened with
/// your own button (matchscr.rs `pressed_com`), and reads your character,
/// then sets it on OK. For a COM: that COM's instead.
fn lobby_com_select(c: &mut Cpu, addr: u32) -> bool {
    let from_select = matches!(c.r[14], LOC_CHAR_GET_FROM | LOC_CHAR_SET_FROM | SET_MY_CHAR_FROM);
    let Some(k) = crate::matchscr::pressed_com().filter(|&k| from_select && k < 8) else { return false };
    match addr {
        LOC_CHAR_GET => c.r[0] = LOBBY_CHARS.lock().unwrap()[k as usize - 1].unwrap_or(0),
        LOC_CHAR_SET => {
            LOBBY_CHARS.lock().unwrap()[k as usize - 1] = Some(c.r[1] & 0xff);
            println!("match screen: COM {k} plays character {}", c.r[1] as u8);
        }
        _ => {}
    }
    true
}

/// `BioVS_UserData::GetLocalMatch_MyChar()`, `SetLocalMatch_MyChar(char)`,
/// `BioVS_LocalConnect::setMyChar(char)`, and their calls in
/// `BioVS_Hdl_SelectChar` (the return addresses).
/// `BioVS_UserData::SetLocalMatch_JoinPlayerCnt(char)`: Create Session calls
/// it from CREATE_TEAM_PEOPLE with 2 for Team (2 people and 2 COMs).
/// Split-screen: as many as joined.
const SET_JOIN_PEOPLE: u32 = 0x9d1a4;
const CREATE_TEAM_PEOPLE: u32 = 0xa2e6c;
const LOC_CHAR_GET: u32 = 0x9d1dc;
const LOC_CHAR_GET_FROM: u32 = 0xc2858;
const LOC_CHAR_SET: u32 = 0x9d1c8;
const LOC_CHAR_SET_FROM: u32 = 0xc3298;
const SET_MY_CHAR: u32 = 0xaa214;
const SET_MY_CHAR_FROM: u32 = 0xc32e0;

/// `ENTRY_AI`: COM i (4..) gets the name COM i + 1 in the game's form; a
/// Local Match's COMs keep their character for the session (r3).
fn entry_ai(h: &Host, c: &mut Cpu) {
    let peer = c.r[1];
    if c.r[14] == ENTRY_AI_FROM_JOIN {
        let i = h.rd32(c.r[13] + 0x24) as usize;
        if let Some(ch) = LOBBY_CHARS.lock().unwrap().get_mut(i) {
            // (REVS_COM_DRAW=2,0,..: the characters drawn, for test runs.)
            let drawn = std::env::var("REVS_COM_DRAW").ok().and_then(|v| v.split(',').nth(i)?.parse().ok()).unwrap_or(c.r[3]);
            c.r[3] = *ch.get_or_insert(drawn);
        }
    }
    if !layout() || !(4..8).contains(&peer) {
        return;
    }
    let i = match c.r[14] {
        ENTRY_AI_FROM_JOIN => h.rd32(c.r[13] + 0x24),
        ENTRY_AI_FROM_TRA => h.rd32(c.r[13] + 0x1c),
        _ => return,
    };
    if i > 7 {
        return;
    }
    let name = com_name(h, c, i + 1);
    let was: String = (0..24).map(|k| h.rd8(c.r[2] + k)).take_while(|&b| b != 0).map(char::from).collect();
    // Narrow, as the game makes COM 1-3's (each unit's low byte).
    for (k, &u) in name.iter().take(NAME_MAX as usize - 1).chain([0u16].iter()).enumerate() {
        h.wr8(NAME_BUF + k as u32, u as u8);
    }
    c.r[2] = NAME_BUF;
    if std::env::var_os("REVS_EIGHT_NAMES").is_some() {
        println!("eight: P{} entered as COM {} \"{}\" (the game's text: \"{was}\")", peer + 1, i + 1, String::from_utf16_lossy(&name));
    }
}

/// Player `p` (4-7) is drawn with its own model: the character it plays,
/// in the game's numbers (as `player_chars`). None: it borrows (`drawn_like`).
pub fn own_char(p: u32) -> Option<u32> {
    if !(4..8).contains(&p) || PLAYED.lock().unwrap()[p as usize] != Some(p) {
        return None;
    }
    // (Training enters them with the setup's rows, `TRA_CHAR_ID`; their
    // boxes say Chris.)
    if IN_TRAINING.load(std::sync::atomic::Ordering::Relaxed) {
        return Some(crate::recolor::to_game(tra_char(p) as usize));
    }
    BOX_CH.lock().unwrap()[p as usize]
}

/// Loads players 4..others()'s own models into the bot data of `real`
/// (made the first time), each once.
fn load_bots(h: &mut Host, c: &mut Cpu, real: u32) {
    let start = std::time::Instant::now();
    let heap_before = h.heap.used();
    let (mut data, mut loaded) = {
        let b = BOTS.lock().unwrap();
        if b.real == real { (b.data, b.loaded) } else { (0, [None; 8]) }
    };
    if data == 0 {
        data = crate::os::alloc_zeroed(h, DATA_SIZE);
        crate::guest_call(c, DATA_CTOR, &[data]);
        // Model tables of boxes 4-7 there: as COM 1's (box 1) here.
        let like = real + MDL_POOL + MDL_SIZE;
        let counts = [0, 4, 8].map(|k| h.rd32(like + MDL_COUNTS + k));
        for b in 4..8 {
            let t = data + MDL_POOL + MDL_SIZE * b;
            crate::guest_call(c, MDL_INIT, &[t, counts[0], counts[1], counts[2]]);
            for k in [0, 4] {
                h.wr32(t + MDL_STARTS + k, h.rd32(like + MDL_STARTS + k));
            }
        }
        *BOTS.lock().unwrap() = Bots { real, data, loaded };
        *MODEL_CH.lock().unwrap() = [None; 8];
        println!("eight: bot data {data:#x} for {real:#x} (model tables {counts:?})");
    }
    let net = crate::guest_call(c, NET_INSTANCE, &[]);
    let mut made = Vec::new();
    // What the loads allocate is watched (`end_bots`).
    if heap_log() < 2 {
        h.heap.watching = true;
    }
    for i in 3..others() {
        let p = i + 1;
        if loaded[p as usize].is_some() {
            continue;
        }
        if crate::guest_call(c, CREATE_CH_RPC, &[data, i]) == 0 {
            println!("eight: P{}'s model didn't load: drawn with another's", p + 1);
            continue;
        }
        // (Training has no records for them: the setup's row, which
        // `TRA_CHAR_ID` entered them with. Its 0s took them all for Chris in
        // the results and the colours.)
        let ch = if h.rd8(COMMON + VS_MODE) == TRAINING_MODE {
            tra_char(p)
        } else if net == 0 {
            0
        } else {
            h.rd32(net + 4 + revs_analyze::eight::RECORDS + revs_analyze::eight::RECORD_SIZE * p)
        };
        loaded[p as usize] = Some(ch);
        made.push((p + 1, ch));
    }
    if heap_log() < 2 {
        h.heap.watching = false;
    }
    BOTS.lock().unwrap().loaded = loaded;
    *MODEL_CH.lock().unwrap() = loaded;
    if !made.is_empty() {
        println!(
            "eight: own models of (player, character) {made:?} loaded in {} ms, heap +{} KB ({} KB in use)",
            start.elapsed().as_millis(),
            (h.heap.used().saturating_sub(heap_before) + 1023) / 1024,
            (h.heap.used() + 1023) / 1024
        );
    }
}

/// The game is ending its `GM_CtrlMain_Data` `this` (`addr`: Term_Extra,
/// Term, PurgeTex (not the one inside Term_Extra) or the destructor, with
/// `arg`): the same to the bot data.
/// `Term` frees what was loaded and the model tables' arrays (the game
/// makes them again for the next match, which may reuse the object): the
/// bot data is then destroyed too (`Term`, then the destructor, as the game
/// ends its own) and made again when the next match loads its players.
fn end_bots(h: &mut Host, c: &mut Cpu, addr: u32, this: u32, arg: u32) {
    let data = {
        let b = BOTS.lock().unwrap();
        if b.real != this || b.data == 0 {
            return;
        }
        b.data
    };
    use std::sync::atomic::Ordering::Relaxed;
    let heap_before = h.heap.used();
    IN_BOTS.store(true, Relaxed);
    crate::guest_call(c, addr, &[data, arg]);
    // Between Training matches the game keeps its data: `Term_Extra` empties
    // the model tables, and the next match creates the characters again
    // (`Create_ChPL`, `Create_ChRPC`). The bot data is ended here instead
    // (Term, destructor, free, as the game ends its own when Training is
    // left) and made again with the next match's characters. Neither frees
    // the loaded files (heap -0 KB measured): the guest heap grows by about
    // 2.2 MB per character per match, the game's 4 characters the same.
    let end = addr == DATA_TERM || addr == DATA_DTOR || (addr == DATA_TERM_EXTRA && BOTS.lock().unwrap().loaded.iter().any(Option::is_some));
    if addr == DATA_TERM_EXTRA && end {
        crate::guest_call(c, DATA_TERM, &[data]);
    }
    if addr == DATA_TERM || (addr == DATA_TERM_EXTRA && end) {
        crate::guest_call(c, DATA_DTOR, &[data]);
    }
    IN_BOTS.store(false, Relaxed);
    if end {
        let mut heap = std::mem::replace(&mut h.heap, crate::os::Heap::new(0, 0));
        heap.free(h, data);
        h.heap = heap;
        *BOTS.lock().unwrap() = Bots { real: 0, data: 0, loaded: [None; 8] };
        println!(
            "eight: bot data {data:#x} ended (heap -{} KB, {} KB in use)",
            (heap_before.saturating_sub(h.heap.used()) + 1023) / 1024,
            (h.heap.used() + 1023) / 1024
        );
        // What the loads left is not freed: the model files are pointed
        // into from the game's live data (Progress 33: a conservative mark
        // kept 13 of 60 blocks, 2572 of 2574 KB), so freeing them isn't safe.
        if heap_log() < 2 {
            let left = std::mem::take(&mut h.heap.watched);
            left_by_bots(h, &left);
        }
    }
}
/// REVS_EIGHT_HEAP: 1 the heap at each match's load, and what players 5-8's
/// loads left when their data ended; 2 also what each whole match (load to
/// the next load) left, by the game code that allocated it.
fn heap_log() -> u32 {
    static ON: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("REVS_EIGHT_HEAP").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// The blocks in `left` grouped by the code that allocated them: the 10
/// biggest (caller, blocks, KB).
fn by_caller(h: &Host, left: &std::collections::HashMap<u32, u32>) -> Vec<(u32, u32, u64)> {
    let mut g: std::collections::HashMap<u32, (u32, u64)> = Default::default();
    for (&a, &lr) in left {
        let e = g.entry(lr).or_default();
        e.0 += 1;
        e.1 += h.heap.size(h, a) as u64;
    }
    let mut v: Vec<(u32, u32, u64)> = g.into_iter().map(|(lr, (n, b))| (lr, n, (b + 1023) / 1024)).collect();
    v.sort_by(|a, b| b.2.cmp(&a.2));
    v.truncate(10);
    v
}

/// REVS_EIGHT_HEAP=2, at each match's load: what the last match left (all
/// allocations since the last load still not freed), then watch again.
fn match_left(h: &mut Host) {
    if heap_log() < 2 {
        return;
    }
    let left = std::mem::take(&mut h.heap.watched);
    if !left.is_empty() {
        let kb: u64 = left.keys().map(|&a| h.heap.size(h, a) as u64).sum::<u64>() / 1024;
        println!("eight heap: the last match left {} blocks, {kb} KB; by caller (lr, blocks, KB): {:x?}", left.len(), by_caller(h, &left));
    }
    h.heap.watching = true;
}

/// What players 5-8's loads allocated and their data's end left (REVS_EIGHT_HEAP:
/// printed, with what still points at it from outside those blocks).
fn left_by_bots(h: &Host, left: &std::collections::HashMap<u32, u32>) {
    if heap_log() == 0 || left.is_empty() {
        return;
    }
    println!("eight heap: players 5-8's loads left, by caller (lr, blocks, KB): {:x?}", by_caller(h, &left));
    let mut blocks: Vec<(u32, u32)> = left.keys().map(|&a| (a, h.heap.size(h, a))).collect();
    blocks.sort_unstable();
    let total: u64 = blocks.iter().map(|b| b.1 as u64).sum();
    let mut sizes = blocks.iter().map(|b| b.1).collect::<Vec<_>>();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    sizes.truncate(8);
    // Words pointing into those blocks, outside them and outside free blocks:
    // the game's statics (below 0x400000) and the heap handed out so far.
    let inside = |v: u32, list: &[(u32, u32)]| {
        let i = list.partition_point(|b| b.0 <= v);
        i > 0 && v < list[i - 1].0 + list[i - 1].1.max(1)
    };
    let mut skip = h.heap.free_blocks();
    skip.extend(blocks.iter().map(|&(a, n)| (a - 8, n + 8)));
    skip.sort_unstable();
    let mut refs = Vec::new();
    // (Text that reads as an address, "__TE", "WAVE"..., is not one.)
    let text = |v: u32| v.to_le_bytes().iter().all(|b| (0x20..0x7f).contains(b));
    for (from, to) in [(0x36_e000u32, 0x40_0000u32), (crate::HEAP_START, h.heap.top())] {
        let mut a = from;
        while a < to {
            let v = h.rd32(a);
            if v >= crate::HEAP_START && !text(v) && inside(v, &blocks) && !inside(a, &skip) {
                refs.push((a, v));
            }
            a += 4;
        }
    }
    println!(
        "eight heap: players 5-8's loads left {} blocks, {} KB (largest {:?}); {} words point at them from the game's data and other blocks{}",
        blocks.len(),
        (total + 1023) / 1024,
        sizes,
        refs.len(),
        refs.iter().take(12).map(|(a, v)| format!(" {a:#x}->{v:#x}")).collect::<String>()
    );
}

/// `GM_Obj_ChBase::Draw(this, GM_CtrlMain_ObjBox*)`: a character drawn
/// (twins.rs: whose, for players 5-8's own outfit colours).
const CH_DRAW: u32 = 0xeeee8;
/// `GM_Obj_ChBase::SetMarker(ERP_Obj_Tex*, char n, colour)`: the "nP" mark
/// over a character (tile n of its sheet, 32 points wide).
const SET_MARKER: u32 = 0xf1014;
/// `BioVS_UserData::GetLanguage()`, called by SetMarker for the sheet's row
/// (one per language style; lang.rs `marks`).
const GET_LANGUAGE: u32 = 0x9cf50;
/// Set while SetMarker makes a mark of players 5-8: its row is the port's.
static MARK_8: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const AI_TRG: u32 = 0x8;
const AI_LOOK: u32 = 0x18;
const AI_ENEMY_SLOT: u32 = 0x20;
const AI_MATES: u32 = 0x3c;
const AI_ENEMIES: u32 = 0x40;
/// Calls of UpdateLookFlg between two choices, per computer player.
const RETARGET_EVERY: u32 = 45;
const KILLS_AT: u32 = 0x40;
const KILLS_MAX: u32 = 999;
/// `BioVS_PrtSetup_LoadData::Send` / `OnRecieve`: the match's player
/// records, unrolled for players 0-3. The host's records of players 4-7 go
/// to the guests before it (gamekit.rs `Frame::Players8`), and the guests
/// take them in when it arrives: each player's network entry (protocol +
/// 0x14 + 0x38 i) and data (+ 0x45a0 + 0x98 i, moved there for 8).
const LOAD_SEND: u32 = 0x7d648;
const LOAD_RECV: u32 = 0x7d230;
const NET_ENTRY: (u32, u32, u32) = (0x14, 0x38, 0x38);
const DATA_ENTRY: (u32, u32, u32) = (0x45a0, 0x98, 0x98);
/// As a match loads: the network entries of players 4-7 that aren't in it are
/// emptied. The game does it for 0-3 only (`ClearEntry`), so after a lobby or
/// a match with more players the old ones stayed:
/// `_BioVS_PrtUnreliableSend::Send` goes over all entries and looks each up in
/// `GetRPCIdx`'s table of 4 a row, where 4, 6 and 7 gave the computer players
/// P2, P3 and P4 once more, and 5 (-1 there) player 1: a message to everybody
/// was read twice for them, so a Damage paid its attacker twice (points,
/// menace, combo time, kills). (An Attack goes to its target only.)
/// A person's place is never emptied: their peer ID is above 0, a computer
/// player's is -(its number).
fn empty_places(h: &Host, proto: u32) {
    for p in unused_places(players()) {
        let at = proto + NET_ENTRY.0 + NET_ENTRY.1 * p;
        if computer_id(h.rd32(at), h.rd32(at + 4)) {
            println!("eight: P{} isn't in this match, their place is emptied", p + 1);
            h.wr32(at, 0);
            h.wr32(at + 4, 0);
        }
    }
}
fn computer_id(low: u32, high: u32) -> bool {
    ((low as u64 | (high as u64) << 32) as i64) < 0
}
fn unused_places(players: u32) -> std::ops::Range<u32> {
    players.max(4)..8
}

/// The records received for players 4-7, until `LoadData` arrives.
static PLAYERS8: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());

/// `Frame::Players8` from the host.
pub fn on_players8(payload: Vec<u8>) {
    *PLAYERS8.lock().unwrap() = payload;
}

/// `_BioVS_PrtUnreliableSend::Send`: msg8.rs `fix_send_mask`.
const MSG_SEND: u32 = 0xa1c90;

/// `BioVS_Protocol::IsReady() const`: every other player has loaded the match
/// (asked each step by the player who hosts it, `_SendGameStart`; a match
/// alone too). While it says no the match waits, at most 200 steps (10 s).
const IS_READY: u32 = 0x75b18;
/// A player's word in the protocol's table once they are ready.
const READY: u32 = 4;
/// The protocol's `IsEntry(player)` (virtual) and its number of players.
const IS_ENTRY_SLOT: u32 = 0x18;
const COUNT: u32 = 0x154c;

/// Every other player among the game's four is in and ready: the game's own
/// answer. Players 5-8 are left out: they are always the computer's, loaded
/// with this window's own load, and nobody ever reports them ready, so with
/// more than 4 players every match waited the full 10 seconds.
fn all_ready(count: u32, mut entry: impl FnMut(u32) -> bool, mut word: impl FnMut(u32) -> u32) -> bool {
    (1..count.min(4)).all(|p| entry(p) && word(p) == READY)
}

fn is_ready(h: &mut Host, c: &mut Cpu) -> bool {
    let net = c.r[0];
    let count = h.rd32(net + COUNT);
    if !layout() || count <= 4 {
        return false;
    }
    let entry = h.rd32(h.rd32(net) + IS_ENTRY_SLOT);
    let ready = all_ready(count, |p| crate::guest_call(c, entry, &[net, p]) != 0, |p| h.rd32(net + revs_analyze::eight::FLAGS + 4 * p));
    c.r[0] = ready as u32;
    true
}

pub const HOOKS: [u32; 63] = [CH_RANGE_DO[0], CH_RANGE_DO[1], CH_RANGE_DO[2], ADD_MENACE, IS_READY, SET_JOIN_PEOPLE, LOC_CHAR_GET, LOC_CHAR_SET, SET_MY_CHAR, PEER_TO_OWNER, OWNER_TO_PEER, CH_RANGE_DAMAGE_POS, ENTRY_AI, NAME_UNCODE, SHOW_MESSAGE, BARREL_EXPLODE, FIX_AIM_DAMAGE, FIX_RANGE_DAMAGE, FIX_NORMAL_MAIN, FIX_SET_STATE, CH_RANGE_DAMAGE, TRAP_ENTRY, TRA_CHANGE, TRA_CHAR_GET, TRA_CHAR_SET, TRA_RESET, CREATE_CH_RPC, DATA_DTOR, DATA_TERM, DATA_TERM_EXTRA, DATA_PURGE_TEX, FIX_ENTRY, MINE_SET_OWNER, MINE_GET_OWNER, MINE_EXPLODE, MSG_SEND, LOAD_SEND, LOAD_RECV, RPC_SET_CH, PL_SET_CH, MVT_ENTRY, CH_USE_MDL, SET_MARKER, GET_LANGUAGE, CH_DRAW, HIT_GUN, PLAYER_TO_BOX, UPDATE_LOOK, FIX_OBJ_STATE, GET_RPC_PLAYER_NO, GET_RPC_IDX, BOX_TO_PLAYER, GET_USE_BOX_ID, RPC_INIT, TRA_CHAR_ID, FIELD_CTOR, OBJBOX_CTOR, GET_EVE_HANDLER, EVE_CLEAR, SCORE_LIST_DRAW, ROW_DRAW, KILL_PLAYER, ADD_SCORE];
/// `GM_CtrlMain_EventHandler::_AddScore(long)` (REVS_EIGHT_SCORES).
const ADD_SCORE: u32 = 0x12aa7c;
/// `GM_CtrlMain_EventHandler::_AddMenacePoint(points, percent)`: the bar.
const ADD_MENACE: u32 = 0x12f0fc;

/// Whether the computer plays `p`: as the game asks (`IsConnected`: its entry
/// is no other window's), never your own player.
fn com(h: &Host, protocol: u32, p: u32) -> bool {
    use crate::matchscr::{ENTRY_ID, ENTRY_SIZE};
    if protocol == 0 || !(1..8).contains(&p) || p == h.rd32(protocol + OWN_PEER) {
        return false;
    }
    let e = protocol + ENTRY_ID + ENTRY_SIZE * p;
    let id = (h.rd32(e) as u64 | (h.rd32(e + 4) as u64) << 32) as i64;
    (-7..=0).contains(&id)
}

/// Points or bar for the player of `handler` that this window leaves to
/// player 1's: a computer player's, in the split-screen's other windows. The
/// game counts its hit on their player here too, and in player 1's window as
/// that reads the Damage sent back (which also has the melee hits and blasts).
fn left_to_first(h: &Host, handler: u32) -> bool {
    crate::split::counts_in_one() && crate::gamekit::is_guest() && com(h, crate::msg8::protocol(), h.rd32(handler))
}
fn scores_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_EIGHT_SCORES").is_some())
}
/// `BioVS_Protocol` + this: the match's state (`BioVS_PrtScore::OnRecieve`
/// takes scores only in 2 and 3).
const PROTO_STATE: u32 = 0x11f0;

/// The host: points a guest's game gave player `p` (4-7, a bot) arrived
/// (gamekit.rs `Frame::Score`): added here as the game adds its own
/// (`_AddScore` with `p` acting), which sends the new score to every window.
/// Only while scores are taken (as a score message would be).
pub fn add_bot_score(h: &Host, c: &mut Cpu, p: u32, points: i32) {
    if !layout() || !(4..=others()).contains(&p) {
        return;
    }
    let net = crate::guest_call(c, NET_INSTANCE, &[]);
    if net == 0 {
        return;
    }
    let state = h.rd32(net + 4 + PROTO_STATE);
    if scores_log() {
        println!("eight score: from a guest: P{} +{points} (state {state}) f{}", p + 1, h.gfx.as_ref().map_or(0, |g| g.frames));
    }
    if state != 2 && state != 3 {
        return;
    }
    let acting = h.rd32(net + ACTING_PEER);
    h.wr32(net + ACTING_PEER, p);
    crate::guest_call(c, ADD_SCORE, &[handler(p), points as u32]);
    h.wr32(net + ACTING_PEER, acting);
}

/// Kills of players 4-7, by killer (player number) and victim.
static KILLS: std::sync::Mutex<[[u32; 8]; 8]> = std::sync::Mutex::new([[0; 8]; 8]);
static IN_KILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `KILL_PLAYER` calls the game's own function again (players 5-8 as victims):
/// the same kill comes through the hooks a second time.
pub fn in_kill() -> bool {
    IN_KILL.load(std::sync::atomic::Ordering::Relaxed)
}

/// How many times player `by` killed player `of` (4-7) this match.
pub fn kills(by: u32, of: u32) -> u32 {
    KILLS.lock().unwrap().get(by as usize).and_then(|k| k.get(of as usize)).copied().unwrap_or(0)
}
/// Players 0-3's event handlers, as the game clears them (`EVE_CLEAR`).
static HANDLER_AT: [std::sync::atomic::AtomicU32; 4] = [const { std::sync::atomic::AtomicU32::new(0) }; 4];

/// How many of the match's `n` players `by` has killed so far, as this window
/// counts it: right only for who is played here (kills.rs).
pub fn kills_by(h: &Host, by: u32, n: u32) -> u32 {
    let at = match HANDLER_AT.get(by as usize) {
        Some(a) => a.load(std::sync::atomic::Ordering::Relaxed),
        None if layout() => handler(by),
        None => 0,
    };
    (0..n).filter(|&of| of != by).map(|of| if of > 3 { kills(by, of) } else if at != 0 { h.rd32(at + KILLS_AT + 4 * of) } else { 0 }).sum()
}

/// How brightly the score row of player `p` (Team: of team `team`) lights its
/// menace gauge now, 0-1: +0x34 it is full (it blinks: +0x38 counts the
/// frames, on for the last 7 of each 15), +0x3c points came in or it just
/// filled up (`SetCaution`: a light for 20 frames, +0x40 counts them, going
/// out over the last 5).
pub fn gauge_light(h: &Host, p: u32, team: Option<u8>) -> f32 {
    let list = SCORE_LIST.load(std::sync::atomic::Ordering::Relaxed);
    if list == 0 || team.is_none() && p > 3 {
        return 0.0;
    }
    let row = list + ROW_SIZE * team.map_or(p, |t| 4 + t.min(1) as u32);
    if h.rd8(row + 0x34) != 0 && h.rd32(row + 0x38) % 15 > 7 {
        return 1.0;
    }
    if h.rd8(row + 0x3c) != 0 {
        return 0.5 * (20.0 - h.rd32(row + 0x40).min(20) as f32).min(5.0) / 5.0;
    }
    0.0
}

/// The score list being drawn, and whether the port is drawing extra rows.
static SCORE_LIST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static EXTRA_ROWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static OBJBOX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The handler classes: constructor, size; `GM_Hdl_RpcBase::Init(long)`.
const COM_NORMAL: (u32, u32) = (0x10e870, 0xd0);
const CONNECT: (u32, u32) = (0x10e978, 0xb0);
const HDL_INIT: u32 = 0x10f264;
/// The `GM_CtrlMain_Rpc` being made (set at its Init).
static RPC: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `BioVS_Protocol` + this: your own player number.
const OWN_PEER: u32 = 0x11e8;
/// `Get_UseBoxId`'s table: each kind's first box.
const BOX_STARTS: u32 = 0x31f7b8;
/// Boxes from this one on move up by `BOX_SHIFT` (4 more players).
const BOX_SHIFT_FROM: u32 = 4;
const BOX_SHIFT: u32 = 4;

fn hits_research() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_EIGHT_HITS").is_some())
}

static LAYOUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PLAYERS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(4);
static LOCAL_MATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The game code carries the 8-player patches (its startup mark ran,
/// revs-analyze `LAYOUT_MARK`): room for 8, boxes from 4 on moved up by 4,
/// scores moved. Whatever the player count, the hooks that follow that layout
/// must run.
pub fn set_layout() {
    LAYOUT.store(true, std::sync::atomic::Ordering::Relaxed);
}
pub fn layout() -> bool {
    LAYOUT.load(std::sync::atomic::Ordering::Relaxed)
}

/// A Local Match peer is connected (gamekit.rs, each frame).
pub fn set_local_match(on: bool) {
    LOCAL_MATCH.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Team battle chosen (`update_team`): the game's teams are pairs. Each
/// player has one team mate (`BioVS_Protocol::GetTeamMate` looks for it
/// among players 1-4 only; `GM_CtrlMain::Get_PartnerEveHandler` uses it
/// unchecked, as does the partner's board, giving items and helping up),
/// team A and B are 2 + 2 (`BioVS_LocalConnect` keeps 4 teams, Training's
/// `SetTraTeam` 0, 0, 1, 1), and the results add up two teams. Players 5-8
/// would enter as a team of their own each (`EntryAI` gives player p team
/// p) with no mate: a team battle is played by 4, whatever `--players`.
static TEAM_BATTLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Local Match is chosen (its lobby enters the COMs before anyone joined).
static IN_LOCAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `BioVS_CommonData` (static) + VS mode (2 Local Match, 4 Training) and
/// Training's team mode; `BioVS_LocalConnect` (static) + its team format
/// (the session's, guests too). 1: Team.
const COMMON: u32 = 0x391620;
const VS_MODE: u32 = 0x34;
const COIN_SHOOT_MODE: u8 = 3;
/// Its value in Training (`SetVSMode(4)`).
const TRAINING_MODE: u8 = 4;
/// The match is Training's (noted with `IN_LOCAL`).
static IN_TRAINING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const TRA_TEAM: u32 = 0x3f0;
const LOCAL_CONNECT: u32 = 0x391b88;
const LC_TEAM_FORMAT: u32 = 0xaf;
/// `BioVS_LocalConnect`'s team of each place (0 A, 1 B), shown in the lobby;
/// `StartGame` / `Frame` copy them into the records' team bytes.
const LC_TEAMS: u32 = 0xb1;

/// `BioVS_CommonData::SetTraTeam(char)`: Training's type and first teams.
const SET_TRA_TEAM: u32 = 0x8fda0;
/// `BioVS_CommonData` + Training's teams (you, COM 1-3); `BioVS_LocalConnect`
/// + "the teams changed" (`ChangeTeam`: the guests are told).
const TRA_TEAMS: u32 = 0x3f5;
const LC_TEAMS_NEW: u32 = 0xb5;

/// Team or Free For All, on Training's setup (matchscr.rs).
pub fn set_type(h: &Host, c: &mut Cpu, team: bool) {
    crate::guest_call(c, SET_TRA_TEAM, &[COMMON, team as u32]);
    update_team(h);
}

/// Who is in which team: kept in the game's place for the screen shown.
pub fn give_teams(h: &mut Host, teams: [u8; 8], session: bool) {
    let at = if session { LOCAL_CONNECT + LC_TEAMS } else { COMMON + TRA_TEAMS };
    let mut new = false;
    for (p, t) in (0..4).zip(teams) {
        if h.rd8(at + p) != t {
            h.wr8(at + p, t);
            new = true;
        }
    }
    if new && session {
        h.wr8(LOCAL_CONNECT + LC_TEAMS_NEW, 1);
    }
}

/// The session's teams.
pub fn session_teams(h: &Host) -> [u8; 8] {
    let bots = crate::teams::of_bots(crate::matchscr::chosen_teams());
    [0, 1, 2, 3, 4, 5, 6, 7].map(|p: u32| if p < 4 { h.rd8(LOCAL_CONNECT + LC_TEAMS + p).min(1) } else { bots[p as usize - 4] })
}

/// Each frame: is the match being set up / played a team battle?
fn update_team(h: &Host) {
    let team = match h.rd8(COMMON + VS_MODE) {
        2 => h.rd8(LOCAL_CONNECT + LC_TEAM_FORMAT) == 1,
        4 => h.rd8(COMMON + TRA_TEAM) == 1,
        _ => false,
    };
    IN_LOCAL.store(h.rd8(COMMON + VS_MODE) == 2, std::sync::atomic::Ordering::Relaxed);
    IN_TRAINING.store(h.rd8(COMMON + VS_MODE) == TRAINING_MODE, std::sync::atomic::Ordering::Relaxed);
    if TEAM_BATTLE.swap(team, std::sync::atomic::Ordering::Relaxed) != team && layout() && PLAYERS.load(std::sync::atomic::Ordering::Relaxed) > 4 {
        println!("eight: {}", if team { "team battle" } else { "no team battle" });
    }
}

/// The players in a match, 2-8 (`--players=N`; REVS_EXP_PLAYERS=N for test
/// runs). Game code without the 8-player patches: always the game's 4.
/// Local Match: never fewer than the people in it (`set_people`; a guest has
/// the number from player 1's window); players 5-8 are the host's computer
/// players, and their messages carry them to the other windows (msg8.rs tags,
/// `LOAD_SEND`). Team: twice a team's size (teams.rs). Coin Shoot: the game's own 4 places (its
/// player and three empty ones), never the number of the Match screen: players
/// 5-8 of the match before stood in it (user, 2026-12-24).
pub fn players() -> u32 {
    if !layout() || crate::host().rd8(COMMON + VS_MODE) == COIN_SHOOT_MODE {
        return 4;
    }
    let n = chosen();
    if TEAM_BATTLE.load(std::sync::atomic::Ordering::Relaxed) {
        return 2 * crate::teams::size();
    }
    if LOCAL_MATCH.load(std::sync::atomic::Ordering::Relaxed) || IN_LOCAL.load(std::sync::atomic::Ordering::Relaxed) {
        n.max(PEOPLE.load(std::sync::atomic::Ordering::Relaxed))
    } else {
        n
    }
}

/// People in the Local Match being set up (player 1's window; split.rs).
static PEOPLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(2);
pub fn set_people(n: u32) {
    PEOPLE.store(n.clamp(2, 4), std::sync::atomic::Ordering::Relaxed);
}

/// The match being set up or played is a Team one.
pub fn team() -> bool {
    TEAM_BATTLE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sets the number (2-8), also while the program runs (matchscr.rs).
pub fn set_players(n: u32) {
    PLAYERS.store(n.clamp(2, revs_analyze::eight::MAX_PLAYERS), std::sync::atomic::Ordering::Relaxed);
}
/// The stage (0-2) of the match being loaded.
pub fn stage(h: &Host) -> usize {
    h.rd8(if h.rd8(COMMON + VS_MODE) == TRAINING_MODE { TRA_STAGE_AT } else { VS_STAGE_AT }) as usize
}
/// The number chosen (`set_players`), whatever is being played now.
pub fn chosen() -> u32 {
    PLAYERS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The player (0-3) whose loaded model player `p` (4-7) was drawn with
/// this match (as `CH_USE_MDL` picked it): their character and outfit are
/// what `p` looked like. `own`: your player. None before the match entered
/// it, or when `p` has its own model (`own_char`, `bot_char`).
pub fn drawn_like(p: u32, own: u32) -> Option<u32> {
    if !(4..8).contains(&p) || own > 3 {
        return None;
    }
    let k = PLAYED.lock().unwrap()[p as usize]?;
    if k == p {
        return None;
    }
    Some(match k {
        0 => own,
        k if k <= own => k - 1,
        k => k,
    })
}

/// Players 1-4's characters (game numbers) as this match entered them, by
/// player, not box (boxes count from your own player): the same in every
/// Local Match window. `own`: your player.
pub fn player_chars(own: u32) -> [Option<u32>; 4] {
    let chs = *BOX_CH.lock().unwrap();
    [0u32, 1, 2, 3].map(|q| {
        let b = if q == own { 0 } else if q < own { q + 1 } else { q };
        if own > 3 { None } else { chs[b as usize] }
    })
}

/// The match enters players 1-4's characters: their colours depend on them
/// (recolor.rs).
fn note_chars() {
    let chars = player_chars(crate::recolor::local_player() as u32);
    if chars.iter().take(players().min(4) as usize).all(Option::is_some) {
        crate::recolor::set_match([0, 1, 2, 3].map(|p| chars[p].filter(|_| (p as u32) < players()).and_then(crate::recolor::of_game)));
    }
}

/// Other players in a match (3 in the game).
pub fn others() -> u32 {
    players() - 1
}

/// The player (4-7) whose trap place fixture `index` is: places
/// `FIXTURES - 4 p - 1 .. - 4` (`Set_TrapEntry`).
fn place_owner(index: u32) -> Option<u32> {
    use revs_analyze::eight::{FIXTURES, MAX_PLAYERS, TRAPS_EACH};
    let p = FIXTURES.checked_sub(index + 1)? / TRAPS_EACH;
    (4..MAX_PLAYERS).contains(&p).then_some(p)
}

/// The owner (4-7) of mine handler `mine`, if it is a trap of players 5-8.
fn trap_owner(h: &Host, mine: u32) -> Option<u32> {
    if !layout() || mine == 0 {
        return None;
    }
    TRAP_OWNERS.lock().unwrap().get(h.rd32(mine + FIX_INDEX) as usize).copied().flatten()
}

/// The player in this window's box `b` (0: you).
fn box_player(b: u32, own: u32) -> Option<u32> {
    match b {
        0 => Some(own),
        b if b < 8 => Some(if b - 1 < own { b - 1 } else { b }),
        _ => None,
    }
}

/// Barrel `obj` is hit by `from` (a player, a grenade, a mine, another
/// barrel): its blast is theirs. An enemy, nobody: the window's, as in the
/// game.
fn note_barrel(h: &Host, obj: u32, from: u32) {
    if from == 0 || h.rd8(obj + FIX_OBJ_TYPE) as u32 != BARREL {
        return;
    }
    let by = match h.rd32(from + OBJ_KIND) {
        0 | 1 => box_player(h.rd32(from + OBJ_BOX), crate::recolor::local_player() as u32),
        _ => blast_owner(h, from),
    };
    if let Some(o) = BLAST_BY.lock().unwrap().get_mut(h.rd32(obj + OBJ_BOX).wrapping_sub(FIRST_FIXTURE) as usize) {
        *o = by;
    }
}

/// Whose blast it is (0-7): a grenade's owner, a trap's, who set the barrel off.
fn blast_owner(h: &Host, from: u32) -> Option<u32> {
    if from == 0 {
        return None;
    }
    match h.rd32(from + OBJ_KIND) {
        5 => Some(h.rd32(from + BULLET_OWNER)).filter(|&p| p < 8),
        4 => {
            let place = h.rd32(from + OBJ_BOX).wrapping_sub(FIRST_FIXTURE) as usize;
            let of = |a: &std::sync::Mutex<[Option<u32>; revs_analyze::eight::FIXTURES as usize]>| a.lock().unwrap().get(place).copied().flatten();
            of(&TRAP_OWNERS).or_else(|| of(&BLAST_BY))
        }
        _ => None,
    }
}

/// REVS_EIGHT_TRAPS=1: traps set, players 5-8's mines' owners, printed.
fn traps_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("REVS_EIGHT_TRAPS").is_some())
}

/// From the network object: player 1's team byte, and the next player's.
const NET_TEAM: u32 = revs_analyze::eight::RECORDS + 8;
const NET_RECORD: u32 = 0x98;
/// Code patch `At` (main.rs `rc_at`).
pub fn at(h: &Host, c: &mut Cpu, at: u32) {
    use revs_analyze::eight::{MENACE, MENACE_SUM, JOIN_COM_FLAGS, JOIN_COM_SLOT, MINE_OFF_DRAW, MINE_ON_BOX, MINE_ON_DRAW, MINE_ON_MINE, MINE_ON_OWNER};
    match at {
        MENACE_SUM => {
            for p in 4..=others() {
                if h.rd8(c.r[4] + NET_TEAM + NET_RECORD * p) as u32 == c.r[10] {
                    c.r[5] = c.r[5].wrapping_add(h.rd32(MENACE + 4 * p));
                }
            }
            return;
        }
        // GM_Hdl_Fix_Mine::_Main_On (this: r6), _Main_Off (r4): the owner.
        MINE_ON_OWNER => {
            if let Some(p) = trap_owner(h, c.r[6]) {
                c.r[10] = p;
            }
            return;
        }
        MINE_ON_MINE => {
            // The host (own player r0 = 0) watches the Ganados near its bots' mines.
            if c.r[0] == 0 && trap_owner(h, c.r[6]).is_some() {
                c.r[0] = c.r[10];
            }
            return;
        }
        MINE_ON_DRAW => {
            if let Some(p) = trap_owner(h, c.r[6]) {
                c.r[2] = p;
            }
            return;
        }
        MINE_OFF_DRAW => {
            if let Some(p) = trap_owner(h, c.r[4]) {
                c.r[2] = p;
            }
            return;
        }
        MINE_ON_BOX => {
            // The host's own number is 0: player i (4-7) is box i.
            if layout() && (4..8).contains(&c.r[5]) {
                c.r[3] = c.r[5];
            }
            if crate::teams::mine_skips(c.r[10], c.r[5]) {
                // (A box with nobody in it: the loop goes on.)
                let boxes = h.rd32(h.rd32(c.r[13]) + 0x44);
                c.r[3] = (0..revs_analyze::eight::OBJBOX_BOXES).find(|b| h.rd32(boxes + revs_analyze::eight::OBJBOX_W1 + 4 * b) == 0).unwrap_or(c.r[3]);
            }
            return;
        }
        _ => {}
    }
    if at != JOIN_COM_SLOT {
        return;
    }
    // Local Match host, `initJoinRPC`'s COM i (r0): after all people (the
    // game's places 2.. (i + 2) are free for the 3rd and 4th person).
    // `players - COMs` = people.
    let i = c.r[0];
    let coms = h.rd32(c.r[13] + 0x28);
    let people = players().saturating_sub(coms).clamp(2, 4);
    let slot = i + people;
    c.r[1] = slot;
    // The place's flag byte is written at r3 + 0x5e: this + 0x5c + place.
    c.r[3] = if slot >= 4 { JOIN_COM_FLAGS + slot - 4 - 0x5e } else { c.r[3] - i + slot - 2 };
    if std::env::var_os("REVS_EIGHT_JOIN").is_some() {
        println!("eight: Local Match COM {i} of {coms} at place {slot} ({people} people)");
    }
}

/// At the entry of a HOOKS function. Returns true when the game's own
/// function must be skipped (r0 holds the answer).
pub fn on_enter(h: &mut Host, c: &mut Cpu, addr: u32) -> bool {
    if addr == CH_RANGE_DAMAGE && layout() {
        crate::msg8::blast_owner(blast_owner(h, c.r[1]));
    }
    if layout() && (addr == FIX_RANGE_DAMAGE || addr == FIX_AIM_DAMAGE && c.r[2] == AIM_SETS_OFF) {
        note_barrel(h, c.r[0], c.r[1]);
    }
    if layout() && (CH_RANGE_DO.contains(&addr) && c.r[14] == CH_RANGE_DO_FROM || addr == BOX_TO_PLAYER && c.r[14] == CH_RANGE_SEND_FROM) {
        let from = h.rd32(c.r[13] + RANGE_ATTACKER);
        if let Some(p) = Some(from).filter(|&o| o != 0 && h.rd32(o + OBJ_KIND) == 4).and_then(|o| blast_owner(h, o)) {
            RANGE_OWNER.iter().for_each(|k| h.wr32(c.r[13] + k, p));
        }
    }
    match addr {
        SET_JOIN_PEOPLE => {
            if c.r[14] == CREATE_TEAM_PEOPLE && crate::split::players() > 1 {
                c.r[1] = crate::split::players();
            }
            false
        }
        IS_READY => is_ready(h, c),
        LOC_CHAR_GET | LOC_CHAR_SET | SET_MY_CHAR => lobby_com_select(c, addr),
        ENTRY_AI => {
            entry_ai(h, c);
            false
        }
        NAME_UNCODE => {
            names_log(h, c);
            false
        }
        SHOW_MESSAGE => {
            if std::env::var_os("REVS_EIGHT_NAMES").is_some() {
                let text = |a: u32| -> String { if a == 0 { String::new() } else { String::from_utf16_lossy(&(0..64).map(|k| h.rd16(a + 2 * k)).take_while(|&u| u != 0).collect::<Vec<_>>()) } };
                let sp = c.r[13];
                println!("eight: message {} [{:?}, {:?}, {:?}, {:?}] f{}", c.r[1], text(c.r[2]), text(c.r[3]), text(h.rd32(sp)), text(h.rd32(sp + 4)), h.gfx.as_ref().map_or(0, |g| g.frames));
            }
            false
        }
        CREATE_CH_RPC => {
            use std::sync::atomic::Ordering::Relaxed;
            // REVS_EIGHT_HEAP: the guest heap as each match's load starts
            // (the first other player), any number of players.
            if c.r[1] == 0 && !IN_BOTS.load(Relaxed) && heap_log() > 0 {
                match_left(h);
                println!(
                    "eight heap: match load {} KB in use, top {} KB of {} KB, {} GL textures",
                    (h.heap.used() + 1023) / 1024,
                    (h.heap.top() - crate::HEAP_START) / 1024,
                    (crate::HEAP_END - crate::HEAP_START) / 1024,
                    crate::gfx::TEXTURES_LIVE.load(std::sync::atomic::Ordering::Relaxed)
                );
            }
            if c.r[1] == 0 && !IN_BOTS.load(Relaxed) && layout() {
                let net = crate::guest_call(c, NET_INSTANCE, &[]);
                if net != 0 {
                    empty_places(h, net + 4);
                }
            }
            // The game's last other player (2): it, then players 4-7's own.
            if IN_BOTS.load(Relaxed) || c.r[1] != 2 || !layout() || others() <= 3 {
                return false;
            }
            let real = c.r[0];
            IN_BOTS.store(true, Relaxed);
            let before = h.heap.used();
            let done = crate::guest_call(c, CREATE_CH_RPC, &[real, 2]);
            if heap_log() > 0 {
                println!(
                    "eight heap: the game's COM 3 model +{} KB ({} KB in use, top {} KB of {} KB)",
                    (h.heap.used().saturating_sub(before) + 1023) / 1024,
                    (h.heap.used() + 1023) / 1024,
                    (h.heap.top() - crate::HEAP_START) / 1024,
                    (crate::HEAP_END - crate::HEAP_START) / 1024
                );
            }
            if done != 0 {
                load_bots(h, c, real);
            }
            IN_BOTS.store(false, Relaxed);
            c.r[0] = done;
            true
        }
        DATA_DTOR | DATA_TERM | DATA_TERM_EXTRA | DATA_PURGE_TEX => {
            if !IN_BOTS.load(std::sync::atomic::Ordering::Relaxed) && !(addr == DATA_PURGE_TEX && c.r[14] == PURGE_FROM_TERM_EXTRA) {
                end_bots(h, c, addr, c.r[0], c.r[1]);
            }
            false
        }
        MSG_SEND => {
            if layout() && others() > 3 {
                // The protocol the tags and masks read players from: known
                // before the first message (msg8.rs noted it only at a
                // message delivered to this window itself; a guest may send
                // for a bot before one, untagged: P5-P8 read as P1-P4).
                if crate::msg8::protocol() == 0 {
                    let net = crate::guest_call(c, NET_INSTANCE, &[]);
                    if net != 0 {
                        crate::msg8::note_protocol(net + 4);
                    }
                }
                crate::msg8::fix_send_mask(h, c);
            }
            false
        }
        LOAD_SEND => {
            let proto = c.r[1];
            if !layout() || others() <= 3 || proto == 0 || crate::gamekit::connected_peers() == 0 {
                return false;
            }
            crate::teams::give(h, proto);
            let mut out = Vec::new();
            for i in 4..=others() {
                out.push(i as u8);
                for (base, step, len) in [NET_ENTRY, DATA_ENTRY] {
                    out.extend((0..len).map(|k| h.rd8(proto + base + step * i + k)));
                }
            }
            println!("eight: players 5-{} sent with LoadData", others() + 1);
            crate::gamekit::send_players8(&out);
            false
        }
        LOAD_RECV => {
            let proto = c.r[3];
            let got = std::mem::take(&mut *PLAYERS8.lock().unwrap());
            if !layout() || proto == 0 || got.is_empty() {
                return false;
            }
            let size = 1 + (NET_ENTRY.2 + DATA_ENTRY.2) as usize;
            for rec in got.chunks_exact(size) {
                let i = rec[0] as u32;
                if !(4..8).contains(&i) {
                    continue;
                }
                let mut k = 1;
                for (base, step, len) in [NET_ENTRY, DATA_ENTRY] {
                    for j in 0..len {
                        h.wr8(proto + base + step * i + j, rec[k]);
                        k += 1;
                    }
                }
            }
            crate::teams::came(h, proto);
            println!("eight: {} records of players 5-8 taken in with LoadData", got.len() / size);
            false
        }
        GET_RPC_IDX => {
            let peer = c.r[1];
            if others() <= 3 || !(4..=others()).contains(&peer) {
                return false;
            }
            let own = h.rd32(c.r[0] + OWN_PEER);
            c.r[0] = if peer > own { peer - 1 } else { peer };
            true
        }
        GET_RPC_PLAYER_NO => {
            let own = h.rd32(c.r[0] + OWN_PEER);
            let i = crate::enemies::caller(c.r[1], c.r[14]);
            c.r[0] = if i < own { i } else { i + 1 };
            true
        }
        BOX_TO_PLAYER => {
            let b = c.r[1];
            if others() <= 3 || !(4..=others()).contains(&b) || (c.r[14] == BOX_TO_PLAYER_SYNC && crate::gamekit::connected_peers() == 0) || std::env::var_os("REVS_EIGHT_NO_B2P").is_some() {
                return false;
            }
            let own = h.rd32(c.r[0] + OWN_PEER);
            if std::env::var_os("REVS_EIGHT_CALLERS").is_some() {
                println!("eight box->player {b} from {:#x} f{}", c.r[14], h.gfx.as_ref().map_or(0, |g| g.frames));
            }
            let i = b - 1;
            c.r[0] = if i < own { i } else { i + 1 };
            true
        }
        FIX_OBJ_STATE => {
            if (c.r[1] as u8 as i8) < 0 {
                let sp = c.r[13];
                println!("eight: fixture index {} from {:#x}; stack {:x?}", c.r[1] as u8 as i8, c.r[14], (0..48).map(|k| h.rd32(sp + 4 * k)).filter(|&v| (0x4000..0x31e000).contains(&v)).collect::<Vec<_>>());
            }
            false
        }
        GET_USE_BOX_ID => {
            if !layout() {
                return false;
            }
            let (kind, i) = (c.r[1], c.r[2]);
            let start = h.rd32(BOX_STARTS + 4 * kind);
            // The other players (kind 1) are 1.. whatever their number; the
            // kinds after the fixtures (bullets, ..) also move past their 16 more.
            c.r[0] = start
                + i
                + match start {
                    _ if kind == 1 || start < BOX_SHIFT_FROM => 0,
                    s if s >= revs_analyze::eight::BULLETS_OLD => BOX_SHIFT + revs_analyze::eight::FIX_EXTRA,
                    _ => BOX_SHIFT,
                };
            true
        }
        FIELD_CTOR => {
            if layout() {
                use revs_analyze::eight::{MENACE, MENACE_SLOT, SCORE, SCORE_SLOT};
                h.wr32(MENACE_SLOT, MENACE);
                h.wr32(SCORE_SLOT, SCORE);
            }
            *TRAP_OWNERS.lock().unwrap() = [None; revs_analyze::eight::FIXTURES as usize];
            *BLAST_BY.lock().unwrap() = [None; revs_analyze::eight::FIXTURES as usize];
            let rpc = RPC.swap(0, std::sync::atomic::Ordering::Relaxed);
            if rpc != 0 && layout() {
                more_handlers(h, c, rpc, [(8, COM_NORMAL), (0x10, CONNECT)], HDL_INIT, 1);
            }
            false
        }
        OBJBOX_CTOR => {
            OBJBOX.store(c.r[0], std::sync::atomic::Ordering::Relaxed);
            if layout() {
                // Box -1's object: none (revs-analyze `OBJBOX_GUARD`).
                h.wr32(c.r[0] + revs_analyze::eight::OBJBOX_GUARD, 0);
            }
            false
        }
        FIX_ENTRY => {
            if !layout() {
                return false;
            }
            let (index, kind, from) = (c.r[2], c.r[3], c.r[14]);
            let trap = FIX_ENTRY_FROM_TRAP.contains(&from);
            let owner = trap.then(|| place_owner(index)).flatten();
            if let Some(o) = TRAP_OWNERS.lock().unwrap().get_mut(index as usize) {
                *o = owner;
            }
            if let Some(o) = BLAST_BY.lock().unwrap().get_mut(index as usize) {
                *o = None;
            }
            if trap {
                crash::note(h, format!("a trap is set at place {index} (type {})", kind as i32));
            }
            if trap && traps_log() {
                println!("eight: trap at place {index} (type {}) for P{} from {from:#x} f{}", kind as i32, (revs_analyze::eight::FIXTURES - 1).saturating_sub(index) / revs_analyze::eight::TRAPS_EACH + 1, h.gfx.as_ref().map_or(0, |g| g.frames));
            }
            false
        }
        MINE_SET_OWNER => {
            // Players 5-8's mines run as owner 0 (below 4 the game keeps it).
            if let Some(p) = trap_owner(h, c.r[0]) {
                if traps_log() {
                    println!("eight: mine at place {} owned by P{} (game told P{})", h.rd32(c.r[0] + FIX_INDEX), p + 1, c.r[1] as i32 + 1);
                }
                c.r[1] = 0;
            } else if let Some(o) = BLAST_BY.lock().unwrap().get_mut(h.rd32(c.r[0] + FIX_INDEX) as usize).filter(|_| c.r[1] < 4) {
                *o = Some(c.r[1]);
            }
            false
        }
        MINE_EXPLODE => {
            crash::note(h, format!("the mine at place {} explodes", h.rd32(c.r[0] + FIX_INDEX)));
            if traps_log() {
                let place = h.rd32(c.r[0] + FIX_INDEX);
                let owner = trap_owner(h, c.r[0]).map_or("P1-P4".to_string(), |p| format!("P{}", p + 1));
                println!("eight: mine at place {place} ({owner}'s) explodes f{}", h.gfx.as_ref().map_or(0, |g| g.frames));
            }
            false
        }
        MINE_GET_OWNER => {
            let Some(p) = trap_owner(h, c.r[0]) else {
                if traps_log() {
                    println!("eight: mine at place {} is P1-P4's (from {:#x})", h.rd32(c.r[0] + FIX_INDEX), c.r[14]);
                }
                return false;
            };
            if traps_log() {
                println!("eight: mine at place {} is P{}'s (from {:#x})", h.rd32(c.r[0] + FIX_INDEX), p + 1, c.r[14]);
            }
            c.r[0] = p;
            true
        }
        GET_EVE_HANDLER => {
            if others() <= 3 {
                return false;
            }
            let net = crate::guest_call(c, NET_INSTANCE, &[]);
            if net == 0 {
                return false;
            }
            let mut peer = h.rd32(net + ACTING_PEER);
            if peer == u32::MAX {
                peer = h.rd32(net + ACTING_PEER_ELSE);
            }
            if !(4..=others()).contains(&peer) {
                return false;
            }
            if std::env::var_os("REVS_EIGHT_CALLERS").is_some() {
                println!("eight handler {peer} (peer field {}) from {:#x}", h.rd32(handler(peer)), c.r[14]);
            }
            c.r[0] = handler(peer);
            true
        }
        EVE_CLEAR => {
            if let Some(a) = HANDLER_AT.get(c.r[1] as usize) {
                a.store(c.r[0], std::sync::atomic::Ordering::Relaxed);
            }
            if let Some(k) = KILLS.lock().unwrap().get_mut(c.r[1] as usize) {
                *k = [0; 8];
            }
            crate::kills::clear();
            crate::stats::clear();
            // Player 3's is the last the game clears: then players 4-7's.
            if others() > 3 && c.r[1] == 3 {
                // Clear zeroes m_aMenace / m_aScore 0-3 (unrolled): 4-7 too,
                // or players 5-8 kept their points into the next round.
                for p in 4..8 {
                    h.wr32(revs_analyze::eight::MENACE + 4 * p, 0);
                    h.wr32(revs_analyze::eight::SCORE + 4 * p, 0);
                }
                for p in 4..=others() {
                    crate::guest_call(c, EVE_CLEAR, &[handler(p), p]);
                }
                if std::env::var_os("REVS_EIGHT_CALLERS").is_some() {
                    println!("eight cleared handlers: peers {:?}", (4..=others()).map(|p| h.rd32(handler(p))).collect::<Vec<_>>());
                }
            }
            false
        }
        TRA_CHAR_ID => {
            // Training's COM 4-7: the character picked on the setup's rows
            // 5-8 (`initDelegate` enters peer i + 1 with GetTraCharID(i)).
            // They load their own models (`BOTS`).
            if c.r[14] == TRA_CHAR_ID_FROM_INIT && c.r[1] >= 3 {
                c.r[0] = tra_char(c.r[1] + 1);
                return true;
            }
            false
        }
        TRA_CHANGE => {
            // Row 4's button, pressed on rows 5-8 (rows8.rs hands it over).
            if others() > 3 && c.r[1] == 3 {
                if let Some(p) = crate::matchscr::pressed_row().filter(|&p| p <= others()) {
                    c.r[1] = p;
                }
            }
            false
        }
        TRA_CHAR_GET | TRA_CHAR_SET => {
            let row = h.rd8(c.r[0] + TRA_ROW) as u32;
            if !(4..8).contains(&row) {
                return false;
            }
            if addr == TRA_CHAR_GET {
                c.r[0] = tra_char(row);
            } else {
                TRA_CHARS.lock().unwrap()[row as usize - 4] = c.r[1] as u8;
                if std::env::var_os("REVS_EIGHT_TRA").is_some() {
                    println!("eight: Training COM {} plays character {}", row, c.r[1] as u8);
                }
            }
            true
        }
        PEER_TO_OWNER | OWNER_TO_PEER => layout() && (4..8).contains(&c.r[0]),
        CH_RANGE_DAMAGE_POS => {
            if layout() && crate::msg8::reading_blast_owner(c.r[13]) == Some(7) {
                h.wr32(c.r[13] + RANGE_POS_OWNER, 7);
            }
            false
        }
        BARREL_EXPLODE | CH_RANGE_DAMAGE | FIX_AIM_DAMAGE | FIX_RANGE_DAMAGE if traps_log() => {
            let f = h.gfx.as_ref().map_or(0, |g| g.frames);
            if addr == BARREL_EXPLODE {
                println!("eight: barrel at place {} explodes f{f}", h.rd32(c.r[0] + FIX_INDEX));
                return false;
            }
            if (addr == FIX_AIM_DAMAGE || addr == FIX_RANGE_DAMAGE) && !BARREL_OBJS.lock().unwrap().contains(&c.r[0]) {
                return false;
            }
            // Whose box each object is in (this window's boxes: 0 you, 1.. the
            // others; 12.. the fixtures).
            let ob = OBJBOX.load(std::sync::atomic::Ordering::Relaxed);
            let box_of = |o: u32| {
                (ob != 0 && layout() && o != 0).then(|| (0..revs_analyze::eight::OBJBOX_BOXES).find(|&b| h.rd32(ob + revs_analyze::eight::OBJBOX_W1 + 4 * b) == o)).flatten()
            };
            let own = crate::recolor::local_player() as u32;
            let name = |b: Option<u32>| match b {
                Some(0) => format!("P{}", own + 1),
                Some(b) if b <= 7 => format!("P{}", if b - 1 < own { b } else { b + 1 }),
                Some(b) if (12..12 + revs_analyze::eight::FIXTURES).contains(&b) => format!("fixture {}", b - 12),
                Some(b) => format!("box {b}"),
                None => "?".into(),
            };
            match addr {
                FIX_AIM_DAMAGE => println!("eight: barrel ({}) shot by {} f{f}", name(box_of(c.r[0])), name(box_of(c.r[1]))),
                FIX_RANGE_DAMAGE => println!("eight: barrel ({}) caught in a blast from {} (damage {}) f{f}", name(box_of(c.r[0])), name(box_of(c.r[1])), c.r[2] as i16),
                _ => println!("eight: {} caught in an explosion from {} (owner {:?}, damage {}) f{f}", name(box_of(c.r[0])), name(box_of(c.r[1])), blast_owner(h, c.r[1]).map(|p| p + 1), c.r[2] as i16),
            }
            false
        }
        TRAP_ENTRY => {
            static AT: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
            let Some(b) = *AT.get_or_init(|| std::env::var("REVS_TRAP_AT").ok().and_then(|v| v.parse().ok())) else { return false };
            let (ob, at) = (OBJBOX.load(std::sync::atomic::Ordering::Relaxed), c.r[3]);
            let net = crate::guest_call(c, NET_INSTANCE, &[]);
            if !layout() || ob == 0 || at == 0 || net == 0 {
                return false;
            }
            let mut peer = h.rd32(net + ACTING_PEER);
            if peer == u32::MAX {
                peer = h.rd32(net + ACTING_PEER_ELSE);
            }
            let o = h.rd32(ob + revs_analyze::eight::OBJBOX_W1 + 4 * b);
            if (4..8).contains(&peer) && o != 0 {
                for k in 0..3 {
                    h.wr32(at + 4 * k, h.rd32(o + crate::melee8::POS + 4 * k));
                }
                println!("eight: P{}'s trap put at box {b} (REVS_TRAP_AT)", peer + 1);
            }
            false
        }
        FIX_NORMAL_MAIN => {
            // REVS_BARREL_AT=P[,P2..]: the stage's barrels (by place, in
            // turn) go to these players (1-8: the same in every window).
            static AT: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
            let at = AT.get_or_init(|| std::env::var("REVS_BARREL_AT").map_or(Vec::new(), |v| v.split(',').filter_map(|b| b.trim().parse().ok()).collect()));
            let (fix, ob) = (c.r[0], OBJBOX.load(std::sync::atomic::Ordering::Relaxed));
            if traps_log() && h.rd32(fix + FIX_TYPE) == BARREL {
                let obj = h.rd32(fix + FIX_OBJ);
                let mut seen = BARREL_OBJS.lock().unwrap();
                if obj != 0 && !seen.contains(&obj) {
                    seen.push(obj);
                }
            }
            if at.is_empty() || !layout() || ob == 0 || h.rd32(fix + FIX_TYPE) != BARREL {
                return false;
            }
            let p = at[h.rd32(fix + FIX_INDEX) as usize % at.len()].saturating_sub(1);
            // This window's box of player p (box 0 is yours).
            let own = crate::recolor::local_player() as u32;
            let b = if p == own { 0 } else if p < own { p + 1 } else { p };
            let (o, obj) = (h.rd32(ob + revs_analyze::eight::OBJBOX_W1 + 4 * b), h.rd32(fix + FIX_OBJ));
            if o == 0 || obj == 0 {
                return false;
            }
            static SHOWN: std::sync::Mutex<Vec<(u32, u32)>> = std::sync::Mutex::new(Vec::new());
            let mut shown = SHOWN.lock().unwrap();
            if !shown.contains(&(fix, o)) {
                shown.push((fix, o));
                let v = |a: u32| (0..3).map(|k| f32::from_bits(h.rd32(a + 4 * k))).collect::<Vec<_>>();
                println!("eight: barrel at place {} moved from {:?} to P{} (box {b}) at {:?} (REVS_BARREL_AT)", h.rd32(fix + FIX_INDEX), v(obj + FIX_OBJ_POS), p + 1, v(o + crate::melee8::POS));
            }
            for k in 0..3 {
                h.wr32(obj + FIX_OBJ_POS + 4 * k, h.rd32(o + crate::melee8::POS + 4 * k));
            }
            false
        }
        FIX_SET_STATE if traps_log() => {
            let fix = c.r[0];
            if h.rd32(fix + FIX_TYPE) == BARREL && h.rd32(h.rd32(fix)) == FIX_NORMAL_VTABLE_0 {
                let f = h.gfx.as_ref().map_or(0, |g| g.frames);
                let net = crate::guest_call(c, NET_INSTANCE, &[]);
                let (acting, own) = if net == 0 { (0, 0) } else { (h.rd32(net + ACTING_PEER) as i32, h.rd32(net + ACTING_PEER_ELSE) as i32) };
                println!("eight: barrel at place {} state {} (peer {}, from {:#x}; acting {acting}, own {own}) f{f}", h.rd32(fix + FIX_INDEX), c.r[1] as i8, c.r[2] as i32, c.r[14]);
            }
            false
        }
        TRA_RESET => {
            *TRA_CHARS.lock().unwrap() = TRA_DEFAULTS;
            *LOBBY_CHARS.lock().unwrap() = [None; 8];
            crate::matchscr::reset();
            false
        }
        CH_DRAW => {
            let mut drawing = u32::MAX;
            if others() > 3 && layout() {
                let (obj, objbox) = (c.r[0], c.r[1]);
                if let Some(b) = (0..=others()).find(|&b| h.rd32(objbox + revs_analyze::eight::OBJBOX_W1 + 4 * b) == obj) {
                    // Box 0 is yours; box b the (b-1)th other player.
                    let own = crate::recolor::local_player() as u32;
                    drawing = if b == 0 { own } else if b - 1 < own { b - 1 } else { b };
                }
            }
            crate::twins::set_drawing(drawing);
            false
        }
        // Players 5-8's marks: the sheet has "1P".."4P" (tile n, 32 points
        // wide, so n 4-7 wrapped to "1P".."4P"); textures.rs puts "5P".."8P"
        // in its row 6 (in this language's style), which GetLanguage answers
        // for this mark. The sheet may reach GL only later (first draw).
        RPC_SET_CH => {
            if (c.r[2] as usize) < 7 {
                BOX_CH.lock().unwrap()[c.r[2] as usize + 1] = Some(c.r[3]);
                note_chars();
            }
            false
        }
        PL_SET_CH => {
            // The character is the first number (r2; seen: 9 for Wesker).
            // Both callers pass r3 = 0: reading r3 took every player 1 for
            // Chris, so computer players could wear player 1's colour.
            let ch = c.r[2] & 0xff;
            if std::env::var_os("REVS_TWINLOG").is_some() {
                println!("colors: your character {ch} (r3 {:#x}, [sp] {:#x}, from {:#x})", c.r[3], h.rd32(c.r[13]) & 0xff, c.r[14]);
            }
            BOX_CH.lock().unwrap()[0] = Some(ch);
            note_chars();
            false
        }
        MVT_ENTRY => {
            let player_box = c.r[2] == 1 && (4..8).contains(&c.r[3]);
            ENTERING.store(if player_box { c.r[3] } else { u32::MAX }, std::sync::atomic::Ordering::Relaxed);
            false
        }
        CH_USE_MDL => {
            let b = ENTERING.swap(u32::MAX, std::sync::atomic::Ordering::Relaxed);
            if c.r[14] != CH_USE_MDL_FROM_ENTRY || b == u32::MAX || !layout() || others() <= 3 {
                return false;
            }
            // Its own model (`BOTS`): its box's table in the bot data.
            let (data, mine) = {
                let bots = BOTS.lock().unwrap();
                (bots.data, bots.loaded[b as usize].is_some())
            };
            if data != 0 && mine {
                PLAYED.lock().unwrap()[b as usize] = Some(b);
                c.r[0] = data + MDL_POOL + MDL_SIZE * b;
                return true;
            }
            let chs = *BOX_CH.lock().unwrap();
            // A COM on the same character: the one this bot copies first.
            let like = 1 + (b - 1) % 3;
            let k = std::iter::once(like).chain(1..4).find(|&k| chs[k as usize] == Some(c.r[1]));
            PLAYED.lock().unwrap()[b as usize] = Some(k.unwrap_or(0));
            if let Some(k) = k {
                c.r[0] += MDL_POOL + MDL_SIZE * k;
                return true;
            }
            false
        }
        SET_MARKER => {
            let n = c.r[2] as i8;
            if others() > 3 && (4..8).contains(&n) {
                unsafe { crate::textures::mark_language(crate::lang::marks(h)) };
                c.r[2] = (n - 4) as u32;
                MARK_8.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            false
        }
        GET_LANGUAGE => {
            if c.r[14] == crate::lang::FROM_MARKER && MARK_8.swap(false, std::sync::atomic::Ordering::Relaxed) {
                c.r[0] = crate::textures::MARK_ROW;
                return true;
            }
            // (Else lang.rs.)
            false
        }
        HIT_GUN => {
            if !layout() {
                return false;
            }
            let box_ = h.rd32(h.rd32(h.rd32(c.r[0] + 0x22c) + 0x168) + 4 * c.r[2]);
            let ob = h.rd32(c.r[1] + 0x44);
            let o = if box_ == u32::MAX || box_ < revs_analyze::eight::OBJBOX_BOXES { h.rd32((ob + revs_analyze::eight::OBJBOX_W1).wrapping_add(box_.wrapping_mul(4))) } else { 0 };
            if hits_research() {
                let vt = if o != 0 { h.rd32(o) } else { 0 };
                if o == 0 || vt == 0 || h.rd32(vt.wrapping_sub(4)) == 0 {
                    let list = h.rd32(h.rd32(c.r[0] + 0x22c) + 0x168);
                    println!("eight hitgun box {} (index {}) obj {o:#x} vt {vt:#x} list {:x?} f{}", box_ as i32, c.r[2], (0..8).map(|k| h.rd32(list + 4 * k)).collect::<Vec<_>>(), h.gfx.as_ref().map_or(0, |g| g.frames));
                }
            }
            if o == 0 {
                c.r[0] = 0;
                return true;
            }
            false
        }
        PLAYER_TO_BOX => {
            let p = c.r[1];
            if others() <= 3 || !(4..=others()).contains(&p) {
                return false;
            }
            let own = h.rd32(c.r[0] + OWN_PEER);
            c.r[0] = if p == own { 0 } else if p > own { p } else { p + 1 };
            true
        }
        UPDATE_LOOK => {
            if others() > 3 {
                retarget(h, c.r[0], c.r[1], c.r[2]);
            }
            false
        }
        ADD_SCORE => {
            if scores_log() {
                let net = crate::guest_call(c, NET_INSTANCE, &[]);
                let (acting, own) = if net == 0 { (0, 0) } else { (h.rd32(net + ACTING_PEER), h.rd32(net + ACTING_PEER_ELSE)) };
                let sp = c.r[13];
                println!("eight score: handler of P{} +{} acting {} own {} protocol {:#x} from {:#x} f{}; stack {:x?}", h.rd32(c.r[0]) + 1, c.r[1] as i32, acting as i32, own as i32, crate::msg8::protocol(), c.r[14], h.gfx.as_ref().map_or(0, |g| g.frames), (0..40).map(|k| h.rd32(sp + 4 * k)).filter(|&v| (0x4000..0x31e000).contains(&v)).take(8).collect::<Vec<_>>());
            }
            if left_to_first(h, c.r[0]) {
                return true;
            }
            // A Local Match with other PCs:
            // A guest's game credits a bot (5-8) with the hits on its own
            // player: the host adds them instead (`add_bot_score`), so a
            // bot's score changes in one window only and every window gets
            // the same values (two windows adding at once, or a guest after
            // the host's match ended, made them differ).
            let p = h.rd32(c.r[0]);
            if layout() && (4..8).contains(&p) && crate::gamekit::is_guest() {
                crate::gamekit::send_score(p, c.r[1] as i32);
                return true;
            }
            // The bot also reads that guest's Damage here: the same points.
            if layout() && (4..8).contains(&p) && !crate::split::counts_in_one() && crate::msg8::reading_guest_damage(c.r[13]) {
                return true;
            }
            // The game's own fault, with a computer player as your partner: its
            // hits, kills and death count for (or end) your combo too
            // (`Get_PartnerEveHandler`), and the combo's points go to you, but
            // `BioVS_PrtScore::Send` sends your whole score as that of the
            // player acting, the partner: its own score was lost, in every
            // window. Your points are sent as yours.
            let net = crate::guest_call(c, NET_INSTANCE, &[]);
            if net != 0 {
                let (acting, own) = (h.rd32(net + ACTING_PEER), h.rd32(net + ACTING_PEER_ELSE));
                if p == own && acting != own && acting != u32::MAX {
                    h.wr32(net + ACTING_PEER, u32::MAX);
                    crate::guest_call(c, ADD_SCORE, &[c.r[0], c.r[1]]);
                    h.wr32(net + ACTING_PEER, acting);
                    return true;
                }
            }
            false
        }
        ADD_MENACE => left_to_first(h, c.r[0]),
        KILL_PLAYER => {
            use std::sync::atomic::Ordering::Relaxed;
            let (this, victim) = (c.r[0], c.r[1]);
            if std::env::var_os("REVS_EIGHT_KILLS").is_some() && !IN_KILL.load(std::sync::atomic::Ordering::Relaxed) {
                // Whom the victim's character itself names (killed, hit last by).
                let own = crate::recolor::local_player() as u32;
                let b = if victim == own { 0 } else if victim < own { victim + 1 } else { victim };
                let ob = OBJBOX.load(Relaxed);
                let o = if ob != 0 && layout() && b < 8 { h.rd32(ob + revs_analyze::eight::OBJBOX_W1 + 4 * b) } else { 0 };
                let named = if o == 0 { [-1, -1] } else { [0x4fc, 0x500].map(|k| h.rd32(o + k) as i32) };
                println!("eight OnKillPlayer: handler of {} r1 {} r2 {} from {:#x} (victim names {named:?}) f{}", h.rd32(this), victim, c.r[2], c.r[14], h.gfx.as_ref().map_or(0, |g| g.frames));
            }
            if !IN_KILL.load(Relaxed) {
                crash::note(h, format!("P{} gets the kill of P{}", h.rd32(this) + 1, victim + 1));
            }
            if others() <= 3 || !(4..=7).contains(&victim) || IN_KILL.swap(true, Relaxed) {
                return false;
            }
            let at = this + KILLS_AT + 4 * victim;
            let before = h.rd32(at);
            crate::guest_call(c, KILL_PLAYER, &[c.r[0], c.r[1], c.r[2], c.r[3]]);
            IN_KILL.store(false, Relaxed);
            let added = h.rd32(at).wrapping_sub(before);
            h.wr32(at, before);
            let by = h.rd32(this);
            if let Some(k) = KILLS.lock().unwrap().get_mut(by as usize) {
                k[victim as usize] = (k[victim as usize] + added.min(1)).min(KILLS_MAX);
            }
            if std::env::var_os("REVS_EIGHT_KILLS").is_some() {
                println!("eight kill: {by} killed {victim} (+{added})");
            }
            true
        }
        SCORE_LIST_DRAW => {
            SCORE_LIST.store(c.r[0], std::sync::atomic::Ordering::Relaxed);
            false
        }
        ROW_DRAW => {
            use std::sync::atomic::Ordering::Relaxed;
            let list = SCORE_LIST.load(Relaxed);
            // 2-3 players: the rows of players that aren't there aren't drawn.
            if list != 0 && players() < 4 && c.r[0] >= list + players() * ROW_SIZE && c.r[0] < list + 4 * ROW_SIZE {
                return true;
            }
            if others() <= 3 || list == 0 || c.r[0] != list + 3 * ROW_SIZE || EXTRA_ROWS.load(Relaxed) {
                return false;
            }
            EXTRA_ROWS.store(true, Relaxed);
            let row = c.r[0];
            crate::guest_call(c, ROW_DRAW, &[row, c.r[1]]);
            extra_rows(h, c, row);
            EXTRA_ROWS.store(false, Relaxed);
            true
        }
        RPC_INIT => {
            RPC.store(c.r[0], std::sync::atomic::Ordering::Relaxed);
            // Made once, at the program's start: room for 7 others whatever the
            // number is now (it can change between matches). A match fills as
            // many as it has; the game skips the empty ones.
            if c.r[1] == 3 && layout() {
                c.r[1] = revs_analyze::eight::MAX_PLAYERS - 1;
            }
            false
        }
        _ => false,
    }
}

/// Draws score row `row` (the list's 4th) again for players 4..others: each
/// player's score, menace and label, 20 points lower a row; then puts back
/// what it changed (the game sets the row's score again before its next draw).
fn extra_rows(h: &Host, c: &mut Cpu, row: u32) {
    use revs_analyze::eight::{MENACE, SCORE};
    let product = h.rd32(row);
    // +4 the "full" mark (blinks), +8 / +0xc the label (one of the two is
    // shown), +0x10..+0x24 the digits; +0x3c the caution blink.
    let full = h.rd32(row + 4);
    let labels: Vec<u32> = [8, 0xc].iter().map(|&o| h.rd32(row + o)).filter(|&l| l != 0).collect();
    let digits: Vec<u32> = (0..6).map(|k| h.rd32(row + 0x10 + 4 * k)).filter(|&d| d != 0).collect();
    let rect = [0x98, 0x9c, 0xa0, 0xa4, 0xac];
    let saved_labels: Vec<Vec<u32>> = labels.iter().map(|&l| rect.iter().map(|&o| h.rd32(l + o)).collect()).collect();
    let saved_digits: Vec<u32> = digits.iter().map(|&d| h.rd32(d + 0xac)).collect();
    let (caution, full_shown) = (h.rd8(row + 0x3c), if full != 0 { h.rd8(full + 0x51) } else { 0 });
    h.wr8(row + 0x3c, 0);
    if full != 0 {
        h.wr8(full + 0x51, 0);
    }
    // Palette 1: not your own row (yours is 0).
    for &d in &digits {
        crate::guest_call(c, SET_PLT_NO, &[d, 1]);
    }
    for p in 4..=others() {
        for &l in &labels {
            crate::guest_call(c, SET_IMG_FOCUS, &[l, p]);
            crate::guest_call(c, SET_PLT_NO, &[l, 1]);
        }
        crate::guest_call(c, ROW_SET_SCORE, &[row, h.rd32(SCORE + 4 * p), 1]);
        crate::lyt::score_row(h, product, p as i32 + 1);
        crate::guest_call(c, ROW_DRAW, &[row, h.rd32(MENACE + 4 * p)]);
    }
    crate::lyt::score_row(h, product, 4);
    for (&l, v) in labels.iter().zip(&saved_labels) {
        for (&o, &x) in rect.iter().zip(v) {
            h.wr32(l + o, x);
        }
    }
    for (&d, &x) in digits.iter().zip(&saved_digits) {
        h.wr32(d + 0xac, x);
    }
    h.wr8(row + 0x3c, caution);
    if full != 0 {
        h.wr8(full + 0x51, full_shown);
    }
}

/// Player `p`'s event handler (4-7: the port's).
pub fn handler(p: u32) -> u32 {
    use revs_analyze::eight::{HANDLERS, HANDLER_SIZE};
    HANDLERS + (p - 4) * HANDLER_SIZE
}

/// Builds handlers 3-6 in a unit's two arrays (the game made 0-2)
/// and sets the counts (the word after each array pointer, and each array's
/// new[] count before it).
fn more_handlers(h: &Host, c: &mut Cpu, unit: u32, arrays: [(u32, (u32, u32)); 2], init: u32, init_arg: u32) {
    let n = revs_analyze::eight::MAX_PLAYERS - 1;
    for (at, (ctor, size)) in arrays {
        let arr = h.rd32(unit + at);
        if arr == 0 {
            continue;
        }
        for i in 3..n {
            let obj = arr + i * size;
            crate::guest_call(c, ctor, &[obj]);
            crate::guest_call(c, init, &[obj, init_arg]);
        }
        h.wr32(arr - 4, n);
        h.wr32(unit + at + 4, n);
    }
    println!("eight: room for {n} other players' handlers in unit {unit:#x}");
}

/// REVS_EIGHT_POS=1 (research): every 20 frames drawn, the position (+0x88)
/// of the players' objects (boxes 0..players), read from the ObjBox's object
/// table, and the players' scores.
pub fn each_frame(h: &Host) {
    update_team(h);
    crate::teams::give(h, crate::msg8::protocol());
    // REVS_STAGE=N (tests; 0-2): the stage is N, whatever the menus pick:
    // Training's (`GetTraStage`) and the versus one (`GetVSStage`, Local
    // Match; every window sets the same).
    static STAGE: std::sync::OnceLock<Option<u8>> = std::sync::OnceLock::new();
    if let Some(s) = *STAGE.get_or_init(|| std::env::var("REVS_STAGE").ok().and_then(|v| v.parse().ok())) {
        h.wr8(TRA_STAGE_AT, s);
        h.wr8(VS_STAGE_AT, s);
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if !*ON.get_or_init(|| std::env::var_os("REVS_EIGHT_POS").is_some()) {
        return;
    }
    let ob = OBJBOX.load(std::sync::atomic::Ordering::Relaxed);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if ob == 0 || n % 20 != 0 {
        return;
    }
    // The table is where the game keeps it unless the 8-player patches moved it.
    let table = if layout() { revs_analyze::eight::OBJBOX_W1 } else { 0x124 };
    let mut line = format!("eight pos {n}:");
    for b in 0..=others() {
        let o = h.rd32(ob + table + 4 * b);
        if o == 0 {
            line += &format!(" [{b}] -");
            continue;
        }
        let v: Vec<f32> = (0..3).map(|k| f32::from_bits(h.rd32(o + crate::melee8::POS + 4 * k))).collect();
        line += &format!(" [{b}] ({:.0},{:.0},{:.0})", v[0], v[1], v[2]);
    }
    if layout() {
        // The Ganados' boxes (kind 2: 8-10 after the shift): x if one is there.
        let g: String = (8..=10).map(|b| if h.rd32(ob + table + 4 * b) != 0 { 'G' } else { '.' }).collect();
        line += &format!(" ganados {g}");
        let score = |p: u32| h.rd32(revs_analyze::eight::SCORE + 4 * p) as i32;
        line += &format!(" scores {:?}", (0..=others()).map(score).collect::<Vec<_>>());
        // Teams (records + 4) and the team-battle flag (research).
        let proto = crate::msg8::protocol();
        if proto != 0 && n % 400 == 0 {
            let team = |p: u32| h.rd8(proto + revs_analyze::eight::RECORDS + 4 + revs_analyze::eight::RECORD_SIZE * p) as i8;
            line += &format!(
                " teams {:?} team battle {} (VS mode {}, session team format {}, session teams {:?}, Training team {})",
                (0..8).map(team).collect::<Vec<_>>(),
                h.rd8(proto + 0x11f4),
                h.rd8(COMMON + VS_MODE),
                h.rd8(LOCAL_CONNECT + LC_TEAM_FORMAT),
                (0..4).map(|i| h.rd8(LOCAL_CONNECT + LC_TEAMS + i) as i8).collect::<Vec<_>>(),
                h.rd8(COMMON + TRA_TEAM)
            );
        }
    }
    println!("{line}");
}

/// A computer player's enemies (`UPDATE_LOOK`): the 3 nearest living other
/// players, chosen again every `RETARGET_EVERY` calls.
fn retarget(h: &Host, ai: u32, ctrl: u32, mvt: u32) {
    static CALLS: std::sync::Mutex<Vec<(u32, u32)>> = std::sync::Mutex::new(Vec::new());
    {
        let mut calls = CALLS.lock().unwrap();
        let n = match calls.iter_mut().find(|e| e.0 == ai) {
            Some(e) => {
                e.1 += 1;
                e.1
            }
            None => {
                calls.push((ai, 0));
                0
            }
        };
        if n % RETARGET_EVERY != 0 {
            return;
        }
    }
    if crate::teams::big() {
        let (proto, me) = (crate::msg8::protocol(), h.rd32(mvt + 0x140));
        if proto != 0 && me != 0 {
            crate::teams::targets(h, proto, ai, me, false);
        }
        return;
    }
    let enemies = h.rd32(ai + AI_ENEMIES);
    if h.rd32(ai + AI_MATES) != 0 || enemies == 0 || enemies > 3 {
        return;
    }
    let objbox = h.rd32(ctrl + 0x44);
    let me = h.rd32(mvt + 0x140);
    if objbox == 0 || me == 0 {
        return;
    }
    let pos = |o: u32| -> [f32; 3] { [0, 1, 2].map(|k| f32::from_bits(h.rd32(o + crate::melee8::POS + 4 * k))) };
    let at = pos(me);
    let mut near: Vec<(f32, u32)> = (0..=others())
        .filter_map(|b| {
            let o = h.rd32(objbox + revs_analyze::eight::OBJBOX_W1 + 4 * b);
            (o != 0 && o != me).then(|| {
                let p = pos(o);
                ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2), b)
            })
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pick: Vec<u32> = near.iter().take(enemies as usize).map(|e| e.1).collect();
    if pick.len() < enemies as usize {
        return;
    }
    // Keep the ones still near in their slots; new ones take the others.
    let slots: Vec<u32> = (0..enemies).map(|k| h.rd32(ai + AI_ENEMY_SLOT + 4 * k)).collect();
    if slots.iter().any(|&s| s > 3) {
        return;
    }
    let held: Vec<u32> = slots.iter().map(|&s| h.rd32(ai + AI_TRG + 4 * s)).collect();
    let mut new = pick.iter().filter(|b| !held.contains(b));
    for (k, &s) in slots.iter().enumerate() {
        if pick.contains(&held[k]) {
            continue;
        }
        if let Some(&b) = new.next() {
            h.wr32(ai + AI_TRG + 4 * s, b);
            h.wr8(ai + AI_LOOK + s, 0);
            if std::env::var_os("REVS_EIGHT_KILLS").is_some() {
                println!("eight retarget {ai:#x}: slot {s} {} -> {b}", held[k]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn places_the_match_does_not_use() {
        // (0-3 are the game's own to empty.)
        let of = |n| super::unused_places(n).collect::<Vec<_>>();
        assert_eq!(of(2), [4, 5, 6, 7]);
        assert_eq!(of(4), [4, 5, 6, 7]);
        assert_eq!(of(6), [6, 7]);
        assert!(of(8).is_empty());
        // COM P5's ID, nobody, a person's.
        assert!(super::computer_id(-4i32 as u32, u32::MAX));
        assert!(!super::computer_id(0, 0) && !super::computer_id(1, 0) && !super::computer_id(0xffff_fffc, 0));
    }

    /// Traps and the event item's mines: 4 places a player, from the end.
    #[test]
    fn whose_trap_place() {
        let first = |p| revs_analyze::eight::FIXTURES - 4 * p - 1;
        for p in 0..8 {
            for k in 0..4 {
                assert_eq!(super::place_owner(first(p) - k), (p > 3).then_some(p));
            }
        }
        assert_eq!(super::place_owner(11), None, "one of the stage's own");
    }

    /// Box 0 is the window's own player, the others follow in order.
    #[test]
    fn who_is_in_a_box() {
        let of = |own| (0..8).map(|b| super::box_player(b, own).unwrap()).collect::<Vec<_>>();
        assert_eq!(of(0), [0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(of(1), [1, 0, 2, 3, 4, 5, 6, 7]);
        assert_eq!(of(3), [3, 0, 1, 2, 4, 5, 6, 7]);
        assert_eq!(super::box_player(8, 0), None, "an enemy");
    }

    fn named(one: &str, n: u32) -> String {
        let v: Vec<u16> = one.encode_utf16().collect();
        String::from_utf16(&super::numbered(&v, n)).unwrap()
    }

    /// The match waits for the people (players 2-4), never for players 5-8.
    #[test]
    fn only_the_first_four_are_waited_for() {
        let ready = |count, words: [u32; 8]| super::all_ready(count, |p| words[p as usize] != 0, |p| words[p as usize]);
        assert!(ready(8, [0, 4, 4, 4, 0, 0, 0, 0]));
        assert!(ready(6, [0, 4, 4, 4, 1, 3, 0, 0]));
        assert!(!ready(8, [0, 4, 3, 4, 4, 4, 4, 4]), "player 3 still loads");
        assert!(!ready(5, [0, 4, 4, 0, 4, 0, 0, 0]), "player 4 isn't in yet");
        assert!(ready(2, [0, 4, 0, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn com_names_follow_the_game_text() {
        // Text 0x156 in English / Spanish, Japanese / Chinese, French.
        assert_eq!(named("COM 1", 4), "COM 4");
        assert_eq!(named("COM1", 7), "COM7");
        assert_eq!(named("IA 1", 5), "IA 5");
        assert_eq!(named("COM 1", 12), "COM 12");
        assert_eq!(named("", 3), "COM 3");
    }
}
