# Proto-Zero: what this fork changes

Proto-Zero, this fork of [Omega Zero](https://github.com/oauramos/omega-zero) 1.2.0, brings back the parts of
[Slot](https://github.com/slot-cfw/slot) that Omega Zero left behind (its buttons, favorites,
recents, in-game menu and settings) and adds RetroAchievements. Everything is drawn in Omega Zero's
own kit, so the new screens look like the rest of it. It is in daily use on an **Anbernic RG SP**.

The short version is in the [README](README.md#about-this-fork). This page covers each change in
full: what it does, its defaults, and the files it keeps on the card.

- [Controls](#controls)
- [Menu sounds and music](#menu-sounds-and-music)
- [Game clocks](#game-clocks)
- [Favorites and Recents](#favorites-and-recents)
- [Screen filter](#screen-filter)
- [Settings](#settings)
- [The in-game menu](#the-in-game-menu)
- [The POWER button](#the-power-button)
- [Labels and cart shells](#labels-and-cart-shells)
- [Run-Ahead](#run-ahead)
- [Link play: nearby, on the LAN and online](#link-play-nearby-on-the-lan-and-online)
- [Saves and Save Backup](#saves-and-save-backup)
- [RetroAchievements](#retroachievements)
- [Friends](#friends)
- [First boot](#first-boot)
- [Files on the card](#files-on-the-card)
- [Building and installing](#building-and-installing) (and [developing](DEVELOPING.md))
- [Credits and licences](#credits-and-licences)

## Controls

The buttons are Slot's. The CONTROLS panel (a tap of SELECT on the shelf) lists them for the shelf
you are on, a PSP game's stick as its own Stick setting has it. The bar names what X and Y do
on the row picked wherever they do something (Saves, Game Hints, Update, Account), and a row a
press would be refused on is dim, its note saying what comes first.

### On the shelf

| Button | Does |
|---|---|
| A | Play the cart, picking up from its last state (see Load State on Insert) |
| Hold A | Play the cart from the start |
| ◀ ▶ | Browse |
| ▲ ▼ | Jump to the previous or next letter |
| L1 / R1 | Previous or next shelf |
| **L2** | Back to the shelf's first cart |
| **R2** | A cart picked at random |
| **Y** | Add the cart to Favorites, or take it off |
| **START** | Pick the core, on GBA and SNES carts, as START is let go (X still works too) |
| **START + MENU** | The friends list (see [Friends](#friends)) |
| **X on Recents** | Take the game off Recents (asked first), as on Slot; it stays on its own shelf |
| **MENU** | Settings |
| SELECT | CONTROLS |
| **SELECT + START** | The cart editor: change the cart's look (below) |

### The cart editor

SELECT + START on the shelf opens the cart picked in the cart editor: the cart shrinks a little
and slides to the left, and a panel slides in on the right, the two level in the middle of the
screen. Every change shows on the cart as it
is made. ▲ ▼ move between the rows, ◀ ▶ change the one lit, **A on Save** keeps the look and
**B** puts the cart back as it was.

| Cart | Panel | Rows |
|---|---|---|
| GBA | GBA CART | Color, Hue, Shade, Finish |
| Game Boy, Game Boy Color | GAME PAK | **Shape** (notched, or the Color's rounded pak), Color, Hue, Shade, Finish |
| SNES | SNES CART | **Shape** (American, or Super Famicom), Color, Hue, Shade, Finish |
| PSP | UMD | Case Color, Hue, Shade, Finish |
| PlayStation | DISC | **Disc Color**, the disc's own print where its label leaves it bare, Hue, Shade |

- **Color** steps through the system's own classic shells first (the Pokémon GBA colors,
  Game Boy grey and black, the Color's clear pak, the SNES and Super Famicom greys, the UMD's
  smoke), each with its finish, then plain colors. **Hue** turns any color round by 15°, and
  **Shade** makes it lighter or darker; a color so changed shows as CUSTOM.
- **Finish**: solid, clear or glitter plastic. A clear or glitter cart has the holo sheen.
- **Undo**: the look the cart had when the editor opened, the editor still open.
- **Default**: the cart's own look again, whatever the label configs say.
- **Save** writes the look to `Labels/cart_shell.ini`, the file whose choices win, in the format
  Slot's Cart Studio writes (`Name = shape color finish`, or `auto` for Default).
- SELECT + START is the editor's on the shelf alone: in a game it stays the game's, as many games
  soft-reset on it.

### In a game

| Button | Does |
|---|---|
| **Tap MENU** | The in-game menu |
| Tap MENU twice | Save states: ◀ ▶ to pick one, A loads it, X deletes it (asked first) |
| Hold MENU | Save a state and eject the cart |
| SELECT + MENU | Link play, or DISC on a PlayStation game on several discs |
| **SELECT + A / B** | Next or previous screen filter |
| SELECT + Y | Color correction on or off |
| **SELECT + X** | Screenshot: the game's screen as a PNG in `Screenshots/<system>/` |
| SELECT + L1 / R1 | Load the newest state / save a state |
| SELECT + ▲ ▼ / ◀ ▶ | Brightness / blue light |
| L2 | Rewind |
| R2 | Fast forward while held (not on the PSP) |
| L2 + R2 | Lock fast forward on, or off again (R2 alone lets it go too) |
| Hold X / Y | Turbo A / B |
| L1 / R1 | Stretch or restore the picture, on the Game Boys |
| Tap / hold POWER | Sleep / power off |
| START while holding POWER | Restart |
| **START + MENU** | The friends list, the game paused under it |

## Menu sounds and music

The menus click and chime as they are used, and a soft tune plays on the shelf. Both are made
by Proto-Zero as they play, out of sines, so no recording ships with it. Settings › Shelf ›
Sound turns each off and sets each one's volume.

- A cursor that moves ticks, a menu that opens chimes up, and one that closes chimes down. A
  press that changes nothing, such as Up at the top of a list, makes no sound. On the shelf,
  each cart the pick passes ticks, and a shelf changed for another glides up.
- In a game the buttons are the game's and make no sound until a menu is opened over it.
- The tune is eight slow bars of a pad, a bass and a music box, a few notes left out at random
  each time round. It fades out as a cart goes in, and comes back on the shelf. It follows the
  volume, and it never plays while a game does.
- Sounds no longer cut each other off: one that starts while another plays is laid over it.

## Game clocks

A cart with a clock on it, as Pokémon Ruby, Sapphire and Emerald and Boktai have, reads the time
of day from the handheld. BaseOS keeps the clock in UTC, so these games used to be hours out.
The cores now take the offset Date & Time was set to, so berries, tides and Boktai's sun follow
your own day. Date & Time is set on the shelf, and the next game opened keeps to it.

## Favorites and Recents

**Favorites.** Y on a cart adds it to a FAVORITES shelf, and every favorite gets a small gold
star at its top right corner, on every shelf it stands on. FAVORITES is sorted by system, in the
shelves' order (GBA, GB, GBC, SNES, PS1), then by name within each system. Taking the last star
off empties the shelf, and Proto-Zero moves on to the next one.

**Recents.** With Settings › Shelf › Recents on, a RECENTS shelf stands first: the last ten games
played, newest first. The boot opens on it, unless the handheld went off on another shelf. X on a game
there asks, then takes it off Recents, as on Slot. The game stays on its own shelf, and the pick moves to
the game that takes its place.

Both lists are kept in Slot's own files and format (`Config/favorites.txt` and
`Config/recents.txt`, one `gba/<name>` per line), so a card moved over from Slot keeps them.

Both shelves draw each cart on the same face as its own system's shelf. A cart is drawn once, and a
new label shows on every shelf at the same time.

## Screen filter

A Game Boy, Game Boy Color or GBA game shown at 3x goes through one of three filters:

| Filter | Looks like |
|---|---|
| LCD | Omega Zero's original LCD3x mask: scanlines and the panel's RGB stripes (default) |
| Grid | A thin dark line between the game's pixels, like Slot's Grid |
| Off | The game's pixels as they are |

Change it in Settings › CONFIGS › Display › Screen Filter, in the in-game menu's Display page, or with
SELECT + A / B in a game. A toast names the filter you switched to.

## Settings

MENU on the shelf opens Settings, on its top row. Because the Settings window has room for
only a few rows, Slot's extra settings live in panels that its rows open.

**GENERAL** (on top): Date & Time, Network, Set Up (see [First boot](#first-boot)), Bluetooth,
Update, About (see [Updating on the console](#updating-on-the-console)). Its panel is as tall as
its rows, so it closes up on a handheld with no Wi-Fi or Bluetooth.

**CONFIGS** (under it): Display ›, Gameplay ›, Shelf ›, RetroAchievements ›, Friends › (see
[Friends](#friends)), Saves › (see [Saves and Save Backup](#saves-and-save-backup)).

**DISPLAY ›** holds how games are drawn, as the in-game menu's DISPLAY page does, with the same
rows, notes and values: Screen Filter, Game Boy Palette, Color Correction, Frame Blending,
Brightness, Blue Light Filter, Borders and PSP Screen. **Borders** (on by default) draws a little
pastel console round a picture that leaves the screen bare (the Game Boys, the SNES, the
PlayStation, the PSP), unless the system has a border of the player's own in `Overlays/`.

**GAMEPLAY ›** (each row shows a line under the panel saying what it does)

| Row | Choices | Default |
|---|---|---|
| Fast Forward | OFF, 2X, 3X, 4X, 6X: how fast fast-forward plays | 6X |
| Fast Forward Sound | On, Off | Off |
| Rewind | On, Off | On |
| Turbo Buttons | On, Off | On |
| Run-Ahead | On, Off: a press answered a frame sooner, on gpSP (see [Run-Ahead](#run-ahead)) | Off |
| Rumble | On, Off | On |
| Load State on Insert | On, Off: off starts every game from its beginning | On |
| Save State on Eject | On, Off: the battery save is written either way | On |
| Online Play › | The Name online rooms show and the Relay a room is opened through | |
| Game Hints › | The AI Game Hint asks and the phone's chat app (see [Game Hint](#game-hint)) | |
| Emulators › | Opens the EMULATORS panel below | |

**GAMEPLAY › Emulators ›** (B goes back to GAMEPLAY)

| Row | Choices | Default |
|---|---|---|
| GBA Default | gpSP, mGBA: the core every GBA game runs on unless switched by hand | gpSP |
| GBA Switched Games | How many GBA games were switched to another core in the core picker; A puts them all back on the default | |
| SNES Default | Snes9x, Supafaust | Snes9x |
| SNES Switched Games | The same, for the SNES | |

In the core picker (START on the shelf), Y puts the game back on its system's default, and
picking the default keeps no core of its own for the game, so it follows the default from then
on. A toast says so when the picker opens on a game switched by hand.

**Achievements ›** (in CONFIGS, under Shelf; B goes back to Settings)

| Row | Choices | Default |
|---|---|---|
| Achievements | On, Off | Off |
| Account | Sign in on the keyboard (see [RetroAchievements](#retroachievements)) | |
| Hardcore | On, Off | Off |

**SHELF ›**

| Row | Choices | Default |
|---|---|---|
| Recents | Show, Hide | Hide |
| Shelf Order | Name, Play Time: each system's shelf and FAVORITES by name, or the most played first (the rest by name) | Name |
| Game Titles | Show, Hide: the picked cart's name under the top bar | Hide |
| Clock | 12-hour, 24-hour: the top bar and Date & Time | 24-hour |
| Lid Power Off | 1, 3, 5, 10, 15, 30 minutes | 3 |
| Boot Animation | On, Off: the terminal that types out before the shelf at boot | Off |
| Sound › | Opens SOUND, below | |
| Theme › | Opens THEME: the background, its motion, the color, a custom color's hue and the font | |
| Labels › | Opens LABELS: ScreenScraper, the label sync and Holo Sheen | |

**SHELF › Sound ›**

| Row | Choices | Default |
|---|---|---|
| Menu Sounds | On, Off: a tick as a cursor moves, a chime up as a menu opens and down as it closes | On |
| Sounds Volume | 1 to 10 | 5 |
| Menu Music | On, Off: a soft tune on the shelf and in its menus, fading out as a game goes in | On |
| Music Volume | 1 to 10 | 5 |

**LABELS ›** fetches labels from ScreenScraper, and has **Holo Sheen**: the rainbow on a clear or
glitter cart's label, on or off (on).

**NETWORK** shows the handheld's address under the networks once it has one.

Turbo and Rewind change at once, even in a game. Frame Blending and the Palette reach a running
game straight away.

## The in-game menu

A tap of MENU in a game opens a menu laid out like Slot's. The game pauses behind it, with the
top bar's clock and battery shown over it. The menu comes up 180 ms after the tap, so a double tap
goes straight to the save states without the menu flashing up first.

| Page | Rows |
|---|---|
| MENU | Resume · Undo Save · Undo Load · States · Game Hint › · Settings › · Restart · Exit Game |
| GAME HINT | Ask on Phone › · Ask AI › · Last Answer › (see [Game Hint](#game-hint)) |
| SETTINGS | Display › · Gameplay › · Achievements › · Controls › |
| DISPLAY | Screen Filter · Game Boy Palette · Color Correction · Frame Blending · Brightness · Blue Light Filter · Borders · PSP Screen (for this game) |
| GAMEPLAY | Fast Forward · Fast Forward Sound · Rewind · Turbo Buttons · Run-Ahead (gpSP) · Rumble · Load State on Insert · Save State on Eject · Stick (PSP) |
| ACHIEVEMENTS | Game · Unlocked · View All › · Achievements · Hardcore |
| ALL ACHIEVEMENTS | Every achievement of the game, unlocked or locked |
| CONTROLS | Every button, for the system being played |

- **Undo Save** takes back the state just saved, and puts back the oldest state that the save
  pushed out of a full ring. **Undo Load** returns to where the game was before the load. Each
  is offered for 30 seconds.
- **Restart** starts the game over from power on, like the console's reset button. The battery
  save is untouched; an Undo Save or Undo Load on offer is dropped. It is hidden during a link.
- Rows a game has no use for are hidden, as on Slot: States with no states saved, Exit Game on a
  card with one cart, the Palette away from original Game Boy games, Achievements on the
  PlayStation.
- DISPLAY and GAMEPLAY hold the rows Settings' own DISPLAY and GAMEPLAY do, in the same order
  and with the same names, so a setting is found in one place in both.
- The DISPLAY page does not dim the game, and its panel sits at the bottom, so each change shows
  on the game as you make it.
- B steps back one page, MENU closes the menu from any page, and holding MENU still ejects.

## Game Hint

**Game Hint ›**, in the in-game menu, asks an AI what to do next from a screenshot of the game
as it stands. With RetroAchievements on, the question also carries the game's status as its
set's rich presence reads it from the game's memory right now (for Pokemon Emerald, where you
are, your badges and your party), so the AI knows how far into the story you are. It never goes
by your account's unlocks, which may come from another playthrough, so it works for any game,
from any point, with RetroAchievements or without.

- **Ask on Phone ›** shows a QR code. Scanned with your phone on the same Wi-Fi, it opens a page
  the handheld serves: the screenshot, the question (the game, and what to do next from where
  the screenshot shows you are), and a button for each chat app. A button copies the question
  and opens the app, where you paste it and attach the picture (hold it on the page to copy or
  save it): it uses your own chat app's plan, whichever it is. The page has ChatGPT, Claude,
  Gemini, Perplexity, Grok and Copilot, so there is nothing to pick on the handheld. Your phone
  may show only the handheld's address as it reads the code: tap it to open the page. A
  computer on the Wi-Fi opens the same page at the address under the code ("or go to
  192.168.1.20/k7m2p on the web"): the handheld serves it on the web's own port, so the
  address is short to type. The page
  answers only while the in-game menu stays open, and 15 minutes at most. Off the Wi-Fi the row
  stands faint and its note says to join one.
- **Ask AI ›** sends the question and a screenshot of the game from the handheld, and shows the
  answer in the menu; Up and Down scroll a long one. **Left and Right** pick the service. While
  the service has no API key, or none is picked, the row stands faint, A does nothing, and its
  note says to add the key in Settings › Gameplay › Game Hints. Each answer is billed by the
  service at its API rates (Gemini's API has a free tier, enough for a few hints a day), not by
  a chat plan, which a device cannot use. The screenshot leaves the handheld; DeepSeek, which
  reads no pictures, is sent the text alone. Each A on Ask AI asks anew.
- **Last Answer ›** shows the AI's last answer for the game again. It is kept on the card, in
  `Config/ai_hint_last.txt`, through closing the menu and restarting, until Ask AI gets a new
  one, which takes its place; a question the service refuses leaves it as it was. Closing the
  menu while the AI is still asked does not lose the answer: it is kept as Last Answer when it
  comes. The row is
  there once a game has an answer kept, and only for that game.

**Settings › Gameplay › Game Hints ›**

| Row | Choices | Default |
|---|---|---|
| AI on Handheld | Off, Gemini, Claude, ChatGPT, Grok, Mistral, DeepSeek, OpenRouter | Off |
| API Key | ADD for the service picked, or CHANGE once a key is saved (its note then says "Key saved"). A, on the Wi-Fi, opens PASTE KEY: a QR code for a page on your phone where you paste the key (and may name a model) and tap Save; the handheld keeps it and goes back. Off the Wi-Fi, A types it on the keyboard (up to 255 characters). Y clears it. Its note says where the service's keys are made | |
| Model | The model asked: A names another, Y goes back to the default | Gemini `gemini-flash-latest`, Claude `claude-haiku-5-5`, ChatGPT `gpt-5-mini`, Grok `grok-4`, Mistral `mistral-small-latest`, DeepSeek `deepseek-chat`, OpenRouter `openrouter/auto` |
| Free API Key | Gemini's API has a free tier, with a key from aistudio.google.com/apikey: A picks Gemini | |

A key is long to type on the keyboard: paste it from your phone through PASTE KEY, or write it on a computer, in
`Config/ai_keys.ini`, a line a service: `gemini_key = ...`, `claude_key = ...`, `chatgpt_key`,
`grok_key`, `mistral_key`, `deepseek_key`, `openrouter_key`, and `<service>_model = ...` for a
model of your own. The file holds secrets: keep the card to yourself.

## The POWER button

Holding POWER powers off straight away, as on Slot. The game's state is saved first and the
"Turning off…" screen shows. The POWER menu, with its Restart, is gone. A tap of POWER still puts
the handheld to sleep.

Pressing START while POWER is held, before the hold powers off, restarts the handheld instead,
the game saved first as a power-off saves it.

When the handheld comes on again, the shelf is on the game it was on when it went off, on the
same shelf (RECENTS, FAVORITES or the system's). The game is not opened: only a game that was
playing when the handheld went off is picked up again, as before.

## Labels and cart shells

- **Changes on the card show live.** Copy a game onto the card or delete one, add a label or
  draw over one, or change a cart's colors in `Config/cart_shell.ini`, `Labels/cart_shell.ini`
  or `Labels/cart_shell.txt`, over SSH or any other way, and the shelf shows it within a couple
  of seconds, the cart you are on staying picked. The card is looked at by a low-priority thread
  of its own, which scans and draws only when something changed, so the shelf never stutters for
  it. While a game is in, the changes wait for the shelf.
- **`Labels/cart_shell.txt`.** Omega Zero only read `Labels/cart_shell.ini`. It now also reads
  `cart_shell.txt`, the file Slot and [Cart Studio](https://studio.slot-cfw.fyi) write, in the
  same `Name = outline color finish` format. When a game is in both files, the `.ini` wins.
- **Labels come in where you are looking.** At boot the labels of the shelf in view are drawn
  first, Favorites and Recents included. Moving to another shelf or cart moves the carts on
  screen to the front of the labels still waiting, so you never have to visit a cart's own
  system shelf to see its new label.
- **Clear shells look clear.** A clear or glitter shell shows much more of what is behind the
  plastic: the board is seen through it, its top edge above the label on a GBA cart, and where
  there is no board the cart's hollow inside shows, tinted by the plastic. A clear cart's clock
  chip, crystal, ROM and coin cell stand low enough that only their tops peek over the label.
- **The holo sheen.** The cart picked, when its shell is clear or glitter plastic, has a sheen
  over its label as on a holographic Pokémon card: a faint rainbow, and a band of light that
  slides across it on the diagonal as the cart sways. A PSP game's UMD always has it, its rings
  running round the disc's printed ring (its hub, "UMD" on it, has none), as its label is under the clear window whatever the shell. A cart in
  solid plastic has none, and Settings › Shelf › Labels › Holo Sheen turns it off for all.
- **Panels slide whole.** Going from GAMEPLAY to ACHIEVEMENTS and back, the panel leaving
  keeps its own size instead of being drawn with the one arriving.
- **Mixed shelves draw cleanly.** Carts on screen are spaced by the widest of them, and the
  picked cart is drawn in front. A narrow cart beside a wide one, such as a Game Boy pak beside
  a GBA cart on Favorites, no longer covers it.

## gpSP, as libretro ships it

gpSP is built from its pinned source with no patch of its own (`cores/gpsp/build.sh`). What it
needs to run safely on the handheld, Proto-Zero does from its side
(`crates/omega-retro/src/gpsp.rs`):

- **Its code cache.** gpSP's recompiler maps its 10.5 MB cache within the 128 MB an arm64
  branch reaches of its own code, by hints the kernel may not take: in a busy process it may
  find no room and crash on its first translated block, and the kernel's own pick may lie at
  the very edge, out of reach of the end of gpSP's code, which crashed it too. Proto-Zero loads
  gpSP as it starts, before anything else, keeps it loaded so its code stays put, and keeps
  room for the cache within 96 MB of it. Just before gpSP's `retro_init` it fills every other
  free gap within 140 MB for the moment and lets the room go, so the cache can only be made in
  the room; the gaps go once `retro_init` returns, and the room is kept again after
  `retro_deinit`.
- **Its link play.** gpSP never clears its cable protocols' buffers, `serstate`, when a session
  starts on a game already on its link screen: Advance Wars' joiner then overflows them. omega-
  zero finds `serstate` and the client ids by gpSP's symbol table and clears them as a session
  starts and ends, and as each game starts. `task core:gpsp:test` proves, against gpSP's own
  source, that stock gpSP overflows on that flip and that this clearing stops it. A gpSP built
  without its symbol table is run as it is.

## Run-Ahead

Settings › Gameplay › **Run-Ahead**, off to begin with, and in a gpSP game's menu under GAMEPLAY.
On, each frame shown is the one after the frame the game is at, played with the same buttons, so
a press is answered a frame sooner: the game's own frame of lag is hidden. The game stays at its
own frame, which its sound, achievements, rewind and states all come from, and only a change of
buttons plays the frame before again, so the sound runs unbroken.

- It is gpSP's alone. mGBA answers as soon on its own and has no time on the H700 for a frame
  played twice.
- It runs at normal speed only: never in fast forward, rewinding, over a link, or on the
  PlayStation.
- Every frame played again is timed. When half of the latest (at least eight) run over 11 ms,
  the time the screen waits for a frame, Run-Ahead steps aside for that game, and the log says so.

## Link play: nearby, on the LAN and online

SELECT + MENU in a GBA or Game Boy game opens the LINK screen. Its rows are a settings list: ▲ ▼
move between them, ◀ ▶ change the one lit, and A links (or, on NAME, PASSWORD and ADDRESS, types
it on the keyboard).

| Row | Shows |
|---|---|
| PLAY | Local or Online: for a GBA game on gpSP over the cable |
| WITH | Local: Proto-Zero (another handheld), RetroArch (on this Wi-Fi) or Switch (FireRed, LeafGreen and Emerald on gpSP) |
| ROLE | Host or Join |
| MODE | Cable or Wireless, for a game that has both, linking with Proto-Zero |
| NAME | Your name in rooms: your RetroAchievements name, or RG SP, until one is typed |
| PASSWORD | Hosting: the room's password, or none |
| SERVER | Hosting online: the relay, New York, Madrid, São Paulo or Singapore |
| ADVANCED › ADDRESS | Joining online: an address to join at, past the lobby |

- **With Proto-Zero** the handhelds link straight to each other, over the cable or the wireless
  adapter, with mGBA or gpSP.
- **With RetroArch** (Local) a GBA game on gpSP links over the cable with RetroArch on the same
  Wi-Fi, through RetroArch's netplay, straight, with no relay or lobby. HOST opens a room that
  RetroArch finds in its own room list; JOIN lists the rooms on the Wi-Fi as RetroArch looks for
  them. RetroArch answers only while it hosts with **Use Relay Server** off.
- **Online** a GBA game on gpSP links with anyone through RetroArch's lobby: RetroArch on a PC,
  a GBA on a GB-Link adapter through its netplay bridge, or another handheld on omega-zero. HOST
  opens a room through the relay picked and puts it in RetroArch's lobby; JOIN lists the gpSP
  rooms, those playing your game first. A room with a password says so when lit, and A asks for
  it; a wrong one asks again. The panel notes that the link goes through RetroArch's netplay.
- Online and on the LAN the link is RetroArch's netplay as RetroArch 1.22 speaks it, in the mode
  it carries gpSP's link packets in. Only the cable goes online: the wireless adapter's games
  stay nearby, a relay's delay being more than they take.
- **RetroArch's side**: gpSP's link mode must match. For Pokémon Ruby, Sapphire, Emerald,
  FireRed and LeafGreen set gpSP's core option *Serial mode* to the Pokémon cable
  (`gpsp_serial = "mul_poke"` in `config/gpSP/gpSP.opt`): left on auto, RetroArch picks the
  wireless adapter for Emerald, FireRed and LeafGreen. During netplay RetroArch reads saves from
  `saves/gpSP/.netplay/`.
- Settings › Gameplay › Online Play holds the same Name and Relay.

### Switch Local

WITH › **Switch** links FireRed, LeafGreen or Emerald on gpSP with FireRed or LeafGreen on a
Nintendo Switch nearby, through the game's wireless adapter.

1. Put `prod.keys`, dumped from your own Switch, in `BIOS/`. Proto-Zero carries none of the
   Switch's own keys. Without the file, A on the link screen says **Needs prod.keys from your
   Switch**, and its bar offers **ADD FILE**: A opens **ADD PROD.KEYS** over the game, the
   setup's page served again with its QR code for a phone and its address for a computer's
   browser (on a Wi-Fi; without one it says to join one first). Send `prod.keys` there and the
   page puts it in `BIOS/` and checks it holds what Switch Local needs; the note says once it
   is in place. B, or the page's I'm Done, goes back to the link screen to link again.
2. In the game, SELECT + MENU, WITH › Switch, A. The link screen shows a Switch where the
   wireless adapter hangs for the other links, wider, staying where it hangs while its radio
   arcs call out either side.
3. Upstairs in a Pokémon Center, at the Direct Corner, pick the Trade Center or the Colosseum
   and **become the leader**. On the Switch, pick the same and JOIN GROUP: the handheld shows up
   after a few seconds.

- Trades and battles both work, whichever side leads: trades in the Trade Center, single and
  double battles in the Colosseum. Multi battles need four players and have not been tried.
- **The handheld can also join.** Lead the group on the Switch (BECOME LEADER) and pick
  JOIN GROUP in the handheld's game: while its game leads no group, the handheld looks on
  channels 1, 6 and 11 every few seconds for a Switch leading FireRed or LeafGreen
  (`switch: looking for a Switch's room` in the log), joins the first it finds on its second
  Wi-Fi interface (`switch: joined …'s room on channel …`), and its game lists the Switch's
  group. Home Wi-Fi on another channel pauses while it is joined. Its Wi-Fi driver drops a
  room's adverts, so `System/ldnadv.ko` puts a handler of its own in front of the driver's to
  catch them, and takes it out again the moment nothing is looking. Becoming a leader in the
  handheld's game leaves the Switch's room and hosts as before; a room silent for 10 s is left
  and the game told the link dropped.
- The room is hosted on the handheld's second Wi-Fi interface, on channel 1, 6 or 11: home
  Wi-Fi's channel when it is one of those, otherwise 6. The handheld has one radio, so home Wi-Fi
  on any other channel, a 5 GHz network above all, is **paused while the room is open** (home
  Wi-Fi left on beside it pulls the radio away, and the Switch's join times out) and comes back
  once the link ends. Nothing turns it back on before then, Save Backup's tries to join
  included, as a scan would take the one radio off the room's channel; if
  Proto-Zero stops without closing the room, the next start of home Wi-Fi brings it back. On a
  2.4 GHz network on 1, 6 or 11 home Wi-Fi stays connected. The log line
  `switch: room … open on channel …` says which it was, and `switch: room closed` when it
  closes.
- A Switch forgets the handheld's address 20 minutes after it learned it, and the handheld
  never hears it ask again, so the handheld sends a Switch its address once a minute for as
  long as it is in the room.
- A Switch only sees a room whose adverts go out to every BSSID, which the handheld's kernel
  does not let an access point send. `System/ldnadv.ko`, a small kernel module built from
  `crates/omega-switch/kmod/` for the handheld's own kernel (its source ships in
  `System/licenses/ldnadv-src.tar.gz`), sends them, and is loaded when WITH › Switch starts.
  A module loaded before an update stays until the handheld restarts: joining needs the new
  one, and the log says `cannot look for a Switch's room: the ldnadv module loaded is one that
  cannot hear` until then.
  If it cannot load, the log says `switch: advertisement module: …` and the Switch finds no
  room.
- For a report on a link that stalls: an empty `Config/switch-trace` file on the card (or
  `OMEGA_SWITCH_TRACE=1`) makes the room log, once a second, the adapter packets each way by
  kind, the datagrams each way and each Switch's stream (`switch: trace …` in the log). Delete
  the file to stop it.
- Ruby and Sapphire have no wireless adapter, so they have no Switch to pick.
- What comes from where: the radio's keys are worked out from your `prod.keys`; FireRed and
  LeafGreen's Pia game key, the GBA app's LDN passphrase and its ids are public constants
  (kinnay's NintendoClients wiki, tornadus/frlg-ldn-trade) kept in the code.

## Saves and Save Backup

Settings › **Saves** lists **NAS Backup ›**, **Search Games ›**, **Saves Order** (by name, or
the most played first), **Auto Backup**, **Back Up All
Saves**, each system with games that have a save, a backup or a state on the handheld (with how
many), and **Card Space**, the room left on the card. A system opens its games, each with how big
its save is and, in its note, how long it has been played and when last; Search Games types part
of a name on the keyboard and lists every game whose name holds it, in any case, each with its
system. A game opens GAME, with two panels of its own:

| Panel | Rows |
|---|---|
| **Save ›** | Current Save (its size, and when it was saved), **Back Up Now** (a copy kept on the handheld, under `Backups/<system>/<game>/<time>/`), and under the Backups heading each backup, named for the date and time it was made or for the name A gave it (blank goes back to the date; a named automatic backup is kept by hand) |
| **Save States ›** | The Resume Point written as the game stops, any Old Resume Point set aside, and each Saved State, with its size and the core it is for. X on the Save States row deletes them all |

**Auto Backup** (on to start) backs a game's save up by itself as the game goes in, where it
changed since the newest backup: on a thread of its own, so the cart's way in is drawn as ever.
How many automatic backups each game keeps is Auto Backup's value: OFF, KEEP 1, 3, 5 (as it
starts) or 10. Each new one deletes the oldest past that, so they never pile up on the card; they
are named with "(Auto)", and a backup kept by hand is never deleted by itself. **Back Up All Saves** keeps a copy of every game's save at once.

**Play time** counts while a game is on screen, not while its menu is up over it, and is kept in
`Config/play_log.txt` as the cart comes out, as the game autosaves and as the console powers off.

A opens a panel and backs up. On the current save, a backup or a state, **X deletes it** and
**Y restores it**: a backup is put back as the save, and a state is made the one the game resumes
from as it next goes in (the resume point it had is set aside, and listed). Each asks first, in a
panel over the rows with B NO and A YES on the bar, its note saying what yes means. Restoring a
backup, or deleting the save, first keeps the save as it was as a backup of its own, and sets the
game's resume state aside (it holds the save the game had, and would bring it back). A PSP game's
save is every `SAVEDATA` folder its ID starts.

A game's save and resume state are replaced a step at a time, each on the card before the next: the old file
renamed aside (a hidden `.<name>.old`), the new one in, the old one removed. Power lost between
the steps leaves the old file aside, and it is read from there. Should the card still be damaged
and the kernel turn it read-only, the handheld runs `System/card_repair.sh`, which unmounts the
card, checks it with fsck.fat and restarts; on the shelf at once, over a game once it is put
away, with a toast saying so. Its log is `/tmp/omega-card-repair.log` until the restart.

**NAS Backup** opens SAVE BACKUP, which copies every save on the card to a folder on a NAS, over
Samba
(SMB 2 and 3, as Synology, QNAP, TrueNAS, Unraid and Windows shares all speak it), as each save
is made.

| Row | Does |
|---|---|
| Save Backup | On, Off (Off) |
| NAS › | FIND NAS: the NASes answering on this Wi-Fi, by name, and Type Its Address for one that is not listed (a name or an address, and `:port` if not 445) |
| User | The NAS's user, typed on the keyboard; none signs in as a guest |
| Password | The user's password, typed on the keyboard |
| Folder › | FOLDER: the NAS's shares, then the folders in the one opened. A opens one, B goes back up, **New Folder** makes one there, **Use This Folder** picks the one open |
| Back Up Now | Where it stands: UP TO DATE, COPYING, *n* WAITING. A copies now. Its note says when the last copy was, or why the NAS could not be used |
| Sync From Backup › | FROM BACKUP: the saves on the NAS unlike the handheld's, or not on it at all, by game. A on one asks YES or NO, and yes copies it onto the handheld |

How it works:

- **What is copied** is the card's whole `Saves` folder, with its folders: Proto-Zero's `.sav`
  files and whatever a core keeps there, a PlayStation's memory cards included. A system or an
  emulator added later is backed up with no change. On the NAS it goes under the folder picked,
  as on the card: `<folder>/GBA/Pokemon - Emerald Version (USA, Europe).sav`.
- **The backups go too**, beside the saves: `Backups/<system>/<game>/<date and time>/` in the
  folder, a folder for every game as on the card, each backup's name with it. Once on the NAS a
  backup stays there, whatever the handheld deletes after, so the NAS holds every backup ever
  made. Sync From Backup offers saves alone, never these.
- **When**: after every save the game makes (the autosave, a save state, ejecting, powering off),
  when Wi-Fi comes back, and every few minutes besides, for a save a core wrote by itself.
- **Only what changed** is copied: `Config/save_backup.list` keeps the size and CRC of each
  file as the NAS last got it. A save made over the old one replaces it on the NAS. It is
  written beside it first and renamed over it, so a copy cut short never leaves half a save.
- **No NAS, no network, another network**: the saves wait. A failed try is tried again after 5
  seconds, then 10, 20 and 40, then every minute, and at once when Wi-Fi comes back or Save
  Backup is opened. The next time the NAS answers, each one waiting is copied as it stands then,
  so a game saved twice while away is copied once, the newest.
- **Toasts** at the top of the screen say when saves were backed up, and when a backup failed.
  A failure is told once, and not again until saves copy again, so a NAS that stays away is not
  told of at every try.
- **Sync From Backup** compares the NAS's folder with the handheld's Saves, reading each save
  back, since a save is the same size whatever it holds. Copying one onto the handheld keeps the
  handheld's own first in `Config/save_backup_undo/<date>/`, and sets the game's resume state
  aside, as a state holds the save the game had and would bring it back: the game starts from
  the save copied.
- **The first time**, or after picking another NAS or folder, everything in `Saves` is copied.
- The NAS's user and password are kept in `Config/omega-zero.state` on the card, as written.

## RetroAchievements

Game Boy, Game Boy Color, GBA and SNES games are checked for
[RetroAchievements](https://retroachievements.org) as they play. This uses
[rcheevos](https://github.com/RetroAchievements/rcheevos) 12.5, the site's own client library, so
achievements are evaluated exactly as in RetroArch.

### Signing in

1. Settings › RetroAchievements › **Account**, then press A.
2. Type your user name, press START, then type your password and press START.
3. RetroAchievements turns on and signs in. The note under the panel shows *Signed in as …*, or
   the reason it could not sign in.

On the first successful sign-in Proto-Zero swaps the password for the login token the site
returns, as RetroArch does, so the password is not kept on the card. Y on Account asks, then signs
out and deletes the saved account.

You can also write `Config/retroachievements.ini` by hand:

```ini
username = YourName
password = YourPassword
```

Requests go out through `curl`, like the label downloads do.

### No network yet, or none at all

- **Sign-in retries.** If the handheld boots before Wi-Fi is up, the sign-in isn't given up: it
  says *Waiting for network* once and tries again after 5, 10, 20 and 40 seconds, then every
  minute. A wrong password or an expired token is not retried. Once signed in, a game that's
  already running has its achievements loaded then, without restarting it.
- **Offline play.** What the site answers is kept in `Config/retroachievements/cache/`: your
  sign-in, each game's identity and achievements, and which of them you had. With no network, a
  game you've played online before signs in and loads its achievements from there. A game never
  played online needs the network once.
- **Offline unlocks.** An achievement earned with no network still pops up, and is written to
  `Config/retroachievements/pending.txt`. The next time the site answers anything, every kept
  unlock is sent, saying how long ago it was earned, and a toast says how many were sent. They
  survive powering off. An offline unlock also counts as unlocked in the kept data, so it isn't
  awarded twice.
- A sign-in from the cache only accepts the token the site handed back for it, never a typed
  password, so a wrong password can't sign in offline.
- Leaderboard scores set offline are not kept.

### Playing

- When a game starts, a toast shows your progress, e.g. *3 of 52 unlocked*.
- Each achievement you earn pops up with its title. Mastering a game, leaderboard scores, and
  unlocks held back while offline (and sent later) get toasts too.
- **Hardcore** loads no states, rewinds nothing, and starts every game from its beginning rather
  than its last state, as the site asks. Fast forward still works. Switched on in a game, the
  game restarts, as RetroArch does, so nothing done before counts.
- Turning RetroAchievements on in a game signs in, and achievements start with the next game.
  Turning it off signs out at once.

### In a game

MENU › Settings › **Achievements** shows the game as RetroAchievements has it:

| Row | Shows |
|---|---|
| Game | FOUND, with the title and game number it was matched to in the note, so you can check the ROM was taken for the right game. NOT FOUND, with the reason, when the site does not know the ROM's hash. LOOKING while it asks, SIGNED OUT, OFF, or NOT STARTED when achievements were switched on after the game began |
| Unlocked | How many of the game's achievements you have, e.g. 12/58, with the points in the note |
| View All › | Every achievement, six at a time: unlocked ones bright, locked ones dim, measured ones with their progress (37/60). The note under the list gives the lit one's description and points |
| RetroAchievements | On, Off |
| Hardcore | On, Off |

Unlocked and View All show once the game is found.
- Without hardcore, loading a state or rewinding restarts achievement tracking, so the jump in
  the game's memory cannot earn anything.

### How it works

- `crates/omega-cheevos` builds rcheevos and a small C shim (`c/omega_cheevos.c`) and wraps them
  for Rust. Every call into the client is made under one lock. The emulator thread runs the
  per-frame check, and the main thread signs in and reads where things stand.
- Nothing slow is done where the screen or the game waits for it. A game is hashed on a thread
  of its own (`omega-cheevos-hash`), once for each game, and only its hash is handed to the
  client. The site's answers are taken in on another (`omega-cheevos-answers`): a game's
  achievements take the client up to a second to take in. The screen and the emulator only
  look in on the client when it is free, and skip a frame when it is not. Hardcore's check
  waits, so it is never missed.
- omega-retro now keeps the memory map a core declares (`RETRO_ENVIRONMENT_SET_MEMORY_MAPS`).
  rcheevos' `rc_libretro` reads the game's memory through it, which the GBA needs for both of its
  work RAMs.
- Games are identified by hashing the ROM file, and a PSP game by the files on its disc. The
  zip and encrypted-ROM hashers are left out of the build.

### Not yet

- PlayStation games: their discs are not hashed.
- Achievement badges: the list is text only.

## Threads, and what the log says

The screen draws on the main thread, and nothing that can take longer than a frame is done
there:

| Work | Where |
|---|---|
| Running the game | The emulator's thread (`omega-emu`) |
| Opening a core, reading its save and resume | `omega-core-open`, at low priority, so the cart going in is drawn meanwhile |
| Closing a core | The emulator's thread, as it stops. The next core waits for it, so two of one core are never open at once, and so do powering off and restarting |
| Making a PSP game's spinning disc | `omega-disc`, with its blur of rings. The disc spins up to 20 turns a second over about a second and a half, fading into the blur as it gets too fast to be seen turning; the UMD goes in once it has spun at full speed a moment, and the PSP core opens once the screen is dark |
| The autosave: the core's state and writing it | `omega-autosave` |
| Taking and writing a cart's state as it comes out | `omega-eject-save`. The emulator answers its ask before it closes the core. The same game put back in waits for the write before it reads its resume; another game does not |
| Proto-Zero's state, Recents, Favorites, the note of a game starting | `omega-card`, in order, the newest of each file only; powering off and restarting wait for it, and nothing else does. Tests write at once |
| Wi-Fi, Bluetooth, headphones, SSH, Save Backup, updates | Their own worker threads |
| RetroAchievements: hashing, the network, taking in answers | `omega-cheevos-hash`, `omega-cheevos-net`, `omega-cheevos-answers` |
| Friends: the relays, sealing and opening, the list | `omega-friends` |
| First boot's look-up of the date, time and zone | `omega-net-time` |
| Game Hint's Ask AI: the screenshot and the request | `omega-ai-hint` |
| Game Hint's phone page: the screenshot, then serving the page until it is left | `omega-hint-page` |
| Settings' PASTE KEY page, served until a key is saved or the panel is left | `omega-key-page` |

Each frame's animations step by the time between the last two frames the panel showed, as
their swaps returned, rather than by when the frame began, which moves with how long recent
frames took to make.

Every line of `proto-zero.log` starts with the seconds since Proto-Zero started, as
`[   12.345] omega-zero: …`, so the time between two lines can be read off. The log says
where a slow frame's time went, so a hitch can be found without a debugger:

- `slow frame going in: N ms: update …, emulator …, draw …, swap …` for a frame of a cart going
  in that took over 30 ms;
- `slow advance` (input, presses, update) and `slow update` (the app, core options, the core,
  its settling, the rest), each step's share of a frame's work over 30 ms;
- `omega-cheevos: <thread> waited N ms for the client and held it N ms`, for a call into
  RetroAchievements' client that held it, or waited for it, 50 ms or more;
- `cheevos: N ms: …`, what rcheevos warns of, and why a request to the site failed, as curl
  says, timed from Proto-Zero's start.

## Friends

START and MENU together, either first, open the friends list over the shelf or a game (the game
pauses under it). B, or the chord again, puts it away.

- **Add Friend** is on top, its note saying your own friend code (as `K7Q2M-9XDA4`). A opens the
  keyboard for a friend's code; dashes and spaces may be typed or left out, and O and I read as
  0 and 1. The other handheld has a request to answer: A accepts, X declines. Only one of you
  types a code.
- Each friend shows what they are doing: the game they play, ONLINE, OFFLINE, or INVITES YOU.
  A on a friend opens their panel:
  - **Join**, while they host a room: their game is put in, the one in play taken out first,
    and their room joined with its password.
  - **Invite**, while you play a game with online link play (gpSP's): a room is opened with a
    password made up for it and they are asked in. Their list says INVITES YOU, and Join takes
    them in.
  - **Launch Their Game**: their game put in, when it is on this handheld too.
  - **Remove Friend**, asked first: they are taken off both lists, and what you play is sealed
    with a new key they do not have.
- When a friend comes online or starts a game, a small toast says so in the bottom corner, at
  most once in five minutes for each friend.

**Settings › Friends ›**

| Row | Choices | Default |
|---|---|---|
| Friends | On, Off | On |
| Friends List | START+MENU, which opens it anywhere: A opens it now | |
| Name | The name friends and online rooms see: A types it | |
| Friend Code | Yours, for friends to type | |
| Show Online | On, Off: off, friends see you as offline | On |
| Show Game | On, Off: whether friends see what you play | On |
| Friend Toasts | On, Off | On |

### How it works

There is no Proto-Zero server. Each handheld makes itself a key (`Config/friends/key`) and talks
through public [Nostr](https://nostr.com) relays (relay.damus.io, nos.lol, relay.primal.net,
relay.nostr.band; two at a time, the next when one fails). The friend code is the first 50 bits
of the key's hash. Its name is published openly with its code, so a code can be looked up; what
it plays, and whether it is online, is sealed (NIP-44) with a key only its friends are given,
and the letters between two handhelds (a request, its answer, an invite) are sealed between the
two. Online, a handheld says it is there every two minutes; a friend not heard from for five and
a half is shown offline. Nothing is sent while friends is off or no network is joined.

## First boot

The first time Proto-Zero starts, before the shelf:

1. **NETWORK**, with Wi-Fi and network time switched on: join a network, or A on **CONTINUE
   OFFLINE**.
2. With a network joined, **DATE & TIME** waits up to ten seconds for the network's date, time
   and time zone (one request to ip-api.com, which sees only the handheld's address) and skips
   the clock when they come. Otherwise, and offline, the clock asks.
3. Online, **HOW TO CONTINUE** offers three ways on (below): **On a Phone or Computer**, **On
   This Handheld**, or **Skip**.
4. **YOUR NAME**: the RetroAchievements user's, or `proto-zero`. A on Continue keeps it; A on
   Name types another. It is kept once, for online rooms and friends alike.

Offline, the clock leads straight to YOUR NAME. None of the steps goes back, and B does nothing
on them; every one can be skipped. Settings changes each later, and **Settings › Set Up** opens
HOW TO CONTINUE again whenever the handheld is on Wi-Fi: there B goes back a step, and Done or
Skip return to Settings. A lid shut on a step wakes back on it.

### On a Phone or Computer

**PHONE OR COMPUTER** shows a QR code and, under it, the address to type into a computer's
browser: both open the same page, served by the handheld itself on the home Wi-Fi, so it needs
no internet. Under the code the handheld says how many files have arrived and which one is on
its way; **Done** leaves.

- The page goes in steps, one open at a time: Games, BIOS files, Switch keys, RetroAchievements,
  ScreenScraper and Game Hint's AI. Each has a place for what it asks for and its own **Skip**,
  and a tap opens any of them again. The GBA BIOS and `prod.keys` places keep what they are
  given under the right name, whatever the file was called.
- **Games and BIOS files.** Pick or drop files and each goes where it belongs, decided on the
  handheld by its name: `.gba`, `.gb`, `.gbc`, `.sfc`/`.smc` to their system's folder, a
  PlayStation game's `.cue`, `.bin` and `.m3u` to `Games/PS1`, a PSP game's `.iso` and `.cso` to
  `Games/PSP`; for a `.chd` or `.pbp` the page asks which. `gba_bios.bin` (16 KB),
  a PlayStation BIOS (`scph*.bin`, 512 KB) and a Switch's `prod.keys` go to `BIOS/`; a BIOS
  Proto-Zero does not know is kept with a warning, and a `prod.keys` without the keys Switch
  Local needs is refused. Archives are refused (unzip them first), and so are Nintendo DS games.
- Files are sent one after another in pieces of up to 8 MB, each written to a hidden
  `.name.part` beside where it goes and renamed into place once all of it is there, so the shelf
  never shows half a game. A dropped Wi-Fi is waited out and the file goes on from where the
  handheld has it. A file already on the card, by name and size, is passed over; one of the same
  name and another size is replaced only if you say so. A full card, or a file of 4 GB or more,
  which FAT32 cannot hold, is refused before anything is sent.
- The page says how long what is left should take, and past 2 GB that a card reader is quicker.
- **Accounts**: RetroAchievements (only the token the site hands back is kept, never the
  password), ScreenScraper for Cart Labels (on builds with ScreenScraper's key) and Game Hint's
  AI key. Each sign-in is checked with its service before it is kept. On an open Wi-Fi the page
  offers none of them, and says to type them on the handheld instead.
- **I'm done** moves the handheld on, as Done does.

The page answers only while PHONE OR COMPUTER is up, and stops after 30 minutes unused. Its
address holds a long random path (a shorter one to type); wrong guesses are slowed and then shut
out, and only home-network addresses are answered. The first browser to open it is paired to it;
another device waits until **Y** on the handheld lets it in. Leaving with a file on its way asks
first, and a lid shut mid-file neither stops the page nor powers off until the file is in.

### On This Handheld

**RETROACHIEVEMENTS** offers **Sign In** (the user name, then the password, as in Settings) or
**Skip**; then **SCREENSCRAPER** does the same for Cart Labels, checked with ScreenScraper before
it is kept. A build without ScreenScraper's key has no SCREENSCRAPER step.

## Files on the card

| File | Holds |
|---|---|
| `Config/favorites.txt` | Favorites, one `gba/<name>` per line (Slot's format) |
| `Config/recents.txt` | The last ten games played, newest first (Slot's format) |
| `Config/retroachievements.ini` | The RetroAchievements user name, and the password until it is swapped for a token |
| `Config/retroachievements/cache/` | The site's answers, for signing in and loading games offline |
| `Config/retroachievements/pending.txt` | Unlocks earned offline, waiting to be sent |
| `Config/default_core.ini` | Each system's default core, where EMULATORS changed it: `GBA = mgba` |
| `Config/save_backup.list` | What Save Backup's NAS has: each save's path, size and CRC, as last copied |
| `Config/play_log.txt` | Each game's time played and when last, a line a game: `gba/<name>`, seconds, then seconds since 1970 |
| `Backups/<system>/<game>/<time>/` | Saves backed up from Settings › Saves, and each save as it was before a backup was put back or it was deleted |
| `Config/save_backup_undo/` | The handheld's own saves as they were before Sync From Backup replaced them |
| `System/trace-latency.on` | When it is there, each press's latency is written to the log |
| `System/omega-zero.previous` | The Proto-Zero an update replaced, to go back to |
| `Screenshots/<system>/` | SELECT + X's pictures, `<game> <date>_<time>.png` |
| `Labels/cart_shell.txt` | Cart shells as Slot and Cart Studio write them |
| `Config/friends/key` | The handheld's friends key, readable only by root |
| `Config/friends/friends.json` | Friends, requests either way, and the key what it plays is sealed with |
| `Config/ai_keys.ini` | Game Hint's AI keys and models, `<service>_key` and `<service>_model` |

New keys in `Config/omega-zero.state`. A card from before this fork reads each one as its default.

| Key | Values |
|---|---|
| `screen_filter` | `lcd`, `grid`, `off` |
| `auto_load`, `eject_save`, `rewind`, `turbo` | `1`, `0` |
| `blending` | `off`, `mix`, `ghosting` |
| `gb_palette` | `auto`, or a palette's name as mGBA spells it |
| `show_recents`, `show_titles`, `clock_24h` | `1`, `0` |
| `lid_off_min` | `1`, `3`, `5`, `10`, `15`, `30` |
| `cheevos`, `cheevos_hardcore`, `boot_animation` | `1`, `0` |
| `holo`, `run_ahead` | `1`, `0` |
| `online_name`, `online_password`, `online_address` | Link play's name, room password and address to join at |
| `relay` | `0` New York, `1` Madrid, `2` São Paulo, `3` Singapore |
| `backup` | `1`, `0` |
| `backup_host`, `backup_name`, `backup_user`, `backup_password`, `backup_share`, `backup_dir` | Save Backup's NAS, its name, user, password, share and folder |
| `shelf`, `picked`, `picked_platform` | The shelf and the game the shelf was on when the handheld went off |
| `menu_sounds`, `menu_music` | `1`, `0` |
| `friends`, `friends_online`, `friends_game`, `friend_toasts` | `1`, `0`: Settings › Friends |
| `hint_ai` | The service Game Hint's Ask AI sends to: `gemini`, `claude`, `chatgpt`, `grok`, `mistral`, `deepseek`, `openrouter`, or empty for none |
| `menu_sounds_volume`, `menu_music_volume` | `1` to `10` |
| `test_updates` | `1` for Settings' Update to take test builds, `0` for releases |
| `shelf_by_play`, `saves_by_play` | `1` for the shelves, or Saves' lists, to stand the most played games first; `0` (as it starts) by name |
| `auto_backups` | How many automatic backups each game keeps: `0` (none made), `1`, `3`, `5` (as it starts) or `10` |
| `backdrop_colour` | Also `trainer`, `ruby`, `sapphire`, `emerald`, `firered`, `leafgreen`, and `custom-<hue>`, the hue in degrees, a multiple of 10 under 360 |
| `backdrop` | Also `grass` (Tall Grass) and `capture` |

`ff_speed` also takes `0` now, for OFF.

## Building and installing

Each version is released on GitHub with the whole card tree as a zip, and `omega-zero-aarch64`
on its own with its SHA-256. On a card that already runs Proto-Zero, copy `omega-zero-aarch64`
over `System/omega-zero`, or update from the console. The cores and scripts are unchanged.

### Updating on the console

Settings › **Update**, with Wi-Fi on. Its value is the version running.

Left or Right on it switches where updates come from: the **releases**, or the **test builds**
of the `test` branch, each a prerelease named for its version and run (`v2.7.3-test.12`, shown
as V2.7.3-T12). A toast says which. The channel switched to is looked at quietly, and its newest
shows as INSTALL V… as any update found does; nothing shows where there is none. Switched back
to releases, the latest release is offered, so a test build is left for it.

1. A asks GitHub for the latest release. The row says *UP TO DATE*, or *GET V…* for a newer one.
2. A again downloads that release's `omega-zero-aarch64`, checks it against the SHA-256 published
   beside it and that it is a program for the handheld, and puts it in place. The one it replaces
   is kept as `System/omega-zero.previous`. Each new file is on the card before it takes the old
   one's name, and should power be lost anyway and leave an omega-zero that is not a program,
   the next start puts `omega-zero.previous` back.
3. The row says *RESTART*: A restarts the handheld onto the new version.

X on Update puts off an update offered, until the next look for one, and stops one downloading
before its next file: what it fetched is thrown away and the card stays as it was. One already in
place waits for its restart.

*NO NETWORK*, *BAD DOWNLOAD* and the like say what stopped it, and leave Proto-Zero as it was.
Only Proto-Zero itself is updated this way; a release that changes the cores says so, and needs
its zip.

### Releases

GitHub Actions run the tests on every push and pull request (`.github/workflows/ci.yml`). A push
to `main` whose version in `crates/omega-zero/Cargo.toml` has no release yet runs them again,
builds the card tree for the H700 and publishes the release `v<version>`, with the zip,
`omega-zero-aarch64` and its sum (`.github/workflows/release.yml`). Bumping the version is all a
release takes. Without the `OMEGA_SS_DEVID` and `OMEGA_SS_DEVPASSWORD` secrets the build still
goes out, but its Cart Labels cannot reach ScreenScraper.

Releases are numbered for what they hold. A big feature release moves the middle number (2.1.1
to 2.2.0), and a small update or a bug fix the last (2.1.0 to 2.1.1). The fork's releases start
at 2.0.0; 1.2.0 and before are upstream's. To release:

1. Write what changed under `## Unreleased` in `CHANGELOG.md`.
2. `scripts/version.sh small`, `big` or `major` (or `task version:small`, `task version:big`,
   `task version:major`): it bumps
   every crate's version and `Cargo.lock`, names the Unreleased section, and starts a fresh one
   over it.
3. Commit and push to `main`.

The upstream route works as before and builds in an arm64 container:

```sh
task build:device
```

Or cross-compile without Docker, with [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild),
which also cross-compiles rcheevos' C:

```sh
cargo zigbuild --profile device --target aarch64-unknown-linux-gnu.2.28 \
  -p omega-zero --no-default-features --features device
```

The binary is at `target/aarch64-unknown-linux-gnu/device/omega-zero`. Copy it to
`System/omega-zero` on the card, and keep the old one beside it (for example as
`omega-zero.1.2.0-original`) so you can go back.

### The logo

The logo's master is `branding/proto-zero-logo.png`: the helmet and the PROTO ZERO banner on
a black grid. `task logos` (`python3 assets/logo/logos.py`, with Pillow) cuts the logo out along
its white outline and makes every size in `assets/logo` from it: the README's, the site's and
its phone size, the site's 64x64 helmet icon and the boot previews over the shelf's grid.
`task bootlogos` then draws the boot images in `card/System`: the site's 420 wide logo alone in
the middle of the black, for each panel. `tests/suite/logo.rs` checks the sizes and that the
boot images are the logo as it is now and nothing else. The UI's colors (green, amber, night) never tint the logo.

### Tests

The new behaviour is covered by `crates/omega-zero/tests/suite/slot_controls.rs`, the unit tests in
`favorites.rs`, `achievements.rs` and `omega-cheevos`, and the updated settings, toast and
state tests. Tests that only showed the POWER menu are kept but ignored. So is the comparison of
Settings against `flow.html`'s screenshots, which show the CONFIGS rows from before this fork.

CI runs every test on Linux, the render tests drawn by Mesa's surfaceless EGL on its software
renderer, on both the 720x480 and 640x480 canvases. Link play's tests open real rooms on the
machine's own network: netplay as RetroArch speaks it, LAN discovery, passwords, and rooms
through a relay stood in for by a test.

Save Backup's tests in `tests/suite/save_backup.rs` also run against a real Samba server when one
is named, from the settings panel down to the file on the server:

```sh
OMEGA_SMB_TEST="127.0.0.1:445|user|password|Share" OMEGA_SMB_DIR=/path/the/share/serves \
  cargo test -p omega-zero --test suite save_backup::
```

Without them, those tests pass at once.

## Credits and licences

Everything credited in the [README](README.md#credits-and-licence) still applies. In addition:

- The controls, settings and in-game menu follow [Slot](https://github.com/slot-cfw/slot) by
  Brandon T. Kowalski (GPL-3.0). The Game Boy palette list and the frame blending options are
  ported from it.
- [rcheevos](https://github.com/RetroAchievements/rcheevos) by RetroAchievements.org (MIT),
  vendored in `crates/omega-cheevos/rcheevos`.
- [smb2](https://github.com/vdavid/smb2) (MIT or Apache-2.0), Save Backup's
  Samba client.
- [QR Code generator](https://github.com/nayuki/QR-Code-generator) by Project Nayuki (MIT),
  Game Hint's QR codes.
- Link play speaks [RetroArch](https://github.com/libretro/RetroArch)'s netplay protocol, lobby and
  LAN discovery as RetroArch does.
- `libretro.h` from [libretro-common](https://github.com/libretro/libretro-common) (MIT), in
  `crates/omega-cheevos/c/include`.

The fork is licensed, like Omega Zero, under the GPL-3.0-or-later. It was written with Claude.
