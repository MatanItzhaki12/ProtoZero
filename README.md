<h1 align="center"><img src="assets/logo/proto-zero-logo@2x.png" width="420" alt="Proto-Zero"></h1>

<p align="center"><b>Your games as a shelf of cartridges, on an Anbernic handheld.</b><br>
Pick a cart and it slides down into the console. Take it out and your game is saved right where you left it.</p>

<p align="center"><b>The design is <a href="https://github.com/oauramos/omega-zero">Omega Zero</a>'s, by Otávio (<a href="https://github.com/oauramos">@oauramos</a>).</b><br>
The shelf, the carts, the menus and the whole look are Otávio's work. Proto-Zero only builds on top of it,<br>
adding features and fixes while keeping Omega Zero's design as it is.</p>

<p align="center">
<a href="https://github.com/MatanItzhaki12/ProtoZero/releases/latest"><img alt="Download" src="https://img.shields.io/github/v/release/MatanItzhaki12/ProtoZero?label=download&amp;style=for-the-badge&amp;color=5a2a8a"></a>
<a href="https://github.com/MatanItzhaki12/ProtoZero/releases"><img alt="Latest test build" src="https://img.shields.io/github/v/release/MatanItzhaki12/ProtoZero?include_prereleases&amp;label=test%20build&amp;style=for-the-badge&amp;color=3a4fb0"></a>
<a href="https://github.com/MatanItzhaki12/ProtoZero/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/MatanItzhaki12/ProtoZero/ci.yml?branch=main&amp;label=ci&amp;style=for-the-badge"></a>
<a href="LICENSE"><img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0-2f7a5a?style=for-the-badge"></a>
</p>

<p align="center">
<a href="https://github.com/MatanItzhaki12/ProtoZero/releases/latest"><b>Download</b></a> ·
<a href="#quick-start"><b>Install</b></a> ·
<a href="README-FORK.md"><b>User guide</b></a> ·
<a href="CHANGELOG.md"><b>What's new</b></a> ·
<a href="DEVELOPING.md"><b>Developing</b></a>
</p>

<p align="center">
<img src="site/media/readme/shelf-gba.png" width="720" alt="The Game Boy Advance shelf: Neon Drift, in clear purple and marked as a favorite, stands in the middle between Moss &amp; Moon and Pixel Knight">
</p>

<p align="center">
<img src="site/media/readme/shelf-gb.png" width="236" alt="A Game Boy cart on its own shelf">
<img src="site/media/readme/shelf-gbc.png" width="236" alt="A clear coral Game Boy Color cart">
<img src="site/media/readme/shelf-snes.png" width="236" alt="A Super Nintendo cart">
<br><sub>Game Boy, Game Boy Color and Super Nintendo shelves. The games here are made up for the pictures.</sub>
</p>

Proto-Zero is a frontend for **Anbernic H700 handhelds**, made first for the **RG SP**, built on
[Omega Zero](https://github.com/oauramos/omega-zero). It runs on
[BaseOS](https://github.com/pvaibhav/BaseOS) and replaces its menu with Omega Zero's 3D shelf,
drawn the way a PlayStation drew 3D. Game Boy Advance, Game Boy, Game Boy Color, Super Nintendo,
PlayStation and PSP games each get a shelf of carts, discs and UMDs. Around the shelf you get the
conveniences of a modern handheld: save states, rewind, achievements, link play with a friend or a
Nintendo Switch, Bluetooth headphones, save backups and updates from the console itself.

<a name="highlights"></a>
<img src="site/media/readme/highlights.png" width="760" alt="Highlights">

<table>
<tr>
<td width="50%" valign="top">

**🎮 The shelf**
- A shelf for each system, with **Favorites** and **Recents** up front
- Real cart shapes and plastics: clear shells show the board inside, glitter shells sparkle,
  and SNES carts come in the American or the Super Famicom shape
- PlayStation discs stand in a stack, and PSP UMDs show their label through the window
- Real label scans from ScreenScraper, with your own account
- Soft menu sounds and a gentle tune, each with its own switch
- **L2** jumps back to the first cart, **R2** picks a random one

</td>
<td width="50%" valign="top">

**▶️ Playing**
- Six emulators: mGBA, gpSP, Snes9x, Supafaust, PCSX ReARMed and PPSSPP, picked per system or
  per game
- Resume on insert, save states with a switcher, undo save and undo load
- Rewind, fast forward, turbo buttons, Run-Ahead and screen filters
- Screenshots on **SELECT + X**
- The games' clocks follow your time zone, so Pokémon's berries and Boktai's sun keep real
  time

</td>
</tr>
<tr>
<td width="50%" valign="top">

**🌐 Connected**
- **RetroAchievements** for GB, GBC, GBA, SNES and PSP, with hardcore mode; unlocks earned
  offline are sent once you're back online
- **Link play** for GBA games: two handhelds, a handheld and RetroArch on a PC, or online
  through RetroArch's lobby
- **Switch Local**: trade and battle with a Nintendo Switch ([more below](#switch-local))
- **Friends**: add a friend by code, see who's online and what they play, invite them to a
  room. No account and no server of our own.

</td>
<td width="50%" valign="top">

**🔋 Made for all day**
- **Set up from your phone**: scan a QR code and send games, BIOS files and `prod.keys`
  over Wi-Fi, with no card reader
- **Save Backup** copies every save to a folder on your NAS
- **Bluetooth headphones**, with AirPods and Galaxy Buds controls
- **Updates** download and install right from Settings
- Slow jobs run on their own threads, so a frame never waits on the card
- One build for every H700 panel

</td>
</tr>
</table>

<a name="added-by-proto-zero"></a>
<img src="site/media/readme/added.png" width="760" alt="Added by Proto-Zero">

Everything below is new since [Omega Zero 1.2.0](https://github.com/oauramos/omega-zero), the
release Proto-Zero began from. The shelf, the carts and their labels, the menus, the themes,
GBA, Game Boy, SNES and PlayStation play with their emulators, rewind, brightness and the blue
light filter, and the Bluetooth and POWER menus are all Omega Zero's; the [user guide](README-FORK.md) covers each addition
in full.

<table>
<tr>
<td width="50%" valign="top">

**Systems and emulators**
- **PSP**, on PPSSPP, with each game as a UMD that spins up as it goes in
- A default emulator per system, and the per-game pick on START
- Run-Ahead on gpSP, for a press answered a frame sooner

**On the shelf**
- Slot's buttons, brought back
- **Favorites** and **Recents** shelves, and an order by play time
- **L2** to the first cart, **R2** to a random one
- The **cart editor** (SELECT + START): color, shape and finish for any cart
- Clear and glitter shells that show the board inside, and a holo sheen on their labels
- Menu sounds and a shelf tune, both synthesized as they play

</td>
<td width="50%" valign="top">

**In a game**
- Slot's in-game menu, over the game, paused
- A save state switcher, **undo save** and **undo load**
- Fast forward at your chosen speed, locked on with L2 + R2, and turbo buttons
- Screen filters (LCD, Grid or Off), color correction, frame blending and Game Boy palettes,
  each also on a SELECT shortcut
- Screenshots on SELECT + X
- Game clocks that follow your time zone
- **Game Hint**: ask an AI about where you are in the game, on the handheld or your phone

</td>
</tr>
<tr>
<td width="50%" valign="top">

**Online and nearby**
- **RetroAchievements**, with hardcore mode and unlocks kept until you're back online
- **Link play** for GBA games: handheld to handheld, with RetroArch on a PC, or online through
  RetroArch's lobby
- **Switch Local**: trades and battles with FireRed and LeafGreen on a Nintendo Switch
- **Friends**: friend codes, who's online and what they play, room invites
- **Save Backup** to a NAS, and backups kept on the handheld
- **Bluetooth headphones**, with AirPods and Galaxy Buds controls

</td>
<td width="50%" valign="top">

**The handheld**
- **First-boot setup**: Wi-Fi, the clock, then games, BIOS files and `prod.keys` sent from a
  phone or a computer by QR code
- **Updates** downloaded and installed from Settings
- Lid Power Off: a shut lid powers off after the time you pick
- Every slow job on a thread of its own, so a frame never waits on the card
- Fixes for running all day on the RG SP

</td>
</tr>
</table>

<a name="screens"></a>
<img src="site/media/readme/screens.png" width="760" alt="Screens">

<p align="center">
<img src="site/media/readme/settings-amber.png" width="360" alt="Settings in Amber: Date &amp; Time, Network, Set Up, Bluetooth, Update and About, then Display, Gameplay, Shelf, Achievements, Friends and Saves">
<img src="site/media/readme/gameplay-amber.png" width="360" alt="Gameplay settings: fast forward at 6x, rewind, turbo buttons, Run-Ahead, rumble, load state on insert, save state on eject, online play, game hints and emulators">
<br><sub>Settings and Gameplay, in the Amber theme</sub>
</p>

<p align="center">
<img src="site/media/readme/saves-navy.png" width="360" alt="Saves: NAS backup up to date, search games, saves order, auto backup keeping five, and saves by system">
<img src="site/media/readme/achievements-teal.png" width="360" alt="Achievements: on, an account, hardcore off">
<br><sub>Saves with NAS backup, and RetroAchievements</sub>
</p>

<p align="center">
<img src="site/media/readme/display.png" width="360" alt="Display: screen filter, Game Boy palette, color correction, frame blending, brightness, blue light filter, borders and PSP screen">
<img src="site/media/readme/setup.png" width="360" alt="How to continue: on a phone or computer, on this handheld, or skip">
<br><sub>Display, and the first-boot setup's choice of how to continue</sub>
</p>

<p align="center">
<img src="site/media/readme/themes.png" width="728" alt="The Theme page in six colors: Navy, Teal, Green, Plum, Crimson and Amber">
<br><sub>Pick a color: every screen follows it</sub>
</p>

<a name="switch-local"></a>
<img src="site/media/readme/switch-local.png" width="760" alt="Switch Local">

<img align="right" src="site/media/readme/switch-local-art.png" width="300" alt="The link screen's Switch, wide, with the handheld's port under it">

Play **Pokémon FireRed, LeafGreen or Emerald** on the handheld and trade or battle with
**FireRed or LeafGreen on a Nintendo Switch** next to you, over the Switch's own local wireless.
No extra hardware is needed, and either side can host.

1. Put `prod.keys` from **your own Switch** in `BIOS/`. If it's missing, the link screen offers
   to take it from a phone or a computer, by QR code.
2. In the game, open the link screen with **SELECT + MENU**, set WITH to Switch and press **A**.
3. On the Switch, go into the Union Room or the Direct Corner as you would with another Switch.

The secret keys come only from your own file. The Switch side follows kinnay's NintendoClients
documentation and the message layouts GB-Link records; the code is Proto-Zero's own. The Switch
stays offline, and nothing here touches Nintendo Switch Online.

<br clear="right">

<a name="supported-devices"></a>
<img src="site/media/readme/supported-devices.png" width="760" alt="Supported devices">

One build runs on all of them: Proto-Zero reads the model from BaseOS at boot and lays itself
out for its panel.

| Device | Panel | Status |
|---|---|---|
| **RG SP** | 720×480 | ✅ Main target, in daily use |
| **RG35XX SP** | 640×480 | ✅ Omega Zero's main target |
| RG34XX SP, RG34XX | 720×480 | Untested |
| RG35XX Plus / 2024, H, Pro | 640×480 | Untested |
| RG40XX H, RG40XX V | 640×480 | Untested |
| RG CubeXX | 720×720 | Experimental |
| RG28XX | 480×640, rotated | Experimental |

Own an untested one? Omega Zero's
[device reports](https://github.com/oauramos/omega-zero/wiki/Device-Reports) cover the same
handhelds.

<a name="quick-start"></a>
<img src="site/media/readme/quick-start.png" width="760" alt="Quick start">

1. **Flash BaseOS.** Write the [BaseOS image](https://github.com/pvaibhav/BaseOS/releases/latest)
   for your model to a microSD card, put it in **SD1** and boot once.
2. **Copy Proto-Zero.** Download `proto-zero-vX.Y.Z-h700.zip` from the
   **[latest release](https://github.com/MatanItzhaki12/ProtoZero/releases/latest)** and unzip
   it to the root of that card.
3. **Boot.** The first boot asks for Wi-Fi (or CONTINUE OFFLINE) and sets the clock. Then it
   offers to continue **on a phone or computer**: scan the QR code and send your games, BIOS
   files and `prod.keys` from the page that opens. You can also copy games by hand:

   | System | Folder | Files |
   |---|---|---|
   | Game Boy Advance | `Games/GBA` | `.gba` |
   | Game Boy / Color | `Games/GB`, `Games/GBC` | `.gb`, `.gbc` |
   | Super Nintendo | `Games/SNES` | `.sfc`, `.smc` |
   | PlayStation | `Games/PS1` | `.cue` + `.bin`, `.chd`, `.pbp`, `.m3u` (a real BIOS in `BIOS/` is used when present) |
   | PSP | `Games/PSP` | `.iso`, `.cso`, `.chd`, eboot `.pbp` |

After that, new versions install themselves from **Settings › Update**.

<a name="controls"></a>
<img src="site/media/readme/controls.png" width="760" alt="Controls">

<table>
<tr>
<td width="50%" valign="top">

**On the shelf**

| Button | Does |
|---|---|
| **A** | Play, picking up where you left off |
| Hold **A** | Play from the start |
| **◀ ▶** | Browse |
| **▲ ▼** | Jump to the previous / next letter |
| **L1 / R1** | Previous / next shelf |
| **L2** | Back to the first cart |
| **R2** | A random cart |
| **Y** | Add to Favorites, or take off |
| **START** | Pick the emulator (GBA and SNES) |
| **SELECT + START** | The cart editor: color, shape and finish |
| **START + MENU** | Friends list |
| **X** on Recents | Take the game off Recents |
| **MENU** | Settings |
| **SELECT** | Show every button |

</td>
<td width="50%" valign="top">

**In a game**

| Button | Does |
|---|---|
| Tap **MENU** | The in-game menu |
| Tap **MENU** twice | Save states: pick, load or delete |
| Hold **MENU** | Save a state and eject |
| **SELECT + L1 / R1** | Load the newest state / save a state |
| **SELECT + X** | Screenshot, as a PNG |
| **SELECT + A / B** | Next / previous screen filter |
| **SELECT + Y** | Color correction on / off |
| **SELECT + ▲ ▼** | Brightness |
| **SELECT + ◀ ▶** | Blue light filter |
| **SELECT + MENU** | Link play (or change disc on PlayStation) |
| **START + MENU** | Friends list, the game paused |
| **L2** | Rewind |
| **R2** | Fast forward while held |
| **L2 + R2** | Lock fast forward on / off |
| Hold **X / Y** | Turbo A / B |
| **L1 / R1** | Stretch / restore the picture (Game Boy) |

</td>
</tr>
</table>

| Power | Does |
|---|---|
| Tap **POWER** | Sleep |
| Hold **POWER** | Power off |
| **START** while holding **POWER** | Restart |
| Close the lid | Sleep, then power off after a while (Settings › Shelf › Lid Power Off) |

A tap of **SELECT** on the shelf shows every button. The [user guide](README-FORK.md) covers
every setting and every file kept on the card.

<a name="building"></a>
<img src="site/media/readme/building.png" width="760" alt="Building">

Proto-Zero is a Rust workspace. The emulators are libretro cores, built and patched by the
scripts in `cores/`. With [Task](https://taskfile.dev) and the pinned toolchain:

```sh
task test          # every test, the render tests drawn in software
task lint          # clippy over every target, warnings denied (lint:device for the handheld)
task run           # the shelf in a window on your computer
task dist:device   # the card tree for the H700
```

Pushing a new version to `main` builds and publishes the release. [DEVELOPING.md](DEVELOPING.md)
maps the code and shows how to add a setting, a screen, a toast or a sound.

<a name="credits"></a>
<img src="site/media/readme/credits.png" width="760" alt="Credits">

Proto-Zero is made by **Matan ([@MatanItzhaki12](https://github.com/MatanItzhaki12))**. It is
built on two projects, and much of what you see is theirs:

- **[Omega Zero](https://github.com/oauramos/omega-zero)** by **Otávio
  ([@oauramos](https://github.com/oauramos))** made the shelf, the low-poly carts with their real
  labels, the Mega Man Zero-style menus, the boot terminal and the UI kit everything is drawn
  in. Proto-Zero began from Omega Zero 1.2.0.
- **[Slot](https://github.com/slot-cfw/slot)** by **Brandon T. Kowalski
  ([@BrandonKowalski](https://github.com/BrandonKowalski))** is the frontend Omega Zero grew
  out of. The code that hosts the emulators, with their saves, sound and input, is still largely
  his, and Slot's buttons, favorites, recents, in-game menu and settings live on here.

Until 3.0.0 this project was called omega-zero-matan. Inside the code it still uses Omega Zero's
names (the `omega-*` crates, `System/omega-zero`, `Config/omega-zero.state`), as Otávio named
them.

- [BaseOS](https://github.com/pvaibhav/BaseOS) by pvaibhav.
- Emulation by [mGBA](https://mgba.io) (MPL-2.0), [gpSP](https://github.com/libretro/gpsp)
  (GPL-2.0), [Snes9x](https://github.com/libretro/snes9x) (free for non-commercial use only),
  [Supafaust](https://github.com/libretro/supafaust) (GPL-2.0),
  [PCSX ReARMed](https://github.com/libretro/pcsx_rearmed) (GPL-2.0) and
  [PPSSPP](https://www.ppsspp.org) (GPL-2.0). Their licenses, and the source of all but mGBA,
  ship in `System/licenses/`.
- Achievements by [rcheevos](https://github.com/RetroAchievements/rcheevos) (MIT).
- Type is [Pixel Code](https://github.com/qwerasd205/PixelCode) by Qwerasd (SIL OFL 1.1). Every
  icon is drawn as pixel art. The LCD mask is derived from GigaHerz's LCD3x.
- Cart labels come from [ScreenScraper](https://www.screenscraper.fr), with your own account.
- The Proto-Zero logo is Matan's, made with Gemini.
- The menu sounds and the shelf's tune are synthesized as they play. No recording ships.
- The games on the shelf in these pictures are made up, their labels drawn by
  `site/media/readme/labels.py`.

Licensed under the **GPL-3.0-or-later**; see [LICENSE](LICENSE). Written with Claude, and
reviewed and tested on the handheld by its maintainer.

<sub>Game Boy, Game Boy Color, Game Boy Advance, Super Nintendo Entertainment System, Super
Famicom and Nintendo Switch are trademarks of Nintendo. PlayStation, PSP and UMD are trademarks
of Sony Interactive Entertainment. Anbernic is a trademark of its owner. This project is not
affiliated with any of them.</sub>
