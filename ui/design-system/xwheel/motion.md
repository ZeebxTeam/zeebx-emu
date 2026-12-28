# Motion

X-Wheel moves to say **where things come from and where they go**, never to decorate. Every
motion below is in the code; durations are measured in milliseconds.

## Rules

1. **Opening bounces, closing does not.** Things that open overshoot a little (`OutBack`) and
   settle; things that close shrink and fade fast (`InCubic`, 140 ms). The eye follows an opening
   and does not need to watch a closing.
2. **Things come from what made them.** The controller panel grows from the pill's corner; the
   details modal from the screen's center; settings content from the side of the bumper pressed;
   a favorite's star bursts out of the cover marked.
3. **Under half a second.** Navigation is 140–320 ms; only the launch (≈420) and the star burst
   (560) are longer, because they are celebrations, not steps.
4. **Nothing pops into existence.** Overlays stay on screen until their fade ends (`shown`
   instead of `visible`); a hidden item is one whose opacity reached 0.
5. **Never animate a slot.** Repeaters that recycle items (cover slots, reel tiles) must not
   animate opacity or content: the item starts showing another game mid-scroll, and the animation
   makes it blink. Animate the *position* that drives them instead.

## Easings

| Name | Qt | Use |
|---|---|---|
| Standard | `Easing.OutCubic` | Arrivals and followers: tab pill, focus highlight, content entering |
| Exit | `Easing.InCubic` | Departures: closing, tab content leaving |
| Pop | `Easing.OutBack`, overshoot 1.6–1.7 | Panels and modals opening |
| Bounce | `Easing.OutBack`, overshoot 2.2 | Small badges appearing (the favorite star) |
| Fade | `Easing.InQuad` | Blackout before a game, a burst fading |

## Catalogue

| Motion | What moves | Duration | Easing |
|---|---|---|---|
| **Cursor spring** | `position` chases `cursor` each frame: `position += (cursor − position)(1 − e^(−12·dt))` | ≈ 250 to settle | critically damped |
| Wheel | `rotation = −3° × position` | follows the spring | — |
| Tab indicator | accent bar x/width under the active tab | 220 | OutCubic |
| Library tab change | stage out: opacity → 0, x → ∓120 · then in: from ±120, opacity → 1 | 140 out · 320/260 in | InCubic · OutCubic |
| Settings tab pill | pill x/width to the active category | 280 | OutCubic |
| Settings content | x from ±90 → 0, opacity 0 → 1 | 320 · 240 | OutCubic |
| Focus glide | settings highlight between rows | 180 | linear (ListView) |
| Switch | knob x, track color | 160 | OutCubic |
| **Pop (panel)** | card scale 0.78 → 1 from top-right, opacity → 1; screen dims to 35% | 320 · 160 · 200 | OutBack 1.7 |
| Panel rows | each row: opacity after 60 + 35×i ms, x 18 → 0 | 200 · 260 | OutCubic |
| **Pop (modal)** | card scale 0.8 → 1 from center, opacity → 1; dims to 78% | 320 · 160 · 200 | OutBack 1.6 |
| Closing | scale back, opacity → 0 | 140 | InCubic |
| Favorite badge | scale 0 → 1 | 260 | OutBack 2.2 |
| Star burst | scale 0.3 → 1.7; opacity 0 → 0.95 → 0 | 560 (90 + 470) | OutCubic · InQuad |
| **Launch** | chosen cover scale → 1.18; black over the screen 0 → 1; then the game opens | 400 · 380 · 420 | InOutCubic · InQuad |
| Reel tile | height when chosen | 140 | OutCubic |
| 3D slide | crossfade with the cover once the cursor rests 350 ms | 250 | linear |

## Hold to scroll

A held direction repeats after **360 ms**, then every **105 ms** (`htpc_input.rs`). The spring
smooths the steps into a continuous turn of the wheel, and the move cue cuts its own previous
instance so a held stick ticks instead of piling sounds.
