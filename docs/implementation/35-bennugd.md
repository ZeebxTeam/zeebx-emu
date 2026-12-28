# BennuGD

[BennuGD64](https://github.com/humbertodias/BennuGD64) has a Zeebo port: its interpreter, `bgdi`,
cross-compiled for the console's ARM11 and packed into a BREW module with Qualcomm's `elf2mod`.
Zeebx runs that module like any other game, with a few things only `bgdi` gets. This document says
how to run it and what those things are.

## Running it

**The released Zeebx does not run `bgdi` yet.** The support lives on the `bennugd` branch; the
installers, the Homebrew cask and the nightly are built from `development` and do not have it.
Without the `sbrk` region described below, the first `malloc` after the title screen writes to an
unmapped address.

```bash
# 1. BennuGD64 for Zeebo
curl -L -o bennugd64-arm.zip https://github.com/humbertodias/BennuGD64/releases/latest/download/bennugd64-1.0.24-zeebo-arm-static.zip && \
unzip -o bennugd64-arm.zip && \
rm bennugd64-arm.zip

# 2. Zeebx from the bennugd branch
git clone -b bennugd https://github.com/humbertodias/zeebx-emu.git
cd zeebx-emu
cargo build --release --locked -p zeebx-cli -p zeebx-standalone-qt

# 3. Run: the interface…
./target/release/zeebx-qt ../bennugd64-1.0.24-zeebo-arm-static/mod/bgdi/bgdi.mod
# …or the command line's raw window
./target/release/zeebx run ../bennugd64-1.0.24-zeebo-arm-static/mod/bgdi/bgdi.mod --window
```

The download names the version (`1.0.24`) while the URL asks for `latest`: when a new release
comes out, the file name changes and the URL above stops resolving. Take the name from the
[releases page](https://github.com/humbertodias/BennuGD64/releases).

What the package brings, and what matters to the emulator:

```text
mif/bgdi.mif          the applet, class 0x0100B6D1
mod/bgdi/bgdi.mod     the interpreter — this is the file to open
mod/bgdi/main.dcb     the program bgdi runs (the `hello` demo)
mod/bgdi/key2joy.cfg  read by bgdi at startup
*.dcb                 the other demos, at the root of the package
```

**`bgdi` runs `mod/bgdi/main.dcb`.** To run another demo or your own compiled game, put its `.dcb`
in that place:

```bash
cp bennugd64-1.0.24-zeebo-arm-static/fire.dcb bennugd64-1.0.24-zeebo-arm-static/mod/bgdi/main.dcb
```

The console needs a test signature in `mod/bgdi/bgdi.sig`; the emulator does not.

Without a window, `zeebx run <bgdi.mod> --seconds=5` runs five virtual seconds and writes the last
screen to `bgdi.bmp` and `bgdi.frames.bmp` **in the current directory**. Run it from somewhere other
than the repository.

### Controls

In `bgdi` the host's Start button and Enter are `Start`, and Select, H and Backspace are HOME. In
every other game the host's Start and Enter are HOME, as before — see
[09-input.md](09-input.md). The rest of the mapping is the usual one.

## How Zeebx recognizes it

**By the file name: `bgdi.mod`**, case ignored (`loader::Runtime::of_module`). It is the name the
port's build produces and the folder the console expects (`mod/bgdi/`). A package that renames the
module is not recognized, and runs as a plain BREW game — that is, it breaks at the first `malloc`.

The class ID (`0x0100B6D1`) was not used: it is the applet's identity in `bgdi.mif`, and a game
packaged under its own applet would change it while keeping the interpreter.

## What only `bgdi` gets

Each item is gated on `Runtime::Bennu`. Every other game sees the memory map, the helper version
and the controller it saw before.

| What | Where | Why |
|---|---|---|
| The `sbrk` region, `0x1400_0000..0x1800_0000` (64 MB) | `loader::load_as` | `bgdi` is linked against newlib, and its `_sbrk` grows from there. It stays out of the BREW heap: the Z-Wheel measures free RAM with `GetRAMFree`, and a larger heap makes it ask for more than fits |
| `GET_HELPER_VER()` of at least 3 | `Runtime::helper_version` | Bennu hands the finished frame over in one call from 2 on, and its mixed PCM from 3 on. Below that it writes every pixel through a watched bitmap. Another game that reads the word could take another path, so it keeps the core's value |
| Helper slot 117: the frame | `Machine::present_bennu_frame` | `r0` pixels (RGB565), `r1` width, `r2` height, `r3` pitch in bytes. A size other than the screen is scaled with nearest neighbor. After it the loop yields, so the window shows this picture before the next one starts |
| Helper slot 118: the sound | `Machine::present_bennu_audio` | `r0` PCM (S16, interleaved, little-endian), `r1` bytes, `r2` rate, `r3` channels (1 or 2). Bennu mixes music and effects itself; the host stream plays the result |
| Host Start as `Start`, not HOME | `Pad::for_bennu` | See below |

Slots 117 and 118 are past the end of `AEEHelperFuncs`; on the Bennu side they are
`ZEEBO_PRESENT_SLOT` and `ZEEBO_AUDIO_SLOT`, in `modules/libvideo/g_video_zeebo.c` and
`modules/mod_sound/mod_sound_zeebo.c`.

### Start and HOME

The Zeebo controller has a single button in the middle, and the games disagree on its UID; that is
why HOME reaches every game as `Back` and `Start` together (`Pad::with_home_on_both`). `bgdi`
exposes the two UIDs as different joy buttons, and KOF's character select treats HOME as cancel:
with both down it leaves for the title, while BennuGD on its own only sees Start and stays.

**The mapping is not changed for that.** The host's Start and Enter stay on HOME in `settings.json`
— that is how they reach FIFA 09, Need for Speed, Quake II and Action Hero 3D, which only recognize
`Back`. Instead, whoever builds the controller marks a HOME that only they pressed, in
`input::HOST_START`, a bit past the last button. The machine, in `set_port_pad`, turns that HOME
into `Start` when the module is `bgdi`, and drops the mark for every game before anything reads it.

The desktop mapping (`Player::pad`), the raw window and the Android frontend set the mark. The iOS
and Vita frontends have mappings of their own and do not: there `bgdi` sees HOME as HOME.

### Save states

`sbrk` is saved only up to its last non-zero byte — saving all 64 MB would be almost all zeros.
Loading writes zeros over the rest of the region, including when the section is empty or absent:
leaving it alone would keep what the current session grew there, past the end the restored
`malloc` knows about. The `brk` pointer itself lives in the module image, which is saved whole.

## Where it does not run

**Vita and Switch.** `SBRK_SIZE` is zero there: the Vita's game memory is already tight (see
`AGENTS.md`), and 64 MB more did not fit the budget of either. Without the region, `bgdi` breaks as
on a released build.

## What was checked

- The `bgdi.mod` of BennuGD64 1.0.24 (`bennugd64-1.0.24-zeebo-arm-static.zip`), run for five
  seconds without a window by `zeebx run`: recognized as `bgdi`, the `sbrk` region mapped, and the
  `hello` demo drawn ("Hello World from Zeebo").
- The steps under [Running it](#running-it), followed by hand: the game opened.
- The unit tests: the region and the helper version only for `bgdi`, the file-name detection, the
  `sbrk` cleared on load, and the host's Start marked and turned into `Start` only for `bgdi`.

Not checked: the other demos, sound, a save state of a running `bgdi` game, and the Android build
(this machine has no Android target). In that five-second run the report also listed a write to
address `0x80` inside `IHIDDevice::GetNextButtonEvent`, which nobody has looked into yet.
