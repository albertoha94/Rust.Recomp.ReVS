# Controls: what was decided

The user's decisions about how the port is played, with their dates. How it is built: `docs/DEVELOPMENT.md`. The keys
themselves: the "Controls" table in `README.md` and the F2 picture in a match (`controls.rs`).

## Quit question (2026-12-21)

Asked for: "Quit question first" (from the design review, B9). The spec is `out/plans/quit-question.md`, the mock
`out/mocks/quit-question/` (both approved the same day: "Approve both").

| Question | Decision |
|---|---|
| What asks | B / Esc / Backspace on the main menu: "Quit game?". Before, they closed the game at once. |
| What doesn't ask | The window's X, Alt+F4 and Cmd+Q close the game at once, as before, in a match too, also with the question open. |
| Right click on the main menu | Still nothing (right click never quits). |
| Where the box starts | On Cancel, the safe answer. Only Yes closes; no number of B presses can. |
| Look | The port's own question (the split pause's "End the match for everyone?"): the Yes slide bar over Cancel, re-titled, over the main menu dimmed to 25 % (darker than the pause's half). |
| Split-screen children | B on their main menu does nothing; they close only with player 1's game. |

## Mouse aim (2026-12-21)

Asked for: "design the game so i can aim with the mouse too". "Too": the mouse is added. W A S D and the controller aim
as before.

| Question | Decision |
|---|---|
| Right mouse button | One click raises the weapon, another lowers it. Not held. |
| The mouse with the weapon down | Nothing. The view follows the character. |
| How far the aim turns | As far as the hand moves: 0.04 degrees per mouse count at Normal, as in the RE4 port. No top speed, no acceleration, no smoothing. |
| Settings | No new ones. The game's "Firearm Aim Speed" (for every weapon, the knife too) and "Inverted Controls" apply. |
| The game's "Auto-aim function" (lock-on) | The mouse wins: none starts while the mouse has the aim, also with a still hand, and moving it ends one (2026-12-22, after the first hand test; before: only while it moved and half a second after). It is back as soon as W A S D or the stick aims. Without the mouse nothing changes. |
| A controller in use | Moving the mouse in play does nothing: no aim, no "Control scheme changed.". A mouse button, the wheel or a key switches, and then the mouse aims. |
| Split-screen | The mouse is player 1's, and only if player 1 plays with the keyboard. |
| The pointer in play | Hidden and held at the window's centre, aiming or not. It comes back at the centre (of player 1's part) in every menu, and is let go when the window loses the focus. |
| F1 picture, keyboard page | One more row under "While aiming - Fire": a mouse with an arrow on each side, "While aiming - Aim" (mock approved the same day). Controller pages unchanged. |

Open: with 40 or 60 pictures a second the game's own lock-on starts less often than at 20 (see DEVELOPMENT.md, "Mouse
aim"). It was so before the mouse aim and is not changed.

## Quick inventory (2026-12-23)

Asked for: the original's list from the weapon circle, "with RB in the controller i open this list and with right stick
i can move around". Spec `out/plans/quick-inventory.md`, mock `out/mocks/quick-inventory/` (approved the same day).

| Question | Decision |
|---|---|
| RB | Only opens the list, at once; let go to use the item. RB is no longer "next weapon". LB stays the previous weapon, the wheel both ways. |
| Keyboard | Hold Space; pick with the mouse or the wheel. A left click takes the item too. |
| Healing and other items | Used at once on letting go. |
| Where the box starts | On the weapon in hand (an exception to "first option"): letting go by mistake does nothing. |
| Closing without using | B, Esc, right click, or back on the weapon. Y / Tab goes to the inventory, Start to the pause. |
| Items that can't be used now | Dark, and the box passes over them: ammo for another gun, healing at full health. |
| Name line | The game's item name and what letting go does ("Ithaca M37 (SG) - Equip"). |
| While it is open | The match goes on. Walking, turning, dodge and dash work; fire, aim, knife, interact, reload and heal don't, and the mouse doesn't aim. |
| Shown while closed | A small RB / Space key under the weapon circle. |

## Selectors (2026-12-24)

Asked for: every selector in the format of the game's Control Settings page. Spec `out/plans/selectors.md`, mocks
`out/mocks/selectors/` (variant A approved 2026-12-23).

| Question | Decision |
|---|---|
| Which | Match Type and Players (Match screen), Color and Laser Sight (character select), the two aim speeds (Control Settings). |
| Selection box | One box around the whole value line, on Control Settings too. |
| Q / E, LB / RB, mouse wheel | The value before / after. Held, Q / E and LB / RB go on through Players and the aim speeds. |
| Enter, A, a click on the value | The next value; after the last the first, except the aim speeds. |
| Click on an arrow | One step. |
| Left / Right | Move the box; on Control Settings, where nothing is beside a selector, they change the value. |
| Players in Team | "2 against 2", "3 against 3", "4 against 4"; remembered apart from Free For All's number. |
| No value further that way | That arrow is dark and does nothing, without a sound. |
| It can't be changed (everything in the other players' parts) | No arrows, dimmed, the box passes over it. |
| Sound | The game's own for a changed value, once per change. |
| The bar with the box on a selector | "Change" with its keys, no "Select". |

## Results (2026-12-24)

Asked for: Total Results and Player Kills in the Match screen's rows. Spec `out/plans/results-rows.md`, mocks
`out/mocks/results-rows/` (approved 2026-12-23).

| Question | Decision |
|---|---|
| Which pages | The rows: Total Results (page 1) and Player Kills (page 3). The page number: all six. Coin Shoot's results stay as they were. |
| Round arrows and "?" | Gone. The page number between two small arrows takes their place; F1 / View still open the help. |
| Page number | A selector, as above, but it turns pages: the bar says "Page", its arrows are never dark, page 6 goes on to page 1. |
| Q / E, LB / RB | Turn the page wherever the box is, as before. The wheel does over the page number. |
| Selection box | Starts on OK. Up: the page number, Down: back. It stays on the page number while pages turn. |
| On the page number | Enter / A, or a click on the number: the next page. Left / Right or an arrow: that way. |
| Player Kills | Only the other players, your partner too. |
| Team | A always on the left, the higher score first; WIN / LOSE at the team's heading. |
| Ties | The same place for all, the next one skipped; among them by player number. |
| Long names | Smaller, never cut: the score keeps its size. |

## Language (2026-12-23)

| Question | Decision |
|---|---|
| The page | Six entries in two columns of three, from the game's own buttons: English, Français / Español, 简体中文 / 繁體中文, Default (mock M1). Each language's name is written in that language, whichever is on; Default is the game's word. |
| Where the box starts | On the language marked. |
| OK | Keeps the choice and goes to the main menu, as in the original. Without a change: back to Options. |
| Esc / B / right click | Back to Options, box on Language, nothing changed. |
| The bar | Select and Back. Start also presses OK. |
| Default | The computer's language, read at the start: the first in its list that the game has, else English. |
| Players from before | A save on Default was in English until now: it is set to English once. |
| Split-screen | Every part in player 1's language; the other players' saves keep theirs. |

The port's messages are translated too (2026-12-25).

## How to Play (2026-12-24)

Asked for: a new How to Play for the PC. Spec `out/plans/how-to-play.md`, mocks `out/mocks/how-to-play/` (layout A approved
2026-12-23: "How to play: A").

| Question | Decision |
|---|---|
| The page | Topics on the left, the chosen topic's page on the right; it changes as the box moves. 13 topics, 36 pages (35 until 2026-12-26). |
| Up / Down, W / S, D-pad, left stick, the mouse over a row | Choose a topic; past the ends it goes round. A new topic opens at its page 1. |
| Q / E, LB / RB, Left / Right, A / D, click on an arrow, the wheel over the page | The page before / after. Nothing at the ends (that arrow is dark). Held: one page. |
| Enter, Space, A, a click on the page | The next page. |
| Wheel over the list | One topic a notch. |
| Esc, Backspace, B, right click | Back to Options, box on How to Play. |
| Where the box starts | On topic 1; on the last topic when opened again while the game runs. |
| Keys in the texts | Those of the control scheme in use; they change at once with it. |
| The bar | "Page" and "Back"; only "Back" where a topic has one page. |
| F1 / View picture | Translated in the same change, with the same row names as Basic Controls; the controller page got "While aiming - Aim". |

## Profile (2026-12-26)

Main menu, where Reset Data was. Same screen and keys as How to Play: up / down or the pointer choose the entry, Q / E, LB / RB, left /
right and the wheel turn pages, Esc / B back with the box on Profile again. On Reset Data, Enter / A or right goes to the button, Enter / A on it
asks; the question's box is on Cancel, and Cancel comes back to the button.

## Leaderboard and the new key map (2026-12-26)

Asked for: a leaderboard on a held key, and your place always on screen, instead of the score bars on the left. Mocks
`out/mocks/0.6/leaderboard-profile/` and, for the controller's picture, `out/mocks/0.6/settings-controllers/` 13a (both
approved the same day). How it is built: `docs/DEVELOPMENT.md`, "The leaderboard and the new key map".

| Question | Decision |
|---|---|
| F1 / View held in a match | The leaderboard, as long as it is held. The match goes on and every other key still works. |
| F2 | Help everywhere: the controls picture in a match, the help in menus. |
| View in menus | Still the help. |
| Help on a controller in a match | "Controls" on the pause menu: View is the leaderboard's there. |
| Coin Shoot | No leaderboard and no cup; it keeps its own score. F1 / View do nothing. |
| The score bars on the left | Gone. Your place, a mark for a moment when it changes, and your menace gauge under it. Team: the shield and 1st / 2nd. |
| Ties | The same place; the next place is left out. |
| Before anybody has points | No place, a dash on the leaderboard. |
| With the quick inventory | Never both: the one held first stays. |
| The controls picture up and F1 pressed | The picture goes, the leaderboard comes. Esc / B close the picture. |
| Pause, the inventory, the window losing the focus, the match's end | The leaderboard goes and needs a new press. |
| Kills nobody can be sure of | The column is left out rather than shown wrong. |
| The icon beside the pause button | A cup, for "?". |

## All controllers (2026-12-26)

Asked for: every kind of controller with its own buttons, as in the RE4 port. Mocks `out/mocks/0.6/settings-controllers/` 11 to
20c (approved the same day). How it is built: `docs/DEVELOPMENT.md`, "All controllers".

| Question | Decision |
|---|---|
| Kinds | Xbox, PS5 (and PS4), Switch (and Switch 2 Pro), Steam Deck. Anything else shows Xbox's names. |
| Switch | The printed A selects, joins, interacts and picks up; the printed B goes back, leaves and heals. Reload stays the left button (Y), the inventory the top one (X). |
| PS5 | Its shapes are drawn, never spelled. |
| When the buttons change | With the first use of another kind, with "Control scheme changed." and its icon (in a match under your place, in a Team match under the partner's panel; its text makes way for the held leaderboard). The same kind again: nothing. Plugging in: nothing. |
| Unplugged | As before; on a Steam Deck back to the Deck's own controls, not to the keyboard. |
| Split-screen | Each part shows its own player's buttons, everyone's row everyone's icon. The join hint shows what the free controllers have. |
| Lost controller | The message has the lost one's button. Another kind may take the place: that part changes to it. |
| Touchscreen | A tap is a click. It never changes the buttons shown and never takes player 1 off the controller. |
| Logos | None: the maker's buttons are blank in the drawings. |
