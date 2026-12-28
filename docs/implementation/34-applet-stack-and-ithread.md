# 34 — The applet stack, the game's thread, and the zeroed frame

Cave Story v30 (the "Moon Sarito" port) stopped a couple of seconds after opening, as soon as
HOME — Enter, in the keyboard's default mapping — was held. The window showed the game paused
and a strip at the bottom:

```
O jogo parou: invalid access to 0x00000000, at 0x00000000 (from 0xfff00000)
```

From the player's side it looks like a boot loop: the game starts, the key is pressed, and it
never goes past that screen again. It is not the game restarting — the session **stopped**, and
the last frame stays on screen.

The report said the same thing, in the form that carries the addresses:

```
— invalid accesses the game carried on past —
  invalid access at 0x00000000 at pc 0x00000000
```

This document is how it was found, what the cause was, what changed, and which titles the change
touches.

## What the game does

The port does not run its loop in the applet. It creates **one `IThread`** at boot and runs
everything in it:

```
IThread::Start(this, 0x80000, 0x00010d5c, 0x10000028)   ← 512 KiB of stack, in the internal region
```

That stack is allocated by the emulator at `0x34000018..0x34080018` (see
[`loader::INTERNAL_BASE`](../../src/loader/mod.rs) and [`thread.rs`](../../src/machine/thread.rs)).
The thread runs a frame function and returns control in the middle of it:

```asm
000110a8:  push  {r4, r5, r6, r7, lr}     ; the frame: saved registers and the return address
000110ac:  sub   sp, sp, #0x1c
   ...
000111ac:  blx   r3                       ; IThread::Suspend
000111b0:  add   sp, sp, #0x1c            ; ← resumed here, on the next frame
000111b4:  pop   {r4, r5, r6, r7, pc}     ; returns to whoever called the frame function
```

Every frame the game calls `Suspend` (and `GetResumeCBK`, and `IShell::Resume`), so the emulator
stores `lr` (`0x111b0`) and the registers as the thread's resume point, and gives control back.
For the rest of the frame the thread is **suspended with its frame on its own stack**.

## What the fault said

The serial capture, with the thread probes the investigation added (they are not in the tree), gave
the whole picture in four lines:

```
[ 7007 ms] <PROBE resume thread 0x30000110 at 0x000111b0 sp 0x3407fda8>
[ 7008 ms] <queue 0xe064 release leaves dispatch, 0 in queue>
[ 7008 ms] <PROBE call_guest func 0x00013a18 … sp 0x3407fde0>     ← the applet's HandleEvent
[ 7008 ms] <fault at 0x00000000 pc 0x00000000 lr 0xfff00000 sp 0x3407fd78 nesting 0>
```

Three things in there are decisive:

**`lr = 0xfff00000`** is `layout::RETURN_MAGIC` (`zeebx-core`): the sentinel the emulator writes
when **it** enters the guest. So this was not the game jumping through a null pointer; it was a
resume of the thread that came back to a frame which was no longer there.

**`sp = 0x3407fd78`** is inside the internal region — the thread's stack, not the applet's.

**The memory around `sp` was all zeros**, except one word:

```
0x3407fd38 … 0x3407fd90:  00 00 00 00 …
0x3407fd94:               0x0000e064      ← the AVK code of the key that had just been released
0x3407fd98 … 0x3407fdb4:  00 00 00 00 …
```

`0xe064` is `AVK_CONFIRM`, the key Enter becomes. The frame was not merely missing: something had
written **over** it — and what wrote there was running on that same stack.

The applet's `HandleEvent` was the thing. `call_guest` points `lr` at the sentinel and runs the
handler **on whatever `sp` the guest left behind** — and after a `Suspend`, that is inside the
game's thread stack, a few bytes below the frame the thread was going to resume into. The handler
pushed its own frame there (`push {r4…sl,lr}` and `sub sp, #0x88` in this game), zeroed its
locals, and left. The thread then resumed at `0x111b0`, did `add sp, #0x1c`, and `pop`ped a zero
into `pc`.

## Why it needed a held key

The event that lands on the thread stack is `EVT_KEY_RELEASE` (`0x102`). A tap shorter than a
frame is never seen by the game and produces no handler call; a held HOME does. Measured: a 175 ms
press (virtual time) reproduced every time, a 5 ms tap never did — which is exactly why the crash
looked like "pressing Enter to start the game" and not like "the game is broken".

The console does not have this problem: the shell dispatches applet events on **its own stack**,
and the thread's frames stay where the thread left them.

## The fix

[`Machine::call_guest`](../../src/machine/mod.rs) now puts the call on the applet's stack when the
current `sp` is inside the internal region:

- the applet stack is the main one, `loader::STACK_BASE + STACK_SIZE - 16` — the same one
  `run_module`, `create_applet` and `start_applet` already use;
- `sp` is restored afterwards, so nothing outside the call changes;
- the guard is `loader::is_internal(sp)`, which is true **only** for a thread's stack (or a
  callback's), so games that keep their loop in the applet — most of the library — take exactly
  the path they took before.

`call_guest_with_stack` (the AAPCS path for functions with more than four arguments) got the same
rule applied **before** the extra arguments are written, since they go on the stack the call will
use.

The alternative was a dedicated "shell stack" allocated by us. It isolates the host better, but it
would change every title at once to fix the ones that run in a thread, and the applet stack is
already the one the console's shell dispatches on. It was left for the day something needs a stack
that big.

The change is in the emulator only — no `zeebx-core` change; it is `478720a`.

## How it is held in place

`machine::tests::a_host_call_does_not_use_a_suspended_threads_stack` sets `sp` in the internal
region, plants a sentinel just below it, runs a guest function that only does
`push {r4, lr}` / `pop {r4, pc}`, and asserts the sentinel is intact. Without the fix it reads
back `0` — the same value the thread found where its frame used to be.

## What the sweep measured

The library folder used for the sweep has 65 ROMs, and **29 of them run their loop in an
`IThread`**, so they are the ones that go through the changed path: Action Hero 3D, Alice no País
das Maravilhas, Bad Dudes vs. DragonNinja, **Cave Story v30**, Caveman Ninja, Dark Seal, FIFA 09,
Heavy Barrel, Karnovs Revenge, Magical Drop 3, Quake 2, Ridge Racer, Spin Master, Street Hoop,
Super BurgerTime, Turma da Mônica em Vamos Brincar Vol. 1, Wizard Fire, Zeebo Extreme (Baja, Boia
Cross, Corrida Aérea, Jetboard, Rolima), Zeebo F.C. (Foot Camp, Super League), Zeebo Sports
(Peteca, Queimada, Tênis, Vôlei) and Zeeboids.

With the fix, each of the 29 ran 5 s of virtual time with HOME held for 400 ms and a CONFIRM key
delivered: **0 faults**. The other 36 never trigger the guard and were unchanged.

The crash itself was observed in Cave Story only. The other 28 are listed because they are
*exposed* to the same delivery — the same one-thread loop, the same host call while suspended —
not because each one was seen failing.

The library's tests: 687 pass. One fails,
`an_overlay_only_save_joins_the_list_without_dropping_the_rest`, and it fails on the tree before
this change too (a VFS overlay listing, unrelated to the stack).

## What is still unknown

- **Which store zeroed the frame.** We know the handler ran on that stack and that the words were
  zero there at the fault; we did not single out the `str`/`memset`. It does not change the fix —
  any write in that range breaks the frame — but it is a hole in the account.
- **The order in the last pass.** The frame is gone by the time the thread resumes; whether the
  handler wrote before or after the `Suspend` that saved `sp = 0x3407fd48` was not pinned down.
- **Nothing was measured on the console.** The rule being copied (the shell dispatches on its own
  stack) is how BREW is documented and how the emulator already starts the applet; the Zeebo
  itself was not instrumented.

## One red herring, for the record

Every run of this port lists `0x0106e415` as a class it asked for and the emulator does not have.
It is not related: it is `AEECLSID_MEMCACHE1` (`IMemCache1`, IID `0x0106e2e0` — identified in the
public BREW reimplementations `lozeebo_libretro` and `Brew2Droid`), and the ZSDK's startup calls
`ClearCache(module_base, image_size, 1)` and `(…, 2)` on its own image at boot to flush the CPU
caches. With coherent memory and a JIT that invalidates its blocks on writes, there is nothing to
flush, and answering `ECLASSNOTSUPPORT` is harmless — the game runs. It is worth its own note
(and, if the report should stay clean, its own no-op implementation).
