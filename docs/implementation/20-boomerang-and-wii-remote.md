# 20 — The Boomerang, and controllers with a sensor in its place

The Boomerang is the Zeebo's motion controller: d-pad, buttons 1 and 2, HOME and an
accelerometer, wireless, with a USB receiver. The Boomerang Sports games (Queimada, Tênis, Vôlei,
Peteca), Crash Nitro Kart and the Zeebo Extreme games recognize it and switch to motion play. Here
it is emulated, and what moves it is the sensor of the controller chosen for the port: a Wii
Remote, a Pro Controller, a DualShock 4, a DualSense.

None of this came from documentation: the report format was read in the code of Zeebo Sports
Queimada (`dodgeball.mod`) and checked against Crash Nitro Kart 3D (`cnk2.mod`).

## 1. How the game recognizes the device

By the VID/PID pair from `GetDeviceInfo`. Queimada classifies it at `0x35130`:

| VID:PID | Type | Entry in `hid_devices.cfg` |
|---|---|---|
| `1A5C:3033` | 3 | "Zeebo Game Controller" — the **Z-Pad** |
| `15A2:0003`, `1A5C:7033` | 4 | "Zeebo Accelerometer Controller" — the **Boomerang** |
| `1EAA:0135` | 5 | "New Zeebo Game Controller" — the **Dragon** |

Z-Pad and Dragon have the same buttons and axes (the grip changes), so for the game the difference
is only that pair. Which pair belongs to which model is a deduction from the order of the file's
entries; `1EAA:0135` is also the one in the USB descriptor captured from a console, and it is what
the emulator has always announced. The three became "the console sees" options on each port
(`Device::ZPad`, `Device::Controller` — the Dragon, whose serialized name stays the old `Controle`
— and `Device::Boomerang`).

One receiver serves **two** Boomerangs: `GetConnectedDevices` lists a single device for all the
ports with a Boomerang.

## 2. The report: the position structure is not axes

`AEEHIDPositionInfo` has `bRelativeAxes` and 24 integers. On the Boomerang they are the receiver's
raw report, and the game takes it apart (`0x4231c`, `0x42458`, `0x40b0c`, `0x413d0`, `0x412f4`).
Counting from the first integer after `bRelativeAxes`:

| Field | Content |
|---|---|
| 1, 2, 3 | accelerometer X, Y, Z: one byte per axis, center `0x80` |
| 4 | buttons, **inverted logic** (a bit at 0 is pressed): bit 0 button 1, 1 button 2, 2 HOME, 3 left, 4 down, 5 right, 6 up |
| 5 | bit 0: which of the two players the packet belongs to; the rest is the type. Type 0 is "disconnected"; 1 to 4 connect, and field 6 carries a device datum that depends on the type (type 1 carries, in bits 4–3, the sampling rate the calibration uses) |
| 8 | 8-bit counter. The game expects it to advance one by one; a jump marks a lost packet |

At startup the game sends a command through `Rumble` (`0x2000|…`, `0x300`) — the Boomerang's entry
in the cfg has a vibration output report — and **waits for the counter to change** to consider the
receiver alive (`0x42350`, up to 5 million attempts). With the counter stopped, the game freezes
there.

### Buttons only count on a read without a new packet

Queimada reads the position three times per frame and processes a player's buttons through that
player's virtual table, every frame. In practice, a single player receiving a packet on every read
never had the press processed; with the two players alternating, each one has reads "without a
packet of its own" in between. That is why the emulated receiver (`Machine::boomerang_packet`):

- produces a new packet every 10 ms of virtual time (`BOOMERANG_PERIOD_US`), and the reads in
  between repeat the last one;
- **always alternates the two players**; the one without a controller goes as type 0.

### The disconnected player carries the first one's acceleration

Crash Nitro Kart reads the accelerometer **without looking at the player bit**. With the second
player going still, half the reads were the motion and half were rest: the kart turned at random and
the calibration passed instantly. The disconnected player's packet carries the first player's
acceleration — Queimada ignores the acceleration of a disconnected player.

## 3. Crash Nitro Kart reads another way

It registers `RegisterForPositionChange` and only reads the position inside that notification,
through the SDK's normalized analog sticks (`AEEHIDThumbsticks.c`, `0x496d8`), which find each axis
by the UID from `GetAxesInfo`. Two consequences:

- **The receiver wakes the game up nonstop.** `Machine::boomerang_report` fires the signal every
  10 ms with a Boomerang port, even with the acceleration unchanged. Without it the calibration got
  one read and waited for the others forever.
- **The axis table is the Boomerang's**, with Z and RZ swapped relative to the controller
  (`Z=0x0106C4CF`, `RZ=0x0106C4CE`, as in the cfg). With the controller's table, gravity fell in the
  wrong field and the calibration never accepted the reading.

Its calibration (`0x45a64`) wants 15 samples with X and Y between 101 and 159 and Z between 162 and
220, and writes `ACCELHORIZONTALCENTER`/`ACCELVERTICALCENTER` when done. The Z range centers 1 g at
about 63 units; the emulator uses 60 (`SCALE`). The steering is linear:
`(X−127)·0.9659 + (Y−127)·0.2881` — gravity projected on the controller's length, rotated about
17° by the curve of the arm.

## 4. The frame of reference

Queimada rotates X and Y by 20° (`0.94` and `0.342`) before using them; the emulator applies the
inverse rotation when building the packet, so the game arrives at the acceleration delivered.

CNK says to hold the Boomerang lying flat, with both hands and the face toward the player, turning
it like a steering wheel. **The Boomerang's length is its X; the Wii Remote's is its Y.** The Wii
Remote held sideways (d-pad on the left) enters the Boomerang's frame of reference as
`[kernel_y, -kernel_x, kernel_z]`: its kernel `Y` is the long axis, `X` the width and `Z` the face
normal. The sign of X is the measured one, from a real Wii Remote in the horizontal NES-pad hold
(D-pad left, strap right); its steering direction in a game is still unverified. The helper lives in
`src/ui/host_input.rs` (`MotionFrame`, `to_boomerang`).

Every measured mapping is a rotation, not a mirror: the determinant is `+1`, and swapping two axes
without negating one would mirror left/right. Sony DS3/DS4/DualSense report the face normal on `Y`
and the in-plane width on `Z`; they enter the Boomerang frame as `[x, -z, y]`. Nintendo pads report
the Pro Controller's length on `Y`, with the X sign opposite to the Wii Remote's (`[-y, x, z]`).
Unmeasured families pass through until someone measures them.

| Source | Measured 1 g | Bias | Kernel axes to Boomerang |
|---|---|---|---|
| DualShock 4 | `8192` | small | `[x, -z, y]` |
| DualShock 3 (USB) | `112.3` (kernel resolution `113`, fuzz 4) | `(-12.3, +2.9, +3.2)` | `[x, -z, y]` |
| Wii Remote | `95.7` (nominal 100) | `(-34.9, -33.6, -25.9)` | `[kernel_y, -kernel_x, kernel_z]` |
| Real Boomerang | `45.3` | centered by the driver | identity |



## 5. The Wii Remote

`input/wiimote.rs`. Linux's `hid-wiimote` driver splits the controller into input devices:
"Nintendo Wii Remote" (buttons) and "Nintendo Wii Remote Accelerometer" (`ABS_RX/RY/RZ`, about 100
units per g). gilrs sees at most the buttons, so the reading is ours: one thread per device reads
the raw `struct input_event`, and a search thread finds new controllers every second, grouping
buttons and accelerometer by the parent HID device. It needs no library and no extra permission —
the nodes already have an ACL for the session user. Outside Linux there is no reading.

The controller list shows "Wii Remote 1" and "Wii Remote 2", and its buttons are mapping sources
like any controller's (see section 6). With nothing chosen, the first Wii Remote goes to the first
Boomerang, with the buttons added through the typical mapping.

### Calibration in the settings

"Calibrate" gathers half a second of still readings and stores the **bias** in thousandths of g
(`MotionCalibration`), so that rest face up becomes `[0, 0, 1]`. The driver's resolution already
delivers the sensor in g, so the calibration treats the magnitude as 1 g and only corrects the
offset. It **refuses** a reading that is not face up (Z < 0.5 g) or upside down (Z > 1.5 g), and
accepts a per-axis bias up to 600 mg: real sensors carry more than 250 mg, and a calibration taken
on its side would still be refused. The games still run their own calibration on top of this one.

The receiver's measured scale is **45.3 raw counts per g** (median gravity magnitude of the marked
capture), not the games' 60 packet units per g. With the old 60 the default reading was 0.77 g:
steering right reached only about four fifths of the travel, and CNK's calibration had little
margin. `parse_report` now converts with 45.3 and the packet still emits the games' 60 units/g, so
an uncalibrated receiver rests at 1 g. A saved calibration from before the fix carries
`units_per_g_mg = 0`; on load it is discarded and the settings ask for recalibration.

The real receiver's reader also runs a low-pass (`ALPHA 0.35`, about 50 ms at 125 Hz) and an output
hysteresis (`0.02 g`, about one raw count) so report jitter does not look like motion while the
controller is held still. The calibration notice adds hysteresis to its "still" state (0.05 g to
enter, 0.09 g to leave); the game still decides when calibration is done.

### The calibration notice

An optional toast in the corner of the game window shows the Boomerang tilting and whether the
controller is still, and closes when the game confirms. No game tells the system, so the signals
are the debug messages: "calib" or CNK's `ACCEL 1` open it; `ACCEL…CENTER` closes it.

**The Boomerang's first read is not a signal:** every game reads the controller at startup, and the
Boomerang Sports games only calibrate after character selection. They also leave no text trail at
that moment (the name of Vôlei's calibration screens only goes through the BREW functions during
preload), and the calibration state sits in an object whose layout changes among the four games —
detecting them calls for reading each one.

## 6. The sensor belongs to the chosen controller

The Boomerang port always looked for a Wii Remote. With a Pro Controller chosen on it, the
Boomerang stayed still: the controller answered through the buttons and its sensor was never read.

The Linux drivers put the sensor on a sibling device of the controller, marked with
`INPUT_PROP_ACCELEROMETER` (bit 6 of the `properties` file): "Pro Controller (IMU)" next to "Pro
Controller", in `hid-nintendo`; "… Motion Sensors" in `hid-playstation`. `input/sensors.rs` finds
those nodes and reads them like the Wii Remote's. With a gyroscope, acceleration comes in
`ABS_X/Y/Z` (and rotation in the `R` ones); the scale is the `resolution` of `input_absinfo`, which
the drivers fill in units per g (4096 on the Pro Controller).

The sensor is tied to the controller by the **system** name (gilrs's `os_name`, not the mapping
name, "Nintendo Switch Pro Controller"), by the VID/PID pair and by the order among identical
controllers. The controllers are held in the normal grip, which is already the steering-wheel one.
`hid-nintendo` puts the Pro Controller's length on Y, like the Wii Remote: with the axes passed
straight through, the controller standing up, facing the player, rotated the preview ninety degrees
to the right. Nintendo controllers (VID `057e`) swap X and Y, with the direction of X opposite to
the Wii Remote's (`[-y, x, z]`): with Y passed as it came, turning left sent the kart right. The other families pass straight through until someone measures them.

**The sensor node usually comes without permission.** udev gives the session user access
(`uaccess`) to what it marks as a joystick, and the sensor is marked as an accelerometer: here the
Pro Controller's `event23` has the ACL and `event22`, the IMU's, does not. The Boomerang preview and
`zeebx controls` say when this is the case, with the rule that solves it:

```
SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_ACCELEROMETER}=="1", TAG+="uaccess"
```

The preview offers a button, "Unlock the sensor", that does this through `pkexec`: the system's
password window appears once, and a single command writes
`/etc/udev/rules.d/70-zeebx-sensores.rules`, reloads the rules and re-runs the input and hidraw
devices through them (`udevadm trigger --action=change`), which gives the ACL to the sensors and
the receiver already plugged in. The number 70 comes before `73-seat-late.rules`, which is what
applies `uaccess`. Reading a sensor without permission is retried every second, so it comes back
on its own, without reconnecting the controller. If `pkexec` fails (no password agent, password
refused), the rule is shown to be created by hand. The rule has both lines:

```
SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_ACCELEROMETER}=="1", TAG+="uaccess"
SUBSYSTEM=="hidraw", KERNEL=="hidraw*", ATTRS{idVendor}=="15a2", ATTRS{idProduct}=="0003", TAG+="uaccess"
```

With no controller chosen, the first Wii Remote goes to the first Boomerang. A real receiver is
used only when Real Boomerang mode is checked (or `Real Boomerang N` is chosen from the controller
list).

### The Wii Remote is a mappable controller

Its buttons were added to the port's through a fixed table, and choosing it on a port kept the
keyboard mapping — as a Z-Pad it only had the d-pad and two buttons. Now the buttons are sources
like gilrs's (`WiiUp`, `WiiA`, `Wii1`, `WiiPlus`, `WiiHome`…), capturable on the controls screen,
and choosing it brings the typical mapping: d-pad on the d-pad, 1 and A on button 1, 2 and B on
button 2, minus and plus on buttons 3 and 4, HOME on HOME. Whoever had already chosen it gets that
mapping the first time the emulator opens. The fixed table remained for the Wii Remote with no controller chosen.

## 7. Tools

- `zeebx wiimote [--seconds=N]` shows the controller live.
- `zeebx boomerang [--seconds=N]` shows the real Boomerang receiver live.
- `zeebx controls` lists each controller's sensor, with the acceleration or the permission
  warning, plus one motion diagnostic line per port: frame mapping, driver/raw/mapped g, bias,
  scale, gain and sensor state.
- `zeebx session <zip> --boomerang` puts a Boomerang on port 1; `--motion=ms:x:y:z,...` gives the
  acceleration from each instant on, in g; `--wiimote` uses the connected Wii Remote;
  `--real-boomerang` uses the real receiver.
- `zeebx run <zip> --ports=boomerang` to trace `IHID` with `--trace=HID`.

## 8. The real receiver

The Freescale/TecToy receiver (`15a2:0003`) is a HID device with a 10-byte input report. When
it is first opened, it stays silent until the console's 7-byte activation output report is sent:
`00 78 00 03 00 00 00` (the games' `Rumble(0x300, 0x7800)` values, little-endian). The descriptor
has no numbered reports and the receiver has no OUT endpoint, so Linux's `hidraw` fallback treats
the first byte of a write as the report number; the write has to be 8 bytes with a leading zero:
`00 00 78 00 03 00 00 00`. Sending the 7 bytes directly makes the kernel emit `SET_REPORT` with
report number `0x78`, and the receiver does not answer.

After activation, bytes 0–2 are the accelerometer X/Y/Z (center `0x80`, about 45.3 raw units/g), byte 3
is the inverted button byte, bytes 4–6 are player/type metadata and the counter, and bytes 8–9 are
the generic HID hat and 12 buttons. The real Boomerang's X/Y/Z are already in the emulator's
Boomerang frame of reference (X = length, Z = face normal), so they pass straight through; the
buttons map to `Boomerang1`, `Boomerang2`, `BoomerangHome` and the D-pad. In the controls screen
the receiver appears as `Real Boomerang 1`. The 2D steering view turns clockwise on a right turn
(the old sign was inverted), and beside it `Boomerang3D.qml` draws a 3D solid extruded from the
same silhouette with the texture on its top face. The gravity vector orients it, so lying face up
on the table it appears flat, and when held like a wheel it rises and tilts with the real motion.
On a port whose console device is `Boomerang`, the
`Real Boomerang mode` checkbox selects the first receiver (preferring a readable one) and
unchecking it returns the port to keyboard only; choosing `Real Boomerang 1` in the controller list
does the same.

The hidraw node is normally `0600 root:root`. The "Unlock the sensor" action writes both the
accelerometer evdev rule and the hidraw rule for `15a2:0003`; until it is applied,
`PortSensor::describe` and `zeebx controls` show the permission warning and the rule. The
`Real Boomerang mode` checkbox is enabled whenever a receiver is detected, including one whose
hidraw lacks permission: selecting it surfaces the warning and the unlock action, so an unreadable
receiver no longer hides the way to fix permissions.
