# Overall status
Version considered in the analysis: v0.4.3

| Status | Legend | Games | % |
|---|---|---|---|
| ✅ | (compatible) | 55 | 91.7% |
| 🔄 | (runs with caveats) | 4 | 6.7% |
| ❌ | (incompatible) | 1 | 1.7% |


# Notes:

- It is recommended to configure the controller when opening the emulator for the first time; even so, some games may have different inputs.
- Games compatible with the Boomerang (motion sensor), such as Crash Nitro Kart 3D, all the Zeebo Sports titles, among others, can be played using controllers with motion sensors - such as DualShock 3, DualShock 4, DualSense, Wii Remote and Switch Pro Controller. The measured sensor frames on Linux are the DS3 (`054c:0268`), DS4 (`054c:05c4`), Wii Remote (`057e:0306`) and Switch Pro Controller (`057e:2009`); DS3 and DS4 are on the same Sony frame, while the Wii Remote uses its own frame. The DS3 was measured over USB; its Bluetooth path is still unverified. This support applies to desktop Linux; the Libretro core also reads the frontend's accelerometer interface when the frontend offers it. The other platforms do not have a motion sensor path yet ([#60](https://github.com/ZeebxTeam/zeebx-emu/issues/60)).
- All the Data East games are arcade games running in their own built-in emulator.
- No game, whether official, homebrew or port, is free of bugs or crashes, and some may still be incompatible. Thanks for the reports!
- Zeeboids online features may not be running at all times, since it is still a feature in development. All Zeeboids avatars may be deleted after development and migration to a proper final server, but feel free to test it.

# Compatibility List

| Game name | Compatibility | Notes |
|---|---|---|
| Action Hero 3D - Wild Dog and IMICRO3D | ✅ | Playable; menus, story and stage |
| Alice no Pais das Maravilhas | ✅ | Playable; reaches the stage |
| Alien Breaker Deluxe | ✅ | Playable |
| Alpine Racer | ✅ | A few visual and sound issues, but fully playable |
| Armageddon Squadron | ✅ | |
| Bad Dudes vs. DragonNinja | ✅ | Looks for baddudes.pkg and the package ships baddudes.zip |
| Bejeweled Twist | ✅ | |
| Caveman Ninja | ✅ | Built-in arcade emulator, with sound |
| Crash Bandicoot Nitro Kart 3D | ✅ |  |
| Dark Seal | ✅ | Built-in arcade emulator, with sound |
| Disney All Star Cards | ✅ | Playable |
| Double Dragon | ✅ | |
| FIFA 09 | ✅ | |
| Galaxy on Fire | ✅ | |
| Heavy Barrel | ✅ | Built-in arcade emulator, with sound |
| Heavy Weapon | ✅ | |
| Iron Sight | ✅ | |
| Karnovs Revenge | ✅ | Built-in arcade emulator, with sound |
| Magical Drop 3 | ✅ | Built-in arcade emulator, with sound |
| Need For Speed - Carbon - Domine a Cidade | 🔄 | The career progresses since v0.4.2; performance is still low and there is slow motion in some parts ([#36](https://github.com/ZeebxTeam/zeebx-emu/issues/36), [#81](https://github.com/ZeebxTeam/zeebx-emu/issues/81)) |
| Pac-Mania | ✅ | |
| Peggle | ✅ | |
| Powerboat Challenge | ✅ | Playable; menus, character and island selection, and the options save persists |
| Prey 2 Evil | ✅ | Playable; menus, story and stage. |
| Quake | 🔄 | Performance fix pending, and audio glitching |
| Quake 2 | 🔄 | Performance fix pending |
| Raging Thunder 2 | ✅ | |
| Rally Master Pro | ✅ | Freeze after a few races fixed in v0.4.3 |
| Reckless Racing | ✅ | |
| Resident Evil 4 - Zeebo Edition | ✅ | |
| Ridge Racer | ✅ | Playable; menus, race dashboard and race. Stop after the second lap fixed in v0.4.2 |
| Spin Master | ✅ | Built-in arcade emulator, with sound |
| Street Hoop | ✅ | Built-in arcade emulator, with sound |
| Super BurgerTime | ✅ | Built-in arcade emulator, with sound |
| Tekken 2 | ✅ | |
| Tork and Kral - A Prehistorik Adventure | ✅ | |
| Toy Raid | ✅ | |
| Treino Cerebral | ✅ | |
| Turma da Monica em Vamos Brincar Vol. 1 | ✅ | Opens, navigates the menus and reaches name selection |
| Ultimate Chess 3D | ✅ | |
| Um Jogo de Ovos | ✅ | Menus and controls respond |
| Wizard Fire | ✅ | Built-in arcade emulator, with sound |
| Zeebo Clube | ❌ | Involves an online system, recreation pending |
| Zeebo Extreme Baja | ✅ | |
| Zeebo Extreme Boia Cross | ✅ | |
| Zeebo Extreme Corrida Aerea | ✅ | |
| Zeebo Extreme Jetboard | ✅ | |
| Zeebo Extreme Rolima | ✅ | |
| Zeebo Family Pack | ✅ | |
| Zeebo F.C. Foot Camp | ✅ | |
| Zeebo F.C. Super League | ✅ | Inherits the Zeeboids online features |
| Zeeboids | ✅ | Online features 50% |
| Zeebo Sports Peteca | ✅ | |
| Zeebo Sports Queimada | ✅ | |
| Zeebo Sports Tenis | ✅ | |
| Zeebo Sports Volei | ✅ | |
| Zeetris (Homebrew) | ✅ | |
| Zenonia | ✅ | In the aarch64 Libretro core, on devices such as the R36S, the game opens with sound and the screen stays black ([#62](https://github.com/ZeebxTeam/zeebx-emu/issues/62)) |
| Zumas Revenge | ✅ | Playable |
| Z-Wheel | 🔄 | Usable, but still with many bugs; online not implemented |

