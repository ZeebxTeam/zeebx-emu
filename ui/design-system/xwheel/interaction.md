# Interaction

X-Wheel is driven from the couch with any controller; a keyboard and a mouse work too, but the
design is for the pad.

## Commands

The shell turns pads and keys into commands and hands them to the screen on top:

| Code | Command | Pad | Keyboard |
|---|---|---|---|
| 0–3 | Up, Down, Left, Right | D-pad, left stick | Arrows |
| 4 | Confirm | South (A / ✕ / B) | Enter, Space |
| 5 | Back | East (B / ○ / A) | Esc, Backspace |
| 6 | Action X | West | X |
| 7 | Action Y | North | Y, C |
| 8, 9 | Previous / next tab | LB / RB | Q, E, PgUp, PgDn |
| 10 | Start | Start / Menu / Options / + | S |
| 11 | Select | Select / View / Create / − | Tab |
| 12 | Quick Menu | the chosen combo (L3+R3, Start+Select, Guide) | M, F1 |

Buttons are **positions**, not letters: Confirm is always the bottom face button, which a
Nintendo pad labels B. The prompts show the letter of the pad in use, so the player never
translates.

## Button roles

| Button | On the library | Elsewhere |
|---|---|---|
| Confirm | Play | Choose, change |
| Back | — | Close, go back |
| X | Mark / unmark favorite | Secondary action (load a state, pick this folder) |
| Y | Details | Close the details |
| LB / RB | Tabs | Categories |
| **Start** | **Make this pad player 1's**; on player 1's pad, open the controller panel | Same: claims player 1 on every screen |
| **Select** | Settings | — |

Start and Select belong to the **shell**: a theme never receives them.

## Player 1 owns the menus

- Only player 1's pad navigates. Another player's pad — or the one just put down — does not move
  the cursor.
- **Start from any pad** makes it player 1's, on any screen; that pad is taken off any other port.
- **The Quick Menu combo works from any pad**, and so does Start inside it: the way back into a
  game whose pad was lost.
- **If player 1's pad is gone, any pad navigates.** A disconnected pad must never lock the
  interface.

## Focus

- Exactly one thing has focus per screen, marked by the accent and by size, weight or a ring.
- Lists **wrap** (from the last row, down goes to the first); the library is a wheel and has no
  ends.
- A screen that opens puts focus on its first item; a tab change resets the row to the first.
  Each library tab remembers its own position.
- An action that cannot happen plays **error** and changes nothing — no silent no-ops, no
  disabled-looking controls that can be focused.

## Screens and overlays

```
Library (theme) ──Y──▶ Details (modal, pop)
      │  ──Start──▶ Controller panel (pop, from the pill)
      │  ──Select─▶ Settings (full screen)
      │  ──A──────▶ Game ──combo──▶ Quick Menu (drawer)
      └─ first launch without a ROMs folder ─▶ Onboarding ──A──▶ Folder picker
```

Overlays stack in this order (top first): folder picker, details, controller panel, settings,
onboarding, the theme. Back always closes the top one. Every transition mutes the buttons held
across it, so a press never lands on the next screen too.

## Text

- Labels are short verbs or nouns: Jogar, Detalhes, Favoritar, Voltar, Configurações.
- Toasts state a fact: "Alice adicionado aos favoritos", "DualSense agora é o controle do
  jogador 1".
- Every visible string comes from `assets/lang/` (pt-BR, en, es, es-MX) through `Language.text`;
  game titles and descriptions come from the library.
