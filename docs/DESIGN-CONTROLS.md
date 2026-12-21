# Controls: what was decided

The user's decisions about how the port is played, with their dates. How it is built: `docs/DEVELOPMENT.md`. The keys
themselves: the "Controls" table in `README.md` and the F1 / View picture in a match (`controls.rs`).

## Mouse aim (2026-12-21)

Asked for: "design the game so i can aim with the mouse too". "Too": the mouse is added. W A S D and the controller aim
as before.

| Question | Decision |
|---|---|
| Right mouse button | One click raises the weapon, another lowers it. Not held. |
| The mouse with the weapon down | Nothing. The view follows the character. |
| How far the aim turns | As far as the hand moves: 0.04 degrees per mouse count at Normal, as in the RE4 port. No top speed, no acceleration, no smoothing. |
| Settings | No new ones. The game's "Firearm Aim Speed" (for every weapon, the knife too) and "Inverted Controls" apply. |
| The game's "Auto-aim function" (lock-on) | The mouse wins: none starts while it moves or for half a second after, and moving it ends one. Without the mouse nothing changes. |
| A controller in use | Moving the mouse in play does nothing: no aim, no "Control scheme changed.". A mouse button, the wheel or a key switches, and then the mouse aims. |
| Split-screen | The mouse is player 1's, and only if player 1 plays with the keyboard. |
| The pointer in play | Hidden and held at the window's centre, aiming or not. It comes back at the centre (of player 1's part) in every menu, and is let go when the window loses the focus. |
| F1 picture, keyboard page | One more row under "While aiming - Fire": a mouse with an arrow on each side, "While aiming - Aim" (mock approved the same day). Controller pages unchanged. |

Open: with 40 or 60 pictures a second the game's own lock-on starts less often than at 20 (see DEVELOPMENT.md, "Mouse
aim"). It was so before the mouse aim and is not changed.
