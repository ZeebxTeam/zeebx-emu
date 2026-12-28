# Sound

Every press that does something answers with a short sound; a press that cannot do anything
answers with **error**. Sounds are a confirmation, not music: they are short, quiet next to the
games, and the same action always makes the same sound.

## The cues

Call `htpc.playSound("<cue>")` (`HtpcController.playSound` in the shell).

| Cue | When | Sound |
|---|---|---|
| `move` | One step between games (reel/stage) | `tick_001` — 45 ms |
| `navigate` | One step in a menu, a list, the settings rows | `select_007` — 60 ms |
| `tab` | Changing tab or settings category | `glass_002` — 129 ms |
| `toggle` | Changing an option's value | `toggle_002` — 141 ms |
| `confirm` | A choice that took effect: a favorite marked, a pad made player 1's, a folder picked | `confirmation_001` — 295 ms |
| `back` | Closing, going back, unmarking a favorite | `back_002` — 91 ms |
| `open` | Opening settings, the Quick Menu, the folder picker | `open_001` — 148 ms |
| `pop` | Opening a panel or modal that pops (controller panel, details) | synthesized: 260 → 1150 Hz in 70 ms + a 1.7 kHz tick |
| `launch` | Starting a game | `maximize_006` — 387 ms |
| `error` | Nothing to do: no games, an impossible move, a failed action (error toasts play it) | `error_008` — 139 ms |

## Rules

- **The cue that opens is chosen by the motion**: `pop` when the thing pops, `open` when it
  replaces the screen.
- **A repeated cue cuts itself.** Playing `move` again stops the previous `move`, so holding a
  direction gives a tick per step.
- **The cues a direction repeats are under 100 ms** (`move`, `navigate`): longer ones turn a held
  stick into noise. A test holds them to that.
- **One cue per action.** Opening the details plays `pop`, not `pop` and `open`; the code that
  performs an action plays its cue, and whoever asks for it does not.

## Levels

Kenney's files are normalized to a 0.9 peak; they play at **0.35** gain so they sit near the
synthesized pop (~0.2). Then the player's **interface sounds** volume applies, squared (50% sounds
half as loud). The background music has its own switch and volume and fades out (0.8 s) during a
game and while another window has the focus.

## Files and license

The cues are Kenney's "Interface Sounds" (**CC0**), in
[`frontends/htpc/assets/sounds/`](../../../frontends/htpc/assets/sounds/), with the pack's
`License.txt`; credited in `THIRD-PARTY-NOTICES.txt` although CC0 asks for nothing. The pack has
100 sounds: to change a cue, change its line in `builtin()` in
[`ui_audio.rs`](../../../frontends/htpc/src/ui_audio.rs) and keep the rules above. The Z-Wheel's
own sounds are TecToy's and are not used.

A community theme may replace any cue with its own WAV, OGG or MP3:
`htpc.setSound("move", Qt.resolvedUrl("move.ogg"))`; the shell restores the built-in ones when the
theme changes.
